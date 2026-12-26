//! What the C unit sees of pilot travel while C code still reads it (tools/dev/rust_shell.py): the rules the kept
//! C part's fifteen wrappers call, the two cruise answers its vtable swaps install (by these C names), the row,
//! the Lua methods; the kept C part's state and site table, the neighbours' C it reads and calls (pilot_slots,
//! pilot_stock, pilot_present, ui_replay, pilot_death's forward); X4's routines as C's typed pointers.
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, data, image};

use super::state::STATE;
use super::types::{EVENT_COPY_BYTES, KIND_DISRUPT, KIND_POST, KIND_START, KIND_STOP, ROWS, STOP_REASON};
use super::{cruise_resolve, lua_export, post_apply, rule_apply, slot_find, status_write};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;
/// ui_replay's activity "travel" (its UIREP_ACTIVITY_TRAVEL).
pub const ACTIVITY_TRAVEL: i32 = 1;

/// In place of X4's routines (tests' ptrv_target_test): kind, ship, duration.
pub type TargetTestFn = extern "C" fn(c_uint, *mut c_void, f64) -> usize;
/// In place of slot k's seated ship (tests' ptrv_slot_ship_test).
pub type ShipTestFn = extern "C" fn(c_uint) -> *mut u8;
/// In place of X4's PostEvent (tests' ptrv_post_test): source, event, time, immediate.
pub type PostTestFn = extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize;
/// In place of the forward to slot k (tests' ptrv_tell_test): slot, the event's copy, time.
pub type TellTestFn = extern "C" fn(c_uint, *const u8, f64);
/// In place of the activity setter at a held travel start (tests' ptrv_resume_test).
pub type ResumeTestFn = extern "C" fn(c_uint);
/// In place of the scope's entry (tests' ptrv_enter_test).
pub type EnterTestFn = extern "C" fn(c_uint) -> c_int;
/// In place of the scope's end (tests' ptrv_leave_test).
pub type LeaveTestFn = extern "C" fn(c_uint);
/// In place of X4's two cruise answers (tests' ptrv_cruise_test): rva, behaviour, velocity.
pub type CruiseTestFn = extern "C" fn(c_uint, *mut c_void, *mut f32) -> usize;
/// X4's travel routine (ship, duration in xmm1) (C's ptrv_fn).
type RoutineFn = extern "C" fn(*mut c_void, f64) -> usize;
/// X4's PostEvent(source, event, time, immediate) as the C calls it (answer kept).
type PostFn = extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize;
/// PlayerAutoPilotBehaviour's slot 17 or 5 (this, velocity).
type CruiseFn = extern "C" fn(*mut c_void, *mut f32) -> usize;

/// A posted event's copy on the stack, 16-aligned as C's.
#[repr(C, align(16))]
pub struct EventCopy(pub [u8; EVENT_COPY_BYTES]);

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// An address as C's `void *`.
fn void(address: Address) -> *mut c_void {
    address.as_c().cast::<c_void>()
}

/// The tests' routine for a kind.
pub fn call_target_test(test: TargetTestFn, kind: u32, ship: Address, duration: f64) -> usize {
    test(kind, void(ship), duration)
}

/// X4's travel routine at a 9.00 RVA, called unchecked as C's (X4P(rva)).
pub fn call_routine(rva: u32, ship: Address, duration: f64) -> usize {
    let routine = image::address(rva).as_c_fn::<RoutineFn>().expect("the travel routine");
    routine(void(ship), duration)
}

/// The tests' seated ship of slot k.
pub fn call_ship_test(test: ShipTestFn, k: u32) -> Address {
    at(test(k))
}

/// The tests' scope entry.
pub fn call_enter_test(test: EnterTestFn, k: u32) -> c_int {
    test(k)
}

/// The tests' scope end.
pub fn call_leave_test(test: LeaveTestFn, k: u32) {
    test(k);
}

/// The tests' activity setter.
pub fn call_resume_test(test: ResumeTestFn, k: u32) {
    test(k);
}

/// The tests' PostEvent.
pub fn call_post_test(test: PostTestFn, source: Address, event: Address, time: f64, immediate: u8) -> usize {
    test(void(source), void(event), time, immediate)
}

/// X4's PostEvent (C calls it unchecked at its address).
pub fn call_x4_post(source: Address, event: Address, time: f64, immediate: u8) -> usize {
    let post: PostFn = data::event_source::function::POST_EVENT.as_c_fn();
    post(void(source), void(event), time, immediate)
}

/// The tests' forward of the copy.
pub fn call_tell_test(test: TellTestFn, k: u32, copy: &EventCopy, time: f64) {
    test(k, copy.0.as_ptr(), time);
}

/// pilot_death's forward of the copy to slot k's scripts.
pub fn forward(k: u32, copy: &EventCopy, time: f64) {
    forward_c(k, copy.0.as_ptr(), time);
}

/// The tests' cruise answer.
pub fn call_cruise_test(test: CruiseTestFn, rva: u32, behaviour: Address, speed: Address) -> usize {
    test(rva, void(behaviour), speed.as_c().cast::<f32>())
}

/// X4's cruise answer at a 9.00 RVA, called unchecked as C's.
pub fn call_cruise(rva: u32, behaviour: Address, speed: Address) -> usize {
    let answer = image::address(rva).as_c_fn::<CruiseFn>().expect("the cruise answer");
    answer(void(behaviour), speed.as_c().cast::<f32>())
}

x4::c_api! {
    module "players/slots/pilot_travel" prefix x4ptrv;
    state {
        ptrv_calls: [Volatile<i64>; 4] = STATE.counts.calls;
        ptrv_slot_calls: [Volatile<i64>; 3] = STATE.counts.slot_calls;
        ptrv_scoped: [Volatile<i64>; 3] = STATE.counts.scoped;
        ptrv_inside: Volatile<i64> = STATE.counts.inside;
        ptrv_busy: Volatile<i64> = STATE.counts.busy;
        ptrv_refused: Volatile<i64> = STATE.counts.refused;
        ptrv_stops: Volatile<i64> = STATE.counts.stops;
        ptrv_told: Volatile<i64> = STATE.counts.told;
        ptrv_resumed: Volatile<i64> = STATE.counts.resumed;
        ptrv_row_count: Volatile<i64> = STATE.counts.row_count;
        ptrv_cruise_calls: Volatile<i64> = STATE.counts.cruise_calls;
        ptrv_cruise_slots: Volatile<i64> = STATE.counts.cruise_slots;
        ptrv_target_test: Option<extern "C" fn(c_uint, *mut c_void, f64) -> usize> = STATE.tests.target;
        ptrv_slot_ship_test: Option<extern "C" fn(c_uint) -> *mut u8> = STATE.tests.slot_ship;
        ptrv_post_test: Option<extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize> = STATE.tests.post;
        ptrv_tell_test: Option<extern "C" fn(c_uint, *const u8, f64)> = STATE.tests.tell;
        ptrv_resume_test: Option<extern "C" fn(c_uint)> = STATE.tests.resume;
        ptrv_enter_test: Option<extern "C" fn(c_uint) -> c_int> = STATE.tests.enter;
        ptrv_leave_test: Option<extern "C" fn(c_uint)> = STATE.tests.leave;
        ptrv_cruise_test: Option<extern "C" fn(c_uint, *mut c_void, *mut f32) -> usize> = STATE.tests.cruise;
    }
    functions {
        fn ptrv_rule(i: c_uint, ship: *mut u8, duration: f64) -> usize = rule_apply::rule(i, at(ship), duration);
        fn ptrv_post_rule(i: c_uint, source: *mut u8, event: *mut u8, time: f64, immediate: u8) -> usize =
            post_apply::post_rule(i, at(source), at(event), time, immediate);
        fn ptrv_activity(k: c_uint) -> c_int = slot_find::activity(k);
        fn ptrv_cruise_speed(behaviour: *mut u8, speed: *mut f32) -> usize =
            cruise_resolve::speed(at(behaviour), at(speed));
        fn ptrv_cruise_roll(behaviour: *mut u8, unused: *mut f32) -> usize =
            cruise_resolve::roll(at(behaviour), at(unused));
        fn ptrv_auto_roll(behaviour: *mut u8, unused: *mut f32) -> usize =
            cruise_resolve::auto_roll(at(behaviour), at(unused));
        fn ptrv_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_pilot_travel = lua_export::pilot_travel;
        lua_pilot_travel_status = lua_export::pilot_travel_status;
    }
    imports {
        fn installed() -> c_int = "ptrv_installed";
        fn why() -> CText = "ptrv_why";
        fn check_why() -> CText = "ptrv_check_why";
        fn arm() -> c_int = "ptrv_arm()";
        fn accept_ui() -> c_int = "accept_ui()";
        fn site_kind(i: c_uint) -> c_uint = "ptrv_sites[i].kind";
        fn site_target(i: c_uint) -> u32 = "ptrv_sites[i].target";
        fn site_event_size(i: c_uint) -> c_uint = "ptrv_sites[i].event_size";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn present_open() -> c_int = "(int)pres_open";
        fn ui_thread() -> c_uint = "ui_thread";
        fn issued() -> u64 = "stats.issued";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_ship(k: c_uint) -> Address = "(unsigned char *)pslots[k].ship";
        fn slot_place(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn roll_assist(k: c_uint) -> c_int = "pslots[k].assist[1] != 0";
        fn fly_rolls(k: c_uint) -> c_int = "pstk_fly_rolls(k)";
        fn auto_roll_rva() -> c_uint = "PTRV_AUTO_ROLL";
        fn travel_held() -> Address = "(unsigned char *)uirep_travel_held";
        fn set_travel_held(held: Address) = "(void)(uirep_travel_held = (pslot_slot *)held)";
        fn set_travel_defer(on: c_int) = "(void)(uirep_travel_defer = on)";
        fn held_player(held: Address) -> Address = "((pslot_slot *)held)->player";
        fn set_activity(held: Address, activity: c_int) = "uirep_set_activity((pslot_slot *)held, activity)";
        fn activity_told() -> i64 = "(int64_t)uirep_activity_told";
        fn travel_deferred() -> i64 = "(int64_t)uirep_travel_deferred";
        fn store_read_f32(k: c_uint, rva: c_uint, out: &mut f32) -> c_int = "uirep_store_read(&pslots[k], rva, out, 4)";
        fn forward_c(k: c_uint, event: *const u8, now: f64) = "pvehk_forward(k, (unsigned char *)event, now)";
    }
    constants {
        PTRV_STOP_REASON = STOP_REASON;
        PTRV_KIND_START = KIND_START;
        PTRV_KIND_STOP = KIND_STOP;
        PTRV_KIND_DISRUPT = KIND_DISRUPT;
        PTRV_KIND_POST = KIND_POST;
        PTRV_ROWS = ROWS;
        PILOT_SLOTS = PLAYER_SLOTS;
        UIREP_ACTIVITY_TRAVEL = ACTIVITY_TRAVEL;
        UIREP_PLAYER_ACTIVITY = data::player::ACTIVITY;
        UIREP_PLAYER_LAST_SHIP = data::player::LAST_CONTROLLED_SHIP_ID;
        UIREP_ID = data::component::RUNTIME_ID.offset;
        PTRV_STOP = data::ship::proposed::function::STOP_TRAVEL_MODE.rva;
        PTRV_POST_NOW = data::event_source::function::POST_EVENT.rva;
        PTRV_POST_EPSILON = data::constants::global::CONSTANT_DOUBLE_0_0001_2CBE470.rva;
        PTRV_CRUISE_SPEED = data::player_auto_pilot_behaviour::proposed::rva::AUTOPILOT_BEHAVIOUR_CRUISE_SPEED;
        PTRV_CRUISE_ROLL = data::player_auto_pilot_behaviour::proposed::function::AUTOPILOT_BEHAVIOUR_ROLLS_LEVEL.rva;
        PTRV_CRUISE_OWN = data::agent::proposed::ENTITY_IS_PLAYER;
        PTRV_CRUISE_SHIP = data::agent::proposed::NAVIGATION_AGENT_COMPONENT;
        PTRV_CRUISE_TOP = data::agent::proposed::FLIGHT_LIMITS;
        PTRV_CRUISE_ROLL_INPUT = data::player_input::global::ROLL.rva;
        PTRV_CRUISE_THROTTLE = data::player_input::global::THROTTLE_DESIRED.rva;
        PTRV_CRUISE_FORWARD = data::player_input::global::LINEAR_Z.rva;
        PTRV_CRUISE_AUTOROLL = data::options::global::OPTION_AUTOROLL.rva;
    }
    c_includes {
        "players/slots/pilot_travel/c_kept_rules.h";
        "players/slots/pilot_travel/c_shared_cruise.h";
        "players/slots/pilot_travel/c_kept.h";
    }
}
