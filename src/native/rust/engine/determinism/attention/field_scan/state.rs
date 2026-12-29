//! Everything the module keeps, in C's statics' types (the tests and the region camera read and set them by their
//! C names). Each thread context is written by its owner thread only; the counters below are Interlocked (any
//! filling thread); mode is set by the region camera's Lua switch and zeroed at its arming.
use x4::{AtomicI32, AtomicI64, Cell};

use super::c_api::NativeFn;
use super::types::{CONTEXTS, Context, odd};

/// The module's state (C's fsc_* statics).
#[repr(C, align(16))]
pub struct State {
    /// mode::OFF / CHECK / SKIP, set by lua_region_camera.
    pub mode: Cell<i32>,
    /// The first difference (fault::*; compare-and-swap from 0): the skip is off for the session.
    pub fault: AtomicI32,
    /// One context per filling thread.
    pub contexts: [Context; CONTEXTS],
    /// Tests only: in place of X4's region density.
    pub native_test: Cell<Option<NativeFn>>,
    /// Fills found marked all over (Interlocked).
    pub full_whole: AtomicI64,
    /// Fills with a capsule without bounds (Interlocked).
    pub full_numbers: AtomicI64,
    /// Fills marked row by row (Interlocked).
    pub fines: AtomicI64,
    /// Capsules of such fills marked by their whole box (Interlocked).
    pub fine_boxed: AtomicI64,
    /// Per mille of the grid such fills marked, summed (Interlocked).
    pub fine_marked: AtomicI64,
    /// Fills whose geometry was built (Interlocked).
    pub built: AtomicI64,
    /// Fills on the grid (Interlocked).
    pub grids: AtomicI64,
    /// Fills of one shape with flat ends, told apart by them (Interlocked).
    pub flats: AtomicI64,
    /// Fills without a skip: a boundary of another class (Interlocked).
    pub no_class: AtomicI64,
    /// ... an excluding boundary that is not one shape (Interlocked).
    pub no_negative: AtomicI64,
    /// ... numbers out of range (Interlocked).
    pub no_geometry: AtomicI64,
    /// ... a field of unknown functions (Interlocked).
    pub no_field: AtomicI64,
    /// ... too many boundaries or capsules (Interlocked).
    pub no_many: AtomicI64,
    /// ... the grid marked all over (Interlocked).
    pub no_full: AtomicI64,
    /// Differences: X4's answer (Interlocked).
    pub bad_verdict: AtomicI64,
    /// Differences: X4's chain state (Interlocked).
    pub bad_chain: AtomicI64,
    /// Differences: X4's candidate index (Interlocked).
    pub bad_counter: AtomicI64,
    /// Differences: the loop's frame (Interlocked).
    pub bad_frame: AtomicI64,
    /// Differences: X4's position (Interlocked).
    pub bad_position: AtomicI64,
    /// Calls from a thread without a context (Interlocked).
    pub contended: AtomicI64,
    /// The first fault's candidate index (written once, by the thread that set the fault).
    pub fault_index: AtomicI64,
    /// That fill's number of candidates.
    pub fault_count: AtomicI64,
    /// Per odd::*: the first function that made a fill's class unknown (its 9.00 RVA; 1: no object; CAS from 0).
    pub odd: [AtomicI32; odd::KINDS],
}

/// The one instance.
pub static STATE: State = State {
    mode: Cell::new(0),
    fault: AtomicI32::new(0),
    contexts: [const { Context::empty() }; CONTEXTS],
    native_test: Cell::new(None),
    full_whole: AtomicI64::new(0),
    full_numbers: AtomicI64::new(0),
    fines: AtomicI64::new(0),
    fine_boxed: AtomicI64::new(0),
    fine_marked: AtomicI64::new(0),
    built: AtomicI64::new(0),
    grids: AtomicI64::new(0),
    flats: AtomicI64::new(0),
    no_class: AtomicI64::new(0),
    no_negative: AtomicI64::new(0),
    no_geometry: AtomicI64::new(0),
    no_field: AtomicI64::new(0),
    no_many: AtomicI64::new(0),
    no_full: AtomicI64::new(0),
    bad_verdict: AtomicI64::new(0),
    bad_chain: AtomicI64::new(0),
    bad_counter: AtomicI64::new(0),
    bad_frame: AtomicI64::new(0),
    bad_position: AtomicI64::new(0),
    contended: AtomicI64::new(0),
    fault_index: AtomicI64::new(0),
    fault_count: AtomicI64::new(0),
    odd: [const { AtomicI32::new(0) }; odd::KINDS],
};
