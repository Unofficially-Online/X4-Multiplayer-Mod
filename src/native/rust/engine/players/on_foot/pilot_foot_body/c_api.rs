//! What the C unit sees of the foot bodies while C code still reads them (tools/dev/rust_shell.py), and the
//! module's calls into X4 through its state's function pointers (C tests set fakes).
use x4::c::*;
use x4::data;
use x4::facts::Function;
use x4::patch::CodePage;
use x4::{Address, CText, Row};

use super::state::STATE;
use super::types::{
    CAMERA_BYTES, DeliveryFn, KILL_STUB_OFFSET, LAST_SLOT, PAGE_BYTES, PARENT_SLOT_OFFSET, SETTLE_TICKS,
};
use super::{
    bodies_apply, bodies_arm, kill_install, kill_resolve, kill_restore, kill_verify, lua_export, marks_set,
    moves_apply, parent_guard, parks_resolve, pass_apply, patches_install, pins_verify, rooms_apply,
    status_write,
};

/// The stand-in camera's size under C's name, for the state entry's array length (compared as CAMERA_BYTES).
pub const PFBODY_CAMERA_SIZE: usize = CAMERA_BYTES;

/// pilot_slots' pslot_slot, by size only (S34): its fields are read through imports.
#[repr(C, align(8))]
pub struct SlotRecord([u8; 4464]);

/// The stand-in camera's address, the value X4 holds in a body's camera field during a connect.
pub fn no_camera_address() -> Address {
    Address::new(STATE.no_camera.as_ptr() as usize)
}

/// X4's connect by filter: `player` into `target` (NULL: off its parent) with the player slot's filter; false
/// when no connect is set (C's call through NULL, which its guard catches as an access violation).
pub fn connect(player: Address, target: Address) -> bool {
    let Some(connect) = STATE.connect.get() else { return false };
    connect(
        player.as_c().cast(),
        STATE.filter.get().as_c().cast_const().cast(),
        target.as_c().cast(),
        core::ptr::null_mut(),
    );
    true
}

/// X4's 'in the universe' setter on `player` and its children.
pub fn mark(player: Address, on: u8) {
    let mark = STATE.mark.get().expect("pfbody_mark");
    mark(player.as_c().cast(), on);
}

/// X4's SetAttention entry as it stands, on `player` with flag 1.
pub fn attention(player: Address) {
    let attention = STATE.attention.get().expect("pfbody_attention");
    attention(player.as_c().cast(), 1);
}

/// X4's controller rebase of `controller` from `from`'s frame into `to`'s.
pub fn rebase(controller: Address, from: Address, to: Address) {
    let rebase = STATE.rebase.get().expect("pfbody_rebase");
    rebase(controller.as_c().cast(), from.as_c().cast(), to.as_c().cast());
}

/// The rebase routine's address as the state holds it (C compares vtable entries with `pfbody_rebase`); None unset.
pub fn rebase_entry() -> Option<Address> {
    STATE.rebase.get().map(|rebase| Address::new(rebase as usize))
}

/// X4's first-person controller step found in `controller`'s vtable, called with the game time.
pub fn step(entry: Address, controller: Address, now: f64) {
    let step = entry.as_c_fn::<super::types::StepFn>().expect("controller step");
    step(controller.as_c().cast(), now);
}

/// X4's own room handler (transport_to_room_at_offset), called as X4 would have.
pub fn room_handler(
    object: Address,
    target: Address,
    time: f64,
    room: Address,
    extra: Address,
    a: u8,
    b: u8,
) {
    let handler = x4::image::address(data::entity::proposed::function::TRANSPORT_TO_ROOM_AT_OFFSET.rva)
        .as_c_fn::<super::types::RoomFn>()
        .expect("transport_to_room_at_offset");
    handler(object.as_c().cast(), target.as_c().cast(), time, room.as_c().cast(), extra.as_c().cast(), a, b);
}

/// C's hash_ok(X4P(rva), size, sha) on a pinned function (pfbody_pin_table, the room install's pins).
pub fn pin_holds(function: &Function) -> bool {
    x4::mem::hash_ok_at(x4::image::p(function.rva), function.size, function.sha())
}

/// The player of the slot record at `s` (C's s->player), for the two functions that take a record.
fn record_player(s: *const SlotRecord) -> Address {
    record_player_of(Address::new(s as usize))
}

/// pfbody_call's C shape: the why or NULL, a fault into `*fault`.
fn call_c(s: *mut SlotRecord, target: *mut void, fault: *mut c_int) -> CText {
    guarded_c(s, target, fault, None, core::ptr::null_mut())
}

/// pfbody_park_call's C shape: the player off the tree, its seat goes on.
fn park_call_c(s: *mut SlotRecord, fault: *mut c_int) -> CText {
    let mut faulted = false;
    let why = bodies_apply::park_call(record_player(s), &mut faulted);
    if faulted {
        x4::ffi::put(fault, 1);
    }
    why
}

/// pfbody_guarded's C shape: pfbody_call, or `deliver(player, context)` in place of X4's connect.
fn guarded_c(
    s: *mut SlotRecord,
    target: *mut void,
    fault: *mut c_int,
    deliver: Option<DeliveryFn>,
    context: *mut void,
) -> CText {
    let mut faulted = false;
    let deliver = deliver.map(|deliver| (deliver, context));
    let why = bodies_apply::guarded(record_player(s), Address::new(target as usize), &mut faulted, deliver);
    if faulted {
        x4::ffi::put(fault, 1);
    }
    why
}

/// pilot_slots' near page (pslot_page), None before it is allocated.
pub fn slot_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(slot_page_c().as_c())
}

/// Write one diagnostic line to the crash note / debug log (C's crash_note_write).
pub fn note_write(line: &[u8]) {
    crash_note_write(line.as_ptr().cast(), line.len() as c_int);
}

/// pfbody_status: the row continued in C's buffer, answering C's status_end (0 when it is cut, failed or empty;
/// the C ends with status_end, not the part length).
fn status_at(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    let n = row.end();
    if n <= 0 || n as usize >= capacity {
        return n;
    }
    // the booth snapshots (presentation/ui/menus/ui_compslot/c_kept_booth.h)
    let booth = booth_status(out.wrapping_add(n as usize), capacity - n as usize);
    if booth != 0 { n + booth } else { n }
}

x4::c_api! {
    module "players/on_foot/pilot_foot_body" prefix x4pfbody;
    state {
        pfbody_no_camera: [u8; PFBODY_CAMERA_SIZE] = STATE.no_camera;
        pfbody_held: Volatile<i64> = STATE.held;
        pfbody_connect: Option<extern "C" fn(*mut void, *const void, *mut void, *mut void)> = STATE.connect;
        pfbody_filter: *const void = STATE.filter;
        pfbody_armed: c_int = STATE.armed;
        pfbody_failed: c_int = STATE.failed;
        pfbody_pins_checked: c_int = STATE.pins_checked;
        pfbody_mask: c_uint = STATE.mask;
        pfbody_stage: CText = STATE.stage;
        pfbody_why: CText = STATE.why;
        pfbody_connects: Volatile<i64> = STATE.connects;
        pfbody_disconnects: Volatile<i64> = STATE.disconnects;
        pfbody_checks: Volatile<i64> = STATE.checks;
        pfbody_parks: Volatile<i64> = STATE.parks;
        pfbody_unparks: Volatile<i64> = STATE.unparks;
        pfbody_parked: c_int = STATE.parked;
        pfbody_seated_since: u64 = STATE.seated_since;
        pfbody_back: [u64; 9] = STATE.back;
        pfbody_returns: Volatile<i64> = STATE.returns;
        pfbody_roomless: Volatile<i64> = STATE.roomless;
        pfbody_kill_bytes: [u8; 8] = STATE.kill_bytes;
        pfbody_kill_patched: [u8; 5] = STATE.kill_patched;
        pfbody_kill_installed: c_int = STATE.kill_installed;
        pfbody_kill_off: Volatile<i64> = STATE.kill_off;
        pfbody_kill_spared: Volatile<i64> = STATE.kill_spared;
        pfbody_kill_late: Volatile<i64> = STATE.kill_late;
        pfbody_parent_native: Option<extern "C" fn(*mut void, *mut void, *mut void, *mut void, *mut void, u8)> = STATE.parent_native;
        pfbody_set_camera: Option<extern "C" fn(*mut void)> = STATE.set_camera;
        pfbody_parent_installed: c_int = STATE.parent_installed;
        pfbody_camera_guarded: Volatile<i64> = STATE.camera_guarded;
        pfbody_camera_reverted: Volatile<i64> = STATE.camera_reverted;
        pfbody_camera_caller: Volatile<i64> = STATE.camera_caller;
        pfbody_camera_install_fails: Volatile<i64> = STATE.camera_install_fails;
        pfbody_mark: Option<extern "C" fn(*mut void, u8)> = STATE.mark;
        pfbody_attention: Option<extern "C" fn(*mut void, c_int)> = STATE.attention;
        pfbody_marks: Volatile<i64> = STATE.marks;
        pfbody_unmarks: Volatile<i64> = STATE.unmarks;
        pfbody_rebase: Option<extern "C" fn(*mut void, *mut void, *mut void)> = STATE.rebase;
        pfbody_room_installed: c_int = STATE.room_installed;
        pfbody_drives: Volatile<i64> = STATE.drives;
        pfbody_rooms_held: Volatile<i64> = STATE.rooms_held;
        pfbody_rooms_moved: Volatile<i64> = STATE.rooms_moved;
        pfbody_rooms_home: Volatile<i64> = STATE.rooms_home;
        pfbody_rooms_sat: Volatile<i64> = STATE.rooms_sat;
        pfbody_room_asked: u64 = STATE.room_asked;
    }
    functions {
        fn pfbody_arm_using() -> c_int = flag(bodies_arm::arm_using());
        fn pfbody_pass(tick: u64, phase: c_int) -> c_int = flag(pass_apply::pass(tick, phase));
        fn pfbody_guard(tick: u64) -> c_int = flag(parks_resolve::guard(tick));
        fn pfbody_restore() = patches_install::restore();
        fn pfbody_release_slot(k: c_uint) -> c_int = flag(bodies_apply::release_slot(k));
        fn pfbody_place_seat(k: c_uint) = marks_set::place_seat(k);
        fn pfbody_unplace(player: Address) = marks_set::unplace(player);
        fn pfbody_walk_home(k: c_uint, rebase: c_int) = rooms_apply::walk_home(k, rebase != 0);
        fn pfbody_room_notice(k: c_uint, old: Address, room: Address) = rooms_apply::room_notice(k, old, room);
        fn pfground_note(k: c_uint, fpc: Address) = rooms_apply::ground_note(k, fpc);
        fn pfbody_walk_to(k: c_uint, room: Address) -> c_int = i32::from(rooms_apply::walk_to(k, room));
        fn pfbody_up_id(c: Address, cls: c_int) -> u64 = rooms_apply::up_id(c, cls);
        fn pfbody_call(s: *mut SlotRecord, target: *mut void, fault: *mut c_int) -> CText = call_c(s, target, fault);
        fn pfbody_park_call(s: *mut SlotRecord, fault: *mut c_int) -> CText = park_call_c(s, fault);
        fn pfbody_guarded(s: *mut SlotRecord, target: *mut void, fault: *mut c_int, deliver: Option<extern "C" fn(*mut void, *mut void)>, context: *mut void) -> CText = guarded_c(s, target, fault, deliver, context);
        fn pfbody_park_in(s: *mut SlotRecord, room: Address, level_in: c_int) = bodies_apply::park_in(record_player(s), room, level_in);
        fn pfbody_parent(s: *const SlotRecord) -> Address = bodies_apply::parent(record_player(s));
        fn pfbody_connect_slot(k: c_uint) -> c_int = flag(bodies_apply::connect_slot(k));
        fn pfbody_disconnect_slot(k: c_uint) -> c_int = flag(bodies_apply::disconnect_slot(k));
        fn pfbody_disconnect_slot_as(k: c_uint, place: c_int) -> c_int = flag(bodies_apply::disconnect_slot_as(k, place != 0));
        fn pfbody_seat_ok(k: c_uint) -> c_int = flag(bodies_apply::seat_ok(k));
        fn pfbody_kill_query(component: Address) -> c_int = flag(kill_resolve::spare(component));
        fn pfbody_kill_install() -> c_int = flag(kill_install::install());
        fn pfbody_kill_uninstall() -> c_int = flag(kill_restore::uninstall());
        fn pfbody_kill_intact() -> c_int = flag(kill_verify::intact());
        fn pfbody_move_enter(object: *mut void) -> c_uint = moves_apply::enter(Address::new(object as usize));
        fn pfbody_move_leave(k: c_uint) = moves_apply::leave(k);
        fn pfbody_move_parked(object: *mut void, out: *mut *mut void, capacity: c_uint) -> c_uint = moves_apply::parked(Address::new(object as usize), capacity, |i, player| x4::ffi::put(out.wrapping_add(i as usize), player.as_c().cast()));
        fn pfbody_move_drive(object: *mut void, now: f64) = rooms_apply::drive(Address::new(object as usize), now);
        #[hook] fn pfbody_room(object: *mut void, target: *mut void, time: f64, room: *mut void, extra: *mut void, a: u8, b: u8) = rooms_apply::room(Address::new(object as usize), Address::new(target as usize), time, Address::new(room as usize), Address::new(extra as usize), a, b);
        #[return_address] fn pfbody_parent_change(object: *mut void, old_parent: *mut void, old_conn: *mut void, new_parent: *mut void, new_conn: *mut void, flag: u8, ret: Address) = parent_guard::parent_change(Address::new(object as usize), old_parent, old_conn, new_parent, new_conn, flag, ret);
        fn pfbody_parent_install(on: c_int) = parent_guard::install(on != 0);
        fn pfbody_pins() -> c_int = flag(pins_verify::pins());
        fn pfbody_status(out: *mut c_char, capacity: usize) -> c_int = status_at(out, capacity);
    }
    lua {
        lua_pilot_foot_bodies = lua_export::pilot_foot_bodies;
    }
    imports {
        fn highway_park(on: c_int) = "hwp_park(on)";
        fn player_made() = "script_rng_player_made()";
        fn made_unheard() -> i64 = "script_rng_load.made_unheard";
        fn booth_status(out: *mut c_char, capacity: usize) -> c_int = "pftr_booth_status(out, capacity)";
        fn record_player_of(s: Address) -> Address = "((pslot_slot *)(void *)s)->player";
        fn lift_before(k: c_uint) = "pflift_drive_before(k)";
        fn lift_after(k: c_uint, controller: Address) = "pflift_drive_after(k, controller)";
        fn lift_hold(k: c_uint, old: Address, room: Address) -> c_int = "pflift_room_hold(k, old, room)";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_room(k: c_uint) -> Address = "pslots[k].room";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_roomless(k: c_uint) -> c_int = "pslots[k].roomless";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn slot_aboard(k: c_uint) -> Address = "pslots[k].aboard";
        fn slot_walk_room(k: c_uint) -> Address = "pslots[k].walk_room";
        fn set_slot_walk_room(k: c_uint, room: Address) = "(void)(pslots[k].walk_room = room)";
        fn slot_at(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn slot_ship_dying(k: c_uint) -> c_int = "pslot_ship_dying(&pslots[k])";
        fn view_index(k: c_uint) -> c_int = "view_index_of_slot(k)";
        fn slot_mask() -> c_uint = "pslot_mask";
        fn slot_p1() -> Address = "pslot_p1";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn slot_can_enter(k: c_uint) -> c_int = "pslot_can_enter(k)";
        fn leave_named(why: CText) -> CText = "pslot_leave_named(why)";
        fn ground_reset() = "(void)memset(pfground, 0, sizeof(pfground))";
        fn ground_none(k: c_uint) = "(void)(++pfground[k].none, pfground[k].floor = NULL)";
        fn ground_floor(k: c_uint) -> Address = "pfground[k].floor";
        fn ground_held(k: c_uint) -> Address = "pfground[k].held";
        fn ground_change(k: c_uint, floor: Address, held: Address, room: u64, mine: u64) =
            "pfground_change(k, floor, held, room, mine)";
        fn ground_ship(k: c_uint, ship: u64) = "(void)(pfground[k].ship_id = ship)";
        fn ground_step(k: c_uint) =
            "(void)(pfground[k].same_room ? ++pfground[k].same : ++pfground[k].other)";
        fn slot_async(why: CText) = "pslot_async(why)";
        fn set_unplace() = "(void)(pslot_unplace = pfbody_unplace)";
        fn start_is_foot(k: c_uint) -> c_int = "pstart[k].kind == PSTART_FOOT";
        fn slot_dead(k: c_uint) -> c_uint = "pilot_slots[k - 1].dead";
        fn death_kill_guard(component: Address) -> c_int = "pdeath_kill_guard(component)";
        fn death_thrown_out(k: c_uint, killed: Address) = "pvehk_thrown_out(k, killed)";
        fn join_mark(k: c_uint, after: c_int) = "pjoin_mark(k, PJOIN_CONNECT, after)";
        fn join_park_tick() -> u64 = "pjoin_park_tick";
        fn set_join_park_tick(tick: u64) = "(void)(pjoin_park_tick = tick)";
        fn set_join_last_park(tick: u64) = "(void)(pjoin_last_park = tick)";
        fn count_join_park() = "(void)InterlockedIncrement64(&pjoin_parks)";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn suppress_lead() -> u64 = "PILOT_SUPPRESS_LEAD";
        fn slot_enrolled(k: c_uint, tick: u64) -> c_int = "pilot_slot_enrolled(k, tick)";
        fn foot_up() -> c_int = "pfoot_armed && pfoot_state != PFOOT_SEATED && pfoot_state != PFOOT_DOCKED && pfoot_state != PFOOT_POST";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn set_foot_failed(why: CText) = "(void)(pfoot_failed = 1, pfoot_why = why)";
        fn any_walking() -> c_int = "pfslot_any_walking()";
        fn getup_due(tick: u64) -> c_int = "pfslot_getup_due(tick)";
        fn walking_controller(k: c_uint) -> Address = "pfslot_walking_fpc(k)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn arm_why_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_bodies:%x\", rva)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn slot_armed() -> c_int = "pslot_armed";
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_uint = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn image_base() -> Address = "pnat_base";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time && pnat_fn.time(out)";
        fn events_on() -> c_int = "pvehk_events_on";
        fn post_object(player: Address, was: u64, now_id: u64, now: f64) = "pvehk_event_post(player, PVEHK_EVENT_OBJECT, was, now_id, now)";
        fn post_room(player: Address, was: u64, now_id: u64, now: f64) = "pvehk_event_post(player, PVEHK_EVENT_ROOM, was, now_id, now)";
        fn set_move_hooks(on: c_int) = "(void)(pt_slot_enter = on ? pfbody_move_enter : NULL, pt_slot_leave = on ? pfbody_move_leave : NULL, pt_slot_parked = on ? pfbody_move_parked : NULL)";
        fn set_drive_hook(on: c_int) = "(void)(pt_slot_drive = on ? pfbody_move_drive : NULL)";
        fn transport_install(on: c_int) = "pftr_install(on)";
        fn doors_install(on: c_int) = "pfdoor_install(on)";
        fn agent_install(on: c_int) = "pfagent_install(on)";
        fn people_install(on: c_int) = "pfppl_install(on)";
        fn slot_swap(rva: c_uint, expected: Address, value: Address) -> c_int = "script_rng_slot_swap(rva, expected, value)";
        fn room_hook() -> Address = "(unsigned char *)(void *)pfbody_room";
        fn parent_hook() -> Address = "(unsigned char *)(void *)pfbody_parent_change";
        fn rva_at_base(pointer: Address) -> u64 = "(unsigned long long)(X4RB(pnat_base, pointer))";
        fn crash_note_write(text: *const c_char, length: c_int) = "crash_note_write(text, length)";
        fn slot_page_c() -> Address = "pslot_page";
        fn kill_site_swap_in() -> c_int = "pview_cas(PFBODY_KILL_SITE, pfbody_kill_bytes, pfbody_kill_patched, 5)";
        fn kill_site_swap_out() -> c_int = "pview_cas(PFBODY_KILL_SITE, pfbody_kill_patched, pfbody_kill_bytes, 5)";
        fn transport_installed() -> c_int = "pftr_installed";
        fn travel_rest(out: &mut [i64; 3]) =
            "(void)((*out)[0] = pftr_rest_carries, (*out)[1] = pftr_rested, (*out)[2] = pftr_rest_last)";
        fn transport_counts(out: &mut [i64; 4]) = "(void)((*out)[0] = pftr_notes, (*out)[1] = pftr_carried, (*out)[2] = pftr_skipped, (*out)[3] = pftr_idle)";
        fn doors_installed() -> c_int = "pfdoor_installed";
        fn locks_installed() -> c_int = "pflock_installed";
        fn locks_updates() -> i64 = "pflock_updates";
        fn locks_changed() -> i64 = "pflock_changed";
        fn locks_faults() -> i64 = "pflock_faults";
        fn doors_counts(out: &mut [i64; 6]) = "(void)((*out)[0] = pfdoor_asks, (*out)[1] = pfdoor_slot_asks, (*out)[2] = pfdoor_opened, (*out)[3] = pfdoor_other_room, (*out)[4] = pfdoor_far, (*out)[5] = pfdoor_early)";
        fn agent_installed() -> c_int = "pfagent_installed";
        fn agent_counts(out: &mut [i64; 7]) = "(void)((*out)[0] = pfagent_checks, (*out)[1] = pfagent_kept, (*out)[2] = pfagent_stale, (*out)[3] = pfagent_foreign, (*out)[4] = pfagent_removed, (*out)[5] = pfagent_none, (*out)[6] = pfagent_faults)";
        fn people_installed() -> c_int = "pfppl_installed";
        fn people_cell() -> u8 = "pfppl_cell";
        fn people_changes() -> i64 = "pfppl_changes";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        PFBODY_CAMERA_SIZE = CAMERA_BYTES;
        PFBODY_SETTLE = SETTLE_TICKS;
        PFBODY_KILL_STUB = KILL_STUB_OFFSET;
        PVIEW_PAGE = PAGE_BYTES;
        PFBODY_HOLD = data::component::HOLD_COUNT;
        PFBODY_LIFECYCLE = data::component::LIFECYCLE;
        PFBODY_CAMERA = data::player::CAMERA;
        PFBODY_CAMERAS = data::universe::proposed::ACTIVE_CAMERA;
        PFBODY_PLACED = data::component::IN_UNIVERSE.offset;
        PFBODY_FILTER = data::connection_filter::global::PLAYER_SLOT.rva;
        PFBODY_FILTER_VTABLE = data::connection_filter::global::PLAYER_SLOT_VTABLE.rva;
        PFBODY_KILL_RVA = data::component::function::KILL_RECURSIVE.rva;
        PFBODY_KILL_SITE = data::component::proposed::site::KILL_RECURSIVE_CALL_SPARE_ON_KILL.rva;
        PFBODY_KILL_SLOT = data::component::slot::SPARE_ON_KILL.0;
        PFBODY_CONNECT = data::component::proposed::function::CONNECT_BY_FILTER.rva;
        PFBODY_MARK = data::component::proposed::function::SET_IN_UNIVERSE.rva;
        PFBODY_ATTENTION_FN = data::component::function::SET_ATTENTION.rva;
        PFBODY_FPC_STEP = data::first_person_controller::proposed::function::STEP.rva;
        PFBODY_FPC_STEP_SLOT = data::first_person_controller::slot::STEP.0;
        PFBODY_FPC_REBASE = data::first_person_controller::proposed::function::REBASE.rva;
        PFBODY_FPC_REBASE_SLOT = data::first_person_controller::slot::REBASE.0;
        PFBODY_FPC_REBASE_SIZE = data::first_person_controller::proposed::function::REBASE.size;
        PFBODY_ROOM_HANDLER = data::entity::proposed::function::TRANSPORT_TO_ROOM_AT_OFFSET.rva;
        PFBODY_ROOM_SIZE = data::entity::proposed::pin::TRANSPORT_TO_ROOM_AT_OFFSET_WHOLE.size;
        PFBODY_ROOM_ENTRY = data::player::global::VTABLE.rva as usize + data::entity::proposed::slot::TRANSPORT_TO_ROOM_AT_OFFSET.offset();
        PFBODY_PARENT_SLOT_OFFSET = PARENT_SLOT_OFFSET;
        PFBODY_PARENT_ENTRY = data::player::global::VTABLE.rva as usize + PARENT_SLOT_OFFSET as usize;
        PFBODY_PARENT_HANDLER = data::player::proposed::function::CHANGE_PARENT.rva;
    }
    layouts {
        type pslot_slot = SlotRecord {};
    }
}
