//! Adaptive non-blocking Vulkan present pacer computing optimal low-latency submit deadlines
//! (`target_submit_us`) so GPU queue backpressure never reflects onto `MoveWorker`.

use super::triple_buf::{LATENCY_WINDOW, LatencyRing};

/// Default display refresh rate in Hz when no swapchain cadence has been queried yet.
pub const DEFAULT_REFRESH_HZ: u32 = 60;
/// Floor for adaptive jitter safety margin before vsync in microseconds (0.5 ms).
pub const MIN_SAFETY_MARGIN_US: u64 = 500;
/// Ceiling for adaptive jitter safety margin before vsync in microseconds (4.0 ms).
pub const MAX_SAFETY_MARGIN_US: u64 = 4_000;
/// In-flight swapchain queue depth at or above which backpressure shedding engages.
pub const BACKPRESSURE_QUEUE_LIMIT: u32 = 2;
/// Consecutive calm frames required to clear the backpressure hysteresis latch.
pub const CALM_CLEAR_FRAMES: u32 = 4;

/// Compute display refresh period in microseconds (`1_000_000 / refresh_hz`, floored).
pub const fn frame_period_us(refresh_hz: u32) -> u64 {
    if refresh_hz == 0 { 16_666 } else { 1_000_000u64 / refresh_hz as u64 }
}

/// Output emitted by `PresentPacer::observe` for one presentation cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacingDecision {
    /// Optimal submit offset from refresh start in microseconds (`0` means submit immediately).
    pub target_submit_us: u64,
    /// Required pre-vsync lead time (`estimated_gpu_us + safety_margin_us`) in microseconds.
    pub submit_lead_us: u64,
    /// Adaptive jitter safety headroom derived from `p99 - p50` GPU latency spread.
    pub safety_margin_us: u64,
    /// Observed 99th-percentile GPU present/render duration in microseconds.
    pub gpu_p99_us: u64,
    /// True while GPU queue backpressure is active.
    pub gpu_backpressure: bool,
    /// True when the presentation thread should skip an intermediate present to drain the GPU queue.
    pub should_skip_present: bool,
}

/// Stateful adaptive non-blocking presentation pacer using pure integer microsecond math.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PresentPacer {
    /// Target display refresh rate in Hz.
    refresh_hz: u32,
    /// Display refresh period in microseconds (`1_000_000 / refresh_hz`).
    period_us: u64,
    /// Sliding window of observed GPU submit-to-present latencies in microseconds.
    gpu_ring: LatencyRing<LATENCY_WINDOW>,
    /// True while backpressure hysteresis is latched.
    backpressure: bool,
    /// Consecutive calm frames observed while attempting to leave backpressure.
    calm_streak: u32,
    /// Cumulative intermediate presents skipped to drain GPU queue depth.
    skips: u64,
    /// Most recently computed `target_submit_us`.
    last_target_submit_us: u64,
}

impl PresentPacer {
    /// Const-initialize a present pacer targeting `refresh_hz`.
    pub const fn new(refresh_hz: u32) -> Self {
        let hz = if refresh_hz == 0 { DEFAULT_REFRESH_HZ } else { refresh_hz };
        Self {
            refresh_hz: hz,
            period_us: frame_period_us(hz),
            gpu_ring: LatencyRing::new(),
            backpressure: false,
            calm_streak: 0,
            skips: 0,
            last_target_submit_us: 0,
        }
    }

    /// Update the display refresh rate in Hz and recompute the refresh period.
    pub fn set_refresh_hz(&mut self, refresh_hz: u32) {
        let hz = if refresh_hz == 0 { DEFAULT_REFRESH_HZ } else { refresh_hz };
        self.refresh_hz = hz;
        self.period_us = frame_period_us(hz);
    }

    /// Reset latency history, hysteresis state, and skip counters while keeping `refresh_hz`.
    pub fn reset(&mut self) {
        self.gpu_ring.reset();
        self.backpressure = false;
        self.calm_streak = 0;
        self.skips = 0;
        self.last_target_submit_us = 0;
    }

    /// Configured display refresh rate in Hz.
    pub const fn refresh_hz(&self) -> u32 {
        self.refresh_hz
    }

    /// Configured display refresh period in microseconds.
    pub const fn period_us(&self) -> u64 {
        self.period_us
    }

    /// Most recently computed optimal submit deadline offset in microseconds.
    pub const fn last_target_submit_us(&self) -> u64 {
        self.last_target_submit_us
    }

    /// Cumulative skipped intermediate presents recorded by this pacer.
    pub const fn skips(&self) -> u64 {
        self.skips
    }

    /// True while backpressure hysteresis is currently latched.
    pub const fn in_backpressure(&self) -> bool {
        self.backpressure
    }

    /// Feed one `(gpu_present_us, queue_depth)` measurement and return the optimal non-blocking pacing decision.
    pub fn observe(&mut self, gpu_present_us: u64, queue_depth: u32) -> PacingDecision {
        self.gpu_ring.push(gpu_present_us);
        let p50 = self.gpu_ring.p50_us();
        let p99 = self.gpu_ring.p99_us();
        let ewma = self.gpu_ring.ewma_us();

        let jitter = p99.saturating_sub(p50);
        let raw_margin = jitter.saturating_add(jitter / 4).saturating_add(MIN_SAFETY_MARGIN_US);
        let safety_margin_us = raw_margin.clamp(MIN_SAFETY_MARGIN_US, MAX_SAFETY_MARGIN_US);

        let est_gpu = p99.max(ewma);
        let submit_lead_us = est_gpu.saturating_add(safety_margin_us);

        let overloaded = queue_depth >= BACKPRESSURE_QUEUE_LIMIT
            || gpu_present_us > self.period_us
            || submit_lead_us >= self.period_us;

        if overloaded {
            self.backpressure = true;
            self.calm_streak = 0;
        } else if self.backpressure {
            self.calm_streak = self.calm_streak.saturating_add(1);
            if self.calm_streak >= CALM_CLEAR_FRAMES {
                self.backpressure = false;
                self.calm_streak = 0;
            }
        }

        let severe_gpu = gpu_present_us > self.period_us.saturating_mul(110) / 100;
        let should_skip_present =
            queue_depth >= BACKPRESSURE_QUEUE_LIMIT || (self.backpressure && severe_gpu);
        if should_skip_present {
            self.skips = self.skips.saturating_add(1);
        }

        let target_submit_us = if self.backpressure || submit_lead_us >= self.period_us {
            0
        } else {
            self.period_us.saturating_sub(submit_lead_us)
        };
        self.last_target_submit_us = target_submit_us;

        PacingDecision {
            target_submit_us,
            submit_lead_us,
            safety_margin_us,
            gpu_p99_us: p99,
            gpu_backpressure: self.backpressure,
            should_skip_present,
        }
    }
}

impl Default for PresentPacer {
    /// Default 60 Hz adaptive present pacer.
    fn default() -> Self {
        Self::new(DEFAULT_REFRESH_HZ)
    }
}
