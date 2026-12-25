//! What the C unit sees of pilot bomb while C code still reads it (tools/dev/rust_shell.py): the Move the kept C
//! part swaps into U::BombLauncher's vtable (by this C name), pilot_stock's capture, the tests' byte helpers,
//! the row, the Lua methods; the kept C part's state (arming, X4's original Move), the neighbours' C it reads
//! and calls (pilot_slots, pilot_fire, pilot_stock, pilot_stock_view, pilot_native, ui_replay, hit_native,
//! world_identity, scan_long).
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    CLASS_MINDLESS, CLASS_NONE, CLASS_OTHER, CLASS_PLAYER, CLASSES, EVENTS_MAX, Event, PICK_BYTES, Record,
    STOP_REASON,
};
use super::{launcher_find, lua_export, move_apply, pick_read, status_write};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;
/// pilot_fire's mindless shoot controller vtable (its PFIRE_MINDLESS_VTABLE).
pub const MINDLESS_VTABLE: u32 = 0x2b7cf68;

/// In place of the launcher's slot walk (tests' pbomb_slot_test).
pub type SlotTestFn = extern "C" fn(*mut u8) -> c_uint;
/// In place of the portable ID's lookup (tests' pbomb_find_test).
pub type FindTestFn = extern "C" fn(u64) -> *mut u8;
/// In place of the slot scope's entry (tests' pbomb_enter_test).
pub type EnterTestFn = extern "C" fn(c_uint) -> c_int;
/// In place of the slot scope's end (tests' pbomb_leave_test).
pub type LeaveTestFn = EnterTestFn;
/// In place of world_identity's portable ID (tests' pbomb_portable_test).
pub type PortableTestFn = extern "C" fn(u64) -> u64;
/// In place of the soft target's object (tests' pbomb_target_test).
pub type TargetTestFn = extern "C" fn(*mut u8) -> *mut u8;

/// One slot's recorded pick of a tick (pilot_stock's pstk_pick_state, read field by field).
pub struct PickState {
    /// The tick it belongs to.
    pub tick: u64,
    /// Its portable ID (0 none).
    pub pick: u64,
    /// The point.
    pub point: [f32; 4],
    /// The vector.
    pub vector: [f32; 4],
    /// The distance.
    pub distance: f32,
}

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// Slot i's (0-based) recorded pick.
pub fn stock_pick(i: u32) -> PickState {
    PickState {
        tick: pick_tick(i),
        pick: pick_id(i),
        point: [0, 1, 2, 3].map(|j| pick_point(i, j)),
        vector: [0, 1, 2, 3].map(|j| pick_vector(i, j)),
        distance: pick_distance(i),
    }
}

/// The tests' slot walk.
pub fn call_slot_test(test: SlotTestFn, launcher: Address) -> u32 {
    test(launcher.as_c())
}

/// The tests' lookup.
pub fn call_find_test(test: FindTestFn, pick: u64) -> Address {
    at(test(pick))
}

/// The tests' scope entry or end.
pub fn call_scope_test(test: EnterTestFn, k: u32) -> c_int {
    test(k)
}

/// The tests' portable ID.
pub fn call_portable_test(test: PortableTestFn, runtime: u64) -> u64 {
    test(runtime)
}

/// The tests' soft target.
pub fn call_target_test(test: TargetTestFn, player: Address) -> Address {
    at(test(player.as_c()))
}

/// Inside the pilot window: pilot_native live and the tick in [pilot_start, pilot_stop).
pub fn live_window() -> bool {
    live_window_c() != 0
}

/// pilot_stock's transform function is set.
pub fn transform_set() -> bool {
    transform_set_c() != 0
}

/// pilot_stock's zone function is set.
pub fn zone_set() -> bool {
    zone_set_c() != 0
}

/// An identity matrix with `object`'s transform in `space` applied (pstk_identity + pstk_fn.transform, which
/// C calls unchecked here).
pub fn frame_of(object: Address, space: Address) -> [f32; 16] {
    let mut t = [0.0f32; 16];
    identity(t.as_mut_ptr());
    transform(object, t.as_mut_ptr(), space);
    t
}

/// pstk_apply(t, p): `p` through the matrix.
pub fn apply(t: &[f32; 16], p: &[f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    apply_c(t.as_ptr(), p.as_ptr(), out.as_mut_ptr());
    out
}

/// srow_done("pilot_bomb_status", out, sizeof out, n).
pub fn row_done(out: &mut [u8], n: i32) -> i32 {
    row_done_c(out.as_mut_ptr().cast::<c_char>(), out.len(), n)
}

x4::c_api! {
    module "players/slots/pilot_bomb" prefix x4pbomb;
    state {
        pbomb_moves: Volatile<i64> = STATE.counts.moves;
        pbomb_elsewhere: Volatile<i64> = STATE.counts.elsewhere;
        pbomb_other: Volatile<i64> = STATE.counts.other;
        pbomb_idle: Volatile<i64> = STATE.counts.idle;
        pbomb_refused: Volatile<i64> = STATE.counts.refused;
        pbomb_slots: [Volatile<i64>; 9] = STATE.counts.slots;
        pbomb_shots: [Volatile<i64>; 9] = STATE.counts.shots;
        pbomb_detonations: [Volatile<i64>; 9] = STATE.counts.detonations;
        pbomb_picks: [Volatile<i64>; 9] = STATE.counts.picks;
        pbomb_pick_lost: Volatile<i64> = STATE.counts.pick_lost;
        pbomb_leave_fails: Volatile<i64> = STATE.counts.leave_fails;
        pbomb_captured: Volatile<i64> = STATE.counts.captured;
        pbomb_capture_none: Volatile<i64> = STATE.counts.capture_none;
        pbomb_capture_unportable: Volatile<i64> = STATE.counts.capture_unportable;
        pbomb_capture_from: [Volatile<i64>; 2] = STATE.counts.capture_from;
        pbomb_capture_script: Volatile<i64> = STATE.counts.capture_script;
        pbomb_classes: [Volatile<i64>; 4] = STATE.counts.classes;
        pbomb_script: c_int = STATE.script;
        pbomb_slot_test: Option<extern "C" fn(*mut u8) -> c_uint> = STATE.tests.slot;
        pbomb_find_test: Option<extern "C" fn(u64) -> *mut u8> = STATE.tests.find;
        pbomb_thread_any: c_int = STATE.tests.thread_any;
        pbomb_live_any: c_int = STATE.tests.live_any;
        pbomb_enter_test: Option<extern "C" fn(c_uint) -> c_int> = STATE.tests.enter;
        pbomb_leave_test: Option<extern "C" fn(c_uint) -> c_int> = STATE.tests.leave;
        pbomb_portable_test: Option<extern "C" fn(u64) -> u64> = STATE.tests.portable;
        pbomb_target_test: Option<extern "C" fn(*mut u8) -> *mut u8> = STATE.tests.target;
    }
    functions {
        fn pbomb_move(launcher: *mut c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) =
            move_apply::launcher_move(at(launcher), at(a2), at(a3), at(a4));
        fn pbomb_bytes(out: *mut u8) = at(out).store_plain(move_apply::trigger_bytes());
        fn pbomb_set_bytes(bytes: *const u8) = move_apply::set_trigger_bytes(at(bytes).load_plain::<[u8; 4]>());
        fn pbomb_singleton() -> *mut u8 = launcher_find::singleton().as_c();
        fn pbomb_capture_pick(record: *mut Record) -> c_int = pick_read::capture_pick(at(record));
        fn pbomb_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_pilot_bomb = lua_export::pilot_bomb;
        lua_pilot_bomb_script = lua_export::pilot_bomb_script;
        lua_pilot_bomb_status = lua_export::pilot_bomb_status;
    }
    imports {
        fn installed() -> c_int = "pbomb_installed";
        fn why() -> CText = "pbomb_why";
        fn check_why() -> CText = "pbomb_check_why";
        fn note_scope_leave() = "({ if (!strcmp(pbomb_check_why, \"-\")) { pbomb_check_why = \"scope_leave\"; } })";
        fn arm() -> c_int = "pbomb_arm()";
        fn accept_ui() -> c_int = "accept_ui()";
        fn call_original(launcher: Address, a2: Address, a3: Address, a4: Address) =
            "pbomb_original(launcher, a2, a3, a4)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn ui_thread() -> c_uint = "ui_thread";
        fn issued() -> u64 = "stats.issued";
        fn live_window_c() -> c_int = "pnat_is_live() && stats.issued >= pilot_start && stats.issued < pilot_stop";
        fn slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn slot_dead(i: c_uint) -> c_int = "pilot_slots[i].dead != 0";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn fire_under(component: Address, ship: Address) -> c_int = "pfire_under(component, ship)";
        fn fire_find(runtime: u64) -> Address = "(unsigned char *)pfire_find(runtime)";
        fn runtime_of(pick: u64) -> u64 = "hitn_runtime_of(pick)";
        fn portable(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn replay_slot_player(k: c_uint) -> Address = "(unsigned char *)uirep_slot_player(k)";
        fn fire_tick(i: c_uint) -> u64 = "pstk_fire_tick[i]";
        fn fire_on(i: c_uint) -> c_int = "pstk_fire_on[i] != 0";
        fn fire2_on(i: c_uint) -> c_int = "pstk_fire2_on[i] != 0";
        fn scan_long_on(k: c_uint) -> c_int = "scl_mode_on(k)";
        fn pick_tick(i: c_uint) -> u64 = "pstk_picks[i].tick";
        fn pick_id(i: c_uint) -> u64 = "pstk_picks[i].pick";
        fn pick_point(i: c_uint, j: c_uint) -> f32 = "pstk_picks[i].point[j]";
        fn pick_vector(i: c_uint, j: c_uint) -> f32 = "pstk_picks[i].vector[j]";
        fn pick_distance(i: c_uint) -> f32 = "pstk_picks[i].distance";
        fn set_record_pick(record: Address, pick: u64) = "(void)(((pstk_record *)record)->pick = pick)";
        fn set_record_point(record: Address, i: c_uint, value: f32) =
            "(void)(((pstk_record *)record)->pick_point[i] = value)";
        fn set_record_vector(record: Address, i: c_uint, value: f32) =
            "(void)(((pstk_record *)record)->pick_vector[i] = value)";
        fn set_record_distance(record: Address, value: f32) =
            "(void)(((pstk_record *)record)->pick_distance = value)";
        fn view_slot_player() -> Address = "pview_slot_player";
        fn view_slot_target() -> u64 = "pview_slot_target";
        fn replay_carries_targets() -> c_int = "(uirep_families & UIREP_FAMILY_TARGET) != 0";
        fn native_player() -> Address = "pnat_player()";
        fn pick_crowded() -> i64 = "(int64_t)pbomb_pick_crowded";
        fn transform_set_c() -> c_int = "pstk_fn.transform != NULL";
        fn zone_set_c() -> c_int = "pstk_fn.zone != NULL";
        fn zone_of(player: Address) -> Address = "pstk_fn.zone(player)";
        fn identity(t: *mut f32) = "pstk_identity(t)";
        fn transform(object: Address, t: *mut f32, space: Address) = "pstk_fn.transform(object, t, space, 0)";
        fn apply_c(t: *const f32, p: *const f32, out: *mut f32) = "pstk_apply(t, p, out)";
        fn row_done_c(out: *mut c_char, cap: usize, n: c_int) -> c_int = "srow_done(\"pilot_bomb_status\", out, cap, n)";
    }
    constants {
        PBOMB_STOP_REASON = STOP_REASON;
        PBOMB_CLASS_NONE = CLASS_NONE;
        PBOMB_CLASS_PLAYER = CLASS_PLAYER;
        PBOMB_CLASS_MINDLESS = CLASS_MINDLESS;
        PBOMB_CLASS_OTHER = CLASS_OTHER;
        PBOMB_CLASSES = CLASSES;
        PBOMB_PICK_BYTES = PICK_BYTES;
        PILOT_SLOTS = PLAYER_SLOTS;
        PSTK_EVENTS_MAX = EVENTS_MAX;
        PFIRE_MINDLESS_VTABLE = MINDLESS_VTABLE;
        PBOMB_CONTROLLER_VTABLE = x4::data::player_bomb_launcher_shoot_controller::global::VTABLE.rva;
        PBOMB_FIRE_KEYS = x4::data::player_input::global::TRIGGER_PRIMARY_KEYS.rva;
        PBOMB_FIRE_AXES = x4::data::player_input::global::TRIGGER_PRIMARY_AXES.rva;
        PBOMB_FIRE2_KEYS = x4::data::player_input::global::TRIGGER_SECONDARY_KEYS.rva;
        PBOMB_FIRE2_AXES = x4::data::player_input::global::TRIGGER_SECONDARY_AXES.rva;
        PBOMB_UNIVERSE = x4::data::universe::global::INSTANCE.rva;
        PBOMB_PLAYER = x4::data::universe::PLAYER.offset;
        PBOMB_PICK = x4::data::player::PICK_POINT;
        PBOMB_CURSOR_PICK = x4::data::player::CURSOR_PICK;
        PBOMB_SOFT_TARGET = x4::data::player::proposed::SOFT_TARGET;
        PBOMB_PICK_VECTOR = x4::data::player_pick::proposed::VECTOR;
        PBOMB_PICK_DISTANCE = x4::data::player_pick::proposed::DISTANCE_20;
        PBOMB_PICK_COMPONENT = x4::data::player_pick::proposed::COMPONENT_28;
        PBOMB_ID = x4::data::component::RUNTIME_ID.offset;
        PBOMB_CONTROLLER = x4::data::weapon::SHOOT_CONTROLLER;
    }
    layouts {
        type pstk_event = Event { kind: kind, id: id, value: value };
        type pstk_record = Record { flags: flags, capture16: capture16, cursor: cursor, aim: aim, steer: steer,
            view: view, fov: fov, target: target, count: count, events: events, pick: pick, pick_point: pick_point,
            pick_vector: pick_vector, pick_distance: pick_distance, has_ledger: has_ledger, ledger: ledger };
    }
    c_includes {
        "players/slots/pilot_bomb/c_shared_lookups.h";
        "players/slots/pilot_bomb/c_kept.h";
    }
}
