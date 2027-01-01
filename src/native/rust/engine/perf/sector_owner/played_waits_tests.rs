//! Tests of what a turn answers.
use super::looks::Same;
use super::played_waits::same;

/// A place nobody is in stands still for its turn, and what waits for it goes.
#[test]
fn a_turn_answers_where_nobody_plays() {
    assert_eq!(same(7, true, false), Same::One(7));
    assert!(same(7, true, false).has(7) && !same(7, true, false).has(9));
}

/// THE FAULT, by what volley438b-0595u did in 1,516: player 1 fought on in a sector of their own while its turn was told, and what
/// waited went by two worlds. There a turn answers nothing, and one that came too late answers nothing anywhere.
#[test]
fn a_turn_answers_nothing_where_somebody_plays() {
    assert_eq!(same(7, true, true), Same::None);
    assert!(!same(7, true, true).has(7));
    assert_eq!([same(7, false, false), same(7, false, true)], [Same::None; 2]);
}
