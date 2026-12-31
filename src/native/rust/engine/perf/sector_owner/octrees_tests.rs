//! `octrees`: what goes over the line, and how long a sector waits.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::Decides;
use super::octrees::{
    EACH, FLIES, IN_PHYSICS, NONE, RESTS, Told, are_alike, in_turn, is_asked, is_patient, read, settle,
    whose, write,
};
use super::values::Reader;

#[test]
fn an_octree_goes_over_the_line_whole() {
    let own = Told { object: 7, origin: 8, content: 9, portable: 1 << 63 | 5, class: 3, flag: 1 };
    let mut room = [0; EACH * 40];
    assert_eq!(write(&mut room, &own, [0x70, 0x80]), Some(()));
    assert_eq!(write(&mut room[40..], &Told { flag: 0, origin: 0, ..own }, [0x70, 0]), Some(()));
    assert_eq!(write(&mut [0; 39], &own, [0x70, 0x80]), None);
    let here = |key: u64| if key == 0x80 { 0x18 } else { key >> 4 };
    let mut from = Reader(&room);
    assert_eq!(read(&mut from, here), Some((0x70, Told { origin: 0x18, ..own })));
    assert_eq!(read(&mut from, here), Some((0x70, Told { flag: 0, origin: 0, ..own })));
    // The object is not here, and nor is the first one of its model: C hears that there was one.
    assert_eq!(read(&mut Reader(&room), |_| 0), Some((0x70, Told { object: 0, origin: 0, flag: 3, ..own })));
    assert_eq!(read(&mut Reader(&room[..39]), here), None);
}

/// A module died between what the first PC said and what the second did: they have another octree of the station. A slot nobody
/// plays in says nothing.
#[test]
fn all_say_the_same_of_their_octrees() {
    assert!(are_alike(&[]) && are_alike(&[0, 0]) && are_alike(&[0, 7, 0, 7]));
    assert!(!are_alike(&[7, 0, 8]) && !are_alike(&[0, 7, 7, 1]));
}

/// A sector that is handed over has its owner still, and C hears that it is looked at and whether all fly what is there; for one
/// that is everybody's nobody asks.
#[test]
fn a_sector_that_is_handed_over_is_still_its_owners() {
    let of = |own, on_the_way, is_new| whose(own, || on_the_way, || is_new);
    let both = FLIES | RESTS;
    assert_eq!([of(Decides::Here, 0, true), of(Decides::Elsewhere, 0, true)], [1, 3]);
    assert_eq!([of(Decides::Here, both, false), of(Decides::Elsewhere, both, true)], [13, 15]);
    assert_eq!([of(Decides::Here, RESTS, false), of(Decides::Elsewhere, RESTS, false)], [9, 11]);
    assert_eq!([of(Decides::Everyone, both, true), of(Decides::Everyone, both, false)], [2, 0]);
}

/// All ask for what nobody has of a station somebody is near to, and for nothing else.
#[test]
fn all_ask_for_what_a_station_near_a_player_lacks() {
    assert!(is_asked(NONE, IN_PHYSICS) && is_asked(NONE, IN_PHYSICS + 2));
    assert!(
        !is_asked(NONE, IN_PHYSICS - 1) && !is_asked(NONE + 1, IN_PHYSICS) && !is_asked(NONE + 2, IN_PHYSICS)
    );
    assert!(!is_asked(NONE - 1, IN_PHYSICS)); // it has no key
}

/// What the sector handed over first lacks comes first, what lies in a sector nobody waits for not at all, and what there is no
/// room for waits for X4's order.
#[test]
fn the_sector_that_waits_longest_gets_its_octrees_first() {
    let lacked = [(7, 0x71), (8, 0x80), (9, 0x90), (7, 0x72), (8, 0x83)];
    let turn = |waiting: &[u64], room: usize| {
        let mut to = [0; 5];
        let count = in_turn(&lacked, waiting, &mut to[..room]);
        (count, to)
    };
    assert_eq!(turn(&[8, 7], 5), (4, [0x80, 0x83, 0x71, 0x72, 0]));
    assert_eq!(turn(&[7, 8], 3), (3, [0x71, 0x72, 0x80, 0, 0]));
    assert_eq!(turn(&[], 5).0, 0);
}

/// A sector that opens once more settles anew, in its own place.
#[test]
fn a_sector_settles_once_at_a_time() {
    let all = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 2];
    let has = |at: usize| (all[at].0.load(Relaxed), all[at].1.load(Relaxed));
    assert!(settle(&all, 7, 60) && settle(&all, 8, 61) && settle(&all, 7, 90));
    assert_eq!([has(0), has(1)], [(7, 90), (8, 61)]);
    assert!(!settle(&all, 9, 99));
    all[0].0.store(0, Relaxed);
    assert!(settle(&all, 9, 99) && has(0) == (9, 99));
}

#[test]
fn a_player_who_waits_waits_less() {
    assert!(
        is_patient(100, true) && !is_patient(101, true) && is_patient(101, false) && !is_patient(601, false)
    );
}
