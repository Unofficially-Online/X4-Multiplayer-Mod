//! What steers each ship behind the opening of its sector.
extern crate std;
use std::vec::Vec;

use super::first_steps::{Blocks, followed};

/// A ship's line has eight steps, and comes in the last of them.
#[test]
fn a_line_has_eight_steps() {
    let blocks = Blocks::<2>::new();
    let told: Vec<_> = (16..32).filter_map(|tick| blocks.add(8, tick, 100 + tick).unwrap()).collect();
    let line = |first: u64| (first, core::array::from_fn(|at| 100 + first + at as u64));
    assert_eq!(told, [line(16), line(24)]);
}

/// Eight ships with eight keys in a row have their lines in eight steps, one in each.
#[test]
fn the_lines_are_spread_over_the_steps() {
    let blocks = Blocks::<8>::new();
    let full = |tick: u64| (1..=8).filter(|&key| blocks.add(key, tick, 1).unwrap().is_some()).count();
    assert_eq!((16..32).map(full).collect::<Vec<_>>(), [1; 16]);
}

/// A step a ship was not there in is 0, and nothing of an older line stays.
#[test]
fn a_step_without_the_ship_is_0() {
    let blocks = Blocks::<2>::new();
    (16..20).for_each(|tick| assert_eq!(blocks.add(8, tick, 7), Some(None)));
    let told: Vec<_> = [26, 27, 31].into_iter().filter_map(|tick| blocks.add(8, tick, 9).unwrap()).collect();
    assert_eq!(told, [(24, [0, 0, 9, 9, 0, 0, 0, 9])]);
}

/// With no room a ship has no line, and the others keep theirs.
#[test]
fn one_too_many_has_none() {
    let blocks = Blocks::<2>::new();
    assert_eq!([3, 4, 5, 3].map(|key| blocks.add(key, 16, 1).is_some()), [true, true, false, true]);
    blocks.forget();
    assert!(blocks.add(5, 16, 1).is_some());
}

/// A sector is followed for eighty steps, each from its own opening.
#[test]
fn a_sector_is_followed_for_its_first_steps() {
    let opened = core::array::from_fn(|at| [[9, 100], [7, 150], [0, 0]].get(at).copied().unwrap_or_default());
    assert_eq!(followed(opened, 180)[..3], [9, 7, 0]);
    assert_eq!(followed(opened, 181)[..3], [0, 7, 0]);
    assert_eq!(followed(opened, 231)[..3], [0; 3]);
}
