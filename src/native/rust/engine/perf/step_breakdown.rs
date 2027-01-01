//! Ultra-low-overhead coarse per-phase step timing telemetry (`NATIVE_GATE STEP_BREAKDOWN`).
//!
//! Accumulates raw QPC ticks at coarse tick/phase boundaries (~5 calls/tick, < 200 ns/tick total,
//! zero heap allocations, zero `QueryPerformanceFrequency` syscalls or divisions on the hot path)
//! and publishes a lock-free snapshot every `EMIT_EVERY` (200) ticks for `BACKGROUND` and
//! `gate.path_parallel_status('step')` (`[X4LAN] NATIVE_GATE STEP_BREAKDOWN ...` in `engine-output.log`).
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::{Row, os, patch};

/// Number of ticks per emitted `STEP_BREAKDOWN` summary window (matches periodic status cadence).
pub(crate) const EMIT_EVERY: u64 = 200;
/// Maximum formatted length of one `STEP_BREAKDOWN` log line.
const LINE_BYTES: usize = 320;
/// Number of tracked sub-phase buckets inside a step.
const PHASES: usize = 6;
/// Cached `X4MP_STEP_BREAKDOWN_FILE` switch (`0` unread, `1` off default, `2` write to crash note file).
static FILE_EMIT: AtomicU8 = AtomicU8::new(0);

/// Coarse phase buckets accumulated over each 200-tick window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Phase {
    /// `U::Component::BuildCache` / `bank_writer` passes.
    BuildCache = 0,
    /// Navigation / pathing pass (`PATH_PARALLEL` / `PATH_PASS`).
    Path = 1,
    /// `MoveWorker` / background stage simulation work.
    Move = 2,
    /// Render scope (`GameRender` / picture submission).
    Render = 3,
    /// Lua / UI update and presentation overhead.
    Ui = 4,
    /// Relay / lockstep wait and pacing hold time.
    Wait = 5,
}

/// Cached QPC frequency in ticks per second (`0` before first read).
static QPC_FREQ: AtomicU64 = AtomicU64::new(0);
/// QPC timestamp captured at the start of the active step (`0` when no step is open).
static STEP_START_QPC: AtomicU64 = AtomicU64::new(0);
/// The idle ticks inside the open period (`note_idle`).
static STEP_IDLE_QPC: AtomicU64 = AtomicU64::new(0);
/// Last tick ID handed to `begin_step`.
static LAST_TICK: AtomicU64 = AtomicU64::new(0);

/// Number of completed steps accumulated in the active 200-tick window.
static WIN_STEPS: AtomicU64 = AtomicU64::new(0);
/// Sum of total step QPC ticks in the active window.
static WIN_TOTAL_QPC: AtomicU64 = AtomicU64::new(0);
/// Maximum single-step QPC ticks observed in the active window.
static WIN_MAX_QPC: AtomicU64 = AtomicU64::new(0);
/// Per-phase accumulated QPC ticks in the active window.
static WIN_PHASE_QPC: [AtomicU64; PHASES] = [const { AtomicU64::new(0) }; PHASES];

/// QPC timestamp captured at the start of `Phase::Move` on `MoveWorker` (`0` when not open).
static MOVE_START_QPC: AtomicU64 = AtomicU64::new(0);
/// QPC timestamp captured at the start of `Phase::Ui` on `MoveWorker` (`0` when not open).
static UI_START_QPC: AtomicU64 = AtomicU64::new(0);

/// Last completed window snapshot for compact `BACKGROUND` / `STEP_BREAKDOWN` status rows.
static SNAP_TICK: AtomicU64 = AtomicU64::new(0);
/// Last completed window step count (`0` until the first 200-tick window completes).
static SNAP_STEPS: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean total microseconds per step.
static SNAP_TOTAL_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window peak step microseconds.
static SNAP_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `BuildCache` microseconds per step.
static SNAP_BCACHE_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `Path` (MoveWorker path+radar join) microseconds per step.
static SNAP_PATH_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `Move` (Universe Move + physics + director) microseconds per step.
static SNAP_MOVE_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `Render` (MoveWorker slot-10 render / fence) microseconds per step.
static SNAP_RENDER_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `Ui` (MoveWorker slot-6 UIController::Move) microseconds per step.
static SNAP_UI_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `Wait` (pre-step relay permit + pace hold) microseconds per step.
static SNAP_WAIT_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean residual `other` microseconds per step (`total - in_step_phases`).
static SNAP_OTHER_US: AtomicU64 = AtomicU64::new(0);

/// `patch::stops` when the last window closed.
static STOPS_SEEN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// In the last completed window: how often every thread was stopped to write X4's code, and what that took, as mean
/// microseconds per step. In a running game it is 0, or 1 in the windows where the threads' number settings are looked at
/// (`determinism/float/fp_env`, every 600 steps); more is somebody who tries to put a hook in again and again.
static SNAP_STOPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Summary of one completed `STEP_BREAKDOWN` window in microseconds per step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowSummary {
    /// Tick number at which this window closed.
    pub(crate) tick: u64,
    /// Number of steps included in the averages.
    pub(crate) steps: u64,
    /// Mean total step time in microseconds.
    pub(crate) total_us: u64,
    /// Peak single-step time in microseconds.
    pub(crate) max_us: u64,
    /// Mean `BuildCache` / `bank_writer` time in microseconds.
    pub(crate) bcache_us: u64,
    /// Mean pathing time in microseconds.
    pub(crate) path_us: u64,
    /// Mean move/background work time in microseconds.
    pub(crate) move_us: u64,
    /// Mean render time in microseconds.
    pub(crate) render_us: u64,
    /// Mean UI/Lua time in microseconds.
    pub(crate) ui_us: u64,
    /// Mean wait/pace time in microseconds.
    pub(crate) wait_us: u64,
    /// Residual unattributed time (`total_us - sum(phases)`) in microseconds.
    pub(crate) other_us: u64,
}

impl WindowSummary {
    /// Convert accumulated raw QPC ticks for `steps` ticks at QPC frequency `freq` into mean microseconds.
    pub(crate) fn from_qpc(
        tick: u64,
        steps: u64,
        total_qpc: u64,
        max_qpc: u64,
        phase_qpc: [u64; PHASES],
        freq: u64,
    ) -> Self {
        let denom = steps.max(1);
        let total_us = qpc_to_us(total_qpc, freq) / denom;
        let max_us = qpc_to_us(max_qpc, freq);
        let bcache_us = qpc_to_us(phase_qpc[Phase::BuildCache as usize], freq) / denom;
        let path_us = qpc_to_us(phase_qpc[Phase::Path as usize], freq) / denom;
        let move_us = qpc_to_us(phase_qpc[Phase::Move as usize], freq) / denom;
        let render_us = qpc_to_us(phase_qpc[Phase::Render as usize], freq) / denom;
        let ui_us = qpc_to_us(phase_qpc[Phase::Ui as usize], freq) / denom;
        let wait_us = qpc_to_us(phase_qpc[Phase::Wait as usize], freq) / denom;
        // `Wait` (`note_idle`) lies before the step, so `total_us` excludes `wait_us`.
        // Residual `other_us` therefore subtracts only the five in-step MoveWorker phases.
        let in_step = bcache_us
            .saturating_add(path_us)
            .saturating_add(move_us)
            .saturating_add(render_us)
            .saturating_add(ui_us);
        Self {
            tick,
            steps,
            total_us,
            max_us,
            bcache_us,
            path_us,
            move_us,
            render_us,
            ui_us,
            wait_us,
            other_us: total_us.saturating_sub(in_step),
        }
    }

    /// Format one `[X4LAN] NATIVE_GATE STEP_BREAKDOWN ...` line into `buf`, returning bytes written.
    pub(crate) fn format_line(&self, buf: &mut [u8]) -> usize {
        let mut row = Row::begin(buf);
        row.append_text("[X4LAN] NATIVE_GATE STEP_BREAKDOWN ");
        row.u64("tick", self.tick);
        row.u64("n", self.steps);
        row.u64("total_us", self.total_us);
        row.u64("max_us", self.max_us);
        row.u64("bcache_us", self.bcache_us);
        row.u64("path_us", self.path_us);
        row.u64("move_us", self.move_us);
        row.u64("render_us", self.render_us);
        row.u64("ui_us", self.ui_us);
        row.u64("wait_us", self.wait_us);
        row.u64("other_us", self.other_us);
        if let Some(on) = super::ab::window_half(self.tick.saturating_sub(1)) {
            row.u64("ab", u64::from(on));
        }
        row.append_text("\r\n");
        let len = row.len();
        if row.fits() && len < buf.len() { len } else { 0 }
    }
}

/// Return the cached QPC frequency in ticks per second (queries Windows once).
#[inline]
pub(crate) fn qpc_freq() -> u64 {
    let f = QPC_FREQ.load(Relaxed);
    if f != 0 {
        return f;
    }
    let measured = u64::try_from(os::performance_frequency()).unwrap_or(10_000_000).max(1);
    QPC_FREQ.store(measured, Relaxed);
    measured
}

/// Convert raw QPC ticks into microseconds using `freq` ticks/sec.
#[inline]
pub(crate) fn qpc_to_us(ticks: u64, freq: u64) -> u64 {
    ((u128::from(ticks) * 1_000_000) / u128::from(freq.max(1))) as u64
}

/// Convert raw QPC ticks into nanoseconds using `freq` ticks/sec.
#[inline]
pub(crate) fn qpc_to_ns(ticks: u64, freq: u64) -> u64 {
    ((u128::from(ticks) * 1_000_000_000) / u128::from(freq.max(1))) as u64
}

/// Convert microseconds into raw QPC ticks using the cached frequency.
#[inline]
fn us_to_qpc(us: u64) -> u64 {
    ((u128::from(us) * u128::from(qpc_freq())) / 1_000_000) as u64
}

/// Record elapsed QPC ticks into a specific coarse step phase (single relaxed atomic add).
#[inline]
pub(crate) fn record_phase_qpc(phase: Phase, ticks: u64) {
    if ticks != 0 {
        WIN_PHASE_QPC[phase as usize].fetch_add(ticks, Relaxed);
    }
}

/// Record elapsed microseconds into a specific coarse step phase (for callers that already have `us`).
#[allow(dead_code)]
#[inline]
pub(crate) fn record_phase_us(phase: Phase, us: u64) {
    if us != 0 {
        record_phase_qpc(phase, us_to_qpc(us));
    }
}

/// Record elapsed `BuildCache` / `bank_writer` QPC ticks directly without an extra QPC read.
#[inline]
pub(crate) fn record_bcache_qpc(ticks: u64) {
    record_phase_qpc(Phase::BuildCache, ticks);
}

/// A picture took `ticks` (MoveWorker, or the step's thread beside it).
#[inline]
pub(crate) fn record_picture(ticks: u64) {
    record_phase_qpc(Phase::Render, ticks);
    super::step_parts::drawn(ticks);
}

/// Mark the start of `Phase::Move` on `MoveWorker` using an already-read QPC timestamp (`0` extra QPC reads).
#[inline]
pub(crate) fn begin_move_at(start_qpc: u64) {
    if start_qpc != 0 {
        MOVE_START_QPC.store(start_qpc, Relaxed);
    }
}

/// Close `Phase::Move` at `end_qpc` if open (atomically clears so repeated end hooks never double-count).
#[inline]
pub(crate) fn end_move_at(end_qpc: u64) {
    let start = MOVE_START_QPC.swap(0, Relaxed);
    if start != 0 && end_qpc >= start {
        record_phase_qpc(Phase::Move, end_qpc.wrapping_sub(start));
    }
}

/// Close `Phase::Move` at the current QPC timestamp if open (single QPC read only when open).
#[inline]
pub(crate) fn end_move() {
    if MOVE_START_QPC.load(Relaxed) != 0 {
        end_move_at(os::performance_counter() as u64);
        super::step_parts::moved();
    }
}

/// Mark the start of `Phase::Ui` on `MoveWorker` (outermost slot-6 UI Move entry).
#[inline]
pub(crate) fn begin_ui() {
    let now = os::performance_counter() as u64;
    let _ = UI_START_QPC.compare_exchange(0, now, Relaxed, Relaxed);
}

/// Close `Phase::Ui` on `MoveWorker` (outermost slot-6 UI Move exit).
#[inline]
pub(crate) fn end_ui() {
    let start = UI_START_QPC.swap(0, Relaxed);
    if start != 0 {
        let now = os::performance_counter() as u64;
        if now >= start {
            record_phase_qpc(Phase::Ui, now.wrapping_sub(start));
        }
    }
}

/// The idle time before the step about to begin (permit wait, pace hold, in-between picture), from the load report's
/// note (`core/tick_rate`): it lies in the period that `begin_step` closes next, so it is taken out of `total_us`.
pub(crate) fn note_idle(us: u64) {
    super::step_gap::begun(us);
    super::step_parts::held(us);
    let ticks = us_to_qpc(us);
    STEP_IDLE_QPC.store(ticks, Relaxed);
    record_phase_qpc(Phase::Wait, ticks);
}

/// The last steps: which one it was, and how long it took without its idle time, in counts.
static LENGTHS: [(AtomicU64, AtomicU64); 8] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 8];

/// The step `tick` took `ticks` counts.
fn note_length(tick: u64, ticks: u64) {
    let (own, length) = &LENGTHS[tick as usize % LENGTHS.len()];
    length.store(ticks, Relaxed);
    own.store(tick, Relaxed);
}

/// How long the step `tick` took without its idle time, in microseconds; None: it is not over, or long ago.
pub(crate) fn length_of(tick: u64) -> Option<u64> {
    let (own, length) = &LENGTHS[tick as usize % LENGTHS.len()];
    (own.load(Relaxed) == tick).then(|| qpc_to_us(length.load(Relaxed), qpc_freq()))
}

/// Close the currently open step `tick` at `now_qpc`, updating window totals and peak.
fn close_step(tick: u64, now_qpc: u64) {
    let start = STEP_START_QPC.swap(0, Relaxed);
    if start == 0 || now_qpc < start {
        return;
    }
    let elapsed = now_qpc.wrapping_sub(start).saturating_sub(STEP_IDLE_QPC.swap(0, Relaxed));
    note_length(tick, elapsed);
    WIN_TOTAL_QPC.fetch_add(elapsed, Relaxed);
    WIN_MAX_QPC.fetch_max(elapsed, Relaxed);
    WIN_STEPS.fetch_add(1, Relaxed);
}

/// True only when opt-in `X4MP_STEP_BREAKDOWN_FILE=1` requests synchronous crash-note file mirroring.
fn file_emit_enabled() -> bool {
    let cached = FILE_EMIT.load(Relaxed);
    if cached != 0 {
        return cached == 2;
    }
    let mut buf = [0u8; 4];
    let n = crate::perf::switches::setting(c"X4MP_STEP_BREAKDOWN_FILE", &mut buf);
    let val = if n == 1 && buf[0] == b'1' { 2 } else { 1 };
    FILE_EMIT.store(val, Relaxed);
    val == 2
}

/// Frame-thread step-begin boundary (called from `perf::step_begin` on every live tick).
///
/// Closes the previous step's period (its idle time taken out), opens the new one,
/// and every `EMIT_EVERY` ticks flushes the completed window to the shared log and status snapshot.
pub(crate) fn begin_step(tick: u64) {
    if tick == 0 {
        return;
    }
    let now = os::performance_counter() as u64;
    let prev = LAST_TICK.swap(tick, Relaxed);
    if prev != 0 {
        close_step(prev, now);
    }
    if prev != 0 && tick.is_multiple_of(EMIT_EVERY) {
        flush_window(tick);
    }
    STEP_START_QPC.store(now, Relaxed);
    super::step_parts::step_begins();
}

/// Drain the active window counters, update the compact status snapshot, and log one `STEP_BREAKDOWN` line.
fn flush_window(tick: u64) {
    let steps = WIN_STEPS.swap(0, Relaxed);
    let total_qpc = WIN_TOTAL_QPC.swap(0, Relaxed);
    let max_qpc = WIN_MAX_QPC.swap(0, Relaxed);
    let mut phase_qpc = [0u64; PHASES];
    for (dst, slot) in phase_qpc.iter_mut().zip(WIN_PHASE_QPC.iter()) {
        *dst = slot.swap(0, Relaxed);
    }
    if steps == 0 {
        return;
    }
    note_stops(patch::stops(), steps);
    let summary = WindowSummary::from_qpc(tick, steps, total_qpc, max_qpc, phase_qpc, qpc_freq());
    SNAP_TICK.store(summary.tick, Relaxed);
    SNAP_STEPS.store(summary.steps, Relaxed);
    SNAP_TOTAL_US.store(summary.total_us, Relaxed);
    SNAP_MAX_US.store(summary.max_us, Relaxed);
    SNAP_BCACHE_US.store(summary.bcache_us, Relaxed);
    SNAP_PATH_US.store(summary.path_us, Relaxed);
    SNAP_MOVE_US.store(summary.move_us, Relaxed);
    SNAP_RENDER_US.store(summary.render_us, Relaxed);
    SNAP_UI_US.store(summary.ui_us, Relaxed);
    SNAP_WAIT_US.store(summary.wait_us, Relaxed);
    SNAP_OTHER_US.store(summary.other_us, Relaxed);
    super::step_parts::window_over(steps, summary.other_us);
    if file_emit_enabled() {
        let mut buf = [0u8; LINE_BYTES];
        let len = summary.format_line(&mut buf);
        if len != 0 {
            crate::diagnostics::crash_note::note_aside::write(&buf[..len]);
        }
    }
}

/// `now`: `patch::stops` at the end of a window of `steps` steps (`SNAP_STOPS`).
fn note_stops(now: [u64; 2], steps: u64) {
    let [count, ns] = [0, 1].map(|i| now[i].saturating_sub(STOPS_SEEN[i].swap(now[i], Relaxed)));
    SNAP_STOPS[0].store(count, Relaxed);
    SNAP_STOPS[1].store(ns / 1000 / steps.max(1), Relaxed);
}

/// Full `sb_*` summary fields for `perf/rows.rs` (emits 0 bytes before the first 200-tick window).
pub(crate) fn fields(row: &mut Row<'_>) {
    let steps = SNAP_STEPS.load(Relaxed);
    if steps == 0 {
        return;
    }
    row.u64("sb_tick", SNAP_TICK.load(Relaxed));
    row.u64("sb_n", steps);
    row.u64("sb_tot_us", SNAP_TOTAL_US.load(Relaxed));
    row.u64("sb_max_us", SNAP_MAX_US.load(Relaxed));
    row.u64("sb_bc_us", SNAP_BCACHE_US.load(Relaxed));
    row.u64("sb_path_us", SNAP_PATH_US.load(Relaxed));
    row.u64("sb_move_us", SNAP_MOVE_US.load(Relaxed));
    row.u64("sb_ren_us", SNAP_RENDER_US.load(Relaxed));
    row.u64("sb_ui_us", SNAP_UI_US.load(Relaxed));
    row.u64("sb_wait_us", SNAP_WAIT_US.load(Relaxed));
    row.u64("sb_oth_us", SNAP_OTHER_US.load(Relaxed));
    if let Some(on) = super::ab::window_half(SNAP_TICK.load(Relaxed).saturating_sub(1)) {
        row.u64("sb_ab", u64::from(on));
    }
}

/// Dedicated `STEP_BREAKDOWN` status row payload for `gate.path_parallel_status('step')` (0 bytes until first window).
pub(crate) fn status_fields(row: &mut Row<'_>) {
    let steps = SNAP_STEPS.load(Relaxed);
    if steps == 0 {
        return;
    }
    row.u64("tick", SNAP_TICK.load(Relaxed));
    row.u64("n", steps);
    row.u64("total_us", SNAP_TOTAL_US.load(Relaxed));
    row.u64("max_us", SNAP_MAX_US.load(Relaxed));
    row.u64("bcache_us", SNAP_BCACHE_US.load(Relaxed));
    row.u64("path_us", SNAP_PATH_US.load(Relaxed));
    row.u64("move_us", SNAP_MOVE_US.load(Relaxed));
    row.u64("render_us", SNAP_RENDER_US.load(Relaxed));
    row.u64("ui_us", SNAP_UI_US.load(Relaxed));
    row.u64("wait_us", SNAP_WAIT_US.load(Relaxed));
    row.u64("other_us", SNAP_OTHER_US.load(Relaxed));
    row.u64("stops", SNAP_STOPS[0].load(Relaxed));
    row.u64("stops_us", SNAP_STOPS[1].load(Relaxed));
    super::step_parts::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify QPC tick conversions for standard 10 MHz Windows QPC clock.
    #[test]
    fn qpc_conversion_is_exact_at_10mhz() {
        let freq = 10_000_000u64;
        assert_eq!(qpc_to_us(10, freq), 1);
        assert_eq!(qpc_to_us(166_660, freq), 16_666);
        assert_eq!(qpc_to_ns(10, freq), 1_000);
        assert_eq!(qpc_to_ns(123_456_789, freq), 12_345_678_900);
    }

    /// How long a step took is known for the last few alone.
    #[test]
    fn the_last_steps_lengths_are_kept() {
        let kept = LENGTHS.len() as u64;
        (1_000..1_000 + kept).for_each(|tick| note_length(tick, qpc_freq() * (tick - 999)));
        assert_eq!(length_of(1_000), Some(1_000_000));
        note_length(1_000 + kept, qpc_freq());
        assert_eq!([1_000, 1_001, 1_000 + kept].map(length_of), [None, Some(2_000_000), Some(1_000_000)]);
    }

    /// Verify `WindowSummary` averages phases, computes residual `other_us`, and formats a clean log line.
    #[test]
    fn window_summary_averages_and_formats_step_breakdown_line() {
        let freq = 10_000_000u64; // 10 ticks per microsecond
        let steps = 200u64;
        // 16_000 us/step total = 160_000 ticks/step * 200 = 32_000_000 ticks
        let total_qpc = 160_000 * steps;
        let max_qpc = 240_000; // 24_000 us peak
        let mut phases = [0u64; PHASES];
        phases[Phase::BuildCache as usize] = 11_000 * steps; // 1100 us
        phases[Phase::Path as usize] = 12_000 * steps; // 1200 us
        phases[Phase::Move as usize] = 44_000 * steps; // 4400 us
        phases[Phase::Render as usize] = 25_000 * steps; // 2500 us
        phases[Phase::Ui as usize] = 8_000 * steps; // 800 us
        phases[Phase::Wait as usize] = 5_000 * steps; // 500 us
        let summary = WindowSummary::from_qpc(400, steps, total_qpc, max_qpc, phases, freq);
        assert_eq!(summary.tick, 400);
        assert_eq!(summary.steps, 200);
        assert_eq!(summary.total_us, 16_000);
        assert_eq!(summary.max_us, 24_000);
        assert_eq!(summary.bcache_us, 1_100);
        assert_eq!(summary.path_us, 1_200);
        assert_eq!(summary.move_us, 4_400);
        assert_eq!(summary.render_us, 2_500);
        assert_eq!(summary.ui_us, 800);
        assert_eq!(summary.wait_us, 500);
        // 16_000 - (1100+1200+4400+2500+800) = 16_000 - 10_000 = 6_000 (wait_us is pre-step, not subtracted)
        assert_eq!(summary.other_us, 6_000);

        let mut buf = [0u8; LINE_BYTES];
        let len = summary.format_line(&mut buf);
        assert!(len > 0 && len < LINE_BYTES);
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert_eq!(
            text,
            "[X4LAN] NATIVE_GATE STEP_BREAKDOWN tick=400 n=200 total_us=16000 max_us=24000 bcache_us=1100 path_us=1200 move_us=4400 render_us=2500 ui_us=800 wait_us=500 other_us=6000\r\n"
        );
    }

    /// Verify `begin_move_at`/`end_move_at` close exactly once without double counting and snapshot emits all 11 fields.
    #[test]
    fn move_timer_is_once_per_step_and_snapshot_emits_all_phases() {
        MOVE_START_QPC.store(0, Relaxed);
        WIN_PHASE_QPC[Phase::Move as usize].store(0, Relaxed);
        begin_move_at(1000);
        end_move_at(4500);
        end_move_at(9000); // second close is a no-op
        assert_eq!(WIN_PHASE_QPC[Phase::Move as usize].swap(0, Relaxed), 3500);

        SNAP_TICK.store(600, Relaxed);
        SNAP_STEPS.store(200, Relaxed);
        SNAP_TOTAL_US.store(15_000, Relaxed);
        SNAP_MAX_US.store(22_000, Relaxed);
        SNAP_BCACHE_US.store(950, Relaxed);
        SNAP_PATH_US.store(2_100, Relaxed);
        SNAP_MOVE_US.store(6_200, Relaxed);
        SNAP_RENDER_US.store(450, Relaxed);
        SNAP_UI_US.store(3_200, Relaxed);
        SNAP_WAIT_US.store(1_400, Relaxed);
        SNAP_OTHER_US.store(2_100, Relaxed);
        let before = STOPS_SEEN.each_ref().map(|own| own.load(Relaxed));
        note_stops([before[0] + 200, before[1] + 840_000_000], 200); // a try in every step, 4.2 ms each

        let mut bg = [0u8; 256];
        let mut bg_row = Row::begin(&mut bg);
        fields(&mut bg_row);
        assert!(bg_row.fits());
        let bg_len = bg_row.finish();
        let bg_text = core::str::from_utf8(&bg[..bg_len]).expect("utf8");
        assert_eq!(
            bg_text,
            "sb_tick=600 sb_n=200 sb_tot_us=15000 sb_max_us=22000 sb_bc_us=950 sb_path_us=2100 sb_move_us=6200 sb_ren_us=450 sb_ui_us=3200 sb_wait_us=1400 sb_oth_us=2100"
        );

        let mut step = [0u8; 512];
        let mut step_row = Row::begin(&mut step);
        status_fields(&mut step_row);
        assert!(step_row.fits());
        let step_len = step_row.finish();
        let step_text = core::str::from_utf8(&step[..step_len]).expect("utf8");
        assert_eq!(
            step_text,
            "tick=600 n=200 total_us=15000 max_us=22000 bcache_us=950 path_us=2100 move_us=6200 render_us=450 ui_us=3200 wait_us=1400 other_us=2100 stops=200 stops_us=4200 \
             head_us=0 phys_us=0 anim_us=0 tail_us=0 back_us=0 rest_us=0 mwait_us=0 own_us=0 xmenu_us=0 extra_us=0"
        );
        note_stops([before[0] + 200, before[1] + 840_000_000], 200);
        assert_eq!(SNAP_STOPS.each_ref().map(|own| own.load(Relaxed)), [0, 0], "none since");
        SNAP_STEPS.store(0, Relaxed);
    }

    /// Microbenchmark: coarse phase accumulation across 10,000 simulated steps stays well under 200 ns/tick.
    #[test]
    fn phase_recording_overhead_under_budget() {
        let start = os::now_ns();
        for i in 1..=10_000u64 {
            let base = i * 1000;
            begin_move_at(base);
            end_move_at(base + 400);
            record_phase_qpc(Phase::Path, 200);
            record_bcache_qpc(100);
            record_phase_qpc(Phase::Render, 50);
            record_phase_qpc(Phase::Ui, 150);
        }
        let elapsed_ns = os::now_ns().saturating_sub(start);
        for slot in &WIN_PHASE_QPC {
            slot.store(0, Relaxed);
        }
        let ns_per_tick = elapsed_ns / 10_000;
        assert!(ns_per_tick < 200, "phase recording took {ns_per_tick} ns/tick (>= 200 ns budget)");
    }

    /// Verify residual `other_us` saturates at 0 when overlapping phases exceed `total_us`.
    #[test]
    fn window_summary_saturates_other_us_on_overlap() {
        let freq = 10_000_000u64;
        let mut phases = [0u64; PHASES];
        phases[Phase::BuildCache as usize] = 200_000;
        let summary = WindowSummary::from_qpc(200, 1, 100_000, 100_000, phases, freq);
        assert_eq!(summary.other_us, 0);
    }
}
