//! The rooms of a search in one order: whatever order X4 had them in, with their places, and what is left as it was.
extern crate std;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{vec, vec::Vec};

use x4::Address;

use super::rooms::{Did, MOST, in_order};

/// The list the module sorts in is the frame thread's: one test at a time.
static ONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The key of a room of the tests: its number; one over 900 has none.
fn key(room: Address) -> Option<u64> {
    Some(room.value() as u64).filter(|&own| own <= 900)
}

/// What stands in the list afterwards, and what was done.
fn sorted(mut own: Vec<usize>, words: usize) -> (Vec<usize>, Option<Did>) {
    let first = own.as_mut_ptr().expose_provenance();
    let mut ends = [first, first + own.len() * size_of::<usize>()];
    let did = in_order(Address::new(ends.as_mut_ptr().expose_provenance()), words, key);
    (own, did)
}

/// THE FAULT: the bays of a ship stood in another order on each PC, and the same dice found another one.
#[test]
fn two_orders_become_one() {
    let _alone = alone();
    let (here, did) = sorted(vec![45, 29, 53, 76], 1);
    let (there, other) = sorted(vec![29, 45, 76, 53], 1);
    assert_eq!((&here, &there), (&vec![29, 45, 53, 76], &vec![29, 45, 53, 76]));
    let (did, other) = (did.expect("short"), other.expect("short"));
    assert_eq!((did.many, did.moved, did.nameless), (4, 2, 0));
    assert_eq!(did.sum, other.sum, "the same rooms");
    assert_ne!(did.own, other.own, "in another order");
}

#[test]
fn a_room_missing_on_one_pc_is_seen() {
    let _alone = alone();
    let [all, less] = [vec![29, 45, 53], vec![29, 53]].map(|own| sorted(own, 1).1.expect("short").sum);
    assert_ne!(all, less);
}

/// Each place goes with its room, and those of one room stay in the order of its plan.
#[test]
fn places_go_with_their_room() {
    let _alone = alone();
    let (own, did) = sorted(vec![45, 7, 29, 9, 45, 3, 29, 1], 2);
    assert_eq!(own, [29, 9, 29, 1, 45, 7, 45, 3]);
    assert_eq!(did.expect("short").many, 4);
}

#[test]
fn what_has_no_key_stands_behind_as_it_was() {
    let _alone = alone();
    let (own, did) = sorted(vec![990, 45, 950, 29], 1);
    assert_eq!(own, [29, 45, 990, 950]);
    assert_eq!(did.expect("short").nameless, 2);
}

#[test]
fn one_or_none_is_no_question() {
    let _alone = alone();
    assert_eq!(sorted(vec![], 1).1, Some(Did::default()));
    assert_eq!(sorted(vec![45, 7], 2), (vec![45, 7], Some(Did { many: 1, ..Did::default() })));
}

#[test]
fn too_many_stay_as_they_are() {
    let _alone = alone();
    let long: Vec<usize> = (0..=MOST).rev().collect();
    assert_eq!(sorted(long.clone(), 1), (long, None));
}
