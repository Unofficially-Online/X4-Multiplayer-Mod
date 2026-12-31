//! Own predict: the own ship is drawn where the simulation will have it, so it answers the controls at once.
//! Each step it predicts the slot ships from the newest simulated pose and the pending records, with models of X4's
//! controls and flight fitted as it goes; in each draw a slot ship's pose block holds the prediction. Display only.
//! Written in parts, all Rust now: the state, the models, the records, the rate paths, smoothing, a slot's checks,
//! the step, control, the rows, the engine reads and presenting.
//! History: docs/native/history/own_predict.md
// The parts index as the C does (C's indices, C's order of operations).
#![allow(clippy::needless_range_loop)]
mod axes_compute;
mod banks_read;
mod blocks_install;
mod blocks_restore;
mod blocks_verify;
mod c_api;
mod channels_find;
mod command_compute;
mod corrections_compute;
mod displays_compute;
mod frames_compute;
mod held_compute;
mod horizons_set;
mod lua_export;
mod models_rescale;
mod paths_compute;
mod poses_compute;
mod predictions_arm;
mod predictions_verify;
mod rates_compute;
mod record;
mod records_find;
mod rows_write;
mod rules_set;
mod slot;
mod slots_compute;
mod squares_compute;
mod state;
mod steps_compute;
mod suit_models;
mod sums_compute;
mod types;
mod views_read;

pub use blocks_restore::engines_block;
