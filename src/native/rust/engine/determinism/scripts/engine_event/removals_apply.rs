//! ClearOwner's removal of a ship's pending events, entered from the kept C stub with the controller in r9.
use x4::c::Opaque;
use x4::data::{event_source, navigation_controller};
use x4::{Address, Ordering, call};

use super::state::STATE;
use super::types::RemoveFn;

/// Keep the events when `controller` handed its pathing agent on, else X4's removal (C's eev_clear).
pub fn removal_apply(source: Opaque, kind: i32, before: f64, controller: Address) {
    // C reads the byte only for a controller; an unreadable byte counts as owning (1).
    let owns = if controller == Address::NULL {
        1
    } else {
        controller.offset(navigation_controller::OWNS_AGENT).read::<u8>().unwrap_or(1)
    };
    if owns == 0 {
        STATE.kept.fetch_add(1, Ordering::SeqCst);
        return;
    }
    crate::perf::pipe_path::writers::agent_leaves(); // the agent goes next, under a lock a running pass holds
    STATE.removed.fetch_add(1, Ordering::SeqCst);
    let remove = STATE
        .remove_test
        .get()
        .unwrap_or_else(|| call::function::<RemoveFn>(&event_source::proposed::pin::CANCEL_PENDING_EVENTS));
    remove(source, kind, before);
}
