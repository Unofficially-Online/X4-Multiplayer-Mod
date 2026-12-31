//! A ship that lies in a dock has it promised as its owner told.
use super::ties::{Fate, fate, mark};

/// THE FAULT: the ship lies in the dock on both PCs, and its owner alone has it promised.
#[test]
fn a_missing_tie_is_seen_and_one_that_is_there_stays() {
    assert_eq!(fate(0x84bf3, Some(0x84bf3), 0), Fate::Missing);
    assert_eq!(fate(0x84bf3, Some(0x84bf3), 0x84bf3), Fate::Right);
}

/// X4 itself has ships in docks without a promise: they get none.
#[test]
fn a_ship_its_owner_has_no_tie_for_gets_none() {
    assert_eq!(fate(0x84bf3, Some(0), 0), Fate::Right);
    assert_eq!(
        fate(0x84bf3, Some(0x84c00), 0),
        Fate::Right,
        "another dock than it lies in: not ours to make"
    );
}

/// What is otherwise than told is counted and left alone, and so is a ship nothing is told of.
#[test]
fn another_tie_is_no_missing_one() {
    assert_eq!(fate(0x84bf3, Some(0), 0x84bf3), Fate::Other);
    assert_eq!(fate(0x84bf3, Some(0x84bf3), 0x84c00), Fate::Other);
    assert_eq!(fate(0x84bf3, Some(0x84c00), 0x84c00), Fate::Right);
    assert_eq!(fate(0x84bf3, None, 0), Fate::Untold);
    assert_eq!(fate(0x84bf3, None, 0x84bf3), Fate::Untold);
}

/// The number says which ship, which dock and whether it has it, in any order of the ships.
#[test]
fn the_number_tells_who_has_a_dock() {
    let (one, two) = (mark(7_787, 1, 2, true), mark(7_787, 3, 4, true));
    assert_eq!(one.wrapping_add(two), two.wrapping_add(one));
    assert_ne!(one, mark(7_787, 1, 2, false));
    assert_ne!(one, mark(7_788, 1, 2, true));
    assert_ne!(mark(7_787, 1, 4, true).wrapping_add(mark(7_787, 3, 2, true)), one.wrapping_add(two));
}
