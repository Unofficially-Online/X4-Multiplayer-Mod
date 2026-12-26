//! The pathing pass's release (C's path_release: X4's ReleaseSemaphore of the pass, called through the
//! thunk's slot +32). A pending worker layout is applied first; the boot's menu frames release as asked,
//! counted by phase; a render-only frame goes to its own release. An admitted step (gate active, the UI
//! thread, X4's pathing manager in its idle state, the one token of its semaphore) runs the step's pre-pass
//! work in C's order: the stages that stop the step (worker layout, snapshot, AI schedule; budget, timeline
//! snapshot, pilots, their firing, cutscene clock, virtual players; tempzone order) as ordered tables, each
//! releasing the pass after its stop; the Gravidar's publish, kick or frame and the settles, the command
//! order and the spline phase written out. Then the release; anything not admitted stops with 22. Option 2
//! (test only) seeds the MoveWorker's random word per admitted step (25 without one); option 1 joins the pass
//! at the gate (23 when the wait fails, 24 when the completion token was not alone) and puts the token back
//! for X4's own join, then the post-join work. Every module's state and call is C's, through imports; the
//! timing points stay where C takes them (travel_pre / post / join timing).
use x4::c::Opaque;
use x4::data::{gravidar, pathing_manager};
use x4::{Address, image, os, tls};

use super::c_api;
use super::stops_finish;
use super::types::{TRAVEL_POST_PARTS, TRAVEL_PRE_PARTS};

/// The manager's done semaphore (the pass's completion).
const MANAGER_DONE: usize = 0x10;
/// The manager's pass semaphore (the one X4 releases).
const MANAGER_PASS: usize = 0x18;
/// The manager's state word.
const MANAGER_STATE: usize = 0x84;
/// The manager's busy byte (0 while it waits).
const MANAGER_BUSY: usize = 0x88;
/// The manager's state while it waits for the release.
const STATE_IDLE: i32 = 2;
/// path_options' bit: join the pass at the gate.
const OPTION_JOIN: u32 = 1;
/// path_options' bit: seed the MoveWorker's random word (test only).
const OPTION_SEED: u32 = 2;
/// The seed's domain ("NATIVEGA").
const SEED_DOMAIN: u64 = 0x4e41_5449_5645_4741;
/// The stop of a release not admitted (or refused by Windows).
const STOP_REFUSED: u32 = 22;
/// The stop of a failed wait for the pass.
const STOP_JOIN_WAIT: u32 = 23;
/// The stop of a completion token that was not alone.
const STOP_JOIN_TOKEN: u32 = 24;
/// The stop of a seed with no random word on this thread.
const STOP_NO_SEED_WORD: u32 = 25;
/// The Gravidar's stop.
const STOP_GRAVIDAR: u32 = 62;
/// The snapshot's stop.
const STOP_SNAPSHOT: u32 = 74;
/// The pathing budget's and the stamping's stop.
const STOP_BUDGET: u32 = 79;
/// The AI schedule's stop.
const STOP_SCHEDULE: u32 = 84;
/// The timeline snapshot's stop.
const STOP_TIMELINE: u32 = 89;
/// What the Gravidar asks for itself (C's STEP_WAIT_MS argument; a step waits STEP_PASS_WAIT_MS at least).
const GRAVIDAR_WAIT_MS: u32 = 1000;
/// What the pass join asks for itself (the same).
const JOIN_WAIT_MS: u32 = 5000;

/// A stage that may stop the step before the pass: run when armed (and the gate still active where C asks);
/// a refusal counts its failure, stops the gate and releases the pass. `mark` is the timing point after it.
struct Stage {
    /// C checks stats.active again before this stage.
    needs_active: bool,
    /// The module is armed.
    armed: fn() -> bool,
    /// The stage's work (X4's pathing manager given); false is a refusal.
    pass: fn(Address) -> bool,
    /// The failure counter's increment (or nothing).
    failed: fn(),
    /// The stop reason.
    stop: fn() -> u32,
    /// The timing point taken after it (0: none).
    mark: usize,
}

/// C's truth of an int.
fn on(value: i32) -> bool {
    value != 0
}

/// A stage without a failure counter.
fn no_count() {}

/// The first stages, in C's order: the worker layout, the snapshot (timing point 1), the AI schedule (2).
const FIRST: [Stage; 3] = [
    Stage {
        needs_active: false,
        armed: || on(c_api::wlay_armed_c()),
        pass: |_| on(c_api::wlay_check_c()),
        failed: no_count,
        stop: || c_api::wlay_stop_c(),
        mark: 0,
    },
    Stage {
        needs_active: false,
        armed: || true,
        pass: |_| on(c_api::snapshot_prepare_c()),
        failed: || c_api::snapshot_failure_c(),
        stop: || STOP_SNAPSHOT,
        mark: 1,
    },
    Stage {
        needs_active: false,
        armed: || on(c_api::ai_sched_armed_c()),
        pass: |_| on(c_api::ai_sched_frame_c()),
        failed: || c_api::ai_sched_failure_c(),
        stop: || STOP_SCHEDULE,
        mark: 2,
    },
];

/// After the Gravidar and the settles, in C's order: the budget, the timeline snapshot, the pilots, their
/// firing, the cutscene clock, the virtual players (the command order and timing point 5 follow).
const MIDDLE: [Stage; 6] = [
    Stage {
        needs_active: false,
        armed: || on(c_api::path_det_budget_c()),
        pass: |manager| on(c_api::path_det_budget_frame_c(manager)),
        failed: || c_api::path_det_failure_c(),
        stop: || STOP_BUDGET,
        mark: 0,
    },
    Stage {
        needs_active: false,
        armed: || c_api::tsnap_active_c() != 0,
        pass: |manager| on(c_api::tsnap_before_release_c(manager)),
        failed: || c_api::tsnap_failure_c(),
        stop: || STOP_TIMELINE,
        mark: 0,
    },
    Stage {
        needs_active: true,
        armed: || on(c_api::pilot_armed_c()),
        pass: |_| on(c_api::pilot_before_release_c()),
        failed: || c_api::pilot_failure_c(),
        stop: || c_api::pilot_stop_c(),
        mark: 0,
    },
    Stage {
        needs_active: true,
        armed: || on(c_api::pfire_armed_c()),
        pass: |_| on(c_api::pfire_before_release_c()),
        failed: || c_api::pfire_failure_c(),
        stop: || c_api::pfire_stop_c(),
        mark: 0,
    },
    Stage {
        needs_active: true,
        armed: || on(c_api::cr_armed_c()),
        pass: |_| on(c_api::cr_before_release_c()),
        failed: no_count,
        stop: || c_api::cr_stop_c(),
        mark: 0,
    },
    Stage {
        needs_active: true,
        armed: || on(c_api::vpl_armed_c()),
        pass: |_| on(c_api::vpl_pass_c(c_api::issued())),
        failed: no_count,
        stop: || c_api::vps_stop_c(),
        mark: 0,
    },
];

/// The tempzone order: RunPass's slot clear, the slot parked for the pass (timing point 6).
const LAST: [Stage; 1] = [Stage {
    needs_active: true,
    armed: || true,
    pass: |_| on(c_api::tz_before_release_c()),
    failed: || c_api::tz_failure_c(),
    stop: || c_api::tz_stop_c(),
    mark: 6,
}];

/// C's ReleaseSemaphore.
fn release_pass(semaphore: Opaque, count: i32, previous: *mut i32) -> i32 {
    c_api::release_semaphore_c(semaphore, count, previous)
}

/// stats.active.
fn active() -> bool {
    c_api::stats_active_c() != 0
}

/// The stages of `table` in order on an admitted step; false when one stopped the gate (then the pass is
/// released).
fn run_stages(table: &[Stage], valid: bool, manager: Address, pre_at: &mut [i64]) -> bool {
    for stage in table {
        if valid && (!stage.needs_active || active()) && (stage.armed)() && !(stage.pass)(manager) {
            (stage.failed)();
            stops_finish::finish((stage.stop)());
            return false;
        }
        if stage.mark != 0 {
            pre_at[stage.mark] = os::performance_counter();
        }
    }
    true
}

/// The Gravidar worker's list (X4's global, read as X4 reads it).
fn gravidar_list() -> Opaque {
    Opaque::of_value(image::load_global(&gravidar::global::INSTANCE).value())
}

/// A Gravidar refusal: counted, the gate stopped.
fn gravidar_failed() {
    c_api::gravidar_failure_c();
    stops_finish::finish(STOP_GRAVIDAR);
}

/// The pass may be released: the gate active on its UI thread, X4's manager idle with this very semaphore and
/// the one token asked.
fn admitted(manager: Address, semaphore: Opaque, count: i32, previous: *mut i32) -> bool {
    active()
        && os::thread_id() == c_api::ui_thread.get()
        && !manager.is_null()
        && count == 1
        && previous.is_null()
        && semaphore.value() == manager.offset(MANAGER_PASS).load_plain::<usize>()
        && manager.offset(MANAGER_STATE).load_plain::<i32>() == STATE_IDLE
        && manager.offset(MANAGER_BUSY).load_plain::<u8>() == 0
}

/// C's path_release: the step's pre-pass work, the release, then (option 1) the pass joined at the gate and
/// the post-join work. Returns the release's answer.
pub fn release(semaphore: Opaque, count: i32, previous: *mut i32) -> i32 {
    if c_api::wlay_pending_c() != 0 {
        c_api::wlay_apply_c(image::load_global(&pathing_manager::global::INSTANCE));
    }
    let boot = c_api::boot_mode.get() != 0;
    let phase = c_api::boot_phase.get();
    if boot && phase < 3 {
        c_api::path_boot_pass_c(if (0..3).contains(&phase) { phase } else { 0 });
        return release_pass(semaphore, count, previous);
    }
    if boot {
        c_api::accept_ui_c();
    }
    if c_api::rf_frame_open_c() != 0 {
        return c_api::rf_path_release_c(semaphore, count, previous);
    }
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    let valid = admitted(manager, semaphore, count, previous);
    let mut pre_at = [0i64; TRAVEL_PRE_PARTS as usize + 1];
    let mut entered = 0;
    if valid {
        entered = c_api::gate_sim_begin_c();
        pre_at[0] = entered;
        c_api::rf_tls_step_c();
    }
    if !run_stages(&FIRST, valid, manager, &mut pre_at) {
        return release_pass(semaphore, count, previous);
    }
    let mut publish =
        if on(c_api::sched_order_c()) { c_api::sched_publish_c() } else { c_api::x4_publish_c() };
    if on(c_api::gwide_sort_c()) {
        // census-zone: zone groups in portable order for the pass
        c_api::gwide_inner_set_c(publish);
        publish = c_api::gwide_publish_c();
    }
    // native_gate_gravidar_overlap: 'early' publishes here, 'pass' right before the release.
    if valid
        && on(c_api::gravidar_pending_c())
        && !on(c_api::gravidar_join_c(gravidar_list(), c_api::step_wait_ms_c(GRAVIDAR_WAIT_MS)))
    {
        gravidar_failed();
    }
    let installed = on(c_api::gravidar_installed_c());
    let mode = if valid && installed { c_api::gravidar_overlap_c() } else { c_api::gravidar_overlap_off_c() };
    let overlap = mode != c_api::gravidar_overlap_off_c();
    if valid && installed && !on(c_api::gravidar_at_pass_c(mode)) {
        let ms = c_api::step_wait_ms_c(GRAVIDAR_WAIT_MS);
        let done = if overlap {
            c_api::gravidar_kick_c(publish, gravidar_list(), ms)
        } else {
            c_api::gravidar_frame_c(publish, gravidar_list(), ms)
        };
        if !on(done) {
            gravidar_failed();
        }
    }
    pre_at[3] = os::performance_counter();
    // The pass is joined: the Gravidar zone groups, then the sector list, back into address order.
    if !overlap && valid && active() && on(c_api::gwide_permuted_c()) && !on(c_api::gwide_settle_c()) {
        stops_finish::finish(c_api::gwide_stop_c());
    }
    if !overlap && valid && active() && on(c_api::ai_sched_armed_c()) && !on(c_api::ai_sched_settle_c()) {
        c_api::ai_sched_failure_c();
        stops_finish::finish(STOP_SCHEDULE);
    }
    pre_at[4] = os::performance_counter();
    if !run_stages(&MIDDLE, valid, manager, &mut pre_at) {
        return release_pass(semaphore, count, previous);
    }
    pre_at[5] = os::performance_counter();
    if !run_stages(&LAST, valid, manager, &mut pre_at) {
        return release_pass(semaphore, count, previous);
    }
    // native_gate_gravidar_first: the publish of the next block, before the spline phase's drain.
    let first = c_api::gravidar_first_c() != 0 && on(c_api::gravidar_at_pass_c(mode));
    if valid && active() && first && !pass_kick(mode, publish) {
        gravidar_failed();
    }
    // SPLINE_PHASE: the routes requested since the last join, before the pass.
    if valid && active() && !on(c_api::scw_phase_drain_c(0)) {
        c_api::gravidar_hold_end_c();
        stops_finish::finish(c_api::scw_stop_c());
        return release_pass(semaphore, count, previous);
    }
    // 'pass': the Gravidar publish after every pre-release module, beside the pathing pass alone.
    if valid && active() && !first && on(c_api::gravidar_at_pass_c(mode)) && !pass_kick(mode, publish) {
        gravidar_failed();
    }
    c_api::pstamp_before_release_c();
    let options = c_api::path_options.get();
    if valid && options & OPTION_JOIN != 0 {
        c_api::path_pass_open_set_c(1);
    }
    let released = os::performance_counter();
    pre_at[TRAVEL_PRE_PARTS as usize] = released;
    let result = release_pass(semaphore, count, previous);
    if !valid || result == 0 {
        c_api::gravidar_hold_end_c();
        c_api::path_pass_open_set_c(0);
        stops_finish::finish(STOP_REFUSED);
        return result;
    }
    if options & OPTION_SEED != 0 {
        if tls::x4_block().is_null() {
            c_api::gravidar_hold_end_c();
            stops_finish::finish(STOP_NO_SEED_WORD);
            return result;
        }
        // Test only: the MoveWorker's thread random word per admitted frame, no other thread's.
        let _ = tls::set_random_word(c_api::lockstep_seed_c(SEED_DOMAIN, c_api::issued()));
        c_api::rng_seed_count_c();
    }
    if options & OPTION_JOIN == 0 {
        c_api::gravidar_hold_end_c();
        return result;
    }
    let joined = join(manager, mode, entered, released, &pre_at);
    if joined {
        c_api::rmid_after_join_c(); // a midstep frame: after the join, before slot 3, nothing else running
        c_api::mt_late_finish_c(); // X4MP_TRAFFIC_NOWAIT=1: the previous tick's traffic and region passes
        c_api::uif_step_note_c(); // slot 3 (the step's own map update) starts now
    }
    result
}

/// The Gravidar's publish at the pass ('first' or 'pass').
fn pass_kick(mode: i32, publish: Opaque) -> bool {
    on(c_api::gravidar_pass_kick_c(mode, publish, gravidar_list(), c_api::step_wait_ms_c(GRAVIDAR_WAIT_MS)))
}

/// The pass joined at the gate (its completion token taken, then put back for X4's own join) and the
/// post-join work with the timing; false when the join stopped the gate (23 / 24).
fn join(manager: Address, mode: i32, entered: i64, released: i64, pre_at: &[i64]) -> bool {
    // X4MP_PICTURE=4: the picture's job on the background pool, inside this wait (before the token is taken).
    crate::perf::background::parked_picture::before_wait();
    let done = Opaque::of_value(manager.offset(MANAGER_DONE).load_plain::<usize>());
    // the stamps' list is made in the wait
    let waited = c_api::pstamp_wait_c(manager, done, c_api::step_wait_ms_c(JOIN_WAIT_MS));
    let mut joined = os::performance_counter();
    c_api::gravidar_hold_end_c(); // 'after': the Gravidar pass starts now
    if waited != 0 {
        stops_finish::finish(STOP_JOIN_WAIT);
        return false;
    }
    let mut prior: i32 = -1;
    if release_pass(done, 1, &mut prior) == 0 || prior != 0 {
        stops_finish::finish(STOP_JOIN_TOKEN);
        return false;
    }
    c_api::path_join_count_c();
    c_api::path_pass_open_set_c(0);
    if on(c_api::path_det_refresh_c()) && active() {
        c_api::pstamp_joined_c(manager); // the plain stamps, beside the radar pass
    }
    // The overlapped Gravidar pass, before anything else of the frame: then its settles.
    if on(c_api::gravidar_pending_c()) || (mode == c_api::gravidar_overlap_before_c() && active()) {
        if !on(c_api::gravidar_join_c(gravidar_list(), c_api::step_wait_ms_c(GRAVIDAR_WAIT_MS))) {
            gravidar_failed();
        }
        if active() && on(c_api::gwide_permuted_c()) && !on(c_api::gwide_settle_c()) {
            stops_finish::finish(c_api::gwide_stop_c());
        }
        if active() && on(c_api::ai_sched_armed_c()) && !on(c_api::ai_sched_settle_c()) {
            c_api::ai_sched_failure_c();
            stops_finish::finish(STOP_SCHEDULE);
        }
        joined = os::performance_counter();
    }
    let mut post_at = [0i64; TRAVEL_POST_PARTS as usize + 1];
    post_at[0] = joined;
    // Before anything flushes events: late batch command-list splices.
    if c_api::tsnap_active_c() != 0 && active() && !on(c_api::tsnap_after_join_c(manager)) {
        c_api::tsnap_failure_c();
        stops_finish::finish(STOP_TIMELINE);
    }
    post_at[1] = os::performance_counter();
    post_at[2] = os::performance_counter();
    // Late splices drained: the parked slot back and at most one tempzone grant, before the stamping.
    if active() && !on(c_api::tz_after_join_c()) {
        c_api::tz_failure_c();
        stops_finish::finish(c_api::tz_stop_c());
    }
    post_at[3] = os::performance_counter();
    // The pass is joined; its batch lists stay unchanged until the next release.
    if on(c_api::path_det_refresh_c()) && active() && !on(c_api::pstamp_frame_c(manager)) {
        c_api::path_det_failure_c();
        stops_finish::finish(STOP_BUDGET);
    }
    post_at[4] = os::performance_counter();
    post_at[5] = os::performance_counter();
    // SPLINE_PHASE: the routes the pass's spline updates requested, while nothing else moves the world.
    if active() && !on(c_api::scw_phase_drain_c(1)) {
        stops_finish::finish(c_api::scw_stop_c());
    }
    let left = os::performance_counter();
    post_at[TRAVEL_POST_PARTS as usize] = left;
    c_api::travel_post_timing_c(post_at.as_ptr());
    c_api::travel_join_timing_c(entered as u64, released as u64, joined as u64, left as u64);
    c_api::travel_pre_timing_c(pre_at.as_ptr());
    true
}
