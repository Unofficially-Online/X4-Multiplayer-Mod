//! Tests of the lines of what a radar named.
extern crate std;

use std::string::String;

use super::seen_lists::{HEARD, LINE, SCRIPT, line, sums};

/// The order does not count, and one thing more is found by its key.
#[test]
fn one_more_is_found() {
    let (here, there) = (sums([5, 9, 0x8000_0000_0000_0007].into_iter()), sums([9, 5].into_iter()));
    assert_eq!([here[0], there[0]], [3, 2]);
    assert_eq!(here[1].wrapping_sub(there[1]), 0x8000_0000_0000_0007);
    assert_eq!(sums([9, 5].into_iter()), sums([5, 9].into_iter()));
}

/// Another pair with the same sum of keys has another second sum.
#[test]
fn the_second_sum_tells_pairs_apart() {
    let (one, other) = (sums([4, 10].into_iter()), sums([6, 8].into_iter()));
    assert_eq!(one[1], other[1]);
    assert_ne!(one[2], other[2]);
}

/// A line names all of it, and the longest has room.
#[test]
fn a_line() {
    let mut text = [0; LINE];
    let length = line(&mut text, 7, SCRIPT, 0xa, [2, 0xb, 0xc]);
    assert_eq!(String::from_utf8(text[..length].to_vec()).unwrap(), "sees step=7 s a 2 b c\n");
    let length = line(&mut text, u64::MAX, HEARD, u64::MAX, [u64::MAX; 3]);
    assert!(length < LINE && text[length - 1] == b'\n');
}
