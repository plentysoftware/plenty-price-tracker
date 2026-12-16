//! Web addresses (0.1.0's `Web`): which ones the app may open, and the shop's name from one.
//!
//! Only https pages out on the internet: never `file:`, `content:`, `javascript:`, a bare number, the home network
//! (`.local`, `.lan`, `localhost`…) or an address with a name and password in it. Shops' and ads' tracking bits
//! (`utm_…`, `gclid`…) come off.

/// The longest address taken.
pub const MAX_LEN: usize = 2000;

const TRACKING: &[&str] = &[
    "gclid",
    "fbclid",
    "gad_source",
    "gbraid",
    "wbraid",
    "msclkid",
    "srsltid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "_ga",
    "ref_src",
];

/// An address taken apart (what `java.net.URI` gave 0.1.0).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Parts {
    user: bool,
    host: String,
    port: Option<u16>,
    path: String,
    query: Option<String>,
}

/// Takes apart what follows `https://` (the `#` part already gone). None where `java.net.URI` would refuse it or find
/// no host.
fn parts(rest: &str) -> Option<Parts> {
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (auth, tail) = rest.split_at(end);
    let (path, query) = match tail.split_once('?') {
        Some((p, q)) => (p, Some(q.to_string())),
        None => (tail, None),
    };
    for piece in [path, query.as_deref().unwrap_or("")] {
        if !uri_chars(piece) {
            return None;
        }
    }
    let (user, hostport) = match auth.rsplit_once('@') {
        Some((_, h)) => (true, h),
        None => (false, auth),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, "")) => (h, None),
        Some((h, p)) => (h, Some(p.parse::<u16>().ok()?)),
        None => (hostport, None),
    };
    let ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !host.starts_with(['.', '-'])
        && !host.contains("..");
    if !ok {
        return None;
    }
    Some(Parts {
        user,
        host: host.to_ascii_lowercase().trim_end_matches('.').to_string(),
        port,
        path: path.to_string(),
        query,
    })
}

/// Characters `java.net.URI` allows in a path or query (escapes whole).
fn uri_chars(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' {
            let hex = |k: usize| b.get(i + k).is_some_and(u8::is_ascii_hexdigit);
            if !(hex(1) && hex(2)) {
                return false;
            }
            i += 3;
            continue;
        }
        if c.is_ascii_control() || matches!(c, b'"' | b'<' | b'>' | b'`' | b' ') {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `t` starts with a scheme (`mailto:`, `javascript:`).
fn has_scheme(t: &str) -> bool {
    let mut chars = t.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    for c in chars {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| s.get(prefix.len()..).unwrap_or(""))
}

/// A web address as it should be opened: https, with a real host, and without the tracking bits. None for anything
/// else.
///
/// ```
/// use pricetracker::web::clean;
/// assert_eq!(clean("jbhifi.com.au/products/x").as_deref(), Some("https://jbhifi.com.au/products/x"));
/// assert_eq!(clean("javascript:alert(1)"), None);
/// ```
pub fn clean(typed: &str) -> Option<String> {
    let mut t = typed.trim().to_string();
    if t.is_empty()
        || t.chars().count() > MAX_LEN
        || t.chars()
            .any(|c| (c as u32) <= 0x20 || c == '\\' || c as u32 == 0x7f)
    {
        return None;
    }
    if !t.contains("://") {
        let before = t.split('/').next().unwrap_or("");
        if has_scheme(&t) || !before.contains('.') {
            return None;
        }
        t = format!("https://{t}");
    }
    if let Some(rest) = strip_ci(&t, "http://") {
        t = format!("https://{rest}");
    }
    let rest = strip_ci(&t, "https://")?;
    if !rest.is_ascii() {
        return None;
    }
    let fixed = rest
        .split('#')
        .next()
        .unwrap_or("")
        .replace('|', "%7C")
        .replace('{', "%7B")
        .replace('}', "%7D")
        .replace('^', "%5E")
        .replace('[', "%5B")
        .replace(']', "%5D");
    let p = parts(&fixed)?;
    if p.user || !p.host.contains('.') || is_private_name(&p.host) {
        return None;
    }
    let query = p.query.map(|q| {
        q.split('&')
            .filter(|kv| {
                let k = kv.split('=').next().unwrap_or("").to_lowercase();
                !k.starts_with("utm_") && !TRACKING.contains(&k.as_str())
            })
            .collect::<Vec<_>>()
            .join("&")
    });
    let port = match p.port {
        Some(n) if n > 0 && n != 443 => format!(":{n}"),
        _ => String::new(),
    };
    let path = if p.path.is_empty() { "/" } else { &p.path };
    let q = match query {
        Some(q) if !q.is_empty() => format!("?{q}"),
        _ => String::new(),
    };
    Some(format!("https://{}{port}{path}{q}", p.host))
}

/// Every web address in some text (pasted, or shared from a browser), each once, cleaned.
///
/// ```
/// let found = pricetracker::web::find_all("See https://a.com.au/x, and https://b.com.au/y.");
/// assert_eq!(found, ["https://a.com.au/x", "https://b.com.au/y"]);
/// ```
pub fn find_all(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let next = [
            lower.get(i..).and_then(|s| s.find("http://")),
            lower.get(i..).and_then(|s| s.find("https://")),
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(at) = next.map(|n| n + i) else { break };
        let rest = text.get(at..).unwrap_or("");
        let len = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
            .unwrap_or(rest.len());
        let found = rest.get(..len).unwrap_or("");
        let trimmed = found.trim_end_matches(['.', ',', ')', ']', ';']);
        if let Some(c) = clean(trimmed) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        i = at + len.max(1);
    }
    out
}

/// A name or number that's on the home network, not out on the internet.
pub fn is_private_name(host: &str) -> bool {
    let h = host
        .trim_matches(['[', ']'])
        .to_lowercase()
        .trim_end_matches('.')
        .to_string();
    if h.bytes().all(|b| b.is_ascii_digit() || b == b'.') || h.contains(':') {
        return true;
    }
    h == "localhost"
        || [
            ".local",
            ".lan",
            ".internal",
            ".home",
            ".home.arpa",
            ".localhost",
        ]
        .iter()
        .any(|s| h.ends_with(s))
}

/// An address's host, lower case, without a trailing dot ("" when it has none).
pub fn host(url: &str) -> String {
    let t = url.trim();
    let rest = strip_ci(t, "https://")
        .or_else(|| strip_ci(t, "http://"))
        .unwrap_or("");
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
    let h = auth.split(':').next().unwrap_or("");
    h.to_lowercase().trim_end_matches('.').to_string()
}

/// A host without its "www.", "m.", "mobile." or "shop.".
pub fn site(url: &str) -> String {
    let h = host(url);
    let mut s = h.as_str();
    for p in ["www.", "m.", "mobile.", "shop."] {
        s = s.strip_prefix(p).unwrap_or(s);
    }
    s.to_string()
}

/// Whether `to` is a page on the same shop's site as `from` (its own name, or one under it).
///
/// ```
/// use pricetracker::web::same_site;
/// assert!(same_site("https://www.harveynorman.com.au/laptop", "https://m.harveynorman.com.au/x"));
/// assert!(!same_site("https://www.harveynorman.com.au/laptop", "https://harveynorman.com.au.evil.net/x"));
/// ```
pub fn same_site(from: &str, to: &str) -> bool {
    if strip_ci(to, "https://").is_none() {
        return false;
    }
    let a = site(from);
    let b = site(to);
    !a.is_empty()
        && (b == a
            || b.ends_with(&format!(".{a}"))
            || (a.ends_with(&format!(".{b}")) && b.contains('.') && b.chars().count() > 6))
}

const NAMES: &[(&str, &str)] = &[
    ("jbhifi.com.au", "JB Hi-Fi"),
    ("harveynorman.com.au", "Harvey Norman"),
    ("thegoodguys.com.au", "The Good Guys"),
    ("officeworks.com.au", "Officeworks"),
    ("binglee.com.au", "Bing Lee"),
    ("bigw.com.au", "Big W"),
    ("kmart.com.au", "Kmart"),
    ("target.com.au", "Target"),
    ("bunnings.com.au", "Bunnings"),
    ("amazon.com.au", "Amazon"),
    ("ebay.com.au", "eBay"),
    ("appliancesonline.com.au", "Appliances Online"),
    ("costco.com.au", "Costco"),
    ("myer.com.au", "Myer"),
    ("davidjones.com", "David Jones"),
    ("kogan.com", "Kogan"),
    ("catch.com.au", "Catch"),
    ("supercheapauto.com.au", "Supercheap Auto"),
    ("repco.com.au", "Repco"),
    ("bcf.com.au", "BCF"),
    ("anacondastores.com", "Anaconda"),
    ("rebelsport.com.au", "Rebel"),
    ("babybunting.com.au", "Baby Bunting"),
    ("ikea.com", "IKEA"),
    ("mwave.com.au", "Mwave"),
    ("scorptec.com.au", "Scorptec"),
    ("centrecom.com.au", "Centre Com"),
    ("pccasegear.com", "PC Case Gear"),
    ("umart.com.au", "Umart"),
    ("peteralexander.com.au", "Peter Alexander"),
    ("justjeans.com.au", "Just Jeans"),
    ("4wdsupacentre.com.au", "Kings"),
    ("totaltools.com.au", "Total Tools"),
    ("sydneytools.com.au", "Sydney Tools"),
    ("mitre10.com.au", "Mitre 10"),
    ("chemistwarehouse.com.au", "Chemist Warehouse"),
    ("theiconic.com.au", "The Iconic"),
    ("samsung.com", "Samsung"),
    ("apple.com", "Apple"),
    ("lenovo.com", "Lenovo"),
    ("dell.com", "Dell"),
];

/// The shop's name: the usual one for a shop the app knows, else from its address ("acme-tools.com.au" is "Acme
/// tools"). At most 60 characters.
///
/// ```
/// assert_eq!(pricetracker::web::shop_name("https://www.jbhifi.com.au/products/x"), "JB Hi-Fi");
/// ```
pub fn shop_name(url: &str) -> String {
    let s = site(url);
    if let Some((_, name)) = NAMES
        .iter()
        .find(|(k, _)| s == *k || s.ends_with(&format!(".{k}")))
    {
        return (*name).to_string();
    }
    let name = s
        .split('.')
        .find(|p| {
            p.chars().count() > 2 && !["www", "store", "shop", "com", "net", "org"].contains(p)
        })
        .unwrap_or(&s)
        .replace('-', " ");
    let mut chars = name.chars();
    let titled: String = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    titled.chars().take(60).collect()
}

/// An address's path without its query, trailing slash or `#` part, starting with `/` (0.1.0's `pathOf`).
pub fn path_of(url: &str) -> String {
    let after = url.split_once("://").map_or(url, |(_, r)| r);
    let path = after.split_once('/').map_or("", |(_, p)| p);
    let path = path.split(['?', '#']).next().unwrap_or("");
    format!("/{}", path.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0.1.0's PageReaderTest.addresses
    #[test]
    fn addresses() {
        assert_eq!(
            clean("http://www.JBHIFI.com.au/products/x?utm_source=a&variant=1&gclid=z#top")
                .as_deref(),
            Some("https://www.jbhifi.com.au/products/x?variant=1")
        );
        assert_eq!(
            clean("jbhifi.com.au/products/x").as_deref(),
            Some("https://jbhifi.com.au/products/x")
        );
        for bad in [
            "",
            "hello",
            "file:///a",
            "content://x.y/z",
            "javascript:alert(1)",
            "intent://x.com/#Intent;end",
            "https://192.168.1.1/x",
            "https://127.0.0.1",
            "https://[::1]/",
            "https://nas.local/x",
            "https://user:pw@shop.com/x",
            "https://shop.com\\@evil.com/",
            "https://localhost/x",
            "https://nas/x",
        ] {
            assert_eq!(clean(bad), None, "{bad}");
        }
        assert_eq!(
            find_all("See https://a.com.au/x, and https://b.com.au/y."),
            ["https://a.com.au/x", "https://b.com.au/y"]
        );
        assert_eq!(
            clean("https://shop.com.au").as_deref(),
            Some("https://shop.com.au/")
        );
        assert_eq!(
            clean("https://shop.com.au:8443/a?").as_deref(),
            Some("https://shop.com.au:8443/a")
        );
        assert_eq!(
            clean("https://shop.com.au:443/a").as_deref(),
            Some("https://shop.com.au/a")
        );
        assert_eq!(
            clean("https://shop.com.au/a|b").as_deref(),
            Some("https://shop.com.au/a%7Cb")
        );
        assert_eq!(
            find_all("x https://a.com.au/x https://a.com.au/x"),
            ["https://a.com.au/x"]
        );
    }

    // 0.1.0's PageReaderTest.sameSite
    #[test]
    fn same_sites() {
        let a = "https://www.harveynorman.com.au/laptop";
        assert!(same_site(a, "https://harveynorman.com.au/other"));
        assert!(same_site(a, "https://m.harveynorman.com.au/x"));
        assert!(same_site(a, "https://api.harveynorman.com.au/x"));
        assert!(!same_site(a, "https://harveynorman.com.au.evil.net/x"));
        assert!(!same_site(a, "https://evil-harveynorman.com.au/x"));
        assert!(!same_site(a, "http://www.harveynorman.com.au/x"));
        assert!(!same_site(a, "https://com.au/x"));
    }

    // 0.1.0's PageReaderTest.shopNames
    #[test]
    fn shop_names() {
        assert_eq!(
            shop_name("https://www.jbhifi.com.au/products/x"),
            "JB Hi-Fi"
        );
        assert_eq!(
            shop_name("https://www.thegoodguys.com.au/x"),
            "The Good Guys"
        );
        assert_eq!(shop_name("https://www.acme-tools.com.au/x"), "Acme tools");
        assert_eq!(shop_name("https://store.bigw.com.au/x"), "Big W");
    }

    #[test]
    fn paths() {
        assert_eq!(path_of("https://a.com/x/y/?q=1"), "/x/y");
        assert_eq!(path_of("https://a.com"), "/");
        assert!(is_private_name("10.0.0.1"));
        assert!(is_private_name("[fe80::1]"));
        assert!(!is_private_name("shop.com.au"));
    }
}
