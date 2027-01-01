//! Tests of the list of who holds what. What X4 does with its count no test without a game shows.
extern crate std;

use std::vec::Vec;

use super::holders::{List, MOST, NAMES, ROOM, held_by, packed, parts};
use super::records::{DOORS, HOLDERS};

/// So many things, each held by another number.
fn things(many: u64) -> Vec<(u64, u32)> {
    (0..many).map(|own| (0xffff_ff81_0000_0000 | own + 1, own as u32 % 3 + 1)).collect()
}

/// The record has one door, and makes nothing with a number of this PC's own.
#[test]
fn the_record_has_a_door() {
    let mut doors = DOORS.iter().filter(|door| (door.first..=door.last).contains(&HOLDERS));
    assert!(doors.next().is_some_and(|door| !door.own_numbers));
    assert!(doors.next().is_none());
}

/// A list comes out as it was told, whatever its length, and counts only when it is whole.
#[test]
fn a_list_counts_when_it_is_whole() {
    for many in [0, 1, 5, 6, 7, 70, ROOM as u64] {
        let all = things(many);
        let list = List::<ROOM>::new();
        assert!(list.all().is_none(), "nobody told one");
        for part in 0..parts(all.len()) {
            assert!(list.all().is_none(), "{many} things, {part} parts came");
            list.hears(&packed(0xbdb48, &all, 0x1_2345, part));
        }
        let came: Vec<_> = list.all().expect("it is whole").iter().map(|own| own.get()).collect();
        assert_eq!(came, all);
    }
    assert_eq!([0, 1, NAMES, NAMES + 1, ROOM].map(parts), [1, 1, 1, 2, ROOM / NAMES]);
}

/// The next look's list takes the place of the one before, also of one that did not come whole.
#[test]
fn the_last_look_counts() {
    let (before, now) = (things(20), things(8));
    let list = List::<ROOM>::new();
    (0..3).for_each(|part| list.hears(&packed(0xbdb48, &before, 7_100, part)));
    assert!(list.all().is_none());
    (0..2).for_each(|part| list.hears(&packed(0xbdb48, &now, 7_160, part)));
    assert_eq!(list.all().map(|all| all.len()), Some(8));
    // As many things in another look: its step tells them apart.
    list.hears(&packed(0xbdb48, &now, 7_220, 0));
    assert!(list.all().is_none());
    list.hears(&packed(0xbdb48, &now, 7_220, 1));
    assert_eq!(list.all().map(|all| all.len()), Some(8));
}

/// What is not named is held by nobody, and more than a record can say is the most it can.
#[test]
fn who_is_not_named_is_held_by_nobody() {
    let all = [(0xffff_ff81_ff8a_718c, 1), (0x8001_1111, 99)];
    let list = List::<ROOM>::new();
    list.hears(&packed(0xbdb48, &all, 7_460, 0));
    let came = list.all().expect("it is whole");
    assert_eq!([all[0].0, all[1].0, 0x1234].map(|key| held_by(came, key)), [1, MOST, 0]);
}
