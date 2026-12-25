//! What pilot room attention keeps in Rust: the counters (Interlocked: X4 computes attention on any thread) and
//! the tests' stand-ins for X4's compute and SetAttention. The kept C part owns prat_on, prat_installed,
//! prat_why and prat_failed_rva.
use core::ffi::c_void;

use x4::{AtomicI64, Cell};

use super::c_api::{ComputeFn, PLAYER_SLOTS, SetFn};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Tests: in place of X4's compute.
    pub compute_override: Cell<Option<ComputeFn>>,
    /// Tests: in place of X4's SetAttention.
    pub set_override: Cell<Option<SetFn>>,
    /// Rooms whose attention X4 asked through the hook.
    pub asked: AtomicI64,
    /// Answers raised to inroom.
    pub raised: AtomicI64,
    /// Overrides for a room belonging to player one.
    pub raised_first: AtomicI64,
    /// Overrides for a landing pad.
    pub raised_bays: AtomicI64,
    /// Rooms the pass had X4 recompute.
    pub recomputed: AtomicI64,
    /// The seated player switch.
    pub player_on: Cell<i32>,
    /// Seated players with an occupied slot and a parent.
    pub checks: AtomicI64,
    /// Completed passes in the owning slot.
    pub runs: AtomicI64,
    /// Computers that needed explicit propagation.
    pub children: AtomicI64,
    /// Players left below the room after their pass.
    pub still: AtomicI64,
    /// Rejected attempts to enter a scope.
    pub refused: AtomicI64,
    /// Players the engine cannot recompute.
    pub notlive: AtomicI64,
    /// Access violations in the scoped pass.
    pub faults: AtomicI64,
    /// Last player answer.
    pub got: Cell<[i32; PLAYER_SLOTS + 1]>,
    /// Last computer answer.
    pub cgot: Cell<[i32; PLAYER_SLOTS + 1]>,
    /// Slots with a current reading.
    pub seen_mask: Cell<u32>,
    /// Player, room, computer, AI context and wake mask.
    pub seen: Cell<[[i32; 5]; PLAYER_SLOTS + 1]>,
    /// Test stand-in for scope enter.
    pub enter_override: Cell<Option<extern "C" fn(u32) -> i32>>,
    /// Test stand-in for scope leave.
    pub leave_override: Cell<Option<extern "C" fn(u32) -> i32>>,
    /// Test stand-in for the computer method.
    pub own_override: Cell<Option<extern "C" fn(*mut c_void) -> u8>>,
}

/// The one state of the module.
pub static STATE: State = State {
    compute_override: Cell::new(None),
    set_override: Cell::new(None),
    asked: AtomicI64::new(0),
    raised: AtomicI64::new(0),
    raised_first: AtomicI64::new(0),
    raised_bays: AtomicI64::new(0),
    recomputed: AtomicI64::new(0),
    player_on: Cell::new(0),
    checks: AtomicI64::new(0),
    runs: AtomicI64::new(0),
    children: AtomicI64::new(0),
    still: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    notlive: AtomicI64::new(0),
    faults: AtomicI64::new(0),
    got: Cell::new([0; PLAYER_SLOTS + 1]),
    cgot: Cell::new([0; PLAYER_SLOTS + 1]),
    seen_mask: Cell::new(0),
    seen: Cell::new([[0; 5]; PLAYER_SLOTS + 1]),
    enter_override: Cell::new(None),
    leave_override: Cell::new(None),
    own_override: Cell::new(None),
};

/// prat_reset: the counters from 0.
pub fn reset() {
    STATE.asked.store(0, x4::Ordering::SeqCst);
    STATE.raised.store(0, x4::Ordering::SeqCst);
    STATE.recomputed.store(0, x4::Ordering::SeqCst);
    STATE.raised_first.store(0, x4::Ordering::SeqCst);
    STATE.raised_bays.store(0, x4::Ordering::SeqCst);
}

/// Arming starts a fresh pass history without changing the switch or installed test overrides.
pub fn player_reset() {
    STATE.checks.store(0, x4::Ordering::SeqCst);
    STATE.runs.store(0, x4::Ordering::SeqCst);
    STATE.children.store(0, x4::Ordering::SeqCst);
    STATE.still.store(0, x4::Ordering::SeqCst);
    STATE.refused.store(0, x4::Ordering::SeqCst);
    STATE.notlive.store(0, x4::Ordering::SeqCst);
    STATE.faults.store(0, x4::Ordering::SeqCst);
    STATE.got.store([0; PLAYER_SLOTS + 1]);
    STATE.cgot.store([0; PLAYER_SLOTS + 1]);
    STATE.seen_mask.set(0);
    STATE.seen.store([[-1; 5]; PLAYER_SLOTS + 1]);
}
