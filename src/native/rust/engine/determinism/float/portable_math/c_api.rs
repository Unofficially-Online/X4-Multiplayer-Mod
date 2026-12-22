//! What the C unit sees of portable math while C code still reads it (tools/dev/rust_shell.py): the state the
//! gate and the tests read and write, the functions they call, the Lua methods, and the C this module asks for
//! (gate.c's frame state, the library's known answer, the kept C site table and thread freezer, view_points'
//! compare-and-swap).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row, slice_mut};
use crate::win_ffi::c_long;
use x4::thread::Handle;

use super::entries_arm::arm;
use super::entries_install::switch;
use super::entries_restore::restore;
use super::lua_export;
use super::page_write::{alloc_page, write_page};
use super::site_verify::{check, owned, page_ok, pins_ok, state_of};
use super::state::STATE;
use super::status_write::write_status;
use super::trig_compute;
use super::types::{COUNT, PAGE_ANCHOR, STOP_REASON, STUB};
use super::view_restore::{overlaps, unpatch_copy};

/// The entries, under the C macro name the state's array length is spelled with.
const PMATH_COUNT: usize = COUNT;

/// Entry `i`'s 9.00 RVA (the kept C site table).
pub fn site_rva(i: usize) -> u32 {
    site_rva_c(i as c_uint)
}

/// Entry `i`'s pinned function size.
pub fn site_size(i: usize) -> u32 {
    site_size_c(i as c_uint)
}

/// Entry `i`'s pin: the SHA-256 of its function in hex (a C string of the table).
pub fn site_sha(i: usize) -> *const c_char {
    site_sha_c(i as c_uint)
}

/// The address entry `i`'s stub jumps to: the library's function or a kept C replacement.
pub fn site_target(i: usize) -> usize {
    site_target_c(i as c_uint, flag(STATE.trig.enabled()))
}

/// `expected` at a 9.00 RVA swapped for `value` by view_points' compare-and-swap; whether it was there.
pub fn swap_bytes(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    view_cas_bytes(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint) != 0
}

/// The thread freezer (kept C): every other thread suspended and the page-protection lock held; false: nothing.
pub fn freeze() -> bool {
    freeze_c() != 0
}

/// The frozen threads resumed and the lock left.
pub fn thaw() {
    thaw_c();
}

/// The number of threads the freezer holds.
pub fn frozen_count() -> usize {
    frozen_count_c() as usize
}

/// Frozen thread `i`'s handle.
pub fn frozen_thread(i: usize) -> Option<Handle> {
    Handle::from_raw(frozen_thread_c(i as c_uint))
}

/// The most threads one freeze held (the freezer's own record, any module's freeze).
pub fn frozen_max() -> u32 {
    frozen_max_c()
}

/// The patch view over a C copy: nothing touched unless the view covers it.
fn unpatch_copy_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(source as usize, bytes, || slice_mut(copy.cast::<u8>(), bytes));
}

// Rust-only targets, referenced by the SSE adapters and target selector in c_kept.h.
x4::c_api_function! { [] x4pmath cached_sin(x: f32) -> f32 = trig_compute::scalar(x, false) }
x4::c_api_function! { [] x4pmath cached_cos(x: f32) -> f32 = trig_compute::scalar(x, true) }
x4::c_api_function! { [] x4pmath cached_pair(x: f32) -> u64 = trig_compute::pair(x) }
x4::c_api_function! { [] x4pmath cached_two(a: f32, b: f32, out: *mut f32) = trig_compute::pair_two(a, b, out) }

x4::c_api! {
    module "determinism/float/portable_math" prefix x4pmath;
    state {
        pmath_installed: c_int = STATE.installed;
        pmath_restored: c_int = STATE.restored;
        pmath_fma3: c_int = STATE.fma3;
        pmath_page: *mut u8 = STATE.page;
        pmath_original: [[u8; 5]; PMATH_COUNT] = STATE.original;
        pmath_any: Volatile<c_long> = STATE.any;
        pmath_lo: usize = STATE.lo;
        pmath_hi: usize = STATE.hi;
        pmath_kat_value: u64 = STATE.kat_value;
        pmath_busy: c_uint = STATE.busy;
        pmath_attempts: c_uint = STATE.attempts;
        pmath_failures: Volatile<i64> = STATE.failures;
        pmath_stage: *const c_char = STATE.stage;
    }
    functions {
        fn pmath_alloc_page() -> *mut u8 = alloc_page().as_c();
        fn pmath_write_page() -> c_int = flag(write_page());
        fn pmath_page_ok() -> c_int = flag(page_ok());
        fn pmath_pins() -> c_int = flag(pins_ok());
        fn pmath_state(i: c_uint) -> c_int = state_of(i as usize);
        fn pmath_switch(install: c_int) -> c_int = switch(install != 0);
        fn pmath_arm() -> c_int = flag(arm());
        fn pmath_owned() -> c_int = flag(owned());
        fn pmath_check() -> c_int = flag(check());
        fn pmath_restore() = restore();
        fn pmath_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
        fn pmath_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn pmath_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
    }
    lua {
        lua_portable_math = lua_export::portable_math;
        lua_portable_math_status = lua_export::portable_math_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn accept_ui() -> c_int = "accept_ui()";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
        fn x4pm_kat() -> u64 = "x4pm_kat()";
        fn kat_expected() -> u64 = "X4PM_KAT_EXPECTED";
        fn site_rva_c(i: c_uint) -> c_uint = "pmath_sites[i].rva";
        fn site_size_c(i: c_uint) -> c_uint = "pmath_sites[i].size";
        fn site_sha_c(i: c_uint) -> *const c_char = "pmath_sites[i].sha";
        fn site_target_c(i: c_uint, cached: c_int) -> usize = "(uintptr_t)pmath_trig_target(i, cached)";
        fn sine(x: f32) -> f32 = "x4pm_sinf(x)";
        fn cosine(x: f32) -> f32 = "x4pm_cosf(x)";
        fn sine_cosine(x: f32, s: &mut f32, c: &mut f32) -> c_int = "(x4pm_sincosf(x, s, c), 0)";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
        fn frozen_max_c() -> c_uint = "pmath_frozen_max";
    }
    constants {
        PMATH_STOP_REASON = STOP_REASON;
        PMATH_COUNT = COUNT;
        PMATH_STUB = STUB;
        PMATH_PAGE_ANCHOR = PAGE_ANCHOR;
    }
    c_includes {
        "determinism/float/portable_math/c_kept.h";
    }
}
