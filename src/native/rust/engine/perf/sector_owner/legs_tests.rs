//! Tests of the line that says how a far ship is on its way.
extern crate std;

use std::vec::Vec;

use x4::data::{navigation_agent, pathing_state};
use x4::{Address, Cell};

use super::legs::{Followed, SHIPS, kept, words};
use super::onward::BY_TURNS;

/// Room for `bytes`, all 0.
fn room(bytes: usize) -> Vec<Cell<u64>> {
    (0..bytes / 8).map(|_| Cell::new(0)).collect()
}

/// Where that is.
fn at(own: &[Cell<u64>]) -> Address {
    Address::new(own.as_ptr() as usize)
}

/// Whatever is otherwise of a ship's way is seen in its own number of the line, and nowhere else.
#[test]
fn each_thing_has_its_number() {
    let (bank, model) = (room(pathing_state::BANK_SIZE as usize), room(0x270));
    let before = words(at(&bank), at(&model));
    let changed = |own: &[Cell<u64>], offset: usize| {
        let word = at(own).offset(offset);
        word.store_plain::<u32>(9);
        let after = words(at(&bank), at(&model));
        word.store_plain::<u32>(0);
        (0..after.len()).filter(|&which| after[which] != before[which]).collect::<Vec<_>>()
    };
    for (offset, which) in [(0, 0), (4, 0), (8, 1), (0x48, 1)] {
        assert_eq!(changed(&bank, offset), [which], "bank {offset:x}");
    }
    let legs = [
        (0x88, 2),
        (0x8c, 2),
        (0x90, 3),
        (0x9c, 3),
        (0x98, 4),
        (0xa8, 4),
        (0x80, 5),
        (0x70, 6),
        (0x74, 6),
        (0x6c, 7),
        (0x94, 7),
    ];
    for (offset, which) in legs {
        assert_eq!(changed(&model, offset), [which], "model {offset:x}");
    }
}

/// The number of the two banks' rows: the same on two PCs whichever bank each reads, another one when a row is otherwise or the
/// two have changed places, and nothing of what no turn tells.
#[test]
fn the_rows_of_both_banks_in_one_number() {
    let made = |read: usize, rows: [u32; 2], untold: u32| {
        let own = room(0xf90);
        let bank = |which: usize| {
            at(&own).offset(navigation_agent::STATE_BANKS + which * pathing_state::BANK_SIZE as usize)
        };
        for (which, row) in [(read, rows[0]), (1 - read, rows[1])] {
            bank(which).offset(BY_TURNS.end - 8).store_plain::<u32>(row);
            bank(which).offset(BY_TURNS.end - 4).store_plain::<u32>(untold);
        }
        kept(at(&own), bank(read))
    };
    assert_eq!(made(0, [5, 6], 1), made(1, [5, 6], 2));
    assert_ne!(made(0, [5, 6], 1), made(0, [6, 5], 1));
    assert_ne!(made(0, [5, 6], 1), made(0, [5, 7], 1));
}

/// A ship that is followed has a line for each of its full updates, and once; no other one has.
#[test]
fn each_turn_of_a_ship_is_told_once() {
    let own = Followed::new();
    assert!(!own.is_new(0, 5), "no ship is nobody's key");
    own.set(0, 0x8de3f, 7);
    own.set(SHIPS - 1, 0x12, 7);
    assert_eq!(own.keys().collect::<Vec<_>>(), [0x8de3f, 0x12]);
    assert_eq!([7, 9, 9, 11].map(|time| own.is_new(0x12, time)), [false, true, false, true]);
    assert_eq!([own.is_new(0x8de3f, 9), own.is_new(0x13, 9)], [true, false]);
    own.ends();
    assert!(own.keys().next().is_none() && !own.is_new(0x12, 13));
}
