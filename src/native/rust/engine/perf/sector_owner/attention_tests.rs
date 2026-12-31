//! How near somebody is to a thing, out of what the list has of it and of all it is in.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;
use x4::data::component;

use super::attention::Kind::{Inherits, Inner, Outer};
use super::attention::{
    THINGS, chain, covers, has_its_own, is_in_world, is_inside, leads_to_rooms, level_of, near_rooms,
};
use super::struck::Times;

/// A person has the nearness of the room, a room that was told its own, whatever the station's is.
#[test]
fn what_was_told_of_the_nearest_counts() {
    let station = (Some(9), Outer);
    assert_eq!(level_of([(None, Inherits), (Some(11), Inner), station].into_iter()), (11, true));
    assert_eq!(level_of([(Some(10), Inner), station].into_iter()), (10, true));
    assert_eq!(level_of([station, (Some(8), Outer)].into_iter()), (9, true));
}

/// Nobody is in a room that was never told, or in the next one: it is as near as the station, at most `nearby`.
#[test]
fn an_untold_room_is_as_near_as_its_station() {
    let of = |station: i32| level_of([(None, Inherits), (None, Inner), (Some(station), Outer)].into_iter());
    assert_eq!((of(11), of(9), of(7), of(4)), ((9, false), (9, false), (7, false), (4, false)));
}

/// Of a thing by itself that was never told a script hears that it is in the sector, or less when that is so.
#[test]
fn an_untold_thing_is_in_the_sector() {
    assert_eq!(level_of([(None, Outer), (Some(8), Outer)].into_iter()), (5, false));
    assert_eq!(level_of([(None, Outer), (Some(3), Outer)].into_iter()), (3, false));
    assert_eq!(level_of([(None, Inherits), (None, Inherits)].into_iter()), (5, false));
    assert_eq!(level_of(core::iter::empty()), (5, false));
}

/// A script gets this PC's own level of a thing in no world and in a place every PC works out, but never of somebody told of: on
/// their way each PC has them elsewhere.
#[test]
fn whoever_is_told_of_is_where_they_were_told_to_be() {
    assert!(has_its_own(1, false, false) && has_its_own(9, false, true) && !has_its_own(9, false, false));
    let mut all = [1, 5, 9, 11].into_iter().flat_map(|level| [(level, false), (level, true)]);
    assert!(all.all(|(level, is_everybodys)| !has_its_own(level, true, is_everybodys)));
}

/// All the things of a long game have a place in the list, with room for half as many again.
#[test]
fn a_long_game_has_room() {
    static ALL: Times<THINGS> = Times::new();
    let things = || (1..=30_000_u64).map(|slot| slot * 3 | (slot % 7) << 25); // as X4 numbers them: a place, how often it was given
    assert_eq!(things().filter(|&own| !ALL.tell((own, 100, 5.0), |_| false)).count(), 0);
    assert!(things().all(|own| ALL.told(own, 100) == Some(5.0)));
}

/// X4's number for `attention`, and no other of its neighbours.
#[test]
fn one_property_is_answered() {
    assert!(covers(0x41) && !covers(0x40) && !covers(0x42));
}

/// The walk from a thing over all it is in ends at the one that is in nothing, and reads nothing behind it: there X4 ended.
#[test]
fn a_walk_ends_at_the_last_parent() {
    const WORDS: usize = component::PARENT.offset / 8 + 1;
    let at = |own: &[u64; WORDS]| Address::new(own.as_ptr() as usize);
    let universe = [0; WORDS];
    let sector = [at(&universe).value() as u64; WORDS];
    let ship = [at(&sector).value() as u64; WORDS];
    assert!(chain(at(&ship)).eq([at(&ship), at(&sector), at(&universe)]));
    assert!(!chain(at(&ship)).any(|own| own == Address::new(8)));
    assert_eq!(chain(Address::NULL).count(), 0);
}

/// X4's question to a made up room, to a walkable module,
pub(super) extern "C" fn is_a_room(_: Address, class: i32) -> i32 {
    (class == 0x54).into()
}

/// See above.
extern "C" fn is_a_module(_: Address, class: i32) -> i32 {
    (class == 0x78).into()
}

/// to a nav context, to a hall of a station
extern "C" fn is_a_context(_: Address, class: i32) -> i32 {
    (class == 0x47).into()
}

/// See above.
extern "C" fn is_a_hall(_: Address, class: i32) -> i32 {
    (class == 0x73).into()
}

/// and to anything else.
extern "C" fn is_nothing(_: Address, _: i32) -> i32 {
    0
}

/// A made up thing somebody is so near to, with what hangs in it; it stays.
pub(super) fn thing(is_class: extern "C" fn(Address, i32) -> i32, level: i32, within: &[Address]) -> Address {
    let within: &'static [Address] = Box::leak(within.to_vec().into_boxed_slice());
    let first = within.as_ptr() as usize;
    let block: &'static [usize; 4] = Box::leak(Box::new([first, first + within.len() * 8, 0, 0]));
    let first = block.as_ptr() as usize;
    let list: &'static [usize; 5] = Box::leak(Box::new([0, first, first + 32, 0, 0]));
    let mut table = vec![0_usize; component::slot::IS_CLASS.0 as usize + 1];
    table[component::slot::IS_CLASS.0 as usize] = is_class as usize;
    let mut own = vec![0_usize; component::CHILDREN.max(component::ATTENTION.offset) / 8 + 1];
    own[0] = Box::leak(table.into_boxed_slice()).as_ptr() as usize;
    own[component::CHILDREN / 8] = list.as_ptr() as usize;
    let own = Address::new(Box::leak(own.into_boxed_slice()).as_mut_ptr() as usize);
    own.offset(component::ATTENTION.offset).store_plain::<i32>(level);
    own
}

/// All rooms aboard that somebody is near to are found, also a cell that hangs on a nav context, and one on that of a hall; none that
/// is far, nothing that is no room, and nothing in the ship that lies in the dock.
#[test]
fn a_cell_is_a_room_of_the_ship() {
    let [cell, cabin] = [thing(is_a_room, 9, &[]), thing(is_a_room, 5, &[])];
    let context = thing(is_a_context, 9, &[cell, cabin]);
    let docked = thing(is_nothing, 9, &[thing(is_a_room, 9, &[])]);
    let bay = thing(is_a_module, 9, &[docked]);
    let dock = thing(is_a_module, 9, &[bay]);
    let bridge = thing(is_a_room, 11, &[]);
    let ship = thing(is_nothing, 11, &[thing(is_nothing, 9, &[]), bridge, context, dock]);
    let found = |own: Address, deep: u32| {
        let mut all = Vec::new();
        near_rooms(own, deep, false, &mut |room, is_behind| all.push((room, is_behind)));
        all
    };
    assert_eq!(found(ship, 6), [(bridge, false), (cell, true), (dock, false), (bay, false)]);
    assert_eq!(found(ship, 1), [(bridge, false), (dock, false)]);
    assert!(found(ship, 0).is_empty());
    let station = thing(is_nothing, 9, &[thing(is_a_hall, 9, &[context])]);
    assert_eq!(found(station, 6), [(cell, true)]);
    assert!(found(station, 2).is_empty());
}

/// A room that a script took out of its ship is still there, and hangs in no world: that is X4's own mark, and not that no sector is
/// found, for a ship on its way between two sectors is in none either.
#[test]
fn a_room_taken_out_is_in_no_world() {
    let room = thing(is_a_room, 9, &[]);
    let mark = room.offset(component::IN_UNIVERSE.offset);
    mark.store_plain::<u8>(1);
    assert!(is_in_world(room));
    mark.store_plain::<u8>(0);
    assert!(!is_in_world(room) && chain(room).eq([room]));
}

/// The way to the rooms goes through a dock, a hall of a station and a nav context, and not into a ship in a dock, a person or a
/// crate. The class numbers are X4's, each with those above it.
#[test]
fn rooms_are_behind_what_is_no_room() {
    let way = |classes: &[i32]| leads_to_rooms(|class| classes.contains(&class));
    assert_eq!((way(&[0x27, 0x78, 0x73, 0x24]), way(&[0x28, 0x54])), (Some(true), Some(true)));
    assert_eq!((way(&[0x73, 0x24]), way(&[0x47, 0x24])), (Some(false), Some(false)));
    assert_eq!((way(&[0x75, 0x6f, 0x24]), way(&[0x6f, 0x78])), (None, None));
    assert_eq!((way(&[0x48, 0x2c]), way(&[0x24, 0x4d]), way(&[])), (None, None, None));
}

/// A room and a nav context are inside; a bay, a module of a station and a ship are where something that flies can touch them.
#[test]
fn a_bay_is_not_inside() {
    let inside = |classes: &[i32]| is_inside(|class| classes.contains(&class));
    assert!(inside(&[0x54, 0x24]) && inside(&[0x47, 0x24]));
    assert!(!inside(&[0x28, 0x54]) && !inside(&[0x27, 0x78, 0x73]) && !inside(&[0x75, 0x6f]) && !inside(&[]));
}
