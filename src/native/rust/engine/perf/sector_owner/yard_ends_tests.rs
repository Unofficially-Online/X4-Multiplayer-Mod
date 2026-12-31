//! What is told of a slot at a hand-over, and what follows from it. X4's own part runs in the game only.
extern crate std;
use std::vec;

use super::stores::{Thing, Things};
use super::values::Reader;
use super::yard_ends::{Slot, lasts, out_then, read_slot, write_slot};
use super::{built, yard_ends};

/// A slot of the red game's yard: what its owner had, with other drones.
fn slot(flies: u64) -> Slot {
    Slot {
        giver: 0x1_bb63,
        progress: built::progress(9, 2, 3),
        times: [250.136f64, 335.889, -1.0].map(f64::to_bits),
        flies,
    }
}

/// Slots stand one behind the other and are read as they were told, with the drones of each; bytes that end within one are none.
#[test]
fn a_slot_is_read_as_it_was_told() {
    let mut room = [0u8; 512];
    let nine = [Thing { name: 7 << 40, all: 9, out: 0 }, Thing { name: 5, all: 1, out: 0 }];
    let first = write_slot(0x1_bb7f, &slot(1), &nine, &mut room).expect("room");
    let all = first + write_slot(0xda2fe, &slot(0), &[], &mut room[first..]).expect("room");
    let mut from = Reader(&room[..all]);
    let mut drones = Things::new();
    assert_eq!(read_slot(&mut from, &mut drones), Some((0x1_bb7f, slot(1))));
    assert_eq!(drones.all(), nine);
    assert_eq!(read_slot(&mut from, &mut drones), Some((0xda2fe, slot(0))));
    assert!(drones.all().is_empty() && from.0.is_empty());
    assert_eq!(read_slot(&mut Reader(&room[..first - 1]), &mut drones), None);
    assert_eq!(write_slot(0x1_bb7f, &slot(1), &nine, &mut vec![0; first - 1]), None);
}

/// Drones whose flight ends in the hand-over are not out any longer, and those of a slot are out again with its new traffic,
/// however many X4 had given back already.
#[test]
fn drones_are_out_for_the_slots_alone() {
    assert_eq!(out_then(12, 10, 9), 11); // two are out for something else
    assert_eq!(out_then(9, 9, 9), 9);
    assert_eq!(out_then(3, 4, 0), 0);
}

/// A stage that began behind the owner's word lasts as long as X4 says from its own beginning on, and one stands still as before.
#[test]
fn a_new_stage_lasts_from_its_beginning() {
    let times = [100.5f64, 999.0, -1.0].map(f64::to_bits);
    assert_eq!(lasts(times, 42.25), [100.5f64, 142.75, -1.0].map(f64::to_bits));
}

/// A stage that goes on is one that builds; one that waits for its wares, or for a build, is none.
#[test]
fn only_a_stage_that_goes_on_builds() {
    let of = |state: u32| built::builds(built::progress(state, 1, 3));
    assert_eq!([1, 2, 4, 6, 9].map(of), [false, false, false, false, true]);
}

/// A sector without such slots tells no bytes, and that is nothing to do.
#[test]
fn nothing_told_is_nothing_done() {
    yard_ends::set(&[]);
}
