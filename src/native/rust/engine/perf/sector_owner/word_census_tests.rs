//! What the census of words picks, and its letters.
use x4::Cell;

use super::answers;
use super::word_census::{KINDS, Pick, letter, put};
use super::word_list::{WITH_ANOTHER, WORDS};

/// The same things are picked in whatever order they come, those with the lowest ranks.
#[test]
fn the_lowest_ranks_stay_in_any_order() {
    let picked = |ranks: [u64; 6]| {
        let all = [const { Cell::new(Pick::NONE) }; 4];
        ranks.iter().for_each(|&rank| put(&all, Pick { rank, key: rank + 100, runtime: rank * 2 }));
        all.each_ref().map(|own| (own.get().rank, own.get().key))
    };
    let wanted = [1, 2, 5, 7].map(|rank| (rank, rank + 100));
    assert_eq!(picked([7, 2, 9, 5, 1, 8]), wanted);
    assert_eq!(picked([9, 8, 7, 5, 2, 1]), wanted);
    let few = [const { Cell::new(Pick::NONE) }; 3];
    put(&few, Pick { rank: 4, key: 1, runtime: 1 });
    assert_eq!(few.each_ref().map(Cell::get)[1..], [Pick::NONE; 2]);
}

/// No answer and one that was too long have letters of their own.
#[test]
fn answers_have_letters() {
    assert_eq!([letter(answers::NONE), letter(answers::LONG)], [b'.', b'+']);
    let all: [u8; 200] = core::array::from_fn(|at| letter(at as u64 + 2));
    assert!(all.iter().all(u8::is_ascii_alphanumeric));
    assert!(all.iter().any(|&own| own != all[0]));
}

/// Each word stands in the list once, and some kind of things has it.
#[test]
fn the_lists_are_sorted() {
    for words in [&WORDS[..], &WITH_ANOTHER] {
        assert!(words.is_sorted_by(|one, next| one >> KINDS.len() < next >> KINDS.len()));
        assert!(
            words.iter().all(|word| word & ((1 << KINDS.len()) - 1) != 0 && word >> KINDS.len() < 0x1000)
        );
    }
}
