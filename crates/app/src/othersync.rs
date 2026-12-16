//! Settings › Other ways to sync (0.1.0's): Sync with another device (pairing by QR code, the paired devices,
//! pairings from Price Tracker's sister apps, Sync now, Unpair) and Sync through a folder (choose it, how its files
//! are locked, Sync now, Stop), on Plenty Core's runner (`plenty_sync::phone::runner`), wired as Plenty Recipes and
//! Little Joey do. The records are `pricetracker_logic::devices`'s (0.1.0's `TrackerPhoneSync`: the same ids, so a
//! phone still on 0.1.0 keeps syncing); the phone's side (the Keystore, the Wi-Fi, the folder) is the shell's,
//! through [`AppPhone`].

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use plenty_sync::family::PairOffer;
use plenty_sync::phone::keep::Lock;
use plenty_sync::phone::runner::{self, PairProblem, Ran};
use plenty_ui::settings::{self, ids, Page, Row, Section};
use pricetracker_logic::devices::EVERY;
use pricetracker_logic::{fill, w};

use crate::more::show_settings;
use crate::screens::{ask, choose, Asking, Choosing};
use crate::{later, say, AppPhone, TrackerWindow, Ui};

/// What the pages remember while they're open (the screen's thread only).
#[derive(Default)]
struct Here {
    /// Stops the code being shown.
    pair_stop: Option<Arc<AtomicBool>>,
    /// The person's answer to "Check the code".
    pair_answer: Option<std::sync::mpsc::Sender<bool>>,
    /// Pairings in Price Tracker's sister apps, and when they were looked up.
    offers: Vec<(PairOffer, String)>,
    offers_at: i64,
    looking: bool,
    /// The pair being unpaired, or the offer being used.
    unpairing: Option<String>,
    /// A sync started from a page is running.
    running: bool,
    /// Scan a code once the camera is allowed: when it was asked (ms), and what the code is for.
    scan_after_camera: Option<(i64, Scan)>,
}

/// What a scanned code is for.
#[derive(Clone, Copy)]
enum Scan {
    /// A Plenty Connect join code.
    Join,
    /// Another device's pairing code.
    Pair,
    /// Another device's Transfer between devices code (Send to a device nearby).
    Move,
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::new(Here::default());
}

fn here<R>(f: impl FnOnce(&mut Here) -> R) -> R {
    HERE.with(|h| f(&mut h.borrow_mut()))
}

fn now_ms() -> i64 {
    crate::now_ms()
}

/// Problems pairing, in words.
fn problem_words(p: &PairProblem) -> String {
    match p {
        PairProblem::NoWifi => w("plenty_sync_no_wifi"),
        PairProblem::NotACode => w("plenty_sync_not_a_code"),
        PairProblem::OtherApp(a) => fill("plenty_sync_other_app", &[a]),
        PairProblem::CantConnect => w("plenty_sync_cant_connect"),
        PairProblem::Itself => w("plenty_sync_itself"),
        PairProblem::NotPaired | PairProblem::Stopped => w("plenty_sync_not_paired"),
    }
}

/// A picked folder's name from Android's address for it (the last part).
pub(crate) fn folder_name(tree: &str) -> String {
    let id = tree
        .rsplit('/')
        .next()
        .unwrap_or(tree)
        .replace("%3A", ":")
        .replace("%2F", "/")
        .replace("%20", " ");
    id.rsplit(['/', ':'])
        .find(|s| !s.is_empty() && *s != "primary")
        .unwrap_or("")
        .to_string()
}

/// A question for these pages (the answer comes back to [`confirmed`] or [`cancelled`]).
fn confirm(
    win: &TrackerWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    body: &str,
    yes: &str,
    no: &str,
    danger: bool,
) {
    ask(
        win,
        st,
        Asking::Sync(what.to_string()),
        title,
        body,
        yes,
        "",
        no,
        danger,
    );
}

/// A choice for these pages: (value, words) each (the answer comes back to [`chose`]).
fn pick(
    win: &TrackerWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    options: Vec<(String, String)>,
    chosen: &str,
) {
    let at = options.iter().position(|(v, _)| v == chosen).unwrap_or(0);
    let (values, words): (Vec<String>, Vec<String>) = options.into_iter().unzip();
    choose(
        win,
        st,
        Choosing::Sync(what.to_string(), values),
        title,
        words,
        at,
        &w("pt_use"),
    );
}

// ---------------------------------------------------------------- when it runs

/// The next background sync with your other devices and the folder, at the next whole interval on the clock (so
/// paired devices meet), if anything is set up.
pub(crate) fn schedule(phone: &dyn AppPhone) {
    if phone.sync_keep().is_some_and(|k| k.is_set_up(now_ms())) {
        phone.run_later(
            pricetracker_logic::devices::JOB,
            pricetracker_logic::devices::next_in(now_ms()),
        );
    }
}

// ---------------------------------------------------------------- pages

fn status_of(phone: &dyn AppPhone) -> Option<settings::OtherSync> {
    let keep = phone.sync_keep()?;
    let now = now_ms();
    let s = keep.status();
    let paired = keep
        .pairs(now)
        .into_iter()
        .map(|p| settings::Paired {
            last: s.pair_sync.get(&p.id).copied().unwrap_or(0),
            problem: s.pair_problem.get(&p.id).cloned(),
            name: p.name,
        })
        .collect();
    let folder_problem = s.folder_problem.clone().or_else(|| {
        (!runner::has_password(&keep, phone.has_backup_password()))
            .then(|| w("plenty_sync_no_backup_password"))
    });
    Some(settings::OtherSync {
        app: w("app_home_name"),
        phone: true,
        folder: true,
        paired,
        running: here(|h| h.running) || runner::running(&keep),
        folder_name: s
            .folder
            .as_deref()
            .map(|t| s.folder_name.clone().unwrap_or_else(|| folder_name(t))),
        lock: keep.lock().name().into(),
        folder_last: s.folder_sync,
        folder_problem,
        every: EVERY,
        now,
    })
}

/// Other ways to sync's pages, or None.
pub(crate) fn page(phone: &dyn AppPhone, id: &str) -> Option<Page> {
    if ![ids::OTHER_SYNC, settings::PHONE, settings::FOLDER, "pair"].contains(&id) {
        return None;
    }
    let o = status_of(phone)?;
    match id {
        ids::OTHER_SYNC => Some(settings::other_sync(&o)),
        settings::PHONE => {
            let mut p = settings::phone_sync(&o);
            let offers = here(|h| h.offers.clone());
            if !offers.is_empty() {
                let rows = offers
                    .iter()
                    .map(|(o, app)| Row::Action {
                        title: if o.pairing.name.is_empty() {
                            "?".into()
                        } else {
                            o.pairing.name.clone()
                        },
                        info: Some(fill("plenty_sync_offer_info", &[app])),
                        id: "use_offer",
                        value: Some(w("plenty_sync_offer_use")),
                        danger: false,
                        icon: None,
                    })
                    .collect();
                // after the paired devices
                let at = p.sections.len().min(2);
                p.sections.insert(
                    at,
                    Section {
                        label: Some(w("plenty_sync_offers")),
                        rows,
                    },
                );
            }
            Some(p)
        }
        settings::FOLDER => Some(settings::folder_sync(&o)),
        _ => Some(settings::pair_page(&w("app_home_name"))),
    }
}

/// Opening the device page: looks up the sister apps' pairings (away from the screen) when older than a few seconds.
fn look_for_offers(phone: &dyn AppPhone) {
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    if here(|h| h.looking || now_ms() - h.offers_at < 5_000) {
        return;
    }
    here(|h| h.looking = true);
    let mine: Vec<String> = keep
        .pairs(now_ms())
        .into_iter()
        .chain(keep.unpaired(now_ms()))
        .map(|p| p.id)
        .collect();
    phone.pair_offers(
        mine,
        Box::new(move |found| {
            later(move |win, st, phone| {
                let named: Vec<(PairOffer, String)> = found
                    .into_iter()
                    .map(|o| {
                        let app = phone.app_label(&o.from).unwrap_or_else(|| o.from.clone());
                        (o, app)
                    })
                    .collect();
                let changed = here(|h| {
                    let before: Vec<String> =
                        h.offers.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    let after: Vec<String> =
                        named.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    h.offers = named;
                    h.offers_at = now_ms();
                    h.looking = false;
                    before != after
                });
                if changed && win.get_screen() == 1 {
                    show_settings(win, st, phone);
                }
            });
        }),
    );
}

fn open(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, page: &str) {
    st.nav.open(page);
    if page == settings::PHONE {
        look_for_offers(phone);
    }
    show_settings(win, st, phone);
}

fn on_folder_page(st: &Ui) -> bool {
    st.nav.stack.last().map(String::as_str) == Some(settings::FOLDER)
}

// ---------------------------------------------------------------- actions

/// An action on Other ways to sync's pages. True when it was one of these.
pub(crate) fn action(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) -> bool {
    match id {
        "open_phone" => open(win, st, phone, settings::PHONE),
        "open_folder" => open(win, st, phone, settings::FOLDER),
        "pair" => open(win, st, phone, "pair"),
        "phone_sync_now" | "folder_sync_now" => sync_now(win, st, phone),
        "pair_show" => pair_show(phone),
        "pair_scan" => with_camera(phone, Scan::Pair),
        // Backups has a Choose folder too: this one is the folder page's
        "choose_folder" if on_folder_page(st) => {
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                later(move |win, st, phone| {
                    if let Some(keep) = phone.sync_keep() {
                        keep.set_folder(Some(&tree), Some(&folder_name(&tree)));
                        show_settings(win, st, phone);
                        sync_now(win, st, phone);
                    }
                });
            }));
        }
        "folder_lock" => {
            let Some(keep) = phone.sync_keep() else {
                return true;
            };
            pick(
                win,
                st,
                "folder_lock",
                &w("plenty_sync_lock"),
                vec![
                    ("backup".into(), w("plenty_sync_lock_backup")),
                    ("own".into(), w("plenty_sync_lock_own")),
                    ("none".into(), w("plenty_sync_lock_none")),
                ],
                keep.lock().name(),
            );
        }
        "folder_stop" => confirm(
            win,
            st,
            "folder_stop",
            &w("plenty_sync_folder_stop"),
            &w("plenty_sync_folder_stop_body"),
            &w("plenty_sync_stop"),
            &w("cancel"),
            true,
        ),
        _ => return false,
    }
    true
}

/// Plenty Connect's Scan a code: the camera (asked for first, if need be), then the join dialog with the code in it.
pub(crate) fn scan_to_join(phone: &dyn AppPhone) {
    with_camera(phone, Scan::Join);
}

/// Transfer between devices › Scan another device's code.
pub(crate) fn scan_to_move(phone: &dyn AppPhone) {
    with_camera(phone, Scan::Move);
}

fn with_camera(phone: &dyn AppPhone, what: Scan) {
    if phone.camera_allowed() {
        scan(phone, what);
    } else {
        here(|h| h.scan_after_camera = Some((now_ms(), what)));
        phone.ask("camera");
    }
}

/// The camera was allowed after a scan asked for it (checked each second): the scan opens.
pub(crate) fn camera_check(phone: &dyn AppPhone) {
    let Some((at, what)) = here(|h| h.scan_after_camera) else {
        return;
    };
    if phone.camera_allowed() {
        here(|h| h.scan_after_camera = None);
        scan(phone, what);
    } else if now_ms() - at > 60_000 {
        // not allowed: nothing opens later by surprise
        here(|h| h.scan_after_camera = None);
    }
}

fn scan(phone: &dyn AppPhone, what: Scan) {
    let prompt = w(match what {
        Scan::Join => "plenty_connect_scan",
        Scan::Pair => "plenty_sync_scan_prompt",
        Scan::Move => "plenty_move_scan",
    });
    phone.scan_code(
        &prompt,
        Box::new(move |code| {
            let Some(code) = code else { return };
            later(move |win, _st, phone| match what {
                Scan::Join => crate::more::open_join_with(win, code.trim()),
                Scan::Pair => pair_scan(win, phone, code),
                Scan::Move => crate::more::move_code(win, &code),
            });
        }),
    );
}

/// A tapped row on the device page that's one of several of a kind (a paired device, an offer): its row in its
/// section. True when it was one of these.
pub(crate) fn row_action(
    win: &TrackerWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    row: usize,
) -> bool {
    if id != "unpair" && id != "use_offer" {
        return false;
    }
    let Some(keep) = phone.sync_keep() else {
        return true;
    };
    if id == "unpair" {
        let Some(p) = keep.pairs(now_ms()).into_iter().nth(row) else {
            return true;
        };
        here(|h| h.unpairing = Some(p.id.clone()));
        let name = p.name.clone();
        phone.pair_used_by(
            p.id.clone(),
            Box::new(move |others| {
                later(move |win, st, _phone| {
                    let title = fill("plenty_sync_unpair_title", &[&name]);
                    let body = fill("plenty_sync_unpair_body", &[&name]);
                    if others.is_empty() {
                        confirm(
                            win,
                            st,
                            "unpair_here",
                            &title,
                            &body,
                            &w("plenty_sync_unpair"),
                            &w("cancel"),
                            true,
                        );
                    } else {
                        pick(
                            win,
                            st,
                            "unpair_how",
                            &title,
                            vec![
                                (
                                    "everywhere".into(),
                                    format!(
                                        "{} ({})",
                                        w("plenty_sync_unpair_everywhere"),
                                        fill(
                                            "plenty_sync_unpair_everywhere_info",
                                            &[&others.len().to_string()]
                                        )
                                    ),
                                ),
                                (
                                    "here".into(),
                                    fill("plenty_sync_unpair_here", &[&w("app_home_name")]),
                                ),
                            ],
                            "here",
                        );
                    }
                });
            }),
        );
        return true;
    }
    let Some((o, app)) = here(|h| h.offers.get(row).cloned()) else {
        return true;
    };
    here(|h| h.unpairing = Some(o.pairing.id.clone()));
    confirm(
        win,
        st,
        "use_offer",
        &fill("plenty_sync_offer_title", &[&o.pairing.name]),
        &fill(
            "plenty_sync_offer_body",
            &[&app, &w("app_home_name"), &o.pairing.name],
        ),
        &w("plenty_sync_offer_use"),
        &w("cancel"),
        false,
    );
    true
}

/// A question's main button.
pub(crate) fn confirmed(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) {
    if what == "pair_yes" {
        if let Some(tx) = here(|h| h.pair_answer.take()) {
            let _ = tx.send(true);
        }
        say(win, &w("plenty_sync_waiting"), false);
        return;
    }
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    match what {
        "unpair_here" => {
            if let Some(id) = here(|h| h.unpairing.take()) {
                keep.remove_pair(&id, true, now_ms());
                // the other device is told at the next contact
                phone.run_job(pricetracker_logic::devices::JOB);
            }
        }
        "use_offer" => {
            let id = here(|h| h.unpairing.take());
            let offer = here(|h| {
                let o = h
                    .offers
                    .iter()
                    .find(|(o, _)| Some(&o.pairing.id) == id.as_ref())
                    .cloned();
                h.offers.retain(|(o, _)| Some(&o.pairing.id) != id.as_ref());
                o
            });
            if let Some((o, _)) = offer {
                match runner::use_pairing(&keep, &o.pairing, now_ms()) {
                    Err(e) => say(win, &e, false),
                    Ok(()) => sync_now(win, st, phone),
                }
            }
        }
        "folder_stop" => phone.stop_folder(),
        "lock_none" => keep.set_lock(Lock::None),
        _ => {}
    }
    show_settings(win, st, phone);
}

/// A question's other button (or Back).
pub(crate) fn cancelled(what: &str) {
    match what {
        "pair_yes" => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(false);
            }
        }
        "unpair_here" | "use_offer" => here(|h| h.unpairing = None),
        _ => {}
    }
}

/// A choice made for these pages (None: cancelled).
pub(crate) fn chose(
    win: &TrackerWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: Option<&str>,
) {
    let Some(v) = v else {
        here(|h| h.unpairing = None);
        return;
    };
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    if what == "folder_lock" {
        match v {
            "backup" => {
                if phone.has_backup_password() {
                    keep.set_lock(Lock::Backup);
                    show_settings(win, st, phone);
                } else {
                    confirm(
                        win,
                        st,
                        "nothing",
                        &w("plenty_sync_lock"),
                        &w("plenty_sync_no_backup_password"),
                        &w("ok"),
                        &w("cancel"),
                        false,
                    );
                }
            }
            "own" => {
                st.s.pw_for = "folder".into();
                win.set_pw_title(w("plenty_sync_password_title").into());
                win.set_pw_text(w("plenty_sync_password_body").into());
                win.set_pw_label(w("plenty_sync_lock_own").into());
                win.set_pw_value("".into());
                win.set_dialog(6);
            }
            "none" => confirm(
                win,
                st,
                "lock_none",
                &w("plenty_sync_lock_none_title"),
                &w("plenty_sync_lock_none_body"),
                &w("plenty_sync_lock_none_yes"),
                &w("cancel"),
                true,
            ),
            _ => {}
        }
        return;
    }
    if let Some(id) = here(|h| h.unpairing.take()) {
        keep.remove_pair(&id, true, now_ms());
        if v == "everywhere" {
            phone.unpair_everywhere(id);
        }
        phone.run_job(pricetracker_logic::devices::JOB);
    }
    show_settings(win, st, phone);
}

/// The folder's own password, as typed.
pub(crate) fn folder_password(win: &TrackerWindow, st: &Ui, phone: &dyn AppPhone, pass: &str) {
    if pass.is_empty() {
        return;
    }
    if let Some(keep) = phone.sync_keep() {
        keep.set_lock(Lock::Own);
        if let Err(e) = keep.set_folder_password(Some(pass)) {
            say(win, &e, false);
        }
    }
    show_settings(win, st, phone);
}

fn sync_now(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if here(|h| h.running) {
        return;
    }
    here(|h| h.running = true);
    say(win, &w("plenty_sync_syncing"), false);
    show_settings(win, st, phone);
    phone.other_sync(
        runner::NOW_MS,
        true,
        Box::new(move |ran: Ran| {
            later(move |win, st, phone| {
                here(|h| h.running = false);
                say(
                    win,
                    &ran.problem.unwrap_or_else(|| w("plenty_sync_done")),
                    false,
                );
                schedule(phone);
                crate::screens::refresh(win, st, phone);
                if win.get_screen() == 1 {
                    show_settings(win, st, phone);
                }
            });
        }),
    );
}

// ---------------------------------------------------------------- pairing

fn checker() -> Box<dyn Fn(String, String) -> bool + Send + Sync> {
    Box::new(move |name, code| {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        later(move |win, st, _phone| {
            here(|h| h.pair_answer = Some(tx));
            // the code has been used: it goes, and both people check the six digits
            win.set_dialog(0);
            let (title, body, yes, no) = settings::pair_check(&name, &code);
            confirm(win, st, "pair_yes", &title, &body, &yes, &no, false);
        });
        rx.recv_timeout(std::time::Duration::from_secs(180))
            .unwrap_or(false)
    })
}

fn paired(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, r: Result<String, PairProblem>) {
    here(|h| {
        h.pair_stop = None;
        h.pair_answer = None;
    });
    match r {
        Ok(name) => {
            let name = if name.is_empty() {
                w("plenty_sync_phone")
            } else {
                name
            };
            // back to the device page
            if st.nav.stack.last().map(String::as_str) == Some("pair") {
                st.nav.stack.pop();
            }
            if win.get_dialog() == 12 {
                win.set_dialog(0);
            }
            show_settings(win, st, phone);
            // both devices are here and on the same Wi-Fi now: the first sync straight away
            sync_now(win, st, phone);
            say(win, &fill("plenty_sync_paired_with", &[&name]), false);
        }
        Err(PairProblem::Stopped) => {}
        Err(p) => {
            if win.get_dialog() == 12 {
                win.set_dialog(0);
            }
            say(win, &problem_words(&p), false);
        }
    }
}

fn pair_show(phone: &dyn AppPhone) {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = here(|h| h.pair_stop.replace(stop.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    phone.pair(
        None,
        Box::new(move |link| {
            later(move |win, _st, _phone| {
                win.set_qr_title(w("plenty_sync_pair_title").into());
                if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&link, 6) {
                    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                        &px, wd, ht,
                    );
                    win.set_qr_code(slint::Image::from_rgba8(buf));
                }
                win.set_qr_hint(fill("plenty_sync_qr_hint", &[&w("app_home_name")]).into());
                // only Close: nothing to share
                win.set_qr_share("".into());
                win.set_dialog(12);
            });
        }),
        checker(),
        stop,
        Box::new(move |r| later(move |win, st, phone| paired(win, st, phone, r))),
    );
}

fn pair_scan(win: &TrackerWindow, phone: &dyn AppPhone, code: String) {
    say(win, &w("plenty_sync_connecting"), false);
    phone.pair(
        Some(code),
        Box::new(|_| {}),
        checker(),
        Arc::new(AtomicBool::new(false)),
        Box::new(move |r| later(move |win, st, phone| paired(win, st, phone, r))),
    );
}

/// The QR code was closed: a pairing code nobody used can't be used any more.
pub(crate) fn code_closed() {
    if let Some(stop) = here(|h| h.pair_stop.take()) {
        stop.store(true, Ordering::Relaxed);
    }
}
