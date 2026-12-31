//! The undock key on foot: X4's TeleportTo for slot k's player to its own ship docked under the container it
//! stands in.
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, data, image};

use super::c_api;
use super::fail;
use super::state::STATE;
use super::types::TREE_DEPTH;
use crate::perf::sector_owner::key_aboard;

/// The first container from a component up, the component itself included: X4's IsClass on each, a fault or an
/// unreadable link ends with NULL (ptele_container).
fn find_container(start: Address) -> Address {
    let mut component = start;
    for _ in 0..TREE_DEPTH {
        let Some(object) = component.component() else { break };
        let answer = guard::catch(Filter::AccessViolation, || {
            object.is_class_live(data::class_id::proposed::CONTAINER as i32)
        });
        match answer {
            Ok(Some(true)) => return component,
            Ok(Some(false)) => {}
            Ok(None) | Err(_) => return Address::NULL,
        }
        match component.offset(data::component::PARENT.offset).read::<Address>() {
            Some(parent) => component = parent,
            None => return Address::NULL,
        }
    }
    Address::NULL
}

/// `component` is `above` or hangs under it within the walk's depth (ptele_below).
fn is_below(start: Address, above: Address) -> bool {
    let mut component = start;
    for _ in 0..TREE_DEPTH {
        if component.is_null() {
            break;
        }
        if component == above {
            return true;
        }
        match component.offset(data::component::PARENT.offset).read::<Address>() {
            Some(parent) => component = parent,
            None => return false,
        }
    }
    false
}

/// Nothing to do for the key: unarmed, X4's functions missing, the slot not walking, or no game time (C's first
/// condition, in its order); X4's game time into `now`.
fn key_idle(slot: u32, now: &mut f64) -> bool {
    STATE.armed.get() == 0
        || STATE.installed.get() == 0
        || c_api::failed() != 0
        || !c_api::teleport_to_set()
        || !c_api::may_set()
        || c_api::slot_seated(slot) == 0
        || c_api::slot_walking(slot) == 0
        || c_api::slot_player(slot).is_null()
        || c_api::slot_dead(slot) != 0
        || c_api::time_set() == 0
        || c_api::time_now(now) == 0
}

/// A conversation blocks `slot` from teleporting (another player's owned conversation does not).
fn conversation_busy(slot: u32) -> bool {
    c_api::blocks_stand(slot) != 0
}

/// X4's may-teleport and, on its yes, the UI's notice (client k's own UI only) and TeleportTo, inside C's one
/// guard; X4's answer (ptele_undock_key's __try block). In a sector one PC works out the TeleportTo waits for the word of
/// the slot's own PC (`key_aboard`).
fn teleport_home(slot: u32, ship: Address, now: f64) -> i32 {
    let player = c_api::slot_player(slot);
    let may = c_api::call_may(player, ship);
    if may == 1 {
        let capture = c_api::capture_slot();
        if (if capture != 0 { capture } else { 1 }) == slot && c_api::notice_set() {
            let base = c_api::image_base();
            let owner =
                image::address_in(base, data::input::global::FEEDBACK_MANAGER.rva).load_plain::<Address>();
            let empty = image::address_in(base, data::string::global::EMPTY_STRING.rva);
            c_api::call_notice(
                owner,
                data::input::proposed::ACTION_UNDOCK,
                data::ui::proposed::INPUT_FEEDBACK_STATE_UNDOCK,
                data::ui::proposed::ACTION_NOTICE_KIND,
                empty,
            );
        }
        let player = c_api::slot_player(slot);
        if key_aboard::is_now(slot, player, ship) {
            c_api::call_teleport_to(player, ship, now);
        }
    }
    may
}

/// Only the capturing guest can request a picker on this client.
fn local_guest(slot: u32, capture: u32) -> bool {
    slot >= 2 && slot as usize <= c_api::PLAYER_SLOTS && slot == capture
}

/// Accept the same or following tick, including across unsigned wrap.
fn current_request(tick: u64, now: u64) -> bool {
    now.wrapping_sub(tick) <= 1
}

/// A replayed key can ask only its own client for a menu.
pub fn picker_request(slot: u32) {
    if local_guest(slot, c_api::capture_slot()) {
        STATE.picker_slot.set(slot);
        STATE.picker_tick.set(c_api::issued());
    }
}

/// Consume once, even when the player has since sat down or changed slots.
pub fn picker_take() -> bool {
    let slot = STATE.picker_slot.get();
    STATE.picker_slot.set(0);
    slot != 0
        && slot == c_api::capture_slot()
        && STATE.armed.get() != 0
        && c_api::failed() == 0
        && c_api::slot_walking(slot) != 0
        && current_request(STATE.picker_tick.get(), c_api::issued())
}

/// Slot `slot`'s UNDOCK on foot, from its replayed record (pilot_death's home key, in the slot's scope or none):
/// always true (the key is this module's) (ptele_undock_key).
pub fn undock_key(slot: u32) -> bool {
    let mut now = 0f64;
    STATE.counts.keys.fetch_add(1, Ordering::SeqCst);
    if key_idle(slot, &mut now) {
        STATE.counts.keys_none.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    if conversation_busy(slot) {
        STATE.counts.keys_busy.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    let container = find_container(c_api::slot_at(slot));
    let ship = c_api::slot_ship(slot);
    if container.is_null() || ship.is_null() || !is_below(ship, container) {
        if !container.is_null() {
            picker_request(slot);
        }
        STATE.counts.keys_none.fetch_add(1, Ordering::SeqCst);
        return true; // X4: nothing
    }
    let own = c_api::scope_slot() == slot;
    if !own && (c_api::scope_slot() != 0 || c_api::slot_enter(slot) == 0) {
        STATE.counts.keys_refused.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    let answer = guard::catch(Filter::AccessViolation, || teleport_home(slot, ship, now));
    if !own && c_api::slot_leave(slot) == 0 {
        fail(c_api::leave_named(CText::of(c"undock_leave")));
    }
    let Ok(may) = answer else {
        fail(CText::of(c"undock_fault"));
        return true;
    };
    let counter = if may == 1 { &STATE.counts.keys_moved } else { &STATE.counts.keys_refused };
    counter.fetch_add(1, Ordering::SeqCst);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check the guest identity and one-tick expiry across a tick counter wrap.
    #[test]
    fn picker_is_guest_local_and_lasts_one_tick() {
        assert!(local_guest(2, 2) && local_guest(8, 8));
        assert!(!local_guest(1, 1) && !local_guest(9, 9) && !local_guest(2, 3));
        assert!(current_request(42, 42) && current_request(42, 43));
        assert!(!current_request(42, 44) && !current_request(42, 41));
        assert!(current_request(u64::MAX, 0));
    }
}
