//! Tests of what X4 notes in a player about docks.
use super::dock_notes::Notes;

/// docks18-own2, step 3,323: whatever each PC had, all have the same now, and it is what X4 itself has behind a take.
#[test]
fn a_players_notes_of_docks_begin_anew() {
    assert_eq!(Notes::ANEW, Notes { since: -1.0, taken: 1, dock: 0 });
    assert!(Notes::ANEW.is_x4s());
}

/// A dock that waits since a time of the game, a dock the ship is in still, a take: all X4's. Anything else is left alone.
#[test]
fn what_x4_does_not_write_is_known() {
    let own = Notes { since: 71.25, taken: 0, dock: 0x12_d9b1 };
    assert!(own.is_x4s() && Notes { since: 0.0, ..own }.is_x4s());
    assert!(!Notes { taken: 2, ..own }.is_x4s());
    for since in [-0.5, -2.0, f64::NAN, f64::INFINITY] {
        assert!(!Notes { since, ..own }.is_x4s());
    }
}
