//! New ids, shaped as 0.1.0 made them (a random UUID, `8-4-4-4-12` hex), from the system's own random seed.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

static N: AtomicU64 = AtomicU64::new(0);

fn random() -> u64 {
    let mut h = RandomState::new().build_hasher();
    h.write_u64(N.fetch_add(1, Ordering::Relaxed));
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    h.write_u128(t);
    h.finish()
}

/// A new id: a version-4 UUID.
///
/// ```
/// let id = pricetracker::ids::new_id();
/// assert_eq!(id.len(), 36);
/// assert!(pricetracker::ids::is_id(&id));
/// ```
pub fn new_id() -> String {
    let (a, b) = (random(), random());
    let hi = (a & 0xFFFF_FFFF_FFFF_0FFF) | 0x4000;
    let lo = (b & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        hi >> 32,
        (hi >> 16) & 0xFFFF,
        hi & 0xFFFF,
        lo >> 48,
        lo & 0xFFFF_FFFF_FFFF
    )
}

/// Whether `s` is a thing's id as 0.1.0 accepts one: 1 to 64 letters, digits and dashes.
pub fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_differ_and_have_the_uuid_shape() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert_eq!(a.as_bytes()[14], b'4');
        assert!(is_id(&a));
        assert!(!is_id(""));
        assert!(!is_id("a.b"));
        assert!(!is_id(&"x".repeat(65)));
    }
}
