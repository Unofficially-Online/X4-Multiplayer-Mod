//! Engine event: a ship keeps its engine-parameter refresh when a player takes or leaves its controls.
//! ClearOwner's removal of a ship's pending events goes through a stub to `removal_apply`, which keeps them when
//! the controller handed its pathing agent on; every period of the window a repair pass posts the refresh event
//! to every bound ship that lacks one. The stub, its page and the site are a kept C part (c_kept.h). C:
//! determinism/scripts/engine_event.h; card RESHAPE/inventory/port/cards/determinism-scripts-engine_event.md.
mod c_api;
mod lua_export;
mod removals_apply;
mod repairs_apply;
pub mod ships_check;
mod state;
mod status_write;
mod trees_walk;
mod types;
