//! Plenty Price Tracker's app logic, with no screens: what the Slint app (`crates/app`) and the shell's hooks (the
//! hourly check, the widget, a shared link) use.
//!
//! - [`phone`]: everything the logic asks of the phone ([`phone::Phone`]) and the network ([`phone::Net`], with
//!   Android's browser out of sight, [`phone::Browser`]); the shell on Android, fakes in tests.
//! - [`keep`]: what's kept: each thing a record in Plenty Core's store (collection `pricetracker`, id `t-<id>`, with
//!   the store's 30-day bin), the settings record, each link's notes and the app's own state beside it.
//! - [`takeover`]: 0.1.0's files read once and moved in; the old files are only read.
//! - [`read`]: one shop's page read: a plain request first, then the browser out of sight for shops that turn
//!   plain requests away or draw their prices with scripts.
//! - [`run`]: a check of every price (or one thing's), what it found, and the notifications.
//! - [`act`]: the changes people make: add and change, the bin with Undo, remove a shop with Undo, typed prices,
//!   Read the price with me, I bought it, Stop watching, Watch again, the alerts.
//! - [`connect`]: one round with Plenty Connect (0.1.0's `TrackerSync`: ids per person, the newer wins).
//! - [`devices`]: Other ways to sync (another device, a folder) through Plenty Core's runner (0.1.0's
//!   `TrackerPhoneSync`: the same ids and shapes).
//! - [`data`]: Your data (the app's file, Restore, the spreadsheet), backups, the settings file and copy.
//! - [`views`]: what each screen shows, in words.
//! - [`pages`]: Price Tracker's own Settings pages.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod act;
pub mod connect;
pub mod data;
pub mod devices;
pub mod keep;
pub mod pages;
pub mod phone;
pub mod read;
pub mod run;
pub mod takeover;
pub mod views;

#[cfg(test)]
pub mod fake;

/// Plenty Core's backups and moving (the app's Transfer between devices sends to a device nearby with its `lan`).
pub use plenty_backup;

/// The app colour: deep teal.
pub const BAR: u32 = 0x0A6661;
/// The accent: price-tag yellow.
pub const ACCENT: u32 = 0xFFC93C;
/// The app's key (Plenty Connect, backups, the Keystore key).
pub const APP: &str = pricetracker::APP;
/// The app's ID.
pub const APP_ID: &str = "org.plentysoftware.pricetracker";
/// The version.
pub const VERSION: &str = "0.22.0";
/// The app's page on GitHub (Help, Send feedback, About).
pub const REPO: &str = "https://github.com/plentysoftware/plenty-price-tracker";

/// A word: Price Tracker's own (the engine's), else Plenty Core's.
pub fn w(key: &str) -> String {
    if pricetracker::words::has(key) {
        pricetracker::words::w(key)
    } else {
        plenty_ui::words::word(key).to_string()
    }
}

/// A word with its blanks filled (`%1$s`, `%d`…).
pub fn fill(key: &str, args: &[&str]) -> String {
    pricetracker::words::fill_text(&w(key), args)
}

/// A counted word (`key#one` or `key#other`).
pub fn count(key: &str, n: i64) -> String {
    pricetracker::words::count(key, n)
}
