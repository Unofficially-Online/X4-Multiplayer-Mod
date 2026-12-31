//! Tests of the number for the ways that go with a ship.
use super::bends::{is_meant, looked, others, sum};

/// A state without a way changes nothing: most have none. One with a way counts with its step, in whatever order they come.
#[test]
fn the_number_names_the_ways_and_their_steps() {
    assert_eq!(sum(7, 0, 1_166), 7);
    let first = sum(0, 5, 1_166);
    assert_ne!(first, 0);
    assert_ne!(first, sum(0, 5, 1_167));
    assert_ne!(first, sum(0, 6, 1_166));
    assert_eq!(sum(first, 6, 1_166), sum(sum(0, 6, 1_166), 5, 1_166));
}

/// A test's help touches the ways in the second look alone, and without it in none.
#[test]
fn a_look_has_ways_aside_for_a_test_alone() {
    assert!(is_meant(b'2', 2));
    assert!(!is_meant(b'2', 1) && !is_meant(b'2', 3));
    assert!(!is_meant(b'1', 2) && !is_meant(0, 2));
}

/// What a look had put is counted beside what a crossing put, and nothing twice.
#[test]
fn a_look_counts_what_it_put_alone() {
    let before = others();
    looked(before);
    looked(before + 1);
    assert_eq!(others(), before);
}
