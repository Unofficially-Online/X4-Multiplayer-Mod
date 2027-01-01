//! Tests of what is read of the things X4 lets pass through each other.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::passes::{End, Tally, line_of, of_list, other_of, there, walk};

/// A thing in X4's list: above it, the lower, the higher, its colour, its number, its others, their room, how many.
type Thing = [u64; 8];

/// Where `own` is, for good.
fn at<const N: usize>(own: &'static mut [u64; N]) -> u64 {
    own.as_ptr() as u64
}

/// X4's list with three things: 20, and below it 10 and 30. 10 passes through one other, 20 through two, both in the thing
/// itself, and 30 through three, which are apart.
fn list() -> Address {
    let apart = at(Box::leak(Box::new([41 | 42 << 32, 43])));
    let list = at(Box::leak(Box::new([0_u64; 8])));
    let [low, top, high] = [(); 3].map(|()| at(Box::leak(Box::new([0_u64; 8]))));
    let put = |place: u64, own: Thing| {
        for (i, word) in own.into_iter().enumerate() {
            Address::new(place as usize + i * 8).store_plain(word);
        }
    };
    put(low, [top, 0, 0, 0, 10, 21, 2, 1]);
    put(top, [list, low, high, 0, 20, 31 | 32 << 32, 2, 2]);
    put(high, [top, 0, 0, 0, 30, apart, 4, 3]);
    put(list, [0, top, 0, 0, low, 0, 0, 0]); // its first thing at 0x20
    Address::new(list as usize)
}

/// Each pair once, in the order of the numbers, wherever a thing keeps its others.
#[test]
fn every_pair_is_seen_once() {
    let mut seen = Vec::new();
    assert!(walk(list(), |pair| seen.push(pair)));
    assert_eq!(seen, [[10, 21], [20, 31], [20, 32], [30, 41], [30, 42], [30, 43]]);
}

/// A list with nothing in it is read to its end; one that cannot be read says so.
#[test]
fn an_empty_list_is_whole_and_a_broken_one_is_not() {
    let empty = Box::leak(Box::new([0_u64; 8]));
    let place = empty.as_ptr() as usize;
    assert!(walk(Address::new(place), |_| panic!("there is none")));
    empty[4] = place as u64;
    assert!(walk(Address::new(place), |_| panic!("there is none")), "X4 writes the list itself there");
    let broken = list();
    // the thing above all others is not below the list
    broken.offset(8).read::<Address>().unwrap().store_plain(0_u64);
    let mut many = 0;
    assert!(!walk(broken, |_| many += 1));
    assert!(many < 7);
}

/// THE FAULT it is to find: one pair more on one PC, in any order. One whose thing is no more, and what is a PC's own, is counted
/// and in no sum, for its number says nothing to another PC.
#[test]
fn a_pair_of_one_pc_alone_is_seen_in_the_sum() {
    let all = |pairs: &[[End; 2]]| {
        let mut own = Tally::default();
        pairs.iter().for_each(|&ends| own.add(ends));
        own
    };
    let [a, b, c] = [5, 6, 7].map(End::Key);
    let here = all(&[[a, b], [b, c], [End::Gone(9), a]]);
    assert_eq!(here, all(&[[a, End::Gone(9)], [c, b], [b, a]]), "in any order");
    assert_eq!((here.pairs, here.gone, here.own), (2, 1, 0));
    let more = all(&[[a, b], [b, c], [a, c], [End::Gone(9), a]]);
    assert!(more.sum != here.sum && more.gone == here.gone);
    assert_eq!(all(&[[a, b], [b, c], [End::Gone(8), a]]), here, "its number is each PC's own");
    let own = all(&[[a, b], [b, c], [End::Gone(9), a], [End::Own, a], [End::Gone(3), End::Own]]);
    assert_eq!(own, Tally { own: 2, ..here });
    let leak = all(&[[a, b], [End::Leak(8), c], [b, c], [End::Gone(9), a], [End::Gone(9), End::Leak(8)]]);
    assert_eq!(leak, Tally { leaks: 1, gone: 2, ..here }, "a leak's pair is in a count of its own");
    let lane = all(&[[a, b], [c, End::Lane(8)], [b, c], [End::Gone(9), a], [End::Own, End::Lane(8)]]);
    assert_eq!(lane, Tally { lanes: 1, own: 1, ..here }, "and so is that of a small ship and its lane's end");
    let held = all(&[[a, b], [End::Held(8), c], [b, c], [End::Gone(9), a], [End::Own, End::Held(8)]]);
    assert_eq!(held, Tally { held: 1, own: 1, ..here }, "and that of a drone and the ore it carries");
    assert_eq!([of_list(0, here.sum), of_list(1, 0)], [here.sum, 0]);
    assert_ne!(of_list(1, here.sum), here.sum, "the same pair in the other list");
}

/// A missile's line has all it passes through, and what is no more stands out.
#[test]
fn a_missiles_line_says_what_it_passes_through() {
    assert_eq!([[3, 8], [8, 3], [4, 5]].map(|pair| other_of(pair, 8)), [Some(3), Some(3), None]);
    assert_eq!(line_of([End::Key(5), End::Key(9)].into_iter()), (2, 9));
    assert_eq!(line_of([End::Key(5), End::Gone(7), End::Own].into_iter()), (3 | 1 << 16, 1 << 63 | 7));
    assert_eq!(line_of(core::iter::empty()), (0, 0));
    assert_eq!([End::Gone(7), End::Own].map(there), [0; 2]);
    assert!(there(End::Key(5)) != 0 && there(End::Key(5)) != there(End::Key(9)));
    assert_eq!(there(End::Leak(5)), there(End::Key(5)), "a missile may pass through a leak on one PC alone");
    assert_eq!(there(End::Held(5)), there(End::Key(5)), "and through a drone's ore");
}
