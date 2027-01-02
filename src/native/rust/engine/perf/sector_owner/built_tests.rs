//! What is built: when a slot is due, which goes on first, which slots are the owner's own, and the walk over a station.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;
use x4::data::component;

use super::built::{
    NEVER, Slots, asks_anew, children, ends, first, is_answer, is_idle, is_over, looks, lost, more, progress,
    takes,
};
use super::lacks::{CHANGES, Did, refused};
use super::pilot::below;
use super::records::{BEGIN, BUILT, DOORS, Queue, Record};
use super::told::dock_with;

/// THE FAULT: the owner told that a stage was over, and X4 asked the end this PC had worked out, which had not come.
#[test]
fn a_stage_is_over_when_its_owner_says_so() {
    let (builds, waits) = (9, 6);
    assert_eq!(ends(builds, 6057.8, 6047.8), Some(6047.8), "it was to go on for ten seconds here");
    assert_eq!(ends(builds, 6047.8, 6047.8), None, "the same everywhere");
    assert_eq!(ends(builds, 6040.0, 6047.8), None, "over here already");
    assert_eq!(ends(waits, 6057.8, 6047.8), None, "a slot that waits for wares asks no end");
}

/// THE FAULT (the public server's world, 2 January 2027): a station that was built once took no second plan in a sector with an owner.
#[test]
fn a_slot_at_rest_takes_the_next_plan_for_its_station() {
    let (makes_ship, grows) = (1, 2);
    for idle in [1, 2] {
        assert!(
            takes(idle, None, makes_ship) && takes(idle, None, grows),
            "it has none, or that one is gone"
        );
        assert!(takes(idle, Some(grows), grows), "its last plan is done");
        assert!(!takes(idle, Some(makes_ship), makes_ship), "a ship is about to be made");
        assert!(!takes(idle, Some(makes_ship), grows) && !takes(idle, Some(grows), makes_ship));
        assert!(!takes(idle, Some(grows), 0), "nobody has the new one");
    }
    for busy in [4, 6, 9] {
        assert!(!takes(busy, None, grows) && !takes(busy, Some(grows), grows), "it builds");
    }
}

/// Words an object of the tests has: up to its second list of children.
const WORDS: usize = component::CHILDREN / 8 + 1;

/// An object with `blocks` of children; it stays.
fn object(blocks: &[&[usize]]) -> Address {
    let blocks: Vec<[usize; 4]> = blocks
        .iter()
        .map(|children| {
            let children: &'static [usize] = Box::leak(children.to_vec().into_boxed_slice());
            [children.as_ptr() as usize, children.as_ptr() as usize + children.len() * 8, 0, 0]
        })
        .collect();
    let blocks: &'static [[usize; 4]] = Box::leak(blocks.into_boxed_slice());
    let table = [0, blocks.as_ptr() as usize, blocks.as_ptr() as usize + blocks.len() * 32, 0, 0];
    let table: &'static [usize; 5] = Box::leak(Box::new(table));
    let mut own = vec![0usize; WORDS];
    own[component::CHILDREN / 8] = table.as_ptr() as usize;
    Address::new(Box::leak(own.into_boxed_slice()).as_ptr() as usize)
}

/// A ship in building is found by the dock that has it, also behind another ship and in a later block; not by one that has
/// only others, and not where no dock has it.
#[test]
fn a_ship_in_building_is_found_by_its_dock() {
    let [ship, other] = [object(&[]), object(&[])];
    let docks = [
        object(&[]),
        object(&[&[other.value()]]),
        object(&[&[], &[other.value(), ship.value()]]),
        object(&[&[ship.value()]]),
    ];
    assert_eq!(dock_with(ship, docks.into_iter()), Some(docks[2]));
    assert_eq!(dock_with(ship, docks[..2].iter().copied()), None);
    assert_eq!(dock_with(other, docks.into_iter()), Some(docks[1]));
}

/// All children are found, block by block, also behind an empty one; what has none has none.
#[test]
fn a_station_is_walked() {
    let found: Vec<usize> = children(object(&[&[], &[8, 16], &[], &[24]])).map(Address::value).collect();
    assert_eq!(found, [8, 16, 24]);
    assert_eq!(children(object(&[])).count(), 0);
    let bare = [0usize; WORDS];
    assert_eq!(children(Address::new(bare.as_ptr() as usize)).count(), 0);
}

/// All that hangs on a ship is found, each once, down to the depth asked for.
#[test]
fn what_hangs_on_a_ship_is_found_at_any_depth() {
    let drone = object(&[]);
    let dock = object(&[&[], &[drone.value()]]);
    let engine = object(&[]);
    let ship = object(&[&[engine.value(), dock.value()]]);
    let found = |depth: usize| {
        let mut all = Vec::new();
        below(ship, depth, &mut |own| all.push(own));
        all
    };
    assert_eq!(found(12), [ship, engine, dock, drone]);
    assert_eq!(found(1), [ship, engine, dock]);
    assert_eq!(found(0), [ship]);
}

/// X4's -1 is no time; a stage is over at its time and after it.
#[test]
fn a_stage_is_over_at_its_time() {
    assert!(is_over(5.0, 5.0) && is_over(4.0, 5.0));
    assert!(!is_over(5.1, 5.0) && !is_over(-1.0, 5.0));
}

/// The one that was due first goes on first, of two at once the first in the station; none is due: none.
/// The owner's own work looked at a station at the time all PCs ask for next: it alone would pass that over. Behind an
/// opening nobody has looked, and nobody does so twice.
#[test]
fn behind_an_opening_all_look_at_once() {
    let now = 1520.25;
    let (owner, other) = (now, now - 40.0);
    assert!(!looks(owner, now, false) && looks(other, now, false) && looks(owner, now, true));
    assert!([now, 0.0].into_iter().all(|time| looks(NEVER, time, false)));
    assert!(!looks(now, now, false) && looks(now, now + 0.01, false));
}

#[test]
fn the_first_due_goes_first() {
    let slots = || [1usize, 2, 3, 4].map(Address::new).into_iter();
    let due = |slot: Address| [None, Some(7.0), Some(6.0), Some(6.0)][slot.value() - 1];
    assert_eq!(first(slots(), due), Some((Address::new(3), 6.0)));
    assert_eq!(first(slots(), |_| None), None);
}

/// What a slot does, its stage and their count do not run into each other, and the number is no object's key: a record on
/// its way is looked up by those.
#[test]
fn progress_tells_stages_apart() {
    let all = [(1, 0, 0), (9, 1, 2), (9, 2, 2), (6, 2, 2), (9, 2, 46)].map(|(a, b, c)| progress(a, b, c));
    for (i, one) in all.iter().enumerate() {
        assert!(!all[..i].contains(one));
    }
    assert!(all.iter().all(|one| one >> 63 == 1));
    assert!(is_idle(all[0]) && !all[1..].iter().any(|&one| is_idle(one)));
}

/// A station asks for other wares when a build begins in it, whether those are there (9) or not (6), and when one is over (1).
/// It does not from one stage to the next, nor for a slot that only waits for its dock (2).
#[test]
fn a_station_asks_anew_at_both_ends_of_a_build() {
    assert!([(2, 6), (2, 9), (1, 9), (9, 1), (6, 1)].into_iter().all(|(before, now)| asks_anew(before, now)));
    assert!(
        ![(2, 2), (1, 1), (6, 9), (9, 9), (9, 6)].into_iter().any(|(before, now)| asks_anew(before, now))
    );
}

/// The sum differs when a slot, its stage or the order of two differs.
#[test]
fn the_sum_sees_order_and_stage() {
    let sum = |stages: &[(u64, u64, u64)]| {
        stages.iter().fold(0, |sum, &(key, before, after)| more(sum, key, before, after))
    };
    let own = sum(&[(1, 2, 3), (4, 5, 6)]);
    assert_eq!(own, sum(&[(1, 2, 3), (4, 5, 6)]));
    for other in [&[(4, 5, 6), (1, 2, 3)][..], &[(1, 2, 3), (4, 5, 7)], &[(1, 2, 3)], &[(1, 3, 2), (4, 5, 6)]]
    {
        assert_ne!(own, sum(other));
    }
}

/// The owner's own slots: each stands once, one that is done makes room, and more than there is room for is refused.
#[test]
fn own_slots_come_and_go() {
    let own = Box::new(Slots::new());
    assert!((1..=1024).all(|key| own.add(key)) && own.add(7));
    assert!(!own.add(2000) && !own.has(2000));
    own.remove(7);
    own.remove(7);
    assert!(!own.has(7) && own.has(6) && own.has(1024) && own.add(2000) && own.has(2000));
}

/// Both records have one door, and one is on its way until it is done: a slot is told once, and a script that gives it the
/// same task again meanwhile hears yes. The task's number stands there so that it is no object's key.
#[test]
fn a_told_slot_is_on_its_way() {
    for kind in [BUILT, BEGIN] {
        assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&kind)).count(), 1);
        let queue = Box::new(Queue::new());
        assert!(queue.add(Record { kind, numbers: [0x55, 1 << 63 | 0x2878, 2, 0, 0, 0, 0, 0] }, 1));
        assert!(queue.has(0x55) && !queue.has(0x56));
        assert!(queue.has(1 << 63 | 0x2878) && !queue.has(0x2878));
    }
}

/// A stage that came too late on every PC costs nothing, however many say so; where one PC alone did it, that one stops.
#[test]
fn a_stage_all_pcs_passed_stops_nobody() {
    let (went, before) = (Box::new(Did::<CHANGES>::new()), lost());
    let told = [0x4b155, 2, 3, 0, 0, 0, 0, 1447];
    assert!(!is_answer(&went, &told));
    assert!(is_answer(&went, &refused(0x4b155, 1447)) && is_answer(&went, &refused(0x4b155, 1447)));
    assert_eq!(lost(), before);
    went.add(0x4b155, 1440);
    assert!(is_answer(&went, &refused(0x4b155, 1447)));
    assert_eq!(lost(), before);
    went.add(0x4b155, 1447);
    assert!(is_answer(&went, &refused(0x4b155, 1447)));
    assert_eq!(lost(), before + 1);
}
