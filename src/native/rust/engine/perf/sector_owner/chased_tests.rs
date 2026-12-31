//! Who flies after whom, with a list and an Agent of our own.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::chased::{Chase, Chases, Notes, Places, WAYS, is_after, is_over, ways_of};

/// The last one sent comes first, one sent twice is there once, and another target's are not told.
#[test]
fn those_sent_after_a_ship_are_noted() {
    let notes: Notes<1> = Notes::new();
    let after = |target: u64| notes.after(target).collect::<Vec<_>>();
    for (ship, target) in [(1, 90), (2, 90), (3, 91), (1, 90)] {
        notes.add(ship, target);
    }
    assert_eq!(after(90), [1, 2]);
    assert_eq!(after(91), [3]);
    assert!(after(92).is_empty() && after(0).is_empty());
    notes.clear();
    assert!(after(90).is_empty());
}

/// Those noted last stay.
#[test]
fn a_full_place_forgets_the_oldest() {
    let notes: Notes<1> = Notes::new();
    (1..=WAYS as u64 + 2).for_each(|ship| notes.add(ship, 90));
    let all: Vec<u64> = notes.after(90).collect();
    assert_eq!(all.len(), WAYS);
    assert_eq!((all[0], all[WAYS - 1]), (WAYS as u64 + 2, 3));
}

/// A target counts in the way a ship flies and in the one it flies next, and only at the place X4 has it in a point.
#[test]
fn a_ship_flies_after_what_a_point_of_its_way_is_on() {
    const POINT: usize = 0x90 / 8;
    let mut own = Box::new([0u64; 0xf90 / 8]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let nobody = |_| 0;
    assert!(!is_after(agent, 5, nobody), "it has no way");
    let mut flown = [0u64; 2 * POINT];
    let mut next = [0u64; POINT];
    flown[POINT + 2] = 5;
    flown[3] = 6;
    next[2] = 7;
    for (list, way) in [(0x6a8, &flown[..]), (0x6c0, &next[..])] {
        let first = way.as_ptr() as usize;
        agent.offset(list).store_plain::<usize>(first);
        agent.offset(list + 8).store_plain::<usize>(first + way.len() * 8);
    }
    assert_eq!([5, 6, 7].map(|target| is_after(agent, target, nobody)), [true, false, true]);
    // 7 is a turret of the ship 6, and a place in space is nobody's
    let turret = |own| if own == 7 { 6 } else { 0 };
    assert_eq!([5, 6, 7, 0].map(|target| is_after(agent, target, turret)), [true, true, true, false]);
    assert_eq!(ways_of(agent).collect::<Vec<_>>(), [0, 5, 7], "what is noted of a chase under way");
}

/// A sector that every PC works out from now on is told once, and again when it had an owner in between.
#[test]
fn a_sector_is_new_when_it_was_not_open_before() {
    let of = |all: &[usize]| {
        let mut own = Places::default();
        all.iter().for_each(|&at| own.add(at));
        own
    };
    let [first, then] = [of(&[0, 70]), of(&[0, 63, 159])];
    let new = then.since(&first);
    assert_eq!([0, 63, 70, 159].map(|at| new.has(at)), [false, true, false, true]);
    assert!(then.since(&then) == Places::default());
    assert!(first.since(&then).has(70), "it had an owner in between");
    assert!(!of(&[5_000]).has(5_000), "there is no such place");
}

/// It waits for a record for some steps, and not at all where no turn tells what became of it.
#[test]
fn a_way_waits_no_longer_than_that() {
    assert!(!is_over(100, 110, true));
    assert!(!is_over(100, 160, true));
    assert!(is_over(100, 161, true));
    assert!(is_over(100, 100, false));
}

/// A chase counts as one that comes up only while the target is in a highway, and those the notes do not have are told apart.
#[test]
fn a_look_tells_a_chase_nobody_noted_from_none_at_all() {
    let mut all = Chases::default();
    let own = Chase { is_in: false, is_next: true, is_part: true, is_noted: false };
    all.add(700, own, || unreachable!("no name is made of a chase outside a highway"));
    assert_eq!(all, Chases { counts: [1, 0, 0, 0, 0], since: 0, last: [0; 2] });
    all.add(710, Chase { is_in: true, is_part: false, is_noted: true, ..own }, || [7, 90]);
    all.add(720, Chase { is_in: true, is_next: false, ..own }, || [8, 91]);
    assert_eq!(all, Chases { counts: [3, 2, 1, 1, 1], since: 710, last: [8, 91] });
}
