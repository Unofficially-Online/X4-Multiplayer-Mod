//! For tests: who died is counted, and one PC alone holds each dead object for a while, as a page or an explosion of its
//! own would. So a scene that parts once in many games parts at the first death, and with the doors it does not.
//!
//! X4MP_DEAD_HELD: for how many steps each client holds them, "0/300" = the second one 300 steps; "0" = no longer than
//! everybody does. X4MP_DEAD_ROWS=1: a row names who died in each step, others who asked for somebody who is gone
//! (`asks`) and how long X4 itself finds the dead (`ages`).
mod ages;
mod asks;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use x4::Row;

use super::DEAD;
use crate::determinism::navigation::path_determinism::client_slot;
use crate::diagnostics::crash_note::note_aside;
use crate::perf::switches;

/// How long this PC holds a dead object itself.
const HELD: &CStr = c"X4MP_DEAD_HELD";
/// 1: a row for each step names who died.
const TOLD: &CStr = c"X4MP_DEAD_ROWS";

/// A test wants something of this.
static IS_WANTED: AtomicBool = AtomicBool::new(false);
/// `HELD` for this client, read at the first step.
static HELD_HERE: AtomicU32 = AtomicU32::new(0);
/// `TOLD`, read at the first step.
static IS_TOLD: AtomicBool = AtomicBool::new(false);

/// `text` as a number; None: it is none.
fn number(text: &[u8]) -> Option<u32> {
    let digits = !text.is_empty() && text.len() < 6 && text.iter().all(u8::is_ascii_digit);
    digits.then(|| text.iter().fold(0, |sum, digit| sum * 10 + u32::from(digit - b'0')))
}

/// The value of client `slot` in "a/b/c"; the last one is every further client's.
fn of_client(text: &[u8], slot: u32) -> u32 {
    let last = text.iter().filter(|c| **c == b'/').count();
    let place = (slot.max(1) as usize - 1).min(last);
    text.split(|c| *c == b'/').nth(place).and_then(number).unwrap_or(0)
}

/// The switches are read; the answer: whether a test wants anything of this.
pub(super) fn is_wanted() -> bool {
    let mut text = [0; 48];
    let length = switches::setting(HELD, &mut text) as usize;
    HELD_HERE.store(of_client(text.get(..length).unwrap_or(&[]), client_slot()), Relaxed);
    let is_held = length != 0;
    let length = switches::setting(TOLD, &mut text) as usize;
    IS_TOLD.store(text.get(..length) == Some(&b"1"[..]), Relaxed);
    IS_WANTED.store(is_held || IS_TOLD.load(Relaxed), Relaxed);
    IS_WANTED.load(Relaxed)
}

/// For how many steps this PC holds a dead object for a test.
pub(super) fn held() -> u64 {
    HELD_HERE.load(Relaxed).into()
}

/// What the rows need of X4 becomes ours, behind the doors; false: it did not.
pub(super) fn take() -> bool {
    ages::forget();
    !IS_TOLD.load(Relaxed) || super::mode() == 0 || asks::take()
}

/// Step `tick` begins, and nobody is let go yet.
pub(super) fn step_begin(tick: u64) {
    if IS_TOLD.load(Relaxed) {
        DEAD.tell(tick, note_aside::write);
        ages::look(tick);
        asks::tell(tick, note_aside::write);
    }
}

/// Somebody asks in step `now` for the dead object `id`, which is off the world.
pub(super) fn asked(id: u64, now: u64) {
    if IS_TOLD.load(Relaxed) {
        ages::asked(id, now);
    }
}

/// A script was told of an event with `word` that named somebody who is gone.
pub(super) fn told(word: u32) {
    if IS_TOLD.load(Relaxed) {
        asks::told(word);
    }
}

/// At the gate's stop: X4's call as it was.
pub(super) fn put_back() -> bool {
    asks::put_back()
}

/// `dead_held`: how long this PC holds them for a test.
pub(super) fn fields(row: &mut Row<'_>) {
    if IS_WANTED.load(Relaxed) {
        row.uint("dead_trial", 1).uint("dead_held", HELD_HERE.load(Relaxed));
    }
}
