//! Tests of what a ship hangs on for a script from outside.
use super::hangs::{CONTROLLABLE, DEFENSIBLE, ROOM, SHIP, climb, covers, is_beyond_ships};

/// Ship 1 is in dock 11 of ship 2, which is in dock 12 of ship 3; ship 3 hangs on zone 20.
fn parent(own: u32) -> u32 {
    match own {
        1 => 11,
        2 => 12,
        3 => 20,
        _ => 0,
    }
}

/// The ship a dock is on.
fn over(own: u32) -> Option<u32> {
    match own {
        11 => Some(2),
        12 => Some(3),
        _ => None,
    }
}

/// A question for the dock ends at the first link; one for the zone goes on to what the outermost ship hangs on.
#[test]
fn the_zone_is_that_of_the_outermost_ship() {
    assert_eq!((climb(1, false, parent, over), climb(1, true, parent, over)), (11, 20));
    assert_eq!((climb(3, false, parent, over), climb(3, true, parent, over)), (20, 20));
}

/// What was told of a ship on the way counts, not what it hangs on here: ship 2 was told in zone 21, or ship 1 itself.
#[test]
fn each_ship_on_the_way_hangs_where_it_was_told() {
    let second = |own| if own == 2 { 21 } else { parent(own) };
    assert_eq!((climb(1, true, second, over), climb(1, false, second, over)), (21, 11));
    let first = |own| if own == 1 { 22 } else { parent(own) };
    assert_eq!((climb(1, true, first, over), climb(1, false, first, over)), (22, 22));
}

/// How far a ship is X4 works out from what it hangs on; from hull to hull it reads more of the ship than a stand-in has.
#[test]
fn a_distance_begins_at_what_a_ship_hangs_on() {
    assert!(covers(0x131) && !covers(0x53));
}

/// A ship in a ship's dock is in that ship, but the station and its module are where the outermost ship is.
#[test]
fn a_station_is_beyond_every_ship() {
    assert!([0x56e, 0x4d0, 0x3a3].into_iter().all(|own| covers(own) && is_beyond_ships(own)));
    let near = [CONTROLLABLE, DEFENSIBLE, SHIP, ROOM, 0xde, 0x132, 0x3cd, 0x3f3];
    assert!(near.into_iter().all(|own| covers(own) && !is_beyond_ships(own)));
}

/// Ships that hang on one another do not keep it busy for ever.
#[test]
fn a_ring_of_ships_ends() {
    assert_eq!(climb(1, true, |own| own, Some), 1);
}
