//! Tests of how much ore is in what falls out of a rock that breaks.
use x4::Address;

use super::broken_ore::{Word, is_piece, of, place_of, said, sum_of, word};
use super::takers::{most_of, multiply};

/// The number goes through the record to the last bit, and one of a PC that says nothing is none.
#[test]
fn the_record_says_by_how_much() {
    for by in [1.0, 1.5, 0.0, 1.1] {
        assert_eq!(said(word(by)), Some(by));
    }
    assert_eq!(said(0), None);
    assert_eq!(said(u64::from(1.5_f32.to_bits())), None, "it is not said");
    assert_eq!(said(word(f32::NAN)), None);
}

/// X4's list has a number for each 20 of skill. Behind its end, and below 0, nothing is multiplied.
#[test]
fn a_skill_has_its_place_in_the_list() {
    let all = [0, 19, 20, 99, 100, 120, -19, -20].map(|skill| place_of(skill, 6));
    assert_eq!(all, [Some(0), Some(0), Some(1), Some(4), Some(5), None, Some(0), None]);
    assert_eq!(place_of(0, 0), None);
}

/// A word stands for the rock that breaks in its step. A rock's name comes again: a later one with it is another rock.
#[test]
fn a_word_is_of_the_rock_that_ends_now() {
    let own = |key, step| Word { key, step, by: 1.5 };
    let all = [own(7, 100), own(8, 100), own(7, 103), own(0, 103)];
    let of = |key, now| of(all.into_iter(), key, now);
    assert_eq!([of(7, 103), of(8, 103), of(9, 103), of(0, 103)], [Some(2), Some(1), None, None]);
    assert_eq!(of(7, 5_000), None);
    assert_eq!(of(7, 102), Some(0), "that of a later step is not there yet");
}

/// THE FAULT: the owner's X4 had 42 in the piece and the other PC's 28. With the owner's word both have the same, of every ware.
#[test]
fn a_list_is_multiplied_as_x4_does() {
    let mut own = [0_u64; 6];
    let from = own.as_ptr().expose_provenance();
    let words = |at: usize, ware: u64, much: u32| {
        let word = ware ^ (from + at * 16) as u64;
        [word, u64::from(word as u32 & 0x7fff_ffff ^ much)]
    };
    let [few, many] = [words(0, 0x1_4000_1000, 25), words(1, 0x1_4000_2000, 1_989)];
    own = [few[0], few[1], many[0], many[1], 2, 2];
    let list = Address::new(from);
    multiply(list, 1.0);
    assert_eq!(list.load_plain::<[u64; 6]>(), own);
    multiply(list, 1.5);
    assert_eq!(most_of(list), (Address::new(0x1_4000_2000), 2_983), "X4 rounds down");
    assert_eq!(list.load_plain::<[u64; 2]>(), words(0, 0x1_4000_1000, 37));
    multiply(list, 0.0);
    assert_eq!(most_of(list), (Address::NULL, 0));
}

/// A piece has a name of this session. A rock out of a field has one of its place, and what came with a save an old one.
#[test]
fn a_piece_goes_by_its_name() {
    assert!(is_piece(0x8082_4df9_3ae5_19aa));
    assert!(!is_piece(0xffff_ff16_821d_1f63) && !is_piece(0x81e2c));
}

/// What the rocks hold makes one number, whatever their order: another amount in one of them, and it is another one.
#[test]
fn the_sum_sees_what_is_in_a_rock() {
    let sum = |all: [(u64, u32); 2]| sum_of(all.into_iter());
    assert_eq!(sum([(7, 42), (8, 73)]), sum([(8, 73), (7, 42)]));
    assert_ne!(sum([(7, 42), (8, 73)]), sum([(7, 28), (8, 73)]));
    assert_eq!(sum_of(core::iter::empty()), (0, 0));
}
