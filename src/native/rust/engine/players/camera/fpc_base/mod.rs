//! FPC base: a seated player's eye base is its seat on every PC, not the local camera.
//! X4 copies each PC's own camera into a player's first-person base, so the distances and ranges the simulation
//! reads from a player's entity differed per PC. Here a seated player's base is its seat's UI anchor, for player 1
//! and every slot k; the UI's camera then leaves out the head and shake links (that part kept in C).
//! Turn on: native_gate_fpc_base = true (on by default) | 'observe'. History: docs/native/history/fpc_base.md
mod anchor_compute;
mod bases_write;
mod c_api;
mod hook_install;
mod hook_restore;
mod lua_export;
mod pins_verify;
mod places_find;
mod state;
mod status_write;
mod types;
