//! Other ways to sync (0.1.0's `TrackerPhoneSync`): Sync with another device (paired by QR code, over the Wi-Fi) and
//! Sync through a folder, through Plenty Core's runner (`plenty_sync::phone::runner`). The collection is
//! `pricetracker`: each thing under its own id, in [`Thing::data`]'s shape, and the settings copy under `settings`
//! (`{"kind": "settings", "changed": …, "settings": …}`), the same ids and shapes 0.1.0 used, so a phone still on
//! 0.1.0 and this one keep syncing both ways. The newer change wins, both devices' price histories are kept, and
//! what arrives goes on to Plenty Connect too when the phone is joined. Pictures stay on each phone (as in 0.1.0).

use std::sync::{Mutex, MutexGuard};

use plenty_sync::phone::core::{Records, Store as SyncStore};
use pricetracker::model::Thing;
use pricetracker::sync::SETTINGS;
use pricetracker::COLLECTION;
use serde_json::{Map, Value};

use crate::keep::Kept;
use crate::phone::Phone;

/// The app's key for pairing (the same as its Plenty Connect app).
pub const APP: &str = crate::APP;
/// The background job that syncs with your other devices and the folder.
pub const JOB: &str = "other_sync";
/// How often the background sync runs, in minutes (paired devices meet at the same whole interval on the clock).
pub const EVERY: i64 = 15;

/// Price Tracker's records, as the runner sees them.
pub struct Things<'a> {
    kept: &'a Mutex<Kept>,
    now: i64,
    changed: Mutex<bool>,
}

impl<'a> Things<'a> {
    /// The records now.
    pub fn new(kept: &'a Mutex<Kept>, now: i64) -> Things<'a> {
        Things {
            kept,
            now,
            changed: Mutex::new(false),
        }
    }

    fn k(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn mark(&self) {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Whether anything here changed.
    pub fn did_change(&self) -> bool {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The settings copy as other devices get it.
fn settings_record(k: &Kept) -> Map<String, Value> {
    let data = k
        .store
        .get(COLLECTION, SETTINGS)
        .ok()
        .flatten()
        .filter(|s| !s.deleted)
        .map(|s| s.data)
        .unwrap_or_else(|| {
            pricetracker::data::settings_record(
                k.state.settings_changed,
                crate::data::settings_json(k),
            )
        });
    match data {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

impl SyncStore for Things<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        if collection != COLLECTION {
            return Ok(Vec::new());
        }
        // What this app sends is honoured here too, as by Plenty Connect (Standard §8.3; it sent everything before)
        let k = self.k();
        let mut out: Records = if k.state.sends("things") {
            k.things(self.now)
                .into_iter()
                .filter_map(|t| match t.data() {
                    Value::Object(m) => Some((t.id.clone(), m)),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        if k.state.sends("settings") {
            out.push((SETTINGS.to_string(), settings_record(&k)));
        }
        Ok(out)
    }

    fn shared_id_of(&self, _c: &str, local: &str, _data: &Map<String, Value>) -> Option<String> {
        Some(local.to_string())
    }

    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        if collection != COLLECTION {
            return Ok(None);
        }
        let now = self.now;
        let mut k = self.k();
        let is_settings = data.get("kind").and_then(Value::as_str) == Some("settings");
        // a kind this phone doesn't send isn't taken either, as with Plenty Connect
        if !k
            .state
            .sends(if is_settings { "settings" } else { "things" })
        {
            return Ok(None);
        }
        if is_settings {
            let changed = data.get("changed").and_then(Value::as_i64).unwrap_or(0);
            if changed > k.state.settings_changed {
                if let Some(s) = data.get("settings") {
                    crate::data::take_settings(&mut k, s);
                }
                // kept as theirs, and on to Plenty Connect from here too
                let json = crate::data::settings_json(&k);
                k.settings_changed(json, changed).map_err(|p| p.0)?;
                self.mark();
            }
            return Ok(Some(SETTINGS.to_string()));
        }
        let mut theirs = Thing::from_json(&Value::Object(data.clone()), now);
        let id = match local {
            Some(l) => l.to_string(),
            None => theirs.id.clone(),
        };
        if !pricetracker::ids::is_id(&id)
            || (theirs.name.trim().is_empty() && theirs.links.is_empty())
        {
            return Ok(None);
        }
        theirs.id = id.clone();
        let next = match k.thing(&id, now) {
            Some(here) => here.take_in(&theirs),
            None => theirs,
        };
        if k.put(&next, now).map_err(|p| p.0)? {
            self.mark();
        }
        Ok(Some(id))
    }

    fn delete(&self, collection: &str, local: &str) -> Result<(), String> {
        if collection != COLLECTION || local == SETTINGS {
            return Ok(());
        }
        let mut k = self.k();
        if !k.state.sends("things") {
            return Ok(());
        }
        if k.thing(local, self.now).is_some() {
            k.bin(local, self.now).map_err(|p| p.0)?;
            self.mark();
        }
        Ok(())
    }
}

/// One sync with your other devices and the folder (Plenty Core's runner), away from the screen. `open_folder` opens
/// the folder picked; `backup_password` is the backups' password (a folder locked with it).
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    phone: &dyn Phone,
    kept: &Mutex<Kept>,
    keep: &plenty_sync::phone::keep::Keep,
    nearby: &dyn plenty_sync::phone::runner::Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn plenty_sync::phone::folder::Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    use plenty_sync::phone::runner::{self, App};
    let now = phone.now();
    let store = Things::new(kept, now);
    let app = App {
        app: APP,
        name,
        collections: vec![COLLECTION.to_string()],
        store: &store,
        phone: true,
        folder: true,
        files: false,
    };
    let clock = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(now))
            .unwrap_or(now)
    };
    let ran = runner::run(
        keep,
        &app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        &clock,
    );
    if ran.changed > 0 || store.did_change() {
        phone.widgets_changed();
    }
    phone.log(&format!("other sync: {} changed", ran.changed));
    ran
}

/// When the next background sync runs (in seconds): the next whole interval on the clock, so paired devices meet.
pub fn next_in(now: i64) -> i64 {
    plenty_sync::phone::runner::delay_to_slot(now, EVERY) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_model::source::SyncSource;
    use pricetracker::model::{Alerts, Link, Point};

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
    fn what_this_app_sends_is_honoured_between_devices() {
        let (ad, bd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut a = Kept::open(ad.path()).unwrap();
        a.put(&thing("Laptop", &[(1, 10_000)], 10), 10).unwrap();
        a.state.set_sends("settings", false);
        let a = Mutex::new(a);
        let all = Things::new(&a, 50).records(COLLECTION).unwrap();
        assert_eq!(all.len(), 1, "the thing only: settings aren't sent");
        a.lock().unwrap().state.set_sends("things", false);
        assert!(Things::new(&a, 50).records(COLLECTION).unwrap().is_empty());
        // and a kind this phone doesn't send isn't taken in either
        let mut b = Kept::open(bd.path()).unwrap();
        b.state.set_sends("things", false);
        let b = Mutex::new(b);
        let t = thing("Kettle", &[(1, 5_000)], 10);
        let data = match t.data() {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        assert_eq!(
            Things::new(&b, 50)
                .write(COLLECTION, Some(t.id.as_str()), &data)
                .unwrap(),
            None
        );
        assert!(b.lock().unwrap().thing(&t.id, 50).is_none());
    }

    #[test]
    fn things_and_settings_go_to_the_other_device_and_back() {
        let (ad, bd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut a = Kept::open(ad.path()).unwrap();
        let mine = thing("Laptop", &[(1, 10_000), (5, 9_000)], 10);
        a.put(&mine, 10).unwrap();
        assert!(a.state.prefs.set("every_hours", serde_json::json!(12)));
        let json = crate::data::settings_json(&a);
        a.settings_changed(json, 20).unwrap();
        let a = Mutex::new(a);
        let mut b = Kept::open(bd.path()).unwrap();
        // the other device has the same thing, older, with a price of its own
        b.put(&thing("Laptop", &[(1, 10_000), (6, 8_000)], 5), 5)
            .unwrap();
        let b = Mutex::new(b);
        let ra = Things::new(&a, 50);
        let rb = Things::new(&b, 50);
        let all = ra.records(COLLECTION).unwrap();
        assert_eq!(all.len(), 2, "the thing and the settings copy");
        for (id, data) in &all {
            assert!(ra.include(COLLECTION, id, data));
            assert_eq!(
                ra.shared_id_of(COLLECTION, id, data).as_deref(),
                Some(id.as_str())
            );
            assert_eq!(
                rb.write(COLLECTION, Some(id.as_str()), data)
                    .unwrap()
                    .as_deref(),
                Some(id.as_str())
            );
        }
        assert!(rb.did_change());
        {
            let k = b.lock().unwrap();
            let got = k.thing(&mine.id, 50).unwrap();
            assert_eq!(got.links[0].history.len(), 3, "both histories kept");
            assert_eq!(k.state.prefs.every_hours(), 12);
            assert_eq!(k.state.settings_changed, 20);
            // on to Plenty Connect from there too
            assert!(!k.store.pending(COLLECTION).unwrap().is_empty());
        }
        // an older settings copy changes nothing
        let mut old = settings_record(&b.lock().unwrap());
        old.insert("changed".into(), Value::from(3));
        let rb2 = Things::new(&b, 60);
        rb2.write(COLLECTION, Some(SETTINGS), &old).unwrap();
        assert!(!rb2.did_change());
        // rubbish isn't kept
        let mut bad = Map::new();
        bad.insert("kind".into(), Value::from("thing"));
        assert_eq!(rb2.write(COLLECTION, Some("x"), &bad).unwrap(), None);
        assert_eq!(rb2.write("other", None, &bad).unwrap(), None);
        // deleted on the other device: into the bin here
        rb2.delete(COLLECTION, &mine.id).unwrap();
        rb2.delete(COLLECTION, SETTINGS).unwrap();
        let k = b.lock().unwrap();
        assert!(k.things(70).is_empty());
        assert_eq!(k.binned(70).len(), 1);
        assert!(next_in(0) >= 0);
        drop(k);
    }
}
