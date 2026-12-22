//! What the C unit sees of the render midstep while its kept C parts (the main thread side, the pins), core/gate.c
//! and the tests still read it (tools/dev/rust_shell.py): the state, the entry points of parts 1 to 5, the Lua methods; and the module's C neighbours: the gate's periods and session
//! state, render_frames' clock, pacing and readiness, render_display's present note and row, the kept C's pins,
//! function table and rmid_wait.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use crate::win_ffi::c_long;
use x4::{Address, CText, data};

use super::fits_check::{self, Why};
use super::state::STATE;
use super::types::*;
use super::{conditions_read, due_plan, lua_export, presents_note, site_install, status_write, worker_join};

/// rmid_fits' and rmid_fits_paced's C form: `*why` written only when the rule names a reason, as C writes it.
fn answer_c(answer: (bool, Why), why: *mut CText) -> c_int {
    if let Some(text) = answer.1.text() {
        assert!(!why.is_null(), "rmid_fits why");
        put(why, CText::of(text));
    }
    flag(answer.0)
}

/// rmid_percentile's C form: the histogram's RMID_BINS + 1 bins C reads.
fn percentile_c(hist: *const u64, n: u64, per_mille: c_uint) -> u64 {
    if n == 0 {
        return 0;
    }
    let bins = refer_slice(hist, BINS + 1);
    fits_check::percentile(|i| bins[i], n, per_mille)
}

x4::c_api! {
    module "presentation/render/render_midstep" prefix x4rmid;
    state {
        rmid_armed: c_int = STATE.armed;
        rmid_restored: c_int = STATE.restored;
        rmid_pins_checked: c_int = STATE.pins_checked;
        rmid_failed: c_int = STATE.failed;
        rmid_active: Volatile<c_long> = STATE.active;
        rmid_state: Volatile<c_long> = STATE.state;
        rmid_failures: Volatile<c_long> = STATE.failures;
        rmid_page: *mut u8 = STATE.page;
        rmid_ready_event: Opaque = STATE.ready_event;
        rmid_flipped_event: Opaque = STATE.flipped_event;
        rmid_timer: Opaque = STATE.timer;
        rmid_stage: CText = STATE.stage;
        rmid_why: CText = STATE.why;
        rmid_skip: CText = STATE.skip;
        rmid_tick: u64 = STATE.tick;
        rmid_step_start: i64 = STATE.step_start;
        rmid_due: i64 = STATE.due;
        rmid_estimate: i64 = STATE.estimate;
        rmid_steps: u64 = STATE.steps;
        rmid_frames: u64 = STATE.frames;
        rmid_cancels: u64 = STATE.cancels;
        rmid_skip_ready: u64 = STATE.skip_ready;
        rmid_skip_join: u64 = STATE.skip_join;
        rmid_skip_busy: u64 = STATE.skip_busy;
        rmid_skip_streamline: u64 = STATE.skip_streamline;
        rmid_skip_throttle: u64 = STATE.skip_throttle;
        rmid_skip_gfx: u64 = STATE.skip_gfx;
        rmid_skip_late: u64 = STATE.skip_late;
        rmid_skip_off: u64 = STATE.skip_off;
        rmid_busy_us: Volatile<i64> = STATE.busy_us;
        rmid_step_mid_us: Volatile<i64> = STATE.step_mid_us;
        rmid_skip_budget: u64 = STATE.skip_budget;
        rmid_skip_behind: u64 = STATE.skip_behind;
        rmid_predict_us: u64 = STATE.predict_us;
        rmid_busy_notes: u64 = STATE.busy_notes;
        rmid_slack_frames: u64 = STATE.slack_frames;
        rmid_behind_frames: u64 = STATE.behind_frames;
        rmid_due_gap: u64 = STATE.due_gap;
        rmid_anchor_gap: u64 = STATE.anchor_gap;
        rmid_front_frames: u64 = STATE.front_frames;
        rmid_window: [u64; 64] = STATE.window;
        rmid_window_sum_us: u64 = STATE.window_sum_us;
        rmid_window_n: c_uint = STATE.window_n;
        rmid_window_at: c_uint = STATE.window_at;
        rmid_window_size: c_uint = STATE.window_size;
        rmid_mw_us: u64 = STATE.mw_us;
        rmid_mw_sum_us: u64 = STATE.mw_sum_us;
        rmid_mw_max_us: u64 = STATE.mw_max_us;
        rmid_slot10_us: u64 = STATE.slot10_us;
        rmid_slot10_sum_us: u64 = STATE.slot10_sum_us;
        rmid_park_us: u64 = STATE.park_us;
        rmid_park_sum_us: u64 = STATE.park_sum_us;
        rmid_park_max_us: u64 = STATE.park_max_us;
        rmid_cameras: c_uint = STATE.cameras;
        rmid_s_last: f64 = STATE.s_last;
        rmid_s_sum: f64 = STATE.s_sum;
        rmid_draw_pending: c_int = STATE.draw_pending;
        rmid_deferred: c_int = STATE.deferred;
        rmid_deferred_draws: u64 = STATE.deferred_draws;
        rmid_deferred_forced: u64 = STATE.deferred_forced;
        rmid_step_index: u64 = STATE.step_index;
        rmid_flips: u64 = STATE.flips;
        rmid_draws: u64 = STATE.draws;
        rmid_draw_late: u64 = STATE.draw_late;
        rmid_draw_late_us_max: u64 = STATE.draw_late_us_max;
        rmid_flip_us: u64 = STATE.flip_us;
        rmid_flip_sum_us: u64 = STATE.flip_sum_us;
        rmid_draw_us: u64 = STATE.draw_us;
        rmid_draw_sum_us: u64 = STATE.draw_sum_us;
        rmid_early_done: u64 = STATE.early_done;
        rmid_waits: u64 = STATE.waits;
        rmid_wait_ready: u64 = STATE.wait_ready;
        rmid_wait_done: u64 = STATE.wait_done;
        rmid_wait_timeout: u64 = STATE.wait_timeout;
        rmid_wait_foreign: u64 = STATE.wait_foreign;
        rmid_last_present: i64 = STATE.last_present;
        rmid_presents: [u64; 3] = STATE.presents;
        rmid_hist: [u64; 401] = STATE.hist;
        rmid_hist_win: [u64; 401] = STATE.hist_win;
        rmid_interval_max_us: u64 = STATE.interval_max_us;
        rmid_interval_win_max_us: u64 = STATE.interval_win_max_us;
        rmid_interval_n: u64 = STATE.interval_n;
        rmid_interval_win_n: u64 = STATE.interval_win_n;
        rmid_interval_sum_us: u64 = STATE.interval_sum_us;
        rmid_interval_win_sum_us: u64 = STATE.interval_win_sum_us;
        rmid_win_steps: u64 = STATE.win_steps;
        rmid_win_frames: u64 = STATE.win_frames;
        rmid_step_period_sum_us: u64 = STATE.step_period_sum_us;
        rmid_step_period_n: u64 = STATE.step_period_n;
        rmid_step_period_max_us: u64 = STATE.step_period_max_us;
        rmid_last_step_start: i64 = STATE.last_step_start;
        rmid_present_lock: SRWLOCK = STATE.present_lock;
        rmid_last_mid_us: u64 = STATE.last_mid_us;
        rmid_sl_bytes: [u8; 4] = STATE.sl_bytes;
        rmid_tokens: u64 = STATE.tokens;
        rmid_token_errors: u64 = STATE.token_errors;
    }
    functions {
        fn rmid_fail(why: CText) -> c_int = flag(presents_note::fail(why));
        fn rmid_configure(on: c_int, started: c_int) -> c_int = flag(presents_note::configure(on, started != 0));
        fn rmid_phases() -> c_uint = presents_note::phases();
        fn rmid_interval_note(us: u64) = presents_note::interval_note(us);
        fn rmid_present_mark(kind: c_int) = presents_note::present_mark(kind);
        fn rmid_busy_note(period_us: u64, pace_us: u64, wait_us: u64, mid_us: u64) =
            presents_note::busy_note(period_us, pace_us, wait_us, mid_us);
        fn rmid_window_note(period_us: u64, hz: c_uint) = presents_note::window_note(period_us, hz);
        fn rmid_fits(busy_us: u64, tick_us: u64, window_mean_us: u64, why: *mut CText) -> c_int =
            answer_c(fits_check::fits(busy_us, tick_us, window_mean_us), why);
        fn rmid_fits_paced(busy_us: u64, tick_us: u64, window_mean_us: u64, mid_us: u64, pacing: c_int,
                           why: *mut CText) -> c_int =
            answer_c(fits_check::fits_paced(busy_us, tick_us, window_mean_us, mid_us, Pacing::from(pacing)), why);
        fn rmid_pacing_for(pacing: c_int, focused: c_int) -> c_int =
            fits_check::pacing_for(Pacing::from(pacing), focused != 0).value();
        fn rmid_unit_next(was: i64, period: i64, tick: i64) -> i64 = fits_check::unit_next(was, period, tick);
        fn rmid_step_begin(at: i64) = presents_note::step_begin(at);
        fn rmid_percentile(hist: *const u64, n: u64, per_mille: c_uint) -> u64 = percentile_c(hist, n, per_mille);
        fn rmid_present_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::present_status);
        fn rmid_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn rmid_disp_to(target: *const c_void) -> i32 = site_install::disp_to(target.cast());
        fn rmid_site_state() -> c_int = site_install::site_state();
        fn rmid_site_swap(expected: i32, value: i32) -> c_int = flag(site_install::site_swap(expected, value));
        fn rmid_install() -> c_int = flag(site_install::install());
        fn rmid_check() -> c_int = flag(site_install::check());
        fn rmid_tick_check() -> c_int = flag(site_install::tick_check());
        fn rmid_restore() = site_install::restore();
        fn rmid_frame_object() -> *mut u8 = conditions_read::frame_object().as_c();
        fn rmid_gfx_ok(frame: *mut u8) -> c_int = flag(conditions_read::gfx_ok(Address::new(frame as usize)));
        fn rmid_streamline() -> *mut u8 = conditions_read::streamline_state().map_or(core::ptr::null_mut(), Address::as_c);
        fn rmid_streamline_on() -> c_int = flag(conditions_read::streamline_on());
        fn rmid_frame_token() = conditions_read::frame_token();
        fn rmid_throttled() -> c_int = flag(conditions_read::throttled());
        fn rmid_skip_why(why: CText, counter: *mut u64) -> c_int =
            flag(due_plan::skip_why(why, Address::new(counter as usize)));
        fn rmid_due_plan(now: i64) -> c_int = flag(due_plan::due_plan(now));
        fn rmid_render_slot10() = worker_join::render_slot10();
        fn rmid_after_join() = worker_join::after_join();
    }
    lua {
        lua_render_midstep = lua_export::render_midstep;
        lua_render_midstep_status = lua_export::render_midstep_status;
        lua_render_present_status = lua_export::render_present_status;
        lua_render_pace_status = lua_export::render_pace_status;
    }
    imports {
        fn installed() -> c_int = "rmid_installed";
        fn busy_mean_us() -> i64 = "InterlockedCompareExchange64(&rmid_busy_mean_us, 0, 0)";
        fn set_busy_mean_us(value: i64) = "(void)InterlockedExchange64(&rmid_busy_mean_us, value)";
        fn period() -> i64 = "InterlockedCompareExchange64(&rmid_period, 0, 0)";
        fn set_period(value: i64) = "(void)InterlockedExchange64(&rmid_period, value)";
        fn unit() -> i64 = "InterlockedCompareExchange64(&rmid_unit, 0, 0)";
        fn set_unit(value: i64) = "(void)InterlockedExchange64(&rmid_unit, value)";
        fn set_unit_gap(value: i64) = "(void)InterlockedExchange64(&rmid_unit_gap, value)";
        fn window_mean_us() -> i64 = "InterlockedCompareExchange64(&rmid_window_mean_us, 0, 0)";
        fn set_window_mean_us(value: i64) = "(void)InterlockedExchange64(&rmid_window_mean_us, value)";
        fn period_ph(i: usize) -> i64 = "rmid_period_ph[i]";
        fn set_period_ph(i: usize, value: i64) = "(void)(rmid_period_ph[i] = value)";
        fn unit_ph(i: usize) -> i64 = "rmid_unit_ph[i]";
        fn set_unit_ph(i: usize, value: i64) = "(void)(rmid_unit_ph[i] = value)";
        fn set_period_cur(value: i64) = "(void)InterlockedExchange64(&rmid_period_cur, value)";
        fn mt_stride() -> c_uint = "mt_stride";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn pace_us() -> u64 = "gate_pace_us";
        fn ft_wait() -> u64 = "ft_wait";
        fn qpc() -> i64 = "rf_qpc()";
        fn rf_freq() -> i64 = "rf_freq()";
        fn rf_us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn rf_fps() -> c_uint = "rf_fps";
        fn rf_steps() -> u64 = "rf_steps";
        fn rf_pacing() -> c_int = "rf_pacing";
        fn walking() -> c_int = "wsm_armed";
        fn walk_timing() -> c_int = "wsm_armed && wsm_mode != WSM_OFF";
        fn present_due() -> i64 = "rmid_present";
        fn walk_lag(step: c_int) -> i64 = "wsm_lag(step)";
        fn walk_lag_set(step: c_int, lag: i64) = "wsm_store_lag(step, lag)";
        fn walk_seen() -> i64 = "wsm_seen()";
        fn walk_mark(now: i64) = "wsm_mark_step(now)";
        fn walk_clear() = "wsm_clear_shift()";
        fn walk_plan(shift: i64, capped: c_int) -> c_int = "wsm_plan(shift, capped)";
        fn walk_refresh() -> c_uint = "rf_refresh >= RF_REFRESH_MIN ? rf_refresh : 0";
        fn rpace_present(mid: c_int, now: i64) = "rpace_present(mid, now)";
        fn rpace_status(out: *mut c_char, capacity: usize) -> c_int = "rpace_status(out, capacity)";
        fn started() -> c_int = "used";
        fn accept_ui() -> c_int = "accept_ui()";
        fn site_read(out: *mut u8) -> c_int = "read_local(X4P(RMID_WAIT_SITE), out, 6)";
        fn main_thread() -> u32 = "main_thread";
        fn pins() -> c_int = "rmid_pins()";
        fn resolved() -> c_int = "rmid_fn.flush != NULL";
        fn resolve() = "rmid_resolve()";
        fn wait_entry() -> Address = "(void *)rmid_wait";
        fn set_installed(value: c_int) = "(void)(rmid_installed = value)";
        fn event_new() -> Opaque = "CreateEventW(NULL, FALSE, FALSE, NULL)";
        fn timer_new(flags: u32) -> Opaque = "CreateWaitableTimerExW(NULL, NULL, flags, TIMER_ALL_ACCESS)";
        fn rf_ready() -> c_long = "InterlockedCompareExchange(&rf_ready_flag, 0, 0)";
        fn period_cur() -> i64 = "InterlockedCompareExchange64(&rmid_period_cur, 0, 0)";
        fn rf_interval() -> i64 = "rf_interval";
        fn rf_estimate() -> i64 = "rf_estimate";
        fn rf_gap_first() -> i64 = "rf_gap_first";
        fn rf_last_gap() -> u64 = "rf_last_gap";
        fn rdisp_unit(step: i64) -> i64 = "rdisp_unit(step)";
        fn set_s(value: f64) = "(void)(rmid_s = value)";
        fn set_present(value: i64) = "(void)(rmid_present = value)";
        fn ui_thread() -> u32 = "ui_thread";
        fn session_active() -> c_int = "stats.active != 0";
        fn issued_tick() -> u64 = "stats.issued";
        fn issued_down() = "(void)--stats.issued";
        fn issued_up() = "(void)++stats.issued";
        fn boot_phase() -> c_int = "boot_phase";
        fn join_catching_up() -> c_int = "join_catching_up()";
        fn rf_pass_running() -> c_int = "rf_pass_running()";
        fn pass_live_counter() -> Address = "(void *)&rf_pass_live";
        fn rf_focused() -> c_int = "(int)rf_focused";
        fn set_frame_open(value: c_long) = "(void)InterlockedExchange(&rf_frame_open, value)";
        fn set_open(value: c_long) = "(void)InterlockedExchange(&rmid_open, value)";
        fn prepass(camera: Address) = "rmid_fn.prepass(camera)";
        fn event_reset(event: Opaque) = "(void)ResetEvent(event)";
        fn event_set(event: Opaque) = "(void)SetEvent(event)";
        fn wait_one(event: Opaque, ms: u32) -> u32 = "WaitForSingleObject(event, ms)";
        fn finish(reason: c_uint) = "finish(reason)";
        fn s() -> f64 = "rmid_s";
    }
    constants {
        RMID_RATE_MAX = RATE_MAX;
        RMID_RATE_MIN = RATE_MIN;
        RMID_PHASES = PHASES;
        RMID_BEHIND_PCT = BEHIND_PCT;
        RMID_STALL_PCT = STALL_PCT;
        RMID_SLACK_PCT = SLACK_PCT;
        RMID_FRONT_PCT = FRONT_PCT;
        RMID_COST_US = COST_US;
        RMID_MARGIN_US = MARGIN_US;
        RMID_BINS = BINS;
        RMID_BIN_US = BIN_US;
        RF_PERIOD_TICKS = PERIOD_TICKS;
        RMID_PRESENT_STEP = Present::STEP.value();
        RMID_PRESENT_RENDER = Present::RENDER.value();
        RMID_PRESENT_MID = Present::MID.value();
        RMID_WAIT_SITE = WAIT_SITE;
        RMID_WAIT_IAT = WAIT_IAT;
        RMID_IDLE = IDLE;
        PAGE_READONLY = PAGE_READONLY;
        RMID_FRAME = data::frame::global::OBJECT.rva;
        RMID_FRAME_RENDER = data::frame::proposed::RENDER_FLAG;
        RMID_GFX_FLAGS = data::graphics::global::PENDING_FLAGS.rva;
        RMID_GFX_PENDING = data::graphics::proposed::PENDING_CHANGE;
        RMID_MOVEWORKER = data::move_worker::global::INSTANCE.rva;
        RMID_STREAMLINE = data::streamline::global::HELPER.rva;
        RMID_SL_NEW_TOKEN = data::streamline::global::GET_NEW_FRAME_TOKEN.rva;
        RMID_SL_TOKEN = data::streamline::proposed::STATE_FRAME_TOKEN;
        RMID_SL_FRAME = data::streamline::proposed::STATE_FRAME_TAG;
        RMID_FRAMEGEN = data::frame_generation::global::INSTANCE.rva;
        RMID_FRAMEGEN_ON = data::frame_generation::proposed::ON;
        RMID_THROTTLE = data::app::global::CPU_THROTTLE_ENABLED.rva;
        RMID_APP_ACTIVE = data::app::global::ACTIVE.rva;
        RMID_SUSPENDED = data::app::global::SUSPENDED.rva;
        RF_MARGIN_US = RF_MARGIN_US;
        RMID_PARKED = PARKED;
        RMID_RENDER = RENDER;
        RMID_READY = READY;
        RMID_FLIP_MS = FLIP_MS;
        RMID_STOP_REASON = STOP_REASON;
        RMID_SCRATCH = SCRATCH;
        RMID_SCRATCH_BYTES = SCRATCH_BYTES;
        RMID_CAMERAS = CAMERAS;
        RMID_CAMERA_COUNT = CAMERA_COUNT;
        RMID_CAMERAS_MAX = CAMERAS_MAX;
        RMID_UNIVERSE = data::universe::global::INSTANCE.rva;
        TABLE_RVA = data::vbi_table::global::INSTANCE.rva;
    }
    c_includes {
        "presentation/render/render_midstep/c_kept_phases.h";
        "presentation/render/render_midstep/c_kept_pins.h";
        "presentation/render/render_midstep/c_kept_main.h";
    }
}
