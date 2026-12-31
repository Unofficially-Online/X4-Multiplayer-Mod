//! The stations a test names.
extern crate std;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::Address;
use x4::data::component;

use super::since::{First, NONE, STATIONS, keys, tells, word_of};

#[test]
fn stations_are_named_by_their_keys() {
    assert_eq!(keys(b"29546,24bbf").collect::<Vec<_>>(), [0x29546, 0x24bbf]);
    assert_eq!(keys(b"").count(), 0);
}

#[test]
fn what_is_no_key_is_left_out() {
    assert_eq!(keys(b"0,xyz,,3eea2").collect::<Vec<_>>(), [0x3eea2]);
    assert_eq!(keys(b"1,2,3,4,5,6").count(), STATIONS);
}

/// It is nothing X4 has a class for.
extern "C" fn is_nothing(_: Address, _: i32) -> i32 {
    0
}

/// In another world the key of a station is that of another thing. Where a station has its lists this one has numbers that lead
/// nowhere, as in the game that fell.
#[test]
fn a_thing_that_is_no_station_is_not_read() {
    let mut table = vec![0_usize; component::slot::IS_CLASS.0 as usize + 1];
    table[component::slot::IS_CLASS.0 as usize] = is_nothing as usize;
    let table: &'static [usize] = Box::leak(table.into_boxed_slice());
    let mut own = vec![0x1231_usize; 0x200];
    own[0] = table.as_ptr() as usize;
    assert_eq!(word_of(Address::new(Box::leak(own.into_boxed_slice()).as_mut_ptr() as usize)), NONE);
}

/// Of all stations only those stand in a row whose first set is otherwise: behind the look, or already before it. Their targets
/// alone, or a station seen for the first time, make none.
#[test]
fn a_station_whose_seconds_stay_has_no_row() {
    let one = First { set: 7, targets: 1, is_right: true, supplies: 3, is_old: false };
    let [other, targets] = [First { set: 8, ..one }, First { targets: 2, is_right: false, ..one }];
    assert_eq!(keys(b"all").count(), 0);
    assert_eq!([tells(None, one, one), tells(Some(one), one, targets)], [None; 2]);
    assert_eq!([tells(None, one, other), tells(Some(one), one, other)], [Some(None); 2]);
    assert_eq!([tells(Some(other), one, one), tells(Some(other), one, other)], [Some(Some(8)); 2]);
}
