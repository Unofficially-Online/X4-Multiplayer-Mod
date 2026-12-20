//! Pure `core` unit tests for `perf/cadence_120`: Protocol v6 120 Hz ladder & dynamic `kmax`,
//! zero-drift integer `dt_ns` game-time invariance, and delta-bundled UDP input loss recovery.

use super::bundle::{
    BundleError, BundleReceiver, BundleSender, FLAG_REDUNDANT, InputBundle, InputSample, MAX_BUNDLE_FRAMES,
    MAX_BUNDLE_WIRE_LEN, SINGLE_TICK_PACKET_LEN,
};
use super::ladder::{
    Cadence120Controller, ExactGameClock, KMAX_120HZ, KMAX_BASE, LADDER_120HZ, MAX_SPEC_BUDGET, NS_PER_SEC,
    NsCadence, UP_CONFIRM_WINDOWS, compute_wire_k_v6, ggpo_spec_budget, kmax_for_hz_v6,
};
use super::{MODE_ACTIVE, MODE_OBSERVE, MODE_OFF, parse_mode};

/// Build a deterministic `InputSample` for `tick` with smooth axis motion.
const fn make_input(tick: u64, slot: u8, buttons: u32, pitch: i16, cmd_hash: u32) -> InputSample {
    InputSample { tick, player_slot: slot, buttons, axes: [1000, pitch, -250, 0, 50, -50], cmd_hash }
}

/// Verify switch parsing defaults to OFF and rejects invalid text fail-closed.
#[test]
fn switch_parse_mode_defaults_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_OBSERVE);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'5'), MODE_OFF);
    assert_eq!(parse_mode(3, b'2'), MODE_OFF);
}

/// Verify Protocol v6 `kmax` scaling up to 20, 150 ms RTT at 120 Hz, and GGPO 1-2 step speculation budget.
#[test]
fn protocol_v6_ladder_kmax_and_150ms_rtt_at_120hz() {
    assert_eq!(LADDER_120HZ, [20, 25, 30, 40, 45, 50, 60, 75, 90, 120]);
    assert_eq!(kmax_for_hz_v6(30, KMAX_BASE, true), 8);
    assert_eq!(kmax_for_hz_v6(40, KMAX_BASE, true), 8);
    assert_eq!(kmax_for_hz_v6(60, KMAX_BASE, true), 12);
    assert_eq!(kmax_for_hz_v6(75, KMAX_BASE, true), 15);
    assert_eq!(kmax_for_hz_v6(90, KMAX_BASE, true), 18);
    assert_eq!(kmax_for_hz_v6(120, KMAX_BASE, true), KMAX_120HZ);
    assert_eq!(KMAX_120HZ, 20);

    // 150 ms RTT at 120 Hz: ceil(150 * 120 / 1000) + 1 = 19 <= 20.
    let wire_k = compute_wire_k_v6(150, 120, 1, KMAX_BASE, true);
    assert_eq!(wire_k, 19);
    assert_eq!(ggpo_spec_budget(120, 150, 10, true), MAX_SPEC_BUDGET);
    assert_eq!(ggpo_spec_budget(60, 80, 10, true), 1);
    assert_eq!(ggpo_spec_budget(120, 150, 10, false), 0);

    // Controller ramps cleanly 60 -> 75 -> 90 -> 120 Hz at 150 ms RTT when step time is 5_000 us.
    let mut ctrl = Cadence120Controller::new(60, 20, 120, true, true);
    let mut dec = ctrl.observe(5_000, 150, 10);
    for _ in 0..(UP_CONFIRM_WINDOWS * 4) {
        dec = ctrl.observe(5_000, 150, 10);
    }
    assert_eq!(dec.target_hz, 120);
    assert_eq!(dec.wire_k, 19);
    assert_eq!(dec.spec_budget, 2);
    assert_eq!(dec.effective_k, 17);
    assert_eq!(dec.kmax, 20);

    // CPU spike to 12_000 us (exceeds 120 Hz budget of 8_333 us) steps down smoothly after confirmation.
    let _ = ctrl.observe(12_000, 150, 10);
    let down = ctrl.observe(12_000, 150, 10);
    assert!(down.target_hz <= 75);
}

/// Prove exact zero-drift `dt_ns` invariance across EVERY rung of `LADDER_120HZ` and mid-second switches.
#[test]
fn exact_game_clock_zero_drift_across_all_rungs() {
    for &hz in &LADDER_120HZ {
        let mut clk = ExactGameClock::new();
        let mut cadence = NsCadence::new(NS_PER_SEC / 2); // 0.5 s mod cadence
        let mut dt_sum = 0u64;
        // Simulate 60 full game-seconds (1 game-minute) at this rung.
        let total_steps = u64::from(hz) * 60;
        for _ in 0..total_steps {
            let dt = clk.advance(hz);
            dt_sum += dt;
            let _ = cadence.poll(clk.elapsed_ns());
        }
        assert_eq!(clk.elapsed_ns(), 60 * NS_PER_SEC);
        assert_eq!(dt_sum, 60 * NS_PER_SEC);
        assert_eq!(clk.whole_sec(), 60);
        assert_eq!(cadence.fires(), 120);
    }

    // Verify 120@120Hz == 60@60Hz == 30@30Hz == 1_000_000_000 ns and mid-second 60->120Hz transition!
    let mut mixed = ExactGameClock::new();
    for _ in 0..30 {
        let _ = mixed.advance(60);
    }
    assert_eq!(mixed.elapsed_ns(), 500_000_000);
    for _ in 0..60 {
        let _ = mixed.advance(120);
    }
    assert_eq!(mixed.elapsed_ns(), NS_PER_SEC);
}

/// Verify compact delta encoding/decoding round-trips bit-for-bit and rejects corrupted packets.
#[test]
fn input_bundle_delta_round_trip_and_crc_verification() {
    let frames = [
        make_input(100, 2, 0x05, 120, 0),
        make_input(101, 2, 0x05, 120, 0), // identical -> 1-byte delta!
        make_input(102, 2, 0x05, 124, 0), // only pitch changed -> 3-byte delta!
        make_input(103, 2, 0x07, 124, 0xabcd_1234),
    ];
    let bundle = InputBundle::from_slice(42, 40, 0b1011, FLAG_REDUNDANT, &frames).expect("build bundle");
    let mut wire = [0u8; MAX_BUNDLE_WIRE_LEN];
    let len = bundle.encode(&mut wire).expect("encode");

    // 4 ticks bundled with deltas must be far smaller than 4 separate single-tick UDP packets (200 B).
    assert!(len < 4 * SINGLE_TICK_PACKET_LEN / 2);

    let decoded = InputBundle::decode(&wire[..len]).expect("decode");
    assert_eq!(decoded.packet_seq, 42);
    assert_eq!(decoded.ack_seq, 40);
    assert_eq!(decoded.ack_mask, 0b1011);
    assert_eq!(decoded.frames_slice(), &frames);

    // Flipping any byte must fail closed with ChecksumMismatch.
    wire[len / 2] ^= 0x01;
    assert_eq!(InputBundle::decode(&wire[..len]), Err(BundleError::ChecksumMismatch));
}

/// Prove redundant 4-tick bundling recovers single and double UDP packet loss with zero stall and exact ACKs.
#[test]
fn redundant_bundle_recovers_packet_loss_without_stalling() {
    let mut sender = BundleSender::new(1);
    let mut receiver = BundleReceiver::new();
    let mut wire = [0u8; MAX_BUNDLE_WIRE_LEN];
    let mut out = [InputSample::EMPTY; MAX_BUNDLE_FRAMES];
    let mut received_ticks = [0u64; 10];
    let mut rx_count = 0usize;

    for tick in 1..=8u64 {
        let sample = make_input(tick, 1, (tick as u32) & 3, (tick as i16) * 10, 0);
        sender.push_input(sample);
        let (ack_seq, ack_mask) = receiver.ack_state();
        let len = sender.emit_bundle(ack_seq, ack_mask, &mut wire).expect("emit");

        // Drop UDP packet #3 (single loss) and packets #5 + #6 (double consecutive loss)!
        if tick == 3 || tick == 5 || tick == 6 {
            continue;
        }
        let sum = receiver.receive(&wire[..len], &mut out).expect("receive");
        for item in &out[..sum.new_frames] {
            received_ticks[rx_count] = item.tick;
            rx_count += 1;
        }
        if tick == 4 {
            assert_eq!(sum.new_frames, 2);
            assert_eq!(sum.recovered_on_loss, 1);
        }
        if tick == 7 {
            assert_eq!(sum.new_frames, 3);
            assert_eq!(sum.recovered_on_loss, 2);
        }
    }

    // All 8 ticks arrived in exact contiguous order despite 3 dropped UDP packets!
    assert_eq!(&received_ticks[..rx_count], &[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(receiver.loss_recovered(), 3);
    assert!(receiver.is_seq_acked(1));
    assert!(receiver.is_seq_acked(2));
    assert!(!receiver.is_seq_acked(3));
    assert!(receiver.is_seq_acked(4));
    assert!(!receiver.is_seq_acked(5));
    assert!(!receiver.is_seq_acked(6));
    assert!(receiver.is_seq_acked(7));
    assert!(receiver.is_seq_acked(8));
    assert!(sender.bytes_saved() > 0);
}

/// Verify runtime `cadence_120` entrypoints, `restore()`, and `c120_*` status row fields.
#[test]
fn runtime_api_and_status_row_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_ACTIVE);
        assert_eq!(super::mode(), MODE_ACTIVE);
        let dec = super::observe_window(4_000, 100, 8);
        assert!(dec.target_hz >= 60);
        for _ in 0..120 {
            let _ = super::advance_step_ns(120);
        }
        let mut wire = [0u8; MAX_BUNDLE_WIRE_LEN];
        let len = super::emit_input_bundle(make_input(1, 0, 1, 10, 0), &mut wire).expect("emit");
        let mut out = [InputSample::EMPTY; MAX_BUNDLE_FRAMES];
        let sum = super::receive_input_bundle(&wire[..len], &mut out).expect("recv");
        assert_eq!(sum.new_frames, 1);

        let mut buf = [0u8; 512];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert!(text.contains("c120_mode=2"));
        assert!(text.contains("c120_sim_ns=1000000000"));
        assert!(text.contains("c120_bundles_tx=1"));
        assert!(text.contains("c120_bundles_rx=1"));
        assert!(super::restore());
        super::set_mode(MODE_OFF);
    });
}
