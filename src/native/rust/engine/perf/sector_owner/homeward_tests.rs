//! The time of a missed step, and one number of how guns stand.
use x4::Cell;

use super::homeward::{AT_REST, IN_PLACE, NO_JOINTS, is_out, times_of, with, word};

/// A step has its own time and that of the one before, or none at all.
#[test]
fn a_step_has_its_time_and_the_one_before() {
    let times = [const { Cell::new((u64::MAX, 0.0)) }; 8];
    for tick in 100..=108_u64 {
        times[tick as usize % 8].set((tick, tick as f64 * 0.5));
    }
    assert_eq!(times_of(&times, 108), Some([54.0, 53.5]));
    assert_eq!(times_of(&times, 102), Some([51.0, 50.5]));
    assert_eq!(times_of(&times, 101), None, "the one before is written over");
    assert_eq!(times_of(&times, 100), None, "so is this one");
    assert_eq!(times_of(&times, 109), None, "not played yet");
    assert_eq!(times_of(&times, 0), None, "none before the first");
}

/// The guns come in another order on each PC, and one that stands elsewhere is seen.
#[test]
fn the_order_of_guns_does_not_count_and_a_joint_does() {
    let three = [(7, 100), (8, IN_PLACE), (9, 300)];
    let sum = |all: [(u64, u64); 3]| all.into_iter().fold(0, |sum, (key, joints)| with(sum, key, joints));
    assert_eq!(sum(three), sum([three[2], three[0], three[1]]));
    assert_ne!(sum(three), sum([three[0], (8, 2), three[2]]));
    assert_ne!(sum(three), sum([(7, IN_PLACE), (8, 100), three[2]]), "whose they are counts");
    assert!(NO_JOINTS < IN_PLACE);
    assert!(![NO_JOINTS, IN_PLACE, AT_REST].into_iter().any(is_out) && is_out(AT_REST + 1));
}

/// A test's line tells a gun that aims from one on its way home, and two that stand otherwise.
#[test]
fn a_gun_is_named_with_how_it_stands() {
    assert_eq!([word(true, 300) >> 15, word(false, 300) >> 15], [1, 0]);
    assert_eq!(word(true, 300) & 0x7fff, word(false, 300));
    assert_ne!(word(false, 300), word(false, 301));
}
