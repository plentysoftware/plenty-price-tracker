//! Price Tracker's own file, Restore, Send to someone and the spreadsheet (0.1.0's `TrackerData`).
//!
//! - **The file** (backups, Your data, Transfer, Plenty Connect's Download data): `{"app": "pricetracker",
//!   "version": 1, "things": [...]}`, each thing as it's sent (no phone's own notes).
//! - **Restore** adds what's in a file: a thing already here gets the file's price history; nothing is written over.
//! - **Send to someone** (a QR code): `PLENTYPRICE1:` and one thing's name and links, not its history or alerts.
//! - **The spreadsheet:** one row for every price change at every shop.

use serde_json::{json, Map, Value};

use crate::model::{Link, Thing, MAX_LINKS, MAX_NAME};
use crate::money::{self, Cents};

/// What starts a thing sent to someone.
pub const SEND_PREFIX: &str = "PLENTYPRICE1:";
/// The most things a file may hold.
pub const MAX_THINGS: usize = 5000;
/// The start of every file's name.
pub const FILE_START: &str = "plenty-price-tracker-";

/// The app's own file.
pub fn file_json(things: &[Thing]) -> Value {
    json!({
        "app": crate::APP,
        "version": 1,
        "things": things.iter().map(Thing::data).collect::<Vec<_>>(),
    })
}

/// A file's name for a moment: `plenty-price-tracker-2026-12-17-0700.json` (`stamp` from the phone's clock:
/// `yyyy-MM-dd-HHmm`).
pub fn file_name(stamp: &str, ext: &str) -> String {
    format!("{FILE_START}{stamp}.{ext}")
}

/// The things in a Price Tracker file. None when it isn't one.
pub fn parse(text: &str, now: i64) -> Option<Vec<Thing>> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if v.get("app").and_then(Value::as_str) != Some(crate::APP) {
        return None;
    }
    Some(
        v.get("things")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|t| t.is_object())
                    .take(MAX_THINGS)
                    .map(|t| Thing::from_json(t, now))
                    .collect()
            })
            .unwrap_or_default(),
    )
}

/// What Restore does with one thing from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restore {
    /// It's new here: add it.
    Add(Thing),
    /// It's here: this is the one here with the file's price history added.
    Merge(Thing),
    /// Nothing to do (no name and no links).
    Skip,
}

/// Restore's rule for a thing from a file, given the one here with the same id (if any).
pub fn restore(from_file: &Thing, here: Option<&Thing>) -> Restore {
    if from_file.name.trim().is_empty() && from_file.links.is_empty() {
        return Restore::Skip;
    }
    match here {
        None => Restore::Add(from_file.clone()),
        Some(h) => Restore::Merge(h.with_histories_of(from_file)),
    }
}

/// One thing for another phone (a QR code): its name and links.
pub fn send_text(t: &Thing) -> String {
    let links: Vec<Value> = t
        .links
        .iter()
        .map(|l| json!({"url": l.url, "shop": l.shop}))
        .collect();
    format!("{SEND_PREFIX}{}", json!({"name": t.name, "links": links}))
}

/// A thing sent from another phone, made new here (its alerts from `alerts`). None when it isn't one.
pub fn from_sent(text: &str, now: i64, alerts: crate::model::Alerts) -> Option<Thing> {
    let body = text.trim().strip_prefix(SEND_PREFIX).unwrap_or(text.trim());
    let v: Value = serde_json::from_str(body).ok()?;
    let o = v.as_object()?;
    let links: Vec<Link> = o
        .get("links")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_object)
                .take(MAX_LINKS)
                .filter_map(Link::from_json)
                .map(|l| Link {
                    shop: l.shop.clone(),
                    ..Link::new(&l.url)
                })
                .collect()
        })
        .unwrap_or_default();
    let name: String = crate::model::str_of(o, "name")
        .chars()
        .take(MAX_NAME)
        .collect();
    if name.trim().is_empty() || links.is_empty() {
        return None;
    }
    Some(Thing {
        name,
        links,
        ..Thing::new(now, alerts)
    })
}

/// The words shared with a thing sent through another app: its name, then each shop, price and link.
pub fn share_words(t: &Thing, price: &dyn Fn(Cents, &str) -> String) -> String {
    let mut parts = vec![t.name.clone()];
    for l in &t.links {
        let p = l
            .price
            .map(|p| format!(": {}", price(p, &l.currency)))
            .unwrap_or_default();
        parts.push(format!("{}{p}\n{}", l.shop, l.url));
    }
    parts.join("\n\n")
}

/// The spreadsheet's heading.
pub const CSV_HEAD: [&str; 6] = ["Thing", "Shop", "Date", "Price", "Currency", "Link"];

/// The spreadsheet's rows: one for each price change. `date` writes a moment as `yyyy-MM-dd HH:mm` on the phone's
/// clock. The cells are plain: the app guards them (a cell starting with `=` isn't a formula) as it writes them.
pub fn csv_rows(things: &[Thing], date: &dyn Fn(i64) -> String) -> Vec<[String; 6]> {
    things
        .iter()
        .flat_map(|t| {
            t.links.iter().flat_map(move |l| {
                l.history.iter().map(move |p| {
                    [
                        t.name.clone(),
                        l.shop.clone(),
                        date(p.at),
                        money::two_places(p.price),
                        l.currency.clone(),
                        l.url.clone(),
                    ]
                })
            })
        })
        .collect()
}

/// The line under Your data's Price Tracker part: "3 things".
pub fn part_line(count: usize) -> String {
    crate::words::count("pt_things", count as i64)
}

/// What Restore says: "Added 2 things".
pub fn added_words(n: usize) -> String {
    crate::words::count("pt_added", n as i64)
}

/// The settings copy's record data (`{"kind": "settings", "changed": …, "settings": …}`).
pub fn settings_record(changed: i64, settings: Map<String, Value>) -> Value {
    json!({"kind": "settings", "changed": changed, "settings": Value::Object(settings)})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{link, quiet, thing};

    #[test]
    fn send_to_someone() {
        let t = thing(vec![link("a", &[(1, 10_000)])], quiet());
        let got = from_sent(&send_text(&t), 5, quiet()).unwrap();
        assert_eq!(got.name, "Laptop");
        assert_eq!(got.links[0].url, t.links[0].url);
        assert!(got.links[0].history.is_empty());
        assert_ne!(got.id, t.id);
        assert_eq!(from_sent("PLENTYPRICE1:nonsense", 5, quiet()), None);
        assert!(send_text(&t).starts_with("PLENTYPRICE1:{\"name\":\"Laptop\",\"links\":[{\"url\":"));
    }

    #[test]
    fn backups_are_recognised() {
        assert_eq!(parse("{}", 0), None);
        assert_eq!(parse("nope", 0), None);
        assert_eq!(
            parse(r#"{"app":"pricetracker","things":[{"name":"x"}]}"#, 0).map(|t| t.len()),
            Some(1)
        );
        let t = thing(vec![link("a", &[(1, 10_000)])], quiet());
        let back = parse(&file_json(std::slice::from_ref(&t)).to_string(), 0).unwrap();
        assert_eq!(back, vec![t]);
    }

    #[test]
    fn restore_adds_and_merges_never_overwrites() {
        let here = thing(vec![link("a", &[(1, 10_000), (5, 9_000)])], quiet());
        let mut file = thing(vec![link("a", &[(1, 10_000), (3, 9_500)])], quiet());
        file.name = "Other name".into();
        match restore(&file, Some(&here)) {
            Restore::Merge(m) => {
                assert_eq!(m.name, "Laptop");
                assert_eq!(m.links[0].history.len(), 3);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(restore(&file, None), Restore::Add(_)));
        let empty = thing(vec![], quiet());
        let mut blank = empty.clone();
        blank.name = " ".into();
        assert_eq!(restore(&blank, None), Restore::Skip);
    }

    #[test]
    fn spreadsheet_rows() {
        let mut t = thing(vec![link("a", &[(1, 10_000), (2, 9_950)])], quiet());
        t.name = "=1+1, \"x\"".into();
        let rows = csv_rows(&[t], &|at| format!("day {at}"));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][3], "99.50");
        assert_eq!(rows[0][2], "day 1");
        assert_eq!(rows[0][0], "=1+1, \"x\"");
        assert_eq!(
            file_name("2026-12-17-0700", "json"),
            "plenty-price-tracker-2026-12-17-0700.json"
        );
        assert_eq!(part_line(1), "1 thing");
        assert_eq!(added_words(3), "Added 3 things");
    }
}
