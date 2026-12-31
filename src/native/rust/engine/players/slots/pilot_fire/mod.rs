//! Pilot fire: the guns of every player's ship fire from that player's record, the same step on every PC. Each
//! gun of a slot ship's active group gets X4's Mindless shoot controller, whose trigger byte is written from the
//! record every step (x4::Address::write: C's WriteProcessMemory); missile launchers get the controller X4's AI
//! installs for a target. Kept C: the pins (their tables the tests read); the frame time reader is C.
//! Turn on: native_gate_pilot_fire = 'record' (default) | 'script'; stop reason 112.
//! History: docs/native/history/pilot_fire.md
mod c_api;
mod controller_resolve;
mod fire_arm;
mod frame_apply;
mod guns_read;
mod lease_apply;
mod missiles_apply;
mod object_find;
mod receipt_write;
mod state;
mod status_write;
mod trigger_compute;
mod triggers_write;
mod types;

pub(crate) use c_api::at_helm;
