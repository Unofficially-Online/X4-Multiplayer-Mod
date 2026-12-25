//! Publish an object's navigation octree at the same join on all playing clients. Reports travel with
//! input, and agreement decides which completed builds can be seen.
//! The C tests and session join share the same tables, counters, locks and callbacks.
//! History in docs/native/history/nav_octree.md.

pub mod c_api;

mod apart_track;
mod builds_drain;
mod builds_track;
mod content_hash;
mod counters_reset;
mod inline_build;
mod installation_run;
mod join_adopt;
mod join_export;
mod join_extras;
mod join_wait;
mod joins_run;
mod lookups_count;
mod lua_export;
mod models_leave;
mod models_track;
mod order_compute;
mod records_apply;
mod report_encode;
mod reports_apply;
mod requests_read;
mod requests_track;
mod results_publish;
mod results_track;
mod rows_write;
mod sites_update;
mod snapshots_capture;
mod snapshots_replay;
mod snapshots_track;
mod state;
mod status_write;
mod stubs_write;
mod types;
mod visibility_apply;
mod x4_needs;
