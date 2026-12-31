//! Tests of the number for the ships that were told awake or asleep.
use super::awake::sum;

/// A state without a ship on its autopilot changes nothing. Every other one counts with its step, in whatever order they come,
/// also one whose own number is 0.
#[test]
fn the_number_names_the_ships_and_their_steps() {
    assert_eq!(sum(7, 0, 5, 3_063), 7);
    let first = sum(0, 1, 5, 3_063);
    assert_ne!(first, sum(0, 1, 5, 3_064));
    assert_ne!(first, sum(0, 1, 6, 3_063));
    assert_ne!(sum(0, 1, 0, 3_063), 0);
    assert_eq!(sum(first, 1, 6, 3_063), sum(sum(0, 1, 6, 3_063), 1, 5, 3_063));
}
