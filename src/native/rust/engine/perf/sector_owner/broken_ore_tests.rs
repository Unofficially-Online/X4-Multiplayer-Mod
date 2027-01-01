//! Tests of how much ore is in what falls out of a rock that breaks.
use x4::Address;

use super::broken_ore::{
    End, Word, end_by, end_word, falls_by, falls_word, is_piece, look_by, of, place_of, said, sum_of, word,
};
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

/// THE FAULT (row 463): X4 had forgotten at the owner when a piece ends, and the other PC ended it by its own clock. By the last word
/// it ends nowhere then, and one that has another end at the owner ends at that time.
#[test]
fn a_piece_ends_when_its_owner_says() {
    let all = |word| [None, Some(300.0), Some(450.0)].map(|mine| end_by(word, mine, 200.0));
    assert_eq!(all(end_word(None)), [End::Stays, End::Never, End::Never]);
    assert_eq!(all(end_word(Some(300.0))), [End::At(300.0), End::Stays, End::At(300.0)]);
    assert_eq!(all(0), [End::Stays; 3], "nothing is said of one whose end is told");
}

/// A time that is over when the record comes is none any longer: the owner has told that end by itself.
#[test]
fn a_time_that_is_over_is_not_set() {
    for now in [300.0, 301.0] {
        assert_eq!(end_by(end_word(Some(300.0)), None, now), End::Stays);
    }
    assert_eq!(end_by(end_word(Some(300.0)), None, 299.9), End::At(300.0));
}

/// A look that is over by then may have planned another one at the owner: every PC, the owner too, looks at one time.
#[test]
fn a_look_that_is_over_comes_soon_everywhere() {
    for mine in [None, Some(300.0), Some(600.0)] {
        assert_eq!(look_by(end_word(Some(300.0)), mine, 301.0), End::At(302.0));
        assert_eq!(look_by(0, mine, 301.0), End::Stays);
    }
    assert_eq!(look_by(end_word(Some(310.0)), Some(310.0), 301.0), End::Stays);
    assert_eq!(look_by(end_word(None), Some(310.0), 301.0), End::Never);
}

/// What X4 noted in a piece goes through the record as it is, and where nothing is said the piece keeps its own.
#[test]
fn what_falls_out_is_the_owners() {
    for noted in [0, 1, u8::MAX] {
        assert_eq!(falls_by(falls_word(noted)), Some(noted));
    }
    assert_eq!(falls_by(0), None);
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
    let own = |key, step| Word { key, runtime: 0, step, by: 1.5 };
    let all = [own(7, 100), own(8, 100), own(7, 103), own(0, 103)];
    let of = |key, now| of(all.into_iter(), key, 0, now);
    assert_eq!([of(7, 103), of(8, 103), of(9, 103), of(0, 103)], [Some(2), Some(1), None, None]);
    assert_eq!(of(7, 5_000), None);
    assert_eq!(of(7, 103 + 120), Some(2), "a rock broke 21 steps behind its word and more (ore-0595u2-b)");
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

/// A field gave the rock's name out again before it broke: the word is found by the rock itself, once, and not for another one.
#[test]
fn a_word_is_found_without_the_name() {
    let told = Word { key: 7, runtime: 0x1e_2eba, step: 100, by: 1.5 };
    let all = [Word::NONE, told];
    let of = |words: [Word; 2], key, runtime, now| of(words.into_iter(), key, runtime, now);
    assert_eq!(of(all, 0, 0x1e_2eba, 101), Some(1));
    assert_eq!(of(all, 9, 0x1e_2eba, 130), Some(1), "under another name");
    assert_eq!(of(all, 0, 0x1e_2ebb, 101), None);
    assert_eq!(of(all, 0, 0x1e_2eba, 100 + 256), None);
    assert_eq!(of(all, 0, 0, 101), None, "nothing is no rock");
    assert_eq!(of([Word::NONE, Word { key: 0, ..told }], 0, 0x1e_2eba, 101), None, "it is done");
}
