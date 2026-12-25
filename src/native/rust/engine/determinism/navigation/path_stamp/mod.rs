//! Path stamp: the navigation stamps' walk is done beside the waits for the pathing and radar passes.
//! The walk's list is made in the wait for the pathing pass, the plain stamps are written right after the pathing
//! join, and X4's refresh runs where the walk was only for the controllers that post events. Same world as the
//! whole walk; 'check' compares instead of storing. On in every session: native_gate_path_stamp = true | 'check'
//! (needs path_determinism and path_parallel). History: docs/native/history/path_stamp.md
mod c_api;
mod kind_resolve;
mod list_compute;
mod lua_export;
pub(crate) mod publication;
mod refresh_verify;
mod rest_apply;
mod stamp_arm;
mod stamp_restore;
mod stamps_write;
mod state;
mod status_write;
mod types;

pub(crate) use kind_resolve::kind_of_with_ptrs;
pub(crate) use stamps_write::clock;
pub use state::{STATE, TABLES};
pub(crate) use types::{ENTRY_BYTES, Kind};

/// Apply this client's new setting at a completed step.
pub(crate) fn phase(mode: u32) {
    state::STATE.direct.set(mode);
}
