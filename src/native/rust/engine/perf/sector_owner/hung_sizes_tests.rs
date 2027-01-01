//! Tests of the number of a size.
use super::hung_sizes::number;

/// A number is of whose size it is, when, and how big in each of its words.
#[test]
fn whose_when_and_how_big() {
    let size = [1, 2, 3, 4, 5];
    let own = number(7, 9, size);
    assert_eq!(own, number(7, 9, size));
    assert_ne!(own, number(6, 9, size));
    assert_ne!(own, number(7, 8, size));
    for at in 0..size.len() {
        let mut other = size;
        other[at] += 1;
        assert_ne!(own, number(7, 9, other));
    }
}
