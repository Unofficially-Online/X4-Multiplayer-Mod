//! Tests of what a ship raised and nobody is to hear.
extern crate std;

use core::cell::RefCell;
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::hushed::{STANDS_THERE, forget_ways, hush, last_of, waiting_for};

/// A source of events whose map says that `count` wait.
fn source(map: &[u64; 6]) -> [usize; 5] {
    [0, 0, 0, 0, map.as_ptr() as usize]
}

/// Every kind is asked for once, and what is gone is counted.
#[test]
fn what_waits_is_forgotten_and_counted() {
    let map = [0, 0, 0, 0, 0, 5u64];
    let own = source(&map);
    let asked = RefCell::new(Vec::new());
    let gone = hush(Address::new(own.as_ptr() as usize), &[0x15, 0xae], |at, kind| {
        asked.borrow_mut().push(kind);
        let size = at.offset(0x20).load_plain::<Address>().offset(0x28);
        size.store_plain::<u64>(size.load_plain::<u64>() - u64::from(kind == 0xae));
    });
    assert_eq!((gone, asked.into_inner()), (1, vec![0x15, 0xae]));
}

/// Where nothing waits, or never did, X4 is asked all the same, as on the PC where something does; nothing is counted.
#[test]
fn nothing_waits() {
    let map = [0u64; 6];
    for own in [source(&map), [0; 5]] {
        let asked = RefCell::new(0);
        assert_eq!(hush(Address::new(own.as_ptr() as usize), &[0x15], |_, _| *asked.borrow_mut() += 1), 0);
        assert_eq!(asked.into_inner(), 1);
    }
}

/// A node of X4's list: next, the one before, the ship, what it is told.
fn link(nodes: &mut [[usize; 4]]) -> [usize; 2] {
    let at = |i: usize| nodes.as_ptr() as usize + i * size_of::<[usize; 4]>();
    let (count, places) = (nodes.len(), (0..nodes.len()).map(at).collect::<Vec<_>>());
    for (i, node) in nodes.iter_mut().enumerate() {
        node[0] = places[(i + 1) % count];
        node[1] = places[(i + count - 1) % count];
    }
    [places[0], count - 1]
}

/// Only what came behind the mark goes, and only what is for one of the ships.
#[test]
fn what_ended_scripts_told_an_autopilot_is_forgotten() {
    // the end, one from before for the ship 7, then a script's end: two for 7, one for 8
    let mut nodes = [[0, 0, 0, 0], [0, 0, 7, 1], [0, 0, 7, 2], [0, 0, 8, 3], [0, 0, 7, 4]];
    let list = link(&mut nodes);
    let list = Address::new(list.as_ptr() as usize);
    assert_eq!(last_of(list).value(), &raw const nodes[4] as usize);
    let mark = Address::new(&raw const nodes[1] as usize);
    assert_eq!(forget_ways(list, mark, |ship| ship == 7), 2);
    assert_eq!(nodes.map(|node| (node[2], node[3])), [(0, 0), (7, 1), (0, 2), (8, 3), (0, 4)]);
    assert_eq!(forget_ways(list, mark, |ship| ship == 7), 0, "they are gone already");
}

/// An empty list: the mark is its end, and what comes then is found all the same.
#[test]
fn an_empty_list_has_a_mark_too() {
    let mut alone = [[0usize; 4]];
    let list = link(&mut alone);
    let at = Address::new(list.as_ptr() as usize);
    let mark = last_of(at);
    assert_eq!(mark.value(), list[0]);
    assert_eq!(forget_ways(at, mark, |_| true), 0);
    let mut nodes = [[0, 0, 0, 0], [0, 0, 7, 1]];
    let list = link(&mut nodes);
    assert_eq!(forget_ways(Address::new(list.as_ptr() as usize), Address::new(list[0]), |ship| ship == 7), 1);
    assert_eq!(forget_ways(Address::new(list.as_ptr() as usize), Address::NULL, |_| true), 0);
}

/// THE FAULT: at a hand-over one PC's list had other orders than the others', and X4 carried them out one step later. The sum
/// says so, by ship and class, in whatever order they stand; what names no ship any longer, or one elsewhere, is no part.
#[test]
fn what_waits_for_the_ships_of_a_sector_has_one_sum() {
    let sum = |waits: &[[usize; 2]]| {
        let mut nodes = vec![[0usize; 4]];
        nodes.extend(waits.iter().map(|&[ship, order]| [0, 0, ship, order]));
        let list = link(&mut nodes);
        let key = |ship: u64| Some(ship * 16).filter(|_| ship != 9);
        waiting_for(Address::new(list.as_ptr() as usize), key, |order| order.value() as u64)
    };
    let both = sum(&[[7, 1], [8, 2]]);
    assert_eq!(both[0], 2);
    assert_eq!(sum(&[[8, 2], [0, 5], [9, 1], [7, 1]]), both);
    assert_ne!(sum(&[[7, 2], [8, 1]])[1], both[1], "each ship its own order");
    assert_ne!(sum(&[[7, 1], [8, 2], [7, 3]]), both, "one PC's ended script told one more");
    let stands_there = STANDS_THERE as usize;
    assert_eq!(sum(&[[7, 1], [7, stands_there], [8, 2]]), both, "X4 says anew where a player's ship is");
    assert_eq!(sum(&[]), [0; 2]);
}
