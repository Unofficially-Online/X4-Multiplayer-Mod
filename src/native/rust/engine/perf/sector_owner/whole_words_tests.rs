//! When a test writes down what a sector's things hold.
use x4::Cell;

use super::whole_words::{Split, Wish, before, is_meant, keys_of, next, split, steps_of, wait};

/// The steps of the switch: numbers with commas between them, and what is none is left out.
#[test]
fn the_steps_are_read_from_the_switch() {
    assert_eq!(steps_of(b"2984,3050,3100"), [2984, 3050, 3100, 0, 0, 0, 0, 0]);
    assert_eq!(steps_of(b"600"), [600, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(steps_of(b"5,x,,7,0"), [5, 7, 0, 0, 0, 0, 0, 0]);
    assert_eq!(steps_of(b""), [0; 8]);
    assert_eq!(steps_of(b"1,2,3,4,5,6,7,8,9"), [1, 2, 3, 4, 5, 6, 7, 8], "no more than there is room for");
}

/// Sectors and ships are named by their keys in hex; with any named, nothing else is meant.
#[test]
fn what_it_is_about_is_read_from_the_switch() {
    assert_eq!(keys_of(b"98fcb"), [0x98fcb, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(keys_of(b"98fcb, 9a86e"), [0x98fcb, 0x9a86e, 0, 0, 0, 0, 0, 0]);
    assert_eq!(keys_of(b"0,here,,7"), [7, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(keys_of(b""), [0; 8]);
    assert!(is_meant(&keys_of(b""), 5), "none named: all");
    assert!(is_meant(&keys_of(b"7,5"), 5));
    assert!(!is_meant(&keys_of(b"7,5"), 6));
}

/// Each wish is taken once, in its step and not before, sectors apart from ships; with no free place one is refused.
#[test]
fn each_is_written_down_once_and_when_it_is_due() {
    let all = [const { Cell::new(Wish { key: 0, due: 0, is_ship: false }) }; 3];
    assert!(wait(&all, Wish { key: 7, due: 101, is_ship: false }));
    assert!(wait(&all, Wish { key: 7, due: 141, is_ship: false }));
    assert!(wait(&all, Wish { key: 9, due: 101, is_ship: true }));
    assert!(!wait(&all, Wish { key: 8, due: 101, is_ship: false }));
    assert_eq!(next(&all, 100, false), None);
    assert_eq!(next(&all, 101, false), Some(7));
    assert_eq!(next(&all, 101, false), None);
    assert_eq!(next(&all, 101, true), Some(9));
    assert_eq!(next(&all, 101, true), None);
    assert!(wait(&all, Wish { key: 8, due: 120, is_ship: false }), "its place is free again");
    assert_eq!([next(&all, 150, false), next(&all, 150, false)].iter().flatten().sum::<u64>(), 15);
    assert_eq!(next(&all, 150, false), None);
}

/// The first step otherwise is looked at once, so many steps behind it, however early the news came; too late is said once.
#[test]
fn a_split_is_looked_at_in_one_step_on_every_pc() {
    assert_eq!(split(0, 0, 60, 1_000), Split::Wait, "all were alike so far");
    assert_eq!(split(3_100, 0, 60, 3_112), Split::Wait, "one PC hears of it here,");
    assert_eq!(split(3_100, 0, 60, 3_140), Split::Wait, "the other one there,");
    assert_eq!(split(3_100, 3_100, 60, 3_160), Split::Now, "and both look in this step");
    assert_eq!(split(3_100, 0, 60, 3_160), Split::Now, "also with the news of this very step");
    assert_eq!(split(3_100, 3_100, 60, 3_161), Split::Wait);
    assert_eq!(split(3_100, 0, 60, 3_161), Split::Late);
    assert_eq!(split(3_100, 0, 0, 3_100), Split::Wait, "switched off");
}

/// test-words-rocks33 asked for the step 500, and nothing said that no file came of it.
#[test]
fn a_step_before_the_first_owner_is_counted() {
    let steps = steps_of(b"500,3543,3560");
    assert_eq!(before(steps.into_iter(), 600), 1);
    assert_eq!(before(steps.into_iter(), 500), 0);
    assert_eq!(before(steps.into_iter(), 0), 0);
}
