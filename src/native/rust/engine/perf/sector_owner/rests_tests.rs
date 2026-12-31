//! When a routine's rests end, as the owner tells it and as the routine that began anew uses it, in memory laid out as X4's.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::boards_tests::{ROOT, kept, person, remove};
use super::events_tests::{stays, string};
use super::rests::{End, NAMES, NOTED, begins_at, left, of};
use super::values::hash;

/// The game time of these tests.
const NOW: f64 = 1000.0;
/// Bytes from a person to the call stack of its scripts, and from there to the script that runs.
const STACK: usize = 0x320;
/// See `STACK`.
const RUNS: usize = 0xc8;
/// Bytes from a rest's script to the root of its names, and from there to the value.
const NAMES_ROOT: usize = 0xe8;
/// See `NAMES_ROOT`.
const TIME: usize = 0x50;
/// The script every pilot's stack begins with.
const FIRST: &str = "orders.base";
/// X4's routines.
const TRADES: &str = "order.trade.routine";
/// See `TRADES`.
const MINES: &str = "order.mining.routine";

/// A call stack entry above `caller`: `pilot` runs the script `name`, which has passed `label`; a rest was given `seconds`.
fn entry(pilot: Address, caller: Address, [name, label]: [&str; 2], seconds: f64) -> Address {
    let mut script = [0; 6];
    script[2..].copy_from_slice(&string(name));
    let mut node = [0; 11];
    node[4] = hash(b"$TimeOut");
    node[9] = 8;
    node[10] = seconds.to_bits();
    let mut context = [0; 0x210 / 8];
    context[0xd8 / 8] = stays(&script).value() as u64;
    context[NAMES_ROOT / 8] = stays(&node).value() as u64;
    context[0x120 / 8] = pilot.value() as u64;
    let context = stays(&context);
    let mut own = [0; 0xc0 / 8];
    own[0] = caller.value() as u64;
    own[0x18 / 8] = 1;
    own[0x38 / 8] = 0x66;
    own[0x40 / 8] = context.value() as u64 + 0xa8;
    own[0xa0 / 8..0xc0 / 8].copy_from_slice(&string(label));
    let own = stays(&own);
    context.offset(0x130).store_plain::<Address>(own);
    let stack = stays(&[0; 0xd0 / 8]);
    stack.offset(RUNS).store_plain::<Address>(context);
    pilot.offset(STACK).store_plain::<Address>(stack);
    own
}

/// The entries of the call stack of `pilot` with these scripts and labels; the first one is X4's first script.
fn scripts(pilot: Address, all: &[[&str; 2]], seconds: f64) -> Vec<Address> {
    let mut own = Vec::from([entry(pilot, Address::NULL, [FIRST, "loop"], 0.0)]);
    for &script in all {
        own.push(entry(pilot, own[own.len() - 1], script, seconds));
    }
    own
}

/// The seconds the rest at the entry `rest` has.
fn seconds(rest: Address) -> f64 {
    let context = Address::new(rest.offset(0x40).load_plain::<usize>() - 0xa8);
    context.offset(NAMES_ROOT).load_plain::<Address>().offset(TIME).load_plain::<f64>()
}

#[test]
fn the_owner_tells_when_its_rests_end() {
    let rest = ["move.idle", ""];
    let gone = End::At(NOW);
    let until = End::At(1012.0);
    for (all, ends) in [
        (&[][..], NOTED),
        (&[[TRADES, ""], ["lib.request.orders", ""]], NOTED),
        (&[[TRADES, "prep"], rest], [until, End::Noted]),
        (&[["order.trade.routine.basic", ""], [TRADES, "prep"], rest], [until, End::Noted]),
        (&[[TRADES, "start"]], [gone, gone]),
        (&[[TRADES, "find trade run"], rest], [gone, until]),
        (&[[TRADES, "find trade run"], ["trade.find.free", ""]], [gone, gone]),
        (&[[MINES, "prep"], rest], [until, End::Noted]),
        (&[[MINES, "loop"], ["move.generic", ""]], [gone, End::No]),
        (&[[MINES, "sellwares"], rest], [until, End::No]),
        (&[["order.dock", "prep"], rest], [End::No; 2]),
    ] {
        let pilot = person(&[]);
        scripts(pilot, all, 1012.0);
        assert_eq!(of(pilot, NOW), ends, "{all:?}");
    }
    assert_eq!(of(person(&[]), NOW), NOTED, "no script runs");
    // A rest that has not run yet has its seconds, not its end.
    let pilot = person(&[]);
    let own = scripts(pilot, &[[TRADES, "prep"], rest], 12.0);
    own[2].offset(0x18).store_plain::<u64>(0);
    assert_eq!(of(pilot, NOW), [until, End::Noted]);
}

/// A pilot whose notes have these ends.
fn told(ends: [Option<f64>; 2]) -> Address {
    let names = NAMES.map(|name| core::str::from_utf8(name).expect("letters"));
    let all: Vec<_> =
        names.into_iter().zip(ends).filter_map(|(name, end)| Some((name, [8, end?.to_bits()]))).collect();
    person(&all)
}

/// `pilot` at the script `at` starts the script `name`, which was given 40 s; what it has then, and how many ends are left.
fn starts(pilot: Address, at: &[[&str; 2]], name: &str) -> (f64, usize) {
    let mut all = at.to_vec();
    all.push([name, ""]);
    let own = scripts(pilot, &all, 40.0);
    let view = [name.as_ptr() as u64, name.len() as u64];
    let [.., caller, made] = own.as_slice() else { panic!("two scripts") };
    begins_at(NOW, |_| 4.0, Address::new(view.as_ptr() as usize), [*caller, *made], remove);
    (seconds(*made), kept(pilot.offset(ROOT)).len())
}

#[test]
fn a_routine_that_begins_anew_rests_until_then() {
    let pilot = told([Some(1012.0), Some(990.0)]);
    assert_eq!(starts(pilot, &[[TRADES, ""]], "lib.request.orders"), (40.0, 2));
    assert_eq!(starts(pilot, &[[TRADES, "prep"]], "move.idle"), (12.0, 1));
    assert_eq!(starts(pilot, &[[TRADES, "find trade run"]], "move.idle"), (5.0, 0), "the looks come apart");
    assert_eq!(starts(pilot, &[[TRADES, "find trade run"]], "move.idle"), (40.0, 0), "once");
    let miner = told([Some(1000.5), None]);
    assert_eq!(starts(miner, &[[MINES, "prep"]], "move.idle"), (5.0, 0));
    let trader = told([Some(990.0), Some(1020.0)]);
    assert_eq!(starts(trader, &[[TRADES, "prep"]], "move.idle"), (1.0, 1), "it does not look yet");
    assert_eq!(starts(miner, &[[MINES, "prep"]], "move.idle"), (40.0, 0));
}

#[test]
fn another_order_leaves_no_end_behind() {
    let both = [Some(1012.0), Some(1020.0)];
    let pilot = told(both);
    assert_eq!(starts(pilot, &[["order.dock", ""]], "move.undock"), (40.0, 0));
    // The routine of a pilot with little skill is called by a script of its own.
    let pilot = told(both);
    assert_eq!(starts(pilot, &[["order.trade.routine.basic", ""]], TRADES), (40.0, 2));
    assert_eq!(starts(pilot, &[["order.trade.routine.basic", ""], [TRADES, "prep"]], "move.idle"), (12.0, 1));
    // It begins anew by itself: the end for the look after the first rest is not for this one.
    assert_eq!(starts(pilot, &[[TRADES, "prep"]], "move.idle"), (40.0, 0));
    let old = told([Some(600.0), Some(1020.0)]);
    assert_eq!(starts(old, &[[TRADES, "prep"]], "move.idle"), (40.0, 0));
}

#[test]
fn a_rest_is_no_longer_than_x4s() {
    assert_eq!([left(12.0, 3.0), left(1.0, 3.0)], [Some(12.0), Some(1.0)]);
    assert_eq!([left(0.4, 0.0), left(-299.0, 3.0)], [Some(1.0), Some(4.0)]);
    assert_eq!([left(-301.0, 0.0), left(90.5, 0.0), left(f64::NAN, 0.0)], [None; 3]);
}
