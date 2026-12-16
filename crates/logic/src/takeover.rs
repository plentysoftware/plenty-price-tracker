//! The takeover of 0.1.0, run once on the Rust app's first start (Standard §19.2): every thing as 0.1.0 kept it
//! (each link's notes, its rev on Plenty Connect, a change still waiting to be sent), the pictures, the deletes still
//! to tell the server, the recycle bin, Price Tracker's settings and the shared ones, the last full check, the backup
//! folder and the settings copy's place. The old files are only read, never changed or deleted. Plenty Core's own
//! takeover (Plenty Connect's join, other ways to sync) runs beside this, in the app.

use std::fs;
use std::path::Path;

use plenty_store::takeover::{read_bin, read_prefs, MAIN_PREFS};
use plenty_store::TakenIn;
use pricetracker::model::Thing;
use pricetracker::settings::{self, Prefs};
use pricetracker::sync::{local_id, SETTINGS};
use pricetracker::takeover::{self as old, Old};
use pricetracker::COLLECTION;
use serde_json::{Map, Value};

use crate::keep::{Kept, Problem};
use crate::phone::Phone;

/// What the takeover found (counts only).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Things taken.
    pub things: usize,
    /// Pictures taken.
    pub pictures: usize,
    /// Deletes still to tell the server.
    pub deletes: usize,
    /// Things in the bin.
    pub binned: usize,
    /// The things file was there but couldn't be read (it's left where it is).
    pub damaged: bool,
}

fn prefs(dir: &Path, name: &str) -> Option<Map<String, Value>> {
    fs::read_to_string(dir.join("shared_prefs").join(format!("{name}.xml")))
        .ok()
        .and_then(|x| read_prefs(&x).ok())
        .map(|m| m.into_iter().map(|(k, v)| (k, v.plain())).collect())
}

/// Runs the takeover once, if 0.1.0 left anything. Safe to call on every start.
pub fn run(k: &mut Kept, phone: &dyn Phone) -> Result<Report, Problem> {
    let mut report = Report::default();
    if k.state.took_over {
        return Ok(report);
    }
    let now = phone.now();
    let Some(app) = phone.app_dir() else {
        k.state.took_over = true;
        k.save_state()?;
        return Ok(report);
    };
    let files = app.join("files");
    // every thing, with what this phone knew about it
    if let Ok(text) = fs::read_to_string(files.join(old::THINGS_FILE)) {
        match old::things(&text, now) {
            Ok(list) => {
                for t in list {
                    k.store.take_in(&TakenIn {
                        collection: COLLECTION.into(),
                        id: local_id(&t.thing.id),
                        rev: t.rev,
                        deleted: false,
                        deleted_at: None,
                        waiting: t.dirty || t.rev == 0,
                        data: t.thing.data(),
                    })?;
                    k.keep_notes(&t.thing.links);
                    let pic = files.join(old::PICTURES).join(&t.thing.id);
                    if let Ok(bytes) = fs::read(&pic) {
                        if !bytes.is_empty() && k.keep_picture(&t.thing.id, &bytes).is_ok() {
                            report.pictures += 1;
                        }
                    }
                    report.things += 1;
                }
            }
            Err(_) => report.damaged = true,
        }
    }
    // deletes the server hasn't heard about yet
    if let Ok(text) = fs::read_to_string(files.join(old::DELETED_FILE)) {
        for id in old::deleted(&text) {
            if k.thing(&id, now).is_some() {
                continue;
            }
            k.store.take_in(&TakenIn {
                collection: COLLECTION.into(),
                id: local_id(&id),
                rev: 0,
                deleted: true,
                deleted_at: None,
                waiting: true,
                data: Value::Object(Map::new()),
            })?;
            report.deletes += 1;
        }
    }
    // the recycle bin (0.1.0 kept the whole thing in each entry, kind "thing")
    if let Ok(text) = fs::read_to_string(files.join(plenty_store::takeover::BIN_FILE)) {
        for e in read_bin(&text).unwrap_or_default() {
            if e.kind != "thing" {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&e.data) else {
                continue;
            };
            let t = Thing::from_json(&v, now);
            if k.store.get(COLLECTION, &local_id(&t.id))?.is_some() {
                continue;
            }
            k.store.take_in(&TakenIn {
                collection: COLLECTION.into(),
                id: local_id(&t.id),
                rev: 0,
                deleted: true,
                deleted_at: Some(e.at),
                waiting: false,
                data: t.data(),
            })?;
            report.binned += 1;
        }
    }
    // the settings, and the small files
    if let Some(p) = prefs(&app, settings::FILE) {
        k.state.prefs = Prefs::from_map(&p);
    }
    if let Some(p) = prefs(&app, MAIN_PREFS) {
        k.state.shared = p;
    }
    // What this app sends to Plenty Connect (0.1.0's `send_things`, `send_settings`, on unless turned off)
    if let Some(p) = prefs(&app, "plenty_connect") {
        for kind in ["things", "settings"] {
            if p.get(&format!("send_{kind}")).and_then(Value::as_bool) == Some(false) {
                k.state.set_sends(kind, false);
            }
        }
    }
    let o = Old {
        checks: prefs(&app, "tracker_checks").unwrap_or_default(),
        backup: prefs(&app, "tracker_backup").unwrap_or_default(),
        sync: prefs(&app, "tracker_sync").unwrap_or_default(),
    };
    k.state.last_check = o.last_check();
    k.state.last_backup = o.last_backup();
    if let Some(f) = o.backup_folder().filter(|_| o.backup_daily()) {
        k.state.backup_tree = f;
    }
    if o.settings_rev() > 0 || o.settings_waiting() {
        k.state.settings_changed = o.settings_changed();
        let data = pricetracker::data::settings_record(
            o.settings_changed(),
            crate::data::settings_json(k),
        );
        k.store.take_in(&TakenIn {
            collection: COLLECTION.into(),
            id: SETTINGS.into(),
            rev: o.settings_rev(),
            deleted: false,
            deleted_at: None,
            waiting: o.settings_waiting(),
            data,
        })?;
    }
    // first open is never shown to someone who already used Price Tracker
    if report.things > 0 || report.binned > 0 || !k.state.shared.is_empty() {
        k.state.welcomed = true;
    }
    k.state.took_over = true;
    k.save_state()?;
    phone.log(&format!(
        "takeover: {} things, {} pictures, {} deletes, {} binned",
        report.things, report.pictures, report.deletes, report.binned
    ));
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakePhone;
    use plenty_model::source::SyncSource;

    #[test]
    fn zero_one_zeros_files_come_in_and_stay_where_they_were() {
        let app = tempfile::tempdir().unwrap();
        let files = app.path().join("files");
        fs::create_dir_all(files.join("pictures")).unwrap();
        fs::create_dir_all(app.path().join("shared_prefs")).unwrap();
        let things = include_str!("../../pricetracker/testdata/0.1.0/things.json");
        fs::write(files.join("things.json"), things).unwrap();
        fs::write(
            files.join("pictures/6f1d2c3b-4a5e-4f60-8a7b-1c2d3e4f5a6b"),
            b"\xff\xd8\xffjpeg",
        )
        .unwrap();
        fs::write(
            files.join("deleted_things.txt"),
            "0b6b1c8e-1f2a-4c3d-9e8f-123456789abc\n",
        )
        .unwrap();
        fs::write(
            app.path().join("shared_prefs/tracker_prefs.xml"),
            "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <int name=\"every_hours\" value=\"12\" />\n    <boolean name=\"quiet\" value=\"false\" />\n</map>\n",
        )
        .unwrap();
        fs::write(
            app.path().join("shared_prefs/tracker_checks.xml"),
            "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <long name=\"last\" value=\"1765260120000\" />\n</map>\n",
        )
        .unwrap();
        fs::write(
            app.path().join("shared_prefs/plenty_connect.xml"),
            "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <boolean name=\"send_settings\" value=\"false\" />\n</map>\n",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let mut phone = FakePhone::new(dir.path(), 1_765_300_000_000);
        phone.app = Some(app.path().to_path_buf());
        let r = run(&mut k, &phone).unwrap();
        assert_eq!((r.things, r.pictures, r.deletes), (2, 1, 1));
        let t = k
            .thing("6f1d2c3b-4a5e-4f60-8a7b-1c2d3e4f5a6b", phone.now)
            .unwrap();
        assert_eq!(t.links[1].notes.fails, 2);
        assert_eq!(k.picture(&t.id).unwrap(), b"\xff\xd8\xffjpeg");
        assert_eq!(k.state.prefs.every_hours(), 12);
        assert!(!k.state.prefs.on("quiet"));
        assert_eq!(k.state.last_check, 1_765_260_120_000);
        assert!(k.state.welcomed);
        // What this app sends: the settings were turned off
        assert!(k.state.sends("things"));
        assert!(!k.state.sends("settings"));
        // the one already on Plenty Connect isn't waiting; the dirty one and the delete are
        let waiting: Vec<String> = k
            .store
            .pending(COLLECTION)
            .unwrap()
            .into_iter()
            .map(|p| p.change.id)
            .collect();
        assert!(waiting.contains(&local_id("7e2d3c4b-5a6f-4071-9b8c-2d3e4f5a6b7c")));
        assert!(waiting.contains(&local_id("0b6b1c8e-1f2a-4c3d-9e8f-123456789abc")));
        assert!(!waiting.contains(&local_id("6f1d2c3b-4a5e-4f60-8a7b-1c2d3e4f5a6b")));
        // the old files are untouched, and it runs once
        assert_eq!(
            fs::read_to_string(files.join("things.json")).unwrap(),
            things
        );
        assert_eq!(run(&mut k, &phone).unwrap(), Report::default());
    }
}
