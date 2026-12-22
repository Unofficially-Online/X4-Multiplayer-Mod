//! What the C unit sees of path budget while C code still reads it (tools/dev/rust_shell.py): the state the gate,
//! path_parallel, the hot join and the tests read and write, the functions they call, the Lua methods, and the C
//! this module asks for (gate.c's frame state, serial pathing's switches, portable math's thread freezer).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row, slice_mut};
use crate::win_ffi::c_long;
use x4::thread::Handle;

use super::block_arm::arm;
use super::block_encode::encode;
use super::block_restore::restore;
use super::block_verify::{check, owned};
use super::lua_export;
use super::state::STATE;
use super::status_write::write_status;
use super::types::{MAX, SIZE, STOP_REASON};
use super::view_restore::{overlaps, unpatch_copy};

/// The armed N (C's pbud_n, c_shared.h: path_parallel reads it by name).
pub fn n() -> u32 {
    n_c()
}

/// The armed N set (UI thread, at arming).
pub fn set_n(n: u32) {
    set_n_c(n);
}

/// The installed flag as C's int (C's pbud_installed, c_shared.h).
pub fn installed_raw() -> c_int {
    installed_c()
}

/// The block holds ours.
pub fn installed() -> bool {
    installed_c() != 0
}

/// The installed flag set (UI thread, at arming and restore).
pub fn set_installed(on: bool) {
    set_installed_c(flag(on));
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

/// Our block for `n` into C's `out` of PBUD_SIZE bytes (a test runs it on its own page).
fn encode_c(out: *mut u8, n: c_uint, to_next: i32, to_cheap: i32) {
    slice_mut(out, SIZE).copy_from_slice(&encode(n, to_next, to_cheap));
}

x4::c_api! {
    module "determinism/navigation/path_budget" prefix x4pbud;
    state {
        pbud_busy: c_uint = STATE.busy;
        pbud_restored: c_int = STATE.restored;
        pbud_any: Volatile<c_long> = STATE.any;
        pbud_failures: Volatile<i64> = STATE.failures;
        pbud_stage: *const c_char = STATE.stage;
    }
    functions {
        fn pbud_emit(out: *mut u8, n: c_uint, to_next: i32, to_cheap: i32) = encode_c(out, n, to_next, to_cheap);
        fn pbud_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn pbud_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        fn pbud_arm(n: c_uint) -> c_int = flag(arm(n));
        fn pbud_owned() -> c_int = flag(owned());
        fn pbud_check() -> c_int = flag(check());
        fn pbud_restore() = restore();
        fn pbud_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    lua {
        lua_path_budget = lua_export::path_budget;
        lua_path_budget_status = lua_export::path_budget_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_uint = "path_options";
        fn accept_ui() -> c_int = "accept_ui()";
        fn n_c() -> c_uint = "pbud_n";
        fn set_n_c(n: c_uint) -> c_uint = "(pbud_n = n)";
        fn installed_c() -> c_int = "pbud_installed";
        fn set_installed_c(on: c_int) -> c_int = "(pbud_installed = on)";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
    }
    constants {
        PBUD_STOP_REASON = STOP_REASON;
        PBUD_MAX = MAX;
        PBUD_SIZE = SIZE;
    }
}
