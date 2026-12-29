//! The parts of X4MP_SCRIPT_CUTS in force in this step (the switch itself: engine perf/script_cuts),
//! asked by the engine's modules and by the C gate (core/script_cuts.h): what our own code does around
//! every script X4 runs, done with less. Every part gives what the way before it gave.
use core::ffi::c_int;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// Without a test's actor a script is handed to X4 at once (C: determinism/scripts/ai.h).
pub const RUN: u32 = 1;
/// Whose script it is, found in one walk up the parents (players/missions/mission_owners).
pub const OWNERS: u32 = 2;
/// The frame of a script's dice made with what is read later alone (determinism/scripts/md/script_rng).
pub const DICE: u32 = 4;
/// One guard instead of three around an interrupt's script (determinism/scripts/interrupt).
pub const INTERRUPT: u32 = 8;
/// A search with one answer is not put in order (determinism/scripts/find_order).
pub const ORDER: u32 = 16;
/// No look at a test's guns when none is there (C: determinism/physics/weapon.h). Compared by a name of
/// its own.
pub const GUNS: u32 = 32;
/// The parts there are.
pub const PARTS: usize = 6;

/// The parts that run the new way.
static ON: AtomicU32 = AtomicU32::new(0);
/// The parts asked both ways; the old way's answer is used.
static COMPARED: AtomicU32 = AtomicU32::new(0);
/// By part, how often the new way was gone. The frame thread's alone; another thread's may be lost.
static DONE: [AtomicU64; PARTS] = [const { AtomicU64::new(0) }; PARTS];
/// Both ways asked, and of those not alike (must stay 0).
static BOTH: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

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

/// `part` is asked both ways.
#[inline(always)]
pub fn compares(part: u32) -> bool {
    COMPARED.load(Relaxed) & part != 0
}

/// One more by the new way of `part`: no locked count, these run ten thousand times a step.
#[inline(always)]
pub fn done(part: u32) {
    if let Some(count) = DONE.get(part.trailing_zeros() as usize) {
        count.store(count.load(Relaxed).wrapping_add(1), Relaxed);
    }
}

/// `part` runs the new way, and that is counted.
#[inline(always)]
pub fn taken(part: u32) -> bool {
    let on = on(part);
    if on {
        done(part);
    }
    on
}

/// Both ways gave an answer: the same?
pub fn compared(same: bool) {
    BOTH[0].fetch_add(1, Relaxed);
    BOTH[1].fetch_add(u64::from(!same), Relaxed);
}

/// How often the new way was gone, by part.
pub fn counts() -> [u64; PARTS] {
    DONE.each_ref().map(|n| n.load(Relaxed))
}

/// The answers compared, and of those not alike.
pub fn both() -> [u64; 2] {
    BOTH.each_ref().map(|n| n.load(Relaxed))
}

/// For the C tests: the parts asked both ways from here on, none the new way alone; the answers compared
/// so far and those not alike into `so_far`.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_script_cuts(compared: u32, so_far: Option<&mut [u64; 2]>) {
    set(0, compared);
    if let Some(so_far) = so_far {
        *so_far = both();
    }
}

/// For the C gate: `part` runs the new way (and that is counted).
#[unsafe(no_mangle)]
pub extern "C" fn x4_script_cut(part: u32) -> c_int {
    c_int::from(taken(part))
}
