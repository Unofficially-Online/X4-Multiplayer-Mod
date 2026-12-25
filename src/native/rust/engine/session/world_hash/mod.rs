//! The world census (C: session/world_hash.h): every saved and created object's state hashed into four roots
//! (topology, health, motion, timing) that every client's report carries, so a split in the simulated world
//! stops the session. Read-only. All of it is Rust.
//! On in every session (native_gate_world_hash_stride 1800, schema 'WORLD_IMPORTED_2', spread 900, record 8).
//! History: docs/native/history/world_hash.md
mod banks_read;
mod buffers_write;
mod c_api;
mod captures_compute;
mod classes_read;
mod index_build;
mod items_read;
mod lua_export;
mod motion_read;
mod nav_hash_compute;
mod nav_pins_verify;
mod objects_find;
pub mod objects_read;
mod records_write;
mod roots_hash;
mod rows_compare;
mod rows_skip;
mod rows_write;
mod state;
mod statics_write;
mod tables_open;
mod texts_write;
mod types;
mod watches_set;

/// The spread census's parts for the lane beside the frame thread (`perf::pipe_checks::census`).
pub(crate) use captures_compute::{shield_time, spread_open, spread_part};
/// The census row shared with the created-object capture pass.
pub use types::Item;
