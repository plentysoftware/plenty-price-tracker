//! Price Tracker's Settings (0.1.0's `SettingsActivity`, in the family order): the main page's own section, Price
//! tracking (Price checks, Shops), Notifications' own rows, Your data's spreadsheet, and the outside sources it
//! reaches (family answer 27). Every other page is Plenty Core's.

use plenty_ui::settings::make::{action, choice, note, opens, page, section, toggle};
use plenty_ui::settings::{ids, App, Page, Row, Section, Value};
use pricetracker::model::Thing;
use pricetracker::reading::Problem;
use pricetracker::settings::{every_words, EVERY};
use pricetracker::web;

use crate::keep::Kept;
use crate::views::Fmt;
use crate::{fill, w, REPO};

/// Price checks.
pub const CHECKS: &str = "price_checks";
/// Shops.
pub const SHOPS: &str = "shops";
/// The action: Save prices as a spreadsheet.
pub const SPREADSHEET: &str = "pt_spreadsheet";
/// The key for a shop's Check this shop switch (its site follows a `:` in the row's info).
pub const SHOP_KEY: &str = "pt_shop_on";
/// Product pictures (Privacy and security's outside sources).
pub const PICTURES_KEY: &str = "pt_pictures";
/// The widget's row (Make it yours › Widgets).
pub const ADD_WIDGET: &str = "pt_add_widget";

/// What TalkBack says for a shop's Check this shop switch, which shows only the shop's name: "Check this shop,
/// JB Hi-Fi", then how it's going (TalkBack adds on or off). None for any other row.
pub fn shop_spoken(row: &Row) -> Option<String> {
    let Row::Toggle {
        key: SHOP_KEY,
        title,
        summary,
        ..
    } = row.base()
    else {
        return None;
    };
    let mut s = fill("pt_s_shop_spoken", &[title.as_str()]);
    if let Some(words) = summary.as_deref().filter(|w| !w.trim().is_empty()) {
        s.push_str(". ");
        s.push_str(words);
    }
    Some(s)
}

/// The app, as Plenty Core's Settings sees it.
pub fn app() -> App {
    App {
        name: w("app_home_name"),
        description: w("pt_s_desc"),
        connect: true,
        other_sync: true,
        backups: true,
        bin: true,
        own: vec![section(
            Some(&w("pt_s_tracking")),
            vec![
                opens(&w("pt_s_checks"), "clock", CHECKS),
                opens(&w("pt_s_shops"), "tag", SHOPS),
            ],
        )],
        notifications: true,
        permissions: true,
        advanced: false,
        help_page: Some(format!("{REPO}#help")),
        version: crate::VERSION.into(),
        home_assistant: false,
        widgets: vec![action(
            &w("pt_widget_add"),
            Some(&w("pt_widget_add_info")),
            ADD_WIDGET,
            None,
            false,
        )],
        bottom_bar: true,
        export: Default::default(),
    }
}

/// The crates and projects About thanks.
pub fn credits() -> Vec<String> {
    [
        "Plenty Core (GPL-3.0)",
        "Slint (GPL-3.0)",
        "scraper and html5ever, through Plenty Core (ISC, MIT or Apache-2.0)",
        "jiff (MIT or Unlicense)",
        "serde and serde_json (MIT or Apache-2.0)",
        "rusqlite and SQLite (MIT, public domain)",
        "Shops' prices in the schema.org format (CC BY-SA 3.0)",
        "Price reading first written for Restock (GPL-3.0)",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// The outside sources Price Tracker reaches (Privacy and security, family answer 27).
pub fn online(k: &Kept) -> Vec<Row> {
    vec![toggle(
        &w("pt_s_pictures"),
        Some(&w("pt_s_pictures_info")),
        PICTURES_KEY,
        k.state.pictures_on,
        None,
    )]
}

/// Your data's own section: the spreadsheet.
pub fn your_data() -> Vec<Section> {
    vec![section(
        Some(&w("pt_s_sheet_label")),
        vec![action(
            &w("pt_s_sheet"),
            Some(&w("pt_s_sheet_info")),
            SPREADSHEET,
            None,
            false,
        )],
    )]
}

fn hours(f: &Fmt) -> Vec<(Value, String)> {
    (0..24).map(|h| (Value::Int(h), f.hour(h))).collect()
}

fn t(k: &Kept, title: &str, info: Option<&str>, key: &'static str) -> Row {
    toggle(
        &w(title),
        info.map(w).as_deref(),
        key,
        k.state.prefs.on(key),
        None,
    )
}

/// Every shop being watched, and how reading its prices is going: (shop, site, its words).
pub fn shops(things: &[Thing]) -> Vec<(String, String, String)> {
    let mut by: Vec<(String, String, Vec<&pricetracker::model::Link>)> = Vec::new();
    for l in things
        .iter()
        .filter(|t| t.watching())
        .flat_map(|t| &t.links)
    {
        let site = web::site(&l.url);
        match by.iter_mut().find(|(_, s, _)| *s == site) {
            Some(e) => e.2.push(l),
            None => by.push((l.shop.clone(), site, vec![l])),
        }
    }
    by.sort_by_key(|(shop, _, _)| shop.to_lowercase());
    by.into_iter()
        .map(|(shop, site, links)| {
            let bad = links.iter().find(|l| {
                !l.manual
                    && !l.notes.problem.is_empty()
                    && l.notes.problem != Problem::Offline.key()
            });
            let words = if let Some(b) = bad {
                format!(
                    "{} · {}",
                    w("pt_s_shop_bad"),
                    Problem::words_for(&b.notes.problem)
                )
            } else if links.iter().all(|l| l.manual) {
                w("pt_typed_by_you")
            } else if links.iter().any(|l| l.price.is_some()) {
                w("pt_s_shop_ok")
            } else {
                w("pt_not_checked")
            };
            (shop, site, words)
        })
        .collect()
}

/// Price Tracker's own pages (and Notifications), or None for Plenty Core's. `android`: Android's own
/// notification settings can be opened.
pub fn own_page(id: &str, k: &Kept, f: &Fmt, android: bool) -> Option<Page> {
    let p = &k.state.prefs;
    Some(match id {
        CHECKS => {
            let every = p.every_hours();
            let mut first = vec![choice(
                &w("pt_s_every"),
                Some(&w("pt_s_every_info")),
                "every_hours",
                EVERY
                    .iter()
                    .map(|h| (Value::Int(*h), every_words(*h)))
                    .collect(),
                Value::Int(every),
            )];
            if every != 0 {
                first.push(choice(
                    &w("pt_s_at"),
                    Some(&w("pt_s_at_info")),
                    "check_hour",
                    hours(f),
                    Value::Int(p.check_hour()),
                ));
                first.push(t(k, "pt_s_wifi", Some("pt_s_wifi_info"), "wifi_only"));
            }
            let last = f.checked(k.state.last_check);
            page(
                CHECKS,
                &w("pt_s_checks"),
                &w("pt_s_checks_desc"),
                vec![
                    section(None, first),
                    section(
                        None,
                        vec![
                            action(
                                &w("pt_s_last"),
                                None,
                                "pt_last_check",
                                Some(&capital(&last)),
                                false,
                            ),
                            note(&w("pt_s_battery")),
                        ],
                    ),
                ],
            )
        }
        SHOPS => {
            let list = shops(&k.things(f.now));
            let rows: Vec<Row> = if list.is_empty() {
                vec![note(&w("pt_s_no_shops"))]
            } else {
                list.iter()
                    .map(|(shop, site, words)| Row::Toggle {
                        title: shop.clone(),
                        info: Some(format!(
                            "{}\n\n{}",
                            w("pt_s_shop_on_info"),
                            w("pt_s_shop_help")
                        )),
                        key: SHOP_KEY,
                        on: !k.state.shops_off.contains(site),
                        summary: Some(words.clone()),
                    })
                    .collect()
            };
            page(
                SHOPS,
                &w("pt_s_shops"),
                &w("pt_s_shops_desc"),
                vec![
                    section(None, rows),
                    section(Some(&w("pt_s_how")), vec![note(&w("pt_s_how_text"))]),
                ],
            )
        }
        ids::NOTIFICATIONS => {
            let mut when = vec![
                t(k, "pt_s_together", Some("pt_s_together_info"), "together"),
                t(k, "pt_s_quiet", Some("pt_s_quiet_info"), "quiet"),
            ];
            if p.on("quiet") {
                when.push(choice(
                    &w("pt_s_quiet_from"),
                    None,
                    "quiet_from",
                    hours(f),
                    Value::Int(p.int("quiet_from")),
                ));
                when.push(choice(
                    &w("pt_s_quiet_to"),
                    None,
                    "quiet_to",
                    hours(f),
                    Value::Int(p.int("quiet_to")),
                ));
            }
            when.push(t(
                k,
                "pt_s_unreadable",
                Some("pt_s_unreadable_info"),
                "say_unreadable",
            ));
            plenty_ui::settings::notifications(
                vec![
                    section(
                        Some(&w("pt_s_new")),
                        vec![
                            note(&w("pt_s_new_note")),
                            t(k, "pt_a_sale", Some("pt_a_sale_info"), "new_sale"),
                            t(k, "pt_a_any", Some("pt_a_any_info"), "new_any"),
                            t(k, "pt_a_lowest", Some("pt_a_lowest_info"), "new_lowest"),
                            t(k, "pt_a_stock", Some("pt_a_stock_info"), "new_stock"),
                        ],
                    ),
                    section(Some(&w("pt_s_when")), when),
                ],
                android,
            )
        }
        _ => return None,
    })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Sets one of Price Tracker's own settings from its page (a switch or a choice). `shop`: the site, for Check
/// this shop. Returns whether it was one of Price Tracker's (the app then saves and sends the settings copy).
pub fn set(k: &mut Kept, key: &str, v: &Value, shop: Option<&str>) -> bool {
    match (key, v) {
        (SHOP_KEY, Value::Bool(on)) => {
            let Some(site) = shop else { return false };
            k.state.shops_off.retain(|s| s != site);
            if !on {
                k.state.shops_off.push(site.to_string());
            }
            true
        }
        (PICTURES_KEY, Value::Bool(on)) => {
            k.state.pictures_on = *on;
            true
        }
        (_, Value::Bool(b)) => k.state.prefs.set(key, serde_json::Value::Bool(*b)),
        (_, Value::Int(i)) => k.state.prefs.set(key, serde_json::Value::from(*i)),
        (_, Value::Text(s)) => k.state.prefs.set(key, serde_json::Value::String(s.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_ui::region::Region;
    use plenty_ui::shared::Shared;
    use pricetracker::model::{Alerts, Link};

    #[test]
    fn pages_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::open(dir.path()).unwrap();
        let f = Fmt {
            region: Region::new(Shared::default().region, "AU", None, None),
            tz: jiff::tz::TimeZone::UTC,
            now: 1_797_458_400_000,
        };
        let checks = own_page(CHECKS, &k, &f, true).unwrap();
        assert_eq!(checks.sections[0].rows.len(), 3);
        assert!(set(&mut k, "every_hours", &Value::Int(0), None));
        assert_eq!(
            own_page(CHECKS, &k, &f, true).unwrap().sections[0]
                .rows
                .len(),
            1
        );
        assert!(!set(&mut k, "every_hours", &Value::Int(5), None));
        let mut t = Thing::new(1, Alerts::default());
        t.links.push(Link::new("https://www.jbhifi.com.au/x"));
        k.put(&t, 1).unwrap();
        let s = own_page(SHOPS, &k, &f, true).unwrap();
        assert_eq!(s.sections[0].rows[0].title(), "JB Hi-Fi");
        // TalkBack hears what the switch is for, not only the shop's name
        let spoken = shop_spoken(&s.sections[0].rows[0]).unwrap();
        assert!(spoken.starts_with("Check this shop, JB Hi-Fi"), "{spoken}");
        assert_eq!(shop_spoken(&checks.sections[0].rows[0]), None);
        assert!(set(
            &mut k,
            SHOP_KEY,
            &Value::Bool(false),
            Some("jbhifi.com.au")
        ));
        assert!(!k.state.shop_on("https://www.jbhifi.com.au/y"));
        assert!(own_page(ids::NOTIFICATIONS, &k, &f, true).is_some());
        assert!(own_page(ids::ABOUT, &k, &f, true).is_none());
        assert_eq!(app().own[0].rows.len(), 2);
    }
}
