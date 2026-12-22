//! What the C unit sees of exact reciprocal while C code still reads it (tools/dev/rust_shell.py): the state the
//! gate, the hot join and the tests read and write, the functions they call, the Lua methods, and the C this
//! module asks for (gate.c's frame state, the build table's digests, the shared
//! emitter, portable math's thread freezer, view_points' compare-and-swap).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::Address;
use x4::c::{Volatile, flag, row, slice_mut};
use crate::win_ffi::c_long;
use x4::thread::Handle;

use super::super::exact_reciprocal_sites::{self, Instruction, Window};
use super::lua_export;
use super::region_write::build;
use super::site_verify::{check, owned, pins_ok, state_of};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{
    CONSTANT_BYTES, CONSTANTS, DROP, MAX_WINDOW, PAGE_ANCHOR, REWRITTEN, SLOT, STOP_REASON, WINDOWS,
};
use super::view_restore::{overlaps, unpatch_copy};
use super::windows_arm::arm;
use super::windows_install::switch;
use super::windows_restore::restore;

/// The windows, under the C macro name the state's array lengths are spelled with.
const XRCP_WINDOWS: usize = WINDOWS;
/// A window's most bytes, under the C macro name the originals' rows are spelled with.
const XRCP_MAX_WINDOW: usize = MAX_WINDOW;

/// Window `i`'s 9.00 RVA from the generated table.
pub fn window_rva(i: usize) -> u32 {
    exact_reciprocal_sites::WINDOWS[i].rva
}

/// Window `i`'s length in bytes.
pub fn window_length(i: usize) -> usize {
    usize::from(exact_reciprocal_sites::WINDOWS[i].length)
}

/// Window `i`'s FNV-1a digest for 9.00 (the table's).
pub fn table_digest(i: usize) -> u64 {
    exact_reciprocal_sites::WINDOWS[i].digest
}

/// The running build's digest of window `i` (valid when the build carries digests and has every window's).
pub fn build_digest(i: usize) -> u64 {
    build_digest_c(i as c_uint)
}

/// The shared emitter's FNV-1a 64 of `bytes`.
pub fn fnv(bytes: &[u8]) -> u64 {
    fnv_c(bytes.as_ptr(), bytes.len())
}

/// The emitter's constants, what the region starts with.
pub fn constants() -> [u8; CONSTANT_BYTES] {
    let mut out = [0u8; CONSTANT_BYTES];
    for (k, byte) in out.iter_mut().enumerate() {
        *byte = constant_byte_c(k as c_uint);
    }
    out
}

/// Window `i`'s trampoline written in place by the shared emitter (the region writable); its size, None refused.
pub fn emit_window(i: usize, region: Address) -> Option<u32> {
    let mut size: c_uint = 0;
    let out = region.offset(CONSTANTS + i * SLOT).as_c();
    let window = &exact_reciprocal_sites::WINDOWS[i];
    (emit_window_c(out, i as c_uint, window, region.as_c(), &mut size) != 0).then_some(size)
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

x4::c_api! {
    module "determinism/float/exact_reciprocal" prefix x4xrcp;
    state {
        xrcp_region: *mut u8 = STATE.region;
        xrcp_region_size: usize = STATE.region_bytes;
        xrcp_original: [[u8; XRCP_MAX_WINDOW]; XRCP_WINDOWS] = STATE.original;
        xrcp_patched: [Volatile<u8>; XRCP_WINDOWS] = STATE.patched;
        xrcp_sizes: [u8; XRCP_WINDOWS] = STATE.sizes;
        xrcp_any: Volatile<c_long> = STATE.any;
        xrcp_installed: c_int = STATE.installed;
        xrcp_restored: c_int = STATE.restored;
        xrcp_busy: c_uint = STATE.busy;
        xrcp_attempts: c_uint = STATE.attempts;
        xrcp_failures: Volatile<i64> = STATE.failures;
        xrcp_stage: *const c_char = STATE.stage;
    }
    functions {
        fn xrcp_state(i: c_uint) -> c_int = state_of(i as usize);
        fn xrcp_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn xrcp_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        fn xrcp_pins() -> c_int = flag(pins_ok());
        fn xrcp_build() -> c_int = flag(build());
        fn xrcp_switch(install: c_int) -> c_int = switch(install != 0);
        fn xrcp_arm() -> c_int = flag(arm());
        fn xrcp_owned() -> c_int = flag(owned());
        fn xrcp_check() -> c_int = flag(check());
        fn xrcp_restore() = restore();
        fn xrcp_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    lua {
        lua_exact_reciprocal = lua_export::exact_reciprocal;
        lua_exact_reciprocal_status = lua_export::exact_reciprocal_status;
    }
    imports {
        fn area_arm() -> c_int = "arng_arm()";
        fn area_status(out: *mut u8, cap: usize) -> c_int = "arng_status((char *)out, cap)";
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn accept_ui() -> c_int = "accept_ui()";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
        fn build_has_digests() -> c_int = "x4_builds[x4_build].xrcp != NULL";
        fn build_digest_count() -> c_uint = "x4_builds[x4_build].nxrcp";
        fn build_digest_c(i: c_uint) -> u64 = "x4_builds[x4_build].xrcp[i]";
        fn fnv_c(p: *const u8, n: usize) -> u64 = "xrcp_fnv(p, n)";
        fn constant_byte_c(k: c_uint) -> u8 = "xrcp_constants[k]";
        fn emit_window_c(out: *mut u8, i: c_uint, w: *const Window, region: *const u8, size: *mut c_uint) -> c_int =
            "xrcp_emit_window(out, w, xrcp_original[i], X4P(w->rva), region, XRCP_DROP, size)";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
    }
    constants {
        XRCP_STOP_REASON = STOP_REASON;
        XRCP_DROP = DROP;
        XRCP_PAGE_ANCHOR = PAGE_ANCHOR;
        XRCP_WINDOWS = WINDOWS;
        XRCP_REWRITTEN = REWRITTEN;
        XRCP_MAX_WINDOW = MAX_WINDOW;
        XRCP_CONSTANTS = CONSTANTS;
        XRCP_SLOT = SLOT;
    }
    layouts {
        type xrcp_insn = Instruction { offset: offset, length: length, kind: kind, rip: rip };
        type xrcp_window = Window { rva: rva, length: length, count: count, digest: digest, insn: insn };
    }
}
