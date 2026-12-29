//! Body pose: a new physics body's pose, and an NPC's greeting tests, read from the simulation, not the view.
//! CreateBody's call and the greeting test's two calls of X4's view-cache composition go through stubs on a page
//! near the image; on the MoveWorker in an admitted step the pose is X4's GetTransformRelativeTo at the thread's
//! game time ('sim'; in 'sim' the greeting test's view word test also reads the live byte), 'observe'
//! compares both. On in every session (native_gate_body_pose = 'sim'; native_gate_body_pose_refs: pathing's
//! two reference view word tests read the live connected byte too). Stop reason 181. Diagnostics: BODY_POSE
//! rows. dodge.rs keeps dead neighbours out of a ship's list on every PC, and counts where this PC's drawing copy
//! and the live byte disagree there.
//! History: docs/native/history/body_pose.md
mod c_api;
mod calls_resolve;
mod departures;
mod dodge;
mod dodge_check;
mod dodge_drawn;
mod dodge_hold;
mod lua_export;
mod original_view_write;
mod rows_write;
mod sites_arm;
mod state;
mod status_write;
mod types;

pub use state::STATE;

/// True for a ship just out of a dock, or leaving one: its dock speed limit is kept, on the frame thread only.
pub(crate) fn dock_leaving(ship: usize) -> bool {
    c_api::dock_leaving_c(ship as *const u8) != 0
}
