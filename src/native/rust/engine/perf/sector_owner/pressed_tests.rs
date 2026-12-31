//! Cubes of pressed scrap. X4's own part runs in the game only.
use x4::Address;

use super::drops::{One, is_pressed, packed, unpacked};
use super::pressed::{is_enough, left, stays};
use super::takers::amount_in;

#[test]
fn a_cube_needs_its_scrap() {
    assert!(is_enough(1000, 1000, false) && is_enough(1400, 1000, false));
    assert!(!is_enough(999, 1000, false) && is_enough(999, 1000, true));
    assert!(!is_enough(0, 1000, true) && !is_enough(0, 0, false));
}

#[test]
fn what_came_meanwhile_stays_in_the_part() {
    assert_eq!(left(1000, 1000, 0), 0); // the owner's, and nothing came
    assert_eq!(left(1250, 1000, 0), 250); // some did
    assert_eq!(left(1400, 1400, 400), 400); // more than one cube
    assert_eq!(left(0, 1000, 0), 0); // another PC's
    assert_eq!(left(700, 1000, 0), 0); // which had some from before
    assert_eq!(left(1000, 1000, 1000), 1000); // none was made
}

#[test]
fn the_other_kind_of_scrap_stays_as_it_was() {
    let [one, other] = [0x7000_1230, 0x7000_1240].map(Address::new);
    let told = (one, 640);
    assert_eq!(stays((one, 640), told, 0), (one, 0));
    assert_eq!(stays((one, 700), told, 0), (one, 60));
    assert_eq!(stays((other, 90), told, 0), (other, 90)); // the ship has begun with a wreck of the other kind
}

#[test]
fn a_record_says_that_a_cube_is_pressed() {
    for amount in [1, 1000, u32::MAX] {
        for how in 0..8 {
            assert!(!is_pressed(packed(how, amount)));
        }
        let told = packed(8, amount);
        assert!(is_pressed(told));
        assert_eq!(unpacked(told), (amount, [0, 0], false));
    }
}

#[test]
fn a_part_keeps_an_amount_of_one_ware() {
    let mut list = One::new();
    let at = list.fill(Address::new(0x7000_1230), 640);
    assert_eq!(amount_in(at, Address::new(0x7000_1230)), 640);
    assert_eq!(amount_in(at, Address::new(0x7000_1240)), 0);
}
