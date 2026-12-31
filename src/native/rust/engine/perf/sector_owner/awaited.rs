//! A player comes into a sector that has an owner without having flown there: a mission puts them there, or a teleport or a
//! start does. Around them it stands still until its owner has handed it over; by a click's teleport they wait before it
//! (`arrivals`). MEASURED (s73-busy, s74-busy, two players at once): 860 to 930 steps, 46 s, in which a ship that was told
//! to dock did not move by a metre. Each of the two sectors had four turns of some 100 steps. They shared a line and 2.5 ms
//! of each step, and the last two turns told nothing that would have stayed otherwise.
//! So such a sector goes first and quickly (`travel`, `turns`). Its owner begins nothing else meanwhile: other hand-overs
//! rest, and other turns; the line is its own, and `MS` of each step. What can go one behind the other does not wait for
//! an answer: the objects are listed at once, the people go right behind the turn before them. And there is one proof,
//! before the last turn instead of behind it: what two PCs have otherwise once the scripts have ended goes with that turn,
//! and the hand-over right behind it.
//! By the rule `near` there is none: the sector flies from its hand-over on (`flies`), whoever waits is there in that step, and
//! all look at it around them, as at a place two players meet in. MEASURED by `far` in twelve hand-overs of kits 0482 to 0487:
//! the proof took 27 to 35 steps, all behind the last turn 36 to 45, of 128 to 148 in all. FORECAST for `near`: 85 to 95.
//! Not covered: what the last turn itself leaves otherwise. A test sees that (X4MP_SECTOR_CHECK_EACH), a game does not.
//! Every PC knows in the same step who waits: all have the same players and the same owners.
//! Goal: 100 steps from the arrival on, 5 s, at 150 ms between the PCs (sown_aw_longest).
//! MEASURED in t79b-jump-own, the first jump into such a sector: 151. No row said what the steps went by with, so each is
//! counted now under what the sector was at (`At`): sown_aw_first until its people have ended, sown_aw_last from then on.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row};

use super::turns::steps_in_a_row;

/// Milliseconds of a step in which such a sector is read: one of 19,000 objects takes six steps.
pub(super) const MS: u64 = 20;
/// Its people told in one record, at most, and those of one step who begin their scripts when it goes on.
pub(super) const PEOPLE: usize = 96;
/// Objects of it two PCs look at in one step.
pub(super) const LOOKS: u32 = 2_048;
/// What a sector a player waits for is at in one step, in the order these come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum At {
    /// It goes on: something else is read, or this PC does not know yet what the others have of it.
    Goes,
    /// It stands still, and its turn waits for the list of its objects and for all that was told before.
    Waits,
    /// It is read.
    Reads,
    /// Its turn is on its way, and its people right behind it.
    OnItsWay,
    /// Two PCs look at it.
    Proves,
    /// Its turn is done.
    Over,
}
/// How many these are.
pub(super) const ATS: usize = At::Over as usize + 1;
/// The bits of a slot number.
const SLOTS: usize = u32::BITS as usize;

/// The players who wait, by `bit`. The same on every PC.
static WAITERS: AtomicU32 = AtomicU32::new(0);
/// The first and the last step in which each of them waited last.
static RUNS: [Cell<[u64; 2]>; SLOTS] = [const { Cell::new([0; 2]) }; SLOTS];
/// Times one began to wait,
static WAITS: AtomicU64 = AtomicU64::new(0);
/// the steps in a row one waited, at most: the same on every PC, these two.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Steps in which this PC had such a sector to hand over,
static STEPS: AtomicU64 = AtomicU64::new(0);
/// each under what the first of them was at, before its people's scripts had ended and behind that: together they are all,
static AT: [[AtomicU64; ATS]; 2] = [const { [const { AtomicU64::new(0) }; ATS] }; 2];
/// and such sectors that went.
static HANDED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WAITERS.store(0, Relaxed);
    RUNS.iter().for_each(|run| run.set([0; 2]));
}

/// Somebody waits, on any PC.
pub(super) fn somebody() -> bool {
    WAITERS.load(Relaxed) != 0
}

/// The bit of the player in `slot`; 0 are the players of a test, who have the last one.
pub(super) const fn bit(slot: u32) -> u32 {
    1 << (slot.wrapping_sub(1) % u32::BITS)
}

/// Every PC after step `tick`: the players `waits` do (`bit`s). True: one of them did not in the step before.
pub(super) fn note(tick: u64, waits: u32) -> bool {
    let new = waits & !WAITERS.swap(waits, Relaxed);
    for (_, run) in (0..).zip(&RUNS).filter(|&(at, _)| waits >> at & 1 == 1) {
        let steps = steps_in_a_row(run.get(), tick);
        run.set(steps);
        LONGEST.fetch_max(steps[1] - steps[0] + 1, Relaxed);
    }
    WAITS.fetch_add(new.count_ones().into(), Relaxed);
    new != 0
}

/// This PC had such a sector to hand over in one step more; the first one was at `at`, its people's scripts `have_ended`.
pub(super) fn count_step(at: At, have_ended: bool) {
    STEPS.fetch_add(1, Relaxed);
    AT[usize::from(have_ended)][at as usize].fetch_add(1, Relaxed);
}

/// The steps counted under each `At`, before the people's scripts had ended and behind that.
pub(super) fn steps_at() -> [[u64; ATS]; 2] {
    [0, 1].map(|half: usize| core::array::from_fn(|at| AT[half][at].load(Relaxed)))
}

/// One of this PC's went.
pub(super) fn count_handed() {
    HANDED.fetch_add(1, Relaxed);
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_aw_waits", WAITS.load(Relaxed));
    row.u64("sown_aw_longest", LONGEST.load(Relaxed));
    row.u64("sown_aw_steps", STEPS.load(Relaxed));
    row.u64("sown_aw_handed", HANDED.load(Relaxed));
    for (name, steps) in ["sown_aw_first", "sown_aw_last"].iter().zip(steps_at()) {
        row.key(name);
        for (i, own) in steps.into_iter().enumerate() {
            if i > 0 {
                row.append_char(b'/');
            }
            row.append_u64(own);
        }
    }
}
