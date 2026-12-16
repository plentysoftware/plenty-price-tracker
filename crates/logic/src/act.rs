//! The changes people make (0.1.0's screens' actions, with the Standard's fixes): adding and changing a thing,
//! deleting straight to the bin with Undo (no question; the bin explained once), removing a shop with Undo, typing a
//! price, Read the price with me, Check it by itself, I bought it, Stop watching, Watch again, the alerts, and a
//! thing sent from another phone. Every change to what's sent moves the thing's `updated` on.

use pricetracker::data;
use pricetracker::model::{Alerts, Link, Thing, BOUGHT, MAX_LINKS, STOPPED};
use pricetracker::money::Cents;
use pricetracker::reading::Reading;
use pricetracker::web;

use crate::keep::{Kept, Problem};
use crate::{fill, w};

/// A new thing to add, its alerts as Settings › Notifications says new ones start.
pub fn new_thing(k: &Kept, now: i64) -> Thing {
    Thing::new(now, k.state.prefs.new_alerts())
}

/// What adding links from some text did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// These links are new (their prices still to be read).
    Links(Vec<Link>),
    /// There's no web link in it.
    NotALink,
    /// They're all there already.
    AlreadyThere,
}

/// Every web link in `text` (pasted, typed or shared) that the thing doesn't have yet, at most 20 links in all.
pub fn links_in(t: &Thing, text: &str) -> Added {
    let mut urls = web::find_all(text);
    if urls.is_empty() {
        urls.extend(web::clean(text));
    }
    if urls.is_empty() {
        return Added::NotALink;
    }
    let fresh: Vec<Link> = urls
        .iter()
        .filter(|u| !t.links.iter().any(|l| &l.url == *u))
        .take(MAX_LINKS.saturating_sub(t.links.len()))
        .map(|u| Link::new(u))
        .collect();
    if fresh.is_empty() {
        Added::AlreadyThere
    } else {
        Added::Links(fresh)
    }
}

/// Why a form can't be saved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotYet {
    /// "Say what it is first."
    NoName,
    /// "Add a link to it at a shop first."
    NoLink,
}

impl NotYet {
    /// What to say.
    pub fn words(&self) -> String {
        w(match self {
            NotYet::NoName => "pt_needs_name",
            NotYet::NoLink => "pt_needs_link",
        })
    }
}

/// Saves the add or change form's thing. A missing name is the first shop's (once its price has been read). A
/// check may have read something newer while the form was open: that's kept. Returns the thing saved.
pub fn save_form(
    k: &mut Kept,
    form: &Thing,
    reading: bool,
    now: i64,
) -> Result<Thing, Result<NotYet, Problem>> {
    let mut t = form.clone();
    t.name = t.name.trim().to_string();
    if t.name.is_empty() && !reading {
        t.name = t.links.first().map(|l| l.shop.clone()).unwrap_or_default();
    }
    if t.name.is_empty() {
        return Err(Ok(NotYet::NoName));
    }
    if t.links.is_empty() {
        return Err(Ok(NotYet::NoLink));
    }
    if let Some(here) = k.thing(&t.id, now) {
        for l in &mut t.links {
            if let Some(h) = here
                .links
                .iter()
                .find(|x| x.id == l.id && x.notes.checked > l.notes.checked)
            {
                *l = h.clone();
            }
        }
    }
    t.updated = now;
    k.put(&t, now).map_err(Err)?;
    Ok(t)
}

/// Whether the form has changes worth asking about when leaving.
pub fn form_changed(before: &Thing, now: &Thing, is_new: bool) -> bool {
    if is_new {
        !now.name.trim().is_empty() || !now.links.is_empty()
    } else {
        before.data() != now.data()
    }
}

/// Deletes a thing: straight into the bin. Returns what to say ("Moved to the bin"), and whether the bin should
/// be explained now (the first delete).
pub fn delete(k: &mut Kept, id: &str, now: i64) -> Result<(String, bool), Problem> {
    k.bin(id, now)?;
    let explain = !k.state.bin_explained;
    k.state.bin_explained = true;
    k.save_state()?;
    Ok((w("pt_moved_to_bin"), explain))
}

/// Undo a delete, or Bring it back from the bin.
pub fn bring_back(k: &mut Kept, id: &str, now: i64) -> Result<(), Problem> {
    k.bring_back(id, now)
}

/// Removes a shop from a thing; gives back the link and where it was, for Undo, and what to say.
pub fn remove_link(
    k: &mut Kept,
    thing_id: &str,
    link_id: &str,
    now: i64,
) -> Result<Option<(Link, usize, String)>, Problem> {
    let mut out = None;
    k.change(thing_id, now, true, |t| {
        if let Some(i) = t.links.iter().position(|l| l.id == link_id) {
            let l = t.links.remove(i);
            out = Some((l.clone(), i, fill("pt_removed_shop", &[&l.shop])));
        }
    })?;
    Ok(out)
}

/// Undo removing a shop: it goes back where it was.
pub fn put_link_back(
    k: &mut Kept,
    thing_id: &str,
    link: &Link,
    at: usize,
    now: i64,
) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| {
        if !t.links.iter().any(|l| l.id == link.id) {
            let i = at.min(t.links.len());
            t.links.insert(i, link.clone());
        }
    })?;
    Ok(())
}

fn on_link(
    k: &mut Kept,
    thing_id: &str,
    link_id: &str,
    now: i64,
    f: impl FnOnce(&Link) -> Link,
) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| {
        if let Some(l) = t.links.iter_mut().find(|l| l.id == link_id) {
            *l = f(l);
        }
    })?;
    Ok(())
}

/// A price the person typed: it stays as typed, and isn't checked, until Check it by itself.
pub fn type_price(
    k: &mut Kept,
    thing_id: &str,
    link_id: &str,
    price: Cents,
    now: i64,
) -> Result<(), Problem> {
    on_link(k, thing_id, link_id, now, |l| Link {
        manual: true,
        ..l.typed(price, now)
    })
}

/// Back to reading the price every day.
pub fn check_itself(k: &mut Kept, thing_id: &str, link_id: &str, now: i64) -> Result<(), Problem> {
    on_link(k, thing_id, link_id, now, |l| Link {
        manual: false,
        ..l.clone()
    })
}

/// The price on the page the person had open (Read the price with me): they've looked at it, so a big jump is
/// taken at once.
pub fn use_page(
    k: &mut Kept,
    thing_id: &str,
    link_id: &str,
    r: &Reading,
    now: i64,
) -> Result<(), Problem> {
    let mut sure = r.clone();
    sure.guess = false;
    on_link(k, thing_id, link_id, now, |l| {
        let mut x = l.clone();
        x.notes.odd = Some(r.price);
        x.manual = false;
        x.read(&sure, now)
    })
}

/// A typed amount as cents, or None when it isn't a price.
pub fn typed_amount(s: &str) -> Option<Cents> {
    pricetracker::money::from_written(s).filter(|c| *c > 0)
}

/// I bought it: into the archive with what was paid and where.
pub fn bought(
    k: &mut Kept,
    thing_id: &str,
    paid: Cents,
    shop: &str,
    now: i64,
) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| {
        t.archived = BOUGHT.into();
        t.archived_at = now;
        t.paid = Some(paid);
        t.paid_shop = shop.chars().take(60).collect();
    })?;
    Ok(())
}

/// Stop watching: into the archive.
pub fn stop(k: &mut Kept, thing_id: &str, now: i64) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| {
        t.archived = STOPPED.into();
        t.archived_at = now;
        t.paid = None;
        t.paid_shop.clear();
    })?;
    Ok(())
}

/// Watch again: out of the archive.
pub fn watch_again(k: &mut Kept, thing_id: &str, now: i64) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| {
        t.archived.clear();
        t.archived_at = 0;
        t.paid = None;
        t.paid_shop.clear();
    })?;
    Ok(())
}

/// Changes a thing's alerts.
pub fn set_alerts(k: &mut Kept, thing_id: &str, a: Alerts, now: i64) -> Result<(), Problem> {
    k.change(thing_id, now, true, |t| t.alerts = a)?;
    Ok(())
}

/// A thing sent from another phone (`PLENTYPRICE1:`): added, with the alerts new things start with. None when the
/// text isn't one.
pub fn take_sent(k: &mut Kept, text: &str, now: i64) -> Option<String> {
    let t = data::from_sent(text, now, k.state.prefs.new_alerts())?;
    k.put(&t, now).ok()?;
    Some(data::added_words(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pricetracker::reading::Reading;

    #[test]
    fn a_thing_from_adding_to_the_archive() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let mut t = new_thing(&k, 1);
        assert_eq!(save_form(&mut k, &t, false, 1), Err(Ok(NotYet::NoName)));
        match links_in(
            &t,
            "Look: https://www.jbhifi.com.au/x?utm_source=a and jbhifi.com.au/y",
        ) {
            Added::Links(l) => t.links.extend(l),
            other => panic!("{other:?}"),
        }
        assert_eq!(t.links.len(), 1);
        assert_eq!(
            links_in(&t, "https://www.jbhifi.com.au/x"),
            Added::AlreadyThere
        );
        assert_eq!(links_in(&t, "hello"), Added::NotALink);
        let saved = save_form(&mut k, &t, false, 2).unwrap();
        assert_eq!(saved.name, "JB Hi-Fi");
        let lid = saved.links[0].id.clone();
        type_price(&mut k, &saved.id, &lid, 99_900, 3).unwrap();
        let l = &k.thing(&saved.id, 4).unwrap().links[0];
        assert!(l.manual);
        assert_eq!(l.price, Some(99_900));
        use_page(
            &mut k,
            &saved.id,
            &lid,
            &Reading {
                price: 1_000,
                guess: true,
                ..Reading::default()
            },
            5,
        )
        .unwrap();
        let l = &k.thing(&saved.id, 6).unwrap().links[0];
        assert_eq!(
            (l.price, l.manual, l.notes.guess),
            (Some(1_000), false, false)
        );
        let (link, at, said) = remove_link(&mut k, &saved.id, &lid, 7).unwrap().unwrap();
        assert_eq!(said, "Removed JB Hi-Fi");
        assert!(k.thing(&saved.id, 8).unwrap().links.is_empty());
        put_link_back(&mut k, &saved.id, &link, at, 9).unwrap();
        assert_eq!(k.thing(&saved.id, 10).unwrap().links.len(), 1);
        bought(&mut k, &saved.id, 95_000, "JB Hi-Fi", 11).unwrap();
        assert!(!k.thing(&saved.id, 12).unwrap().watching());
        watch_again(&mut k, &saved.id, 13).unwrap();
        assert!(k.thing(&saved.id, 14).unwrap().watching());
        let (said, explain) = delete(&mut k, &saved.id, 15).unwrap();
        assert_eq!(said, "Moved to the bin");
        assert!(explain);
        assert!(!delete(&mut k, &saved.id, 16).unwrap().1);
        bring_back(&mut k, &saved.id, 17).unwrap();
        assert_eq!(k.things(18).len(), 1);
        // back on Watching as it was: counted, and with when it was last checked (the Watching line reads both)
        let back = k.things(18);
        assert!(back[0].watching());
        assert_ne!(back[0].links[0].notes.checked, 0);
        assert_eq!(typed_amount("$1,299.50"), Some(129_950));
        assert_eq!(typed_amount("free"), None);
    }
}
