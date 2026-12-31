//! Ships that let go of their docks, as they are counted.
use super::lets_go::adds;

/// One that X4 keeps in is stuck wherever it lies, and has not left the player's station.
#[test]
fn one_that_stays_has_left_nothing() {
    assert_eq!([adds(true, false, false), adds(true, true, false)], [[1, 0, 0, 0], [1, 1, 0, 0]]);
    assert_eq!([adds(false, false, false), adds(false, true, true)], [[0, 0, 1, 0]; 2]);
}

/// THE FAULT (lays67-near): a tower in the bay of a player's ship, which its owner had told outside, is counted by itself.
#[test]
fn one_out_of_a_players_ship_is_counted() {
    assert_eq!(adds(true, false, true), [1, 0, 0, 1]);
}
