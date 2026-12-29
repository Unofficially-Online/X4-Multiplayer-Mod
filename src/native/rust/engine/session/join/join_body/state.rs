//! What join body keeps: the joiner's admission counts, the saver's record count, the allocator naming switch.
//! Main thread only (the saver's walk, the joiner's admission); the status rows read without a lock (as C).
use x4::{Cell, Flag};

/// The module's state (C's join_body.h statics).
#[repr(C, align(16))]
pub struct State {
    /// Bodies the admission wrote (pose, motion or record).
    pub written: Cell<u64>,
    /// Bodies already equal to the session's.
    pub equal: Cell<u64>,
    /// Poses written.
    pub pose: Cell<u64>,
    /// Motion properties written.
    pub motion: Cell<u64>,
    /// Records' velocities and deltas written.
    pub record: Cell<u64>,
    /// Session bodies the joiner lacks (or could not read).
    pub missing: Cell<u64>,
    /// Bodies moving on one side and static on the other.
    pub shape: Cell<u64>,
    /// Bodies whose sensor bit was written.
    pub sensor: Cell<u64>,
    /// Records the saver captured (verify_records).
    pub cap: Cell<u32>,
    /// gate.join_body_make(on): name a missing body's object for the ID allocator (join_lua.h, tests).
    pub make_on: Flag,
    /// Objects named for the allocator at the last admission.
    pub named: Cell<u64>,
}

/// The one state.
pub static STATE: State = State {
    written: Cell::new(0),
    equal: Cell::new(0),
    pose: Cell::new(0),
    motion: Cell::new(0),
    record: Cell::new(0),
    missing: Cell::new(0),
    shape: Cell::new(0),
    sensor: Cell::new(0),
    cap: Cell::new(0),
    make_on: Flag::new(false),
    named: Cell::new(0),
};
