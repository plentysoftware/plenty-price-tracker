//! What to tell the person after a check (0.1.0's `Decide` and the notification's words): one [`Told`] for each
//! thing with something to say, and how many go in one notification.

use crate::model::{Link, Thing};
use crate::money::Cents;
use crate::words::{fill, w};

/// Why the person is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// At or below their price.
    Below,
    /// A shop put it on sale.
    Sale,
    /// The lowest price yet.
    Lowest,
    /// Back in stock.
    Stock,
    /// A price went down.
    Down,
    /// A price went up.
    Up,
    /// A shop's price couldn't be read three checks in a row.
    Unreadable,
}

/// One thing to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The thing, after the check.
    pub thing: Thing,
    /// Why, most important first.
    pub why: Vec<Why>,
    /// The link it's about.
    pub link: Option<Link>,
    /// That link's price before the check.
    pub before: Option<Cents>,
}

/// What to tell about a thing, given it `before` and `after` a check; `problems`: the person wants to hear when a
/// price can't be read.
pub fn about(before: &Thing, after: &Thing, problems: bool) -> Option<Told> {
    if !after.watching() {
        return None;
    }
    let a = &after.alerts;
    let was = before.best().and_then(|l| l.price);
    let best = after.best();
    let now = best.and_then(|l| l.price);
    let old = |l: &Link| before.links.iter().find(|x| x.id == l.id);
    let mut why = Vec::new();
    if let (Some(below), Some(n)) = (a.below, now) {
        if n <= below && was.is_none_or(|w| w > below) {
            why.push(Why::Below);
        }
    }
    let sale = after
        .links
        .iter()
        .find(|l| l.on_sale() && old(l).is_some_and(|o| o.price.is_some() && !o.on_sale()));
    if a.sale && sale.is_some() {
        why.push(Why::Sale);
    }
    if let (true, Some(n), Some(low)) = (a.lowest, now, before.lowest_ever()) {
        if n < low {
            why.push(Why::Lowest);
        }
    }
    let back = after
        .links
        .iter()
        .find(|l| l.in_stock == Some(true) && old(l).is_some_and(|o| o.in_stock == Some(false)));
    if a.stock && back.is_some() {
        why.push(Why::Stock);
    }
    let moved = after
        .links
        .iter()
        .find(|l| match (l.price, old(l).and_then(|o| o.price)) {
            (Some(p), Some(o)) => p != o,
            _ => false,
        });
    if let (true, Some(m)) = (a.any, moved) {
        let o = old(m).and_then(|o| o.price).unwrap_or(0);
        why.push(if m.price.unwrap_or(0) < o {
            Why::Down
        } else {
            Why::Up
        });
    }
    if let Some(first) = why.first() {
        let link = match first {
            Why::Below | Why::Lowest => best,
            Why::Sale => sale,
            Why::Stock => back,
            _ => moved,
        };
        return Some(Told {
            thing: after.clone(),
            why,
            before: link.and_then(old).and_then(|o| o.price),
            link: link.cloned(),
        });
    }
    // can't be read three checks in a row: said once
    let stuck = after
        .links
        .iter()
        .find(|l| l.notes.fails == 3 && old(l).is_some_and(|o| o.notes.fails == 2));
    match (problems, stuck) {
        (true, Some(s)) => Some(Told {
            thing: after.clone(),
            why: vec![Why::Unreadable],
            link: Some(s.clone()),
            before: None,
        }),
        _ => None,
    }
}

/// Whether a check's news goes in one notification: when there's more than one and the person asked for that, or
/// there are more than four.
pub fn together(count: usize, asked: bool) -> bool {
    count > 1 && (asked || count > 4)
}

/// A notification's title and words. `price` writes an amount in the link's currency.
pub fn words(t: &Told, price: &dyn Fn(Cents, &str) -> String) -> (String, String) {
    let thing = &t.thing;
    let l = t.link.as_ref();
    if t.why.first() == Some(&Why::Unreadable) {
        return (
            fill("pt_n_unreadable", &[&thing.name]),
            fill("pt_n_unreadable_text", &[l.map_or("", |l| l.shop.as_str())]),
        );
    }
    let cur = l.map_or("", |l| l.currency.as_str());
    let title = match l.and_then(|l| l.price.map(|p| (l, p))) {
        Some((l, p)) => fill("pt_n_title", &[&thing.name, &price(p, cur), &l.shop]),
        None => thing.name.clone(),
    };
    let mut parts = Vec::new();
    for why in &t.why {
        match why {
            Why::Below => {
                if let Some(b) = thing.alerts.below {
                    parts.push(fill("pt_n_below", &[&price(b, cur)]));
                }
            }
            Why::Sale => parts.push(match l.filter(|l| l.on_sale()).and_then(|l| l.was) {
                Some(was) => fill("pt_n_sale_was", &[&price(was, cur)]),
                None => w("pt_n_sale"),
            }),
            Why::Lowest => parts.push(w("pt_n_lowest")),
            Why::Stock => parts.push(w("pt_n_stock")),
            _ => {}
        }
    }
    if let (Some(before), Some(now)) = (t.before, l.and_then(|l| l.price)) {
        if before != now {
            let key = if now < before { "pt_n_down" } else { "pt_n_up" };
            parts.insert(0, fill(key, &[&price((now - before).abs(), cur)]));
        }
    }
    (title, parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{link, quiet, thing};
    use crate::model::{Alerts, STOPPED};

    #[test]
    fn below() {
        let a = Alerts {
            below: Some(9_500),
            ..quiet()
        };
        let b = thing(vec![link("a", &[(1, 10_000)])], a.clone());
        let at = |p| thing(vec![link("a", &[(1, 10_000), (2, p)])], a.clone());
        assert_eq!(about(&b, &at(9_500), true).unwrap().why, vec![Why::Below]);
        assert_eq!(about(&b, &at(9_600), true), None);
        // said once, not every day it stays there
        assert_eq!(about(&at(9_500), &at(9_400), true), None);
    }

    #[test]
    fn any_change() {
        let a = Alerts {
            any: true,
            ..quiet()
        };
        let b = thing(vec![link("a", &[(1, 10_000)])], a.clone());
        let to = |p| thing(vec![link("a", &[(1, 10_000), (2, p)])], a.clone());
        assert_eq!(about(&b, &to(11_000), true).unwrap().why, vec![Why::Up]);
        assert_eq!(about(&b, &to(9_000), true).unwrap().why, vec![Why::Down]);
        assert_eq!(about(&b, &b, true), None);
        // the first price isn't a change
        assert_eq!(
            about(&thing(vec![link("a", &[])], a.clone()), &b, true),
            None
        );
        let mut stopped = to(9_000);
        stopped.archived = STOPPED.into();
        assert_eq!(about(&b, &stopped, true), None);
    }

    #[test]
    fn sale_lowest_and_stock() {
        let a = Alerts {
            sale: true,
            lowest: true,
            stock: true,
            ..quiet()
        };
        let mut l = link("a", &[(1, 10_000)]);
        l.in_stock = Some(false);
        let b = thing(vec![l], a.clone());
        let mut m = link("a", &[(1, 10_000), (2, 8_000)]);
        m.was = Some(10_000);
        m.in_stock = Some(true);
        let c = thing(vec![m], a);
        assert_eq!(
            about(&b, &c, true).unwrap().why,
            vec![Why::Sale, Why::Lowest, Why::Stock]
        );
        assert_eq!(about(&c, &c, true), None);
    }

    #[test]
    fn unreadable_is_said_once() {
        let t = |n| {
            let mut l = link("a", &[(1, 500)]);
            l.notes.fails = n;
            l.notes.problem = "blocked".into();
            thing(vec![l], quiet())
        };
        assert_eq!(
            about(&t(2), &t(3), true).unwrap().why,
            vec![Why::Unreadable]
        );
        assert_eq!(about(&t(3), &t(4), true), None);
        assert_eq!(about(&t(2), &t(3), false), None);
    }

    #[test]
    fn the_notifications_words() {
        let a = Alerts {
            sale: true,
            ..quiet()
        };
        let b = thing(vec![link("jb", &[(1, 10_000)])], a.clone());
        let mut m = link("jb", &[(1, 10_000), (2, 8_000)]);
        m.was = Some(10_000);
        let told = about(&b, &thing(vec![m], a), true).unwrap();
        let money = |c: Cents, _: &str| format!("${}", c / 100);
        let (title, text) = words(&told, &money);
        assert_eq!(title, "Laptop: $80 at jb");
        assert_eq!(text, "Down $20. On sale, was $100.");
        assert!(together(5, false));
        assert!(together(2, true));
        assert!(!together(1, true));
    }
}
