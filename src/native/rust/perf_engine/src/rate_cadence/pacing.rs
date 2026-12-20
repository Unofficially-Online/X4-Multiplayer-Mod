//! Phase 6a lockstep pacing primitives: 60 Hz sustainable tick-rate calculation with hysteresis,
//! RTT-decoupled input delay `k`, and game-time-second cadences invariant to tick rate.

/// Default lower bound for dynamic tick pacing (Hz).
pub const DEFAULT_MIN_HZ: u32 = 15;
/// Default 60 Hz ceiling for dynamic tick pacing (Hz).
pub const DEFAULT_MAX_HZ: u32 = 60;
/// Full 60 Hz step wall-clock budget in microseconds (`1_000_000 / 60`).
pub const STEP_BUDGET_60HZ_US: u64 = 16_666;
/// Usable budget percentage for steady-state target rate selection (12% safety headroom).
pub const TARGET_HEADROOM_PCT: u64 = 88;
/// Hysteresis upper-load percentage above which `apply_hysteresis` steps down.
pub const DOWN_THRESHOLD_PCT: u64 = 92;
/// Hysteresis lower-load percentage at or below which `apply_hysteresis` allows stepping up.
pub const UP_THRESHOLD_PCT: u64 = 84;
/// Discrete rate ladder quantum (Hz) preventing single-Hz thrashing.
pub const HZ_LADDER_STEP: u32 = 5;
/// Consecutive calm windows required by `RatePacer` before stepping up.
pub const UP_CONFIRM_WINDOWS: u32 = 3;
/// Opt-in 60 Hz cadence headroom ladder rungs (Hz).
pub const LADDER_60HZ: [u32; 7] = [20, 25, 30, 40, 45, 50, 60];
/// Default maximum lookahead window `k` at or below `KMAX_SCALE_AFTER_HZ`.
pub const KMAX_BASE: u32 = 8;
/// Expanded maximum lookahead window `k` in 60 Hz cadence mode above `KMAX_SCALE_AFTER_HZ`.
pub const KMAX_60HZ: u32 = 12;
/// Tick rate (Hz) above which 60 Hz cadence mode scales `kmax` up to `KMAX_60HZ`.
pub const KMAX_SCALE_AFTER_HZ: u32 = 40;
/// Tick rate (Hz) at or above which 60 Hz cadence mode drops extra render-frame reserve to zero.
pub const NO_FRAME_RESERVE_HZ: u32 = 45;
/// Sustained overload percentage above which `Cadence60Controller` steps down.
pub const KEEP_60HZ_PCT: u64 = 95;
/// Step-up headroom percentage (`busy_p90 <= 0.88 * (1000 / target_hz)`) for `Cadence60Controller`.
pub const UP_60HZ_PCT: u64 = 88;
/// Consecutive spike-filtered overloaded epochs before `Cadence60Controller` steps down.
pub const DOWN_CONFIRM_60HZ: u32 = 4;
/// Consecutive calm windows before `Cadence60Controller` steps up (smooth step-up).
pub const UP_CONFIRM_60HZ: u32 = 4;
/// Post-load startup grace epochs during which `Cadence60Controller` never steps down.
pub const WARMUP_EPOCHS_60HZ: u32 = 3;
/// Rolling history length used to compute the spike-filtered `steady_busy_us` median.
pub const HISTORY_LEN_60HZ: usize = 5;
/// Numerator of the transient freeze ratio (`1.8 = 9 / 5`).
pub const SPIKE_RATIO_NUM: u64 = 9;
/// Denominator of the transient freeze ratio (`1.8 = 9 / 5`).
pub const SPIKE_RATIO_DEN: u64 = 5;
/// Fast rebound headroom percentage (`busy <= 0.80 * (1000 / prev_hz)`) after a brief dip.
pub const REBOUND_60HZ_PCT: u64 = 80;
/// Consecutive calm epochs required for immediate fast rebound back to `prev_hz`.
pub const REBOUND_CONFIRM_60HZ: u32 = 2;
/// Maximum extra-frame time (us) counted toward frame reserve (matches `FRAME_MAX_US`).
pub const FRAME_RESERVE_CAP_US: u64 = 6_000;
/// Default network safety margin (ms) used by `net_max_hz`.
pub const DEFAULT_NET_MARGIN_MS: u32 = 10;
/// Small tolerance (1 ns) preventing IEEE-754 accumulation drift (`sum(1/60)`) from missing exact second boundaries.
const DUE_EPS_SEC: f64 = 1.0e-9;

/// Microseconds per simulation step at `hz` (floored; returns `u64::MAX` when `hz == 0`).
pub const fn step_budget_us(hz: u32) -> u64 {
    if hz == 0 { u64::MAX } else { 1_000_000u64 / hz as u64 }
}

/// Snap a raw sustainable Hz down to the `HZ_LADDER_STEP` ladder within `lo..=hi`.
const fn snap_ladder(raw_hz: u32, lo: u32, hi: u32) -> u32 {
    if raw_hz >= hi {
        return hi;
    }
    if raw_hz <= lo {
        return lo;
    }
    let snapped = (raw_hz / HZ_LADDER_STEP) * HZ_LADDER_STEP;
    if snapped < lo { lo } else { snapped }
}

/// Compute sustainable tick rate up to `max_hz` (`60` Hz = `16_666 us` budget) with safety headroom on a quantized ladder.
pub fn compute_target_hz(step_us_p90: u64, min_hz: u32, max_hz: u32) -> u32 {
    let lo = min_hz.max(1);
    let hi = max_hz.max(lo);
    if step_us_p90 == 0 {
        return hi;
    }
    let usable_us_per_sec = 1_000_000u64 * TARGET_HEADROOM_PCT / 100;
    let raw = (usable_us_per_sec / step_us_p90).min(u64::from(hi)) as u32;
    snap_ladder(raw, lo, hi)
}

/// Apply an asymmetric hysteresis band around `current_hz` so small p90 jitter near a budget boundary never oscillates.
pub fn apply_hysteresis(current_hz: u32, step_us_p90: u64, min_hz: u32, max_hz: u32) -> u32 {
    let lo = min_hz.max(1);
    let hi = max_hz.max(lo);
    let cur = current_hz.clamp(lo, hi);
    let cur_budget = step_budget_us(cur);
    let down_limit = cur_budget * DOWN_THRESHOLD_PCT / 100;
    if step_us_p90 > down_limit {
        return compute_target_hz(step_us_p90, lo, hi).min(cur);
    }
    if cur >= hi {
        return hi;
    }
    let next_up = (cur.saturating_add(HZ_LADDER_STEP)).min(hi);
    let up_limit = step_budget_us(next_up) * UP_THRESHOLD_PCT / 100;
    if step_us_p90 <= up_limit { next_up } else { cur }
}

/// Stateful dynamic rate controller combining `apply_hysteresis` with multi-window step-up confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatePacer {
    /// Current target tick rate (Hz).
    current_hz: u32,
    /// Configured minimum tick rate (Hz).
    min_hz: u32,
    /// Configured maximum tick rate (Hz).
    max_hz: u32,
    /// Consecutive windows eligible for stepping up.
    calm_windows: u32,
}

impl RatePacer {
    /// Create a rate pacer starting at `initial_hz` clamped to `min_hz..=max_hz`.
    pub const fn new(initial_hz: u32, min_hz: u32, max_hz: u32) -> Self {
        let lo = if min_hz == 0 { 1 } else { min_hz };
        let hi = if max_hz < lo { lo } else { max_hz };
        let cur = if initial_hz < lo {
            lo
        } else if initial_hz > hi {
            hi
        } else {
            initial_hz
        };
        Self { current_hz: cur, min_hz: lo, max_hz: hi, calm_windows: 0 }
    }

    /// Current paced tick rate in Hz.
    pub const fn current_hz(&self) -> u32 {
        self.current_hz
    }

    /// Feed one p90 step-time measurement (us) and return the updated sustainable tick rate.
    pub fn observe(&mut self, step_us_p90: u64) -> u32 {
        let proposed = apply_hysteresis(self.current_hz, step_us_p90, self.min_hz, self.max_hz);
        if proposed < self.current_hz {
            self.current_hz = proposed;
            self.calm_windows = 0;
        } else if proposed > self.current_hz {
            self.calm_windows = self.calm_windows.saturating_add(1);
            if self.calm_windows >= UP_CONFIRM_WINDOWS {
                self.current_hz = proposed;
                self.calm_windows = 0;
            }
        } else {
            self.calm_windows = 0;
        }
        self.current_hz
    }
}

/// Compute lockstep input delay `k = ceil(rtt_ms * tick_hz / 1000) + 1`, decoupled from capping `tick_hz`.
pub fn compute_input_delay_k(rtt_ms: u32, tick_hz: u32, floor_steps: u32, cap_steps: u32) -> u32 {
    let hi = cap_steps.max(floor_steps);
    let rtt_steps = u64::from(rtt_ms).saturating_mul(u64::from(tick_hz)).div_ceil(1000);
    let with_margin = rtt_steps.saturating_add(1).min(u64::from(u32::MAX)) as u32;
    with_margin.clamp(floor_steps, hi)
}

/// Maximum lookahead window `k` for `tick_hz`: stays at `base_kmax` by default, scaling up to 12 when `tick_hz > 40` in 60 Hz mode.
pub const fn kmax_for_hz(tick_hz: u32, base_kmax: u32, rate_60hz: bool) -> u32 {
    if !rate_60hz || tick_hz <= KMAX_SCALE_AFTER_HZ {
        return base_kmax;
    }
    let scaled = (base_kmax as u64 * tick_hz as u64).div_ceil(KMAX_SCALE_AFTER_HZ as u64);
    let capped = if scaled > KMAX_60HZ as u64 { KMAX_60HZ } else { scaled as u32 };
    if capped < base_kmax { base_kmax } else { capped }
}

/// Exact 60 Hz mode input delay `k = ceil(rtt_p90_s * tick_hz) + 1`, clamped to `[kmin, kmax_for_hz]`.
pub fn compute_k_60hz(rtt_p90_ms: u32, tick_hz: u32, kmin: u32, base_kmax: u32, rate_60hz: bool) -> u32 {
    let cap = kmax_for_hz(tick_hz, base_kmax, rate_60hz);
    let lo = kmin.clamp(1, cap.max(1));
    if rtt_p90_ms == 0 || tick_hz == 0 {
        return lo;
    }
    compute_input_delay_k(rtt_p90_ms, tick_hz, lo, cap)
}

/// Extra render-frame reserve multiplier kept at `tick_hz`; zero at or above 45 Hz in 60 Hz cadence mode.
pub fn keep_frames_for_hz(tick_hz: u32, scale: f64, rate_60hz: bool) -> f64 {
    if rate_60hz && tick_hz >= NO_FRAME_RESERVE_HZ {
        return 0.0;
    }
    if tick_hz == 0 {
        return scale;
    }
    let raw = 60.0 / (tick_hz as f64) - 1.0;
    let clamped = raw.clamp(0.5, 1.0);
    scale * clamped
}

/// Extra render-frame reserve multiplier required to step up to `tick_hz`; zero at or above 45 Hz in 60 Hz mode.
pub fn room_frames_for_hz(tick_hz: u32, scale: f64, rate_60hz: bool) -> f64 {
    if rate_60hz && tick_hz >= NO_FRAME_RESERVE_HZ {
        return 0.0;
    }
    if tick_hz == 0 {
        return 1.5;
    }
    let raw = 75.0 / (tick_hz as f64) - 1.0;
    let clamped = raw.clamp(0.75, 1.5);
    clamped - (1.0 - scale) * keep_frames_for_hz(tick_hz, 1.0, false)
}

/// Fixed simulation timestep in seconds for tick rate `hz` (`1.0 / hz`, or `0.0` when `hz == 0`).
pub const fn dt_for_hz(hz: u32) -> f64 {
    if hz == 0 { 0.0 } else { 1.0 / (hz as f64) }
}

/// Accumulate `steps` additions of `dt_for_hz(hz)` in IEEE-754 `f64` (matching X4's step clock).
pub fn accumulated_step_time(steps: u64, hz: u32) -> f64 {
    let dt = dt_for_hz(hz);
    let mut total = 0.0f64;
    let mut i = 0u64;
    while i < steps {
        total += dt;
        i += 1;
    }
    total
}

/// Absolute accumulated step-time drift between `steps` steps at `hz` and `expected_sec`.
pub fn step_time_drift(steps: u64, hz: u32, expected_sec: f64) -> f64 {
    let diff = accumulated_step_time(steps, hz) - expected_sec;
    if diff < 0.0 { -diff } else { diff }
}

/// Verify that `duration_sec * hz_a` steps at `hz_a` and `duration_sec * hz_b` steps at `hz_b` match within `tol_sec`.
pub fn verify_step_time_invariance(hz_a: u32, hz_b: u32, duration_sec: u32, tol_sec: f64) -> bool {
    if hz_a == 0 || hz_b == 0 {
        return false;
    }
    let expected = f64::from(duration_sec);
    let ta = accumulated_step_time(u64::from(duration_sec) * u64::from(hz_a), hz_a);
    let tb = accumulated_step_time(u64::from(duration_sec) * u64::from(hz_b), hz_b);
    let da = if ta >= expected { ta - expected } else { expected - ta };
    let db = if tb >= expected { tb - expected } else { expected - tb };
    let dd = if ta >= tb { ta - tb } else { tb - ta };
    da <= tol_sec && db <= tol_sec && dd <= tol_sec
}

/// Highest rung on `LADDER_60HZ` at or below `raw_hz` within `lo..=hi`.
pub const fn snap_ladder_60hz(raw_hz: u32, lo: u32, hi: u32) -> u32 {
    let mut best = lo;
    let mut i = 0usize;
    while i < LADDER_60HZ.len() {
        let rung = LADDER_60HZ[i];
        if rung >= lo && rung <= hi && rung <= raw_hz {
            best = rung;
        }
        i += 1;
    }
    best
}

/// Next rung above `current_hz` on `LADDER_60HZ` capped at `hi`.
pub const fn next_ladder_60hz_up(current_hz: u32, hi: u32) -> u32 {
    let mut i = 0usize;
    while i < LADDER_60HZ.len() {
        let rung = LADDER_60HZ[i];
        if rung > current_hz && rung <= hi {
            return rung;
        }
        i += 1;
    }
    if current_hz < hi { hi } else { current_hz }
}

/// Highest `LADDER_60HZ` rung in `min_hz..=max_hz` satisfying `busy_us_p90 <= 0.88 * step_budget_us(hz)`.
pub fn ladder_60hz_target(busy_us_p90: u64, min_hz: u32, max_hz: u32) -> u32 {
    let lo = min_hz.max(1);
    let hi = max_hz.max(lo);
    let mut best = lo;
    for &rung in &LADDER_60HZ {
        if rung < lo || rung > hi {
            continue;
        }
        let limit = step_budget_us(rung) * UP_60HZ_PCT / 100;
        if busy_us_p90 <= limit {
            best = rung;
        }
    }
    best
}

/// Lower median of up to `HISTORY_LEN_60HZ` samples (rejects 1-2 epoch freeze spikes in a 5-sample window).
pub fn rolling_median_u64(samples: &[u64]) -> u64 {
    let n = samples.len().min(HISTORY_LEN_60HZ);
    if n == 0 {
        return 0;
    }
    let mut buf = [0u64; HISTORY_LEN_60HZ];
    let mut i = 0usize;
    while i < n {
        buf[i] = samples[i];
        let mut j = i;
        while j > 0 && buf[j - 1] > buf[j] {
            buf.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
    buf[(n - 1) / 2]
}

/// One pacing decision emitted by `Cadence60Controller`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cadence60Decision {
    /// Selected sustainable target tick rate (Hz).
    pub target_hz: u32,
    /// RTT-decoupled input delay `k` (steps).
    pub input_delay_k: u32,
    /// Effective `kmax` ceiling at `target_hz`.
    pub kmax: u32,
    /// Extra render-frame reserve multiplier applied at `target_hz` (`0.0` for `>= 45 Hz` in 60 Hz mode).
    pub frame_reserve: f64,
    /// Spike-filtered rolling median step time (us).
    pub steady_busy_us: u64,
    /// True when the observed epoch was rejected as a transient OS/shader freeze spike.
    pub transient_freeze: bool,
}

/// Stateful 60 Hz Cadence Mode controller pairing `LADDER_60HZ` freeze-resistant hysteresis with `kmax` scaling.
#[derive(Clone, Copy, Debug)]
pub struct Cadence60Controller {
    /// Current target tick rate (Hz).
    current_hz: u32,
    /// Configured minimum tick rate (Hz).
    min_hz: u32,
    /// Configured maximum tick rate (Hz).
    max_hz: u32,
    /// Minimum input delay `k` (steps).
    kmin: u32,
    /// Base `kmax` cap at or below 40 Hz.
    base_kmax: u32,
    /// Extra render-frame reserve scale below 45 Hz (`0.0..=1.5`).
    frame_scale: f64,
    /// True when opt-in 60 Hz cadence mode (`X4MP_RATE_60HZ=1`) is active.
    rate_60hz: bool,
    /// Configured post-load warmup grace epochs (default 3 in 60 Hz mode, 0 when off).
    warmup_epochs: u32,
    /// Remaining warmup epochs during which step-down is suppressed.
    warmup_remaining: u32,
    /// Configured consecutive overloaded epochs required before stepping down (default 4 in 60 Hz mode).
    down_confirm: u32,
    /// Rolling ring of the last `HISTORY_LEN_60HZ` observed `busy_us` samples.
    history: [u64; HISTORY_LEN_60HZ],
    /// Number of valid samples stored in `history` (`0..=HISTORY_LEN_60HZ`).
    history_len: usize,
    /// Next write slot in `history`.
    history_pos: usize,
    /// True when the immediately preceding epoch fit within `KEEP_60HZ_PCT` budget.
    prev_within_budget: bool,
    /// Pre-dip rate eligible for 2-epoch fast rebound (`0` = none).
    rebound_hz: u32,
    /// Consecutive calm epochs under `REBOUND_60HZ_PCT` of `rebound_hz`.
    rebound_windows: u32,
    /// Consecutive overloaded windows observed.
    down_windows: u32,
    /// Consecutive calm windows eligible to step up.
    up_windows: u32,
}

impl Cadence60Controller {
    /// Create a 60 Hz cadence controller starting at `initial_hz` within `min_hz..=max_hz`.
    pub const fn new(initial_hz: u32, min_hz: u32, max_hz: u32, rate_60hz: bool) -> Self {
        let lo = if min_hz == 0 { 1 } else { min_hz };
        let hi = if max_hz < lo { lo } else { max_hz };
        let cur = if initial_hz < lo {
            lo
        } else if initial_hz > hi {
            hi
        } else {
            initial_hz
        };
        let warmup = if rate_60hz { WARMUP_EPOCHS_60HZ } else { 0 };
        Self {
            current_hz: cur,
            min_hz: lo,
            max_hz: hi,
            kmin: 1,
            base_kmax: KMAX_BASE,
            frame_scale: 0.0,
            rate_60hz,
            warmup_epochs: warmup,
            warmup_remaining: warmup,
            down_confirm: DOWN_CONFIRM_60HZ,
            history: [0u64; HISTORY_LEN_60HZ],
            history_len: 0,
            history_pos: 0,
            prev_within_budget: true,
            rebound_hz: 0,
            rebound_windows: 0,
            down_windows: 0,
            up_windows: 0,
        }
    }

    /// Configure the extra render-frame reserve scale applied below 45 Hz (`0.0..=1.5`).
    pub const fn with_frame_scale(mut self, scale: f64) -> Self {
        self.frame_scale = scale;
        self
    }

    /// Configure the post-load startup grace window length in epochs.
    pub const fn with_warmup_epochs(mut self, epochs: u32) -> Self {
        self.warmup_epochs = epochs;
        self.warmup_remaining = if self.rate_60hz { epochs } else { 0 };
        self
    }

    /// Configure the sustained overload confirmation count in consecutive epochs (`>= 1`).
    pub const fn with_down_confirm(mut self, epochs: u32) -> Self {
        self.down_confirm = if epochs == 0 { 1 } else { epochs };
        self
    }

    /// Re-arm the post-load startup grace window (e.g., after a resync or save load).
    pub fn reset_warmup(&mut self) {
        if self.rate_60hz {
            self.warmup_remaining = self.warmup_epochs;
            self.clear_history();
            self.down_windows = 0;
            self.rebound_windows = 0;
            self.prev_within_budget = true;
        }
    }

    /// Current target tick rate (Hz).
    pub const fn current_hz(&self) -> u32 {
        self.current_hz
    }

    /// Remaining post-load warmup grace epochs.
    pub const fn warmup_remaining(&self) -> u32 {
        self.warmup_remaining
    }

    /// Pre-dip rate armed for fast rebound (`0` when none).
    pub const fn rebound_hz(&self) -> u32 {
        self.rebound_hz
    }

    /// Clear the rolling busy-time history ring.
    fn clear_history(&mut self) {
        self.history_len = 0;
        self.history_pos = 0;
    }

    /// Push one `busy_us` sample into the rolling history ring and return the updated rolling median.
    fn push_history(&mut self, busy_us: u64) -> u64 {
        self.history[self.history_pos] = busy_us;
        self.history_pos = (self.history_pos + 1) % HISTORY_LEN_60HZ;
        if self.history_len < HISTORY_LEN_60HZ {
            self.history_len += 1;
        }
        rolling_median_u64(&self.history[..self.history_len])
    }

    /// Check whether `busy_us_p90` plus extra render-frame reserve fits inside `pct`% of `hz`'s step budget.
    fn fits_budget(&self, hz: u32, busy_us_p90: u64, frame_us: u64, reserve: f64, pct: u64) -> bool {
        let capped_frame = if frame_us > FRAME_RESERVE_CAP_US { FRAME_RESERVE_CAP_US } else { frame_us };
        let eff_us = (busy_us_p90 as f64) + reserve * (capped_frame as f64);
        let limit_us = (step_budget_us(hz) as f64) * (pct as f64) / 100.0;
        eff_us <= limit_us
    }

    /// Check whether `hz` fits within the effective `kmax` window for `rtt_p90_ms`.
    fn fits_network(&self, hz: u32, rtt_p90_ms: u32) -> bool {
        let cap = kmax_for_hz(hz, self.base_kmax, self.rate_60hz);
        let net_ms = u64::from(rtt_p90_ms) + u64::from(DEFAULT_NET_MARGIN_MS);
        u64::from(hz) * net_ms <= u64::from(cap) * 1000
    }

    /// Feed one `(busy_us_p90, rtt_p90_ms, frame_us)` window and return the updated `Cadence60Decision`.
    pub fn observe(&mut self, busy_us_p90: u64, rtt_p90_ms: u32, frame_us: u64) -> Cadence60Decision {
        let cur = self.current_hz;
        let keep_res = keep_frames_for_hz(cur, self.frame_scale, self.rate_60hz);
        let mut steady_busy_us = busy_us_p90;
        let mut transient_freeze = false;

        if self.rate_60hz {
            let in_warmup = self.warmup_remaining > 0;
            if in_warmup {
                self.warmup_remaining -= 1;
                self.down_windows = 0;
                self.up_windows = 0;
                self.rebound_windows = 0;
            } else {
                let prior_steady = if self.history_len > 0 {
                    rolling_median_u64(&self.history[..self.history_len])
                } else {
                    0
                };
                steady_busy_us = self.push_history(busy_us_p90);
                let raw_fits = self.fits_budget(cur, busy_us_p90, frame_us, keep_res, KEEP_60HZ_PCT);
                let steady_fits = self.fits_budget(cur, steady_busy_us, frame_us, keep_res, KEEP_60HZ_PCT);
                let spike_ref = if prior_steady > 0 { prior_steady } else { steady_busy_us };
                let is_spike = spike_ref > 0
                    && busy_us_p90.saturating_mul(SPIKE_RATIO_DEN)
                        > spike_ref.saturating_mul(SPIKE_RATIO_NUM);
                if (is_spike && (self.prev_within_budget || steady_fits)) || (!raw_fits && steady_fits) {
                    transient_freeze = true;
                }
                self.prev_within_budget = raw_fits;

                let net_over = !self.fits_network(cur, rtt_p90_ms);
                let overloaded = (!transient_freeze && !steady_fits) || net_over;
                if transient_freeze && !net_over {
                    self.down_windows = 0;
                    self.up_windows = 0;
                    self.rebound_windows = 0;
                } else if overloaded {
                    self.up_windows = 0;
                    self.rebound_windows = 0;
                    self.down_windows = self.down_windows.saturating_add(1);
                    if self.down_windows >= self.down_confirm {
                        let mut target = self.min_hz;
                        for &rung in &LADDER_60HZ {
                            if rung < self.min_hz || rung >= cur {
                                continue;
                            }
                            let res = keep_frames_for_hz(rung, self.frame_scale, self.rate_60hz);
                            if self.fits_budget(rung, steady_busy_us, frame_us, res, KEEP_60HZ_PCT)
                                && self.fits_network(rung, rtt_p90_ms)
                            {
                                target = rung;
                            }
                        }
                        if cur > self.rebound_hz {
                            self.rebound_hz = cur;
                        }
                        self.current_hz = target;
                        self.down_windows = 0;
                        self.rebound_windows = 0;
                        self.clear_history();
                        self.prev_within_budget = true;
                    }
                } else {
                    self.down_windows = 0;
                    let mut rebounded = false;
                    if self.rebound_hz > cur && self.rebound_hz <= self.max_hz {
                        let rb = self.rebound_hz;
                        let rb_res = room_frames_for_hz(rb, self.frame_scale, self.rate_60hz);
                        if self.fits_budget(rb, busy_us_p90, frame_us, rb_res, REBOUND_60HZ_PCT)
                            && self.fits_network(rb, rtt_p90_ms)
                        {
                            self.rebound_windows = self.rebound_windows.saturating_add(1);
                            if self.rebound_windows >= REBOUND_CONFIRM_60HZ {
                                self.current_hz = rb;
                                self.rebound_hz = 0;
                                self.rebound_windows = 0;
                                self.up_windows = 0;
                                self.clear_history();
                                let _ = self.push_history(busy_us_p90);
                                let _ = self.push_history(busy_us_p90);
                                self.prev_within_budget = true;
                                rebounded = true;
                            }
                        } else {
                            self.rebound_windows = 0;
                        }
                    } else if self.rebound_hz != 0 && cur >= self.rebound_hz {
                        self.rebound_hz = 0;
                        self.rebound_windows = 0;
                    }
                    if !rebounded {
                        let next_up = next_ladder_60hz_up(cur, self.max_hz);
                        if next_up > cur {
                            let up_res = room_frames_for_hz(next_up, self.frame_scale, self.rate_60hz);
                            if self.fits_budget(next_up, steady_busy_us, frame_us, up_res, UP_60HZ_PCT)
                                && self.fits_network(next_up, rtt_p90_ms)
                            {
                                self.up_windows = self.up_windows.saturating_add(1);
                                if self.up_windows >= UP_CONFIRM_60HZ {
                                    self.current_hz = next_up;
                                    self.up_windows = 0;
                                }
                            } else {
                                self.up_windows = 0;
                            }
                        } else {
                            self.up_windows = 0;
                        }
                    }
                }
            }
        } else {
            let overloaded = !self.fits_budget(cur, busy_us_p90, frame_us, keep_res, KEEP_60HZ_PCT)
                || !self.fits_network(cur, rtt_p90_ms);
            if overloaded {
                self.up_windows = 0;
                self.down_windows = self.down_windows.saturating_add(1);
                if self.down_windows >= self.down_confirm {
                    let mut target = self.min_hz;
                    for &rung in &LADDER_60HZ {
                        if rung < self.min_hz || rung >= cur {
                            continue;
                        }
                        let res = keep_frames_for_hz(rung, self.frame_scale, self.rate_60hz);
                        if self.fits_budget(rung, busy_us_p90, frame_us, res, KEEP_60HZ_PCT)
                            && self.fits_network(rung, rtt_p90_ms)
                        {
                            target = rung;
                        }
                    }
                    self.current_hz = target;
                    self.down_windows = 0;
                }
            } else {
                self.down_windows = 0;
                let next_up = next_ladder_60hz_up(cur, self.max_hz);
                if next_up > cur {
                    let up_res = room_frames_for_hz(next_up, self.frame_scale, self.rate_60hz);
                    if self.fits_budget(next_up, busy_us_p90, frame_us, up_res, UP_60HZ_PCT)
                        && self.fits_network(next_up, rtt_p90_ms)
                    {
                        self.up_windows = self.up_windows.saturating_add(1);
                        if self.up_windows >= UP_CONFIRM_60HZ {
                            self.current_hz = next_up;
                            self.up_windows = 0;
                        }
                    } else {
                        self.up_windows = 0;
                    }
                } else {
                    self.up_windows = 0;
                }
            }
        }
        let hz = self.current_hz;
        let kmax = kmax_for_hz(hz, self.base_kmax, self.rate_60hz);
        let k = compute_k_60hz(rtt_p90_ms, hz, self.kmin, self.base_kmax, self.rate_60hz);
        let frame_reserve = keep_frames_for_hz(hz, self.frame_scale, self.rate_60hz);
        Cadence60Decision {
            target_hz: hz,
            input_delay_k: k,
            kmax,
            frame_reserve,
            steady_busy_us,
            transient_freeze,
        }
    }
}

/// Periodic mod-job scheduler driven by simulated game-time seconds rather than raw step counts.
/// Doubling tick rate from 30 Hz to 60 Hz produces the exact same number of fires per game-minute.
#[derive(Clone, Copy, Debug)]
pub struct GameTimeCadence {
    /// Period between fires in simulated game-time seconds.
    interval_sec: f64,
    /// Anchor time for drift-free scheduling (`anchor_sec + (fires + 1) * interval_sec`).
    anchor_sec: f64,
    /// Next simulated game-time instant at which this cadence fires.
    next_due_sec: f64,
    /// Cumulative number of fires triggered.
    fire_count: u64,
}

impl GameTimeCadence {
    /// Create a cadence firing every `interval_sec` simulated seconds starting at `interval_sec`.
    pub const fn new(interval_sec: f64) -> Self {
        let interval = if interval_sec > 0.0 { interval_sec } else { 1.0 };
        Self { interval_sec: interval, anchor_sec: 0.0, next_due_sec: interval, fire_count: 0 }
    }

    /// Create a cadence with an explicit first due time `first_due_sec`.
    pub const fn with_offset(interval_sec: f64, first_due_sec: f64) -> Self {
        let interval = if interval_sec > 0.0 { interval_sec } else { 1.0 };
        let first = if first_due_sec >= 0.0 { first_due_sec } else { 0.0 };
        Self { interval_sec: interval, anchor_sec: first - interval, next_due_sec: first, fire_count: 0 }
    }

    /// Re-anchor the cadence at `elapsed_sim_time` (e.g., after save load or resync).
    pub fn reset(&mut self, elapsed_sim_time: f64) {
        self.anchor_sec = elapsed_sim_time;
        self.next_due_sec = elapsed_sim_time + self.interval_sec;
        self.fire_count = 0;
    }

    /// Return true once when `elapsed_sim_time >= next_due_sec` and advance `next_due_sec` without drift.
    pub fn poll(&mut self, elapsed_sim_time: f64) -> bool {
        if elapsed_sim_time + DUE_EPS_SEC < self.next_due_sec {
            return false;
        }
        self.fire_count = self.fire_count.saturating_add(1);
        let mut next = self.anchor_sec + ((self.fire_count + 1) as f64) * self.interval_sec;
        // Guard against burst catch-up after a large game-time jump or save load.
        if next <= elapsed_sim_time + DUE_EPS_SEC {
            let skipped = ((elapsed_sim_time - self.anchor_sec) / self.interval_sec) as u64;
            next = self.anchor_sec + ((skipped + 1) as f64) * self.interval_sec;
            self.anchor_sec = next - ((self.fire_count + 1) as f64) * self.interval_sec;
        }
        self.next_due_sec = next;
        true
    }

    /// Configured period in simulated game-time seconds.
    pub const fn interval_sec(&self) -> f64 {
        self.interval_sec
    }

    /// Next simulated game-time instant at which the cadence will fire.
    pub const fn next_due_sec(&self) -> f64 {
        self.next_due_sec
    }

    /// Total times this cadence has fired.
    pub const fn fire_count(&self) -> u64 {
        self.fire_count
    }
}

/// Which periodic mod jobs became due on a single simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CadenceTriggers {
    /// True when the world census spread slice is due.
    pub census: bool,
    /// True when status-row emission is due.
    pub status_row: bool,
    /// True when autosave eligibility check is due.
    pub autosave_check: bool,
}

impl CadenceTriggers {
    /// Count of jobs triggered on this step.
    pub const fn count(&self) -> u64 {
        self.census as u64 + self.status_row as u64 + self.autosave_check as u64
    }
}

/// Standard game-time cadence bundle for fixed-overhead mod jobs (census, status rows, autosave checks).
#[derive(Clone, Copy, Debug)]
pub struct ModCadenceSet {
    /// World census spread slice cadence (default: 0.5 s game-time).
    pub census: GameTimeCadence,
    /// Diagnostics status row cadence (default: 1.0 s game-time).
    pub status_row: GameTimeCadence,
    /// Autosave check cadence (default: 5.0 s game-time).
    pub autosave_check: GameTimeCadence,
}

impl ModCadenceSet {
    /// Create the standard game-time cadence bundle.
    pub const fn new() -> Self {
        Self {
            census: GameTimeCadence::new(0.5),
            status_row: GameTimeCadence::new(1.0),
            autosave_check: GameTimeCadence::new(5.0),
        }
    }

    /// Poll all periodic mod cadences at `elapsed_sim_time`.
    pub fn poll_all(&mut self, elapsed_sim_time: f64) -> CadenceTriggers {
        CadenceTriggers {
            census: self.census.poll(elapsed_sim_time),
            status_row: self.status_row.poll(elapsed_sim_time),
            autosave_check: self.autosave_check.poll(elapsed_sim_time),
        }
    }
}

impl Default for ModCadenceSet {
    /// Default standard game-time cadence bundle.
    fn default() -> Self {
        Self::new()
    }
}
