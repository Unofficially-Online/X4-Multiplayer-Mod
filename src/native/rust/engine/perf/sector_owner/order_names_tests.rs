//! What an order is called on each PC, and where a click finds it.
extern crate std;
use std::vec::Vec;

use super::numbers::OWN_FIRST;
use super::order_names::{HOLDS, Names, has_slot, place_in, with_slot};

/// A number of this PC's own list, given once.
fn own(at: u64) -> u64 {
    1 << 18 | (u64::from(OWN_FIRST) + at)
}

/// A shared number is its own name on every PC. One of a PC's own list is named with that PC's slot, but not by a PC that
/// has only a copy of the ship: there nobody knows it, until its owner's name for it was noted. A number that was given
/// again is another order.
#[test]
fn an_order_has_one_name_everywhere() {
    let names = Names::<8, 4>::new();
    assert_eq!(names.name_of(70, 0), Some(70));
    assert_eq!(names.name_of(own(3), 1), Some(with_slot(own(3), 1)));
    assert_eq!(names.name_of(own(3), 0), None);
    let theirs = with_slot(own(6), 2);
    names.note(own(3), theirs, 100);
    assert_eq!([0, 1].map(|slot| names.name_of(own(3), slot)), [Some(theirs); 2]);
    assert_eq!(names.name_of(own(3) + (1 << 18), 0), None);
    // An order all others share, which had to take a number of its own here.
    names.note(own(4), 71, 100);
    assert_eq!(names.name_of(own(4), 1), Some(71));
    assert_eq!([71, with_slot(own(0), 1), own(0)].map(has_slot), [false, true, false]);
    // What has no name, or its own, or no place, changes nothing.
    names.note(own(5), 0, 100);
    names.note(own(200), theirs, 100);
    names.note(72, 72, 100);
    assert_eq!([own(5), own(200)].map(|number| names.name_of(number, 0)), [None; 2]);
}

/// The second order of three was ordered away on another PC. Here the first one is over, or the list is another one: the click
/// finds the same order by its name, at its place here, and nothing when it is gone.
#[test]
fn a_click_finds_the_order_it_meant() {
    let names = Names::<8, 4>::new();
    let find = |all: &[u64], name: u64| place_in(&names, || all.iter().copied(), name, [1, 100]);
    assert_eq!(find(&[70, 71, 72], 71), 2);
    assert_eq!(find(&[71, 72], 71), 1);
    assert_eq!(find(&[72], 71), 0);
    assert_eq!(find(&[], 71), 0);
    // An order that only this PC knows, clicked on by another one.
    assert_eq!(find(&[70, own(3)], with_slot(own(3), 1)), 2);
    // The same number on the other PC is another order.
    assert_eq!(find(&[70, own(3)], with_slot(own(3), 2)), 0);
}

/// The ship crossed a border, or its sector changed hands, between the click and its step: there every PC gave the order a
/// new number, and knows for some time what it was called before. Behind a save nobody does.
#[test]
fn an_order_is_found_behind_a_hand_over() {
    let names = Names::<8, 4>::new();
    let before = with_slot(own(3), 2);
    names.note(500, before, 100);
    names.note(501, with_slot(own(3), 1), 100);
    let find = |step: u64| place_in(&names, || [70, 501, 500].into_iter(), before, [1, step]);
    assert_eq!([100, 100 + HOLDS, 101 + HOLDS].map(find), [3, 3, 0]);
    // The oldest make room.
    (0..4).for_each(|at| names.note(510 + at, with_slot(own(at), 1), 110));
    assert_eq!(find(110), 0);
    let all: Vec<u64> = (0..4).collect();
    let was = |step: u64| -> Vec<bool> {
        all.iter().map(|&at| names.was(510 + at, with_slot(own(at), 1), step)).collect()
    };
    assert_eq!(was(110), [true; 4]);
    names.begin_anew();
    assert_eq!(was(110), [false; 4]);
}
