//! Plenty Price Tracker in Rust: the screens (Slint on Plenty Core's plenty-ui), wired to the app logic
//! (`pricetracker-logic`) and, on Android, to the phone through Plenty Core's shell (`android`).
//!
//! - Watching and Archive, with Settings the third tab (Declan's call); a thing's own page; the add and change form;
//!   first open; Settings (with Other ways to sync), the bin and the dialogs.
//! - [`AppPhone`]: what the screens ask of the phone besides what the logic asks.

#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use plenty_ui::settings::{ids, Value};
use plenty_ui::shared::{Nav, Shared};
use pricetracker_logic::phone::{tz, Phone};
use pricetracker_logic::views::Fmt;
use pricetracker_logic::{w, ACCENT, BAR};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

plenty_ui::slint_glue!(TrackerWindow, app_icon);
plenty_ui::colour_glue!(TrackerWindow, 11);
plenty_ui::lock_glue!(TrackerWindow);
plenty_ui::join_glue!(TrackerWindow);

#[cfg(target_os = "android")]
mod android;
pub mod kept;
mod more;
mod othersync;
mod screens;

use kept::lock;

/// Price Tracker's own icons (`ui/icons`).
fn app_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "tag" => Some(include_bytes!("../ui/icons/tag.svg")),
        "eye" => Some(include_bytes!("../ui/icons/eye.svg")),
        "shop" => Some(include_bytes!("../ui/icons/shop.svg")),
        _ => None,
    }
}

/// The app's own icon, for the Settings header card.
const APP_ICON: &[u8] = include_bytes!("../ui/logo.svg");

/// What the screens need from the phone besides what the logic needs (the shell on Android).
/// Told another Plenty app here that's joined to Plenty Connect: its package and how it's joined.
pub type JoinedHere = Box<dyn FnOnce(Option<(String, plenty_sync::family::Status)>) + Send>;

pub trait AppPhone: Phone {
    /// Opens a link (the privacy policy, Help, a shop's page in the person's browser).
    fn open_link(&self, _url: &str) {}
    /// One of Android's own settings pages (`notifications`, `app`).
    fn open_system(&self, _page: &str) {}
    /// Hide from screenshots.
    fn secure_screen(&self, _on: bool) {}
    /// Asks for a permission (`notifications`, `camera`).
    fn ask(&self, _permission: &str) {}
    /// The phone's own dark mode is on.
    fn phone_dark(&self) -> bool {
        false
    }
    /// The phone's region.
    fn country(&self) -> String {
        "AU".into()
    }
    /// Plenty Connect's client, when the shell has one.
    fn client(&self) -> Option<Arc<plenty_sync::Client>> {
        None
    }
    /// This phone's name (for joining).
    fn device_name(&self) -> String {
        "Phone".into()
    }
    /// Android's share sheet with one file: (name, type, bytes).
    fn share_file(&self, _name: &str, _mime: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(w("plenty_move_failed"))
    }
    /// Android's share sheet with words.
    fn share_text(&self, _text: &str) {}
    /// Saves a file where the person chooses (Android's Create document): `then` hears whether it was saved.
    fn save_file(
        &self,
        _name: &str,
        _mime: &str,
        _bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        then(false);
    }
    /// Opens one file the person picks: its bytes.
    fn pick_file(&self, _mime: &str, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        then(None);
    }
    /// Picks a folder (kept across restarts): its address.
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// What's on the clipboard, as text.
    fn paste_text(&self) -> Option<String> {
        None
    }
    /// Android's fingerprint prompt for App lock.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(bool) + Send>) {
        then(false);
    }
    /// Asks the home screen to place the widget.
    fn add_widget(&self) -> bool {
        false
    }
    /// Runs a background job soon (`sync`).
    fn run_job(&self, _job: &str) {}
    /// Runs a background job once, in `secs` seconds.
    fn run_later(&self, _job: &str, _secs: i64) {}
    /// Reads one link's price, away from the screen; `then` hears it (on another thread).
    fn read_link(
        &self,
        _url: &str,
        then: Box<
            dyn FnOnce(Result<pricetracker::reading::Reading, pricetracker::reading::Problem>)
                + Send,
        >,
    ) {
        then(Err(pricetracker::reading::Problem::Offline));
    }
    /// Checks prices now, away from the screen: everything, or one thing. `progress` hears how far it's got;
    /// `then` whether it finished (on another thread).
    fn check_now(
        &self,
        _only: Option<String>,
        _progress: Box<dyn Fn(usize, usize) + Send>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        then(false);
    }
    /// Shows a shop's page on screen with Use the price on this page; `then` hears the page script's answer.
    fn show_page(
        &self,
        _s: plenty_shell::webpage::Screen,
        then: Box<dyn FnOnce(Option<String>) + Send>,
    ) {
        then(None);
    }
    /// A link handed in by another app (a shared page), once.
    fn shared_in(&self) -> Option<String> {
        None
    }
    /// A thing a notification or the widget opened, or a Plenty Connect join link ([`JOIN_PLACE`], then the
    /// link), once.
    fn opened_at(&self) -> Option<String> {
        None
    }
    /// The camera may be used (scanning a pairing code).
    fn camera_allowed(&self) -> bool {
        false
    }
    /// This phone on the Wi-Fi, for Send to a device nearby: its address and the app's package; None off the Wi-Fi.
    fn nearby(&self) -> Option<(String, String)> {
        None
    }
    /// Scans a QR code with the camera: its text, or None.
    fn scan_code(&self, _prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// A backup password is set (Settings › Backups, kept in the Keystore): a folder can be locked with it.
    fn has_backup_password(&self) -> bool {
        false
    }
    /// The backup password, when one is set.
    fn backup_password(&self) -> Option<String> {
        None
    }
    /// Sets the backup password, or forgets it with None (kept sealed by the Keystore, where 0.1.0 kept it).
    fn set_backup_password(&self, _password: Option<&str>) -> Result<(), String> {
        Err(w("plenty_move_failed"))
    }
    /// Other ways to sync's place on this phone (pairings, the folder, how it went), when the phone has one.
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// One sync with your other devices and the folder, away from the screen; `then` hears how it went.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairs with another device, away from the screen: showing this phone's code (`scanned` None; `show` hears the
    /// code's link) or using the other's (`scanned`). `check` asks the person whether the six digits match; `stop`
    /// ends it early; `then` hears the other device's name.
    fn pair(
        &self,
        _scanned: Option<String>,
        _show: Box<dyn Fn(String) + Send + Sync>,
        _check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        _stop: Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        then(Err(plenty_sync::phone::runner::PairProblem::NoWifi));
    }
    /// Pairings the other Plenty apps here have made that this one hasn't (`mine`: the ones it has).
    fn pair_offers(
        &self,
        _mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        then(Vec::new());
    }
    /// The other Plenty apps here that use this pairing too.
    fn pair_used_by(&self, _id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        then(Vec::new());
    }
    /// Unpairs in every Plenty app here.
    fn unpair_everywhere(&self, _id: String) {}
    /// Stops syncing through the folder (what's in it stays).
    fn stop_folder(&self) {}
    /// Another app's name, from its package.
    fn app_label(&self, _package: &str) -> Option<String> {
        None
    }
    /// Plenty Core's join flow's phone side (the shell's `ShellJoin`, with Price Tracker's own join).
    fn join_host(&self) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        None
    }
    /// Send feedback's details: (Android's version, its API level, the phone's maker and model).
    fn about_phone(&self) -> (String, i32, String) {
        ("?".into(), 0, String::new())
    }
    /// The privacy round's settings applied; a proxy's problem.
    fn privacy_apply(&self, _shared: &Shared) -> Option<String> {
        None
    }
    /// What Privacy and security and About show of the privacy round.
    fn privacy(&self, _now: i64) -> plenty_ui::privacy::Privacy {
        plenty_ui::privacy::Privacy::default()
    }
    /// What this app sent's Clear this list.
    fn clear_sent(&self) {}
    /// Another Plenty app here that's joined to Plenty Connect (its package and how it's joined), looked up away from
    /// the screen.
    fn joined_here(&self, then: JoinedHere) {
        then(None);
    }
    /// A join code from another Plenty app here (so this one joins the same household as the same person), asked
    /// away from the screen.
    fn code_from(
        &self,
        _package: &str,
        then: Box<dyn FnOnce(Result<plenty_sync::link::JoinLink, String>) + Send>,
    ) {
        then(Err(w("plenty_connect_bad_link")));
    }
}

/// Where a `plentyconnect://join` link opens the app: this, then the link.
pub const JOIN_PLACE: &str = "join_link:";

thread_local! {
    /// The window, for answers that come back later on the screen's thread.
    static WINDOW: RefCell<Option<slint::Weak<TrackerWindow>>> = const { RefCell::new(None) };
    /// The state and the phone, for answers that come back later on the screen's thread.
    static STATE: RefCell<Option<(St, Rc<dyn AppPhone>)>> = const { RefCell::new(None) };
}

/// The window, while the app is open.
pub(crate) fn window() -> Option<TrackerWindow> {
    WINDOW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade()))
}

/// Runs `f` with the window, the state and the phone (on the screen's thread), unless something else has the state.
pub(crate) fn with_state(f: impl FnOnce(&TrackerWindow, &mut Ui, &dyn AppPhone)) {
    let got = STATE.with(|s| s.borrow().as_ref().map(|(st, p)| (st.clone(), p.clone())));
    if let (Some((st, phone)), Some(win)) = (got, window()) {
        if let Ok(mut s) = st.try_borrow_mut() {
            f(&win, &mut s, phone.as_ref());
        }
    }
}

/// Hands `f` to the screen's thread, with the window and the state.
pub(crate) fn later(f: impl FnOnce(&TrackerWindow, &mut Ui, &dyn AppPhone) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_state(f));
}

/// Everything the screens keep while the app is open.
pub struct Ui {
    pub(crate) k: kept::Shared,
    pub(crate) nav: Nav,
    pub(crate) shared: Shared,
    pub(crate) s: screens::Screens,
}

impl Ui {
    /// How things are written now.
    pub(crate) fn fmt(&self, phone: &dyn AppPhone) -> Fmt {
        Fmt::new(&lock(&self.k), &phone.country(), tz(phone), phone.now())
    }

    /// App lock, kept beside the shared settings.
    pub(crate) fn lock(&self) -> plenty_ui::lock::Lock {
        plenty_ui::lock::Lock::from_prefs(&lock(&self.k).state.shared)
    }

    /// Keeps the shared settings and App lock, and sends the settings copy.
    pub(crate) fn keep_prefs(
        &mut self,
        phone: &dyn AppPhone,
        lock_now: Option<&plenty_ui::lock::Lock>,
    ) {
        let l = lock_now.cloned().unwrap_or_else(|| self.lock());
        let mut m = self.shared.to_prefs();
        m.extend(l.to_prefs());
        {
            let mut k = lock(&self.k);
            k.state.shared = m;
            let _ = k.save_state();
        }
        settings_changed(self, phone);
    }
}

/// The settings changed here: the settings copy goes to the other devices.
pub(crate) fn settings_changed(st: &Ui, phone: &dyn AppPhone) {
    {
        let mut k = lock(&st.k);
        let json = pricetracker_logic::data::settings_json(&k);
        let _ = k.settings_changed(json, phone.now());
    }
    phone.run_job("sync");
}

pub(crate) type St = Rc<RefCell<Ui>>;

pub(crate) fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

pub(crate) fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    model(v.into_iter().map(SharedString::from).collect())
}

pub(crate) fn icon(n: &str) -> slint::Image {
    app_icon(n)
        .or_else(|| plenty_ui::icons::svg(n))
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn tabs() -> ModelRc<Tab> {
    model(vec![
        Tab {
            label: w("pt_watching").into(),
            icon: icon("eye"),
            action: false,
        },
        Tab {
            label: w("pt_archive").into(),
            icon: icon("archive"),
            action: false,
        },
        Tab {
            label: w("pt_settings").into(),
            icon: icon("gear"),
            action: false,
        },
    ])
}

/// The person's look.
pub(crate) fn apply_look(win: &TrackerWindow, st: &Ui, phone: &dyn AppPhone) {
    apply_theme(win, &st.shared.choices, phone.phone_dark(), BAR, ACCENT);
}

/// A short message, with Undo when there's something to undo.
pub(crate) fn say(win: &TrackerWindow, text: &str, undo: bool) {
    win.set_message_undo(undo);
    win.set_message(text.into());
}

/// A short message from away from the screen.
#[allow(dead_code)]
pub(crate) fn say_later(text: &str) {
    let t = text.to_string();
    later(move |win, _st, _phone| say(win, &t, false));
}

/// Starts the app on `win`.
pub fn run(win: &TrackerWindow, phone: Rc<dyn AppPhone>) {
    let k = kept::kept(phone.as_ref());
    let shared = {
        let mut g = lock(&k);
        g.state.country = phone.country();
        Shared::from_prefs(&g.state.shared)
    };
    // the privacy round at the start (Plenty Core 0.33.0)
    let _ = phone.privacy_apply(&shared);
    let st: St = Rc::new(RefCell::new(Ui {
        k,
        nav: Nav::default(),
        shared,
        s: screens::Screens::default(),
    }));
    words(win);
    win.set_tabs(tabs());
    {
        let s = st.borrow();
        phone.secure_screen(s.shared.hide_screens);
        apply_look(win, &s, phone.as_ref());
        let welcomed = lock(&s.k).state.welcomed;
        win.set_screen(if welcomed { 0 } else { 2 });
    }
    STATE.with(|s| *s.borrow_mut() = Some((st.clone(), phone.clone())));
    WINDOW.with(|w| *w.borrow_mut() = Some(win.as_weak()));
    screens::wire(win, &st, &phone);
    more::wire(win, &st, &phone);
    {
        let weak = win.as_weak();
        wire_colour(win, move |key, colour| {
            let Some(_win) = weak.upgrade() else { return };
            with_state(|win, s, phone| {
                s.shared.set(key, &Value::Int(i64::from(colour)));
                s.keep_prefs(phone, None);
                apply_look(win, s, phone);
                more::show_settings(win, s, phone);
            });
        });
    }
    {
        let (st_get, st_put, w2, p2) = (st.clone(), st.clone(), win.as_weak(), phone.clone());
        wire_lock(
            win,
            move || st_get.try_borrow().map(|s| s.lock()).unwrap_or_default(),
            move |l, outcome| {
                let Ok(mut s) = st_put.try_borrow_mut() else {
                    return;
                };
                s.keep_prefs(p2.as_ref(), Some(&l));
                if let Some(win) = w2.upgrade() {
                    if let Some(plenty_ui::lock::Outcome::On(said)) = outcome {
                        win.set_message(said.as_str().into());
                    }
                    if win.get_screen() == 1 {
                        more::show_settings(&win, &s, p2.as_ref());
                    }
                }
            },
            {
                let p3 = phone.clone();
                move |then| p3.ask_fingerprint(then)
            },
        );
    }
    {
        let s = st.borrow();
        let l = s.lock();
        if l.locks(phone.now()) {
            open_lock(win, plenty_ui::lock::Purpose::Open, &l);
        }
    }
    kept::on_hooked(Box::new(|| {
        with_state(|win, s, phone| screens::refresh(win, s, phone));
    }));
    if phone.client().is_some_and(|c| c.is_joined()) {
        phone.run_job("sync");
    }
    // your other devices and the folder: the next round at the next whole interval
    othersync::schedule(phone.as_ref());
    // another Plenty app here already joined: Plenty Core's Join Plenty Connect asks "Use Plenty Connect?" itself
    if let Ok(mut s) = st.try_borrow_mut() {
        screens::refresh(win, &mut s, phone.as_ref());
        screens::arrived(win, &mut s, phone.as_ref());
    }
    // a link shared while the app was open, a notification tapped, and the check's line, each second
    let timer = slint::Timer::default();
    {
        let (weak, st, phone) = (win.as_weak(), st.clone(), phone.clone());
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(1),
            move || {
                let (Some(win), Ok(mut s)) = (weak.upgrade(), st.try_borrow_mut()) else {
                    return;
                };
                screens::arrived(&win, &mut s, phone.as_ref());
            },
        );
    }
    std::mem::forget(timer);
}

/// First open's one screen (with Join Plenty Connect).
pub(crate) fn first_open_words(win: &TrackerWindow) {
    let fo = plenty_ui::first_open::one_screen_join(&w("app_launcher_name"), &w("pt_promise"));
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_tagline(fo.tagline.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
}

fn words(win: &TrackerWindow) {
    first_open_words(win);
    win.set_w_use(w("pt_use").into());
    win.set_w_cancel(w("cancel").into());
    win.set_w_close(w("pt_close").into());
    win.set_w_save(w("save").into());
    win.set_w_down(w("pt_down_label").into());
    win.set_w_up(w("pt_up_label").into());
    win.set_search_hint(w("pt_search").into());
    win.set_w_add(w("pt_add").into());
    win.set_w_check_now(w("pt_check_now").into());
    win.set_w_sort(w("pt_sort").into());
    win.set_w_history(w("pt_history").into());
    win.set_th_ranges(strings(vec![
        w("pt_30_days"),
        w("pt_3_months"),
        w("pt_all_time"),
    ]));
    win.set_w_shops(w("pt_shops_title").into());
    win.set_th_no_shops(w("pt_no_shops_text").into());
    win.set_w_add_shop(w("pt_add_shop").into());
    win.set_w_alerts(w("pt_alerts").into());
    win.set_w_bought(w("pt_bought_it").into());
    win.set_w_stop(w("pt_stop").into());
    win.set_w_watch_again(w("pt_watch_again").into());
    win.set_w_edit(w("pt_edit").into());
    win.set_w_more(w("pt_more").into());
    win.set_fm_name_label(w("pt_name").into());
    win.set_fm_name_hint(w("pt_name_hint").into());
    win.set_fm_where(w("pt_where").into());
    win.set_fm_no_links(w("pt_no_links").into());
    win.set_fm_link_label(w("pt_link").into());
    win.set_w_paste(w("pt_paste").into());
    win.set_w_add_link(w("pt_add_link").into());
    win.set_fm_tip(w("pt_link_tip").into());
    win.set_w_remove(w("pt_remove").into());
    win.set_bin_title(w("plenty_bin").into());
    win.set_bin_explain(pricetracker_logic::fill("plenty_bin_explain", &["30"]).into());
    win.set_bin_nothing(w("plenty_bin_nothing").into());
    win.set_bin_empty_label(w("plenty_bin_empty").into());
    win.set_bin_restore(w("plenty_bin_restore").into());
    win.set_settings_title(w("pt_settings").into());
    let _ = ids::MAIN;
}

/// Now, in ms since 1970.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
