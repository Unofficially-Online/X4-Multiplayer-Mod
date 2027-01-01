//! Which place of a slot a script hears of, by the numbers alone. That X4 gives the files' place when it is asked so, and that two
//! PCs hear the same, only a game shows.
use super::slot_places::{Stands, mark, stands};

/// A place with this point, turned nowhere.
fn at(x: f32, y: f32, z: f32) -> [f32; 16] {
    let mut place = [0.0; 16];
    place[..3].copy_from_slice(&[x, y, z]);
    [place[4], place[9], place[14]] = [1.0; 3];
    place
}

/// THE FAULT: a seat 0.7 m from where the files have it, for its chair was turned on one PC. It is heard of as built; what stands
/// there but for a last digit is the same, and a lift one floor up is really elsewhere.
#[test]
fn a_turned_chair_is_heard_of_as_built_and_a_lift_is_not() {
    let built = at(4.0, 1.25, -7.5);
    assert_eq!(stands(&built, &built), Stands::There);
    assert_eq!(stands(&at(4.000_1, 1.25, -7.5), &built), Stands::There);
    assert_eq!(stands(&at(4.5, 1.25, -7.0), &built), Stands::Turned);
    assert_eq!(stands(&at(4.0, 5.25, -7.5), &built), Stands::Away);
}

/// A place that is no number never counts as the files' one.
#[test]
fn what_is_no_number_is_away() {
    let built = at(4.0, 1.25, -7.5);
    assert_eq!(stands(&at(f32::NAN, 1.25, -7.5), &built), Stands::Away);
    assert_eq!(stands(&built, &at(4.0, f32::INFINITY, -7.5)), Stands::Away);
}

/// Another step, thing or place is another number; how the slot is turned is none.
#[test]
fn the_sum_goes_by_when_which_and_where() {
    let place = at(4.0, 1.25, -7.5);
    let own = mark(36_964, 0x1e, &place);
    let mut turned = place;
    turned[4] = -1.0;
    assert_eq!(own, mark(36_964, 0x1e, &turned));
    for other in
        [mark(36_973, 0x1e, &place), mark(36_964, 0x1f, &place), mark(36_964, 0x1e, &at(4.5, 1.25, -7.5))]
    {
        assert_ne!(own, other);
    }
}
