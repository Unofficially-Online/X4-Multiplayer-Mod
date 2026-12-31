//! Nav cadence: a ship's navigation refreshes scheduled without the local camera. X4 refreshes a ship's flight
//! parameters and obstacle probes sooner the nearer it is to the camera, so PCs with different cameras refreshed
//! different ships in different frames: four branches in X4's navigation update are rewritten ('far': every ship
//! gets the 1-2 s interval of ships far from the camera). Also the loaded probe and parameter deadlines re-based to
//! "due now", and NAV_CADENCE rows. Stop reason 95. On in every session: native_gate_nav_cadence = 'far',
//! _nav_probe_init, _nav_params_init. History: docs/native/history/nav_cadence.md
pub mod c_api;
mod calls_count;
mod deadlines_set;
mod lua_export;
mod pins_verify;
mod rows_write;
mod sites_install;
mod sites_read;
mod sites_restore;
mod state;
mod states_log;
mod switches_arm;
mod types;

pub use deadlines_set::{had_call, probe_is_set};
pub use state::STATE;
