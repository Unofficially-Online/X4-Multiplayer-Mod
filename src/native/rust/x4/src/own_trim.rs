//! The parts of X4MP_OWN_TRIM in force in this step (the switch itself: engine perf/own_trim), asked by the engine's
//! modules, by this crate and by the C gate (core/own_trim.h). Every part gives the result the way before it gave; what
//! a part leaves out is a log's.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// A region's Move keeps its key, without the two walks over its damage fields (rows and status only).
pub const REGION: u32 = 1;
/// Who asked for an attention level: one short stack walk instead of two long ones.
pub const WALKS: u32 = 2;
/// The damage ring's rows of removed objects without their stack (C: x4/diagnostics/damage_capture.h).
pub const KILLS: u32 = 4;
/// Sine and cosine of two angles side by side (portable_math).
pub const TRIG: u32 = 8;
/// The pose guard reads the clock only when it has to wait.
pub const CLOCKS: u32 = 16;
/// The animation clock's two counters without a bus lock (C: anim_clock/c_kept_advance.h).
pub const COUNTS: u32 = 32;
/// The parts there are.
pub const PARTS: usize = 6;

/// The parts that run the new way.
static ON: AtomicU32 = AtomicU32::new(0);
/// The parts made both ways; the old way's result is used.
static COMPARED: AtomicU32 = AtomicU32::new(0);
/// By part: compared, differing, left to the old way.
static COUNTED: [[AtomicU64; 3]; PARTS] = [const { [const { AtomicU64::new(0) }; 3] }; PARTS];

/// The parts for the step that begins (frame thread).
pub fn set(on: u32, compared: u32) {
    ON.store(on, Relaxed);
    COMPARED.store(compared, Relaxed);
}

/// `part` runs the new way.
#[inline(always)]
pub fn on(part: u32) -> bool {
    ON.load(Relaxed) & part != 0
}

/// `part` is made both ways and compared.
#[inline(always)]
pub fn compares(part: u32) -> bool {
    COMPARED.load(Relaxed) & part != 0
}

/// One counter of `part` goes up.
#[cold]
fn count(part: u32, at: usize) {
    COUNTED[part.trailing_zeros() as usize][at].fetch_add(1, Relaxed);
}

/// Both ways of `part` were made: were they the `same`?
pub fn compared(part: u32, same: bool) {
    count(part, 0);
    if !same {
        count(part, 1);
    }
}

/// The new way of `part` had no answer: the old one was taken.
pub fn left(part: u32) {
    count(part, 2);
}

/// `part`'s results compared, those that differed, and those left to the old way.
pub fn counts(part: u32) -> [u64; 3] {
    COUNTED[part.trailing_zeros() as usize].each_ref().map(|n| n.load(Relaxed))
}

/// The parts that run the new way, for the C gate.
#[unsafe(no_mangle)]
pub extern "C" fn x4_own_trim() -> u32 {
    ON.load(Relaxed)
}
