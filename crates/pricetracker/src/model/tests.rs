//! 0.1.0's `ModelTest`, vector for vector (prices in cents).

use super::*;
use crate::DAY;

pub(crate) fn link(id: &str, prices: &[(i64, Cents)]) -> Link {
    Link {
        id: id.into(),
        url: format!("https://{id}.com.au/p"),
        shop: id.into(),
        price: prices.last().map(|p| p.1),
        history: prices
            .iter()
            .map(|(at, price)| Point {
                at: *at,
                price: *price,
            })
            .collect(),
        ..Link::new("https://x.com.au/p")
    }
}

pub(crate) fn thing(links: Vec<Link>, alerts: Alerts) -> Thing {
    Thing {
        id: "t".into(),
        name: "Laptop".into(),
        links,
        alerts,
        ..Thing::new(1, Alerts::default())
    }
}

pub(crate) fn quiet() -> Alerts {
    Alerts {
        below: None,
        sale: false,
        any: false,
        lowest: false,
        stock: false,
    }
}

fn reading(p: Cents) -> Reading {
    Reading {
        price: p,
        ..Reading::default()
    }
}

#[test]
fn best_is_the_cheapest_in_stock() {
    let a = link("a", &[(1, 10_000)]);
    let b = link("b", &[(1, 9_000)]);
    let out = |mut l: Link| {
        l.in_stock = Some(false);
        l
    };
    assert_eq!(
        thing(vec![a.clone(), b.clone()], quiet())
            .best()
            .unwrap()
            .id,
        "b"
    );
    assert_eq!(
        thing(vec![a.clone(), out(b.clone())], quiet())
            .best()
            .unwrap()
            .id,
        "a"
    );
    assert_eq!(thing(vec![out(a), out(b)], quiet()).best().unwrap().id, "b");
    assert!(thing(vec![], quiet()).best().is_none());
}

#[test]
fn another_currency_is_not_compared() {
    let mut a = link("a", &[(1, 10_000)]);
    a.currency = "AUD".into();
    let mut b = link("b", &[(1, 6_000)]);
    b.currency = "USD".into();
    assert_eq!(thing(vec![a, b], quiet()).best().unwrap().id, "a");
}

#[test]
fn last_change_ignores_a_new_shop() {
    let now = 100 * DAY;
    let t = thing(
        vec![
            link("a", &[(90 * DAY, 10_000)]),
            link("b", &[(99 * DAY, 8_000)]),
        ],
        quiet(),
    );
    assert_eq!(t.last_change(now, 7), None);
    let u = thing(
        vec![
            link("a", &[(90 * DAY, 10_000), (99 * DAY, 7_000)]),
            link("b", &[(95 * DAY, 8_000)]),
        ],
        quiet(),
    );
    assert_eq!(
        u.last_change(now, 7),
        Some(Change {
            at: 99 * DAY,
            by: -1_000
        })
    );
    // the dearer shop moving isn't a change in the best price
    let d = thing(
        vec![
            link("a", &[(90 * DAY, 10_000), (99 * DAY, 9_500)]),
            link("b", &[(90 * DAY, 8_000)]),
        ],
        quiet(),
    );
    assert_eq!(d.last_change(now, 7), None);
    // too long ago
    let old = thing(
        vec![link("a", &[(80 * DAY, 10_000), (85 * DAY, 7_000)])],
        quiet(),
    );
    assert_eq!(old.last_change(now, 7), None);
}

#[test]
fn history_keeps_only_changes() {
    let l = link("a", &[])
        .read(&reading(10_000), 1)
        .read(&reading(10_000), 2)
        .read(&reading(9_000), 3);
    assert_eq!(
        l.history,
        vec![
            Point {
                at: 1,
                price: 10_000
            },
            Point {
                at: 3,
                price: 9_000
            }
        ]
    );
}

#[test]
fn a_wild_price_waits_for_a_second_look() {
    let l = link("a", &[(1, 100_000)]);
    let once = l.read(&reading(1_000), 2);
    assert_eq!(once.price, Some(100_000));
    assert_eq!(once.notes.problem, "odd");
    let twice = once.read(&reading(1_000), 3);
    assert_eq!(twice.price, Some(1_000));
    assert_eq!(twice.notes.problem, "");
    assert_eq!(once.read(&reading(100_000), 3).price, Some(100_000));
}

#[test]
fn offline_is_not_the_shops_fault() {
    let l = link("a", &[(1, 500)]);
    assert_eq!(l.failed(Problem::Offline, 9).notes.fails, 0);
    assert_eq!(l.failed(Problem::Blocked, 9).notes.fails, 1);
    assert_eq!(
        l.failed(Problem::Blocked, 9)
            .read(&reading(500), 10)
            .notes
            .fails,
        0
    );
}

#[test]
fn round_trip() {
    let mut l = link("a", &[(5, 10_000), (9, 9_000)]);
    l.was = Some(10_000);
    l.in_stock = Some(true);
    l.currency = "AUD".into();
    l.notes = Notes {
        checked: 9,
        problem: "blocked".into(),
        fails: 2,
        odd: None,
        guess: false,
    };
    let t = thing(
        vec![l],
        Alerts {
            below: Some(5_000),
            ..Alerts::default()
        },
    );
    assert_eq!(Thing::from_json(&t.local_json(), 0), t);
    let sent = Thing::from_json(&t.data(), 0);
    assert_eq!(sent.links[0].notes.checked, 0);
    assert_eq!(sent.links[0].history, t.links[0].history);
}

#[test]
fn a_bad_file_cannot_slip_in_other_addresses() {
    let o: Value = serde_json::from_str(r#"{"name":"x","links":[{"url":"file:///etc/passwd"},{"url":"javascript:alert(1)"},{"url":"https://192.168.1.1/"},{"url":"https://shop.com.au/p","price":-4,"history":[[1,-2],["x"],[5,10]]}],"image":"content://x"}"#).unwrap();
    let t = Thing::from_json(&o, 7);
    assert_eq!(
        t.links.iter().map(|l| l.url.as_str()).collect::<Vec<_>>(),
        ["https://shop.com.au/p"]
    );
    assert_eq!(t.links[0].price, None);
    assert_eq!(
        t.links[0].history,
        vec![Point {
            at: 5,
            price: 1_000
        }]
    );
    assert_eq!(t.image, "");
    assert_eq!(t.created, 7);
}

#[test]
fn histories_from_two_phones_merge() {
    let p = |at, price| Point { at, price };
    let mine = [p(1, 10_000), p(5, 9_000)];
    let theirs = [p(1, 10_000), p(6, 9_000), p(9, 8_000)];
    assert_eq!(
        merge(&mine, &theirs),
        vec![p(1, 10_000), p(5, 9_000), p(9, 8_000)]
    );
}

#[test]
fn take_in_keeps_this_phones_notes() {
    let mut l = link("a", &[(1, 10_000)]);
    l.notes = Notes {
        checked: 7,
        problem: "blocked".into(),
        fails: 3,
        ..Notes::default()
    };
    let mine = thing(vec![l], quiet());
    let mut renamed = thing(vec![link("a", &[(1, 10_000)])], quiet());
    renamed.name = "New name".into();
    let same = mine.take_in(&renamed);
    assert_eq!(same.name, "New name");
    assert_eq!(same.links[0].notes.fails, 3);
    let newer = mine.take_in(&thing(vec![link("a", &[(1, 10_000), (8, 8_000)])], quiet()));
    assert_eq!(newer.links[0].notes.problem, "");
}

#[test]
fn saved_is_from_when_you_started() {
    let mut t = thing(vec![link("a", &[(1, 20_000), (9 * DAY, 15_000)])], quiet());
    t.archived = BOUGHT.into();
    t.paid = Some(14_000);
    assert_eq!(t.saved(), Some(6_000));
    t.paid = Some(25_000);
    assert_eq!(t.saved(), None);
}

#[test]
fn looks_and_searches() {
    let mut l = link("jb", &[]);
    l.notes.problem = "blocked".into();
    let t = thing(vec![l.clone()], quiet());
    assert!(t.needs_look());
    l.notes.problem = "offline".into();
    assert!(!thing(vec![l], quiet()).needs_look());
    assert!(t.matches(" lap"));
    assert!(t.matches("JB"));
    assert!(!t.matches("phone"));
    assert_eq!(t.lowest_ever(), None);
}
