//! Tests of the check of a turn in its own step.
extern crate std;
use std::vec::Vec;

use super::checks::{TOLD, is_due, name_of, two_of};

/// The first turn is checked and each fourth one after it; with 0 none.
#[test]
fn each_fourth_turn_is_checked() {
    let checked = |each| (0..10).filter(|&told| is_due(told, each)).collect::<Vec<_>>();
    assert_eq!(checked(4), [0, 4, 8]);
    assert_eq!((checked(0).len(), checked(1).len()), (0, 10));
}

/// A turn that is not checked has only zeros; any other has a name of its own, and so its answer is about no other turn.
#[test]
fn a_turn_that_is_checked_has_a_name() {
    let mut told = [0; TOLD];
    assert_eq!(name_of(&told), 0);
    told[TOLD - 1] = 1;
    let last = name_of(&told);
    told[0] = 1;
    assert!(last != 0 && name_of(&told) != 0 && name_of(&told) != last);
}

/// THE WAIT (s73-busy: four turns before each hand-over, two of them for what no turn mends): the owner hears both, how many
/// objects are otherwise, and how many of them another turn would mend (own_snap_turn_check in C).
#[test]
fn an_answer_says_what_a_turn_more_would_mend() {
    assert_eq!(two_of(0), [0, 0]);
    assert_eq!(two_of(3 << 32 | 8), [8, 3]);
}
