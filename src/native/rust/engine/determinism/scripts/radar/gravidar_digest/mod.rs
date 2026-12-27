//! Gravidar digest (diagnostic, read only): per tick, a hash of every radar input the world hash misses.
//! Per keyed radar unit: its radar factor, class and scan times; the Gravidar's active-source lists; and each
//! field sector's factor-pass deadline and attention. Digests that part between clients name the first tick.
//! Turn on: native_gate_gravidar_digest; native_gate_gravidar_digest_rows = N adds a row per change.
//! Limits: units without a portable key are counted only; `tree_walk` is also used by gravidar_deadlines.
//! History: docs/native/history/gravidar_digest.md
pub mod c_api;
mod changes_log;
mod digest_arm;
mod frame_compute;
mod lua_export;
mod rows_write;
mod sectors_read;
mod sources_read;
mod state;
mod status_write;
pub(crate) mod units_read;
