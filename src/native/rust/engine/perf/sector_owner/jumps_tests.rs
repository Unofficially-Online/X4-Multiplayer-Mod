//! Tests of a player who is moved into a sector that has an owner. X4's event itself runs in the game only.
extern crate std;
use std::vec::Vec;

use super::jumps::{Jump, again, goes, slots_of};
use super::leave::Leaving;

/// THE FAULT (s73-busy and s76-busy, step 3,242): a script's warp put a player into an owned sector at once, and two steps
/// later the PCs were apart. Who waits goes in the first step in which nobody owns the sector.
#[test]
fn a_jump_waits_until_nobody_owns_the_sector() {
    assert!(!goes(0, false, 50), "nobody waits");
    let first = (100..200).find(|&tick| goes(100, tick < 170, tick));
    assert_eq!(first, Some(170));
}

/// Moved once more while it waits, a ship ends where X4 would have it end: at the last place (pipe-events' reading: at the first
/// one before).
#[test]
fn a_ship_that_is_moved_twice_ends_at_the_last_place() {
    let into = |target: u64| {
        let mut crossing = Leaving::NOTHING;
        crossing.0[2] = target as u32;
        crossing
    };
    assert_eq!(into(7).target(), 7);
    let first = Jump { crossing: into(7), sector: 70, since: 100, slots: 1 };
    assert_eq!(again(first, Some(into(7)), 70), first, "a flight asks again");
    assert_eq!(again(first, Some(into(8)), 80), Jump { crossing: into(8), sector: 80, ..first });
    assert_eq!(again(first, None, 90), Jump::NONE, "it goes there now, and nothing waits");
}

/// A sector that is never handed over does not keep a player for ever.
#[test]
fn a_jump_waits_for_half_a_minute_at_most() {
    assert_eq!((100..2_000).find(|&tick| goes(100, true, tick)), Some(701));
}

/// Everybody aboard arrives.
#[test]
fn all_aboard_wait_together() {
    assert_eq!(slots_of(0b1000_0101).collect::<Vec<_>>(), [1, 3, 8]);
    assert_eq!(slots_of(0).count(), 0);
}
