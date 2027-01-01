//! The modules of src/native/engine/determinism/flight.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
pub mod dock;
pub(crate) mod dock_pause;
pub mod dock_store;
#[allow(clippy::module_inception)] // the folder's own module (flight.h)
pub mod flight;
pub mod near_solver;
pub mod own_solver;
pub(crate) mod place_boxes;
pub(crate) mod rope_state;
pub mod solver_init;
pub mod solver_init_sites;
pub mod spline;
pub mod spline_phase;
