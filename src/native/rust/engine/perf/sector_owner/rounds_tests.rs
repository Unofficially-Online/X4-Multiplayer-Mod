//! Tests of how often a ship's scripts call another one in a step.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Address;

use super::rounds::{Calls, MOST, not_begun, take_out};

/// Each ship has a number of its own in each step, whatever place it gets, and the next step begins with one.
#[test]
fn each_ship_is_counted_by_itself() {
    let calls = Calls::<8>::new();
    for round in 1..=MOST + 2 {
        assert!((1..=8).all(|ship| calls.add(ship * 0x1_0001, 40) == Some(round)));
    }
    assert_eq!([1, 2].map(|ship| calls.add(ship * 0x1_0001, 41)), [Some(1); 2]);
}

/// With no place left a ship is not counted, and those that have one are as before.
#[test]
fn a_ship_without_a_place_is_not_counted() {
    let calls = Calls::<4>::new();
    assert!((1..=4).all(|ship| calls.add(ship, 7) == Some(1)));
    assert_eq!((calls.add(5, 7), calls.add(3, 7)), (None, Some(2)));
    assert_eq!(calls.add(5, 8), Some(1));
}

/// So many words of memory.
type Words<const N: usize> = [AtomicU64; N];

/// Words that are all 0.
fn words<const N: usize>() -> Words<N> {
    [const { AtomicU64::new(0) }; N]
}

/// Where they are.
fn at<const N: usize>(words: &Words<N>) -> Address {
    Address::new(words.as_ptr().expose_provenance())
}

/// X4's director with the list of its next pass, the second one, which has `scripts` in it; each knows its place there.
fn director(list: &Words<3>, scripts: [&Words<64>; 3]) -> Words<80> {
    let own = words::<80>();
    for (i, script) in scripts.into_iter().enumerate() {
        list[i].store(at(script).value() as u64, Relaxed);
        script[0x1b0 / 8].store(u64::MAX, Relaxed);
        script[0x1b8 / 8].store(i as u64, Relaxed);
    }
    own[0x230 / 8].store(1, Relaxed);
    own[0x218 / 8].store(at(list).value() as u64, Relaxed);
    own[0x220 / 8].store(at(list).value() as u64 + 24, Relaxed);
    own
}

/// The one taken out leaves an empty place, as where X4 takes a wake back, and knows that it is in no list; why it is to wake
/// stays. The others keep their places. What is in no list is not taken out.
#[test]
fn a_script_is_taken_out_of_the_next_pass() {
    let (list, scripts) = (words::<3>(), [(); 3].map(|()| words::<64>()));
    let own = director(&list, [&scripts[0], &scripts[1], &scripts[2]]);
    scripts[1][0x188 / 8].store(1, Relaxed);
    assert!(take_out(at(&own), at(&scripts[1])));
    let places = [0, 1, 2].map(|i| list[i].load(Relaxed));
    assert_eq!(places, [at(&scripts[0]).value() as u64, 0, at(&scripts[2]).value() as u64]);
    assert_eq!(scripts[1][0x1b8 / 8].load(Relaxed), u64::MAX);
    assert_eq!(scripts[1][0x188 / 8].load(Relaxed), 1);
    assert!(!take_out(at(&own), at(&scripts[1])));
}

/// Of those to wake only one that another script called, and that is to begin, counts.
#[test]
fn a_called_script_that_has_not_begun_is_late() {
    let (list, scripts) = (words::<3>(), [(); 3].map(|()| words::<64>()));
    let (alone, called) = (words::<4>(), words::<4>());
    called[0].store(at(&alone).value() as u64, Relaxed);
    let own = director(&list, [&scripts[0], &scripts[1], &scripts[2]]);
    for (script, (why, stack)) in scripts.iter().zip([(1, &called), (1, &alone), (0x20, &called)]) {
        script[0x188 / 8].store(why, Relaxed);
        script[0x130 / 8].store(at(stack).value() as u64, Relaxed);
    }
    assert_eq!(not_begun(at(&own)), 1);
    assert!(take_out(at(&own), at(&scripts[0])));
    assert_eq!(not_begun(at(&own)), 0);
}
