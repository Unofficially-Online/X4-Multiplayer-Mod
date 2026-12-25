//! The module's state: the refresh counters, the canonical switch, count and capture time.
use x4::{Cell, Flag};

/// Everything the module keeps.
#[repr(C, align(16))]
pub struct State {
    /// Calls of X4's shield getter by the refresh (the gate's actor reads, UI thread).
    pub refresh_calls: Cell<u64>,
    /// Refreshes the gate counted as failed (written by core/gate.c only).
    pub refresh_failures: Cell<u64>,
    /// The refresh's three pins matched (set once, UI thread).
    pub refresh_verified: Flag,
    /// The census hashes the canonical form (set by gate.world_hash_shields, read by the world hash).
    pub canonical: Flag,
    /// Canonical reads that rewrote a shield (census thread).
    pub canonical_count: Cell<u64>,
    /// The world hash's capture time for the canonical form (written and read by session/world_hash only).
    pub canonical_now: Cell<f64>,
}

/// The module's state.
pub static STATE: State = State {
    refresh_calls: Cell::new(0),
    refresh_failures: Cell::new(0),
    refresh_verified: Flag::new(false),
    canonical: Flag::new(false),
    canonical_count: Cell::new(0),
    canonical_now: Cell::new(0.0),
};
