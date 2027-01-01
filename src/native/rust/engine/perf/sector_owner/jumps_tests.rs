//! Tests of a player who is moved into a sector that has an owner. X4's event itself runs in the game only.
extern crate std;
use std::vec::Vec;

use super::jumps::{Jump, again, goes, slots_of, teller};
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
    let first = Jump { crossing: into(7), sector: 70, since: 100, slots: 1, asked: 0, moved: 0 };
    assert_eq!(again(first, Some(into(7)), 70), first, "a flight asks again");
    assert_eq!(again(first, Some(into(8)), 80), Jump { crossing: into(8), sector: 80, ..first });
    assert_eq!(again(first, None, 90), Jump::NONE, "it goes there now, and nothing waits");
}

/// Where a script put a ship is said by one PC: that of the lowest slot aboard that still plays. Its word counts for the put it was
/// told for, and not for a later one or another ship.
#[test]
fn one_word_says_where_a_script_put_a_ship() {
    assert_eq!([0b111, 0b110, 0b001].map(|there| teller(0b110, there)), [Some(2), Some(2), None]);
    assert_eq!(teller(0b110, 0b101), Some(3), "slot 2 has left");
    let put = Jump {
        crossing: Leaving::staying(0x99, 0),
        sector: 70,
        since: 100,
        slots: 1,
        asked: 120,
        moved: 120,
    };
    assert!(put.is_for(120, 0x99) && !put.is_for(100, 0x99) && !put.is_for(120, 0x98));
    assert!(!Jump { asked: 0, ..put }.is_for(0, 0x99), "its word is here");
}

/// THE FAULT (un-02993b-46-2): a player's ship at a gate was taken for one a script puts there anew in every step, no word about it
/// counted, and it stood there until the sector was quite open. A script's put comes once, or into another zone.
#[test]
fn a_ship_at_a_gate_is_put_there_by_no_script() {
    let mut crossing = Leaving::staying(0x99, 0);
    crossing.0[2] = 7;
    let first = Jump { crossing, sector: 70, since: 100, slots: 1, asked: 100, moved: 100 };
    assert!(first.passes(Some(7), 101), "the next step brings the same again");
    assert!(!first.passes(Some(7), 102), "a second put some steps later");
    assert!(!first.passes(Some(8), 101) && !first.passes(None, 101), "another zone, or one without a name");
    assert!(!Jump { moved: 0, ..first }.passes(Some(7), 1), "a flight's own ask");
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
