//! Ultra-low-overhead coarse per-phase step timing telemetry (`NATIVE_GATE STEP_BREAKDOWN`).
//!
//! Accumulates raw QPC ticks at coarse tick/phase boundaries (~5 calls/tick, < 200 ns/tick total,
//! zero heap allocations, zero `QueryPerformanceFrequency` syscalls or divisions on the hot path)
//! and emits one compact `[X4LAN] NATIVE_GATE STEP_BREAKDOWN ...` line every `EMIT_EVERY` (200)
//! ticks matching the existing periodic status cadence.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

/// Number of ticks per emitted `STEP_BREAKDOWN` summary window (matches periodic status cadence).
pub(crate) const EMIT_EVERY: u64 = 200;
/// Maximum formatted length of one `STEP_BREAKDOWN` log line.
const LINE_BYTES: usize = 320;
/// Number of tracked sub-phase buckets inside a step.
const PHASES: usize = 6;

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
/// Whether `end_step` explicitly closed the previous step (so `begin_step` doesn't double-count).
static STEP_CLOSED: AtomicU64 = AtomicU64::new(0);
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

/// Last completed window snapshot for compact `BACKGROUND` / `PERF_W2` status rows.
static SNAP_TICK: AtomicU64 = AtomicU64::new(0);
/// Last completed window step count (`0` until the first 200-tick window completes).
static SNAP_STEPS: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean total microseconds per step.
static SNAP_TOTAL_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window peak step microseconds.
static SNAP_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean `BuildCache` microseconds per step.
static SNAP_BCACHE_US: AtomicU64 = AtomicU64::new(0);
/// Last completed window mean residual `other` microseconds per step.
static SNAP_OTHER_US: AtomicU64 = AtomicU64::new(0);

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
        let known = bcache_us
            .saturating_add(path_us)
            .saturating_add(move_us)
            .saturating_add(render_us)
            .saturating_add(ui_us)
            .saturating_add(wait_us);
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
            other_us: total_us.saturating_sub(known),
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

/// Close the currently open step at `now_qpc`, updating window totals and peak.
fn close_step(now_qpc: u64) {
    let start = STEP_START_QPC.swap(0, Relaxed);
    if start == 0 || now_qpc < start {
        return;
    }
    let elapsed = now_qpc.wrapping_sub(start);
    WIN_TOTAL_QPC.fetch_add(elapsed, Relaxed);
    WIN_MAX_QPC.fetch_max(elapsed, Relaxed);
    WIN_STEPS.fetch_add(1, Relaxed);
}

/// Optional explicit step-end hook (call immediately after `FrameTick` returns to exclude idle wait).
#[allow(dead_code)]
#[inline]
pub(crate) fn end_step() {
    let now = os::performance_counter() as u64;
    close_step(now);
    STEP_CLOSED.store(1, Relaxed);
}

/// Frame-thread step-begin boundary (called from `perf::step_begin` on every live tick).
///
/// Closes the previous step if `end_step` was not called explicitly, opens the new step timer,
/// and every `EMIT_EVERY` ticks flushes the completed window to the shared log and status snapshot.
pub(crate) fn begin_step(tick: u64) {
    if tick == 0 {
        return;
    }
    let now = os::performance_counter() as u64;
    let prev = LAST_TICK.swap(tick, Relaxed);
    let was_closed = STEP_CLOSED.swap(0, Relaxed) != 0;
    if prev != 0 && !was_closed {
        close_step(now);
    }
    if prev != 0 && tick % EMIT_EVERY == 0 {
        flush_window(tick);
    }
    STEP_START_QPC.store(now, Relaxed);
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
    let summary = WindowSummary::from_qpc(tick, steps, total_qpc, max_qpc, phase_qpc, qpc_freq());
    SNAP_TICK.store(summary.tick, Relaxed);
    SNAP_STEPS.store(summary.steps, Relaxed);
    SNAP_TOTAL_US.store(summary.total_us, Relaxed);
    SNAP_MAX_US.store(summary.max_us, Relaxed);
    SNAP_BCACHE_US.store(summary.bcache_us, Relaxed);
    SNAP_OTHER_US.store(summary.other_us, Relaxed);
    let mut buf = [0u8; LINE_BYTES];
    let len = summary.format_line(&mut buf);
    if len != 0 {
        crate::diagnostics::crash_note::note_write::write(&buf[..len]);
    }
}

/// Compact `sb_*` summary fields for `perf/rows.rs` (emits 0 bytes before the first 200-tick window).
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
    row.u64("sb_oth_us", SNAP_OTHER_US.load(Relaxed));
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
        // 16_000 - (1100+1200+4400+2500+800+500) = 16_000 - 10_500 = 5_500
        assert_eq!(summary.other_us, 5_500);

        let mut buf = [0u8; LINE_BYTES];
        let len = summary.format_line(&mut buf);
        assert!(len > 0 && len < LINE_BYTES);
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert_eq!(
            text,
            "[X4LAN] NATIVE_GATE STEP_BREAKDOWN tick=400 n=200 total_us=16000 max_us=24000 bcache_us=1100 path_us=1200 move_us=4400 render_us=2500 ui_us=800 wait_us=500 other_us=5500\r\n"
        );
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
