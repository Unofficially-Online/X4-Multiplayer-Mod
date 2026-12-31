//! Where a ship was on its way to: what its owner tells, and what the script that begins anew does with it, in memory laid out as
//! X4's.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::boards_tests::{ROOT, kept, person, place, remove};
use super::bound_for::{NAMES, Told, begins_at, goes_on_here, of};
use super::events_tests::{stays, string};
use super::orders_tests::{order, ship};
use super::values::hash;

/// Bytes from a person to the call stack of its scripts, and from there to the script that runs.
const STACK: usize = 0x320;
/// See `STACK`.
const RUNS: usize = 0xc8;
/// Bytes from a script to the names it keeps.
const KEEPS: usize = 0xe0;
/// Bytes from a name to what it holds.
const HELD: usize = 0x48;
/// The script every pilot's stack begins with.
const FIRST: &str = "orders.base";
/// X4's scripts.
const FLEES: &str = "move.flee";
/// See `FLEES`.
const PATROLS: &str = "order.fight.patrol";
/// See `FLEES`.
const BUILDS: &str = "order.build.find.task";
/// See `FLEES`.
const FLIES: &str = "move.generic";
/// Two zones, as X4's scripts hold them.
const HERE: [u64; 2] = [0xa, 71];
/// See `HERE`.
const THERE: [u64; 2] = [0xa, 72];

/// A script and what it keeps.
pub(super) type Own<'a> = (&'a str, &'a [(&'a str, [u64; 2])]);

/// A call stack entry above `caller`: `pilot` runs this script.
pub(super) fn entry(pilot: Address, caller: Address, (name, keeps): Own<'_>) -> Address {
    let mut script = [0; 6];
    script[2..].copy_from_slice(&string(name));
    let mut context = [0; 0x210 / 8];
    context[0xd8 / 8] = stays(&script).value() as u64;
    context[0x120 / 8] = pilot.value() as u64;
    let context = stays(&context);
    for &(name, [kind, held]) in keeps {
        let hash = hash(name.as_bytes());
        let [a, b, c, d] = string(name);
        let node = stays(&[0, 0, 0, 0, hash, a, b, c, d, kind, held]);
        place(context.offset(KEEPS), hash).store_plain::<Address>(node);
    }
    let mut own = [0; 0xc0 / 8];
    own[0] = caller.value() as u64;
    own[0x18 / 8] = 1;
    own[0x38 / 8] = 0x66;
    own[0x40 / 8] = context.value() as u64 + 0xa8;
    let own = stays(&own);
    context.offset(0x130).store_plain::<Address>(own);
    let stack = stays(&[0; 0xd0 / 8]);
    stack.offset(RUNS).store_plain::<Address>(context);
    pilot.offset(STACK).store_plain::<Address>(stack);
    own
}

/// The entries of the call stack of `pilot` with these scripts; the first one is X4's first script.
fn scripts(pilot: Address, all: &[Own<'_>]) -> Vec<Address> {
    let mut own = Vec::from([entry(pilot, Address::NULL, (FIRST, &[]))]);
    for &script in all {
        own.push(entry(pilot, own[own.len() - 1], script));
    }
    own
}

/// What the script at the entry `own` keeps under `name`.
fn has(own: Address, name: &str) -> [u64; 2] {
    let context = Address::new(own.offset(0x40).load_plain::<usize>() - 0xa8);
    let node = place(context.offset(KEEPS), hash(name.as_bytes())).load_plain::<Address>();
    node.offset(HELD).load_plain::<[u64; 2]>()
}

/// A pilot whose notes say that this script, counted from 1, was on its way to `goal`.
fn told(script: u64, goal: Option<[u64; 2]>) -> Address {
    let [of, to] = NAMES.map(|name| core::str::from_utf8(name).expect("letters"));
    let script = (of, [1, script]);
    goal.map_or_else(|| person(&[script]), |goal| person(&[script, (to, goal)]))
}

/// The last of the scripts `all` of `pilot` was just put onto its stack: the entries, and how many notes are left.
fn starts(pilot: Address, all: &[Own<'_>]) -> (Vec<Address>, usize) {
    let own = scripts(pilot, all);
    let name = all[all.len() - 1].0;
    let view = [name.as_ptr() as u64, name.len() as u64];
    let made = [own[own.len() - 2], own[own.len() - 1]];
    begins_at(Address::new(view.as_ptr() as usize), made, |_, _| (), remove);
    (own, kept(pilot.offset(ROOT)).len())
}

/// What a flight to `goal` is given.
fn flight(goal: [u64; 2]) -> [(&'static str, [u64; 2]); 2] {
    [("$destination", goal), ("$endintargetzone", [1, 0])]
}

#[test]
fn the_owner_tells_where_it_goes() {
    let there = flight(THERE);
    let here = flight(HERE);
    let to_there = |script| Told::Is { script, goal: THERE[1] };
    let cases: [(&[Own<'_>], Told); 8] = [
        (&[], Told::Noted),
        (&[(FLEES, &[]), (FLIES, &there)], to_there(0)),
        // Its last leg to a gate is a flight, too: where it goes is what the first one was given.
        (&[(FLEES, &[]), (FLIES, &there), ("move.gate", &[]), (FLIES, &here)], to_there(0)),
        (&[(FLEES, &[]), ("move.flee.maneuver", &[])], Told::Is { script: 0, goal: 0 }),
        (&[(BUILDS, &[]), (FLIES, &there)], to_there(1)),
        (&[(BUILDS, &[]), ("move.idle", &[])], Told::No),
        (&[(PATROLS, &[]), ("move.seekenemies", &[]), (FLIES, &there)], Told::No),
        (&[("order.dock", &[]), (FLIES, &there)], Told::No),
    ];
    for (all, expected) in cases {
        let pilot = person(&[]);
        scripts(pilot, all);
        assert_eq!(of(pilot), expected, "{all:?}");
    }
    assert_eq!(of(person(&[])), Told::Noted, "no script runs");
    // It began anew behind a border and comes to the next one before it could go there.
    let pilot = told(1, Some(THERE));
    scripts(pilot, &[(FLEES, &[]), ("move.flee.maneuver", &[])]);
    assert_eq!(of(pilot), to_there(0));
    let own = scripts(pilot, &[(FLEES, &[])]);
    own[1].offset(0x18).store_plain::<u64>(0);
    assert_eq!(of(pilot), Told::Noted, "it has done nothing yet");
}

#[test]
fn a_flight_ends_behind_the_gate() {
    let pilot = told(1, Some(THERE));
    let (_, left) = starts(pilot, &[(FLEES, &[]), ("move.flee.maneuver", &[])]);
    assert_eq!(left, 2, "it tries its other ways out first");
    let back = flight(HERE);
    let (own, left) = starts(pilot, &[(FLEES, &[]), (FLIES, &back)]);
    assert_eq!((has(own[2], "$destination"), has(own[2], "$endintargetzone"), left), (THERE, [1, 1], 0));
    let (own, _) = starts(pilot, &[(FLEES, &[]), (FLIES, &back)]);
    assert_eq!((has(own[2], "$destination"), has(own[2], "$endintargetzone")), (HERE, [1, 0]), "once");
    // It has not come to the border yet, and chose the same gate: X4 has it fly as ever.
    let pilot = told(1, Some(THERE));
    let (own, left) = starts(pilot, &[(FLEES, &[]), (FLIES, &flight(THERE))]);
    assert_eq!((has(own[2], "$endintargetzone"), left), ([1, 0], 0));
}

#[test]
fn a_patrol_keeps_its_zone() {
    let back = flight(HERE);
    let pilot = told(3, Some(THERE));
    let (own, left) = starts(pilot, &[(PATROLS, &[("$patrolzone", HERE)]), (FLIES, &back)]);
    assert_eq!([has(own[1], "$patrolzone"), has(own[2], "$destination")], [THERE; 2]);
    assert_eq!(left, 0);
    // It flies somewhere else than its zone: both stay.
    for keeps in [&[("$patrolzone", [0xa, 73])][..], &[]] {
        let (own, left) = starts(told(3, Some(THERE)), &[(PATROLS, keeps), (FLIES, &back)]);
        assert_eq!((has(own[2], "$destination"), left), (HERE, 0));
    }
}

#[test]
fn a_goal_is_for_one_order() {
    let cases: [(&[Own<'_>], usize); 4] = [
        (&[(BUILDS, &[]), ("lib.request.orders", &[])], 2),
        (&[(BUILDS, &[]), ("move.idle", &[])], 0),
        (&[("order.dock", &[]), ("move.undock", &[])], 0),
        (&[("order.dock", &[]), ("move.undock", &[]), (FLIES, &[])], 2),
    ];
    for (all, left) in cases {
        assert_eq!(starts(told(2, Some(THERE)), all).1, left, "{all:?}");
    }
    assert_eq!(
        starts(told(9, Some(THERE)), &[(BUILDS, &[]), (FLIES, &flight(HERE))]).1,
        2,
        "no script of ours"
    );
}

/// An order of this name whose definition names these parameters.
fn defined(name: &str, parameters: &[&str], values: &[[u64; 2]]) -> Address {
    let mut names = std::vec![0; parameters.len() * 0x22];
    for (at, name) in parameters.iter().enumerate() {
        names[at * 0x22..][..4].copy_from_slice(&string(name));
    }
    let first = stays(&names).value();
    let mut definition = [0; 0x18];
    definition[..4].copy_from_slice(&string(name));
    definition[0xb0 / 8] = first as u64;
    definition[0xb8 / 8] = (first + parameters.len() * 0x110) as u64;
    let own = order(name, 4, values);
    own.offset(0x10).store_plain::<Address>(stays(&definition));
    own
}

#[test]
fn a_flight_lays_one_tower() {
    let names = ["method", "return", "donotdrop", "deploydistraction", "attacker"];
    let values = [[1, 4], [1, 0], [1, 0], [1, 1], HERE];
    let quiet = [[1, 4], [1, 0], [1, 1], [1, 0], HERE];
    let says = |order: Address| {
        let first = order.offset(0x58).load_plain::<Address>().load_plain::<Address>();
        core::array::from_fn::<_, 5, _>(|at| first.offset(at * 16).load_plain::<[u64; 2]>())
    };
    for (name, script, goes_on) in [("Flee", 1, true), ("Flee", 2, false), ("Escort", 1, false)] {
        let own = defined(name, &names, &values);
        assert_eq!(goes_on_here(ship(&[own], None), told(script, None)), goes_on);
        assert_eq!(says(own), if goes_on { quiet } else { values });
    }
    // A game that names them otherwise, or an order without them, is left alone.
    let own = defined("Flee", &["method", "attacker"], &[[1, 4], HERE]);
    assert!(goes_on_here(ship(&[own], None), told(1, None)));
    assert!(!goes_on_here(ship(&[], None), told(1, None)));
}
