//! The walking update: X4's re-pointed per-frame call updates its own player's first-person controller, then every
//! walking slot's in its scope.
use x4::Address;
use x4::guard::{self, Filter};

use super::state::{STATE, bump, slot};
use super::types::{FIRST_SLOT, LAST_SLOT};
use super::{bank_apply, c_api, fail_async_with};

/// Every walking slot's controller updated in its scope, after X4's own player's (pfslot_update_walkers).
pub fn update_walkers() {
    for k in FIRST_SLOT..=LAST_SLOT {
        let walk = slot(k);
        if walk.walking.get() == 0 {
            continue;
        }
        // Its ship died earlier in this frame: its room, the walk's frame, is being killed.
        if c_api::slot_ship_dying(k) != 0 {
            bump(&STATE.dying_skips);
            continue;
        }
        if c_api::slot_enter(k) == 0 {
            fail_async_with(c"slot_update_scope");
            return;
        }
        let faulted = guard::catch(Filter::AccessViolation, || {
            c_api::rescene(walk.fpc.get());
            c_api::update(walk.fpc.get());
        })
        .is_err();
        let left = c_api::slot_leave(k);
        bump(&walk.updates);
        if faulted {
            fail_async_with(c"slot_update_fault");
            return;
        }
        if left == 0 {
            fail_async_with(c"slot_update_leave");
            return;
        }
    }
}

/// No walking input is replayed before the first tick in the window.
fn before_window(issued: u64, start: u64) -> bool {
    issued < start
}

/// The FIRST_PERSON byte forced into the walking bank before the replay window opens: always 0 so stale
/// resync globals or pre-window local focus cannot diverge between clients.
fn pre_window_active() -> u8 {
    0
}

/// The re-pointed call in X4's frame update (X4 calls it, frame thread): X4's update of the singleton's FPC, then
/// every walking slot's (pfslot_update).
pub fn update(fpc: Address) {
    if c_api::frame_thread() != 0 && c_api::scope_slot() == 0 {
        c_api::rescene(fpc);
        if before_window(c_api::issued(), c_api::pilot_start()) {
            bank_apply::start(pre_window_active());
            bump(&STATE.early);
        }
    }
    c_api::update(fpc);
    bump(&STATE.hook_calls);
    if c_api::frame_thread() == 0 || c_api::scope_slot() != 0 {
        fail_async_with(c"slot_update_outside_frame");
        return;
    }
    STATE.update_tick.set(c_api::issued());
    update_walkers();
}

#[cfg(test)]
/// Boundary cases for this module.
mod tests {
    use super::{before_window, pre_window_active};

    /// Discard stale input only until the replay window opens, and force FIRST_PERSON to 0 before the window.
    #[test]
    fn keep_input_at_the_first_replayed_tick() {
        assert!(before_window(9, 10));
        assert!(!before_window(10, 10));
        assert!(!before_window(11, 10));
        assert_eq!(pre_window_active(), 0);
    }
}
