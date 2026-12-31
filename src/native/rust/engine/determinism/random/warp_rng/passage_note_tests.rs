//! The words of the rows of warps.
use x4::Row;

use super::passage_note::{chain_write, sum_of};

/// Whether `chain` is written as `text`.
fn is_written(chain: &[u32], text: &str) -> bool {
    let mut out = [0; 64];
    let mut row = Row::begin(&mut out);
    chain_write(&mut row, chain);
    let length = row.end() as usize;
    out[..length] == *text.as_bytes()
}

#[test]
fn the_callers_end_at_the_first_free_place() {
    assert!(is_written(&[0x5cf1cb, 0xea2abe, 0xea786b, 0, 0], "5cf1cb,ea2abe,ea786b"));
    assert!(is_written(&[0; 4], "-"));
}

#[test]
fn a_place_has_another_sum_when_one_word_moves() {
    let place = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut other = place;
    other[7] ^= 1;
    assert_eq!(sum_of(&place), sum_of(&[1, 2, 3, 4, 5, 6, 7, 8]));
    assert_ne!(sum_of(&place), sum_of(&other));
    assert_ne!(sum_of(&[0; 8]), 0);
}
