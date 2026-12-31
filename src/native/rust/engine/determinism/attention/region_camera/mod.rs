//! Region camera: X4 builds asteroids, mass traffic, effects, highway frames and physics scenes around the local
//! camera, so two PCs would build different worlds. The module patches X4's code so those reads see stand-in
//! cameras at the latched view points (one per sector with a player). C neighbours use the generated shell.
//! C storage and test overrides are accessed through c_api. History: docs/native/history/region_camera.md
mod ancestors_find;
mod c_api;
mod checks;
mod controllable_resolve;
mod effect_camera_resolve;
mod effect_rows_log;
mod fill;
mod frame;
mod highway;
mod install;
mod load_traffic;
mod lua_export;
mod mining_near_resolve;
mod near;
mod object_standin_resolve;
mod passes_check;
mod pick_rows_log;
mod policy_thunks_write;
mod pose_resolve;
mod poses_latch;
mod region_ancestors_resolve;
mod region_position_get;
mod repair_box_resolve;
mod script_place_resolve;
mod shape;
mod site_tables;
mod sites;
mod slots_locate;
mod stand_ins_resolve;
mod standin_answers_get;
mod standin_camera_write;
mod standins_locate;
mod state;
mod status;
mod stores;
mod trade_place_resolve;
mod traffic_activation_log;
mod traffic_camera_resolve;
mod traffic_keep;
mod transform_compute;
mod transform_get;
mod types;
mod views;
mod world_watch;
mod x4_needs;
mod zone_tests_filter;

pub(crate) use ancestors_find::ancestor;
pub(crate) use fill::view_points_get::view_point;
pub(crate) use region_ancestors_resolve::{add_reference, cached_ancestor};
pub(crate) use stores::field_stores_find::{entries, global_store, holder, levels, store_of};
pub(crate) use stores::record_returns_resolve::back_in;
pub(crate) use stores::record_times_apply::{all_records, filled};
pub(crate) use transform_compute::relative;
pub(crate) use types::STANDINS;
