//! How a zone's tree of places is gone through and a ship's list gets empty, with a tree and a list of our own.
extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::spaces::{ABOVE, BEFORE, BEHIND, COUNT, FIRST, NUMBER, WHOSE, clear, each, empty};

/// Words of a place.
const PLACE: usize = 6;

/// A tree as X4 keeps it. The first of `words` is the tree's own place, the others lie behind it.
struct Tree(Box<[u64; 6 * PLACE]>);

impl Tree {
    /// The word `at` of the place `place`.
    fn word(&mut self, place: usize, at: usize) -> &mut u64 {
        &mut self.0[place * PLACE + at / 8]
    }

    /// Where the place `place` lies.
    fn at(&self, place: usize) -> Address {
        Address::new(self.0[place * PLACE..].as_ptr() as usize)
    }

    /// `child` hangs below `place`.
    fn hang(&mut self, place: usize, side: usize, child: usize) {
        let (own, below) = (self.at(place).value() as u64, self.at(child).value() as u64);
        *self.word(place, side) = below;
        *self.word(child, ABOVE) = own;
    }

    /// Five places: 3 is the root, 1 with 2 behind it before it, 5 with 4 before it behind it. Ship 7 has the first three.
    fn new() -> Self {
        let mut own = Self(Box::new([0; 6 * PLACE]));
        for (place, side, child) in
            [(0, BEFORE, 3), (3, BEFORE, 1), (1, BEHIND, 2), (3, BEHIND, 5), (5, BEFORE, 4)]
        {
            own.hang(place, side, child);
        }
        for (place, ship, number) in [(1, 7, 0), (2, 7, 1), (3, 7, 4), (4, 9, 0), (5, 11, 2)] {
            *own.word(place, WHOSE) = ship;
            *own.word(place, NUMBER) = number;
        }
        *own.word(0, FIRST) = own.at(1).value() as u64;
        *own.word(0, COUNT) = 5;
        own
    }
}

/// Every place of a tree once, in X4's order.
#[test]
fn every_place_is_found() {
    const { assert!(FIRST == 0x20 && COUNT == 0x28 && WHOSE == FIRST && NUMBER == COUNT) };
    let tree = Tree::new();
    let mut all = Vec::new();
    each(tree.at(0), |ship, number| all.push((ship, number)));
    assert_eq!(all, [(7, 0), (7, 1), (7, 4), (9, 0), (11, 2)]);
}

/// One that is taken out while the tree is gone through: the next one is known already. An empty tree has none.
#[test]
fn a_place_may_go_meanwhile() {
    let mut tree = Tree::new();
    let (root, first, second, third) = (tree.at(0), tree.at(1), tree.at(2), tree.at(3));
    let mut all = Vec::new();
    each(root, |ship, number| {
        if all.is_empty() {
            third.offset(BEFORE).store_plain(second); // as X4 does it: what hung below goes in its place
            second.offset(ABOVE).store_plain(third);
            first.offset(BEHIND).store_plain(Address::NULL);
            first.offset(ABOVE).store_plain(Address::NULL);
        }
        all.push((ship, number));
    });
    assert_eq!(all.len(), 5);
    *tree.word(0, FIRST) = root.value() as u64;
    *tree.word(0, COUNT) = 0;
    each(root, |_, _| panic!("there is none"));
}

/// A ship's list: every zone in it with its number, and then none; a place is made free only for its own zone.
#[test]
fn a_list_gets_empty() {
    let zones = vec![0x51u64, 0, 0x52];
    let first = zones.as_ptr() as u64;
    let list = [first, first + 24, first + 24];
    let at = Address::new(list.as_ptr() as usize);
    clear(at, 0, 0x52);
    clear(at, 3, 0x51);
    let mut all = Vec::new();
    empty(at, |zone, number| all.push((zone, number)));
    assert_eq!(all, [(0x51, 0), (0x52, 2)]);
    assert_eq!(at.offset(8).load_plain::<u64>(), first);
    empty(at, |_, _| panic!("it is empty"));
    at.offset(8).store_plain(first + 24);
    clear(at, 2, 0x52);
    all.clear();
    empty(at, |zone, number| all.push((zone, number)));
    assert_eq!(all, [(0x51, 0)]);
}
