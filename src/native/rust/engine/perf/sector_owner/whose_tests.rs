//! The number of whose things are what, without X4.
use super::whose::{Counts, of};

/// The sum of these things, each with its owner.
fn sum(things: &[[u64; 2]]) -> u64 {
    things.iter().fold(0, |sum, &[key, owner]| sum.wrapping_add(of(9, key, owner)))
}

/// The same in whatever order X4 lists them, and another one when a thing changes hands, two swap theirs, or one is nobody's.
#[test]
fn a_number_says_whose_all_is() {
    let all = sum(&[[1, 70], [2, 80], [3, 0]]);
    assert_eq!(all, sum(&[[3, 0], [1, 70], [2, 80]]));
    for other in [[[1, 80], [2, 70], [3, 0]], [[1, 70], [2, 70], [3, 0]], [[1, 70], [2, 0], [3, 0]]] {
        assert_ne!(all, sum(&other));
    }
    assert_ne!(all, sum(&[[1, 70], [2, 80]]));
}

/// What was there before and what was made under an owner have numbers of their own, in whatever order they come.
#[test]
fn what_was_made_under_an_owner_is_counted_by_itself() {
    let count = |things: &[([u64; 3], bool)]| {
        let mut counts = Counts::default();
        things.iter().for_each(|&(thing, is_made)| counts.add(thing, is_made));
        counts
    };
    let all = count(&[([9, 1, 70], false), ([9, 2, 0], false), ([9, 3, 0], true)]);
    assert_eq!((all.things, all.nobodys, all.rocks), ([2, 1], 2, 0));
    assert_eq!(all.sums, [of(9, 1, 70).wrapping_add(of(9, 2, 0)), of(9, 3, 0)]);
    assert_eq!(all, count(&[([9, 3, 0], true), ([9, 2, 0], false), ([9, 1, 70], false)]));
    assert_ne!(all, count(&[([9, 1, 70], false), ([9, 2, 0], true), ([9, 3, 0], true)]));
}
