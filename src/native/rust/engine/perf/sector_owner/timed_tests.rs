//! Tests of the steps of a hand-over.
use super::timed::{Point, Times, Waits, packed};

/// Each word counts from the step it began in, and one it has not come to is 0.
#[test]
fn the_steps_count_from_its_begin() {
    let times = Times::new();
    times.begins(959);
    times.comes(Point::Listed, 960);
    times.tells(963, false);
    times.tells(964, false);
    times.tells(966, true);
    times.comes(Point::AllDone, 992);
    (0..3).for_each(|_| times.waits(Waits::Before));
    times.waits(Waits::Leaves);
    let waited = packed([0, 0, 3, 0, 0, 0, 1]);
    assert_eq!(times.words(), [959, 1, 4, 7, 33, 0, 0, waited]);
    times.begins(2000);
    assert_eq!(times.words(), [2000, 0, 0, 0, 0, 0, 0, 0], "the next one has nothing of it");
}

/// Nine bits for each, and one that waited for longer than they hold does not run into the next.
#[test]
fn a_long_wait_stays_in_its_place() {
    assert_eq!(packed([1, 2, 0, 0, 0, 0, 0]), 1 | 2 << 9);
    assert_eq!(packed([600, 0, 0, 0, 0, 0, 5]), 511 | 5 << 54);
}
