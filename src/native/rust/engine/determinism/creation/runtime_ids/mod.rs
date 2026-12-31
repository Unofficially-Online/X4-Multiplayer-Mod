//! Runtime IDs: X4 hands out the same runtime component IDs on every client, from the snapshot load on. Right
//! before LoadGame the free list of X4's ID map starts at an agreed slot and is cut after block 0; Remove's entry
//! is patched so shared frees wait for agreement; two lists in the map's own blocks (31 ui, 30 view) take what only this client's
//! view asks for, chosen by the allocation's stack. Each gate boundary folds the next shared ID into a digest.
//! Turn on: native_gate_runtime_ids = true (slot 524288; 'observe' only reports), on in every session.
//! History: docs/native/history/runtime_ids.md
mod assign_apply;
mod boundary_verify;
pub mod c_api;
mod callers_count;
pub(crate) mod frames_read;
mod head_apply;
pub(crate) mod level;
mod lists_apply;
mod lua_export;
mod map_again;
pub(crate) mod map_read;
mod names_read;
mod patch_restore;
mod pins_verify;
mod recycle;
mod remove_apply;
mod removes_log;
pub(crate) mod routes_resolve;
mod rows_log;
mod seal_verify;
mod session_arm;
pub(crate) mod sites;
pub(crate) mod state;
mod status_write;
pub(crate) mod types;
mod ui_locks;
pub mod usage;
mod x4_needs;

pub use state::STATE;
