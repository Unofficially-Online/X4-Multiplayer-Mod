//! What the log says of a dock.
extern crate std;

use std::vec::Vec;

use super::dock_watch::{Set, WHOSE, place_of, told};

/// A dock at rest, with a ship in it or without, and as a store of many.
const fn at_rest(lies: bool, store: bool) -> Set {
    Set {
        state: 1,
        marks: [store || !lies, false, false, store, false, lies, false, !lies],
        events: [false; 4],
        tied: false,
    }
}

/// Each thing that can be otherwise takes a dock out of rest, but not whether it is free, nor that its ship goes down later.
#[test]
fn only_what_is_otherwise_is_told() {
    for set in [at_rest(false, false), at_rest(true, false), at_rest(false, true), at_rest(true, true)] {
        assert!(set.is_at_rest(), "{set:?}");
        assert!(!Set { state: 2, ..set }.is_at_rest(), "a store that was busy as well");
        for mark in [0, 1, 2, 4, 6] {
            let mut own = set;
            own.marks[mark] = !own.marks[mark];
            assert!(!own.is_at_rest(), "mark {mark} of {set:?}");
        }
        for event in 0..4 {
            let mut own = set;
            own.events[event] = true;
            assert_eq!(own.is_at_rest(), event == 3, "event {event}");
        }
        let mut own = set;
        own.marks[7] = !own.marks[7];
        assert!(own.is_at_rest());
        assert_eq!(Set { tied: true, ..set }.is_at_rest(), !set.marks[3], "a store that is a ship's own");
    }
}

/// Every mark and every event has a bit of its own above the state.
#[test]
fn each_has_its_own_bit() {
    let none = Set { state: 5, ..Set::default() };
    assert_eq!(none.word(), 5);
    let marks = (0..8).map(|at| {
        let mut own = none;
        own.marks[at] = true;
        own.word()
    });
    let events = (0..4).map(|at| {
        let mut own = none;
        own.events[at] = true;
        own.word()
    });
    let tied = Set { tied: true, ..none }.word();
    let all: Vec<_> = marks.chain(events).chain([tied]).collect();
    assert_eq!(all, (3..16).map(|bit| 5 | 1 << bit).collect::<Vec<_>>());
    assert_eq!(Set { state: 9, ..Set::default() }.word(), 7, "a state that is none of X4's");
}

/// A dock that is as before has no line; one that is given to somebody names that ship, one that is let go itself.
#[test]
fn a_dock_is_told_when_it_changes() {
    let of = |last, now| told(0x4c69d, last, now).collect::<Vec<_>>();
    assert_eq!(of((9, 0), (9, 0)), []);
    assert_eq!(of((9, 0), (9, 0xa52d2)), [(WHOSE | 0xa52d2, 0xc69d)]);
    assert_eq!(of((9, 0xa52d2), (0x101, 0)), [(0x4c69d, 0x101), (WHOSE | 0x4c69d, 0xc69d)]);
}

/// The list and the place in it are apart, also in a long one.
#[test]
fn a_place_in_a_list() {
    assert_eq!([place_of(0, 0), place_of(2, 17), place_of(1, 70_000)], [0x1000, 0x3011, 0x2fff]);
}
