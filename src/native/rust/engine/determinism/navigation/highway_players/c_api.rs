//! What the C unit sees of Highway players while C code still reads it (tools/dev/rust_shell.py): the fifteen rules
//! the kept C part's trampolines call (c_kept.h), X4's functions with raw pointers, and the C neighbours.
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::sync::atomic::Ordering;

use crate::win_ffi::c_long;
use x4::c::{Volatile, flag};
use x4::{Address, CText, Row};

use super::lua_export;
use super::records_find::find_record;
use super::records_set::set_record;
use super::rules_resolve::{resolve_id, resolve_out};
use super::state::STATE;
use super::status_write::write_status;
use super::take_set;
use super::types::{DEPTH, RECORDS, Record, STOP_REASON, context, kind};

/// Player slots 1..N (pilot_slots' PILOT_SLOTS; compared with C at start).
pub const PLAYER_SLOTS: u32 = 8;

/// X4's out-pointer answer (rcx unused, rdx the out slot): returns the out slot (C's hwp_out_fn).
pub type OutFn = extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut *mut c_void;
/// X4's runtime-ID answer (rcx): the ID (C's hwp_id_fn).
pub type IdFn = extern "C" fn(*mut c_void) -> u64;
/// X4's call for its player's ship: out of a scene's traffic (rcx the scene, rdx the ship; C's hwp_leave_fn).
pub type LeaveFn = extern "C" fn(*mut c_void, *mut c_void);
/// A test's stand-in for the seated slot ship (C's hwp_slot_ship).
pub type SlotShipFn = Option<extern "C" fn(c_uint) -> *mut u8>;

/// X4's functions the rules call and the highway vtable they compare, or a test's (C's hwp_fns; the kept C pins
/// fill it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The camera anchor's controllable.
    pub camera: Option<OutFn>,
    /// X4's player's ship.
    pub ship: Option<OutFn>,
    /// X4's player's runtime ID.
    pub id: Option<IdFn>,
    /// U::Highway's vtable.
    pub highway_vt: *const u8,
    /// A ship out of a scene's traffic (called by the kept C, hwp_free_ship).
    pub leave_scene: Option<LeaveFn>,
}

impl Functions {
    /// The highway vtable as a number to compare with an object's first word.
    pub fn highway_vt(self) -> usize {
        self.highway_vt as usize
    }
}

/// None filled yet (C's zeroed static).
pub const NO_FUNCTIONS: Functions =
    Functions { camera: None, ship: None, id: None, highway_vt: core::ptr::null(), leave_scene: None };

/// X4's camera or ship answer (by the site's kind) on the call's own registers: X4's result.
pub fn out_native(site_kind: u32, unused: Address, out: Address) -> Address {
    let functions = STATE.functions.get();
    let function = if site_kind == kind::CAMERA { functions.camera } else { functions.ship };
    let answer = function.expect("highway_players: X4's answer")(unused.as_c().cast(), out.as_c().cast());
    Address::new(answer as usize)
}

/// X4's runtime-ID answer on the call's rcx.
pub fn id_native(rcx: Address) -> u64 {
    STATE.functions.get().id.expect("highway_players: X4's ID answer")(rcx.as_c().cast())
}

/// X4's own call: the ship out of the scene's traffic, back into the highway; false when it faulted (kept C).
pub fn free_ship(scene: Address, ship: Address) -> bool {
    free_ship_c(scene, ship) != 0
}

/// The hand-over's site ours from here on (kept C, hwp_hand_install); false: it is not X4's call.
pub fn install_hand() -> bool {
    install_hand_c() != 0
}

/// The hand-over's site is ours (kept C, c_shared.h).
pub fn hand_installed() -> i32 {
    hand_installed_c()
}

/// Ships kept out of a highway's traffic at a park (kept C, c_shared.h).
pub fn kept_out() -> i64 {
    kept_out_c()
}
/// Ships that were given to it after all: their player left them for good while parked.
pub fn given() -> i64 {
    given_c()
}

/// The ship seated in player slot `k` (the test's stand-in when set), or the one it is taking now; NULL none.
pub fn seated_ship(k: u32) -> Address {
    if k != 0 && STATE.taking.load(Ordering::SeqCst) == k {
        return STATE.taking_ship.get();
    }
    match STATE.slot_ship.get() {
        Some(stand_in) => Address::new(stand_in(k) as usize),
        None => seated_ship_c(k),
    }
}

/// Site `i`'s kind (the kept C table hwp_sites).
pub fn site_kind(i: u32) -> u32 {
    site_kind_c(i)
}

/// Site `i`'s context kind (the kept C table hwp_sites).
pub fn site_context(i: u32) -> u32 {
    site_context_c(i)
}

/// Why the arming or the restore failed (C's hwp_why, c_shared.h).
pub fn why() -> CText {
    CText::from_c(why_c())
}

/// Why the check failed (C's hwp_check_why, c_kept.h).
pub fn check_why() -> CText {
    CText::from_c(check_why_c())
}

/// A Lua method may act now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C arming (c_kept.h): pins, page, sites; true when armed.
pub fn arm() -> bool {
    arm_c() != 0
}

/// C's hwp_out_rule on raw registers.
fn out_rule(
    i: c_uint,
    unused: *mut c_void,
    out: *mut *mut c_void,
    ctx: *mut u8,
    highway: *mut u8,
) -> *mut *mut c_void {
    let answer = resolve_out(
        i,
        Address::new(unused as usize),
        Address::new(out as usize),
        Address::new(ctx as usize),
        Address::new(highway as usize),
    );
    answer.as_c().cast()
}

/// C's hwp_id_rule on raw registers.
fn id_rule(i: c_uint, rcx: *mut c_void, id: u64) -> u64 {
    resolve_id(i, Address::new(rcx as usize), id)
}

x4::c_api! {
    module "determinism/navigation/highway_players" prefix x4hwp;
    state {
        hwp_armed: c_int = STATE.armed;
        hwp_installed: c_int = STATE.installed;
        hwp_records: [Record; 16] = STATE.records;
        hwp_calls: [Volatile<i64>; 3] = STATE.calls;
        hwp_follow: Volatile<i64> = STATE.follow;
        hwp_players: Volatile<i64> = STATE.players;
        hwp_ids: Volatile<i64> = STATE.ids;
        hwp_recorded_count: Volatile<i64> = STATE.recorded;
        hwp_released: Volatile<i64> = STATE.released;
        hwp_full: Volatile<i64> = STATE.full;
        hwp_no_highway: Volatile<i64> = STATE.no_highway;
        hwp_camera_local: Volatile<i64> = STATE.camera_local;
        hwp_local_mask: Volatile<c_long> = STATE.local_mask;
        hwp_last_local_tick: Volatile<i64> = STATE.last_local_tick;
        hwp_stale: Volatile<i64> = STATE.stale;
        hwp_shared: Volatile<i64> = STATE.shared;
        hwp_takes: Volatile<i64> = STATE.takes;
        hwp_freed: Volatile<i64> = STATE.freed;
        hwp_left: Volatile<i64> = STATE.left;
        hwp_fn: Functions = STATE.functions;
        hwp_slot_ship: Option<extern "C" fn(c_uint) -> *mut u8> = STATE.slot_ship;
    }
    functions {
        fn hwp_out_rule(i: c_uint, unused: *mut c_void, out: *mut *mut c_void, ctx: *mut u8, highway: *mut u8)
            -> *mut *mut c_void = out_rule(i, unused, out, ctx, highway);
        fn hwp_id_rule(i: c_uint, rcx: *mut c_void, id: u64) -> u64 = id_rule(i, rcx, id);
        fn hwp_rule_0(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(0, a, b, c, d);
        fn hwp_rule_1(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(1, a, b, c, d);
        fn hwp_rule_2(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(2, a, b, c, d);
        fn hwp_rule_3(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(3, a, b, c, d);
        fn hwp_rule_4(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(4, a, b, c, d);
        fn hwp_rule_5(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(5, a, b, c, d);
        fn hwp_rule_6(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(6, a, b, c, d);
        fn hwp_rule_7(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(7, a, b, c, d);
        fn hwp_rule_8(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(8, a, b, c, d);
        fn hwp_rule_9(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(9, a, b, c, d);
        fn hwp_rule_10(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(10, a, b, c, d);
        fn hwp_rule_11(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(11, a, b, c, d);
        fn hwp_rule_12(a: *mut c_void, b: *mut *mut c_void, c: *mut u8, d: *mut u8) -> *mut *mut c_void =
            out_rule(12, a, b, c, d);
        fn hwp_rule_13(a: *mut c_void, id: u64) -> u64 = id_rule(13, a, id);
        fn hwp_rule_14(a: *mut c_void, id: u64) -> u64 = id_rule(14, a, id);
        fn hwp_record_add(highway: *mut u8, ship: *mut u8) -> c_int =
            flag(set_record(Address::new(highway as usize), Address::new(ship as usize)));
        fn hwp_record_of(highway: *const u8) -> *mut u8 = find_record(Address::new(highway as usize)).as_c();
        fn hwp_take_begin(k: c_uint, ship: *mut u8) -> c_int = flag(take_set::begin(k, Address::new(ship as usize)));
        fn hwp_take_end() = take_set::end();
        fn hwp_status(out: *mut c_char, capacity: usize) -> c_int = write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_highway_players = lua_export::highway_players;
        lua_highway_players_status = lua_export::highway_players_status;
    }
    imports {
        fn first_ship() -> Address = "pilot_slots[0].dead ? NULL : pilot_slots[0].object";
        fn issued() -> u64 = "stats.issued";
        fn seated_ship_c(k: c_uint) -> Address = "(pslots[k].seated && pslots[k].ship ? pslots[k].ship : NULL)";
        fn site_kind_c(i: c_uint) -> c_uint = "hwp_sites[i].kind";
        fn site_context_c(i: c_uint) -> c_uint = "hwp_sites[i].ctx";
        fn why_c() -> *const c_char = "hwp_why";
        fn check_why_c() -> *const c_char = "hwp_check_why";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn arm_c() -> c_int = "hwp_arm()";
        fn free_ship_c(scene: Address, ship: Address) -> c_int = "hwp_free_ship(scene, ship)";
        fn install_hand_c() -> c_int = "hwp_hand_install()";
        fn hand_installed_c() -> c_int = "hwp_hand_installed";
        fn kept_out_c() -> i64 = "hwp_kept_out";
        fn given_c() -> i64 = "hwp_given";
    }
    constants {
        HWP_STOP_REASON = STOP_REASON;
        HWP_DEPTH = DEPTH;
        HWP_RECORDS = RECORDS;
        HWP_KIND_CAMERA = kind::CAMERA;
        HWP_KIND_SHIP = kind::SHIP;
        HWP_KIND_ID = kind::ID;
        HWP_CTX_OBJECT = context::OBJECT;
        HWP_CTX_CONTROLLER = context::CONTROLLER;
        HWP_CTX_ADD = context::ADD;
        HWP_CTX_REMOVE = context::REMOVE;
        HWP_CTX_ID = context::ID;
        PILOT_SLOTS = PLAYER_SLOTS;
    }
    layouts {
        type hwp_record = Record { highway: highway, ship: ship, id: id };
        type hwp_fns = Functions { camera: camera, ship: ship, id: id, highway_vt: highway_vt, leave_scene: leave_scene };
    }
    c_includes {
        "determinism/navigation/highway_players/c_kept.h";
    }
}
