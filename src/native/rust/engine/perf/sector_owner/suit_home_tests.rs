//! What the record of a player's way home says, and how often it is told.
use super::passing::names_at;
use super::records::{DOORS, SUIT_HOME};
use super::suit_home::{read_of, rests, says};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// It names the suit and the ship, not the player's slot, and one part does it.
#[test]
fn its_record_names_the_suit_and_the_ship_and_has_one_door() {
    assert_eq!(names_at(SUIT_HOME), Some(0b110));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&SUIT_HOME)).count(), 1);
}

/// Every player comes home in this way, player 1 too, by the dock and through a door.
#[test]
fn every_player_is_told_and_read_again() {
    for slot in 1..=PLAYERS_MAX as u32 {
        assert_eq!(read_of(says(slot, false)), Some((slot, false)));
        assert_eq!(read_of(says(slot, true)), Some((slot, true)));
    }
    assert_eq!(read_of(0), None);
    assert_eq!(read_of(says(PLAYERS_MAX as u32 + 1, false)), None);
}

/// X4 looks in every step until the player is aboard: that is one way home. A player who did not get in may try again, and
/// another suit is another way.
#[test]
fn one_way_home_is_told_once() {
    assert!(rests((7, 2_044), 7, 2_044));
    assert!(rests((7, 2_044), 7, 2_163));
    assert!(!rests((7, 2_044), 7, 2_164));
    assert!(!rests((7, 2_044), 8, 2_045));
    assert!(!rests((0, 0), 7, 2_044));
}
