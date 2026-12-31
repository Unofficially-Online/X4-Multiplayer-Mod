//! Tests of what is told at once of the ships around a player.
use super::nearby::{Kept, PLACES};
use super::promised::Watched;

/// Nothing goes into the line.
fn stays(own: Watched, _: u64) -> Watched {
    own
}

/// A ship that has landed waits once, however often it is looked at, until a message has it; when everybody knows it, its place
/// is free.
#[test]
fn a_landing_is_told_once() {
    let kept = Kept::new();
    assert!(kept.add(100, 7, [5, 0], stays) && kept.add(116, 7, [5, 0], stays));
    let waiting = || kept.waiting().map(|(at, own)| (at, own.runtime, own.since, own.dock)).first_two();
    assert_eq!(waiting(), [Some((0, 7, 100, 5)), None]);
    kept.went(0, 118);
    kept.again(119, |_| Some([5, 0]), stays);
    assert_eq!(waiting(), [None, None]);
    kept.again(124, |_| Some([5, 5]), stays);
    assert!(kept.add(130, 8, [0, 5], stays));
    assert_eq!(waiting(), [Some((0, 8, 130, 0)), None]);
}

/// One that is told already by what the line has does not wait for a message; one that is gone, or is a player's now, has no
/// place any longer.
#[test]
fn the_line_and_the_lost_do_not_wait() {
    let kept = Kept::new();
    assert!(kept.add(100, 7, [5, 0], |own, tick| Watched { said: tick, ..own }));
    assert_eq!(kept.waiting().count(), 0);
    assert!(kept.add(100, 8, [6, 0], stays));
    kept.again(101, |runtime| Some([5, 0]).filter(|_| runtime == 7), stays);
    assert_eq!(kept.waiting().count(), 0);
}

/// More than there are places for are said to have none, and those that have one keep it.
#[test]
fn a_full_list_says_so() {
    let kept = Kept::new();
    assert!((1..=PLACES as u64).all(|runtime| kept.add(100, runtime, [5, 0], stays)));
    assert!(!kept.add(100, 900, [5, 0], stays) && kept.add(100, 3, [5, 0], stays));
    assert_eq!(kept.waiting().count(), PLACES);
    kept.forget();
    assert!(kept.add(101, 900, [5, 0], stays));
}

/// The first two of them.
trait Few: Iterator + Sized {
    fn first_two(mut self) -> [Option<Self::Item>; 2] {
        [self.next(), self.next()]
    }
}

impl<I: Iterator> Few for I {}
