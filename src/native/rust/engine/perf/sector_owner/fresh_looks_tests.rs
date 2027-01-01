//! Tests of when the looks at a sector begin anew, and when those are over.
use super::fresh_looks::{EACH_WORD, MOST, OLD, Test, are_over, begins, rests};

/// Behind an old look, and once.
#[test]
fn an_old_look_opens_nothing_once() {
    assert!(begins(OLD + 1, 0) && begins(3_700, 0));
    assert!(!begins(OLD, 0) && !begins(0, 0));
    assert!(!begins(3_700, 22_140), "they began anew before: it opens as it is");
}

/// They have an end, and each last word moves it. Where none began there is none.
#[test]
fn what_began_anew_has_an_end() {
    let from = 22_140;
    assert!(!are_over(from + MOST, from, 0) && are_over(from + MOST + 1, from, 0));
    assert!(!are_over(from + MOST + 1, from, 1) && are_over(from + MOST + EACH_WORD + 1, from, 1));
    assert!(are_over(from + MOST + 2 * EACH_WORD + 1, from, 2));
    assert!(!are_over(1_000_000, 0, 0));
}

/// A test has a sector rest, and then open. Without one nothing rests.
#[test]
fn a_test_has_it_rest() {
    assert_eq!([0, 5_000].map(|age| rests(0, age)), [Test::GoesOn; 2]);
    assert_eq!([0, 599, 600].map(|age| rests(600, age)), [Test::Rests, Test::Rests, Test::Opens]);
}
