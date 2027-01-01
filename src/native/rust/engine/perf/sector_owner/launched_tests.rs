//! What the record of a drone says, and when it goes in front of others.
use super::launched::{Said, is_sent_out, read, step_of, tick_of};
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

/// THE FAULT (row 575): X4's collecting script sends its drones by an action nobody listened to, so they were told as new ships, and no
/// PC makes those. A new ship that follows one that has such a ship out is its drone. An escort of a new wing has a leader, too, but
/// that one has none of its kind out; and a drone that waits for its record is not told twice.
#[test]
fn a_drone_is_known_by_the_ship_that_has_it_out() {
    assert!(is_sent_out(true, false, || Some(1)));
    assert!(!is_sent_out(true, false, || Some(0)) && !is_sent_out(true, false, || None));
    assert!(!is_sent_out(true, true, || unreachable!()));
    assert!(!is_sent_out(false, false, || unreachable!()));
}

/// Where the record of a drone that fights has whom it follows and as what, that of one that fetches has its zone and who sits in it: it
/// follows its ship, and its code stays a code.
#[test]
fn a_record_says_a_role_or_who_sits_in_the_drone_and_where() {
    let code = u64::from_le_bytes(*b"TZQ-932\0");
    let fights = [0x11, 0x22, 0x33, 0x44, 0x55, code, 0, 7];
    assert_eq!(read(&fights), Said { leader: 0x44, role: 0x55, code, zone: 0, who: 0 });
    let fetches = [0x11, 0x22, 0x33, 0x9a72e, 0x66, code | 1 << 63, 0, 7];
    assert_eq!(read(&fetches), Said { leader: 0x11, role: 0, code, zone: 0x9a72e, who: 0x66 });
    let nobody = [0x11, 0x22, 0x33, 0, 0, 1 << 63, 0, 7];
    assert_eq!(read(&nobody), Said { leader: 0x11, ..Said::default() });
}
