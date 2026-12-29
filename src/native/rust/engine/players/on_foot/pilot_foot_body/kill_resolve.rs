//! X4's KillRecursive asks first (spare_on_kill, slot 641) whether to spare a component: a slot's player is
//! spared; a dying seat ship or cockpit room first takes its body off. Asked by the kill entry (kill_install.rs)
//! on any thread X4 kills on.
use x4::c::{c_int, flag};
use x4::{Address, Ordering};

use super::bodies_apply::disconnect_slot;
use super::c_api;
use super::rooms_apply::walk_home;
use super::state::STATE;
use super::types::{LAST_SLOT, slot_bit};

/// The kill entry's question (kill_install's shim calls it with X4's component in rcx): 1 spares it.
pub extern "C" fn spare_query(component: Address) -> c_int {
    flag(spare(component))
}

/// Whether X4 spares `component`; the bodies of a dying seat ship or room taken off first (pfbody_kill_query).
pub fn spare(component: Address) -> bool {
    if !component.is_null() && c_api::death_kill_guard(component) != 0 {
        return true;
    }
    let mask = STATE.mask.get();
    // A walking slot: another ship than its own that dies around it throws it out (asked for the ship itself, before
    // its rooms); the room it went to is being killed: its pointer home (no pose change: that room goes).
    let mut k = 2;
    while !component.is_null() && k <= LAST_SLOT {
        let room = c_api::slot_walk_room(k);
        if room == component {
            walk_home(k, false);
        } else if !room.is_null() {
            c_api::death_thrown_out(k, component);
        }
        k += 1;
    }
    if mask == 0 || component.is_null() {
        return false;
    }
    for k in 2..=LAST_SLOT {
        if mask & slot_bit(k) == 0 {
            continue;
        }
        if component == c_api::slot_player(k) {
            STATE.kill_spared.fetch_add(1, Ordering::SeqCst);
            return true;
        }
        if component != c_api::slot_ship(k) && component != c_api::slot_room(k) {
            continue;
        }
        if !STATE.failed.is_set() && c_api::slot_can_enter(k) != 0 {
            if disconnect_slot(k) {
                STATE.kill_off.fetch_add(1, Ordering::SeqCst);
            } else {
                // X4 kept the body: spared below, the next pass stops (185).
                c_api::async_fail(STATE.why.get());
            }
        }
    }
    false
}
