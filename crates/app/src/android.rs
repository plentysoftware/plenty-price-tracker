//! On Android: the app's start, the shell's hooks (the hourly price check, Plenty Connect's sync, your other devices
//! and the folder, the daily backup, the Watching widget, the family door other Plenty apps knock on) and the phone's
//! side of the logic's `Phone` and `Net` and the screens' [`crate::AppPhone`],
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
    // What this app sends (Settings › Plenty Connect)
    let (things, settings) = (g.state.sends("things"), g.state.sends("settings"));
    let r = connect::round(&mut g, &phone, &ClientServer(&c), things, settings);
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
    // locked with the backup password when there is one (Settings › Backups)
    let password = plenty_shell::secret::backup_password(p);
    let mut g = lock(&k);
    let _ = pricetracker_logic::data::daily_backup(&mut g, &phone, password.as_deref());
    if !tree.is_empty() {
        let (name, bytes) = pricetracker_logic::data::backup(&g, &phone);
        drop(g);
        if let Ok(bytes) = pricetracker_logic::data::locked(password.as_deref(), bytes) {
            let _ = backup_to_tree(p, &tree, &name, &bytes);
        }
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

/// Other ways to sync's place (0.1.0's `<no-backup>/plenty_sync`), made once, 0.1.0's pairings and folder taken
/// over (`plenty_connect_othersync`).
fn sync_keep(p: &ShellPhone) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
    static KEEP: OnceLock<Arc<plenty_sync::phone::keep::Keep>> = OnceLock::new();
    if let Some(k) = KEEP.get() {
        return Some(k.clone());
    }
    let dir = p.no_backup()?.join("plenty_sync");
    let sealer = plenty_shell::secret::KeystoreSealer::sync(p).ok()?;
    let keep = plenty_sync::phone::keep::Keep::new(dir, Box::new(sealer));
    if !keep.has_status() {
        let xml = p
            .files()
            .and_then(|f| {
                f.parent()
                    .map(|d| d.join("shared_prefs/plenty_connect_othersync.xml"))
            })
            .and_then(|f| std::fs::read_to_string(f).ok());
        let prefs: serde_json::Map<String, serde_json::Value> = xml
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default();
        keep.take_over(&prefs);
    }
    Some(KEEP.get_or_init(|| Arc::new(keep)).clone())
}

/// One sync with your other devices and the folder, here and now.
fn other_sync_here(
    p: &ShellPhone,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let phone = Android(p);
    let k = kept::kept(&phone);
    let open = |tree: &str| -> Option<Box<dyn plenty_sync::phone::folder::Folder + '_>> {
        Some(Box::new(plenty_shell::files::TreeFolder::new(p, tree)))
    };
    let password = || plenty_shell::secret::backup_password(p);
    let name = plenty_shell::phone::device_name(p);
    let ran = pricetracker_logic::devices::run(
        &phone, &k, &keep, &wifi, &open, &password, &name, listen_ms, manual,
    );
    if ran.changed > 0 {
        kept::refresh_ui();
        // what came goes on to Plenty Connect too
        if client(p).is_some_and(|c| c.is_joined()) {
            run_soon(p, "sync");
        }
    }
    ran
}

/// The next background round with your other devices and the folder, if anything is set up.
fn schedule_other(p: &ShellPhone) {
    if sync_keep(p).is_some_and(|keep| keep.is_set_up(crate::now_ms())) {
        let _ = plenty_shell::background::schedule(
            p,
            pricetracker_logic::devices::JOB,
            plenty_shell::background::When::Once(pricetracker_logic::devices::next_in(
                crate::now_ms(),
            )),
            false,
        );
    }
}

fn run_soon(p: &ShellPhone, job: &str) {
    let _ =
        plenty_shell::background::schedule(p, job, plenty_shell::background::When::Once(5), true);
}

/// The privacy round (Plenty Core 0.33.0): Price Tracker goes online (shops, Plenty Connect) and shares files.
fn privacy_on(p: &ShellPhone, shared: &plenty_ui::shared::Shared) -> Option<String> {
    plenty_shell::privacy_round::start(p.files(), plenty_shell::privacy_round::online_pieces(true));
    plenty_shell::privacy_round::apply(shared)
}

fn background_hook(job: &str, p: &ShellPhone) -> bool {
    let Ok(_one) = HOOKS.lock() else { return false };
    // the privacy round before a background job (offline mode, the proxy, What this app sent)
    {
        let k = crate::kept::kept(&Android(p));
        let shared = plenty_ui::shared::Shared::from_prefs(&crate::kept::lock(&k).state.shared);
        let _ = privacy_on(p, &shared);
    }
    let set_up = || sync_keep(p).is_some_and(|keep| keep.is_set_up(crate::now_ms()));
    if job == run::JOB {
        check_hour(p);
        sync(p);
        if set_up() {
            other_sync_here(p, plenty_sync::phone::runner::QUICK_MS, false);
        }
        backup(p);
    } else if job == pricetracker_logic::devices::JOB {
        other_sync_here(p, plenty_sync::phone::runner::BACKGROUND_MS, false);
        schedule_other(p);
    } else if job.starts_with("sync") {
        sync(p);
        if set_up() {
            other_sync_here(p, plenty_sync::phone::runner::QUICK_MS, false);
        }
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

/// Price Tracker's family door (0.1.0's, from the shared code): other Plenty apps here ask whether it's joined, ask it
/// to sync, for a join code, to join or leave, and for its pairings with other devices.
struct TrackerDoor<'a>(&'a ShellPhone);

impl plenty_sync::family::Door for TrackerDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        let c = client(self.0);
        let phone = Android(self.0);
        let k = kept::kept(&phone);
        let g = lock(&k);
        plenty_sync::family::Status {
            joined: c.as_ref().is_some_and(|c| c.is_joined()),
            server: c.as_ref().and_then(|c| c.server_id()),
            house: c.as_ref().and_then(|c| c.server_name()),
            person: c.as_ref().and_then(|c| c.person_name()),
            device: c.as_ref().and_then(|c| c.device_name()),
            last_sync: g.state.sync_last,
            problem: Some(g.state.sync_problem.clone()).filter(|p| !p.is_empty()),
            can: Vec::new(),
            group: plenty_shell::phone::group(self.0),
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, resync: bool) {
        if resync {
            let phone = Android(self.0);
            let k = kept::kept(&phone);
            let mut g = lock(&k);
            g.state.since = 0;
            let _ = g.save_state();
        }
        run_soon(self.0, "sync");
    }
    fn code(&self, app: &str) -> Result<Option<String>, String> {
        let c = client(self.0).ok_or_else(|| "not joined".to_string())?;
        let codes = c.join_codes(&[app]).map_err(|e| e.message)?;
        Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l))
    }
    fn join(
        &self,
        link: &plenty_sync::link::JoinLink,
        device: &str,
        _interval: Option<i32>,
    ) -> Result<(), String> {
        let c = client(self.0).ok_or_else(|| "no client".to_string())?;
        let name = if device.is_empty() {
            plenty_shell::phone::device_name(self.0)
        } else {
            device.to_string()
        };
        c.join(link, &name, None).map_err(|e| e.message)?;
        run_soon(self.0, "sync");
        kept::refresh_ui();
        Ok(())
    }
    fn leave(&self) {
        if let Some(c) = client(self.0) {
            let _ = c.leave(false);
        }
        let phone = Android(self.0);
        let k = kept::kept(&phone);
        connect::left(&mut lock(&k));
        kept::refresh_ui();
    }
    /// Price Tracker syncs at its own times (with each hourly check, and when something changes).
    fn interval(&self, _minutes: i32) {}
    fn pairings(&self) -> Vec<plenty_sync::family::Pairing> {
        sync_keep(self.0)
            .map(|k| plenty_sync::phone::runner::pairings(&k, crate::now_ms()))
            .unwrap_or_default()
    }
    fn unpair(&self, id: &str) -> bool {
        sync_keep(self.0)
            .and_then(|k| k.remove_pair(id, true, crate::now_ms()))
            .is_some()
    }
}

fn door_hook(p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    Some(Box::new(TrackerDoor(p)))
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
        } else if permission == "camera" && !self.camera_allowed() {
            let _ = plenty_shell::permission::ask(self.0, &[plenty_shell::permission::CAMERA]);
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
    fn join_host(&self) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        let p: &'static ShellPhone = self.0;
        let host = plenty_shell::join::ShellJoin::new(
            p,
            &w("app_name"),
            move || client(p).is_some_and(|c| c.is_joined() && !c.needs_rejoin()),
            move |link, _now| {
                let c = client(p).ok_or_else(|| w("plenty_connect_bad_link"))?;
                let name = plenty_shell::phone::device_name(p);
                c.join(&link, &name, None).map_err(|e| e.message)?;
                crate::later(|win, st, phone| crate::more::joined_now(win, st, phone));
                Ok(())
            },
        )
        .with_syncs(vec![w("pt_kind_things"), w("pt_kind_settings")]);
        Some(Rc::new(host))
    }
    fn about_phone(&self) -> (String, i32, String) {
        let sdk = plenty_shell::phone::sdk(self.0);
        (
            crate::more::android_version(sdk),
            sdk,
            plenty_shell::phone::device_name(self.0),
        )
    }
    fn clear_sent(&self) {
        plenty_shell::privacy_round::clear_sent();
    }
    fn privacy_apply(&self, shared: &plenty_ui::shared::Shared) -> Option<String> {
        privacy_on(self.0, shared)
    }
    fn privacy(&self, now: i64) -> plenty_ui::privacy::Privacy {
        let offset = jiff::Timestamp::from_millisecond(now)
            .map(|t| {
                i64::from(
                    t.to_zoned(pricetracker_logic::phone::tz(self))
                        .offset()
                        .seconds(),
                ) * 1000
            })
            .unwrap_or(0);
        plenty_shell::privacy_round::privacy(
            plenty_shell::privacy_round::online_pieces(true),
            plenty_shell::privacy_round::genuine(self.0),
            now,
            offset,
        )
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
        run_soon(self.0, job);
    }
    fn run_later(&self, job: &str, secs: i64) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(secs),
            false,
        );
    }
    fn camera_allowed(&self) -> bool {
        plenty_shell::permission::has(self.0, plenty_shell::permission::CAMERA)
    }
    fn nearby(&self) -> Option<(String, String)> {
        let host = plenty_shell::net::local_address(self.0)?.to_string();
        Some((host, plenty_shell::phone::package(self.0)?))
    }
    fn scan_code(&self, prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Code(prompt.into()),
            then,
        );
    }
    fn has_backup_password(&self) -> bool {
        plenty_shell::secret::has_backup_password(self.0)
    }
    fn backup_password(&self) -> Option<String> {
        plenty_shell::secret::backup_password(self.0)
    }
    fn set_backup_password(&self, password: Option<&str>) -> Result<(), String> {
        plenty_shell::secret::set_backup_password(self.0, password)
    }
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        sync_keep(self.0)
    }
    fn other_sync(
        &self,
        listen_ms: i64,
        manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || then(other_sync_here(p, listen_ms, manual)));
    }
    fn pair(
        &self,
        scanned: Option<String>,
        show: Box<dyn Fn(String) + Send + Sync>,
        check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        use plenty_sync::phone::runner::{pair_scan, pair_show, PairProblem};
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || {
            let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
                then(Err(PairProblem::NoWifi));
                return;
            };
            let name = plenty_shell::phone::device_name(p);
            let ask = |n: &str, c: &str| check(n.to_string(), c.to_string());
            let now = crate::now_ms;
            let r = match scanned {
                Some(text) => pair_scan(
                    &keep,
                    pricetracker_logic::devices::APP,
                    &name,
                    &wifi,
                    &text,
                    &ask,
                    &now,
                ),
                None => pair_show(
                    &keep,
                    pricetracker_logic::devices::APP,
                    &name,
                    &wifi,
                    &|l| show(l.to_string()),
                    &ask,
                    &stop,
                    &now,
                ),
            };
            then(r);
        });
    }
    fn pair_offers(
        &self,
        mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_offers(p, &mine)));
    }
    fn pair_used_by(&self, id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_used_by(p, &id)));
    }
    fn unpair_everywhere(&self, id: String) {
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || plenty_shell::family::unpair_everywhere(p, &id));
    }
    fn stop_folder(&self) {
        if let Some(keep) = sync_keep(self.0) {
            let tree = keep.status().folder;
            let folder = tree
                .as_deref()
                .map(|t| plenty_shell::files::TreeFolder::new(self.0, t));
            plenty_sync::phone::runner::stop_folder(
                &keep,
                pricetracker_logic::devices::APP,
                folder
                    .as_ref()
                    .map(|f| f as &dyn plenty_sync::phone::folder::Folder),
            );
        }
    }
    fn app_label(&self, package: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, package)
    }
    fn joined_here(&self, then: crate::JoinedHere) {
        let p: &'static ShellPhone = self.0;
        std::thread::spawn(move || then(plenty_shell::family::joined_here(p)));
    }
    fn code_from(
        &self,
        package: &str,
        then: Box<dyn FnOnce(Result<plenty_sync::link::JoinLink, String>) + Send>,
    ) {
        let (p, package): (&'static ShellPhone, String) = (self.0, package.to_string());
        std::thread::spawn(move || {
            let answer = plenty_shell::family::ask(p, &package, "code", None, None);
            then(plenty_sync::family::code_from(answer.as_ref()));
        });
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
