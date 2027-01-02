//! Tests of the owner's last word about what one PC alone has.
extern crate std;

use core::array::from_fn;

use x4::Cell;

use super::last_word::{EARLY, Word, begins, is_early, notes, patient_from, word};
use super::region_things::{TO_GO_NOW, Thing, is_told_already, to_go, unwatched};

/// What he has is told once more first, and goes by the second word. What he lacks goes at once, and what is out of no field is left
/// alone.
#[test]
fn the_owners_word_holds() {
    assert_eq!(word(Some(true), false), Word::Stays);
    assert_eq!(word(Some(true), true), Word::Goes);
    assert_eq!([word(None, false), word(None, true)], [Word::Goes; 2]);
    assert_eq!([word(Some(false), false), word(Some(false), true)], [Word::Nothing; 2]);
}

/// A thing is noted once, however many PCs have another list, and one that finds no room says so.
#[test]
fn what_is_alone_is_noted_once() {
    let lone: [Cell<u64>; 64] = from_fn(|_| Cell::new(0));
    assert!(notes(&lone, 7) && notes(&lone, 9) && notes(&lone, 7));
    assert_eq!([lone[0].get(), lone[1].get(), lone[2].get()], [7, 9, 0]);
    assert!((100..162).all(|key| notes(&lone, key)));
    assert!(!notes(&lone, 500));
    assert!(notes(&lone, 9), "it is there already");
    begins(&lone);
    assert!(lone.iter().all(|own| own.get() == 0));
}

/// A look fits into what is left of the owner's patience, and what was left anyway stays.
#[test]
fn patience_lasts_for_one_look_more() {
    assert_eq!(patient_from(5_000, 4_600, 400), 4_800, "it was over");
    assert_eq!(patient_from(5_000, 4_950, 400), 4_950);
    assert_eq!(patient_from(5_000, 4_950, 1_200), 4_950);
    assert_eq!(patient_from(100, 0, 1_200), 0, "a game that has just begun");
}

/// The record names the thing and nothing else, and is none of the others about things of a region.
#[test]
fn the_record_says_which_one_goes() {
    let numbers = to_go(0xffff_ff67_6f44_f217).numbers(111_320).expect("it has room");
    let own = Thing::of(&numbers);
    assert_eq!([own.key, own.region, own.zone], [0xffff_ff67_6f44_f217, TO_GO_NOW, 0]);
    assert!(own.region != u64::MAX, "that one says that a rock is no more at its owner's");
}

/// Nobody watches a rock that went by the last word, and the others are watched as before.
#[test]
fn what_goes_is_watched_no_longer() {
    let all = [[1, 11, 7], [2, 22, 7], [3, 11, 7], [4, 44, 8]].map(Cell::new);
    assert_eq!(unwatched(&all, 11), 2);
    assert_eq!([all[0].get(), all[1].get()], [[2, 22, 7], [4, 44, 8]]);
    assert_eq!(unwatched(&all[..2], 99), 2);
    assert_eq!(unwatched(&all[..0], 11), 0);
}

/// A rock its owner asks for is told, though it was told before. All else that was told is not told again, but for a ship.
#[test]
fn a_rock_that_is_asked_for_is_told_again() {
    assert!(!is_told_already(true, false, [true, true]));
    assert!(is_told_already(true, false, [true, false]) && is_told_already(true, false, [false, true]));
    assert!(!is_told_already(true, true, [false, false]) && !is_told_already(false, false, [false, false]));
}

/// From the fourth round on, in a sector that flies, when one PC alone has something and no turn more will bring it.
#[test]
fn the_word_comes_before_the_rounds_are_over() {
    assert!(is_early(true, EARLY, 1, true) && is_early(true, EARLY + 4, 6, true));
    assert!(!is_early(true, EARLY - 1, 6, true), "a flight of three rounds is as before");
    assert!(
        !is_early(true, EARLY, 0, true)
            && !is_early(true, EARLY, 6, false)
            && !is_early(false, EARLY, 6, true)
    );
}
