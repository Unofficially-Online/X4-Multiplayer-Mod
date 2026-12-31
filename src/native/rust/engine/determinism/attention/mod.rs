//! The modules of src/native/engine/determinism/attention.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
#[allow(clippy::module_inception)] // the C module determinism/attention/attention
pub mod attention;
pub mod cutscene_ready;
pub mod field_scan;
pub mod mining_near;
pub mod network_groups;
pub mod network_mend;
pub mod none_saved;
pub(crate) mod plot_traffic;
pub mod quiet_cells;
pub mod region_camera;
pub mod ship_bodies;
pub mod traffic_rows;
pub(crate) mod traffic_tells;
pub mod view_cameras;
pub mod view_events;
pub mod view_points;
pub mod view_scenes;
