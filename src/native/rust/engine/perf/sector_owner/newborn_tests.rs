//! What the record of a ship just made says, and from when on it counts.
extern crate std;

use std::vec::Vec;

use super::newborn::{Notes, has_told, is_settled, with};
use super::passing::names_at;
use super::records::{DOORS, NEW_SHIP};

/// It names the ship and nothing else, and one part does it.
#[test]
fn its_record_names_the_ship_and_has_one_door() {
    assert_eq!(names_at(NEW_SHIP), Some(0b1));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&NEW_SHIP)).count(), 1);
}

/// A PC without the ship has 115 steps and more to say so, before anybody sends it over a border by its name.
#[test]
fn a_no_comes_before_the_ship_counts() {
    assert!(!is_settled(4_321, 4_321));
    assert!(!is_settled(4_321, 4_321 + 115));
    assert!(is_settled(4_321, 4_321 + 120));
}

/// The number of all records is made of what every PC has of them, the ship and the step, so a PC without the ship has the same
/// (`go` counts it before it looks for that). Another ship, step or order is another number.
#[test]
fn the_number_of_the_records_is_of_what_every_pc_has() {
    let records = [(1_880, 0x8000_0000_0000_0001), (1_912, 0x8002_fce0_c5a0_e62e), (1_912, 0x9001)];
    let sum = |those: [(u64, u64); 3]| those.into_iter().fold(0, |sum, (tick, key)| with(sum, tick, key));
    let [first, second, third] = records;
    assert_eq!(sum(records), sum([first, second, third]));
    assert_ne!(sum(records), sum([first, third, second]));
    assert_ne!(sum(records), sum([(1_881, first.1), second, third]));
    assert_ne!(sum(records), sum([(first.0, 0x8000_0000_0000_0003), second, third]));
}

/// Nothing was told: no ship is everybody's.
#[test]
fn without_a_record_no_ship_is_everybodys() {
    assert!(!has_told(0));
    assert!(!has_told(0x8000_0000_0000_0001));
}

/// The step's beginning notes a ship on X4's main thread, where no record can be kept, and the work behind the step takes it on the
/// MoveWorker: every ship once, also one noted while others are taken, and none that found no place.
#[test]
fn what_one_thread_notes_the_other_takes_once() {
    const SHIPS: u64 = 5_000;
    static NOTED: Notes = Notes::new();
    let maker = std::thread::spawn(|| {
        for ship in 1..=SHIPS {
            while !NOTED.add(ship) {
                std::thread::yield_now();
            }
        }
    });
    let mut taken = Vec::new();
    while taken.len() < SHIPS as usize {
        taken.extend(NOTED.take());
    }
    assert!(maker.join().is_ok());
    taken.sort_unstable();
    assert!(taken.into_iter().eq(1..=SHIPS));
    assert_eq!(NOTED.take().count(), 0);
    // Without anybody to take them there is a place for 128, and the next one is refused.
    assert_eq!((1..=200).filter(|&ship| NOTED.add(ship)).count(), 128);
    assert!(NOTED.take().eq(1..=128));
}
