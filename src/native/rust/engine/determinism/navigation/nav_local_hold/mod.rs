//! Nav local hold: this client's own view never makes X4 refresh a ship's navigation state. A refresh writes
//! simulation state whenever some thread asks for a ship's transform; one hook on X4's
//! RefreshFromPathingState holds such a call inside one of this client's own phases, as the original returns
//! when the controller is current, and the walk refreshes it at the step's time. On in every session:
//! native_gate_nav_local_hold. Stop reason 198. The whole module in Rust (parts 1 and 2): the state, the
//! hook, the original's test, the rows, the phases, the hold, the page, the entry's switch, the install, the
//! check, the restore, arming and status; the preview hold, whose entry in the Linear flight model's vtable
//! keeps a local preview of the step from running (X4LS_PREVIEW_HOLD=0 leaves it off). C:
//! determinism/navigation/nav_local_hold.h; card
//! RESHAPE/inventory/port/cards/determinism-navigation-nav_local_hold.md.
mod before_read;
mod c_api;
mod calls_hold;
mod entry_switch;
mod hold_arm;
mod hook_restore;
mod hook_route;
mod page_write;
mod phases_find;
mod rows_write;
mod state;
mod status_write;
mod step_hold;
mod types;

pub use state::STATE;

/// The calling thread is in one of this PC's own phases: HUD, menus, view or picture.
pub(crate) fn own_phase() -> bool {
    phases_find::phase() != types::Scope::NONE
}

/// X4 hands a menu's word on, on the frame thread: this client's own also inside the gate's own frame.
pub(crate) fn dispatches() -> bool {
    c_api::dispatch_depth() > 0
}
