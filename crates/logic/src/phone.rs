//! What Price Tracker's logic asks of the phone and the network. On Android the app answers through Plenty Core's
//! shell; in tests fakes answer. Everything has a harmless default.

use std::net::IpAddr;
use std::path::PathBuf;

/// A notification (Plenty Core's `notify::Notice` on the phone).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notice {
    /// The app's own number for it: showing the same number again replaces it.
    pub id: i32,
    /// Its channel (0.1.0's ids: `prices`, `prices_quiet`, `problems`).
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words (shown whole when opened).
    pub text: String,
    /// Where a tap opens: a thing's id, or "" for Watching.
    pub open: String,
}

/// The phone, as Price Tracker's logic sees it.
pub trait Phone {
    /// Now, in ms since 1970.
    fn now(&self) -> i64;
    /// The phone's time zone (an IANA name).
    fn zone(&self) -> String;
    /// Where the app keeps its store and state (`files/rust`).
    fn data_dir(&self) -> Option<PathBuf>;
    /// The app's own private folder (`/data/data/<app id>`), where 0.1.0's files are.
    fn app_dir(&self) -> Option<PathBuf> {
        None
    }
    /// Shows a notification.
    fn show(&self, _notice: &Notice) {}
    /// Notifications are allowed.
    fn notifications_allowed(&self) -> bool {
        true
    }
    /// Draws the widget again.
    fn widgets_changed(&self) {}
    /// A line in the phone's log: ids and counts only, never a name or an address.
    fn log(&self, _line: &str) {}
}

/// The phone's time zone, as jiff knows it (UTC when the name isn't known).
pub fn tz(phone: &dyn Phone) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(&phone.zone()).unwrap_or(jiff::tz::TimeZone::UTC)
}

/// One hop's answer from the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hop {
    /// Sent on somewhere else (the `Location`, as given).
    Redirect(String),
    /// The answer and its content type.
    Page(Vec<u8>, String),
    /// It answered with a problem (the HTTP status).
    Status(u16),
}

/// Why a hop got no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoAnswer {
    /// Nothing answered (no connection, timed out, refused, TLS failed).
    Unreachable,
    /// It answered, but not with anything usable (too big, broken).
    Broken,
}

/// What the page out of sight has done so far (Plenty Core's `webpage::PageState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageState {
    /// It finished loading (or gave up).
    pub finished: bool,
    /// The main page's HTTP status.
    pub status: u16,
    /// It couldn't be loaded, it tried to leave the site, or the browser stopped.
    pub failed: bool,
    /// Android's browser is off or missing.
    pub no_browser: bool,
}

/// Android's browser, out of sight (Plenty Core's shell `webpage`). One page at a time.
pub trait Browser {
    /// Opens `url`, staying on `site`.
    fn open(&self, url: &str, site: &str);
    /// How it's going.
    fn state(&self) -> PageState;
    /// Runs a script on the page, waiting up to `seconds`: its answer as Android gives it (JSON), or "".
    fn run(&self, script: &str, seconds: i32) -> String;
    /// Stops and blanks the page.
    fn blank(&self);
}

/// The network, as reading a shop's page needs it.
pub trait Net {
    /// Fetches one address over https, never following a redirect: at most `max` bytes.
    fn hop(&self, url: &str, max: u64, accept: &str) -> Result<Hop, NoAnswer>;
    /// Looks a host up (None: the name doesn't exist, or the phone is offline).
    fn resolve(&self, host: &str) -> Option<Vec<IpAddr>>;
    /// The phone has a working connection to the internet.
    fn online(&self) -> bool {
        true
    }
    /// The phone is on Wi-Fi (or another connection that isn't charged by the amount).
    fn on_wifi(&self) -> bool {
        true
    }
    /// Android's browser out of sight, when there is one.
    fn browser(&self) -> Option<&dyn Browser> {
        None
    }
    /// Waits (a bot check clearing, a page settling).
    fn wait(&self, _ms: u64) {}
}
