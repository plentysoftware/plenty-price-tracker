//! 0.1.0's `PageReaderTest`, vector for vector, and each kind of shop page.

use super::*;
use serde_json::json;

fn ld(json: &str) -> String {
    format!("<html><head><title>Slim 7 Laptop | Shop</title></head><script type=\"application/ld+json\">{json}</script></html>")
}
const URL: &str = "https://www.shop.com.au/products/slim-7";

#[test]
fn json_ld() {
    let r = from_html(
        &ld(r#"{"@type":"Product","name":"Slim 7 Laptop","image":["/i.jpg"],"offers":{"@type":"Offer","price":"1299.00","priceCurrency":"AUD","availability":"https://schema.org/InStock"}}"#),
        URL,
    )
    .unwrap();
    assert_eq!(r.price, 129_900);
    assert_eq!(r.currency, "AUD");
    assert_eq!(r.in_stock, Some(true));
    assert_eq!(r.name, "Slim 7 Laptop");
    assert_eq!(r.image, "https://www.shop.com.au/i.jpg");
    assert_eq!(r.was, None);
}

#[test]
fn graph_offers_list_and_strikethrough() {
    let r = from_html(
        &ld(r#"{"@graph":[{"@type":"WebPage"},{"@type":["Product"],"name":"X","offers":[{"price":0},{"price":899,"availability":"OutOfStock","priceSpecification":[{"priceType":"https://schema.org/StrikethroughPrice","price":999}]}]}]}"#),
        URL,
    )
    .unwrap();
    assert_eq!(r.price, 89_900);
    assert_eq!(r.was, Some(99_900));
    assert_eq!(r.in_stock, Some(false));
}

#[test]
fn this_pages_product_not_a_related_one() {
    let r = from_html(
        &ld(r#"[{"@type":"Product","name":"Mouse","url":"https://www.shop.com.au/products/mouse","offers":{"price":20}},{"@type":"Product","name":"Slim 7 Laptop","url":"https://www.shop.com.au/products/slim-7","offers":{"price":1299}}]"#),
        URL,
    )
    .unwrap();
    assert_eq!(r.price, 129_900);
    // by name in the title, when no address says
    let r = from_html(
        &ld(r#"[{"@type":"Product","name":"Mouse","offers":{"price":20}},{"@type":"Product","name":"Slim 7 Laptop","offers":{"price":1299}}]"#),
        "https://www.shop.com.au/p/1",
    )
    .unwrap();
    assert_eq!(r.price, 129_900);
}

#[test]
fn variants_and_aggregates() {
    let p = |j: &str| from_html(&ld(j), URL).unwrap().price;
    assert_eq!(
        p(
            r#"{"@type":"ProductGroup","name":"T","hasVariant":[{"@type":"Product","offers":{"price":10}}]}"#
        ),
        1000
    );
    assert_eq!(
        p(
            r#"{"@type":"Product","offers":{"@type":"AggregateOffer","lowPrice":12,"highPrice":20}}"#
        ),
        1200
    );
    assert_eq!(
        p(r#"{"@type":"Product","offers":{"@type":"AggregateOffer","offers":[{"price":15}]}}"#),
        1500
    );
    assert_eq!(
        p(
            r#"{"@type":"http://schema.org/Product","offers":{"priceSpecification":{"price":"33.10"}}}"#
        ),
        3310
    );
    assert_eq!(
        p(
            r#"{"@type":"WebPage","mainEntity":{"@type":"IndividualProduct","offers":{"price":"7"}}}"#
        ),
        700
    );
}

#[test]
fn a_broken_block_does_not_stop_the_next() {
    let html = "<script type='application/ld+json'>{oops</script><script type='application/ld+json'>{\"@type\":\"Product\",\"offers\":{\"price\":5}}</script>";
    assert_eq!(from_html(html, URL).unwrap().price, 500);
}

#[test]
fn meta_tags() {
    let r = from_html(
        r#"<meta property="og:title" content="Kettle &amp; toaster"><meta content="79.95" property="product:price:amount"><meta property="product:price:currency" content="AUD">"#,
        URL,
    )
    .unwrap();
    assert_eq!(r.price, 7995);
    assert_eq!(r.name, "Kettle & toaster");
    assert_eq!(r.currency, "AUD");
    let sale = from_html(
        r#"<meta property="product:price:amount" content="100"><meta property="product:sale_price:amount" content="80">"#,
        URL,
    )
    .unwrap();
    assert_eq!(sale.price, 8000);
    assert_eq!(sale.was, Some(10_000));
}

#[test]
fn microdata() {
    assert_eq!(
        from_html("<span itemprop=\"price\">$45.50</span>", URL)
            .unwrap()
            .price,
        4550
    );
    let r = from_html(
        r#"<div itemscope><meta itemprop="price" content="12.00"><link itemprop="availability" href="https://schema.org/InStock"><meta itemprop="priceCurrency" content="aud"></div>"#,
        URL,
    )
    .unwrap();
    assert_eq!(r.price, 1200);
    assert_eq!(r.in_stock, Some(true));
    assert_eq!(r.currency, "AUD");
}

#[test]
fn no_price() {
    assert_eq!(from_html("<html><title>Hello</title></html>", URL), None);
    assert_eq!(
        from_html(&ld(r#"{"@type":"Product","name":"X"}"#), URL),
        None
    );
    assert_eq!(
        from_html(&ld(r#"{"@type":"Product","offers":{"price":"0.00"}}"#), URL),
        None
    );
}

#[test]
fn shopify() {
    let o = json!({"title":"Jeans","price":8000,"compare_at_price":10000,"available":true,"featured_image":"//cdn.shopify.com/a.jpg","variants":[{"id":11,"price":8000,"compare_at_price":10000,"available":true},{"id":22,"price":9000,"compare_at_price":null,"available":false}]});
    let r = from_shopify(&o, None).unwrap();
    assert_eq!(r.price, 8000);
    assert_eq!(r.was, Some(10_000));
    assert_eq!(r.image, "https://cdn.shopify.com/a.jpg");
    let v = from_shopify(&o, Some("22")).unwrap();
    assert_eq!(v.price, 9000);
    assert_eq!(v.was, None);
    assert_eq!(v.in_stock, Some(false));
    assert_eq!(
        shopify_address("https://x.com/products/jeans?variant=22").as_deref(),
        Some("https://x.com/products/jeans.js")
    );
    assert_eq!(
        shopify_variant("https://x.com/products/jeans?a=1&variant=22").as_deref(),
        Some("22")
    );
    assert_eq!(shopify_address("https://x.com/collections/all"), None);
}

#[test]
fn from_the_page_itself() {
    let r = from_page(r#"{"price":199,"was":249,"guess":true,"name":"X"}"#).unwrap();
    assert_eq!(r.price, 19_900);
    assert_eq!(r.was, Some(24_900));
    assert!(r.guess);
    assert_eq!(from_page("{}"), None);
    assert_eq!(from_page(""), None);
    assert_eq!(js_text("\"{\\\"price\\\":5}\""), "{\"price\":5}");
    assert_eq!(js_text("null"), "");
}

#[test]
fn bot_checks() {
    assert!(looks_like_check("Just a moment... | Checking your browser"));
    assert!(!looks_like_check("Slim 7 Laptop | Shop"));
    assert!(settled_has_price("3:0:1200"));
    assert!(!settled_has_price("0:0:1200"));
}

#[test]
fn stock_words() {
    assert_eq!(stock("https://schema.org/OutOfStock"), Some(false));
    assert_eq!(stock("oos"), Some(false));
    assert_eq!(stock("https://schema.org/PreOrder"), Some(true));
    assert_eq!(stock("boost"), None);
    assert_eq!(Problem::of("no-price"), Some(Problem::NoPrice));
    assert_eq!(Problem::words_for("odd"), crate::words::w("pt_p_odd"));
}

#[test]
fn not_found_pages_and_turned_away_pages() {
    for page in [
        "Page Not Found | Example Shop | Sorry",
        "404 | Example Shop",
        "Example Shop | The page you\u{2019}re looking for isn\u{2019}t here",
        "Error 404 | Oops",
    ] {
        assert!(looks_like_not_found(page), "{page}");
    }
    for page in [
        "404 Gaming Mouse | Example Shop | $79",
        "Apple AirPods 4 | JB Hi-Fi | $249",
        " | ",
    ] {
        assert!(!looks_like_not_found(page), "{page}");
    }
    assert_eq!(
        title_words("<html><head><title>Page not found</title></head><body><h1 class=\"x\">Oops! <span>Gone</span></h1>"),
        "Page not found | Oops! Gone"
    );
    assert!(looks_like_check("429 Too Many Requests | Try again later"));
    assert!(looks_like_check("Attention Required! | Cloudflare"));
    assert!(!looks_like_check("Apple AirPods 4 | JB Hi-Fi"));
}
