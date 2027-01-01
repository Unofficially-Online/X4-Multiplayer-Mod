//! How the bodies of a guided missile stand, in one word.
use super::missile_bodies::{all, is_close, pair};

/// 1 is there, 4 asleep: a body that is not there does not sleep.
#[test]
fn a_missile_without_a_body_is_bare_and_does_not_sleep() {
    assert_eq!(all([0; 3]), (0, true, false));
    assert_eq!(all([4, 0, 0]), (4, true, false));
    assert_eq!(all([9, 9, 0]), (0x9_0009, false, false));
    assert_eq!(all([9, 13, 0]), (0xd_0009, false, true));
}

/// The first number is the low half.
#[test]
fn two_numbers_go_into_one_word() {
    assert_eq!(pair(0x3f80_0000, 1), 0x1_3f80_0000);
}

/// The torpedo of row 483 was 53 m from the middle of the burst.
#[test]
fn what_is_within_300_metres_is_close() {
    assert!(is_close([0.0; 3], None, [53.0, 0.0, 0.0]) && is_close([100.0; 3], None, [100.0, 100.0, 400.0]));
    assert!(!is_close([0.0; 3], None, [200.0, 200.0, 200.0]));
}

/// A burst 1,000 m from the middle of a big ship is found beside it, whichever way the ship is turned, and not 2 km away.
#[test]
fn a_burst_on_a_ship_is_looked_for_round_the_ship() {
    let ship = Some([9_000.0, 0.0, 0.0]);
    assert!(is_close([0.0, 0.0, 1_000.0], ship, [10_000.0, 0.0, 0.0]));
    assert!(is_close([0.0, 0.0, 1_000.0], ship, [9_000.0, 1_050.0, 0.0]));
    assert!(!is_close([0.0, 0.0, 1_000.0], ship, [11_000.0, 0.0, 0.0]));
}
