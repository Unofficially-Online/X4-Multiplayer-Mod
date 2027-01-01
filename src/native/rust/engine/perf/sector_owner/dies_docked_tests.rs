//! Who died in a dock.
use super::dies_docked::{is_dead, is_first, is_stored, mark};
use super::lasts::Lasts;

/// THE FAULT: the owner's dock was busy with a start, so X4 said no there and yes on the other PC, and the dead tower lay in two
/// places. In a dead ship's dock every answer of X4 comes to the same.
#[test]
fn in_a_dead_ships_dock_nobody_is_moved() {
    assert!(!is_stored(true, true) && !is_stored(false, true));
}

/// THE FAULT (row 552): X4 asks while it kills, before it marks the ship and its tower as wrecks, so nobody counted as dead and
/// the rule never acted.
#[test]
fn whom_x4_is_killing_counts_as_dead() {
    assert!(is_dead(false, true) && is_dead(true, false) && !is_dead(false, false));
    assert!(!is_stored(true, is_dead(false, true)), "the tower stays in the bay");
}

/// X4 frees the dock of one that lives, as before.
#[test]
fn a_dock_of_one_that_lives_is_x4s_to_free() {
    assert!(is_stored(true, false) && !is_stored(false, false));
}

/// THE FAULT (bay552-0595w11): X4 asked twice for a tower on one PC and once on the other, and the sums were unlike though the
/// tower lay in one place.
#[test]
fn a_ship_counts_once_however_often_x4_asks() {
    let all = Lasts::<1, 4>::new();
    assert!(is_first(&all, 7) && !is_first(&all, 7) && is_first(&all, 8) && !is_first(&all, 7));
    assert!(is_first(&all, 0) && is_first(&all, 0), "nobody knows which one that is");
}

/// Another answer or another ship makes another sum.
#[test]
fn another_answer_makes_another_sum() {
    assert_ne!(mark(0x8024_6984_775f_cfb6, true), mark(0x8024_6984_775f_cfb6, false));
    assert_ne!(mark(0x8024_6984_775f_cfb6, true), mark(0xbb0af, true));
}
