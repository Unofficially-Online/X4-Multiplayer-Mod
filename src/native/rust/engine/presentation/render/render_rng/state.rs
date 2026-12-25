//! What the render RNG keeps. The switch, the mode and the entry: the UI thread at arming, the main thread at the
//! check and the stop. The private word and the counters: the MoveWorker inside slot 10. `IN_SLOT` is a hub: C
//! reads it by its name in hot hooks and in asm (players/slots/pilot_slots/vtable_copy.h).
use core::ffi::c_int;

use x4::{AtomicI32, AtomicI64, AtomicU32, CText, Cell, Ordering, gate, os};

use super::types::Mode;

x4::hub! {
    /// 1 while VBI slot 10 (GameRender's Move: UI, animation, every camera) runs — either on the frame thread or on
    /// an X4MP_PICTURE=4 background helper thread. Written by the wrapper (interlocked); paired with `SLOT_THREAD`
    /// so per-thread scope guards (`view_points`, `nav_local_hold`, `map_specs`, `pilot_aim_present`) recognize the
    /// active render helper thread without leaking slot-10 scope onto concurrent simulation/pathing threads.
    pub static IN_SLOT: AtomicI32 = AtomicI32::new(0) => "render_rng_in_slot";
}

/// OS thread ID currently executing VBI slot 10 (`GameRender::Move`), or `0` when outside slot 10.
pub static SLOT_THREAD: AtomicU32 = AtomicU32::new(0);

/// True only on the exact thread currently running VBI slot 10 (`GameRender::Move`), including an
/// `X4MP_PICTURE=4` background render helper thread. Falls back to `gate::on_frame_thread() && IN_SLOT != 0`
/// only when `SLOT_THREAD == 0` (legacy unit tests toggling `render_rng_in_slot` directly).
pub(crate) fn on_slot_thread() -> bool {
    let tid = os::thread_id();
    if tid == 0 {
        return false;
    }
    let owner = SLOT_THREAD.load(Ordering::Acquire);
    if owner != 0 {
        owner == tid || crate::perf::pipe_walk::helping()
    } else {
        IN_SLOT.load(Ordering::Acquire) != 0 && gate::on_frame_thread()
    }
}

/// The module's state (C's file-scope variables, in C's order).
#[repr(C, align(16))]
pub struct State {
    /// Armed: the UI thread at arming, the main thread at the check and the stop (interlocked).
    pub active: AtomicI32,
    /// native_gate_render_rng_split's mode; the UI thread at arming.
    pub mode: Cell<Mode>,
    /// 1 while our wrapper is in X4's entry; the UI thread at arming, the main thread at the stop.
    pub installed: Cell<c_int>,
    /// 1 when the stop put X4's entry back; the main thread.
    pub restored: Cell<c_int>,
    /// The private render word, kept across frames (C's render_rng_state); the MoveWorker in slot 10.
    pub word: Cell<u64>,
    /// Slot 10 calls wrapped.
    pub calls: Cell<u64>,
    /// Generator steps slot 10 drew.
    pub steps: Cell<u64>,
    /// Calls whose draws were not found within the step bound.
    pub unknown: Cell<u64>,
    /// Universe IDs slot 10 made (AutoIDMap inserts).
    pub ids: Cell<u64>,
    /// Calls on a thread that is not X4's frame thread (the original alone).
    pub foreign: Cell<u64>,
    /// The tick (stats.issued) of the frame counters below; u64::MAX none yet.
    pub frame: Cell<u64>,
    /// Slot 10 calls in this frame.
    pub frame_calls: Cell<u64>,
    /// Generator steps in this frame.
    pub frame_steps: Cell<u64>,
    /// Universe IDs made in this frame.
    pub frame_ids: Cell<u64>,
    /// The caller's word at the last call's entry.
    pub entry: Cell<u64>,
    /// The caller's word at the last call's exit.
    pub exit: Cell<u64>,
    /// Failures: an exception through slot 10, a lost entry, a foreign patch (interlocked; any thread).
    pub failures: AtomicI64,
    /// What happened last ("idle", "armed", "done", "exception", ...).
    pub stage: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    active: AtomicI32::new(0),
    mode: Cell::new(Mode::OFF),
    installed: Cell::new(0),
    restored: Cell::new(0),
    word: Cell::new(0),
    calls: Cell::new(0),
    steps: Cell::new(0),
    unknown: Cell::new(0),
    ids: Cell::new(0),
    foreign: Cell::new(0),
    frame: Cell::new(u64::MAX),
    frame_calls: Cell::new(0),
    frame_steps: Cell::new(0),
    frame_ids: Cell::new(0),
    entry: Cell::new(0),
    exit: Cell::new(0),
    failures: AtomicI64::new(0),
    stage: Cell::new(CText::of(c"idle")),
};

#[cfg(test)]
mod tests {
    use super::*;

    /// `on_slot_thread()` recognizes the exact helper thread recorded in `SLOT_THREAD` (even when it is NOT
    /// the frame thread) and rejects any other thread while `IN_SLOT == 1`.
    #[test]
    fn slot_thread_matches_only_active_render_thread() {
        let me = os::thread_id();
        assert_ne!(me, 0);
        SLOT_THREAD.store(0, Ordering::Release);
        IN_SLOT.store(0, Ordering::Release);
        assert!(!on_slot_thread());

        // Another thread owns slot 10: current thread must NOT see slot-10 scope even with IN_SLOT == 1.
        SLOT_THREAD.store(me.wrapping_add(1).max(1), Ordering::Release);
        IN_SLOT.store(1, Ordering::Release);
        assert!(!on_slot_thread());

        // Current thread owns slot 10 (e.g. X4MP_PICTURE=4 helper thread): must see slot-10 scope!
        SLOT_THREAD.store(me, Ordering::Release);
        assert!(on_slot_thread());

        // Cleanup
        IN_SLOT.store(0, Ordering::Release);
        SLOT_THREAD.store(0, Ordering::Release);
        assert!(!on_slot_thread());
    }
}
