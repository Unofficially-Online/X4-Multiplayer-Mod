//! X4MP_V3_REGISTER: a far ship is touched only when it is due.
//!
//! X4 visits every flying ship every step. A far ship has its full update every 12th step (keyed turns), and the
//! visit after it carries the new state into the other bank; the ten visits after that write what is there. The
//! register keeps, by the ship's place in the pass's task table, whether it is asleep and whose turn it has. A ship
//! falls asleep in a step in which its visit would write nothing at all (`asks`), and is awake again
//! - at its next turn, known from its key;
//! - when X4 carries out an order for it, for its formation or that names it, or has one waiting (`wake`): every change
//!   of a ship from outside the pass goes through that queue but one;
//! - when X4 wrote its flight parameters (`slots`), which is that one;
//! - when its state came from the PC that decides for its sector (`told`), written by hand and without an order;
//! - when a ship of its batch came or went and its formation has another place for it (asked then).
//!
//! While no ship came or went, a pass lays out nothing: the task table, the keys, the agent map and the walk's list
//! are the last pass's, and the key stage, the groups and the counts run over the awake ships only (`order`). In a
//! step with another list everything is laid out as ever, and only the update of the sleepers is left out; with
//! X4MP_V3_CARRY their visit in the key stage too (`carry`).
//!
//! Exact, so no part of the simulation: a client whose ships are all awake computes the same. And every client has the
//! same ships awake, for all that decides it is the simulation's: a wake that was missed after all would be missed by
//! all. So a ship's row holds the word of its formation place too.
//! After the step of a late join the register stays out, on the joiner too, until the round ends (`joined`): no late
//! join with sleepers has been played green. A Resync or a load begins another round, with the register.
//! 0 off (unset); 1 every ship is visited as ever and each one that would sleep is asked whether its visit would have
//! changed anything (`v3_missed`, why and who: the wakes that are not known); 2 on. "0/2": client 1's, client 2's.
//! Runs beside X4MP_PIPE_FAR=2 with parts 2 and 4 and without 1 (X4MP_PIPE_FAR_PARTS=6), in path_pass's own pass with
//! keyed turns of 12; never with X4MP_PIPE_FAR_THIRD or X4MP_PIPE_PATH. With X4MP_V3_SCRIPTS it does run: the wakes are
//! taken before the scripts begin, and an order of theirs is in the queue before X4 carries it out. A/B name: v3_register.
pub(crate) mod asks;
pub(crate) mod carry;
pub(crate) mod slots;
#[cfg(test)]
mod tests;
pub(crate) mod wake;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, lockstep};

use super::ab::{self, Change};
use super::pipe_far::{self, lists::Start, memo, third};
use super::{pipe_path, switches};
use crate::determinism::navigation::path_determinism::client_slot;
use crate::determinism::navigation::path_parallel::{map_get, period};
use crate::determinism::navigation::path_stamp;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_REGISTER";
/// The switch not read yet.
pub(crate) const UNREAD: u32 = u32::MAX;
/// Every ship is visited, the sleepers are asked.
const VERIFY: u32 = 1;
/// The sleepers are left out.
const ON: u32 = 2;
/// The keyed turns it was made for.
const TURN: u32 = 12;
/// Every so many turns' sleepers are asked in value 2 whether they slept through a change.
const SAMPLED: u64 = 8;
/// The most ships one pass lays out (path_parallel's MAX_TASKS).
const SHIPS: usize = 131_072;
/// The most batches of one pass (path_parallel's MAX_BATCHES).
const BATCHES: usize = 64;

/// The ship is visited.
const AWAKE: u8 = 0;
/// It is not.
const ASLEEP: u8 = 1;
/// It slept until its turn, which is this step.
const DUE: u8 = 2;
/// The turn of a ship that is updated every step.
const EVERY: u8 = u8::MAX;

/// One layout's ships by task: asleep or not, and their turns.
struct Table {
    /// `AWAKE`, `ASLEEP`, `DUE`.
    state: Cell<[u8; SHIPS]>,
    /// The step of twelve that is the ship's (its key's, or its leader's); `EVERY`.
    turn: Cell<[u8; SHIPS]>,
    /// `memo`'s word of its place in its formation, as the last cheap update left it; 0: none.
    word: Cell<[u64; SHIPS]>,
}

impl Table {
    /// Nobody.
    const fn new() -> Self {
        Self { state: Cell::new([AWAKE; SHIPS]), turn: Cell::new([0; SHIPS]), word: Cell::new([0; SHIPS]) }
    }
}

/// The batches as one pass laid them out.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Layout {
    /// How many.
    n: usize,
    /// Each one.
    at: [Start; BATCHES],
}

impl Layout {
    /// None.
    const NONE: Self = Self { n: 0, at: [Start::NONE; BATCHES] };

    /// `other` has the same batches in the same order, whatever is in them.
    fn batches_of(&self, other: &Self) -> bool {
        self.n == other.n && self.at[..self.n].iter().zip(&other.at).all(|(x, y)| x.batch == y.batch)
    }
}

/// This pass (pathing thread, before its key stage; the pass's threads and, once it is laid out, the frame thread).
#[derive(Clone, Copy)]
pub(crate) struct Pass {
    /// The switch's value; 0: the register is not in this pass.
    mode: u32,
    /// Only the ships of `order` are visited, the tables are the last pass's.
    quick: bool,
    /// Another list, and the sleepers' rows go over without a visit (`ON`), or are compared with it (`VERIFY`); else 0.
    carry: u32,
    /// The last pass's table is known.
    known: bool,
    /// The table read and the one written.
    tables: [u8; 2],
    /// The step's place in the turns.
    turn: u8,
    /// Ships that slept until now are asked (value 2).
    sampled: bool,
    /// The lists are the last pass's.
    same: bool,
    /// The pass's ships, and those visited.
    ships: [u32; 2],
}

impl Pass {
    /// Not the register's.
    const NONE: Self = Self {
        mode: 0,
        quick: false,
        carry: 0,
        known: false,
        tables: [0; 2],
        turn: 0,
        sampled: false,
        same: false,
        ships: [0; 2],
    };
}

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The two tables.
static TABLES: [Table; 2] = [const { Table::new() }; 2];
/// The ships a quick pass visits, by task, ascending.
static ORDER: Cell<[u32; SHIPS]> = Cell::new([0; SHIPS]);
/// This pass.
static PASS: Cell<Pass> = Cell::new(Pass::NONE);
/// The register's last pass came to its end, and nothing else ran since: the table it wrote.
static DONE: Cell<Option<u8>> = Cell::new(None);
/// That pass's batches, and the hashes of their keys.
static LAYOUT: Cell<Layout> = Cell::new(Layout::NONE);
/// The hashes.
static HASHES: Cell<[u64; BATCHES]> = Cell::new([0; BATCHES]);
/// The step after which a player joined this round, the last one's (0: nobody did). The register is out since.
static JOINED: AtomicU64 = AtomicU64::new(0);
/// A ship was dealt into a batch in this step.
static ASSIGNED: AtomicU32 = AtomicU32::new(0);
/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: the register's passes, the quick ones, those that knew nothing of the last pass; ships visited in the
/// quick ones; ships left out of X4's part.
const COUNT_NAMES: [&str; 5] = ["v3_passes", "v3_quick", "v3_blind", "v3_visits", "v3_slept"];

/// The place of `i` in a table of `T`.
#[inline(always)]
fn place<T: Copy, const N: usize>(cell: &Cell<[T; N]>, i: u32) -> Address {
    Address::new(cell.as_ptr() as usize + i as usize * size_of::<T>())
}

/// The switch.
fn mode() -> u32 {
    read(SWITCH, &SWITCHED)
}

/// Switch `name`, this client's part of it: 0, 1 or 2. Read once, then `cell` (`UNREAD` before) has it.
pub(crate) fn read(name: &CStr, cell: &AtomicU32) -> u32 {
    let known = cell.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 16];
    let length = switches::setting(name, &mut text) as usize;
    let text = text.get(..length).unwrap_or(&[]);
    let slot = if text.contains(&b'/') { client_slot() } else { 1 };
    if slot == 0 {
        return 0; // no session yet: asked again
    }
    let read = pipe_far::parse_to(text, slot, b'2');
    cell.store(read, Relaxed);
    read
}

/// A step begins (frame thread): X4's order calls are ours before the first pass that needs them. A joiner needs none.
pub(crate) fn step_begin() {
    if value() != 0 {
        wake::arm();
    }
}

/// X4's calls back at the gate's stop; false: one is someone else's.
pub(crate) fn restore() -> bool {
    JOINED.store(0, Relaxed); // the next round's joiner says so before its first step
    wake::restore()
}

/// The register's value for a pass of this round.
fn value() -> u32 {
    if JOINED.load(Relaxed) == 0 { mode() } else { 0 }
}

/// The pathing thread, RunPass's place: until `begin` this pass is not the register's.
pub(crate) fn pass_starts() {
    PASS.set(Pass::NONE);
    ASSIGNED.store(0, Relaxed);
}

/// The pathing thread: X4's own pass runs, every ship is updated.
pub(crate) fn forget() {
    PASS.set(Pass::NONE);
    DONE.set(None);
}

/// The pathing thread: a new ship is dealt into a batch (its Agent may lie where another's was).
pub(crate) fn assigned(agent: Address) {
    if mode() != 0 {
        ASSIGNED.store(1, Relaxed);
        wake::wake(agent);
        // that other ship's row is not this one's
        if let Some((table, i)) = row_of(DONE.get(), || map_get(agent.value())) {
            let table = &TABLES[usize::from(table)];
            place(&table.turn, i).store_plain::<u8>(EVERY);
            place(&table.word, i).store_plain::<u64>(0);
        }
    }
}

/// The table `done` and the row in it that `find` gives. Without a table nobody looks: in the first pass every ship is
/// new and no pass has filled the map yet, which a look-up walks from end to end then (24 s of a start, measured).
fn row_of(done: Option<u8>, find: impl FnOnce() -> Option<u32>) -> Option<(u8, u32)> {
    done.and_then(|table| Some((table, find()?)))
}

/// The pathing thread, path_parallel's pass begins: until `begin` it is not the register's. The table the last pass
/// left, good for this one only.
pub(crate) fn pass_opens() -> Option<u8> {
    let done = DONE.get();
    forget();
    done
}

/// The pathing thread, path_pass's own pass of step `tick` (`own`), its batches' heads laid out (`starts`, `ships`),
/// before the walk. `done`: `pass_opens`; `keys`: every ship of the last pass had a key. True: a quick pass, the task
/// table is as it is.
pub(crate) fn begin(
    done: Option<u8>,
    tick: u64,
    own: bool,
    keys: bool,
    ships: u32,
    starts: impl Iterator<Item = Start>,
) -> bool {
    let mode = value();
    let on = mode != 0
        && own
        && period() == TURN
        && ab::on(Change::V3Register)
        && ab::on(Change::PipeFar)
        && pipe_far::plain_lists()
        && !third::on()
        && !pipe_path::move_beside()
        && wake::armed();
    let woken = wake::take(on && done.is_some());
    if !on {
        return false;
    }
    let mut layout = Layout::NONE;
    for start in starts {
        if layout.n == BATCHES {
            return false;
        }
        layout.at[layout.n] = start;
        layout.n += 1;
    }
    let known = done.is_some() && woken.is_some();
    let read = done.unwrap_or(0);
    if known {
        let state = &TABLES[usize::from(read)].state;
        for k in 0..woken.unwrap_or(0) {
            if let Some(i) = map_get(wake::woken(k)) {
                place(state, i).store_plain::<u8>(AWAKE);
            }
        }
    }
    let same =
        known && ASSIGNED.load(Relaxed) == 0 && keys && layout == LAYOUT.get() && pipe_far::lists::follows();
    let quick = same && mode == ON;
    let may = known
        && !same
        && mode == ON
        && keys
        && layout.batches_of(&LAYOUT.get())
        && pipe_far::lists::follows();
    let carry = carry::pass_begins(tick, may);
    LAYOUT.set(layout);
    let turn = (tick % u64::from(TURN)) as u8;
    let visits = if quick { put_in_order(read, turn, ships) } else { ships };
    PASS.set(Pass {
        mode,
        quick,
        carry,
        known,
        tables: [read, if quick { read } else { read ^ 1 }],
        turn,
        sampled: mode == ON && (tick / u64::from(TURN)).is_multiple_of(SAMPLED),
        same,
        ships: [ships, visits],
    });
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(u64::from(quick), Relaxed);
    COUNTS[2].fetch_add(u64::from(!known), Relaxed);
    if quick {
        COUNTS[3].fetch_add(u64::from(visits), Relaxed);
    }
    quick
}

/// The ships of a quick pass into `ORDER`: those awake and those whose turn it is. How many.
fn put_in_order(table: u8, turn: u8, ships: u32) -> u32 {
    let table = &TABLES[usize::from(table)];
    let mut n = 0u32;
    for i in 0..ships {
        let at = place(&table.state, i);
        let mut visited = at.load_plain::<u8>() != ASLEEP;
        if !visited && place(&table.turn, i).load_plain::<u8>() == turn {
            at.store_plain::<u8>(DUE);
            visited = true;
        }
        place(&ORDER, n).store_plain::<u32>(i);
        n += u32::from(visited);
    }
    n
}

/// The ships this pass visits, of `ships`.
#[inline]
pub(crate) fn visits(ships: u32) -> u32 {
    let pass = PASS.get();
    if pass.quick { pass.ships[1] } else { ships }
}

/// This pass's sleepers that nobody asked (frame thread, the pass laid out; pathing thread).
pub(crate) fn unasked() -> u32 {
    let pass = PASS.get();
    if pass.quick { pass.ships[0] - pass.ships[1] } else { 0 }
}

/// This pass's ships whose controllers nobody stamped because they sleep (frame thread, the pass laid out).
pub(crate) fn unstamped() -> u32 {
    unasked() + carry::carried()
}

/// A quick pass's order: the task of its `s`th visit at `4 * s`. None: the `s`th visit is task `s`.
#[inline]
pub(crate) fn order() -> Option<Address> {
    PASS.get().quick.then(|| Address::new(ORDER.as_ptr() as usize))
}

/// The task of visit `s`.
#[inline(always)]
pub(crate) fn task_of(order: Option<Address>, s: u32) -> u32 {
    match order {
        None => s,
        Some(order) => order.offset(s as usize * size_of::<u32>()).load_plain::<u32>(),
    }
}

/// The words of the formation places this pass writes, by task; NULL while the register is not in it.
#[inline]
pub(crate) fn places() -> Address {
    let pass = PASS.get();
    if pass.mode == 0 { Address::NULL } else { place(&TABLES[usize::from(pass.tables[1])].word, 0) }
}

/// X4's UpdateFormationState just wrote `bank` for task `i`, ship `agent` (the thread that ran it). `places`: `places()`.
#[inline]
pub(crate) fn remember(places: Address, i: u32, agent: Address, bank: Address) {
    if !places.is_null()
        && let Some(word) = memo::word(agent, bank)
    {
        places.offset(i as usize * size_of::<u64>()).store_plain::<u64>(word);
    }
}

/// The word of task `i`'s ship, whose row in the table read is `was` (None: it has none), goes with it into the table
/// written.
#[inline]
fn carry(tables: [u8; 2], was: Option<u32>, i: u32) -> u64 {
    let [read, write] = tables.map(|table| &TABLES[usize::from(table)].word);
    let word = was.map_or(0, |was| place(read, was).load_plain::<u64>());
    if tables[0] != tables[1] {
        place(write, i).store_plain::<u64>(word);
    }
    word
}

/// The frame thread, after step `step`, whose end a joiner loads: on every PC that plays, and on the joiner at its
/// admission. From the next pass on every ship is visited.
pub(crate) fn joined(step: u64) {
    DONE.set(None);
    JOINED.store(step, Relaxed);
}

/// The frame thread, between two steps: the ships of `runtimes` have just got their Agents, controllers and banks from
/// another PC (session/own_snap: a carry, a turn, a crossing). They and their formations are awake in the next pass.
/// None: nobody says which ships, everybody is.
pub(crate) fn told(runtimes: Option<&[u64]>) {
    if !wake::watching() {
        return;
    }
    if runtimes.is_none_or(|runtimes| !wake::told(runtimes)) {
        DONE.set(None);
    }
}

/// `agent`'s ship counts as visited in the last pass: the stamp its controller has is meant (`stamp_of`).
fn visited(agent: Address) {
    let pass = PASS.get();
    if pass.mode != 0
        && let Some(i) = map_get(agent.value())
    {
        place(&TABLES[usize::from(pass.tables[1])].state, i).store_plain::<u8>(AWAKE);
    }
}

/// The end of the walk's view (pathing thread): each ship's turn written down, the sleepers left out.
pub(crate) struct Turns {
    /// The pass.
    pass: Pass,
    /// Ships left out.
    left: u32,
}

impl Turns {
    /// For this pass.
    pub(crate) fn begin() -> Self {
        Self { pass: PASS.get(), left: 0 }
    }

    /// Task `i`, of a batch whose ships X4 may update cheaply (`far`), takes its turns by `key` and is `cheap` in this
    /// step. True: it is left out.
    #[inline(always)]
    pub(crate) fn leaves(&mut self, i: u32, far: bool, key: u64, cheap: bool) -> bool {
        if self.pass.mode == 0 {
            return false;
        }
        let table = &TABLES[usize::from(self.pass.tables[1])];
        let turn = if far && key != 0 { (lockstep::mix(key) % u64::from(TURN)) as u8 } else { EVERY };
        place(&table.turn, i).store_plain::<u8>(turn);
        let state = place(&table.state, i);
        let asleep = state.load_plain::<u8>() == ASLEEP;
        if !cheap && asleep {
            state.store_plain::<u8>(AWAKE);
        }
        if !cheap && asleep && self.pass.carry != 0 && place(&table.word, i).load_plain::<u64>() == 0 {
            carry::late();
        }
        let left = cheap && asleep && self.pass.mode == ON;
        self.left += u32::from(left);
        left
    }

    /// The counts.
    pub(crate) fn done(&self) {
        if self.pass.mode != 0 {
            COUNTS[4].fetch_add(u64::from(self.left + unasked()), Relaxed);
        }
    }
}

/// Sleepers are left out of this pass.
#[inline]
pub(crate) fn leaving() -> bool {
    PASS.get().mode == ON
}

/// The frame thread, the pass over: `agent`'s ship was asleep in it and nobody visited it.
fn unvisited(agent: Address) -> bool {
    let pass = PASS.get();
    (pass.quick || pass.carry == ON)
        && map_get(agent.value()).is_some_and(|i| {
            place(&TABLES[usize::from(pass.tables[1])].state, i).load_plain::<u8>() == ASLEEP
        })
}

/// `agent`'s ship was not visited in the last pass, and X4's refresh of its controller was left out with the visit.
/// The stamp that refresh would have left, its time's bits and its bank, for whoever compares ships between PCs or
/// hands them to a joiner; `stamped`: the time that is there. None: the ship was visited, or X4 refreshed it since.
pub(crate) fn stamp_of(agent: Address, stamped: f64) -> Option<(u64, u32)> {
    if !wake::watching() || !unvisited(agent) {
        return None;
    }
    let (now, bank) = step_stamp();
    (stamped <= now).then(|| (now.to_bits(), bank))
}

/// For C (session/world_nav.h: the world check's and the join's look at a ship; session/join/join/saver.h and
/// path_orders.h: the step of a join; session/own_snap/own_snap.h: a state from another PC).
mod to_c {
    x4::c_api_function! {
        [] x4v3r stamp_of(agent: usize, time: *mut f64, bank: *mut u32) -> i32 = {
            let time = x4::Address::new(time as usize);
            let stamp = super::stamp_of(x4::Address::new(agent), time.load_plain::<f64>());
            if let Some((now, read)) = stamp {
                time.store_plain::<u64>(now);
                x4::Address::new(bank as usize).store_plain::<u32>(read);
            }
            i32::from(stamp.is_some())
        }
    }
    x4::c_api_function! { [] x4v3r joined(step: u64) = super::joined(step) }
    x4::c_api_function! { [] x4v3r apply_orders(manager: usize) = super::wake::apply_orders(manager) }
    x4::c_api_function! { [] x4v3r watches() -> i32 = i32::from(super::wake::watching()) }
    x4::c_api_function! { [] x4v3r told(runtimes: *const u64, count: usize) =
    super::told((!runtimes.is_null()).then(|| x4::c::slice(runtimes, count))) }
}

/// The last step's stamp: its time and the bank it read.
fn step_stamp() -> (f64, u32) {
    let step = &path_stamp::STATE.step;
    (step.now.get(), step.bank.get())
}

/// Task `i` is left out (asked only while `leaving`, after its `Turns::leaves`).
#[inline(always)]
pub(crate) fn left(i: u32) -> bool {
    place(&TABLES[usize::from(PASS.get().tables[1])].state, i).load_plain::<u8>() == ASLEEP
}

/// The last pass's hash of batch `b`'s keys (a quick pass: they are the same).
pub(crate) fn hash(b: usize) -> u64 {
    HASHES.at(b)
}

/// The pathing thread, the pass over (`hashes`: its batches'): what it wrote is good for the next one.
pub(crate) fn pass_done(hashes: impl Iterator<Item = u64>) {
    let pass = PASS.get();
    if pass.mode == 0 {
        return;
    }
    for (b, hash) in hashes.take(BATCHES).enumerate() {
        HASHES.set_at(b, hash);
    }
    DONE.set(Some(pass.tables[1]));
}

/// The status row's fields (none while the switch is off).
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    row.uint("v3", mode);
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    let pass = PASS.get();
    row.uint("v3_last", pass.ships[1]);
    row.u64("v3_joined", JOINED.load(Relaxed));
    wake::fields(row);
    asks::fields(row);
    carry::fields(row);
}
