//! The seated slots' updates, run where X4 runs its own player's in the frame: after the canonical update
//! at the re-pointed update call, or at the re-pointed lookup just before it when X4's player has no
//! PlayerController. The state (the clocks, the counters, the two sites' installs) is C's (c_shared.h,
//! update_state.h: the status row, the hooks and the tests read it by name).
use core::ffi::c_void;

use x4::data::{component, destructible};
use x4::guard;
use x4::{Address, CText};

use super::c_api::{self, PslotSlot};
use super::construct::controller_has;
use super::types::PLAYER_SLOTS;
use super::{far_upkeep, scope, scope_store};

/// The hull pilot_death counts as zero (C's PDEATH_HULL_EPSILON: X4's own test for a hull at zero).
const HULL_ZERO: f64 = 1e-7;
/// pilot_death's registry lookup by a runtime ID: the object itself (its mode 4).
const FIND_OBJECT: u32 = 4;

/// The seat's ship (or a shipless passenger's room) died earlier in this frame (pilot_death armed): gone from
/// the registry, off-universe, hull at zero, or taken away by X4 with its hull whole (a script's order);
/// the next pass ends the seat or walk (C's pslot_ship_dying).
pub fn ship_dying(s: *const PslotSlot) -> bool {
    if c_api::death_armed() == 0 {
        return false;
    }
    let ship = c_api::record_ship(s);
    if ship.is_null() {
        if c_api::record_seated(s) == 0 || c_api::record_walking(s) == 0 {
            return false;
        }
        let at = c_api::record_at(s);
        return at.is_null()
            || at.offset(component::LIFECYCLE).read::<u8>() != Some(0)
            || at.offset(component::IN_UNIVERSE.offset).read::<u8>().is_none_or(|in_u| in_u == 0);
    }
    if c_api::death_find_set() == 0 || c_api::death_find(c_api::record_runtime(s), FIND_OBJECT) != ship {
        return true;
    }
    if ship.offset(component::LIFECYCLE).read::<u8>().is_some_and(|life| life != 0) {
        return true;
    }
    matches!(ship.offset(destructible::HULL).read::<f64>(), Some(hull) if hull.abs() < HULL_ZERO)
}

/// Every seated slot's update in its own scope, slots 2..N in order (C's pslot_update_slots); a scope that
/// does not open or close stops the slots (the async stop) and ends the round. Before them, sector loading on, the
/// Moves of the players whose body is not in the tree (player_timer).
pub fn update_slots(now: f64) {
    c_api::parked_moves();
    for k in 2..=PLAYER_SLOTS {
        let s = c_api::slot_record(k).cast_const();
        let controller = c_api::record_controller(s);
        // On foot or docked a slot has no PlayerController.
        if c_api::record_seated(s) == 0
            || c_api::record_walking(s) != 0
            || c_api::record_docked(s) != 0
            || controller.is_null()
        {
            continue;
        }
        if ship_dying(s) {
            continue; // the next pass ends the seat
        }
        // X4 ended the seat earlier in this frame (its controller deleted): the next pass sees to it.
        if controller_has(c_api::record_ship(s), 0, controller.as_c().cast_const().cast()) != 1 {
            c_api::update_orphans_add();
            continue;
        }
        if !scope::enter(k) {
            scope::async_fail(CText::of(c"update_scope"));
            return;
        }
        c_api::slot_updates_add(k);
        let mut left = false;
        // C's __try { update } __finally { leave }: the scope closes also when X4's update throws.
        guard::finally(
            || {
                far_upkeep::run_missing(k, controller, now);
                c_api::fn_update(controller, now);
            },
            || left = scope::leave(k),
        );
        if !left {
            scope::async_fail(CText::of(c"update_leave"));
            return;
        }
    }
}

/// The re-pointed update call: the canonical update, then every seated slot's in its scope, only on the frame
/// thread outside every scope (else the async stop) (C's pslot_update).
pub fn update(controller: Address, now: f64) {
    if scope_store::frame_thread() && c_api::scope_slot() == 0 {
        far_upkeep::run_missing(1, controller, now);
    }
    c_api::fn_update(controller, now);
    c_api::hook_now_set(now.to_bits());
    c_api::hook_calls_add();
    if !scope_store::frame_thread() || c_api::scope_slot() != 0 {
        scope::async_fail(CText::of(c"update_outside_frame"));
        return;
    }
    c_api::update_tick_set(c_api::issued());
    c_api::updates_add();
    update_slots(now);
}

/// The re-pointed lookup of X4's player's PlayerController: X4's answer; when it is none (on the frame
/// thread, outside every scope, with the frame's time), the slots' updates right there (C's pslot_lookup).
pub fn lookup(key: *mut c_void) -> *mut c_void {
    let controller = c_api::native_controller(Address::new(key.addr()));
    if controller.is_null() && scope_store::frame_thread() && c_api::scope_slot() == 0 {
        let mut now = 0.0;
        if c_api::native_time(&raw mut now) != 0 {
            c_api::update_tick_set(c_api::issued());
            c_api::lookup_empty_add();
            c_api::hook_now_set(now.to_bits());
            update_slots(now);
        }
    }
    controller.as_c().cast()
}
