//! Who gets which post, from the owner's PC to the other one, and the look for that person there.
extern crate std;

use std::vec::Vec;

use x4::data::controllable::proposed::PERSON_BYTES;
use x4::data::{assignment_table, faction_tree_node, value};
use x4::{Address, Cell};

use super::events::VALUES;
use super::events_tests::{SHIP, SHIP_THERE, THERE, stays};
use super::hired::{self, Hired, is_aboard};
use super::values::{PERSON, POST, ROLE, Reader, VALUE, Writer, hash};

/// Two people aboard. The seed of the second one has its top bit set.
const SEEDS: [u64; 2] = [0x1234_5678, 0x8765_4321_0fed_cba9];
/// Nothing.
const NONE: [u64; 2] = [0; 2];

/// The object with this runtime ID, as a value.
fn object(runtime: u64) -> [u64; 2] {
    [value::TYPE_COMPONENT.into(), runtime]
}

/// The post or the role (`kind`) "defence" in X4's table, as a value.
fn post(kind: u32) -> [u64; 2] {
    let node = stays(&[0; 16]);
    node.offset(faction_tree_node::proposed::KEY).store_plain::<u64>(hash(b"defence"));
    [kind.into(), node.offset(assignment_table::proposed::NODE_VALUE as usize).value() as u64]
}

/// X4's list of these values, as a value.
fn list(values: &[[u64; 2]]) -> [u64; 2] {
    let first = stays(values.as_flattened()).value() as u64;
    let own = stays(&[1, 0, 0, first, first + (values.len() * VALUE) as u64, 0]);
    [value::proposed::TYPE_LIST.into(), own.value() as u64]
}

/// Somebody aboard `ship` without a body, as an event names them.
fn aboard(ship: u64, seed: u64) -> [u64; 2] {
    list(&[object(ship), [PERSON.into(), seed]])
}

/// X4's list of the people of a ship.
fn crew(seeds: &[u64]) -> Address {
    let people: Vec<u64> = seeds.iter().flat_map(|&seed| [0, seed, 0, 0]).collect();
    let first = stays(&people).value() as u64;
    stays(&[first, first + seeds.len() as u64 * u64::from(PERSON_BYTES)])
}

/// Where the four values stand on the other PC; `is_event`: written as those of an event; `refused` gets the types that were not sent.
fn sent(values: [[u64; 2]; VALUES], is_event: bool, refused: fn(u32)) -> Address {
    let room = [const { Cell::new(0_u32) }; 64];
    let out = Writer::new(&room, |runtime| (runtime == SHIP.0).then_some(SHIP.1), refused);
    let mut out = if is_event { out.for_event() } else { out };
    let from = stays(values.as_flattened());
    (0..VALUES).for_each(|i| out.value(from.offset(i * VALUE)));
    let count = out.end().expect("room");
    let bytes: Vec<u8> = room[..count].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let (mut reader, to) = (Reader(&bytes), stays(&[0; 2 * VALUES]));
    for i in 0..VALUES {
        assert_eq!(THERE.value(&mut reader, to.offset(i * VALUE)), Some(()));
    }
    assert!(reader.0.is_empty());
    to
}

/// The value `n` of those from `first` on.
fn at(first: Address, n: usize) -> [u64; 2] {
    first.offset(n * VALUE).load_plain::<[u64; 2]>()
}

/// The two values of the list that stands as the person there.
fn whom(first: Address) -> [u64; 4] {
    let list = Address::new(at(first, 1)[1] as usize);
    list.offset(0x18).load_plain::<Address>().load_plain::<[u64; 4]>()
}

/// THE FAULT (row 507): the script that makes somebody a captain was given neither the person nor the post, on every PC. Both are
/// there now, a role too, and the seed is the one that stands in the other PC's list of people.
#[test]
fn who_gets_which_post_reaches_every_pc() {
    let crew = crew(&SEEDS);
    for (kind, seed) in [(POST, SEEDS[0]), (ROLE, SEEDS[1])] {
        let values = [NONE, aboard(SHIP.0, seed), object(SHIP.0), post(kind)];
        let there = sent(values, true, |kind| panic!("lost: {kind:#x}"));
        let as_what = [kind.into(), u64::from(kind) << 8];
        assert_eq!([0, 2, 3].map(|n| at(there, n)), [NONE, object(SHIP_THERE), as_what]);
        assert_eq!(whom(there), [value::TYPE_COMPONENT.into(), SHIP_THERE, PERSON.into(), seed]);
        let is_there = |object: u64, seed: u64| object == SHIP_THERE && is_aboard(crew, seed);
        assert_eq!(hired::of(there, is_there), Hired::Whole);
    }
}

/// Anywhere but in an event somebody aboard is "nothing", as before, and is named as what was not sent; so is no seed in an event.
#[test]
fn a_person_goes_in_an_event_alone() {
    for (is_event, seed) in [(false, SEEDS[0]), (true, 0)] {
        let values = [NONE, aboard(SHIP.0, seed), object(SHIP.0), post(POST)];
        let there = sent(values, is_event, |kind| assert_eq!(kind, PERSON));
        assert_eq!(whom(there), [value::TYPE_COMPONENT.into(), SHIP_THERE, 0, 0]);
        assert_eq!(hired::of(there, |_, _| true), Hired::Void);
    }
}

/// Each PC looks for the person before its script does: one who is not aboard, and a ship this PC does not have, are seen, and so
/// is an event that names nobody or no post. Somebody with a body is there, or the event would not name them.
#[test]
fn who_is_not_aboard_is_seen() {
    let (some, none) = (crew(&SEEDS), crew(&[]));
    assert_eq!([SEEDS[0], SEEDS[1], 7].map(|seed| is_aboard(some, seed)), [true, true, false]);
    assert!(!is_aboard(none, SEEDS[0]));
    let says = |who: [u64; 2], as_what: [u64; 2]| {
        let first = stays([NONE, who, object(SHIP_THERE), as_what].as_flattened());
        hired::of(first, |object, seed| object == SHIP_THERE && is_aboard(some, seed))
    };
    assert_eq!(says(aboard(SHIP_THERE, SEEDS[1]), post(POST)), Hired::Whole);
    assert_eq!(says(aboard(SHIP_THERE, 7), post(ROLE)), Hired::Lacks(SHIP_THERE, 7));
    assert_eq!(says(list(&[NONE, [PERSON.into(), SEEDS[0]]]), post(POST)), Hired::Lacks(0, SEEDS[0]));
    assert_eq!(says(object(6), post(ROLE)), Hired::Whole);
    for who in [NONE, list(&[]), list(&[object(SHIP_THERE), NONE])] {
        assert_eq!(says(who, post(POST)), Hired::Void);
    }
    assert_eq!(says(aboard(SHIP_THERE, SEEDS[0]), NONE), Hired::Void);
}
