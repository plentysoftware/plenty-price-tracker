//! Reading the price off a shop's product page (0.1.0's `PageReader`, our own code, first written for Restock).
//!
//! Most shops describe their products for search engines in schema.org's Product format (JSON-LD), with price tags
//! in the page's head, or with microdata; this reads all three, for each kind of page a shop has:
//!
//! - **a product page with JSON-LD:** the Product (or ProductGroup, IndividualProduct) that is this page's own, not a
//!   "you may also like" one: the one whose address is this page's, or whose name is in the page's title; its offer
//!   (one, a list, an AggregateOffer's `lowPrice` or its own offers), the price, a strikethrough or list price as
//!   the "was" price, stock and currency;
//! - **a page with price tags only** (`product:price:amount`, `og:price:amount`, `product:sale_price:amount`);
//! - **a page with microdata** (`itemprop="price"`);
//! - **a Shopify shop** (`/products/<x>.js`: prices in cents, the variant in the link);
//! - **a page read in Android's browser** (shops that turn plain requests away or draw their prices with scripts):
//!   [`PAGE_JS`] runs in the page and finds the same data, or else the most prominent price (a guess), and its "was"
//!   price only next to it;
//! - **a bot check** ("Just a moment…"), or a shop turning the app away for now ("Too many requests"):
//!   [`looks_like_check`];
//! - **a "page not found" page**, even one that answers as if it were fine: [`looks_like_not_found`]. Neither of these
//!   is ever read for a price, whatever numbers are on it.

use serde_json::{Map, Value};

use crate::money::{self, Cents};

/// What a shop's page said: its price, and anything else worth knowing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// The price.
    pub price: Cents,
    /// The "was" price shown while it's on sale.
    pub was: Option<Cents>,
    /// Whether the shop has it, when it says.
    pub in_stock: Option<bool>,
    /// The product's name.
    pub name: String,
    /// Its picture's address.
    pub image: String,
    /// Its currency (`AUD`), or "".
    pub currency: String,
    /// Read from the page's words, so it may be wrong.
    pub guess: bool,
}

/// Why a price couldn't be read (0.1.0's keys are kept on each link).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The phone had no internet, or the shop's site didn't answer: not the link's fault.
    Offline,
    /// The shop turned the app away.
    Blocked,
    /// The page is gone.
    Gone,
    /// The page opened, but there's no price on it the app can find.
    NoPrice,
    /// The price is wildly different from last time: waiting for a second look.
    Odd,
    /// Not a web page on the internet.
    NotWeb,
}

impl Problem {
    /// The key kept on a link.
    pub fn key(self) -> &'static str {
        match self {
            Problem::Offline => "offline",
            Problem::Blocked => "blocked",
            Problem::Gone => "gone",
            Problem::NoPrice => "no-price",
            Problem::Odd => "odd",
            Problem::NotWeb => "not-web",
        }
    }

    /// The problem a key names.
    pub fn of(key: &str) -> Option<Problem> {
        [
            Problem::Offline,
            Problem::Blocked,
            Problem::Gone,
            Problem::NoPrice,
            Problem::Odd,
            Problem::NotWeb,
        ]
        .into_iter()
        .find(|p| p.key() == key)
    }

    /// What it says on a shop's row (any unknown key reads as "No price found on the page").
    pub fn words_for(key: &str) -> String {
        crate::words::w(match Problem::of(key) {
            Some(Problem::Offline) => "pt_p_offline",
            Some(Problem::Blocked) => "pt_p_blocked",
            Some(Problem::Gone) => "pt_p_gone",
            Some(Problem::Odd) => "pt_p_odd",
            Some(Problem::NotWeb) => "pt_p_not_web",
            _ => "pt_p_no_price",
        })
    }
}

/// How deep JSON-LD is searched for products.
const DEPTH: usize = 8;

fn is_type(o: &Map<String, Value>, kind: &str) -> bool {
    let named = |t: &str| {
        t.rsplit('/')
            .next()
            .is_some_and(|last| last.eq_ignore_ascii_case(kind))
    };
    match o.get("@type") {
        Some(Value::String(t)) => named(t),
        Some(Value::Array(a)) => a.iter().any(|t| t.as_str().is_some_and(named)),
        _ => false,
    }
}

fn collect<'a>(v: &'a Value, out: &mut Vec<&'a Map<String, Value>>, depth: usize) {
    if depth > DEPTH {
        return;
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect(x, out, depth + 1)),
        Value::Object(o) => {
            if is_type(o, "Product")
                || is_type(o, "ProductGroup")
                || is_type(o, "IndividualProduct")
            {
                out.push(o);
            }
            if let Some(g) = o.get("@graph") {
                collect(g, out, depth + 1);
            }
            if let Some(m) = o.get("mainEntity") {
                collect(m, out, depth + 1);
            }
            if is_type(o, "ProductGroup") && o.get("offers").is_none_or(Value::is_null) {
                if let Some(h) = o.get("hasVariant") {
                    collect(h, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// A value as `JSONObject.optString` gives it.
fn opt_string(o: &Map<String, Value>, key: &str) -> String {
    match o.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(v) => v.to_string(),
    }
}

fn specs(o: &Map<String, Value>) -> Vec<&Map<String, Value>> {
    match o.get("priceSpecification") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_object).collect(),
        Some(Value::Object(s)) => vec![s],
        _ => Vec::new(),
    }
}

/// schema.org's price types that are a "was" price, not what you'd pay.
fn was_type(t: &str) -> bool {
    let t = t.to_lowercase();
    ["strikethrough", "listprice", "srp", "msrp", "regularprice"]
        .iter()
        .any(|w| t.contains(w))
}

fn positive(v: Option<&Value>) -> Option<f64> {
    v.and_then(money::value_f64).filter(|d| *d > 0.0)
}

fn price_of(o: &Map<String, Value>) -> Option<f64> {
    positive(o.get("price"))
        .or_else(|| positive(o.get("lowPrice")))
        .or_else(|| {
            specs(o)
                .into_iter()
                .filter(|s| !was_type(&opt_string(s, "priceType")))
                .find_map(|s| s.get("price").and_then(money::value_f64))
                .filter(|d| *d > 0.0)
        })
}

fn pick(v: &Value) -> Option<&Map<String, Value>> {
    match v {
        Value::Array(a) => {
            let all: Vec<&Map<String, Value>> = a.iter().filter_map(pick).collect();
            all.iter()
                .find(|o| price_of(o).is_some())
                .or(all.first())
                .copied()
        }
        Value::Object(o) => {
            if price_of(o).is_none() && o.get("offers").is_some_and(|x| !x.is_null()) {
                o.get("offers").and_then(pick)
            } else {
                Some(o)
            }
        }
        _ => None,
    }
}

fn offer_of(p: &Map<String, Value>) -> Option<&Map<String, Value>> {
    p.get("offers").and_then(pick)
}

fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => {
            let n = opt_string(o, "name");
            if n.is_empty() {
                opt_string(o, "@value")
            } else {
                n
            }
        }
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| text(Some(x)))
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn image_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => {
            let u = opt_string(o, "url");
            if u.is_empty() {
                opt_string(o, "contentUrl")
            } else {
                u
            }
        }
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| image_of(Some(x)))
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// Whether the shop has it: "OutOfStock", "SoldOut"… is no; "InStock", "PreOrder"… is yes; else it doesn't say.
pub fn stock(s: &str) -> Option<bool> {
    let t = s.to_lowercase();
    let oos = t
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w == "oos");
    if oos
        || ["outofstock", "out of stock", "soldout", "discontinued"]
            .iter()
            .any(|w| t.contains(w))
    {
        Some(false)
    } else if ["instock", "in stock", "limited", "onlineonly", "preorder"]
        .iter()
        .any(|w| t.contains(w))
    {
        Some(true)
    } else {
        None
    }
}

/// A currency code (`AUD`), or "".
pub fn code(s: &str) -> String {
    let t = s.trim().to_uppercase();
    if t.len() == 3 && t.bytes().all(|b| b.is_ascii_uppercase()) {
        t
    } else {
        String::new()
    }
}

/// Words from a page: entities undone, tags and runs of spaces gone.
pub fn clean(s: &str) -> String {
    plenty_web::plain(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn cents(d: f64) -> Option<Cents> {
    money::from_f64(d).filter(|c| *c > 0)
}

fn from_product(p: &Map<String, Value>) -> Option<Reading> {
    let o = offer_of(p)?;
    let price = cents(price_of(o)?)?;
    let was = specs(o)
        .into_iter()
        .filter(|s| was_type(&opt_string(s, "priceType")))
        .filter_map(|s| s.get("price").and_then(money::value_f64))
        .filter_map(money::from_f64)
        .find(|w| *w > price);
    let mut cur = opt_string(o, "priceCurrency");
    if cur.is_empty() {
        cur = specs(o)
            .first()
            .map(|s| opt_string(s, "priceCurrency"))
            .unwrap_or_default();
    }
    Some(Reading {
        price,
        was,
        in_stock: stock(&opt_string(o, "availability")),
        name: take(&clean(&text(p.get("name"))), 200),
        image: image_of(p.get("image")),
        currency: code(&cur),
        guess: false,
    })
}

/// The first tag with `itemprop="<prop>"`: its `content` or `href`, else the words straight after it (0.1.0's
/// `micro`: an `<link itemprop="availability" href="…/InStock">` counts).
fn micro(html: &str, prop: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower
        .get(from..)
        .and_then(|s| s.find("itemprop"))
        .map(|i| i + from)
    {
        from = i + 8;
        let Some(start) = lower.get(..i).and_then(|s| s.rfind('<')) else {
            continue;
        };
        let Some(end) = lower.get(i..).and_then(|s| s.find('>')).map(|e| e + i) else {
            break;
        };
        if lower.get(start..i).is_some_and(|s| s.contains('>')) {
            continue;
        }
        let tag = html.get(start..=end).unwrap_or("");
        if attr(tag, "itemprop").as_deref() != Some(prop) {
            continue;
        }
        if let Some(v) = attr(tag, "content").or_else(|| attr(tag, "href")) {
            return plenty_web::plain(&v);
        }
        let after: String = html
            .get(end + 1..)
            .unwrap_or("")
            .chars()
            .take(200)
            .collect();
        return plenty_web::plain(after.split('<').next().unwrap_or(""))
            .trim()
            .to_string();
    }
    String::new()
}

/// An attribute's value in one tag (`name="v"` or `name='v'`), its name in any case.
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower
        .get(from..)
        .and_then(|s| s.find(name))
        .map(|i| i + from)
    {
        from = i + name.len();
        let before_ok = lower
            .get(..i)
            .and_then(|s| s.chars().last())
            .is_some_and(|c| c.is_whitespace() || c == '"' || c == '\'');
        let rest = lower.get(from..).unwrap_or("").trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let skip = tag.len() - rest.len() + 1;
        let value = tag.get(skip..).unwrap_or("").trim_start();
        let q = value.chars().next()?;
        if q != '"' && q != '\'' {
            continue;
        }
        let inner = value.get(1..).unwrap_or("");
        return inner
            .find(q)
            .and_then(|e| inner.get(..e))
            .map(str::to_string);
    }
    None
}

/// A picture's address made whole against the page and checked like any other address ("" when it isn't one).
fn resolve(base: &str, href: &str) -> String {
    if href.is_empty() {
        return String::new();
    }
    let h = plenty_web::plain(href).trim().replace(' ', "%20");
    crate::web::clean(&plenty_web::resolve(base, &h)).unwrap_or_default()
}

/// Reads the price off a page's HTML (`page_url`: where it ended up). None when there's no price on it.
///
/// ```
/// let html = r#"<script type="application/ld+json">{"@type":"Product","name":"Kettle","offers":{"price":"79.95","priceCurrency":"AUD"}}</script>"#;
/// let r = pricetracker::reading::from_html(html, "https://shop.com.au/kettle").unwrap();
/// assert_eq!((r.price, r.currency.as_str()), (7995, "AUD"));
/// ```
pub fn from_html(html: &str, page_url: &str) -> Option<Reading> {
    let page = plenty_web::Page::parse(html);
    let m = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|k| page.meta(k).filter(|v| !v.trim().is_empty()))
            .map(|v| plenty_web::plain(&v))
            .unwrap_or_default()
    };
    let micro = |prop: &str| micro(html, prop);
    let mut title = clean(&m(&["og:title", "twitter:title"]));
    if title.is_empty() {
        let t = clean(&page.title());
        title = t.split(" | ").next().unwrap_or("").to_string();
    }
    let image = m(&["og:image:secure_url", "og:image"]);
    let blocks = page.json_ld();
    let mut products = Vec::new();
    for b in &blocks {
        collect(b, &mut products, 0);
    }
    let path = {
        let p = page_url.split('?').next().unwrap_or("");
        let p = p.split_once("://").map_or(p, |(_, r)| r);
        p.split_once('/')
            .map_or("", |(_, r)| r)
            .trim_end_matches('/')
            .to_string()
    };
    let score = |p: &Map<String, Value>| -> i32 {
        let offer_url = offer_of(p)
            .map(|o| opt_string(o, "url"))
            .unwrap_or_default();
        let own = path.chars().count() > 3
            && [opt_string(p, "url"), opt_string(p, "@id"), offer_url]
                .iter()
                .any(|u| u.contains(&path));
        let name = text(p.get("name"));
        let named =
            !name.trim().is_empty() && title.to_lowercase().contains(&clean(&name).to_lowercase());
        (if own { 2 } else { 0 }) + i32::from(named)
    };
    // a stable sort, best first
    let mut ranked: Vec<(i32, &Map<String, Value>)> =
        products.iter().map(|p| (score(p), *p)).collect();
    ranked.sort_by_key(|r| std::cmp::Reverse(r.0));
    for (_, p) in ranked {
        if let Some(mut r) = from_product(p) {
            if r.name.is_empty() {
                r.name = title.clone();
            }
            let img = if r.image.is_empty() {
                image.clone()
            } else {
                r.image.clone()
            };
            r.image = resolve(page_url, &img);
            if r.was.is_none() {
                r.was = money::written_f64(&m(&["product:original_price:amount"]))
                    .and_then(money::from_f64)
                    .filter(|w| *w > r.price);
            }
            return Some(r);
        }
    }
    let sale = money::written_f64(&m(&["product:sale_price:amount"]));
    let full = money::written_f64(&m(&["product:price:amount", "og:price:amount", "price"]))
        .or_else(|| money::written_f64(&micro("price")));
    let price = cents(sale.or(full)?)?;
    let mut avail = m(&["product:availability", "og:availability"]);
    if avail.is_empty() {
        avail = micro("availability");
    }
    let mut cur = m(&["product:price:currency", "og:price:currency"]);
    if cur.is_empty() {
        cur = micro("priceCurrency");
    }
    Some(Reading {
        price,
        was: full.and_then(money::from_f64).filter(|w| *w > price),
        in_stock: stock(&avail),
        name: title,
        image: resolve(page_url, &image),
        currency: code(&cur),
        guess: false,
    })
}

/// Shopify's own product data (`/products/<x>.js`): prices in cents. `variant`: the one named in the link, if any.
pub fn from_shopify(o: &Value, variant: Option<&str>) -> Option<Reading> {
    let obj = o.as_object()?;
    let v = obj
        .get("variants")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter().filter_map(Value::as_object).find(|it| {
                variant.is_some_and(|want| {
                    it.get("id").is_some_and(|id| match id {
                        Value::String(s) => s == want,
                        Value::Number(n) => n.as_u64().is_some_and(|n| n.to_string() == want),
                        _ => false,
                    })
                })
            })
        })
        .unwrap_or(obj);
    let num = |k: &str| v.get(k).and_then(Value::as_f64).filter(|d| d.is_finite());
    let price = num("price").filter(|c| *c > 0.0)?;
    let was = num("compare_at_price").filter(|c| *c > price);
    let mut image = opt_string(obj, "featured_image");
    if image.starts_with("//") {
        image = format!("https:{image}");
    }
    Some(Reading {
        price: price.round() as i64,
        was: was.map(|w| w.round() as i64),
        in_stock: v.get("available").and_then(Value::as_bool),
        name: take(&clean(&opt_string(obj, "title")), 200),
        image,
        currency: String::new(),
        guess: false,
    })
}

/// Where Shopify keeps a product page's own data: `<page>.js`, for a page under `/products/`.
pub fn shopify_address(page: &str) -> Option<String> {
    let base = page.split('?').next().unwrap_or("").trim_end_matches('/');
    base.contains("/products/").then(|| format!("{base}.js"))
}

/// The variant a Shopify link names (`?variant=123`).
pub fn shopify_variant(page: &str) -> Option<String> {
    let q = page.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == "variant" && !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            .then(|| v.to_string())
    })
}

/// Whether a page is a Shopify shop's.
pub fn is_shopify(html: &str) -> bool {
    html.contains("cdn.shopify.com") || html.contains("Shopify.shop")
}

/// What [`PAGE_JS`] found on a page in the browser. None when it found no price.
pub fn from_page(json: &str) -> Option<Reading> {
    let v: Value = serde_json::from_str(if json.trim().is_empty() { "{}" } else { json }).ok()?;
    let o = v.as_object()?;
    let p = positive(o.get("price"))?;
    let price = cents(p)?;
    let was = positive(o.get("was"))
        .and_then(money::from_f64)
        .filter(|w| *w > price);
    let image = opt_string(o, "image");
    Some(Reading {
        price,
        was,
        in_stock: match o.get("inStock") {
            Some(Value::Bool(b)) => Some(*b),
            Some(Value::String(s)) => Some(s.eq_ignore_ascii_case("true")),
            _ => None,
        },
        name: take(&clean(&opt_string(o, "name")), 200),
        image: if image.starts_with("https://") {
            image
        } else {
            String::new()
        },
        currency: code(&opt_string(o, "currency")),
        guess: o.get("guess").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// The holding pages shops' bot checks show.
pub fn looks_like_check(words: &str) -> bool {
    let t = words.to_lowercase();
    [
        "just a moment",
        "checking your browser",
        "verify you are human",
        "are you a robot",
        "pardon our interruption",
        "please wait while we",
        "enable javascript and cookies",
        "request unsuccessful",
        "access denied",
        "press & hold",
        // turned away for asking too often, or by the shop's firewall (the JB Hi-Fi check, 16 Dec 2026)
        "too many requests",
        "attention required",
        "unusual traffic",
        "you have been blocked",
        "request blocked",
        "403 forbidden",
    ]
    .iter()
    .any(|w| t.contains(w))
}

/// A shop's "this page isn't here" page, by its title and first words: a page that answers 200 but is really a 404.
/// Any price on it is someone else's (a "you may also like" list), so it's never read.
pub fn looks_like_not_found(words: &str) -> bool {
    let t = words.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    let t = t.trim();
    // a title of just "404" ("404 | Shop"), never a product called "404 Gaming Mouse"
    ["404 |", "404 -", "404:"].iter().any(|w| t.starts_with(w))
        || t == "404"
        || [
            "page not found",
            "page cannot be found",
            "page can't be found",
            "page could not be found",
            "page couldn't be found",
            "page doesn't exist",
            "page does not exist",
            "page no longer exists",
            "page you are looking for",
            "page you're looking for",
            "page you were looking for",
            "page you requested",
            "404 not found",
            "error 404",
            "404 error",
        ]
        .iter()
        .any(|w| t.contains(w))
}

/// A page's title and first heading, as words (for [`looks_like_not_found`] on a page read without the browser).
pub fn title_words(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let inside = |tag: &str| -> String {
        let Some(open) = lower.find(&format!("<{tag}")) else {
            return String::new();
        };
        let Some(start) = lower[open..].find('>').map(|i| open + i + 1) else {
            return String::new();
        };
        let end = lower[start..]
            .find(&format!("</{tag}"))
            .map_or(lower.len(), |i| start + i);
        let raw = html.get(start..end).unwrap_or("");
        // the heading's own words, not its tags
        let mut out = String::new();
        let mut in_tag = false;
        for c in raw.chars().take(400) {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        clean(&out)
    };
    format!("{} | {}", inside("title"), inside("h1"))
}

/// A script's answer as the text it holds (Android's `evaluateJavascript` hands back JSON: `"…"`, or `null`).
pub fn js_text(v: &str) -> String {
    match serde_json::from_str::<Value>(v) {
        Ok(Value::String(s)) => s,
        Ok(Value::Null) | Err(_) => String::new(),
        Ok(other) => other.to_string(),
    }
}

/// The page's title and first words (for [`looks_like_check`]).
pub const WORDS_JS: &str = "(function(){return (document.title||'')+' | '+(document.body?document.body.innerText.slice(0,500):'');})()";

/// How much price there is on the page so far, to tell when it has stopped drawing.
pub const SETTLE_JS: &str = "(function(){var t=document.body?document.body.innerText:'';var m=t.match(/\\$\\s?\\d/g);return (m?m.length:0)+':'+document.querySelectorAll('script[type=\"application/ld+json\"]').length+':'+t.length;})()";

/// Whether [`SETTLE_JS`]'s answer shows a price or product data on the page.
pub fn settled_has_price(answer: &str) -> bool {
    answer.split(':').take(2).any(|n| !n.is_empty() && n != "0")
}

/// Reads the price in the page itself, in the browser: the search-engine data, then price tags, then the most
/// prominent price on the page (marked as a guess). A "was" price only counts near the price itself, so a special on
/// something else on the page isn't taken for this one's. Its answer is for [`from_page`].
pub const PAGE_JS: &str = concat!(
    "(function(){",
    "function num(v){if(v==null)return null;if(typeof v==='object')return num(v.value||v.price||v.amount);var m=String(v).replace(/,(?=\\d{3})/g,'').match(/\\d+(\\.\\d+)?/);if(!m)return null;var n=parseFloat(m[0]);return isFinite(n)&&n>0?n:null;}",
    "var out={},title=(document.title||'').toLowerCase(),path=location.pathname.replace(/\\/$/,''),found=[];",
    "function visit(o,d){if(!o||d>7)return;if(Array.isArray(o)){o.forEach(function(x){visit(x,d+1)});return;}if(typeof o!=='object')return;",
    "var t=[].concat(o['@type']||[]);if(t.indexOf('Product')>=0||t.indexOf('ProductGroup')>=0){var of=o.offers;while(of&&!Array.isArray(of)&&!of.price&&!of.lowPrice&&!of.priceSpecification&&of.offers)of=of.offers;if(Array.isArray(of))of=of.filter(function(x){return x&&(num(x.price)||num(x.lowPrice))})[0]||of[0];",
    "if(of){var sp=[].concat(of.priceSpecification||[]),p=num(of.price)||num(of.lowPrice),w=null;sp.forEach(function(s){var st=/Strikethrough|ListPrice|SRP|Regular/i.test(String(s&&s.priceType||''));var v=num(s&&s.price);if(st&&v)w=v;else if(!p&&v)p=v;});",
    "if(p){var im=o.image;if(Array.isArray(im))im=im[0];if(im&&typeof im==='object')im=im.url||im.contentUrl;var a=String(of.availability||''),r={price:p,name:String(o.name||''),image:im||'',currency:of.priceCurrency||''};if(w&&w>p)r.was=w;if(/OutOfStock|SoldOut|Discontinued/i.test(a))r.inStock=false;else if(/InStock|Limited|OnlineOnly|PreOrder/i.test(a))r.inStock=true;",
    "var s=0;if(r.name&&title.indexOf(r.name.toLowerCase())>=0)s+=1;if(path.length>3&&(String(o.url||'')+String(of.url||'')+String(o['@id']||'')).indexOf(path)>=0)s+=2;found.push([s,r]);}}",
    "if(!o.offers&&o.hasVariant)visit(o.hasVariant,d+1);}",
    "if(o['@graph'])visit(o['@graph'],d+1);if(o.mainEntity)visit(o.mainEntity,d+1);}",
    "[].forEach.call(document.querySelectorAll('script[type=\"application/ld+json\"]'),function(b){try{visit(JSON.parse(b.textContent),0)}catch(e){}});",
    "found.sort(function(a,b){return b[0]-a[0]});if(found.length)out=found[0][1];",
    "if(!out.price){var m=document.querySelector('meta[property=\"product:price:amount\"],meta[property=\"og:price:amount\"],meta[itemprop=\"price\"]');if(m)out.price=num(m.getAttribute('content'));}",
    "if(!out.price){var ip=document.querySelector('[itemprop=\"price\"]');if(ip)out.price=num(ip.getAttribute('content')||ip.textContent);}",
    "function seen(e){var r=e.getBoundingClientRect(),c=getComputedStyle(e);return r.width>0&&r.height>0&&c.visibility!=='hidden'&&c.display!=='none';}",
    "var OLD='s,del,strike,[class*=\"was-\" i],[class*=\"-was\" i],[class*=\"waspr\" i],[class*=\"old-p\" i],[class*=\"-old\" i],[class*=\"oldpr\" i],[class*=\"strike\" i],[class*=\"rrp\" i]',box=null,best=0;",
    "[].forEach.call(document.querySelectorAll('[class*=\"price\" i],[data-testid*=\"price\" i],[id*=\"price\" i]'),function(e){",
    "var x=(e.textContent||'').trim();if(x.length>40||!/\\$\\s?\\d/.test(x)||e.closest(OLD)||!seen(e))return;var v=num(x.match(/\\$\\s?([\\d,]+(\\.\\d{1,2})?)/)[1]);if(!v)return;",
    "if(out.price&&!out.guess){if(!box&&Math.abs(v-out.price)<0.01)box=e;return;}",
    "var r=e.getBoundingClientRect(),size=parseFloat(getComputedStyle(e).fontSize)||0,top=r.top+window.scrollY,score=size-(top>1500?20:0);if(score>best){best=score;out.price=v;out.guess=true;box=e;}});",
    "if(out.price&&!out.was&&box){var up=box;for(var i=0;i<3&&up.parentElement;i++){up=up.parentElement;if((up.textContent||'').length>400)break;var w=up.querySelector(OLD);if(w){var wm=(w.textContent||'').match(/\\$\\s?([\\d,]+(\\.\\d{1,2})?)/);var wv=wm&&num(wm[1]);if(wv&&wv>out.price&&wv<out.price*5){out.was=wv;break;}}}}",
    "if(!out.name){var h=document.querySelector('h1');if(h)out.name=h.textContent.trim();}",
    "if(!out.image){var og=document.querySelector('meta[property=\"og:image\"]');if(og)out.image=og.getAttribute('content');}",
    "if(out.image&&String(out.image).indexOf('//')===0)out.image='https:'+out.image;",
    "return JSON.stringify(out);})()"
);

#[cfg(test)]
mod tests;
