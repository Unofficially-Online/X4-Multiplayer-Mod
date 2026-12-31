//! What a pod was sent out for: what its owner tells, what another PC has of it, and what X4 is given when the pod goes on, in
//! memory laid out as X4's.
extern crate std;

use std::string::String;
use std::vec::Vec;

use x4::{Address, Cell};

use super::boards::{self, NOTED};
use super::boards_tests::{BOARDS, ROOT, kept, person, remove};
use super::bound_for;
use super::bound_for_tests::entry;
use super::events_tests::{SHIP, SHIP_THERE, THERE};
use super::groups_tests::key;
use super::numbers::OWN_FIRST;
use super::rests;
use super::sent_out::{NAMES, Told, goes_on_with, of};
use super::values::{Reader, Writer, hash, letters};

/// X4's script of a pod that boards.
const BOARDS_IT: &str = "boarding.pod";
/// The pod itself.
const POD: u64 = 78;
/// The ship to board, as X4's scripts hold it: at its owner's,
const TARGET: [u64; 2] = [0xa, SHIP.1];
/// and here.
const TARGET_HERE: [u64; 2] = [0xa, SHIP_THERE];
/// A boarding all PCs know by this number.
const BOARDING: [u64; 2] = [0xd, 41];
/// How long the pod waits first.
const WAITS: [u64; 2] = [8, 1.5f64.to_bits()];

/// The names in a pilot's notes, as text.
fn names() -> [&'static str; 5] {
    NAMES.map(|name| core::str::from_utf8(name).expect("letters"))
}

/// A pilot whose only script is `name`, with what it keeps.
fn runs(name: &str, keeps: &[(&str, [u64; 2])]) -> (Address, Address) {
    let pilot = person(&[("$count", [1, 5])]);
    let script = entry(pilot, Address::NULL, (name, keeps));
    (pilot, script)
}

/// What the owner's notes of `pilot`, told as `told`, are on another PC, but for `$count`.
fn there(pilot: Address, told: Told) -> Vec<(String, [u64; 2])> {
    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, key, |_| ());
    boards::write(pilot, (rests::NOTED, bound_for::Told::Noted, told), &mut to).expect("names");
    let words: Vec<u8> =
        room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let other = person(&[(names()[0], [1, 9]), (names()[4], [1, 9])]);
    assert_eq!(BOARDS.make(other, &THERE, &mut Reader(&words)), Some(()));
    let mut all = kept(other.offset(ROOT));
    all.retain(|(name, _)| name != "$count");
    all.sort();
    all
}

/// What is in the map `given` in the order X4 goes through it: up, down to the left, and at the end back to the map.
fn read(given: Address) -> Vec<(String, [u64; 2])> {
    let word = |at: Address, word: usize| at.offset(word * 8).load_plain::<Address>();
    let mut all = Vec::new();
    let mut at = word(given, 4);
    while at != given {
        let name = String::from_utf8(letters(at, 0x28).expect("a name").bytes().to_vec()).expect("letters");
        assert_eq!(at.offset(0x20).load_plain::<u64>(), hash(name.as_bytes()));
        all.push((name, at.offset(0x48).load_plain::<[u64; 2]>()));
        let mut next = word(at, 2);
        if next.is_null() {
            next = word(at, 0);
            while word(next, 1) != at {
                [at, next] = [next, word(next, 0)];
            }
            at = next;
        } else {
            while !word(next, 1).is_null() {
                next = word(next, 1);
            }
            at = next;
        }
    }
    assert_eq!(given.offset(5 * 8).load_plain::<u64>(), all.len() as u64);
    all
}

/// `pilot` begins anew: whether that is ours, and which script X4 was asked for with what.
fn begins(pilot: Address) -> (bool, Option<(String, Vec<(String, [u64; 2])>)>) {
    let mut asked = None;
    let is_ours = goes_on_with(pilot, 5, |id| id == TARGET[1], remove, |who, name, given| {
        assert_eq!(who, pilot);
        asked = Some((String::from_utf8(name.to_vec()).expect("letters"), read(given)));
        true
    });
    (is_ours, asked)
}

#[test]
fn the_owner_tells_who_was_sent_out() {
    let yes = || true;
    let no = || -> bool { panic!("who has a script is not asked for an order") };
    let (pilot, script) = runs(BOARDS_IT, &[("$target", TARGET)]);
    assert_eq!(of(pilot, POD, no), Told::Is { errand: 0, script });
    let (pilot, script) = runs("move.escapepod", &[]);
    assert_eq!(of(pilot, POD, no), Told::Is { errand: 3, script });
    // Its target is gone; it is the ship he has just claimed, whose pilot he is now; and X4's own first script. With an order
    // nothing is told; without one he is to begin with X4's first script.
    for (name, keeps) in [
        (BOARDS_IT, &[("$target", [0, 0])][..]),
        ("move.claim", &[("$target", [0xa, POD])]),
        ("orders.base", &[]),
    ] {
        let pilot = runs(name, keeps).0;
        assert_eq!(of(pilot, POD, || false), Told::No, "{name}");
        assert_eq!(of(pilot, POD, yes), Told::First, "{name}");
    }
    // Without a script: he has nothing to do, or an earlier word of the hand-over has ended it.
    assert_eq!(of(person(&[]), POD, yes), Told::Idle);
    assert_eq!(of(person(&[]), POD, || false), Told::Noted);
    assert_eq!(of(person(&[(names()[0], [1, 1])]), POD, no), Told::Noted);
}

/// A flight on the way to a dock below that is no errand of the pilot's own.
#[test]
fn a_script_another_one_called_is_none() {
    let pilot = person(&[]);
    let first = entry(pilot, Address::NULL, ("orders.base", &[]));
    entry(pilot, first, (BOARDS_IT, &[("$target", TARGET)]));
    assert_eq!(of(pilot, POD, || false), Told::No);
}

#[test]
fn it_goes_with_the_notes() {
    let [which, target, operation, _, waits] = names();
    let keeps = [("$target", TARGET), ("$operation", BOARDING), ("$initialwaittime", WAITS)];
    let (pilot, script) = runs(BOARDS_IT, &keeps);
    let own = |name: &str, held| (String::from(name), held);
    let all = [own(which, [1, 1]), own(target, TARGET_HERE), own(operation, BOARDING), own(waits, WAITS)];
    assert_eq!(there(pilot, Told::Is { errand: 0, script }), all);
    assert_eq!(there(pilot, Told::Idle), [own(which, [1, 0])]);
    assert!(there(pilot, Told::No).is_empty());
    // Told once more before he has begun: the notes have it, the boarding too.
    let noted = person(&[(which, [1, 1]), (target, TARGET), (operation, BOARDING), (waits, WAITS)]);
    assert_eq!(there(noted, Told::Noted), all);
    // A boarding one PC alone has: the others hear of none.
    let (pilot, script) = runs(BOARDS_IT, &[("$target", TARGET), ("$operation", [0xd, OWN_FIRST.into()])]);
    let heard = there(pilot, Told::Is { errand: 0, script });
    assert!(heard.iter().all(|(name, held)| name != operation || held[0] == 0), "{heard:?}");
}

#[test]
fn he_goes_on_with_it_once() {
    let [which, target, operation, place, waits] = names();
    let own = ("$count", [1, 5]);
    let notes = [(which, [1, 1]), (target, TARGET), (operation, BOARDING), (waits, WAITS), own];
    let pilot = person(&notes);
    let (is_ours, asked) = begins(pilot);
    let (name, given) = asked.expect("a script");
    assert!(is_ours);
    assert_eq!(name, BOARDS_IT);
    let nothing = [0, 0];
    let expected = [
        ("target", TARGET),
        ("operation", BOARDING),
        ("targetpos", nothing),
        ("initialwaittime", WAITS),
        ("targetrot", nothing),
    ];
    assert_eq!(given, expected.map(|(name, held)| (String::from(name), held)));
    assert_eq!(kept(pilot.offset(ROOT)), [(String::from("$count"), [1, 5])], "the notes are used up");
    assert_eq!(begins(pilot), (false, None), "X4's first script is his now");
    // What he was sent to is gone, or there is no such script: X4's first script, and no note stays.
    let ended = [0xa, TARGET[1] + 1];
    for notes in [
        &[(which, [1, 1]), (place, [1, 1])][..],
        &[(which, [1, 1]), (target, ended)],
        &[(which, [1, 9]), (target, TARGET)],
    ] {
        let pilot = person(notes);
        assert_eq!(begins(pilot), (false, None));
        assert!(kept(pilot.offset(ROOT)).is_empty());
    }
    // Who has nothing to do begins nothing, and that is ours.
    let pilot = person(&[(which, [1, 0])]);
    assert_eq!(begins(pilot), (true, None));
    assert!(kept(pilot.offset(ROOT)).is_empty());
}

/// The scripts of a drone end behind the owner's first word, and he may tell of it once more before it begins anew.
#[test]
fn a_drone_told_twice_flies_home() {
    let [which, ..] = names();
    let (drone, _) = runs("orders.base", &[]);
    let word = of(drone, POD, || true);
    assert_eq!(word, Told::First);
    let heard = there(drone, word);
    assert_eq!(heard, [(String::from(which), [1, 5])]);
    // Its scripts are ended now, on its owner's PC, too.
    let drone = person(&[(which, heard[0].1)]);
    assert_eq!(of(drone, POD, || true), Told::Noted);
    assert_eq!(there(drone, Told::Noted), heard);
    assert_eq!(begins(drone), (false, None), "X4's first script is his");
    assert!(kept(drone.offset(ROOT)).is_empty());
}
