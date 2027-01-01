//! When a thing that one PC alone has ends.
use super::lone::{Next, Seen, goes_to, next, next_of_zone};

/// A thing that was found in the look 2, and whose end was told behind the look `told`.
const fn seen(told: u32) -> Option<Seen> {
    Some(Seen { key: 7, since: 900, first: 2, told, tries: 0 })
}

/// One look is not enough: it may only have been late. The second one, behind a turn, has it end; when it is there after that
/// too, nothing helps.
#[test]
fn it_ends_behind_the_second_look() {
    assert_eq!(next(None, 2), Next::Turn);
    assert_eq!(next(seen(0), 4), Next::End);
    assert_eq!(next(seen(4), 6), Next::Nothing);
}

/// With three PCs one look finds it twice: that is no second look, and its end is told once.
#[test]
fn two_that_say_so_in_one_look_are_one() {
    assert_eq!(next(seen(0), 2), Next::Turn);
    assert_eq!(next(seen(4), 4), Next::Turn);
}

/// A zone that was found in the look 2, and whose end was told so often, behind the look `told` the last time.
const fn zone(told: u32, tries: u32) -> Option<Seen> {
    Some(Seen { key: 7, since: 900, first: 2, told, tries })
}

/// One its owner lacks ends at once, and once more when something was in it. After that nothing helps.
#[test]
fn a_zone_the_owner_lacks_ends_behind_the_first_look() {
    assert_eq!(next_of_zone(None, 2, false), Next::End);
    assert_eq!(next_of_zone(zone(2, 1), 4, false), Next::End);
    assert_eq!(next_of_zone(zone(4, 2), 6, false), Next::Nothing);
}

/// One the owner alone has is made on the others by the whole turn; it ends when they lack it behind that, too.
#[test]
fn a_zone_the_owner_alone_has_ends_behind_the_second_look() {
    assert_eq!(next_of_zone(None, 2, true), Next::Turn);
    assert_eq!(next_of_zone(zone(0, 0), 4, true), Next::End);
    assert_eq!(next_of_zone(zone(4, 1), 6, true), Next::End);
    assert_eq!(next_of_zone(zone(6, 2), 8, true), Next::Nothing);
}

/// With three PCs one look finds it twice, and its end is told once.
#[test]
fn a_zones_end_is_told_once_in_a_look() {
    assert_eq!(next_of_zone(zone(2, 1), 2, false), Next::Turn);
    assert_eq!(next_of_zone(zone(0, 0), 2, true), Next::Turn);
    assert_eq!(next_of_zone(zone(4, 2), 4, true), Next::Turn);
}

/// A ship in a zone that one PC has alone goes into the one its owner told, if that is another one and is here. Nothing was told of it,
/// or just that zone: it stays, and the zone with it.
#[test]
fn a_ship_goes_out_of_a_lone_zone_into_the_one_it_was_told_in() {
    let is_here = |zone: u64| zone != 0xdead;
    assert_eq!(goes_to(7, Some(9), is_here), Some(9));
    assert_eq!(goes_to(7, Some(7), is_here), None);
    assert_eq!(goes_to(7, Some(0xdead), is_here), None);
    assert_eq!(goes_to(7, None, is_here), None);
}
