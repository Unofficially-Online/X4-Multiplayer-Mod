//! What the C unit sees of the render frames while C code still reads it (tools/dev/rust_shell.py): the state
//! the gate, the render and UI modules and the tests read, the entry points, the Lua methods; and the module's C
//! neighbours: the gate's session state, the wire (lookahead, protocol 5), the synced passes, the midstep.
use core::ffi::{c_char, c_int, c_uint};

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{frame, frame_tick, timer_base, vbi_table};
use x4::{Address, CText};

use super::frame_render::PACE_SPIN_US;
use super::state::REPLY_BYTES as GATE_PERMIT_MAX;
use super::state::SLOTS as RF_SLOTS;
use super::state::{REPLY_BYTES, SLOTS, STATE};
use super::table_mask::RENDER_SLOT;
use super::thread_time;
use super::types::*;
use super::{
    clock_read, failure_note, frame_render, gap_close, interval_compute, lua_export, pacing_set, passes_hold,
    plan_choose, ready_check, status_write, step_admit, table_mask, worker_track,
};

/// X4's frame tick (C's tick_fn: the frame object and the loading byte).
pub type TickFn = extern "C" fn(Opaque, u8);

x4::c_enum!(
    /// One of the two synced passes (the import's `region` argument: C's mt_traffic, mt_region).
    pub Pass: c_int { TRAFFIC = 0, REGION = 1 }
);

/// The gate's reply buffer of a gap, handed through to the wire's drain and frame.
#[derive(Clone, Copy)]
pub struct Reply {
    /// The buffer.
    out: *mut c_char,
    /// Its size in bytes.
    capacity: usize,
}

/// The step's report packet, handed through to the wire's seal and frame.
#[derive(Clone, Copy)]
pub struct Packet {
    /// The report's bytes.
    data: *const c_char,
    /// Their count.
    length: usize,
}

/// A synced pass that runs right now: synced, not held, a task whose ready byte is 0 (C's loop body in
/// rf_pass_running).
pub fn pass_runs(pass: Pass) -> c_int {
    let region = pass.value();
    if pass_synced_c(region) == 0 || pass_held_c(region) != 0 {
        return 0;
    }
    let task = pass_task_c(region);
    flag(!task.is_null() && pass_ready_c(region, task) == 0)
}

/// A synced pass with a task and not held yet (rf_hold's test).
pub fn pass_holdable(pass: Pass) -> c_int {
    let region = pass.value();
    flag(pass_synced_c(region) != 0 && !pass_task_c(region).is_null() && pass_held_c(region) == 0)
}

/// mt_hold of the pass.
pub fn pass_hold(pass: Pass) {
    pass_hold_c(pass.value());
}

/// mt_unhold of the pass.
pub fn pass_unhold(pass: Pass) {
    pass_unhold_c(pass.value());
}

/// The game window's refresh rate and focus (the kept C walk).
pub fn display_query(refresh: &mut c_uint, focused: &mut c_int) {
    display_query_c(refresh, focused);
}

/// Protocol 5's drain into the reply.
pub fn adapt_drain(reply: Reply) -> c_uint {
    adapt_drain_c(reply.out, reply.capacity)
}

/// The lookahead window's drain into the reply.
pub fn lookahead_drain(reply: Reply) -> c_uint {
    lookahead_drain_c(reply.out, reply.capacity)
}

/// Protocol 5's whole boundary (no render-only frames).
pub fn adapt_frame(packet: Packet, reply: Reply) -> c_uint {
    adapt_frame_c(packet.data, packet.length, reply.out, reply.capacity)
}

/// The lookahead window's whole boundary (no render-only frames).
pub fn lookahead_frame(packet: Packet, reply: Reply) -> c_uint {
    lookahead_frame_c(packet.data, packet.length, reply.out, reply.capacity)
}

/// The report for `tick` sealed with the own proposal.
pub fn seal(tick: u64, packet: Packet) -> c_int {
    seal_c(tick, packet.data, packet.length)
}

/// rf_plan's C form: the choice, the start and the late flag through the out pointers.
fn plan_c(input: *const PlanIn, at: *mut i64, late: *mut c_int) -> c_int {
    let input = refer(input).expect("rf_plan in");
    let (choice, start, is_late) = plan_choose::plan(input);
    Word::from_c(at).expect("rf_plan at").set(start);
    Word::from_c(late).expect("rf_plan late").set(c_int::from(is_late));
    choice.value()
}

/// ReleaseSemaphore of `semaphore` by `count` (the quit's owed pathing token): nonzero when released.
pub fn release_semaphore(semaphore: Opaque, count: c_long, previous: &mut c_long) -> c_int {
    release_semaphore_c(semaphore, count, previous)
}

/// rf_path_release's C form: our kick answers TRUE; anything else is released as asked after the stop.
fn path_release_c(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int {
    if worker_track::path_release(semaphore, count, !previous.is_null()) {
        return 1;
    }
    release_semaphore_c(semaphore, count, previous)
}

x4::c_api! {
    module "presentation/render/render_frames" prefix x4rf;
    state {
        rf_pacing: c_int = STATE.pacing;
        rf_background_fps: c_uint = STATE.background_fps;
        rf_refresh: c_uint = STATE.refresh;
        rf_focused: c_uint = STATE.focused;
        rf_refresh_test: c_uint = STATE.refresh_test;
        rf_fps: c_uint = STATE.fps;
        rf_reply: [c_char; GATE_PERMIT_MAX] = STATE.reply;
        rf_masked: c_int = STATE.masked;
        rf_gap: c_int = STATE.gap;
        rf_dt_zero: c_int = STATE.dt_zero;
        rf_held_traffic: c_int = STATE.held_traffic;
        rf_held_region: c_int = STATE.held_region;
        rf_restored: c_int = STATE.restored;
        rf_failed: c_int = STATE.failed;
        rf_table: *mut u8 = STATE.table;
        rf_saved: [Opaque; RF_SLOTS] = STATE.saved;
        rf_masked_count: c_uint = STATE.masked_count;
        rf_game_bits: u64 = STATE.game_bits;
        rf_real_bits: u64 = STATE.real_bits;
        rf_unpaused_bits: u64 = STATE.unpaused_bits;
        rf_gap_started: u64 = STATE.gap_started;
        rf_ft_begin: LargeInteger = STATE.ft_begin;
        rf_last_start: i64 = STATE.last_start;
        rf_estimate: i64 = STATE.estimate;
        rf_frame_start: i64 = STATE.frame_start;
        rf_interval: i64 = STATE.interval;
        rf_gap_first: i64 = STATE.gap_first;
        rf_ready_flag: Volatile<c_long> = STATE.ready_flag;
        rf_steps: u64 = STATE.steps;
        rf_frames: u64 = STATE.frames;
        rf_gap_frames: u64 = STATE.gap_frames;
        rf_last_gap: u64 = STATE.last_gap;
        rf_max_gap: u64 = STATE.max_gap;
        rf_hist: [u64; 5] = STATE.hist;
        rf_late: u64 = STATE.late;
        rf_late_us_max: u64 = STATE.late_us_max;
        rf_not_ready: u64 = STATE.not_ready;
        rf_holds: u64 = STATE.holds;
        rf_period_us: u64 = STATE.period_us;
        rf_period_sum_us: u64 = STATE.period_sum_us;
        rf_period_max_us: u64 = STATE.period_max_us;
        rf_main_us: u64 = STATE.main_us;
        rf_main_sum_us: u64 = STATE.main_sum_us;
        rf_mw_us: u64 = STATE.mw_us;
        rf_mw_frames: u64 = STATE.mw_frames;
        rf_slot10_r_us: u64 = STATE.slot10_r_us;
        rf_slot10_step_us: u64 = STATE.slot10_step_us;
        rf_slot10_r_calls: u64 = STATE.slot10_r_calls;
        rf_mw_started: i64 = STATE.mw_started;
        rf_eff_fps: c_uint = STATE.eff_fps;
        rf_x4_limit: c_uint = STATE.x4_limit;
        rf_plan_due: i64 = STATE.plan_due;
        rf_failures: Volatile<i64> = STATE.failures;
        rf_stage: CText = STATE.stage;
        rf_missing: CText = STATE.missing;
        rf_why: CText = STATE.why;
        rf_pins_checked: c_int = STATE.pins_checked;
        rf_pass_live: u64 = STATE.pass_live;
        rf_tls_last: f64 = STATE.tls_last;
        rf_tls_set: c_int = STATE.tls_set;
        rf_tls_steps: u64 = STATE.tls_steps;
        rf_tls_fixed: u64 = STATE.tls_fixed;
    }
    functions {
        fn rf_plan(input: *const PlanIn, at: *mut i64, late: *mut c_int) -> c_int = plan_c(input, at, late);
        fn rf_cap(fps: c_uint, x4_limit: c_uint, refresh: c_uint, focused: c_int, background: c_uint,
                  pacing: c_int) -> c_uint =
            plan_choose::cap(fps, x4_limit, refresh, focused != 0, background, Pacing::from(pacing));
        fn rf_pins() -> c_int = flag(failure_note::pins());
        fn rf_qpc() -> i64 = clock_read::qpc();
        fn rf_freq() -> i64 = clock_read::freq();
        fn rf_us(ticks: i64) -> u64 = clock_read::us(ticks);
        fn rf_pacing_arm(mode: c_int, background: f64, display: f64, started: c_int) -> c_int =
            flag(pacing_set::pacing_arm(mode, background, display, started != 0));
        fn rf_configure(fps: f64, started: c_int) -> c_int = flag(pacing_set::configure(fps, started != 0));
        fn rf_frame_interval() -> i64 = interval_compute::frame_interval();
        fn rf_present_estimate() -> i64 = interval_compute::present_estimate();
        fn rf_ready() -> c_int = flag(ready_check::ready());
        fn rf_mask_apply() -> c_int = flag(table_mask::apply());
        fn rf_mask_restore() -> c_int = flag(table_mask::restore());
        fn rf_pass_running() -> c_int = flag(passes_hold::running());
        fn rf_hold() = passes_hold::hold();
        fn rf_dt_zero_set() -> c_int = flag(gap_close::dt_zero_set());
        fn rf_close_gap() -> c_int = flag(gap_close::close());
        fn rf_restore() = gap_close::restore();
        fn rf_path_release(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            path_release_c(semaphore, count, previous);
        fn rf_tls_previous(now: f64, previous: f64, last: f64, set: c_int) -> f64 =
            thread_time::previous(now, previous, last, set != 0);
        fn rf_tls_step_at(tls: Address) = thread_time::step_at(tls);
        fn rf_tls_step() = thread_time::step();
        fn rf_quit_owed() -> c_int = flag(worker_track::quit_owed());
        fn rf_quit_pay() -> c_int = worker_track::quit_pay();
        fn rf_worker_end() = worker_track::worker_end();
        fn rf_slot10_done(ticks: i64) = worker_track::slot10_done(ticks);
        fn rf_render(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8, late: c_int,
                     lateness: i64) -> c_uint = frame_render::render(original, frame, loading, late != 0, lateness);
        fn rf_after_frame() -> c_int = flag(frame_render::after_frame());
        fn rf_admit(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8, reply: *mut c_char,
                    capacity: usize) -> c_uint =
            step_admit::admit(original, frame, loading, Reply { out: reply, capacity });
        fn rf_boundary(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8,
                       packet: *const c_char, length: usize, reply: *mut c_char, capacity: usize,
                       ft_begin: LargeInteger) -> c_uint =
            step_admit::boundary(original, frame, loading, Packet { data: packet, length },
                                 Reply { out: reply, capacity }, ft_begin);
        fn rf_step_counted() = step_admit::step_counted();
        fn rf_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn rf_split(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::split);
    }
    lua {
        lua_render_frames = lua_export::render_frames;
        lua_render_frames_status = lua_export::render_frames_status;
        lua_render_split = lua_export::render_split;
    }
    imports {
        fn display_query_c(refresh: &mut c_uint, focused: &mut c_int) = "rf_display_query(refresh, focused)";
        fn main_thread() -> u32 = "main_thread";
        fn ui_thread() -> u32 = "ui_thread";
        fn tick_hz() -> u32 = "gate_tick_hz";
        fn session_active() -> c_int = "stats.active";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn dt_installed() -> c_int = "dt_installed";
        fn window_k() -> u32 = "wire_lookahead";
        fn protocol5_on() -> c_int = "wire_adaptive";
        fn portable_wire() -> c_int = "portable_wire_enabled";
        fn portable_native() -> c_int = "portable_native_configured";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_int = "path_options";
        fn radar_installed() -> c_int = "gravidar_installed";
        fn render_rng_split_armed() -> c_int =
            "(render_rng_installed && render_rng_mode == RENDER_RNG_SPLIT && InterlockedCompareExchange(&render_rng_active, 0, 0))";
        fn passes_synced() -> c_int =
            "(mt_installed && InterlockedCompareExchange(&mt_active, 0, 0) && mt_traffic.mode == MT_SYNC && mt_region.mode == MT_SYNC)";
        fn issued_tick() -> u64 = "stats.issued";
        fn completed_tick() -> u64 = "stats.completed";
        fn wait_game_time() -> f64 = "stats.game";
        fn wait_game_delta() -> f64 = "stats.wait_game_delta";
        fn set_wait_game_delta(delta: f64) = "(void)(stats.wait_game_delta = delta)";
        fn pass_synced_c(region: c_int) -> c_int = "((region ? &mt_region : &mt_traffic)->mode == MT_SYNC)";
        fn pass_held_c(region: c_int) -> c_int = "(region ? &mt_region : &mt_traffic)->held";
        fn pass_task_c(region: c_int) -> *mut u8 = "mt_task(region ? &mt_region : &mt_traffic)";
        fn pass_ready_c(region: c_int, task: *mut u8) -> c_int = "mt_ready(region ? &mt_region : &mt_traffic, task)";
        fn pass_hold_c(region: c_int) = "mt_hold(region ? &mt_region : &mt_traffic)";
        fn pass_unhold_c(region: c_int) = "mt_unhold(region ? &mt_region : &mt_traffic)";
        fn worker_parked() -> c_int = "mt_worker_parked()";
        fn finish(reason: c_uint) = "finish(reason)";
        fn release_semaphore_c(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            "ReleaseSemaphore(semaphore, count, previous)";
        fn frame_open_read() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn frame_open_swap(value: c_long) = "(void)InterlockedExchange(&rf_frame_open, value)";
        fn fixed_dt_bits() -> u64 = "fixed_dt_bits";
        fn original_once(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8) =
            "gate_original_once(original, frame, loading)";
        fn midstep_present_mark_render() = "rmid_present_mark(RMID_PRESENT_RENDER)";
        fn midstep_draw_due() = "(void)rmid_draw_due(0)";
        fn relay_socket() -> usize = "(size_t)connection";
        fn adapt_drain_c(reply: *mut c_char, capacity: usize) -> c_uint = "adapt_drain(reply, capacity)";
        fn lookahead_drain_c(reply: *mut c_char, capacity: usize) -> c_uint = "lookahead_drain(reply, capacity)";
        fn adapt_resend(completed: u64, now: u64) = "adapt_resend(completed, now)";
        fn lookahead_resend(completed: u64, now: u64) = "lookahead_resend(completed, now)";
        fn adapt_held(tick: u64) -> c_int = "adapt_held(tick)";
        fn lookahead_held(tick: u64) -> c_int = "lookahead_held(tick)";
        fn adapt_take(tick: u64) -> c_uint = "adapt_take(tick)";
        fn lookahead_take(tick: u64) -> c_int = "lookahead_take(tick)";
        fn count_adapt_ready() = "(void)++adapt_ready";
        fn count_lookahead_ready() = "(void)++lookahead_ready";
        fn tick_pace() -> c_int = "gate_tick_pace";
        fn pace_peek(now: i64, freq: i64, hz: u32) -> i64 = "gate_pace_peek(&gate_pace, now, freq, hz)";
        fn set_pace_inputs_at(at: i64) = "(void)(gate_pace_inputs_at = at)";
        fn closed_window() -> c_int = "closed_window()";
        fn session_timeout_ms() -> u32 = "timeout_ms";
        fn mark_pass() =
            "swatch_mark(SWATCH_PASS, (unsigned char)InterlockedCompareExchange(&swatch_loading, 0, 0))";
        fn step_watch_wait() = "swatch_wait()";
        fn stall_before_render(now: u64, elapsed: u64, missing: c_int) =
            "stall_before_render(now, elapsed, missing)";
        fn stall_end_gap() = "stall_end_gap()";
        fn stall_unlisten() = "stall_unlisten()";
        fn step_watch_waited() = "swatch_waited()";
        fn join_catching_up() -> c_int = "join_catching_up()";
        fn adapt_quiet_check() -> c_uint = "adapt_quiet_check()";
        fn adapt_frame_c(packet: *const c_char, length: usize, reply: *mut c_char, capacity: usize) -> c_uint =
            "adapt_frame(packet, length, reply, capacity)";
        fn lookahead_frame_c(packet: *const c_char, length: usize, reply: *mut c_char, capacity: usize) -> c_uint =
            "lookahead_frame(packet, length, reply, capacity)";
        fn seal_c(tick: u64, packet: *const c_char, length: usize) -> c_int =
            "lookahead_seal(tick, packet, length, blob_proposal)";
        fn mark_send_time(tick: u64) = "itime_mark(ITIME_SEND, tick)";
        fn send_new_report(tick: u64, now: u64) = "lookahead_send_new(tick, now)";
        fn sim_us() -> u64 = "(uint64_t)gate_sim_us";
        fn started() -> c_int = "used";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        RF_STOP_REASON = STOP_REASON;
        RF_QUIT_UNOWED = QUIT_UNOWED;
        RF_QUIT_PAID = QUIT_PAID;
        RF_QUIT_PAY_FAILED = QUIT_PAY_FAILED;
        RF_SLOTS = SLOTS;
        RF_RENDER_SLOT = RENDER_SLOT;
        RF_FPS_MAX = FPS_MAX;
        RF_DT_WORD = frame_tick::global::MOVIE_CAPTURE_FRAME_TIME.rva;
        RF_UNPAUSED = timer_base::global::UNPAUSED_REAL_TIME.rva;
        RF_LIMIT_ENABLED = frame::global::RATE_LIMIT_ENABLED.rva;
        RF_LIMIT_FPS = frame::global::RATE_LIMIT_FPS.rva;
        RF_LOADING = vbi_table::proposed::LOADING;
        RF_PARK_MS = PARK_MS;
        RF_MARGIN_US = MARGIN_US;
        RF_ESTIMATE_MIN_US = ESTIMATE_MIN_US;
        RF_ESTIMATE_FADE = ESTIMATE_FADE;
        RF_STARTED = STARTED;
        RF_BACKGROUND_FPS = BACKGROUND_FPS;
        RF_REFRESH_MIN = REFRESH_MIN;
        RF_REFRESH_MS = REFRESH_MS;
        RF_PERIOD_TICKS = PERIOD_TICKS;
        RF_PACING_CLASSIC = Pacing::CLASSIC.value();
        RF_PACING_EVEN = Pacing::EVEN.value();
        RF_PACING_FRAMES = Pacing::FRAMES.value();
        RF_PACING_FRONT = Pacing::FRONT.value();
        RF_PLAN_STEP = Plan::STEP.value();
        RF_PLAN_RENDER = Plan::RENDER.value();
        GATE_PACE_SPIN_US = PACE_SPIN_US;
        GATE_PERMIT_MAX = REPLY_BYTES;
    }
    layouts {
        type rf_plan_in = PlanIn { held: held, now: now, due: due, last_start: last_start, interval: interval,
                                   estimate: estimate, late_interval: late_interval };
    }
}
