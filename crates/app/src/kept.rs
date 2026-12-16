//! What's kept, once for the whole process: the screens, the hourly check, the widget, a shared link and the
//! background jobs all share one copy behind a lock, so a change in one is never lost to another. Nothing calls the
//! store while holding the lock for longer than one change, and the network is never read while it's held.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use pricetracker_logic::keep::Kept;
use pricetracker_logic::phone::Phone;

static KEPT: OnceLock<Arc<Mutex<Kept>>> = OnceLock::new();

/// Where it's kept: `files/rust` (beside 0.1.0's files, which stay untouched), or a folder of its own on a computer.
fn dir_of(files: Option<&Path>) -> PathBuf {
    match files {
        Some(f) => f.to_path_buf(),
        None => std::env::temp_dir().join("plenty-price-tracker-computer"),
    }
}

/// The process's copy of what's kept, opened (and taken over from 0.1.0) the first time.
pub fn kept(phone: &dyn Phone) -> Arc<Mutex<Kept>> {
    KEPT.get_or_init(|| {
        let dir = dir_of(phone.data_dir().as_deref());
        let mut k = match Kept::open(&dir) {
            Ok(k) => k,
            Err(_) => match Kept::open(&dir.with_extension("spare")) {
                // a store that can't be opened (a full phone): a fresh one beside it, the old one left alone
                Ok(k) => k,
                Err(_) => {
                    phone.log("kept: nothing could be opened");
                    std::process::abort();
                }
            },
        };
        if let Err(p) = pricetracker_logic::takeover::run(&mut k, phone) {
            phone.log(&format!("takeover: stopped ({} words)", p.0.len()));
        }
        k.tidy(phone.now());
        Arc::new(Mutex::new(k))
    })
    .clone()
}

/// Locks it (a lock poisoned by a crash elsewhere is still used: what's in it is whole).
pub fn lock(k: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static HOOKED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// The open screen's way of showing what a hook changed (set by `run`).
pub fn on_hooked(f: Box<dyn Fn()>) {
    HOOKED.with(|h| *h.borrow_mut() = Some(f));
}

/// Something changed away from the screen: show it again, if the app is open.
pub fn refresh_ui() {
    let _ = slint::invoke_from_event_loop(|| {
        HOOKED.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    });
}

/// Keeps `Arc` in use for the hooks.
pub type Shared = Arc<Mutex<Kept>>;
