//! What is counted of ships whose abilities were worked out once more.
use super::powers::{all, forget, note};

/// Two PCs that had something else before and have the same now differ in what was, and in nothing else; a ship nothing steers and
/// one it could not be done for are counted by themselves.
#[test]
fn what_was_is_told_from_what_is() {
    let pc = |was: u64, what: i32| {
        forget();
        note(0, [7, 7]);
        note(what, [was, 9]);
        note(-1, [0, 0]);
        note(-2, [0, 0]);
        all()
    };
    let (one, two) = (pc(8, 1), pc(9, 0));
    assert_eq!([one[0], one[4], one[5]], [2, 1, 1]);
    assert_eq!([one[0], one[1], one[4], one[5]], [two[0], two[1], two[4], two[5]]);
    assert_eq!([one[2], two[2]], [1, 0]);
    assert_ne!(one[3], two[3]);
    forget();
    assert_eq!(all(), [0; 6]);
}
