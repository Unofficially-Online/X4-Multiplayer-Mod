//! Tests of what a hit breaks off a crystal.
extern crate std;

use core::mem::offset_of;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Address;

use super::Decides;
use super::chipped::{Falls, Stand, TABLE, Table, falls, stand};
use super::records::{CHIPPED, DOORS};

/// The record has one door, and what it makes has numbers all PCs share: the owner has not made it before.
#[test]
fn a_hit_has_a_door() {
    let mut doors = DOORS.iter().filter(|door| (door.first..=door.last).contains(&CHIPPED));
    assert!(doors.next().is_some_and(|door| !door.own_numbers));
    assert!(doors.next().is_none());
}

/// THE FAULT: the piece lay on the owner's PC alone. Now every PC is told, and a PC that does not work the sector out breaks
/// nothing off by itself. What is no crystal, and a sector everybody works out, stay as X4 has them.
#[test]
fn the_owner_tells_what_comes_off() {
    assert_eq!(falls(Decides::Here, true), Falls::Told);
    assert_eq!(falls(Decides::Elsewhere, true), Falls::Nothing);
    assert_eq!(falls(Decides::Everyone, true), Falls::AsX4s);
    for who in [Decides::Everyone, Decides::Here, Decides::Elsewhere] {
        assert_eq!(falls(who, false), Falls::AsX4s);
    }
}

/// What X4's function reads of a thing, and what it calls, is where X4 looks for it (0x5236b0): the name of its own list, whether
/// something may fall, and the slots 959 and 960.
#[test]
fn what_stands_there_is_where_x4_looks() {
    assert_eq!(offset_of!(Stand, table), 0);
    assert_eq!(offset_of!(Stand, list), 0x2c8);
    assert_eq!(offset_of!(Stand, may_fall), 0x2d0);
    assert_eq!(offset_of!(Table, has_word), 0x1df8);
    assert_eq!(offset_of!(Table, lays), 0x1e00);
}

/// What the function below was given.
static LIST: AtomicUsize = AtomicUsize::new(0);

/// X4's steps over a thing, by the addresses it has in its code: its list, whether it has a word of its own, and the way to the
/// function that lays.
fn as_x4_does(thing: Address) {
    let list = thing.offset(0x2c8).load_plain::<usize>();
    LIST.store(list, Relaxed);
    let table = thing.load_plain::<Address>();
    let has_word = table.offset(0x1df8).load_plain::<Address>();
    let has_word = has_word.as_c_fn::<extern "C" fn(Address) -> u8>().unwrap();
    assert_eq!(has_word(thing), 0);
    let none = [0usize; 3];
    let pieces = Address::new(none.as_ptr().expose_provenance());
    let lays = table.offset(0x1e00).load_plain::<Address>();
    let lays = lays.as_c_fn::<extern "C" fn(Address, Address, u8, u8, u8, Address, u8)>().unwrap();
    lays(thing, pieces, 1, 1, 1, Address::NULL, 0);
}

/// A PC without the rock goes the same way through X4's function, by the told list, and lays nothing.
#[test]
fn a_pc_without_the_rock_goes_the_same_way() {
    let own = stand(Address::NULL, 0x1234_5678_9abc, 0xffff_ff7c_6c1f_6902);
    as_x4_does(Address::new((&raw const own).expose_provenance()));
    assert_eq!(LIST.load(Relaxed), 0x1234_5678_9abc);
    assert_eq!(size_of_val(&TABLE), 961 * 8);
}
