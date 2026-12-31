//! World identity: the saved UniverseID of every object the snapshot load imports, by runtime ID. Runtime IDs
//! differ between clients; a saved ID names one object on every client, so keyed fixes use it. A jump at X4's
//! import entry leads through thunk slot 944 to the import hook, which runs X4's original once and records
//! runtime ID -> saved ID (no X4 state is written). At the first live frame the table is sealed: lookups then
//! read it without the lock, through per-thread caches, and a sorted copy answers saved -> runtime. Portable
//! keys add world_created's created IDs. On in every session: native_gate_world_identities (boot option bit
//! 46). C: determinism/creation/world_identity.h and lua/world_identity_lua.h; card:
//! RESHAPE/inventory/port/cards/determinism-creation-world_identity.md.
pub mod c_api;
mod caches_read;
mod entry_patch;
mod ids_record;
mod import_observe;
mod keys_compute;
mod lua_export;
mod reverse_find;
mod state;
mod steps_find;
mod table_seal;
mod text_parse;
mod types;

pub(crate) use keys_compute::PassKeyReader;
pub(crate) use reverse_find::{
    Found as PortableFound, Matches as PortableMatches, find_by_portable_check, runtime_of, visit_sorted,
};
pub(crate) use steps_find::{proof, report};

/// The save's key of `runtime`, 0 when it has none; takes no lock of the created identities.
pub(crate) fn saved_key(runtime: u64) -> u64 {
    ids_record::lookup(runtime)
}

/// Portable key of `runtime` (saved ID, else created ID, else 0 — matching C's `world_identity_portable`)
/// without a C FFI round-trip.
#[inline]
pub(crate) fn portable_key(runtime: u64) -> u64 {
    if runtime == 0 {
        return 0;
    }
    let key = keys_compute::key(runtime).0;
    if key != 0 || keys_compute::portable() {
        return key;
    }
    c_api::created_lookup(runtime)
}

/// Apply this client's new setting at a completed step.
pub(crate) fn phase(mode: u32) {
    proof();
    state::STATE.memo_mode.store(mode, x4::Ordering::Relaxed);
}
