//! What the C unit sees of area jobs while C code still reads it (gate.c, the save and join Lua, pilot_native's
//! stop, the tests), and what the module asks of its C neighbours: the pinned site table (area_jobs/c_shared.h),
//! the slots' near page and pilot present's call-site install (players/slots), the kept post install
//! (area_jobs/c_kept_post.h), the pins' hash, the lockstep seed; and the calls through X4's function pointers.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use x4::c::*;
use x4::hook::Code;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{
    jobs_apply, lua_export, posts_apply, requests_filter, rows_write, saves_note, sites_arm, sites_restore,
    status_write,
};

/// X4's JobThreadManager::QueueJob(manager, callback, payload, category, priority) (C's areaj_queue_fn).
pub type QueueFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_uint, c_uint) -> c_int;
/// A queued job's callback(payload, scratch): X4's thunk, ours, or a test's (C's areaj_job_fn).
pub type JobFn = extern "C" fn(*mut c_void, *mut c_void);
/// U::EventSource::PostEventDeferred(source, event, time) (C's areaj_post_fn).
pub type PostFn = extern "C" fn(*mut c_void, *mut c_void, f64);
/// A thunked job's body(object) (C's areaj_body_fn).
pub type BodyFn = extern "C" fn(*mut c_void);
/// The post source's release(interface), its vtable slot 0.
type ReleaseFn = extern "C" fn(*mut c_void);

x4::c_api! {
    module "determinism/threads/area_jobs" prefix x4areaj;
    state {
        areaj_why: CText = STATE.why;
        areaj_forwarded: Volatile<i64> = STATE.forwarded;
        areaj_failed: Volatile<i64> = STATE.failed;
        areaj_tick: u64 = STATE.tick;
        areaj_job_test: Option<extern "C" fn(*mut c_void, *mut c_void)> = STATE.job_test;
        areaj_row_head: Volatile<i64> = STATE.row_head;
        areaj_row_tail: Volatile<i64> = STATE.row_tail;
        areaj_defer_on: c_int = STATE.defer_on;
        areaj_post_installed: c_int = STATE.post_installed;
        areaj_saves: [u64; 8] = STATE.saves;
        areaj_deferred: u64 = STATE.deferred;
        areaj_released: u64 = STATE.released;
        areaj_waits: u64 = STATE.waits;
        areaj_wait_us: u64 = STATE.wait_us;
        areaj_wait_max_us: u64 = STATE.wait_max_us;
        areaj_at_save: u64 = STATE.at_save;
        areaj_full: u64 = STATE.full;
        areaj_bg_failed: Volatile<i64> = STATE.bg_failed;
        areaj_posts_kept: Volatile<i64> = STATE.posts_kept;
        areaj_defer_why: CText = STATE.defer_why;
        areaj_page: Address = STATE.page;
        areaj_post_patched: [u8; 5] = STATE.post_patched;
        areaj_post_test: Option<extern "C" fn(*mut c_void, *mut c_void, f64)> = STATE.post_test;
        areaj_body_test: Option<extern "C" fn(*mut c_void)> = STATE.body_test;
        areaj_slow_ms: c_uint = STATE.slow_ms;
    }
    functions {
        fn areaj_arm() -> c_int = flag(sites_arm::sites_arm());
        fn areaj_defer_set(on: c_int) -> c_int = flag(sites_arm::defer_set(on != 0));
        fn areaj_installed_count() -> c_int = sites_arm::installed_count();
        #[hook] fn areaj_queue(mgr: *mut c_void, cb: *mut c_void, payload: *mut c_void, cat: c_uint, prio: c_uint) -> c_int =
            requests_filter::request_filter(Some(x4_queue()), x4::tls::x4_block(), address(mgr), address(cb),
                                            address(payload), cat, prio);
        fn areaj_queue_impl(queue: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_uint, c_uint) -> c_int>,
                            tls: *mut u8, mgr: *mut c_void, cb: *mut c_void, payload: *mut c_void, cat: c_uint,
                            prio: c_uint) -> c_int =
            requests_filter::request_filter(queue, address(tls), address(mgr), address(cb), address(payload), cat,
                                            prio);
        #[hook] fn areaj_bg(payload: *mut c_void, _scratch: *mut c_void) = jobs_apply::job_run_queued(address(payload));
        fn areaj_exec(job: *mut Job, tls: *mut u8) -> c_int =
            flag(jobs_apply::job_run(refer(job.cast_const()).expect("areaj_exec job"), address(tls)));
        #[hook] fn areaj_noop(_object: *mut c_void) = {};
        fn areaj_result_hash(query: *const c_void) -> u64 = jobs_apply::result_hash(address(query.cast_mut()));
        #[hook] fn areaj_post(sector: *mut c_void, event: *mut c_void, time: f64) =
            posts_apply::post_keep(address(sector), address(event), time);
        fn areaj_sector_release(sector: *mut c_void) = posts_apply::sector_release(address(sector));
        fn areaj_release(tick: u64, timeout_ms: c_uint) -> c_int = flag(posts_apply::posts_apply(tick, timeout_ms));
        fn areaj_settle(tick: u64) = posts_apply::posts_settle(tick);
        fn areaj_in_flight() -> c_uint = posts_apply::in_flight();
        fn areaj_answer(tick: u64, timeout_ms: c_uint) -> c_int = flag(posts_apply::posts_answer(tick, timeout_ms));
        fn areaj_save_at(save_tick: u64, now: u64) = saves_note::save_note(save_tick, now);
        fn areaj_save_due(tick: u64) -> c_int = flag(saves_note::save_due(tick));
        fn areaj_restore() = sites_restore::sites_restore();
        fn areaj_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
        fn areaj_row_next(out: *mut c_char, capacity: usize) -> c_int = match rows_write::row_waiting() {
            Some(tail) => {
                let mut row = x4::Row::begin_c(out, capacity);
                rows_write::row_write(&mut row, tail)
            }
            None => 0,
        };
    }
    lua {
        lua_area_jobs = lua_export::area_jobs;
        lua_area_jobs_defer = lua_export::area_jobs_defer;
        lua_area_jobs_slow = lua_export::area_jobs_slow;
        lua_area_jobs_row = lua_export::area_jobs_row;
        lua_area_jobs_status = lua_export::area_jobs_status;
    }
    imports {
        fn issued_tick() -> u64 = "stats.issued";
        fn game_time() -> f64 = "stats.game";
        fn session_active() -> u32 = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn native_base() -> Address = "pnat_base";
        fn accept_ui() -> c_int = "accept_ui()";
        fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn site_installed_c(kind: c_uint) -> c_int = "areaj_sites[kind].installed";
        fn site_installed_set_c(kind: c_uint, on: c_int) = "(areaj_sites[kind].installed = on)";
        fn site_inlined_c(kind: c_uint) -> i64 = "areaj_sites[kind].inlined";
        fn site_inlined_count_c(kind: c_uint) -> i64 = "InterlockedIncrement64(&areaj_sites[kind].inlined)";
        fn site_rva_c(kind: c_uint) -> u32 = "areaj_sites[kind].site";
        fn site_stub_c(kind: c_uint) -> u32 = "areaj_sites[kind].stub";
        fn site_thunk_c(kind: c_uint) -> u32 = "areaj_sites[kind].thunk";
        fn site_body_c(kind: c_uint) -> u32 = "areaj_sites[kind].body";
        fn site_ask_ok_c(kind: c_uint) -> c_int =
            "hash_ok(X4P(areaj_sites[kind].ask), areaj_sites[kind].ask_size, areaj_sites[kind].ask_sha)";
        fn site_thunk_ok_c(kind: c_uint) -> c_int =
            "hash_ok(X4P(areaj_sites[kind].thunk), areaj_sites[kind].thunk_size, areaj_sites[kind].thunk_sha)";
        fn site_body_ok_c(kind: c_uint) -> c_int =
            "hash_ok(X4P(areaj_sites[kind].body), areaj_sites[kind].body_size, areaj_sites[kind].body_sha)";
        fn site_patched_c(kind: c_uint) -> *mut u8 = "areaj_sites[kind].patched";
        fn slots_page_ready_c() -> c_int = "(pslot_page || (pslot_page = pslot_alloc_page())) ? 1 : 0";
        fn site_install_c(site: u32, target: u32, stub: u32, wrapper: *const c_void, patched: *mut u8) -> c_int =
            "pres_site_install(site, target, stub, (void *)wrapper, patched)";
        fn site_uninstall_c(kind: c_uint) -> c_int =
            "pres_site_uninstall(areaj_sites[kind].site, AREAJ_QUEUE, areaj_sites[kind].patched)";
        fn post_install_c() -> c_int = "areaj_post_install()";
        fn post_uninstall_c() = "areaj_post_uninstall()";
    }
    constants {
        AREAJ_SITES = SITES;
        AREAJ_DOMAIN = DOMAIN;
        AREAJ_DEFER_TICKS = DEFER_TICKS;
        AREAJ_DEFER_MAX = DEFER_MAX;
        AREAJ_SAVES = SAVES;
        AREAJ_JOIN_MS = JOIN_MS;
        AREAJ_STOP_REASON = STOP_REASON;
        AREAJ_PAYLOAD = PAYLOAD_BYTES;
        AREAJ_ROWS = ROWS;
        AREAJ_FREE = JOB_FREE;
        AREAJ_QUEUED = JOB_QUEUED;
        AREAJ_DONE = JOB_DONE;
        AREAJ_FAILED = JOB_FAILED;
        AREAJ_QUEUE = x4::data::job_thread_manager::proposed::function::QUEUE_JOB.rva;
        AREAJ_POST = x4::data::event_source::function::POST_EVENT_DEFERRED.rva;
    }
    layouts {
        type areaj_job = Job { state: state, tick: tick, release: release, key: key, hash: hash, ordinal: ordinal,
                               us: us, result: result, cb: callback, payload: payload, jtm: queued_payload,
                               sector: sector, event: event, time: time, posted: posted };
    }
    c_includes {
        "determinism/threads/area_jobs/c_kept_post.h";
    }
}

/// A C pointer as an Address (a value; nothing is read).
fn address<T>(pointer: *mut T) -> Address {
    Address::new(pointer as usize)
}

/// The site of `kind` is in (C's areaj_sites[kind].installed).
pub fn site_installed(kind: usize) -> bool {
    site_installed_c(kind as c_uint) != 0
}

/// Mark the site of `kind` in or out (C's areaj_sites[kind].installed = on).
pub fn site_installed_set(kind: usize, on: bool) {
    site_installed_set_c(kind as c_uint, flag(on));
}

/// Jobs of the site of `kind` run at their request (C's areaj_sites[kind].inlined).
pub fn site_inlined(kind: usize) -> i64 {
    site_inlined_c(kind as c_uint)
}

/// One more job of the site of `kind` ran at its request (C's InterlockedIncrement64 of its inlined).
pub fn site_inlined_count(kind: usize) {
    let _ = site_inlined_count_c(kind as c_uint);
}

/// The thunk X4 queues at the site of `kind` (C's X4P(areaj_sites[kind].thunk)).
pub fn site_thunk(kind: usize) -> Address {
    x4::image::address(site_thunk_c(kind as c_uint))
}

/// The body the thunk of `kind` calls (C's X4P(areaj_sites[kind].body)).
pub fn site_body(kind: usize) -> Address {
    x4::image::address(site_body_c(kind as c_uint))
}

/// The code around the site of `kind` is X4's studied one: its ask, thunk and body pins in C's order.
pub fn site_pin_ok(kind: usize) -> bool {
    let kind = kind as c_uint;
    site_ask_ok_c(kind) != 0 && site_thunk_ok_c(kind) != 0 && site_body_ok_c(kind) != 0
}

/// The slots' near page exists, allocated now when it did not (C's pslot_page || pslot_alloc_page()).
pub fn slots_page_ready() -> bool {
    slots_page_ready_c() != 0
}

/// Point the QueueJob call of `kind` at our filter through its stub (C's pres_site_install): true when done.
pub fn site_install(kind: usize) -> bool {
    let filter = Code::of::<QueueFn>(c_functions::areaj_queue);
    let target = x4::data::job_thread_manager::proposed::function::QUEUE_JOB.rva;
    let (site, stub) = (site_rva_c(kind as c_uint), site_stub_c(kind as c_uint));
    site_install_c(site, target, stub, filter.as_c(), site_patched_c(kind as c_uint)) != 0
}

/// Put X4's QueueJob call back at the site of `kind` (C's pres_site_uninstall): true when done.
pub fn site_uninstall(kind: usize) -> bool {
    site_uninstall_c(kind as c_uint) != 0
}

/// The area body's post site through our page (the kept C areaj_post_install): true when it is ours.
pub fn post_install() -> bool {
    post_install_c() != 0
}

/// X4's post back at the area body's post site (the kept C areaj_post_uninstall).
pub fn post_uninstall() {
    post_uninstall_c();
}

/// X4's QueueJob at its entry (C's (areaj_queue_fn)X4P(AREAJ_QUEUE); called unchecked in C).
fn x4_queue() -> QueueFn {
    x4::image::address(x4::data::job_thread_manager::proposed::function::QUEUE_JOB.rva)
        .as_c_fn::<QueueFn>()
        .expect("QueueJob")
}

/// Hand a job to X4's queue (or the test's): QueueJob's answer, below 0 when refused (called unchecked in C).
pub fn queue_call(
    queue: Option<QueueFn>,
    mgr: Address,
    callback: Address,
    payload: Address,
    cat: u32,
    prio: u32,
) -> i32 {
    let queue = queue.expect("areaj queue");
    queue(as_void(mgr), as_void(callback), as_void(payload), cat, prio)
}

/// Our deferred-job callback as QueueJob takes it (C's (void *)areaj_bg).
pub fn background_callback() -> Address {
    Address::new(Code::of::<JobFn>(c_functions::areaj_bg).as_c() as usize)
}

/// Our no-op body as a payload carries it (C's (void *)areaj_noop).
pub fn noop_body() -> Address {
    Address::new(Code::of::<BodyFn>(c_functions::areaj_noop).as_c() as usize)
}

/// Call a job's callback(payload, NULL) (X4's thunk at `callback`, or the test's in its place).
pub fn job_call(callback: Address, payload: Address) {
    let job =
        STATE.job_test.get().unwrap_or_else(|| callback.as_c_fn::<JobFn>().expect("areaj job callback"));
    job(as_void(payload), core::ptr::null_mut());
}

/// Call a job's callback(payload, NULL) over a payload on this stack (the cleanup's copy).
pub fn job_call_with(callback: Address, payload: &mut [u8; PAYLOAD_BYTES]) {
    job_call(callback, Address::new(payload.as_mut_ptr() as usize));
}

/// Call a thunked job's body(object) (X4's body at `body`, or the test's in its place).
pub fn body_call(body: Address, object: Address) {
    let run = STATE.body_test.get().unwrap_or_else(|| body.as_c_fn::<BodyFn>().expect("areaj body"));
    run(as_void(object));
}

/// PostEventDeferred(source, event, time) (or the test's in its place; called unchecked in C).
pub fn post_call(sector: Address, event: Address, time: f64) {
    let post = STATE.post_test.get().unwrap_or_else(|| {
        x4::image::address(x4::data::event_source::function::POST_EVENT_DEFERRED.rva)
            .as_c_fn::<PostFn>()
            .expect("PostEventDeferred")
    });
    post(as_void(sector), as_void(event), time);
}

/// X4's PostEvent(source, event, time, at once).
type PostNowFn = extern "C" fn(*mut c_void, *mut c_void, f64, c_uint);

/// Behind a step, on the main thread: X4 gives `event` to those who wait for it now, not in its next step; what
/// they throw comes from `key`. The test's post in its place when one is set.
pub fn post_now(sector: Address, event: Address, key: u64) {
    let now = game_time();
    if let Some(post) = STATE.post_test.get() {
        return post(as_void(sector), as_void(event), now);
    }
    let post = x4::image::address(x4::data::event_source::function::POST_EVENT.rva)
        .as_c_fn::<PostNowFn>()
        .expect("PostEvent");
    jobs_apply::at_step(x4::tls::x4_block(), now, key, || post(as_void(sector), as_void(event), now, 1));
}

/// Call the release in slot 0 of the interface's vtable with the interface (unchecked in C).
pub fn release_call(interface: Address, release: Address) {
    let call = release.as_c_fn::<ReleaseFn>().expect("post source release");
    call(as_void(interface));
}

/// The deferred job a payload copy or a C caller names by its address (C's areaj_job *).
pub fn job_at(at: Address) -> Option<&'static Job> {
    refer(at.value() as *const Job)
}

/// The address of one of our deferred jobs, as QueueJob's payload and the tests carry it.
pub fn job_address(job: &Job) -> Address {
    Address::new(job as *const Job as usize)
}

/// Where a deferred job's queued payload lives (C's job->jtm, the payload QueueJob copies).
pub fn job_queued_payload(job: &Job) -> Address {
    Address::new(job.queued_payload.as_ptr() as usize)
}

/// An Address as C's void *.
fn as_void(at: Address) -> *mut c_void {
    at.value() as *mut c_void
}
