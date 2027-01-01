//! HOW OFTEN A SHIP'S SCRIPTS CALL ANOTHER SCRIPT IN ONE STEP (row 518). X4 goes through the scripts that were woken in passes, at
//! most 33 in a step: one that calls another goes on two passes later. Those whose time has come it takes in the first pass that finds
//! nobody woken, and when that is depends on the longest chain of calls on this PC, with the scripts of its own sectors in it
//! (READING, AIDirector::Move, 0x106d250). Nobody minds, but for a script that never waits: it goes round until no pass is
//! left. In its first step that is another number of times on each PC.
//! MEASURED (volley438b-0595v-off-touch0, both logs): from 3,194 on a fight in a sector of everybody's had ships whose orders to
//! attack end at once and begin anew. In all later steps they took 31 or 32 shared numbers on both PCs, but 15 and 14 in the first
//! one, and the worlds parted in 3,195. Of 22 games on that machine this was the only one.
//!
//! So while sectors have owners a ship calls `MOST` scripts in a step, on every PC, whoever works it out. One more is made as
//! ever, but it begins with the next step: it is taken out of X4's list of those to wake (`take_out`), which X4 itself does where
//! it takes a wake back, and woken by X4's own function before the scripts of the next step run. What it waits for is kept in the
//! script itself, so a save has it, and who loads that wakes it (READING, 0x1069000). To a player that is a thirtieth of a second.
//! `X4MP_ROUNDS=0`, the same on every PC: nobody is held, as before, for the red game.
//! Not covered: a ship that begins to go round when there are not passes enough left for `MOST` calls (`sown_ru_late`), and a script
//! that goes round without a call, by an action that is over at once.
//!
//! In `PERF_NEXT`: `sown_ru_often`, ships in a sector of everybody's with more than `MOST` calls in a step, once for each such
//! step, and `sown_ru_sum`, made of them and of how many calls these were: both have to be the same on every PC. Each PC's own:
//! `sown_ru_most`, the most calls of one ship in a step; `sown_ru_held`, scripts that were held; `sown_ru_late`, at most so many
//! scripts were called and not begun when X4's passes were over. Goal 0: `sown_ru_full`, ships or scripts there was no room for.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{ai_director, ai_script_context, component, exec_state};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::trade::sites::{Site, original};
use super::{Decides, decides, leave, local, turns};

/// (the director, the stack of the script that calls, the name of the other one, two lists of what it gets): X4 puts that one on
/// the stack; it begins with the next pass. Its own stack, 0: it could not be made.
pub(super) type CallFn = extern "C" fn(usize, Address, usize, usize, usize) -> Address;

/// (the director, a script): X4 wakes it in the next pass, if it does not already.
type WakeFn = extern "C" fn(usize, usize);

/// 0: nobody is held.
const SWITCH: &CStr = c"X4MP_ROUNDS";
/// So many calls of one ship in a step begin in that step.
pub(super) const MOST: u32 = 6;
/// Ships with more of them in one step at most.
const SHIPS: usize = 64;
/// Ships that call at all in one step at most.
const PLACES: usize = 1 << 12;
/// Scripts held in one step at most.
const ROOM: usize = 256;
/// From one of the director's two lists of those to wake to the other: each is a vector.
const LIST: usize = 0x18;
/// Of why a script is to wake: it begins.
const BEGINS: u32 = 1;
/// The random word's domain of `SUM`, "X4LROUND".
const DOMAIN: u64 = 0x5834_4c52_4f55_4e44;

/// How many calls each ship has made in the step running now: the ship's runtime ID, the step, and how many.
pub(super) struct Calls<const N: usize>([Cell<(u64, u64, u32)>; N]);

impl<const N: usize> Calls<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0, 0)) }; N])
    }

    /// `ship` makes one more in step `tick`; how many that are by now. What is there from another step is a free place. None: no
    /// place is free.
    pub(super) fn add(&self, ship: u64, tick: u64) -> Option<u32> {
        let first = lockstep::mix(ship) as usize % N;
        let own = (first..N).chain(0..first).map(|at| &self.0[at]).find(|own| {
            let (who, when, _) = own.get();
            when != tick || who == ship
        })?;
        let (_, when, before) = own.get();
        let many = if when == tick { before + 1 } else { 1 };
        own.set((ship, tick, many));
        Some(many)
    }
}

/// This PC's.
static CALLS: Calls<PLACES> = Calls::new();
/// The ships with more than `MOST` in the last step that had some: the runtime ID, the step, and how many,
static MANY: [Cell<(u64, u64, u32)>; SHIPS] = [const { Cell::new((0, 0, 0)) }; SHIPS];
/// and how many ships these are.
static MANY_COUNT: AtomicUsize = AtomicUsize::new(0);

/// The scripts that wait for the next step, by their runtime IDs, in the order they were called in,
static HELD: [Cell<u64>; ROOM] = [const { Cell::new(0) }; ROOM];
/// and how many.
static HELD_COUNT: AtomicUsize = AtomicUsize::new(0);
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);

/// See the head: `sown_ru_often`,
static OFTEN: AtomicU64 = AtomicU64::new(0);
/// `sown_ru_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_ru_most`
static MOST_EVER: AtomicU64 = AtomicU64::new(0);
/// `sown_ru_held`,
static HOLDS: AtomicU64 = AtomicU64::new(0);
/// `sown_ru_late`
static LATE: AtomicU64 = AtomicU64::new(0);
/// and `sown_ru_full`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    MANY_COUNT.store(0, Relaxed);
    HELD_COUNT.store(0, Relaxed);
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
    let all = [&OFTEN, &SUM, &MOST_EVER, &HOLDS, &LATE, &FULL];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The one of the director's two lists that the next pass takes, and its place among them.
fn next_list(director: Address) -> (Address, usize) {
    let which = director.offset(ai_director::WAKE_VECTOR_INDEX).load_plain::<u32>() as usize;
    (director.offset(ai_director::WAKE_VECTORS + which * LIST), which)
}

/// X4 does not wake `script` in its next pass. Why it was to wake stays in the script. False: it was not to wake then.
pub(super) fn take_out(director: Address, script: Address) -> bool {
    let (list, which) = next_list(director);
    let [first, end] = list.load_plain::<[usize; 2]>();
    let place = script.offset(ai_script_context::WAKE_POSITIONS + which * size_of::<i64>());
    let at = usize::try_from(place.load_plain::<i64>()).ok();
    let entry = at.map(|at| first + at * size_of::<usize>()).filter(|&entry| entry < end).map(Address::new);
    let Some(entry) = entry.filter(|entry| entry.load_plain::<Address>() == script) else { return false };
    entry.store_plain(Address::NULL);
    place.store_plain(-1_i64);
    true
}

/// How many scripts of the director's next list were called by another one and have not begun.
pub(super) fn not_begun(director: Address) -> u64 {
    let [first, end] = next_list(director).0.load_plain::<[usize; 2]>();
    let all = (first..end).step_by(size_of::<usize>()).map(|at| Address::new(at).load_plain::<Address>());
    let is_called = |own: &Address| {
        let begins = own.offset(ai_script_context::WAKE_MASK).load_plain::<u32>() & BEGINS != 0;
        let stack = own.offset(ai_script_context::CALL_FRAME).load_plain::<Address>();
        begins && !stack.is_null() && !stack.load_plain::<Address>().is_null()
    };
    all.filter(|own| !own.is_null()).filter(is_called).count() as u64
}

/// The script whose stack is at `stack`.
fn script_of(stack: Address) -> Option<Address> {
    let is_script = stack.offset(exec_state::CONTEXT_TYPE).load_plain::<u32>()
        == ai_script_context::REF_TYPE_AI_SCRIPT_CONTEXT;
    let data = stack.offset(exec_state::CONTEXT_DATA).load_plain::<usize>();
    data.checked_sub(ai_script_context::SCRIPT_REF_BASE).filter(|_| is_script).map(Address::new)
}

/// A script calls another one.
pub(super) extern "C" fn on_call(
    director: usize,
    caller: Address,
    name: usize,
    parameters: usize,
    further: usize,
) -> Address {
    let made = original::<CallFn>(Site::Calls)(director, caller, name, parameters, further);
    if super::requested() && gate::on_frame_thread() && !made.is_null() {
        let script = script_of(made);
        let whose = |own: &Address| own.offset(ai_script_context::ENTITY).load_plain::<Address>();
        if let Some(ship) = script.as_ref().map(whose).filter(|ship| !ship.is_null()) {
            let waits = called(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), gate::tick());
            if let Some(script) = script.filter(|_| waits && !IS_OFF.load(Relaxed)) {
                hold(Address::new(director), script);
            }
        }
    }
    made
}

/// `script` begins with the next step.
fn hold(director: Address, script: Address) {
    let held = HELD_COUNT.load(Relaxed);
    let Some(own) = HELD.get(held) else { return count(&FULL) };
    if take_out(director, script) {
        own.set(script.offset(ai_script_context::ID).load_plain::<u64>());
        HELD_COUNT.store(held + 1, Relaxed);
        count(&HOLDS);
    }
}

/// The live script with the runtime ID `script`; None: it is over.
fn live(script: u64) -> Option<Address> {
    registry::map().and_then(|map| registry::find_in(map, script, 0)).map(Address::of)
}

/// A script of the one with the runtime ID `ship` has called another one in step `tick`. True: it has called more than `MOST`.
fn called(ship: u64, tick: u64) -> bool {
    let many = CALLS.add(ship, tick).unwrap_or_else(|| {
        count(&FULL);
        0
    });
    if many > MOST {
        note(ship, tick, many);
    }
    many > MOST
}

/// For the sum: `ship` has made so `many` calls in step `tick`.
fn note(ship: u64, tick: u64, many: u32) {
    MOST_EVER.fetch_max(many.into(), Relaxed);
    let known = MANY_COUNT.load(Relaxed);
    let at = MANY[..known].iter().position(|own| own.get().0 == ship).unwrap_or(known);
    let Some(own) = MANY.get(at) else { return count(&FULL) };
    own.set((ship, tick, many));
    MANY_COUNT.store(known.max(at + 1), Relaxed);
}

/// Every PC before X4's scripts run: what the ships with many calls did in the last step goes into the sum, and the scripts that
/// were held wake.
pub(super) fn before_scripts(director: Address) {
    LATE.fetch_add(not_begun(director), Relaxed);
    let known = MANY_COUNT.swap(0, Relaxed);
    for (ship, tick, many) in MANY[..known].iter().map(Cell::get) {
        let own = registry::find(ship).map(Address::of);
        if own.is_some_and(|own| decides(local::sector_key(own.value())) == Decides::Everyone) {
            count(&OFTEN);
            let key = leave::key_by_all(ship).unwrap_or(0);
            SUM.fetch_add(lockstep::seed(DOMAIN, tick, key, many.into(), 0, 0), Relaxed);
        }
    }
    let held = HELD_COUNT.swap(0, Relaxed);
    let wake = ai_director::function::REQUEST_WAKE.as_c_fn::<WakeFn>();
    for script in HELD[..held].iter().filter_map(|own| live(own.get())) {
        wake(director.value(), script.value());
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ru_often", OFTEN.load(Relaxed)).hex64("sown_ru_sum", SUM.load(Relaxed));
    row.u64("sown_ru_most", MOST_EVER.load(Relaxed)).u64("sown_ru_held", HOLDS.load(Relaxed));
    row.u64("sown_ru_late", LATE.load(Relaxed)).u64("sown_ru_full", FULL.load(Relaxed));
}
