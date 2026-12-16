//! Plenty Price Tracker's engine: the rules and the data, with no screens and no phone calls.
//!
//! It keeps 0.1.0's facts exactly: a thing and its shops' links (each with its price, "was" price, stock, currency
//! and a history of changes, at most 500), the second look at a wild jump, why a price couldn't be read, the alerts
//! and what to tell after a check, the best, lowest, first and saved prices and the last change, which web addresses
//! may be opened (https only, tracking bits off, never the home network) and the shop's name, reading a price from a
//! shop's page (schema.org Product in JSON-LD, meta tags, microdata, Shopify's own data, and what the page's own
//! script found in a browser), bot-check pages, the checks' timing and quiet time, the settings and their rules, the
//! backup file and Restore's merge, Send to someone (`PLENTYPRICE1:`), the spreadsheet's rows, Plenty Connect's
//! record shapes (`<person>.t-<id>`, `<person>.settings`), the takeover of 0.1.0's files, and the words.
//!
//! Money is whole cents inside (family answer 50), written to files and records as 0.1.0 wrote its numbers.
//!
//! ```
//! use pricetracker::money;
//! assert_eq!(money::from_written("$1,299"), Some(129_900));
//! assert_eq!(money::to_json(7995).to_string(), "79.95");
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod checks;
pub mod data;
pub mod decide;
pub mod ids;
pub mod model;
pub mod money;
pub mod reading;
pub mod settings;
pub mod sync;
pub mod takeover;
pub mod web;
pub mod words;

/// Plenty Connect's collection (always private).
pub const COLLECTION: &str = "pricetracker";
/// The app's name in files and backups.
pub const APP: &str = "pricetracker";
/// A day in milliseconds.
pub const DAY: i64 = 24 * 60 * 60 * 1000;
/// An hour in milliseconds.
pub const HOUR: i64 = 60 * 60 * 1000;

/// The sources that ask for words, so a test can check every word they ask for is there.
#[cfg(test)]
pub(crate) const SOURCES: &[&str] = &[
    include_str!("checks.rs"),
    include_str!("data.rs"),
    include_str!("decide.rs"),
    include_str!("model.rs"),
    include_str!("reading.rs"),
    include_str!("settings.rs"),
];
