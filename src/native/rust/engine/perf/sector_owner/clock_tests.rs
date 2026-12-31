//! What owners save and cost: every nanosecond is counted once.
use super::clock::{Clock, Part};

/// A script inside a Move is the Move's time already, and what comes after both is counted again.
#[test]
fn what_runs_inside_is_not_counted_twice() {
    let clock = Clock::new();
    let step = clock.begin(1_000);
    let inside = clock.begin(2_000);
    assert_eq!((step, inside), (Some(1_000), None));
    clock.end(Part::Scripts, inside, 5_000);
    clock.end(Part::Moves, step, 9_000);
    let after = clock.begin(10_000);
    clock.end(Part::Turns, after, 13_000);
    assert_eq!([Part::Moves, Part::Scripts, Part::Turns].map(|part| clock.us(part)), [8, 0, 3]);
}

/// A clock that goes back takes nothing away.
#[test]
fn time_never_goes_back() {
    let clock = Clock::new();
    let since = clock.begin(5_000);
    clock.end(Part::Turns, since, 4_000);
    assert_eq!(clock.us(Part::Turns), 0);
}
