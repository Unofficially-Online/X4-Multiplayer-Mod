//! WHERE A SHIP WAS ON ITS WAY TO GOES WITH IT. At every border of an owned sector, and when a sector is everybody's again, a
//! ship's orders are made anew (`orders::rebuild`) and the script of the one at work begins from the front. That is right where
//! the order says where to go. Some of X4's scripts choose for themselves: by lot, or by where the ship is just now. Such a
//! ship chose again behind each border, and one whose way out is the gate next to it chose the gate it had just come through.
//! MEASURED (near24-save, kit 0524): a corvette that fled from two fighters flew through one gate 20 times, every 370 steps, to
//! the end of the game, and left a laser tower behind each time: 19 of them, none in three worlds without owners. In near19-save
//! a trader did so 31 times, with 14 towers. READING: X4's script lays its tower and throws goods out at its beginning, and
//! would have been done in the zone behind the gate. A player's own trader that flees does the same, but for towers and goods.
//! Of the 96 crossings of construction ships, which draw their next place by lot, 35 came less than 600 steps after the last.
//!
//! So the owner tells with a pilot's notes which of these scripts (`SCRIPTS`) was on its way, and where to (`NAMES`). When that
//! script, begun anew, lets the ship fly for the first time, it flies there, and the zone is enough: a ship that is there
//! already has arrived. Where the script keeps the place itself under a name of its own, that one is changed with it, and when
//! it does not say what X4's flight was given, both stay. All else is X4's: what the script does behind it, and every later goal.
//! A FLIGHT THAT HAS BEGUN lays no second tower and throws nothing out again: its order, which all PCs make anew, says so.
//! What was told is used once. It goes, too, when the script lets the ship do something else first, but for a flight, which
//! tries its other ways out before, and when another order calls its first script.
//! `sown_go_quiet`: flights that went on without a second tower, the same on every PC: above 0 this stands. `sown_go_told` goals
//! told by this PC, `_used` those that were not what the script had chosen, `_same` those that were, `_dropped` those that were
//! not needed: each PC's own.
//! Not covered: how often a flight has tried, and how long a construction ship had rested. A raider that goes to a place in deep
//! space chooses anew.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_order, ai_script_context, exec_state, value};
use x4::{Address, Row};

use super::boards::{self, RemoveFn};
use super::events::count;
use super::values::{self, Fresh};
use super::{orders, rests};

/// X4's script that flies a ship somewhere.
const FLIES: &[u8] = b"move.generic";
/// What it is given: where to,
const GOAL: &[u8] = b"$destination";
/// and whether the zone there is enough.
const ZONE_WILL_DO: &[u8] = b"$endintargetzone";
/// How the names of X4's scripts begin that move a ship.
const MOVES: &[u8] = b"move.";

/// One of X4's scripts that choose where to go.
struct Script {
    /// Its name.
    name: &'static [u8],
    /// The name it keeps the place under for what it does there; empty: it does not need it any more.
    keeps: &'static [u8],
}

/// These scripts. They call `FLIES` themselves.
static SCRIPTS: [Script; 5] = [
    Script { name: b"move.flee", keeps: b"" },
    Script { name: b"order.build.find.task", keeps: b"" },
    Script { name: b"order.fight.patrol", keeps: b"$patrolzone" },
    Script { name: b"order.plunder", keeps: b"$targetzone" },
    Script { name: b"order.dock.visitstations.routine", keeps: b"$destination" },
];
/// Which of them is the flight.
const FLEES: usize = 0;
/// The order it belongs to.
const FLIGHT: &[u8] = b"Flee";
/// What such an order says when it goes on: it has laid its tower, and what it threw out is gone.
const GOES_ON: [(&[u8], u64); 2] = [(b"deploydistraction", 0), (b"donotdrop", 1)];

/// The names in a pilot's notes: which of the scripts it is, counted from 1, and where it was on its way to.
pub(super) const NAMES: [&[u8]; 2] = [b"$x4mp_goal_of", b"$x4mp_goal"];

/// From an order's definition to its parameters, {first, end},
const DEFINED: usize = 0xb0;
/// and the bytes of one; it begins with its name. READING: X4 looks a name up there (0x10838c0).
const EACH: usize = 0x110;
/// Parameters of one order, at most.
const PARAMETERS: usize = 256;
/// The type of a whole number, as X4's scripts keep a yes or a no.
const NUMBER: u32 = 1;

/// Goals told by this PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those a script here flew to instead of what it had chosen,
static USED: AtomicU64 = AtomicU64::new(0);
/// those it had chosen, too,
static SAME: AtomicU64 = AtomicU64::new(0);
/// and those that went unused.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Flights that went on: the same on every PC.
static QUIET: AtomicU64 = AtomicU64::new(0);

/// What the owner tells of where a pilot was on its way to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Told {
    /// What the pilot's notes say, if they do.
    Noted,
    /// Nothing, on no PC.
    No,
    /// The script `script` of `SCRIPTS`, and the runtime ID of its goal; 0: it has none, or not yet.
    Is {
        /// See there.
        script: usize,
        /// See there.
        goal: u64,
    },
}

impl Told {
    /// The names and values the notes get.
    pub(super) fn notes(self) -> impl Iterator<Item = (&'static [u8], Fresh)> {
        let [of, to] = NAMES;
        let (script, goal) = match self {
            Self::Is { script, goal } => (Some(script), Some(goal).filter(|&goal| goal != 0)),
            Self::Noted | Self::No => (None, None),
        };
        let script = script.map(|script| (of, Fresh::number(script as u32 + 1)));
        script.into_iter().chain(goal.map(|goal| (to, Fresh::object(goal))))
    }
}

/// Where `pilot` is on its way to now, on its owner's PC.
pub(super) fn told(pilot: Address) -> Told {
    let told = of(pilot);
    if matches!(told, Told::Is { goal: 1.., .. }) {
        count(&TOLD);
    }
    told
}

/// See `told`.
pub(super) fn of(pilot: Address) -> Told {
    let mut called = None;
    let mut calls = 0;
    for own in rests::stack(pilot) {
        calls += 1;
        let Some(script) = SCRIPTS.iter().position(|script| rests::is(own, script.name)) else {
            called = Some(own);
            continue;
        };
        if own.offset(exec_state::PROGRAM_COUNTER).load_plain::<u64>() == 0 {
            return Told::Noted; // it has done nothing yet
        }
        let flies = called.filter(|&own| rests::is(own, FLIES)).and_then(|own| rests::variable(own, GOAL));
        // One that began anew behind the last border may not have come to its goal yet.
        let before = || if script_in(pilot) == Some(script) { goal_in(pilot) } else { None };
        return match flies.and_then(object).or_else(before) {
            None if script != FLEES => Told::No,
            goal => Told::Is { script, goal: goal.unwrap_or(0) },
        };
    }
    // The first script alone has not come to an order yet.
    if calls > 1 { Told::No } else { Told::Noted }
}

/// The runtime ID in a value of this type that holds this, if it names an object.
fn object((kind, held): (u32, u64)) -> Option<u64> {
    (kind == value::TYPE_COMPONENT && held != 0).then_some(held)
}

/// Which of the scripts the notes of `pilot` name.
fn script_in(pilot: Address) -> Option<usize> {
    let (kind, held) = rests::note(pilot, NAMES[0])?;
    let script = (held as u32 as usize).wrapping_sub(1);
    (kind == NUMBER && script < SCRIPTS.len()).then_some(script)
}

/// The goal the notes of `pilot` name.
fn goal_in(pilot: Address) -> Option<u64> {
    rests::note(pilot, NAMES[1]).and_then(object)
}

/// The script `name` was put onto the call stack above the entry `caller`, and its own entry is `made`; it has done nothing yet.
pub(super) fn begins(name: Address, caller: Address, made: Address) {
    if !caller.is_null() {
        begins_at(name, [caller, made], values::keep, boards::ours_to_remove());
    }
}

/// See `begins`: `keep` as in `values`; `remove` is X4's.
pub(super) fn begins_at(
    name: Address,
    [caller, made]: [Address; 2],
    keep: fn(Address, bool),
    remove: RemoveFn,
) {
    let pilot = rests::context(made).map(|own| own.offset(ai_script_context::ENTITY).load_plain::<Address>());
    let Some(pilot) = pilot.filter(|pilot| !pilot.is_null()) else {
        return;
    };
    let Some(script) = script_in(pilot) else {
        return;
    };
    let goal = goal_in(pilot);
    let goes = |counter: &AtomicU64| {
        for name in NAMES.into_iter().filter(|name| rests::note(pilot, name).is_some()) {
            boards::take_away(pilot, name, remove);
        }
        if goal.is_some() {
            count(counter);
        }
    };
    let own = &SCRIPTS[script];
    if !rests::is(caller, own.name) {
        if rests::is_orders_own(caller) {
            goes(&DROPPED);
        }
        return;
    }
    if !rests::is_named(name, FLIES) {
        if script != FLEES && rests::begins_with(name, MOVES) {
            goes(&DROPPED);
        }
        return;
    }
    let Some((goal, to)) = goal.zip(rests::place_of(made, GOAL)) else {
        goes(&DROPPED);
        return;
    };
    if object(held(to)) == Some(goal) {
        goes(&SAME);
    } else if go(goal, to, caller, own, keep) {
        if let Some(at) = rests::place_of(made, ZONE_WILL_DO) {
            set_number(at, 1);
        }
        goes(&USED);
    } else {
        goes(&DROPPED);
    }
}

/// What was to go to the object at `to` goes to `goal`, and what `own`, at the call stack entry `caller`, keeps of it changes
/// with it. False: it keeps something else.
fn go(goal: u64, to: Address, caller: Address, own: &Script, keep: fn(Address, bool)) -> bool {
    let kept = if own.keeps.is_empty() { None } else { rests::place_of(caller, own.keeps) };
    if !own.keeps.is_empty() && !kept.is_some_and(|at| object(held(at)).is_some() && held(at) == held(to)) {
        return false;
    }
    if values::is_counted(held(to).0) {
        return false; // it is no object
    }
    for at in kept.into_iter().chain([to]) {
        keep(at, false);
        at.store_plain::<u32>(value::TYPE_COMPONENT);
        at.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(goal);
        keep(at, true);
    }
    true
}

/// The type of the value at `at`, and what it holds.
fn held(at: Address) -> (u32, u64) {
    (at.load_plain::<u32>(), at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>())
}

/// The value at `at` is `number`, unless it is something X4 has to let go first.
fn set_number(at: Address, number: u64) {
    if !values::is_counted(held(at).0) {
        at.store_plain::<u32>(NUMBER);
        at.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(number);
    }
}

/// The orders of `ship` were made anew, and `pilot` has its owner's notes: a flight that had begun goes on. On every PC the same.
pub(super) fn goes_on(ship: Address, pilot: Address) {
    if goes_on_here(ship, pilot) {
        count(&QUIET);
    }
}

/// See `goes_on`: true when it was one. For a copy one PC alone makes this is not counted.
pub(super) fn goes_on_here(ship: Address, pilot: Address) -> bool {
    if script_in(pilot) != Some(FLEES) {
        return false;
    }
    let Some(order) = orders::at_work(ship) else {
        return false;
    };
    let definition = order.offset(ai_order::proposed::DEFINITION).load_plain::<Address>();
    if !is_text(definition, FLIGHT) {
        return false;
    }
    let [first, end] = orders::parameters(order);
    for (name, number) in GOES_ON {
        let at = place(definition, name).map(|at| first + at * values::VALUE).filter(|&at| at < end);
        if let Some(at) = at {
            set_number(Address::new(at), number);
        }
    }
    true
}

/// At `own` stands a text of X4's with these letters.
fn is_text(own: Address, letters: &[u8]) -> bool {
    !own.is_null() && values::letters(own, 0).is_some_and(|text| text.bytes() == letters)
}

/// Which parameter of the orders with this definition has the name `name`.
fn place(definition: Address, name: &[u8]) -> Option<usize> {
    let [first, end] = definition.offset(DEFINED).load_plain::<[usize; 2]>();
    let count = end.wrapping_sub(first) / EACH;
    (0..count.min(PARAMETERS)).find(|at| is_text(Address::new(first + at * EACH), name))
}

/// The part of the row of the last values.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_go_quiet", QUIET.load(Relaxed));
    row.u64("sown_go_told", TOLD.load(Relaxed));
    row.u64("sown_go_used", USED.load(Relaxed));
    row.u64("sown_go_same", SAME.load(Relaxed));
    row.u64("sown_go_dropped", DROPPED.load(Relaxed));
}
