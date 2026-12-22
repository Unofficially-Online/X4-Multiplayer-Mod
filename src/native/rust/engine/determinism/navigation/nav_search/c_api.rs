//! What the C unit sees of the nav search while C code still reads it (tools/dev/rust_shell.py): its state for the
//! kept C part, the gate and the tests; the two counter reads X4's loop calls through our page; the watch's entry
//! navs_hook (eight arguments and the return address) and its body; the rows, arming, check, restore and status.
//! The page, the sites, the original-byte view, the pins and the switches stay C (c_kept*.h).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::{LargeInteger, Opaque, SRWLOCK, Volatile, c_char, c_int, c_uint, put};
use crate::win_ffi::c_long;
use x4::crt::CBlock;
use x4::{Address, CText, Row};

use super::lua_export;
use super::rows_write::{RowFields, row_write};
use super::search_arm::{arm, check, restore, watch_arm};
use super::search_count::{budget, close, start, step};
use super::state::STATE;
use super::status_write::status_write;
use super::types::{CAP, Mode, PAST, RATE, RATE_MAX, STOP_REASON, ThreadSearch};
use super::watch_run::{SearchCall, watch_run};

/// The sink gate.nav_search_watch sets: the gate's crash notes (C's crash_note_write).
pub extern "C" fn note_write(text: *const c_char, n: c_int) {
    crash_note(text, n);
}

/// The watch's body behind the entry navs_hook: X4's eight search arguments and its return address `back`.
#[allow(clippy::too_many_arguments)]
pub extern "C" fn watch_entry(
    a: Opaque,
    b: Opaque,
    c: Opaque,
    d: Opaque,
    radius: f32,
    f: Opaque,
    g: u8,
    limit: f64,
    back: Address,
) -> f32 {
    watch_run(&SearchCall { a, b, c, d, radius, f, g, limit }, back)
}
// The watch's entry (C's navs_hook) X4's entry stub jumps to: eight arguments, the return address handed on.
x4::return_address_hook!(x4navs_navs_hook, watch_entry, 8);

/// The trampoline on our page: X4's seven entry bytes and the jump back (the kept C part's page).
pub fn trampoline() -> Address {
    trampoline_c()
}

/// The counter read at the loop's start (C's navs_start): X4's count through `out`; TRUE.
fn start_c(out: *mut LargeInteger, frame: *const u8) -> c_int {
    let count = start(Address::new(frame as usize));
    put(out, LargeInteger(count));
    1
}

/// The counter read at a step (C's navs_step): the count X4 compares through `out`; TRUE.
fn step_c(out: *mut LargeInteger, from: i64) -> c_int {
    let count = step(from);
    put(out, LargeInteger(count));
    1
}

/// navs_row's C shape over the caller's buffer.
fn row_c(out: *mut c_char, capacity: usize, fields: &RowFields) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    row_write(&mut row, fields);
    row.end()
}

/// The arming's mode name: the C text up to its 0 (NULL: none).
fn name_of(mode: CText) -> Option<&'static [u8]> {
    mode.bytes()
}

x4::c_api! {
    module "determinism/navigation/nav_search" prefix x4navs;
    state {
        navs_installed: c_int = STATE.installed;
        navs_restored: c_int = STATE.restored;
        navs_wrapped: c_int = STATE.wrapped;
        navs_mode: c_int = STATE.mode;
        navs_any: Volatile<c_long> = STATE.any;
        navs_rate: u64 = STATE.rate;
        navs_from: u64 = STATE.from;
        navs_to: u64 = STATE.to;
        navs_stage: CText = STATE.stage;
        navs_searches: Volatile<i64> = STATE.searches;
        navs_steps: Volatile<i64> = STATE.steps;
        navs_stops: Volatile<i64> = STATE.stops;
        navs_timeouts: Volatile<i64> = STATE.timeouts;
        navs_max_steps: Volatile<i64> = STATE.max_steps;
        navs_max_free: Volatile<i64> = STATE.max_free;
        navs_rows: Volatile<i64> = STATE.rows;
        navs_dropped: Volatile<i64> = STATE.dropped;
        navs_failures: Volatile<i64> = STATE.failures;
        navs_calls_seen: Volatile<i64> = STATE.calls_seen;
        navs_sink: Option<extern "C" fn(*const c_char, c_int)> = STATE.sink;
        navs_lock: SRWLOCK = STATE.lock;
        navs_buffer: Option<CBlock<c_char>> = STATE.buffer;
        navs_used: usize = STATE.used;
        navs_capacity: usize = STATE.capacity;
        navs_tick_seconds: f64 = STATE.tick_seconds;
        navs_qpc_hz: i64 = STATE.qpc_hz;
    }
    functions {
        fn navs_budget(limit: f64) -> u64 = budget(limit);
        fn navs_close() = close();
        #[hook] fn navs_start(out: *mut LargeInteger, frame: *const u8) -> c_int = start_c(out, frame);
        #[hook] fn navs_step(out: *mut LargeInteger, start: i64) -> c_int = step_c(out, start);
        fn navs_row(out: *mut c_char, capacity: usize, tick: u64, caller: c_uint, thread: c_char, limit: f64,
            steps: u64, runs: c_uint, stop: c_char, stop_steps: u64, result: f32, us: i64) -> c_int =
            row_c(out, capacity, &RowFields {
                tick, caller, thread: thread as u8, limit, steps, runs, stop: stop as u8, stop_steps, result, us,
            });
        fn navs_arm(mode: CText, rate: f64) -> c_int = c_int::from(arm(name_of(mode), rate));
        fn navs_watch_arm(from: f64, to: f64) -> c_int = c_int::from(watch_arm(from, to));
        fn navs_check() -> c_int = c_int::from(check());
        fn navs_restore() = restore();
        fn navs_status(out: *mut c_char, capacity: usize) -> c_int = x4::c::row(out, capacity, status_write);
    }
    lua {
        lua_nav_search = lua_export::nav_search;
        lua_nav_search_watch = lua_export::nav_search_watch;
        lua_nav_search_status = lua_export::nav_search_status;
    }
    imports {
        fn pins() -> c_int = "navs_pins()";
        fn start_site_state() -> c_int = "navs_site_state(NAVS_START_SITE)";
        fn step_site_state() -> c_int = "navs_site_state(NAVS_STEP_SITE)";
        fn entry_state() -> c_int = "navs_entry_state()";
        fn owned() -> c_int = "navs_owned()";
        fn tick_seconds_read(out: *mut f64) -> c_int = "read_local(X4P(NAVS_TICK_SECONDS), out, 8)";
        fn page_alloc() = "navs_page = navs_page ? navs_page : navs_alloc_page()";
        fn page_write() -> c_int = "navs_page && navs_write_page() && navs_page_ok()";
        fn switch_sites(install: c_int) -> c_int = "navs_switch_sites(install)";
        fn switch_entry(install: c_int) -> c_int = "navs_switch_entry(install)";
        fn trampoline_c() -> Address = "navs_page + NAVS_TRAMP";
        fn main_thread() -> u32 = "main_thread";
        fn crash_note(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
    }
    c_vars {
        #[thread_own] search: ThreadSearch = "navs_t";
    }
    constants {
        NAVS_STOP_REASON = STOP_REASON;
        NAVS_RATE = RATE;
        NAVS_RATE_MAX = RATE_MAX;
        NAVS_PAST = PAST;
        NAVS_CAP = CAP;
        NAVS_OFF = Mode::OFF.value();
        NAVS_OBSERVE = Mode::OBSERVE.value();
        NAVS_STEPS = Mode::STEPS.value();
        NAVS_LIMIT_AT = x4::data::nav_graph::SEARCH_LOOP_FRAME_LIMIT;
    }
    layouts {
        type navs_thread_t = ThreadSearch {
            steps: steps, budget: budget, total: total, stop_steps: stop_steps, limit: limit, runs: runs, stop: stop,
            open: open,
        };
    }
    c_includes {
        "determinism/navigation/nav_search/c_kept_site.h";
        "determinism/navigation/nav_search/c_kept_hook.h";
        "determinism/navigation/nav_search/c_kept.h";
    }
}
