//! Money: whole cents inside (family answer 50), read from and written to files as 0.1.0's numbers were (a whole
//! dollar amount as `1299`, else `79.95`), and prices as shops write them.

use serde_json::Value;

/// Cents.
pub type Cents = i64;

/// The most a price may be (0.1.0's `MAX_PRICE`, $1,000,000,000), in cents.
pub const MAX: Cents = 100_000_000_000;

/// Dollars as cents, rounded to the nearest cent. None for NaN, infinities and anything out of range.
pub fn from_f64(d: f64) -> Option<Cents> {
    if !d.is_finite() || d.abs() >= 1e12 {
        return None;
    }
    Some((d * 100.0).round() as i64)
}

/// A price in a file or record (0.1.0's `money`): a number, or a number as text, above 0 and under $1,000,000,000.
///
/// ```
/// use serde_json::json;
/// use pricetracker::money::read;
/// assert_eq!(read(&json!(79.95)), Some(7995));
/// assert_eq!(read(&json!("12.5")), Some(1250));
/// assert_eq!(read(&json!(-4)), None);
/// assert_eq!(read(&json!(null)), None);
/// ```
pub fn read(v: &Value) -> Option<Cents> {
    let d = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if !(d > 0.0 && d < 1e9) {
        return None;
    }
    from_f64(d).filter(|c| *c > 0)
}

/// Cents as 0.1.0 wrote a price: whole dollars as a whole number, else dollars with their cents.
///
/// ```
/// use pricetracker::money::to_json;
/// assert_eq!(to_json(129_900).to_string(), "1299");
/// assert_eq!(to_json(4550).to_string(), "45.5");
/// ```
pub fn to_json(c: Cents) -> Value {
    if c % 100 == 0 {
        Value::from(c / 100)
    } else {
        serde_json::Number::from_f64(c as f64 / 100.0)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

/// An optional price: the number, or `null`.
pub fn opt_json(c: Option<Cents>) -> Value {
    c.map(to_json).unwrap_or(Value::Null)
}

/// A price as a shop or a person writes it (0.1.0's `PageReader.money`): `1299`, `"1299.00"`, `"$1,299"`,
/// `"1.299,00 €"`, `"1 299"`. The first number in it; a comma before one or two digits at the end is the decimal
/// point. None when there's no number (`"free"`).
///
/// ```
/// use pricetracker::money::from_written;
/// assert_eq!(from_written("1.299,00 €"), Some(129_900));
/// assert_eq!(from_written("free"), None);
/// ```
pub fn from_written(s: &str) -> Option<Cents> {
    written_f64(s).and_then(from_f64)
}

/// [`from_written`] as dollars (0.1.0 compared these before checking they were above 0).
pub fn written_f64(s: &str) -> Option<f64> {
    let s = join_thousands(s.trim());
    let chars: Vec<char> = s.chars().collect();
    let start = chars.iter().position(char::is_ascii_digit)?;
    let d: String = chars
        .iter()
        .skip(start)
        .take_while(|c| c.is_ascii_digit() || **c == '.' || **c == ',')
        .collect();
    let n = if d.contains(',') && d.contains('.') {
        if d.rfind(',') > d.rfind('.') {
            d.replace('.', "").replace(',', ".")
        } else {
            d.replace(',', "")
        }
    } else if d.contains(',') {
        if comma_cents(&d) {
            d.replace(',', ".")
        } else {
            d.replace(',', "")
        }
    } else {
        d
    };
    n.trim_end_matches('.').parse::<f64>().ok()
}

/// A value as 0.1.0's reader took it (`money(Any?)`): a number as it is, words read by [`written_f64`].
pub fn value_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|d| d.is_finite()),
        Value::String(s) => written_f64(s),
        _ => None,
    }
}

/// Ends in a comma and one or two digits (`,\d{1,2}$`).
fn comma_cents(d: &str) -> bool {
    match d.rfind(',') {
        Some(i) => {
            let tail = d.get(i + 1..).unwrap_or("");
            (1..=2).contains(&tail.len()) && tail.bytes().all(|b| b.is_ascii_digit())
        }
        None => false,
    }
}

/// A space between a digit and three more digits taken out ("1 299" is 1299).
fn join_thousands(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, c) in chars.iter().enumerate() {
        if c.is_whitespace()
            && i > 0
            && chars.get(i - 1).is_some_and(char::is_ascii_digit)
            && (1..=3).all(|k| chars.get(i + k).is_some_and(char::is_ascii_digit))
        {
            continue;
        }
        out.push(*c);
    }
    out
}

/// A price as a person types it again (0.1.0's `plain`): `1299` or `12.50`.
///
/// ```
/// assert_eq!(pricetracker::money::plain(129_900), "1299");
/// assert_eq!(pricetracker::money::plain(1250), "12.50");
/// ```
pub fn plain(c: Cents) -> String {
    if c % 100 == 0 {
        (c / 100).to_string()
    } else {
        format!("{}.{:02}", c / 100, (c % 100).abs())
    }
}

/// Two decimals, as the spreadsheet writes (`%.2f`).
pub fn two_places(c: Cents) -> String {
    let sign = if c < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", c.abs() / 100, c.abs() % 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // 0.1.0's PageReaderTest.money
    #[test]
    fn as_written() {
        assert_eq!(from_written("$1,299"), Some(129_900));
        assert_eq!(from_written("1,299.50"), Some(129_950));
        assert_eq!(from_written("1.299,00 €"), Some(129_900));
        assert_eq!(from_written("1 299"), Some(129_900));
        assert_eq!(from_written("free"), None);
        assert_eq!(from_written("12,5"), Some(1250));
        assert_eq!(from_written("AU $45.50"), Some(4550));
        assert_eq!(from_written("1.2.3"), None);
    }

    #[test]
    fn written_back_as_0_1_0_wrote_them() {
        for (c, s) in [
            (129_900, "1299"),
            (7995, "79.95"),
            (4550, "45.5"),
            (1, "0.01"),
            (100_000, "1000"),
        ] {
            assert_eq!(to_json(c).to_string(), s);
            assert_eq!(read(&serde_json::from_str(s).unwrap()), Some(c));
        }
        assert_eq!(read(&json!(1e9)), None);
        assert_eq!(read(&json!(0)), None);
        assert_eq!(two_places(129_950), "1299.50");
    }
}
