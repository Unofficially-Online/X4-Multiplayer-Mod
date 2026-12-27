//! The answers to the panel's questions. Its two tests: X4's own yes, or X4's active-group rule for a no under another
//! controller than X4's player one (the gate's lease on every client's guns).
use core::sync::atomic::Ordering;

use x4::data::{component, defensible, player_shoot_controller, ship, weapon};
use x4::{Address, image};

use super::c_api;
use super::group_find::{Groups, listed};
use super::ship_find::{load, player_ship};
use super::state::STATE;
use super::types::PLAYER_SLOTS;

/// The primary groups (C: HUDW_GROUPS, HUDW_ACTIVE).
const PRIMARY: Groups = Groups {
    list_offset: ship::proposed::PRIMARY_WEAPON_GROUPS,
    active_offset: defensible::ACTIVE_WEAPON_GROUPS,
};
/// The secondary groups (C: HUDW_GROUPS2, HUDW_ACTIVE2).
const SECONDARY: Groups = Groups {
    list_offset: ship::proposed::SECONDARY_WEAPON_GROUPS,
    active_offset: ship::proposed::SECONDARY_ACTIVE_GROUP,
};

/// X4's answer `x4` for the weapon, or 1 when X4's group rule lists it (C: hudw_rule).
pub fn resolve(weapon_object: Address, secondary: bool, x4: u8) -> u8 {
    STATE.asks.fetch_add(1, Ordering::SeqCst);
    if x4 != 0 {
        STATE.yes.fetch_add(1, Ordering::SeqCst);
        return x4;
    }
    if STATE.installed.get() == 0 || weapon_object.is_null() {
        return x4;
    }
    if STATE.thread_any.get() == 0 && !x4::gate::on_frame_thread() {
        STATE.elsewhere.fetch_add(1, Ordering::SeqCst);
        return x4;
    }
    let controller = load(weapon_object.offset(weapon::SHOOT_CONTROLLER));
    let vtable = if controller.is_null() { controller } else { load(controller) };
    if vtable == image::address(player_shoot_controller::global::VTABLE.rva) {
        STATE.own.fetch_add(1, Ordering::SeqCst);
        return x4; // X4's own flags
    }
    let ship_object = player_ship();
    if ship_object.is_null() {
        STATE.no_ship.fetch_add(1, Ordering::SeqCst);
        return x4;
    }
    let groups = if secondary { SECONDARY } else { PRIMARY };
    let id = weapon_object.offset(component::RUNTIME_ID.offset).read::<u64>();
    if !id.is_some_and(|id| listed(ship_object, groups, id)) {
        STATE.unlisted.fetch_add(1, Ordering::SeqCst);
        return x4;
    }
    STATE.answered[usize::from(secondary)].fetch_add(1, Ordering::SeqCst);
    let own = c_api::capture_slot();
    STATE.slots[if own <= PLAYER_SLOTS { own as usize } else { 0 }].fetch_add(1, Ordering::SeqCst);
    1
}

/// The primary test (X4 calls it through the trampoline): X4's test first, then the rule (C: hudw_primary).
pub fn primary(weapon_object: Address) -> u8 {
    let x4 = c_api::primary_test(weapon_object);
    resolve(weapon_object, false, x4)
}

/// The secondary test (C: hudw_secondary).
pub fn secondary(weapon_object: Address) -> u8 {
    let x4 = c_api::secondary_test(weapon_object);
    resolve(weapon_object, true, x4)
}

/// The refill behind the panel's reload percent: none (C: hudw_refill). X4 fills a clip whose time has come when
/// anybody asks and writes `now` into the gun; a picture's question comes on one PC alone. The percent is the same
/// without it, and pilot_fire's receipt fills every player's guns in one step on every PC.
pub fn refill(weapon_object: Address, now: f64) -> u8 {
    if STATE.installed.get() == 0 {
        return c_api::x4_refill(weapon_object, now);
    }
    STATE.refills.fetch_add(1, Ordering::SeqCst);
    0
}
