//! Pure `core` unit tests for `perf/present_pace`: lock-free triple-buffer slot disjointness,
//! tear-free newest-frame delivery, stall avoidance counters, exact p99 latency, and adaptive pacing.

use super::pacer::{CALM_CLEAR_FRAMES, MIN_SAFETY_MARGIN_US, PresentPacer, frame_period_us};
use super::triple_buf::{FrameDesc, LatencyRing, TripleMailbox};
use super::{MODE_ACTIVE, MODE_OBSERVE, MODE_OFF, parse_mode};

/// Build a self-consistent test `FrameDesc` whose fields cross-check for zero tearing.
const fn make_frame(seq: u64) -> FrameDesc {
    FrameDesc {
        seq,
        tick: seq * 2,
        sim_time_ns: seq * 8_333_333,
        publish_ns: seq * 10_000,
        entity_count: (seq as u32) + 100,
        flags: (seq as u32) & 0x0f,
        digest: seq.wrapping_mul(0x9e37_79b9_7f4a_7c15),
    }
}

/// Assert that `(p, m, c)` is a permutation of `{0, 1, 2}`.
fn assert_disjoint_slots(slots: (u8, u8, u8)) {
    let (p, m, c) = slots;
    assert!(p < 3 && m < 3 && c < 3);
    assert_ne!(p, m);
    assert_ne!(p, c);
    assert_ne!(m, c);
}

/// Verify switch parsing defaults to OFF and rejects invalid values fail-closed.
#[test]
fn switch_parse_mode_defaults_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_OBSERVE);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'9'), MODE_OFF);
    assert_eq!(parse_mode(2, b'1'), MODE_OFF);
}

/// Prove producer never blocks under GPU backpressure and consumer always gets the newest intact frame.
#[test]
fn triple_mailbox_never_blocks_and_delivers_latest_without_tearing() {
    let mb = TripleMailbox::<FrameDesc>::new(FrameDesc::EMPTY);
    assert_disjoint_slots(mb.slot_indices());
    assert!(mb.consume_latest().is_none());

    // Simulate GPU stuck inside vkQueuePresentKHR while MoveWorker runs 10 simulation steps.
    mb.set_gpu_busy(true);
    for seq in 1..=10 {
        let out = mb.publish(make_frame(seq));
        assert_disjoint_slots(mb.slot_indices());
        assert_eq!(out.superseded_older, seq > 1);
        assert!(out.stall_avoided);
    }
    mb.set_gpu_busy(false);

    // Consumer pops once and must receive frame 10 completely intact, skipping stale 1..=9.
    let latest = mb.consume_latest_timed(1_450).expect("latest frame");
    assert_disjoint_slots(mb.slot_indices());
    assert_eq!(latest, make_frame(10));
    assert_eq!(mb.current_consumer_frame(), make_frame(10));

    // No newer frame was published, so a second immediate consume returns None.
    assert!(mb.consume_latest().is_none());

    let stats = mb.stats();
    assert_eq!(stats.published_frames, 10);
    assert_eq!(stats.consumed_frames, 1);
    assert_eq!(stats.dropped_frames, 9);
    assert_eq!(stats.gpu_stall_avoided, 10);
    assert_eq!(stats.p99_us, 1_450);
}

/// Verify strict slot disjointness and monotonic tear-free sequences across 200 mixed interleavings.
#[test]
fn triple_mailbox_preserves_disjoint_slots_across_interleavings() {
    let mb = TripleMailbox::<FrameDesc>::new(FrameDesc::EMPTY);
    let mut last_seq = 0u64;
    for step in 1..=200u64 {
        let _ = mb.publish(make_frame(step));
        assert_disjoint_slots(mb.slot_indices());
        // Consume on irregular cadence to exercise every slot rotation permutation.
        if step % 3 == 0 || step % 7 == 0 {
            let frame = mb.consume_latest_timed(500 + (step % 17) * 100).expect("frame");
            assert_disjoint_slots(mb.slot_indices());
            assert_eq!(frame, make_frame(frame.seq));
            assert!(frame.seq > last_seq);
            last_seq = frame.seq;
        }
    }
    assert!(mb.stats().p99_us >= 1_900);
}

/// Verify `LatencyRing` computes exact `p50_us`, `p99_us`, and integer EWMA without heap allocation.
#[test]
fn latency_ring_exact_percentiles() {
    let mut ring = LatencyRing::<64>::new();
    for i in 1..=64u64 {
        ring.push(i * 100);
    }
    assert_eq!(ring.len(), 64);
    assert_eq!(ring.p50_us(), 3_200);
    assert_eq!(ring.p99_us(), 6_400);
    assert!(ring.ewma_us() > 5_000);
}

/// Verify `PresentPacer` computes optimal low-latency `target_submit_us` and sheds GPU backpressure cleanly.
#[test]
fn present_pacer_target_deadline_and_backpressure_hysteresis() {
    let mut pacer = PresentPacer::new(120);
    assert_eq!(pacer.period_us(), frame_period_us(120));
    assert_eq!(pacer.period_us(), 8_333);

    // Steady low GPU load (2_500 us) at 120 Hz -> low jitter, submit offset ~5_333 us into period.
    let mut dec = pacer.observe(2_500, 0);
    for _ in 0..8 {
        dec = pacer.observe(2_500, 0);
    }
    assert!(!dec.gpu_backpressure);
    assert!(!dec.should_skip_present);
    assert_eq!(dec.safety_margin_us, MIN_SAFETY_MARGIN_US);
    assert_eq!(dec.submit_lead_us, 3_000);
    assert_eq!(dec.target_submit_us, 8_333 - 3_000);

    // Sudden GPU spike + swapchain queue depth 2 triggers backpressure and skip immediately.
    let spike = pacer.observe(11_000, 2);
    assert!(spike.gpu_backpressure);
    assert!(spike.should_skip_present);
    assert_eq!(spike.target_submit_us, 0);
    assert_eq!(pacer.skips(), 1);

    // Resetting pacer or letting window clear with calm frames clears backpressure after CALM_CLEAR_FRAMES.
    let mut pacer2 = PresentPacer::new(60);
    let _ = pacer2.observe(4_000, 2);
    assert!(pacer2.in_backpressure());
    for _ in 0..(CALM_CLEAR_FRAMES - 1) {
        let d = pacer2.observe(4_000, 0);
        assert!(d.gpu_backpressure);
    }
    let cleared = pacer2.observe(4_000, 0);
    assert!(!cleared.gpu_backpressure);
    assert!(cleared.target_submit_us > 10_000);
}

/// Verify runtime `present_pace` entrypoints, `restore()`, and `ppace_*` status row fields.
#[test]
fn runtime_api_and_status_row_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_ACTIVE);
        assert_eq!(super::mode(), MODE_ACTIVE);
        super::set_refresh_hz(120);
        super::set_gpu_busy(true);
        let _ = super::publish_frame(make_frame(1));
        let _ = super::publish_frame(make_frame(2));
        super::set_gpu_busy(false);
        assert_eq!(super::consume_latest_frame_timed(1_100), Some(make_frame(2)));
        let dec = super::observe_gpu_present(2_000, 0);
        assert_eq!(dec.target_submit_us, 8_333 - 2_500);

        let mut buf = [0u8; 512];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert!(text.contains("ppace_mode=2"));
        assert!(text.contains("ppace_dropped_frames=1"));
        assert!(text.contains("ppace_gpu_stall_avoided=2"));
        assert!(text.contains("ppace_p99_us=2000"));
        assert!(text.contains("ppace_target_submit_us=5833"));
        assert!(super::restore());
        super::set_mode(MODE_OFF);
    });
}
