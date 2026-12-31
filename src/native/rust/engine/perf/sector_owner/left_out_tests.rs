//! Tests of the players whose view is left out.
use x4::Address;

use super::left_out::{apart, home_rests, may_take, point, rests, rests_by};

/// Without owners nobody is left out: the table goes by the view points alone, as ever.
#[test]
fn nobody_is_left_out_without_owners() {
    assert!((0..8).all(|at| point(at).is_null()));
}

/// A scene stays with a sector that is left only while the PCs share the sectors out and something stands in it.
#[test]
fn a_scene_rests_until_it_is_empty() {
    assert!(rests_by(true, false) && !rests_by(true, true));
    assert!(!rests_by(false, false) && !rests_by(false, true));
    assert!(!rests(false), "without owners it goes at once, as ever");
    assert!(!home_rests(Address::NULL, false), "and X4's own first one goes along with the first view");
    assert!(may_take(false) && may_take(true), "and the first free one is taken, whatever stands in it");
}

/// A ship counts from the second step in a row in which its body is in another scene than its sector's.
#[test]
fn one_step_in_the_old_scene_is_right() {
    assert_eq!(apart(0, 7, true), (7, false));
    assert_eq!(apart(7, 7, true), (7, true));
    // Another ship at that place begins anew; one with its body in the right scene, or that is none, is forgotten.
    assert_eq!(apart(7, 8, true), (8, false));
    assert_eq!(apart(7, 7, false), (0, false));
    assert_eq!(apart(0, 0, true), (0, false));
}
