//! Spline phase: X4's route calculator thread runs only at two fixed points of each step. The calculator reads
//! the live world whenever its thread gets to a job, so a busy PC would compute a route from another world than
//! the others; the hooks on both its entries hold each job until the main thread drains both queues, before the
//! pathing pass's release and after its join. A job held past 10 s runs anyway (counted); a drain past 5 s stops
//! the gate (199). With X4MP_ROUTES_BESIDE the jobs behind the join wait for the menus and the picture (`beside`). On in
//! every session (native_gate_spline_phase). C twin: determinism/flight/spline_phase.h.

pub mod c_api;

pub(crate) mod beside;
mod copy_restore;
mod entry_install;
mod hook_install;
mod hook_restore;
mod job_count;
mod job_filter;
pub(crate) mod long_waits;
mod obstacle_order;
mod page_write;
mod phase_arm;
mod queue_apply;
mod queue_read;
mod site_verify;
mod state;
mod status_write;
mod types;
mod ways;
pub(crate) mod ways_kept;
