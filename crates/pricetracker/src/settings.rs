//! Price Tracker's own settings (0.1.0's `TrackerPrefs`, file `tracker_prefs`): the same keys, defaults and rules,
//! kept as the Kotlin settings file writes them, so settings files, Transfer and Plenty Connect's settings copy read
//! the same on a 0.1.0 phone and a 0.21.0 one.

use serde_json::{json, Map, Value};

use crate::model::Alerts;

/// The settings file's section for Price Tracker's own settings.
pub const FILE: &str = "tracker_prefs";
/// The sorts: what changed first, name, price (lowest first), newest first.
pub const SORTS: [&str; 4] = ["state", "name", "price", "added"];
/// Hours for "Check prices": every 12 hours, 24 hours, once a week, only when asked.
pub const EVERY: [i64; 4] = [12, 24, 168, 0];

/// Every key with its default (0.1.0's `DEFAULTS`).
pub fn defaults() -> Map<String, Value> {
    let v = json!({
        "sort": "state", "every_hours": 24, "check_hour": 7, "wifi_only": false,
        "new_sale": true, "new_any": true, "new_lowest": true, "new_stock": false,
        "together": false, "quiet": true, "quiet_from": 21, "quiet_to": 7, "say_unreadable": true,
    });
    v.as_object().cloned().unwrap_or_default()
}

/// Whether `value` may be kept under `key` (a settings file or another device can't put in nonsense).
pub fn allowed(key: &str, value: &Value) -> bool {
    match key {
        "sort" => value.as_str().is_some_and(|s| SORTS.contains(&s)),
        "every_hours" => value.as_i64().is_some_and(|h| EVERY.contains(&h)),
        "check_hour" | "quiet_from" | "quiet_to" => {
            value.as_i64().is_some_and(|h| (0..24).contains(&h))
        }
        "wifi_only" | "new_sale" | "new_any" | "new_lowest" | "new_stock" | "together"
        | "quiet" | "say_unreadable" => value.is_boolean(),
        _ => false,
    }
}

/// Price Tracker's settings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Prefs(pub Map<String, Value>);

impl Prefs {
    /// From a settings file's section (or 0.1.0's `tracker_prefs.xml`): every allowed value kept, unknown keys
    /// left out.
    pub fn from_map(m: &Map<String, Value>) -> Prefs {
        let mut p = Prefs::default();
        p.take(m);
        p
    }

    /// Takes the allowed values in `m`; returns how many.
    pub fn take(&mut self, m: &Map<String, Value>) -> usize {
        let mut n = 0;
        for (k, v) in m {
            if allowed(k, v) {
                self.0.insert(k.clone(), v.clone());
                n += 1;
            }
        }
        n
    }

    /// The settings file's section: every key, with its default where unset.
    pub fn to_map(&self) -> Map<String, Value> {
        let mut m = defaults();
        for (k, v) in &self.0 {
            m.insert(k.clone(), v.clone());
        }
        m
    }

    fn get(&self, key: &str) -> Value {
        self.0
            .get(key)
            .filter(|v| allowed(key, v))
            .cloned()
            .or_else(|| defaults().get(key).cloned())
            .unwrap_or(Value::Null)
    }

    /// A switch.
    pub fn on(&self, key: &str) -> bool {
        self.get(key).as_bool().unwrap_or(false)
    }

    /// A number.
    pub fn int(&self, key: &str) -> i64 {
        self.get(key).as_i64().unwrap_or(0)
    }

    /// Sets a value when it's allowed; returns whether it was.
    pub fn set(&mut self, key: &str, value: Value) -> bool {
        let ok = allowed(key, &value);
        if ok {
            self.0.insert(key.into(), value);
        }
        ok
    }

    /// The sort.
    pub fn sort(&self) -> String {
        self.get("sort").as_str().unwrap_or("state").to_string()
    }

    /// Hours between checks (0: only when asked).
    pub fn every_hours(&self) -> i64 {
        self.int("every_hours")
    }

    /// The hour checks happen at about.
    pub fn check_hour(&self) -> i64 {
        self.int("check_hour")
    }

    /// Whether `hour` is in quiet time (and quiet time is on).
    pub fn is_quiet(&self, hour: i64) -> bool {
        self.on("quiet")
            && crate::checks::is_quiet(hour, self.int("quiet_from"), self.int("quiet_to"))
    }

    /// What a new thing's alerts start as.
    pub fn new_alerts(&self) -> Alerts {
        Alerts {
            below: None,
            sale: self.on("new_sale"),
            any: self.on("new_any"),
            lowest: self.on("new_lowest"),
            stock: self.on("new_stock"),
        }
    }
}

/// The words for an "every" choice.
pub fn every_words(h: i64) -> String {
    crate::words::w(match h {
        12 => "pt_s_12h",
        168 => "pt_s_week",
        0 => "pt_s_ask",
        _ => "pt_s_24h",
    })
}

/// The words for a sort.
pub fn sort_words(s: &str) -> String {
    crate::words::w(match s {
        "name" => "pt_sort_name",
        "price" => "pt_sort_price",
        "added" => "pt_sort_added",
        _ => "pt_sort_state",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_rules() {
        let p = Prefs::default();
        assert_eq!(p.every_hours(), 24);
        assert_eq!(p.check_hour(), 7);
        assert!(p.is_quiet(22));
        assert!(!p.is_quiet(12));
        assert_eq!(p.new_alerts(), Alerts::default());
        let m = json!({"every_hours": 5, "check_hour": 30, "sort": "price", "wifi_only": true, "nope": 1});
        let q = Prefs::from_map(m.as_object().unwrap());
        assert_eq!(q.every_hours(), 24);
        assert_eq!(q.check_hour(), 7);
        assert_eq!(q.sort(), "price");
        assert!(q.on("wifi_only"));
        assert!(!q.0.contains_key("nope"));
        assert_eq!(q.to_map().len(), 13);
        assert_eq!(every_words(168), "Once a week");
        assert_eq!(sort_words("x"), "What changed first");
    }
}
