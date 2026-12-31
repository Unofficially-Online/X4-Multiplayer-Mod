//! A store as X4 makes it, and who is in it.
use x4::Address;

use super::ahead::{empty, factions};

#[test]
fn an_empty_store_is_as_x4_makes_one() {
    let words = empty(0x1000, 0x77);
    let mut own = [0; 18];
    own[0] = 0x77;
    // Both lists stand for their own first and last.
    (own[2], own[6], own[10], own[14]) = (0x1010, 0x1010, 0x1050, 0x1050);
    assert_eq!(words, own);
}

/// The address of `words`.
fn at(words: &[usize]) -> usize {
    words.as_ptr() as usize
}

#[test]
fn a_store_says_whom_it_is_about() {
    let mut store = empty(0, 0);
    assert_eq!(factions(Address::new(at(&store))).map(|(_, count)| count), Some(0));
    // One, with two below it, and one below the second of these.
    let node = |below: [usize; 2], about: usize| [0, below[0], below[1], 0, about, 0];
    let last = node([0, 0], 4);
    let right = node([at(&last), 0], 3);
    let left = node([0, 0], 2);
    let top = node([at(&left), at(&right)], 1);
    store[11] = at(&top);
    let (about, count) = factions(Address::new(at(&store))).expect("a tree");
    assert_eq!(about[..count], [1, 2, 3, 4].map(Address::new));
    // A node that is its own child is no tree.
    let mut round = node([0, 0], 1);
    round[1] = at(&round);
    store[11] = at(&round);
    assert!(factions(Address::new(at(&store))).is_none());
}
