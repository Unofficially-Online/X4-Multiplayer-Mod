//! Every piece in place, and the check of a live pass: the invariants the pieces rely on (frame thread).
use x4::c::{c_int, is};
use x4::{Address, CText, image};

use super::c_api::{self, *};
use super::changed_write::fail_changed;
use super::types::{
    AUTOPILOT, CONTEXTS_REQUESTED, DEACTIVATIONS, FLIGHT, HIGHWAY, PATCH_COUNT, ROUTED_SLOTS, STOP_IN_MENU,
};
use super::{fail, load_byte, read_input, read_ship, stock};
use crate::perf::sector_owner::{self, compared};

/// pnat_intact: the routers, the entry patches and our SPACE entry in place (found again: the vector may grow).
pub fn intact() -> bool {
    let mut i = 0;
    while is(routers_used()) && i < ROUTED_SLOTS {
        if !is(router_installed(i)) || is(router_moved(i)) {
            return false;
        }
        i += 1;
    }
    for i in 0..PATCH_COUNT as u32 {
        if is(patch_used(i)) && (!is(patch_installed(i)) || is(patch_moved(i))) {
            return false;
        }
    }
    let (found, entry) = find_own_space(c_api::input());
    if found != 1 || count_x4_space(c_api::input()) != 0 {
        return false;
    }
    set_vector_entry(entry);
    true
}

/// The input object is still the one held (C's `read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) && input ==
/// pnat_input`).
fn input_held() -> bool {
    read_input() == Some(c_api::input())
}

/// The controller and its ship are still the ones held.
fn controller_held(controller: Address) -> bool {
    !controller.is_null() && controller == c_api::controller() && read_ship(controller) == Some(c_api::ship())
}

/// True when `pfoot_check` just deterministically adopted a new same-ship `PlayerController`
/// (e.g. `PFOOT_DOCKED -> PFOOT_SEATED` on bare `UndockPlayerShip(false)` after docked NPC talk).
fn adopted_same_ship_controller(
    foot: i32,
    controller: Address,
    prev_controller: Address,
    current_controller: Address,
) -> bool {
    foot == 0 && !controller.is_null() && controller != prev_controller && current_controller == controller
}

/// True in another ship's chair (`foot` 2) while the replayed flight control is still on and X4's byte is off:
/// the map's Teleport takes slot 1 out of a chair without a SPACE edge, and `TakeControl` clears X4's byte in the
/// next chair only.
fn flight_left_on(foot: i32, seen: u32, replayed: u32) -> bool {
    foot == 2 && replayed != 0 && seen == 0
}

/// Whether slot 1's new controls keep the flight control that was replayed last. In the same ship's chair: where one PC
/// alone moves slot 1 in this step. In another ship's (`foot` 2): wherever the sectors are shared, one answer for the
/// whole session, for the other PCs give slot 1 that chair some steps later, maybe behind a change of the
/// sector's owner.
fn keeps_flight(foot: i32, are_shared: impl FnOnce() -> bool, is_apart: impl FnOnce() -> bool) -> bool {
    if foot == 2 { are_shared() } else { is_apart() }
}

/// Stock mode's part of a live pass: slot 1 on foot, the replayed flight control, the held objects.
fn check_stock(controller: Address, controls: &Controls) -> bool {
    // A dead slot 1 has neither flight control nor its controller (players/slots/pilot_death.h).
    let dead = is(slot_dead(0));
    if is(foot_armed()) && !dead {
        let prev_controller = c_api::controller();
        let foot = foot_check(controller);
        if foot < 0 {
            return fail(foot_why());
        }
        if foot == 2 && !is(vehicle_adopt(issued(), controller)) {
            return fail(vehicle_why()); // another vehicle: slot 1's ship now
        }
        if foot == 1 {
            if !input_held() {
                return fail_changed(controller, i32::from(dead), 1);
            }
            return true;
        }
        // Deterministic same-ship new PlayerController adoption (e.g. bare UndockPlayerShip(false) after
        // docked NPC conversation close): TakeControl -> ResetBank zeroes *PNAT_U8(PNAT_FLIGHT) on every
        // client identically without firing a SPACE callback when SPACE is already registered. Reconcile
        // flight control to 0 identically across all peers (as pveh_adopt does across ships) and re-edge
        // SPACE on Client 1 when local controls remain active. Not where one PC alone moves slot 1, for the others
        // adopt it later: pilot_stock/c_kept_space.h pstk_adopts. The same where another ship's chair finds the
        // replayed flight control still on.
        if adopted_same_ship_controller(foot, controller, prev_controller, c_api::controller())
            || flight_left_on(foot, flight_seen(), stock_flight())
        {
            let keeps = keeps_flight(foot, sector_owner::owners_change, || compared::is_apart(1));
            stock_adopts(c_int::from(keeps));
            set_flight_seen(u32::from(load_byte(&FLIGHT)));
            stock_reedge_space();
        }
    }
    if !dead && flight_seen() != stock_flight() && !is(foot_flight_grace(issued())) {
        return fail(CText::of(c"stock_flight_drift"));
    }
    if (!dead && !controller_held(controller)) || !input_held() {
        return fail_changed(controller, i32::from(dead), 0);
    }
    set_stop_in_menu(u32::from(load_byte(&STOP_IN_MENU)));
    if controls.held_by_ui() {
        count_ui_pass();
    }
    true
}

/// pnat_check: one live pass (start-1 .. stop): every invariant the pieces rely on; false failed.
pub fn check(controller: Address, controls: Controls) -> bool {
    count_pass();
    let failed_stage = fail_stage();
    if !failed_stage.is_null() {
        return fail(failed_stage);
    }
    if !intact() {
        return fail(CText::of(c"native_patch_lost"));
    }
    set_flight_seen(u32::from(load_byte(&FLIGHT)));
    if stock() {
        return check_stock(controller, &controls);
    }
    if flight_seen() != 0 {
        return fail(CText::of(c"native_flight_control"));
    }
    if image::load_value_in::<u64>(base(), &AUTOPILOT) != 0 {
        return fail(CText::of(c"native_autopilot"));
    }
    if load_byte(&HIGHWAY) != 0 {
        return fail(CText::of(c"native_highway"));
    }
    if !controller_held(controller) || !input_held() {
        return fail(CText::of(c"native_controller_changed"));
    }
    let natural = authority_stock(controller);
    set_natural(u32::from(natural));
    if natural == 0 {
        return fail(CText::of(c"native_authority"));
    }
    let assist = assist_of(controller);
    set_assist(u32::from(assist));
    if assist == 0 {
        return fail(CText::of(c"native_assist_off"));
    }
    if !is(player_quiet()) {
        return fail(CText::of(c"native_player_activity"));
    }
    set_stop_in_menu(u32::from(load_byte(&STOP_IN_MENU))); // local throttle only: reported, not a stop
    if controls.held_by_ui() {
        count_ui_pass();
    }
    true
}

/// pnat_ui_hold: a menu, the map or another view holds controls on this client.
pub fn ui_hold() -> bool {
    if is(controls_owned()) {
        return is(controls_ui_hold());
    }
    let base = base();
    let Some(count) = image::address_in(base, DEACTIVATIONS.rva).read::<u32>() else {
        return true;
    };
    let Some(requested) = image::address_in(base, CONTEXTS_REQUESTED.rva).read::<u8>() else {
        return true;
    };
    count != 0 || requested == 0
}

#[cfg(test)]
mod tests {
    use super::{Address, adopted_same_ship_controller, flight_left_on, keeps_flight};

    #[test]
    fn another_ships_chair_asks_the_session_and_not_the_step() {
        for step in [false, true] {
            assert!(keeps_flight(2, || true, || step) && !keeps_flight(2, || false, || step));
            assert_eq!(keeps_flight(0, || !step, || step), step);
        }
    }

    #[test]
    fn follows_x4_only_in_another_ships_chair_with_flight_control_left_on() {
        assert!(flight_left_on(2, 0, 1));
        assert!(!flight_left_on(2, 1, 1) && !flight_left_on(2, 0, 0) && !flight_left_on(2, 1, 0));
        // The same ship, walking or a failed check: a drift there still stops.
        assert!(!flight_left_on(0, 0, 1) && !flight_left_on(1, 0, 1) && !flight_left_on(-1, 0, 1));
    }

    #[test]
    fn reconciles_only_on_same_ship_new_controller_adoption() {
        let old_ctl = Address::new(0x1000);
        let new_ctl = Address::new(0x2000);
        // Docked/walking -> seated on same ship with a new PlayerController.
        assert!(adopted_same_ship_controller(0, new_ctl, Address::NULL, new_ctl));
        assert!(adopted_same_ship_controller(0, new_ctl, old_ctl, new_ctl));
        // Steady state: controller unchanged -> must NOT suppress stock_flight_drift.
        assert!(!adopted_same_ship_controller(0, old_ctl, old_ctl, old_ctl));
        // Walking / cross-ship / null / unadopted -> must NOT reconcile here.
        assert!(!adopted_same_ship_controller(1, new_ctl, Address::NULL, new_ctl));
        assert!(!adopted_same_ship_controller(2, new_ctl, Address::NULL, new_ctl));
        assert!(!adopted_same_ship_controller(0, Address::NULL, Address::NULL, Address::NULL));
        assert!(!adopted_same_ship_controller(0, new_ctl, Address::NULL, old_ctl));
    }
}
