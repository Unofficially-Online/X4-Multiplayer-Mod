//! Tests of the number a station's prices hang on beside its holds.
use x4::Address;

use super::drops::One;
use super::insides::{in_one, latest, list_sum, set_sums};

/// Nothing is in a list that is not there. (What the wares are called X4 alone knows: the game reads those.)
#[test]
fn a_list_counts_with_whose_it_is() {
    assert_eq!(list_sum(7, Address::NULL), 0);
    let mut one = One::new();
    let list = one.fill(Address::NULL, 5);
    assert_ne!(list_sum(7, list), 0);
    assert_ne!(list_sum(7, list), list_sum(8, list), "whose it is counts");
}

/// A station has two sets, each with three places for a list, and any of them may be empty.
#[test]
fn a_station_has_sets_of_lists() {
    let mut one = One::new();
    let list = one.fill(Address::NULL, 5).value();
    let at = |set: &[usize; 4]| set.as_ptr().expose_provenance();
    let station = |sets: [usize; 2]| {
        let mut object = [0usize; 0x160];
        (object[0xaa8 / 8], object[0xab0 / 8]) = sets.into();
        set_sums(Address::new(object.as_ptr().expose_provenance()))
    };
    // What lies behind the three places of a set is none of its lists.
    let (empty, second) = ([0, 0, 0, 1], [0, list, 0, 1]);
    assert_eq!(station([0, 0]), [0; 2]);
    assert_eq!(station([at(&empty), 0]), [0; 2]);
    let [first, none] = station([at(&second), 0]);
    assert!(first != 0 && none == 0, "each set has a number of its own");
    let [none, other] = station([0, at(&second)]);
    assert!(none == 0 && other != first, "which set it is in counts");
    // The third list of the first set is not the second one of the other, as their places alone would have it.
    let third = [0, 0, list, 0];
    assert_ne!(station([at(&third), 0])[0], other);
}

/// The latest second of all lists, wherever it stands; none, 0. The words of a row have the first of four on top.
#[test]
fn the_latest_second_is_that_of_any_list() {
    let [mut one, mut other] = [One::new(), One::new()];
    let lists = [one.fill(Address::NULL, 36_645).value(), 0, other.fill(Address::NULL, 36_653).value()];
    let object = Address::new(lists.as_ptr().expose_provenance());
    assert_eq!(latest(object, &[0, 8, 0x10]), 36_653);
    assert_eq!([latest(object, &[0]), latest(object, &[8])], [36_645, 0]);
    assert_eq!(in_one([1, 2, 3, 4]), 0x0001_0002_0003_0004);
}
