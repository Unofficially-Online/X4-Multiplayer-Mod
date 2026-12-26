//! Install and uninstall: the routers, the entry patches and the SPACE callback, in place inert and switched on
//! together at start-2 (MoveWorker), every piece back at stop+1 or on any stop.
use x4::Address;
use x4::c::{flag, is};

use super::c_api::*;
use super::types::{PATCH_COUNT, ROUTED_SLOTS};
use super::{pins_verify, read_input, read_ship, stock};

/// pnat_uninstall: the live flag and the routed controller first, then every piece back; pnat_restored when all
/// went back.
pub fn uninstall() {
    set_live(0);
    set_route_controller(Address::NULL);
    let mut ok = true;
    if !vector_entry().is_null() {
        // found again by value: the vector may have grown
        let (found, entry) = find_own_space(input());
        if found == 1 && swap_space_out(entry) {
            set_vector_entry(Address::NULL);
        } else {
            ok = false;
        }
    }
    for i in (0..PATCH_COUNT as u32).rev() {
        if is(patch_installed(i)) {
            if is(patch_swap_out(i)) {
                set_patch_installed(i, 0);
            } else {
                ok = false;
            }
        }
    }
    for i in 0..ROUTED_SLOTS {
        if is(router_installed(i)) {
            if is(swap_router_out(i)) {
                set_router_installed(i, 0);
            } else {
                ok = false;
            }
        }
    }
    stock_fly_stop(); // X4's flight options are this PC's own again
    if !is(aim_uninstall()) {
        ok = false;
    }
    if !is(view_uninstall()) {
        ok = false;
    }
    foot_uninstall();
    if !is(foot_restored()) {
        ok = false;
    }
    if !is(reload_hold_uninstall()) {
        ok = false; // before X4 runs on: a held UI reload is X4's in its next frame
    }
    set_installed(flag(!ok));
    set_restored(flag(ok));
}

/// What the install needs found first: the ship and the input object; None refuses (pnat_install_on's guard).
fn found(controller: Address, post_ship: Address) -> Option<(Address, Address)> {
    if is(installed()) || (base() == image_base() && !pins_verify::native_pins()) {
        return None;
    }
    let ship = if !post_ship.is_null() {
        if !controller.is_null() || !stock() {
            return None;
        }
        post_ship
    } else {
        if controller.is_null() {
            return None;
        }
        read_ship(controller)?
    };
    if ship.is_null() {
        return None;
    }
    let input = read_input()?;
    if input.is_null() || find_x4_space_entry(input) != 1 || count_own_space(input) != 0 {
        return None;
    }
    Some((ship, input))
}

/// A shipless start's install (stock mode, no PlayerController, no ship): the input object only; pnat_ship stays
/// NULL, as after slot 1's ship was lost while it walked.
fn found_shipless() -> Option<(Address, Address)> {
    if is(installed()) || (base() == image_base() && !pins_verify::native_pins()) || !stock() {
        return None;
    }
    let input = read_input()?;
    if input.is_null() || find_x4_space_entry(input) != 1 || count_own_space(input) != 0 {
        return None;
    }
    Some((Address::NULL, input))
}

/// pnat_install_on: every piece inert, then switched on together; post_ship: slot 1 at a secondary post of that
/// ship (stock mode only, no PlayerController). True live.
pub fn install_on(controller: Address, post_ship: Address) -> bool {
    install_found(controller, found(controller, post_ship))
}

/// install_on for a shipless start (Post::Shipless): no controller, no ship.
pub fn install_shipless() -> bool {
    install_found(Address::NULL, found_shipless())
}

/// What install_on and install_shipless share: installs on the found ship and input; false without them.
fn install_found(controller: Address, found: Option<(Address, Address)>) -> bool {
    let Some((ship, input)) = found else {
        set_vector_entry(Address::NULL);
        return false;
    };
    let vector_entry = vector_entry();
    set_vector_entry(Address::NULL);
    set_installed(1);
    set_restored(0);
    set_cursor_resume();
    let mut i = 0;
    while is(routers_used()) && i < ROUTED_SLOTS {
        aim_router(i);
        if !is(swap_router_in(i)) {
            uninstall();
            return false;
        }
        set_router_installed(i, 1);
        i += 1;
    }
    for i in 0..PATCH_COUNT as u32 {
        if !is(patch_used(i)) {
            continue;
        }
        patch_take_original(i);
        if is(patch_not_expected(i)) {
            uninstall();
            return false;
        }
        patch_aim(i);
        if !is(patch_swap_in(i)) {
            uninstall();
            return false;
        }
        set_patch_installed(i, 1);
    }
    if !swap_space_in(vector_entry) {
        uninstall();
        return false;
    }
    set_vector_entry(vector_entry);
    set_controller(controller);
    set_ship(ship);
    set_input(input);
    clear_requests();
    clear_inputs();
    if !stock() {
        set_route_controller(controller);
    }
    set_live(1);
    true
}

/// pnat_patch_used(i): stock mode leaves X4's authority predicate as it is unless slots 2..N fly (the patch then
/// answers their controllers from their snapshots); every other patch is used in both modes.
pub fn uses_patch(i: u32) -> bool {
    !stock() || !is(patch_is_authority(i)) || stock_slot_mask() & !1 != 0
}

/// pnat_routers_used: the vtable routers are 'native' mode's only.
pub fn uses_routers() -> bool {
    !stock()
}
