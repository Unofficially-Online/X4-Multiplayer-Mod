//! Stages 2a and 2b. Compare the end of the outer UI Move with the probe's onUpdate, or dispatch
//! its admitted step there on the same frame thread. Nested Moves never open another window.
//! `modules.txt` builds the UI replay from C: its uirep_ui_move (ui_replay/calls.h) makes the same calls as this
//! module's `move_body`, through the `x4step_*` functions at the end.
mod callback;

use core::sync::atomic::Ordering::Relaxed;

use x4::c::lua_State;
use x4::lua::Lua;
use x4::{AtomicU32, AtomicU64, Row, gate, guard};

use crate::presentation::ui::ui_frames::c_api::extra_read;

/// The request from the probe, off until its first onUpdate in the loaded game.
static MODE: AtomicU32 = AtomicU32::new(0);
/// One admitted tick for the outer Move, zero outside it.
static WINDOW: AtomicU64 = AtomicU64::new(0);
/// How many onUpdate calls asked to drive the current step.
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Completed windows compared.
static CHECKS: AtomicU64 = AtomicU64::new(0);
/// Windows without exactly one matching onUpdate.
static MISMATCH: AtomicU64 = AtomicU64::new(0);
/// Last completed candidate tick. Repeated Moves are not new admissions.
static LAST: AtomicU64 = AtomicU64::new(0);
/// One request accepted inside this Move. Cleared before invoking any Lua.
static PENDING: AtomicU32 = AtomicU32::new(0);
/// Successful late dispatches.
static RUNS: AtomicU64 = AtomicU64::new(0);
/// Requests left with the original onUpdate because a safe callback was unavailable.
static FALLBACK: AtomicU64 = AtomicU64::new(0);
/// Optional stage 3b cap, in UI Moves per second. Never applies to an extra pass.
static HZ: AtomicU32 = AtomicU32::new(0);
/// The last full Move that supplied a callback (or a matching observation).
static FULL_TICK: AtomicU64 = AtomicU64::new(0);
/// Start of that Move on the presentation clock, in microseconds.
static FULL_AT: AtomicU64 = AtomicU64::new(0);
/// Start of the current Move.
static START: AtomicU64 = AtomicU64::new(0);
/// The tick whose step ran by itself ahead of the UI move (`step_first`): its onUpdate must not run it again.
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// Opportunities to keep the previous UI.
static DUE: AtomicU64 = AtomicU64::new(0);
/// Full UI Moves saved.
static SKIPPED: AtomicU64 = AtomicU64::new(0);

/// Live bound UI `lua_State *` when the hold and sentinel are valid, else `None`.
pub(crate) fn live_state() -> Option<*mut lua_State> {
    callback::live_state()
}

/// The replay owns the lifetime. A reload with the switch off must see no stale request.
pub(super) fn reset() {
    callback::clear();
    SEEN.store(0, Relaxed);
    START.store(0, Relaxed);
    PENDING.store(0, Relaxed);
    RUNS.store(0, Relaxed);
    FALLBACK.store(0, Relaxed);
    HZ.store(0, Relaxed);
    FULL_TICK.store(0, Relaxed);
    FULL_AT.store(0, Relaxed);
    DUE.store(0, Relaxed);
    SKIPPED.store(0, Relaxed);
    MODE.store(0, Relaxed);
    WINDOW.store(0, Relaxed);
    LAST.store(0, Relaxed);
    AHEAD.store(0, Relaxed);
    CHECKS.store(0, Relaxed);
    MISMATCH.store(0, Relaxed);
}

/// Only the owner thread in an admitted step can be a driver. The extra menu pass never is.
fn eligible() -> bool {
    gate::on_frame_thread() && gate::active() && !gate::loading() && gate::tick() != 0 && extra_read() == 0
}

/// Open one comparison window per new step. Boot, recovery and repeated Moves keep onUpdate.
pub(super) fn begin() -> bool {
    if MODE.load(Relaxed) == 0 || !eligible() || LAST.load(Relaxed) == gate::tick() {
        return false;
    }
    WINDOW.store(gate::tick(), Relaxed);
    SEEN.store(0, Relaxed);
    true
}

/// A retained callback can stand in for just one adjacent Move. Clock reversal and gaps run in full.
fn due(tick: u64, full: u64, now: u64, at: u64, hz: u32) -> bool {
    (1..=120).contains(&hz)
        && full != 0
        && full.checked_add(1) == Some(tick)
        && at != 0
        && now >= at
        && now - at < 1_000_000 / u64::from(hz)
}

// Test the production decision directly from the gate's C fixture.
x4::c_api_function! {
    [] x4step cap_due(tick: u64, full: u64, now: u64, at: u64, hz: u32) -> i32 =
        i32::from(due(tick, full, now, at, hz))
}

/// Stage 3b. The previous callback is live and the next admission already owns a dispatch window.
/// In shadow mode advance the hypothetical clock but leave every Move and report with X4.
pub(super) fn skip_move() -> bool {
    let hz = HZ.load(Relaxed);
    if hz == 0 {
        return false;
    }
    let now = x4::os::now_ns() / 1000;
    START.store(now, Relaxed);
    if !due(gate::tick(), FULL_TICK.load(Relaxed), now, FULL_AT.load(Relaxed), hz) {
        return false;
    }
    DUE.fetch_add(1, Relaxed);
    if !crate::perf::ab::on(crate::perf::ab::Change::Ui) {
        return false; // X4MP_AB's half without the cap
    }
    if MODE.load(Relaxed) == 1 {
        FULL_TICK.store(0, Relaxed);
        START.store(0, Relaxed);
        return false;
    }
    if !callback::available() {
        return false;
    }
    PENDING.store(1, Relaxed);
    SKIPPED.fetch_add(1, Relaxed);
    true
}

/// The probe's step by itself, before X4's UI move (`perf::pipe_hud`); the move's own onUpdate is then answered as
/// deferred, whichever thread runs it. False: no window or no kept callback (the first moves, a reload): X4's order.
pub(super) fn step_first() -> bool {
    if MODE.load(Relaxed) != 2 || !callback::available() || !begin() {
        return false;
    }
    AHEAD.store(gate::tick(), Relaxed);
    PENDING.store(1, Relaxed);
    guard::finally(|| finish(true), cancel);
    true
}

/// At Move's return, the candidate dispatch point. The shadow never calls Lua a second time.
pub(super) fn finish(skipped: bool) {
    let tick = WINDOW.swap(0, Relaxed);
    if tick == 0 {
        return;
    }
    LAST.store(tick, Relaxed);
    CHECKS.fetch_add(1, Relaxed);
    let seen = SEEN.load(Relaxed);
    if seen != u32::from(!skipped) || tick != gate::tick() {
        MISMATCH.fetch_add(1, Relaxed);
    }
    let pending = PENDING.swap(0, Relaxed) != 0;
    if !skipped && seen == 1 && (pending || MODE.load(Relaxed) == 1) {
        FULL_TICK.store(tick, Relaxed);
        FULL_AT.store(START.load(Relaxed), Relaxed);
    }
    if pending {
        if tick == gate::tick() && eligible() && callback::run() {
            RUNS.fetch_add(1, Relaxed);
        } else {
            // Lua might already have changed state. Never try to replay a failed callback.
            super::passes_run::async_fail(x4::CText::of(c"step_driver_call"));
        }
    }
}

/// An exception leaving Move cannot leave an admission open.
pub(super) fn cancel() {
    WINDOW.store(0, Relaxed);
    if PENDING.swap(0, Relaxed) != 0 {
        super::passes_run::async_fail(x4::CText::of(c"step_driver_interrupted"));
    }
}

/// gate.step_driver(mode, step, cap). Return one only for an accepted dispatch in this very Move, or when the step ran
/// ahead of it. gate.step_driver(-1): whether `X4MP_PIPE_HUD` needs the step apart from X4's UI move.
fn request(state: *mut lua_State) -> i32 {
    let mut lua = Lua::from_c(state.cast());
    let mode = lua.number(1);
    if mode == -1.0 {
        lua.push_flag(crate::perf::pipe_hud::requested());
        return 1;
    }
    if mode == 2.0 && gate::tick() != 0 && AHEAD.load(Relaxed) == gate::tick() {
        lua.push_flag(true);
        return 1;
    }
    let mut deferred = false;
    if (mode == 1.0 || mode == 2.0) && eligible() {
        MODE.store(if mode == 1.0 { 1 } else { 2 }, Relaxed);
        let cap = lua.number(3);
        let hz = x4::float::to_u32_c(cap);
        if hz <= 120 && f64::from(hz) == cap {
            HZ.store(hz, Relaxed);
        } else {
            HZ.store(0, Relaxed);
        }
        if WINDOW.load(Relaxed) == gate::tick() {
            SEEN.fetch_add(1, Relaxed);
            if mode == 2.0 {
                if PENDING.load(Relaxed) != 0 || callback::bind(state) {
                    PENDING.store(1, Relaxed);
                    deferred = true;
                } else {
                    FALLBACK.fetch_add(1, Relaxed);
                }
            }
        }
    }
    lua.push_flag(deferred);
    1
}

x4::c_api_function! {
    [] x4step lua_step_driver(state: *mut lua_State) -> i32 = request(state)
}

/// Cumulative comparison counters on UI_REPLAY_STATUS.
pub(super) fn status(row: &mut Row<'_>) {
    if MODE.load(Relaxed) != 0 {
        row.uint("driver_mode", MODE.load(Relaxed));
        row.u64("driver_checks", CHECKS.load(Relaxed));
        row.u64("driver_mismatch", MISMATCH.load(Relaxed));
        row.u64("driver_runs", RUNS.load(Relaxed));
        row.u64("driver_fallback", FALLBACK.load(Relaxed));
        if HZ.load(Relaxed) != 0 {
            row.uint("ui_cap_hz", HZ.load(Relaxed));
            row.u64("ui_cap_due", DUE.load(Relaxed));
            row.u64("ui_cap_skipped", SKIPPED.load(Relaxed));
        }
    }
}

// The live C hook's calls (uirep_ui_move, uirep_uninstall, uirep_restore, uirep_status).
x4::c_api_function! { [] x4step move_begin() -> i32 = i32::from(begin()) }
x4::c_api_function! { [] x4step move_skip() -> i32 = i32::from(skip_move()) }
x4::c_api_function! { [] x4step move_finish(skipped: i32) = finish(skipped != 0) }
x4::c_api_function! { [] x4step move_cancel() = cancel() }
x4::c_api_function! { [] x4step move_reset() = reset() }
// 0 the driver's mode, 1 checks, 2 mismatches, 3 runs, 4 fallbacks, 5 the cap in Hz, 6 due, 7 skipped.
x4::c_api_function! {
    [] x4step count(which: i32) -> u64 = match which {
        0 => u64::from(MODE.load(Relaxed)),
        1 => CHECKS.load(Relaxed),
        2 => MISMATCH.load(Relaxed),
        3 => RUNS.load(Relaxed),
        4 => FALLBACK.load(Relaxed),
        5 => u64::from(HZ.load(Relaxed)),
        6 => DUE.load(Relaxed),
        7 => SKIPPED.load(Relaxed),
        _ => 0,
    }
}
