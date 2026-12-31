//! Tests of the zone a player flies in.
use super::open_zones::{Zones, numbers_of, place_in};
use super::passing;
use super::records::{DOORS, ZONE};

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
