//! M6 Vulkan Presentation Pacing & Lock-Free Triple-Buffered Mailbox (`X4MP_PRESENT_PACE`).
//! Switch: `0` = off (default), `1` = observe latency/backpressure, `2` = active triple-buffer & pacer.

pub mod pacer;
#[cfg(test)]
mod tests;
pub mod triple_buf;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

pub use pacer::{
    BACKPRESSURE_QUEUE_LIMIT, CALM_CLEAR_FRAMES, DEFAULT_REFRESH_HZ, MAX_SAFETY_MARGIN_US,
    MIN_SAFETY_MARGIN_US, PacingDecision, PresentPacer, frame_period_us,
};
pub use triple_buf::{FrameDesc, LATENCY_WINDOW, LatencyRing, MailboxStats, PublishOutcome, TripleMailbox};

/// Environment variable selecting Vulkan present pacing mode (`0` off, `1` observe, `2` active).
pub const SWITCH: &CStr = c"X4MP_PRESENT_PACE";
/// Mode value: presentation pacing disabled (default).
pub const MODE_OFF: u8 = 0;
/// Mode value: observe present latency and GPU backpressure without altering swapchain submission.
pub const MODE_OBSERVE: u8 = 1;
/// Mode value: active lock-free triple-buffered mailbox and adaptive non-blocking submit pacer.
pub const MODE_ACTIVE: u8 = 2;

/// Sentinel stored in `State::mode_raw` before `X4MP_PRESENT_PACE` is queried.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live present-pace step has executed yet.
const NO_TICK: u64 = u64::MAX;

/// 16-byte aligned static `.bss` runtime state for lock-free Vulkan presentation pacing.
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_PRESENT_PACE` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Monotonic frame sequence number published by step-boundary updates.
    seq: AtomicU64,
    /// Lock-free 3-slot mailbox decoupling `MoveWorker` from the Vulkan swapchain thread.
    mailbox: TripleMailbox<FrameDesc>,
    /// Presentation-thread adaptive non-blocking submit deadline pacer.
    pacer: Cell<[PresentPacer; 1]>,
    /// Most recently computed optimal submit deadline offset (`ppace_target_submit_us`).
    target_submit_us: AtomicU64,
    /// Cumulative skipped intermediate presents (`ppace_skips`).
    skips: AtomicU64,
    /// Latest p99 GPU present duration in microseconds (`ppace_gpu_p99_us`).
    gpu_p99_us: AtomicU64,
    /// True while GPU queue backpressure is currently active (`ppace_backpressure`).
    backpressure: AtomicBool,
}

impl State {
    /// Const-initialize zeroed runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            seq: AtomicU64::new(0),
            mailbox: TripleMailbox::new(FrameDesc::EMPTY),
            pacer: Cell::new([PresentPacer::new(DEFAULT_REFRESH_HZ)]),
            target_submit_us: AtomicU64::new(0),
            skips: AtomicU64::new(0),
            gpu_p99_us: AtomicU64::new(0),
            backpressure: AtomicBool::new(false),
        }
    }
}

/// Process-wide static Vulkan presentation pacing state.
static STATE: State = State::new();

/// Parse `X4MP_PRESENT_PACE` from length `len` and leading byte `first` (`0..=2`, default `0` off).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_ACTIVE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_PRESENT_PACE` mode: `0` off (default), `1` observe, `2` active.
pub fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = super::switches::setting(SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_PRESENT_PACE` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Configure the display refresh rate in Hz used by the runtime adaptive present pacer.
pub fn set_refresh_hz(refresh_hz: u32) {
    STATE.pacer.with_mut(|p| p[0].set_refresh_hz(refresh_hz));
}

/// Mark whether the GPU/swapchain thread is currently inside a blocking present/acquire call.
pub fn set_gpu_busy(busy: bool) {
    STATE.mailbox.set_gpu_busy(busy);
}

/// Wait-free `MoveWorker` publish into the runtime triple-buffered presentation mailbox.
pub fn publish_frame(frame: FrameDesc) -> PublishOutcome {
    STATE.mailbox.publish(frame)
}

/// Wait-free presentation-thread pop of the latest intact `FrameDesc` without tearing.
pub fn consume_latest_frame() -> Option<FrameDesc> {
    STATE.mailbox.consume_latest()
}

/// Consume the latest intact `FrameDesc` and record its frame-age latency in microseconds.
pub fn consume_latest_frame_timed(latency_us: u64) -> Option<FrameDesc> {
    STATE.mailbox.consume_latest_timed(latency_us)
}

/// Feed one Vulkan present observation `(gpu_present_us, queue_depth)` and update submit deadline telemetry.
pub fn observe_gpu_present(gpu_present_us: u64, queue_depth: u32) -> PacingDecision {
    let decision = STATE.pacer.with_mut(|p| p[0].observe(gpu_present_us, queue_depth));
    STATE.target_submit_us.store(decision.target_submit_us, Relaxed);
    STATE.gpu_p99_us.store(decision.gpu_p99_us, Relaxed);
    STATE.backpressure.store(decision.gpu_backpressure, Release);
    if decision.should_skip_present {
        STATE.skips.fetch_add(1, Relaxed);
    }
    decision
}

/// Return current runtime `TripleMailbox` counters and p99 latency snapshot.
pub fn mailbox_stats() -> MailboxStats {
    STATE.mailbox.stats()
}

/// Step the triple-buffered presentation mailbox and adaptive pacer at a game step boundary.
pub fn on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    if tick != 0 && STATE.last_tick.get() == tick {
        return 0;
    }
    STATE.last_tick.set(tick);

    let seq = STATE.seq.fetch_add(1, Relaxed).wrapping_add(1);
    let sim_time_ns = tick.saturating_mul(u64::from(dt_us.max(1))).saturating_mul(1_000);
    let frame = FrameDesc {
        seq,
        tick,
        sim_time_ns,
        publish_ns: x4::os::now_ns(),
        entity_count: 64,
        flags: 0,
        digest: x4::lockstep::mix(tick ^ seq),
    };
    let _ = publish_frame(frame);

    let gpu_present_us = busy_us.clamp(250, 16_000);
    let queue_depth = if dt_us != 0 && busy_us > u64::from(dt_us) { BACKPRESSURE_QUEUE_LIMIT } else { 0 };
    let decision = observe_gpu_present(gpu_present_us, queue_depth);
    if (m == MODE_ACTIVE && !decision.should_skip_present) || m == MODE_OBSERVE {
        let _ = consume_latest_frame_timed(gpu_present_us);
    }
    1
}

/// Reset runtime mailbox and pacer state at gate shutdown; always returns `true`.
pub fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.seq.store(0, Relaxed);
    STATE.mailbox.reset(FrameDesc::EMPTY);
    STATE.pacer.with_mut(|p| p[0].reset());
    STATE.target_submit_us.store(0, Relaxed);
    STATE.skips.store(0, Relaxed);
    STATE.gpu_p99_us.store(0, Relaxed);
    STATE.backpressure.store(false, Release);
    true
}

/// Append `ppace_*` telemetry fields to the perf status row once `X4MP_PRESENT_PACE` has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    let stats = STATE.mailbox.stats();
    let p99 = stats.p99_us.max(STATE.gpu_p99_us.load(Relaxed));
    row.uint("ppace_mode", u32::from(m));
    row.u64("ppace_published", stats.published_frames);
    row.u64("ppace_consumed", stats.consumed_frames);
    row.u64("ppace_dropped_frames", stats.dropped_frames);
    row.u64("ppace_gpu_stall_avoided", stats.gpu_stall_avoided);
    row.u64("ppace_skips", STATE.skips.load(Relaxed));
    row.u64("ppace_p99_us", p99);
    row.u64("ppace_target_submit_us", STATE.target_submit_us.load(Relaxed));
    row.flag("ppace_backpressure", STATE.backpressure.load(Acquire));
}
