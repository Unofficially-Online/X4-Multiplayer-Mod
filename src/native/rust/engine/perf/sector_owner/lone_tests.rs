//! When a thing that one PC alone has ends.
use super::lone::{Next, Seen, next, next_of_zone};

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
