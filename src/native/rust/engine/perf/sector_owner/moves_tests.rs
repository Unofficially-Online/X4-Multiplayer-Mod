//! Which zone of the map a move across a border gets.
use super::moves::{is_alone, marked, more, nearest};

/// The next one, wherever it stands in the list.
#[test]
fn a_move_gets_the_next_zone() {
    let zones = [("far", 3, [9e4, 0.0, 0.0]), ("near", 9, [0.0, 50.0, -20.0]), ("other", 1, [0.0, 0.0, 4e3])];
    assert_eq!(nearest(zones.into_iter(), [10.0, 0.0, 0.0]), Some("near"));
    assert_eq!(nearest(zones.into_iter().rev(), [10.0, 0.0, 0.0]), Some("near"));
    assert_eq!(nearest(zones.into_iter(), [8e4, 0.0, 0.0]), Some("far"));
}

/// Two as near: the key says which, not the order in which this PC has them.
#[test]
fn of_two_as_near_every_pc_takes_the_same() {
    let zones = [("b", 7, [100.0, 0.0, 0.0]), ("a", 4, [-100.0, 0.0, 0.0])];
    assert_eq!(nearest(zones.into_iter(), [0.0; 3]), Some("a"));
    assert_eq!(nearest(zones.into_iter().rev(), [0.0; 3]), Some("a"));
}

/// No zone of the map: X4 makes one.
#[test]
fn a_sector_may_have_none() {
    assert_eq!(nearest(core::iter::empty::<((), u64, [f32; 3])>(), [0.0; 3]), None);
}

/// The sum tells another zone and another order.
#[test]
fn the_sum_is_of_these_zones_in_this_order() {
    let sum = |keys: [u64; 2]| keys.into_iter().fold(0, more);
    assert_ne!(sum([1, 2]), sum([2, 1]));
    assert_ne!(sum([1, 2]), sum([1, 3]));
    assert_eq!(sum([5, 6]), sum([5, 6]));
}

/// A script outside that hears an event of an owned sector moves its ship on every PC, the owner's too.
#[test]
fn an_open_script_says_whose_move_it_is() {
    assert!(!is_alone(true, false, true) && !is_alone(true, false, false));
    assert!(is_alone(true, true, true));
    assert!(is_alone(false, false, true) && !is_alone(false, false, false));
}

/// A place stands in the log so that one can read how far two are apart.
#[test]
fn a_place_is_named_in_steps_of_a_hundred_metres() {
    assert_eq!(marked([0.0; 3]), 0x8_0000_8_0000_8_0000);
    assert_eq!(marked([1_600.0, -100.0, 149.0]), 0x8_0010_7_ffff_8_0001);
}
