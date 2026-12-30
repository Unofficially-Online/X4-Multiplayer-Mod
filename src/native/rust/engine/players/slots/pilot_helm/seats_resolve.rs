//! The three moments in a slot's scope: a seat at the controls just made, a sit-down due, a stand-up. Each finds
//! the NPC as X4 does (inside an access-violation guard) and queues its signal for the flush.
use core::ffi::c_int;

use x4::guard::{Filter, catch};
use x4::{Address, CText, Ordering};

use super::signals_write::queue;
use super::state::STATE;
use super::types::{Seat, Signal};
use super::{c_api, fail, npcs_find, slot_served};
use x4::data;

/// Whether slot `slot`'s scope is the open one and its ship is there (else the caller fails with helm_scope).
fn scope_open(slot: u32) -> bool {
    c_api::scope_slot() == slot && !c_api::slot_ship(slot).is_null()
}

/// In slot `slot`'s scope, a seat at the controls just made: the NPC in the seat, else an aipilot at work,
/// leaves (phelm_seat).
pub fn seat(slot: u32) {
    if !slot_served(slot) {
        return;
    }
    let helm = &STATE.slots[slot as usize];
    if STATE.hold.is_set() {
        helm.held.fetch_add(1, Ordering::SeqCst);
        return;
    }
    if c_api::board() != 0 {
        return; // the board's seat: on foot at once, never at the controls (pilot_teleport)
    }
    if !scope_open(slot) {
        fail(CText::of(c"helm_scope"));
        return;
    }
    let found = catch(Filter::AccessViolation, || {
        let npc = npcs_find::in_seat(c_api::slot_ship(slot), c_api::slot_room(slot));
        if npc.is_null() { npcs_find::at_work(c_api::slot_ship(slot)) } else { npc }
    });
    let Ok(npc) = found else {
        fail(CText::of(c"helm_fault"));
        return;
    };
    if npc.is_null() {
        helm.kept.fetch_add(1, Ordering::SeqCst);
        return;
    }
    queue(slot, npc, Signal::LEAVE);
}

/// The pilot's seat of `ship` in this PC's world now, as X4's click would find it; unknown when unarmed or
/// unreadable. Reads only (phelm_ask).
pub fn ask(ship: Address, room: Address) -> Seat {
    if c_api::armed() == 0 || ship.is_null() {
        return Seat::UNKNOWN;
    }
    catch(Filter::AccessViolation, || {
        if npcs_find::in_seat(ship, room).is_null() {
            Seat::FREE
        } else if npcs_find::click_refused(ship) {
            Seat::REFUSES
        } else {
            Seat::TAKEN
        }
    })
    .unwrap_or(Seat::UNKNOWN)
}

/// In slot `slot`'s scope, a sit-down due: true sit down now, false stay on foot (X4's click refuses) (phelm_sit).
/// An NPC in the seat is told to leave and the player sits in the same step, as at X4's own seat after a teleport;
/// X4's click would only send it away and leave the seat to a second click. With sector loading on the ship's NPC walks on each PC by itself, so two PCs can have
/// it in its seat and on its way: `told` is then the seat as the PC of the player who clicked had it, and every PC
/// goes by that; an NPC still there on another PC is told to leave, as at a seat just made. Unknown: this PC's own
/// world, the same on every PC with sector loading off.
pub fn sit(slot: u32, told: Seat) -> bool {
    if !slot_served(slot) {
        return true;
    }
    let helm = &STATE.slots[slot as usize];
    if !scope_open(slot) {
        return fail(CText::of(c"helm_scope"));
    }
    // This PC's seat, and who leaves it: the NPC in the seat, else an aipilot entity at work (NULL none).
    let found = catch(Filter::AccessViolation, || {
        let ship = c_api::slot_ship(slot);
        let npc = npcs_find::in_seat(ship, c_api::slot_room(slot));
        if npc.is_null() {
            (Seat::FREE, npcs_find::at_work(ship))
        } else if npcs_find::click_refused(ship) {
            (Seat::REFUSES, npc)
        } else {
            (Seat::TAKEN, npc)
        }
    });
    let Ok((here, leaves)) = found else {
        return fail(CText::of(c"helm_fault"));
    };
    let seat = if told == Seat::UNKNOWN { here } else { told };
    if told != Seat::UNKNOWN {
        STATE.told.fetch_add(1, Ordering::SeqCst);
        if told != here {
            STATE.apart.fetch_add(1, Ordering::SeqCst);
        }
    }
    if seat == Seat::REFUSES {
        helm.refused.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    if !leaves.is_null() {
        queue(slot, leaves, Signal::LEAVE);
    }
    if seat == Seat::TAKEN {
        helm.first.fetch_add(1, Ordering::SeqCst);
    } else if leaves.is_null() {
        helm.kept.fetch_add(1, Ordering::SeqCst);
    }
    true
}

/// Whether the player of slot `slot` holds X4's pilot control position (false when either is unreadable or the
/// game's pilot position is 0).
fn at_pilot_position(slot: u32) -> bool {
    let Some(position) = c_api::slot_player(slot).offset(data::player::CONTROL_POSITION).read::<i32>() else {
        return false;
    };
    let pilot_at =
        x4::image::address_in(c_api::image_base(), data::player::global::CONTROL_POSITION_PILOT.rva);
    let Some(pilot) = pilot_at.read::<i32>() else { return false };
    pilot != 0 && position == pilot
}

/// In slot `slot`'s scope, a stand-up from its seat: X4's return signal to the ship's aipilot entity when the
/// slot held the pilot position (phelm_stand).
pub fn stand(slot: u32) {
    if !slot_served(slot) {
        return;
    }
    if !scope_open(slot) || c_api::slot_player(slot).is_null() {
        fail(CText::of(c"helm_scope"));
        return;
    }
    if !at_pilot_position(slot) {
        return;
    }
    let found = catch(Filter::AccessViolation, || {
        let mut npc = Address::NULL;
        if npcs_find::is_class(c_api::slot_ship(slot), data::class_id::proposed::SHIP as c_int) {
            c_api::aipilot(c_api::slot_ship(slot), &mut npc);
        }
        npc
    });
    let Ok(npc) = found else {
        fail(CText::of(c"helm_fault"));
        return;
    };
    if !npc.is_null() {
        queue(slot, npc, Signal::RETURN);
    }
}
