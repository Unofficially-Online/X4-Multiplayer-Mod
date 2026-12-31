//! What the record of a drone says, and when it goes in front of others.
use super::launched::{step_of, tick_of};
use super::passing::names_at;
use super::records::{DOORS, LAUNCHED};
use super::{lacks, launched};

#[test]
fn a_drone_has_its_step_and_its_place_in_it() {
    let own = step_of(12_345, 7);
    assert_eq!(tick_of(own), 12_345);
    assert_eq!(own >> 32, 7);
    assert_ne!(step_of(12_345, 0), step_of(12_345, 1));
    assert_eq!(tick_of(step_of(0xffff_ffff, 3)), 0xffff_ffff);
}

/// What goes by others must name the ship, the drone and whom it follows, and nothing else.
#[test]
fn its_record_names_three_things_and_has_one_door() {
    assert_eq!(names_at(LAUNCHED), Some(0b1011));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&LAUNCHED)).count(), 1);
    // Marked as one that could not be done, it still says what it was about.
    let own = [0x2001, 0x3001, 0x47, 0x2001, 0x99, 0x31, 0, step_of(1_200, 2)];
    let marked = lacks::lacking(&own);
    assert!(lacks::is_lacking(&marked) && !lacks::is_lacking(&own));
    assert_eq!((marked[0], marked[1], marked[lacks::STEP]), (own[0], own[1], own[7]));
}

/// Nobody has sent anything out: no object is new, and none was told.
#[test]
fn without_a_drone_nothing_is_new() {
    assert!(!launched::is_new(0));
    assert!(!launched::has_told(0x8000_0000_0000_0001));
}
