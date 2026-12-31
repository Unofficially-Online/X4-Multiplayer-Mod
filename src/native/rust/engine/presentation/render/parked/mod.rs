//! Parked: a PC that only hosts simulates every step but draws no picture, or one step of every N.
//! Nobody looks at a hosting PC's X4, yet it must run every step like the others; drawing is wasted work. The patch
//! turns one branch of X4's frame tick so a step ends the way X4 ends a frame without a picture. Turn on:
//! native_gate_parked = {slot = K, every = N} (the launcher sets it from X4LS_PARKED). Not with the gate's extra
//! frames: the gate stops (245). History: docs/native/history/parked.md
mod branch_restore;
mod branch_set;
mod c_api;
mod copies_filter;
mod lua_export;
pub(crate) mod rest;
mod session_arm;
mod state;
mod status_write;
mod steps_set;
mod types;
