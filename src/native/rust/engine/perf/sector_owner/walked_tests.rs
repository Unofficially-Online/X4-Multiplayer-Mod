//! Tests of what is told of everybody's walk: who came and who left.
extern crate std;
use std::vec::Vec;

use x4::Cell;

use super::walked::changes;

/// Only what one of the two lists has is told, by its key, and in which it is.
#[test]
fn who_came_and_who_left_is_told() {
    let told = |old: &[u64], new: &[u64]| {
        let cells = |own: &[u64]| own.iter().map(|&key| Cell::new(key)).collect::<Vec<_>>();
        let mut all = Vec::new();
        changes(&cells(old), &cells(new), |key, has_come| all.push((key, has_come)));
        all
    };
    assert_eq!(told(&[1, 4, 9], &[1, 4, 9]), []);
    assert_eq!(told(&[1, 4, 9], &[4, 7, 9, 12]), [(1, false), (7, true), (12, true)]);
    assert_eq!(told(&[], &[3]), [(3, true)]);
    assert_eq!(told(&[3, 5], &[]), [(3, false), (5, false)]);
}
