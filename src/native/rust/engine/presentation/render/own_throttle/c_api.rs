//! What the C unit sees of own throttle while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: own_predict's bank reads, records, held fold and slot ring; pilot_stock's capture; the session's
//! stats; the hook kept in C (c_kept.h) with its own state (c_shared.h); the pin table in types.h.
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{input, input_mapping, options, player, player_controller, player_input};
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    self, Answer, Bank, Event, FITS, Fit, Held, KIND_ACTION, KIND_RANGE, KIND_STATE, OPRED_SLOW, PILOT_SLOTS,
    RECORD_RING, Record, Response,
};
use super::{fits_compute, lua_export};
use super::{
    frame_latch, module_arm, module_restore, motion_compute, pins_verify, row_write, setpoint_compute,
    speed_resolve, status_write,
};

/// The pin table's rows (OTHR_PINS).
pub const PINS: usize = 12;
/// GetPlayerSpeed's first instruction bytes the hook takes (OTHR_SPEED_PROLOGUE: push rbx; push rbp; push rsi;
/// push r15).
const SPEED_PROLOGUE_BYTES: u32 = 6;
/// The hook's page size (OTHR_PAGE).
const HOOK_PAGE_BYTES: u32 = 0x1000;
/// Where the entry's jump lands on the page (OTHR_STUB).
const HOOK_STUB: u32 = 0x20;
/// The Lua status method's buffer (`char out[2048]`).
pub const STATUS_BYTES: usize = 2048;
/// The Lua frame method's buffer (`char out[512]`).
pub const FRAME_ROW_BYTES: usize = 512;

/// pilot_native's base of X4's image (or a C test's stand-in).
pub fn image_base() -> Address {
    pnat_base()
}

/// opred_bank_read into one field of a bank: own_predict's copy of a bank word of `slot` at X4's RVA `rva`.
pub fn bank_read_into<T>(slot: u32, rva: u32, field: &mut T) -> bool {
    is(bank_read(slot, rva, (field as *mut T).cast::<void>(), core::mem::size_of::<T>() as c_uint))
}

/// opred_record_applied(slot, t, r): the record applied at `t`, read into `record`.
pub fn record_applied_into(slot: u32, t: u64, record: &mut Record) -> bool {
    is(record_applied(slot, t, record))
}

/// opred_record_pending(slot, 1, t, r): the own record pending at `t`, read into `record`.
pub fn record_pending_into(slot: u32, t: u64, record: &mut Record) -> bool {
    is(record_pending(slot, 1, t, record))
}

/// opred_fold(h, r, NULL, NULL): the held controls after `record`.
pub fn fold(held: &mut Held, record: &Record) {
    held_fold(held, record);
}

/// pstk_build when this frame's dispatch is building the record of `slot` for `t` (C's condition and copy).
pub fn record_building(slot: u32, t: u64, now: u64, record: &mut Record) -> bool {
    if t == now.wrapping_add(u64::from(pilot_delay()))
        && stats_issued() == now
        && is(pstk_capturing())
        && pstk_capture_slot() == slot
        && build_count() != 0
    {
        build_copy(record);
        return true;
    }
    false
}

/// opred_dot(a, b, OTHR_DIM): own_predict's dot product (its order of additions).
pub fn dot(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    opred_dot(a.as_ptr(), b.as_ptr(), 4)
}

/// The pinned code's row `i` holds X4's bytes (C's hash_ok over the pin table's row in types.h).
pub fn pin_holds(i: usize) -> bool {
    is(pin_row_holds(i as c_uint))
}

/// own_predict's slot ring entry `tick % OPRED_RING` of `slot` (1..N) holds `tick` with a valid forward rate: the
/// rate (C's checks in C's order).
pub fn forward_rate(slot: u32, tick: u64) -> Option<f64> {
    if !is(opred_enabled(slot))
        || entry_tick(slot, tick) != tick
        || !is(entry_valid(slot, tick))
        || !is(entry_rates_valid(slot, tick))
    {
        return None;
    }
    let v = entry_forward_rate(slot, tick);
    v.is_finite().then_some(v)
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"own_throttle_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// The probe's frame into a row buffer (othr_frame with the Lua method's buffer).
pub fn frame_into(tick: u64, out: &mut [u8; FRAME_ROW_BYTES], why: &mut CText) -> i32 {
    frame_to(tick, out.as_mut_ptr().cast::<c_char>(), FRAME_ROW_BYTES, why)
}

/// othr_frame with C's row buffer: the row written there when one is due.
fn frame_to(tick: u64, out: *mut c_char, capacity: usize, why: &mut CText) -> c_int {
    frame_latch::frame(tick, why, |b, key, t| row(out, capacity, |r| row_write::row(r, b, key, t)))
}

/// own_predict's motion path hook: ours (`othr_motion_path`) when `on`, else NULL (C's assignment at arming).
pub fn motion_path_set(on: bool) {
    motion_path_hook(flag(on));
}

x4::c_api! {
    module "presentation/render/own_throttle" prefix x4othr;
    state {
        othr_armed: c_int = STATE.arming.armed;
        othr_motion: c_int = STATE.arming.motion;
        othr_slot: c_uint = STATE.arming.slot;
        othr_rows: c_uint = STATE.arming.rows;
        othr_why: CText = STATE.arming.why;
        othr_pins_checked: c_int = STATE.arming.pins_checked;
        othr_fits: [Fit; 4] = STATE.model.fits;
        othr_prev_tick: u64 = STATE.model.prev_tick;
        othr_grace: c_uint = STATE.model.grace_ticks;
        othr_lag_max: c_uint = STATE.model.lag_max_ticks;
        othr_slope: [f64; 4] = STATE.model.slope;
        othr_slope_known: [u8; 4] = STATE.model.slope_known;
        othr_smooth_err: f64 = STATE.model.smooth_err;
        othr_motion_err: f64 = STATE.model.motion_err;
        othr_smooth_samples: u64 = STATE.model.smooth_samples;
        othr_motion_samples: u64 = STATE.model.motion_samples;
        othr_order: [u64; 2] = STATE.model.order;
        othr_resp: Response = STATE.shown.response;
        othr_resp_opened: u64 = STATE.shown.resp_opened;
        othr_resp_led: u64 = STATE.shown.resp_led;
        othr_last: Answer = STATE.shown.last;
        othr_now_override: f64 = STATE.shown.now_override_s;
        othr_calls: u64 = STATE.counts.calls;
        othr_adjusted: u64 = STATE.counts.adjusted;
        othr_outside: u64 = STATE.counts.outside;
        othr_stale: u64 = STATE.counts.stale;
        othr_frames: u64 = STATE.counts.frames;
        othr_partial: u64 = STATE.counts.partial;
        othr_abstains: [u64; 6] = STATE.counts.abstains;
        othr_confirmed: [u64; 2] = STATE.counts.confirmed;
        othr_refused: [u64; 2] = STATE.counts.refused;
        othr_unseen: [u64; 2] = STATE.counts.unseen;
        othr_motion_paths: u64 = STATE.counts.motion_paths;
        othr_motion_refused: u64 = STATE.counts.motion_refused;
        othr_rows_written: u64 = STATE.counts.rows_written;
        othr_motion_why: [u64; 5] = STATE.counts.motion_why;
    }
    functions {
        fn othr_pins() -> c_int = flag(pins_verify::pins());
        fn othr_fit_ready(f: *const Fit) -> c_int = flag(fits_compute::ready(refer(f).expect("othr_fit_ready f")));
        fn othr_clear() = module_arm::clear();
        fn othr_arm(rows: c_uint, motion: c_int, why: *mut CText) -> c_int = {
            assert!(!why.is_null(), "othr_arm why");
            let mut text = CText::of(c"-");
            let ok = module_arm::arm(rows, motion, &mut text);
            put(why, text);
            flag(ok)
        };
        fn othr_restore() = module_restore::restore();
        fn othr_predict(
            slot: c_uint, tick: u64, n: c_uint, b: *mut Bank, s_out: *mut f64, path: *mut f64, partial: *mut c_uint
        ) -> c_uint = {
            assert!(!b.is_null() && !s_out.is_null() && !partial.is_null(), "othr_predict out-parameters");
            let mut bank = Bank::ZEROED;
            let mut s = get(s_out);
            let mut count = 0u32;
            let length = (n as usize).min(30);
            let why = setpoint_compute::predict(
                slot, tick, n, &mut bank, &mut s,
                if path.is_null() { None } else { Some(slice_mut(path, length)) }, &mut count,
            );
            put(b, bank);
            put(s_out, s);
            put(partial, count);
            why
        };
        fn othr_row(b: *const Bank, key: c_int, tick: u64, out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, |row| row_write::row(row, refer(b).expect("othr_row b"), key, tick));
        fn othr_frame(tick: u64, out: *mut c_char, capacity: usize, why: *mut CText) -> c_int = {
            assert!(!why.is_null(), "othr_frame why");
            let mut text = CText::of(c"-");
            let n = frame_to(tick, out, capacity, &mut text);
            put(why, text);
            n
        };
        #[hook] fn othr_motion_path(slot: c_uint, tick: u64, h: c_uint, path: *mut f64) -> c_uint = {
            let length = if h == 0 || h > 30 { 0 } else { h as usize };
            motion_compute::motion_path(slot, tick, h, slice_mut(path, length))
        };
        fn othr_speed(input: *const f64, out: *mut f64) -> c_int = {
            let input: [f64; 5] = core::array::from_fn(|i| refer_slice(input, 5)[i]);
            let mut answer = [0.0f64; 5];
            let ok = speed_resolve::speed(&input, &mut answer);
            slice_mut(out, 5).copy_from_slice(&answer);
            flag(ok)
        };
        fn othr_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_own_throttle_arm = lua_export::own_throttle_arm;
        lua_own_throttle_frame = lua_export::own_throttle_frame;
        lua_own_throttle_speed = lua_export::own_throttle_speed;
        lua_own_throttle_status = lua_export::own_throttle_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn bank_read(slot: c_uint, rva: c_uint, out: *mut void, size: c_uint) -> c_int =
            "opred_bank_read(slot, rva, out, size)";
        fn replay_state_index(id: c_uint) -> c_int = "opred_index(pstk_replay_states, OPRED_STATES, id)";
        fn record_applied(slot: c_uint, t: u64, r: *mut Record) -> c_int = "opred_record_applied(slot, t, r)";
        fn record_pending(slot: c_uint, own: c_int, t: u64, r: *mut Record) -> c_int =
            "opred_record_pending(slot, own, t, r)";
        fn held_fold(h: *mut Held, r: *const Record) = "opred_fold(h, r, NULL, NULL)";
        fn opred_dot(a: *const f64, b: *const f64, n: c_uint) -> f64 = "opred_dot(a, b, n)";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn stats_issued() -> u64 = "stats.issued";
        fn stats_active() -> c_int = "stats.active";
        fn stats_slot() -> c_uint = "stats.slot";
        fn pstk_capturing() -> c_int = "pstk_capturing";
        fn pstk_capture_slot() -> c_uint = "pstk_capture_slot";
        fn build_count() -> c_uint = "pstk_build.count";
        fn build_copy(r: *mut Record) = "(*r = pstk_build)";
        fn pstk_scope_slot() -> c_uint = "pstk_scope_slot";
        fn pstk_frame_tick() -> u64 = "pstk_frame_tick";
        fn pres_open() -> c_long = "pres_open";
        fn pres_slot() -> c_uint = "pres_slot";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn pilot_slot_present(slot: c_uint, tick: u64) -> c_int = "pilot_slot_present(slot, tick)";
        fn join_catching_up() -> c_int = "join_catching_up()";
        fn opred_armed() -> c_int = "opred_armed";
        fn opred_presents() -> c_int = "(opred_mode == OPRED_PRESENT)";
        fn opred_enabled(slot: c_uint) -> c_int = "opred_slots[slot - 1].enabled";
        fn opred_own(slot: c_uint) -> c_int = "opred_slots[slot - 1].own";
        fn opred_ready(slot: c_uint) -> c_int = "opred_slots[slot - 1].ready";
        fn opred_have_end(slot: c_uint) -> c_int = "opred_slots[slot - 1].have_end";
        fn opred_display_tick(slot: c_uint) -> u64 = "opred_slots[slot - 1].display_tick";
        fn opred_end_forward_rate(slot: c_uint) -> f64 = "opred_slots[slot - 1].end_rates[2]";
        fn entry_tick(slot: c_uint, tick: u64) -> u64 = "opred_slots[slot - 1].ring[tick % OPRED_RING].tick";
        fn entry_valid(slot: c_uint, tick: u64) -> c_int = "opred_slots[slot - 1].ring[tick % OPRED_RING].valid";
        fn entry_rates_valid(slot: c_uint, tick: u64) -> c_int =
            "opred_slots[slot - 1].ring[tick % OPRED_RING].rates_valid";
        fn entry_forward_rate(slot: c_uint, tick: u64) -> f64 =
            "opred_slots[slot - 1].ring[tick % OPRED_RING].rates[2]";
        fn opred_command_ready(slot: c_uint) -> c_int = "opred_command_ready(&opred_slots[slot - 1].cmd, 3)";
        fn opred_command_error(slot: c_uint) -> f64 = "opred_slots[slot - 1].cmd.err_model[3]";
        fn motion_path_hook(on: c_int) = "(opred_throttle_path = on ? othr_motion_path : NULL)";
        fn motion_path_is_ours() -> c_int = "(opred_throttle_path == othr_motion_path)";
        fn predict_dt() -> f64 = "PREDICT_DT";
        fn nearbyint(x: f64) -> f64 = "nearbyint(x)";
        fn pin_row_holds(i: c_uint) -> c_int =
            "hash_ok(X4P(othr_pin_table[i].rva), othr_pin_table[i].size, othr_pin_table[i].sha)";
        fn hook_install(why: &mut CText) -> c_int = "othr_hook_install(why)";
        fn hook_uninstall() = "othr_hook_uninstall()";
        fn hooked() -> c_int = "othr_hooked";
        fn hook_restored() -> c_int = "othr_hook_restored";
        fn hook_calls() -> u64 = "othr_hook_calls";
        fn hook_short() -> u64 = "othr_hook_short";
        fn hook_thread() -> u64 = "othr_hook_thread";
        fn hook_counts_clear() = "(othr_hook_calls = othr_hook_short = othr_hook_thread = 0)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn boot_phase() -> c_int = "boot_phase";
    }
    constants {
        OTHR_SETPOINT = player_input::global::THROTTLE_SETPOINT.rva;
        OTHR_DESIRED = player_input::global::THROTTLE_DESIRED.rva;
        OTHR_SMOOTHED = player_controller::global::CONTROLS_THROTTLE_SMOOTHED.rva;
        OTHR_MIN = player_controller::global::CONTROLS_THROTTLE_MIN.rva;
        OTHR_MAX = player_controller::global::CONTROLS_THROTTLE_MAX.rva;
        OTHR_STEP_LAST = player_controller::global::CONTROLS_LAST_STEP.rva;
        OTHR_HOLD_UNTIL = player_controller::global::CONTROLS_HOLD_UNTIL.rva;
        OTHR_RAMP_BASE = player_controller::global::CONTROLS_RAMP_BASE.rva;
        OTHR_MATCH = player_controller::global::BANK_MATCH_SPEED.rva;
        OTHR_LINEAR_Z = player_input::global::LINEAR_Z.rva;
        OTHR_FULL_STOP = player_controller::global::INPUT_FULL_STOP.rva;
        OTHR_AUTOPILOT = player::global::AUTOPILOT_SHIP_ID.rva;
        OTHR_FLIGHT = player_controller::global::INPUT_FLIGHT_CONTROL.rva;
        OTHR_HIGHWAY = player::global::ON_HIGHWAY.rva;
        OTHR_RATE_UP = player_controller::global::CONTROLS_SMOOTHING_RATE_UP.rva;
        OTHR_RATE_DOWN = player_controller::global::CONTROLS_SMOOTHING_RATE_DOWN.rva;
        OTHR_BOOST_TOGGLE = options::global::OPTION_TOGGLE_BOOST.rva;
        OTHR_ID_STOP = input_mapping::proposed::ACTION_STOP;
        OTHR_ID_TRAVEL = input_mapping::proposed::ACTION_TOGGLE_TRAVEL_MODE;
        OTHR_ID_ACCELERATE = input_mapping::proposed::STATE_ACCELERATE;
        OTHR_ID_DECELERATE = input_mapping::proposed::STATE_DECELERATE;
        OTHR_ID_FULL_FORWARD = input_mapping::proposed::STATE_FULL_FORWARD;
        OTHR_ID_FULL_REVERSE = input_mapping::proposed::STATE_FULL_REVERSE;
        OTHR_ID_BOOST = input_mapping::proposed::STATE_BOOST;
        OTHR_ID_INVERT = input::proposed::STATE_INVERT_THROTTLE;
        OTHR_ID_MATCH = input_mapping::proposed::STATE_MATCH_SPEED;
        OTHR_ID_AXIS = input_mapping::proposed::RANGE_THROTTLE;
        OTHR_ID_WHEEL = input_mapping::proposed::RANGE_MOUSEWHEEL;
        OTHR_SPEED_PROLOGUE = SPEED_PROLOGUE_BYTES;
        OTHR_PAGE = HOOK_PAGE_BYTES;
        OTHR_STUB = HOOK_STUB;
        OTHR_PINS = PINS;
        OTHR_FITS = FITS;
        OTHR_ZERO = types::ZERO;
        OTHR_ZERO_HOLD = types::ZERO_HOLD_S;
        OTHR_DIM = types::DIM;
        OTHR_READY = types::READY_SAMPLES;
        OTHR_LAMBDA = types::LAMBDA;
        OTHR_P0 = types::P0;
        OTHR_P_TRACE = types::P_TRACE;
        OTHR_FAST = types::FAST;
        OTHR_RING = types::RING;
        OTHR_GRACE_MIN = types::GRACE_MIN_TICKS;
        OTHR_GRACE_MAX = types::GRACE_MAX_TICKS;
        OTHR_REFUSE_HOLD = types::REFUSE_HOLD_TICKS;
        OTHR_PATH_MAX = types::PATH_MAX;
        OTHR_DV_MIN = types::DV_MIN_MPS;
        OTHR_ACCEL_MIN = types::ACCEL_MIN_MPS;
        OTHR_DV_SPEED_MAX = types::DV_SPEED_MAX_MPS;
        OTHR_RESP_REACHED = types::RESP_REACHED;
        OTHR_RESP_GRACE = types::RESP_GRACE_TICKS;
        OTHR_RESP_MAX = types::RESP_MAX_TICKS;
        OTHR_MOTION_READY = types::MOTION_READY_SAMPLES;
        OTHR_FIT_UP = types::FIT_UP;
        OTHR_FIT_DOWN = types::FIT_DOWN;
        OTHR_FIT_WHEEL = types::FIT_WHEEL;
        OTHR_FIT_AXIS = types::FIT_AXIS;
        OTHR_BOOST = types::BOOST;
        OTHR_TRAVEL = types::TRAVEL;
        OTHR_CHANNELS = types::CHANNELS;
        OTHR_ABSTAIN_READ = types::ABSTAIN_READ;
        OTHR_ABSTAIN_FLIGHT = types::ABSTAIN_FLIGHT;
        OTHR_ABSTAIN_AUTOPILOT = types::ABSTAIN_AUTOPILOT;
        OTHR_ABSTAIN_MATCH = types::ABSTAIN_MATCH;
        OTHR_ABSTAIN_HIGHWAY = types::ABSTAIN_HIGHWAY;
        OTHR_ABSTAIN_ASSIST = types::ABSTAIN_ASSIST;
        OTHR_ABSTAINS = types::ABSTAINS;
        PSTK_ACTION = KIND_ACTION;
        PSTK_STATE = KIND_STATE;
        PSTK_RANGE = KIND_RANGE;
        PILOT_SLOTS = PILOT_SLOTS;
        PSTK_RING = RECORD_RING;
        OPRED_SLOW = OPRED_SLOW;
    }
    layouts {
        type othr_fit = Fit { w: w, P: p, err: err, base: base, samples: samples, used: used };
        type othr_bank = Bank {
            s: s, desired: desired, smoothed: smoothed, lo: lo, hi: hi, step: step, m: m, linear_z: linear_z,
            up: up, down: down, hold_until: hold_until, autopilot: autopilot, flight: flight, r#match: match_speed,
            stop: stop, highway: highway
        };
        type othr_response = Response { last: last, target: target, active: active };
        type othr_answer = Answer {
            tick: tick, s_sim: s_sim, s_shown: s_shown, t_sim: t_sim, t_shown: t_shown, actual_sim: actual_sim,
            actual_shown: actual_shown, mps_sim: mps_sim, mps_shown: mps_shown, dv: dv, b_sim: b_sim,
            b_shown: b_shown, tr_sim: tr_sim, tr_shown: tr_shown, valid: valid, calls: calls, mps_lo: mps_lo,
            mps_hi: mps_hi, shown_lo: shown_lo, shown_hi: shown_hi, resp: resp, resp_target: resp_target
        };
        type opred_held = Held { range: range, state: state, cursor: cursor };
        type pstk_event = Event { kind: kind, id: id, value: value };
        type pstk_record = Record {
            flags: flags, capture16: capture16, cursor: cursor, aim: aim, steer: steer, view: view, fov: fov,
            target: target, count: count, events: events, pick: pick, pick_point: pick_point,
            pick_vector: pick_vector, pick_distance: pick_distance, has_ledger: has_ledger, ledger: ledger
        };
    }
    c_includes {
        "presentation/render/own_throttle/c_kept.h";
    }
}

/// The held state of input `id` (C's othr_state_index into pilot_stock's replay states): its index, -1 none.
pub fn state_index(id: u32) -> i32 {
    replay_state_index(id)
}

/// pres_open, pres_slot and pstk_scope_slot: whether the own slot's presentation scope is open (C's test).
pub fn presenting(slot: u32) -> bool {
    !(pstk_scope_slot() != 0
        || if slot == 1 { pres_open() != 0 } else { pres_open() == 0 || pres_slot() != slot })
}
