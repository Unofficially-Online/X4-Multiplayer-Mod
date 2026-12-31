//! Who died in a dock.
use super::dies_docked::{is_stored, mark};

/// THE FAULT: the owner's dock was busy with a start, so X4 said no there and yes on the other PC, and the dead tower lay in two
/// places. In a dead ship's dock every answer of X4 comes to the same.
#[test]
fn in_a_dead_ships_dock_nobody_is_moved() {
    assert!(!is_stored(true, true) && !is_stored(false, true));
}

/// X4 frees the dock of one that lives, as before.
#[test]
fn a_dock_of_one_that_lives_is_x4s_to_free() {
    assert!(is_stored(true, false) && !is_stored(false, false));
}

/// Another answer or another ship makes another sum.
#[test]
fn another_answer_makes_another_sum() {
    assert_ne!(mark(0x8024_6984_775f_cfb6, true), mark(0x8024_6984_775f_cfb6, false));
    assert_ne!(mark(0x8024_6984_775f_cfb6, true), mark(0xbb0af, true));
}
