//! What a ship carries for its weapons on its way from its owner to every PC, in memory laid out as X4's.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;

use super::stores::{
    EACH, Thing, Things, each_apart, goes_on, kind_at_home, nobodys, out_then, read_one, things_in, told,
    walk, write_one,
};
use super::values::Reader;

/// `all` of the thing `name`, `out` of them out.
const fn thing(name: u64, all: u32, out: u32) -> Thing {
    Thing { name, all, out }
}

/// The bytes come out as they went in, one ship after the other, and bytes that are cut are none.
#[test]
fn bytes_come_out_as_they_went_in() {
    let own = [thing(1 << 63 | 5, 40, 0), thing(7, 8, 3)];
    let mut room = [0u8; 100];
    let first = write_one(1 << 40 | 9, &own, &mut room).expect("room");
    let both = first + write_one(3, &[], &mut room[first..]).expect("room");
    let (mut from, mut things) = (Reader(&room[..both]), Things::new());
    assert_eq!(read_one(&mut from, &mut things), Some(1 << 40 | 9));
    assert_eq!(things.all(), own);
    assert_eq!(read_one(&mut from, &mut things), Some(3));
    assert!(things.all().is_empty() && from.0.is_empty());
    assert_eq!(write_one(3, &own, &mut room[..first - 1]), None);
    assert_eq!(read_one(&mut Reader(&room[..first - 1]), &mut things), None);
}

/// The records of a ship together say all it has; the first one, that there is nothing else.
#[test]
fn records_say_all_a_ship_has() {
    let own: Vec<Thing> = (1..=EACH as u64 + 1).map(|i| thing(i << 50, i as u32 * 10, i as u32)).collect();
    let records: Vec<_> = told(77, &own, true).collect();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|numbers| numbers[0] == 77 && goes_on(numbers)));
    let (mut things, mut all) = (Things::new(), vec![]);
    let first: Vec<bool> = records
        .iter()
        .map(|numbers| {
            let is_all = things_in(numbers, &mut things);
            all.extend_from_slice(things.all());
            is_all
        })
        .collect();
    assert_eq!((all, first), (own, vec![true, false]));
    let empty: Vec<_> = told(77, &[], false).collect();
    assert!(empty.len() == 1 && things_in(&empty[0], &mut things) && things.all().is_empty());
    assert!(!goes_on(&empty[0]));
}

/// Only what is not the same is changed, and what nobody told of goes with the first record alone.
#[test]
fn only_what_is_apart_changes() {
    let own = [thing(1, 5, 0), thing(2, 6, 0), thing(3, 7, 2)];
    let wanted = [thing(2, 6, 0), thing(3, 7, 0), thing(4, 1, 0)];
    let changes = |is_all: bool| {
        let mut all = vec![];
        each_apart(&own, &wanted, is_all, |own, wanted| all.push((own, wanted)));
        all
    };
    let some = [(own[2], wanted[1]), (thing(4, 0, 0), wanted[2])];
    assert_eq!(changes(false), some);
    assert_eq!(changes(true)[0], (own[0], thing(1, 0, 0)));
    assert_eq!(changes(true)[1..], some);
}

/// X4's list is walked in order, however it hangs, and one that hangs in itself has an end.
#[test]
fn x4s_list_is_walked_to_its_end() {
    let node = |left: usize, right: usize, key: u64, number: u64| {
        Box::new([0, left as u64, right as u64, 0, key, number])
    };
    let at = |node: &Box<[u64; 6]>| node.as_ptr().expose_provenance();
    let (first, last) = (node(0, 0, 10, 1), node(0, 0, 30, 3));
    let mut root = node(at(&first), at(&last), 20, 2);
    let list = [0, at(&root) as u64, 0];
    let list = Address::new(list.as_ptr().expose_provenance());
    let seen = || {
        let mut seen = vec![];
        let is_whole = walk(list, &mut |key, number| {
            seen.push((key.value(), number));
            seen.len() < 1000
        });
        (is_whole, seen)
    };
    assert_eq!(seen(), (true, vec![(10, 1), (20, 2), (30, 3)]));
    root[2] = at(&root) as u64;
    let (is_whole, seen) = seen();
    assert!(!is_whole && seen.len() < 1000);
}

/// Drones in a script's traffic stay counted as out until X4 gives them back; the rest is what was told.
#[test]
fn drones_in_a_scripts_traffic_come_back_by_themselves() {
    // Five are out here, three of them in such traffic; two of the others are told to be out, or none, or more.
    assert_eq!([2, 0, 6].map(|wanted| out_then(5, 2, wanted)), [5, 3, 9]);
    assert_eq!(out_then(4, 4, 1), 1);
}

/// A ship whose cutting part has no drones and that has 24 out (row 628): those in no traffic that builds are nobody's.
#[test]
fn drones_out_for_nothing_are_nobodys() {
    assert_eq!([(24, 0), (24, 6), (6, 6), (0, 3)].map(|(out, build)| nobodys(out, build)), [24, 18, 0, 0]);
}

/// THE FAULT (row 575): a ship counts its carriers as empty ones, and the one that flies to fetch a crate is another kind. Asked for that
/// one, no ship had any out, and nobody told it. X4 would name some carrier for a fighting drone as well: nobody asks it then.
#[test]
fn a_ship_counts_a_carrier_as_the_empty_one() {
    let [fetches, empty, fights] = [0x1000, 0x2000, 0x3000].map(Address::new);
    let counted = |is_carrier, flies, own| kind_at_home(is_carrier, flies, || own).value();
    assert_eq!(counted(true, fetches, empty), empty.value());
    assert_eq!(counted(true, empty, empty), empty.value());
    assert_eq!(counted(true, fetches, Address::NULL), fetches.value());
    assert_eq!(kind_at_home(false, fights, || unreachable!()).value(), fights.value());
}
