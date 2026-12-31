//! Which claim of a ship counts, and what a script that every PC runs sees meanwhile.
use x4::Address;

use super::claims::{Commons, KEEPS, Kept, Mark, Opens, claim_of, unmark};

/// A ship.
const SHIP: u64 = 0x1234;
/// Another one.
const OTHER: u64 = 0x5678;
/// A script may claim it.
const FREE: Mark = Mark { is_free: true, is_claimed: false };
/// One has.
const TAKEN: Mark = Mark { is_free: false, is_claimed: true };

/// Until the record is done everybody's scripts see the ship as it was told; then as it is.
#[test]
fn a_claim_is_seen_by_all_in_the_step_of_its_record() {
    let own = Opens::<2>::new();
    assert!(own.is_empty());
    assert!(own.add(SHIP, FREE, 10));
    assert_eq!(own.of(SHIP), Some(FREE), "claimed here, free for the others");
    assert_eq!(own.of(OTHER), None);
    own.done(SHIP, TAKEN, 10);
    assert!(own.is_empty(), "now it is as it is here");
}

/// Claimed and let go again before the first record is done: two records, and each says how it stands from then on.
#[test]
fn two_changes_on_their_way_are_told_one_after_the_other() {
    let own = Opens::<2>::new();
    assert!(own.add(SHIP, FREE, 10) && own.add(SHIP, TAKEN, 12) && own.add(OTHER, TAKEN, 12));
    assert_eq!(own.of(SHIP), Some(FREE));
    own.done(SHIP, TAKEN, 10);
    assert_eq!(own.of(SHIP), Some(TAKEN), "the others have claimed it, and not let it go yet");
    own.done(SHIP, FREE, 12);
    assert_eq!((own.of(SHIP), own.of(OTHER)), (None, Some(TAKEN)));
    assert!(own.add(SHIP, FREE, 20) && !own.add(3, FREE, 20), "two have room");
}

/// A mission took the ship while the owner's claim was on its way: the owner's record is void, also when the owner has
/// changed the ship again since, and then only the later record counts.
#[test]
fn a_mission_wins_over_what_is_on_its_way() {
    let (own, all) = (Opens::<2>::new(), Commons::<4>::new());
    assert!(own.add(SHIP, FREE, 10));
    all.add(SHIP, 15, true);
    own.remove(SHIP);
    assert_eq!(all.since(SHIP, 10), Some(true), "told before the mission took it");
    assert_eq!(all.since(SHIP, 15), Some(true), "and in the same step");
    assert_eq!((all.since(SHIP, 16), all.since(OTHER, 10)), (None, None));
    assert!(own.add(SHIP, TAKEN, 20));
    own.done(SHIP, TAKEN, 10);
    assert_eq!(own.of(SHIP), Some(TAKEN), "the void one's record is not the one that is awaited");
    all.add(SHIP, 21, false);
    assert_eq!(all.since(SHIP, 10), Some(false), "the last one counts");
    for tick in 22..26 {
        all.add(OTHER, tick, true);
    }
    assert_eq!(all.since(SHIP, 10), None, "four are remembered");
}

/// THE FAULT: a ship a goal had asked a yard for stood free for a second, and another goal took it, and both had it then. It is
/// kept from the step on it begins in, until it is claimed, or nobody came for it.
#[test]
fn a_ship_that_was_asked_for_is_kept() {
    let own = Kept::<2>::new();
    assert!(!own.any(0) && !own.has(SHIP, 0) && !own.has(0, 0));
    own.add(SHIP, 100);
    assert!(own.has(SHIP, 100) && own.has(SHIP, 100 + KEEPS) && !own.has(OTHER, 100));
    assert!(!own.has(SHIP, 101 + KEEPS) && !own.any(101 + KEEPS), "nobody came for it");
    own.add(OTHER, 110);
    assert!(own.take(SHIP, 120) && !own.take(SHIP, 120), "claimed once");
    assert!(!own.has(SHIP, 120) && own.has(OTHER, 120) && !own.has(0, 120));
    for (ship, tick) in [(3, 130), (4, 131)] {
        own.add(ship, tick);
    }
    assert_eq!([OTHER, 3, 4].map(|ship| own.has(ship, 131)), [false, true, true], "two have room");
    own.clear();
    assert!(!own.any(131) && !own.has(4, 131));
}

/// How a ship stands goes through a record as a number.
#[test]
fn a_mark_is_told_as_a_number() {
    for own in [FREE, TAKEN, Mark::default(), Mark { is_free: true, is_claimed: true }] {
        assert_eq!(Mark::of_bits(own.bits()), own);
    }
    assert!(FREE.lets(true) && !FREE.lets(false) && TAKEN.lets(false) && !TAKEN.lets(true));
}

/// What a ship was made for, as X4 lays it out: its table, what it stands in front of, how often it was destroyed.
#[repr(C)]
struct Source {
    table: *const [usize; 5],
    next: usize,
    destroyed: u64,
}

/// A claim is of kind 2, and of kind 0 as every source.
extern "C" fn is_claim(_: usize, kind: u32) -> u8 {
    u8::from(kind & !2 == 0)
}

/// A job is not.
extern "C" fn is_job(_: usize, kind: u32) -> u8 {
    u8::from(kind == 10)
}

/// X4's destructor takes what stands behind along: there must be nothing.
extern "C" fn destroy(own: usize, _: u32) -> usize {
    let own = Address::new(own);
    assert_eq!(own.offset(8).load_plain::<usize>(), 0, "the job would go with the claim");
    own.offset(16).store_plain::<u64>(own.offset(16).load_plain::<u64>() + 1);
    own.value()
}

/// The claim goes, the job behind it stays, and a ship without a claim is left alone.
#[test]
fn a_claim_is_taken_off_alone() {
    let table = |kind: extern "C" fn(usize, u32) -> u8| {
        let destroy = destroy as extern "C" fn(usize, u32) -> usize as usize;
        [0, 0, 0, kind as usize, destroy]
    };
    let (claims, jobs) = (table(is_claim), table(is_job));
    let job = Source { table: &raw const jobs, next: 0, destroyed: 0 };
    let at = |own: &Source| core::ptr::from_ref(own).expose_provenance();
    let claim = Source { table: &raw const claims, next: at(&job), destroyed: 0 };
    let mut ship = [0usize; 0x3e8 / 8];
    ship[0x3e0 / 8] = at(&claim);
    let own = Address::new(ship.as_mut_ptr().expose_provenance());
    assert_eq!(claim_of(own).map(Address::value), Some(at(&claim)));
    unmark(own);
    assert_eq!(own.offset(0x3e0).load_plain::<usize>(), at(&job));
    assert!(claim_of(own).is_none());
    unmark(own);
    let destroyed = |own: &Source| Address::new(at(own)).offset(16).load_plain::<u64>();
    assert_eq!((destroyed(&claim), destroyed(&job)), (1, 0));
}
