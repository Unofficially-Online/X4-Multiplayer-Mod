//! Tests of whom a script's search finds in a place; the places are numbers.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::indoors::is_reached;
use super::searched::stand_ins;

/// Two rooms of a ship, the ship, and what that is in.
const COCKPIT: u32 = 1;
const DOCK: u32 = 2;
const SHIP: u32 = 3;
const BAY: u32 = 4;
const CARRIER: u32 = 5;

/// A pilot in the cockpit is in his ship, and in no other room of it. With his ship in the dock of a carrier he is in the
/// carrier only for a search that goes into the ships there.
#[test]
fn somebody_is_in_all_x4_goes_through_to_them() {
    let is_in = |place: u32, stops: u32| {
        is_reached([COCKPIT, SHIP, BAY, CARRIER].into_iter(), place, |own| own == stops)
    };
    assert!(is_in(COCKPIT, 0) && is_in(SHIP, 0) && is_in(CARRIER, 0));
    assert!(!is_in(DOCK, 0));
    assert!(is_in(COCKPIT, SHIP) && is_in(SHIP, SHIP));
    assert!(!is_in(BAY, SHIP) && !is_in(CARRIER, SHIP));
    assert!(!is_reached([].into_iter(), SHIP, |_| false));
}

/// More things than one stand-in has room for all come, each once and in their order; for none nothing is gone through.
#[test]
fn all_come_however_many_there_are() {
    for many in [0, 1, 128, 129, 300] {
        let things = (0..many).map(|own| Address::new(0x1000 + own * 8));
        let (mut seen, mut walks) = (Vec::new(), 0);
        stand_ins(things.clone(), |zone| {
            let children = zone.offset(0xa8).load_plain::<Address>();
            let last = children.offset(0x10).load_plain::<usize>() - 0x20;
            let [first, end] = Address::new(last).load_plain::<[usize; 2]>();
            seen.extend((first..end).step_by(8).map(|at| Address::new(at).load_plain::<Address>()));
            walks += 1;
        });
        assert_eq!((seen, walks), (things.collect::<Vec<_>>(), many.div_ceil(128)));
    }
}
