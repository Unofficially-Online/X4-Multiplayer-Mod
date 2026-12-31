//! Tests of the order a script gets a radar's contacts in.
extern crate std;

use std::vec::Vec;

use super::in_order::{Contact, line_up, number_of, so_far};

/// The contacts with these keys, in the order X4 has them in; a thing is known by its key and its place.
fn list(keys: &[u64]) -> Vec<Contact> {
    keys.iter().enumerate().map(|(at, &key)| Contact { key, at, thing: key as usize * 0x100 + at }).collect()
}

/// The keys of `all` once they are in order.
fn lined_up(mut all: Vec<Contact>) -> Vec<u64> {
    line_up(&mut all);
    all.iter().map(|own| own.key).collect()
}

/// A drone from each PC's own list stands first on one PC and among the others on the other one: both scripts get one list.
#[test]
fn both_pcs_get_one_list() {
    let first = lined_up(list(&[0x8010, 0x800f, 0x800e, 0x8004, 0x5a]));
    let among = lined_up(list(&[0x800f, 0x800e, 0x8010, 0x8004, 0x5a]));
    assert_eq!(first, [0x8010, 0x800f, 0x800e, 0x8004, 0x5a]);
    assert_eq!(first, among);
}

/// Each thing goes with its key, and what has none stands behind the others as X4 had it.
#[test]
fn what_has_no_key_stays_behind() {
    let mut all = list(&[0, 7, 0, 9, 0]);
    line_up(&mut all);
    let things: Vec<_> = all.iter().map(|own| own.thing).collect();
    assert_eq!(things, [0x903, 0x701, 0, 2, 4]);
}

/// The number tells an order from another one, a list from a longer one, and nobody from one without a key.
#[test]
fn the_number_goes_by_the_order() {
    let number = |keys: &[u64]| number_of(&list(keys));
    assert_ne!(number(&[1, 2]), number(&[2, 1]));
    assert_ne!(number(&[1, 2]), number(&[1, 2, 0]));
    assert_ne!(number(&[]), number(&[0]));
    assert_eq!(number(&[3, 4]), number(&[3, 4]));
}

/// The time of one step is added up, and the next step begins at nothing.
#[test]
fn each_step_has_its_own_time() {
    assert_eq!(so_far((0, 0), 7, 40), 40);
    assert_eq!(so_far((7, 40), 7, 2), 42);
    assert_eq!(so_far((7, 42), 8, 5), 5);
}
