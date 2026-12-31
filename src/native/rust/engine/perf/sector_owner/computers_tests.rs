//! Tests of what a player's ship computer does.
use core::cell::Cell;

use super::computers::{Does, Told, goes_on, is_older, past};
use super::records::{COMPUTER, DOORS};

/// An autopilot on its way.
const FLIES: Does = Does {
    script: 1,
    is_on: true,
    ways: [false, true],
    target: 0x8765_4321_0fed_cba9,
    at: [0xc7cc_5a80, 0x45da_f400, 1, 0xffff_ffff],
    throttle: 0x3f80_0000,
};

/// The record has one door.
#[test]
fn a_computer_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&COMPUTER)).count(), 1);
}

/// All of it comes to the others, for each slot, and nothing of one part gets into another.
#[test]
fn it_is_told_whole() {
    let landing =
        Does { script: 3, is_on: false, ways: [true, false], throttle: 0xbf80_0000, ..Does::NOTHING };
    let strange = Does { script: 0xff, ..Does::NOTHING };
    for does in [FLIES, landing, strange, Does::NOTHING] {
        for slot in [1, 2, 8] {
            assert_eq!(Does::of(&does.numbers(slot, 10_317)), (slot, 10_317, does));
        }
    }
}

/// The throttle alone is no news, for the player's own keys change it on every PC. All else is.
#[test]
fn only_what_the_computer_does_is_news() {
    assert!(FLIES.is_news(None));
    assert!(!FLIES.is_news(Some(FLIES)));
    assert!(!Does { throttle: 0, ..FLIES }.is_news(Some(FLIES)));
    let others = [
        Does { script: 2, ..FLIES },
        Does { is_on: false, ..FLIES },
        Does { ways: [true, true], ..FLIES },
        Does { target: 5, ..FLIES },
        Does { at: [0; 4], ..FLIES },
        Does::NOTHING,
    ];
    assert!(others.iter().all(|own| own.is_news(Some(FLIES))));
}

/// What the owner tells is noted. Told before its sector was everybody's and done behind that, it counts still, unless the
/// computer has begun or ended something since. When another PC works the sector out by then, it counts in any case: only
/// there the script runs.
#[test]
fn a_late_record_ends_nothing_newer() {
    assert_eq!(Told::when(2, 2, 7, 9), Told::ByOwner);
    assert_eq!(Told::when(2, 0, 7, 7), Told::Late);
    assert_eq!(Told::when(2, 0, 7, 9), Told::Old);
    assert_eq!(Told::when(2, 0, 7, 0), Told::Old);
    assert_eq!(Told::when(2, 0, 0, 0), Told::Late);
    assert_eq!(Told::when(2, 1, 7, 9), Told::Late);
}

/// Whoever worked the place out looked before the press, and told what was then.
#[test]
fn a_press_nobody_told_wins() {
    let stopped = || Does { throttle: 7, ..Does::NOTHING };
    assert_eq!(goes_on(Some(FLIES), false, stopped), Some(FLIES));
    assert_eq!(goes_on(Some(FLIES), true, stopped), Some(stopped()), "they switched it off");
    assert_eq!(goes_on(None, true, stopped), None, "nobody worked it out: every PC has gone on by itself");
}

/// gate31-ep: off in step 10,317, looked at and told in that step, on again in step 10,323, where that record was done behind it.
#[test]
fn a_record_older_than_a_press_does_nothing() {
    assert!(is_older(10_317, Some((10_323, true))));
    assert!(!is_older(10_323, Some((10_323, true))), "the look comes behind the press");
    assert!(!is_older(10_324, Some((10_323, true))));
    assert!(!is_older(0, None), "nobody has pressed it");
}

/// Nothing is taken for a click while our own call runs, and it is as before behind it, also inside a replayed click.
#[test]
fn our_own_call_is_no_click() {
    for before in [0, 1] {
        let now = Cell::new(before);
        let inside = past(|on| now.replace(on), || now.get());
        assert_eq!((inside, now.get()), (1, before));
    }
}
