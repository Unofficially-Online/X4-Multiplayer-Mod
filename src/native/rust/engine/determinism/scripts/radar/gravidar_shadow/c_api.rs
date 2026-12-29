//! What the C unit sees of gravidar shadow while C code still reads it (tools/dev/rust_shell.py). The side table,
//! the hooks that use it, the lookup's entry and the verify stay C (c_kept_*.h); they call the window and the census
//! here and count into this state by their C names.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::{Volatile, c_char, c_int, c_uint, flag, put, slice_mut};
use x4::data::{active_gravidar_unit, avoidance_cache, gravidar, stub};
use x4::{Address, CText, Row};

use super::callers_count::note;
use super::copies_filter::{overlaps, unpatch_copy};
use super::shadow_install::install;
use super::shadow_restore::restore;
use super::sites_compute::code;
use super::sites_verify::{owned, pinned, sites_state, vtable_ok};
use super::state::STATE;
use super::types::{
    BUCKETS, Bucket, CENSUS, CODE_BYTES, CREATE_STUB, CREATE_STUB_BYTES, Census, ENTRY_STUB, LookupFn,
    PAGE_BYTES, READ_STUB, TRAMPOLINE, VERIFY_EVERY,
};
use super::window_set;
use crate::perf::v3_scripts::radar;

/// C's GSHADOW_CENSUS (the census table's length).
pub const GSHADOW_CENSUS: usize = CENSUS;

/// The lookup at `at` (the trampoline on our page) as a function (C's `(gshadow_lookup_fn)(void *)page`).
pub fn lookup_at(at: Address) -> Option<LookupFn> {
    at.as_c_fn::<LookupFn>()
}

/// Our code at the page's start into C's buffer of GSHADOW_CODE bytes (the tests' compare).
fn code_into(out: *mut u8) {
    put(out.cast::<[u8; CODE_BYTES]>(), code());
}

/// The copy helper on C's buffer of `bytes` bytes read from `source`.
fn unpatch_copy_into(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(Address::new(source as usize), slice_mut(copy.cast::<u8>(), bytes));
}

/// The row's part in C's buffer (status_continue; the part's own answer).
fn status_into(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    super::status_write::status(&mut row)
}

/// Compare-and-swap of 4 bytes of X4's code at a 9.00 RVA (C's view_cas_bytes).
pub fn cas4(rva: u32, expected: &[u8; 4], value: &[u8; 4]) -> bool {
    view_cas4(rva, expected, value) != 0
}

/// Compare-and-swap of 5 bytes of X4's code at a 9.00 RVA (C's view_cas_bytes).
pub fn cas5(rva: u32, expected: &[u8; 5], value: &[u8; 5]) -> bool {
    view_cas5(rva, expected, value) != 0
}

/// Compare-and-swap of 8 bytes of X4's code at a 9.00 RVA (C's view_cas_bytes).
pub fn cas8(rva: u32, expected: &[u8; 8], value: &[u8; 8]) -> bool {
    view_cas8(rva, expected, value) != 0
}

/// The scan and its list apply are pinned (C's gwide_pinned).
pub fn wide_pinned() -> bool {
    wide_pinned_c() != 0
}

/// The kept C window marks: the marking word set (C's InterlockedExchange(&gshadow_marking, v)).
pub fn marking_set(value: c_long) {
    marking_exchange(value);
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar_shadow" prefix x4gsh;
    state {
        gshadow_table: *mut Bucket = STATE.table;
        gshadow_open: Volatile<c_long> = STATE.open;
        gshadow_active: Volatile<c_long> = STATE.active;
        gshadow_patched: Volatile<c_long> = STATE.patched;
        gshadow_installed: c_int = STATE.installed;
        gshadow_restored: c_int = STATE.restored;
        gshadow_page: *mut u8 = STATE.page;
        gshadow_stage: *const c_char = STATE.stage;
        gshadow_original: Option<extern "C" fn(*mut c_void, u64) -> *mut c_void> = STATE.original;
        gshadow_entry_next: Option<extern "C" fn(*mut c_void, u64) -> *mut c_void> = STATE.entry_next;
        gshadow_gthread: *mut c_void = STATE.watch.gthread;
        gshadow_census: [Census; GSHADOW_CENSUS] = STATE.watch.census;
        gshadow_entry_calls: Volatile<i64> = STATE.watch.entry_calls;
        gshadow_own: Volatile<i64> = STATE.watch.own;
        gshadow_foreign: Volatile<i64> = STATE.watch.foreign;
        gshadow_foreign_active: Volatile<i64> = STATE.watch.foreign_active;
        gshadow_census_full: Volatile<i64> = STATE.watch.census_full;
        gshadow_verifies: u64 = STATE.verify.verifies;
        gshadow_verified: u64 = STATE.verify.verified;
        gshadow_missed: u64 = STATE.verify.missed;
        gshadow_missed_id: u64 = STATE.verify.missed_id;
        gshadow_verify_us: u64 = STATE.verify.verify_us;
        gshadow_verify_gone: u64 = STATE.verify.gone;
        gshadow_active_vt: *mut c_void = STATE.active_vt;
        gshadow_windows: u64 = STATE.counts.windows;
        gshadow_entries: u64 = STATE.counts.entries;
        gshadow_ids: u64 = STATE.counts.ids;
        gshadow_max_entries: u64 = STATE.counts.max_entries;
        gshadow_max_ids: u64 = STATE.counts.max_ids;
        gshadow_chunk_count: u64 = STATE.counts.chunks;
        gshadow_lookups: Volatile<i64> = STATE.counts.lookups;
        gshadow_shadowed: Volatile<i64> = STATE.counts.shadowed;
        gshadow_cors: Volatile<i64> = STATE.counts.cors;
        gshadow_cows: Volatile<i64> = STATE.counts.cows;
        gshadow_replaced: Volatile<i64> = STATE.counts.replaced;
        gshadow_pins: Volatile<i64> = STATE.counts.pins;
        gshadow_failures: Volatile<i64> = STATE.counts.failures;
        gshadow_unwind_added: c_int = STATE.unwind_added;
    }
    functions {
        fn gshadow_enter() -> c_int = flag(window_set::enter());
        fn gshadow_leave() = window_set::leave();
        fn gshadow_fail() = window_set::fail();
        fn gshadow_window_open() = window_set::open();
        fn gshadow_window_close() = window_set::close();
        // X4MP_V4_RADAR (perf/v3_scripts/radar): 1 a copy, 2 the unit behind the radar's join, 0 as ever.
        fn gshadow_beside(caller: usize) -> c_int = radar::lookup(caller);
        fn gshadow_beside_join() = radar::join_for_unit();
        fn gshadow_beside_factor(unit: *const c_void) -> f32 = radar::factor(Address::new(unit as usize));
        fn gshadow_note(caller: usize, unit: *const c_void) = note(caller, Address::new(unit as usize));
        fn gshadow_code(out: *mut u8) = code_into(out);
        fn gshadow_sites_state() -> c_int = sites_state().to_c();
        fn gshadow_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(Address::new(source as usize), bytes));
        fn gshadow_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_into(source, copy, bytes);
        fn gshadow_pinned() -> c_int = flag(pinned());
        fn gshadow_vtable_ok() -> c_int = flag(vtable_ok());
        fn gshadow_install() -> c_int = flag(install());
        fn gshadow_restore() = restore();
        fn gshadow_owned() -> c_int = flag(owned());
        fn gshadow_status(out: *mut c_char, capacity: usize) -> c_int = status_into(out, capacity);
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn image_base() -> Address = "image";
        fn gravidar_unit_installed() -> c_int = "gravidar_unit_installed";
        fn gravidar_thread_slot() -> Address = "gravidar_thread_slot";
        fn gravidar_find_slot() -> Address = "gravidar_find_slot()";
        fn gravidar_failure_count() = "(void)InterlockedIncrement64(&gravidar_failures)";
        fn wide_pinned_c() -> c_int = "gwide_pinned()";
        fn thread_class() -> c_uint = "path_thread_class()";
        fn thread_name(class: c_uint) -> CText = "path_thread_name(class)";
        fn caller_rva(caller: usize) -> u64 =
            "image && caller >= (uintptr_t)image && caller < (uintptr_t)X4P(X4_RVA_IMAGE_END)
             ? (uint64_t)X4R(caller) : 0xffffffffu";
        fn lookup_hook() -> usize = "(uintptr_t)gshadow_lookup";
        fn replacing_hook() -> usize = "(uintptr_t)gshadow_replacing";
        fn entry_hook() -> usize = "(uintptr_t)gshadow_entry_hook";
        fn marking_exchange(value: c_long) -> c_long = "InterlockedExchange(&gshadow_marking, value)";
        fn table_restart() =
            "(AcquireSRWLockExclusive(&gshadow_lock),
              (void)(++gshadow_gen || (memset(gshadow_table, 0, GSHADOW_BUCKETS * sizeof(gshadow_bucket)), gshadow_gen = 1)),
              gshadow_chunk_now = NULL, gshadow_entries = gshadow_ids = 0, gshadow_pins_window = 0,
              ReleaseSRWLockExclusive(&gshadow_lock))";
        fn view_cas4(rva: c_uint, expected: &[u8; 4], value: &[u8; 4]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 4)";
        fn view_cas5(rva: c_uint, expected: &[u8; 5], value: &[u8; 5]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 5)";
        fn view_cas8(rva: c_uint, expected: &[u8; 8], value: &[u8; 8]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 8)";
    }
    constants {
        GSHADOW_READ_SITE = avoidance_cache::site::REFRESH_UNIT_LOOKUP_SITE.rva;
        GSHADOW_LOOKUP = gravidar::function::FIND_UNIT.rva;
        GSHADOW_CREATE_SITE = gravidar::proposed::site::NEW_PASSIVE_UNIT_CREATE_SITE.rva;
        GSHADOW_ACTIVE_VT = active_gravidar_unit::global::VTABLE.rva;
        GSHADOW_ALWAYS_TRUE = stub::rva::RETURN_TRUE;
        GSHADOW_PAGE = PAGE_BYTES;
        GSHADOW_READ_STUB = READ_STUB;
        GSHADOW_CREATE_STUB = CREATE_STUB;
        GSHADOW_CREATE_STUB_SIZE = CREATE_STUB_BYTES;
        GSHADOW_ENTRY_STUB = ENTRY_STUB;
        GSHADOW_TRAMPOLINE = TRAMPOLINE;
        GSHADOW_CODE = CODE_BYTES;
        GSHADOW_CENSUS = CENSUS;
        GSHADOW_VERIFY_EVERY = VERIFY_EVERY;
        GSHADOW_BUCKETS = BUCKETS;
    }
    layouts {
        type gshadow_census_t = Census { key: key, calls: calls, active: active };
        type gshadow_bucket = Bucket { gen: generation, pad: pad, head: head };
    }
    c_includes {
        "determinism/scripts/radar/gravidar_shadow/c_kept_table.h";
        "determinism/scripts/radar/gravidar_shadow/c_kept_hooks.h";
        "determinism/scripts/radar/gravidar_shadow/c_kept_watch.h";
    }
}
