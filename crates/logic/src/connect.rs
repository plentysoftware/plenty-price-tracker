//! One round with Plenty Connect (protocol v1; 0.1.0's `TrackerSync`): what you watch, the archive, each price
//! history and your settings, yours alone, kept the same on your devices. The server only keeps them: it never looks
//! up a product or a price (each phone does that).
//!
//! In the server's `pricetracker` collection, always private, named by the person so a new phone has them straight
//! away: `<person>.t-<thing id>` and `<person>.settings`. On the phone they're `t-<thing id>` and `settings` in the
//! store. A server that doesn't know the collection yet is told about plainly, and nothing is sent. The newer change
//! wins, and both devices' price histories are kept.

use plenty_model::source::SyncSource;
use plenty_store::TakenIn;
use pricetracker::model::Thing;
use pricetracker::sync::{self, from_server, server_id, thing_id, SETTINGS};
use pricetracker::COLLECTION;
use serde_json::{json, Value};

use crate::keep::Kept;
use crate::phone::Phone;
use crate::{fill, w};

/// The server, as a round needs it (plenty-sync's `Client` on the phone, a fake in tests).
pub trait Server {
    /// A signed call.
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String>;
    /// The person's id.
    fn person(&self) -> Option<String>;
    /// The server keeps Price Tracker's things (its hello lists the collection or the feature).
    fn keeps_price_tracker(&self) -> bool;
}

/// The most pages one pull takes.
pub const MAX_PAGES: usize = 50;
/// Changes in one send.
pub const BATCH: usize = 100;

/// Whether a server's hello says it keeps Price Tracker's things.
pub fn hello_has(hello: &Value) -> bool {
    ["features", "collections"].iter().any(|k| {
        hello
            .get(*k)
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(COLLECTION)))
    })
}

fn waiting(k: &Kept) -> Vec<String> {
    k.store
        .pending(COLLECTION)
        .map(|p| p.into_iter().map(|x| x.change.id).collect())
        .unwrap_or_default()
}

/// One change from the server, taken in.
fn take(k: &mut Kept, phone: &dyn Phone, me: &str, ch: &Value) -> Result<(), String> {
    let Some(id) = ch
        .get("id")
        .and_then(Value::as_str)
        .and_then(|i| from_server(me, i))
    else {
        return Ok(());
    };
    if ch
        .get("owner")
        .and_then(Value::as_str)
        .is_some_and(|o| o != me)
    {
        return Ok(());
    }
    let rev = ch.get("rev").and_then(Value::as_i64).unwrap_or(0);
    let deleted = ch.get("deleted").and_then(Value::as_bool) == Some(true);
    let data = ch.get("data").filter(|d| d.is_object()).cloned();
    let pending = waiting(k).contains(&id);
    let here = k.store.get(COLLECTION, &id).map_err(|e| e.to_string())?;
    let now = phone.now();
    if id == SETTINGS {
        let Some(d) = data.filter(|_| !deleted) else {
            return Ok(());
        };
        let changed = d.get("changed").and_then(Value::as_i64).unwrap_or(0);
        // newer than this phone's, or this phone has chosen nothing yet (a new phone)
        if changed > k.state.settings_changed {
            if let Some(s) = d.get("settings") {
                crate::data::take_settings(k, s);
            }
            k.state.settings_changed = changed;
            k.store
                .take_in(&TakenIn {
                    collection: COLLECTION.into(),
                    id,
                    rev,
                    deleted: false,
                    deleted_at: None,
                    waiting: false,
                    data: d,
                })
                .map_err(|e| e.to_string())?;
        } else if let Some(s) = here {
            k.store
                .take_in(&TakenIn {
                    collection: COLLECTION.into(),
                    id,
                    rev,
                    deleted: false,
                    deleted_at: None,
                    waiting: pending,
                    data: s.data,
                })
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if deleted {
        // deleted on another device: off this phone too, unless it changed here since
        if here.is_some() && !pending {
            k.store.forget(COLLECTION, &id).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if pending && here.as_ref().is_some_and(|h| h.deleted) {
        // deleted here and not told the server yet: that goes next
        return Ok(());
    }
    if here.as_ref().is_some_and(|h| h.rev >= rev && !h.deleted) {
        return Ok(());
    }
    let Some(d) = data else { return Ok(()) };
    let Some(tid) = thing_id(&id).map(str::to_string) else {
        return Ok(());
    };
    let mut theirs = Thing::from_json(&d, now);
    theirs.id = tid.clone();
    let mine = k.thing(&tid, now);
    let mine_newer = pending && mine.as_ref().is_some_and(|m| m.updated > theirs.updated);
    let next = sync::arriving(mine.as_ref(), &theirs, pending);
    k.keep_notes(&next.links);
    k.store
        .take_in(&TakenIn {
            collection: COLLECTION.into(),
            id,
            rev,
            deleted: false,
            deleted_at: None,
            waiting: mine_newer,
            data: next.data(),
        })
        .map_err(|e| e.to_string())?;
    let _ = k.save_state();
    Ok(())
}

/// The words for a refused change.
fn refused(r: &Value) -> String {
    match r.get("error").and_then(Value::as_str).unwrap_or("") {
        "full" => w("pt_sync_full"),
        "too-big" => w("pt_sync_too_big"),
        _ => w("pt_sync_refused"),
    }
}

/// One round: what changed on the other devices comes down, then what changed here goes up. Returns the problem in
/// words, if any. `things` and `settings`: what this app sends (What this app sends).
pub fn round(
    k: &mut Kept,
    phone: &dyn Phone,
    server: &dyn Server,
    things: bool,
    settings: bool,
) -> Result<(), String> {
    if !server.keeps_price_tracker() {
        return Err(w("pt_sync_needs_server"));
    }
    let Some(me) = server.person() else {
        return Ok(());
    };
    // what changed on the other devices
    for _ in 0..MAX_PAGES {
        let since = k.state.since;
        let answer = server.call(
            "GET",
            &format!("/api/v1/sync?c={COLLECTION}&since={since}&limit=500"),
            None,
        )?;
        for ch in answer
            .get("changes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let is_settings = ch
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|i| i.ends_with(".settings"));
            if (is_settings && !settings) || (!is_settings && !things) {
                continue;
            }
            take(k, phone, &me, &ch)?;
        }
        let until = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
        k.state.since = until;
        let _ = k.save_state();
        if !(answer.get("more").and_then(Value::as_bool) == Some(true) && until > since) {
            break;
        }
    }
    // what changed here
    let pending = k.store.pending(COLLECTION).map_err(|e| e.to_string())?;
    let mut problem: Option<String> = None;
    let send: Vec<_> = pending
        .into_iter()
        .filter(|p| {
            if p.change.id == SETTINGS {
                settings
            } else {
                things
            }
        })
        .collect();
    for batch in send.chunks(BATCH) {
        let changes: Vec<Value> = batch
            .iter()
            .map(|p| {
                let c = &p.change;
                let mut o = json!({
                    "c": COLLECTION,
                    "id": server_id(&me, &c.id),
                    "base": c.base.unwrap_or(0),
                    "share": "private",
                    "deleted": c.deleted,
                });
                if !c.deleted {
                    if let (Some(d), Value::Object(m)) = (c.data.clone(), &mut o) {
                        m.insert("data".into(), d);
                    }
                }
                o
            })
            .collect();
        let answer = server.call(
            "POST",
            "/api/v1/sync",
            Some(&json!({"lastWins": true, "changes": changes})),
        )?;
        let results = answer
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (p, r) in batch.iter().zip(results.iter()) {
            if r.get("ok").and_then(Value::as_bool) == Some(true) {
                let rev = r.get("rev").and_then(Value::as_i64).unwrap_or(0);
                k.store
                    .sent(COLLECTION, &p.change.id, rev, p.mark)
                    .map_err(|e| e.to_string())?;
                if p.change.deleted
                    && !k
                        .store
                        .get(COLLECTION, &p.change.id)
                        .ok()
                        .flatten()
                        .is_some_and(|s| s.deleted_at.is_some())
                {
                    // a delete only waiting to be told (0.1.0's list): nothing left to keep
                    let _ = k.store.forget(COLLECTION, &p.change.id);
                }
            } else if problem.is_none() {
                let name = p
                    .change
                    .data
                    .as_ref()
                    .and_then(|d| d.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                problem = Some(if name.is_empty() {
                    refused(r)
                } else {
                    fill("pt_sync_named", &[&name, &refused(r)])
                });
            }
        }
    }
    phone.widgets_changed();
    problem.map_or(Ok(()), Err)
}

/// After leaving the server: everything stays on this phone, and would go up afresh to another server.
pub fn left(k: &mut Kept) {
    let _ = k.store.send_all_again(COLLECTION);
    k.state.since = 0;
    let _ = k.save_state();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use pricetracker::model::{Alerts, Link, Point};
    use std::cell::RefCell;

    struct Fake {
        down: Value,
        sent: RefCell<Vec<Value>>,
        keeps: bool,
    }

    impl Server for Fake {
        fn call(&self, method: &str, _path: &str, body: Option<&Value>) -> Result<Value, String> {
            if method == "GET" {
                return Ok(self.down.clone());
            }
            let b = body.cloned().unwrap_or(Value::Null);
            let n = b["changes"].as_array().map_or(0, Vec::len);
            self.sent.borrow_mut().push(b);
            Ok(
                json!({"results": (0..n).map(|i| json!({"ok": true, "rev": 100 + i})).collect::<Vec<_>>()}),
            )
        }
        fn person(&self) -> Option<String> {
            Some("p1".into())
        }
        fn keeps_price_tracker(&self) -> bool {
            self.keeps
        }
    }

    fn thing(name: &str, prices: &[(i64, i64)], updated: i64) -> Thing {
        let mut t = Thing::new(1, Alerts::default());
        t.id = "0b6b1c8e-1f2a-4c3d-9e8f-123456789abc".into();
        t.name = name.into();
        let mut l = Link::new("https://www.jbhifi.com.au/x");
        l.id = "l1".into();
        l.history = prices
            .iter()
            .map(|(at, price)| Point {
                at: *at,
                price: *price,
            })
            .collect();
        l.price = prices.last().map(|p| p.1);
        t.links.push(l);
        t.updated = updated;
        t
    }

    #[test]
    fn down_then_up_with_histories_kept() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let phone = FakePhone::new(dir.path(), 50);
        let mine = thing("Laptop", &[(1, 10_000), (5, 9_000)], 10);
        k.put(&mine, 10).unwrap();
        let theirs = thing("Slim 7", &[(1, 10_000), (6, 8_000)], 20);
        let fake = Fake {
            down: json!({"changes": [
                {"c": "pricetracker", "id": format!("p1.t-{}", theirs.id), "rev": 7, "owner": "p1", "data": theirs.data()},
                {"c": "pricetracker", "id": "p1.settings", "rev": 8, "owner": "p1", "data": {"kind": "settings", "changed": 30, "settings": {"tracker_prefs": {"every_hours": 12}}}},
                {"c": "pricetracker", "id": "p2.t-x", "rev": 9, "owner": "p2", "data": {"name": "not mine"}}
            ], "until": 9}),
            sent: RefCell::new(Vec::new()),
            keeps: true,
        };
        round(&mut k, &phone, &fake, true, true).unwrap();
        let got = k.thing(&mine.id, 50).unwrap();
        assert_eq!(got.name, "Slim 7");
        assert_eq!(got.links[0].history.len(), 3);
        assert_eq!(k.state.prefs.every_hours(), 12);
        assert_eq!(k.state.since, 9);
        // ours was older: it took theirs and is waiting for nothing; nothing of it goes up
        let sent = fake.sent.borrow();
        assert!(sent.iter().all(|b| b["changes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["id"] != format!("p1.t-{}", mine.id))));
    }

    #[test]
    fn what_goes_up_and_an_old_server() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let phone = FakePhone::new(dir.path(), 50);
        let t = thing("Laptop", &[(1, 10_000)], 10);
        k.put(&t, 10).unwrap();
        let old = Fake {
            down: json!({}),
            sent: RefCell::new(Vec::new()),
            keeps: false,
        };
        assert_eq!(
            round(&mut k, &phone, &old, true, true),
            Err(w("pt_sync_needs_server"))
        );
        let fake = Fake {
            down: json!({"changes": [], "until": 0}),
            sent: RefCell::new(Vec::new()),
            keeps: true,
        };
        round(&mut k, &phone, &fake, true, true).unwrap();
        let sent = fake.sent.borrow();
        let c = &sent[0]["changes"][0];
        assert_eq!(c["id"], format!("p1.t-{}", t.id));
        assert_eq!(c["share"], "private");
        assert_eq!(c["data"]["kind"], "thing");
        assert!(c["data"]["links"][0].get("checked").is_none());
        assert_eq!(sent[0]["lastWins"], true);
        assert!(k.store.pending(COLLECTION).unwrap().is_empty());
        assert!(hello_has(&json!({"features": ["pricetracker"]})));
        assert!(!hello_has(&json!({"features": []})));
    }
}
