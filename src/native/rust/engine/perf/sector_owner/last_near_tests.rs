//! A thing that leaves the world is as near as everybody was told, on every PC.
use x4::Address;
use x4::data::{script_event_handler, value};

use super::attention::Kind::{self, Inherits, Inner, Outer};
use super::events::{FIRST, VALUES};
use super::events_tests::stays;
use super::last_near::{LEVEL, Lefts, before, level_in, put};
use super::values::VALUE;

/// The sector all of it is in.
const SECTOR: u64 = 900;
/// A station, a room of it, somebody in there.
const ALL: [(u64, Kind); 3] = [(3, Inherits), (2, Inner), (1, Outer)];

/// X4's event in the script that hears it: that a player is nearer to the thing 3 now, or farther from it. An event before
/// it left something there, and X4 writes four bytes of a level.
fn event(keyword: u32, now: u32, before: u32) -> Address {
    let script = stays(&[u64::MAX; (FIRST + VALUES * VALUE).div_ceil(8)]);
    script.offset(script_event_handler::EVENT_ID).store_plain(keyword);
    script.offset(FIRST).store_plain::<u32>(value::TYPE_COMPONENT);
    script.offset(FIRST + value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(3);
    for (i, level) in [(1, now), (2, before)] {
        script.offset(FIRST + i * VALUE).store_plain::<u32>(if level == 0 { 0 } else { LEVEL });
        script.offset(FIRST + i * VALUE + value::SCRIPT_VALUE_PAYLOAD).store_plain::<u32>(level);
    }
    script
}

/// THE FAULT, by what test-goon-0507 did at step 759: a thing left the world, and its player's PC told its scripts that the level
/// before was 8, the other PC 2.
#[test]
fn every_pc_hears_the_level_that_was_told() {
    for own in [8, 2, 0] {
        let script = event(0x4ed, 1, own);
        assert_eq!(level_in(script), Some(own));
        put(script, 7);
        assert_eq!(level_in(script), Some(7));
        assert_eq!(script.offset(FIRST + value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>(), 3, "the thing");
    }
}

/// Only what leaves the world is meant: what stays in it is its owner's to tell, and so is every other event.
#[test]
fn no_other_event_is_touched() {
    assert_eq!(level_in(event(0x4ed, 5, 8)), None);
    assert_eq!(level_in(event(0x5d2, 1, 8)), None);
}

/// Somebody who is taken out of a room hangs on nothing any longer: the level is the one looked up before.
#[test]
fn it_is_the_level_it_left_with() {
    let lefts = Lefts::<4>::new();
    lefts.add((3, SECTOR, 11, 70));
    let alone = || [(3, Inherits)].into_iter();
    assert_eq!(before(&lefts, 70, alone, |_, _| None), Some(11));
    assert_eq!(before(&lefts, 71, alone, |_, _| None), None, "that was another step");
    assert_eq!(before(&lefts, 70, || [(4, Inherits)].into_iter(), |_, _| None), None, "and another thing");
    lefts.add((3, SECTOR, 5, 70));
    assert_eq!(before(&lefts, 70, alone, |_, _| None), Some(5), "the last time counts");
}

/// A station goes with all that is in it: a room has what was told of it, somebody the level of the room.
#[test]
fn what_is_in_it_goes_with_it() {
    let lefts = Lefts::<4>::new();
    lefts.add((1, SECTOR, 9, 70));
    let told = |runtime: u64, sector: u64| (runtime == 2 && sector == SECTOR).then_some(11);
    assert_eq!(before(&lefts, 70, || ALL.into_iter(), told), Some(11));
    assert_eq!(before(&lefts, 70, || ALL.into_iter(), |_, _| None), Some(9), "nobody was in the room");
}

/// More things leave than there is room for: the last ones are known.
#[test]
fn the_last_ones_are_known() {
    let lefts = Lefts::<4>::new();
    (1..=6).for_each(|runtime| lefts.add((runtime, SECTOR, 5, 70)));
    assert!((3..=6).all(|runtime| lefts.of(runtime, 70).is_some()));
    assert!((0..=2).all(|runtime| lefts.of(runtime, 70).is_none()));
}
