//! What a player's ship is said to do, by the numbers alone. Which engines X4 has on only a game shows.
use super::their_drives::says;

/// The three have a place of their own each: a mode without a drive, a charge that waits, and a drive that was left on.
#[test]
fn each_of_the_three_is_seen_by_itself() {
    assert_eq!([says(false, false, false), says(true, false, false)], [0, 1]);
    assert_eq!([says(true, false, true), says(true, true, false), says(false, true, false)], [5, 3, 2]);
}
