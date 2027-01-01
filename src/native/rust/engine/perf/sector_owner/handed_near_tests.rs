//! Who tells how near somebody is in the moment a sector changes hands (`handed_near`).
use super::Decides;
use super::handed_near::Moment;

/// It is one sector's and one step's, and no place without a sector is in it.
#[test]
fn a_moment_is_one_sectors() {
    let own = Moment { sector: 0xb8469, slot: 1, step: 12_804 };
    assert!(own.is_of(0xb8469, 12_804));
    assert!(!own.is_of(0xb8469, 12_805) && !own.is_of(0x67517, 12_804));
    assert!(!Moment { sector: 0, slot: 0, step: 0 }.is_of(0, 0));
}

/// THE FAULT (fight503-0595w1-pairs, 12,804): PC 2's scripts heard of the wreck in the sector of player 1 for themselves. Its owner
/// tells, the others hear nothing of their own; where it opens nobody tells.
#[test]
fn who_had_the_sector_tells() {
    let own = Moment { sector: 0xb8469, slot: 1, step: 12_804 };
    assert_eq!(own.teller(1), Some(Decides::Here));
    assert_eq!(own.teller(2), Some(Decides::Elsewhere));
    assert_eq!(Moment { slot: 0, ..own }.teller(1), None);
}
