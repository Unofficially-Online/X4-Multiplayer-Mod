//! Tests of the rows of whose scripts every PC ran in a step.
extern crate std;

use std::string::String;
use std::vec::Vec;

use x4::Row;

use super::woken::{Of, Ships};

/// The ships of `all`, each with its four numbers, and how many there were.
fn shown<const N: usize>(all: &Ships<N>) -> (Vec<String>, u64) {
    let mut text = [0u8; 512];
    let mut row = Row::begin(&mut text);
    let ships = all.take(&mut row, 0, N);
    let length = usize::try_from(row.end()).expect("it has room");
    let row = String::from_utf8(text[..length].to_vec()).expect("letters");
    let of = row.trim_start().strip_prefix("of=").expect("its name");
    let mut each: Vec<String> = of.split_terminator(',').map(String::from).collect();
    each.sort();
    (each, ships)
}

/// Two PCs whose scripts did the same have the same ships, in whatever order they ran, and a step has nothing of the one before.
#[test]
fn the_order_does_not_show() {
    let (one, two): (Ships<8>, Ships<8>) = (Ships::new(), Ships::new());
    let did = [
        (0x98d3b, Of::Begins(5)),
        (0x98d3b, Of::Ends(6)),
        (0x7fcb9, Of::Begins(7)),
        (0x7fcb9, Of::Writes(8)),
        (0x98d3b, Of::Begins(9)),
    ];
    did.iter().for_each(|&(key, what)| one.add(key, what));
    did.iter().rev().for_each(|&(key, what)| two.add(key, what));
    let (ships, count) = shown(&one);
    assert_eq!((&ships, count), (&shown(&two).0, 2));
    assert!(ships[1].starts_with("98d3b:2:"), "it began twice");
    assert_eq!(shown(&one), (Vec::new(), 0));
}

/// Dice thrown once more show in the number of how they stood, and in no other.
#[test]
fn a_throw_more_shows_where_it_belongs() {
    let numbers = |end| {
        let all: Ships<4> = Ships::new();
        [Of::Begins(5), Of::Ends(end), Of::Writes(8)].into_iter().for_each(|what| all.add(0x98d3b, what));
        shown(&all).0[0].split(':').map(String::from).collect::<Vec<_>>()
    };
    let (one, two) = (numbers(6), numbers(7));
    let unlike: Vec<usize> = (0..5).filter(|&i| one[i] != two[i]).collect();
    assert_eq!(unlike, [3]);
}

/// A ship there is no room for is counted, and so is one without a key; those that have a place keep it.
#[test]
fn what_has_no_place_is_counted() {
    let all: Ships<2> = Ships::new();
    [0xa1, 0xb2, 0xc3, 0, 0xa1].into_iter().for_each(|key| all.add(key, Of::Begins(1)));
    assert_eq!(all.left(), 2);
    let (ships, count) = shown(&all);
    assert_eq!(count, 2);
    assert!(ships[0].starts_with("a1:2:"));
}
