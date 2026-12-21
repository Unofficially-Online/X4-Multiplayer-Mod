//! What the C unit sees of the dynamic step rate while C code still reads it (tools/dev/rust_shell.py): the gate's
//! step, the permit parsers (lookahead, adaptive), the hot join, the own ship's path ahead and the tests; and one
//! import per neighbour it reads or writes: core/tick.h's rate, dt and pace schedule, the gate's start flag and
//! dt write, peer links, wire crypto and the presentation hook TRATE_SWITCHED (core/gate.c).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::*;
use x4::{CText, Row};

use super::rate_arm::{configure, reset, test_configure, test_due};
use super::state::STATE;
use super::types::{Entry, LEAD, LOAD_US, RING, STALL_US, STOP_REASON, TEST_MS_MAX};
use super::{
    entries_apply, entries_decode, entries_verify, loads_count, lua_export, status_write, steps_count,
};

/// The platform's dt write C installs: 1 when X4's dt word now holds 1/hz (C's trate_write_dt's type).
pub type WriteDtFn = extern "C" fn(c_uint) -> c_int;

/// C's TRATE_RING by its C name (an array length).
const TRATE_RING: usize = RING;

/// The `n` bytes of a permit's text (C reads `s[0]` only when n > 0: NULL with n > 0 ends the process, as C's fault).
fn text_of<'a>(s: *const c_char, n: usize) -> &'a [u8] {
    if n == 0 {
        return &[];
    }
    assert!(!s.is_null(), "trate_field: s");
    slice(s.cast::<u8>(), n)
}

/// trate_load_report: the checks first (the buffer stays untouched when no report is due), then the report.
#[allow(clippy::too_many_arguments)] // C's prototype
fn load_report(
    out: *mut c_char,
    capacity: usize,
    now: i64,
    freq: i64,
    token: *const c_char,
    slot: c_uint,
    tick: u64,
    frame_us: u64,
) -> c_int {
    if !loads_count::report_due(now, freq) {
        return 0;
    }
    let mut row = Row::begin_c(out, capacity);
    loads_count::write_report(&mut row, now, CText::from_c(token), slot, tick, frame_us)
}

x4::c_api! {
    module "core/tick_rate" prefix x4trate;
    state {
        trate_armed: c_int = STATE.armed;
        trate_min: c_uint = STATE.min_hz;
        trate_max: c_uint = STATE.max_hz;
        trate_ring: [Entry; TRATE_RING] = STATE.ring;
        trate_epoch: u64 = STATE.epoch;
        trate_pending: c_int = STATE.pending;
        trate_fresh: c_int = STATE.fresh;
        trate_switches: u64 = STATE.switches;
        trate_last_tick: u64 = STATE.last_tick;
        trate_copies: u64 = STATE.copies;
        trate_last_from: c_uint = STATE.last_from;
        trate_last_to: c_uint = STATE.last_to;
        trate_why: CText = STATE.why;
        trate_write_dt: Option<extern "C" fn(c_uint) -> c_int> = STATE.write_dt;
        trate_load_n: u64 = STATE.load_n;
        trate_load_max_us: u64 = STATE.load_max_us;
        trate_load_reports: u64 = STATE.load_reports;
        trate_load_stalls: u64 = STATE.load_stalls;
        trate_units: u64 = STATE.units;
        trate_test_ms: c_uint = STATE.test_ms;
        trate_test_steps: u64 = STATE.test_steps;
    }
    functions {
        fn trate_configure(lo: f64, hi: f64, started: c_int) -> c_int = flag(configure(lo, hi, started != 0));
        fn trate_reset() = reset();
        fn trate_field(s: *const c_char, n: usize, e: *mut Entry) -> c_int =
            entries_decode::field(text_of(s, n), slice_mut(e, 1).first_mut().expect("e"));
        fn trate_note(e: *const Entry, completed: u64) -> c_uint =
            entries_verify::note(&{ *refer(e).expect("e") }, completed);
        fn trate_join_snapshot(epoch: *mut u64, start: *mut u64, hz: *mut c_uint, armed: *mut c_int,
                               pending: *mut c_int) =
            entries_verify::join_snapshot(
                slice_mut(epoch, 1).first_mut().expect("epoch"),
                slice_mut(start, 1).first_mut().expect("start"),
                slice_mut(hz, 1).first_mut().expect("hz"),
                slice_mut(armed, 1).first_mut().expect("armed"),
                slice_mut(pending, 1).first_mut().expect("pending"),
            );
        fn trate_join_adopt(epoch: u64, start: u64, hz: c_uint, pending: c_int) -> c_int =
            flag(entries_verify::join_adopt(epoch, start, hz, pending));
        fn gate_tick_dt_at(tick: u64) -> f64 = entries_apply::dt_at(tick);
        fn trate_step(tick: u64, freq: i64) -> c_uint = entries_apply::step(tick, freq);
        fn trate_count() = steps_count::count();
        fn trate_load_note(at: i64, freq: i64, idle_us: u64) = loads_count::note(at, freq, idle_us);
        fn trate_load_report(out: *mut c_char, capacity: usize, now: i64, freq: i64, token: *const c_char, slot: c_uint,
                             tick: u64, frame_us: u64) -> c_int = load_report(out, capacity, now, freq, token, slot, tick, frame_us);
        fn trate_test_configure(ms: f64, from: f64, to: f64, started: c_int) -> c_int =
            flag(test_configure(ms, from, to, started != 0));
        fn trate_test_due(tick: u64) -> c_int = flag(test_due(tick));
        fn trate_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, |r| {
            status_write::write_status(r);
        });
    }
    lua {
        lua_pace_debt = lua_export::pace_debt;
        lua_pace_status = lua_export::pace_status;
        lua_tick_dynamic = lua_export::tick_dynamic;
        lua_tick_test_load = lua_export::tick_test_load;
        lua_tick_dynamic_status = lua_export::tick_dynamic_status;
        lua_tick_now = lua_export::tick_now;
    }
    imports {
        fn set_debt_from(from: u64) = "(void)(gate_pace_debt_from = from)";
        fn set_debt_to(to: u64) = "(void)(gate_pace_debt_to = to)";
        fn pace_row(out: *mut c_char, capacity: usize) -> c_int = "pace_status(out, capacity)";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn set_tick_hz(hz: c_uint) = "(void)(gate_tick_hz = hz)";
        fn tick_base() -> c_uint = "gate_tick_base";
        fn tick_hz_valid_c(hz: c_uint) -> c_int = "gate_tick_hz_valid(hz)";
        fn tick_dt() -> f64 = "gate_tick_dt()";
        fn pace_origin() -> i64 = "gate_pace.origin";
        fn pace_count() -> u64 = "gate_pace.count";
        fn set_pace_origin(origin: i64) = "(void)(gate_pace.origin = origin)";
        fn set_pace_count(count: u64) = "(void)(gate_pace.count = count)";
        fn rate_switched(from: c_uint, to: c_uint) = "TRATE_SWITCHED(from, to)";
        fn started_c() -> c_int = "used";
        fn peer_on_c() -> c_int = "peer_on()";
        fn wire_sealed_c() -> c_int = "wcg.armed";
        fn dt_writer() -> Option<extern "C" fn(c_uint) -> c_int> = "trate_dt_write";
    }
    constants {
        TRATE_STOP_REASON = STOP_REASON;
        TRATE_RING = RING;
        TRATE_LEAD = LEAD;
        TRATE_LOAD_US = LOAD_US;
        TRATE_STALL_US = STALL_US;
        TRATE_TEST_MS_MAX = TEST_MS_MAX;
    }
    layouts {
        type trate_entry = Entry { epoch: epoch, start: start, hz: hz };
    }
}

/// gate_tick_hz_valid(hz): a whole rate the gate runs (core/tick.h).
pub fn tick_hz_valid(hz: c_uint) -> bool {
    tick_hz_valid_c(hz) != 0
}

/// The gate has started (C's `used`): arming then only confirms the values already set.
pub fn started() -> bool {
    started_c() != 0
}

/// Peer links are on (peer_on()): the dynamic rate is refused with them, as the relay refuses it.
pub fn peer_links_on() -> bool {
    peer_on_c() != 0
}

/// The wire crypto is armed (wcg.armed): the dynamic rate is refused with it, as the relay refuses it.
pub fn wire_sealed() -> bool {
    wire_sealed_c() != 0
}
