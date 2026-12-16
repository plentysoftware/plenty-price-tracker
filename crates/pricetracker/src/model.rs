//! Things and their shops' links (0.1.0's `Model`), in the shapes 0.1.0 kept and sent them.
//!
//! A [`Thing`] is something to buy; each [`Link`] is one shop's page for it, with its price, the shop's "was" price,
//! stock, currency and a history of the price's changes. A link's [`Notes`] are this phone's own (when it was last
//! checked, any problem): kept on the phone, never sent.

use serde_json::{json, Map, Value};

use crate::money::{self, Cents};
use crate::reading::{Problem, Reading};
use crate::{ids, web, DAY};

/// The most price changes kept for a link.
pub const MAX_POINTS: usize = 500;
/// The most links a thing has.
pub const MAX_LINKS: usize = 20;
/// The longest name.
pub const MAX_NAME: usize = 200;
/// An archived thing that was bought.
pub const BOUGHT: &str = "bought";
/// An archived thing no longer watched.
pub const STOPPED: &str = "stopped";

/// A price at a moment: kept when the price changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// When (ms since 1970).
    pub at: i64,
    /// The price.
    pub price: Cents,
}

/// This phone's own notes about a link (0.1.0 kept them in the link on this phone only).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notes {
    /// When it was last checked (0: never).
    pub checked: i64,
    /// Why the last check couldn't read it ([`Problem::key`]), or "".
    pub problem: String,
    /// Checks in a row that couldn't read it.
    pub fails: i32,
    /// A wild price waiting for a second look.
    pub odd: Option<Cents>,
    /// The price was read from the page's words.
    pub guess: bool,
}

/// One shop's page for a thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Its id.
    pub id: String,
    /// The page (always clean, https).
    pub url: String,
    /// The shop's name.
    pub shop: String,
    /// The price now.
    pub price: Option<Cents>,
    /// The "was" price while it's on sale.
    pub was: Option<Cents>,
    /// Whether the shop has it, when it says.
    pub in_stock: Option<bool>,
    /// Its currency, or "".
    pub currency: String,
    /// The price's changes, oldest first.
    pub history: Vec<Point>,
    /// The person types this one's price: it's never checked.
    pub manual: bool,
    /// This phone's own notes.
    pub notes: Notes,
}

impl Link {
    /// A new link to a page (already clean), its shop named from the address.
    pub fn new(url: &str) -> Link {
        Link {
            id: ids::new_id(),
            url: url.to_string(),
            shop: web::shop_name(url),
            price: None,
            was: None,
            in_stock: None,
            currency: String::new(),
            history: Vec::new(),
            manual: false,
            notes: Notes::default(),
        }
    }

    /// On sale: a "was" price above the price.
    pub fn on_sale(&self) -> bool {
        matches!((self.price, self.was), (Some(p), Some(w)) if w > p)
    }

    /// The price as of `at`, from the history (None before the first).
    pub fn price_at(&self, at: i64) -> Option<Cents> {
        self.history
            .iter()
            .rev()
            .find(|p| p.at <= at)
            .map(|p| p.price)
    }

    /// After a check that read a price. A wild jump (to under a fifth, or over five times) waits for a second look.
    pub fn read(&self, r: &Reading, now: i64) -> Link {
        let wild = self
            .price
            .is_some_and(|old| r.price * 5 < old || r.price > old * 5);
        if wild && self.notes.odd != Some(r.price) {
            let mut l = self.clone();
            l.notes.checked = now;
            l.notes.problem = Problem::Odd.key().into();
            l.notes.odd = Some(r.price);
            return l;
        }
        Link {
            price: Some(r.price),
            was: r.was.filter(|w| *w > r.price),
            in_stock: r.in_stock,
            currency: if r.currency.is_empty() {
                self.currency.clone()
            } else {
                r.currency.clone()
            },
            history: add_point(
                &self.history,
                Point {
                    at: now,
                    price: r.price,
                },
            ),
            notes: Notes {
                checked: now,
                problem: String::new(),
                fails: 0,
                odd: None,
                guess: r.guess,
            },
            ..self.clone()
        }
    }

    /// After a check that couldn't. Being offline doesn't count against the shop.
    pub fn failed(&self, p: Problem, now: i64) -> Link {
        let mut l = self.clone();
        if p == Problem::Offline {
            if l.notes.problem.is_empty() {
                l.notes.problem = p.key().into();
            }
        } else {
            l.notes.checked = now;
            l.notes.problem = p.key().into();
            l.notes.fails += 1;
        }
        l
    }

    /// A price the person typed.
    pub fn typed(&self, p: Cents, now: i64) -> Link {
        Link {
            price: Some(p),
            was: None,
            history: add_point(&self.history, Point { at: now, price: p }),
            notes: Notes {
                checked: now,
                ..Notes::default()
            },
            ..self.clone()
        }
    }

    /// The link as 0.1.0 wrote it: `local` adds this phone's own notes (its file), else what's sent.
    pub fn to_json(&self, local: bool) -> Value {
        let mut o = Map::new();
        o.insert("id".into(), json!(self.id));
        o.insert("url".into(), json!(self.url));
        o.insert("shop".into(), json!(self.shop));
        o.insert("price".into(), money::opt_json(self.price));
        o.insert("was".into(), money::opt_json(self.was));
        o.insert(
            "inStock".into(),
            self.in_stock.map_or(Value::Null, Value::Bool),
        );
        o.insert("currency".into(), json!(self.currency));
        o.insert("manual".into(), json!(self.manual));
        o.insert(
            "history".into(),
            Value::Array(
                self.history
                    .iter()
                    .map(|p| json!([p.at, money::to_json(p.price)]))
                    .collect(),
            ),
        );
        if local {
            o.insert("checked".into(), json!(self.notes.checked));
            o.insert("problem".into(), json!(self.notes.problem));
            o.insert("fails".into(), json!(self.notes.fails));
            o.insert("odd".into(), money::opt_json(self.notes.odd));
            o.insert("guess".into(), json!(self.notes.guess));
        }
        Value::Object(o)
    }

    /// Reads a link (0.1.0's rules). None for anything that isn't a web page: a file from somewhere else can't slip
    /// another kind of address in.
    pub fn from_json(o: &Map<String, Value>) -> Option<Link> {
        let url = web::clean(&str_of(o, "url"))?;
        let mut history: Vec<Point> = o
            .get("history")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        let p = p.as_array()?;
                        let at = p.first().and_then(Value::as_i64).unwrap_or(0);
                        let price = p.get(1).and_then(money::read)?;
                        (at > 0).then_some(Point { at, price })
                    })
                    .collect()
            })
            .unwrap_or_default();
        history.sort_by_key(|p| p.at);
        keep_last(&mut history);
        let id = str_of(o, "id");
        let shop: String = str_of(o, "shop").chars().take(60).collect();
        let currency = str_of(o, "currency");
        Some(Link {
            id: if (1..=64).contains(&id.chars().count()) {
                id
            } else {
                ids::new_id()
            },
            shop: if shop.is_empty() {
                web::shop_name(&url)
            } else {
                shop
            },
            url,
            price: o.get("price").and_then(money::read),
            was: o.get("was").and_then(money::read),
            in_stock: o.get("inStock").and_then(bool_of),
            currency: if currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase()) {
                currency
            } else {
                String::new()
            },
            history,
            manual: o.get("manual").and_then(bool_of).unwrap_or(false),
            notes: Notes {
                checked: o.get("checked").and_then(Value::as_i64).unwrap_or(0),
                problem: str_of(o, "problem").chars().take(20).collect(),
                fails: o
                    .get("fails")
                    .and_then(Value::as_i64)
                    .map_or(0, |f| f.clamp(0, i64::from(i32::MAX)) as i32),
                odd: o.get("odd").and_then(money::read),
                guess: o.get("guess").and_then(bool_of).unwrap_or(false),
            },
        })
    }
}

/// A value as text (`optString`: "" when missing or null).
pub(crate) fn str_of(o: &Map<String, Value>, key: &str) -> String {
    match o.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(v) => v.to_string(),
    }
}

/// A true or false as 0.1.0 read one (`optBoolean`: also "true" and "false" as words).
pub(crate) fn bool_of(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Value::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

fn keep_last(h: &mut Vec<Point>) {
    if h.len() > MAX_POINTS {
        h.drain(..h.len() - MAX_POINTS);
    }
}

/// Adds a point when the price changed (the newest [`MAX_POINTS`] are kept).
pub fn add_point(h: &[Point], p: Point) -> Vec<Point> {
    let mut out = h.to_vec();
    if out.last().map(|l| l.price) != Some(p.price) {
        out.push(p);
        keep_last(&mut out);
    }
    out
}

/// Two phones' histories as one, in order, without repeats of the same price.
pub fn merge(a: &[Point], b: &[Point]) -> Vec<Point> {
    let mut all: Vec<Point> = Vec::new();
    for p in a.iter().chain(b) {
        if !all.contains(p) {
            all.push(*p);
        }
    }
    all.sort_by_key(|p| p.at);
    let mut out: Vec<Point> = Vec::new();
    for p in all {
        if out.last().map(|l| l.price) != Some(p.price) {
            out.push(p);
        }
    }
    keep_last(&mut out);
    out
}

/// When to tell the person about a thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alerts {
    /// At this price or less (None: off).
    pub below: Option<Cents>,
    /// It goes on sale.
    pub sale: bool,
    /// Any price changes.
    pub any: bool,
    /// It's the lowest yet.
    pub lowest: bool,
    /// It's back in stock.
    pub stock: bool,
}

impl Default for Alerts {
    fn default() -> Self {
        Alerts {
            below: None,
            sale: true,
            any: true,
            lowest: true,
            stock: false,
        }
    }
}

impl Alerts {
    /// As 0.1.0 wrote them.
    pub fn to_json(&self) -> Value {
        json!({
            "below": money::opt_json(self.below),
            "sale": self.sale,
            "any": self.any,
            "lowest": self.lowest,
            "stock": self.stock,
        })
    }

    /// Reads them (the defaults where missing).
    pub fn from_json(o: Option<&Map<String, Value>>) -> Alerts {
        let Some(o) = o else { return Alerts::default() };
        let b = |k: &str, d: bool| o.get(k).and_then(bool_of).unwrap_or(d);
        Alerts {
            below: o.get("below").and_then(money::read),
            sale: b("sale", true),
            any: b("any", true),
            lowest: b("lowest", true),
            stock: b("stock", false),
        }
    }
}

/// A change in the best price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// When.
    pub at: i64,
    /// By how much (below 0: down).
    pub by: Cents,
}

/// Something to buy, and every shop's page for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    /// Its id.
    pub id: String,
    /// What it is.
    pub name: String,
    /// Each shop's page.
    pub links: Vec<Link>,
    /// When to tell.
    pub alerts: Alerts,
    /// "" (watching), [`BOUGHT`] or [`STOPPED`].
    pub archived: String,
    /// When it went to the archive.
    pub archived_at: i64,
    /// What was paid.
    pub paid: Option<Cents>,
    /// Where it was bought.
    pub paid_shop: String,
    /// Its picture's address at the shop.
    pub image: String,
    /// When it was added.
    pub created: i64,
    /// When it last changed.
    pub updated: i64,
}

impl Thing {
    /// A new thing to watch.
    pub fn new(now: i64, alerts: Alerts) -> Thing {
        Thing {
            id: ids::new_id(),
            name: String::new(),
            links: Vec::new(),
            alerts,
            archived: String::new(),
            archived_at: 0,
            paid: None,
            paid_shop: String::new(),
            image: String::new(),
            created: now,
            updated: now,
        }
    }

    /// Being watched (not in the archive).
    pub fn watching(&self) -> bool {
        self.archived.is_empty()
    }

    /// Links whose prices can be compared: the ones in the first price's currency.
    fn comparable(&self) -> Vec<&Link> {
        let priced: Vec<&Link> = self.links.iter().filter(|l| l.price.is_some()).collect();
        let cur = priced
            .first()
            .map(|l| l.currency.clone())
            .unwrap_or_default();
        priced
            .into_iter()
            .filter(|l| l.currency == cur || l.currency.is_empty() || cur.is_empty())
            .collect()
    }

    /// The cheapest shop now (one that has it, if any do).
    pub fn best(&self) -> Option<&Link> {
        let all = self.comparable();
        let have: Vec<&Link> = all
            .iter()
            .copied()
            .filter(|l| l.in_stock != Some(false))
            .collect();
        let from = if have.is_empty() { all } else { have };
        let mut best: Option<&Link> = None;
        for l in from {
            if best.is_none_or(|b| l.price < b.price) {
                best = Some(l);
            }
        }
        best
    }

    fn all_prices(&self) -> Vec<Cents> {
        self.comparable()
            .iter()
            .flat_map(|l| l.history.iter().map(|p| p.price).chain(l.price))
            .collect()
    }

    /// The lowest price yet.
    pub fn lowest_ever(&self) -> Option<Cents> {
        self.all_prices().into_iter().min()
    }

    /// The highest price yet.
    pub fn highest_ever(&self) -> Option<Cents> {
        self.all_prices().into_iter().max()
    }

    /// The best price when it was first watched (the first day's prices).
    pub fn first_best(&self) -> Option<Cents> {
        let firsts: Vec<Point> = self
            .comparable()
            .iter()
            .filter_map(|l| l.history.first().copied())
            .collect();
        let start = firsts.iter().map(|p| p.at).min()?;
        firsts
            .iter()
            .filter(|p| p.at <= start + DAY)
            .map(|p| p.price)
            .min()
    }

    /// What was saved: the best price when watching started, less what was paid (None when there's nothing to say).
    pub fn saved(&self) -> Option<Cents> {
        let s = self.first_best()? - self.paid?;
        (s > 0).then_some(s)
    }

    /// The latest change in the best price in the last `days` days. A shop newly added isn't a change: only shops
    /// that already had a price are compared, before and after.
    pub fn last_change(&self, now: i64, days: i64) -> Option<Change> {
        let all = self.comparable();
        let mut times: Vec<i64> = all
            .iter()
            .flat_map(|l| l.history.iter().skip(1).map(|p| p.at))
            .filter(|t| *t >= now - days * DAY && *t <= now)
            .collect();
        times.sort_unstable_by(|a, b| b.cmp(a));
        times.dedup();
        for t in times {
            let had: Vec<&&Link> = all.iter().filter(|l| l.price_at(t - 1).is_some()).collect();
            let Some(before) = had.iter().filter_map(|l| l.price_at(t - 1)).min() else {
                continue;
            };
            let Some(after) = had.iter().filter_map(|l| l.price_at(t)).min() else {
                continue;
            };
            if after != before {
                return Some(Change {
                    at: t,
                    by: after - before,
                });
            }
        }
        None
    }

    /// Whether a shop's price can't be read and the person should have a look.
    pub fn needs_look(&self) -> bool {
        self.links.iter().any(|l| {
            !l.manual
                && !l.notes.problem.is_empty()
                && l.notes.problem != Problem::Offline.key()
                && (l.price.is_none() || l.notes.fails >= 3)
        })
    }

    /// Whether it matches a search (its name or a shop's, any case).
    pub fn matches(&self, q: &str) -> bool {
        let q = q.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self
                .links
                .iter()
                .any(|l| l.shop.to_lowercase().contains(&q))
    }

    /// How it's kept on Plenty Connect, other devices and in backups (0.1.0's `data()`).
    pub fn data(&self) -> Value {
        self.json(false)
    }

    /// As 0.1.0 kept it in its own file, this phone's notes in each link (without `rev` and `dirty`).
    pub fn local_json(&self) -> Value {
        self.json(true)
    }

    fn json(&self, local: bool) -> Value {
        let mut o = Map::new();
        o.insert("kind".into(), json!("thing"));
        o.insert("id".into(), json!(self.id));
        o.insert("name".into(), json!(self.name));
        o.insert(
            "links".into(),
            Value::Array(self.links.iter().map(|l| l.to_json(local)).collect()),
        );
        o.insert("alerts".into(), self.alerts.to_json());
        o.insert("archived".into(), json!(self.archived));
        o.insert("archivedAt".into(), json!(self.archived_at));
        o.insert("paid".into(), money::opt_json(self.paid));
        o.insert("paidShop".into(), json!(self.paid_shop));
        o.insert("image".into(), json!(self.image));
        o.insert("created".into(), json!(self.created));
        o.insert("updated".into(), json!(self.updated));
        Value::Object(o)
    }

    /// Reads a thing (0.1.0's rules); `now` for a missing date.
    pub fn from_json(v: &Value, now: i64) -> Thing {
        let empty = Map::new();
        let o = v.as_object().unwrap_or(&empty);
        let id = str_of(o, "id");
        let mut links: Vec<Link> = Vec::new();
        for l in o
            .get("links")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_object)
                    .take(MAX_LINKS)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        {
            if let Some(l) = Link::from_json(l) {
                if !links.iter().any(|x| x.id == l.id) {
                    links.push(l);
                }
            }
        }
        let archived = str_of(o, "archived");
        let date = |k: &str| {
            o.get(k)
                .and_then(Value::as_i64)
                .filter(|t| *t > 0)
                .unwrap_or(now)
        };
        Thing {
            id: if ids::is_id(&id) { id } else { ids::new_id() },
            name: str_of(o, "name").chars().take(MAX_NAME).collect(),
            links,
            alerts: Alerts::from_json(o.get("alerts").and_then(Value::as_object)),
            archived: if archived == BOUGHT || archived == STOPPED {
                archived
            } else {
                String::new()
            },
            archived_at: o.get("archivedAt").and_then(Value::as_i64).unwrap_or(0),
            paid: o.get("paid").and_then(money::read),
            paid_shop: str_of(o, "paidShop").chars().take(60).collect(),
            image: web::clean(&str_of(o, "image")).unwrap_or_default(),
            created: date("created"),
            updated: date("updated"),
        }
    }

    /// This thing as it came from another device of the person's (`theirs` won), with this phone's own notes about
    /// each link kept (a new price clears its problem), and both devices' price histories together.
    pub fn take_in(&self, theirs: &Thing) -> Thing {
        let links = theirs
            .links
            .iter()
            .map(|t| match self.links.iter().find(|m| m.id == t.id) {
                None => t.clone(),
                Some(mine) => {
                    let same = t.price == mine.price;
                    Link {
                        history: merge(&mine.history, &t.history),
                        notes: Notes {
                            checked: mine.notes.checked,
                            problem: if same {
                                mine.notes.problem.clone()
                            } else {
                                String::new()
                            },
                            fails: if same { mine.notes.fails } else { 0 },
                            odd: None,
                            guess: mine.notes.guess,
                        },
                        ..t.clone()
                    }
                }
            })
            .collect();
        Thing {
            id: self.id.clone(),
            links,
            ..theirs.clone()
        }
    }

    /// Every link's history merged with the same links' in `other` (Restore, and a newer change kept here).
    pub fn with_histories_of(&self, other: &Thing) -> Thing {
        let mut t = self.clone();
        for l in &mut t.links {
            if let Some(o) = other.links.iter().find(|x| x.id == l.id) {
                l.history = merge(&l.history, &o.history);
            }
        }
        t
    }
}

#[cfg(test)]
pub(crate) mod tests;
