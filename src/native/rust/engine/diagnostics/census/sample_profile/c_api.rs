//! Native fixture entry points and the small Windows and gate calls used by the sampler.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::thread::{Context, Handle};
use x4::{Address, CText, Row};

use super::state::STATE;
use super::types::*;
use super::{
    counts_record, frames_walk, lua_export, modules_find, sampler_run, spikes_record, status_write,
    threads_follow,
};

/// Windows thread priority requested for the periodic sampler.
pub const PRIORITY_HIGHEST: i32 = 2;

/// C bound for the image list.
const SPROF_MODULES: usize = MODULES;
/// C bound for the function list.
const SPROF_MARKS: usize = MARKS;
/// C bound for the game counts.
const SPROF_INNER: usize = BUCKETS;
/// C bound for the gate counts.
const SPROF_GATE: usize = BUCKETS;
/// C bound for a captured stack.
const SPROF_SPIKE_FRAMES: usize = FRAMES;

/// Query the loaded image bases without retaining any loader references.
pub fn enumerate() -> Option<usize> {
    let function = enum_export();
    if function.is_null() {
        return None;
    }
    let mut bytes = 0;
    let ok = enum_modules(
        function,
        STATE.handles.as_ptr().cast(),
        size_of::<[usize; MODULES]>() as u32,
        &mut bytes,
    );
    (ok != 0).then_some(bytes as usize / size_of::<usize>())
}

/// Duplicate the UI thread's pseudo-handle into a real sampler target.
pub fn duplicate(access: u32) -> Option<Handle> {
    let mut raw = core::ptr::null_mut();
    if duplicate_thread(access, &mut raw) == 0 { None } else { Handle::from_raw(raw) }
}

/// Resolve the target's thread environment block before suspending it.
pub fn thread_environment(query: Address, handle: Handle) -> Option<Address> {
    if query.is_null() {
        return None;
    }
    let mut info = ThreadInfo::default();
    if thread_info(query, handle.raw(), &mut info, size_of::<ThreadInfo>() as u32) < 0 {
        return None;
    }
    (info.teb != 0).then(|| Address::new(info.teb))
}

/// Set the first due time relative to this call and repeat at the same period.
pub fn set_period(timer: Handle, period: u32) -> bool {
    let due = -i64::from(period) * 10_000;
    periodic(timer.raw(), &due, period as i32) != 0
}

/// Advance with the cached runtime entry and the actual instruction pointer.
pub fn unwind(context: &mut Context, base: usize, pc: usize, entry: Address) {
    let mut data = core::ptr::null_mut();
    let mut frame = 0;
    unwind_frame(base, pc, entry, core::ptr::from_mut(context).cast(), &mut data, &mut frame);
}

/// Set the return address and pop the return slot of a leaf function.
pub fn pop_leaf(context: &mut Context, rip: u64) {
    pop_frame(core::ptr::from_mut(context).cast(), rip);
}

/// Return the number of bytes Windows reported, including a possible truncation.
pub fn file_name(base: usize, path: &mut [u8]) -> usize {
    module_path(base, path.as_mut_ptr(), path.len() as u32) as usize
}

/// The fixture gives the same writable aligned context and output array as a suspended walk.
fn walk(context: *mut CpuContext, lo: usize, hi: usize, pcs: *mut usize, cap: u32, why: *mut i32) -> u32 {
    let why = slice_mut(why, 1).first_mut().expect("walk reason");
    if cap == 0 {
        *why = frames_walk::LIMIT;
        return 0;
    }
    let context = slice_mut(context.cast::<Context>(), 1).first_mut().expect("walk context");
    frames_walk::walk(context, lo as u64, hi as u64, slice_mut(pcs, cap as usize), why) as u32
}

/// Classify an empty sample without reading the PCs. Both result words are initialised before tallying.
fn tally(pcs: *const usize, n: u32, why: i32, step: i32, seen: *mut u64, inner: *mut u32) {
    assert!(!seen.is_null() && !inner.is_null() && (n == 0 || !pcs.is_null()));
    put(seen, 0);
    put(inner, 0);
    let (mask, key) = counts_record::tally(slice(pcs, n as usize), why, step != 0);
    put(seen, mask);
    put(inner, key);
}

x4::c_api! {
    module "diagnostics/census/sample_profile" prefix x4sprof;
    state {
        sprof_modules: [Module; SPROF_MODULES] = STATE.modules;
        sprof_module_count: c_uint = STATE.module_count;
        sprof_x4: c_uint = STATE.x4;
        sprof_marks: [Mark; SPROF_MARKS] = STATE.marks;
        sprof_inner: [Bucket; SPROF_INNER] = STATE.inner.counts;
        sprof_top_count: c_uint = STATE.inner.len;
        sprof_gate: [Bucket; SPROF_GATE] = STATE.gate.counts;
        sprof_gate_top_count: c_uint = STATE.gate.len;
        sprof_samples: Volatile<u64> = STATE.totals.samples;
        sprof_step: Volatile<u64> = STATE.totals.step;
        sprof_walked: Volatile<u64> = STATE.totals.walked;
        sprof_leaf_x4: Volatile<u64> = STATE.totals.leaf_x4;
        sprof_leaf_gate: Volatile<u64> = STATE.totals.leaf_gate;
        sprof_leaf_other: Volatile<u64> = STATE.totals.leaf_other;
        sprof_leaf_unknown: Volatile<u64> = STATE.totals.leaf_unknown;
        sprof_truncated: Volatile<u64> = STATE.totals.truncated;
        sprof_unwalked: Volatile<u64> = STATE.totals.unwalked;
        sprof_faults: Volatile<u64> = STATE.totals.faults;
        sprof_failed: Volatile<u64> = STATE.totals.failed;
        sprof_dropped: Volatile<u64> = STATE.totals.dropped;
        sprof_frames: Volatile<u64> = STATE.totals.frames;
        sprof_pause_us: Volatile<u64> = STATE.totals.pause_us;
        sprof_pause_max_us: Volatile<u64> = STATE.totals.pause_max_us;
        sprof_retargets: Volatile<u64> = STATE.totals.retargets;
        sprof_period_ms: c_uint = STATE.period_ms;
        sprof_armed: c_int = STATE.armed;
        sprof_stage: CText = STATE.stage;
        sprof_thread: *mut void = STATE.thread;
        sprof_stop_event: *mut void = STATE.stop_event;
        sprof_target: *mut void = STATE.target;
        sprof_teb: Address = STATE.teb;
        sprof_target_id: c_ulong = STATE.target_id;
        sprof_spike_us: u64 = STATE.spike_us;
        sprof_spike_head: Volatile<i64> = STATE.spike_head;
        sprof_spike_tail: Volatile<i64> = STATE.spike_tail;
        sprof_win_start: u64 = STATE.window.start;
        sprof_win_n: u32 = STATE.window.n;
        sprof_note_stack: [u64; SPROF_SPIKE_FRAMES] = STATE.note_stack;
        sprof_note_depth: c_uint = STATE.note_depth;
    }
    functions {
        fn sprof_tables(base: *const u8) -> c_int = flag(modules_find::tables(base as usize));
        fn sprof_module_of(pc: usize) -> c_uint = modules_find::module_of(pc);
        fn sprof_entry(m: *const Module, pc: usize) -> *const RuntimeFunction =
            modules_find::entry(*refer(m).expect("module"), pc).unwrap_or(Address::NULL).as_c().cast();
        fn sprof_owner(m: *const Module, f: *const RuntimeFunction) -> u32 =
            modules_find::owner(*refer(m).expect("module"), Address::new(f as usize));
        fn sprof_walk(c: *mut CpuContext, lo: usize, hi: usize, pcs: *mut usize, cap: c_uint,
                      why: *mut c_int) -> c_uint = walk(c, lo, hi, pcs, cap, why);
        fn sprof_count_add(table: *mut Bucket, size: c_uint, key: u32, step: c_int) =
            counts_record::count_add(refer_slice(table, size as usize), key, step != 0);
        fn sprof_inner_add(key: u32, step: c_int) = counts_record::inner_add(key, step != 0);
        fn sprof_tally(pcs: *const usize, n: c_uint, why: c_int, step: c_int, seen: *mut u64,
                       inner: *mut u32) = tally(pcs, n, why, step, seen, inner);
        fn sprof_sample(busy: c_int) = sampler_run::sample(busy);
        fn sprof_arm_on(period: c_uint, base: *const u8) -> c_int =
            flag(threads_follow::arm(period, base as usize));
        fn sprof_restore() = threads_follow::restore();
        fn sprof_spike_note(step: c_int, started: u64, now: u64, seen: u64, inner: u32) =
            spikes_record::note(step != 0, started, now, seen, inner);
        fn sprof_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
        fn sprof_row(index: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            status_write::profile(index, &mut Row::begin_c(out, capacity));
        fn sprof_spike_row(out: *mut c_char, capacity: usize) -> c_int =
            status_write::spike(|| Row::begin_c(out, capacity));
    }
    lua {
        lua_sample_profile = lua_export::profile;
        lua_sample_profile_status = lua_export::status;
        lua_sample_spike_ms = lua_export::spike_ms;
        lua_sample_spike = lua_export::spike;
        lua_sample_profile_row = lua_export::profile_row;
        lua_sample_profile_thread = lua_export::profile_thread;
    }
    imports {
        fn active() -> u32 = "stats.active";
        fn active_interlocked() -> c_long =
            "InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0)";
        fn issued() -> u64 = "stats.issued";
        fn simulation_start() -> u64 = "(uint64_t)gate_sim_started.QuadPart";
        fn ui_thread_id() -> u32 = "ui_thread";
        fn image_base() -> usize = "(uintptr_t)image";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn pass_task(pass: u32) -> Address = "mt_task(pass == 1 ? &mt_region : &mt_traffic)";
        fn pass_ready(pass: u32, task: Address) -> u8 =
            "*(volatile unsigned char *)(task + (pass == 1 ? mt_region.ready : mt_traffic.ready))";
        fn pass_id(pass: u32) -> u32 = "pass == 1 ? mt_region.thread_id : mt_traffic.thread_id";
        fn mix(key: u32) -> u64 = "lockstep_mix(key)";
        fn reference_offset(rva: u32) -> usize = "x4_rva900(rva)";
        fn current_teb() -> Address = "(unsigned char *)NtCurrentTeb()";
        fn thread_query() -> Address =
            "(unsigned char *)(void *)GetProcAddress(GetModuleHandleW(L\"ntdll.dll\"),
                                                     \"NtQueryInformationThread\")";
        fn thread_info(query: Address, handle: *mut void, info: *mut ThreadInfo, size: u32) -> c_long =
            "((sprof_query_fn)(void *)query)(handle, 0, info, size, NULL)";
        fn duplicate_thread(access: u32, out: *mut *mut void) -> c_int =
            "DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(),
                             out, access, FALSE, 0)";
        fn periodic(timer: *mut void, due: *const i64, ms: i32) -> c_int =
            "SetWaitableTimer(timer, (const LARGE_INTEGER *)due, ms, NULL, NULL, FALSE)";
        fn stack_limit(teb: Address) -> u64 = "(uintptr_t)((volatile NT_TIB *)teb)->StackLimit";
        fn stack_base(teb: Address) -> u64 = "(uintptr_t)((volatile NT_TIB *)teb)->StackBase";
        fn enum_export() -> Address =
            "(unsigned char *)(void *)GetProcAddress(GetModuleHandleW(L\"kernel32.dll\"),
                                                     \"K32EnumProcessModules\")";
        fn enum_modules(function: Address, out: *mut usize, size: u32, bytes: *mut c_ulong) -> c_int =
            "((sprof_enum_fn)(void *)function)(GetCurrentProcess(), (HMODULE *)out, size, bytes)";
        fn sampler_code() -> Address = "(unsigned char *)(void *)sprof_tables";
        fn dos_signature(base: Address) -> c_int =
            "((IMAGE_DOS_HEADER *)base)->e_magic == IMAGE_DOS_SIGNATURE";
        fn nt_offset(base: Address) -> c_long = "((IMAGE_DOS_HEADER *)base)->e_lfanew";
        fn nt_signature(nt: Address) -> c_int = "((IMAGE_NT_HEADERS64 *)nt)->Signature == IMAGE_NT_SIGNATURE";
        fn pe64(nt: Address) -> c_int =
            "((IMAGE_NT_HEADERS64 *)nt)->OptionalHeader.Magic == IMAGE_NT_OPTIONAL_HDR64_MAGIC";
        fn image_size(nt: Address) -> u32 = "((IMAGE_NT_HEADERS64 *)nt)->OptionalHeader.SizeOfImage";
        fn directory_rva(nt: Address) -> u32 =
            "((IMAGE_NT_HEADERS64 *)nt)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION]
              .VirtualAddress";
        fn directory_size(nt: Address) -> u32 =
            "((IMAGE_NT_HEADERS64 *)nt)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION].Size";
        fn pop_frame(c: *mut CpuContext, rip: u64) = "(c->Rip = rip, c->Rsp += 8)";
        fn unwind_frame(base: usize, pc: usize, entry: Address, context: *mut CpuContext,
                        data: *mut *mut void, frame: *mut u64) =
            "RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, pc, (PRUNTIME_FUNCTION)entry,
                              context, data, frame, NULL)";
        fn module_path(base: usize, path: *mut u8, size: u32) -> c_ulong =
            "GetModuleFileNameA((HMODULE)base, (char *)path, size)";
    }
    constants {
        #[c_define] SPROF_MODULES = MODULES;
        #[c_define] SPROF_DEPTH = DEPTH;
        #[c_define] SPROF_INNER = BUCKETS;
        #[c_define] SPROF_TOP = TOP;
        #[c_define = "(1u << 31)"] SPROF_SITE = SITE;
        #[c_define] SPROF_MARKS = MARKS;
        #[c_define] SPROF_GATE = BUCKETS;
        #[c_define = "(1u << 31)"] SPROF_GATE_CALLS = SITE;
        #[c_define] SPROF_SPIKE_SAMPLES = SAMPLES;
        #[c_define] SPROF_SPIKE_RING = RING;
        #[c_define] SPROF_SPIKE_FRAMES = FRAMES;
        #[c_define] SPROF_SPIKE_FRAMES_MORE = MORE;
        #[c_define = "65534u"] SPROF_STK_X4 = GAME;
        #[c_define = "65535u"] SPROF_STK_NONE = NO_MODULE;
        THREAD_PRIORITY_HIGHEST = PRIORITY_HIGHEST;
    }
    layouts {
        type sprof_module = Module { base: base, end: end, table: table, count: count };
        type sprof_mark = Mark { rva: rva, label: label, count: count, step: step };
        type sprof_count = Bucket { key: key, count: count, step: step };
        type sprof_thread_info = ThreadInfo {
            exit_status: exit_status, teb: teb, process: process, thread: thread,
            affinity: affinity, priority: priority, base_priority: base_priority
        };
    }
    opaque {
        type RUNTIME_FUNCTION = RuntimeFunction;
        type CONTEXT = CpuContext;
    }
}
