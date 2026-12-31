//! Temporary zones local: a client's own display never makes a temporary zone or stamps a zone's use. X4's map,
//! menus and course plotting ask for zones themselves; a call from this client's own stack (the runtime IDs' UI
//! rules) gets the sector itself or no zone, and its lookups stamp nothing. The simulation's calls stay X4's.
//! `holds`: what this client's guidance and map copy of a mission does not keep a zone either.
//! On in every session: native_gate_tempzone_local (needs native_gate_runtime_ids_local).
//! Limits: CreateTempZone's and the zone stamp's entries jump to stubs on one near page.
//! History: docs/native/history/tempzone_local.md
mod c_api;
mod callers_resolve;
mod creates_filter;
mod entries_install;
mod holds;
mod lua_export;
mod pins_verify;
mod stamps_filter;
mod state;
mod status_write;
mod types;

pub use state::STATE;

/// What runs now is this PC's own display, no simulation.
pub(crate) fn is_interface() -> bool {
    callers_resolve::whose(false).local
}
