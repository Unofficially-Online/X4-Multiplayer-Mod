//! Gravidar: X4's radar pass run inside the gated step, keyed and timed the same on every PC.
//! The publish is held to the gated frame (or kicked at the pathing release and joined after it), each unit
//! apply draws from a word keyed by tick and portable ID, and the radar thread's clock is synced before a pass.
//! On in every session: native_gate_radar_serial, _radar_rng, _radar_initial_refresh, _gravidar_key_all,
//! _gravidar_time_sync, _gravidar_overlap = 'shadow'. Kept C: c_kept.h, c_kept_hold.h.
//! History: docs/native/history/gravidar.md
pub mod c_api;
pub(crate) mod contacts_read;
mod lua_export;
mod passes_apply;
mod rows_write;
mod sites_install;
mod sites_restore;
mod state;
mod switches_arm;
mod thread_set;
mod types;
mod unit_times_set;
mod units_apply;
mod watch_log;

pub use state::STATE;
