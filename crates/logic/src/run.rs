//! A check of the prices (0.1.0's `Checks.run` and `Notify`): every shop being watched (or one thing's), the ones
//! waiting longest first, within a time limit; each result kept on its link; then what's worth telling, as
//! notifications (in quiet time without a sound). The network is never read while what's kept is locked.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use pricetracker::decide::{self, Told, Why};
use pricetracker::model::Thing;
use pricetracker::reading::{Problem, Reading};
use pricetracker::{checks, sync};

use crate::keep::Kept;
use crate::phone::{tz, Net, Notice, Phone};
use crate::{count, read, views};

static RUNNING: AtomicBool = AtomicBool::new(false);

/// The channels, with 0.1.0's ids (so the person's Android choices carry over): (id, name, what it's for, loud).
pub const CHANNELS: [(&str, &str, &str, bool); 3] = [
    (
        "prices",
        "pt_channel_prices",
        "pt_channel_prices_desc",
        true,
    ),
    (
        "prices_quiet",
        "pt_channel_quiet",
        "pt_channel_quiet_desc",
        false,
    ),
    (
        "problems",
        "pt_channel_problems",
        "pt_channel_problems_desc",
        false,
    ),
];

/// The background job that checks prices (every hour; it does nothing until the hour has come).
pub const JOB: &str = "prices";

/// Whether a check is going.
pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// What to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Every link, however recently it was checked (Check prices now).
    pub force: bool,
    /// One thing only.
    pub only: Option<String>,
    /// How long it may run (ms).
    pub budget: i64,
    /// Tell the person what it found.
    pub notify: bool,
}

impl Options {
    /// The check in the background.
    pub fn background() -> Options {
        Options {
            force: false,
            only: None,
            budget: checks::BACKGROUND_BUDGET,
            notify: true,
        }
    }

    /// Check prices now (everything, or one thing).
    pub fn asked(only: Option<&str>) -> Options {
        Options {
            force: true,
            only: only.map(str::to_string),
            budget: checks::ASKED_BUDGET,
            notify: false,
        }
    }
}

fn lock(k: &Mutex<Kept>) -> std::sync::MutexGuard<'_, Kept> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

/// Puts one check's result on its link. Only a real change is sent to the other devices.
pub fn take(k: &mut Kept, thing_id: &str, link_id: &str, r: &Result<Reading, Problem>, now: i64) {
    let Some(t) = k.thing(thing_id, now) else {
        return;
    };
    let Some(old) = t.links.iter().find(|l| l.id == link_id).cloned() else {
        return;
    };
    let new = match r {
        Ok(reading) => old.read(reading, now),
        Err(p) => old.failed(*p, now),
    };
    let worth = sync::worth_sending(&old, &new);
    let image = r.as_ref().ok().map(|x| x.image.clone()).unwrap_or_default();
    let _ = k.change(thing_id, now, worth, |x| {
        if let Some(l) = x.links.iter_mut().find(|l| l.id == link_id) {
            *l = new.clone();
        }
        if x.image.is_empty() {
            x.image = image;
        }
    });
}

/// Checks prices. Returns false when it ran out of time or the phone went offline (the rest are still due), or
/// another check was going. Never on the screen's thread.
pub fn check(
    k: &Mutex<Kept>,
    net: &dyn Net,
    phone: &dyn Phone,
    o: &Options,
    stopped: &dyn Fn() -> bool,
    progress: &dyn Fn(usize, usize),
) -> bool {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let start = phone.now();
    let (todo, before, say) = {
        let g = lock(k);
        let things = g.things(start);
        let every = g.state.prefs.every_hours();
        let urls: BTreeMap<String, String> = things
            .iter()
            .flat_map(|t| t.links.iter().map(|l| (l.id.clone(), l.url.clone())))
            .collect();
        let todo: Vec<(String, String, String)> =
            checks::due(&things, o.force, o.only.as_deref(), every, start)
                .into_iter()
                .filter_map(|(t, l)| {
                    let url = urls.get(&l)?.clone();
                    g.state.shop_on(&url).then_some((t, l, url))
                })
                .collect();
        let ids: Vec<&String> = todo.iter().map(|x| &x.0).collect();
        let before: BTreeMap<String, Thing> = things
            .iter()
            .filter(|t| ids.contains(&&t.id))
            .map(|t| (t.id.clone(), t.clone()))
            .collect();
        (todo, before, g.state.prefs.on("say_unreadable"))
    };
    let mut finished = true;
    for (n, (tid, lid, url)) in todo.iter().enumerate() {
        if stopped() || phone.now() - start > o.budget {
            finished = false;
            break;
        }
        progress(n, todo.len());
        let r = read::read(net, url, true);
        take(&mut lock(k), tid, lid, &r, phone.now());
        if r == Err(Problem::Offline) && n == 0 {
            finished = false;
            break;
        }
    }
    pictures(k, net, phone, before.keys());
    let now = phone.now();
    let told: Vec<Told> = {
        let mut g = lock(k);
        if o.only.is_none() && finished {
            g.state.last_check = now;
            let _ = g.save_state();
        }
        before
            .values()
            .filter_map(|b| decide::about(b, &g.thing(&b.id, now)?, say))
            .collect()
    };
    if o.notify {
        let g = lock(k);
        notify(&g, phone, &told);
    }
    phone.widgets_changed();
    RUNNING.store(false, Ordering::SeqCst);
    finished
}

/// Fetches the pictures of these things that have one at the shop and none here (when pictures are on).
pub fn pictures<'a>(
    k: &Mutex<Kept>,
    net: &dyn Net,
    phone: &dyn Phone,
    ids: impl Iterator<Item = &'a String>,
) {
    let now = phone.now();
    for id in ids {
        let want = {
            let g = lock(k);
            if !g.state.pictures_on || g.state.pictures.contains_key(id) {
                None
            } else {
                g.thing(id, now).map(|t| t.image).filter(|i| !i.is_empty())
            }
        };
        if let Some(url) = want {
            if let Some(bytes) = read::picture(net, &url) {
                let _ = lock(k).keep_picture(id, &bytes);
            }
        }
    }
}

/// A stable notification number for a thing.
pub fn note_id(thing_id: &str) -> i32 {
    let mut h: u32 = 2_166_136_261;
    for b in thing_id.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    (h & 0x7FFF_FFFF) as i32 | 0x100
}

/// Tells the person what a check found: one notification each, or all in one (when they asked, or there are more
/// than four). In quiet time they come without a sound.
pub fn notify(k: &Kept, phone: &dyn Phone, told: &[Told]) {
    if told.is_empty() || !phone.notifications_allowed() {
        return;
    }
    let p = &k.state.prefs;
    let hour = jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| i64::from(t.to_zoned(tz(phone)).hour()))
        .unwrap_or(12);
    let channel = if p.is_quiet(hour) {
        "prices_quiet"
    } else {
        "prices"
    };
    let price = |c: i64, cur: &str| views::price(k, c, cur);
    if decide::together(told.len(), p.on("together")) {
        let lines: Vec<String> = told
            .iter()
            .take(7)
            .map(|t| {
                let (a, b) = decide::words(t, &price);
                format!("{a}. {b}")
            })
            .collect();
        phone.show(&Notice {
            id: 1,
            channel: channel.into(),
            title: count("pt_changes", told.len() as i64),
            text: lines.join("\n"),
            open: String::new(),
        });
        return;
    }
    for t in told {
        let (title, text) = decide::words(t, &price);
        let ch = if t.why == [Why::Unreadable] {
            "problems"
        } else {
            channel
        };
        phone.show(&Notice {
            id: note_id(&t.thing.id),
            channel: ch.into(),
            title,
            text,
            open: t.thing.id.clone(),
        });
    }
}

/// Whether the background check should run now: checks are on, Wi-Fi when only on Wi-Fi, and the hour has come
/// since the last full check.
pub fn due_now(k: &Kept, phone: &dyn Phone, net: &dyn Net) -> bool {
    let p = &k.state.prefs;
    let every = p.every_hours();
    if every == 0 || (p.on("wifi_only") && !net.on_wifi()) {
        return false;
    }
    let now = phone.now();
    let Ok(ts) = jiff::Timestamp::from_millisecond(now) else {
        return false;
    };
    let zoned = ts.to_zoned(tz(phone));
    let hour = i8::try_from(p.check_hour()).unwrap_or(7);
    let today = zoned
        .date()
        .at(hour, 0, 0, 0)
        .to_zoned(tz(phone))
        .map(|z| z.timestamp().as_millisecond())
        .unwrap_or(now);
    checks::due_now(
        k.state.last_check,
        every,
        checks::latest_slot(today, every, now),
        now,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{FakeNet, FakePhone};
    use pricetracker::model::{Alerts, Link};

    static SERIAL: Mutex<()> = Mutex::new(());

    const PAGE: &str = r#"<script type="application/ld+json">{"@type":"Product","name":"Kettle","offers":{"price":"%P","priceCurrency":"AUD"}}</script>"#;

    fn kept_with(dir: &std::path::Path, url: &str) -> (Mutex<Kept>, String) {
        let mut k = Kept::open(dir).unwrap();
        let mut t = Thing::new(1, Alerts::default());
        t.name = "Kettle".into();
        let mut l = Link::new(url);
        l.price = Some(10_000);
        l.history = vec![pricetracker::model::Point {
            at: 1,
            price: 10_000,
        }];
        t.links.push(l);
        k.put(&t, 1).unwrap();
        (Mutex::new(k), t.id)
    }

    #[test]
    fn a_check_reads_keeps_and_tells() {
        let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (k, id) = kept_with(dir.path(), "https://www.bigw.com.au/k");
        let net =
            FakeNet::default().page("https://www.bigw.com.au/k", &PAGE.replace("%P", "80.00"));
        let phone = FakePhone::new(dir.path(), 100 * pricetracker::DAY);
        assert!(check(
            &k,
            &net,
            &phone,
            &Options::background(),
            &|| false,
            &|_, _| {}
        ));
        let t = lock(&k).thing(&id, phone.now).unwrap();
        assert_eq!(t.links[0].price, Some(8_000));
        assert_eq!(t.updated, phone.now);
        let shown = phone.shown.borrow();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].open, id);
        assert!(
            shown[0].title.starts_with("Kettle: $80 at Big W"),
            "{}",
            shown[0].title
        );
        assert_eq!(lock(&k).state.last_check, phone.now);
    }

    #[test]
    fn nothing_new_sends_nothing_and_a_shop_turned_off_isnt_checked() {
        let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (k, id) = kept_with(dir.path(), "https://www.bigw.com.au/k");
        let net = FakeNet::default().page("https://www.bigw.com.au/k", &PAGE.replace("%P", "100"));
        let phone = FakePhone::new(dir.path(), 100 * pricetracker::DAY);
        check(
            &k,
            &net,
            &phone,
            &Options::asked(None),
            &|| false,
            &|_, _| {},
        );
        let t = lock(&k).thing(&id, phone.now).unwrap();
        assert_eq!(t.updated, 1);
        assert_eq!(t.links[0].notes.checked, phone.now);
        lock(&k).state.shops_off.push("bigw.com.au".into());
        let later = FakePhone::new(dir.path(), 200 * pricetracker::DAY);
        check(
            &k,
            &net,
            &later,
            &Options::asked(None),
            &|| false,
            &|_, _| {},
        );
        assert_eq!(
            lock(&k).thing(&id, later.now).unwrap().links[0]
                .notes
                .checked,
            phone.now
        );
    }

    #[test]
    fn notification_numbers_are_steady() {
        assert_eq!(note_id("abc"), note_id("abc"));
        assert_ne!(note_id("abc"), note_id("abd"));
        assert!(note_id("x") > 1);
    }
}
