//! The pass of a pending start (from the death module's slot pass, outside every scope, frame thread): suit
//! starts mark the slot out in its suit; foot starts stand it up and put it into the saved room at the saved
//! place through X4's own room handler, then sit it at a saved post.
//! SIMULATION: this places a player; every neighbour read and write is kept in C's order, one import per access.
use x4::guard::{Filter, catch};
use x4::{Address, CText};

use super::c_api;
use super::posrot_compute::posrot;
use super::state::STATE;
use super::types::{ACTIVITY_TRAVEL, LAG_TICKS, OUT_IN_SUIT, POST_NAME_MAX, PosRot, Start, StartKind};
use x4::data;

/// The runtime ID of a saved ID: 0 for 0, else the tests' stand-in or the world's identities (pstart_runtime).
fn runtime(saved: u64) -> u64 {
    if saved == 0 {
        return 0;
    }
    match STATE.reverse_test.get() {
        Some(reverse) => reverse(saved),
        None => c_api::reverse(saved),
    }
}

/// Drops slot `slot`'s start: it keeps its seat (event nostart); always true, "done" (pstart_drop).
fn drop_start(slot: u32) -> bool {
    c_api::start_clear(slot);
    c_api::death_event(CText::of(c"nostart"), slot);
    true
}

/// Slot `slot`'s pending start in this pass: true done or not yet, false failed (pdeath_why names it)
/// (pstart_pass).
pub fn pass(slot: u32, tick: u64) -> bool {
    let start = c_api::start_of(slot);
    if c_api::pilot_dead(slot) != 0 || c_api::death_lost(slot) != 0 {
        c_api::start_clear(slot);
        return true;
    }
    if c_api::slot_seated(slot) == 0 || c_api::slot_ship(slot).is_null() {
        return true;
    }
    if start.kind == StartKind::SUIT {
        return suit_start(slot, start.id, tick);
    }
    if start.kind != StartKind::FOOT && start.kind != StartKind::TRAVEL {
        return drop_start(slot);
    }
    if tick < c_api::pilot_start().wrapping_add(LAG_TICKS) {
        return true;
    }
    if start.kind == StartKind::TRAVEL { travel_start(slot) } else { foot_start(slot, &start) }
}

/// At its helm in travel mode, by the way of the slot's own key: X4's test whether the ship can, then X4's setter;
/// true done, false failed (pdeath_why names it) (pstart_travel).
fn travel_start(slot: u32) -> bool {
    c_api::start_clear(slot);
    if c_api::slot_walking(slot) != 0
        || c_api::slot_controller(slot).is_null()
        || c_api::slot_player(slot).is_null()
        || c_api::activities_armed() == 0
    {
        c_api::death_event(CText::of(c"notravel"), slot);
        return true;
    }
    if c_api::slot_enter(slot) == 0 {
        c_api::set_why(CText::of(c"start_scope"));
        return false;
    }
    c_api::activity_start(slot, ACTIVITY_TRAVEL);
    if c_api::slot_leave(slot) == 0 {
        c_api::set_why_leave(CText::of(c"start_leave"));
        return false;
    }
    let travels = c_api::activity(slot) == ACTIVITY_TRAVEL;
    c_api::death_event(CText::of(if travels { c"travel" } else { c"notravel" }), slot);
    true
}

/// A suit start: the hull is the saved suit, so the slot is out in it with the saved ship as home; else dropped.
fn suit_start(slot: u32, saved_home: u64, tick: u64) -> bool {
    if c_api::death_out(slot) != 0 {
        return drop_start(slot);
    }
    let Some(vtable) = c_api::slot_ship(slot).read::<Address>() else { return drop_start(slot) };
    let suit = x4::image::address_in(c_api::image_base(), data::space_suit::global::SPACESUIT_VTABLE.rva);
    if vtable != suit {
        return drop_start(slot);
    }
    c_api::start_clear(slot);
    c_api::death_set_home(slot, runtime(saved_home));
    c_api::death_set_out(slot, OUT_IN_SUIT);
    c_api::death_set_suit(slot, 0);
    c_api::death_set_suit_tick(slot, 0);
    c_api::death_clear_ask_ranged(slot);
    c_api::death_set_dock_tick(slot, 0);
    c_api::death_set_arrive(slot, 0);
    c_api::death_set_arrive_room(slot, Address::NULL);
    c_api::watch_start(slot, c_api::slot_ship(slot), tick);
    c_api::death_event(CText::of(c"suited"), slot);
    true
}

/// The saved room of slot `slot`'s foot start and X4's time, when everything is in place for it (the board's way
/// on, the slot seated and idle, the room alive, placed, its own, the time read last); None drops the start.
fn foot_room(slot: u32, id: u64) -> Option<(Address, f64)> {
    if c_api::board_on() == 0
        || c_api::slot_walking(slot) != 0
        || !c_api::slot_controller(slot).is_null()
        || c_api::slot_player(slot).is_null()
        || id == 0
        || c_api::find_ready() == 0
    {
        return None;
    }
    let room = c_api::find(id, data::universe_id_map::proposed::FIND_COMPONENT_FLAG);
    if room.is_null() {
        return None;
    }
    let at = room.offset(data::component::RUNTIME_ID.offset).read::<u64>()?;
    if at != id {
        return None;
    }
    let life = room.offset(data::component::LIFECYCLE).read::<u8>()?;
    if life != 0 {
        return None;
    }
    let placed = room.offset(data::component::IN_UNIVERSE.offset).read::<u8>()?;
    if placed == 0 || c_api::up_id(room, data::class_id::proposed::ROOM as core::ffi::c_int) != id {
        return None;
    }
    let mut now = 0.0f64;
    if c_api::time_now(&mut now) == 0 {
        return None;
    }
    Some((room, now))
}

/// A foot start (the copy taken at the pass's start): stands slot `slot` up and puts it into the saved room at the
/// saved place (X4's own handler), then at the saved post; true done, false failed (pdeath_why names it).
fn foot_start(slot: u32, start: &Start) -> bool {
    let old = c_api::slot_room(slot);
    let id = runtime(start.id);
    let Some((room, now)) = foot_room(slot, id) else { return drop_start(slot) };
    c_api::start_clear(slot);
    let mut matrix = PosRot::default();
    posrot(&start.place, &mut matrix.0);
    if c_api::release_slot(slot) == 0 {
        c_api::set_why_body();
        return false;
    }
    if c_api::slot_enter(slot) == 0 {
        c_api::set_why(CText::of(c"start_scope"));
        return false;
    }
    let stood = c_api::stand(slot, now);
    let mut fault = false;
    if stood != 0 {
        c_api::slot_set_docked(slot, 0);
        c_api::slot_set_at_post(slot, 0);
        c_api::slot_set_aboard(slot, Address::NULL);
        // In the universe for X4 and MD (its seat never had a body to say so), before the handler's events.
        c_api::place_seat(slot);
        c_api::slot_player(slot).offset(data::component::PARENT.offset).store_plain(room);
        let walk_room = if room == c_api::slot_room(slot) { Address::NULL } else { room };
        c_api::slot_set_walk_room(slot, walk_room);
        fault = catch(Filter::AccessViolation, || {
            let player = c_api::slot_player(slot);
            c_api::room_handler(player, player, now, room, &mut matrix);
        })
        .is_err();
        if !fault && old != room {
            c_api::room_notice(slot, old, room);
        }
        if !fault && start.post[0] != 0 {
            post_sit(slot, &start.post);
        }
    }
    let left = c_api::slot_leave(slot);
    if stood == 0 {
        c_api::set_why_slot();
        return false;
    }
    if fault {
        c_api::set_why(CText::of(c"start_fault"));
        return false;
    }
    if left == 0 {
        c_api::set_why_leave(CText::of(c"start_leave"));
        return false;
    }
    c_api::death_event(CText::of(c"board"), slot);
    true
}

/// Sits slot `slot` at the saved post aboard the ship it stands in, unless that post is the pilot's or not allowed.
fn post_sit(slot: u32, post: &[u8; POST_NAME_MAX + 1]) {
    let ship = c_api::ship_aboard(slot); // its own ship may be docked in it
    let position = c_api::post_index(post);
    if ship.is_null() || position == 0 {
        return;
    }
    let pilot_at =
        x4::image::address_in(c_api::image_base(), data::player::global::CONTROL_POSITION_PILOT.rva);
    let Some(pilot) = pilot_at.read::<i32>() else { return };
    if position != pilot && c_api::may_post(slot, ship) != 0 {
        let _ = c_api::sit_post_aboard(slot, position, ship);
    }
}
