//! Your data and backups (0.1.0's `TrackerData` and `TrackerBackup`): the app's own file of everything being
//! watched and the archive with every price, Restore (adds, never writes over), the spreadsheet of every price, a
//! backup a day kept 7 (family answer 20), and the settings as the Kotlin settings file writes them, for settings
//! files, Transfer and Plenty Connect's settings copy. With a backup password (Settings › Backups, 0.1.0's
//! `PlentyBackupLock`), each backup is locked with it as it's written, and a locked file asks for it on Restore.

use plenty_backup::csv;
use plenty_ui::settings::Value as SValue;
use plenty_ui::shared::Shared;
use pricetracker::data::{self as file, Restore};
use pricetracker::settings::FILE;
use serde_json::{json, Map, Value};

use crate::keep::{Kept, Problem};
use crate::phone::{tz, Phone};
use crate::w;

/// Backups kept (family answer 20: one a day, keep 7).
pub const KEEP_BACKUPS: usize = 7;

/// A moment as files are named: `2026-12-17-0700`.
pub fn stamp(phone: &dyn Phone) -> String {
    jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| t.to_zoned(tz(phone)).strftime("%Y-%m-%d-%H%M").to_string())
        .unwrap_or_else(|_| "0000-00-00-0000".into())
}

/// How long a thing waits in the bin.
const BIN_MS: i64 = 30 * 86_400_000;

/// The app's own file: everything being watched and the archive, with every price, and the bin as `bin`
/// (`{"at": when it was binned, "thing": …}` each), which 0.1.0 passes over.
pub fn export(k: &Kept, phone: &dyn Phone) -> (String, Vec<u8>) {
    let now = phone.now();
    let mut v = file::file_json(&k.things(now));
    let bin: Vec<Value> = k
        .binned(now)
        .iter()
        .map(|(t, at)| json!({"at": at, "thing": t.data()}))
        .collect();
    if let (Value::Object(o), false) = (&mut v, bin.is_empty()) {
        o.insert("bin".into(), Value::Array(bin));
    }
    let text = serde_json::to_string_pretty(&v).unwrap_or_default();
    (file::file_name(&stamp(phone), "json"), text.into_bytes())
}

/// Restore: adds what's in a Price Tracker file; a thing already here gets the file's price history; nothing is
/// written over, and a thing waiting in this phone's bin stays there. The file's bin goes back in the bin with the
/// time each was binned (not a thing that's here already, nor one that has waited 30 days). Returns what to say.
pub fn restore(k: &mut Kept, phone: &dyn Phone, bytes: &[u8]) -> Result<String, String> {
    let now = phone.now();
    let text = String::from_utf8_lossy(bytes);
    let things = file::parse(&text, now).ok_or_else(|| w("pt_not_backup"))?;
    let mut added = 0;
    for t in things {
        if k.in_bin(&t.id) {
            continue;
        }
        match file::restore(&t, k.thing(&t.id, now).as_ref()) {
            Restore::Add(x) => {
                k.put(&x, now).map_err(|p| p.0)?;
                added += 1;
            }
            Restore::Merge(x) => {
                k.put(&x, now).map_err(|p| p.0)?;
            }
            Restore::Skip => {}
        }
    }
    let bin = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|v| v.get("bin").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    for b in bin.iter().take(file::MAX_THINGS) {
        let at = b.get("at").and_then(Value::as_i64).unwrap_or(0);
        let Some(data) = b.get("thing").filter(|t| t.is_object()) else {
            continue;
        };
        let t = pricetracker::model::Thing::from_json(data, now);
        if at <= 0 || now - at >= BIN_MS || matches!(file::restore(&t, None), Restore::Skip) {
            continue;
        }
        k.into_bin(&t, at, now).map_err(|p| p.0)?;
    }
    Ok(file::added_words(added))
}

/// Your data › Transfer between devices › What's stored: how much the app keeps here (things, prices, the bin) and
/// how much room its own private folder takes.
pub fn whats_stored(k: &Kept, phone: &dyn Phone) -> String {
    let now = phone.now();
    let things = k.things(now);
    let watching = things.iter().filter(|t| t.watching()).count();
    let prices: usize = things
        .iter()
        .flat_map(|t| t.links.iter())
        .map(|l| l.history.len())
        .sum();
    let room = phone
        .app_dir()
        .or_else(|| phone.data_dir())
        .map(|d| folder_size(&d))
        .unwrap_or(0);
    format!(
        "{}\n\n{}",
        w("plenty_stored_intro"),
        crate::fill(
            "pt_stored_lines",
            &[
                &watching.to_string(),
                &(things.len() - watching).to_string(),
                &k.binned(now).len().to_string(),
                &prices.to_string(),
                &size_words(room),
            ],
        )
    )
}

/// The bytes in a folder and everything in it (links not followed).
fn folder_size(dir: &std::path::Path) -> u64 {
    let Ok(list) = std::fs::read_dir(dir) else {
        return 0;
    };
    list.flatten()
        .map(|e| match std::fs::symlink_metadata(e.path()) {
            Ok(m) if m.is_dir() => folder_size(&e.path()),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

/// "820 KB", "1.4 MB".
fn size_words(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{} KB", kb.ceil() as u64)
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// The spreadsheet of every price change at every shop (`.csv`), each cell guarded.
pub fn spreadsheet(k: &Kept, phone: &dyn Phone) -> (String, Vec<u8>) {
    let zone = tz(phone);
    let date = |at: i64| {
        jiff::Timestamp::from_millisecond(at)
            .map(|t| {
                t.to_zoned(zone.clone())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default()
    };
    let mut out = csv::line(&file::CSV_HEAD, csv::Quote::WhenNeeded);
    for row in file::csv_rows(&k.things(phone.now()), &date) {
        out.push_str(&csv::line(&row, csv::Quote::WhenNeeded));
    }
    (file::file_name(&stamp(phone), "csv"), out.into_bytes())
}

/// A backup's bytes and name.
pub fn backup(k: &Kept, phone: &dyn Phone) -> (String, Vec<u8>) {
    export(k, phone)
}

/// Whether the daily backup is due (a day since the last, less a few hours' slack).
pub fn backup_due(last: i64, now: i64) -> bool {
    now - last > 20 * pricetracker::HOUR
}

/// A backup's bytes, locked with the backup password when there is one (the same locked file as 0.1.0's
/// `PlentyProtect`). A backup that should be locked and can't be is never written unlocked.
pub fn locked(password: Option<&str>, bytes: Vec<u8>) -> Result<Vec<u8>, Problem> {
    let Some(p) = password.filter(|p| !p.is_empty()) else {
        return Ok(bytes);
    };
    let mut out = Vec::new();
    plenty_backup::schedule::lock(p, &mut bytes.as_slice(), &mut out)
        .map_err(|e| Problem(e.to_string()))?;
    Ok(out)
}

/// Whether a file is locked with a password (a locked backup).
pub fn is_locked(bytes: &[u8]) -> bool {
    plenty_crypto::locked::is_locked(bytes)
}

/// A locked file opened with its password, or what to say.
pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>, String> {
    plenty_crypto::locked::unlock(bytes, password).map_err(|_| w("plenty_protect_wrong"))
}

/// Makes the daily backup into the app's own `backups` folder (the newest 7 kept), locked with the backup password
/// when there is one, and notes when.
pub fn daily_backup(
    k: &mut Kept,
    phone: &dyn Phone,
    password: Option<&str>,
) -> Result<(), Problem> {
    let dir = k.dir().join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| Problem(e.to_string()))?;
    let (name, bytes) = backup(k, phone);
    let bytes = locked(password, bytes)?;
    std::fs::write(dir.join(&name), bytes).map_err(|e| Problem(e.to_string()))?;
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.starts_with(file::FILE_START))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    while names.len() > KEEP_BACKUPS {
        let old = names.remove(0);
        let _ = std::fs::remove_file(dir.join(old));
    }
    k.state.last_backup = phone.now();
    k.save_state()
}

/// The shared settings this phone keeps to itself (never in a settings file or another device's copy).
const HERE_ONLY: [&str; 2] = ["plenty_secure_screen", "plenty_screenshots_asked"];

/// The settings as a settings file (`plenty_settings`) and the settings copy: the shared ones and Price Tracker's.
pub fn settings_json(k: &Kept) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("plenty_settings".into(), json!(1));
    o.insert("app".into(), json!(crate::APP_ID));
    let mut shared = Shared::from_prefs(&k.state.shared).to_prefs();
    for key in HERE_ONLY {
        shared.remove(key);
    }
    o.insert("Prefs".into(), Value::Object(shared));
    o.insert(FILE.into(), Value::Object(k.state.prefs.to_map()));
    o
}

/// Takes settings from a settings file or another device's copy: the shared ones (but this phone's screenshots) and
/// Price Tracker's by 0.1.0's rules. Returns how many.
pub fn take_settings(k: &mut Kept, v: &Value) -> usize {
    let mut n = 0;
    if let Some(p) = v.get("Prefs").and_then(Value::as_object) {
        let mut shared = Shared::from_prefs(&k.state.shared);
        for (key, val) in p {
            if HERE_ONLY.contains(&key.as_str()) {
                continue;
            }
            let value = match val {
                Value::Bool(b) => SValue::Bool(*b),
                Value::Number(x) => SValue::Int(x.as_i64().unwrap_or(0)),
                Value::String(s) => SValue::Text(s.clone()),
                _ => continue,
            };
            if shared.set(key, &value) {
                n += 1;
            }
        }
        k.state.shared = shared.to_prefs();
    }
    if let Some(m) = v.get(FILE).and_then(Value::as_object) {
        n += k.state.prefs.take(m);
    }
    let _ = k.save_state();
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use pricetracker::model::{Alerts, Link, Point, Thing};

    #[test]
    fn sizes_in_words() {
        assert_eq!(size_words(0), "0 KB");
        assert_eq!(size_words(1500), "2 KB");
        assert_eq!(size_words(3 * 1024 * 1024 / 2), "1.5 MB");
    }

    #[test]
    fn a_locked_backup_opens_with_its_password_only() {
        let plain = b"{\"plenty\": 1}".to_vec();
        assert_eq!(locked(None, plain.clone()).unwrap(), plain);
        let shut = locked(Some("correct horse battery"), plain.clone()).unwrap();
        assert!(is_locked(&shut));
        assert!(!is_locked(&plain));
        assert_eq!(unlock(&shut, "correct horse battery").unwrap(), plain);
        assert_eq!(unlock(&shut, "wrong"), Err(w("plenty_protect_wrong")));
    }

    #[test]
    fn the_file_restore_and_the_spreadsheet() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let phone = FakePhone::new(dir.path(), 1_797_458_400_000);
        let mut t = Thing::new(1, Alerts::default());
        t.name = "=Kettle".into();
        let mut l = Link::new("https://www.bigw.com.au/k");
        l.history = vec![Point {
            at: 1_797_458_400_000,
            price: 7_995,
        }];
        l.price = Some(7_995);
        t.links.push(l);
        k.put(&t, 1).unwrap();
        let (name, bytes) = export(&k, &phone);
        assert_eq!(name, "plenty-price-tracker-2026-12-17-0900.json");
        let other = tempfile::tempdir().unwrap();
        let mut k2 = Kept::open(other.path()).unwrap();
        assert_eq!(restore(&mut k2, &phone, &bytes).unwrap(), "Added 1 thing");
        assert_eq!(restore(&mut k2, &phone, &bytes).unwrap(), "Added 0 things");
        assert_eq!(k2.things(1)[0].links[0].history.len(), 1);
        assert_eq!(restore(&mut k2, &phone, b"{}"), Err(w("pt_not_backup")));
        let (csv_name, csv_bytes) = spreadsheet(&k, &phone);
        assert!(csv_name.ends_with(".csv"));
        let text = String::from_utf8(csv_bytes).unwrap();
        assert!(text.starts_with("Thing,Shop,Date,Price,Currency,Link\r\n'=Kettle,Big W,2026-12-17 09:00,79.95,,https://www.bigw.com.au/k\r\n"), "{text}");
    }

    #[test]
    fn the_bin_goes_in_the_backup_and_comes_back_to_the_bin() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let now = 1_797_458_400_000;
        let phone = FakePhone::new(dir.path(), now);
        let make = |name: &str| {
            let mut t = Thing::new(1, Alerts::default());
            t.name = name.into();
            t.links.push(Link::new("https://www.bigw.com.au/k"));
            t
        };
        let kept = make("Kettle");
        let gone = make("Toaster");
        let old = make("Fan");
        for t in [&kept, &gone, &old] {
            k.put(t, 1).unwrap();
        }
        // a backup made while the toaster was still watched
        let (_, before) = export(&k, &phone);
        k.bin(&gone.id, now - 1000).unwrap();
        // one that has waited 30 days doesn't come back
        k.bin(&old.id, now - BIN_MS).unwrap();
        let (_, bytes) = export(&k, &phone);
        let other = tempfile::tempdir().unwrap();
        let mut k2 = Kept::open(other.path()).unwrap();
        assert_eq!(restore(&mut k2, &phone, &bytes).unwrap(), "Added 1 thing");
        let things = k2.things(now);
        assert_eq!(things.len(), 1, "the live one is live");
        assert_eq!(things[0].id, kept.id);
        let bin = k2.binned(now);
        assert_eq!(bin.len(), 1, "the binned one is back in the bin");
        assert_eq!(bin[0].0.id, gone.id);
        assert_eq!(bin[0].1, now - 1000, "with the same time");
        // again: nothing new
        assert_eq!(restore(&mut k2, &phone, &bytes).unwrap(), "Added 0 things");
        assert_eq!(k2.binned(now).len(), 1);
        // a backup holding it live doesn't bring it back while it waits in the bin
        restore(&mut k2, &phone, &before).unwrap();
        assert_eq!(k2.things(now).len(), 2, "the kettle and the fan");
        assert!(k2.in_bin(&gone.id));
        assert!(k2.thing(&gone.id, now).is_none());
        // and it comes back from the bin
        k2.bring_back(&gone.id, now).unwrap();
        assert_eq!(k2.things(now).len(), 3);
    }

    #[test]
    fn settings_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let v = json!({"plenty_settings": 1, "Prefs": {"plenty_bold": true, "plenty_secure_screen": false}, "tracker_prefs": {"every_hours": 168, "check_hour": 99}});
        assert_eq!(take_settings(&mut k, &v), 2);
        assert_eq!(k.state.prefs.every_hours(), 168);
        let out = settings_json(&k);
        assert_eq!(out["tracker_prefs"]["every_hours"], 168);
        assert_eq!(out["tracker_prefs"]["check_hour"], 7);
        assert!(out["Prefs"].get("plenty_secure_screen").is_none());
    }
}
