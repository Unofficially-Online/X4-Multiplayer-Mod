//! UI lazy: what one client's UI looks at never brings a station's state up to date in the simulation. X4 updates
//! cargo, trade offers, unit capacity, builds and map ship refreshes lazily, when something asks, and notes since
//! when a waiting build lacks a ware (its price rises with that time) and which wares a container needs; a UI query
//! (Lua or the map's drawing on the stack) is skipped, the simulation's own calls run keyed per container (kept C
//! detours). Turn on: native_gate_ui_lazy = 'key' (every session; also 'observe', 'block'). Stop 170.
//! Unit queries return the current capacity without filling the cache.
//! History: docs/native/history/ui_lazy.md
mod c_api;
mod callers_count;
mod hooks_install;
mod hooks_restore;
mod hooks_verify;
mod lua_export;
mod queries_resolve;
mod sites_find;
mod state;
mod status_write;
mod types;
mod updates_arm;
mod window_set;
mod x4_needs;
