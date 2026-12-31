//! Tests of what a pilot is about for a script from outside.
use super::duties::more;

/// Who is about what, and in which order it was asked, is in the number two PCs compare.
#[test]
fn each_answer_counts_in_its_order() {
    let all = |answers: [(u64, u32); 2]| answers.into_iter().fold(0, |sum, (key, own)| more(sum, key, own));
    let own = all([(7, 1), (8, 2)]);
    assert_eq!(own, all([(7, 1), (8, 2)]));
    for other in [[(7, 1), (8, 3)], [(7, 1), (9, 2)], [(8, 2), (7, 1)], [(7, 0), (8, 2)]] {
        assert_ne!(own, all(other));
    }
}
