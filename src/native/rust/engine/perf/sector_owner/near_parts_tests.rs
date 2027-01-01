//! Tests of the parts of a near ship's second body, in memory laid out as X4's.
extern crate std;

use std::vec::Vec;

use x4::data::jolt_mutable_compound_shape::proposed::SUB_SHAPE_COUNT;
use x4::{Address, Cell};

use super::far_parts::{parts_in, says};
use super::near_parts::{has_all_named, held, is_anew, is_bared};
use super::part_order_tests::compound;

/// A body whose shape has a part of each of these things, and room for what X4 puts in behind them: `later`.
fn body(now: &[u64], later: &[u64]) -> Address {
    let own = compound(&[now, later].concat());
    own.offset(SUB_SHAPE_COUNT).store_plain(now.len() as u64);
    own
}

/// What each part of `own` is of.
fn all(own: Address) -> Vec<u64> {
    (0..parts_in(own) as usize).filter_map(|at| says(own, at)?.read::<u64>()).collect()
}

/// X4 puts so many parts into `own`.
fn puts(own: Address, many: u64) -> impl FnOnce() {
    move || own.offset(SUB_SHAPE_COUNT).store_plain(parts_in(own) + many)
}

/// bodies497-0595w1: the corvette had its hull alone here, and on the other PC the parts of its guns, too. What was missing comes.
#[test]
fn what_is_missing_comes() {
    let own = body(&[1], &[7, 7, 8]);
    assert!(is_anew(own, 7, puts(own, 2)));
    assert_eq!(all(own), [1, 7, 7]);
    assert!(is_anew(own, 8, puts(own, 1)));
    assert_eq!(all(own), [1, 7, 7, 8]);
}

/// What is there already is of no thing when X4 has put it in once more, so the old ones alone go: none is there twice.
#[test]
fn what_is_there_comes_once() {
    let own = body(&[1, 7, 8, 7], &[7, 7]);
    assert!(is_anew(own, 7, puts(own, 2)));
    assert_eq!(all(own), [1, 0, 8, 0, 7, 7]);
}

/// A test takes the parts of what hangs on a ship out of its body, and never the last one.
#[test]
fn a_test_leaves_the_hull() {
    let own = body(&[1, 7, 1, 8], &[]);
    assert!(is_bared(own, |id| id != 1));
    assert_eq!(all(own), [1, 0, 1, 0]);
    let others = body(&[7, 8], &[]);
    assert!(!is_bared(others, |id| id != 1) && !is_bared(others, |id| id == 9));
    assert_eq!(all(others), [7, 8]);
}

/// X4 has nothing to put in for a thing: its parts are its own as before, and nothing goes.
#[test]
fn what_x4_puts_nothing_in_for_is_left() {
    let own = body(&[1, 7, 8, 7], &[]);
    assert!(!is_anew(own, 7, puts(own, 0)));
    assert!(!is_anew(own, 9, puts(own, 0)));
    assert_eq!(all(own), [1, 7, 8, 7]);
}

/// fightin2-0595wt2-rope-red: the corvette's second body had its hull alone, and its guns were at 9 and more. What has no part in it
/// is seen by what is there, not by its level; with more parts than room nothing is said.
#[test]
fn what_has_no_part_in_is_seen() {
    let room = [const { Cell::new(0) }; 4];
    let of = |own| held(own, &room).map(|all| all.iter().map(Cell::get).collect::<Vec<_>>());
    assert_eq!(of(body(&[1], &[7, 7])), Some([1].to_vec()));
    assert_eq!(of(body(&[1, 7, 7], &[])), Some([1, 7, 7].to_vec()));
    assert_eq!(of(body(&[1, 7, 7, 8, 9], &[])), None);
}

/// A part of no thing would go with the old ones: such a ship is left as it is.
#[test]
fn a_body_with_a_part_of_no_thing_is_seen() {
    assert!(has_all_named(body(&[1, 7, 8], &[])));
    assert!(!has_all_named(body(&[1, 0, 8], &[])));
}
