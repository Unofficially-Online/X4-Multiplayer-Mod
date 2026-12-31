//! The scripts of a ship are those X4's list has, in its order, whatever ended and began in between.
extern crate std;

use std::cell::RefCell;
use std::vec::Vec;

use super::listed::{Listed, Reads};

/// A script as X4 has it: its place, its number and whose it is.
#[derive(Clone, Copy, PartialEq)]
struct Script {
    /// Its place in memory,
    at: usize,
    /// its number,
    id: u64,
    /// and its ship.
    ship: usize,
}

/// X4's list.
#[derive(Default)]
struct X4s {
    /// The oldest first.
    all: RefCell<Vec<Script>>,
    /// How often one was looked at.
    looks: core::cell::Cell<usize>,
}

impl X4s {
    /// Where the script at `at` stands in the list.
    fn place(&self, at: usize) -> usize {
        self.all.borrow().iter().position(|own| own.at == at).expect("a script of the list")
    }

    /// X4 makes one.
    fn make(&self, at: usize, id: u64, ship: usize) {
        self.all.borrow_mut().push(Script { at, id, ship });
    }

    /// The one at `at` ends.
    fn end(&self, at: usize) {
        let place = self.place(at);
        self.all.borrow_mut().remove(place);
    }

    /// The oldest script of `ship` that `fits`, as a walk over the list finds it.
    fn walked(&self, ship: usize, fits: impl Fn(usize) -> bool) -> Option<usize> {
        self.all.borrow().iter().find(|own| own.ship == ship && fits(own.at)).map(|own| own.at)
    }
}

impl Reads for X4s {
    fn ends(&self) -> [usize; 2] {
        let all = self.all.borrow();
        [all.first(), all.last()].map(|own| own.map_or(0, |own| own.at))
    }

    fn beside(&self, script: usize) -> [usize; 2] {
        let (place, all) = (self.place(script), self.all.borrow());
        let at = |place: Option<usize>| place.and_then(|place| all.get(place)).map_or(0, |own| own.at);
        [at(place.checked_sub(1)), at(Some(place + 1))]
    }

    fn of(&self, script: usize) -> (u64, usize) {
        self.looks.set(self.looks.get() + 1);
        let own = self.all.borrow()[self.place(script)];
        (own.id, own.ship)
    }

    fn lives(&self, script: usize, id: u64) -> bool {
        self.all.borrow().iter().any(|own| (own.at, own.id) == (script, id))
    }
}

/// The oldest one that fits is found, also when it is not the ship's newest, and another ship's is not.
#[test]
fn the_oldest_that_fits_is_the_answer() {
    let (x4, own) = (X4s::default(), Listed::<8, 2>::new());
    assert!(own.catch_up(&x4) && own.find(&x4, 7, |_| true).is_none(), "an empty list");
    for (at, id, ship) in [(10, 1, 7), (20, 2, 8), (30, 3, 7), (40, 4, 7)] {
        x4.make(at, id, ship);
    }
    assert!(own.catch_up(&x4));
    assert_eq!(own.find(&x4, 7, |_| true), Some(10));
    assert_eq!(own.find(&x4, 7, |at| at > 10), Some(30));
    assert_eq!(own.find(&x4, 8, |_| true), Some(20));
    assert_eq!(own.find(&x4, 9, |_| true), None);
}

/// X4 gives the place of a script that ended to the next one, of another ship even: it is not taken for the old one.
#[test]
fn a_place_given_again_is_another_script() {
    let (x4, own) = (X4s::default(), Listed::<8, 2>::new());
    x4.make(10, 1, 7);
    x4.make(20, 2, 7);
    assert!(own.catch_up(&x4));
    x4.end(10);
    x4.make(10, 3, 9);
    assert!(own.catch_up(&x4));
    assert_eq!([7, 9].map(|ship| own.find(&x4, ship, |_| true)), [Some(20), Some(10)]);
}

/// Only what is new is looked at, not all of the list again.
#[test]
fn only_new_ones_are_looked_at() {
    let (x4, own) = (X4s::default(), Listed::<1024, 64>::new());
    (1..=600).for_each(|i| x4.make(i * 16, i as u64, i % 90));
    assert!(own.catch_up(&x4));
    x4.looks.set(0);
    assert!(own.catch_up(&x4));
    assert_eq!(x4.looks.get(), 1);
    x4.make(16_000, 700, 5);
    assert!(own.catch_up(&x4));
    assert!(x4.looks.get() < 6);
    assert_eq!(own.find(&x4, 5, |at| at > 15_000), Some(16_000));
}

/// Scripts begin and end for a long time, more than there is room for: the answers stay those of a walk over the list.
#[test]
fn the_answers_are_those_of_the_whole_list() {
    let (x4, own) = (X4s::default(), Listed::<64, 8>::new());
    let mut dice = 7u64;
    let mut roll = |sides: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) % sides
    };
    for id in 1..6_000u64 {
        let there = x4.all.borrow().len();
        if there > 50 || there > 0 && roll(3) == 0 {
            let at = x4.all.borrow()[roll(there as u64) as usize].at;
            x4.end(at);
        } else {
            let at = (1..).map(|i| i * 16).find(|&at| x4.all.borrow().iter().all(|own| own.at != at));
            x4.make(at.expect("a free place"), id, roll(11) as usize + 1);
        }
        if roll(4) == 0 {
            let (ship, odd) = (roll(12) as usize + 1, roll(2) as usize);
            let fits = |at: usize| at / 16 % 2 == odd;
            assert!(own.catch_up(&x4), "there is room for all that live");
            assert_eq!(own.find(&x4, ship, fits), x4.walked(ship, fits), "at {id}");
        }
    }
}

/// More scripts than there is room for, or one without a number: it is not used at all.
#[test]
fn what_does_not_fit_is_not_used() {
    let (x4, own) = (X4s::default(), Listed::<8, 2>::new());
    (1..=9).for_each(|i| x4.make(i * 16, i as u64, 1));
    assert!(!own.catch_up(&x4) && !own.catch_up(&x4));
    own.clear();
    x4.end(16);
    assert!(own.catch_up(&x4));
    x4.make(160, 0, 1);
    assert!(!own.catch_up(&x4));
}

/// More places than sixteen bits can name: the first and the last of them are found, and the place of one that ended is
/// given again.
#[test]
fn a_late_save_has_room() {
    const MANY: usize = 70_000;
    static OWN: Listed<{ MANY + 8 }, 1024> = Listed::new(); // too large for a test thread's stack
    let x4 = Rows::default();
    x4.last.set(MANY);
    assert!(OWN.catch_up(&x4));
    for ship in [1, 2, MANY / 2, MANY - 1, MANY] {
        assert_eq!(OWN.find(&x4, ship, |_| true), Some(ship), "ship {ship}");
    }
    x4.ended.set(MANY - 1);
    assert_eq!(OWN.find(&x4, MANY - 1, |_| true), None);
    x4.last.set(MANY + 1);
    assert!(OWN.catch_up(&x4));
    assert_eq!([MANY, MANY + 1].map(|ship| OWN.find(&x4, ship, |_| true)), [Some(MANY), Some(MANY + 1)]);
}

/// A list too long for `X4s`, which goes through all of it for each question: script `n` is that of ship `n`.
#[derive(Default)]
struct Rows {
    /// The newest one.
    last: core::cell::Cell<usize>,
    /// The one that ended; it is still in the list, as X4 has it while something points to it.
    ended: core::cell::Cell<usize>,
}

impl Reads for Rows {
    fn ends(&self) -> [usize; 2] {
        [1, self.last.get()]
    }

    fn beside(&self, script: usize) -> [usize; 2] {
        [script - 1, if script == self.last.get() { 0 } else { script + 1 }]
    }

    fn of(&self, script: usize) -> (u64, usize) {
        (script as u64, script)
    }

    fn lives(&self, script: usize, _: u64) -> bool {
        script != self.ended.get()
    }
}
