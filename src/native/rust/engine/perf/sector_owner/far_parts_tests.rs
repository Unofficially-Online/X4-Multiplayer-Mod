//! Tests of what a far ship's second body is made of anew.
extern crate std;

use std::vec::Vec;

use x4::Cell;

use super::far_parts::{loosen, parts_in, tie};
use super::part_order_tests::{SHIP, compound};

/// So many places, each with something in it.
fn places(many: usize) -> Vec<Cell<u64>> {
    (0..many).map(|_| Cell::new(77)).collect()
}

/// What each place has.
fn all(places: &[Cell<u64>]) -> Vec<u64> {
    places.iter().map(Cell::get).collect()
}

/// The things of a body with a part of each of these, in the order they are put in, with room for so many; what the parts are of
/// meanwhile, and behind `tie`.
fn loose(of: &[u64], room: usize) -> (Option<Vec<u64>>, Vec<u64>, Vec<u64>) {
    let own = compound(of);
    assert_eq!(parts_in(own), of.len() as u64);
    let (parts, things) = (places(8), places(room));
    let many = loosen(own, SHIP, &parts, &things);
    let now = || {
        let (parts, things) = (places(8), places(9));
        let is_any = loosen(own, SHIP, &parts, &things).is_some();
        all(&parts[..if is_any { of.len() } else { 0 }])
    };
    let meanwhile = now();
    if many.is_some() {
        tie(own, &parts[..of.len()]);
    }
    (many.map(|many| all(&things[..many])), meanwhile, now())
}

/// floors420-0591: the corvette had 29 parts of eleven things. Each thing is put in once, with all it has, the ship ahead of all.
/// Meanwhile no old part is of a thing, or X4 would take the new ones out with them; and what X4 puts nothing in for is as it was.
#[test]
fn each_thing_comes_once_and_the_old_parts_are_of_none() {
    for (of, want) in [
        (&[1, 1, 7, 7, 8, 7, 5][..], &[1, 7, 8, 5][..]),
        (&[7, 8, 1, 8, 1], &[1, 7, 8]),
        (&[7, 8], &[1, 7, 8]),
        (&[1, 1], &[1]),
    ] {
        assert_eq!(loose(of, 9), (Some(want.to_vec()), Vec::new(), of.to_vec()), "{of:?}");
    }
}

/// A part that is of no thing could not be put in again: such a body is left whole.
#[test]
fn a_body_with_a_part_of_no_thing_is_left() {
    assert_eq!(loose(&[1, 7, 0], 9).0, None);
}

/// With one place too few nothing is changed.
#[test]
fn without_room_nothing_is_changed() {
    let of = [1, 7, 8];
    assert_eq!(loose(&of, 3).0, Some(of.to_vec()));
    assert_eq!(
        loose(&of, 2),
        (None, of.to_vec(), Vec::new()),
        "the parts were of their things until the test asked again"
    );
    assert_eq!(loose(&[1; 9], 9).0, None, "more parts than places");
}
