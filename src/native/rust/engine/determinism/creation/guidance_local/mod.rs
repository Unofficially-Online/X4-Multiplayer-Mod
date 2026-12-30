//! Guidance local: what X4 runs in the simulation for one client's own guidance takes that client's own IDs.
//! The runtime IDs' router asks it about every allocation its site table calls shared: an open MD frame of the
//! Guidance script, or the guidance route's call of the galaxy route search on the stack, routes it to the ui list.
//! On in every session: native_gate_guidance_local = true (needs the local ID lists, the script RNG's MD frames).
//! Limits: the MD state of the guidance stays on one client; an unnamed MD frame is counted, never guessed.
//! History: docs/native/history/guidance_local.md
pub mod c_api;
mod frames_verify;
mod lua_export;
mod pins_verify;
mod routes_resolve;
mod session_arm;
mod state;
mod status_write;
mod types;

pub use routes_resolve::is_script_open;
pub use state::STATE;
