//! What a test's line says of a gun and of what else moves on a ship.
use super::homeward::{AT_REST, IN_PLACE, NO_JOINTS};
use super::swivels::words;

/// A gun at rest that plays nothing is another one than a gun X4 has made no joints for, or whose joints are on their way.
#[test]
fn a_gun_says_how_it_stands() {
    let first = |joints, shown| words(joints, false, shown)[0] >> 12;
    assert_eq!(first(Some(IN_PLACE), None), 8 | 1);
    assert_eq!(first(Some(NO_JOINTS), None), 8 | 2 | 1);
    assert_eq!(first(Some(77), Some([0, 5, 6])), 8 | 4);
    assert_eq!(first(None, Some([0, 5, 6])), 0);
}

/// Another state is another first word; only when it began, or how the joints are, is in the second.
#[test]
fn what_began_later_is_in_the_second_word() {
    let own = words(Some(IN_PLACE), false, Some([1, 5, 6]));
    assert_eq!(own[0] >> 8 & 15, 1);
    assert_eq!(words(Some(IN_PLACE), true, Some([9, 5, 6]))[0] >> 8 & 15, 8 | 7);
    let later = words(Some(IN_PLACE), false, Some([1, 5, 7]));
    assert_eq!(own[0], later[0]);
    assert_ne!(own[1], later[1]);
    assert_ne!(own[0], words(Some(IN_PLACE), false, Some([1, 8, 6]))[0]);
    assert_ne!(words(Some(77), false, None)[1], words(Some(78), false, None)[1]);
    assert_eq!(words(Some(AT_REST), false, None), words(Some(IN_PLACE), false, None), "at rest is at rest");
}
