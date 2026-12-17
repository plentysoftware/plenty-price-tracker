//! What Price Tracker keeps on the phone, in `files/rust` (beside 0.1.0's files, which stay untouched):
//!
//! - **Plenty Core's store**, collection `pricetracker`: each thing a record `t-<thing id>` in the shape 0.1.0 sent
//!   (`Thing::data`), with the store's 30-day bin and its server revs; the settings copy as the record `settings`;
//!   product pictures as the store's files, by hash.
//! - **The app's own state** (`pricetracker-app.json`): each link's notes (when it was last checked, any problem:
//!   this phone's own, never sent), Price Tracker's settings and the shared ones, the last full check, Plenty
//!   Connect's place in the server's changes, the backup folder, and what the person has been told once.
//!
//! Every read is fresh from the store, so a check, a sync or another thread's change is always seen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plenty_store::Store;
use pricetracker::model::{Link, Notes, Thing};
use pricetracker::settings::Prefs;
use pricetracker::sync::{local_id, thing_id, SETTINGS};
use pricetracker::COLLECTION;
use serde_json::{json, Map, Value};

/// The state file's name.
pub const STATE_FILE: &str = "pricetracker-app.json";

/// The app's own state, beside the store.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// First open is done.
    pub welcomed: bool,
    /// 0.1.0's files have been taken over (or there were none).
    pub took_over: bool,
    /// Price Tracker's own settings.
    pub prefs: Prefs,
    /// The shared settings (look, accessibility, region), as Plenty Core keeps them.
    pub shared: Map<String, Value>,
    /// Each link's notes, by the link's id.
    pub notes: BTreeMap<String, Notes>,
    /// The last full check (ms; 0 never).
    pub last_check: i64,
    /// When the settings last changed here (the settings copy's `changed`).
    pub settings_changed: i64,
    /// Plenty Connect: where the last pull got to.
    pub since: i64,
    /// Plenty Connect: when the last sync worked, and what went wrong the last time ("").
    pub sync_last: i64,
    /// What went wrong syncing the last time, or "".
    pub sync_problem: String,
    /// The backup folder the person picked (Android's address for it), or "" for the app's own folder.
    pub backup_tree: String,
    /// When the last backup was made.
    pub last_backup: i64,
    /// The bin has been explained.
    pub bin_explained: bool,
    /// Each thing's picture in the store's files: thing id → file hash.
    pub pictures: BTreeMap<String, String>,
    /// Product pictures are fetched from the shops (Privacy and security).
    pub pictures_on: bool,
    /// Shops never checked (Settings › Shops › Check this shop off), by their site ("jbhifi.com.au").
    pub shops_off: Vec<String>,
    /// 0.1.0's own background work has been cancelled.
    pub old_jobs_gone: bool,
    /// What this app doesn't send to Plenty Connect (Settings › Plenty Connect › What this app sends): `things`,
    /// `settings` (0.1.0's kinds).
    pub sends_off: Vec<String>,
    /// The phone's region ("AU"), set by the app as it starts (not kept).
    pub country: String,
}

fn notes_json(n: &Notes) -> Value {
    json!({"checked": n.checked, "problem": n.problem, "fails": n.fails, "odd": n.odd, "guess": n.guess})
}

fn notes_of(v: &Value) -> Notes {
    Notes {
        checked: v.get("checked").and_then(Value::as_i64).unwrap_or(0),
        problem: v
            .get("problem")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .take(20)
            .collect(),
        fails: v
            .get("fails")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 1000) as i32,
        odd: v.get("odd").and_then(Value::as_i64).filter(|c| *c > 0),
        guess: v.get("guess").and_then(Value::as_bool).unwrap_or(false),
    }
}

impl State {
    fn read(v: &Value) -> State {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let i = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
        let b = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        let map = |k: &str| {
            v.get(k)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        State {
            welcomed: b("welcomed", false),
            took_over: b("tookOver", false),
            prefs: Prefs::from_map(&map("prefs")),
            shared: map("shared"),
            notes: map("notes")
                .iter()
                .map(|(k, v)| (k.clone(), notes_of(v)))
                .collect(),
            last_check: i("lastCheck"),
            settings_changed: i("settingsChanged"),
            since: i("since"),
            sync_last: i("syncLast"),
            sync_problem: s("syncProblem"),
            backup_tree: s("backupTree"),
            last_backup: i("lastBackup"),
            bin_explained: b("binExplained", false),
            pictures: map("pictures")
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect(),
            pictures_on: b("picturesOn", true),
            shops_off: v
                .get("shopsOff")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            old_jobs_gone: b("oldJobsGone", false),
            sends_off: v
                .get("sendsOff")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            country: String::new(),
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "welcomed": self.welcomed,
            "tookOver": self.took_over,
            "prefs": Value::Object(self.prefs.0.clone()),
            "shared": Value::Object(self.shared.clone()),
            "notes": self.notes.iter().map(|(k, n)| (k.clone(), notes_json(n))).collect::<Map<String, Value>>(),
            "lastCheck": self.last_check,
            "settingsChanged": self.settings_changed,
            "since": self.since,
            "syncLast": self.sync_last,
            "syncProblem": self.sync_problem,
            "backupTree": self.backup_tree,
            "lastBackup": self.last_backup,
            "binExplained": self.bin_explained,
            "pictures": self.pictures.iter().map(|(k, h)| (k.clone(), json!(h))).collect::<Map<String, Value>>(),
            "picturesOn": self.pictures_on,
            "shopsOff": self.shops_off,
            "oldJobsGone": self.old_jobs_gone,
            "sendsOff": self.sends_off,
        })
    }

    /// Whether this app sends a kind (`things`, `settings`) to Plenty Connect.
    pub fn sends(&self, kind: &str) -> bool {
        !self.sends_off.iter().any(|k| k == kind)
    }

    /// Turns sending a kind to Plenty Connect on or off.
    pub fn set_sends(&mut self, kind: &str, on: bool) {
        self.sends_off.retain(|k| k != kind);
        if !on {
            self.sends_off.push(kind.to_string());
        }
    }

    /// Whether a shop's site is checked.
    pub fn shop_on(&self, url: &str) -> bool {
        let site = pricetracker::web::site(url);
        !self.shops_off.contains(&site)
    }
}

/// Why something couldn't be kept, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem(pub String);

impl From<plenty_store::StoreError> for Problem {
    fn from(e: plenty_store::StoreError) -> Problem {
        Problem(e.to_string())
    }
}

/// Everything kept, open.
pub struct Kept {
    /// The store.
    pub store: Store,
    /// The app's own state.
    pub state: State,
    dir: PathBuf,
}

impl Kept {
    /// Opens (or makes) what's kept in `dir`.
    pub fn open(dir: &Path) -> Result<Kept, Problem> {
        std::fs::create_dir_all(dir).map_err(|e| Problem(e.to_string()))?;
        let store = Store::open(dir)?;
        let mut state = std::fs::read_to_string(dir.join(STATE_FILE))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .map(|v| State::read(&v))
            .unwrap_or_default();
        if !dir.join(STATE_FILE).exists() {
            state.pictures_on = true;
        }
        Ok(Kept {
            store,
            state,
            dir: dir.to_path_buf(),
        })
    }

    /// The folder everything is kept in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes the state (whole, through a spare file, so a crash never leaves half of it).
    pub fn save_state(&self) -> Result<(), Problem> {
        let tmp = self.dir.join(format!("{STATE_FILE}.tmp"));
        std::fs::write(&tmp, self.state.to_value().to_string())
            .map_err(|e| Problem(e.to_string()))?;
        std::fs::rename(&tmp, self.dir.join(STATE_FILE)).map_err(|e| Problem(e.to_string()))
    }

    fn with_notes(&self, mut t: Thing) -> Thing {
        for l in &mut t.links {
            if let Some(n) = self.state.notes.get(&l.id) {
                l.notes = n.clone();
            }
        }
        t
    }

    /// Every thing (watching and archived), not the bin.
    pub fn things(&self, now: i64) -> Vec<Thing> {
        self.store
            .list(COLLECTION)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| thing_id(&s.id).is_some())
            .map(|s| self.with_notes(Thing::from_json(&s.data, now)))
            .collect()
    }

    /// One thing.
    pub fn thing(&self, id: &str, now: i64) -> Option<Thing> {
        let s = self.store.get(COLLECTION, &local_id(id)).ok()??;
        (!s.deleted).then(|| self.with_notes(Thing::from_json(&s.data, now)))
    }

    /// The things in the bin, newest first: (thing, when it was binned).
    pub fn binned(&self, now: i64) -> Vec<(Thing, i64)> {
        self.store
            .bin(COLLECTION)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| thing_id(&s.id).is_some())
            .map(|s| (Thing::from_json(&s.data, now), s.deleted_at.unwrap_or(0)))
            .collect()
    }

    /// Keeps each link's notes (this phone's own).
    pub fn keep_notes(&mut self, links: &[Link]) {
        for l in links {
            self.state.notes.insert(l.id.clone(), l.notes.clone());
        }
    }

    /// Saves a thing: its notes always, its record only when what's sent changed (so a check that found nothing new
    /// sends nothing). Returns whether the record changed.
    pub fn put(&mut self, t: &Thing, now: i64) -> Result<bool, Problem> {
        self.keep_notes(&t.links);
        let id = local_id(&t.id);
        let data = t.data();
        let same = self
            .store
            .get(COLLECTION, &id)?
            .is_some_and(|s| !s.deleted && s.data == data);
        if !same {
            self.store.put(COLLECTION, &id, data, now)?;
        }
        self.save_state()?;
        Ok(!same)
    }

    /// Changes the thing that's there now (so a check and a person's edit can't undo each other). `touch`: a change
    /// worth sending (its `updated` moves on). Returns the thing after.
    pub fn change(
        &mut self,
        id: &str,
        now: i64,
        touch: bool,
        f: impl FnOnce(&mut Thing),
    ) -> Result<Option<Thing>, Problem> {
        let Some(mut t) = self.thing(id, now) else {
            return Ok(None);
        };
        let before = t.data();
        f(&mut t);
        if touch && t.data() != before {
            t.updated = now;
        }
        self.put(&t, now)?;
        Ok(Some(t))
    }

    /// Into the bin (off Plenty Connect and the other devices at the next sync).
    pub fn bin(&mut self, id: &str, now: i64) -> Result<(), Problem> {
        self.store.delete(COLLECTION, &local_id(id), now)?;
        Ok(())
    }

    /// Whether a thing is waiting in the bin.
    pub fn in_bin(&self, id: &str) -> bool {
        self.store
            .get(COLLECTION, &local_id(id))
            .ok()
            .flatten()
            .is_some_and(|s| s.deleted)
    }

    /// Puts a thing from a backup straight into the bin, binned at `at`: not one that's here already (watching,
    /// archived or in the bin). Returns whether it went in.
    pub fn into_bin(&mut self, t: &Thing, at: i64, now: i64) -> Result<bool, Problem> {
        let id = local_id(&t.id);
        if self.store.get(COLLECTION, &id)?.is_some() {
            return Ok(false);
        }
        self.keep_notes(&t.links);
        self.store.put(COLLECTION, &id, t.data(), now)?;
        self.store.delete(COLLECTION, &id, at)?;
        self.save_state()?;
        Ok(true)
    }

    /// Back from the bin.
    pub fn bring_back(&mut self, id: &str, now: i64) -> Result<(), Problem> {
        let lid = local_id(id);
        self.store.put_back(COLLECTION, &lid)?;
        // it changed on coming back: it goes up again as it is
        if let Some(s) = self.store.get(COLLECTION, &lid)? {
            let mut data = s.data;
            if let Value::Object(o) = &mut data {
                o.insert("updated".into(), json!(now));
            }
            self.store.put(COLLECTION, &lid, data, now)?;
        }
        Ok(())
    }

    /// Things gone from the bin after 30 days (and their pictures).
    pub fn tidy(&mut self, now: i64) {
        let _ = self.store.empty_bin(now, false);
        let live: Vec<String> = self
            .store
            .list(COLLECTION)
            .unwrap_or_default()
            .iter()
            .chain(self.store.bin(COLLECTION).unwrap_or_default().iter())
            .filter_map(|s| thing_id(&s.id).map(str::to_string))
            .collect();
        self.state.pictures.retain(|id, _| live.contains(id));
        let links: Vec<String> = self
            .things(now)
            .iter()
            .chain(self.binned(now).iter().map(|(t, _)| t))
            .flat_map(|t| t.links.iter().map(|l| l.id.clone()))
            .collect();
        self.state.notes.retain(|id, _| links.contains(id));
        let _ = self.save_state();
    }

    /// A thing's picture, when it has one here.
    pub fn picture(&self, thing_id: &str) -> Option<Vec<u8>> {
        let h = plenty_model::source::FileHash::parse(self.state.pictures.get(thing_id)?)?;
        let mut f = self.store.open_kept(&h).ok()?;
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut out).ok()?;
        Some(out)
    }

    /// Keeps a thing's picture.
    pub fn keep_picture(&mut self, thing_id: &str, bytes: &[u8]) -> Result<(), Problem> {
        let (h, _) = self.store.keep_file(&mut &bytes[..], 8 * 1024 * 1024)?;
        self.state
            .pictures
            .insert(thing_id.to_string(), h.as_str().to_string());
        self.save_state()
    }

    /// The settings copy's record: written when the settings change here.
    pub fn settings_changed(
        &mut self,
        settings: Map<String, Value>,
        now: i64,
    ) -> Result<(), Problem> {
        self.state.settings_changed = now;
        let data = pricetracker::data::settings_record(now, settings);
        self.store.put(COLLECTION, SETTINGS, data, now)?;
        self.save_state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pricetracker::model::Alerts;

    #[test]
    fn things_notes_and_the_bin() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        assert!(k.state.pictures_on);
        let mut t = Thing::new(5, Alerts::default());
        t.name = "Kettle".into();
        let mut l = Link::new("https://www.bigw.com.au/k");
        l.notes.problem = "blocked".into();
        t.links.push(l);
        assert!(k.put(&t, 5).unwrap());
        // only the notes changed: the record isn't touched
        t.links[0].notes.fails = 2;
        assert!(!k.put(&t, 6).unwrap());
        let k = {
            drop(k);
            Kept::open(dir.path()).unwrap()
        };
        let back = k.thing(&t.id, 7).unwrap();
        assert_eq!(back.links[0].notes.fails, 2);
        assert_eq!(back.name, "Kettle");
        let mut k = k;
        k.bin(&t.id, 8).unwrap();
        assert!(k.things(9).is_empty());
        assert_eq!(k.binned(9).len(), 1);
        k.bring_back(&t.id, 10).unwrap();
        assert_eq!(k.things(11).len(), 1);
        let changed = k
            .change(&t.id, 12, true, |x| x.name = "Jug".into())
            .unwrap()
            .unwrap();
        assert_eq!(changed.updated, 12);
    }
}
