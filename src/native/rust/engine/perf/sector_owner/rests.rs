//! A trader or a miner without work rests: 20 to 70 s when its routine begins, and a trader 10 to 45 s more before each
//! look for some (a player's own 5 to 10 s). At a hand-over all routines begin anew, and every save is one, so each of them
//! rested from the start again. (MEASURED, s76-busy: right behind its hand-over half of the 852 traders who rested had 40 s
//! or more before them; in the save the game began with it was 10 s.)
//! So the owner tells with a pilot's notes when the rests of its routine end: the one it is in, and at once for one it has
//! had. The routine the hand-over begins rests until then, as the owner's would have. Nothing else is shorter: X4 draws
//! every later rest, and that of a new order or a new ship, as ever.
//! What was told stands in the pilot's notes under names of ours, so a save has it, and somebody who joins goes on with it.
//! A rest uses its name up. What another order leaves behind it takes away when it calls its first script.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    ai_call_stack_context, ai_director, ai_script, ai_script_context, blackboard, blackboard_value,
    component, entity, exec_state, thread_state, value,
};
use x4::{Address, Row, lockstep, tls};

use super::boards::{self, RemoveFn};
use super::events::count;
use super::{leave, values};

/// X4's script that rests.
const REST: &[u8] = b"move.idle";
/// What it is given, how many seconds; once it runs it is the game time at which it ends.
const SECONDS: &[u8] = b"$TimeOut";
/// X4's routine of a trader.
const TRADES: &[u8] = b"order.trade.routine";
/// X4's routine of a miner.
const MINES: &[u8] = b"order.mining.routine";
/// Where both have their first rest.
const BEGINS: &[u8] = b"prep";
/// Where a trader rests before each look.
const LOOKS: &[u8] = b"find trade run";
/// The names in a pilot's notes: when the first rest of its routine ends, and when a trader's first one before a look.
pub(super) const NAMES: [&[u8]; 2] = [b"$x4mp_rest_begins", b"$x4mp_rest_looks"];
/// The shortest rest: X4 takes less than a second for no end at all.
const LEAST: f64 = 1.0;
/// The longest X4 draws.
const MOST: f64 = 90.0;
/// Where the last rest before a look for work was over at the owner's already, the look comes inside so many seconds more:
/// in the busy save that is some 570 pilots, and each look is a search. A pilot's number says when.
const APART: f64 = 9.0;
/// So many seconds after its end a rest is none of the last hand-over any longer.
const OLD: f64 = 300.0;
/// Scripts on a call stack, at most.
const CALLS: usize = 32;
/// Steps down a tree of names, at most.
const TREE: usize = 64;

/// Ends told by this PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Rests that ended as told, begun on this PC.
static USED: AtomicU64 = AtomicU64::new(0);
/// Ends taken away unused: another order came first, or they were none of the last hand-over.
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// What the owner tells of the end of a rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// What the pilot's notes say, if they do.
    Noted,
    /// Nothing, on no PC.
    No,
    /// It is at this game time.
    At(f64),
}

/// See `End`: of each of `NAMES`.
pub(super) type Ends = [End; 2];

/// What a pilot's notes say goes for both.
pub(super) const NOTED: Ends = [End::Noted; 2];

/// When the rests of the routine end that `pilot` is at now, on its owner's PC.
pub(super) fn told(pilot: Address) -> Ends {
    let block = tls::x4_block();
    if block.is_null() {
        return NOTED;
    }
    let ends = of(pilot, block.offset(thread_state::GAME_TIME).load_plain::<f64>());
    TOLD.fetch_add(ends.iter().filter(|end| matches!(end, End::At(_))).count() as u64, Relaxed);
    ends
}

/// See `told`: at `now`.
pub(super) fn of(pilot: Address, now: f64) -> Ends {
    let mut called = None;
    let mut calls = 0;
    for own in stack(pilot) {
        calls += 1;
        if is(own, TRADES) || is(own, MINES) {
            let rest = called.filter(|&rest| is(rest, REST)).and_then(|rest| end(rest, now));
            return ends(is(own, TRADES), values::letters(own, exec_state::proposed::LABEL), rest, now);
        }
        called = Some(own);
    }
    // The first script alone has not come to an order yet.
    if calls > 1 { [End::No; 2] } else { NOTED }
}

/// When the rests end of a routine that has passed `label` last, and rests until `rest` if it does.
fn ends(trades: bool, label: Option<values::Letters>, rest: Option<f64>, now: f64) -> Ends {
    match label.as_ref().map(values::Letters::bytes) {
        None | Some(b"") => NOTED,
        Some(BEGINS) => [rest.map_or(End::Noted, End::At), End::Noted],
        Some(LOOKS) if trades => [End::At(now), End::At(rest.unwrap_or(now))],
        // Miners rest at other places, too, before they go on looking.
        Some(_) => [End::At(rest.unwrap_or(now)), if trades { End::At(now) } else { End::No }],
    }
}

/// What stands at `at` in `own`, unless it is nothing.
fn place(own: Address, at: usize) -> Option<Address> {
    Some(own.offset(at).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// The entries of the call stack of `pilot`, the script that runs first.
pub(super) fn stack(pilot: Address) -> impl Iterator<Item = Address> {
    let runs = place(pilot, ai_director::proposed::PERSON_STACK as usize)
        .and_then(|own| place(own, ai_call_stack_context::OWNER))
        .and_then(|own| place(own, ai_script_context::CALL_FRAME));
    core::iter::successors(runs, |&own| place(own, exec_state::proposed::CALLER)).take(CALLS)
}

/// When the rest at the call stack entry `rest` ends. Its script may not have run yet.
fn end(rest: Address, now: f64) -> Option<f64> {
    let seconds = given(rest)?.load_plain::<f64>();
    let has_run = rest.offset(exec_state::PROGRAM_COUNTER).load_plain::<u64>() != 0;
    Some(if has_run { seconds } else { now + seconds })
}

/// Where the seconds stand the rest at the call stack entry `rest` was given.
fn given(rest: Address) -> Option<Address> {
    let own = node(context(rest)?.offset(ai_script_context::proposed::VARIABLES), SECONDS)?;
    let own = own.offset(blackboard::proposed::NODE_VALUE);
    let kind = own.offset(blackboard_value::proposed::KIND).load_plain::<u32>();
    (kind == blackboard::proposed::VALUE_KIND_TIME).then(|| own.offset(blackboard_value::proposed::TIME))
}

/// The script `name` was put onto the call stack above the entry `caller`, and its own entry is `made`; it has not run.
pub(super) fn begins(name: Address, caller: Address, made: Address) {
    let block = tls::x4_block();
    if !block.is_null() && !caller.is_null() {
        let now = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
        begins_at(now, apart, name, [caller, made], boards::ours_to_remove());
    }
}

/// So much of `APART` is the part of `pilot`, on every PC the same.
fn apart(pilot: Address) -> f64 {
    let runtime = pilot.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let part = lockstep::mix(leave::key_of(runtime).unwrap_or(0)) % 1000;
    APART * part as f64 / 1000.0
}

/// See `begins`: at `now`; `apart` as the function of that name; `remove` is X4's.
pub(super) fn begins_at(
    now: f64,
    apart: impl Fn(Address) -> f64,
    name: Address,
    [caller, made]: [Address; 2],
    remove: RemoveFn,
) {
    let Some(pilot) = context(made)
        .map(|own| own.offset(ai_script_context::ENTITY).load_plain::<Address>())
        .filter(|pilot| !pilot.is_null())
    else {
        return;
    };
    let ends = NAMES.map(|name| noted(pilot, name));
    if ends == [None; 2] {
        return;
    }
    let drop = |at: usize| {
        if ends[at].is_some() {
            boards::take_away(pilot, NAMES[at], remove);
        }
        u64::from(ends[at].is_some())
    };
    let [is_trader, is_miner] = [TRADES, MINES].map(|own| is(caller, own));
    if !is_trader && !is_miner {
        if is_orders_own(caller) && ![TRADES, MINES].iter().any(|own| is_named(name, own)) {
            DROPPED.fetch_add(drop(0) + drop(1), Relaxed);
        }
        return;
    }
    if !is_named(name, REST) {
        return;
    }
    let label = values::letters(caller, exec_state::proposed::LABEL);
    let at = match label.as_ref().map(values::Letters::bytes) {
        Some(BEGINS) => 0,
        Some(LOOKS) if is_trader => 1,
        _ => return,
    };
    // A miner looks for work behind its first rest, a trader behind the other one.
    let looks_next = at == 1 || is_miner;
    let more = if looks_next && ends[at].is_some() { apart(pilot) } else { 0.0 };
    let rest = given(made).zip(ends[at].and_then(|end| left(end - now, more)));
    if let Some((given, seconds)) = rest {
        given.store_plain::<f64>(seconds);
        count(&USED);
        drop(at);
    } else {
        DROPPED.fetch_add(drop(at), Relaxed);
    }
    // One end is left only for the rest after the first one of the same routine.
    if at == 1 || rest.is_none() {
        DROPPED.fetch_add(drop(1 - at), Relaxed);
    }
}

/// The script at the call stack entry `state` is that of an order: X4's first script alone is below it.
pub(super) fn is_orders_own(state: Address) -> bool {
    let below = state.offset(exec_state::proposed::CALLER).load_plain::<Address>();
    !below.is_null() && below.offset(exec_state::proposed::CALLER).load_plain::<usize>() == 0
}

/// How long a rest is that ends in `seconds`, and one that is over, for which there are `more`; None: it is none of the
/// last hand-over.
pub(super) fn left(seconds: f64, more: f64) -> Option<f64> {
    (-OLD..=MOST).contains(&seconds).then(|| if seconds < LEAST { LEAST + more } else { seconds })
}

/// The script that runs at the call stack entry `state`; None: none does.
pub(super) fn context(state: Address) -> Option<Address> {
    let kind = state.offset(exec_state::CONTEXT_TYPE).load_plain::<u32>();
    let inside = state.offset(exec_state::CONTEXT_DATA).load_plain::<usize>();
    (kind == ai_script_context::SCRIPT_REF_TYPE && inside != 0)
        .then(|| Address::new(inside - ai_script_context::SCRIPT_REF_BASE))
}

/// The script at the call stack entry `state` has this name.
pub(super) fn is(state: Address, name: &[u8]) -> bool {
    context(state)
        .map(|own| own.offset(ai_script_context::SCRIPT).load_plain::<Address>())
        .and_then(|script| values::letters(script, ai_script::NAME))
        .is_some_and(|own| own.bytes() == name)
}

/// What the script at the call stack entry `state` keeps under `name`: its type, and what it holds. None: nothing.
pub(super) fn variable(state: Address, name: &[u8]) -> Option<(u32, u64)> {
    let own = place_of(state, name)?;
    let kind = own.offset(blackboard_value::proposed::KIND).load_plain::<u32>();
    Some((kind, own.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()))
}

/// Where the script at the call stack entry `state` keeps what it has under `name`. None: nothing.
pub(super) fn place_of(state: Address, name: &[u8]) -> Option<Address> {
    let own = node(context(state)?.offset(ai_script_context::proposed::VARIABLES), name)?;
    Some(own.offset(blackboard::proposed::NODE_VALUE))
}

/// What the notes of `pilot` have under `name`: its type, and what it holds. None: nothing.
pub(super) fn note(pilot: Address, name: &[u8]) -> Option<(u32, u64)> {
    let held = node(pilot.offset(entity::BLACKBOARD), name)?
        .offset(blackboard::proposed::NODE_VALUE)
        .load_plain::<Address>();
    let payload = || held.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
    (!held.is_null()).then(|| (held.load_plain::<u32>(), payload()))
}

/// The notes of `pilot` have the name `name`, whatever it holds.
pub(super) fn has_note(pilot: Address, name: &[u8]) -> bool {
    node(pilot.offset(entity::BLACKBOARD), name).is_some()
}

/// The text X4 names a script with, its letters and how many, is `asked`.
pub(super) fn is_named(name: Address, asked: &[u8]) -> bool {
    let [_, length] = name.load_plain::<[usize; 2]>();
    length == asked.len() && begins_with(name, asked)
}

/// See `is_named`: it begins with `asked`.
pub(super) fn begins_with(name: Address, asked: &[u8]) -> bool {
    let [letters, length] = name.load_plain::<[usize; 2]>();
    length >= asked.len()
        && (0..asked.len()).all(|at| Address::new(letters + at).load_plain::<u8>() == asked[at])
}

/// The time the notes of `pilot` have under `name`.
fn noted(pilot: Address, name: &[u8]) -> Option<f64> {
    let (kind, held) = note(pilot, name)?;
    (kind == blackboard::proposed::VALUE_KIND_TIME).then(|| f64::from_bits(held))
}

/// The node of `name` in the tree of names at `map`.
fn node(map: Address, name: &[u8]) -> Option<Address> {
    let asked = values::hash(name);
    let mut node = map.offset(blackboard::proposed::NODE_LEFT).load_plain::<Address>();
    for _ in 0..TREE {
        if node.is_null() {
            return None;
        }
        let key = node.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
        if key == asked {
            return Some(node);
        }
        let side =
            if key < asked { blackboard::proposed::NODE_RIGHT } else { blackboard::proposed::NODE_LEFT };
        node = node.offset(side).load_plain::<Address>();
    }
    None
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rests_told", TOLD.load(Relaxed));
    row.u64("sown_rests_used", USED.load(Relaxed));
    row.u64("sown_rests_dropped", DROPPED.load(Relaxed));
}
