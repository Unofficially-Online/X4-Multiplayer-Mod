//! What the C unit sees of SETA while C code still reads it (tools/dev/rust_shell.py), the module's calls into X4
//! (or the tests' stand-ins) and the kept C part's sites (seta/c_kept.h) by their C names.
use core::ptr;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::{Address, CText, data};

use super::state::STATE;
use super::types::{
    ASK_AGAIN_TICKS, Cause, FACTOR, RAMP_DOWN_SECONDS, RAMP_UP_SECONDS, REASON_MAX, REASON_NO_CONTROLS,
    REASON_NO_SETA, Rule, SITES, STOP_REASON, TELL_OFF, TELL_ON,
};
use super::{
    cancels_apply, conditions_read, fail, lua_export, own_tell, session_arm, speed_compute, status_write,
    votes_verify,
};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS, compared with C at start).
pub const PILOT_SLOTS: u32 = 8;

/// X4's conditions (player, unused, check) -> reason, 0 = may run; or the tests' stand-in (seta_cond_fn).
pub type ConditionsTest = extern "C" fn(*mut void, *mut void, u8) -> c_int;
/// X4's cancel (player, reason, unused, flag): speed to normal, TimeWarpCancelledEvent (seta_cancel_fn).
pub type CancelTest = extern "C" fn(*mut void, c_int, *mut void, u8);
/// The tests' stand-in for ending slot k's activity (k, player).
pub type StopTest = extern "C" fn(c_uint, *mut void);
/// X4's 'activitycharged' to player.entity (unused, activity) (seta_charged_fn).
pub type ChargedTest = extern "C" fn(*mut void, c_int);
/// The tests' stand-in for the relay's stall mark on a tick.
pub type StallTest = extern "C" fn(u64) -> c_int;

/// X4's conditions for `player` with check 0 (the tests' stand-in when set); faults are the caller's guard's.
pub fn conditions_call(player: Address) -> i32 {
    let conditions = STATE
        .conditions_test
        .get()
        .unwrap_or_else(|| data::player::function::CHECK_CAN_ACTIVATE_SETA.as_c_fn::<ConditionsTest>());
    conditions(player.as_c().cast(), ptr::null_mut(), 0)
}

/// X4's cancel with X4's own arguments (the tests' stand-in when set).
fn cancel_call(player: *mut void, reason: c_int, unused: *mut void, notify: u8) {
    let cancel = STATE
        .cancel_test
        .get()
        .unwrap_or_else(|| data::player::function::CANCEL_SETA.as_c_fn::<CancelTest>());
    cancel(player, reason, unused, notify);
}

/// X4's 'activitycharged' for `activity` (the tests' stand-in when set).
pub fn charged_post(activity: i32) {
    let charged = STATE
        .charged_test
        .get()
        .unwrap_or_else(|| data::player::proposed::function::POST_ACTIVITY_CHARGED.as_c_fn::<ChargedTest>());
    charged(ptr::null_mut(), activity);
}

/// The tests' stand-in that ends slot k's activity.
pub fn stop_test_call(stop: StopTest, k: u32, player: Address) {
    stop(k, player.as_c().cast());
}

/// The tests' stand-in for the stall mark on tick t.
pub fn stall_test_call(stall: StallTest, t: u64) -> i32 {
    stall(t)
}

/// The receipt part, nothing when unarmed (C answers 0 then without touching the buffer).
fn frame_text_c(out: *mut c_char, capacity: usize) -> c_int {
    if armed() == 0 {
        return 0;
    }
    row_or_negative(out, capacity, status_write::frame_text)
}

x4::c_api! {
    module "session/seta" prefix x4seta;
    state {
        seta_cond_test: Option<extern "C" fn(*mut void, *mut void, u8) -> c_int> = STATE.conditions_test;
        seta_cancel_test: Option<extern "C" fn(*mut void, c_int, *mut void, u8)> = STATE.cancel_test;
        seta_stop_test: Option<extern "C" fn(c_uint, *mut void)> = STATE.stop_test;
        seta_charged_test: Option<extern "C" fn(*mut void, c_int)> = STATE.charged_test;
        seta_stall_test: Option<extern "C" fn(u64) -> c_int> = STATE.stall_test;
        seta_charged: c_int = STATE.charged;
        seta_restored: c_int = STATE.restored;
        seta_why: *const c_char = STATE.why;
        seta_failures: Volatile<i64> = STATE.failures;
        seta_speed: f64 = STATE.boundary.speed;
        seta_written: f64 = STATE.boundary.written;
        seta_ramp_n: u64 = STATE.boundary.ramp_ticks;
        seta_engaged: c_int = STATE.boundary.engaged;
        seta_present_seen: c_int = STATE.boundary.present_seen;
        seta_present_mask: c_uint = STATE.boundary.present_mask;
        seta_request_mask: c_uint = STATE.boundary.request_mask;
        seta_veto: c_uint = STATE.boundary.veto;
        seta_engages: u64 = STATE.boundary.engages;
        seta_drops: u64 = STATE.boundary.drops;
        seta_forced: u64 = STATE.boundary.forced;
        seta_cancel_mask: Volatile<c_long> = STATE.cancel_mask;
        seta_last_slot: Volatile<c_long> = STATE.last_slot;
        seta_last_reason: Volatile<c_long> = STATE.last_reason;
        seta_last_tick: Volatile<i64> = STATE.last_tick;
        seta_rule: c_int = STATE.rule;
        seta_skip: c_uint = STATE.skip;
        seta_clear: c_int = STATE.clear;
        seta_cause: c_int = STATE.cause;
        seta_cause_mask: c_uint = STATE.cause_mask;
        seta_cause_tick: u64 = STATE.cause_tick;
        seta_clears: u64 = STATE.clears;
        seta_loading_test: c_int = STATE.loading_test;
        seta_told_ends: Volatile<c_long> = STATE.told_ends;
        seta_book: c_uint = STATE.book;
        seta_own_held: c_int = STATE.own.held;
        seta_own_votes: u64 = STATE.own.votes;
        seta_own_reason: c_int = STATE.own.reason;
        seta_own_wanted: c_int = STATE.own.wanted;
        seta_own_asked: u64 = STATE.own.asked_tick;
        seta_own_asks: u64 = STATE.own.asks;
        seta_own_told: u64 = STATE.own.told;
        seta_own_stale: u64 = STATE.own.stale;
        seta_own_kept: u64 = STATE.own.kept;
        seta_own_ended: u64 = STATE.own.ended;
        seta_interrupts: Volatile<i64> = STATE.calls.interrupts;
        seta_x4_cancels: Volatile<i64> = STATE.calls.x4_cancels;
        seta_refused: Volatile<i64> = STATE.calls.refused;
        seta_md_asks: Volatile<i64> = STATE.calls.md_asks;
    }
    functions {
        fn seta_fail(why: *const c_char) -> c_int = flag(fail(CText::from_c(why)));
        fn seta_arm(rule: c_int, skip: c_uint) -> c_int = flag(session_arm::arm(Rule(rule), skip));
        fn seta_reset() = session_arm::reset();
        fn seta_check() -> c_int = flag(session_arm::check());
        fn seta_restore() = session_arm::restore();
        fn seta_step(t: u64) = speed_compute::step(t);
        fn seta_stall_at(t: u64) -> c_int = flag(speed_compute::stall_at(t));
        fn seta_speed_ok() -> c_int = flag(speed_compute::speed_ok());
        fn seta_at_rest() -> c_int = flag(speed_compute::is_at_rest());
        fn seta_may_start(player: *const u8) -> c_int =
            flag(conditions_read::may_start(Address::new(player as usize)));
        fn seta_take() -> c_uint = own_tell::take();
        fn seta_told(k: c_uint, reason: c_int) = own_tell::told(k, reason);
        fn seta_end_votes() = own_tell::votes_end();
        fn seta_start_kept() -> c_int = flag(own_tell::is_start_kept());
        fn seta_frame_text(out: *mut c_char, capacity: usize) -> c_int = frame_text_c(out, capacity);
        fn seta_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        #[hook] fn seta_frame(player: *mut void) = votes_verify::frame(Address::new(player as usize));
        #[hook] fn seta_enter(player: *mut void) = {
            let _ = player;
            cancels_apply::enter_count()
        };
        #[hook] fn seta_leave(player: *mut void) = {
            let _ = player;
            cancels_apply::leave_count()
        };
        #[hook] fn seta_cancel(player: *mut void, reason: c_int, unused: *mut void, notify: u8) =
            cancels_apply::cancel(Address::new(player as usize), reason, || cancel_call(player, reason, unused, notify));
        #[hook] fn seta_md_available(player: *mut void, unused: *mut void, check: u8) -> c_int = {
            let _ = (unused, check);
            conditions_read::md_available(Address::new(player as usize))
        };
    }
    lua {
        lua_seta = lua_export::seta;
        lua_seta_status = lua_export::seta_status;
        lua_seta_state = lua_export::seta_state;
    }
    imports {
        fn armed() -> c_int = "seta_armed";
        fn set_armed(on: c_int) = "(void)(seta_armed = on)";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn first_player() -> Address = "pslot_p1";
        fn native_player() -> Address = "pnat_player()";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn pilot_slot_silent(k: c_uint, t: u64, delay: c_uint) -> c_int = "pilot_slot_silent(k, t, delay)";
        fn own_slot() -> c_uint = "(pstk_capturing ? pstk_capture_slot : 0u)";
        fn wire_clients() -> c_uint = "wire_clients";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn set_step_speed(speed: f64) = "(void)(gate_step_speed = speed)";
        fn step_dt() -> f64 = "gate_step_dt()";
        fn activity_stop_ready() -> c_int = "(uirep_fn.stop != NULL)";
        fn activity_stop() = "uirep_fn.stop(NULL, SETA_ACT, 1)";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn slot_async(why: CText) = "pslot_async(why)";
        fn slot_activity_off(k: c_uint) = "uirep_set_activity(&pslots[k], 0)";
        fn stock_and_travel() -> c_int =
            "(pnat_armed && pnat_mode == PNAT_MODE_STOCK && uirep_armed && (uirep_families & UIREP_FAMILY_TRAVEL))";
        fn portable_wire_enabled() -> c_uint = "portable_wire_enabled";
        fn stock_slot_mask() -> c_uint = "pstk_slot_mask";
        fn staged_hitch(k: c_uint, t: u64) -> c_int =
            "(pstk_ring[k - 1][t % PSTK_RING].tick == t && pstk_ring[k - 1][t % PSTK_RING].length >= 2 && (pstk_ring[k - 1][t % PSTK_RING].bytes[1] & PSTK_FLAG_HITCH) != 0)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn pins() -> c_int = "seta_pins()";
        fn install() -> c_int = "seta_install()";
        fn unpatch() = "seta_unpatch()";
        fn page_made() -> c_int = "(seta_page != NULL)";
        fn site_patched(site: c_uint) -> c_int = "seta_patched[site]";
        fn site_ours(site: c_uint) -> c_int = "!memcmp(X4P(seta_sites[site].call), seta_now[site], 5)";
    }
    constants {
        PILOT_SLOTS = PILOT_SLOTS;
        SETA_STOP_REASON = STOP_REASON;
        SETA_SITES = SITES;
        SETA_FACTOR = FACTOR;
        SETA_UP_S = RAMP_UP_SECONDS;
        SETA_DOWN_S = RAMP_DOWN_SECONDS;
        SETA_ACTIVITY = data::player::ACTIVITY;
        SETA_ACT = data::player::proposed::ACTIVITY_SETA;
        SETA_REDUCED_ON = data::timer_base::global::REDUCED_SPEED_ACTIVE.rva;
        SPEED_RVA = data::timer_base::global::SPEED.rva;
        GAME_RVA = data::timer::global::GAME_TIME.rva;
        SETA_COND = data::player::function::CHECK_CAN_ACTIVATE_SETA.rva;
        SETA_CANCEL = data::player::function::CANCEL_SETA.rva;
        SETA_CHARGED = data::player::proposed::function::POST_ACTIVITY_CHARGED.rva;
        SETA_NOTES = data::notification_manager::global::INSTANCE.rva;
        SETA_NOTES_SHOWN = data::notification_manager::proposed::DISPLAYED_ID.offset;
        SETA_REASON_NONE = REASON_NO_SETA;
        SETA_REASON_SEAT = REASON_NO_CONTROLS;
        PSTK_SETA_REASONS = REASON_MAX;
        SETA_ASK_AGAIN = ASK_AGAIN_TICKS;
        SETA_TELL_ON = TELL_ON;
        SETA_TELL_OFF = TELL_OFF;
        SETA_RULE_ALL = Rule::ALL.value();
        SETA_RULE_MAJORITY = Rule::MAJORITY.value();
        SETA_RULE_HOST = Rule::HOST.value();
        SETA_RULE_OFF = Rule::OFF.value();
        SETA_CAUSE_NONE = Cause::NONE.value();
        SETA_CAUSE_INTERRUPT = Cause::INTERRUPT.value();
        SETA_CAUSE_WITHDREW = Cause::WITHDREW.value();
        SETA_CAUSE_JOINED = Cause::JOINED.value();
        SETA_CAUSE_LEFT = Cause::LEFT.value();
        SETA_CAUSE_STALL = Cause::STALL.value();
        SETA_CAUSE_START = Cause::START.value();
    }
    c_includes {
        "session/seta/c_kept.h";
    }
}
