//! UI build: building, crew, ship and mod menus send a player's calls as batches, run everywhere at one tick. A
//! claimed call goes into this client's open batch and the menu gets a predicted answer; every client runs the
//! batch record by record in the probe's frame; the receipt UIBUILD_1 folds every batch and answer. All of it is
//! Rust; the claims table, the scoped names, the Lua records' families and the pins stay C-owned data
//! (ui_build/c_shared.h). Turn on: the build and assets families of native_gate_ui_replay. Limits: in factions mode
//! players 2+ use only the claims that run in their faction scope. History: docs/native/history/ui_build.md
mod arguments_decode;
mod arguments_encode;
mod batch_check;
mod batch_flush;
pub mod c_api;
mod calls_capture;
mod claims_arm;
mod claims_refuse;
mod loadout_read;
mod loadout_write;
mod lua_export;
mod parts_join;
mod plot_size;
mod record_apply;
mod record_read;
mod record_write;
mod refusal_note;
mod rows_write;
mod sale_quote;
mod state;
mod tasks_find;
mod types;
mod x4_needs;
