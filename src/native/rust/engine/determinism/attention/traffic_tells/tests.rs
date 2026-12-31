//! When X4 would let go of a traffic, but for what is drawn, and who hears it.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use super::*;

/// Words of X4's memory that stay where they are.
type Words = Box<[usize]>;
/// X4's number of the traffic here.
const ITS_NUMBER: usize = 0x984;

/// A traffic that ended at 100, with one group that did, too. The memory comes along.
fn traffic() -> (Vec<Words>, usize) {
    let mut group = vec![0; 0xc0 / 8].into_boxed_slice();
    (group[0x10 / 8], group[0x18 / 8]) = (0x1000, 0x1008);
    (group[0x38 / 8], group[0x50 / 8], group[0xb8 / 8]) = (100.0f64.to_bits() as usize, 1, ITS_NUMBER);
    let list = vec![group.as_ptr() as usize].into_boxed_slice();
    let mut own = vec![0; 0x290 / 8].into_boxed_slice();
    (own[1], own[0xe0 / 8]) = (ITS_NUMBER, 100.0f64.to_bits() as usize);
    (own[0xc0 / 8], own[0xc8 / 8]) = (list.as_ptr() as usize, list.as_ptr() as usize + 8);
    let at = own.as_ptr() as usize;
    for lock in [0x58, 0x80] {
        X4Lock::at(Address::new(at + lock)).initialize();
    }
    (vec![group, list, own], at)
}

/// Writes one word.
fn put(at: usize, place: usize, what: usize) {
    Address::new(at + place).store_plain(what);
}

/// THE FAULT: something drawn that was left kept the traffic, and with it the word to the ship. It is through all the same.
#[test]
fn what_is_drawn_keeps_nobody_waiting() {
    let (_all, own) = traffic();
    put(own, DRAWN, 3);
    let own = Address::new(own);
    assert!(is_over(own, 100.05) && is_through(own, 100.05, false));
}

/// It is not while its time is not up, X4 asking for more than the end of a group; nor while a flight is left, unless X4 is
/// about to switch it off.
#[test]
fn a_flight_does() {
    let (all, own) = traffic();
    let at = Address::new(own);
    assert!(!is_over(at, 99.0) && is_over(at, 100.0) && !is_through(at, 100.0, false));
    (put(own, 0x268, 0x5000), put(own, 0x270, 0x5028));
    assert!(!is_through(at, 101.0, false) && is_through(at, 101.0, true));
    put(own, 0x270, 0x5000);
    let group = all[0].as_ptr() as usize;
    // In another traffic: X4's to look at. In none: past.
    put(group, 0xb8, ITS_NUMBER + 1);
    assert!(!is_through(at, 101.0, false));
    put(group, 0xb8, 0);
    assert!(is_through(at, 101.0, false));
    // One that never began, then the same without lots.
    (put(group, 0xb8, ITS_NUMBER), put(group, 0x50, 0));
    assert!(!is_through(at, 101.0, false));
    put(group, 0x18, 0x1000);
    assert!(is_through(at, 101.0, false));
}

/// X4 writes -1 for no end.
#[test]
fn without_an_end_it_goes_on() {
    let (_all, own) = traffic();
    put(own, 0xe0, (-1.0f64).to_bits() as usize);
    assert!(!is_over(Address::new(own), 1e9));
}

/// A set of X4's at `set` with these runtime IDs, each on the right of the one before. The nodes come along.
fn fill(set: usize, ids: &[usize]) -> Vec<Words> {
    let nodes: Vec<Words> = ids.iter().map(|&id| vec![0, 0, 0, 0, id].into_boxed_slice()).collect();
    let at = |n: usize| nodes[n].as_ptr() as usize;
    for n in 0..nodes.len() {
        put(at(n), 0, if n == 0 { set } else { at(n - 1) });
        if n + 1 < nodes.len() {
            put(at(n), 0x10, at(n + 1));
        }
    }
    (put(set, 8, at(0)), put(set, 0x20, at(0)), put(set, 0x28, ids.len()));
    nodes
}

/// X4 tells those who really were in it, and where there is no such set all it was made for. Then nobody is in it.
#[test]
fn who_hears_it() {
    let (_all, own) = traffic();
    let at = Address::new(own);
    assert!(who::is_nobodys(at));
    let _first = fill(own + 0x110, &[5, 6]);
    let heard = || who::hearers(at).collect::<Vec<_>>();
    assert_eq!(heard(), [5, 6]);
    let _second = fill(own + 0x150, &[5, 7, 8]);
    assert_eq!(heard(), [5, 7, 8]);
    assert!(!who::is_nobodys(at));
    who::let_go(at);
    assert!(who::is_nobodys(at));
    assert_eq!(heard(), [0, 0, 0]);
}

/// Nothing works it out: no kind. Its age is counted from when it began, and is none before that.
#[test]
fn what_the_log_says_of_it() {
    let (_all, own) = traffic();
    let at = Address::new(own);
    assert_eq!(kind_of(at), 0);
    put(own, 0xd8, 40.5f64.to_bits() as usize);
    assert_eq!((age_of(at, 100.0), age_of(at, 40.0)), (59, 0));
}

/// The sum says who and when.
#[test]
fn another_step_is_another_sum() {
    assert!(mark(5, 100.0) != mark(5, 100.2) && mark(5, 100.0) != mark(6, 100.0));
}

/// The test's picture stays its steps, is taken from the traffic it was given to alone, and comes once to each.
#[test]
fn a_picture_for_a_test() {
    let ((_one, one), (_two, two)) = (traffic(), traffic());
    put(two, 8, ITS_NUMBER + 1);
    let drawn = |own: usize| Address::new(own + DRAWN).load_plain::<i32>();
    TESTS.store(1, Relaxed);
    stays(Address::new(one), 100);
    stays(Address::new(two), 100);
    assert_eq!((drawn(one), drawn(two)), (1, 0));
    gives_back(Address::new(one), 99 + STAYS);
    gives_back(Address::new(two), 100 + STAYS);
    assert_eq!((drawn(one), drawn(two)), (1, 0));
    gives_back(Address::new(one), 100 + STAYS);
    assert_eq!((drawn(one), drawn(two)), (0, 0));
    stays(Address::new(one), 200);
    assert_eq!(drawn(one), 0);
    TESTS.store(0, Relaxed);
}
