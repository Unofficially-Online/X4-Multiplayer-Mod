//! Whose orders go with a ship that crosses, and who begins behind it.
use x4::Address;
use x4::data::component::slot::{IS_CLASS, IS_REAL_CLASS};

use super::pilot::{Pilots, is_or_was_ship, is_ship};

/// THE FAULT, hollow207-0568-rooms: the wreck of a ship was in no list of ships, for X4 says that it is none.
#[test]
fn a_wreck_was_a_ship() {
    type Is = extern "C" fn(Address, i32) -> u8;
    extern "C" fn yes(_: Address, class: i32) -> u8 {
        (class == 0x75).into()
    }
    extern "C" fn no(_: Address, _: i32) -> u8 {
        0
    }
    let is = |now: Is, made: Is| {
        let mut table = [0u64; 574];
        table[IS_CLASS.offset() / 8] = now as usize as u64;
        table[IS_REAL_CLASS.offset() / 8] = made as usize as u64;
        let object = [table.as_ptr() as u64];
        let own = Address::new(object.as_ptr() as usize);
        [is_ship(own), is_or_was_ship(own)]
    };
    assert_eq!([is(yes, yes), is(no, yes), is(no, no)], [[true, true], [false, true], [false, false]]);
}

/// THE FAULT, row160-0562-suit-home: the ship player 2 flew was not among those whose orders are told, though the looks compared
/// them, so nothing could make it the same on both PCs. Its pilot does not begin: the player sits at the controls.
#[test]
fn a_ship_a_player_flies_has_its_orders_told() {
    let mut own = Pilots::new();
    own.put(0x92dab, Address::new(0x10), false);
    own.put(0xbfba5, Address::new(0x20), true);
    assert!(own.all().eq([(0x92dab, Address::new(0x10)), (0xbfba5, Address::new(0x20))]));
    assert!(own.each().eq([(0x92dab, Address::new(0x10))]));
    assert_eq!([0x92dab, 0xbfba5, 0x18653].map(|ship| own.is_flown(ship)), [false, true, false]);
    assert!(own.ships().eq([0x92dab, 0xbfba5]));
}

/// A ship with more others in its docks than there is room for says so, and those that had room are told.
#[test]
fn more_ships_than_there_is_room_for() {
    let mut own = Pilots::new();
    (1..=128).for_each(|ship| own.put(ship, Address::new(0x10), false));
    assert!(!own.more);
    own.put(129, Address::new(0x10), true);
    assert!(own.more);
    assert_eq!(own.all().count(), 128);
}
