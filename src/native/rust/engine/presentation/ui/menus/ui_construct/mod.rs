//! UI construct: a player's station plan becomes one record, committed on every client at one tick. The station
//! editor's confirm is captured with the whole edited sequence in a portable form; at the apply every client rebuilds
//! it and runs X4's own commit path. The construction ID counter is put back at the edges of this client's UI work.
//! Part of the UI build family (ui_build stays C: its writer, reader, counters and claims are imports). Turn on: the
//! build family of native_gate_ui_replay. Limits: at most 200 entries per plan; a plan made against another base or
//! plot is skipped everywhere. History: docs/native/history/ui_construct.md
pub mod c_api;
mod functions_arm;
mod ids_restore;
mod lua_export;
mod names_read;
mod pins_verify;
mod plan_apply;
mod plan_decode;
mod plan_encode;
mod plan_resolve;
mod plan_v2;
mod pointers_read;
mod script_encode;
mod sequences_read;
mod state;
mod types;
