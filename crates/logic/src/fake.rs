//! Fakes for the tests: a phone with a set clock and folder, a network of made-up shop pages, and a browser that
//! answers its scripts as a real page would.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

use crate::phone::{Browser, Hop, Net, NoAnswer, Notice, PageState, Phone};

/// A phone at a set time, keeping things in a folder of its own.
pub struct FakePhone {
    /// Now.
    pub now: i64,
    /// Its folder.
    pub dir: PathBuf,
    /// The app's own folder (0.1.0's files).
    pub app: Option<PathBuf>,
    /// The notifications shown.
    pub shown: RefCell<Vec<Notice>>,
}

impl FakePhone {
    /// A phone with its folder in `dir`.
    pub fn new(dir: &std::path::Path, now: i64) -> FakePhone {
        FakePhone {
            now,
            dir: dir.to_path_buf(),
            app: None,
            shown: RefCell::new(Vec::new()),
        }
    }
}

impl Phone for FakePhone {
    fn now(&self) -> i64 {
        self.now
    }
    fn zone(&self) -> String {
        "Australia/Sydney".into()
    }
    fn data_dir(&self) -> Option<PathBuf> {
        Some(self.dir.clone())
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.app.clone()
    }
    fn show(&self, n: &Notice) {
        self.shown.borrow_mut().push(n.clone());
    }
}

/// A browser on one made-up page: the page script finds `answer`.
pub struct FakeBrowser {
    url: String,
    answer: String,
    opened: RefCell<String>,
}

impl FakeBrowser {
    /// A page at `url` whose price script answers `answer`.
    pub fn answering(url: &str, answer: &str) -> FakeBrowser {
        FakeBrowser {
            url: url.into(),
            answer: answer.into(),
            opened: RefCell::new(String::new()),
        }
    }
}

fn quoted(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

impl Browser for FakeBrowser {
    fn open(&self, url: &str, _site: &str) {
        *self.opened.borrow_mut() = url.to_string();
    }
    fn state(&self) -> PageState {
        PageState {
            finished: true,
            status: 200,
            failed: false,
            no_browser: false,
        }
    }
    fn run(&self, script: &str, _seconds: i32) -> String {
        if script == pricetracker::reading::WORDS_JS {
            quoted("Drill | Shop")
        } else if script == pricetracker::reading::SETTLE_JS {
            quoted("3:1:1000")
        } else if script == "location.href" {
            quoted(&self.opened.borrow())
        } else if script == "location.pathname" {
            quoted(&pricetracker::web::path_of(&self.url))
        } else if script == pricetracker::reading::PAGE_JS && *self.opened.borrow() == self.url {
            quoted(&self.answer)
        } else {
            "null".into()
        }
    }
    fn blank(&self) {}
}

/// A network of made-up pages.
#[derive(Default)]
pub struct FakeNet {
    pages: BTreeMap<String, Hop>,
    unknown: Vec<String>,
    /// No connection.
    pub offline: bool,
    browser: Option<FakeBrowser>,
}

impl FakeNet {
    /// A page.
    pub fn page(mut self, url: &str, html: &str) -> FakeNet {
        let kind = if url.ends_with(".js") {
            "application/json"
        } else {
            "text/html; charset=utf-8"
        };
        self.pages
            .insert(url.into(), Hop::Page(html.as_bytes().to_vec(), kind.into()));
        self
    }
    /// A picture.
    pub fn picture(mut self, url: &str, bytes: &[u8]) -> FakeNet {
        self.pages
            .insert(url.into(), Hop::Page(bytes.to_vec(), "image/jpeg".into()));
        self
    }
    /// A redirect.
    pub fn redirect(mut self, url: &str, to: &str) -> FakeNet {
        self.pages.insert(url.into(), Hop::Redirect(to.into()));
        self
    }
    /// An answer with a problem.
    pub fn status(mut self, url: &str, status: u16) -> FakeNet {
        self.pages.insert(url.into(), Hop::Status(status));
        self
    }
    /// A host that doesn't exist.
    pub fn unknown(mut self, host: &str) -> FakeNet {
        self.unknown.push(host.into());
        self
    }
    /// With a browser.
    pub fn with_browser(mut self, b: FakeBrowser) -> FakeNet {
        self.browser = Some(b);
        self
    }
}

impl Net for FakeNet {
    fn hop(&self, url: &str, _max: u64, _accept: &str) -> Result<Hop, NoAnswer> {
        if self.offline {
            return Err(NoAnswer::Unreachable);
        }
        self.pages.get(url).cloned().ok_or(NoAnswer::Unreachable)
    }
    fn resolve(&self, host: &str) -> Option<Vec<IpAddr>> {
        if self.offline || self.unknown.iter().any(|h| h == host) {
            return None;
        }
        Some(vec![IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9))])
    }
    fn online(&self) -> bool {
        !self.offline
    }
    fn browser(&self) -> Option<&dyn Browser> {
        self.browser.as_ref().map(|b| b as &dyn Browser)
    }
}
