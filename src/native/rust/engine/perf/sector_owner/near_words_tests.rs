//! The words X4 answers from what is laid out near a player.
use super::near_words::{WORDS, number_in, value_of};
use super::{budgets, hurt, might, persons, picked, supplied};

/// A number comes back as it went, in each of X4's types, and what is no number is left to X4.
#[test]
fn a_number_goes_and_comes_as_x4_lays_it_out() {
    for (kind, number) in [(1, 1.0), (1, 0.0), (1, -7.0), (4, 0.5), (7, 0.1), (8, 4702.33)] {
        let [as_kind, held] = value_of(kind, number);
        assert_eq!((as_kind, number_in(kind, held)), (kind.into(), Some(number)));
    }
    assert_eq!(value_of(1, 1.0), [1, 1], "yes, as X4 writes it");
    assert_eq!(value_of(0x35, 6.0), [0x35, 6], "the state of a dock");
    assert_eq!(number_in(0x35, 0xffff_ffff_0000_0002), Some(2.0), "of that, too");
    assert_eq!(number_in(1, 0xffff_ffff_0000_0001), Some(1.0), "X4 writes the lower half alone");
    assert_eq!([0, 0xa, 0x54].map(|kind| number_in(kind, 5)), [None; 3]);
}

/// Each word stands there once, X4's answer is a number, and nobody else answers it.
#[test]
fn each_word_has_one_answerer() {
    for (at, word) in WORDS.iter().enumerate() {
        let number = word.number;
        assert!(WORDS[..at].iter().all(|other| other.number != number));
        assert_eq!(number_in(word.kind, value_of(word.kind, word.first)[1]), Some(word.first));
        let is_told = persons::may_cover(number) || hurt::covers(number) || budgets::covers(number);
        assert!(!is_told && !supplied::covers(number) && !might::covers(number) && number != picked::CARGO);
    }
}
