//! M6 Protocol v6 120 Hz Lockstep Cadence, Zero-Drift Integer `dt_ns` Clock & Delta Input Bundling.
//! Switch `X4MP_CADENCE_120`: `0` = off (default), `1` = shadow observe, `2` = active 120 Hz + bundling.

pub mod bundle;
pub mod ladder;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

pub use bundle::{
    BASE_FRAME_LEN, BUNDLE_HEADER_LEN, BUNDLE_MAGIC, BUNDLE_TRAILER_LEN, BUNDLE_VERSION, BundleError,
    BundleReceiver, BundleSender, FLAG_REDUNDANT, InputBundle, InputSample, MAX_BUNDLE_FRAMES,
    MAX_BUNDLE_WIRE_LEN, MAX_DELTA_FRAME_LEN, ReceiveSummary, SINGLE_TICK_PACKET_LEN, crc32_ieee,
};
pub use ladder::{
    Cadence120Controller, Cadence120Decision, DOWN_CONFIRM_WINDOWS, ExactGameClock, KEEP_BUDGET_PCT,
    KMAX_120HZ, KMAX_BASE, KMAX_SCALE_AFTER_HZ, LADDER_120HZ, LADDER_LCM_HZ, MAX_SPEC_BUDGET, NET_MARGIN_MS,
    NS_PER_SEC, NsCadence, PROTO_V6, UP_BUDGET_PCT, UP_CONFIRM_WINDOWS, compute_wire_k_v6, ggpo_spec_budget,
    is_ladder_rung, kmax_for_hz_v6, next_ladder_120hz_up, snap_ladder_120hz, step_budget_ns, step_budget_us,
};

/// Environment variable selecting Protocol v6 120 Hz cadence mode (`0` off, `1` shadow, `2` active).
pub const SWITCH: &CStr = c"X4MP_CADENCE_120";
/// Mode value: 120 Hz cadence and input bundling disabled (default).
pub const MODE_OFF: u8 = 0;
/// Mode value: shadow observe 120 Hz pacing decisions and bundle metrics without raising live rate.
pub const MODE_OBSERVE: u8 = 1;
/// Mode value: active Protocol v6 120 Hz rate ladder, `dt_ns` clock, and delta-bundled UDP inputs.
pub const MODE_ACTIVE: u8 = 2;

/// Sentinel stored in `State::mode_raw` before `X4MP_CADENCE_120` is queried.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live 120 Hz cadence step has executed yet.
const NO_TICK: u64 = u64::MAX;

/// 16-byte aligned static `.bss` runtime state for Protocol v6 120 Hz cadence and delta bundling.
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_CADENCE_120` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Reusable `.bss` wire staging buffer for delta-bundled input encoding (113 bytes).
    wire_buf: Cell<[u8; MAX_BUNDLE_WIRE_LEN]>,
    /// Reusable `.bss` decoded-frame buffer for bundle verification.
    rx_frames: Cell<[[InputSample; MAX_BUNDLE_FRAMES]; 1]>,
    /// Protocol v6 rate controller over `LADDER_120HZ`.
    controller: Cell<[Cadence120Controller; 1]>,
    /// Exact integer-nanosecond game-time clock (`dt_ns` zero-drift accumulator).
    clock: Cell<[ExactGameClock; 1]>,
    /// Local rolling 4-tick delta bundle sender.
    sender: Cell<[BundleSender; 1]>,
    /// Peer bundle receiver with 32-bit ACK bitmask and loss recovery.
    receiver: Cell<[BundleReceiver; 1]>,
    /// Most recent selected target tick rate (`c120_target_hz`).
    target_hz: AtomicU32,
    /// Most recent effective input delay `k` (`c120_k`).
    effective_k: AtomicU32,
    /// Most recent effective `kmax` ceiling (`c120_kmax`).
    kmax: AtomicU32,
    /// Most recent GGPO speculation budget (`c120_spec_budget`).
    spec_budget: AtomicU32,
    /// Cumulative simulation steps clocked (`c120_steps`).
    steps: AtomicU64,
    /// Total exact simulated nanoseconds accumulated (`c120_sim_ns`).
    sim_ns: AtomicU64,
    /// Cumulative input bundles transmitted (`c120_bundles_tx`).
    bundles_tx: AtomicU64,
    /// Cumulative input bundles received (`c120_bundles_rx`).
    bundles_rx: AtomicU64,
    /// Cumulative individual ticks carried across transmitted bundles (`c120_frames_bundled`).
    frames_bundled: AtomicU64,
    /// Cumulative missing ticks recovered on single/multi-packet loss (`c120_loss_recovered`).
    loss_recovered: AtomicU64,
    /// Cumulative wire bytes saved via delta bundling (`c120_bytes_saved`).
    bytes_saved: AtomicU64,
}

impl State {
    /// Const-initialize zeroed runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            wire_buf: Cell::new([0u8; MAX_BUNDLE_WIRE_LEN]),
            rx_frames: Cell::new([[InputSample::EMPTY; MAX_BUNDLE_FRAMES]]),
            controller: Cell::new([Cadence120Controller::new(60, 20, 120, true, true)]),
            clock: Cell::new([ExactGameClock::new()]),
            sender: Cell::new([BundleSender::new(0)]),
            receiver: Cell::new([BundleReceiver::new()]),
            target_hz: AtomicU32::new(60),
            effective_k: AtomicU32::new(1),
            kmax: AtomicU32::new(KMAX_BASE),
            spec_budget: AtomicU32::new(0),
            steps: AtomicU64::new(0),
            sim_ns: AtomicU64::new(0),
            bundles_tx: AtomicU64::new(0),
            bundles_rx: AtomicU64::new(0),
            frames_bundled: AtomicU64::new(0),
            loss_recovered: AtomicU64::new(0),
            bytes_saved: AtomicU64::new(0),
        }
    }
}

/// Process-wide static Protocol v6 120 Hz cadence and input bundling state.
static STATE: State = State::new();

/// Parse `X4MP_CADENCE_120` from length `len` and leading byte `first` (`0..=2`, default `0` off).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_ACTIVE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_CADENCE_120` mode: `0` off (default), `1` observe, `2` active.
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

/// Override cached `X4MP_CADENCE_120` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Feed one `(step_p90_us, rtt_p90_ms, jitter_ms)` window into the runtime 120 Hz controller.
pub fn observe_window(step_p90_us: u64, rtt_p90_ms: u32, jitter_ms: u32) -> Cadence120Decision {
    let dec = STATE.controller.with_mut(|c| c[0].observe(step_p90_us, rtt_p90_ms, jitter_ms));
    STATE.target_hz.store(dec.target_hz, Relaxed);
    STATE.effective_k.store(dec.effective_k, Relaxed);
    STATE.kmax.store(dec.kmax, Relaxed);
    STATE.spec_budget.store(dec.spec_budget, Relaxed);
    dec
}

/// Advance the runtime exact `dt_ns` game-time accumulator by one step at `hz` and return `dt_ns`.
pub fn advance_step_ns(hz: u32) -> u64 {
    let (dt_ns, total_ns, total_steps) = STATE.clock.with_mut(|clk| {
        let dt = clk[0].advance(hz);
        (dt, clk[0].elapsed_ns(), clk[0].steps())
    });
    STATE.steps.store(total_steps, Relaxed);
    STATE.sim_ns.store(total_ns, Relaxed);
    dt_ns
}

/// Record a local input sample and encode a redundant 1..=4 tick delta bundle into `out`.
pub fn emit_input_bundle(sample: InputSample, out: &mut [u8]) -> Result<usize, BundleError> {
    let (ack_seq, ack_mask) = STATE.receiver.with_mut(|r| r[0].ack_state());
    let (wire_len, tx_count, saved) = STATE.sender.with_mut(|s| {
        s[0].push_input(sample);
        let len = s[0].emit_bundle(ack_seq, ack_mask, out)?;
        Ok((len, s[0].bundles_tx(), s[0].bytes_saved()))
    })?;
    STATE.bundles_tx.store(tx_count, Relaxed);
    STATE.frames_bundled.fetch_add(1, Relaxed);
    STATE.bytes_saved.store(saved, Relaxed);
    Ok(wire_len)
}

/// Receive and decode an incoming UDP delta bundle into `out_frames`, updating ACK and loss recovery telemetry.
pub fn receive_input_bundle(
    data: &[u8],
    out_frames: &mut [InputSample; MAX_BUNDLE_FRAMES],
) -> Result<ReceiveSummary, BundleError> {
    let (summary, rx_count, recovered) = STATE.receiver.with_mut(|r| {
        let sum = r[0].receive(data, out_frames)?;
        Ok((sum, r[0].bundles_rx(), r[0].loss_recovered()))
    })?;
    STATE.bundles_rx.store(rx_count, Relaxed);
    STATE.loss_recovered.store(recovered, Relaxed);
    Ok(summary)
}

/// Step the 120 Hz exact `dt_ns` clock, rate ladder controller, and delta input bundler at a step boundary.
pub fn on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let prev = STATE.last_tick.get();
    if tick != 0 && prev == tick {
        return 0;
    }
    STATE.last_tick.set(tick);

    let raw_hz = if dt_us != 0 { (1_000_000u32 / dt_us).clamp(20, 120) } else { 60 };
    let hz = snap_ladder_120hz(raw_hz, 20, 120);
    let _ = advance_step_ns(hz);

    if prev == NO_TICK || tick.is_multiple_of(16) {
        let _ = observe_window(busy_us.max(500), 12, 3);
    }

    let sample = InputSample {
        tick,
        player_slot: 0,
        buttons: (tick & 0x0f) as u32,
        axes: [(tick % 32) as i16, 0, 0, 0, 0, 0],
        cmd_hash: 0,
    };
    STATE.wire_buf.with_mut(|wire| {
        if let Ok(len) = emit_input_bundle(sample, wire) {
            STATE.rx_frames.with_mut(|rx| {
                let _ = receive_input_bundle(&wire[..len], &mut rx[0]);
            });
        }
    });
    1
}

/// Reset runtime 120 Hz cadence, clock, and bundle state at gate shutdown; always returns `true`.
pub fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.controller.with_mut(|c| c[0] = Cadence120Controller::new(60, 20, 120, true, true));
    STATE.clock.with_mut(|clk| clk[0].reset());
    STATE.sender.with_mut(|s| s[0].reset());
    STATE.receiver.with_mut(|r| r[0].reset());
    STATE.target_hz.store(60, Relaxed);
    STATE.effective_k.store(1, Relaxed);
    STATE.kmax.store(KMAX_BASE, Relaxed);
    STATE.spec_budget.store(0, Relaxed);
    STATE.steps.store(0, Relaxed);
    STATE.sim_ns.store(0, Relaxed);
    STATE.bundles_tx.store(0, Relaxed);
    STATE.bundles_rx.store(0, Relaxed);
    STATE.frames_bundled.store(0, Relaxed);
    STATE.loss_recovered.store(0, Relaxed);
    STATE.bytes_saved.store(0, Relaxed);
    true
}

/// Append `c120_*` telemetry fields to the perf status row once `X4MP_CADENCE_120` has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("c120_mode", u32::from(m));
    row.uint("c120_target_hz", STATE.target_hz.load(Relaxed));
    row.uint("c120_k", STATE.effective_k.load(Relaxed));
    row.uint("c120_kmax", STATE.kmax.load(Relaxed));
    row.uint("c120_spec_budget", STATE.spec_budget.load(Relaxed));
    row.u64("c120_steps", STATE.steps.load(Relaxed));
    row.u64("c120_sim_ns", STATE.sim_ns.load(Relaxed));
    row.u64("c120_bundles_tx", STATE.bundles_tx.load(Relaxed));
    row.u64("c120_bundles_rx", STATE.bundles_rx.load(Relaxed));
    row.u64("c120_frames_bundled", STATE.frames_bundled.load(Relaxed));
    row.u64("c120_loss_recovered", STATE.loss_recovered.load(Relaxed));
    row.u64("c120_bytes_saved", STATE.bytes_saved.load(Relaxed));
}
