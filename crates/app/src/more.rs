//! Settings (the third tab): Plenty Core's pages in the family order with Price Tracker's own (Price checks, Shops,
//! Notifications' rows, Your data's spreadsheet, Product pictures), Plenty Connect (join, Sync now, leave), Other ways
//! to sync (`othersync`), Backups,
//! Permissions, the recycle bin, and Your data's export and import.

use std::rc::Rc;

use plenty_ui::settings::{ids, Page, Row, Value};
use plenty_ui::shared::{Ctx, Nav, Tapped};
use pricetracker_logic::{data, fill, pages, w, ACCENT, BAR};
use slint::{ComponentHandle, Model, SharedString};

use crate::kept::lock;
use crate::screens::{ask, Asking};
use crate::{later, model, say, strings, AppPhone, BinItem, St, TrackerWindow, Ui, APP_ICON};

fn ctx(st: &Ui, phone: &dyn AppPhone) -> Ctx {
    let now = phone.now();
    let today = jiff::Timestamp::from_millisecond(now)
        .map(|t| {
            let d = t.to_zoned(pricetracker_logic::phone::tz(phone)).date();
            (i32::from(d.year()), d.month() as u32, d.day() as u32)
        })
        .unwrap_or((2026, 12, 17));
    let l = st.lock();
    let online = pages::online(&lock(&st.k));
    Ctx {
        app: pages::app(),
        bar: BAR,
        accent: ACCENT,
        phone_country: phone.country(),
        phone_first_day: None,
        today,
        licence: "GPL-3.0".into(),
        credits: pages::credits(),
        internet: true,
        your_data: pages::your_data(),
        lock: (l.on, l.after_ms),
        online,
        privacy: phone.privacy(phone.now()),
    }
}

fn page(st: &Ui, phone: &dyn AppPhone) -> Page {
    let f = st.fmt(phone);
    let k = lock(&st.k);
    let connect = connect_page(&k, phone);
    let backups = backups_page(&k, phone);
    let perms = permissions_page(phone);
    let cx = ctx_with(st, phone, &k);
    st.nav.page(&st.shared, &cx, &|id| match id {
        ids::CONNECT => Some(connect.clone()),
        ids::BACKUPS => Some(backups.clone()),
        ids::PERMISSIONS => Some(perms.clone()),
        _ => crate::othersync::page(phone, id).or_else(|| pages::own_page(id, &k, &f, true)),
    })
}

/// [`ctx`] while what's kept is already locked.
fn ctx_with(_st: &Ui, phone: &dyn AppPhone, k: &pricetracker_logic::keep::Kept) -> Ctx {
    let now = phone.now();
    let today = jiff::Timestamp::from_millisecond(now)
        .map(|t| {
            let d = t.to_zoned(pricetracker_logic::phone::tz(phone)).date();
            (i32::from(d.year()), d.month() as u32, d.day() as u32)
        })
        .unwrap_or((2026, 12, 17));
    let l = plenty_ui::lock::Lock::from_prefs(&k.state.shared);
    Ctx {
        app: pages::app(),
        bar: BAR,
        accent: ACCENT,
        phone_country: phone.country(),
        phone_first_day: None,
        today,
        licence: "GPL-3.0".into(),
        credits: pages::credits(),
        internet: true,
        your_data: pages::your_data(),
        lock: (l.on, l.after_ms),
        online: pages::online(k),
        privacy: phone.privacy(phone.now()),
    }
}

/// Opens Settings at its main page (the third tab).
pub fn open_settings(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    st.nav = Nav::default();
    if win.get_screen() == 1 {
        // the Settings tab tapped while on it: Settings starts again at its top, as a tab tapped twice does (it
        // stayed where it was scrolled to, so its first rows, Plenty Connect among them, were out of sight; the
        // screens check's sideways walk)
        win.set_screen(0);
        let weak = win.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
            if let Some(win) = weak.upgrade() {
                win.set_screen(1);
            }
        });
    } else {
        win.set_screen(1);
    }
    show_settings(win, st, phone);
}

/// Opens one Settings page straight away (first open's Bring in a backup).
pub fn open_page(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    st.nav = Nav::default();
    st.nav.open(id);
    win.set_screen(1);
    show_settings(win, st, phone);
}

/// Shows the Settings page on top.
pub fn show_settings(win: &TrackerWindow, st: &Ui, phone: &dyn AppPhone) {
    let p = page(st, phone);
    let main = st.nav.depth() == 0;
    win.set_settings_main(main && st.nav.query.trim().is_empty());
    win.set_settings_title(p.title.clone().into());
    win.set_settings_header(if main {
        w("app_home_name").into()
    } else {
        p.title.clone().into()
    });
    win.set_settings_line(p.description.clone().into());
    let f = st.fmt(phone);
    let icon = {
        let k = lock(&st.k);
        let cx = ctx_with(st, phone, &k);
        st.nav.header_icon(&st.shared, &cx, &|id| {
            crate::othersync::page(phone, id).or_else(|| pages::own_page(id, &k, &f, true))
        })
    };
    let (img, has, is_app) = crate::settings_header_icon(&icon, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    let sections = crate::settings_sections(&p);
    // a shop's Check this shop switch shows only the shop's name: TalkBack hears what it's for
    for (si, sec) in p.sections.iter().enumerate() {
        for (ri, row) in sec.rows.iter().enumerate() {
            let Some(spoken) = pages::shop_spoken(row) else {
                continue;
            };
            if let Some(rows) = sections.row_data(si).map(|d| d.rows) {
                if let Some(mut d) = rows.row_data(ri) {
                    d.value = spoken.into();
                    rows.set_row_data(ri, d);
                }
            }
        }
    }
    win.set_settings_sections(sections);
}

fn tapped(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, s: usize, r: usize) {
    let p = page(st, phone);
    let Some(row) = p.sections.get(s).and_then(|x| x.rows.get(r)).cloned() else {
        return;
    };
    // Backups' Password for backups: set one (typed), or forget it
    if let Row::Toggle {
        key: "plenty_backup_password",
        on,
        ..
    } = row.base()
    {
        if *on {
            if let Err(e) = phone.set_backup_password(None) {
                say(win, &e, false);
            }
            show_settings(win, st, phone);
        } else {
            st.s.pw_for = "backup".into();
            win.set_pw_title(w("plenty_backup_password").into());
            win.set_pw_text(w("plenty_backup_password_info").into());
            win.set_pw_label(w("plenty_protect_password").into());
            win.set_pw_value(SharedString::new());
            win.set_dialog(6);
        }
        return;
    }
    // What this app sends to Plenty Connect (things, settings)
    if let Some(kind) = row.sends_kind() {
        let on = matches!(row.base(), Row::Toggle { on: true, .. });
        {
            let mut k = lock(&st.k);
            k.state.set_sends(kind, !on);
            let _ = k.save_state();
        }
        if !on {
            // turned back on: what's here goes up again at the next sync
            phone.run_job("sync");
        }
        show_settings(win, st, phone);
        return;
    }
    // a shop's Check this shop switch: which shop is its place in the list
    if let Row::Toggle {
        key: pages::SHOP_KEY,
        on,
        ..
    } = row.base()
    {
        let sites = pages::shops(&lock(&st.k).things(phone.now()));
        if let Some((_, site, _)) = sites.get(r) {
            let mut k = lock(&st.k);
            pages::set(&mut k, pages::SHOP_KEY, &Value::Bool(!on), Some(site));
            let _ = k.save_state();
        }
        show_settings(win, st, phone);
        return;
    }
    match st.nav.tap(&row) {
        Tapped::Opened => show_settings(win, st, phone),
        Tapped::Choose {
            title,
            options,
            chosen,
        } => {
            st.s.choosing = crate::screens::Choosing::Settings;
            win.set_choice_title(title.into());
            win.set_choice_options(strings(options));
            win.set_choice_index(chosen as i32);
            win.set_choice_main(w("pt_use").into());
            win.set_dialog(1);
        }
        Tapped::Set(key, v) => set_value(win, st, phone, &key, &v),
        Tapped::Action(id) => {
            if !crate::othersync::row_action(win, st, phone, &id, r)
                && !crate::othersync::action(win, st, phone, &id)
            {
                action(win, st, phone, &id);
            }
        }
        Tapped::Colour => {
            if let Row::Colour {
                title,
                key,
                palette,
                chosen,
                ..
            } = row.base().clone()
            {
                crate::open_colour(win, &title, key, &palette, chosen);
            }
        }
        Tapped::Open(url) => phone.open_link(&url),
        Tapped::Join => open_join(win, phone),
        // Transfer between devices' buttons and What's stored (Plenty Core 0.32.0): answered by their words, as before
        Tapped::Move(m) => action(win, st, phone, m.id()),
        Tapped::Nothing => {}
    }
}

/// A Settings choice was made (or cancelled).
pub fn chose(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, pick: Option<usize>) {
    if let Some((key, v)) = st.nav.chose(pick) {
        set_value(win, st, phone, &key, &v);
    }
}

fn set_value(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, key: &str, v: &Value) {
    if st.shared.set(key, v) {
        st.keep_prefs(phone, None);
        if key == "plenty_offline" || key == "plenty_proxy" {
            if let Some(problem) = phone.privacy_apply(&st.shared) {
                say(win, &problem, false);
            }
        }
        if key == "plenty_secure_screen" {
            phone.secure_screen(matches!(v, Value::Bool(true)));
        }
    } else {
        let ours = {
            let mut k = lock(&st.k);
            let ours = pages::set(&mut k, key, v, None);
            let _ = k.save_state();
            ours
        };
        if ours && key != pages::PICTURES_KEY {
            crate::settings_changed(st, phone);
        }
    }
    crate::apply_look(win, st, phone);
    show_settings(win, st, phone);
}

fn action(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    match id {
        // Plenty Core 0.33.0's own Help and Send feedback pages (Help opened the GitHub README, Send feedback the mail
        // chooser straight away)
        "help" => open_help(win),
        x if x == plenty_ui::privacy::CLEAR_SENT => {
            phone.clear_sent();
            show_settings(win, st, phone);
        }
        "plenty_software" => phone.open_link(plenty_ui::actions::WEBSITE),
        "android_notifications" => phone.open_system("notifications"),
        "plenty_bin" | "bin" | "recycle_bin" => show_bin(win, st, phone),
        "add_widget" | pages::ADD_WIDGET => {
            if !phone.add_widget() {
                say(win, &w("pt_widget_add_info"), false);
            }
        }
        "app_lock" => {
            let l = st.lock();
            let purpose = if l.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            crate::open_lock(win, purpose, &l);
        }
        // every way in to joining opens Plenty Core's one flow (Use Plenty Connect, or Scan and Paste)
        "join" | "paste" | "join_link" | "scan" | "connect_this" => open_join(win, phone),
        "sync_now" => {
            say(win, &w("plenty_connect_syncing"), false);
            phone.run_job("sync");
        }
        "leave" | "leave_all" => {
            let all = id == "leave_all";
            let (title, text) = if all {
                (
                    w("plenty_connect_leave_all"),
                    w("plenty_connect_leave_all_info"),
                )
            } else {
                (
                    w("plenty_connect_leave"),
                    fill("plenty_connect_leave_one_confirm", &[&w("plenty_connect")]),
                )
            };
            ask(
                win,
                st,
                Asking::Settings(id.to_string()),
                &title,
                &text,
                &title,
                "",
                &w("cancel"),
                true,
            );
        }
        "notifications" => phone.ask("notifications"),
        "camera" => phone.ask("camera"),
        "android_permissions" => phone.open_system("app"),
        "feedback" => {
            win.set_fb_details(feedback_details(phone).into());
            win.set_screen(7);
        }
        "privacy_link" => phone.open_link("https://apps.plentysoftware.org/privacy/"),
        "made_by" | "source" => phone.open_link(pricetracker_logic::REPO),
        "reset_settings" => {
            {
                let mut k = lock(&st.k);
                k.state.prefs = pricetracker::settings::Prefs::default();
                let _ = k.save_state();
            }
            crate::settings_changed(st, phone);
            show_settings(win, st, phone);
        }
        "backup_folder" | "choose_folder" => pick_backup_folder(win, phone),
        pages::SPREADSHEET => {
            let (name, bytes) = data::spreadsheet(&lock(&st.k), phone);
            phone.save_file(
                &name,
                "text/csv",
                bytes,
                Box::new(|ok| {
                    later(move |win, _st, _phone| {
                        if ok {
                            say(win, &w("pt_saved_file"), false);
                        }
                    })
                }),
            );
        }
        "backup_now" | "choose_export" | "move_share" => {
            let (name, bytes) = data::export(&lock(&st.k), phone);
            // a backup is locked with the backup password, as the daily ones are
            let bytes = if id == "backup_now" {
                match data::locked(phone.backup_password().as_deref(), bytes) {
                    Ok(b) => b,
                    Err(e) => {
                        say(win, &e.0, false);
                        return;
                    }
                }
            } else {
                bytes
            };
            if let Err(e) = phone.share_file(&name, "application/json", &bytes) {
                say(win, &e, false);
            }
        }
        "choose_import" | "move_from_file" | "restore" => {
            phone.pick_file(
                "application/*",
                Box::new(|got| {
                    later(move |win, st, phone| {
                        if let Some(bytes) = got {
                            bring_in(win, st, phone, bytes);
                        }
                    });
                }),
            );
        }
        // Transfer between devices: everything to a file where the person chooses
        "move_save" => {
            let (name, bytes) = data::export(&lock(&st.k), phone);
            let shown = name.clone();
            phone.save_file(
                &name,
                "application/json",
                bytes,
                Box::new(move |ok| {
                    later(move |win, _st, _phone| {
                        if ok {
                            say(win, &fill("plenty_move_saved", &[&shown]), false);
                        }
                    })
                }),
            );
        }
        "move_nearby" => send_nearby(win, st, phone),
        "move_scan" => crate::othersync::scan_to_move(phone),
        "whats_stored" => {
            let body = data::whats_stored(&lock(&st.k), phone);
            ask(
                win,
                st,
                Asking::None,
                &w("plenty_whats_stored"),
                &body,
                &w("ok"),
                "",
                "",
                false,
            );
        }
        _ => phone.log(&format!("settings: {id} not here yet")),
    }
}

/// A file picked in Your data or Backups, or what a device nearby sent: a locked backup asks for its password first.
fn bring_in(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, bytes: Vec<u8>) {
    if data::is_locked(&bytes) {
        st.s.locked = Some(bytes);
        st.s.pw_for = "restore".into();
        win.set_pw_title(w("plenty_protect_open_title").into());
        win.set_pw_text(fill("plenty_protect_open_body", &[&w("app_home_name")]).into());
        win.set_pw_label(w("plenty_protect_password").into());
        win.set_pw_value(SharedString::new());
        win.set_dialog(6);
        return;
    }
    restore_bytes(win, st, phone, bytes);
}

/// Send to a device nearby: everything offered once over the Wi-Fi, its code shown for the other device to scan
/// (Plenty Core's `lan`, as Plenty Files does). The code closes itself once it's been fetched.
fn send_nearby(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((host, package)) = phone.nearby() else {
        say(win, &w("plenty_move_no_wifi"), false);
        return;
    };
    let (_, bytes) = data::export(&lock(&st.k), phone);
    let app = w("app_home_name");
    match pricetracker_logic::plenty_backup::lan::send(&host, &package, &app, bytes) {
        Ok((offer, sender)) => {
            win.set_qr_title(w("plenty_move_nearby").into());
            if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&offer.link(), 6) {
                let buf =
                    slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
                win.set_qr_code(slint::Image::from_rgba8(buf));
            }
            win.set_qr_hint(fill("plenty_move_nearby_hint", &[&app]).into());
            // only Close: nothing to share
            win.set_qr_share(SharedString::new());
            win.set_dialog(12);
            std::thread::spawn(move || {
                let sent = sender.join().unwrap_or(false);
                later(move |win, _st, _phone| {
                    if win.get_dialog() == 12
                        && win.get_qr_title().as_str() == w("plenty_move_nearby")
                    {
                        win.set_dialog(0);
                    }
                    if sent {
                        say(win, &w("plenty_move_nearby_done"), false);
                    }
                });
            });
        }
        Err(_) => say(win, &w("plenty_move_no_wifi"), false),
    }
}

/// Scan another device's code: what it offers, fetched over the Wi-Fi and brought in as a file would be.
pub(crate) fn move_code(win: &TrackerWindow, code: &str) {
    let Some(offer) = pricetracker_logic::plenty_backup::lan::Offer::parse(code.trim()) else {
        say(win, &w("plenty_move_failed"), false);
        return;
    };
    say(win, &w("plenty_move_receiving"), false);
    std::thread::spawn(move || {
        let mut got = Vec::new();
        let ok = pricetracker_logic::plenty_backup::lan::receive(&offer, &mut got).is_ok();
        later(move |win, st, phone| {
            if ok && !got.is_empty() {
                bring_in(win, st, phone, got);
            } else {
                say(win, &w("plenty_move_failed"), false);
            }
        });
    });
}

/// A file picked in Your data or Backups, restored: a settings file, or a Price Tracker file (or backup).
pub fn restore_bytes(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, bytes: Vec<u8>) {
    let said = {
        let mut k = lock(&st.k);
        let r = if bytes.starts_with(b"{")
            && String::from_utf8_lossy(&bytes).contains("plenty_settings")
        {
            let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let n = data::take_settings(&mut k, &v);
            Ok(plenty_ui::words::word("plenty_everything_did_settings")
                .replace("%1$d", &n.to_string()))
        } else {
            data::restore(&mut k, phone, &bytes)
        };
        r.unwrap_or_else(|e| e)
    };
    say(win, &said, false);
    if !lock(&st.k).state.welcomed {
        crate::screens::welcomed(win, st, phone);
    }
    crate::screens::refresh(win, st, phone);
}

/// Backups' Password for backups, as typed.
pub fn backup_password(win: &TrackerWindow, st: &Ui, phone: &dyn AppPhone, pass: &str) {
    if !pass.is_empty() {
        if let Err(e) = phone.set_backup_password(Some(pass)) {
            say(win, &e, false);
        }
    }
    show_settings(win, st, phone);
}

/// The answer to a question Settings asked (leaving Plenty Connect).
pub fn asked(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    if id == "leave" || id == "leave_all" {
        leave(win, st, phone, id == "leave_all");
    }
}

fn leave(win: &TrackerWindow, _st: &mut Ui, phone: &dyn AppPhone, all: bool) {
    let Some(c) = phone.client() else { return };
    let _ = win;
    std::thread::spawn(move || {
        let r = c.leave(all).map_err(|e| e.message);
        later(move |win, st, phone| {
            if r.is_ok() {
                pricetracker_logic::connect::left(&mut lock(&st.k));
            }
            let said = r
                .map(|_| w("plenty_connect_left_keep"))
                .unwrap_or_else(|e| e);
            say(win, &said, false);
            show_settings(win, st, phone);
        });
    });
}

/// Join Plenty Connect: Plenty Core's one flow over everything (Plenty Core 0.33.0): "Use Plenty Connect?" when
/// another Plenty app here is joined, else Scan the QR code and Paste a join link (Price Tracker's own dialog, its
/// "Use Plenty Connect?" at first open and its welcome back are gone).
pub fn open_join(win: &TrackerWindow, phone: &dyn AppPhone) {
    if let Some(host) = phone.join_host() {
        crate::join_open(win, host);
    }
}

/// Join Plenty Connect opened with a link already in its box (a `plentyconnect://join` link opened the app): one
/// tap on Join.
pub fn open_join_with(win: &TrackerWindow, phone: &dyn AppPhone, link: &str) {
    open_join(win, phone);
    crate::plenty_join_with(|f| f.typed(link));
    crate::plenty_join_show(win);
}

/// Joined through Plenty Core's flow: a first sync, and on from first open.
pub fn joined_now(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    phone.run_job("sync");
    if !lock(&st.k).state.welcomed {
        crate::screens::welcomed(win, st, phone);
    } else if win.get_screen() == 1 {
        show_settings(win, st, phone);
    }
}

/// Help: Price Tracker's own questions, then the family's.
pub fn open_help(win: &TrackerWindow) {
    let own: Vec<(String, String)> = (1..=5)
        .map(|i| (w(&format!("pt_help_q{i}")), w(&format!("pt_help_a{i}"))))
        .collect();
    let items: Vec<crate::HelpItem> = plenty_ui::help::items(&own)
        .into_iter()
        .map(|(q, a)| crate::HelpItem {
            question: q.into(),
            answer: a.into(),
        })
        .collect();
    win.set_help_items(slint::ModelRc::new(slint::VecModel::from(items)));
    win.set_screen(6);
}

/// Android's version from its API level ("16" for 36), for Send feedback's details.
pub fn android_version(sdk: i32) -> String {
    match sdk {
        36 => "16",
        35 => "15",
        34 => "14",
        33 => "13",
        31 | 32 => "12",
        30 => "11",
        29 => "10",
        28 => "9",
        26 | 27 => "8",
        _ => "?",
    }
    .into()
}

/// What Send feedback's tick box adds.
pub fn feedback_details(phone: &dyn AppPhone) -> String {
    let (android, sdk, phone_name) = phone.about_phone();
    plenty_ui::feedback::details(
        &w("app_name"),
        Some(pricetracker_logic::VERSION),
        None,
        &android,
        sdk,
        "",
        &phone_name,
    )
}

/// Settings › Plenty Connect: Plenty Core's page, filled from the client.
fn connect_page(k: &pricetracker_logic::keep::Kept, phone: &dyn AppPhone) -> Page {
    use plenty_ui::settings::{Connect, Encrypted, SyncNow};
    let c = phone.client();
    let joined = c.as_ref().is_some_and(|c| c.is_joined());
    let encrypted = match c.as_ref() {
        Some(c) if c.needs_rejoin() => Encrypted::Rejoin,
        Some(c) if c.is_key_checked() => Encrypted::Yes,
        Some(c) if c.is_encrypted() => Encrypted::Unchecked,
        _ => Encrypted::No,
    };
    let mut p = plenty_ui::settings::connect(&Connect {
        description: None,
        note: None,
        joined,
        needs_rejoin: c.as_ref().is_some_and(|c| c.needs_rejoin()),
        server: c.as_ref().and_then(|c| c.server_name()),
        person: c.as_ref().and_then(|c| c.person_name()),
        device: c.as_ref().and_then(|c| c.device_name()),
        home: c.as_ref().and_then(|c| c.home()),
        away: c.as_ref().and_then(|c| c.away()),
        encrypted,
        last_sync: k.state.sync_last,
        now: phone.now(),
        last_problem: Some(k.state.sync_problem.clone()).filter(|p| !p.is_empty()),
        sync_now: SyncNow::Idle,
        waiting_for: None,
        every: 15,
        kinds: vec![
            (
                "things".into(),
                w("pt_kind_things"),
                k.state.sends("things"),
            ),
            (
                "settings".into(),
                w("pt_kind_settings"),
                k.state.sends("settings"),
            ),
        ],
        stays_here: Vec::new(),
        // what's already on the phone is Plenty Core's Join Plenty Connect's own first page now
        welcome_back: None,
    });
    p.sections.retain(|s| !s.rows.is_empty());
    p
}

/// A picked folder's name from Android's address for it.
fn folder_name(tree: &str) -> String {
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

/// Settings › Backups: one a day, the newest 7 kept (family answer 20), a second copy in a folder the person picks
/// (0.1.0's backup folder carries over), Password for backups (0.1.0's, carried over), and Back up now.
fn backups_page(k: &pricetracker_logic::keep::Kept, phone: &dyn AppPhone) -> Page {
    let tree = &k.state.backup_tree;
    let mut p = plenty_ui::settings::backups(&plenty_ui::settings::Backups {
        folder: (!tree.is_empty()).then(|| folder_name(tree)),
        every: "DAILY".into(),
        password: phone.has_backup_password(),
        joined: false,
        to_connect: false,
        last: k.state.last_backup,
        now: phone.now(),
        problem: None,
        keep: data::KEEP_BACKUPS,
    });
    for s in &mut p.sections {
        s.rows.retain(|r| {
            matches!(
                r,
                Row::Action { .. }
                    | Row::Toggle {
                        key: "plenty_backup_password",
                        ..
                    }
            )
        });
    }
    p.sections.retain(|s| !s.rows.is_empty());
    p
}

/// Settings › Permissions: notifications, and the camera (only to scan another device's pairing code).
fn permissions_page(phone: &dyn AppPhone) -> Page {
    plenty_ui::settings::permissions(
        &[
            plenty_ui::settings::Need {
                id: "notifications",
                title: w("plenty_perm_notifications"),
                why: w("pt_perm_notifications"),
                allowed: phone.notifications_allowed(),
            },
            plenty_ui::settings::Need {
                id: "camera",
                title: w("plenty_perm_camera"),
                why: w("plenty_perm_camera_why"),
                allowed: phone.camera_allowed(),
            },
        ],
        Vec::<Row>::new(),
    )
}

fn pick_backup_folder(win: &TrackerWindow, phone: &dyn AppPhone) {
    let _ = win;
    phone.pick_folder(Box::new(|got| {
        later(move |win, st, phone| {
            if let Some(tree) = got {
                let mut k = lock(&st.k);
                k.state.backup_tree = tree;
                let _ = k.save_state();
            }
            show_settings(win, st, phone);
        });
    }));
}

fn show_bin(win: &TrackerWindow, st: &Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let items: Vec<BinItem> = lock(&st.k)
        .binned(now)
        .into_iter()
        .map(|(t, at)| BinItem {
            title: t.name.into(),
            line: fill(
                "plenty_bin_days_left",
                &[&(30 - (now - at) / pricetracker::DAY).max(0).to_string()],
            )
            .into(),
        })
        .collect();
    win.set_bin_items(model(items));
    win.set_screen(5);
}

/// Wires Settings' callbacks.
pub fn wire(win: &TrackerWindow, st: &St, phone: &Rc<dyn AppPhone>) {
    macro_rules! on {
        ($name:ident, |$w:ident, $s:ident, $p:ident $(, $a:ident : $t:ty)*| $body:block) => {{
            let (weak, st, phone): (slint::Weak<TrackerWindow>, St, Rc<dyn AppPhone>) = (win.as_weak(), st.clone(), phone.clone());
            win.$name(move |$($a: $t),*| {
                let Some($w) = weak.upgrade() else { return Default::default() };
                let Ok(mut guard) = st.try_borrow_mut() else { return Default::default() };
                let $s: &mut Ui = &mut guard;
                let $p: &dyn AppPhone = phone.as_ref();
                $body
            });
        }};
    }
    on!(on_settings_back, |win, st, phone| {
        if st.nav.back() {
            show_settings(&win, st, phone);
        } else if !lock(&st.k).state.welcomed {
            win.set_screen(2);
        } else {
            win.set_screen(0);
            win.set_tab(0);
            crate::screens::show_list(&win, st, phone);
        }
    });
    on!(
        on_settings_searched,
        |win, st, phone, text: SharedString| {
            st.nav.query = text.to_string();
            show_settings(&win, st, phone);
        }
    );
    on!(on_settings_tapped, |win, st, phone, s: i32, r: i32| {
        tapped(&win, st, phone, s.max(0) as usize, r.max(0) as usize);
    });
    on!(
        on_settings_toggled,
        |win, st, phone, s: i32, r: i32, _on: bool| {
            tapped(&win, st, phone, s.max(0) as usize, r.max(0) as usize);
        }
    );
    on!(on_bin_restored, |win, st, phone, i: i32| {
        let now = phone.now();
        let id = lock(&st.k)
            .binned(now)
            .get(i.max(0) as usize)
            .map(|(t, _)| t.id.clone());
        if let Some(id) = id {
            let _ = pricetracker_logic::act::bring_back(&mut lock(&st.k), &id, now);
        }
        // Watching's count and Settings' pages behind the bin show it back at once (the Pixel check saw
        // "0 things · not checked yet" right after a restore)
        crate::screens::show_list(&win, st, phone);
        show_settings(&win, st, phone);
        show_bin(&win, st, phone);
    });
    on!(on_bin_empty, |win, st, phone| {
        let _ = lock(&st.k).store.empty_bin(phone.now(), true);
        show_settings(&win, st, phone);
        show_bin(&win, st, phone);
    });
    on!(on_help_web, |win, st, phone| {
        let _ = (st, &win);
        phone.open_link(&plenty_ui::help::web_page(&pages::app()));
    });
    on!(on_fb_sent, |win,
                     st,
                     phone,
                     email: bool,
                     message: SharedString,
                     add: bool| {
        let _ = st;
        let form = plenty_ui::feedback::Form::new(&pages::app(), &feedback_details(phone));
        let link = if email {
            form.email(&message, add)
        } else {
            form.github(&message, add)
        };
        match link {
            Some(l) => phone.open_link(&l),
            None => say(&win, &w("plenty_core_feedback_empty"), false),
        }
    });
    let _ = ctx;
}
