//! What a player pressed while the sector had no Move.
extern crate std;
use std::vec::Vec;

use super::triggers::{Written, next};

/// What is written for the steps from 100 on, in which the player holds the first and the sector has no Move where the second says so.
fn written(steps: &[(u8, bool)]) -> Vec<u8> {
    let mut before = Written::NONE;
    let mut was_left_out = false;
    let mut all = Vec::new();
    for (tick, &(held, is_left_out)) in (100..).zip(steps) {
        before = next(before, tick, 7, held, was_left_out);
        was_left_out = is_left_out;
        all.push(before.triggers);
    }
    all
}

/// A press in a step without a Move is there in the first one with a Move, and only in that.
#[test]
fn a_short_press_has_one_step() {
    let steps = [(0, true), (1, true), (1, true), (0, true), (0, false), (0, false), (0, false)];
    assert_eq!(written(&steps), [0, 1, 1, 1, 1, 0, 0]);
    let steps = [(2, true), (1, true), (0, false), (0, false)];
    assert_eq!(written(&steps), [2, 3, 3, 0]);
}

/// Where the sector has its Move in every step nothing is kept, and who goes on pressing shoots as long as that.
#[test]
fn what_x4_has_seen_is_not_kept() {
    assert_eq!(written(&[(0, false), (1, false), (0, false), (0, false)]), [0, 1, 0, 0]);
    assert_eq!(written(&[(1, true), (1, false), (1, false), (0, false), (0, false)]), [1, 1, 1, 0, 0]);
}

/// In three steps of four there is no Move: a press of one step has the fourth.
#[test]
fn a_press_waits_for_the_fourth_step() {
    let steps = [(1, true), (0, true), (0, true), (0, false), (0, true), (0, true), (0, true), (0, false)];
    assert_eq!(written(&steps), [1, 1, 1, 1, 0, 0, 0, 0]);
}

/// Nothing is kept for another ship, over a step that is missing, or for ever; the long scan's trigger is none.
#[test]
fn a_press_is_given_up() {
    let before = Written { tick: 100, ship: 7, triggers: 1, kept: 0, since: 0 };
    assert_eq!(next(before, 101, 7, 0, true).triggers, 1);
    assert_eq!(next(before, 101, 8, 0, true).triggers, 0);
    assert_eq!(next(before, 102, 7, 0, true).triggers, 0);
    assert_eq!(next(Written { triggers: 7, ..before }, 101, 7, 4, true).triggers, 5);
    let long = written(&[(1, true); 1].into_iter().chain([(0, true); 90]).collect::<Vec<_>>());
    assert_eq!(long.iter().filter(|&&own| own != 0).count(), 61);
}
