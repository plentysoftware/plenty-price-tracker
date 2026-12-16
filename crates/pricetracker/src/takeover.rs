//! The takeover of 0.1.0's files (Standard §19.2): read once, never changed, left in place for 30 days.
//!
//! | 0.1.0 | Here |
//! |---|---|
//! | `files/things.json`: a list of every thing, each link with this phone's notes, and `rev` and `dirty` | [`things`] |
//! | `files/pictures/<thing id>` | the thing's picture (the app keeps it by hash) |
//! | `files/deleted_things.txt`: deletes the server hasn't heard about yet | [`deleted`] |
//! | `shared_prefs/tracker_prefs.xml` | [`crate::settings::Prefs::from_map`] |
//! | `shared_prefs/tracker_checks.xml` (`last`) | [`Old::last_check`] |
//! | `shared_prefs/tracker_backup.xml` (`folder`, `daily`, `last`) | [`Old::backup_folder`], [`Old::backup_daily`] |
//! | `shared_prefs/tracker_sync.xml` (`settings_changed`, `rev_settings`, `settings_sent`) | [`Old::settings_rev`], [`Old::settings_waiting`] |

use serde_json::{Map, Value};

use crate::model::Thing;

/// The things file.
pub const THINGS_FILE: &str = "things.json";
/// The pictures folder (a picture named by its thing's id).
pub const PICTURES: &str = "pictures";
/// The deletes still to tell the server.
pub const DELETED_FILE: &str = "deleted_things.txt";
/// The shared_prefs files 0.1.0 kept (besides the shared `Prefs`).
pub const PREFS_FILES: [&str; 4] = [
    "tracker_prefs",
    "tracker_checks",
    "tracker_backup",
    "tracker_sync",
];
/// The WorkManager jobs 0.1.0 set, to be cancelled.
pub const OLD_JOBS: [&str; 2] = ["price-checks", "price-checks-more"];
/// The biggest things file read (0.1.0 had no limit; 5,000 things of 20 links of 500 points fit).
pub const MAX_FILE: usize = 256 * 1024 * 1024;

/// One thing from 0.1.0's file, with what this phone knew about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The thing, each link with this phone's notes.
    pub thing: Thing,
    /// Its rev on Plenty Connect (0: never sent).
    pub rev: i64,
    /// It has a change not sent yet.
    pub dirty: bool,
}

/// Why the things file couldn't be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damaged {
    /// Not a list of things (0.1.0 itself would have put it aside).
    NotAList,
    /// Bigger than [`MAX_FILE`].
    TooBig,
}

/// Reads `things.json`. `now` for a missing date.
pub fn things(text: &str, now: i64) -> Result<Vec<Taken>, Damaged> {
    if text.len() > MAX_FILE {
        return Err(Damaged::TooBig);
    }
    let v: Value = serde_json::from_str(text).map_err(|_| Damaged::NotAList)?;
    let a = v.as_array().ok_or(Damaged::NotAList)?;
    let mut out: Vec<Taken> = Vec::new();
    for o in a.iter().filter(|o| o.is_object()) {
        let thing = Thing::from_json(o, now);
        if out.iter().any(|t| t.thing.id == thing.id) {
            continue;
        }
        out.push(Taken {
            rev: o.get("rev").and_then(Value::as_i64).unwrap_or(0).max(0),
            dirty: o
                .get("dirty")
                .and_then(crate::model::bool_of)
                .unwrap_or(true),
            thing,
        });
    }
    Ok(out)
}

/// The thing ids in `deleted_things.txt`.
pub fn deleted(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in text.lines().map(str::trim) {
        if crate::ids::is_id(l) && !out.iter().any(|x| x == l) {
            out.push(l.to_string());
        }
    }
    out
}

/// What 0.1.0 kept in its own small settings files (each read as plain values).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Old {
    /// `tracker_checks`.
    pub checks: Map<String, Value>,
    /// `tracker_backup`.
    pub backup: Map<String, Value>,
    /// `tracker_sync`.
    pub sync: Map<String, Value>,
}

impl Old {
    fn long(m: &Map<String, Value>, k: &str) -> i64 {
        m.get(k).and_then(Value::as_i64).unwrap_or(0)
    }

    /// The last full check (ms; 0 never).
    pub fn last_check(&self) -> i64 {
        Old::long(&self.checks, "last")
    }

    /// The backup folder picked (Android's address for it).
    pub fn backup_folder(&self) -> Option<String> {
        self.backup
            .get("folder")
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("content://"))
            .map(str::to_string)
    }

    /// Whether a backup was made every day.
    pub fn backup_daily(&self) -> bool {
        self.backup
            .get("daily")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// The last backup (ms; 0 never).
    pub fn last_backup(&self) -> i64 {
        Old::long(&self.backup, "last")
    }

    /// The settings record's rev on Plenty Connect.
    pub fn settings_rev(&self) -> i64 {
        Old::long(&self.sync, "rev_settings")
    }

    /// When the settings last changed here.
    pub fn settings_changed(&self) -> i64 {
        Old::long(&self.sync, "settings_changed")
    }

    /// The settings changed here and weren't sent yet.
    pub fn settings_waiting(&self) -> bool {
        self.settings_changed() > Old::long(&self.sync, "settings_sent")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THINGS: &str = include_str!("../testdata/0.1.0/things.json");

    #[test]
    fn things_as_0_1_0_wrote_them() {
        let got = things(THINGS, 9).unwrap();
        assert_eq!(got.len(), 2);
        let t = &got[0];
        assert_eq!(t.rev, 12);
        assert!(!t.dirty);
        assert_eq!(t.thing.name, "Slim 7 Laptop");
        let l = &t.thing.links[0];
        assert_eq!(l.url, "https://www.jbhifi.com.au/products/lenovo-slim-7");
        assert_eq!(l.price, Some(129_900));
        assert_eq!(l.was, Some(149_900));
        assert_eq!(l.notes.problem, "");
        assert_eq!(l.notes.checked, 1_765_260_120_000);
        assert_eq!(l.history.len(), 2);
        let h = &t.thing.links[1];
        assert_eq!(h.price, Some(127_995));
        assert_eq!(h.notes.problem, "blocked");
        assert_eq!(h.notes.fails, 2);
        assert_eq!(t.thing.alerts.below, Some(120_000));
        assert!(got[1].dirty);
        assert_eq!(got[1].thing.archived, "bought");
        assert_eq!(got[1].thing.paid, Some(7995));
        // what goes to Plenty Connect is what 0.1.0 sent, value for value
        let sent: Value =
            serde_json::from_str(include_str!("../testdata/0.1.0/thing-data.json")).unwrap();
        assert_eq!(t.thing.data(), sent);
        // and the file as 0.1.0 wrote it (its own notes, rev and dirty) comes back the same, value for value
        let file: Value = serde_json::from_str(THINGS).unwrap();
        let mut again = t.thing.local_json();
        if let Value::Object(o) = &mut again {
            o.insert("rev".into(), Value::from(t.rev));
            o.insert("dirty".into(), Value::from(t.dirty));
        }
        assert_eq!(again, file[0]);
        assert_eq!(things("{oops", 0), Err(Damaged::NotAList));
        assert_eq!(things("{}", 0), Err(Damaged::NotAList));
    }

    #[test]
    fn the_small_files() {
        assert_eq!(
            deleted("0b6b1c8e-1f2a-4c3d-9e8f-123456789abc\n\nbad id!\n0b6b1c8e-1f2a-4c3d-9e8f-123456789abc\n"),
            ["0b6b1c8e-1f2a-4c3d-9e8f-123456789abc"]
        );
        let o = Old {
            checks: serde_json::json!({"last": 5}).as_object().cloned().unwrap(),
            backup: serde_json::json!({"folder": "content://com.android.externalstorage.documents/tree/primary%3ABackups", "daily": true, "last": 7})
                .as_object()
                .cloned()
                .unwrap(),
            sync: serde_json::json!({"settings_changed": 9, "settings_sent": 8, "rev_settings": 3, "settings_sig": "1f"})
                .as_object()
                .cloned()
                .unwrap(),
        };
        assert_eq!(o.last_check(), 5);
        assert!(o.backup_folder().is_some());
        assert!(o.backup_daily());
        assert_eq!(o.last_backup(), 7);
        assert_eq!(o.settings_rev(), 3);
        assert!(o.settings_waiting());
        assert_eq!(Old::default().backup_folder(), None);
    }
}
