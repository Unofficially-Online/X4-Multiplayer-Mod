//! Tests of the climb from a ship that was told to hang elsewhere than here.
use x4::Address;

use super::climbs::{Climb, climb, first_above, goes_as_told, hung_on, kind_of, seen_on, ship_on_way};

/// The zones 1 and 2 are in the sector 10, that in the cluster 20.
fn is_above(space: u32) -> impl Fn(u32) -> bool {
    move |own| space == own || (space == 10 && own < 10) || (space == 20 && own < 20)
}

/// To the sector, or to anything above it, the climb begins at what was told.
#[test]
fn a_climb_begins_at_what_was_told() {
    for space in [10, 20] {
        assert_eq!(climb(1, 2, is_above(space)), Climb::Told);
        assert_eq!(climb(2, 2, is_above(space)), Climb::Same);
    }
}

/// The zone the ship is in here is not above what was told: X4 would never come to it. In the zone it was told to be in it
/// arrives, on every PC.
#[test]
fn a_climb_to_a_zone_only_goes_where_the_zone_is() {
    assert_eq!(climb(1, 2, is_above(2)), Climb::Here);
    assert_eq!(climb(1, 2, is_above(1)), Climb::Told);
    assert_eq!(climb(1, 2, is_above(3)), Climb::Told);
}

/// Somebody is where they were told to be, but for a space only the way from here comes to.
#[test]
fn a_climb_from_somebody_begins_where_they_were_told_to_be() {
    assert!(goes_as_told(is_above(10), 1, 2) && goes_as_told(is_above(2), 1, 2));
    assert!(goes_as_told(is_above(3), 1, 2));
    assert!(!goes_as_told(is_above(1), 1, 2));
}

/// Nine calls ask for a distance, then seven for a place, four for a common space, one is a script's word for that, the last one
/// asks how a ship lies to its bay: each comes to its own function.
#[test]
fn each_call_is_of_its_kind() {
    let kinds: [usize; 22] = core::array::from_fn(kind_of);
    assert_eq!(kinds, [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 3, 4]);
}

/// A place a ship sees counts from what the ship was told to hang on, on every PC: where it hangs on that here X4 needs no
/// stand-in, on a highway it does everywhere, and what is on board of it goes X4's way on all.
#[test]
fn a_ship_sees_from_where_it_was_told_to_be() {
    assert_eq!([seen_on(1, &2, None, false), seen_on(1, &1, None, false)], [Some(1), None]);
    assert_eq!([seen_on(1, &2, Some(9), false), seen_on(1, &1, Some(9), false)], [Some(9); 2]);
    assert_eq!([seen_on(1, &2, None, true), seen_on(1, &1, Some(9), true)], [None; 2]);
}

/// What each thing hangs on: somebody (5) in a room (4) of the ship 3, somebody else (7) in the ship 6, which lies in the
/// ship 3, and that one in the zone `zone`; both zones are in the sector 10.
fn over(zone: u32) -> impl Fn(u32) -> Option<u32> {
    move |own| match own {
        5 => Some(4),
        4 | 6 => Some(3),
        7 => Some(6),
        3 => Some(zone),
        1 | 2 => Some(10),
        _ => None,
    }
}

/// The first space of two things is what X4 would say if all hung where it was told: of somebody on board and that ship it is
/// the zone, of two in ships one in the other the outer ship, and there is none above the last one.
#[test]
fn a_common_space_is_the_first_one() {
    for zone in [1, 2] {
        assert_eq!(first_above(5, 3, over(zone)), Some(zone));
        assert_eq!(first_above(3, 5, over(zone)), Some(zone));
        assert_eq!(first_above(7, 4, over(zone)), Some(3));
        assert_eq!(first_above(7, 6, over(zone)), Some(3));
        assert_eq!(first_above(5, 1, over(zone)), Some(10));
        assert_eq!(first_above(5, 10, over(zone)), None);
    }
}

/// On the way up to its zone or the sector the climb of somebody on board is cut at each ship, of the ship itself at
/// none. To a ship or a room it goes in one, and so it does to a zone that is not above what was told.
#[test]
fn a_climb_is_cut_at_each_ship() {
    let next = |own, space| ship_on_way(own, space, over(1), |own| [3, 6].contains(&own));
    for space in [1, 10] {
        assert_eq!([next(5, space), next(4, space), next(6, space)], [Some(3); 3]);
        assert_eq!([next(7, space), next(3, space), next(1, space)], [Some(6), None, None]);
    }
    assert_eq!([next(5, 3), next(5, 4), next(6, 3), next(3, 5), next(5, 2)], [None; 5]);
    assert_eq!(next(7, 3), Some(6));
}

/// The ship 6 was told to lie in the ship 3 in zone 1; here it flies in zone 1 by itself, and the ship 3 is in zone 2
/// already. To the ship 3 it goes as told; asked for zone 1 it would go X4's way, with its place in the dock added to
/// that of the zone.
#[test]
fn the_first_leg_goes_to_the_ship() {
    let here = |own| if own == 6 { Some(1) } else { over(2)(own) };
    let is_above = |space| move |at| core::iter::successors(Some(at), |&at| here(at)).any(|at| at == space);
    assert_eq!(climb(3, 1, is_above(3)), Climb::Told);
    assert_eq!(climb(3, 1, is_above(1)), Climb::Here);
}

/// The stand-in for two objects' common space is only a link to it.
#[test]
fn a_link_leads_to_the_space() {
    let own = [0x5000, 0x6000].map(|space| hung_on(Address::new(space)));
    let up = own.map(|at| Address::new(at + 0x70).load_plain::<usize>());
    assert_eq!((up, own[0] == own[1]), ([0x5000, 0x6000], false));
}
