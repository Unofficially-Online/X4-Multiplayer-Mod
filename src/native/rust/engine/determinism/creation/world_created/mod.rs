//! World created: portable IDs for components X4 makes after the snapshot import, the same on every client. A jump
//! at AutoIDMap::AssignNewID notes each new runtime ID (the hook stays C: c_kept.h); at each gate boundary the
//! MoveWorker's new Components get key = (parent's ID, class, macro hash) and their rank among the frame's
//! creations of that key, parents first; the seal names the load's creations the same way with tick 0.
//! Turn on: native_gate_created_identities, _portable_created and _created_load = true, on in every session.
//! History: docs/native/history/world_created.md
pub mod c_api;
mod frame_resolve;
mod ids_compute;
mod live_find;
mod load_resolve;
mod lua_export;
mod notes_record;
pub(crate) mod reads_guard;
mod rows_capture;
mod session_arm;
mod state;
mod status_write;
mod types;

pub(crate) use frame_resolve::{note_remove, says};
pub(crate) use ids_compute::make_id;
pub(crate) use live_find::{
    adopt, by_place, find_by_portable_check, find_runtime_unlocked, is_by_place, lets_go, lookup, name,
    read_guard, runtime_of,
};
pub(crate) use rows_capture::fields as rows_fields;
pub use state::STATE;
pub(crate) use types::{CREATED_BIT, HASH_MASK};
