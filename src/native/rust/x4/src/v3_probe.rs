//! The parts of X4MP_V3_PROBE in force in this step (the switch itself: engine perf/v3_probe), asked by the engine's
//! modules and by the C gate (core/v3_probe.h). Every part gives what the way before it gave: the same bytes, the
//! same receipts.
use core::ffi::c_int;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// A hit's counter written by a guarded store, not by a system call (C: determinism/physics/hit_native/access.h).
pub const HITS: u32 = 1;
/// A slot's research and blueprint hash kept while its list holds the same wares (factions/research_owner).
pub const RESEARCH: u32 = 2;
/// The probe's looks for the log, every fourth step (Lua: native_gate_probe.lua, `ticklog.v3_rest`).
pub const LOOKS: u32 = 4;
/// A docking bay's key and platform read at its first ship (C: x4/diagnostics/motion_spaces.h).
pub const BAYS: u32 = 8;
/// The motion digest's spaces walked by two lanes and the frame thread at once (C: diagnostics/lua/motion_beside.h).
/// It runs the new way alone: a client with it beside one without is what compares the two.
pub const PIECES: u32 = 16;
/// The bulk lane's datagrams sent by a thread beside the step (C: core/net/bulk_lane.h). Nothing to compare: when one leaves
/// is no part of the world.
pub const SENDS: u32 = 32;
/// The parts there are.
pub const PARTS: usize = 6;

/// What is counted of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Count {
    /// Both ways made and compared.
    Compared = 0,
    /// Of those, different.
    Differ = 1,
    /// The new way had no answer: the old one was taken.
    Left = 2,
    /// The new way ran alone.
    Done = 3,
}

/// The parts that run the new way.
static ON: AtomicU32 = AtomicU32::new(0);
/// The parts made both ways; the old way's result is used.
static COMPARED: AtomicU32 = AtomicU32::new(0);
/// By part and `Count`.
static COUNTED: [[AtomicU64; 4]; PARTS] = [const { [const { AtomicU64::new(0) }; 4] }; PARTS];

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

/// `what` of `part` goes up by `n`; nothing for a part there is not.
pub fn count(part: u32, what: Count, n: u64) {
    if let Some(counts) = COUNTED.get(part.trailing_zeros() as usize) {
        counts[what as usize].fetch_add(n, Relaxed);
    }
}

/// Both ways of `part` were made: were they the `same`?
pub fn compared(part: u32, same: bool) {
    count(part, Count::Compared, 1);
    if !same {
        count(part, Count::Differ, 1);
    }
}

/// `part`'s counters in `Count`'s order.
pub fn counts(part: u32) -> [u64; 4] {
    COUNTED[part.trailing_zeros() as usize].each_ref().map(|n| n.load(Relaxed))
}

/// For the C gate: 2 `part` runs the new way, 1 it is compared, 0 neither.
#[unsafe(no_mangle)]
pub extern "C" fn x4_v3_probe(part: u32) -> c_int {
    if on(part) { 2 } else { c_int::from(compares(part)) }
}

/// For the C gate: `part` made both ways (`same` 1 or 0), or the new way alone (`same` below 0).
#[unsafe(no_mangle)]
pub extern "C" fn x4_v3_probe_count(part: u32, same: c_int) {
    if same < 0 { count(part, Count::Done, 1) } else { compared(part, same != 0) }
}
