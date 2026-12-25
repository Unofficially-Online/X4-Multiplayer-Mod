//! Whose launcher: the universe player, the slot whose vehicle holds a launcher, the launcher's controller
//! class, and the component of a recorded pick.
use x4::{Address, Ordering, data, image};

use super::c_api::{self, PLAYER_SLOTS};
use super::state::STATE;
use super::types::{CLASS_MINDLESS, CLASS_NONE, CLASS_OTHER, CLASS_PLAYER};

/// A guarded pointer load; NULL for a NULL address or an unreadable one (pbomb_load).
pub fn load(at: Address) -> Address {
    if at.is_null() {
        return Address::NULL;
    }
    at.read::<Address>().unwrap_or(Address::NULL)
}

/// X4's universe player, NULL when unreadable (pbomb_singleton).
pub fn singleton() -> Address {
    let universe = load(image::address(data::universe::global::INSTANCE.rva));
    if universe.is_null() { Address::NULL } else { load(universe.offset(data::universe::PLAYER.offset)) }
}

/// The slot whose vehicle (resolved ship or suit) holds the launcher, 0 none (pbomb_slot_of).
pub fn slot_of(launcher: Address) -> u32 {
    if let Some(test) = STATE.tests.slot.get() {
        return c_api::call_slot_test(test, launcher);
    }
    if launcher.is_null() {
        return 0;
    }
    for k in 1..=PLAYER_SLOTS as u32 {
        let object = c_api::slot_object(k - 1);
        if !object.is_null()
            && c_api::slot_dead(k - 1) == 0
            && c_api::fire_under(launcher, object) != 0
            && c_api::ship_given(k, object) == 0
        {
            return k;
        }
    }
    0
}

/// Counts the launcher's shoot controller class: none, the player's bomb controller, the mindless one, other
/// (pbomb_note_class).
pub fn note_class(launcher: Address) {
    let controller = load(launcher.offset(data::weapon::SHOOT_CONTROLLER));
    let vtable = if controller.is_null() { Address::NULL } else { load(controller) };
    let class = if controller.is_null() {
        CLASS_NONE
    } else if vtable == image::address(data::player_bomb_launcher_shoot_controller::global::VTABLE.rva) {
        CLASS_PLAYER
    } else if vtable == image::address(c_api::MINDLESS_VTABLE) {
        CLASS_MINDLESS
    } else {
        CLASS_OTHER
    };
    STATE.counts.classes[class].fetch_add(1, Ordering::SeqCst);
}

/// The component of a recorded pick (portable ID): a saved ID, a slot ship built after a death, or an object
/// made in the session, by hit_native's lookup; NULL when gone (pbomb_component).
pub fn component(pick: u64) -> Address {
    if let Some(test) = STATE.tests.find.get() {
        return c_api::call_find_test(test, pick);
    }
    let runtime = c_api::runtime_of(pick);
    if runtime != 0 { c_api::fire_find(runtime) } else { Address::NULL }
}
