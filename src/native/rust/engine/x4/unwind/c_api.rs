//! C names used by the walk, its Windows adapters, and the one shared set of mutable diagnostics.
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

use ::x4::c::{flag, get, put, row, slice_mut};
use crate::win_ffi::{c_long, c_ulong};
use ::x4::state::CText;

use super::codes::{self, Operation};
use super::directory::{self, Function};
use super::registration::{self, Request};
use super::{audit, frame, lua_export, recipe, status_write};

/// Read the requested byte count in one call, including the empty body of a leaf level.
pub fn read(at: usize, out: &mut [u8]) -> Option<()> {
    (read_c(at, out.as_mut_ptr(), out.len()) != 0).then_some(())
}

/// Publish the three output words only after the last fragment has been accepted.
fn frame_codes(
    base: *const u8,
    rva: u32,
    codes: *mut u8,
    capacity: u32,
    slots: *mut u32,
    register: *mut u32,
    root: *mut u32,
) -> i32 {
    let out = slice_mut(codes, capacity as usize * 2);
    let Some(frame) = frame::collect(base, rva, out) else {
        return 0;
    };
    put(slots, (frame.length / 2) as u32);
    put(register, u32::from(frame.register));
    put(root, frame.root);
    1
}

/// Fall back to Windows with no history table, including audit queries.
pub fn windows_lookup(pc: u64, base: *mut u64) -> *mut Function {
    ::x4::stack::windows_lookup(pc, base).cast()
}

/// The original entry and callbacks stay C-owned for the whole locked operation.
pub fn publish(request: &Request, info: &[u8], root: u32, table: i32) -> *mut Entry {
    publish_c(
        request.base,
        request.name,
        request.begin,
        request.size,
        request.site,
        request.ops,
        request.count,
        info.as_ptr(),
        info.len() as u32,
        root,
        table,
    )
}

/// Copy only the Windows fields needed for a single audit decision.
pub fn region(at: usize) -> Option<audit::Region> {
    let mut r = audit::Region::default();
    let ok = region_c(at, &mut r.base, &mut r.size, &mut r.state, &mut r.kind, &mut r.protect);
    (ok != 0).then_some(r)
}

::x4::c_api! {
    module "x4/unwind" prefix x4uw;
    functions {
        fn unwind_pdata_rva_now() -> u32 = directory::address();
        fn unwind_pdata_size_now() -> u32 = directory::size();
        fn unwind_image_table(base: *const u8, count: *mut c_uint) -> *const Function =
            directory::table(base, count);
        fn unwind_image_function(base: *const u8, rva: u32) -> *const Function =
            directory::function(base, rva).unwrap_or(ptr::null());
        fn unwind_frame_codes(base: *const u8, rva: u32, codes: *mut u8, capacity: c_uint,
            slots: *mut c_uint, frame_byte: *mut c_uint, root: *mut u32) -> c_int =
            frame_codes(base, rva, codes, capacity, slots, frame_byte, root);
        fn unwind_reach(a: *const u8, b: *const u8) -> c_int =
            flag((a as usize).abs_diff(b as usize) < 0x70000000);
        fn unwind_entry_of(function: *const c_void) -> *mut Entry = registration::entry(function as usize);
        fn unwind_fast_new_epoch() = advance_epoch();
        fn unwind_stub_add_in(base: *const u8, name: CText, begin: *const u8, size: c_uint, site: u32,
            ops: *const Operation, count: c_uint) -> *mut Entry =
            Request { base, name, begin, size, site, ops, count }.add();
        fn unwind_return_plausible(entry: *const Entry, rip: u64) -> c_int =
            flag(recipe::plausible(entry, rip));
        fn unwind_table_find(records: *const Function, count: c_uint, rva: u32) -> *const Function =
            directory::find(records, count, rva);
        fn unwind_lookup(pc: u64, base: *mut u64) -> *mut Function = directory::lookup(pc, base);
        fn unwind_fast_index(reg: c_uint) -> c_int = recipe::register(reg);
        fn unwind_fast_frame_register(base: u64, f: *const Function) -> c_int =
            frame::register(base, get(f)).unwrap_or(-1);
        fn unwind_fast_slot(rip: u64, probe: c_uint) -> *mut Fast = recipe::slot(rip, probe);
        fn unwind_fast_find(rip: u64, epoch: c_long, out: *mut Fast, found: *mut *mut Fast) -> c_int =
            recipe::find(rip, epoch, out, found);
        fn unwind_frame_hash(frames: *mut *mut c_void, count: u16) -> c_ulong = recipe::hash(frames, count);
        fn unwind_compare_note(test: c_uint, longer: c_int, old: u32, new: u32, tick: u64) =
            status_write::note(test, longer, old, new, tick);
        fn unwind_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
        fn unwind_row(i: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, |row| status_write::entry(i, row));
        fn unwind_audit_scan() -> c_int = audit::scan();
        fn unwind_audit_row(index: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, |row| audit::row(index, row));
    }
    lua {
        lua_unwind_status = lua_export::status;
        lua_unwind_row = lua_export::entry;
        lua_unwind_compare = lua_export::compare;
        lua_unwind_fast = lua_export::fast;
        lua_unwind_audit = lua_export::scan;
        lua_unwind_audit_row = lua_export::audit_row;
    }
    imports {
        fn read_c(at: usize, out: *mut u8, size: usize) -> c_int = "read_local((const void *)at, out, size)";
        fn pdata_rva() -> u32 = "unwind_pdata_rva";
        fn pdata_size() -> u32 = "unwind_pdata_size";
        fn build_rva() -> u32 = "x4_builds[x4_build].pdata_rva";
        fn build_size() -> u32 = "x4_builds[x4_build].pdata_size";
        fn headers_match(base: *const u8) -> c_int = "unwind_headers_match(base)";
        fn has_dos(base: *const u8) -> c_int = "unwind_has_dos(base)";
        fn end_at(t: *const Function, i: c_uint) -> u32 = "t[i].EndAddress";
        fn begin_at(t: *const Function, i: c_uint) -> u32 = "t[i].BeginAddress";
        fn image_state() -> c_long = "unwind_x4_state";
        fn prepare_image() = "unwind_x4_prepare()";
        fn cache_base() -> u64 = "unwind_x4_base";
        fn cache_span() -> u64 = "unwind_x4_span";
        fn image() -> usize = "(size_t)image";
        fn cache_table() -> *const Function = "unwind_x4_table";
        fn cache_count() -> c_uint = "unwind_x4_count";
        fn entries() -> usize = "(size_t)unwind_entries";
        fn entry_bytes() -> usize = "sizeof(unwind_entries)";
        fn entry_size() -> usize = "sizeof(unwind_entry_t)";
        fn advance_epoch() = "(void)InterlockedIncrement(&unwind_fast_epoch)";
        fn frameless() = "(void)InterlockedIncrement64(&unwind_frameless)";
        fn map_site(site: u32) -> u32 = "(uint32_t)x4_rva(site)";
        fn set_why(why: CText) = "(void)(unwind_why = why)";
        fn publish_c(base: *const u8, name: CText, begin: *const u8, size: c_uint, site: u32,
            ops: *const Operation, count: c_uint, info: *const u8, bytes: c_uint, root: u32,
            table: c_int) -> *mut Entry =
            "unwind_publish(base, name, begin, size, site, ops, count, info, bytes, root, table)";
        fn target(e: *const Entry) -> usize = "(size_t)(e->site ? e->image + e->function : e->begin)";
        fn register(i: c_uint) -> c_uint = "unwind_fast_reg[i]";
        fn fast_at(i: c_uint) -> *mut Fast = "&unwind_fast[i]";
        fn sequence(r: *const Fast) -> c_long = "r->seq";
        fn rip(r: *const Fast) -> u64 = "r->rip";
        fn epoch(r: *const Fast) -> c_long = "r->epoch";
        fn copy_recipe(out: *mut Fast, r: *const Fast) = "(void)memcpy(out, r, sizeof(*out))";
        fn clock_state() -> c_long = "unwind_clock_state";
        fn counter() -> i64 = "unwind_counter()";
        fn frequency() -> i64 = "unwind_frequency()";
        fn cycles() -> u64 = "__builtin_ia32_rdtsc()";
        fn first_cycles() -> u64 = "unwind_clock_tsc0";
        fn first_counter() -> i64 = "unwind_clock_qpc0.QuadPart";
        fn walk_cycles() -> u64 = "(uint64_t)unwind_walk_tsc";
        fn entry_count() -> c_long = "unwind_entry_count";
        fn crossed(i: c_uint) -> i64 = "unwind_entries[i].crossed";
        fn odd(i: c_uint) -> i64 = "unwind_entries[i].odd";
        fn added(i: c_uint) -> c_int = "unwind_entries[i].added";
        fn entry_image(i: c_uint) -> usize = "(size_t)unwind_entries[i].image";
        fn entry_begin(i: c_uint) -> usize = "(size_t)unwind_entries[i].begin";
        fn entry_name(i: c_uint) -> CText = "unwind_entries[i].name";
        fn extent(i: c_uint) -> c_uint = "unwind_entries[i].size";
        fn site(i: c_uint) -> u32 = "unwind_entries[i].site";
        fn function(i: c_uint) -> u32 = "unwind_entries[i].function";
        fn has_info(i: c_uint) -> c_int = "unwind_entries[i].info != NULL";
        fn info_size(i: c_uint) -> c_uint = "unwind_entries[i].info_size";
        fn info_byte(i: c_uint, k: c_uint) -> u8 = "unwind_entries[i].info[k]";
        fn why() -> CText = "unwind_why";
        fn mode() -> c_long = "unwind_fast_mode";
        fn comparing() -> c_long = "InterlockedCompareExchange(&unwind_compare_on, 0, 0)";
        fn test_name(i: c_uint) -> CText = "unwind_test_names[i]";
        fn captures() -> i64 = "unwind_captures";
        fn faults() -> i64 = "unwind_faults";
        fn frameless_count() -> i64 = "unwind_frameless";
        fn hits() -> i64 = "unwind_fast_hits";
        fn misses() -> i64 = "unwind_fast_misses";
        fn learned() -> i64 = "unwind_fast_learned";
        fn verified() -> i64 = "unwind_fast_verified";
        fn failures() -> i64 = "unwind_fast_failures";
        fn add_compared(i: c_uint) = "(void)InterlockedIncrement64(&unwind_compared[i])";
        fn compared(i: c_uint) -> i64 = "unwind_compared[i]";
        fn add_longer(i: c_uint) = "(void)InterlockedIncrement64(&unwind_longer[i])";
        fn longer(i: c_uint) -> i64 = "unwind_longer[i]";
        fn add_differ(i: c_uint) = "(void)InterlockedIncrement64(&unwind_differ[i])";
        fn differ(i: c_uint) -> i64 = "unwind_differ[i]";
        fn claim_first(i: c_uint) -> c_long = "InterlockedCompareExchange(&unwind_first_tick_set[i], 1, 0)";
        fn first_set(i: c_uint) -> c_long = "unwind_first_tick_set[i]";
        fn save_tick(i: c_uint, value: u64) = "(void)(unwind_first_tick[i] = value)";
        fn first_tick(i: c_uint) -> u64 = "unwind_first_tick[i]";
        fn save_old(i: c_uint, value: u32) = "(void)(unwind_first_old[i] = value)";
        fn first_old(i: c_uint) -> u32 = "unwind_first_old[i]";
        fn save_new(i: c_uint, value: u32) = "(void)(unwind_first_new[i] = value)";
        fn first_new(i: c_uint) -> u32 = "unwind_first_new[i]";
        fn reset_regions() = "(void)(unwind_audit_count = 0)";
        fn region_count() -> c_uint = "unwind_audit_count";
        fn region_c(at: usize, base: *mut usize, size: *mut usize, state: *mut c_ulong,
            kind: *mut c_ulong, protect: *mut c_ulong) -> c_int =
            "unwind_region_at(at, base, size, state, kind, protect)";
        fn save_region(i: c_uint, base: usize, size: usize, protect: c_ulong) =
            "unwind_save_region(i, base, size, protect)";
        fn region_base(i: c_uint) -> usize = "(size_t)unwind_audit_regions[i].base";
        fn region_size(i: c_uint) -> usize = "unwind_audit_regions[i].size";
        fn region_protect(i: c_uint) -> c_ulong = "unwind_audit_regions[i].protect";
        fn accept_ui() -> c_int = "accept_ui()";
        fn row_buffer(audit: c_int) -> *mut u8 = "unwind_row_buffer(audit)";
        fn enable_compare() = "(void)InterlockedExchange(&unwind_compare_on, 1)";
        fn set_mode(value: c_long) = "(void)InterlockedExchange(&unwind_fast_mode, value)";
    }
    constants {
        UNWIND_OP_PUSH = codes::PUSH;
        UNWIND_OP_ALLOC = codes::ALLOCATE;
        UNWIND_OP_FRAME = codes::FRAME;
        UW_RSP = codes::STACK;
        UNWIND_SLOTS = codes::SLOTS;
        UNWIND_FAST_SLOTS = recipe::SLOTS;
        UNWIND_FAST_PROBES = recipe::PROBES;
        UNWIND_FAST_REGS = recipe::REGISTERS;
        UNWIND_TESTS = status_write::TESTS;
        UNWIND_ENTRIES = status_write::ENTRIES;
        UNWIND_AUDIT_REGIONS = audit::REGIONS;
        UNWIND_AUDIT_LARGEST = audit::LARGEST;
        MEM_COMMIT = audit::COMMIT;
        MEM_PRIVATE = audit::PRIVATE;
        PAGE_EXECUTE = audit::EXECUTE;
        PAGE_EXECUTE_READ = audit::EXECUTE_READ;
        PAGE_EXECUTE_READWRITE = audit::EXECUTE_READ_WRITE;
        PAGE_EXECUTE_WRITECOPY = audit::EXECUTE_WRITE_COPY;
    }
    layouts {
        type RUNTIME_FUNCTION = Function { BeginAddress: begin, EndAddress: end, UnwindData: data };
        type unwind_op_t = Operation { at: at, op: kind, value: value };
    }
    c_includes {
        "x4/unwind/b5.h";
    }
    opaque {
        type unwind_entry_t = Entry;
        type unwind_fast_t = Fast;
    }
}
