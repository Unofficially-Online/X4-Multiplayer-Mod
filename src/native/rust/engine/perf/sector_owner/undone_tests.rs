extern crate std;

use std::cell::RefCell;
use std::vec::Vec;

use super::undone::{End, Ends, Now, STEPS, Undone};

/// The keys of three that are to die.
const A: u64 = 0x61;
/// See `A`.
const B: u64 = 0x62;
/// See `A`.
const C: u64 = 0x63;

/// Look behind each of the `steps`, a tenth of a second each from the game time 100 on, at what `see` says. Who lives on.
fn who_lives<const N: usize>(
    all: &Ends<N>,
    steps: core::ops::Range<u64>,
    see: impl Fn(u64, u64) -> Now,
) -> Vec<(u64, u64)> {
    let found = RefCell::new(Vec::new());
    for tick in steps {
        all.look((tick, time(tick)), |key| see(key, tick), |end| found.borrow_mut().push((end.key, tick)));
    }
    found.into_inner()
}

/// The game time in step `tick`.
fn time(tick: u64) -> f64 {
    100.0 + tick as f64 / 10.0
}

#[test]
fn the_first_deed_left_undone_is_named() {
    let all = Undone::new();
    all.looks(true, A, 10);
    assert_eq!(all.all(), [0; 3], "X4 did it");
    all.looks(false, B, 11);
    all.looks(false, C, 12);
    assert_eq!(all.all(), [2, B, 11]);
}

#[test]
fn who_does_not_die_is_found() {
    let all = Ends::<4>::new();
    assert!(all.add(End::new(A, time(20), false, true)));
    assert!(all.add(End::new(B, time(20), false, true)));
    assert!(all.add(End::new(C, time(30), false, true)));
    // THE FAULT: B's end was called off on this PC alone, and nothing said so.
    let see = |key, _| match key {
        A => Now::Gone,
        B => Now::Lives,
        _ => Now::Wreck,
    };
    assert_eq!(who_lives(&all, 0..60, see), [(B, 20 + STEPS)], "some steps behind its time, and once");
}

#[test]
fn only_an_end_told_for_now_stays() {
    let all = Ends::<4>::new();
    assert!(all.add(End::new(A, time(20), false, true)));
    assert!(all.add(End::new(B, time(1), false, false)));
    assert!(all.now().eq([B]), "A may still be picked up in time");
    all.lives(B);
    assert_eq!(all.now().count(), 0);
}

#[test]
fn a_wreck_has_to_go() {
    let all = Ends::<4>::new();
    assert!(all.add(End::new(A, time(1), true, true)));
    assert!(all.add(End::new(B, time(1), false, false)));
    assert_eq!(who_lives(&all, 0..9, |_, _| Now::Wreck), [(A, 1 + STEPS)], "B has become one");
}

#[test]
fn what_x4_waits_with_is_looked_at_then() {
    let all = Ends::<4>::new();
    assert!(all.add(End::new(A, time(5), false, true)));
    let see = |_, tick| if tick < 40 { Now::Waits(time(40)) } else { Now::Lives };
    assert_eq!(who_lives(&all, 0..80, see), [(A, 40 + STEPS)]);
}

#[test]
fn the_last_word_counts() {
    let all = Ends::<2>::new();
    assert!(all.add(End::new(A, time(5), false, true)));
    assert!(all.add(End::new(A, time(50), false, true)), "the same one: no other place");
    assert!(all.add(End::new(B, time(5), false, true)));
    assert!(!all.add(End::new(C, time(5), false, true)), "no room");
    all.lives(B); // a rope
    assert!(who_lives(&all, 0..50, |_, _| Now::Lives).is_empty(), "A is to die later, and B not at all");
    assert!(all.add(End::new(C, time(5), false, true)), "there is room again");
    assert_eq!(who_lives(&all, 50..60, |_, _| Now::Lives), [(A, 50 + STEPS), (C, 50 + STEPS)]);
}
