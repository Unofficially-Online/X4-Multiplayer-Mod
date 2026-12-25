//! X4MP_PIPE_FAR_THIRD=1 (unset or anything else: off): a measurement. Two thirds of the far ships' batches are not
//! in a step's path pass at all: no task, no key, no stamp, no visit.
//!
//! X4 deals its ships into about 30 batches in two lists: ships whose flight is computed from the step's length, and
//! the far ones, whose flight takes the game time less its own last step (0xeb27c0). Only the second list's batches
//! take turns (`(place + step) % 3`); a far ship stands still between its full updates with and without this, and its
//! full update stays every 12th step: every fourth visit.
//!
//! The two state banks change places every step, so a ship left out would show the state before its last visit in
//! every second step. Its visit therefore writes both, after every update of the pass (`both_banks`), all but what the
//! controllers' refresh takes from a bank once (waypoint and formation events, transitions): that stays in the bank
//! the visit wrote, which is the bank read three steps later.
//!
//! NOT for two players: the bank read is written while the frame thread may read it, a ship's change of list and its
//! waypoint events are seen up to two steps later, and the stamps' hash names ships that were not stamped. It is a
//! part of the simulation. Runs only beside X4MP_PIPE_FAR=2 with its parts 2 and 4 and without 1
//! (X4MP_PIPE_FAR_PARTS=6), in path_pass's own pass with keyed turns of 12, and never with X4MP_PIPE_PATH. A/B name:
//! pipe_far_third.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, pathing_state};
use x4::mem::{Plain, prefetch};
use x4::{Address, Cell, Row};

use super::{LISTS, ON, QUIET, STAMPS, UNREAD, lists};
use crate::determinism::navigation::path_parallel::period;
use crate::perf::ab::{self, Change};
use crate::perf::{pipe_path, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_PIPE_FAR_THIRD";
/// The steps between two visits.
const STRIDE: u64 = 3;
/// The keyed turns it was made for, in steps, and in visits.
const TURN: u32 = 12;
/// The most batches of one pass (path_parallel's MAX_BATCHES).
const BATCHES: usize = 64;
/// A full update every so many visits.
const TURN_VISITS: u64 = TURN as u64 / STRIDE;
/// A turn no key has: every ship of the batch stays cheap.
const NO_TURN: u64 = TURN_VISITS;
/// The formation banks.
const FORMATION_BANKS: usize = navigation_agent::FORMATION_BANKS;
/// The bytes of one formation bank.
const FORMATION_BANK: usize = 0x60;
/// Of a formation bank, the bytes before its two event flags.
const FORMATION_KEPT: usize = 0x58;
/// The last of them: the flags of the formation's shape and of its leader.
const FORMATION_FLAGS: usize = 0x5a;
/// The state bank's words a cheap visit copies: the place, then the speeds behind the second hole.
const PLACE: [(usize, usize); 2] = [(0, 0x60), (0x90, 0xd0)];

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// This pass (pathing thread, before its lists; the pass's threads and, once it is laid out, the frame thread read
/// it): 0 every batch, else 1 + the step's place in the stride.
static PASS: AtomicU32 = AtomicU32::new(0);
/// This pass's step (with `PASS`).
static STEP: AtomicU64 = AtomicU64::new(0);
/// This pass's jobs (with `PASS`).
static JOBS: Cell<Jobs> = Cell::new(Jobs::NONE);

/// The batches that are in the pass, by path_parallel's number.
#[derive(Clone, Copy)]
pub(crate) struct Jobs {
    /// Each one's place among all batches, from 0.
    pub places: [u8; BATCHES],
    /// It is a far one: left out in two steps of three.
    pub far: [bool; BATCHES],
}

impl Jobs {
    /// None.
    const NONE: Self = Self { places: [0; BATCHES], far: [false; BATCHES] };
}

/// What happened (the status row): passes with batches left out, batches and ships left out, batches visited out of
/// their turn (a ship came or went), ships written into both banks.
static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// The switch.
fn switched() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 4];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let on = text.get(..length) == Some(b"1");
    SWITCHED.store(u32::from(on), Relaxed);
    on
}

/// The pathing thread, RunPass's place: no batch is left out (until `begin`).
pub(crate) fn end() {
    PASS.store(0, Relaxed);
}

/// The pathing thread, before path_pass's own pass of step `tick` lists its `batches`.
pub(crate) fn begin(tick: u64, batches: u32) {
    let on = switched()
        && period() == TURN
        && ab::on(Change::PipeFarThird)
        && ab::on(Change::PipeFar)
        && super::mode() == ON
        && super::parts() & (QUIET | LISTS | STAMPS) == LISTS | STAMPS
        && !pipe_path::late_layout()
        && lists::whole(batches);
    STEP.store(tick, Relaxed);
    PASS.store(if on { 1 + (tick % STRIDE) as u32 } else { 0 }, Relaxed);
    if on {
        COUNTS[0].fetch_add(1, Relaxed);
    }
}

/// This pass leaves batches out.
#[inline]
pub(crate) fn on() -> bool {
    PASS.load(Relaxed) != 0
}

/// The batch at `place` (from 1) has its visit in step `tick`.
fn due(place: u32, tick: u64) -> bool {
    (place as u64 + tick).is_multiple_of(STRIDE)
}

/// Batch number `b` (from 0) is a far one: of the second list, and X4 updates its ships cheaply between their turns.
fn is_far(second: bool, batch: Address) -> bool {
    on() && second && batch.load_plain::<u8>() != 0
}

/// Batch number `b` (from 0) is left out: a far one, not its turn, and as many ships in it as at the last step.
pub(crate) fn leaves(b: usize, second: bool, batch: Address, members: u64) -> bool {
    if !is_far(second, batch) || members == 0 || due(b as u32 + 1, STEP.load(Relaxed)) {
        return false;
    }
    if !lists::as_last(b, batch.value(), members) {
        COUNTS[3].fetch_add(1, Relaxed);
        return false;
    }
    COUNTS[1].fetch_add(1, Relaxed);
    COUNTS[2].fetch_add(members, Relaxed);
    true
}

/// Batch number `b` (from 0) is in the pass, as job `job`.
pub(crate) fn takes(job: usize, b: usize, second: bool, batch: Address) {
    if job < BATCHES && on() {
        let mut jobs = JOBS.get();
        jobs.places[job] = b as u8;
        jobs.far[job] = is_far(second, batch);
        JOBS.set(jobs);
    }
}

/// The pass's jobs; None: every batch is in it, in its place.
pub(crate) fn jobs() -> Option<Jobs> {
    on().then(|| JOBS.get())
}

/// The keyed turns of job `job`, in visits: how many, and whose it is. None: the pass's own.
pub(crate) fn turn(jobs: &Jobs, job: usize) -> Option<(u64, u64)> {
    let place = u32::from(*jobs.places.get(job)?) + 1;
    jobs.far[job].then(|| (TURN_VISITS, turn_at(place, STEP.load(Relaxed))))
}

/// Whose turn it is among the ships of the batch at `place` in step `tick`: the same for every batch of the step, so
/// that a formation in several batches moves together; out of its visits nobody's.
fn turn_at(place: u32, tick: u64) -> u64 {
    if due(place, tick) { tick / STRIDE % TURN_VISITS } else { NO_TURN }
}

/// The lines `both_banks` reads and writes, asked for.
#[inline]
pub(crate) fn lines(agent: Address) {
    for bank in 0..2 {
        let state = agent.offset(navigation_agent::STATE_BANKS + bank * pathing_state::BANK_SIZE as usize);
        for line in [0, 0x40, 0x90, 0xc8] {
            prefetch(state.offset(line));
        }
        let formation = agent.offset(FORMATION_BANKS + bank * FORMATION_BANK);
        prefetch(formation);
        prefetch(formation.offset(FORMATION_FLAGS));
    }
}

/// `value` at `at`, unless it is there: the line stays in the other cores' caches.
#[inline(always)]
fn put<T: Plain + PartialEq>(at: Address, value: T) {
    if at.load_plain::<T>() != value {
        at.store_plain(value);
    }
}

/// A visited far ship, after every update of the pass: what its visit left in bank `written` into the other one too.
#[inline]
pub(crate) fn both_banks(agent: Address, written: u32) {
    let size = pathing_state::BANK_SIZE as usize;
    let bank = |b: u32| agent.offset(navigation_agent::STATE_BANKS + b as usize * size);
    let (from, to) = (bank(written), bank(written ^ 1));
    for (lo, hi) in PLACE {
        for at in (lo..hi).step_by(16) {
            put(to.offset(at), from.offset(at).load_plain::<[u64; 2]>());
        }
    }
    let bank = |b: u32| agent.offset(FORMATION_BANKS + b as usize * FORMATION_BANK);
    let (from, to) = (bank(written), bank(written ^ 1));
    for at in (0..FORMATION_KEPT).step_by(8) {
        put(to.offset(at), from.offset(at).load_plain::<u64>());
    }
    put(to.offset(FORMATION_KEPT), from.offset(FORMATION_KEPT).load_plain::<u16>());
    put(to.offset(FORMATION_FLAGS), from.offset(FORMATION_FLAGS).load_plain::<u8>());
}

/// `ships` were written into both banks.
pub(crate) fn wrote(ships: u32) {
    COUNTS[4].fetch_add(u64::from(ships), Relaxed);
}

/// The status row's fields (none while the switch is off).
pub(super) fn fields(row: &mut Row<'_>) {
    if !switched() {
        return;
    }
    let names = ["third_passes", "third_batches", "third_left", "third_early", "third_both"];
    for (name, count) in names.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In any three steps a batch is due once; in any twelve every key has one full update, in a due step, and in one
    /// step it is the same key's turn in every due batch.
    #[test]
    fn every_ship_is_visited_every_third_step_and_full_every_twelfth() {
        for place in 1..=30 {
            for from in 0..12 {
                assert_eq!((from..from + 3).filter(|&t| due(place, t)).count(), 1);
                for key in 0..TURN_VISITS {
                    let full = (from..from + 12).filter(|&t| turn_at(place, t) == key);
                    assert_eq!(full.clone().count(), 1, "batch {place}, key {key}, from step {from}");
                    assert!(full.into_iter().all(|t| due(place, t)));
                }
                if due(place, from) {
                    assert_eq!(turn_at(place, from), turn_at(place % 3 + 3, from));
                }
            }
        }
    }

    /// Of neighbouring batches as many are due in each step, to within one.
    #[test]
    fn the_batches_are_level() {
        for tick in 0..3 {
            assert_eq!((16..=30).filter(|&place| due(place, tick)).count(), 5);
        }
    }

    /// The other bank holds the visit's place and formation, and keeps its own events; the written one is as it was.
    #[test]
    fn both_banks_hold_the_visit_but_each_its_own_events() {
        let mut ship = [0u64; 0x1000 / 8];
        let agent = Address::new(ship.as_mut_ptr() as usize);
        let size = pathing_state::BANK_SIZE as usize;
        for written in 0..2u32 {
            let state = |b: u32| navigation_agent::STATE_BANKS + b as usize * size;
            let formation = |b: u32| FORMATION_BANKS + b as usize * FORMATION_BANK;
            for at in 0..size {
                agent.offset(state(written) + at).store_plain::<u8>(0x11);
                agent.offset(state(written ^ 1) + at).store_plain::<u8>(0x22);
            }
            for at in 0..FORMATION_BANK {
                agent.offset(formation(written) + at).store_plain::<u8>(0x33);
                agent.offset(formation(written ^ 1) + at).store_plain::<u8>(0x44);
            }
            both_banks(agent, written);
            for at in 0..size {
                let copied = PLACE.iter().any(|&(lo, hi)| (lo..hi).contains(&at));
                assert_eq!(agent.offset(state(written) + at).load_plain::<u8>(), 0x11);
                assert_eq!(
                    agent.offset(state(written ^ 1) + at).load_plain::<u8>(),
                    if copied { 0x11 } else { 0x22 },
                    "state byte {at:#x}"
                );
            }
            let waypoint = pathing_state::APPROACHING_WAYPOINT_TIME..pathing_state::NOTIFIED.offset + 1;
            assert!(PLACE.iter().all(|&(lo, hi)| hi <= waypoint.start || lo >= waypoint.end));
            for at in 0..FORMATION_BANK {
                assert_eq!(agent.offset(formation(written) + at).load_plain::<u8>(), 0x33);
                assert_eq!(
                    agent.offset(formation(written ^ 1) + at).load_plain::<u8>(),
                    if at <= FORMATION_FLAGS { 0x33 } else { 0x44 },
                    "formation byte {at:#x}"
                );
            }
        }
    }
}
