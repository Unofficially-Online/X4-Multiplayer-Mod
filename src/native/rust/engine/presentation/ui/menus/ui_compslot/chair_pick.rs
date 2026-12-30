//! Local walking guest's pilot seat. Only a validated click records an action.
use x4::Address;

use super::c_api;
use super::state::{STATE, bump};

/// Sample the camera pick. Keep only a tick and slot for the UI.
pub fn hover(player: Address) {
    STATE.hint_slot.set(0);
    if !STATE.arming.armed.is_set()
        || c_api::chair_enabled() == 0
        || c_api::own_walking() == 0
        || c_api::native_live() == 0
        || player.is_null()
    {
        return;
    }
    let slot = c_api::capture_slot();
    if c_api::hover_check(slot, player) >= 0 {
        STATE.hint_tick.set(c_api::issued());
        STATE.hint_slot.set(slot);
    }
}

/// Expire the camera hint after one tick without retaining any game pointers.
fn fresh(tick: u64, now: u64) -> bool {
    now.wrapping_sub(tick) <= 1
}

/// Consume the hint once, including when a new frame invalidated it.
pub fn take() -> bool {
    let slot = STATE.hint_slot.get();
    STATE.hint_slot.set(0);
    slot != 0
        && slot == c_api::capture_slot()
        && STATE.arming.armed.is_set()
        && c_api::own_walking() != 0
        && c_api::native_live() != 0
        && fresh(STATE.hint_tick.get(), c_api::issued())
}

/// A valid crosshair click is a fallback for a missing native action, with its own seat position.
pub fn click(player: Address) {
    let k = c_api::capture_slot();
    if !STATE.arming.armed.is_set() || c_api::own_walking() == 0 || c_api::chair_ship(k).is_null() {
        return;
    }
    bump(&STATE.counts.seat_whys);
    let position = c_api::click_check(k, player);
    if position < 0 || c_api::chair_enabled() == 0 || c_api::capture_now() == 0 {
        return;
    }
    // the probe picks in the ship around the slot only
    if super::clicks_encode::seat_record_at(position, true, !c_api::carrier(k).is_null()) {
        bump(&STATE.counts.seat_picks);
        bump(&STATE.counts.seat_clicks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera pick is fresh on its own tick and the next one only.
    #[test]
    fn a_camera_pick_expires_after_one_tick() {
        assert!(fresh(7, 7) && fresh(7, 8) && fresh(u64::MAX, 0));
        assert!(!fresh(7, 9) && !fresh(7, 6));
    }
}
