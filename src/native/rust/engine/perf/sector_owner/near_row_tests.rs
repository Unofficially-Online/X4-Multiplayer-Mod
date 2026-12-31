//! Tests of the words of the log about people.
use x4::Cell;

use super::near_row::{Heard, Put, has_room, held_word, spot};

/// Each letter says one thing, and one too large does not run into the next.
#[test]
fn a_word_has_a_letter_for_each_thing() {
    let own = Heard { level: 5, here: 10, is_guessed: true, ..Heard::default() };
    assert_eq!(own.word(3), 0x31a5);
    assert_eq!(Heard { is_told: true, is_guessed: false, ..own }.word(0), 0x02a5);
    assert_eq!(Heard { is_own: true, is_guessed: false, level: 10, ..own }.word(99), 0xf4aa);
    assert_eq!(Heard { level: -1, here: 99, ..Heard::default() }.word(1), 0x10f0);
}

/// The ways are told apart, and whether X4 did it.
#[test]
fn a_put_says_which_and_whether() {
    assert_eq!(Put::There.word(true, [0, 4]), 0x4010);
    assert_eq!(Put::AtOnce.word(false, [5, 0]), 0x0501);
    assert_eq!(Put::Walks.word(true, [5, 20]), 0xf512);
}

/// What holds somebody has a bit for each.
#[test]
fn what_holds_somebody_is_told_apart() {
    assert_eq!(held_word([true, false, false, false]), 1);
    assert_eq!(held_word([false, true, true, false]), 6);
    assert_eq!(held_word([false, false, false, true]), 8);
}

/// Whole centimetres, a place below zero too, and none runs into the next.
#[test]
fn a_spot_is_told_in_centimetres() {
    assert_eq!(spot([0.0; 3]), 0);
    assert_eq!(spot([1.5, -0.01, 20.0]), 150 | 0x1f_ffff << 21 | 2_000 << 42);
}

/// The first ones of a step have a line, and those of the next one again.
#[test]
fn so_many_lines_in_a_step() {
    let written = Cell::new((0, 0));
    assert_eq!((0..30).filter(|_| has_room(&written, 7)).count(), 24);
    assert!(has_room(&written, 8));
}
