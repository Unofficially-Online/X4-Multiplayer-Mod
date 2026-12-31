//! A BUILD THAT IS NOT TO BEGIN YET. A faction gives up a factory: its building place is to take the station down. The script of
//! that place's manager first moves the station's wares over, and for that time, at most 30 s after each step of it, writes on
//! himself until when the build has to wait. Then it gives the build to the slot and says "not at once", and X4 asks the
//! manager for that time whenever it looks whether the slot can go on (READING: `built::DUE`, state 1). In a sector with an
//! owner that script runs on the owner's PC alone, so only there the manager has the time. The record of the build said
//! "not at once" to every PC, and every PC let it begin all the same (`built::give_and_begin`, since 1d1d091ee0): the owner's
//! X4 said no, and all others took the station down at once.
//! MEASURED (recorded game E, kit 0539): the record of 9,315 was taken on both PCs. On the one without the sector the build
//! began in that step (`sown_bu_begun` 17 | 16) and the station did not work any more in 9,357; the owner's began in 9,406, with
//! the wares it had moved over by then.
//!
//! Now such a build begins on no PC in the step of that record, and no script that every PC runs begins it either
//! (`built::begin`). It begins as X4 has it, when its owner tells so: the script gives it once more, "at once" this time, or
//! the time is over and the owner's look tells the first stage. Only that script of X4 says "not at once" (READING, all
//! scripts of the game and its extensions).
//! And its sector can become everybody's while one waits. The manager has that time on the PC of the old owner alone, so X4
//! would wait there and go on everywhere else. So the build begins on every PC at X4's first look at the station behind the
//! opening, which comes in the same step everywhere (`built::settle`): with some wares not moved over, but alike.
//! `sown_ny_given`: how often such a build was given, above 0 says that this acts; `_gone`: builds that began by their owner's
//! word; `_over`: looks of all PCs that would have begun one; `_opened`: those that began behind an opening. All the same on
//! every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::built::Slots;
use super::events::count;

/// The slots whose build waits, by their keys: the same on every PC.
static WAITING: Slots = Slots::new();
/// See the head.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// See the head.
static GONE: AtomicU64 = AtomicU64::new(0);
/// See the head.
static OVER: AtomicU64 = AtomicU64::new(0);
/// See the head.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// There was no room for one, which then begins with the next script's look: the goal is 0.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WAITING.clear();
    [&GIVEN, &GONE, &OVER, &OPENED, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC, in the step of its record: the slot `key` was given a build, which may begin at once or not. True: it may.
pub(super) fn given(key: u64, is_at_once: bool) -> bool {
    if is_at_once {
        goes(key);
    } else {
        count(if WAITING.add(key) { &GIVEN } else { &FULL });
    }
    is_at_once
}

/// Every PC, in the step of its record: the owner lets the slot `key` go on.
pub(super) fn goes(key: u64) {
    if WAITING.has(key) {
        WAITING.remove(key);
        count(&GONE);
    }
}

/// Every PC, at a script's look at the station: the build in the slot `key` waits for its owner's word.
pub(super) fn waits(key: u64) -> bool {
    let is_one = WAITING.has(key);
    if is_one {
        count(&OVER);
    }
    is_one
}

/// Some build waits.
pub(super) fn is_any() -> bool {
    WAITING.is_any()
}

/// Every PC, at X4's look at a station in a sector that is everybody's: the build in the slot `key` waited, and begins now.
pub(super) fn opens(key: u64) -> bool {
    let is_one = WAITING.has(key);
    if is_one {
        WAITING.remove(key);
        count(&OPENED);
    }
    is_one
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ny_given", GIVEN.load(Relaxed)).u64("sown_ny_gone", GONE.load(Relaxed));
    row.u64("sown_ny_over", OVER.load(Relaxed)).u64("sown_ny_opened", OPENED.load(Relaxed));
    row.u64("sown_ny_full", FULL.load(Relaxed));
}
