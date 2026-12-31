//! The modules of src/native/engine/determinism/navigation.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
pub mod agent;
pub(crate) mod copy_counts;
pub(crate) mod course_stays;
pub mod gate_sweep;
pub mod highway_players;
pub(crate) mod left_leader;
pub mod nav;
pub mod nav_cadence;
pub mod nav_local_hold;
pub mod nav_mesh;
pub mod nav_octree;
pub mod nav_player;
pub mod nav_search;
pub(crate) mod observe_speed;
pub mod path_budget;
pub mod path_determinism;
pub mod path_parallel;
pub mod path_pass;
pub mod path_stamp;
pub mod path_transforms;
pub mod tempzone_local;
pub mod tempzone_order;
pub mod travel_determinism;
pub mod travel_snapshot;
