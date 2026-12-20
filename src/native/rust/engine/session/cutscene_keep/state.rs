//! State for `session/cutscene_keep`: armed flag, patched flag, and failure reason string.
use core::ffi::c_int;

use x4::{CText, Cell};

/// Module state laid out identically to C's file-scope variables (`ckeep_armed`, `ckeep_patched`, `ckeep_why`).
#[repr(C, align(16))]
pub struct State {
    /// 1 once installed (for the life of the process).
    pub armed: Cell<c_int>,
    /// 1 while the jump is in X4's code (stays in across reloads).
    pub patched: Cell<c_int>,
    /// Why the last install failed (`"-"` when armed or idle).
    pub why: Cell<CText>,
}

/// The singleton `cutscene_keep` state.
pub static STATE: State =
    State { armed: Cell::new(0), patched: Cell::new(0), why: Cell::new(CText::of(c"-")) };
