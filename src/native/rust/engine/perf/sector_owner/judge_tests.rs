//! Tests of the row that says who works out which sector.
use x4::Row;

use super::judge::{AT_ONCE, is_due, number_of, say_owners, say_place, since};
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

/// A sector is somebody's since the step it came to them, for as long as it stays theirs.
#[test]
fn a_sector_is_theirs_since_it_came_to_them() {
    let first = since(0, 2, 1);
    assert_eq!((first >> 4, since(first, 2, 900)), (1, first));
    let open = since(first, 0, 1_200);
    assert_eq!((open >> 4, since(open, 0, 1_300), since(open, 2, 1_400) >> 4), (1_200, open, 1_400));
}

/// What a page of the menu gets: a part of the sectors has room in one text, whatever stands there.
#[test]
fn a_part_of_the_map_has_room_in_a_text() {
    let mut out = [0u8; 8192];
    let mut row = Row::begin(&mut out);
    row.uint("known", 152).uint("first", 0);
    say_place(&mut row, 0x98fcb, [2, 0, 1_200, 340, 3, 2]);
    let length = row.end() as usize;
    assert_eq!(out[..length], *b"known=152 first=0 98fcb/2/0/1200/340/3/2");
    let mut row = Row::begin(&mut out);
    row.uint("known", 512).uint("first", AT_ONCE as u32);
    (0..AT_ONCE).for_each(|_| say_place(&mut row, u32::MAX.into(), [8, 1, 99_999_999, 99_999, 255, 255]));
    assert_eq!(row.end() as usize, "known=512 first=200".len() + AT_ONCE * " ffffffff/8/1/99999999/99999/255/255".len());
}
