//! When a sector may be read while the frame waits.
use super::in_wait::{QUIET, fits, is_quiet, of_late};

/// Nothing is read behind a step in which a save, somebody who joins or a resync was near, nor in the steps right behind it.
#[test]
fn a_save_or_a_resync_keeps_the_wait_empty() {
    assert!(is_quiet(1, 0) && is_quiet(9_000, 0));
    assert!((100..=100 + QUIET).all(|tick| !is_quiet(tick, 100)));
    assert!(is_quiet(101 + QUIET, 100));
}

/// A portion begins only where it fits with a quarter to spare; where nobody knows how long the wait is it always does.
#[test]
fn a_portion_fits_into_the_wait() {
    assert!(fits(500, 400) && !fits(494, 400) && !fits(0, 400));
    assert!(fits(u64::MAX, 400) && fits(u64::MAX, 20_000));
}

/// What a portion takes follows the last ones, up and down, and never becomes 0 while they take any time.
#[test]
fn the_time_of_a_portion_follows_the_last_ones() {
    assert_eq!(of_late(400, 400), 400);
    assert_eq!([of_late(400, 800), of_late(400, 0)], [500, 300]);
    assert_eq!((0..60).fold(400, |each, _| of_late(each, 1)), 1);
}
