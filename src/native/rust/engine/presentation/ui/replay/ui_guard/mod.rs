//! UI guard: refuses every world-changing stock UI call that no replay family captures yet. A person's UI runs on
//! one client only, so a call that changes the world there would split the clients. Each guarded entry jumps to
//! a shared routine (kept C near X4's image) that asks this module: refused in a client-local phase, or handed to
//! the replay family that claims it. Turn on: native_gate_ui_guard = 'all' (needs native_gate_ui_replay).
//! History: docs/native/history/ui_guard.md
mod args_read;
mod c_api;
mod caller_find;
mod calls_resolve;
mod claims_set;
mod entries_filter;
mod guard_arm;
mod hooks_count;
mod hooks_install;
mod hooks_restore;
mod hooks_verify;
mod kinds_compute;
mod lua_export;
mod passes_resolve;
mod pins_verify;
mod state;
mod status_write;
mod types;
mod wait_resolve;
