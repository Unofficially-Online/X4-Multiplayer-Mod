//! Tests of the row that says who works out which sector.
use x4::Row;

use super::judge::{is_due, number_of, say_owners};
use super::plan::NAMED_MAX;

/// A sector that somebody gets, gives or gives to another makes another list; the same list is the same number.
#[test]
fn a_change_of_an_owner_is_another_list() {
    let all = [(0xa5c, 1), (0x98fcb, 2)];
    let own = number_of(all.into_iter());
    assert_eq!(own, number_of(all.into_iter()));
    assert_ne!(own, 0);
    assert_ne!(own, number_of([(0xa5c, 1)].into_iter()));
    assert_ne!(own, number_of([(0xa5c, 1), (0x98fcb, 1)].into_iter()));
    assert_ne!(number_of(core::iter::empty()), 0);
}

/// Written at the first look, at every change, and else every 600 steps.
#[test]
fn it_is_written_when_it_is_another_one_and_again_later() {
    let now = number_of([(0xa5c, 1)].into_iter());
    assert!(is_due(0, now, 7) && is_due(now ^ 2, now, 601));
    assert!(!is_due(now, now, 601) && !is_due(now, now, 1_199));
    assert!(is_due(now, now, 1_200));
}

/// Each sector stands with its slot, and the longest list there can be has room in the row. X4 counts its runtime IDs up from 0: in
/// eight digits is more than any session came to.
#[test]
fn every_sector_stands_with_its_slot() {
    let mut out = [0u8; 8192];
    let mut row = Row::begin(&mut out);
    row.uint("known", 153);
    say_owners(&mut row, [(0xa5c, 1), (0x98fcb, 2)].into_iter());
    let length = row.end() as usize;
    assert_eq!(out[..length], *b"known=153 a5c/1 98fcb/2");
    let mut row = Row::begin(&mut out);
    row.uint("known", NAMED_MAX as u32).uint("owned", NAMED_MAX as u32);
    say_owners(&mut row, (0..NAMED_MAX).map(|_| (u32::MAX.into(), 8)));
    assert_eq!(row.end() as usize, "known=512 owned=512".len() + NAMED_MAX * " ffffffff/8".len());
}
