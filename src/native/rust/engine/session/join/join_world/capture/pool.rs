//! World capture runs the independent C task chains beside the main object walk. Workers keep
//! their own identity caches between batches. The main thread drains the same queue before waiting.

use core::ffi::CStr;

use x4::{Address, CText, os};

use super::super::status_write::JCW_MAX;
use super::super::{
    events_capture, nav_capture, omega_switched, path_capture, state, views_weapons, zone_tables,
};
use super::{Tables, c_api as c, views_grav, walk};

use c::c_functions as f;

/// The maximum number of persistent workers.
pub const MAX_WORKERS: u32 = 8;
/// A task can chain two sections that must run on the same thread.
pub const CHAIN: u32 = 2;
/// The task chains (C's JCW_TASKS; state.rs's jcw_task_us holds one time each).
pub const TASK_COUNT: usize = 50;

/// A section beside the walk: its C entry (C's `void (*)(join_tables *)`).
type Section = extern "C" fn(*mut c::JoinTables);

/// The capture's independent task chains in C's order (C's jcw_tasks): a task's name for cap_world= and the
/// sections one thread runs in turn, up to the first None.
const TASKS: [(&CStr, [Option<Section>; CHAIN as usize]); TASK_COUNT] = [
    (c"lstn", [Some(f::join_capture_lstn), Some(f::join_capture_srcs)]),
    (c"attk", [Some(f::join_capture_attk), None]),
    (c"livef", [Some(f::join_capture_livef), None]),
    (c"kids", [Some(f::join_capture_kids), None]),
    (c"viewf", [Some(f::join_capture_viewf), None]),
    (c"jobs", [Some(jobs), Some(jobg)]),
    (c"bullets", [Some(f::jcw_bullets), None]),
    (c"evq", [Some(f::jcw_evq_census), Some(f::join_capture_evqt)]),
    (c"gravd", [Some(f::join_capture_gravd), None]),
    (c"gravb", [Some(f::join_capture_gravb), None]),
    (c"viewl", [Some(f::join_capture_viewl), None]),
    (c"ikv", [Some(f::join_capture_ikv), None]),
    (c"anis", [Some(f::join_capture_anis), None]),
    (c"rcnt", [Some(f::join_capture_rcnt), None]),
    (c"ecos", [Some(f::join_capture_ecos), None]),
    (c"shpw", [Some(f::join_capture_shpw), None]),
    (c"trdn", [Some(f::join_capture_trdn), None]),
    (c"npca", [Some(f::join_capture_npca), None]),
    (c"code", [Some(f::join_capture_code), None]),
    (c"engr", [Some(f::join_capture_engr), None]),
    (c"shgr", [Some(f::join_capture_shgr), None]),
    (c"bnds", [Some(f::join_capture_bnds), None]),
    (c"resv", [Some(f::join_capture_resv), None]),
    (c"sref", [Some(sref), None]),
    (c"conn", [Some(f::join_capture_conn), None]),
    (c"warp", [Some(f::join_capture_warp), None]),
    (c"fobj", [Some(f::join_capture_fobj), None]),
    (c"pmod", [Some(f::join_capture_pmod), None]),
    (c"need", [Some(f::join_capture_need), None]),
    (c"acct", [Some(f::join_capture_acct), None]),
    (c"door", [Some(f::join_capture_door), None]),
    (c"dkey", [Some(f::join_capture_dkey), None]),
    (c"defr", [Some(f::join_capture_defr), None]),
    (c"bclk", [Some(f::join_capture_bclk), None]),
    (c"hwcf", [Some(f::join_capture_hwcf), None]),
    (c"dron", [Some(f::join_capture_dron), None]),
    (c"refp", [Some(f::join_capture_refp), None]),
    (c"spwn", [Some(f::join_capture_spwn), None]),
    (c"pend", [Some(f::join_capture_pend), None]),
    (c"viewp", [Some(f::join_capture_viewp), None]),
    (c"viewm", [Some(f::join_capture_viewm), None]),
    (c"shoot", [Some(f::join_capture_shoot), None]),
    (c"spec", [Some(f::join_capture_spec), None]),
    (c"navc", [Some(f::join_capture_navc), None]),
    (c"ldc", [Some(f::join_capture_ldc), None]),
    (c"nmesh", [Some(nmesh), None]),
    (c"noct", [Some(noct), None]),
    (c"turt", [Some(f::join_capture_turt), None]),
    (c"smov", [Some(f::join_capture_smov), None]),
    (c"bayf", [Some(f::join_capture_bayf), None]),
];

/// JOBS: the job table's capture (session/join/join), a neighbour's section.
extern "C" fn jobs(t: *mut c::JoinTables) {
    c::capture_jobs_c(t);
}

/// JOBG: the job groups' capture after JOBS (session/join/join), a neighbour's section.
extern "C" fn jobg(t: *mut c::JoinTables) {
    c::capture_jobg_c(t);
}

/// SREF: the station references' capture (session/join/join_sref), a neighbour's section.
extern "C" fn sref(t: *mut c::JoinTables) {
    c::capture_sref_c(t);
}

/// NMESH: the navigation meshes' capture (session/join/join), a neighbour's section.
extern "C" fn nmesh(t: *mut c::JoinTables) {
    c::capture_nmesh_c(t);
}

/// NOCT: the navigation octrees' capture (session/join/join), a neighbour's section.
extern "C" fn noct(t: *mut c::JoinTables) {
    c::capture_noct_c(t);
}

/// Convert the signed counter difference before casting the result to unsigned microseconds.
fn elapsed(start: i64, end: i64, frequency: i64) -> u64 {
    end.wrapping_sub(start).wrapping_mul(1_000_000).wrapping_div(frequency) as u64
}

/// Reset the main thread's timing list at the start of the capture.
pub fn begin() {
    c::timing_count.set(0);
    c::set_last_c(os::performance_counter());
}

/// Record a named interval, advancing the clock even when the list is full.
pub fn mark_name(name: CText) {
    let end = os::performance_counter();
    let frequency = os::performance_frequency();
    if c::jcw_count_c() < JCW_MAX as u32 && frequency != 0 {
        c::add_timing_c(name, elapsed(c::last_c(), end, frequency));
    }
    c::set_last_c(end);
}

/// A literal name that remains valid for the next JOIN status row.
pub(super) fn mark(name: &'static CStr) {
    mark_name(CText::of(name));
}

/// Take whole chains by interlocked index. The terminating increment belongs to each caller too.
pub fn drain() {
    let frequency = os::performance_frequency();
    loop {
        let index = c::next_task_c().wrapping_sub(1);
        if index < 0 || index as usize >= TASK_COUNT {
            return;
        }
        let k = index as usize;
        let start = os::performance_counter();
        for section in TASKS[k].1.into_iter().map_while(|s| s) {
            section(state::JCW_T.get());
        }
        let end = os::performance_counter();
        let us = if frequency == 0 { 0 } else { elapsed(start, end, frequency) };
        c::set_task_time_c(k, us);
    }
}

/// Each worker wakes once per batch. Only the last one signals the main thread.
pub fn worker(go: Address) {
    while c::wait_go_c(go) != 0 {
        drain();
        if c::worker_back_c() == 0 {
            c::signal_done_c();
        }
    }
}

/// Allocate the shared completion event once, even for a single-processor host.
fn ensure_done() -> bool {
    if c::pool_done_c().is_null() {
        c::set_pool_done_c(c::pool_event_c());
    }
    !c::pool_done_c().is_null()
}

/// Keep the wake event only when its worker started. The thread handle is never retained.
fn create_worker() -> bool {
    let go = c::pool_event_c();
    if go.is_null() {
        return false;
    }
    let thread = c::pool_spawn_c(go);
    if thread.is_null() {
        c::pool_close_c(go);
        return false;
    }
    c::pool_close_c(thread);
    c::pool_publish_c(go);
    true
}

/// Create at most half the processor count in workers. Keep a partial pool after a failed start.
pub fn make() {
    if c::pool_count.get() != 0 || c::pool_want.get() == 0 {
        return;
    }
    let n = (os::processors() / 2).min(c::pool_want.get()).min(MAX_WORKERS);
    if !ensure_done() {
        return;
    }
    for _ in 0..n {
        if !create_worker() {
            break;
        }
    }
}

/// Publish the table and reset the queue before any worker can wake.
pub fn start(t: Tables) {
    t.publish_batch();
    c::clear_task_times_c();
    c::reset_next_c();
    make();
    c::set_out_c(c::pool_count.get());
    if c::pool_count.get() != 0 {
        c::reset_done_c();
    }
    for i in 0..c::pool_count.get() {
        c::wake_worker_c(i);
    }
}

/// Wait for all writes, then append each task's timing in table order, independent of who ran it.
pub fn finish() {
    drain();
    if c::pool_count.get() != 0 {
        c::wait_done_c();
    }
    mark(c"workers");
    for (k, task) in TASKS.iter().enumerate() {
        if c::jcw_count_c() >= JCW_MAX as u32 {
            break;
        }
        c::add_timing_c(CText::of(task.0), state::JCW_TASK_US.at(k));
    }
}

/// Sections that require main-thread locks and scratch space, in capture order.
fn main_sections(t: Tables) {
    views_grav::capture_grav(t);
    mark(c"grav");
    events_capture::capture_jobe(t);
    mark(c"jobe");
    zone_tables::capture_zref(t);
    mark(c"zref");
    views_weapons::capture_viewk(t);
    mark(c"viewk");
}

/// The post-worker sorts, diagnostic watch and final captures. Even a skipped PATH gets its time mark.
fn complete(t: Tables) -> bool {
    t.sort_pcsv();
    if !walk::distinct(t.pilot_solvers(), |r| r.portable, c"pcsv_duplicate") {
        return false;
    }
    omega_switched::sort_omgs(t);
    t.watch_session();
    t.sort_splm();
    t.sort_splme();
    t.sort_splmseg();
    t.sort_bullet();
    let mut previous = None;
    let mut index = 0u32;
    for bullet in t.bullets_mut() {
        index = if previous == Some(bullet.zone) { index.wrapping_add(1) } else { 0 };
        bullet.index = index;
        previous = Some(bullet.zone);
    }
    let keys = state::JOIN_WORLD_WALK_ONLY.get() != 0 || nav_capture::capture_keys(t);
    mark(c"keys");
    let ok = keys && (state::JOIN_WORLD_SKIP_PATH.get() != 0 || path_capture::capture_path(t));
    mark(c"path");
    ok
}

/// Capture at the stop of step T. Even after a failed walk the workers must finish writing into the table.
/// Own snap's walk-only capture starts no worker and takes no main-thread section.
pub fn world(t: Tables, now: f64) -> bool {
    begin();
    c::capture_now.set(now);
    c::reset_bullets_c();
    if state::JOIN_WORLD_WALK_ONLY.get() != 0 {
        return walk::objects(t, now) && complete(t);
    }
    start(t);
    let walked = walk::objects(t, now);
    if walked {
        main_sections(t);
    }
    finish();
    walked && complete(t)
}
