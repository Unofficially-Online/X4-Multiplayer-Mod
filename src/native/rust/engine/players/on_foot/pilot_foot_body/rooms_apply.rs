//! A walking slot's controller step and its room: the Player's room handler is wrapped, so a walking, parked
//! slot's player changes rooms by its upward pointer and X4's own rebase of its controller.
//! Limits: room notices to the rooms and other ancestors are not posted; a room change with an offset is dropped
//! for a slot's player; the Universe's set at +0x240 is not asked.
use x4::data::{class_id, component, first_person_controller, player};
use x4::guard::{Filter, catch};
use x4::{Address, CText, Ordering, image};

use super::c_api;
use super::state::STATE;
use super::types::{LAST_SLOT, slot_bit};

/// The entry in `object`'s vtable at `offset`, read as C reads it (vtable pointer and entry by read_local).
fn vtable_entry(object: Address, offset: usize) -> Option<Address> {
    let vtable = object.read::<usize>().filter(|&vtable| vtable != 0).map(Address::new)?;
    vtable.offset(offset).read::<usize>().map(Address::new)
}

/// X4's own rebase on a walking slot's controller: its pose from one parent's frame into another's; true when it
/// ran without a fault (pfbody_rebase_call).
fn rebase_call(controller: Address, from: Address, to: Address) -> bool {
    let Some(rebase) = c_api::rebase_entry() else { return false };
    if controller.is_null() {
        return false;
    }
    if vtable_entry(controller, first_person_controller::slot::REBASE.offset()) != Some(rebase) {
        return false;
    }
    catch(Filter::AccessViolation, || c_api::rebase(controller, from, to)).is_ok()
}

/// The runtime ID of the nearest component of class `class` at or above `c`, by X4's own IsClass (slot 573);
/// 0 none (pfbody_up_id).
pub fn up_id(c: Address, class: i32) -> u64 {
    let mut c = c;
    let mut depth = 0;
    while !c.is_null() && depth < 32 {
        let Some(object) = c.component() else { return 0 };
        let is = match catch(Filter::AccessViolation, || object.is_class_live(class)) {
            Ok(Some(is)) => is,
            Ok(None) | Err(_) => return 0,
        };
        if is {
            return c.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
        }
        let Some(parent) = c.offset(component::PARENT.offset).read::<usize>() else { return 0 };
        c = Address::new(parent);
        depth += 1;
    }
    0
}

/// What MD hears of a slot's room change, as X4's own ConnectTo posts it: the object above the room, then the
/// room, posted on P_k by the death module's poster (pfbody_room_notice).
pub fn room_notice(k: u32, old: Address, room: Address) {
    let mut now = 0.0;
    if c_api::events_on() == 0 || old.is_null() || room.is_null() || c_api::time_now(&mut now) == 0 {
        return;
    }
    let object = class_id::proposed::OBJECT as i32;
    let rooms = class_id::proposed::ROOM as i32;
    c_api::post_object(c_api::slot_player(k), up_id(old, object), up_id(room, object), now);
    c_api::post_room(c_api::slot_player(k), up_id(old, rooms), up_id(room, rooms), now);
    STATE.room_notices.fetch_add(1, Ordering::SeqCst);
}

/// Whether a room can be walked into: alive and in the universe.
fn room_open(room: Address) -> bool {
    room.offset(component::LIFECYCLE).read::<u8>().is_some_and(|life| life == 0)
        && room.offset(component::IN_UNIVERSE.offset).read::<u8>().is_some_and(|byte| byte != 0)
}

/// A walking, parked slot's player into another room: true moved (or there already), false held
/// (pfbody_walk_to).
pub fn walk_to(k: u32, room: Address) -> bool {
    let controller = c_api::walking_controller(k);
    if c_api::rebase_entry().is_none()
        || controller.is_null()
        || c_api::slot_walking(k) == 0
        || STATE.mask.get() & slot_bit(k) != 0
        || c_api::slot_dead(k) != 0
        || c_api::slot_ship_dying(k) != 0
    {
        return false;
    }
    let player = c_api::slot_player(k);
    let old = match player.offset(component::PARENT.offset).read::<usize>().map(Address::new) {
        Some(old) if !old.is_null() && old == c_api::slot_at(k) => old,
        _ => return false,
    };
    if room == old {
        return true;
    }
    if !room_open(room) {
        return false; // dying, or out of the world
    }
    let own = c_api::scope_slot() == k;
    if !own && (c_api::scope_slot() != 0 || c_api::slot_enter(k) == 0) {
        return false; // X4 asks again next frame
    }
    c_api::slot_player(k).offset(component::PARENT.offset).store_plain(room.value());
    let walk_room = if room == c_api::slot_room(k) { Address::NULL } else { room };
    c_api::set_slot_walk_room(k, walk_room);
    let rebased = rebase_call(controller, old, room);
    if !own && c_api::slot_leave(k) == 0 {
        c_api::slot_async(CText::of(c"room_leave"));
    }
    if !rebased {
        c_api::slot_async(CText::of(c"room_rebase"));
    } else {
        room_notice(k, old, room);
    }
    STATE.rooms_moved.fetch_add(1, Ordering::SeqCst);
    true
}

/// Before a sit-down, and from the kill guard (`rebase` false: the room is being killed): a slot standing in
/// another room is under its seat's room again (pfbody_walk_home).
pub fn walk_home(k: u32, rebase: bool) {
    if !(2..=LAST_SLOT).contains(&k) || c_api::slot_walk_room(k).is_null() || c_api::slot_player(k).is_null()
    {
        return;
    }
    let old = c_api::slot_walk_room(k);
    c_api::slot_player(k).offset(component::PARENT.offset).store_plain(c_api::slot_room(k).value());
    c_api::set_slot_walk_room(k, Address::NULL);
    if rebase && !c_api::slot_room(k).is_null() {
        let _ = rebase_call(c_api::walking_controller(k), old, c_api::slot_room(k));
        room_notice(k, old, c_api::slot_room(k));
    }
    STATE.rooms_home.fetch_add(1, Ordering::SeqCst);
}

/// Whether `object` holds X4's pilot position (pfbody_at_controls).
fn at_controls(object: Address) -> bool {
    let position = object.offset(player::CONTROL_POSITION).read::<i32>();
    let pilot_at = image::address_in(c_api::image_base(), player::global::CONTROL_POSITION_PILOT.rva);
    let pilot = pilot_at.read::<i32>().filter(|&pilot| pilot != 0);
    pilot.is_some() && position == pilot
}

/// The Player's room handler (entity slot 24): a seated slot's player is moved here or held; any other object
/// goes to X4's own handler (pfbody_room).
/// X4's player at the controls stays when a transporter would take them along (a change with an offset): whoever
/// took the seat from afar is still where they stood, and the ship's pilot on his way out took them with him.
pub fn room(object: Address, target: Address, time: f64, room: Address, extra: Address, a: u8, b: u8) {
    let mut k = 2;
    while !object.is_null() && k <= LAST_SLOT {
        if c_api::slot_player(k) == object && c_api::slot_seated(k) != 0 {
            if !room.is_null()
                && let Some(id) = room.offset(component::RUNTIME_ID.offset).read::<u64>()
            {
                STATE.room_asked.set(id);
            }
            if target == object && !room.is_null() && extra.is_null() {
                let held = object
                    .offset(component::PARENT.offset)
                    .read::<Address>()
                    .is_some_and(|old| c_api::lift_hold(k, old, room) != 0);
                if !held && walk_to(k, room) {
                    return;
                }
            }
            STATE.rooms_held.fetch_add(1, Ordering::SeqCst);
            return;
        }
        k += 1;
    }
    if !object.is_null() && target == object && !room.is_null() && !extra.is_null() && at_controls(object) {
        STATE.rooms_sat.fetch_add(1, Ordering::SeqCst);
        return;
    }
    STATE.rooms_passed.fetch_add(1, Ordering::SeqCst);
    c_api::room_handler(object, target, time, room, extra, a, b);
}

/// Before a parked walking slot's Move: its controller's step in its scope with the thread's game time, as X4's
/// per-object driver does; the step posts the room changes (pfbody_move_drive).
pub fn drive(object: Address, now: f64) {
    if !STATE.room_installed.is_set() || c_api::scope_slot() != 0 {
        return;
    }
    let mut k = 2;
    while !object.is_null() && k <= LAST_SLOT {
        if c_api::slot_player(k) == object {
            drive_slot(k, object, now);
            return;
        }
        k += 1;
    }
}

/// The step of slot k's walking controller, in its scope, when its vtable still holds X4's step.
fn drive_slot(k: u32, object: Address, now: f64) {
    let controller = c_api::walking_controller(k);
    if c_api::slot_seated(k) == 0 || controller.is_null() {
        return;
    }
    c_api::lift_before(k);
    let step = x4::image::address(first_person_controller::proposed::function::STEP.rva);
    let entry = vtable_entry(controller, first_person_controller::slot::STEP.offset());
    if entry != Some(step) || c_api::slot_enter(k) == 0 {
        STATE.drive_skips.fetch_add(1, Ordering::SeqCst);
        return;
    }
    if let Some(level) = object.offset(component::ATTENTION.offset).read::<i32>() {
        STATE.drive_attention.set(level);
    }
    let fault = catch(Filter::AccessViolation, || c_api::step(step, controller, now)).is_err();
    if c_api::slot_leave(k) == 0 {
        c_api::slot_async(CText::of(c"drive_leave"));
    }
    if fault {
        c_api::slot_async(CText::of(c"drive_fault"));
    } else {
        ground_note(k, controller);
    }
    c_api::lift_after(k, controller);
    STATE.drives.fetch_add(1, Ordering::SeqCst);
}

/// Missing rooms are mismatches, including a missing room on both sides.
fn same_room(room: u64, held: u64) -> bool {
    room != 0 && room == held
}

/// Inspect the floor after a successful controller step without moving the player.
pub fn ground_note(k: u32, fpc: Address) {
    if !(2..=LAST_SLOT).contains(&k) || fpc.is_null() {
        return;
    }
    let Some(floor) = fpc.offset(first_person_controller::FLOOR).read::<usize>().map(Address::new) else {
        return;
    };
    let player = c_api::slot_player(k);
    if player.is_null() {
        return;
    }
    let Some(held) = player.offset(component::PARENT.offset).read::<usize>().map(Address::new) else {
        return;
    };
    if floor.is_null() {
        c_api::ground_none(k);
        return;
    }
    if floor != c_api::ground_floor(k) || held != c_api::ground_held(k) {
        let room = up_id(floor, class_id::proposed::ROOM as i32);
        let mine = up_id(held, class_id::proposed::ROOM as i32);
        c_api::ground_change(k, floor, held, room, mine);
        if !same_room(room, mine) {
            c_api::ground_ship(k, up_id(floor, class_id::proposed::SHIP as i32));
        }
    }
    c_api::ground_step(k);
}

#[cfg(test)]
mod ground_tests {
    use super::same_room;

    /// The floor can belong to the carrier while its rider still holds the docked ship's room.
    #[test]
    fn compare_room_ancestors() {
        assert!(!same_room(0, 0));
        assert!(!same_room(12, 13));
        assert!(same_room(12, 12));
    }
}
