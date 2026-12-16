//! When prices are checked (0.1.0's `Checks`): which links are due, whether the daily check's time has come, how
//! long a check may run, and quiet time.
//!
//! 0.1.0 asked Android for a check every 12 hours, a day or a week, starting at about the chosen hour, and caught up
//! on opening when Android held one back. The rewrite's background job comes every hour and asks [`due_now`]: the
//! newest slot (the chosen hour, and 12 hours later for twice a day) has passed since the last full check, and most
//! of a period has gone by. A check that ran out of time carries on at the next hour.

use crate::model::Thing;
use crate::HOUR;

/// How long a check in the background may run (Android gives a job ten minutes).
pub const BACKGROUND_BUDGET: i64 = 8 * 60_000;
/// How long a check someone asked for may run.
pub const ASKED_BUDGET: i64 = 30 * 60_000;
/// The choices for how often: every 12 hours, 24 hours, a week, or only when asked (0).
pub const EVERY: [i64; 4] = [12, 24, 168, 0];

/// The links to check, the ones waiting longest first: `(thing id, link id)`. Not `force`d: only links not looked
/// at in the last half period. `only`: one thing (archived or not); else everything being watched.
pub fn due(
    things: &[Thing],
    force: bool,
    only: Option<&str>,
    every_hours: i64,
    now: i64,
) -> Vec<(String, String)> {
    let half = every_hours.max(12) * HOUR / 2;
    let mut out: Vec<(i64, String, String)> = things
        .iter()
        .filter(|t| match only {
            Some(id) => t.id == id,
            None => t.watching(),
        })
        .flat_map(|t| {
            t.links
                .iter()
                .filter(|l| !l.manual && (force || now - l.notes.checked > half))
                .map(|l| (l.notes.checked, t.id.clone(), l.id.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort_by_key(|(checked, _, _)| *checked);
    out.into_iter().map(|(_, t, l)| (t, l)).collect()
}

/// The newest slot at or before `now`: today's (or yesterday's) chosen hour, or 12 hours after it for twice a day.
/// `today_at_hour`: this morning's chosen hour on the phone's clock (ms; the 2 minutes past 0.1.0 used are added
/// here).
pub fn latest_slot(today_at_hour: i64, every_hours: i64, now: i64) -> i64 {
    let first = today_at_hour + 2 * 60_000;
    let step = if every_hours == 12 {
        12 * HOUR
    } else {
        24 * HOUR
    };
    let mut slot = first + 24 * HOUR;
    while slot > now {
        slot -= step;
    }
    slot
}

/// Whether the background check should run now: checks aren't "only when I ask", the newest slot came after the
/// last full check, and most of a period (all but two hours) has gone since it.
pub fn due_now(last_full: i64, every_hours: i64, slot: i64, now: i64) -> bool {
    every_hours > 0 && last_full < slot && now - last_full >= every_hours * HOUR - 2 * HOUR
}

/// Whether `hour` is quiet time from `from` until `to`, over midnight or not.
pub fn is_quiet(hour: i64, from: i64, to: i64) -> bool {
    if from == to {
        false
    } else if from < to {
        hour >= from && hour < to
    } else {
        hour >= from || hour < to
    }
}

/// What the person sees while a check runs ("Checking 3 of 9…").
pub fn progress(n: usize, of: usize) -> String {
    crate::words::fill("pt_checking_n", &[&(n + 1).to_string(), &of.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{link, quiet, thing};
    use crate::model::STOPPED;

    #[test]
    fn quiet_time() {
        assert!(is_quiet(22, 21, 7));
        assert!(is_quiet(3, 21, 7));
        assert!(!is_quiet(7, 21, 7));
        assert!(!is_quiet(12, 21, 7));
        assert!(is_quiet(13, 12, 14));
        assert!(!is_quiet(5, 5, 5));
    }

    #[test]
    fn the_longest_waiting_first_and_not_too_soon() {
        let now = 100 * HOUR;
        let mut a = link("a", &[]);
        a.notes.checked = now - 20 * HOUR;
        let mut b = link("b", &[]);
        b.notes.checked = now - 30 * HOUR;
        let mut c = link("c", &[]);
        c.notes.checked = now - HOUR;
        let mut typed = link("d", &[]);
        typed.manual = true;
        let t = thing(vec![a, b, c, typed], quiet());
        let due = due(std::slice::from_ref(&t), false, None, 24, now);
        assert_eq!(
            due.iter().map(|d| d.1.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(
            super::due(std::slice::from_ref(&t), true, None, 24, now).len(),
            3
        );
        let mut s = t.clone();
        s.archived = STOPPED.into();
        assert!(super::due(std::slice::from_ref(&s), true, None, 24, now).is_empty());
        assert_eq!(super::due(&[s], true, Some("t"), 24, now).len(), 3);
    }

    #[test]
    fn about_the_hour() {
        let seven = 1_000 * HOUR;
        // 8 am: today's slot; 6 am: yesterday's
        assert_eq!(latest_slot(seven, 24, seven + HOUR), seven + 120_000);
        assert_eq!(
            latest_slot(seven, 24, seven - HOUR),
            seven + 120_000 - 24 * HOUR
        );
        assert_eq!(
            latest_slot(seven, 12, seven + 13 * HOUR),
            seven + 120_000 + 12 * HOUR
        );
        let slot = seven + 120_000;
        assert!(due_now(slot - 24 * HOUR, 24, slot, seven + HOUR));
        assert!(!due_now(slot + 1, 24, slot, seven + HOUR));
        // checked by hand an hour ago: not again so soon
        assert!(!due_now(seven - HOUR, 24, slot, seven + HOUR));
        assert!(!due_now(0, 0, slot, seven));
        // a week: only once the week is nearly up
        assert!(!due_now(slot - 24 * HOUR, 168, slot, seven + HOUR));
        assert!(due_now(slot - 7 * 24 * HOUR, 168, slot, seven + HOUR));
        assert_eq!(progress(0, 9), "Checking 1 of 9…");
    }
}
