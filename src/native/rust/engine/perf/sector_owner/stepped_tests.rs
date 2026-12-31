//! Tests of what is read of a player's controller behind a crossing.
extern crate std;
use std::{vec, vec::Vec};

use super::stepped::{Followed, HEAPS, PARTS, bytes_each, first, heaps, part, word};

/// Each ship is read some times, none before its time, and an empty place never.
#[test]
fn a_ship_is_read_in_its_steps() {
    let due = |read| Followed { key: 7, at: 100, read }.due();
    assert_eq!([due(0), due(1), due(13), due(14)], [Some(101), Some(102), Some(190), None]);
    assert_eq!(Followed::default().due(), None);
}

/// A word that is otherwise changes the byte of its own part and no other; what is behind the end is nothing.
#[test]
fn a_byte_names_the_word() {
    let mut bytes = [0u8; 24 * 8];
    let was = [(0, 1), (8, 1), (16, 6)].map(|own| part(&bytes, own));
    bytes[8 * 8] = 1; // the solver's clock
    bytes[23 * 8 + 7] = 1;
    let is = [(0, 1), (8, 1), (16, 6)].map(|own| part(&bytes, own));
    assert_eq!(was[0], is[0]);
    assert_eq!((was[1] ^ is[1]) >> 8, 0, "the first word of the second eight");
    assert_ne!(was[1], is[1]);
    let apart = was[2] ^ is[2];
    assert_eq!([apart & 0xff, apart >> 16], [0, 0], "the second six words of the third");
    assert_ne!(apart, 0);
    assert_eq!(part(&bytes, (24, 1)), 0);
}

/// Each of the first words behind the ship's place is said for itself, the place in one number, and nothing behind them counts.
#[test]
fn the_first_words_have_their_places() {
    let all = |own: &[u64]| first(own.iter().copied());
    let words: Vec<u64> = (100..130).collect();
    let was = all(&words);
    assert_eq!([was[0], was[2], was[7]], [100, 109, 114]);
    assert_eq!(all(&words[..15]), was);
    for n in 0..15 {
        let mut other = words.clone();
        other[n] = 0;
        let is = all(&other);
        let at = if n == 0 { 0 } else { n.saturating_sub(7).max(1) };
        assert!((0..8).all(|own| (is[own] != was[own]) == (own == at)), "word {n}");
    }
}

/// The parts leave no word of the solver out; that they reach its end is asked when it is compiled.
#[test]
fn every_word_is_in_a_part() {
    let mut next = 0;
    for (from, each) in PARTS {
        assert!(from <= next, "words {next} to {from} are in none");
        next = from + 8 * each;
    }
}

/// One word that is otherwise has its place told by the two heaps and the part.
#[test]
fn two_heaps_and_a_part_name_a_word() {
    let (mut bytes, word) = (vec![0u8; 0x18f60], 9_001);
    let was = HEAPS.map(|count| heaps(&bytes, count));
    bytes[8 * word + 3] = 5;
    let is = HEAPS.map(|count| heaps(&bytes, count));
    let byte = |all: &[u64; 8], heap: usize| all[heap / 8].to_le_bytes()[heap % 8];
    let apart = |of: usize, heap: usize| byte(&was[of], heap) != byte(&is[of], heap);
    let all = |of: usize| (0..64).filter(|&heap| apart(of, heap)).collect::<Vec<_>>();
    assert_eq!([all(0), all(1)], [vec![word % 64], vec![word % 61]]);
    let (from, each) = PARTS[6];
    let part = from + (word - from) / each * each;
    let same = |n: &usize| n % 64 == word % 64 && n % 61 == word % 61;
    assert_eq!((part..part + each).filter(same).collect::<Vec<_>>(), [word]);
}

/// Word n has the byte n of the two lines, no other changes with it, and there may be fewer words than places.
#[test]
fn a_byte_for_each_word() {
    let mut words = [7u64; 126];
    let bytes = |own: [[u64; 8]; 2]| own.concat().into_iter().flat_map(u64::to_le_bytes).collect::<Vec<_>>();
    let was = bytes(bytes_each(words.into_iter()));
    words[117] = 8;
    let is = bytes(bytes_each(words.into_iter()));
    assert_eq!((0..128).filter(|&own| was[own] != is[own]).collect::<Vec<_>>(), [117]);
    assert_eq!(was[126..], [0, 0]);
}

/// The step is above the five bits, the first of what is said is the lowest.
#[test]
fn what_x4_had_for_a_ship_is_one_number() {
    assert_eq!(word(2_403, [false; 5]) >> 5, 2_403);
    assert_eq!(word(1, [true, false, false, true, false]), 1 << 5 | 0b0_1001);
}
