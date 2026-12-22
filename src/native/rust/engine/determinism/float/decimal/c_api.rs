//! What the C unit sees of decimal while C code still reads it (tools/dev/rust_shell.py): the state the gate, the
//! hot join and the tests read and write, the functions they call, the Lua methods, and the C this module asks
//! for (gate.c's frame state, the kept table of the reader entries, portable math's thread freezer, view_points'
//! compare-and-swap).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row, slice_mut};
use crate::win_ffi::c_long;
use x4::thread::Handle;

use super::entries_arm::arm;
use super::entries_restore::restore;
use super::entries_switch::switch;
use super::jump_bytes::stub_bytes;
use super::lua_export;
use super::page_write::alloc_page;
use super::site_verify::{check, owned, page_ok, pins_ok, state_of};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{COUNT, STOP_REASON, STUB};
use super::view_restore::{overlaps, unpatch_copy};

/// The readers, under the C macro name the originals' rows are spelled with.
const PDEC_COUNT: usize = COUNT;

/// Reader entry `i`'s 9.00 RVA (the kept table).
pub fn site_rva(i: usize) -> u32 {
    site_rva_c(i as c_uint)
}

/// Reader `i`'s pinned bytes.
pub fn site_size(i: usize) -> usize {
    site_size_c(i as c_uint) as usize
}

/// Reader `i`'s pin digest (64 hex digits and a NUL, the kept table's).
pub fn site_sha(i: usize) -> *const c_char {
    site_sha_c(i as c_uint)
}

/// Reader `i`'s replacement, what stub i jumps to (the kept C reader's address).
pub fn site_target(i: usize) -> usize {
    site_target_c(i as c_uint) as usize
}

/// `expected` at a 9.00 RVA swapped for `value` by view_points' compare-and-swap; whether it was there.
pub fn swap_bytes(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    view_cas_bytes(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint) != 0
}

/// The thread freezer (portable math's kept C): every other thread suspended and the page-protection lock held.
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

/// The patch view over a C copy: nothing touched unless the view covers it.
fn unpatch_copy_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(source as usize, bytes, || slice_mut(copy.cast::<u8>(), bytes));
}

/// Stub `i`'s sixteen bytes into C's `out` (a test writes them onto its own page).
fn stub_bytes_c(i: c_uint, out: *mut u8) {
    slice_mut(out, STUB).copy_from_slice(&stub_bytes(i as usize));
}

x4::c_api! {
    module "determinism/float/decimal" prefix x4pdec;
    state {
        pdec_installed: c_int = STATE.installed;
        pdec_restored: c_int = STATE.restored;
        pdec_page: *mut u8 = STATE.page;
        pdec_original: [[u8; 5]; PDEC_COUNT] = STATE.original;
        pdec_any: Volatile<c_long> = STATE.any;
        pdec_busy: c_uint = STATE.busy;
        pdec_failures: Volatile<i64> = STATE.failures;
        pdec_stage: *const c_char = STATE.stage;
    }
    functions {
        fn pdec_stub_bytes(i: c_uint, out: *mut u8) = stub_bytes_c(i, out);
        fn pdec_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn pdec_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        fn pdec_state(i: c_uint) -> c_int = state_of(i as usize);
        fn pdec_page_ok() -> c_int = flag(page_ok());
        fn pdec_alloc_page() -> *mut u8 = alloc_page();
        fn pdec_switch(install: c_int) -> c_int = switch(install != 0);
        fn pdec_pins() -> c_int = flag(pins_ok());
        fn pdec_arm() -> c_int = flag(arm());
        fn pdec_owned() -> c_int = flag(owned());
        fn pdec_check() -> c_int = flag(check());
        fn pdec_restore() = restore();
        fn pdec_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    lua {
        lua_decimal = lua_export::decimal;
        lua_decimal_status = lua_export::decimal_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn accept_ui() -> c_int = "accept_ui()";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
        fn site_rva_c(i: c_uint) -> c_uint = "pdec_sites[i].rva";
        fn site_size_c(i: c_uint) -> c_uint = "pdec_sites[i].size";
        fn site_sha_c(i: c_uint) -> *const c_char = "pdec_sites[i].sha";
        fn site_target_c(i: c_uint) -> *mut c_void = "pdec_sites[i].target";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
    }
    constants {
        PDEC_STOP_REASON = STOP_REASON;
        PDEC_COUNT = COUNT;
    }
    c_includes {
        "determinism/float/decimal/c_kept.h";
    }
}
