//! The screens: Watching and Archive, a thing's own page, the add and change form, a shared link, Read the price
//! with me, Send to someone, and the dialogs they use. Every change goes through the logic (`act`), and the store
//! is never touched while the lock is held for anything else.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use plenty_shell::webpage::Screen;
use pricetracker::model::{Alerts, Link, Thing};
use pricetracker::reading::{self, Problem, Reading};
use pricetracker::{data, web};
use pricetracker_logic::act::{self, Added};
use pricetracker_logic::views::{self, Arrow, Tone};
use pricetracker_logic::{count, fill, w};
use slint::{ComponentHandle, SharedString};

use crate::kept::lock;
use crate::{
    later, model, more, say, strings, AlertData, AppPhone, CardData, GroupData, LineData, LinkData,
    MenuItem, ShopData, St, TrackerWindow, Ui,
};

/// What's open, and what a dialog is for.
#[derive(Default)]
pub struct Screens {
    /// The thing open on its page.
    pub thing: String,
    /// The history's range (0: 30 days, 1: 3 months, 2: all).
    pub range: usize,
    /// What's typed in search.
    pub query: String,
    /// The chip chosen on Watching and on Archive.
    pub chips: [usize; 2],
    /// What Undo undoes.
    pub undo: Option<Undo>,
    /// The form, while it's open.
    pub form: Option<Form>,
    /// What the menu is for.
    pub menu: Menu,
    /// What the choice is for.
    pub choosing: Choosing,
    /// What the amount is for.
    pub amount: Amount,
    /// What the question is for.
    pub asking: Asking,
    /// "Checking 3 of 9…" while a check runs.
    pub checking: Option<String>,
    /// Pictures drawn small, by thing id.
    pub pictures: HashMap<String, slint::Image>,
    /// What the password dialog is for: `folder` (the sync folder's own), `backup` (the backup password), `restore`
    /// (a locked file being restored).
    pub pw_for: String,
    /// A locked file waiting for its password.
    pub locked: Option<Vec<u8>>,
    /// Changes waiting to go to Plenty Connect when last looked (0.1.0's `soon()`: a change goes shortly).
    pub pending_seen: usize,
    /// Seconds since the app opened (the change check runs every few).
    pub ticks: u32,
    /// First open is asking "Use Plenty Connect?" (another Plenty app here is joined).
    pub fo_connect: bool,
}

/// What Undo undoes.
pub enum Undo {
    /// A thing moved to the bin.
    Delete(String),
    /// A shop removed: (thing, link, where it was).
    Link(String, Box<Link>, usize),
}

/// The form's thing.
pub struct Form {
    /// As it is now.
    pub t: Thing,
    /// As it was when the form opened.
    pub before: Thing,
    /// A new thing.
    pub is_new: bool,
    /// Links whose prices are being read.
    pub reading: Vec<String>,
}

/// What the menu is for.
#[derive(Default, Clone)]
pub enum Menu {
    /// Nothing.
    #[default]
    None,
    /// A shop on a thing's page: its link id, and the actions in order.
    Shop(String, Vec<&'static str>),
    /// The thing's ⋮: the actions in order.
    More(Vec<&'static str>),
}

/// What the choice is for.
#[derive(Default, Clone)]
pub enum Choosing {
    /// A setting (Plenty Core's Settings).
    #[default]
    Settings,
    /// The sort.
    Sort,
    /// A shared link: something new (None) or another shop for a thing; the links.
    Shared(Vec<Option<String>>, String),
    /// Where it was bought: each shop and its price (the last is Somewhere else).
    Bought(Vec<(String, Option<i64>)>),
    /// Other ways to sync: what it's for, and each option's value.
    Sync(String, Vec<String>),
}

/// What the amount is for.
#[derive(Default, Clone)]
pub enum Amount {
    /// Nothing.
    #[default]
    None,
    /// A typed price for a link.
    Type(String),
    /// My price, on the thing's page (false) or the form (true).
    Below(bool),
    /// What was paid, at this shop.
    Paid(String),
}

/// What the question is for.
#[derive(Default, Clone)]
pub enum Asking {
    /// Nothing.
    #[default]
    None,
    /// Save your changes? (leaving the form).
    Leave,
    /// Is it $X? (Read the price with me): the reading and its link.
    UsePrice(Reading, String),
    /// The bin explained once.
    Told,
    /// A question from Settings (leaving Plenty Connect).
    Settings(String),
    /// A question from Other ways to sync (pairing, unpairing, the folder).
    Sync(String),
}

fn tone(t: Tone) -> i32 {
    match t {
        Tone::Grey => 0,
        Tone::Green => 1,
        Tone::Amber => 2,
        Tone::Red => 3,
    }
}

/// A picture as Slint shows it.
pub(crate) fn picture_image(bytes: &[u8], max_side: u32) -> Option<slint::Image> {
    let p = plenty_ui::picture::decode(
        bytes,
        &plenty_ui::picture::Read {
            max_side,
            upright: true,
        },
    )
    .ok()?;
    let rgba = p.to_rgba();
    let buf =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, p.width, p.height);
    Some(slint::Image::from_rgba8(buf))
}

fn picture(st: &mut Ui, id: &str) -> Option<slint::Image> {
    if let Some(i) = st.s.pictures.get(id) {
        return Some(i.clone());
    }
    let bytes = lock(&st.k).picture(id)?;
    let img = picture_image(&bytes, 240)?;
    st.s.pictures.insert(id.to_string(), img.clone());
    Some(img)
}

/// Shows whatever is open again.
pub fn refresh(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    match win.get_screen() {
        0 => show_list(win, st, phone),
        3 => show_thing(win, st, phone),
        4 => show_form(win, st),
        1 => more::show_settings(win, st, phone),
        _ => {}
    }
}

/// Watching or Archive.
pub fn show_list(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let f = st.fmt(phone);
    let (things, sort) = {
        let k = lock(&st.k);
        (k.things(phone.now()), k.state.prefs.sort())
    };
    let archive = win.get_tab() == 1;
    let tab = usize::from(archive);
    let chip = st.s.chips.get(tab).copied().unwrap_or(0);
    let (groups, line, chips, empty) = if archive {
        let any = things.iter().any(|t| !t.watching());
        let key = views::ARCHIVE_CHIPS.get(chip).copied().unwrap_or("all");
        (
            views::archive(&f, &things, &st.s.query, key),
            views::archive_line(&f, &things),
            vec![w("pt_all"), w("pt_bought"), w("pt_stopped")],
            !any,
        )
    } else {
        let any = things.iter().any(|t| t.watching());
        let key = views::CHIPS.get(chip).copied().unwrap_or("all");
        (
            views::watching(&f, &things, &st.s.query, key, &sort),
            st.s.checking.clone().unwrap_or_else(|| {
                let line = views::watching_line(&f, &things);
                // said where it's seen: alerts can't arrive while notifications are off (nothing said so)
                if any && !phone.notifications_allowed() {
                    format!("{line} · {}", w("pt_alerts_off"))
                } else {
                    line
                }
            }),
            vec![
                w("pt_all"),
                w("pt_dropped"),
                w("pt_on_sale"),
                w("pt_went_up"),
            ],
            !any,
        )
    };
    let nothing_matches = !empty && groups.is_empty();
    let mut out = Vec::new();
    for g in groups {
        let mut cards = Vec::new();
        for c in g.cards {
            let pic = picture(st, &c.id);
            let spoken = c.spoken(&w(match c.arrow {
                Arrow::Up => "pt_up_label",
                _ => "pt_down_label",
            }));
            cards.push(CardData {
                spoken: spoken.into(),
                id: c.id.into(),
                name: c.name.into(),
                sub: c.sub.into(),
                status: c.status.into(),
                tone: tone(c.tone),
                arrow: match c.arrow {
                    Arrow::None => 0,
                    Arrow::Down => 1,
                    Arrow::Up => 2,
                },
                price: c.price.into(),
                has_picture: pic.is_some(),
                picture: pic.unwrap_or_default(),
            });
        }
        out.push(GroupData {
            title: g.title.into(),
            cards: model(cards),
        });
    }
    win.set_list_title(w(if archive { "pt_archive" } else { "pt_watching" }).into());
    win.set_list_line(line.into());
    win.set_chips(strings(if empty { Vec::new() } else { chips }));
    win.set_chip(chip as i32);
    win.set_groups(model(out));
    win.set_empty(empty || nothing_matches);
    let (title, text, button) = match (archive, nothing_matches) {
        (_, true) => (w("pt_nothing"), w("pt_nothing_text"), String::new()),
        (true, false) => (
            w("pt_archive_empty"),
            w("pt_archive_empty_text"),
            String::new(),
        ),
        (false, false) => (w("pt_empty"), w("pt_empty_text"), w("pt_add")),
    };
    win.set_empty_title(title.into());
    win.set_empty_text(text.into());
    win.set_empty_button(button.into());
}

fn alert_rows(a: &Alerts, price: &dyn Fn(i64) -> String) -> Vec<AlertData> {
    let row = |label: &str, line: String, on: bool| AlertData {
        label: w(label).into(),
        line: line.into(),
        on,
    };
    vec![
        row(
            "pt_a_below",
            a.below.map(price).unwrap_or_default(),
            a.below.is_some(),
        ),
        row("pt_a_sale", String::new(), a.sale),
        row("pt_a_any", String::new(), a.any),
        row("pt_a_lowest", String::new(), a.lowest),
        row("pt_a_stock", String::new(), a.stock),
    ]
}

fn set_alert(a: &mut Alerts, i: usize, on: bool) {
    match i {
        1 => a.sale = on,
        2 => a.any = on,
        3 => a.lowest = on,
        4 => a.stock = on,
        _ => {}
    }
}

/// A thing's own page.
pub fn show_thing(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let Some(t) = lock(&st.k).thing(&st.s.thing, now) else {
        win.set_screen(0);
        show_list(win, st, phone);
        return;
    };
    let f = st.fmt(phone);
    let range = views::RANGES.get(st.s.range).copied().unwrap_or(30);
    let v = views::thing(&f, &t, range);
    let pic = picture(st, &t.id);
    win.set_th_name(v.name.into());
    win.set_th_checking(st.s.checking.clone().unwrap_or_default().into());
    win.set_th_has_picture(pic.is_some());
    win.set_th_picture(pic.unwrap_or_default());
    win.set_th_pill(v.pill.into());
    win.set_th_pill_tone(tone(v.pill_tone));
    win.set_th_price(v.price.into());
    win.set_th_line(v.line.into());
    win.set_th_has_history(v.has_history);
    win.set_th_range(st.s.range as i32);
    let dark = st.shared.choices.theme_mode != 0 && phone.phone_dark();
    win.set_th_lines(model(
        v.lines
            .iter()
            .map(|l| {
                let c = plenty_ui::chart::colour(dark, l.colour);
                LineData {
                    shop: l.shop.clone().into(),
                    path: l.path.clone().into(),
                    colour: slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8),
                }
            })
            .collect(),
    ));
    win.set_th_has_own(v.own_at.is_some());
    win.set_th_own_at(v.own_at.unwrap_or(0.0));
    win.set_th_facts(v.facts.into());
    win.set_th_chart_spoken(v.chart_spoken.into());
    let c = plenty_ui::chart::colour(dark, 0);
    win.set_th_one_colour(slint::Color::from_rgb_u8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
    ));
    win.set_th_one_price(v.one_price.into());
    win.set_th_shops(model(
        v.shops
            .into_iter()
            .map(|s| ShopData {
                id: s.id.into(),
                shop: s.shop.into(),
                lines: s.lines.into(),
                price: s.price.into(),
                spoken: s.spoken.into(),
            })
            .collect(),
    ));
    win.set_th_watching(v.watching);
    let cur = t.best().map(|b| b.currency.clone()).unwrap_or_default();
    win.set_th_alerts(model(alert_rows(&t.alerts, &|p| f.price(p, &cur))));
}

/// Opens a thing's page.
pub fn open_thing(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    st.s.thing = id.to_string();
    st.s.range = 0;
    win.set_screen(3);
    show_thing(win, st, phone);
}

/// The form.
pub fn show_form(win: &TrackerWindow, st: &Ui) {
    let Some(form) = st.s.form.as_ref() else {
        return;
    };
    win.set_fm_title(w(if form.is_new { "pt_add" } else { "pt_edit" }).into());
    win.set_fm_save(w(if form.is_new { "pt_start" } else { "pt_save" }).into());
    win.set_fm_new(form.is_new);
    let links: Vec<LinkData> = form
        .t
        .links
        .iter()
        .map(|l| {
            let reading = form.reading.contains(&l.id);
            let sub = if reading {
                w("pt_reading")
            } else if !l.notes.problem.is_empty() {
                Problem::words_for(&l.notes.problem)
            } else if l.notes.guess {
                w("pt_guess")
            } else {
                web::host(&l.url).trim_start_matches("www.").to_string()
            };
            let price = l
                .price
                .map(|p| pricetracker_logic::views::price(&lock(&st.k), p, &l.currency))
                .unwrap_or_default();
            LinkData {
                shop: l.shop.clone().into(),
                sub: sub.into(),
                price: price.into(),
                reading,
            }
        })
        .collect();
    win.set_fm_links(model(links));
    let k = lock(&st.k);
    let cur = form
        .t
        .best()
        .map(|b| b.currency.clone())
        .unwrap_or_default();
    win.set_fm_alerts(model(alert_rows(&form.t.alerts, &|p| {
        pricetracker_logic::views::price(&k, p, &cur)
    })));
}

/// Opens the form: a new thing (with links shared or pasted), or a change to one.
pub fn open_form(
    win: &TrackerWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: Option<&str>,
    links: Option<&str>,
) {
    let now = phone.now();
    let existing = id.and_then(|i| lock(&st.k).thing(i, now));
    let is_new = existing.is_none();
    let t = existing.unwrap_or_else(|| act::new_thing(&lock(&st.k), now));
    win.set_fm_name(t.name.clone().into());
    win.set_fm_link(SharedString::new());
    win.set_fm_link_problem(SharedString::new());
    st.s.form = Some(Form {
        before: t.clone(),
        t,
        is_new,
        reading: Vec::new(),
    });
    win.set_screen(4);
    show_form(win, st);
    if let Some(text) = links {
        add_links(win, st, phone, text);
    }
}

/// Adds every link in `text` to the form, and reads each one's price.
pub fn add_links(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) -> bool {
    let Some(form) = st.s.form.as_mut() else {
        return false;
    };
    match act::links_in(&form.t, text) {
        Added::NotALink => {
            win.set_fm_link_problem(w("pt_not_a_link").into());
            false
        }
        Added::AlreadyThere => {
            say(win, &w("pt_already_there"), false);
            true
        }
        Added::Links(list) => {
            win.set_fm_link_problem(SharedString::new());
            for l in list {
                form.reading.push(l.id.clone());
                let (id, url) = (l.id.clone(), l.url.clone());
                form.t.links.push(l);
                phone.read_link(
                    &url,
                    Box::new(move |r| {
                        later(move |win, st, phone| read_in_form(win, st, phone, &id, r));
                    }),
                );
            }
            show_form(win, st);
            true
        }
    }
}

fn read_in_form(
    win: &TrackerWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    link: &str,
    r: Result<Reading, Problem>,
) {
    let now = phone.now();
    let Some(form) = st.s.form.as_mut() else {
        return;
    };
    form.reading.retain(|x| x != link);
    let mut name = None;
    if let Some(l) = form.t.links.iter_mut().find(|l| l.id == link) {
        *l = match &r {
            Ok(x) => l.read(x, now),
            Err(p) => l.failed(*p, now),
        };
    }
    if let Ok(x) = &r {
        if form.t.image.is_empty() {
            form.t.image = x.image.clone();
        }
        if !x.name.is_empty() {
            name = Some(x.name.chars().take(80).collect::<String>());
        }
    }
    // the shop's own name for it, only where nothing's been typed
    if let Some(n) = name {
        if win.get_fm_name().trim().is_empty() {
            win.set_fm_name(n.into());
        }
    }
    if win.get_screen() == 4 {
        show_form(win, st);
    }
}

fn form_save(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let typed = win.get_fm_link().to_string();
    if !typed.trim().is_empty() {
        if !add_links(win, st, phone, &typed) {
            return;
        }
        win.set_fm_link(SharedString::new());
    }
    let now = phone.now();
    let Some(form) = st.s.form.as_mut() else {
        return;
    };
    form.t.name = win.get_fm_name().to_string();
    let reading = !form.reading.is_empty();
    let is_new = form.is_new;
    let t = form.t.clone();
    let saved = {
        let mut k = lock(&st.k);
        act::save_form(&mut k, &t, reading, now)
    };
    match saved {
        Ok(t) => {
            st.s.form = None;
            let unread = t.links.iter().any(|l| l.notes.checked == 0 && !l.manual);
            let id = t.id.clone();
            if unread {
                phone.check_now(
                    Some(id.clone()),
                    Box::new(|_, _| {}),
                    Box::new(|_| crate::kept::refresh_ui()),
                );
            }
            if is_new {
                phone.ask("notifications");
            }
            open_thing(win, st, phone, &id);
        }
        Err(Ok(why)) => say(win, &why.words(), false),
        Err(Err(p)) => say(win, &p.0, false),
    }
}

fn form_back(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(form) = st.s.form.as_mut() else {
        return;
    };
    form.t.name = win.get_fm_name().to_string();
    if act::form_changed(&form.before, &form.t, form.is_new) {
        ask(
            win,
            st,
            Asking::Leave,
            &w("plenty_core_save_changes"),
            &w("plenty_core_save_changes_line"),
            &w("save"),
            &w("plenty_core_dont_save"),
            &w("cancel"),
            false,
        );
        return;
    }
    leave_form(win, st, phone);
}

fn leave_form(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let was_new = st.s.form.as_ref().is_none_or(|f| f.is_new);
    st.s.form = None;
    if was_new || st.s.thing.is_empty() {
        win.set_screen(0);
        show_list(win, st, phone);
    } else {
        win.set_screen(3);
        show_thing(win, st, phone);
    }
}

/// A question with up to three answers.
pub(crate) fn ask(
    win: &TrackerWindow,
    st: &mut Ui,
    what: Asking,
    title: &str,
    text: &str,
    yes: &str,
    other: &str,
    no: &str,
    danger: bool,
) {
    st.s.asking = what;
    win.set_ask_title(title.into());
    win.set_ask_text(text.into());
    win.set_ask_yes(yes.into());
    win.set_ask_other(other.into());
    win.set_ask_no(no.into());
    win.set_ask_danger(danger);
    win.set_dialog(4);
}

fn asked(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, answer: i32) {
    let what = std::mem::take(&mut st.s.asking);
    match (what, answer) {
        (Asking::Leave, 1) => form_save(win, st, phone),
        (Asking::Leave, 2) => leave_form(win, st, phone),
        (Asking::UsePrice(r, link), 1) => {
            let thing = st.s.thing.clone();
            let ok = act::use_page(&mut lock(&st.k), &thing, &link, &r, phone.now()).is_ok();
            if ok {
                say(win, &w("pt_price_saved"), false);
            }
            show_thing(win, st, phone);
        }
        (Asking::UsePrice(_, link), 0) => type_price(win, st, phone, &link),
        (Asking::Settings(id), 1) => more::asked(win, st, phone, &id),
        (Asking::Sync(id), 1) => crate::othersync::confirmed(win, st, phone, &id),
        (Asking::Sync(id), _) => crate::othersync::cancelled(&id),
        _ => {}
    }
}

pub(crate) fn choose(
    win: &TrackerWindow,
    st: &mut Ui,
    what: Choosing,
    title: &str,
    options: Vec<String>,
    chosen: usize,
    main: &str,
) {
    st.s.choosing = what;
    win.set_choice_title(title.into());
    win.set_choice_options(strings(options));
    win.set_choice_index(chosen as i32);
    win.set_choice_main(main.into());
    win.set_dialog(1);
}

fn chose(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, i: i32) {
    let what = std::mem::take(&mut st.s.choosing);
    let pick = usize::try_from(i).ok();
    match what {
        Choosing::Settings => more::chose(win, st, phone, pick),
        Choosing::Sync(what, values) => {
            let v = pick.and_then(|p| values.get(p)).map(String::as_str);
            crate::othersync::chose(win, st, phone, &what, v);
        }
        Choosing::Sort => {
            if let Some(s) = pick.and_then(|p| pricetracker::settings::SORTS.get(p)) {
                let changed = lock(&st.k)
                    .state
                    .prefs
                    .set("sort", serde_json::Value::String((*s).into()));
                if changed {
                    let _ = lock(&st.k).save_state();
                    crate::settings_changed(st, phone);
                }
            }
            show_list(win, st, phone);
        }
        Choosing::Shared(targets, links) => {
            let Some(target) = pick.and_then(|p| targets.get(p)) else {
                return;
            };
            open_form(win, st, phone, target.as_deref(), Some(&links));
        }
        Choosing::Bought(shops) => {
            let Some((shop, price)) = pick.and_then(|p| shops.get(p)).cloned() else {
                return;
            };
            ask_amount(
                win,
                st,
                Amount::Paid(shop),
                &w("pt_what_paid"),
                price.map(pricetracker::money::plain).unwrap_or_default(),
                "",
                &w("pt_bought_it"),
            );
        }
    }
}

fn ask_amount(
    win: &TrackerWindow,
    st: &mut Ui,
    what: Amount,
    title: &str,
    text: String,
    note: &str,
    main: &str,
) {
    st.s.amount = what;
    win.set_amount_title(title.into());
    win.set_amount_label(w("pt_price_hint").into());
    win.set_amount_text(text.into());
    win.set_amount_note(note.into());
    win.set_amount_main(main.into());
    win.set_dialog(3);
}

fn type_price(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, link: &str) {
    let now = phone.now();
    let current = lock(&st.k)
        .thing(&st.s.thing, now)
        .and_then(|t| t.links.into_iter().find(|l| l.id == link))
        .and_then(|l| l.price)
        .map(pricetracker::money::plain)
        .unwrap_or_default();
    ask_amount(
        win,
        st,
        Amount::Type(link.to_string()),
        &w("pt_type_price"),
        current,
        &w("pt_type_price_note"),
        &w("save"),
    );
}

fn amount_done(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    let what = std::mem::take(&mut st.s.amount);
    let Some(p) = act::typed_amount(text) else {
        say(win, &w("pt_not_a_price"), false);
        return;
    };
    let now = phone.now();
    let thing = st.s.thing.clone();
    match what {
        Amount::Type(link) => {
            let _ = act::type_price(&mut lock(&st.k), &thing, &link, p, now);
            say(win, &w("pt_price_saved"), false);
            show_thing(win, st, phone);
        }
        Amount::Below(true) => {
            if let Some(f) = st.s.form.as_mut() {
                f.t.alerts.below = Some(p);
            }
            show_form(win, st);
        }
        Amount::Below(false) => {
            let a = lock(&st.k).thing(&thing, now).map(|t| t.alerts);
            if let Some(mut a) = a {
                a.below = Some(p);
                let _ = act::set_alerts(&mut lock(&st.k), &thing, a, now);
            }
            show_thing(win, st, phone);
        }
        Amount::Paid(shop) => {
            let _ = act::bought(&mut lock(&st.k), &thing, p, &shop, now);
            say(win, &w("pt_moved_to_archive"), false);
            win.set_screen(0);
            show_list(win, st, phone);
        }
        Amount::None => {}
    }
}

fn menu(
    win: &TrackerWindow,
    st: &mut Ui,
    what: Menu,
    title: &str,
    line: &str,
    items: Vec<MenuItem>,
) {
    st.s.menu = what;
    win.set_menu_title(title.into());
    win.set_menu_line(line.into());
    win.set_menu_items(model(items));
    win.set_dialog(2);
}

fn item(label: &str, line: &str, danger: bool) -> MenuItem {
    MenuItem {
        label: w(label).into(),
        line: if line.is_empty() {
            SharedString::new()
        } else {
            w(line).into()
        },
        danger,
    }
}

fn shop_tapped(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    let Some(t) = lock(&st.k).thing(&st.s.thing, phone.now()) else {
        return;
    };
    let mut links: Vec<&Link> = t.links.iter().collect();
    links.sort_by_key(|l| l.price.unwrap_or(i64::MAX));
    let Some(l) = links.get(i) else { return };
    let mut acts = vec!["open", "read", "type"];
    let mut items = vec![
        item("pt_open_shop", "pt_open_shop_info", false),
        item("pt_read_here", "pt_read_here_info", false),
        item("pt_type_price", "pt_type_price_info", false),
    ];
    if l.manual {
        acts.push("itself");
        items.push(item("pt_check_itself", "pt_check_itself_info", false));
    }
    acts.push("remove");
    items.push(item("pt_remove_shop", "", true));
    let (shop, host, id) = (l.shop.clone(), web::host(&l.url), l.id.clone());
    menu(win, st, Menu::Shop(id, acts), &shop, &host, items);
}

fn more_tapped(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(t) = lock(&st.k).thing(&st.s.thing, phone.now()) else {
        return;
    };
    let mut acts = Vec::new();
    let mut items = Vec::new();
    if t.links.iter().any(|l| !l.manual) {
        acts.push("check");
        items.push(item("pt_check_now", "pt_check_now_info", false));
    }
    acts.push("send");
    items.push(item("pt_send", "pt_send_info", false));
    acts.push("delete");
    items.push(item("pt_delete", "pt_delete_info", true));
    menu(win, st, Menu::More(acts), &t.name, "", items);
}

fn menu_picked(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    let what = std::mem::take(&mut st.s.menu);
    let now = phone.now();
    let thing = st.s.thing.clone();
    match what {
        Menu::Shop(link, acts) => match acts.get(i).copied() {
            Some("open") => {
                let l = lock(&st.k)
                    .thing(&thing, now)
                    .and_then(|t| t.links.into_iter().find(|l| l.id == link));
                if let Some(l) = l {
                    phone.open_link(&l.url);
                }
            }
            Some("read") => read_with_me(win, st, phone, &link),
            Some("type") => type_price(win, st, phone, &link),
            Some("itself") => {
                let _ = act::check_itself(&mut lock(&st.k), &thing, &link, now);
                check_one(win, st, phone);
            }
            Some("remove") => {
                let got = act::remove_link(&mut lock(&st.k), &thing, &link, now);
                if let Ok(Some((l, at, said))) = got {
                    st.s.undo = Some(Undo::Link(thing.clone(), Box::new(l), at));
                    say(win, &said, true);
                }
                show_thing(win, st, phone);
            }
            _ => {}
        },
        Menu::More(acts) => match acts.get(i).copied() {
            Some("check") => check_one(win, st, phone),
            Some("send") => send(win, st, phone),
            Some("delete") => {
                let got = act::delete(&mut lock(&st.k), &thing, now);
                if let Ok((said, explain)) = got {
                    st.s.undo = Some(Undo::Delete(thing.clone()));
                    win.set_screen(0);
                    show_list(win, st, phone);
                    say(win, &said, true);
                    if explain {
                        ask(
                            win,
                            st,
                            Asking::Told,
                            &w("plenty_bin_told_title"),
                            &fill("plenty_bin_told", &["30"]),
                            &w("pt_close"),
                            "",
                            "",
                            false,
                        );
                    }
                }
            }
            _ => {}
        },
        Menu::None => {}
    }
}

/// Read the price with me: the shop's page on screen; its price, if it's right, or Type the price.
fn read_with_me(_win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, link: &str) {
    let Some(l) = lock(&st.k)
        .thing(&st.s.thing, phone.now())
        .and_then(|t| t.links.into_iter().find(|l| l.id == link))
    else {
        return;
    };
    let accent = st
        .shared
        .choices
        .accent
        .unwrap_or(pricetracker_logic::ACCENT);
    let s = Screen {
        url: l.url.clone(),
        site: web::site(&l.url),
        title: l.shop.clone(),
        back: w("plenty_core_back"),
        button: w("pt_use_price"),
        elsewhere: fill("pt_other_site", &[&l.shop]),
        no_browser: w("pt_no_webview"),
        script: reading::PAGE_JS.to_string(),
        bar: st.shared.choices.bar.unwrap_or(pricetracker_logic::BAR),
        accent,
        on_accent: plenty_ui::theme::on_colour(accent),
        secure: st.shared.hide_screens,
    };
    let (link, shop, currency) = (l.id.clone(), l.shop.clone(), l.currency.clone());
    phone.show_page(
        s,
        Box::new(move |answer| {
            later(move |win, st, phone| {
                let Some(a) = answer else { return };
                match reading::from_page(&reading::js_text(&a)) {
                    None => type_price(win, st, phone, &link),
                    Some(r) => {
                        let cur = if r.currency.is_empty() {
                            currency.clone()
                        } else {
                            r.currency.clone()
                        };
                        let price = pricetracker_logic::views::price(&lock(&st.k), r.price, &cur);
                        let title = fill("pt_is_it", &[&price]);
                        let text = fill("pt_is_it_text", &[&shop]);
                        ask(
                            win,
                            st,
                            Asking::UsePrice(r, link.clone()),
                            &title,
                            &text,
                            &w("pt_yes"),
                            "",
                            &w("pt_no_type"),
                            false,
                        );
                    }
                }
            });
        }),
    );
}

/// Send to someone: a QR code for another phone, or the links through any app.
fn send(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(t) = lock(&st.k).thing(&st.s.thing, phone.now()) else {
        return;
    };
    win.set_qr_title(t.name.clone().into());
    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&data::send_text(&t), 6) {
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        win.set_qr_code(slint::Image::from_rgba8(buf));
    }
    win.set_qr_hint(w("pt_send_info").into());
    win.set_qr_share(w("pt_send").into());
    win.set_dialog(12);
}

fn check_one(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if st.s.checking.is_some() {
        return;
    }
    st.s.checking = Some(w("pt_checking"));
    show_thing(win, st, phone);
    phone.check_now(
        Some(st.s.thing.clone()),
        Box::new(|_, _| {}),
        Box::new(|done| {
            later(move |win, st, phone| {
                st.s.checking = None;
                if !done {
                    say(win, &w("pt_check_not_finished"), false);
                }
                refresh(win, st, phone);
            });
        }),
    );
}

fn check_all(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    if !lock(&st.k)
        .things(now)
        .iter()
        .any(|t| t.watching() && !t.links.is_empty())
    {
        say(win, &w("pt_nothing_to_check"), false);
        return;
    }
    if st.s.checking.is_some() || pricetracker_logic::run::is_running() {
        say(win, &w("pt_checking_already"), false);
        return;
    }
    say(win, &w("pt_checking"), false);
    st.s.checking = Some(w("pt_checking"));
    show_list(win, st, phone);
    phone.check_now(
        None,
        Box::new(|n, of| {
            later(move |win, st, phone| {
                st.s.checking = Some(pricetracker::checks::progress(n, of));
                if win.get_screen() == 0 {
                    show_list(win, st, phone);
                }
            });
        }),
        Box::new(|_| {
            later(|win, st, phone| {
                st.s.checking = None;
                refresh(win, st, phone);
            });
        }),
    );
}

/// Something changed here (every few seconds, a look at what's waiting to be sent): it goes to Plenty Connect and
/// your other devices shortly, as 0.1.0's did, rather than at the next hourly check.
fn soon(st: &mut Ui, phone: &dyn AppPhone) {
    use plenty_model::source::SyncSource;
    st.s.ticks = st.s.ticks.wrapping_add(1);
    if !st.s.ticks.is_multiple_of(5) {
        return;
    }
    let n = lock(&st.k)
        .store
        .pending(pricetracker::COLLECTION)
        .map(|p| p.len())
        .unwrap_or(0);
    let syncs = phone.client().is_some_and(|c| c.is_joined())
        || phone.sync_keep().is_some_and(|k| k.is_set_up(phone.now()));
    if n > st.s.pending_seen && syncs {
        phone.run_job("sync");
    }
    st.s.pending_seen = n;
}

/// A link shared from the browser (or a thing sent from another phone), and a notification or the widget tapped.
pub fn arrived(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    crate::othersync::camera_check(phone);
    soon(st, phone);
    if let Some(id) = phone.opened_at() {
        if let Some(link) = id.strip_prefix(crate::JOIN_PLACE) {
            more::open_join_with(win, link);
        } else if id == "settings" {
            more::open_settings(win, st, phone);
        } else if !id.is_empty() && lock(&st.k).thing(&id, phone.now()).is_some() {
            open_thing(win, st, phone, &id);
        } else if win.get_screen() != 2 {
            win.set_screen(0);
            win.set_tab(0);
            show_list(win, st, phone);
        }
    }
    let Some(text) = phone.shared_in() else {
        return;
    };
    if text.trim().starts_with(data::SEND_PREFIX) {
        let said = act::take_sent(&mut lock(&st.k), &text, phone.now());
        say(win, &said.unwrap_or_else(|| w("pt_no_link")), false);
        refresh(win, st, phone);
        return;
    }
    let links = web::find_all(&text);
    if links.is_empty() {
        say(win, &w("pt_no_link"), false);
        return;
    }
    if win.get_screen() == 2 {
        welcomed(win, st, phone);
    }
    let joined = links.join("\n");
    let mut things: Vec<Thing> = lock(&st.k)
        .things(phone.now())
        .into_iter()
        .filter(Thing::watching)
        .collect();
    if things.is_empty() {
        open_form(win, st, phone, None, Some(&joined));
        return;
    }
    things.sort_by_key(|t| std::cmp::Reverse(t.updated));
    things.truncate(40);
    let mut targets = vec![None];
    let mut options = vec![w("pt_shared_new")];
    for t in things {
        options.push(t.name.clone());
        targets.push(Some(t.id));
    }
    let shop = links.first().map(|l| web::shop_name(l)).unwrap_or_default();
    choose(
        win,
        st,
        Choosing::Shared(targets, joined),
        &format!("{} · {shop}", w("pt_shared_title")),
        options,
        0,
        &w("pt_use"),
    );
}

/// Another Plenty app here is joined to Plenty Connect: first open (if it's showing) asks "Use Plenty Connect?" with
/// what Price Tracker syncs (0.1.0's welcome with its kinds).
pub(crate) fn offer_connect(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((pkg, status)) = more::welcome() else {
        return;
    };
    if win.get_screen() != 2 || lock(&st.k).state.welcomed {
        return;
    }
    let here = plenty_ui::first_open::JoinedHere {
        app: phone.app_label(&pkg).unwrap_or_else(|| w("plenty_connect")),
        house: status.house.clone().unwrap_or_default(),
        person: status.person.clone(),
    };
    let syncs = [w("pt_kind_things"), w("pt_kind_settings")];
    let fo = plenty_ui::first_open::use_connect(&here, &w("app_home_name"), &syncs);
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_tagline(fo.tagline.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(SharedString::new());
    st.s.fo_connect = true;
}

/// First open is done.
pub(crate) fn welcomed(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    {
        let mut k = lock(&st.k);
        k.state.welcomed = true;
        let _ = k.save_state();
    }
    win.set_screen(0);
    win.set_tab(0);
    show_list(win, st, phone);
}

fn undo(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    match st.s.undo.take() {
        Some(Undo::Delete(id)) => {
            let _ = act::bring_back(&mut lock(&st.k), &id, now);
        }
        Some(Undo::Link(thing, l, at)) => {
            let _ = act::put_link_back(&mut lock(&st.k), &thing, &l, at, now);
        }
        None => {}
    }
    refresh(win, st, phone);
}

/// Wires the screens' callbacks.
pub fn wire(win: &TrackerWindow, st: &St, phone: &Rc<dyn AppPhone>) {
    macro_rules! on {
        ($name:ident, |$w:ident, $s:ident, $p:ident $(, $a:ident : $t:ty)*| $body:block) => {{
            let (weak, st, phone): (slint::Weak<TrackerWindow>, Rc<RefCell<Ui>>, Rc<dyn AppPhone>) = (win.as_weak(), st.clone(), phone.clone());
            win.$name(move |$($a: $t),*| {
                let Some($w) = weak.upgrade() else { return Default::default() };
                let Ok(mut guard) = st.try_borrow_mut() else { return Default::default() };
                let $s: &mut Ui = &mut guard;
                let $p: &dyn AppPhone = phone.as_ref();
                $body
            });
        }};
    }
    on!(on_tab_chosen, |win, st, phone, i: i32| {
        if i == 2 {
            more::open_settings(&win, st, phone);
        } else {
            win.set_tab(i);
            win.set_screen(0);
            st.s.query.clear();
            win.set_search(SharedString::new());
            show_list(&win, st, phone);
        }
    });
    on!(on_chip_chosen, |win, st, phone, i: i32| {
        let tab = usize::from(win.get_tab() == 1);
        if let Some(c) = st.s.chips.get_mut(tab) {
            *c = i.max(0) as usize;
        }
        show_list(&win, st, phone);
    });
    on!(on_searched, |win, st, phone, text: SharedString| {
        st.s.query = text.to_string();
        show_list(&win, st, phone);
    });
    on!(on_card_tapped, |win, st, phone, id: SharedString| {
        open_thing(&win, st, phone, &id);
    });
    on!(on_add_tapped, |win, st, phone| {
        open_form(&win, st, phone, None, None);
    });
    on!(on_check_now, |win, st, phone| {
        check_all(&win, st, phone);
    });
    on!(on_sort_tapped, |win, st, phone| {
        let _ = phone;
        let now = lock(&st.k).state.prefs.sort();
        let chosen = pricetracker::settings::SORTS
            .iter()
            .position(|s| *s == now)
            .unwrap_or(0);
        let options = pricetracker::settings::SORTS
            .iter()
            .map(|s| pricetracker::settings::sort_words(s))
            .collect();
        choose(
            &win,
            st,
            Choosing::Sort,
            &w("pt_sort"),
            options,
            chosen,
            &w("pt_sort"),
        );
    });
    on!(on_thing_back, |win, st, phone| {
        st.s.thing.clear();
        win.set_screen(0);
        show_list(&win, st, phone);
    });
    on!(on_range_chosen, |win, st, phone, i: i32| {
        st.s.range = i.max(0) as usize;
        show_thing(&win, st, phone);
    });
    on!(on_shop_tapped, |win, st, phone, i: i32| {
        shop_tapped(&win, st, phone, i.max(0) as usize);
    });
    on!(on_alert_toggled, |win, st, phone, i: i32, on: bool| {
        let now = phone.now();
        let thing = st.s.thing.clone();
        if i == 0 {
            if on {
                ask_amount(
                    &win,
                    st,
                    Amount::Below(false),
                    &w("pt_a_below"),
                    String::new(),
                    &w("pt_a_below_note"),
                    &w("save"),
                );
            } else {
                let a = lock(&st.k).thing(&thing, now).map(|t| t.alerts);
                if let Some(mut a) = a {
                    a.below = None;
                    let _ = act::set_alerts(&mut lock(&st.k), &thing, a, now);
                }
            }
        } else {
            let a = lock(&st.k).thing(&thing, now).map(|t| t.alerts);
            if let Some(mut a) = a {
                set_alert(&mut a, i.max(0) as usize, on);
                let _ = act::set_alerts(&mut lock(&st.k), &thing, a, now);
            }
        }
        show_thing(&win, st, phone);
    });
    on!(on_bought_tapped, |win, st, phone| {
        let Some(t) = lock(&st.k).thing(&st.s.thing, phone.now()) else {
            return;
        };
        if t.links.len() < 2 {
            let shop = t.links.first().map(|l| l.shop.clone()).unwrap_or_default();
            let price = t
                .best()
                .and_then(|b| b.price)
                .map(pricetracker::money::plain)
                .unwrap_or_default();
            ask_amount(
                &win,
                st,
                Amount::Paid(shop),
                &w("pt_what_paid"),
                price,
                "",
                &w("pt_bought_it"),
            );
        } else {
            let mut links = t.links.clone();
            links.sort_by_key(|l| l.price.unwrap_or(i64::MAX));
            let k = lock(&st.k);
            let mut options: Vec<String> = links
                .iter()
                .map(|l| match l.price {
                    Some(p) => format!(
                        "{} · {}",
                        l.shop,
                        pricetracker_logic::views::price(&k, p, &l.currency)
                    ),
                    None => l.shop.clone(),
                })
                .collect();
            drop(k);
            options.push(w("pt_somewhere_else"));
            let mut shops: Vec<(String, Option<i64>)> =
                links.iter().map(|l| (l.shop.clone(), l.price)).collect();
            shops.push((String::new(), None));
            choose(
                &win,
                st,
                Choosing::Bought(shops),
                &w("pt_where_bought"),
                options,
                0,
                &w("pt_use"),
            );
        }
    });
    on!(on_stop_tapped, |win, st, phone| {
        let thing = st.s.thing.clone();
        let _ = act::stop(&mut lock(&st.k), &thing, phone.now());
        say(&win, &w("pt_moved_to_archive"), false);
        win.set_screen(0);
        show_list(&win, st, phone);
    });
    on!(on_watch_again_tapped, |win, st, phone| {
        let thing = st.s.thing.clone();
        let _ = act::watch_again(&mut lock(&st.k), &thing, phone.now());
        check_one(&win, st, phone);
    });
    on!(on_edit_tapped, |win, st, phone| {
        let id = st.s.thing.clone();
        open_form(&win, st, phone, Some(&id), None);
    });
    on!(on_more_tapped, |win, st, phone| {
        more_tapped(&win, st, phone);
    });
    on!(on_form_back, |win, st, phone| {
        form_back(&win, st, phone);
    });
    on!(on_form_save, |win, st, phone| {
        form_save(&win, st, phone);
    });
    on!(on_form_paste, |win, st, phone| {
        match phone.paste_text().filter(|t| !web::find_all(t).is_empty()) {
            Some(t) => {
                add_links(&win, st, phone, &t);
            }
            None => say(&win, &w("pt_nothing_to_paste"), false),
        }
    });
    on!(on_form_add_link, |win, st, phone, text: SharedString| {
        if text.trim().is_empty() {
            return;
        }
        if add_links(&win, st, phone, &text) {
            win.set_fm_link(SharedString::new());
        }
    });
    on!(on_form_remove, |win, st, phone, i: i32| {
        let _ = phone;
        if let Some(f) = st.s.form.as_mut() {
            let i = i.max(0) as usize;
            if i < f.t.links.len() {
                let l = f.t.links.remove(i);
                f.reading.retain(|x| *x != l.id);
            }
        }
        show_form(&win, st);
    });
    on!(on_form_alert, |win, st, phone, i: i32, on: bool| {
        let _ = phone;
        if i == 0 {
            if on {
                ask_amount(
                    &win,
                    st,
                    Amount::Below(true),
                    &w("pt_a_below"),
                    String::new(),
                    &w("pt_a_below_note"),
                    &w("save"),
                );
            } else if let Some(f) = st.s.form.as_mut() {
                f.t.alerts.below = None;
            }
        } else if let Some(f) = st.s.form.as_mut() {
            set_alert(&mut f.t.alerts, i.max(0) as usize, on);
        }
        show_form(&win, st);
    });
    on!(on_fo_start, |win, st, phone| {
        if st.s.fo_connect {
            // Yes, use Plenty Connect: the same household, as the same person
            more::connect_this(phone);
        } else {
            welcomed(&win, st, phone);
        }
    });
    on!(on_fo_backup, |win, st, phone| {
        if st.s.fo_connect {
            // No, set it up another way: the one screen
            st.s.fo_connect = false;
            crate::first_open_words(&win);
        } else {
            more::open_page(&win, st, phone, plenty_ui::settings::ids::YOUR_DATA);
        }
    });
    on!(on_fo_join, |win, st, phone| {
        let _ = (st, phone);
        more::open_join(&win);
    });
    on!(on_fo_privacy, |win, st, phone| {
        let _ = (st, win);
        phone.open_link("https://apps.plentysoftware.org/privacy/");
    });
    on!(on_chose, |win, st, phone, i: i32| {
        chose(&win, st, phone, i);
    });
    on!(on_menu_picked, |win, st, phone, i: i32| {
        menu_picked(&win, st, phone, i.max(0) as usize);
    });
    on!(on_amount_done, |win, st, phone, text: SharedString| {
        amount_done(&win, st, phone, &text);
    });
    on!(on_asked, |win, st, phone, answer: i32| {
        asked(&win, st, phone, answer);
    });
    on!(on_qr_shared, |win, st, phone| {
        let _ = win;
        let t = lock(&st.k).thing(&st.s.thing, phone.now());
        if let Some(t) = t {
            let k = lock(&st.k);
            let text = data::share_words(&t, &|p, c| pricetracker_logic::views::price(&k, p, c));
            drop(k);
            phone.share_text(&text);
        }
    });
    on!(on_qr_closed, |win, st, phone| {
        let _ = (win, st, phone);
        crate::othersync::code_closed();
    });
    on!(on_pw_done, |win, st, phone, text: SharedString| {
        match std::mem::take(&mut st.s.pw_for).as_str() {
            "backup" => more::backup_password(&win, st, phone, &text),
            "restore" => {
                if let Some(bytes) = st.s.locked.take() {
                    match pricetracker_logic::data::unlock(&bytes, &text) {
                        Ok(plain) => more::restore_bytes(&win, st, phone, plain),
                        Err(e) => say(&win, &e, false),
                    }
                }
            }
            _ => crate::othersync::folder_password(&win, st, phone, &text),
        }
    });
    on!(on_pw_cancelled, |win, st, phone| {
        st.s.locked = None;
        // Password for backups' switch was turned on to ask: with no password it goes back off
        if std::mem::take(&mut st.s.pw_for) == "backup" {
            more::show_settings(&win, st, phone);
        }
    });
    on!(on_undo, |win, st, phone| {
        undo(&win, st, phone);
    });
    let _ = count;
}
