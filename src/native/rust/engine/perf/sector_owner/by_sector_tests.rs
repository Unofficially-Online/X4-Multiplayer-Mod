extern crate std;

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use super::Decides;
use super::by_scene::{self, Part, listed_in};
use super::by_sector::{dealt, dearest, is_on, place, stepped, whose};

/// The longest thread: never under the dearest sector, never under an even share, and the whole of it on one.
#[test]
fn the_sectors_are_dealt() {
    assert_eq!([1, 2, 4, 8].map(|threads| dealt(&[], threads)), [0; 4]);
    // One place with nearly everything in it: more threads give nothing.
    let one_place = [50, 5, 5, 5, 5];
    assert_eq!([1, 2, 4, 8].map(|threads| dealt(&one_place, threads)), [70, 50, 50, 50]);
    // The same work in many: each doubling halves it, until every sector has a thread of its own.
    let many = [10; 8];
    assert_eq!([1, 2, 4, 8].map(|threads| dealt(&many, threads)), [80, 40, 20, 10]);
    let mixed = [9, 7, 6, 5, 4, 3, 2, 1];
    for threads in [2, 4, 8] {
        let longest = dealt(&mixed, threads);
        assert!(
            longest >= 9 && longest >= 37u64.div_ceil(threads as u64) && longest <= 37,
            "{threads} {longest}"
        );
    }
}

/// Everybody's sectors, this PC's and the others' are counted apart.
#[test]
fn whose_sectors_are_counted_apart() {
    assert_eq!([Decides::Everyone, Decides::Here, Decides::Elsewhere].map(whose), [0, 1, 2]);
}

/// A sector keeps its place; one without a key has none, and neither has one that comes when all are taken.
#[test]
fn a_sector_keeps_its_place() {
    let keys = [const { AtomicU64::new(0) }; 2];
    let count = AtomicUsize::new(0);
    let of = |key| place(&keys, &count, key);
    assert_eq!([0x4fa79, 0x18653, 0x4fa79].map(of), [0, 1, 0]);
    let none = of(0);
    assert!(none >= keys.len());
    assert_eq!(of(0x5829f), none);
    assert_eq!(count.load(Relaxed), 2);
}

/// The dearest first, those that cost nothing left out, and no more than the row names.
#[test]
fn the_dearest_come_first() {
    let costs = [3u64, 0, 9, 1];
    let found: std::vec::Vec<_> = dearest(costs.len(), |own| costs[own]).into_iter().flatten().collect();
    assert_eq!(found, [2, 0, 3]);
    let found: std::vec::Vec<_> = dearest(20, |own| own as u64 + 1).into_iter().flatten().collect();
    assert_eq!(found, [19, 18, 17, 16, 15, 14]);
}

/// X4 asks for the list of all bodies twice in a scene's step, whether the library had anything to do between or not.
#[test]
fn a_list_begins_a_walk() {
    assert_eq!(listed_in(Part::Files), Part::Walk);
    assert_eq!([Part::Walk, Part::Library, Part::Told].map(listed_in), [Part::Back; 3]);
}

/// Without the switch a scene's step is X4's own: it runs once, and no call of X4's is taken.
#[test]
fn off_a_scene_steps_as_ever() {
    assert!(!is_on());
    by_scene::step_begin();
    let mut ran = 0;
    stepped(0, || ran += 1);
    assert_eq!(ran, 1);
    assert!(by_scene::restore());
}
