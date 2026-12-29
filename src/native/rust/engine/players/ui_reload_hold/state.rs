//! What the hold keeps: arming, whether the jump is in, the reload noted, the site and flag it watches (the UI
//! thread arms; pilot_native's passes and stop run on the frame thread, as in C; no lock).
use core::ffi::c_int;

use x4::{Address, CText, Cell};

/// The module's state (C's file-scope variables, in C's order).
#[repr(C, align(16))]
pub struct State {
    /// 1 once gate.ui_reload_hold armed it.
    pub armed: Cell<c_int>,
    /// 1 while the jump is in X4's code.
    pub patched: Cell<c_int>,
    /// 1 once a reload was asked for during the session.
    pub held: Cell<c_int>,
    /// Leave for the start menu at the stop.
    pub leave: Cell<c_int>,
    /// A held reload was dropped once for this leave.
    pub dropped: Cell<c_int>,
    /// First held tick, preserved for the probe after the restore.
    pub dropped_since: Cell<u64>,
    /// The branch: UIRH_JUMP in the image, or a test's site.
    pub site: Cell<Address>,
    /// X4's reload flag: UIRH_FLAG in the image, or a test's byte.
    pub flag: Cell<Address>,
    /// The pass's tick when the first reload was noted.
    pub first_tick: Cell<u64>,
    /// Passes that saw the flag set.
    pub passes: Cell<u64>,
    /// Why the last arm or pass failed ("-" none).
    pub why: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    armed: Cell::new(0),
    patched: Cell::new(0),
    held: Cell::new(0),
    leave: Cell::new(0),
    dropped: Cell::new(0),
    dropped_since: Cell::new(0),
    site: Cell::new(Address::NULL),
    flag: Cell::new(Address::NULL),
    first_tick: Cell::new(0),
    passes: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
};
