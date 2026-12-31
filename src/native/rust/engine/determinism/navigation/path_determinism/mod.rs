//! Path determinism: every batched ship's navigation stamp is refreshed once a step, in a fixed order.
//! X4 stamps a navigation controller with the game time of whichever thread first reads it after the pathing banks
//! flip, so the same ship got other stamps on other PCs. After the pathing join, a walk refreshes every batched
//! controller (players' included) in portable-ID order at the step's own time; later reads find the stamp current.
//! On in every session: native_gate_path_determinism = 3, _nav_walk_stamp, _path_det_fast. Bit 2 lifts the
//! pass's 1 ms clock budget. History: docs/native/history/path_determinism.md
mod batches_read;
mod budget_restore;
mod budget_set;
mod c_api;
mod hashes_compute;
mod items_compute;
mod keys_resolve;
mod lua_export;
mod stamps_write;
mod state;
mod status_write;
mod types;
mod walk_arm;

pub(crate) use batches_read::{Walked, admits, path_of};
pub(crate) use c_api::{KEY_CREATED, KEY_NONE, stats_slot as client_slot};
pub(crate) use hashes_compute::{FNV_BASIS, WALK_SEED, mix, walk_member, walk_step};
pub(crate) use stamps_write::riders_add;
pub use stamps_write::{frame, refresh_frame};
pub use state::{STATE, TABLES};
pub(crate) use types::{Item, Member};

/// Apply this client's new setting at a completed step.
pub(crate) fn phase(mode: u32) {
    state::STATE.walk.collect.set(mode);
}
