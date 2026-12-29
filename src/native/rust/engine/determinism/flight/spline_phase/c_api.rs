//! Gate imports and the phase entry points, test fixtures and status shared with the C unit.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::{c_long, c_ulong};
use x4::c::{CRITICAL_SECTION, Volatile, flag, is, row, slice_mut};
use x4::data::spline_calculator::function::RUN;
use x4::data::spline_calculator::proposed::site::{RUN_ENTRY_SITE, RUN_RESUME_SITE};
use x4::data::steering_flight_control_model::proposed::site::{
    DOCK_PATH_JOB_ENTRY_SITE, DOCK_PATH_JOB_RESUME_SITE,
};
use x4::hook::Code;
use x4::patch::{CodePage, CodeWriter};
use x4::{Address, Cell};

use super::copy_restore::{overlaps, restore_copy};
use super::hook_install::install;
use super::hook_restore::restore;
use super::job_count::count_job;
use super::job_filter::{arm_delay, hold_job, run_route, run_steer, wait_delay};
use super::obstacle_order::sort_obstacles;
use super::phase_arm::arm_phase;
use super::queue_apply::apply_drain;
use super::site_verify::{check, entries_state, entry_state, owned, pins_ok, route_loop_ok, steer_loop_ok};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{CODE, DELAY_MAX_MS, DRAIN_MS, ENTRIES, OBSTACLES_INSERTION, OBSTACLES_MAX};
use super::types::{OBSTACLES_STACK, PAGE, PHASE_WAIT_MS, STEER_STUB, STEER_TRAMP, STOP_REASON, STUB, TRAMP};

/// X4's route request job (C's scw_fn): request and three words passed on.
pub type RouteFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u64;
/// X4's steering path job (C's scw_steer_fn): the job.
pub type SteerFn = extern "C" fn(*mut c_void);

/// The two entries' 9.00 RVAs: the route request job's, the steering path job's (C's scw_entries).
pub const ENTRY_RVAS: [u32; ENTRIES] = [RUN_ENTRY_SITE.rva, DOCK_PATH_JOB_ENTRY_SITE.rva];
/// Where each trampoline resumes X4's job (entry + 7).
pub const RESUME_RVAS: [u32; ENTRIES] = [RUN_RESUME_SITE.rva, DOCK_PATH_JOB_RESUME_SITE.rva];
/// Each entry's stub on our page (C's scw_stubs).
pub const STUBS: [u32; ENTRIES] = [STUB, STEER_STUB];

/// Where the calculator queues are: each lock, count and deque (X4's at the install; a test's own).
#[derive(Clone, Copy)]
pub struct QueuePlaces {
    /// The route queue's CRITICAL_SECTION.
    pub route_lock: Address,
    /// The route queue's count (u64).
    pub route_count: Address,
    /// The steering queue's CRITICAL_SECTION.
    pub steer_lock: Address,
    /// The steering queue's count (u64).
    pub steer_count: Address,
}

/// The queues' places as C declares them (typed pointers the tests and the passengers assign).
#[repr(C)]
pub struct Queues {
    /// scw_queue_lock.
    pub route_lock: Cell<*mut CRITICAL_SECTION>,
    /// scw_queue_at.
    pub route_count: Cell<*const u64>,
    /// scw_steer_lock.
    pub steer_lock: Cell<*mut CRITICAL_SECTION>,
    /// scw_steer_at.
    pub steer_count: Cell<*const u64>,
}

impl Queues {
    /// All NULL (before the install).
    pub const fn new() -> Self {
        Self {
            route_lock: Cell::new(core::ptr::null_mut()),
            route_count: Cell::new(core::ptr::null()),
            steer_lock: Cell::new(core::ptr::null_mut()),
            steer_count: Cell::new(core::ptr::null()),
        }
    }

    /// The places now.
    pub fn get(&self) -> QueuePlaces {
        QueuePlaces {
            route_lock: Address::new(self.route_lock.get() as usize),
            route_count: Address::new(self.route_count.get() as usize),
            steer_lock: Address::new(self.steer_lock.get() as usize),
            steer_count: Address::new(self.steer_count.get() as usize),
        }
    }

    /// The places set, in C's order (locks and counts, then the deques).
    pub fn set(&self, places: QueuePlaces) {
        self.route_lock.set(places.route_lock.as_c().cast());
        self.route_count.set(places.route_count.as_c().cast_const().cast());
        self.steer_lock.set(places.steer_lock.as_c().cast());
        self.steer_count.set(places.steer_count.as_c().cast_const().cast());
    }
}

impl Default for Queues {
    fn default() -> Self {
        Self::new()
    }
}

/// spline.h's scw_phase_on (the phase holds the calculator; no spline update waits).
pub fn phase_on() -> i32 {
    phase_on_c()
}

/// spline.h's scw_phase_on set.
pub fn set_phase_on(on: bool) {
    store_phase_on_c(flag(on));
}

/// The thread freezer: every other thread suspended (kept C, determinism/float/portable_math.h).
pub fn freeze() -> bool {
    is(freeze_c())
}

/// The frozen threads resumed.
pub fn thaw() {
    thaw_c();
}

/// No frozen thread stands inside an entry's seven bytes (the kept C part, c_kept.h).
pub fn window_clear() -> bool {
    is(window_clear_c())
}

/// `expected` at a 9.00 RVA swapped for `value` by view_points' compare-and-swap; whether it was there.
pub fn swap_bytes(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    is(cas_c(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint))
}

/// Questions for an octree that X4 has and that is not shown yet (`nav_octree`'s `hides`; a plain read).
pub fn octree_hides() -> u64 {
    octree_hides_c()
}

/// The processor yielded to another ready thread.
pub fn switch_to_thread() {
    switch_c();
}

/// Portable key and key class of a runtime ID (`world_identity_key`).
pub fn identity_key(runtime: u64) -> (u64, u32) {
    let mut klass: c_uint = 0;
    let key = world_identity_key_c(runtime, &mut klass);
    (key, klass)
}

/// Our hook for the steering entry (`steer`) or the route entry, as C names it.
pub fn hook_code(steer: bool) -> Code {
    if steer {
        Code::of::<SteerFn>(c_functions::scw_steer_hook)
    } else {
        Code::of::<RouteFn>(c_functions::scw_hook)
    }
}

/// A fresh page of `size` bytes near the route entry that `accept` takes; NULL when none (C's scw_alloc_page).
pub fn alloc_page_near(size: usize, accept: fn(Address) -> bool) -> Address {
    let anchor = x4::image::p(RUN.rva);
    Address::new(x4::patch::alloc_near(anchor, size, |page| accept(Address::new(page as usize))) as usize)
}

/// One write session over our page (the core's: protect, write, protect back, flush).
pub fn write_page(page: Address, body: impl FnOnce(&mut CodeWriter<PAGE>) -> bool) -> bool {
    CodePage::<PAGE>::from_c(page.as_c()).is_some_and(|page| page.write(body))
}

/// An address C passed.
fn at(pointer: *const c_void) -> Address {
    Address::new(pointer as usize)
}

/// X4's route job through the route trampoline on our page.
fn route_trampoline(request: *mut c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> u64 {
    let original = STATE.page.get().offset(TRAMP as usize).as_c_fn::<RouteFn>();
    original.expect("scw_page route trampoline")(request, a2, a3, a4)
}

/// X4's steering job through the steering trampoline on our page.
fn steer_trampoline(job: *mut c_void) {
    let original = STATE.page.get().offset(STEER_TRAMP as usize).as_c_fn::<SteerFn>();
    original.expect("scw_page steering trampoline")(job);
}

x4::c_api! {
    module "determinism/flight/spline_phase" prefix x4scw;
    state {
        scw_installed: c_int = STATE.installed;
        scw_restored: c_int = STATE.restored;
        scw_page: *mut u8 = STATE.page;
        scw_any: Volatile<c_long> = STATE.any;
        scw_frame_open: Volatile<c_long> = STATE.frame_open;
        scw_frame_qpc: Volatile<i64> = STATE.frame_qpc;
        scw_qpc_hz: i64 = STATE.qpc_hz;
        scw_phase_event: *mut c_void = STATE.phase.event;
        scw_drain_ms: c_ulong = STATE.phase.drain_ms;
        scw_hold_ms: c_ulong = STATE.phase.hold_ms;
        scw_phase_drains: Volatile<i64> = STATE.phase.drains;
        scw_phase_jobs: Volatile<i64> = STATE.phase.jobs;
        scw_phase_held: Volatile<i64> = STATE.phase.held;
        scw_phase_timeouts: Volatile<i64> = STATE.phase.timeouts;
        scw_phase_max_us: Volatile<i64> = STATE.phase.max_us;
        scw_steer_calls: Volatile<i64> = STATE.phase.steer_calls;
        scw_steer_held: Volatile<i64> = STATE.phase.steer_held;
        scw_queue_lock: *mut CRITICAL_SECTION = STATE.queues.route_lock;
        scw_queue_at: *const u64 = STATE.queues.route_count;
        scw_steer_lock: *mut CRITICAL_SECTION = STATE.queues.steer_lock;
        scw_steer_at: *const u64 = STATE.queues.steer_count;
        scw_calls: Volatile<i64> = STATE.watch.calls;
        scw_in_frame_calls: Volatile<i64> = STATE.watch.in_frame_calls;
        scw_failures: Volatile<i64> = STATE.watch.failures;
        scw_obs_sorted: Volatile<i64> = STATE.obs.sorted;
        scw_obs_reordered: Volatile<i64> = STATE.obs.reordered;
        scw_stage: *const c_char = STATE.watch.stage;
        scw_route_us_sum: Volatile<i64> = STATE.drain.route_us_sum;
        scw_steer_us_sum: Volatile<i64> = STATE.drain.steer_us_sum;
        scw_route_us_max: Volatile<i64> = STATE.drain.route_us_max;
        scw_steer_us_max: Volatile<i64> = STATE.drain.steer_us_max;
        scw_delay_ms: Volatile<c_long> = STATE.delay_ms;
        scw_delayed: Volatile<i64> = STATE.delayed;
        scw_original: [u8; 7] = STATE.original;
        scw_entries: [c_uint; 2] = STATE.entries;
    }
    functions {
        fn scw_job_done(steer: c_int, us: i64) = count_job(steer, us);
        fn scw_phase_drain(point: c_uint) -> c_int = flag(apply_drain(point));
        fn scw_phase_hold() = hold_job();
        fn scw_delay_arm(ms: f64) -> c_int = flag(arm_delay(ms));
        fn scw_delay_wait() = wait_delay();
        fn scw_sort_obstacles(request: *mut c_void) -> c_int = flag(sort_obstacles(at(request)));
        #[hook] fn scw_hook(request: *mut c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> u64 =
            run_route(at(request), || route_trampoline(request, a2, a3, a4));
        #[hook] fn scw_steer_hook(job: *mut c_void) =
            run_steer(at(job), || steer_trampoline(job));
        fn scw_entry_state(i: c_uint) -> c_int = entry_state(i as usize);
        fn scw_state() -> c_int = entries_state();
        fn scw_loop_pins() -> c_int = flag(route_loop_ok());
        fn scw_steer_loop_pins() -> c_int = flag(steer_loop_ok());
        fn scw_pins() -> c_int = flag(pins_ok());
        fn scw_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(at(source), bytes));
        fn scw_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) = {
            if overlaps(at(source), bytes) {
                restore_copy(at(source), slice_mut(copy.cast::<u8>(), bytes));
            }
        };
        fn scw_install() -> c_int = flag(install());
        fn scw_phase_arm() -> c_int = flag(arm_phase());
        fn scw_owned() -> c_int = flag(owned());
        fn scw_check() -> c_int = flag(check());
        fn scw_restore() = restore();
        fn scw_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn phase_on_c() -> c_int = "scw_phase_on";
        fn store_phase_on_c(on: c_int) -> c_int = "(scw_phase_on = on)";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn window_clear_c() -> c_int = "scw_window_clear()";
        fn cas_c(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
        fn switch_c() -> c_int = "SwitchToThread()";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn octree_hides_c() -> u64 = "noct_hides";
    }
    constants {
        SCW_DELAY_MAX_MS = DELAY_MAX_MS;
        SCW_STOP_REASON = STOP_REASON;
        SCW_STUB = STUB;
        SCW_TRAMP = TRAMP;
        SCW_STEER_STUB = STEER_STUB;
        SCW_STEER_TRAMP = STEER_TRAMP;
        SCW_CODE = CODE;
        SCW_PHASE_WAIT_MS = PHASE_WAIT_MS;
        SCW_DRAIN_MS = DRAIN_MS;
        SCW_ENTRIES = ENTRIES;
        SCW_OBSTACLES_MAX = OBSTACLES_MAX;
        SCW_OBSTACLES_STACK = OBSTACLES_STACK;
        SCW_OBSTACLES_INSERTION = OBSTACLES_INSERTION;
    }
    c_includes {
        "determinism/flight/spline_phase/c_kept.h";
    }
}
