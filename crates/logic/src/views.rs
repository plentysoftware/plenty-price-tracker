//! What each screen shows, in words (0.1.0's `Words` and the drawing parts of its screens): prices in the person's
//! own currency and Format, when a link was checked, the changes, the Watching and Archive lists with their groups,
//! and a thing's own page. Colours and arrows are named here; the screens draw them with Plenty Core's pieces
//! (Android's fonts don't all have ▼ ▲, so changes carry an arrow kind, not a character).

use jiff::tz::TimeZone;
use plenty_ui::region::Region;
use plenty_ui::shared::Shared;
use pricetracker::model::{Change, Link, Thing, BOUGHT, STOPPED};
use pricetracker::reading::Problem;

use crate::keep::Kept;
use crate::{count, fill, w};

/// How things are written: the person's region and Format, and the phone's clock.
pub struct Fmt {
    /// Region and Format.
    pub region: Region,
    /// The phone's time zone.
    pub tz: TimeZone,
    /// Now.
    pub now: i64,
}

impl Fmt {
    /// From what's kept and the phone (`country`: the phone's region).
    pub fn new(k: &Kept, country: &str, tz: TimeZone, now: i64) -> Fmt {
        let shared = Shared::from_prefs(&k.state.shared);
        Fmt {
            region: Region::new(shared.region, country, None, None),
            tz,
            now,
        }
    }

    /// A price: `$1,299` or `$12.50` in the person's own currency; another with its letters (`USD $1,299`).
    pub fn price(&self, c: i64, currency: &str) -> String {
        price_with(
            &self.region.currency(),
            self.region.thousands(),
            c,
            currency,
        )
    }

    fn zoned(&self, at: i64) -> Option<jiff::Zoned> {
        Some(
            jiff::Timestamp::from_millisecond(at)
                .ok()?
                .to_zoned(self.tz.clone()),
        )
    }

    /// A time of day: "6:02 am" or "06:02".
    pub fn time(&self, at: i64) -> String {
        let Some(z) = self.zoned(at) else {
            return String::new();
        };
        clock(z.hour(), z.minute(), self.region.use_24_hour())
    }

    /// An hour on its own ("7:00 am"), for At about and quiet time.
    pub fn hour(&self, h: i64) -> String {
        clock(i8::try_from(h).unwrap_or(0), 0, self.region.use_24_hour())
    }

    /// A day: "3 December", with its year when it isn't this year.
    pub fn date(&self, at: i64) -> String {
        let (Some(z), Some(now)) = (self.zoned(at), self.zoned(self.now)) else {
            return String::new();
        };
        let month = MONTHS
            .get(usize::try_from(z.month() - 1).unwrap_or(0))
            .copied()
            .unwrap_or("");
        if z.year() == now.year() {
            format!("{} {month}", z.day())
        } else {
            format!("{} {month} {}", z.day(), z.year())
        }
    }

    fn days_ago(&self, at: i64) -> Option<i64> {
        let (z, now) = (self.zoned(at)?, self.zoned(self.now)?);
        let span = z.date().until(now.date()).ok()?;
        Some(i64::from(span.get_days()))
    }

    /// "checked today, 6:02 am", "checked yesterday, 6:02 am", "checked 3 December", "not checked yet".
    pub fn checked(&self, at: i64) -> String {
        if at <= 0 {
            return w("pt_not_checked");
        }
        match self.days_ago(at) {
            Some(0) => fill("pt_checked_today", &[&self.time(at)]),
            Some(1) => fill("pt_checked_yesterday", &[&self.time(at)]),
            _ => fill("pt_checked_on", &[&self.date(at)]),
        }
    }

    /// "today", "yesterday", "on Monday", "on 3 December".
    pub fn when(&self, at: i64) -> String {
        match self.days_ago(at) {
            Some(0) => w("pt_today"),
            Some(1) => w("pt_yesterday"),
            Some(d @ 2..=6) => {
                let day = self
                    .zoned(at)
                    .map(|z| {
                        DAYS.get(z.weekday().to_monday_zero_offset() as usize)
                            .copied()
                            .unwrap_or("")
                    })
                    .unwrap_or("");
                let _ = d;
                fill("pt_on_day", &[day])
            }
            _ => fill("pt_on_day", &[&self.date(at)]),
        }
    }

    /// A change in the best price: its arrow and words ("$50 yesterday").
    pub fn change(&self, ch: Change, currency: &str) -> (Arrow, String) {
        let arrow = if ch.by < 0 { Arrow::Down } else { Arrow::Up };
        (
            arrow,
            format!("{} {}", self.price(ch.by.abs(), currency), self.when(ch.at)),
        )
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn clock(h: i8, m: i8, h24: bool) -> String {
    if h24 {
        format!("{h:02}:{m:02}")
    } else {
        let (hh, ap) = match h {
            0 => (12, "am"),
            1..=11 => (h, "am"),
            12 => (12, "pm"),
            _ => (h - 12, "pm"),
        };
        format!("{hh}:{m:02} {ap}")
    }
}

const DOLLARS: [&str; 6] = ["AUD", "NZD", "USD", "CAD", "SGD", "HKD"];

/// A price as 0.1.0 wrote it: whole dollars without cents, thousands marked (unless Format says not), the
/// person's own dollar as `$`, another dollar as `USD $`, pounds and euros by their sign, anything else by its code.
///
/// ```
/// use pricetracker_logic::views::price_with;
/// assert_eq!(price_with("AUD", true, 129_900, ""), "$1,299");
/// assert_eq!(price_with("AUD", true, 1_250, "AUD"), "$12.50");
/// assert_eq!(price_with("AUD", false, 129_900, "USD"), "USD $1299");
/// assert_eq!(price_with("AUD", true, 999, "EUR"), "€9.99");
/// ```
pub fn price_with(mine: &str, thousands: bool, c: i64, currency: &str) -> String {
    let code = if currency.is_empty() { mine } else { currency };
    let abs = c.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if thousands && i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let n = if abs.is_multiple_of(100) {
        grouped
    } else {
        format!("{grouped}.{:02}", abs % 100)
    };
    let sign = if code == mine && DOLLARS.contains(&code) {
        "$".to_string()
    } else if code == "GBP" {
        "£".into()
    } else if code == "EUR" {
        "€".into()
    } else if DOLLARS.contains(&code) {
        format!("{code} $")
    } else {
        format!("{code} ")
    };
    format!("{}{sign}{n}", if c < 0 { "−" } else { "" })
}

/// The price in the person's own currency (for notifications and the widget, away from a screen).
pub fn price(k: &Kept, c: i64, currency: &str) -> String {
    let shared = Shared::from_prefs(&k.state.shared);
    let country = if k.state.country.is_empty() {
        "AU"
    } else {
        k.state.country.as_str()
    };
    let r = Region::new(shared.region, country, None, None);
    price_with(&r.currency(), r.thousands(), c, currency)
}

/// An arrow beside a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arrow {
    /// None.
    #[default]
    None,
    /// Down (green).
    Down,
    /// Up (red).
    Up,
}

/// A status line's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// Quiet grey.
    #[default]
    Grey,
    /// Good news.
    Green,
    /// Waiting, or needs a look.
    Amber,
    /// Went up.
    Red,
}

/// One thing's card on Watching or Archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Card {
    /// The thing's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// "JB Hi-Fi · best of 3 shops".
    pub sub: String,
    /// The status line.
    pub status: String,
    /// Its colour.
    pub tone: Tone,
    /// An arrow before it.
    pub arrow: Arrow,
    /// The best price, or "".
    pub price: String,
}

impl Card {
    /// What TalkBack reads for the card: its name, price, shop line and status, with only the parts that have words
    /// ("Test AirPods. JB Hi-Fi", never "Test AirPods. . JB Hi-Fi"). `arrow_word` says the arrow ("Down"), if any.
    pub fn spoken(&self, arrow_word: &str) -> String {
        let arrow = if self.arrow == Arrow::None {
            ""
        } else {
            arrow_word
        };
        let status = [arrow, self.status.as_str()]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        [self.name.as_str(), &self.price, &self.sub, &status]
            .into_iter()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
    }
}

/// A group of cards under a heading ("" for none).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Group {
    /// The heading.
    pub title: String,
    /// The cards.
    pub cards: Vec<Card>,
}

/// Where a thing stands on Watching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// The price dropped (or it's on sale).
    Down,
    /// It went up.
    Up,
    /// Nothing changed.
    Same,
    /// A shop's price can't be read.
    Look,
}

impl State {
    fn title(self) -> String {
        w(match self {
            State::Down => "pt_price_dropped",
            State::Up => "pt_went_up",
            State::Same => "pt_no_change",
            State::Look => "pt_needs_look",
        })
    }
}

/// Where a thing stands.
pub fn state_of(t: &Thing, now: i64) -> State {
    let ch = t.last_change(now, 7);
    match (t.best(), ch) {
        (None, _) => State::Look,
        (_, Some(c)) if c.by < 0 => State::Down,
        (_, Some(_)) => State::Up,
        _ if t.links.iter().any(Link::on_sale) => State::Down,
        _ if t.needs_look() => State::Look,
        _ => State::Same,
    }
}

/// A thing's card on Watching.
pub fn card(f: &Fmt, t: &Thing, s: State) -> Card {
    let best = t.best();
    let shops = t.links.len();
    let sub = match best {
        None if t.links.is_empty() => w("pt_no_shops"),
        None => t
            .links
            .iter()
            .map(|l| l.shop.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        Some(b) if shops > 1 => fill("pt_best_of", &[&b.shop, &count("pt_shops", shops as i64)]),
        Some(b) => b.shop.clone(),
    };
    let cur = best.map(|b| b.currency.clone()).unwrap_or_default();
    let ch = t.last_change(f.now, 7);
    let below = t.alerts.below;
    let problem = t
        .links
        .iter()
        .find(|l| !l.notes.problem.is_empty())
        .map(|l| Problem::words_for(&l.notes.problem));
    let mut arrow = Arrow::None;
    let (status, tone) = match best {
        None => (problem.unwrap_or_else(|| w("pt_not_checked")), Tone::Amber),
        Some(b) if b.in_stock == Some(false) => (w("pt_out_of_stock"), Tone::Amber),
        Some(b) if below.is_some_and(|x| b.price.is_some_and(|p| p <= x)) => (
            fill("pt_at_your_price", &[&f.price(below.unwrap_or(0), &cur)]),
            Tone::Green,
        ),
        _ if ch.is_some() => {
            let c = ch.unwrap_or(Change { at: 0, by: 0 });
            let (a, words) = f.change(c, &cur);
            arrow = a;
            (words, if c.by < 0 { Tone::Green } else { Tone::Red })
        }
        Some(b) if b.on_sale() => (
            fill("pt_on_sale_was", &[&f.price(b.was.unwrap_or(0), &cur)]),
            Tone::Green,
        ),
        _ if s == State::Look => {
            let shop = t
                .links
                .iter()
                .find(|l| !l.notes.problem.is_empty())
                .map_or("", |l| l.shop.as_str());
            (fill("pt_cant_read", &[shop]), Tone::Amber)
        }
        _ if below.is_some() => (
            fill("pt_waiting_for", &[&f.price(below.unwrap_or(0), &cur)]),
            Tone::Amber,
        ),
        _ => (w("pt_no_change"), Tone::Grey),
    };
    Card {
        id: t.id.clone(),
        name: t.name.clone(),
        sub,
        status,
        tone,
        arrow,
        price: best
            .and_then(|b| b.price)
            .map(|p| f.price(p, &cur))
            .unwrap_or_default(),
    }
}

/// The Watching tab's filter chips: All, Dropped, On sale, Went up.
pub const CHIPS: [&str; 4] = ["all", "down", "sale", "up"];

/// The Watching list: the things matching the search and the chip, sorted as the person chose, grouped by where
/// they stand when sorted by "What changed first".
pub fn watching(f: &Fmt, all: &[Thing], query: &str, chip: &str, sort: &str) -> Vec<Group> {
    let mut list: Vec<(&Thing, State)> = all
        .iter()
        .filter(|t| t.watching() && t.matches(query))
        .map(|t| (t, state_of(t, f.now)))
        .filter(|(t, s)| match chip {
            "down" => *s == State::Down,
            "up" => *s == State::Up,
            "sale" => t.links.iter().any(Link::on_sale),
            _ => true,
        })
        .collect();
    match sort {
        "price" => list.sort_by_key(|(t, _)| t.best().and_then(|b| b.price).unwrap_or(i64::MAX)),
        "added" => list.sort_by_key(|(t, _)| std::cmp::Reverse(t.created)),
        _ => list.sort_by_key(|(t, _)| t.name.to_lowercase()),
    }
    if sort == "state" {
        [State::Down, State::Up, State::Same, State::Look]
            .into_iter()
            .filter_map(|s| {
                let cards: Vec<Card> = list
                    .iter()
                    .filter(|(_, x)| *x == s)
                    .map(|(t, x)| card(f, t, *x))
                    .collect();
                (!cards.is_empty()).then(|| Group {
                    title: s.title(),
                    cards,
                })
            })
            .collect()
    } else if list.is_empty() {
        Vec::new()
    } else {
        vec![Group {
            title: String::new(),
            cards: list.iter().map(|(t, s)| card(f, t, *s)).collect(),
        }]
    }
}

/// Watching's line under the title: "3 things · checked today, 7:02 am".
pub fn watching_line(f: &Fmt, all: &[Thing]) -> String {
    let list: Vec<&Thing> = all.iter().filter(|t| t.watching()).collect();
    let last = list
        .iter()
        .flat_map(|t| t.links.iter().map(|l| l.notes.checked))
        .max()
        .unwrap_or(0);
    fill(
        "pt_count_checked",
        &[&count("pt_things", list.len() as i64), &f.checked(last)],
    )
}

/// The Archive's chips: All, Bought, Stopped.
pub const ARCHIVE_CHIPS: [&str; 3] = ["all", BOUGHT, STOPPED];

/// The Archive: Bought, then Stopped watching, newest first.
pub fn archive(f: &Fmt, all: &[Thing], query: &str, chip: &str) -> Vec<Group> {
    let mut list: Vec<&Thing> = all
        .iter()
        .filter(|t| !t.watching() && t.matches(query) && (chip == "all" || t.archived == chip))
        .collect();
    list.sort_by_key(|t| std::cmp::Reverse(t.archived_at));
    [(BOUGHT, "pt_bought"), (STOPPED, "pt_stopped_watching")]
        .into_iter()
        .filter_map(|(kind, title)| {
            let cards: Vec<Card> = list
                .iter()
                .filter(|t| t.archived == kind)
                .map(|t| {
                    let best = t.best();
                    let shop = if t.paid_shop.is_empty() {
                        best.map_or("", |b| b.shop.as_str())
                    } else {
                        &t.paid_shop
                    };
                    let sub = [shop.to_string(), f.date(t.archived_at)]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let (status, tone) = match (
                        t.paid,
                        t.saved(),
                        best.and_then(|b| b.price.map(|p| (b, p))),
                    ) {
                        (Some(p), Some(s), _) => (
                            fill("pt_paid_saved", &[&f.price(p, ""), &f.price(s, "")]),
                            Tone::Green,
                        ),
                        (Some(p), None, _) => (fill("pt_paid", &[&f.price(p, "")]), Tone::Grey),
                        (None, _, Some((b, p))) => (
                            fill("pt_last_price", &[&f.price(p, &b.currency)]),
                            Tone::Grey,
                        ),
                        _ => (String::new(), Tone::Grey),
                    };
                    Card {
                        id: t.id.clone(),
                        name: t.name.clone(),
                        sub,
                        status,
                        tone,
                        arrow: Arrow::None,
                        price: String::new(),
                    }
                })
                .collect();
            (!cards.is_empty()).then(|| Group {
                title: w(title),
                cards,
            })
        })
        .collect()
}

/// The Archive's line under the title: "4 things · saved $120 so far".
pub fn archive_line(f: &Fmt, all: &[Thing]) -> String {
    let list: Vec<&Thing> = all.iter().filter(|t| !t.watching()).collect();
    let saved: i64 = list.iter().filter_map(|t| t.saved()).sum();
    let n = count("pt_things", list.len() as i64);
    if saved > 0 {
        fill("pt_saved_so_far", &[&n, &f.price(saved, "")])
    } else {
        n
    }
}

/// One shop's row on a thing's page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShopRow {
    /// The link's id.
    pub id: String,
    /// The shop.
    pub shop: String,
    /// The lines under it.
    pub lines: String,
    /// Its price, or "".
    pub price: String,
    /// What a screen reader says.
    pub spoken: String,
}

/// A line on the price history chart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChartLine {
    /// The shop.
    pub shop: String,
    /// The line's drawing commands, in a 100 × 100 box.
    pub path: String,
    /// Its colour's place in Plenty Core's chart palette.
    pub colour: usize,
}

/// A thing's own page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThingView {
    /// The thing's name.
    pub name: String,
    /// The pill ("Lowest price yet"), or "".
    pub pill: String,
    /// The pill's colour.
    pub pill_tone: Tone,
    /// The big price ("No price yet" when there's none).
    pub price: String,
    /// The line under it: the shop, and how it's moved since it was added.
    pub line: String,
    /// It has a price history to draw.
    pub has_history: bool,
    /// The chart's lines (one per shop).
    pub lines: Vec<ChartLine>,
    /// The person's own price on the chart (its height in the box), when it's in range.
    pub own_at: Option<f32>,
    /// Lowest, highest and the dashed line's words.
    pub facts: String,
    /// What a screen reader hears for the chart.
    pub chart_spoken: String,
    /// Only one price so far ("One price so far: $499 at The Good Guys on 27 October…"), shown with a dot in place
    /// of a chart that would be one flat line; "" once there are two.
    pub one_price: String,
    /// The shops, cheapest first.
    pub shops: Vec<ShopRow>,
    /// It's being watched (alerts and I bought it show).
    pub watching: bool,
}

/// The history chart's ranges: 30 days, 3 months, everything (0).
pub const RANGES: [i64; 3] = [30, 90, 0];

/// A thing's page; `range` in days (0: all of it).
pub fn thing(f: &Fmt, t: &Thing, range: i64) -> ThingView {
    let best = t.best();
    let cur = best.map(|b| b.currency.clone()).unwrap_or_default();
    let price = best.and_then(|b| b.price);
    let (pill, pill_tone) = if t.archived == BOUGHT {
        (w("pt_bought"), Tone::Green)
    } else if t.archived == STOPPED {
        (w("pt_stopped_watching"), Tone::Grey)
    } else if let Some(p) = price {
        let low = t.lowest_ever();
        if t.alerts.below.is_some_and(|b| p <= b) {
            (
                fill(
                    "pt_at_your_price",
                    &[&f.price(t.alerts.below.unwrap_or(0), &cur)],
                ),
                Tone::Green,
            )
        } else if low.is_some_and(|l| p <= l) && t.highest_ever().unwrap_or(p) > p {
            (w("pt_lowest_yet"), Tone::Green)
        } else if best.is_some_and(Link::on_sale) {
            (w("pt_on_sale"), Tone::Green)
        } else {
            (String::new(), Tone::Grey)
        }
    } else {
        (String::new(), Tone::Grey)
    };
    let shown = if t.archived == BOUGHT {
        t.paid.or(price)
    } else {
        price
    };
    let mut line = Vec::new();
    if t.archived == BOUGHT && !t.paid_shop.is_empty() {
        line.push(t.paid_shop.clone());
    } else if let Some(b) = best {
        line.push(b.shop.clone());
    }
    if let (true, Some(p), Some(first)) = (t.watching(), price, t.first_best()) {
        if first != p {
            let key = if p < first {
                "pt_less_than_added"
            } else {
                "pt_more_than_added"
            };
            line.push(fill(key, &[&f.price((first - p).abs(), &cur)]));
        }
    }
    if let Some(s) = t.saved().filter(|_| !t.watching()) {
        line.push(fill("pt_saved", &[&f.price(s, &cur)]));
    }
    let mut links: Vec<&Link> = t.links.iter().collect();
    links.sort_by_key(|l| l.price.unwrap_or(i64::MAX));
    let shops = links
        .iter()
        .map(|l| {
            let bad = !l.notes.problem.is_empty() && l.notes.problem != Problem::Offline.key();
            let mut lines = Vec::new();
            if bad {
                lines.push(Problem::words_for(&l.notes.problem));
            }
            if l.in_stock == Some(false) {
                lines.push(w("pt_out_of_stock"));
            } else if l.on_sale() {
                lines.push(fill(
                    "pt_on_sale_was",
                    &[&f.price(l.was.unwrap_or(0), &l.currency)],
                ));
            }
            lines.push(if l.manual {
                w("pt_typed_by_you")
            } else {
                capital(&f.checked(l.notes.checked))
            });
            if l.notes.guess && !bad {
                lines.push(w("pt_guess"));
            }
            let p = l.price.map(|p| f.price(p, &l.currency)).unwrap_or_default();
            let spoken = [l.shop.clone(), p.clone(), lines.join(". ")]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(". ");
            ShopRow {
                id: l.id.clone(),
                shop: l.shop.clone(),
                lines: time_together(&lines.join("\n")),
                price: p,
                spoken,
            }
        })
        .collect();
    let (lines, own_at, chart_spoken) = chart(f, t, range);
    let low = t.lowest_ever();
    let high = t.highest_ever();
    let mut facts = Vec::new();
    if let Some(l) = low {
        facts.push(fill("pt_lowest_is", &[&f.price(l, &cur)]));
    }
    if let Some(h) = high.filter(|h| Some(*h) != low) {
        facts.push(fill("pt_highest_is", &[&f.price(h, &cur)]));
    }
    if let Some(b) = t.alerts.below {
        facts.push(fill("pt_dashed", &[&f.price(b, &cur)]));
    }
    let one_price = one_price(f, t);
    if !one_price.is_empty() {
        // the dot's words say it all: no lowest, highest or dashed line without a chart
        facts.clear();
    }
    ThingView {
        name: t.name.clone(),
        pill,
        pill_tone,
        price: shown
            .map(|p| f.price(p, &cur))
            .unwrap_or_else(|| w("pt_no_price_yet")),
        line: line.join(" · "),
        has_history: t.links.iter().any(|l| !l.history.is_empty()),
        lines,
        own_at,
        facts: facts.join(" · "),
        chart_spoken,
        one_price,
        shops,
        watching: t.watching(),
    }
}

/// The words beside the dot when a thing has had only one price at any shop, or "".
fn one_price(f: &Fmt, t: &Thing) -> String {
    let mut points = t
        .links
        .iter()
        .flat_map(|l| l.history.iter().map(move |p| (l, p)));
    match (points.next(), points.next()) {
        (Some((l, p)), None) => fill(
            "pt_one_price",
            &[&f.price(p.price, &l.currency), &l.shop, &f.date(p.at)],
        ),
        _ => String::new(),
    }
}

/// "Checked today, 6:33 pm" with the time kept on one line, and "AUD $1,449" with its amount: a narrow row wrapped
/// them, leaving "pm" (or the price) on a line alone.
fn time_together(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let digit_before = i
                .checked_sub(1)
                .and_then(|j| chars.get(j))
                .is_some_and(char::is_ascii_digit);
            let am_pm_after = matches!(
                (chars.get(i + 1), chars.get(i + 2)),
                (Some('a' | 'p'), Some('m'))
            );
            let code_before = i
                .checked_sub(1)
                .and_then(|j| chars.get(j))
                .is_some_and(char::is_ascii_uppercase);
            let dollar_after = chars.get(i + 1) == Some(&'$');
            if c == ' ' && ((digit_before && am_pm_after) || (code_before && dollar_after)) {
                '\u{a0}'
            } else {
                c
            }
        })
        .collect()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The history chart: a stepped line per shop from `range` days ago (or the first price) to now, in a 100 × 100
/// box, the person's own price as a height, and what a screen reader hears.
fn chart(f: &Fmt, t: &Thing, range: i64) -> (Vec<ChartLine>, Option<f32>, String) {
    let from = if range == 0 {
        t.links
            .iter()
            .filter_map(|l| l.history.first().map(|p| p.at))
            .min()
            .unwrap_or(f.now)
    } else {
        f.now - range * pricetracker::DAY
    };
    let to = f.now.max(from + 1);
    let mut lo = i64::MAX;
    let mut hi = i64::MIN;
    for l in &t.links {
        for p in l.history.iter().filter(|p| p.at >= from) {
            lo = lo.min(p.price);
            hi = hi.max(p.price);
        }
        if let Some(p) = l.price_at(from) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo > hi {
        return (Vec::new(), None, fill("pt_chart", &[&t.name]));
    }
    let (lo, hi) = if lo == hi {
        (lo - 100, hi + 100)
    } else {
        (lo, hi)
    };
    let x = |at: i64| ((at.max(from) - from) as f64 / (to - from) as f64 * 100.0) as f32;
    let y = |p: i64| (90.0 - (p - lo) as f64 / (hi - lo) as f64 * 80.0) as f32;
    let mut lines = Vec::new();
    for (i, l) in t.links.iter().enumerate() {
        let mut path = String::new();
        let mut last: Option<i64> = l.price_at(from);
        if let Some(p) = last {
            path.push_str(&format!("M 0 {:.2}", y(p)));
        }
        for p in l.history.iter().filter(|p| p.at >= from) {
            let px = x(p.at);
            match last {
                Some(prev) => path.push_str(&format!(
                    " L {px:.2} {:.2} L {px:.2} {:.2}",
                    y(prev),
                    y(p.price)
                )),
                None => path.push_str(&format!("M {px:.2} {:.2}", y(p.price))),
            }
            last = Some(p.price);
        }
        if let Some(p) = last {
            path.push_str(&format!(" L 100 {:.2}", y(p)));
        }
        if !path.is_empty() {
            lines.push(ChartLine {
                shop: l.shop.clone(),
                path,
                colour: i,
            });
        }
    }
    let own = t.alerts.below.filter(|b| *b >= lo && *b <= hi).map(y);
    let now: Vec<String> = t
        .links
        .iter()
        .filter_map(|l| {
            l.price
                .map(|p| format!("{} {}", l.shop, f.price(p, &l.currency)))
        })
        .collect();
    let spoken = format!("{} {}", fill("pt_chart", &[&t.name]), now.join(", "));
    (lines, own, spoken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pricetracker::model::{Alerts, Point};

    fn fmt(now: i64) -> Fmt {
        Fmt {
            region: Region::new(Shared::default().region, "AU", None, None),
            tz: TimeZone::get("Australia/Sydney").unwrap(),
            now,
        }
    }

    fn thing_with(prices: &[(i64, i64)]) -> Thing {
        let mut t = Thing::new(1, Alerts::default());
        t.name = "Laptop".into();
        let mut l = Link::new("https://www.jbhifi.com.au/x");
        l.history = prices
            .iter()
            .map(|(at, price)| Point {
                at: *at,
                price: *price,
            })
            .collect();
        l.price = prices.last().map(|p| p.1);
        t.links.push(l);
        t
    }

    #[test]
    fn prices_dates_and_cards() {
        // 17 December 2026, 9 am in Sydney
        let now = 1_797_458_400_000;
        let f = fmt(now);
        assert_eq!(f.price(129_900, ""), "$1,299");
        assert_eq!(f.checked(0), "not checked yet");
        assert!(
            f.checked(now - 3_600_000)
                .starts_with("checked today, 8:00 am"),
            "{}",
            f.checked(now - 3_600_000)
        );
        assert_eq!(f.hour(19), "7:00 pm");
        let t = thing_with(&[
            (now - 10 * pricetracker::DAY, 150_000),
            (now - pricetracker::DAY, 129_900),
        ]);
        let c = card(&f, &t, state_of(&t, now));
        assert_eq!(c.price, "$1,299");
        assert_eq!(c.arrow, Arrow::Down);
        assert_eq!(c.status, "$201 yesterday");
        assert_eq!(c.tone, Tone::Green);
        assert_eq!(
            c.spoken("Down"),
            format!("{}. $1,299. {}. Down $201 yesterday", c.name, c.sub)
        );
        let groups = watching(&f, std::slice::from_ref(&t), "", "all", "state");
        assert_eq!(groups[0].title, "Price dropped");
        assert!(watching(&f, std::slice::from_ref(&t), "", "up", "state").is_empty());
        assert_eq!(
            watching_line(&f, std::slice::from_ref(&t)),
            "1 thing · not checked yet"
        );
        let v = thing(&f, &t, 30);
        assert_eq!(v.pill, "Lowest price yet");
        assert_eq!(v.line, "JB Hi-Fi · $201 less than when you added it");
        assert_eq!(v.lines.len(), 1);
        assert!(
            v.lines[0].path.starts_with("M 66.67 10.00"),
            "{}",
            v.lines[0].path
        );
        assert_eq!(v.one_price, "");
        assert_eq!(v.facts, "Lowest $1,299 · Highest $1,500");
    }

    #[test]
    fn a_cards_words_skip_its_empty_parts() {
        // Archive's card has no price of its own (the Pixel check read "Test AirPods. . JB Hi-Fi")
        let c = Card {
            name: "Test AirPods".into(),
            sub: "JB Hi-Fi".into(),
            ..Card::default()
        };
        assert_eq!(c.spoken("Down"), "Test AirPods. JB Hi-Fi");
        let c = Card {
            status: "Last price $249".into(),
            ..c
        };
        assert_eq!(c.spoken(""), "Test AirPods. JB Hi-Fi. Last price $249");
        // and on the real Archive list
        let now = 1_797_458_400_000;
        let f = fmt(now);
        let mut t = thing_with(&[(now - pricetracker::DAY, 24_900)]);
        t.archived = STOPPED.into();
        let groups = archive(&f, std::slice::from_ref(&t), "", "all");
        let spoken = groups[0].cards[0].spoken("Down");
        assert!(!spoken.contains(". ."), "{spoken}");
        assert!(spoken.starts_with(&format!("{}. ", t.name)), "{spoken}");
    }

    #[test]
    fn one_price_and_a_time_on_one_line() {
        let now = 1_797_458_400_000;
        let f = fmt(now);
        let mut t = thing_with(&[(now - 10 * pricetracker::DAY, 49_900)]);
        if let Some(l) = t.links.first_mut() {
            l.shop = "The Good Guys".into();
        }
        let v = thing(&f, &t, 30);
        assert_eq!(
            v.one_price,
            "One price so far: $499 at The Good Guys on 7 December. The chart starts once it changes."
        );
        assert_eq!(v.facts, "");
        assert_eq!(
            time_together("Checked today, 6:33 pm"),
            "Checked today, 6:33\u{a0}pm"
        );
        assert_eq!(time_together("Checked 3 December"), "Checked 3 December");
        assert_eq!(
            time_together("On sale, was AUD $1,449"),
            "On sale, was AUD\u{a0}$1,449"
        );
        assert_eq!(
            time_together("Checked today, 18:33"),
            "Checked today, 18:33"
        );
    }
}
