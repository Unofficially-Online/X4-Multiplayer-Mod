//! A sector that was handed over comes back into the step's check. It is left out of it on every PC, because the others had
//! it only as its owner told it. Now it is nobody's and every PC works it out again.
//! It comes back in the very step it opens when every PC had all its ships the same at that opening (`equal`). MEASURED
//! (02999a-2-01, 0.29.9.9): until then no sector ever came back that had an owner once, for by default they were only
//! compared. A freighter in a player's own sector was 33 km apart on the two PCs, for 850 steps or more, and the check said
//! 'the same'; for hundreds of steps it looked at no ship at all.
//! One that opened otherwise, or at once because a player was in it, is compared later: all PCs sum it up, some objects a step
//! and in the same steps (session/own_snap/sums.h), and tell the sum by a record. All the same: it is back from that step on.
//! Not the same: it stays out until it has had an owner again, and is counted. One sector at a time, and none while somebody
//! joins.
//! What comes back is how its ships fly (diagnostics/motion_digest.h). What was made in it while it had an owner has a number
//! of each PC's own (`leave::only_here`), so the list of the world's things, the meshes and the players' clicks go on as if it
//! were left out (`plan::Plan::is_outside`).
//! The space a player is in is checked always, but when its sector has an owner.
//! WHO OPENED OTHERWISE IS COUNTED ON EVERY PC (`sown_bk_loud` and `_last`, the same everywhere). `sown_eq_loud` is the owner's own.
//! MEASURED (a public round of 0.29.9.6, the log of one PC): another PC opened two sectors so, one of them was not the same behind it
//! (`sown_bk_apart`), and this PC's own count said 0. `sown_bk_apart_last` names the sector that was not the same.
//! SUCH A WORD MAY COME TOO LATE: all PCs found the sector equal meanwhile, and it opened by itself. Then it is no opening and counts in
//! `sown_bk_late_words` alone. What was raised in the sector goes with the word, and it was told to nobody before row 652; what goes with
//! the word of an equal opening always was. `sown_bk_late_bytes`: how much that is.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, net, os};

use super::pieces::us_since;
use super::plan::{NAMED_MAX, Plan};
use super::{PLAN, mend, records, strewn, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// 0: never. 1: sum them up and count what is the same, but leave them out. 2 or not set: bring them back.
const SWITCH: &core::ffi::CStr = c"X4MP_SECTOR_BACK";
/// Bring them back.
const ON: u64 = 2;

/// How the step's check takes a sector: as every other,
pub(super) const IN: u8 = 0;
/// not at all, because it has an owner, or nobody has compared it since,
pub(super) const OUT: u8 = 1;
/// not at all, because it was not the same on all PCs,
pub(super) const APART: u8 = 2;
/// not at all, though it was the same: the switch says so,
pub(super) const SAME: u8 = 3;
/// or how its ships fly, as every other's, for all PCs had it the same after it had an owner.
pub(super) const AGAIN: u8 = 4;

/// A sector begins every so many steps, if there is one.
const ROUND: u64 = 256;
/// Steps it is summed up in, one part of its objects in each; less than `ROUND`.
const PARTS: u32 = 128;
/// No sector.
const NOTHING: usize = usize::MAX;

/// C's part (session/own_snap/sums.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// List the sector's objects: how many, -1: it can not be read.
    begin: extern "C" fn(u64) -> i64,
    /// Add part so-and-so of so many parts, as it is after this step, to the sum; 0: it failed. Which part an object is in
    /// comes from its key: every PC reads it in the same step.
    add: extern "C" fn(u64, u32, u32, *mut u64) -> i32,
}

/// See `Doors`.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// See `SWITCH`.
static MODE: AtomicU64 = AtomicU64::new(ON);
/// The place of the sector that is compared,
static RUNNING: AtomicUsize = AtomicUsize::new(NOTHING);
/// since which step: both the same on every PC.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// This PC has not read all of it yet,
static READS: AtomicBool = AtomicBool::new(false);
/// and this is the sum so far.
static SUM: Cell<u64> = Cell::new(0);
/// What each slot told: the same on every PC.
static TOLD: [Cell<Option<u64>>; PLAYERS_MAX + 1] = [const { Cell::new(None) }; PLAYERS_MAX + 1];

/// Sectors that were the same everywhere,
static WERE_SAME: AtomicU64 = AtomicU64::new(0);
/// and those that were not. More than 0: the PCs are apart there.
static WERE_APART: AtomicU64 = AtomicU64::new(0);
/// The last of them, by its key.
static LAST_APART: AtomicU64 = AtomicU64::new(0);
/// Sectors that opened though a ship was otherwise somewhere, by their owner's word: the same on every PC. Must stay 0;
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// the last one's key.
static LAST_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Such words that came when the sector had opened by itself, found equal by all PCs,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and the bytes of what was raised in it that went with them: told all the same. Both the same on every PC.
static LATE_BYTES: AtomicU64 = AtomicU64::new(0);
/// Sectors that came back in the step they opened: the same on every PC.
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// Sums that came too late: the sector had an owner again, or somebody joined.
static STALE: AtomicU64 = AtomicU64::new(0);
/// The most microseconds one step's reading took.
static READ_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    stop();
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let mode = text.get(..length).and_then(super::plan::number).unwrap_or(ON);
    MODE.store(mode, Relaxed);
    let of_all = [
        &WERE_SAME,
        &WERE_APART,
        &LAST_APART,
        &OTHERWISE,
        &LAST_OTHERWISE,
        &LATE,
        &LATE_BYTES,
        &AT_ONCE,
        &STALE,
        &READ_US,
    ];
    of_all.iter().for_each(|count| count.store(0, Relaxed));
}

/// Sectors that had an owner come back into the check, the same on every PC.
pub(super) fn brings_back() -> bool {
    MODE.load(Relaxed) == ON
}

/// Every PC in the step the sector at `place` opens, all its ships the same everywhere: from now on it is checked.
pub(super) fn at_once(place: usize) {
    if brings_back() {
        PLAN.set_outside(place, AGAIN);
        AT_ONCE.fetch_add(1, Relaxed);
    }
}

/// Every PC in the step the sector `key` opens though its owner says that a ship is otherwise somewhere. `hurries`: for a resync,
/// behind which all load one PC's world: that is no fault.
pub(super) fn opens_otherwise(key: u64, hurries: bool) {
    if !hurries {
        OTHERWISE.fetch_add(1, Relaxed);
        LAST_OTHERWISE.store(key, Relaxed);
    }
}

/// Every PC in the same step: an owner's word about the opening came when his sector had opened by itself, with so many `bytes` of what
/// was raised in it. `is_loud`: it said that a ship is otherwise somewhere.
pub(super) fn word_too_late(is_loud: bool, bytes: usize) {
    if is_loud {
        LATE.fetch_add(1, Relaxed);
        LATE_BYTES.fetch_add(bytes as u64, Relaxed);
    }
}

/// Nothing is compared any more. Every PC in the same step.
pub(super) fn stop() {
    RUNNING.store(NOTHING, Relaxed);
    READS.store(false, Relaxed);
    TOLD.iter().for_each(|told| told.set(None));
}

/// The first sector that waits to be compared: it had an owner, has none now, and `is_ready`.
pub(super) fn next(plan: &Plan, is_ready: impl Fn(usize) -> bool) -> Option<usize> {
    let is_free = |place: usize| plan.named(place).is_some_and(|(_, slot)| slot == 0);
    (0..plan.count()).find(|&place| plan.outside(place) == OUT && is_free(place) && is_ready(place))
}

/// Whether the slots `there` (bit slot - 1) all told the same; None: one of them has not told yet.
pub(super) fn verdict(told: &[Option<u64>; PLAYERS_MAX + 1], there: u32) -> Option<bool> {
    let mut sums = (1..=PLAYERS_MAX).filter(|slot| there >> (slot - 1) & 1 == 1).map(|slot| told[slot]);
    let first = sums.next()??;
    let mut same = true;
    for sum in sums {
        same &= sum? == first;
    }
    Some(same)
}

/// Every PC after step `tick`; somebody plays in the slots `there`. `is_quiet`: nobody joins now.
pub(super) fn go(tick: u64, there: u32, is_quiet: bool) {
    let mode = MODE.load(Relaxed);
    let place = RUNNING.load(Relaxed);
    if place == NOTHING {
        if mode != 0 && is_quiet && tick.is_multiple_of(ROUND) {
            begin(tick);
        }
        return;
    }
    if PLAN.named(place).is_none_or(|(_, slot)| slot != 0) {
        stop();
        return;
    }
    let told = core::array::from_fn(|slot| TOLD[slot].get());
    if let Some(same) = verdict(&told, there) {
        let (state, count) = match same {
            true if mode == ON => (AGAIN, &WERE_SAME),
            true => (SAME, &WERE_SAME),
            false => (APART, &WERE_APART),
        };
        PLAN.set_outside(place, state);
        count.fetch_add(1, Relaxed);
        if let Some((key, _)) = PLAN.named(place).filter(|_| !same) {
            LAST_APART.store(key, Relaxed);
        }
        stop();
    } else if READS.load(Relaxed) {
        read(tick);
    }
}

/// Every PC in the same step: the next sector that waits is listed.
fn begin(tick: u64) {
    // Behind an opening the places a miner shoots at go first: one PC may have had some alone.
    let still_ends = |place| PLAN.named(place).is_some_and(|(key, _)| strewn::holds(key));
    let is_ready = |place| !travel::somebody_begins(place) && !mend::is_on(place) && !still_ends(place);
    let Some(place) = next(&PLAN, is_ready) else { return };
    RUNNING.store(place, Relaxed);
    SINCE.store(tick, Relaxed);
    SUM.set(0);
    READS.store(true, Relaxed);
    let from = os::performance_counter();
    let listed = PLAN.named(place).zip(DOORS.get()).map_or(-1, |((key, _), doors)| (doors.begin)(key));
    READ_US.fetch_max(us_since(from), Relaxed);
    if listed <= 0 {
        tell(None);
    }
}

/// The part of step `tick` goes to this PC's sum; after the last one the sum is told.
fn read(tick: u64) {
    let from = os::performance_counter();
    let part = tick.saturating_sub(SINCE.load(Relaxed) + 1).min(u64::from(PARTS - 1)) as u32;
    let mut sum = SUM.get();
    let read = DOORS.get().is_some_and(|doors| (doors.add)(tick, part, PARTS, &raw mut sum) != 0);
    SUM.set(sum);
    if !read || part == PARTS - 1 {
        tell(read.then_some(sum));
    }
    READ_US.fetch_max(us_since(from), Relaxed);
}

/// This PC has read the sector; None: it could not. Then it tells its own slot, which is nobody else's sum.
fn tell(sum: Option<u64>) {
    READS.store(false, Relaxed);
    let key = PLAN.named(RUNNING.load(Relaxed)).map_or(0, |(key, _)| key);
    let sum = sum.unwrap_or_else(|| view_points::local_slot_now().into());
    if !records::tell(records::BACK, &[key, SINCE.load(Relaxed), sum, 0, 0, 0, 0, 0]) {
        travel::count_lost();
    }
}

/// Do a record of `slot`: every PC, between two steps.
pub(super) fn record(slot: u32, numbers: &records::Numbers) {
    let [key, since, sum, ..] = *numbers;
    let is_it = PLAN.place_of(key) == Some(RUNNING.load(Relaxed)) && since == SINCE.load(Relaxed);
    match TOLD.get(slot as usize).filter(|_| is_it) {
        Some(told) => told.set(Some(sum)),
        None => {
            STALE.fetch_add(1, Relaxed);
        }
    }
}

/// What the step's check takes and what not, a letter for each sector of the plan, for somebody who joins. The bytes, None
/// without room.
pub(super) fn write(plan: &Plan, out: &mut [u8]) -> Option<usize> {
    let count = plan.count();
    let out = out.get_mut(..count)?;
    out.iter_mut().enumerate().for_each(|(place, to)| *to = b'0' + plan.outside(place));
    Some(count)
}

/// The sectors of `plan` are as `write` said on another PC. None: it speaks of another plan.
pub(super) fn set(plan: &Plan, letters: &[u8]) -> Option<()> {
    let is_state = |letter: &u8| (b'0' + IN..=b'0' + AGAIN).contains(letter);
    let fits = letters.len() == plan.count() && letters.len() <= NAMED_MAX && letters.iter().all(is_state);
    fits.then(|| {
        letters.iter().enumerate().for_each(|(place, letter)| plan.set_outside(place, letter - b'0'))
    })
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    let states = |state: u8| (0..PLAN.count()).filter(|&place| PLAN.outside(place) == state).count() as u64;
    row.u64("sown_bk_mode", MODE.load(Relaxed));
    row.u64("sown_bk_same", WERE_SAME.load(Relaxed));
    row.u64("sown_bk_apart", WERE_APART.load(Relaxed));
    row.u64("sown_bk_out", states(OUT));
    row.u64("sown_bk_again", states(AGAIN));
    row.u64("sown_bk_at_once", AT_ONCE.load(Relaxed));
    row.u64("sown_bk_stale", STALE.load(Relaxed));
    row.u64("sown_bk_read_us", READ_US.load(Relaxed));
}

/// The part of `PERF_NOW`, the same on every PC.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_bk_loud", OTHERWISE.load(Relaxed))
        .hex_u64("sown_bk_loud_last", LAST_OTHERWISE.load(Relaxed));
    row.hex_u64("sown_bk_apart_last", LAST_APART.load(Relaxed));
    row.u64("sown_bk_late_words", LATE.load(Relaxed)).u64("sown_bk_late_bytes", LATE_BYTES.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown back_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
