//! The C gate, tests, rendering and the join adapter all refer to the same two live pass records.
use core::ffi::{CStr, c_void};

use x4::c::{CRITICAL_SECTION, LargeInteger, Opaque, c_char, c_int, c_uint, flag};
use x4::c::{put, refer, refer_slice};
use crate::win_ffi::{c_long, c_ulong};
use x4::data::{app, mass_traffic, mass_traffic_update_task, move_worker, region_manager, x4_task};
use x4::thread::{self, Handle};
use x4::{Address, CText, Row, mem};

use super::sites_patch::{PAGE_BYTES, PINS};
use super::status_write;
use super::types::*;
use super::x4_needs::{self, SHARED, Site as Call};
use super::{hooks_apply, join_apply, lua_export, passes_hold, passes_wait, sites_install, sites_patch};

/// Identity of a pass record, including a synthetic C status record.
#[derive(Clone, Copy)]
pub struct PassRef(*const Pass);

impl PassRef {
    /// Reacquire the fields after a call into the engine.
    pub fn fields(&self) -> &Pass {
        refer(self.0).expect("traffic or region pass")
    }

    /// C tests identity against the address of mt_region, including for its failure stages.
    pub fn is_region(self) -> bool {
        self.0 == REGION.as_ptr()
    }
}

/// Shared traffic task record.
pub fn traffic() -> PassRef {
    PassRef(TRAFFIC.as_ptr())
}

/// Shared region task record.
pub fn region() -> PassRef {
    PassRef(REGION.as_ptr())
}

/// Match the thread's whole wide name. The snapshot walk excludes the terminating NUL from the slice.
pub fn find_thread(name: Address) -> thread::Found {
    let wide = name.as_c().cast::<u16>();
    thread::tls_slot_by_name(refer_slice(wide, wide_length(wide)))
}

/// Preserve the previous id on no match, and the last matching id on duplicate names.
fn find_slot(name: *const u16, id: *mut c_ulong) -> Address {
    let found = find_thread(Address::new(name as usize));
    if found.id != 0 {
        put(id, found.id);
    }
    found.slot.unwrap_or(Address::NULL)
}

/// The record hook and start hook can be replaced by the test program at any time.
pub fn join_watch() -> Option<extern "C" fn(u64)> {
    watch_pointer().as_c_fn()
}

/// A synthetic region thread may run only after the real lock is released.
pub fn start_test() -> Option<extern "C" fn(Address)> {
    test_pointer().as_c_fn()
}

/// Wake a real event only when the task supplied a non-null handle.
pub fn signal(event: Address) {
    if let Some(handle) = Handle::from_raw(event.as_c().cast()) {
        handle.set();
    }
}

/// Set the sticky stage before raising the shared failure counter.
pub fn fail(reason: &'static CStr) -> bool {
    set_stage(CText::of(reason));
    count_failure();
    false
}

/// Forward the exact Windows BOOL from the lock attempt.
pub fn try_lock(lock: Address) -> i32 {
    try_lock_c(lock.as_c().cast())
}

/// Preserve the previous-count pointer, even on pass-through and failure.
pub fn release(handle: Address, count: i32, previous: Address) -> i32 {
    release_c(handle, count, previous.as_c().cast())
}

/// Snapshot view poses before the worker signals the end of a frame.
pub fn latch(running: bool) {
    latch_c(flag(running));
}

/// The shutdown note has been formatted and checked for truncation.
pub fn crash_note(line: &[u8]) {
    note_c(line.as_ptr().cast(), line.len() as i32);
}

/// The address of each gate wrapper, also used by the C tests.
pub fn hook(site: Call) -> Address {
    match site {
        Call::Traffic => try_hook(),
        Call::Start => wait_hook(),
        Call::Quit => quit_hook(),
        Call::Pose => pose_hook(),
    }
}

/// Get the site's ownership flag, retaining the two shared byte flags.
pub fn done(site: Call) -> bool {
    match site {
        Call::Traffic | Call::Start => shared_done(site as u32) != 0,
        Call::Quit => QUIT_DONE.get() != 0,
        Call::Pose => POSE_DONE.get() != 0,
    }
}

/// Publish or clear one ownership flag after a successful CAS or an already original site.
pub fn mark(site: Call, value: i32) {
    match site {
        Call::Traffic | Call::Start => set_shared(site as u32, value as u8),
        Call::Quit => QUIT_DONE.set(value),
        Call::Pose => POSE_DONE.set(value),
    }
}

/// Use the same shutdown signature that the C image tests install.
pub fn quit_shape() -> [u8; 24] {
    shape().load_plain()
}

/// Let region_camera normalize any of its own changes in this range.
pub fn original_bytes(rva: u32, bytes: &mut [u8]) -> bool {
    original_c(rva, bytes.as_mut_ptr(), bytes.len() as u32) != 0
}

/// The pin's digest comes from the same shared table as its range.
pub fn hash_ok(index: usize, bytes: &[u8]) -> bool {
    mem::hash_ok_c(bytes, pin_sha(index).as_ptr())
}

/// Copy the two interlocked counters in order.
fn record_stats(waits: *mut i64, maximum: *mut i64) {
    Address::new(waits as usize).store_plain(record_waits());
    Address::new(maximum as usize).store_plain(record_max());
}

x4::c_api! {
    module "determinism/physics/mass_traffic" prefix x4mt;
    functions {
        fn mt_pass_reset(p: *mut Pass) = PassRef(p).fields().reset();
        fn mt_disp_to(site: c_uint, target: *const c_void) -> i32 =
            sites_patch::displacement(site, Address::new(target as usize));
        fn mt_site_state(i: c_uint) -> c_int = Call::REQUIRED[i as usize].state() as i32;
        fn mt_pins_ok() -> c_int = flag(sites_patch::pins());
        fn mt_page_near() -> Address = sites_patch::allocate();
        fn mt_try_enter(lock: *mut CRITICAL_SECTION) -> c_int =
            hooks_apply::try_enter(Address::new(lock as usize));
        fn mt_wait(handle: Opaque, ms: c_ulong) -> c_ulong =
            hooks_apply::wait(Address::new(handle.value()), ms);
        fn mt_find_slot(wanted: *const u16, id: *mut c_ulong) -> Address = find_slot(wanted, id);
        fn mt_ready(p: *const Pass, task: Address) -> c_int = flag(PassRef(p).ready(task));
        fn mt_worker_parked() -> c_int = flag(join_apply::parked());
        fn mt_rng_point(p: *mut Pass, tick: u64) -> c_int = flag(passes_wait::rng_point(PassRef(p), tick));
        fn mt_task(p: *const Pass) -> Address = PassRef(p).task();
        fn mt_hold(p: *mut Pass) = PassRef(p).hold();
        fn mt_unhold(p: *mut Pass) -> c_int = flag(PassRef(p).unhold());
        fn mt_world_going() -> c_int = flag(passes_hold::world_going());
        fn mt_teardown_watch() = passes_hold::teardown_watch();
        fn mt_region_synced_now() -> c_int = join_apply::synced_now();
        fn mt_record_wait_stats(waits: *mut i64, max_us: *mut i64) = record_stats(waits, max_us);
        fn mt_pass_idle(p: *mut Pass, task: Address) -> c_int = flag(PassRef(p).idle(task));
        fn mt_region_own_arm() -> c_int = flag(join_apply::arm_region());
        fn mt_quit_state() -> c_int = Call::Quit.state() as i32;
        fn mt_quit_wait(handle: Opaque, ms: c_ulong) -> c_ulong =
            hooks_apply::quit_wait(Address::new(handle.value()), ms);
        fn mt_quiet(tick: u64) -> c_int = flag(join_apply::quiet(tick));
        fn mt_quiet_at(tick: u64, now: u64) -> c_int = flag(join_apply::quiet_at(tick, now));
        fn mt_join(tick: u64, timeout: c_uint) -> c_int = flag(join_apply::join(tick, timeout));
        fn mt_nowait_prepare() = join_apply::nowait_prepare();
        fn mt_stride_now() -> c_uint = join_apply::stride_now();
        fn mt_late_pending() -> c_int = flag(join_apply::late_pending());
        fn mt_late_finish(stopping: c_int) = join_apply::late_finish(stopping != 0);
        fn mt_join_frame(tick: u64, timeout: c_uint, loading: u8) -> c_int =
            flag(join_apply::join_frame(tick, timeout, loading));
        fn mt_stride_arm(n: c_uint) -> c_int = flag(join_apply::arm_stride(n));
        fn mt_install_patches() -> c_int = flag(sites_patch::install_required());
        fn mt_quit_install() -> c_int = flag(Call::Quit.optional());
        fn mt_quit_remove() = { Call::Quit.remove(); };
        fn mt_pose_state() -> c_int = Call::Pose.state() as i32;
        fn mt_pose_release(handle: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            hooks_apply::pose_release(Address::new(handle.value()), count, Address::new(previous as usize));
        fn mt_pose_install() -> c_int = flag(Call::Pose.optional());
        fn mt_pose_remove() = { Call::Pose.remove(); };
        fn mt_arm(mode: c_int) -> c_int = flag(sites_install::arm(traffic(), mode));
        fn mt_region_arm(mode: c_int) -> c_int = flag(sites_install::arm(region(), mode));
        fn mt_owned() -> c_int = flag(sites_install::owned());
        fn mt_check() -> c_int = flag(sites_install::check());
        fn mt_restore() = sites_install::restore();
        fn mt_camera_hash(mode: &mut u32) -> u64 = status_write::camera_hash(mode);
        fn mt_pass_text(p: *const Pass, out: *mut c_char, capacity: usize) -> c_int =
            status_write::pass_text(PassRef(p), &mut Row::begin_c(out, capacity));
        fn mt_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::traffic(&mut Row::begin_c(out, capacity));
        fn mt_region_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::region(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_pass_stride = lua_export::stride;
        lua_region_pass_start = lua_export::start;
        lua_mass_traffic = lua_export::traffic;
        lua_region_pass = lua_export::region;
        lua_region_pass_status = lua_export::region_status;
        lua_mass_traffic_status = lua_export::status;
    }
    imports {
        fn try_hook() -> Address = "(unsigned char *)mt_try_enter";
        fn wait_hook() -> Address = "(unsigned char *)mt_wait";
        fn quit_hook() -> Address = "(unsigned char *)mt_quit_wait";
        fn pose_hook() -> Address = "(unsigned char *)mt_pose_release";
        fn shape() -> Address = "(unsigned char *)mt_quit_shape";
        fn pin_rva(i: usize) -> c_uint = "mt_pins[i].rva";
        fn pin_size(i: usize) -> c_uint = "mt_pins[i].size";
        fn pin_sha(i: usize) -> CText = "mt_pins[i].sha";
        fn shared_done(i: c_uint) -> u8 = "mt_site_done[i]";
        fn set_shared(i: c_uint, value: u8) = "mt_site_done[i] = value";
        fn original_c(rva: c_uint, bytes: *mut u8, size: c_uint) -> c_int =
            "rc_read_original(rva, bytes, size)";
        fn try_lock_c(lock: *mut CRITICAL_SECTION) -> c_int = "TryEnterCriticalSection(lock)";
        fn wait(handle: Address, ms: c_ulong) -> c_ulong = "WaitForSingleObject(handle, ms)";
        fn release_c(handle: Address, count: c_long, previous: *mut c_long) -> c_int =
            "ReleaseSemaphore(handle, count, previous)";
        fn sim_end() = "gate_sim_end()";
        fn worker_end() = "rf_worker_end()";
        fn latch_c(running: c_int) = "rc_pose_latch(1, running)";
        fn leave(reason: c_uint) = "leave_tell(reason)";
        fn main_thread() -> c_ulong = "main_thread";
        fn note_c(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
        fn wide_length(name: *const u16) -> usize = "wcslen(name)";
        fn on_region_thread() -> c_int = "mt_on_region_thread()";
        fn watch_pointer() -> Address = "(unsigned char *)mt_join_watch";
        fn test_pointer() -> Address = "(unsigned char *)mt_region_start_test";
        fn distance(from: u64, to: u64) -> u64 = "render_rng_distance(from, to)";
        fn pause(start: &LargeInteger) = "gate_wait_pause(start)";
        fn draw_due() = "rmid_draw_due(0)";
        fn active() -> c_long = "InterlockedCompareExchange(&mt_active, 0, 0)";
        fn publish(active: c_long) = "InterlockedExchange(&mt_active, active)";
        fn late_running() -> c_long = "InterlockedCompareExchange(&mt_late_running, 0, 0)";
        fn set_late_running(running: c_long) = "InterlockedExchange(&mt_late_running, running)";
        fn set_late_tick(tick: i64) = "InterlockedExchange64(&mt_late_tick, tick)";
        fn take_late_tick() -> i64 = "InterlockedExchange64(&mt_late_tick, 0)";
        fn active_value() -> c_long = "mt_active";
        fn waits() -> i64 = "InterlockedCompareExchange64(&mt_worker_waits, 0, 0)";
        fn wakes() -> i64 = "InterlockedCompareExchange64(&mt_worker_wakes, 0, 0)";
        fn record_waits() -> i64 = "InterlockedCompareExchange64(&mt_record_waits, 0, 0)";
        fn record_max() -> i64 = "InterlockedCompareExchange64(&mt_record_wait_max_us, 0, 0)";
        fn set_record_max(us: i64) = "InterlockedExchange64(&mt_record_wait_max_us, us)";
        fn read_failures() -> i64 = "InterlockedCompareExchange64(&mt_failures, 0, 0)";
        fn reset_failures() = "mt_failures = 0";
        fn reset_counters() = "mt_try_total = mt_try_failed = mt_frame_try = mt_frame_failed = 0";
        fn reset_tries() = "InterlockedExchange64(&mt_frame_try, 0)";
        fn reset_skips() = "InterlockedExchange64(&mt_frame_failed, 0)";
        fn stage() -> CText = "mt_stage";
        fn set_stage(stage: CText) = "mt_stage = stage";
        fn gone_stage() -> CText = "pgone_stage";
        fn gone_passed() -> i64 = "pgone_passed";
        fn gone_skipped() -> i64 = "pgone_skipped";
        fn add_quit_gives(n: u64) = "mt_quit_gives += n";
        fn count_try() = "InterlockedIncrement64(&mt_try_total)";
        fn count_frame_try() = "InterlockedIncrement64(&mt_frame_try)";
        fn count_try_failed() = "InterlockedIncrement64(&mt_try_failed)";
        fn count_frame_failed() = "InterlockedIncrement64(&mt_frame_failed)";
        fn count_wait() = "InterlockedIncrement64(&mt_worker_waits)";
        fn count_wake() = "InterlockedIncrement64(&mt_worker_wakes)";
        fn count_failure() = "InterlockedIncrement64(&mt_failures)";
        fn count_record_wait() = "InterlockedIncrement64(&mt_record_waits)";
        fn count_teardown() = "++mt_teardown_gives";
        fn count_outside() = "++mt_region_outside";
        fn count_starts() = "++mt_region_starts";
        fn count_quiet() = "++mt_quiet_holds";
        fn count_skip() = "++mt_stride_skips";
        fn count_quit_wait() = "++mt_quit_waits";
        fn quit_owed() -> c_int = "rf_quit_owed()";
        fn quit_pay() -> c_int = "rf_quit_pay()";
        fn quit_save(held: c_int) -> c_int = "psave_quit(held, stats.completed)";
        fn end_process() = "(void)TerminateProcess(GetCurrentProcess(), 0)";
        fn worker_waits() -> i64 = "mt_worker_waits";
        fn worker_wakes() -> i64 = "mt_worker_wakes";
        fn try_total() -> i64 = "mt_try_total";
        fn try_failed() -> i64 = "mt_try_failed";
        fn frame_try() -> i64 = "mt_frame_try";
        fn frame_failed() -> i64 = "mt_frame_failed";
        fn failures() -> i64 = "mt_failures";
        fn pose_latches() -> i64 = "mt_pose_latches";
        fn pose_skips() -> i64 = "mt_pose_skips";
        fn pose_hits() -> i64 = "mt_pose_hits";
        fn pose_composed() -> i64 = "mt_pose_composed";
        fn pose_native() -> i64 = "mt_pose_native";
        fn pose_other_time() -> i64 = "mt_pose_other_time";
        fn pose_stale() -> i64 = "mt_pose_stale";
    }
    c_vars {
        TRAFFIC: Pass = "mt_traffic";
        REGION: Pass = "mt_region";
        INSTALLED: c_int = "mt_installed";
        RESTORED: c_int = "mt_restored";
        PATCHED: c_int = "mt_patched";
        PAGE: Address = "mt_page";
        FRAME: u64 = "mt_frame";
        FIRST_SKIP: u64 = "mt_first_skip";
        STRIDE: c_uint = "mt_stride";
        SKIPS: u64 = "mt_stride_skips";
        OWN_ONLY: c_int = "mt_region_own_only";
        GIVES: u64 = "mt_teardown_gives";
        OWN: c_int = "mt_region_own";
        STARTS: u64 = "mt_region_starts";
        OUTSIDE: u64 = "mt_region_outside";
        OUTSIDE_TICK: u64 = "mt_region_outside_tick";
        QUIT_DONE: c_int = "mt_quit_done";
        QUIT_WAITS: u64 = "mt_quit_waits";
        QUIT_GIVES: u64 = "mt_quit_gives";
        QUIET_FROM: u64 = "mt_quiet_from";
        QUIET_TO: u64 = "mt_quiet_to";
        QUIET_HOLDS: u64 = "mt_quiet_holds";
        POSE_DONE: c_int = "mt_pose_done";
        NOWAIT: c_uint = "mt_nowait";
        LATE_TIMEOUT: c_uint = "mt_late_timeout";
        LATE_FRAME: c_int = "mt_late_frame";
        LATE_DEFERS: u64 = "mt_late_defers";
        LATE_JOINS: u64 = "mt_late_joins";
        LATE_BAD: u64 = "mt_late_bad";
    }
    constants {
        MT_OFF = OFF;
        MT_SYNC = SYNC;
        MT_OBSERVE = OBSERVE;
        MT_SITES = SHARED;
        MT_PINS = PINS;
        MT_PAGE_SIZE = PAGE_BYTES;
        MT_STALL_FRAMES = FRAMES;
        MT_STALL_MS = STALL_MS;
        MT_STRIDE_MAX = STRIDE_MAX;
        MT_RECORD_WAIT_US = RECORD_US;
        MT_QUIET_BEFORE = BEFORE;
        MT_QUIET_AFTER = AFTER;
        MT_QUIT_SLICE_MS = QUIT_MS;
        MT_QUIT_NOTE_MS = NOTE_MS;
        MT_QUIT_GIVE_UP_MS = GIVE_UP_MS;
        MT_QUIT_WAIT = ACT_WAIT;
        MT_QUIT_SAVE_HELD = ACT_SAVE_HELD;
        MT_QUIT_SAVE_GOING = ACT_SAVE_GOING;
        MT_QUIT_PAY = ACT_PAY;
        MT_QUIT_NOTE = ACT_NOTE;
        MT_QUIT_GIVE_UP = ACT_GIVE_UP;
        MT_TASK = mass_traffic_update_task::global::INSTANCE.rva;
        MT_TASK_LOCK = mass_traffic_update_task::WAKE_LOCK;
        MT_READY = mass_traffic_update_task::READY;
        MT_REGION_TASK = region_manager::global::INSTANCE.rva;
        MT_REGION_READY = region_manager::READY;
        MT_REGION_LOCK = region_manager::LOCK_118;
        MT_REGION_WORK = region_manager::STORE_PASS_ARMED;
        MT_REGION_REMOVALS = region_manager::DELETIONS_PENDING;
        MT_REGION_SUSPENDED = region_manager::SUSPENDED;
        MT_REGION_PARKED = region_manager::PARKED;
        MT_REGION_WAKE = region_manager::WAKE_EVENT;
        MT_APP_FLAGS = app::global::STATE_FLAGS.rva;
        MT_TEARDOWN = app::proposed::STATE_TEARDOWN;
        MT_WAITER = x4_task::proposed::WAITER;
        MT_DONE = x4_task::proposed::DONE_EVENT;
        MT_LOCK = mass_traffic::global::LOCK.rva;
        MT_SEM_START = move_worker::global::SEM_SIM_START.rva;
        MT_SEM_DONE = move_worker::global::SEM_SIM_DONE.rva;
        MT_TRY_SITE = Call::Traffic.rva();
        MT_WAIT_SITE = Call::Start.rva();
        MT_TRY_IAT = Call::Traffic.import();
        MT_WAIT_IAT = Call::Start.import();
        MT_QUIT_SITE = Call::Quit.rva();
        MT_QUIT_SHAPE = x4_needs::quit_shape();
        MT_POSE_SITE = Call::Pose.rva();
        MT_POSE_SLOT = Call::Pose as usize;
        MT_RELEASE_IAT = Call::Pose.import();
    }
    layouts {
        type mt_pass = Pass {
            name: name, thread: thread, global: global, lock: lock, ready: ready, timeout_ms: timeout_ms,
            domain: domain, mode: mode, seeded: seeded, sampled: sampled, held: held, slot: slot,
            thread_id: thread_id, joins: joins, busy: busy, unknown: unknown, absent: absent,
            wait_us: wait_us,
            max_wait_us: max_wait_us, total_wait_us: total_wait_us, seeds: seeds, draws: draws,
            total_draws: total_draws, draws_unknown: draws_unknown, word: word, seed: seed, stalls: stalls,
            stall_ms: stall_ms, stall_tick: stall_tick, stall_rip: stall_rip, stall_stack: stall_stack,
            stall_depth: stall_depth,
        };
    }
    c_includes {
        "determinism/physics/mass_traffic/c_kept.h";
    }
}
