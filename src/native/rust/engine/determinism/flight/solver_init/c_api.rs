//! What the C unit sees of solver init while C code still reads it (tools/dev/rust_shell.py): the state the
//! tests and core/gate.c read, the functions they call, the two stubs' halves X4's threads reach through our
//! page, and what the module asks of C: the gate's check turn, the slot, view_points' compare-and-swap
//! and RtlAddFunctionTable.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::{Volatile, flag, put, row, slice_mut};
use x4::data::memory::function::ALLOCATE;
use x4::data::motion_solver::proposed::SIZE as SOLVER_SIZE;
use x4::data::motion_solver::proposed::function::CONSTRUCT;
use x4::hook::Code;
use x4::{Address, Cell};

use super::super::solver_init_sites::{self, Site};
use super::block_fill::{alloc_post, pre};
use super::bytes_unpatch::{overlaps, unpatch_copy};
use super::call_check::{call_state, find, on, pins_ok, rel, rel_at};
use super::lua_export;
use super::measure_read::measure_tick;
use super::page_write::{alloc_near, page_owned, thunk, write_page};
use super::sites_install::{call_form, check, owned, restore, slot_fill};
use super::state::STATE;
use super::status_write::{row_text, site_text, status};
use super::types::{
    ALLOC_STUB, CATS, CODE_BYTES, CROSS, MEASURE, MEASURE_FILL, MeasureRow, OFF, PAGE_BYTES, SITES,
    SOLVERS_ONLY_SKIP, STOP_REASON, VERIFY, ZERO,
};

/// Size of the shared arrays under the C macro name.
const SINIT_SITES: usize = SITES;

/// The constructor stub's half as the page calls it (C's sinit_pre).
pub type PreFn = extern "C" fn(*mut u8, *const u8) -> *mut c_void;
/// The allocation stub's half as the page calls it (C's sinit_alloc_post).
pub type AllocPostFn = extern "C" fn(*mut u8, u32, usize) -> *mut c_void;

/// Row `i` of the generated table (C's sinit_sites[i]).
pub fn site(i: usize) -> Site {
    solver_init_sites::SITES[i]
}

/// The ownership check is due this tick (C's SINIT_OWNED_DUE: the gate's check turn; 1 in a test program).
pub fn owned_due() -> bool {
    owned_due_c() != 0
}

/// C's srow_done over the status row: the length to push, 0 for none.
pub fn status_done(out: &mut [u8], answer: i32) -> i32 {
    status_done_c(out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// This PC's slot (C's stats.slot).
pub fn session_slot() -> u32 {
    session_slot_c()
}

/// A call's rel32 at 9.00 RVA `rva` swapped by view_points' compare-and-swap of 4 bytes.
pub fn swap_rel(rva: u32, expected: [u8; 4], value: [u8; 4]) -> bool {
    view_cas_bytes(rva, expected.as_ptr(), value.as_ptr(), 4) != 0
}

/// The allocation stub's unwind entry registered for the page at `page` (C's RtlAddFunctionTable).
pub fn unwind_register(entry: &'static Cell<[u32; 3]>, page: Address) -> bool {
    add_function_table(entry.as_ptr().cast::<u32>(), page.value() as u64) != 0
}

/// sinit_pre's address, which the constructor stub calls.
pub fn pre_address() -> usize {
    Code::of::<PreFn>(c_functions::sinit_pre).address().value()
}

/// sinit_alloc_post's address, which the allocation stub calls.
pub fn alloc_post_address() -> usize {
    Code::of::<AllocPostFn>(c_functions::sinit_alloc_post).address().value()
}

/// C's sinit_call_form: the mode; `*skip` written where C writes it.
fn call_form_c(m: f64, skip_in: f64, skip: *mut c_uint) -> c_int {
    let (mode, mask) = call_form(m, skip_in);
    if let Some(mask) = mask {
        put(skip, mask);
    }
    mode
}

x4::c_api! {
    module "determinism/flight/solver_init" prefix x4sinit;
    state {
        sinit_page: *mut u8 = STATE.arming.page;
        sinit_armed: c_int = STATE.arming.armed;
        sinit_mode: c_int = STATE.arming.mode;
        sinit_installed: [u8; SINIT_SITES] = STATE.arming.installed;
        sinit_fill_byte: u8 = STATE.arming.fill_byte;
        sinit_pattern: u8 = STATE.arming.pattern;
        sinit_cat_mask: c_uint = STATE.arming.cat_mask;
        sinit_skip_mask: c_uint = STATE.arming.skip_mask;
        sinit_stage: *const c_char = STATE.arming.stage;
        sinit_test_image: *mut u8 = STATE.arming.test_image;
        sinit_test_ctor: Option<extern "C" fn(u32) -> *mut c_void> = STATE.arming.test_ctor;
        sinit_fills: [Volatile<i64>; 8] = STATE.counts.fills;
        sinit_unknown: Volatile<i64> = STATE.counts.unknown;
        sinit_inplace: Volatile<i64> = STATE.counts.inplace;
        sinit_site_allocs: [Volatile<c_long>; SINIT_SITES] = STATE.counts.site_allocs;
        sinit_site_other: [Volatile<c_long>; SINIT_SITES] = STATE.counts.site_other;
        sinit_site_first_other: [Volatile<i64>; SINIT_SITES] = STATE.counts.site_first_other;
        sinit_pending_n: Volatile<c_long> = STATE.measure.pending_n;
        sinit_site_seen: [Volatile<c_long>; SINIT_SITES] = STATE.measure.site_seen;
        sinit_rows: [MeasureRow; 2048] = STATE.measure.rows;
        sinit_rows_n: c_uint = STATE.measure.rows_n;
        sinit_measured: c_uint = STATE.measure.measured;
    }
    functions {
        fn sinit_alloc_near() -> *mut u8 = alloc_near().as_c();
        #[hook] fn sinit_alloc_post(block: *mut u8, site: u32, size: usize) -> *mut c_void =
            alloc_post(Address::new(block as usize), site, size).as_c().cast::<c_void>();
        #[hook] fn sinit_pre(block: *mut u8, ret: *const u8) -> *mut c_void =
            pre(Address::new(block as usize), ret as usize).as_c().cast::<c_void>();
        fn sinit_call_form(m: f64, skip_in: f64, skip: *mut c_uint) -> c_int = call_form_c(m, skip_in, skip);
        fn sinit_slot_fill(mode: c_int, slot: c_uint) -> u8 = slot_fill(mode, slot);
        fn sinit_find(call: u32) -> c_int = find(call).map_or(-1, |i| i as c_int);
        fn sinit_on(i: c_uint) -> c_int = flag(on(i as usize));
        fn sinit_rel_at(at: u32, target: *const c_void) -> i32 = rel_at(at, target as usize);
        fn sinit_rel(i: c_uint, target: *const c_void) -> i32 = rel(i as usize, target as usize);
        fn sinit_call_state(i: c_uint) -> c_int = call_state(i as usize);
        fn sinit_pins_ok() -> c_int = flag(pins_ok());
        fn sinit_thunk(i: c_uint) -> *mut u8 = thunk(i as usize).as_c();
        fn sinit_write_page(p: *mut u8, at: *const u8) -> usize =
            write_page(slice_mut(p, CODE_BYTES), at as usize);
        fn sinit_page_owned() -> c_int = flag(page_owned());
        fn sinit_measure_tick() = measure_tick();
        fn sinit_restore() = restore();
        fn sinit_owned() -> c_int = flag(owned());
        fn sinit_check() -> c_int = flag(check());
        fn sinit_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(source as usize, bytes));
        fn sinit_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy(source as usize, slice_mut(copy.cast::<u8>(), bytes));
        fn sinit_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
        fn sinit_site_text(i: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            site_text(i, slice_mut(out.cast::<u8>(), capacity));
        fn sinit_row_text(index: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            row_text(index, slice_mut(out.cast::<u8>(), capacity));
    }
    lua {
        lua_solver_init = lua_export::solver_init;
        lua_solver_init_site = lua_export::solver_init_site;
        lua_solver_init_row = lua_export::solver_init_row;
        lua_solver_init_status = lua_export::solver_init_status;
    }
    imports {
        fn owned_due_c() -> c_int = "SINIT_OWNED_DUE";
        fn session_slot_c() -> u32 = "stats.slot";
        fn status_done_c(out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(\"solver_init_status\", out, capacity, answer)";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(rva, expected, value, n)";
        fn add_function_table(entry: *mut u32, base: u64) -> c_int =
            "RtlAddFunctionTable((PRUNTIME_FUNCTION)(void *)entry, 1, (DWORD64)base)";
    }
    constants {
        SINIT_SOLVER = CONSTRUCT.rva;
        SINIT_SOLVER_BYTES = SOLVER_SIZE;
        SINIT_ALLOCATOR = ALLOCATE.rva;
        SINIT_STOP_REASON = STOP_REASON;
        SINIT_SITES = SITES;
        SINIT_CATS = CATS;
        SINIT_MEASURE_FILL = MEASURE_FILL;
        SINIT_PAGE_BYTES = PAGE_BYTES;
        SINIT_ALLOC_STUB = ALLOC_STUB;
        SINIT_SOLVERS_ONLY_SKIP = SOLVERS_ONLY_SKIP;
        SINIT_OFF = OFF;
        SINIT_ZERO = ZERO;
        SINIT_MEASURE = MEASURE;
        SINIT_CROSS = CROSS;
        SINIT_VERIFY = VERIFY;
    }
    layouts {
        type sinit_row_t = MeasureRow {
            tick: tick, site: site, size: size, unset: unset, ranges: ranges, range_at: range_at,
            range_len: range_len,
        };
    }
}
