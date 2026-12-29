//! What the C unit sees of the step watch while C code still reads it (gate.c's marks, the relay's waits, the
//! tests), and what the module asks of C: the gate's counters, the crash note, the relay's busy notice, the shape
//! order's loader text, and the kept C part (step_watch/c_kept.h: the arming, the module table, the stack walk,
//! the figures and the system's thread list).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use crate::win_ffi::{c_long, c_ulong};
use x4::CText;
use x4::c::*;
use x4::data::app;
use x4::thread::Handle;

use super::state::STATE;
use super::types::*;
use super::{hang_write, lua_export, marks_set, status_write, stretches_compute, watch_arm};

/// C's SWATCH_LOADERS by its C name (an array length).
const SWATCH_LOADERS: usize = LOADERS;
/// The app state flags' teardown bit (mass_traffic's MT_TEARDOWN).
pub const APP_TEARDOWN: u32 = 8;
/// The app state flags (mass_traffic's MT_APP_FLAGS, X4_RVA_APP_STATE_FLAGS).
const APP_FLAGS_RVA: u32 = app::global::STATE_FLAGS.rva;

x4::c_api! {
    module "diagnostics/watches/step_watch" prefix x4swatch;
    state {
        swatch_since: Volatile<i64> = STATE.marks.since;
        swatch_where: Volatile<c_long> = STATE.marks.at;
        swatch_loading: Volatile<c_long> = STATE.marks.loading;
        swatch_threads: [Watched; 2] = STATE.threads;
        swatch_threshold_ms: c_uint = STATE.arming.threshold_ms;
        swatch_armed: c_int = STATE.arming.armed;
        swatch_stage: CText = STATE.arming.stage;
        swatch_handle: *mut c_void = STATE.arming.handle;
        swatch_stop_event: *mut c_void = STATE.arming.stop_event;
        swatch_hangs: Volatile<i64> = STATE.counts.hangs;
        swatch_logged: Volatile<i64> = STATE.counts.logged;
        swatch_lines: Volatile<i64> = STATE.counts.lines;
        swatch_longest_ms: Volatile<i64> = STATE.counts.longest_ms;
        swatch_samples: Volatile<i64> = STATE.counts.samples;
        swatch_failed: Volatile<i64> = STATE.counts.failed;
        swatch_faults: Volatile<i64> = STATE.counts.faults;
        swatch_polls: Volatile<i64> = STATE.counts.polls;
        swatch_thread_lines: Volatile<i64> = STATE.counts.thread_lines;
        swatch_thread_takes: Volatile<i64> = STATE.counts.thread_takes;
        swatch_busy_sent: Volatile<i64> = STATE.counts.busy_sent;
        swatch_was_active: c_int = STATE.stretch.was_active;
        swatch_have_base: c_int = STATE.stretch.have_base;
        swatch_open: c_int = STATE.stretch.open;
        swatch_open_samples: c_uint = STATE.stretch.open_samples;
        swatch_busy_at: i64 = STATE.stretch.busy_at;
        swatch_tlast: ThreadTable = STATE.looks.last;
        swatch_tnow: ThreadTable = STATE.looks.now;
        swatch_tlast_set: c_int = STATE.looks.last_set;
        swatch_tbase_since: i64 = STATE.looks.base_since;
        swatch_loader_ids: [c_ulong; SWATCH_LOADERS] = STATE.looks.loader_ids;
        swatch_loader_count: c_uint = STATE.looks.loader_count;
    }
    functions {
        fn swatch_mark(at: c_long, loading: u8) = marks_set::mark(at, loading);
        fn swatch_wait() = marks_set::wait();
        fn swatch_waited() = marks_set::waited();
        fn swatch_poll() = stretches_compute::poll();
        fn swatch_main(unused: *mut c_void) -> c_ulong = { let _ = unused; watch_arm::run() };
        fn swatch_stop() = watch_arm::stop();
        fn swatch_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn swatch_text(tick: u64, ms: u64, sample: c_uint, now: *const Figures, base: *const Figures,
                       out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            hang_write::text(tick, ms, sample, refer(now).expect("now"), refer(base).expect("base"), &mut row)
        };
    }
    lua {
        lua_step_watch = lua_export::step_watch;
        lua_step_watch_status = lua_export::step_watch_status;
    }
    imports {
        fn gate_active_c() -> c_int = "(int)InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0)";
        fn issued_c() -> u64 = "stats.issued";
        fn booting_c() -> c_int = "(boot_mode && boot_phase < 3)";
        fn main_thread_c() -> u32 = "main_thread";
        fn ui_thread_c() -> u32 = "ui_thread";
        fn leave_busy_tell_c(tick: u64, ms: u64) -> c_int = "leave_busy_tell(tick, ms)";
        fn sorder_hang_base_c() = "sorder_hang_base()";
        fn sorder_hang_text_c(out: *mut c_char, capacity: usize) -> c_int = "sorder_hang_text(out, capacity)";
        fn crash_note_write_c(text: *const c_char, length: c_int) = "crash_note_write(text, length)";
        fn crash_note_teardown_seen_c() -> c_int = "crash_note_teardown_seen()";
        fn crash_note_armed_c() -> c_long = "InterlockedCompareExchange(&crash_note_armed, 0, 0)";
        fn world_going_c() -> c_int = "mt_world_going()";
        fn traffic_held_c() -> c_uint = "((mt_traffic.held ? 1u : 0u) | (mt_region.held ? 2u : 0u))";
        fn image_present_c() -> c_int = "(image != NULL)";
        fn arm_c(threshold_ms: c_uint) -> c_int = "swatch_arm(threshold_ms)";
        fn modules_take_c() = "swatch_modules_take()";
        fn loaders_find_c() = "swatch_loaders_find()";
        fn module_count_c() -> c_uint = "swatch_module_count";
        fn follow_watched_c(index: c_uint, id: u32) -> c_int = "swatch_follow(&swatch_threads[index], id)";
        fn follow_c(t: *mut Watched, id: u32) -> c_int = "swatch_follow(t, id)";
        fn stack_watched_c(index: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            "swatch_stack(&swatch_threads[index], out, capacity)";
        fn stack_c(t: *mut Watched, out: *mut c_char, capacity: usize) -> c_int = "swatch_stack(t, out, capacity)";
        fn take_c(figures: *mut Figures) = "swatch_take(figures)";
        fn wall_c(out: *mut c_char, capacity: usize) = "swatch_wall(out, capacity)";
        fn look_last_take_c() -> c_int = "swatch_threads_take(&swatch_tlast)";
        fn look_now_take_c() -> c_int = "swatch_threads_take(&swatch_tnow)";
        fn stand_c(since: i64, age: u64) = "swatch_stand(since, age)";
        fn relay_wait_c(active: c_int, since: i64, age: u64) = "swatch_relay(active, since, age)";
        fn thread_name_c(handle: *mut c_void, out: *mut c_char, capacity: usize) =
            "swatch_thread_name(handle, out, capacity)";
        fn thread_start_c(handle: *mut c_void, out: *mut c_char, capacity: usize) =
            "swatch_thread_start(handle, out, capacity)";
    }
    constants {
        SWATCH_PERIOD_MS = PERIOD_MS;
        SWATCH_SAMPLES = SAMPLES;
        SWATCH_HANGS = HANGS;
        SWATCH_FRAME = WHERE_FRAME;
        SWATCH_LOOP = WHERE_LOOP;
        SWATCH_GATE = WHERE_GATE;
        SWATCH_PASS = WHERE_PASS;
        SWATCH_BUSY_AFTER_MS = BUSY_AFTER_MS;
        SWATCH_BUSY_EVERY_MS = BUSY_EVERY_MS;
        SWATCH_BUSY_MAX_MS = BUSY_MAX_MS;
        SWATCH_THREADS = THREADS;
        SWATCH_TOP = TOP;
        SWATCH_EXTRA = EXTRA;
        SWATCH_KERNEL_PCT = KERNEL_PCT;
        SWATCH_CPU_LIST = CPU_LIST;
        SWATCH_LOADERS = LOADERS;
        SWATCH_TEARDOWN_SAMPLES = TEARDOWN_SAMPLES;
        MT_TEARDOWN = APP_TEARDOWN;
        MT_APP_FLAGS = APP_FLAGS_RVA;
    }
    layouts {
        type swatch_figures = Figures { ws: ws, peak_ws: peak_ws, commit: commit, faults: faults,
            avail_phys: avail_phys, load: load, io_read: io_read, io_write: io_write, io_other: io_other,
            io_reads: io_reads, io_writes: io_writes, kernel: kernel, user: user, main_cpu: main_cpu,
            frame_cpu: frame_cpu, at: at };
        type swatch_tinfo = ThreadTimes { id: id, switches: switches, state: state, wait: wait, kernel: kernel,
            user: user };
        type swatch_ttable = ThreadTable { t: t, n: n, hard_faults: hard_faults, at: at };
        type swatch_thread = Watched { id: id, handle: handle, teb: teb };
    }
    c_includes {
        "diagnostics/watches/step_watch/c_kept.h";
    }
}

/// The gate runs (C's InterlockedCompareExchange of stats.active).
pub fn gate_active() -> c_int {
    gate_active_c()
}

/// Steps issued so far (stats.issued).
pub fn issued() -> u64 {
    issued_c()
}

/// A boot session not yet past its adoption (boot_mode && boot_phase < 3).
pub fn booting() -> bool {
    is(booting_c())
}

/// The main thread's id (main_thread; 0 before the gate knows it).
pub fn main_thread() -> u32 {
    main_thread_c()
}

/// The UI thread's id (ui_thread; 0 before gate.start names it).
pub fn ui_thread() -> u32 {
    ui_thread_c()
}

/// The relay's busy notice (session/leave.h's leave_busy_tell): true when sent.
pub fn leave_busy_tell(tick: u64, ms: u64) -> bool {
    is(leave_busy_tell_c(tick, ms))
}

/// The shape order's base look at the asset loader (sorder_hang_base).
pub fn sorder_hang_base() {
    sorder_hang_base_c()
}

/// The shape order's loader queues text into `out` (sorder_hang_text): 0 when it has none.
pub fn hang_text_write(out: &mut [u8]) -> c_int {
    sorder_hang_text_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// One line of `length` bytes into the crash note (crash_note_write).
pub fn crash_note_write(text: &[u8], length: c_int) {
    crash_note_write_c(text.as_ptr().cast::<c_char>(), length)
}

/// The crash note saw a world teardown (crash_note_teardown_seen).
pub fn crash_note_teardown_seen() -> bool {
    is(crash_note_teardown_seen_c())
}

/// The crash note is armed (C's InterlockedCompareExchange of crash_note_armed).
pub fn crash_note_armed() -> bool {
    crash_note_armed_c() != 0
}

/// X4's world is going (mass_traffic's mt_world_going: the TEARDOWN_SAMPLE line's flag).
pub fn world_going() -> c_int {
    world_going_c()
}

/// Mass traffic's holds: 1 traffic held, 2 the region held (the STEP_HANG line's held).
pub fn traffic_held() -> u32 {
    traffic_held_c()
}

/// The gate found X4's image (C's `image` is not NULL).
pub fn image_present() -> bool {
    is(image_present_c())
}

/// The kept C arming with `threshold_ms` (swatch_arm): true when armed.
pub fn arm(threshold_ms: u32) -> bool {
    is(arm_c(threshold_ms))
}

/// The kept C module table taken now (swatch_modules_take).
pub fn modules_take() {
    modules_take_c()
}

/// The kept C search for X4's asset loader threads (swatch_loaders_find).
pub fn loaders_find() {
    loaders_find_c()
}

/// The row of a stretch of a second or longer, once: every thread the step may wait for (the kept C swatch_stand).
pub fn stand(since: i64, age: u64) {
    stand_c(since, age)
}

/// How long this PC waited for the relay's next step: a row behind a long wait (the kept C swatch_relay).
pub fn relay_wait(active: bool, since: i64, age: u64) {
    relay_wait_c(i32::from(active), since, age)
}

/// Rows in the kept C module table (swatch_module_count).
pub fn module_count() -> u32 {
    module_count_c()
}

/// Watched thread `index` (0 main, 1 UI) follows thread `id`: true when it has a handle (swatch_follow).
pub fn follow_watched(index: u32, id: u32) -> bool {
    is(follow_watched_c(index, id))
}

/// A thread of a sample opened for its line (swatch_follow on C's local): true when it has a handle.
pub fn follow(t: &Watched, id: u32) -> bool {
    // the record is all cells: the kept C part may write it through this pointer
    is(follow_c((t as *const Watched).cast_mut(), id))
}

/// Watched thread `index`'s stack as text into `out` (swatch_stack): its length.
pub fn stack_write(index: u32, out: &mut [u8]) -> c_int {
    stack_watched_c(index, out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// A sample's thread's stack as text into `out` (swatch_stack on C's local): its length.
pub fn stack_of_write(t: &Watched, out: &mut [u8]) -> c_int {
    stack_c((t as *const Watched).cast_mut(), out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// The process's figures now (the kept C swatch_take).
pub fn figures_take(figures: &mut Figures) {
    take_c(figures)
}

/// UTC now as text into `out` (the kept C swatch_wall).
pub fn wall_write(out: &mut [u8]) {
    wall_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// Every thread into the last look (the kept C swatch_threads_take): true when taken.
pub fn look_last_take() -> bool {
    is(look_last_take_c())
}

/// Every thread into this look (the kept C swatch_threads_take): true when taken.
pub fn look_now_take() -> bool {
    is(look_now_take_c())
}

/// A thread's description into `out` ('-' none; the kept C swatch_thread_name).
pub fn thread_name_write(handle: Option<Handle>, out: &mut [u8]) {
    thread_name_c(
        handle.map_or(core::ptr::null_mut(), Handle::raw),
        out.as_mut_ptr().cast::<c_char>(),
        out.len(),
    )
}

/// A thread's start address as text into `out` ('-' none; the kept C swatch_thread_start).
pub fn thread_start_write(handle: Option<Handle>, out: &mut [u8]) {
    thread_start_c(
        handle.map_or(core::ptr::null_mut(), Handle::raw),
        out.as_mut_ptr().cast::<c_char>(),
        out.len(),
    )
}
