//! Where a new ship of a job comes out in a sector with an owner.
use super::job_places::{takes_its_own, without_dock, zone_over};

/// X4 would note the zone the ship is in only when its notes say nothing better.
#[test]
fn a_ship_without_a_zone_gets_the_one_of_the_map() {
    assert!(takes_its_own(false, None, 7) && takes_its_own(false, Some(7), 7));
}

/// A zone or a leader is noted, or another sector: X4 goes by that, which every PC has alike.
#[test]
fn what_is_noted_stays() {
    assert!(!takes_its_own(true, None, 7) && !takes_its_own(true, Some(7), 7));
    assert!(!takes_its_own(false, Some(8), 7));
}

/// A wingman of a leader who is at a station comes to the leader; any other ship comes out at once, and X4 turns the same
/// dice for it on every PC, however often it was asked before.
#[test]
fn no_ship_waits_for_a_dock() {
    assert_eq!((without_dock(true), without_dock(false)), (None, Some(1)));
}

/// A leader hangs on a highway (3) or on another zone (4), in the sector 9; or on a ship (7) that is docked at a station (8) in
/// a zone. What counts is the first zone above what was told; a sector told for a zone that is gone has none above.
#[test]
fn the_zone_of_a_leader_is_the_one_told() {
    let up = |own: u32| [(3, 9), (4, 9), (7, 8), (8, 4)].iter().find(|link| link.0 == own).map(|link| link.1);
    let is_zone = |own: u32| own == 3 || own == 4;
    for (told, zone) in
        [(Some(3), Some(3)), (Some(4), Some(4)), (Some(7), Some(4)), (Some(9), None), (None, None)]
    {
        assert_eq!(zone_over(told, up, is_zone), zone);
    }
}
