//! Tests of tags by their names.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::{Address, Cell};

use super::events_tests::THERE;
use super::tags::{is_first, name_in};
use super::values::{Reader, TAG, Writer, string};

/// Words of X4's memory that stay for good.
fn block(words: &[u64]) -> Address {
    Address::new(Box::leak(words.to_vec().into_boxed_slice()).as_ptr().expose_provenance())
}

/// X4's table of one PC that met these names in this order.
fn table(names: &[&'static str]) -> Address {
    let list = block(&names.iter().flat_map(|name| string(name.as_bytes())).collect::<Vec<_>>());
    let mut own = [0; 10];
    (own[8], own[9]) = (list.value() as u64, list.offset(names.len() * 32).value() as u64);
    block(&own)
}

/// X4's number for no name.
const NONE: u32 = 0;

/// What the name with this number is in `own`.
fn name(own: Address, number: u32) -> Option<Vec<u8>> {
    name_in(own, NONE, number).map(|name| name.bytes().to_vec())
}

/// ring12-places-0591: the same names on two PCs, two of them met the other way round. The number of one says the other name there.
#[test]
fn a_number_is_another_name_where_names_were_met_otherwise() {
    let long = "a_name_that_does_not_stand_in_its_string";
    let (here, there) = (table(&["", "dock_s", long]), table(&["", long, "dock_s"]));
    assert_eq!(name(here, 1), Some(b"dock_s".to_vec()));
    assert_eq!(name(there, 1), Some(long.as_bytes().to_vec()));
    assert_eq!(name(there, 2), name(here, 1));
}

/// X4's number for none is told as a name without letters, and one the table does not have is not told.
#[test]
fn no_name_is_no_letters_and_a_strange_number_nothing() {
    let own = table(&["", "dock_s"]);
    assert_eq!([name(own, NONE), name(own, 2), name(own, u32::MAX)], [Some(Vec::new()), None, None]);
}

/// What the other PC makes of a tag told by this name.
fn taken(name: &[u8]) -> [u64; 2] {
    let room = [const { Cell::new(0) }; 16];
    let mut out = Writer::new(&room, |_| None, |_| ());
    out.word(TAG);
    out.letters(name);
    let words: Vec<u8> =
        room[..out.end().expect("room")].iter().flat_map(|own| own.get().to_le_bytes()).collect();
    let (to, mut from) = (block(&[0; 2]), Reader(&words));
    assert_eq!(THERE.value(&mut from, to), Some(()));
    assert!(from.0.is_empty(), "the next value begins behind it");
    to.load_plain()
}

/// There the tag is the one with that name, also when its number is 0; without a table it is nothing.
#[test]
fn a_tag_is_taken_by_its_name() {
    assert_eq!(taken(b"dock_s"), [TAG.into(), 1]);
    assert_eq!(taken(b""), [TAG.into(), 0]);
    assert_eq!(taken(b"a_name_the_table_lacks"), [0, 0]);
}

/// Each name has one line, and past the room there are none.
#[test]
fn a_name_is_shown_once() {
    let those = [const { Cell::new(0) }; 2];
    assert_eq!([5, 5, 6, 5, 7].map(|hash| is_first(&those, hash)), [true, false, true, false, false]);
}
