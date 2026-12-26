//! What the C unit sees of pilot teleport while C code still reads it (tools/dev/rust_shell.py): the handler X4
//! calls through U::Player's slot 76, the board and the key pilot_death calls, the pass and the restore pilot_native
//! calls; the neighbours' C it reads and calls (pilot_slots, pilot_death, pilot_foot_slots, pilot_foot_body,
//! pilot_native, pilot_stock, pilot_helm, script_rng's slot swap); X4's functions as C's typed pointers.
use core::ffi::c_void;
use core::ptr;

use x4::c::*;
use x4::{Address, CText, data};

use super::move_apply::Teleport;
use super::state::STATE;
use super::types::{DIGEST_DOMAIN, ROW, ROWS, STOP_REASON, TeleportSlot};
use super::{board_apply, event_resolve, lua_export, pins_verify, rows_write, session_arm, session_restore};
use super::{status_write, takeover_verify, undock_apply};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30); players 2..N are the module's.
pub const PLAYER_SLOTS: usize = 8;
/// Ticks before the session's start the seats are taken (pilot_inputs' PILOT_SUPPRESS_LEAD).
pub const SUPPRESS_LEAD_TICKS: u64 = 3;

/// X4's teleport handler, U::Player's slot 76 (C's ptele_fn): self, target, time, room, place, control, posted, bare.
pub type HandlerFn = extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, *mut c_void, u8, u8, u8);
/// X4's room handler (pilot_foot_body's pfbody_room_fn): self, target, time, room, place, a, b.
pub type RoomFn = extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, *mut c_void, u8, u8);
/// X4's camera setter (the universe's shown camera and the UI's notice).
pub type SetCameraFn = extern "C" fn(*mut c_void);
/// A room's yes/no (tests' stand-in for accepts_teleport, and the room's own entry).
pub type RoomOkFn = extern "C" fn(*mut c_void) -> u8;
/// The room's accepts_teleport entry (vtable slot 627).
pub type RoomAskFn = extern "C" fn(*mut c_void) -> u8;
/// X4's TeleportTo (C's ptele_teleport_fn): player, target, four flags, time, two pointers, a flag.
pub type TeleportToFn =
    extern "C" fn(*mut c_void, *mut c_void, u8, u8, u8, u8, f64, *mut c_void, *mut c_void, u8) -> u8;
/// X4's may-teleport (C's ptele_may_fn): player, target, control position, 1; 1 = X4 may take the player there.
pub type MayFn = extern "C" fn(*mut c_void, *mut c_void, u8, u8) -> c_int;
/// The UI's notice of an action (C's ptele_notice_fn): owner, action, state, kind, data.
pub type NoticeFn = extern "C" fn(*mut c_void, c_uint, c_uint, c_uint, *mut c_void);
/// A component's Kill (pilot_death's hitn_kill_fn): object, method, killer, time.
pub type KillFn = extern "C" fn(*mut c_void, c_uint, *mut c_void, f64);

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// An address as C's `void *`.
fn void(address: Address) -> *mut c_void {
    address.as_c().cast::<c_void>()
}

/// The handler's arguments after `self` as one event.
#[allow(clippy::too_many_arguments)]
fn teleport(
    target: *mut c_void,
    time: f64,
    room: *mut c_void,
    place: *mut c_void,
    control: u8,
    posted: u8,
    bare: u8,
) -> Teleport {
    Teleport { target: at(target), time, room: at(room), place: at(place), control, posted, bare }
}

/// ptele_original when a test set it, else X4's on_teleport, called with the event (ptele_x4).
pub fn call_handler(entity: Address, event: &Teleport) {
    let handler = STATE
        .functions
        .original
        .get()
        .unwrap_or_else(|| data::player::proposed::function::ON_TELEPORT.as_c_fn());
    handler(
        void(entity),
        void(event.target),
        event.time,
        void(event.room),
        void(event.place),
        event.control,
        event.posted,
        event.bare,
    );
}

/// ptele_room_handler is set.
pub fn room_handler_set() -> bool {
    STATE.functions.room_handler.get().is_some()
}

/// ptele_room_handler(self, target, time, room, place, 1, 1): X4 puts the player in the room at the place.
pub fn call_room_handler(entity: Address, target: Address, time: f64, room: Address, place: Address) {
    let handler = STATE.functions.room_handler.get().expect("ptele_room_handler");
    handler(void(entity), void(target), time, void(room), void(place), 1, 1);
}

/// ptele_room_ok_test is set.
pub fn room_ok_test_set() -> bool {
    STATE.functions.room_ok_test.get().is_some()
}

/// ptele_room_ok_test(room).
pub fn room_ok_test(room: Address) -> u8 {
    STATE.functions.room_ok_test.get().expect("ptele_room_ok_test")(void(room))
}

/// The room's accepts_teleport entry called on the room.
pub fn call_room_ask(ask: RoomAskFn, room: Address) -> u8 {
    ask(void(room))
}

/// ptele_set_camera is set.
pub fn set_camera_set() -> bool {
    STATE.functions.set_camera.get().is_some()
}

/// ptele_set_camera(camera).
pub fn call_set_camera(camera: Address) {
    STATE.functions.set_camera.get().expect("ptele_set_camera")(void(camera));
}

/// ptele_teleport_to is set.
pub fn teleport_to_set() -> bool {
    STATE.functions.teleport_to.get().is_some()
}

/// ptele_teleport_to(player, ship, 0, 1, 0, 1, now, NULL, NULL, 0): X4 stands the player in the ship.
pub fn call_teleport_to(player: Address, ship: Address, now: f64) {
    let teleport_to = STATE.functions.teleport_to.get().expect("ptele_teleport_to");
    let _ = teleport_to(void(player), void(ship), 0, 1, 0, 1, now, ptr::null_mut(), ptr::null_mut(), 0);
}

/// ptele_may is set.
pub fn may_set() -> bool {
    STATE.functions.may.get().is_some()
}

/// ptele_may(player, ship, 0, 1).
pub fn call_may(player: Address, ship: Address) -> c_int {
    STATE.functions.may.get().expect("ptele_may")(void(player), void(ship), 0, 1)
}

/// ptele_notice is set.
pub fn notice_set() -> bool {
    STATE.functions.notice.get().is_some()
}

/// ptele_notice(owner, action, state, kind, data).
pub fn call_notice(owner: Address, action: u32, state: u32, kind: u32, text: Address) {
    STATE.functions.notice.get().expect("ptele_notice")(void(owner), action, state, kind, void(text));
}

/// A component's Kill(object, method, NULL, now).
pub fn call_kill(kill: KillFn, object: Address, method: u32, now: f64) {
    kill(void(object), method, ptr::null_mut(), now);
}

/// Slot `slot`'s noted place, as C hands ptele_slots[k].board_place to X4.
pub fn board_place(slot: u32) -> Address {
    at(field_pointer::<BoardPlaceC, _>(&STATE.slots[slot as usize].board_place))
}

/// The C view of a noted place (float[16]).
type BoardPlaceC = super::types::BoardPlace;

/// C's NULL-or-text of the taken rows: the module's buffer, or NULL when there was nothing.
fn taken_rows() -> *const c_char {
    if rows_write::take_rows() {
        field_pointer::<[u8; super::types::TAKEN], _>(&STATE.rows.taken).cast::<c_char>()
    } else {
        ptr::null()
    }
}

x4::c_api! {
    module "players/slots/pilot_teleport" prefix x4ptele;
    state {
        ptele_original: Option<extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, *mut c_void, u8, u8, u8)> = STATE.functions.original;
        ptele_room_handler: Option<extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, *mut c_void, u8, u8)> = STATE.functions.room_handler;
        ptele_set_camera: Option<extern "C" fn(*mut c_void)> = STATE.functions.set_camera;
        ptele_room_ok_test: Option<extern "C" fn(*mut c_void) -> u8> = STATE.functions.room_ok_test;
        ptele_teleport_to: Option<extern "C" fn(*mut c_void, *mut c_void, u8, u8, u8, u8, f64, *mut c_void, *mut c_void, u8) -> u8> = STATE.functions.teleport_to;
        ptele_may: Option<extern "C" fn(*mut c_void, *mut c_void, u8, u8) -> c_int> = STATE.functions.may;
        ptele_notice: Option<extern "C" fn(*mut c_void, c_uint, c_uint, c_uint, *mut c_void)> = STATE.functions.notice;
        ptele_armed: c_int = STATE.armed;
        ptele_room_entry: c_int = STATE.room_entry;
        ptele_installed: c_int = STATE.installed;
        ptele_pins_checked: c_int = STATE.pins_checked;
        ptele_failed_slot: c_uint = STATE.failed_slot;
        ptele_picker_slot: c_uint = STATE.picker_slot;
        ptele_picker_tick: u64 = STATE.picker_tick;
        ptele_stage: CText = STATE.stage;
        ptele_why: CText = STATE.why;
        ptele_applied: Volatile<i64> = STATE.counts.applied;
        ptele_held: Volatile<i64> = STATE.counts.held;
        ptele_refused: Volatile<i64> = STATE.counts.refused;
        ptele_passed: Volatile<i64> = STATE.counts.passed;
        ptele_cameras_back: Volatile<i64> = STATE.counts.cameras_back;
        ptele_taken_off: Volatile<i64> = STATE.counts.taken_off;
        ptele_kept: Volatile<i64> = STATE.counts.kept;
        ptele_digest: u64 = STATE.digest;
        ptele_slots: [TeleportSlot; 9] = STATE.slots;
        ptele_board_noted: Volatile<i64> = STATE.counts.board_noted;
        ptele_board_done: Volatile<i64> = STATE.counts.board_done;
        ptele_board_gone: Volatile<i64> = STATE.counts.board_gone;
        ptele_keys: Volatile<i64> = STATE.counts.keys;
        ptele_keys_moved: Volatile<i64> = STATE.counts.keys_moved;
        ptele_keys_none: Volatile<i64> = STATE.counts.keys_none;
        ptele_keys_refused: Volatile<i64> = STATE.counts.keys_refused;
        ptele_keys_busy: Volatile<i64> = STATE.counts.keys_busy;
    }
    functions {
        fn ptele_handler(entity: *mut c_void, target: *mut c_void, time: f64, room: *mut c_void, place: *mut c_void,
                         control: u8, posted: u8, bare: u8) =
            event_resolve::handle(at(entity), &teleport(target, time, room, place, control, posted, bare));
        fn ptele_take_rows() -> *const c_char = taken_rows();
        fn ptele_pass(tick: u64) -> c_int = flag(takeover_verify::pass(tick));
        fn ptele_restore() = session_restore::restore();
        fn ptele_moved(k: c_uint) = takeover_verify::moved(k);
        fn ptele_board_on() -> c_int = flag(board_apply::board_on());
        fn ptele_board(k: c_uint) -> c_int = flag(board_apply::board(k));
        fn ptele_picker_request(k: c_uint) = undock_apply::picker_request(k);
        fn ptele_picker_take() -> c_int = flag(undock_apply::picker_take());
        fn ptele_undock_key(k: c_uint) -> c_int = flag(undock_apply::undock_key(k));
        fn ptele_pins() -> c_int = flag(pins_verify::pins());
        fn ptele_arm_using() -> c_int = flag(session_arm::arm_using());
        fn ptele_arm(entry: c_int) -> c_int = flag(session_arm::arm(entry != 0));
        fn ptele_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_pilot_teleport = lua_export::pilot_teleport;
        lua_pilot_teleport_frame = lua_export::pilot_teleport_frame;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn image_base() -> Address = "pnat_base";
        fn issued() -> u64 = "stats.issued";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn failed() -> c_int = "ptele_failed";
        fn set_failed(on: c_int) = "(void)(ptele_failed = on)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn arm_why_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_teleport:%x\", rva)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn swap_entry_in() -> c_int = "script_rng_slot_swap(PTELE_ENTRY, X4P(PTELE_HANDLER), (void *)ptele_handler)";
        fn swap_entry_out() -> c_int = "script_rng_slot_swap(PTELE_ENTRY, (void *)ptele_handler, X4P(PTELE_HANDLER))";
        fn entry_ours() -> c_int = "*(void *volatile *)(X4P(PTELE_ENTRY)) == (void *)ptele_handler";
        fn set_moved_note() = "(void)(pslot_moved_note = ptele_moved)";
        fn set_fade_site() = "(void)(ptele_fade_site = 1)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn blocks_stand(slot: c_uint) -> c_int = "cvo_blocks_stand(slot)";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn p1() -> Address = "pslot_p1";
        fn slot_mask() -> c_uint = "pslot_mask";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking != 0";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_room(k: c_uint) -> Address = "pslots[k].room";
        fn set_walk_room(k: c_uint, room: Address) = "(void)(pslots[k].walk_room = room)";
        fn clear_slot_post(k: c_uint) = "(void)(pslots[k].docked = 0, pslots[k].at_post = 0, pslots[k].aboard = NULL)";
        fn clear_seat_vector(k: c_uint) =
            "(void)(pslots[k].post < PSLOT_VEC_MAX - 1 ? (pslots[k].vector[pslots[k].post] = NULL) : NULL)";
        fn slot_at(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn slot_ship_dying(k: c_uint) -> c_int = "pslot_ship_dying(&pslots[k])";
        fn slot_dead(k: c_uint) -> c_int = "pilot_slots[k - 1].dead != 0";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn leave_named(why: CText) -> CText = "pslot_leave_named(why)";
        fn slot_release(k: c_uint) -> c_int = "pslot_release(k)";
        fn slot_why() -> CText = "pslot_why";
        fn slot_listed(component: Address) -> c_int = "pslot_listed(component)";
        fn set_seat_untaken(on: c_int) = "(void)(pslot_seat_untaken = on)";
        fn set_helm_board(on: c_int) = "(void)(phelm_board = on)";
        fn death_armed() -> c_int = "pdeath_armed";
        fn death_out(k: c_uint) -> c_int = "(int)pdeath_slots[k - 1].out";
        fn death_lost(k: c_uint) -> c_int = "pdeath_slots[k - 1].lost != 0";
        fn death_home_done(k: c_uint) = "(void)(pdeath_slots[k - 1].out = 0, pdeath_slots[k - 1].home = 0, pdeath_slots[k - 1].suit = 0, pdeath_slots[k - 1].ask = pdeath_slots[k - 1].ranged = 0, pdeath_slots[k - 1].dock_tick = 0, pdeath_slots[k - 1].arrive = 0, pdeath_slots[k - 1].arrive_room = NULL)";
        fn set_death_why(why: CText) = "(void)(pdeath_why = why)";
        fn death_home(k: c_uint) -> u64 = "pdeath_slots[k - 1].home";
        fn home_ship(k: c_uint) -> Address = "pvehk_home_ship(k)";
        fn under(component: Address, ship: Address) -> c_int = "uics_under(component, ship)";
        fn seat_as(k: c_uint, runtime: u64, event: CText, standing: c_int) -> c_int = "pvehk_seat_as(k, runtime, event, standing)";
        fn seat_room(k: c_uint, room: Address, event: CText) -> c_int = "pvehk_seat_room(k, room, event)";
        fn vehicle_where(k: c_uint, object: &mut u64, room: &mut u64) = "pvehk_where(k, object, room)";
        fn control_of(object: Address, id: &mut u64, cls: &mut c_uint) = "pvehk_control_of(object, id, cls)";
        fn control_id(k: c_uint, started: c_int, id: u64, cls: c_uint) = "pvehk_control_id(k, started, id, cls)";
        fn events_more() -> c_int = "pvehk_events_more";
        fn events_on() -> c_int = "pvehk_events_on";
        fn event_test() -> c_int = "pvehk_event_test != 0";
        fn event_teleported(k: c_uint, was: u64, is: u64, flag: u8, now: f64) = "pvehk_event_now_flag(k, PVEHK_EVENT_TELEPORT, PVEHK_EVENT_TELEPORT_SIZE, was, is, flag, now)";
        fn event_post_object(player: Address, was: u64, is: u64, now: f64) = "pvehk_event_post(player, PVEHK_EVENT_OBJECT, was, is, now)";
        fn event_post_room(player: Address, was: u64, is: u64, now: f64) = "pvehk_event_post(player, PVEHK_EVENT_ROOM, was, is, now)";
        fn foot_armed() -> c_int = "pfslot_armed";
        fn walking_fpc(k: c_uint) -> Address = "pfslot_walking_fpc(k)";
        fn foot_stand(k: c_uint, now: f64) -> c_int = "pfslot_stand(k, now, 0, NULL)";
        fn foot_why() -> CText = "pfslot_why";
        fn body_armed() -> c_int = "pfbody_armed";
        fn body_mask() -> c_uint = "pfbody_mask";
        fn body_no_camera() -> Address = "pfbody_no_camera";
        fn body_why() -> CText = "pfbody_why";
        fn body_release(k: c_uint) -> c_int = "pfbody_release_slot(k)";
        fn body_calls_set() -> c_int = "pfbody_connect != NULL && pfbody_filter != NULL";
        fn body_call(k: c_uint, fault: &mut c_int) -> CText = "pfbody_call(&pslots[k], NULL, fault)";
        fn body_park_call(k: c_uint, fault: &mut c_int) -> CText = "pfbody_park_call(&pslots[k], fault)";
        fn body_call_into(k: c_uint, target: Address, fault: &mut c_int) -> CText = "pfbody_call(&pslots[k], target, fault)";
        fn body_guarded(k: c_uint, target: Address, fault: &mut c_int, deliver: Address, context: Address) -> CText = "pfbody_guarded(&pslots[k], target, fault, (pfbody_delivery_fn)(void *)deliver, context)";
        fn body_park_in(k: c_uint, room: Address, level: c_int) = "pfbody_park_in(&pslots[k], room, level)";
        fn body_entry_calls_set() -> c_int = "pfbody_mark != NULL && pfbody_attention != NULL";
        fn fpc_rescene_at(fpc: Address, destination: Address) = "vsc_fpc_rescene_at(fpc, destination)";
        fn body_parent(k: c_uint) -> Address = "pfbody_parent(&pslots[k])";
        fn up_id(component: Address, cls: c_int) -> u64 = "pfbody_up_id(component, cls)";
        fn room_notice(k: c_uint, old: Address, room: Address) = "pfbody_room_notice(k, old, room)";
        fn arrival_note(k: c_uint, room: Address) = "vsc_arrival_note(k, room)";
        fn time_set() -> c_int = "pnat_fn.time != NULL";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time(out)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PILOT_SUPPRESS_LEAD = SUPPRESS_LEAD_TICKS;
        PTELE_STOP_REASON = STOP_REASON;
        PTELE_DOMAIN = DIGEST_DOMAIN;
        PTELE_ROWS = ROWS;
        PTELE_ROW = ROW;
        PTELE_ENTRY = data::player::proposed::site::VTABLE_TELEPORT_ENTRY.rva;
        PTELE_HANDLER = data::player::proposed::function::ON_TELEPORT.rva;
        PTELE_DISPATCH_SLOT = data::teleport_event::proposed::global::VTABLE_DISPATCH_ENTRY.rva;
        PTELE_DISPATCH = data::teleport_event::function::DISPATCH.rva;
        PTELE_SET_CAMERA = data::universe::proposed::function::SET_CAMERA.rva;
        PTELE_ROOM_FLAG = data::room::proposed::TELEPORT_REFUSED.offset;
        PTELE_ROOM_ASK = data::room::slot::ACCEPTS_TELEPORT.0;
        PTELE_TELEPORT_TO = data::player::proposed::function::TELEPORT_TO.rva;
        PTELE_MAY_TELEPORT = data::player::proposed::function::MAY_TELEPORT_TO.rva;
        PTELE_NOTICE = data::ui::proposed::function::NOTICE_ACTION.rva;
        PTELE_NOTICE_OWNER = data::input::global::FEEDBACK_MANAGER.rva;
        PTELE_NOTICE_DATA = data::string::global::EMPTY_STRING.rva;
        PFBODY_ROOM_HANDLER = data::entity::proposed::pin::TRANSPORT_TO_ROOM_AT_OFFSET_WHOLE.rva;
        PFBODY_ROOM_SIZE = data::entity::proposed::pin::TRANSPORT_TO_ROOM_AT_OFFSET_WHOLE.size;
        PFBODY_LIFECYCLE = data::component::LIFECYCLE;
        PFBODY_PLACED = data::component::IN_UNIVERSE.offset;
        PFBODY_CAMERA = data::player::CAMERA;
        PFBODY_CAMERAS = data::universe::proposed::ACTIVE_CAMERA;
        PFSLOT_CONVERSATION = data::conversation_manager::global::INSTANCE.rva;
        VPL_UNIVERSE = data::universe::global::INSTANCE.rva;
        PDEATH_KILL_SLOT = data::component::slot::KILL.0;
        PDEATH_KILL_REMOVED = data::component::proposed::KILL_METHOD_REMOVED;
        PVEHK_FADE = data::player::proposed::site::UPDATE_TELEPORT_FADE_CALL.target;
        PVEHK_FADE_RET_TELEPORT = data::player::proposed::UPDATE_FADE_RETURN;
    }
    layouts {
        type ptele_slot = TeleportSlot { applied: applied, held: held, room: room, board: board, board_flag: board_flag, board_room: board_room, board_id: board_id, board_tick: board_tick, board_place: board_place };
    }
}
