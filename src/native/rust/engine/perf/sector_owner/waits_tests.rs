//! Whose updates at a gate are not counted, with Agents of our own.
extern crate std;

use std::boxed::Box;

use x4::Address;

use super::delays::BORDERS;
use super::waits::{begin_anew, begins, ends, has, is_ask, is_own, take_back_asks};

/// Bytes of an Agent, as words.
const AGENT: usize = 0xf90 / 8;
/// Where the count (+0xf6c) and the flag (+0xf7a) stand, as halves of a word and bytes.
const COUNT: usize = 0xf6c / 4;
/// See `COUNT`.
const FLAG: usize = 0xf7a;

/// Only a ship that waits for its transition counts anew, and nothing beside the count changes.
#[test]
fn a_ship_that_waits_has_not_waited() {
    let mut own = Box::new([0u64; AGENT]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    agent.offset(COUNT * 4).store_plain::<[u32; 2]>([9, 0x55]);
    assert!(!begin_anew(agent), "it does not wait");
    assert_eq!(agent.offset(COUNT * 4).load_plain::<[u32; 2]>(), [9, 0x55]);
    agent.offset(FLAG).store_plain::<u8>(1);
    assert!(begin_anew(agent));
    assert_eq!(agent.offset(COUNT * 4).load_plain::<[u32; 2]>(), [0, 0x55]);
    assert_eq!(agent.offset(FLAG).load_plain::<u8>(), 1, "it waits on");
}

/// Where the two banks of the ask stand (+0xed0, +0xee0), as words.
const ASKS: [usize; 2] = [0xed0 / 8, 0xee0 / 8];

/// An ask for a zone of the sector is taken back in both banks; one for another sector stays, with what waits for it.
#[test]
fn only_the_ask_for_a_zone_of_the_sector_is_taken_back() {
    let mut own = Box::new([0u64; AGENT]);
    own[ASKS[0]] = 5;
    own[ASKS[0] + 1] = 0x77;
    own[ASKS[1]] = 6;
    let agent = Address::new(own.as_mut_ptr() as usize);
    agent.offset(FLAG).store_plain::<u8>(1);
    assert!(!take_back_asks(agent, |space| space == 9), "it asks for another sector");
    assert_eq!(agent.offset(FLAG).load_plain::<u8>(), 1);
    assert!(take_back_asks(agent, |space| space == 6));
    assert_eq!(agent.offset(FLAG).load_plain::<u8>(), 0);
    assert_eq!(ASKS.map(|at| agent.offset(at * 8).load_plain::<u64>()), [5, 0]);
    assert_eq!(agent.offset(ASKS[0] * 8 + 8).load_plain::<u64>(), 0x77);
    assert!(!take_back_asks(agent, |space| space == 6), "nothing is left to take back");
}

/// Only the event a flight asked for says so: X4's flights write 0x101 at +0x30, everybody else 0x100.
#[test]
fn an_ask_is_known_by_its_event() {
    let mut own = [0u64; 7];
    let event = Address::new(own.as_mut_ptr() as usize);
    event.offset(0x30).store_plain::<u16>(0x100);
    assert!(!is_ask(event), "a script's order, or X4's own look");
    event.offset(0x30).store_plain::<u16>(0x101);
    assert!(is_ask(event));
}

/// A ship waits from the moment its crossing is kept back until the record is done, however often X4 asks. How long that was
/// is counted once, from its first ask of this PC, on the PC whose ship it is.
#[test]
fn a_ship_waits_until_its_record() {
    for (ship, tick) in [(7, 100), (9, 101), (7, 102), (15, 50)] {
        begins(ship, tick, true);
    }
    begins(13, 60, false);
    begins(11, 80, false);
    begins(11, 103, true); // its sector is this PC's now
    begins(9, 104, false);
    // One that is not to die after all asks anew only where its sector is this PC's.
    assert_eq!([7, 9, 11, 13, 8].map(is_own), [true, true, true, false, false]);
    ends(7, 70, 125, true);
    assert!(!is_own(7));
    assert_eq!([7, 9, 11, 13, 15].map(has), [false, true, true, true, true]);
    ends(7, 70, 126, true);
    ends(11, 110, 110, true);
    ends(9, 90, 111, true);
    ends(13, 130, 500, true);
    ends(15, 150, 900, false); // its sector went to another PC
    assert_eq!([13, 15].map(has), [false; 2]);
    assert_eq!([7, 9, 11, 13].map(has), [false; 4]);
    assert_eq!(BORDERS.all(), ([3, 1, 25 + 7 + 10, 25], 70));
}
