//! Protocol v6 extended 120 Hz rate ladder, dynamic `kmax` scaling up to 20 with GGPO 1-2 step
//! speculation budget, and exact zero-drift integer-nanosecond (`dt_ns`) game-time cadence invariance.

/// Wire protocol version advertising extended 120 Hz cadence and delta input bundles.
pub const PROTO_V6: u8 = 6;
/// Protocol v6 extended discrete tick-rate ladder (Hz).
pub const LADDER_120HZ: [u32; 10] = [20, 25, 30, 40, 45, 50, 60, 75, 90, 120];
/// Least common multiple of all 10 rungs in `LADDER_120HZ` (`2^3 * 3^2 * 5^2 = 1800`).
pub const LADDER_LCM_HZ: u64 = 1_800;
/// Exact nanoseconds per simulated second.
pub const NS_PER_SEC: u64 = 1_000_000_000;
/// Base maximum lookahead window `k` at or below `KMAX_SCALE_AFTER_HZ` (40 Hz).
pub const KMAX_BASE: u32 = 8;
/// Tick rate (Hz) above which dynamic `kmax` scales linearly up to `KMAX_120HZ`.
pub const KMAX_SCALE_AFTER_HZ: u32 = 40;
/// Protocol v6 maximum lookahead window `k` at 120 Hz (covers 150 ms RTT: `ceil(0.15 * 120) + 1 = 19 <= 20`).
pub const KMAX_120HZ: u32 = 20;
/// Maximum GGPO speculation budget (steps) reducing effective perceived input delay.
pub const MAX_SPEC_BUDGET: u32 = 2;
/// Default network safety margin in milliseconds when evaluating whether a rung fits `kmax`.
pub const NET_MARGIN_MS: u32 = 10;
/// Sustained overload percentage above which `Cadence120Controller` steps down.
pub const KEEP_BUDGET_PCT: u64 = 94;
/// Step-up headroom percentage required before `Cadence120Controller` steps up to the next rung.
pub const UP_BUDGET_PCT: u64 = 86;
/// Consecutive overloaded windows before stepping down (fast protection).
pub const DOWN_CONFIRM_WINDOWS: u32 = 2;
/// Consecutive calm windows before stepping up one rung (smooth ramp).
pub const UP_CONFIRM_WINDOWS: u32 = 4;

/// Exact integer step budget in nanoseconds (`NS_PER_SEC / hz`, floored; `u64::MAX` when `hz == 0`).
pub const fn step_budget_ns(hz: u32) -> u64 {
    if hz == 0 { u64::MAX } else { NS_PER_SEC / hz as u64 }
}

/// Exact integer step budget in microseconds (`1_000_000 / hz`, floored; `u64::MAX` when `hz == 0`).
pub const fn step_budget_us(hz: u32) -> u64 {
    if hz == 0 { u64::MAX } else { 1_000_000u64 / hz as u64 }
}

/// Return true when `hz` is an exact rung on `LADDER_120HZ`.
pub const fn is_ladder_rung(hz: u32) -> bool {
    let mut i = 0usize;
    while i < LADDER_120HZ.len() {
        if LADDER_120HZ[i] == hz {
            return true;
        }
        i += 1;
    }
    false
}

/// Return the highest `LADDER_120HZ` rung at or below `raw_hz` clamped to `min_hz..=max_hz`.
pub const fn snap_ladder_120hz(raw_hz: u32, min_hz: u32, max_hz: u32) -> u32 {
    let mut best = min_hz;
    let mut i = 0usize;
    while i < LADDER_120HZ.len() {
        let rung = LADDER_120HZ[i];
        if rung >= min_hz && rung <= max_hz && rung <= raw_hz {
            best = rung;
        }
        i += 1;
    }
    best
}

/// Return the next `LADDER_120HZ` rung strictly above `current_hz` capped at `max_hz`.
pub const fn next_ladder_120hz_up(current_hz: u32, max_hz: u32) -> u32 {
    let mut i = 0usize;
    while i < LADDER_120HZ.len() {
        let rung = LADDER_120HZ[i];
        if rung > current_hz && rung <= max_hz {
            return rung;
        }
        i += 1;
    }
    if current_hz < max_hz { max_hz } else { current_hz }
}

/// Dynamic Protocol v6 `kmax` ceiling: `base_kmax` up to 40 Hz, scaling smoothly up to `KMAX_120HZ` (20).
pub const fn kmax_for_hz_v6(tick_hz: u32, base_kmax: u32, cadence_120: bool) -> u32 {
    if !cadence_120 || tick_hz <= KMAX_SCALE_AFTER_HZ {
        return base_kmax;
    }
    let scaled = (base_kmax as u64 * tick_hz as u64).div_ceil(KMAX_SCALE_AFTER_HZ as u64);
    let capped = if scaled > KMAX_120HZ as u64 { KMAX_120HZ } else { scaled as u32 };
    if capped < base_kmax { base_kmax } else { capped }
}

/// Compute GGPO 0..=2 step speculation budget based on tick rate and network jitter (ms).
pub const fn ggpo_spec_budget(tick_hz: u32, rtt_ms: u32, jitter_ms: u32, enable_ggpo: bool) -> u32 {
    if !enable_ggpo || tick_hz < 45 || rtt_ms == 0 {
        return 0;
    }
    if tick_hz >= 75 && jitter_ms <= 20 {
        MAX_SPEC_BUDGET
    } else if jitter_ms <= 35 {
        1
    } else {
        0
    }
}

/// Compute Protocol v6 wire lookahead `k = ceil(rtt_ms * tick_hz / 1000) + 1`, clamped to `[kmin, kmax]`.
pub fn compute_wire_k_v6(rtt_ms: u32, tick_hz: u32, kmin: u32, base_kmax: u32, cadence_120: bool) -> u32 {
    let cap = kmax_for_hz_v6(tick_hz, base_kmax, cadence_120);
    let lo = kmin.clamp(1, cap.max(1));
    if rtt_ms == 0 || tick_hz == 0 {
        return lo;
    }
    let rtt_steps = u64::from(rtt_ms).saturating_mul(u64::from(tick_hz)).div_ceil(1000);
    let raw = rtt_steps.saturating_add(1).min(u64::from(u32::MAX)) as u32;
    raw.clamp(lo, cap)
}

/// One Protocol v6 cadence decision produced by `Cadence120Controller`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cadence120Decision {
    /// Selected sustainable target tick rate on `LADDER_120HZ` (Hz).
    pub target_hz: u32,
    /// Wire lockstep input delay `k = ceil(rtt * hz / 1000) + 1` clamped to `[kmin, kmax]`.
    pub wire_k: u32,
    /// Effective perceived input delay after subtracting `spec_budget` (clamped `>= kmin`).
    pub effective_k: u32,
    /// Effective `kmax` ceiling at `target_hz` (up to 20 at 120 Hz).
    pub kmax: u32,
    /// GGPO speculation step budget (`0..=2`).
    pub spec_budget: u32,
    /// Nominal step budget in nanoseconds (`NS_PER_SEC / target_hz`).
    pub step_budget_ns: u64,
}

/// Stateful Protocol v6 dynamic rate controller over `LADDER_120HZ` with GGPO speculation budgeting.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Cadence120Controller {
    /// Current target tick rate (Hz).
    current_hz: u32,
    /// Lower tick-rate bound (Hz).
    min_hz: u32,
    /// Upper tick-rate bound (Hz, up to 120).
    max_hz: u32,
    /// Minimum input delay `k` (steps).
    kmin: u32,
    /// Base `kmax` cap at or below 40 Hz.
    base_kmax: u32,
    /// True when Protocol v6 120 Hz scaling is enabled.
    cadence_120: bool,
    /// True when GGPO 1-2 step speculation budget is enabled.
    enable_ggpo: bool,
    /// Consecutive overloaded windows observed.
    down_windows: u32,
    /// Consecutive calm windows eligible to step up.
    up_windows: u32,
}

impl Cadence120Controller {
    /// Const-initialize a Protocol v6 120 Hz controller starting at `initial_hz` in `min_hz..=max_hz`.
    pub const fn new(
        initial_hz: u32,
        min_hz: u32,
        max_hz: u32,
        cadence_120: bool,
        enable_ggpo: bool,
    ) -> Self {
        let lo = if min_hz == 0 { 20 } else { min_hz };
        let hi = if max_hz < lo { lo } else { max_hz };
        let cur = if initial_hz < lo {
            lo
        } else if initial_hz > hi {
            hi
        } else {
            initial_hz
        };
        Self {
            current_hz: cur,
            min_hz: lo,
            max_hz: hi,
            kmin: 1,
            base_kmax: KMAX_BASE,
            cadence_120,
            enable_ggpo,
            down_windows: 0,
            up_windows: 0,
        }
    }

    /// Return the current paced tick rate in Hz.
    pub const fn current_hz(&self) -> u32 {
        self.current_hz
    }

    /// Check whether `step_p90_us` fits inside `pct`% of `hz`'s step budget using exact integer math.
    fn fits_cpu(&self, hz: u32, step_p90_us: u64, pct: u64) -> bool {
        let limit = step_budget_us(hz).saturating_mul(pct) / 100;
        step_p90_us <= limit
    }

    /// Check whether `hz` satisfies `ceil(rtt_p90_ms * hz / 1000) + 1 <= kmax + spec_budget`.
    fn fits_network(&self, hz: u32, rtt_p90_ms: u32, jitter_ms: u32) -> bool {
        let cap = kmax_for_hz_v6(hz, self.base_kmax, self.cadence_120);
        let spec = ggpo_spec_budget(hz, rtt_p90_ms, jitter_ms, self.enable_ggpo);
        let needed = u64::from(rtt_p90_ms).saturating_mul(u64::from(hz)).div_ceil(1000).saturating_add(1);
        needed <= u64::from(cap.saturating_add(spec))
    }

    /// Feed one `(step_p90_us, rtt_p90_ms, jitter_ms)` telemetry window and return the updated decision.
    pub fn observe(&mut self, step_p90_us: u64, rtt_p90_ms: u32, jitter_ms: u32) -> Cadence120Decision {
        let cur = self.current_hz;
        let overloaded = !self.fits_cpu(cur, step_p90_us, KEEP_BUDGET_PCT)
            || !self.fits_network(cur, rtt_p90_ms, jitter_ms);

        if overloaded {
            self.up_windows = 0;
            self.down_windows = self.down_windows.saturating_add(1);
            if self.down_windows >= DOWN_CONFIRM_WINDOWS {
                let mut target = self.min_hz;
                for &rung in &LADDER_120HZ {
                    if rung < self.min_hz || rung >= cur {
                        continue;
                    }
                    if self.fits_cpu(rung, step_p90_us, KEEP_BUDGET_PCT)
                        && self.fits_network(rung, rtt_p90_ms, jitter_ms)
                    {
                        target = rung;
                    }
                }
                self.current_hz = target;
                self.down_windows = 0;
            }
        } else {
            self.down_windows = 0;
            let next_up = next_ladder_120hz_up(cur, self.max_hz);
            if next_up > cur
                && self.fits_cpu(next_up, step_p90_us, UP_BUDGET_PCT)
                && self.fits_network(next_up, rtt_p90_ms, jitter_ms)
            {
                self.up_windows = self.up_windows.saturating_add(1);
                if self.up_windows >= UP_CONFIRM_WINDOWS {
                    self.current_hz = next_up;
                    self.up_windows = 0;
                }
            } else {
                self.up_windows = 0;
            }
        }

        let hz = self.current_hz;
        let kmax = kmax_for_hz_v6(hz, self.base_kmax, self.cadence_120);
        let wire_k = compute_wire_k_v6(rtt_p90_ms, hz, self.kmin, self.base_kmax, self.cadence_120);
        let spec_budget = ggpo_spec_budget(hz, rtt_p90_ms, jitter_ms, self.enable_ggpo);
        let effective_k = wire_k.saturating_sub(spec_budget).max(self.kmin);

        Cadence120Decision {
            target_hz: hz,
            wire_k,
            effective_k,
            kmax,
            spec_budget,
            step_budget_ns: step_budget_ns(hz),
        }
    }
}

/// Exact integer-nanosecond game-time accumulator invariant across all `LADDER_120HZ` rungs.
/// Uses `LADDER_LCM_HZ = 1800` sub-ticks per second so 120@120Hz == 60@60Hz == 30@30Hz == 1,000,000,000 ns.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExactGameClock {
    /// Whole simulated seconds elapsed.
    whole_sec: u64,
    /// Fractional sub-ticks in `[0, LADDER_LCM_HZ)` (`1/1800` s exact quantum).
    sub_ticks: u64,
    /// Fallback Bresenham remainder numerator for non-ladder custom tick rates.
    custom_rem: u64,
    /// Exact integer nanosecond accumulator updated on every step.
    elapsed_ns: u64,
    /// Total simulation steps executed.
    steps: u64,
}

impl ExactGameClock {
    /// Const-initialize a zeroed exact game-time clock.
    pub const fn new() -> Self {
        Self { whole_sec: 0, sub_ticks: 0, custom_rem: 0, elapsed_ns: 0, steps: 0 }
    }

    /// Reset clock counters to zero.
    pub fn reset(&mut self) {
        self.whole_sec = 0;
        self.sub_ticks = 0;
        self.custom_rem = 0;
        self.elapsed_ns = 0;
        self.steps = 0;
    }

    /// Advance by one simulation step at `hz` and return the exact integer step delta `dt_ns`.
    pub fn advance(&mut self, hz: u32) -> u64 {
        if hz == 0 {
            return 0;
        }
        let hz_u64 = u64::from(hz);
        let prev_ns = self.elapsed_ns;
        if LADDER_LCM_HZ.is_multiple_of(hz_u64) {
            let delta_sub = LADDER_LCM_HZ / hz_u64;
            let total_sub = self.sub_ticks + delta_sub;
            self.whole_sec = self.whole_sec.saturating_add(total_sub / LADDER_LCM_HZ);
            self.sub_ticks = total_sub % LADDER_LCM_HZ;
            let frac_ns = (self.sub_ticks * NS_PER_SEC) / LADDER_LCM_HZ;
            self.elapsed_ns = self.whole_sec.saturating_mul(NS_PER_SEC).saturating_add(frac_ns);
        } else {
            let q = NS_PER_SEC / hz_u64;
            let r = NS_PER_SEC % hz_u64;
            self.custom_rem += r;
            let extra = if self.custom_rem >= hz_u64 {
                self.custom_rem -= hz_u64;
                1
            } else {
                0
            };
            self.elapsed_ns = self.elapsed_ns.saturating_add(q + extra);
            self.whole_sec = self.elapsed_ns / NS_PER_SEC;
        }
        self.steps = self.steps.saturating_add(1);
        self.elapsed_ns.saturating_sub(prev_ns)
    }

    /// Return total exact elapsed simulated nanoseconds (zero floating-point drift).
    pub const fn elapsed_ns(&self) -> u64 {
        self.elapsed_ns
    }

    /// Return total whole simulated seconds elapsed.
    pub const fn whole_sec(&self) -> u64 {
        self.whole_sec
    }

    /// Return total simulation steps accumulated.
    pub const fn steps(&self) -> u64 {
        self.steps
    }
}

/// Zero-drift integer-nanosecond periodic cadence scheduler driven by `ExactGameClock`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NsCadence {
    /// Period between fires in exact nanoseconds.
    interval_ns: u64,
    /// Next simulated timestamp (ns) at which this cadence becomes due.
    next_due_ns: u64,
    /// Cumulative number of fires emitted.
    fires: u64,
}

impl NsCadence {
    /// Const-initialize a periodic integer-nanosecond cadence firing every `interval_ns`.
    pub const fn new(interval_ns: u64) -> Self {
        let period = if interval_ns == 0 { NS_PER_SEC } else { interval_ns };
        Self { interval_ns: period, next_due_ns: period, fires: 0 }
    }

    /// Reset the cadence anchor to `now_ns`.
    pub fn reset(&mut self, now_ns: u64) {
        self.next_due_ns = now_ns.saturating_add(self.interval_ns);
        self.fires = 0;
    }

    /// Return true once when `elapsed_ns >= next_due_ns` and advance `next_due_ns` with zero drift.
    pub fn poll(&mut self, elapsed_ns: u64) -> bool {
        if elapsed_ns < self.next_due_ns {
            return false;
        }
        self.fires = self.fires.saturating_add(1);
        let mut next = self.next_due_ns.saturating_add(self.interval_ns);
        if next <= elapsed_ns {
            let gap = elapsed_ns - self.next_due_ns;
            let skip = gap / self.interval_ns + 1;
            next = self.next_due_ns.saturating_add(skip.saturating_mul(self.interval_ns));
        }
        self.next_due_ns = next;
        true
    }

    /// Return total fires triggered by this cadence.
    pub const fn fires(&self) -> u64 {
        self.fires
    }
}
