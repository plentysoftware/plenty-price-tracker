//! Plenty Connect's record shapes (0.1.0's `TrackerSync`; protocol "Price Tracker"): in the `pricetracker`
//! collection, always private, named by the person, not the phone, so a new phone has them straight away:
//!
//! - `<person>.t-<thing id>`: a thing ([`Thing::data`]);
//! - `<person>.settings`: `{"kind": "settings", "changed": …, "settings": the settings file}`.
//!
//! On the phone the store keeps them as `t-<thing id>` and `settings`; the person's id goes on as they're sent and
//! comes off as they arrive. The server only keeps them: it never looks up a product or a price.

use crate::model::Thing;

/// The settings record's own id.
pub const SETTINGS: &str = "settings";

/// A thing's id in the store.
pub fn local_id(thing_id: &str) -> String {
    format!("t-{thing_id}")
}

/// The thing's id from its id in the store (None for the settings record and anything else).
pub fn thing_id(local: &str) -> Option<&str> {
    local.strip_prefix("t-").filter(|id| crate::ids::is_id(id))
}

/// A record's id on the server: the person's id, a dot, and its id in the store.
pub fn server_id(person: &str, local: &str) -> String {
    format!("{person}.{local}")
}

/// A server id as the store's, when it's the person's own (None for anyone else's, or one Price Tracker doesn't
/// keep).
pub fn from_server(person: &str, id: &str) -> Option<String> {
    let rest = id.strip_prefix(person)?.strip_prefix('.')?;
    (rest == SETTINGS || thing_id(rest).is_some()).then(|| rest.to_string())
}

/// A thing as it arrives from another device, given the one here: the newer one wins, and either way both devices'
/// price histories are kept. `mine_waiting`: this phone's has a change not sent yet.
pub fn arriving(mine: Option<&Thing>, theirs: &Thing, mine_waiting: bool) -> Thing {
    match mine {
        None => theirs.clone(),
        Some(m) if mine_waiting && m.updated > theirs.updated => m.with_histories_of(theirs),
        Some(m) => m.take_in(theirs),
    }
}

/// Whether a check's result changes what's sent (a check that found nothing new isn't sent).
pub fn worth_sending(before: &crate::model::Link, after: &crate::model::Link) -> bool {
    before.price != after.price
        || before.was != after.was
        || before.in_stock != after.in_stock
        || before.history != after.history
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{link, quiet, thing};

    #[test]
    fn ids_both_ways() {
        let id = "0b6b1c8e-1f2a-4c3d-9e8f-123456789abc";
        assert_eq!(server_id("p1", &local_id(id)), format!("p1.t-{id}"));
        assert_eq!(from_server("p1", &format!("p1.t-{id}")), Some(local_id(id)));
        assert_eq!(
            from_server("p1", "p1.settings").as_deref(),
            Some("settings")
        );
        assert_eq!(from_server("p1", &format!("p2.t-{id}")), None);
        assert_eq!(from_server("p1", "p1.other"), None);
        assert_eq!(thing_id(&local_id(id)), Some(id));
        assert_eq!(thing_id(SETTINGS), None);
    }

    #[test]
    fn the_newer_wins_and_histories_are_kept() {
        let mut mine = thing(vec![link("a", &[(1, 10_000), (5, 9_000)])], quiet());
        mine.updated = 10;
        let mut theirs = thing(vec![link("a", &[(1, 10_000), (6, 8_000)])], quiet());
        theirs.name = "Theirs".into();
        theirs.updated = 20;
        let got = arriving(Some(&mine), &theirs, true);
        assert_eq!(got.name, "Theirs");
        assert_eq!(got.links[0].history.len(), 3);
        mine.updated = 30;
        let kept = arriving(Some(&mine), &theirs, true);
        assert_eq!(kept.name, "Laptop");
        assert_eq!(kept.links[0].history.len(), 3);
        assert_eq!(arriving(Some(&mine), &theirs, false).name, "Theirs");
        assert_eq!(arriving(None, &theirs, false), theirs);
    }
}
