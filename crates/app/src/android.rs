//! On Android: the app's start, the shell's hooks (the hourly price check, Plenty Connect's sync, the daily backup,
//! the Watching widget) and the phone's side of the logic's `Phone` and `Net` and the screens' [`crate::AppPhone`],
//! all through Plenty Core's shell.

use std::net::{IpAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use plenty_shell::phone::Phone as ShellPhone;
use plenty_sync::calendar_bridge::Zone as _;
use plenty_sync::{AppInfo, Client, SystemClock};
use pricetracker::reading::{Problem, Reading};
use pricetracker_logic::connect::{self, Server};
use pricetracker_logic::phone::{Browser, Hop, Net, NoAnswer, Notice, PageState, Phone};
use pricetracker_logic::run::{self, Options};
use pricetracker_logic::{w, APP, VERSION};

use crate::kept::{self, lock};
use crate::TrackerWindow;

/// Plenty Connect's client, made once.
static CLIENT: OnceLock<Option<Arc<Client>>> = OnceLock::new();
/// One sync or check at a time from the hooks.
static HOOKS: Mutex<()> = Mutex::new(());
/// The widget's provider (a one-line stub of plenty-shell's `PlentyWidget`).
const WIDGET_CLASS: &str = "org.plentysoftware.pricetracker.WatchingWidget";

/// The client: its details in a store in the app's own folder (`connect`), signing with the Keystore key 0.1.0
/// made (`plenty-connect-pricetracker`), so a joined phone stays joined.
fn client(p: &ShellPhone) -> Option<Arc<Client>> {
    CLIENT
        .get_or_init(|| {
            let files = p.files()?;
            let store = Arc::new(plenty_store::Store::open(&files.join("connect")).ok()?);
            if let Some(dir) = files.parent() {
                let left = plenty_store::takeover::read_left(dir, &["plenty_connect"]);
                if let Some(old) = left.prefs.get("plenty_connect") {
                    let old: std::collections::BTreeMap<String, serde_json::Value> =
                        old.iter().map(|(k, v)| (k.clone(), v.plain())).collect();
                    let n = plenty_sync::client::take_over(store.as_ref(), &old).unwrap_or(0);
                    p.log(&format!("connect: took over {n} details"));
                }
            }
            let key =
                plenty_shell::android::KeystoreKey::for_phone(p, &plenty_shell::key_alias(APP))
                    .ok()?;
            let info = AppInfo {
                app: APP.into(),
                version: VERSION.into(),
                group: plenty_shell::phone::group(p),
                install: plenty_shell::phone::install(p),
            };
            Some(Arc::new(Client::new(
                info,
                Arc::new(plenty_sync::http::UreqHttp::new()),
                Arc::new(key),
                store,
                Arc::new(SystemClock),
            )))
        })
        .clone()
}

/// 0.1.0's channels, with their ids kept.
fn channels(p: &ShellPhone) {
    use plenty_shell::notify::{make_channel, Channel, Importance};
    for (id, name, _, loud) in run::CHANNELS {
        let _ = make_channel(
            p,
            &Channel {
                sound: loud,
                vibrate: loud,
                ..Channel::new(
                    id,
                    &w(name),
                    if loud {
                        Importance::Default
                    } else {
                        Importance::Low
                    },
                )
            },
        );
    }
}

/// The shell's phone, as the logic and the screens ask of it.
#[derive(Clone, Copy)]
struct Android<'a>(&'a ShellPhone);

impl Phone for Android<'_> {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn zone(&self) -> String {
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn data_dir(&self) -> Option<PathBuf> {
        self.0.files().map(|f| f.join("rust"))
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.0
            .files()
            .and_then(|f| f.parent().map(|p| p.to_path_buf()))
    }
    fn show(&self, n: &Notice) {
        let note = plenty_shell::notify::Notice {
            id: n.id,
            channel: n.channel.clone(),
            title: n.title.clone(),
            text: n.text.clone(),
            open: n.open.clone(),
            ..plenty_shell::notify::Notice::default()
        };
        let _ = plenty_shell::notify::show_notice(self.0, &note);
    }
    fn notifications_allowed(&self) -> bool {
        plenty_shell::notify::allowed(self.0)
    }
    fn widgets_changed(&self) {
        let _ = plenty_shell::widget::refresh_all(self.0);
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
}

/// The browser out of sight (Plenty Core's shell `webpage`).
impl Browser for Android<'_> {
    fn open(&self, url: &str, site: &str) {
        let _ = plenty_shell::webpage::open(self.0, url, site);
    }
    fn state(&self) -> PageState {
        let s = plenty_shell::webpage::state(self.0);
        PageState {
            finished: s.finished,
            status: s.status,
            failed: s.failed,
            no_browser: s.no_browser,
        }
    }
    fn run(&self, script: &str, seconds: i32) -> String {
        plenty_shell::webpage::run(self.0, script, seconds)
    }
    fn blank(&self) {
        plenty_shell::webpage::blank(self.0);
    }
}

impl Net for Android<'_> {
    fn hop(&self, url: &str, max: u64, accept: &str) -> Result<Hop, NoAnswer> {
        use plenty_sync::http::{fetch_hop, FetchError, FetchLimits};
        let limits = FetchLimits {
            connect: Duration::from_secs(15),
            total: Duration::from_secs(40),
            max_bytes: max,
        };
        let headers = [
            ("User-Agent", pricetracker_logic::read::USER_AGENT),
            ("Accept", accept),
            ("Accept-Language", "en-AU,en;q=0.9"),
        ];
        match fetch_hop(url, limits, &headers, None) {
            Ok(plenty_sync::http::Hop::Redirect(to)) => Ok(Hop::Redirect(to)),
            Ok(plenty_sync::http::Hop::Page { body, content_type }) => {
                Ok(Hop::Page(body, content_type))
            }
            Err(FetchError::Status(s)) => Ok(Hop::Status(s)),
            Err(FetchError::Unreachable) | Err(FetchError::TooLong) => Err(NoAnswer::Unreachable),
            Err(_) => Err(NoAnswer::Broken),
        }
    }
    fn resolve(&self, host: &str) -> Option<Vec<IpAddr>> {
        let found: Vec<IpAddr> = (host, 443)
            .to_socket_addrs()
            .ok()?
            .map(|a| a.ip())
            .collect();
        (!found.is_empty()).then_some(found)
    }
    fn online(&self) -> bool {
        plenty_shell::webpage::network(self.0).0
    }
    fn on_wifi(&self) -> bool {
        plenty_shell::webpage::network(self.0).1
    }
    fn browser(&self) -> Option<&dyn Browser> {
        Some(self)
    }
    fn wait(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// plenty-sync's client as a round's server.
struct ClientServer<'a>(&'a Client);

impl Server for ClientServer<'_> {
    fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, String> {
        self.0.call(method, path, body).map_err(|e| e.message)
    }
    fn person(&self) -> Option<String> {
        self.0.person_id()
    }
    fn keeps_price_tracker(&self) -> bool {
        self.0
            .hello()
            .map(|h| connect::hello_has(&h))
            .unwrap_or(false)
    }
}

/// One sync with Plenty Connect, noting how it went.
fn sync(p: &ShellPhone) {
    let Some(c) = client(p).filter(|c| c.is_joined()) else {
        return;
    };
    let phone = Android(p);
    let k = kept::kept(&phone);
    let mut g = lock(&k);
    let r = connect::round(&mut g, &phone, &ClientServer(&c), true, true);
    match r {
        Ok(()) => {
            g.state.sync_last = phone.now();
            g.state.sync_problem.clear();
        }
        Err(e) => g.state.sync_problem = e,
    }
    let _ = g.save_state();
    drop(g);
    kept::refresh_ui();
}

/// A backup a day into the app's own folder (the newest 7), and a copy in the folder the person picked.
fn backup(p: &ShellPhone) {
    let phone = Android(p);
    let k = kept::kept(&phone);
    let (due, tree) = {
        let g = lock(&k);
        (
            pricetracker_logic::data::backup_due(g.state.last_backup, phone.now()),
            g.state.backup_tree.clone(),
        )
    };
    if !due {
        return;
    }
    let mut g = lock(&k);
    let _ = pricetracker_logic::data::daily_backup(&mut g, &phone);
    if !tree.is_empty() {
        let (name, bytes) = pricetracker_logic::data::backup(&g, &phone);
        drop(g);
        let _ = backup_to_tree(p, &tree, &name, &bytes);
    }
}

fn backup_to_tree(p: &ShellPhone, tree: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    use plenty_sync::phone::folder::Folder;
    use std::io::Write;
    let folder = plenty_shell::files::TreeFolder::new(p, tree);
    let mut out = folder.write(None, name).map_err(|e| e.to_string())?;
    out.write_all(bytes).map_err(|e| e.to_string())?;
    drop(out);
    let mut names: Vec<String> = folder
        .list(None)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| l.name)
        .filter(|n| n.starts_with(pricetracker::data::FILE_START))
        .collect();
    names.sort();
    while names.len() > pricetracker_logic::data::KEEP_BACKUPS {
        let old = names.remove(0);
        let _ = folder.remove(None, &old);
    }
    Ok(())
}

/// The hourly check: 0.1.0's own jobs cancelled once, then the check when its hour has come, a sync and the backup.
fn check_hour(p: &ShellPhone) {
    let phone = Android(p);
    let k = kept::kept(&phone);
    let (due, old_gone) = {
        let g = lock(&k);
        (run::due_now(&g, &phone, &phone), g.state.old_jobs_gone)
    };
    if !old_gone {
        for j in pricetracker::takeover::OLD_JOBS {
            let _ = plenty_shell::background::cancel(p, j);
        }
        let mut g = lock(&k);
        g.state.old_jobs_gone = true;
        let _ = g.save_state();
    }
    if due {
        run::check(
            &k,
            &phone,
            &phone,
            &Options::background(),
            &|| false,
            &|_, _| {},
        );
        kept::refresh_ui();
    }
}

fn background_hook(job: &str, p: &ShellPhone) -> bool {
    let Ok(_one) = HOOKS.lock() else { return false };
    if job == run::JOB {
        check_hour(p);
        sync(p);
        backup(p);
    } else if job.starts_with("sync") {
        sync(p);
    }
    true
}

fn notification_hook(_action: &str, _note: i32, _p: &ShellPhone) {}

/// The Watching widget: the things being watched, best price and the latest change, a tap opens one.
fn widget_hook(
    _widget: i32,
    _tap: Option<&str>,
    p: &ShellPhone,
) -> Option<plenty_shell::widget::WidgetView> {
    let phone = Android(p);
    let k = kept::kept(&phone);
    let g = lock(&k);
    let f = pricetracker_logic::views::Fmt::new(
        &g,
        "AU",
        pricetracker_logic::phone::tz(&phone),
        phone.now(),
    );
    let things = g.things(phone.now());
    let cards: Vec<pricetracker_logic::views::Card> =
        pricetracker_logic::views::watching(&f, &things, "", "all", "state")
            .into_iter()
            .flat_map(|g| g.cards)
            .take(4)
            .collect();
    let mut v = plenty_shell::widget::WidgetView::new("pt_widget")
        .text("pt_widget_title", &w("pt_widget_title"))
        .open("pt_widget_title", "");
    if cards.is_empty() {
        return Some(
            v.text("pt_widget_1", &w("pt_widget_empty"))
                .open("pt_widget_1", ""),
        );
    }
    for i in 0..4 {
        let view = format!("pt_widget_{}", i + 1);
        match cards.get(i) {
            Some(c) => {
                let line = [c.name.as_str(), c.price.as_str(), c.status.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                v = v.text(&view, &line).shown(&view, true).open(&view, &c.id);
            }
            None => v = v.shown(&view, false),
        }
    }
    Some(v)
}

fn door_hook(_p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    None
}

impl crate::AppPhone for Android<'static> {
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn ask(&self, permission: &str) {
        if permission == "notifications" && !plenty_shell::notify::allowed(self.0) {
            let _ =
                plenty_shell::permission::ask(self.0, &[plenty_shell::permission::NOTIFICATIONS]);
        }
    }
    fn phone_dark(&self) -> bool {
        plenty_shell::screen::phone_dark(self.0)
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn client(&self) -> Option<Arc<Client>> {
        client(self.0)
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn share_file(&self, name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let path = plenty_shell::files::shared_file(self.0, name)
            .ok_or_else(|| w("plenty_move_failed"))?;
        std::fs::write(&path, bytes).map_err(|_| w("plenty_move_failed"))?;
        plenty_shell::files::share_files(
            self.0,
            &[(path, mime.to_string())],
            &w("app_launcher_name"),
        )
    }
    fn share_text(&self, text: &str) {
        let _ = plenty_shell::files::share_text(self.0, &w("app_launcher_name"), text);
    }
    fn save_file(
        &self,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let p: &'static ShellPhone = self.0;
        let _ =
            plenty_shell::files::pick(
                p,
                &plenty_shell::files::Pick::Create(mime.into(), name.into()),
                move |got| {
                    then(got.is_some_and(|address| {
                        plenty_shell::files::write(p, &address, &bytes).is_ok()
                    }))
                },
            );
    }
    fn pick_file(&self, mime: &str, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        let p: &'static ShellPhone = self.0;
        let _ = plenty_shell::files::pick(
            p,
            &plenty_shell::files::Pick::Open(mime.into()),
            move |got| {
                then(
                    got.and_then(|address| plenty_shell::files::read(p, &address).ok())
                        .filter(|b| b.len() < 256 * 1024 * 1024),
                );
            },
        );
    }
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Folder, then);
    }
    fn paste_text(&self) -> Option<String> {
        plenty_shell::files::paste_text(self.0)
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(bool) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let _ = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(matches!(a, plenty_shell::biometric::Answer::Yes))
        });
    }
    fn add_widget(&self) -> bool {
        plenty_shell::widget::can_pin(self.0)
            && plenty_shell::widget::request_pin(self.0, WIDGET_CLASS)
    }
    fn run_job(&self, job: &str) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(5),
            true,
        );
    }
    fn read_link(&self, url: &str, then: Box<dyn FnOnce(Result<Reading, Problem>) + Send>) {
        let (phone, url) = (*self, url.to_string());
        std::thread::spawn(move || then(pricetracker_logic::read::read(&phone, &url, true)));
    }
    fn check_now(
        &self,
        only: Option<String>,
        progress: Box<dyn Fn(usize, usize) + Send>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let phone = *self;
        std::thread::spawn(move || {
            let k = kept::kept(&phone);
            let done = run::check(
                &k,
                &phone,
                &phone,
                &Options::asked(only.as_deref()),
                &|| false,
                &|n, of| progress(n, of),
            );
            then(done);
        });
    }
    fn show_page(
        &self,
        s: plenty_shell::webpage::Screen,
        then: Box<dyn FnOnce(Option<String>) + Send>,
    ) {
        if plenty_shell::webpage::show(self.0, &s, then).is_err() {
            crate::say_later(&w("pt_no_webview"));
        }
    }
    fn shared_in(&self) -> Option<String> {
        static SEEN: Mutex<Option<String>> = Mutex::new(None);
        let text = plenty_shell::widget::opened_text(self.0)?;
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if seen.as_deref() == Some(text.as_str()) {
            return None;
        }
        *seen = Some(text.clone());
        Some(text)
    }
    fn opened_at(&self) -> Option<String> {
        if !OPENING_UNREAD.swap(false, std::sync::atomic::Ordering::SeqCst)
            && !plenty_shell::widget::took_new_intent(self.0)
        {
            return None;
        }
        plenty_shell::widget::opened_at(self.0, &[]).or_else(|| {
            plenty_shell::widget::opened_link(self.0, "plentyconnect")
                .map(|l| format!("{}{l}", crate::JOIN_PLACE))
        })
    }
}

/// Whether this screen's opening intent is still to be read. Set again each time Android makes the screen afresh
/// (a `plentyconnect://join` link or Android's app-settings button opens it anew in the same process, through
/// `PlentyOpen`, and that new screen's intent isn't a new intent to the old one).
static OPENING_UNREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    if slint::android::init(app).is_err() {
        return;
    }
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    OPENING_UNREAD.store(true, std::sync::atomic::Ordering::SeqCst);
    channels(phone);
    // the check comes every hour, and does nothing until its hour has come (Settings › Price checks)
    let _ = plenty_shell::background::schedule(
        phone,
        run::JOB,
        plenty_shell::background::When::every(60),
        true,
    );
    if let Ok(win) = TrackerWindow::new() {
        crate::run(&win, Rc::new(Android(phone)));
        let _ = slint::ComponentHandle::run(&win);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
    widget: widget_hook,
}
