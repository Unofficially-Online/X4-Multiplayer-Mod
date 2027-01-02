//! Questions other modules ask: who walks, whether X4's own player sits, whether a slot may claim a Get Up, a due
//! GET_UP in this tick's records, a walker's controller.
use x4::Address;
use x4::data::{input, player};

use super::c_api;
use super::state::slot;
use super::types::{FIRST_SLOT, LAST_SLOT};
use super::{armed, at, base, moves};

/// Some slot 2..N walks (pfslot_any_walking).
pub fn any_walking() -> bool {
    for k in FIRST_SLOT..=LAST_SLOT {
        if !armed() {
            break;
        }
        if slot(k).walking.get() != 0 {
            return true;
        }
    }
    false
}

/// X4's own player holds a control position (it sits). X4's first-person count holds one for the pilot's seat alone
/// (pfslot_canon_seated).
pub fn canon_seated() -> bool {
    let p1 = c_api::p1_player();
    if p1.is_null() || base().is_null() {
        return false;
    }
    let Some(position) = p1.offset(player::CONTROL_POSITION).read::<i32>() else {
        return false;
    };
    let Some(none) = at(player::global::CONTROL_POSITION_NONE.rva).read::<i32>() else {
        return false;
    };
    position != none
}

/// This client's own slot walks (pfslot_own_walking).
pub fn own_walking() -> bool {
    let k = c_api::capture_slot();
    armed() && c_api::capturing() != 0 && moves(k) && slot(k).walking.get() != 0
}

/// The docked menu's Get Up on client k: slot k sits in its ship (pfslot_claim_ok).
pub fn claim_ok(k: u32) -> bool {
    armed()
        && moves(k)
        && c_api::slot_seated(k) != 0
        && (!c_api::slot_controller(k).is_null() || c_api::slot_docked(k) != 0)
        && slot(k).walking.get() == 0
        && c_api::pilot_dead(k) == 0
}

/// A seated slot's GET_UP key (not a seat click) in this tick's records (pfslot_getup_due).
pub fn getup_due(tick: u64) -> bool {
    for k in FIRST_SLOT..=LAST_SLOT {
        if !armed() {
            break;
        }
        if c_api::frame_tick(k) != tick || slot(k).walking.get() != 0 || c_api::slot_seated(k) == 0 {
            continue;
        }
        for i in 0..c_api::frame_count(k) {
            if c_api::frame_event_kind(k, i) == c_api::ACTION_KIND
                && c_api::frame_event_id(k, i) == input::proposed::ACTION_GET_UP
                && c_api::frame_event_value(k, i) == 0
            {
                return true;
            }
        }
    }
    false
}

/// Client k's eye: slot k's FPC while it walks, else null (pfslot_walking_fpc).
pub fn walking_fpc(k: u32) -> Address {
    if armed() && moves(k) && slot(k).walking.get() != 0 { slot(k).fpc.get() } else { Address::NULL }
}
