//! UI replay: a player's world-changing UI actions become events of that player's slot, run on every client at the
//! same tick in that player's scope, through X4's own function. In Rust: the capture (the local phase, the refusal
//! rows, this client's event queue, the references), the section (its rules, take, stage), the status row and the
//! queue editor (its capture, its apply, the ship-slot rules of slots' orders), the activity starts and stops
//! (travel: the adapter for slots 2..N, the setter, the menu hold, the diagnostics rows), the soft target's
//! route and blocks, the generic calls (their capture, AutopilotStart's place, the UI's move), the apply of the
//! tick's native events and the tick's frame with its receipt, the code page with its strides and jumps into X4
//! (install, check, take back), the pins, the pass, the restore and the arming. C keeps the hook table with its
//! wrappers, the site and pin tables, the call specs, X4's functions (uirep_fn) and the slots' store reader
//! (presentation/ui/replay/ui_replay/*.h through ui_replay_parts.h).
//! Turn on: native_gate_ui_replay = every family (on in every session; needs the stock slots). Stop 164.
//! History: docs/native/history/ui_replay.md
mod activities_adapt;
mod activities_capture;
pub mod c_api;
mod calls_capture;
mod components_describe;
pub(crate) mod events_push;
mod frames_run;
mod handoff;
mod hooks_install;
mod natives_apply;
mod passes_run;
mod pins_verify;
mod queue_capture;
mod queue_run;
mod receipts_write;
pub(crate) mod refs_encode;
mod refusals_note;
mod replays_arm;
mod routes_walk;
mod sections_stage;
mod sections_take;
mod sections_verify;
mod ships_check;
mod state;
mod status_write;
pub(crate) mod step_driver;
mod targets_stub;
mod types;
mod ui_half;
pub(crate) mod ui_scope;
pub(crate) mod ui_thread;

pub(crate) use events_push::is_live;
pub(crate) use replays_arm::player_of;
pub use state::STATE;

/// Pending replay events shared by the queue and the multipart capture paths.
pub(crate) const QUEUE_CAPACITY: u32 = 8192;
