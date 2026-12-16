//! Reading one shop's page, by the phone itself (0.1.0's `Reader` and `HiddenBrowser`): a plain request first (quick,
//! and light on data), then Android's browser out of sight for shops that turn plain requests away or draw their
//! prices with scripts. Only the page the person gave, only over https, only out on the internet: every hop is
//! checked (Plenty Core's `plenty_web::next_hop`), and the browser stays on the shop's own site.
//!
//! A price only ever comes from a real product page. An answer that isn't one gives no price, and the link keeps its
//! last good one: a page that's gone (404, 410, or a "page not found" page) says "The page is gone"; any other
//! answer that isn't 2xx (403, 429, 5xx…), a bot check or "access denied" page says the shop didn't let the app read
//! it right now. 0.1.0 did the same for a plain request, but took a guess from the browser's page whatever its status
//! said (JB Hi-Fi's "$79", 16 Dec 2026); only a bot check that clears itself, leaving the page's own product data,
//! is read after an error status now (Android's browser keeps the challenge's 403 once the real page has opened).

use pricetracker::reading::{self, Problem, Reading};
use pricetracker::web;

use crate::phone::{Hop, Net};

/// The biggest page taken.
pub const MAX_PAGE: u64 = 8 * 1024 * 1024;
/// The biggest picture taken.
pub const MAX_PICTURE: u64 = 6 * 1024 * 1024;
/// The most redirects followed.
pub const MAX_HOPS: usize = 6;
/// How a phone's browser names itself (0.1.0's).
pub const USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 6a) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
/// What a page is asked for as.
pub const ACCEPT_PAGE: &str = "text/html,application/xhtml+xml";

/// Why a fetch stopped.
enum Fetch {
    /// Not somewhere the app may go.
    NotWeb,
    /// No answer.
    None,
    /// An answer with a problem.
    Status(u16),
}

/// Fetches `url`, checking every hop: (the page, its content type, where it ended up).
fn fetch(
    net: &dyn Net,
    url: &str,
    max: u64,
    accept: &str,
) -> Result<(Vec<u8>, String, String), Fetch> {
    let resolve = |h: &str| net.resolve(h);
    let mut address = url.to_string();
    for _ in 0..MAX_HOPS {
        let next = plenty_web::next_hop(&address, None, &resolve).map_err(|_| Fetch::NotWeb)?;
        match net.hop(&next, max, accept).map_err(|_| Fetch::None)? {
            Hop::Redirect(to) => {
                address = web::clean(&plenty_web::resolve(&next, &to)).ok_or(Fetch::NotWeb)?;
            }
            Hop::Page(body, kind) => return Ok((body, kind, next)),
            Hop::Status(s) => return Err(Fetch::Status(s)),
        }
    }
    Err(Fetch::None)
}

/// Shopify's own data for a product page.
fn shopify(net: &dyn Net, page: &str) -> Option<Reading> {
    let js = reading::shopify_address(page)?;
    let (body, _, _) = fetch(net, &js, MAX_PAGE, "application/json").ok()?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    reading::from_shopify(&v, reading::shopify_variant(page).as_deref())
}

/// Reads one link's price. `use_browser`: Android's browser may be used when the plain request doesn't do.
pub fn read(net: &dyn Net, link: &str, use_browser: bool) -> Result<Reading, Problem> {
    let Some(url) = web::clean(link) else {
        return Err(Problem::NotWeb);
    };
    if net.resolve(&web::host(&url)).is_none() {
        // a shop that's closed its website mustn't look like the phone being offline (that stops the check)
        return Err(if net.online() {
            Problem::Gone
        } else {
            Problem::Offline
        });
    }
    let mut blocked = false;
    match fetch(net, &url, MAX_PAGE, ACCEPT_PAGE) {
        Ok((body, kind, at)) => {
            let html = plenty_web::page_text(&body, &kind);
            let head: String = html.chars().take(3000).collect();
            if reading::looks_like_not_found(&reading::title_words(&html)) {
                return Err(Problem::Gone);
            }
            if reading::looks_like_check(&head) {
                blocked = true;
            } else {
                // sent to another of the shop's pages is fine (a product it no longer sells goes to a list of others:
                // its reading then finds no product of this page's)
                if reading::is_shopify(&html) {
                    if let Some(mut s) = shopify(net, &at) {
                        let r = reading::from_html(&html, &at);
                        if let Some(r) = r {
                            s.currency = r.currency;
                            if s.name.is_empty() {
                                s.name = r.name;
                            }
                            if s.image.is_empty() {
                                s.image = r.image;
                            }
                        }
                        return Ok(s);
                    }
                }
                if let Some(r) = reading::from_html(&html, &at) {
                    return Ok(r);
                }
            }
        }
        Err(Fetch::NotWeb) => return Err(Problem::NotWeb),
        Err(Fetch::Status(404 | 410)) => return Err(Problem::Gone),
        Err(Fetch::Status(_)) => blocked = true,
        Err(Fetch::None) => {
            if !net.online() {
                return Err(Problem::Offline);
            }
            // some shops hang up on anything that isn't a browser
            blocked = true;
        }
    }
    if !use_browser {
        return Err(if blocked {
            Problem::Blocked
        } else {
            Problem::NoPrice
        });
    }
    in_browser(net, &url, blocked)
}

/// Opens `url` in the browser out of sight and reads its price. `blocked`: the plain request was turned away.
pub fn in_browser(net: &dyn Net, url: &str, blocked: bool) -> Result<Reading, Problem> {
    let resolve = |h: &str| net.resolve(h);
    if !plenty_web::is_public(url, &resolve) {
        return Err(if blocked {
            Problem::Blocked
        } else {
            Problem::Offline
        });
    }
    let Some(b) = net.browser() else {
        return Err(if blocked {
            Problem::Blocked
        } else {
            Problem::NoPrice
        });
    };
    b.open(url, &web::site(url));
    // until it's loaded (25 seconds at most), then a moment for its scripts
    for _ in 0..50 {
        if b.state().finished {
            break;
        }
        net.wait(500);
    }
    let state = b.state();
    if state.no_browser {
        return Err(if blocked {
            Problem::Blocked
        } else {
            Problem::NoPrice
        });
    }
    net.wait(1200);
    let words = |b: &dyn crate::phone::Browser| reading::js_text(&b.run(reading::WORDS_JS, 15));
    // a bot check usually clears itself, then opens the real page
    let mut i = 0;
    while i < 12 && reading::looks_like_check(&words(b)) {
        net.wait(1000);
        i += 1;
    }
    let cleared = i > 0 && i < 12;
    // until the page's prices stop changing
    let mut last = String::new();
    let mut steady = 0;
    for _ in 0..14 {
        let now = reading::js_text(&b.run(reading::SETTLE_JS, 15));
        steady = if now == last { steady + 1 } else { 0 };
        if steady
            >= if reading::settled_has_price(&now) {
                2
            } else {
                4
            }
        {
            break;
        }
        last = now;
        net.wait(700);
    }
    let state = b.state();
    let out = (|| {
        if state.status == 404 || state.status == 410 {
            return Err(Problem::Gone);
        }
        let shown = words(b);
        if reading::looks_like_not_found(&shown) {
            return Err(Problem::Gone);
        }
        let href = reading::js_text(&b.run("location.href", 15));
        if !web::same_site(url, &href) {
            return Err(if blocked || state.failed {
                Problem::Blocked
            } else {
                Problem::NoPrice
            });
        }
        let r = reading::from_page(&reading::js_text(&b.run(reading::PAGE_JS, 15)));
        // a product taken off sale sends you to a list of others: a guess from that page would be someone else's
        let path = reading::js_text(&b.run("location.pathname", 15));
        let path = path.trim_end_matches('/');
        let own = web::path_of(url);
        let moved = !path.is_empty() && !own.starts_with(path) && !path.starts_with(&own);
        let check = reading::looks_like_check(&shown);
        // an answer that isn't 2xx is an error or a block page: no price from it, unless a bot check cleared itself
        // and left the page's own product data (the browser keeps the check's status)
        let ok = (200..300).contains(&state.status);
        match r {
            Some(r) if !ok && (r.guess || !cleared || check) => Err(Problem::Blocked),
            None if !ok => Err(Problem::Blocked),
            Some(r) if check && r.guess => Err(Problem::Blocked),
            None if check => Err(Problem::Blocked),
            None => Err(if state.status >= 400 || state.failed {
                Problem::Blocked
            } else {
                Problem::NoPrice
            }),
            Some(r) if r.guess && moved => Err(Problem::Gone),
            Some(r) => Ok(r),
        }
    })();
    b.blank();
    out
}

/// The product's picture, or None when it isn't one (no SVG).
pub fn picture(net: &dyn Net, url: &str) -> Option<Vec<u8>> {
    let clean = web::clean(url)?;
    let (body, kind, _) = fetch(net, &clean, MAX_PICTURE, "image/*").ok()?;
    let kind = kind.to_lowercase();
    (kind.starts_with("image/") && !kind.contains("svg") && !body.is_empty()).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{FakeBrowser, FakeNet};

    const PAGE: &str = r#"<html><head><title>Kettle | Big W</title><script type="application/ld+json">{"@type":"Product","name":"Kettle","offers":{"price":"79.95","priceCurrency":"AUD"}}</script></head></html>"#;

    #[test]
    fn a_plain_page() {
        let net = FakeNet::default().page("https://www.bigw.com.au/k", PAGE);
        let r = read(&net, "https://www.bigw.com.au/k", true).unwrap();
        assert_eq!((r.price, r.currency.as_str()), (7995, "AUD"));
    }

    #[test]
    fn redirects_are_checked_and_gone_pages_said() {
        let net = FakeNet::default()
            .redirect("https://shop.com.au/a", "/b")
            .page("https://shop.com.au/b", PAGE)
            .status("https://shop.com.au/gone", 404)
            .redirect("https://shop.com.au/home", "https://192.168.1.1/x");
        assert_eq!(
            read(&net, "https://shop.com.au/a", true).unwrap().price,
            7995
        );
        assert_eq!(
            read(&net, "https://shop.com.au/gone", true),
            Err(Problem::Gone)
        );
        assert_eq!(
            read(&net, "https://shop.com.au/home", true),
            Err(Problem::NotWeb)
        );
        assert_eq!(read(&net, "file:///etc/passwd", true), Err(Problem::NotWeb));
    }

    #[test]
    fn offline_and_closed_shops() {
        let mut net = FakeNet::default();
        net.offline = true;
        assert_eq!(
            read(&net, "https://shop.com.au/a", true),
            Err(Problem::Offline)
        );
        let net = FakeNet::default().unknown("closed.com.au");
        assert_eq!(
            read(&net, "https://closed.com.au/a", true),
            Err(Problem::Gone)
        );
    }

    #[test]
    fn shopify_data() {
        let html = r#"<html><script src="https://cdn.shopify.com/x.js"></script><meta property="product:price:currency" content="AUD"><meta property="product:price:amount" content="80"></html>"#;
        let net = FakeNet::default()
            .page("https://jeans.com.au/products/blue", html)
            .page(
                "https://jeans.com.au/products/blue.js",
                r#"{"title":"Blue","price":8000,"compare_at_price":10000,"variants":[]}"#,
            );
        let r = read(&net, "https://jeans.com.au/products/blue", true).unwrap();
        assert_eq!(
            (r.price, r.was, r.currency.as_str()),
            (8000, Some(10_000), "AUD")
        );
    }

    // Saved answers from made-up shops (`samples/`): what a server sends when it isn't a product page, each with a
    // price-like number on it. No live call is made.
    const TOO_MANY: &str = include_str!("../samples/too-many-requests-429.html");
    const CAPTCHA: &str = include_str!("../samples/captcha-403.html");
    const GONE: &str = include_str!("../samples/gone-404.html");
    const SOFT_GONE: &str = include_str!("../samples/soft-404-200.html");
    const SHOP: &str = "https://www.example-shop.com.au/apple-airpods-4";
    /// What the page script finds on each of them: the biggest price on the page, a guess.
    const GUESS: &str = r#"{"price":79,"name":"Wireless Earbuds","guess":true}"#;

    fn turned_away(status: u16, page: &str) -> Result<Reading, Problem> {
        let net = FakeNet::default().status(SHOP, status).with_browser(
            FakeBrowser::answering(SHOP, GUESS)
                .status(status)
                .showing(page),
        );
        read(&net, SHOP, true)
    }

    #[test]
    fn no_price_from_a_page_that_turned_the_app_away() {
        // 429: asked too often (JB Hi-Fi, 16 Dec 2026: "$79" on the first read)
        assert_eq!(turned_away(429, TOO_MANY), Err(Problem::Blocked));
        // 403 with a bot check that never clears
        assert_eq!(turned_away(403, CAPTCHA), Err(Problem::Blocked));
        // a server error, whatever the page shows
        assert_eq!(turned_away(503, PAGE), Err(Problem::Blocked));
        // without the browser, the plain request's status alone says so
        let net = FakeNet::default().status(SHOP, 429);
        assert_eq!(read(&net, SHOP, false), Err(Problem::Blocked));
        let net = FakeNet::default().status(SHOP, 403);
        assert_eq!(read(&net, SHOP, false), Err(Problem::Blocked));
        // the words a person sees
        assert_eq!(
            Problem::words_for(Problem::Blocked.key()),
            "The shop didn't let Price Tracker read the page right now"
        );
    }

    #[test]
    fn no_price_from_a_page_that_is_gone() {
        // 404 and 410, with prices on the page
        assert_eq!(turned_away(404, GONE), Err(Problem::Gone));
        assert_eq!(turned_away(410, GONE), Err(Problem::Gone));
        let net = FakeNet::default().status(SHOP, 404);
        assert_eq!(read(&net, SHOP, false), Err(Problem::Gone));
        // "page not found" answered as 200: the plain request sees its title
        let net = FakeNet::default().page(SHOP, SOFT_GONE);
        assert_eq!(read(&net, SHOP, false), Err(Problem::Gone));
        // and the browser, its words
        assert_eq!(turned_away(200, SOFT_GONE), Err(Problem::Gone));
        assert_eq!(Problem::words_for(Problem::Gone.key()), "The page is gone");
    }

    #[test]
    fn a_cleared_bot_check_still_reads_the_page_data() {
        // the browser keeps the check's 403 once the real page opens: its own product data is read
        let data = r#"{"price":249,"name":"AirPods 4"}"#;
        let browser = FakeBrowser::answering(SHOP, data)
            .status(403)
            .words_in_turn(&[
                "Just a moment... | Checking your browser",
                "AirPods 4 | Example Shop",
            ]);
        let net = FakeNet::default().status(SHOP, 403).with_browser(browser);
        assert_eq!(read(&net, SHOP, true).map(|r| r.price), Ok(24_900));
        // but never a guess from its words
        let browser = FakeBrowser::answering(SHOP, GUESS)
            .status(403)
            .words_in_turn(&[
                "Just a moment... | Checking your browser",
                "AirPods 4 | Example Shop",
            ]);
        let net = FakeNet::default().status(SHOP, 403).with_browser(browser);
        assert_eq!(read(&net, SHOP, true), Err(Problem::Blocked));
        // nor the data on an error page that was never a check
        let browser = FakeBrowser::answering(SHOP, data).status(403);
        let net = FakeNet::default().status(SHOP, 403).with_browser(browser);
        assert_eq!(read(&net, SHOP, true), Err(Problem::Blocked));
    }

    #[test]
    fn a_failed_check_keeps_the_last_good_price() {
        let old = pricetracker::model::Link {
            price: Some(24_900),
            ..pricetracker::model::Link::new(SHOP)
        };
        let after = old.failed(Problem::Blocked, 5);
        assert_eq!(
            (after.price, after.notes.problem.as_str()),
            (Some(24_900), "blocked")
        );
        let after = old.failed(Problem::Gone, 5);
        assert_eq!(after.price, Some(24_900));
    }

    #[test]
    fn a_bot_check_goes_to_the_browser() {
        let browser = FakeBrowser::answering(
            "https://www.bunnings.com.au/drill",
            r#"{"price":149,"name":"Drill"}"#,
        );
        let net = FakeNet::default()
            .page(
                "https://www.bunnings.com.au/drill",
                "<title>Just a moment...</title>",
            )
            .with_browser(browser);
        let r = read(&net, "https://www.bunnings.com.au/drill", true).unwrap();
        assert_eq!(r.price, 14_900);
        assert_eq!(
            read(&net, "https://www.bunnings.com.au/drill", false),
            Err(Problem::Blocked)
        );
    }
}
