//! The tests of `everybodys`.
use core::sync::atomic::AtomicUsize;

use super::everybodys::is_nobodys;

/// A ship counts in a sector without an owner alone: not in one that has one, and not between two sectors.
#[test]
fn whose_ships_count() {
    let owned = [0x1000, 0x1040, 0x2000].map(AtomicUsize::new);
    assert_eq!([0x1000, 0x1040, 0x2000, 0].map(|own| is_nobodys(&owned, own)), [false; 4]);
    assert_eq!([0x0fc0, 0x1080, 0x3000].map(|own| is_nobodys(&owned, own)), [true; 3]);
    assert!(is_nobodys(&[], 0x1000) && !is_nobodys(&[], 0));
}
