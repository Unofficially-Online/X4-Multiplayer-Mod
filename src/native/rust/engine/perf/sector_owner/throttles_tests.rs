//! Tests of the throttle that a player's PC tells.
use super::records::{DOORS, THROTTLE};
use super::throttles::{NOTHING, becomes, read_of, told_as};
use crate::players::slots::pilot_slots::Throttle;

/// A throttle the ship has followed.
fn open(wanted: f32) -> Throttle {
    Throttle { wanted, followed: wanted, stops: false }
}

/// gate45-f2: shut on the PC with the copy since the helm was taken, open on the player's: it is opened there.
#[test]
fn the_copy_gets_the_players_throttle() {
    assert_eq!(becomes(open(0.0), 2301, open(1.0), 2304), Some(open(1.0)));
    assert_eq!(becomes(open(0.0), 2304, open(1.0), 2304), Some(open(1.0)));
}

/// A key pressed behind the reading was done on every PC: what was read before it says nothing.
#[test]
fn nothing_is_put_against_the_players_hand() {
    assert_eq!(becomes(open(0.0), 2310, open(1.0), 2304), None);
}

/// Until the ship has followed where it was read, it follows by itself here.
#[test]
fn a_ship_that_follows_goes_on_by_itself() {
    let told = Throttle { wanted: 1.0, followed: 0.4, stops: false };
    assert_eq!(becomes(open(0.0), 1, told, 2), Some(Throttle { wanted: 1.0, followed: 0.0, stops: false }));
}

/// What is told comes out as it went in, and nothing told is nothing.
#[test]
fn it_is_told_whole() {
    let own = Throttle { wanted: -0.25, followed: 0.75, stops: true };
    assert_eq!(read_of(told_as(own, 3793)), Some((own, 3793)));
    assert_eq!(read_of(NOTHING), None);
    assert_eq!(read_of(told_as(open(f32::NAN), 5)), None);
}

/// One door does these records.
#[test]
fn its_records_have_one_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&THROTTLE)).count(), 1);
}
