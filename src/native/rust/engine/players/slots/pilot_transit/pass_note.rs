//! Noting a pass (ptran_gate_test, any thread): X4's answer to its player test unchanged; the passing ship's ID
//! noted when it is this client's slot's seated ship. A ship that waits at a gate passes it in every step: each pass is
//! counted, the first alone flashes (`gate_sound`).
use x4::{Address, Ordering, data};

use super::c_api::{self, PLAYER_SLOTS};
use super::state::STATE;
use crate::presentation::ui::p2_sensory::gate_sound;

/// Slot `slot`'s seated ship (NULL: not seated, no player).
fn own_ship(slot: u32) -> Address {
    if c_api::slot_seated(slot) && !c_api::slot_player(slot).is_null() {
        c_api::slot_ship(slot)
    } else {
        Address::NULL
    }
}

/// After X4's answer: note `ship` when it is this client's slot's ship with a runtime ID.
pub fn note(ship: Address) {
    if !c_api::installed() || ship.is_null() {
        return;
    }
    let slot = c_api::present_slot();
    if !(2..=PLAYER_SLOTS as u32).contains(&slot) {
        return;
    }
    let own = own_ship(slot);
    if own.is_null() || ship != own {
        return;
    }
    let Some(id) = ship.offset(data::component::RUNTIME_ID.offset).read::<u64>() else { return };
    if id != 0 {
        if gate_sound::is_flashed(id) {
            STATE.pending.store(id as i64, Ordering::SeqCst);
        }
        STATE.notes.fetch_add(1, Ordering::SeqCst);
    }
}
