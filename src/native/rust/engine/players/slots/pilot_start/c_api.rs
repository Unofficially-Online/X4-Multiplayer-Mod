//! What the C unit sees of pilot start while C code still reads it (tools/dev/rust_shell.py), and its one import
//! per neighbour access: pilot_slots' pstart and pslots, pilot_death's records, the foot and teleport modules.
use core::ptr;

use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{ACTIVITY_TRAVEL, LAG_TICKS, POST_NAME_MAX, PosRot, Start, StartKind};
use super::{lua_export, posrot_compute, starts_resolve};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30); players 2..N start where saved.
pub const PLAYER_SLOTS: usize = 8;

/// pstart_posrot for C callers: `place` 5 floats in, `out` 16 floats written (C dereferences both).
fn posrot_c(place: *const f32, out: *mut f32) {
    let place = refer(place.cast::<[f32; 5]>()).expect("place");
    let out = Word::<[f32; 16]>::from_c(out.cast()).expect("out");
    let mut matrix = [0.0f32; 16];
    posrot_compute::posrot(place, &mut matrix);
    out.set(matrix);
}

/// X4's room handler through pilot_teleport's pointer: `player` into `room` at `place`, controlled and posted.
pub fn room_handler(player: Address, target: Address, now: f64, room: Address, place: &mut PosRot) {
    room_handler_c(player, target, now, room, ptr::from_mut(place).cast(), u8::from(true), u8::from(true));
}

/// pslot_post_index of a saved post name (our NUL-ended copy).
pub fn post_index(post: &[u8; POST_NAME_MAX + 1]) -> c_int {
    post_index_c(post.as_ptr().cast())
}

/// Write slot k's pending start whole (pstart[k] = p).
pub fn start_set(k: c_uint, start: &Start) {
    start_set_c(k, start);
}

x4::c_api! {
    module "players/slots/pilot_start" prefix x4pstart;
    state {
        pstart_reverse_test: Option<extern "C" fn(u64) -> u64> = STATE.reverse_test;
    }
    functions {
        fn pstart_pass(k: c_uint, tick: u64) -> c_int = flag(starts_resolve::pass(k, tick));
        fn pstart_posrot(place: *const f32, out: *mut f32) = posrot_c(place, out);
    }
    lua {
        lua_pilot_slot_start_foot = lua_export::start_foot;
        lua_pilot_slot_start_suit = lua_export::start_suit;
    }
    imports {
        fn start_of(k: c_uint) -> Start = "pstart[k]";
        fn start_kind(k: c_uint) -> c_uint = "pstart[k].kind";
        fn start_clear(k: c_uint) = "(void)memset(&pstart[k], 0, sizeof(pstart[k]))";
        fn start_set_c(k: c_uint, start: &Start) = "(void)(pstart[k] = *start)";
        fn pilot_dead(k: c_uint) -> c_uint = "pilot_slots[k - 1].dead";
        fn pilot_start() -> u64 = "pilot_start";
        fn reverse(saved: u64) -> u64 = "pilot_reverse(saved)";
        fn death_armed() -> c_int = "pdeath_armed";
        fn death_lost(k: c_uint) -> c_int = "pdeath_slots[k - 1].lost";
        fn death_out(k: c_uint) -> c_uint = "pdeath_slots[k - 1].out";
        fn death_set_home(k: c_uint, home: u64) = "(void)(pdeath_slots[k - 1].home = home)";
        fn death_set_out(k: c_uint, out: c_uint) = "(void)(pdeath_slots[k - 1].out = out)";
        fn death_set_suit(k: c_uint, suit: u64) = "(void)(pdeath_slots[k - 1].suit = suit)";
        fn death_set_suit_tick(k: c_uint, tick: u64) = "(void)(pdeath_slots[k - 1].suit_tick = tick)";
        fn death_clear_ask_ranged(k: c_uint) = "(void)(pdeath_slots[k - 1].ask = pdeath_slots[k - 1].ranged = 0)";
        fn death_set_dock_tick(k: c_uint, tick: u64) = "(void)(pdeath_slots[k - 1].dock_tick = tick)";
        fn death_set_arrive(k: c_uint, arrive: c_uint) = "(void)(pdeath_slots[k - 1].arrive = arrive)";
        fn death_set_arrive_room(k: c_uint, room: Address) = "(void)(pdeath_slots[k - 1].arrive_room = room)";
        fn death_event(kind: CText, k: c_uint) = "pdeath_event(kind, k)";
        fn set_why(why: CText) = "(void)(pdeath_why = why)";
        fn set_why_body() = "(void)(pdeath_why = pfbody_why)";
        fn set_why_slot() = "(void)(pdeath_why = pfslot_why)";
        fn set_why_leave(why: CText) = "(void)(pdeath_why = pslot_leave_named(why))";
        fn find_ready() -> c_int = "pdeath_find != NULL";
        fn find(id: u64, mode: c_uint) -> Address = "(unsigned char *)pdeath_find(pdeath_map, id, mode)";
        fn watch_start(k: c_uint, ship: Address, tick: u64) = "pvehk_watch_start(k, ship, tick)";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_room(k: c_uint) -> Address = "pslots[k].room";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_controller(k: c_uint) -> Address = "pslots[k].controller";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn slot_set_docked(k: c_uint, docked: c_int) = "(void)(pslots[k].docked = docked)";
        fn slot_set_at_post(k: c_uint, at_post: c_int) = "(void)(pslots[k].at_post = at_post)";
        fn slot_set_aboard(k: c_uint, aboard: Address) = "(void)(pslots[k].aboard = aboard)";
        fn slot_set_walk_room(k: c_uint, room: Address) = "(void)(pslots[k].walk_room = room)";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn activities_armed() -> c_int = "uirep_armed";
        fn activity_start(k: c_uint, activity: c_int) = "uirep_adapter_start(&pslots[k], activity)";
        fn activity(k: c_uint) -> c_int = "ptrv_activity(k)";
        fn post_index_c(name: *const c_char) -> c_int = "pslot_post_index(name)";
        fn image_base() -> Address = "pnat_base";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time(out)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn board_on() -> c_int = "ptele_board_on()";
        fn room_handler_c(player: Address, target: Address, now: f64, room: Address, place: *mut f32, control: u8, posted: u8) = "ptele_room_handler(player, target, now, room, place, control, posted)";
        fn up_id(room: Address, cls: c_int) -> u64 = "pfbody_up_id(room, cls)";
        fn release_slot(k: c_uint) -> c_int = "pfbody_release_slot(k)";
        fn place_seat(k: c_uint) = "pfbody_place_seat(k)";
        fn room_notice(k: c_uint, old: Address, room: Address) = "pfbody_room_notice(k, old, room)";
        fn foot_armed() -> c_int = "pfslot_armed";
        fn stand(k: c_uint, now: f64) -> c_int = "pfslot_stand(k, now, 0, NULL)";
        fn ship_aboard(k: c_uint) -> Address = "pfslot_ship_aboard(k)";
        fn may_post(k: c_uint, ship: Address) -> c_int = "pfslot_may_post(k, ship)";
        fn sit_post_aboard(k: c_uint, position: c_int, ship: Address) -> c_int = "pfslot_sit_post_aboard(k, position, ship)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PSTART_LAG = LAG_TICKS;
        PSLOT_POST_NAME_MAX = POST_NAME_MAX;
        PSTART_NONE = StartKind::NONE.value();
        PSTART_FOOT = StartKind::FOOT.value();
        PSTART_SUIT = StartKind::SUIT.value();
        PSTART_TRAVEL = StartKind::TRAVEL.value();
        PSTART_ACTIVITY = ACTIVITY_TRAVEL;
    }
    layouts {
        type pstart_slot = Start { kind: kind, id: id, place: place, post: post };
    }
}
