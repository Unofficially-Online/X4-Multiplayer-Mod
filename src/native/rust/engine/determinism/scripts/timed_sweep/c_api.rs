//! What the C unit sees of timed sweep while C code still reads it (tools/dev/rust_shell.py). The entry hook,
//! its pins, page and arming, and the ring of observed rows with its lock stay C (c_kept.h, c_kept_row.h,
//! c_shared_page.h, c_shared_ring.h).
use crate::win_ffi::c_ulong;
use x4::Row;
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};

use super::state::STATE;
use super::types::{
    BY_CACHE, BY_CAMERA, BY_COUNT, BY_MAIN, BY_PRESENT, BY_RENDER, BY_UI, BY_VIEW, MODE_OBSERVE, MODE_OFF,
    MODE_ON, ROWS, RingRow, UI_CAMERA, UI_NONE, UI_PRESENT, UI_RENDER, UI_SLOT6, UI_VIEW,
};
use super::{lua_export, scope_resolve, status_write, sweep_apply};

/// C's TSW_BY_N by its C name (an array length).
const TSW_BY_N: usize = BY_COUNT;

/// The clock's time word (anim_clock's animc_now()); None when it has none.
pub fn now() -> Option<Word<f64>> {
    Word::from_c(now_c().cast_mut())
}

/// C's tsw_row_text: the row of `index`, 0 past the last (`out` untouched then).
fn row_text_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status_write::row_text(index, &mut row)
}

/// C's tsw_status.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

x4::c_api! {
    module "determinism/scripts/timed_sweep" prefix x4tsw;
    state {
        tsw_mode: c_int = STATE.mode;
        tsw_installed: c_int = STATE.installed;
        tsw_why: *const c_char = STATE.why;
        tsw_sim: Volatile<i64> = STATE.sim;
        tsw_local: Volatile<i64> = STATE.local;
        tsw_passed: Volatile<i64> = STATE.passed;
        tsw_by: [Volatile<i64>; TSW_BY_N] = STATE.by;
        tsw_rows: Volatile<i64> = STATE.rows;
        tsw_hash: Volatile<i64> = STATE.hash;
        tsw_original_test: Option<extern "C" fn(Opaque)> = STATE.original_test;
        tsw_scope_test: Option<extern "C" fn() -> c_int> = STATE.scope_test;
    }
    functions {
        fn tsw_scope() -> c_int = scope_resolve::scope();
        fn tsw_dispatch(list: Opaque) = sweep_apply::dispatch(list);
        fn tsw_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn tsw_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_text_c(index, out, capacity);
    }
    lua {
        lua_timed_sweep = lua_export::timed_sweep;
        lua_timed_sweep_status = lua_export::timed_sweep_status;
        lua_timed_sweep_row = lua_export::timed_sweep_row;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn stats_issued() -> u64 = "stats.issued";
        fn main_thread() -> c_ulong = "main_thread";
        fn saver() -> c_int = "tsw_saver";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn view_ui_scope() -> c_uint = "view_ui_scope()";
        fn animl_local_context() -> c_uint = "animl_local_context()";
        fn now_c() -> *const f64 = "animc_now()";
        fn trampoline() -> Option<extern "C" fn(Opaque)> = "(tsw_fn)(void *)(tsw_page + TSW_TRAMPOLINE)";
        fn row_write(by: c_uint, next: f64, now: f64, after: f64, swept: c_uint) =
            "tsw_row(by, next, now, after, swept)";
        fn ring_at(index: u64, out: &mut RingRow) =
            "(EnterCriticalSection(&tsw_lock), *out = tsw_ring[index % TSW_ROWS], LeaveCriticalSection(&tsw_lock))";
        fn intact() -> c_int = "tsw_intact()";
        fn arm(mode: c_int) -> c_int = "tsw_arm(mode)";
    }
    constants {
        TSW_OFF = MODE_OFF;
        TSW_ON = MODE_ON;
        TSW_OBSERVE = MODE_OBSERVE;
        TSW_BY_RENDER = BY_RENDER;
        TSW_BY_CAMERA = BY_CAMERA;
        TSW_BY_UI = BY_UI;
        TSW_BY_PRESENT = BY_PRESENT;
        TSW_BY_VIEW = BY_VIEW;
        TSW_BY_CACHE = BY_CACHE;
        TSW_BY_MAIN = BY_MAIN;
        TSW_BY_N = BY_COUNT;
        TSW_ROWS = ROWS;
        VIEW_UI_NONE = UI_NONE;
        VIEW_UI_PRESENT = UI_PRESENT;
        VIEW_UI_VIEW = UI_VIEW;
        VIEW_UI_RENDER = UI_RENDER;
        VIEW_UI_SLOT6 = UI_SLOT6;
        VIEW_UI_CAMERA = UI_CAMERA;
    }
    layouts {
        type tsw_row_t = RingRow { tick: tick, next: next, now: now, after: after, by: by, swept: swept };
    }
    c_includes {
        "determinism/scripts/timed_sweep/c_shared_page.h";
        "determinism/scripts/timed_sweep/c_shared_ring.h";
        "determinism/scripts/timed_sweep/c_kept_row.h";
        "determinism/scripts/timed_sweep/c_kept.h";
    }
}
