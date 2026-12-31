//! The first of a sector's last turns is kept whole or not at all, and only the last one of the same sector goes behind it.
extern crate std;
use std::vec::Vec;

use super::bases::{Kept, ROOM, Way, way_of};

/// Parts one after the other make a turn; until the last one is here it is none.
#[test]
fn a_turn_is_kept_when_all_its_parts_came() {
    static KEPT: Kept = Kept::new();
    assert_eq!(KEPT.whole(0), None);
    assert_eq!(KEPT.takes(5, [1, 1], b"ab"), Some(0));
    assert_eq!(KEPT.takes(6, [2, 1], b"cde"), Some(2));
    assert_eq!(KEPT.whole(5), None);
    assert_eq!(KEPT.takes(9, [3, 0], b"f"), Some(5));
    assert_eq!(KEPT.whole(5), Some(&b"abcdef"[..]));
    assert_eq!(KEPT.whole(6), None);
    // one in one piece takes its place
    assert_eq!(KEPT.takes(12, [0, 0], b"xy"), Some(0));
    assert_eq!((KEPT.whole(5), KEPT.whole(12)), (None, Some(&b"xy"[..])));
    // and nothing comes behind a whole one
    assert_eq!(KEPT.takes(13, [1, 0], b"z"), Some(0));
    assert_eq!(KEPT.takes(14, [2, 0], b"z"), None);
    assert_eq!(KEPT.whole(13), None);
}

/// A part that did not come, or no room: nothing is kept, and what follows of that turn makes nothing of it.
#[test]
fn a_turn_with_a_hole_or_without_room_is_not_kept() {
    static KEPT: Kept = Kept::new();
    assert_eq!(KEPT.takes(5, [1, 1], b"ab"), Some(0));
    assert_eq!(KEPT.takes(7, [3, 0], b"f"), None);
    assert_eq!(KEPT.takes(8, [4, 0], b"f"), None);
    assert_eq!((KEPT.whole(5), KEPT.whole(0)), (None, None));
    let most: Vec<u8> = std::vec![1; ROOM / 2];
    assert_eq!(KEPT.takes(10, [1, 1], &most), Some(0));
    assert_eq!(KEPT.takes(11, [2, 1], &most), Some(ROOM / 2));
    assert_eq!(KEPT.takes(12, [3, 0], b"f"), None);
    assert_eq!(KEPT.whole(10), None);
}

/// The first is to be kept; what comes behind it goes behind it when it is whole here and nobody came since.
#[test]
fn only_a_later_last_turn_of_the_same_sector_goes_behind_the_first() {
    let there = [0b110, 0b110];
    assert_eq!(way_of(7, false, [7, 3], true, there), Way::Whole);
    assert_eq!(way_of(7, true, [0, 0], false, there), Way::ToKeep);
    assert_eq!(way_of(7, true, [8, 3], true, there), Way::ToKeep);
    assert_eq!(way_of(7, true, [7, 3], true, there), Way::Behind(3));
    assert_eq!(way_of(7, true, [7, 3], false, there), Way::Whole);
    assert_eq!(way_of(7, true, [7, 3], true, [0b110, 0b100]), Way::Behind(3));
    assert_eq!(way_of(7, true, [7, 3], true, [0b110, 0b1110]), Way::Whole);
}
