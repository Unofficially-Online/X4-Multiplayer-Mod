//! When a station's targets are worked out before X4 asks what it lacks.
use super::targets::{in_step, is_due};

/// With an owner the mark is each PC's own, so it says nothing. Elsewhere it is the same on every PC, and X4 goes by it.
#[test]
fn an_owned_station_is_worked_out_whatever_its_mark() {
    assert!(is_due(true, true) && is_due(true, false));
    assert!(is_due(false, false));
    assert!(!is_due(false, true));
}

/// Several stations in one step count together, and the next step begins anew.
#[test]
fn the_time_of_a_step_is_that_of_all_its_stations() {
    let first = in_step([0, 0], 7, 30);
    let second = in_step([7, first], 7, 12);
    assert_eq!([first, second, in_step([7, second], 8, 5)], [30, 42, 5]);
}
