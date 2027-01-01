//! Tests of the zone a player flies in.
use super::open_zones::{Zones, begins_anew, numbers_of, place_in};
use super::records::{DOORS, ZONE};
use super::{Decides, passing};

/// The record has one door, and names the zone alone.
#[test]
fn a_zone_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&ZONE)).count(), 1);
    assert_eq!(passing::names_at(ZONE), Some(1));
}

/// Where it lies comes to the others to the last bit.
#[test]
fn its_place_is_told_whole() {
    let at = [-104_705.25, -7_005.5, 79_624.125];
    let numbers = numbers_of(7, 23, at);
    assert_eq!([numbers[0], numbers[1]], [7, 23]);
    assert_eq!(place_in(&numbers), at);
}

/// THE FAULT (row 525): the PC that works the sector out had let the zone go, found it by its name all the same, and a player's ship
/// that was put into it came on the other PC alone. Where the sector is everybody's no PC makes one by itself.
#[test]
fn one_that_was_let_go_begins_anew() {
    let all = [Decides::Here, Decides::Elsewhere, Decides::Everyone];
    assert_eq!(all.map(|who| begins_anew(who, true)), [true, true, false]);
    assert_eq!(all.map(|who| begins_anew(who, false)), [false; 3]);
}

/// A zone told twice takes one place; with the hand-over those of that sector go, and no others.
#[test]
fn they_stay_until_their_sector_is_handed_over() {
    let zones = Zones::<2>::new();
    assert!(!zones.has(0));
    assert!(zones.add(7, 23) && zones.add(7, 23) && zones.add(8, 24));
    assert!(!zones.add(9, 24), "there is no room for a third one");
    assert!(zones.is_full(|_| false) && !zones.is_full(|sector| sector == 24));
    zones.end(|_, sector| sector == 23);
    assert!(!zones.has(7) && zones.has(8) && !zones.has(0) && !zones.is_full(|_| false));
    assert!(zones.add(9, 24));
}
