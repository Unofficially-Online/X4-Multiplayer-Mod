//! Pure `core` unit tests for `perf/speculate`: steady-input zero-rollback confirmation,
//! mid-flight mispredict rollback to exact saved bank index, depth-cap fail-closed behavior, and switch parsing.

use super::predictor::{InputFrame, InputPredictor};
use super::ring::{MAX_DEPTH, RollbackAction, SpecRing};
use super::{MODE_ACTIVE, MODE_OFF, MODE_SHADOW, mode_of};

/// Verify steady remote inputs confirm with zero rollbacks (`spec_hits == N`, `spec_rollbacks == 0`).
#[test]
fn steady_inputs_confirm_with_zero_rollbacks() {
    let steady_hash = 0x9100_0000_0000_0042_u64;
    let mut predictor = InputPredictor::<16>::new();
    predictor.record_slot(1, steady_hash);

    let mut ring = SpecRing::<MAX_DEPTH>::with_confirmed_tick(0);
    let mut bank_idx = 0usize;
    let total_steps = 16u64;

    for tick in 1..=total_steps {
        let predicted = predictor.predict(1, tick);
        assert!(ring.begin_speculative_step(bank_idx, predicted));
        assert_eq!(ring.depth(), 1);
        assert_eq!(ring.spec_tick(), tick);

        // Simulate flip to write bank while remote packet is in flight, then confirm identical input.
        bank_idx ^= 1;
        let confirmed = InputFrame::new(tick, 1u16 << 1, steady_hash);
        assert!(predictor.reconcile(confirmed));
        assert_eq!(ring.confirm_or_rollback(confirmed), RollbackAction::ConfirmedNoop);
        assert_eq!(ring.depth(), 0);
        assert_eq!(ring.confirmed_tick(), tick);
    }

    assert_eq!(ring.spec_steps(), total_steps);
    assert_eq!(ring.spec_hits(), total_steps);
    assert_eq!(ring.spec_rollbacks(), 0);
    assert_eq!(ring.spec_max_depth(), 1);
    assert_eq!(predictor.hits(), total_steps);
    assert_eq!(predictor.mispredicts(), 0);
}

/// Verify a mid-flight remote input change triggers exact `RollbackTo { tick, bank_idx }` to the last confirmed bank.
#[test]
fn mid_flight_input_change_triggers_exact_rollback() {
    let hold_hash = 0xA100_0000_0000_0011_u64;
    let changed_hash = 0xB200_0000_0000_0099_u64;
    let mut predictor = InputPredictor::<16>::new();
    predictor.record_slot(2, hold_hash);

    let mut ring = SpecRing::<MAX_DEPTH>::with_confirmed_tick(0);
    let mut active_bank = 0usize;

    // Advance 3 confirmed ticks (bank flips: 0->1 at t1, 1->0 at t2, 0->1 at t3).
    for tick in 1..=3 {
        let pred = predictor.predict(2, tick);
        assert!(ring.begin_speculative_step(active_bank, pred));
        active_bank ^= 1;
        let real = InputFrame::new(tick, 1u16 << 2, hold_hash);
        assert!(predictor.reconcile(real));
        assert_eq!(ring.confirm_or_rollback(real), RollbackAction::ConfirmedNoop);
    }
    assert_eq!(ring.confirmed_tick(), 3);
    assert_eq!(active_bank, 1);

    // Speculate 2 steps ahead: tick 4 saves confirmed bank 1, tick 5 saves speculative bank 0.
    let pred4 = predictor.predict(2, 4);
    assert!(ring.begin_speculative_step(active_bank, pred4));
    active_bank ^= 1; // now 0
    let pred5 = predictor.predict(2, 5);
    assert!(ring.begin_speculative_step(active_bank, pred5));
    assert_eq!(ring.depth(), 2);
    assert_eq!(ring.spec_tick(), 5);
    assert_eq!(ring.spec_max_depth(), 2);

    // Remote player changed input on tick 4: must roll back to tick 3, bank_idx 1, replay from tick 4.
    let real4 = InputFrame::new(4, 1u16 << 2, changed_hash);
    assert!(!predictor.reconcile(real4));
    let action = ring.confirm_or_rollback(real4);
    assert_eq!(action, RollbackAction::RollbackTo { tick: 3, bank_idx: 1, replay_from_tick: 4 });
    assert_eq!(ring.confirmed_tick(), 3);
    assert_eq!(ring.spec_tick(), 3);
    assert_eq!(ring.depth(), 0);
    assert_eq!(ring.spec_rollbacks(), 1);
    assert_eq!(predictor.mispredicts(), 1);

    // Restoring active_bank = 1 and re-stepping tick 4 with confirmed input succeeds cleanly.
    let restored_bank = match action {
        RollbackAction::RollbackTo { bank_idx, .. } => bank_idx,
        _ => unreachable!(),
    };
    assert_eq!(restored_bank, 1);
    assert!(ring.begin_speculative_step(restored_bank, real4));
    assert_eq!(ring.confirm_or_rollback(real4), RollbackAction::ConfirmedNoop);
    assert_eq!(ring.confirmed_tick(), 4);
    assert_eq!(predictor.predict(2, 5).hash, changed_hash);
}

/// Verify depth cap fails closed at `MAX_DEPTH` without corrupting confirmed or queued speculative state.
#[test]
fn depth_cap_fails_closed_without_corrupting_confirmed_state() {
    let input_hash = 0xC300_0000_0000_0077_u64;
    let mut ring = SpecRing::<MAX_DEPTH>::with_confirmed_tick(10);

    for offset in 0..MAX_DEPTH {
        let tick = 11 + offset as u64;
        let bank_idx = offset & 1;
        assert!(ring.begin_speculative_step(bank_idx, InputFrame::new(tick, 0b0011, input_hash)));
    }
    assert_eq!(ring.depth(), MAX_DEPTH);
    assert_eq!(ring.confirmed_tick(), 10);
    assert_eq!(ring.spec_tick(), 10 + MAX_DEPTH as u64);

    // Attempting one more speculative step beyond MAX_DEPTH must fail closed and leave state untouched.
    let overflow_tick = 11 + MAX_DEPTH as u64;
    assert!(!ring.begin_speculative_step(0, InputFrame::new(overflow_tick, 0b0011, input_hash)));
    assert_eq!(ring.depth(), MAX_DEPTH);
    assert_eq!(ring.confirmed_tick(), 10);
    assert_eq!(ring.spec_tick(), 10 + MAX_DEPTH as u64);
    assert_eq!(ring.spec_steps(), MAX_DEPTH as u64);
    assert_eq!(ring.spec_max_depth(), MAX_DEPTH);

    // All queued speculative ticks remain intact and confirm cleanly in FIFO order.
    for offset in 0..MAX_DEPTH {
        let tick = 11 + offset as u64;
        assert_eq!(
            ring.confirm_or_rollback(InputFrame::new(tick, 0b0011, input_hash)),
            RollbackAction::ConfirmedNoop
        );
        assert_eq!(ring.confirmed_tick(), tick);
    }
    assert_eq!(ring.depth(), 0);
    assert_eq!(ring.spec_hits(), MAX_DEPTH as u64);
    assert_eq!(ring.spec_rollbacks(), 0);
}

/// Verify stale, ahead, skipped, and empty-window inputs return `OutOfWindow` without altering state.
#[test]
fn out_of_window_inputs_do_not_mutate_ring() {
    let mut ring = SpecRing::<MAX_DEPTH>::with_confirmed_tick(20);
    assert_eq!(ring.confirm_or_rollback(InputFrame::new(21, 1, 100)), RollbackAction::OutOfWindow);

    assert!(ring.begin_speculative_step(0, InputFrame::new(21, 1, 100)));
    assert!(ring.begin_speculative_step(1, InputFrame::new(22, 1, 100)));

    // Stale tick, skipped tick (22 before 21), and future tick (25) must all return OutOfWindow.
    assert_eq!(ring.confirm_or_rollback(InputFrame::new(20, 1, 100)), RollbackAction::OutOfWindow);
    assert_eq!(ring.confirm_or_rollback(InputFrame::new(22, 1, 100)), RollbackAction::OutOfWindow);
    assert_eq!(ring.confirm_or_rollback(InputFrame::new(25, 1, 100)), RollbackAction::OutOfWindow);

    assert_eq!(ring.confirmed_tick(), 20);
    assert_eq!(ring.spec_tick(), 22);
    assert_eq!(ring.depth(), 2);
    assert_eq!(ring.spec_hits(), 0);
    assert_eq!(ring.spec_rollbacks(), 0);
}

/// Verify `InputPredictor` tracks multiple remote slots independently without cross-slot clobbering.
#[test]
fn predictor_tracks_multiple_remote_slots_independently() {
    let mut predictor = InputPredictor::<16>::new();
    predictor.record_slot(1, 1111);
    predictor.record_slot(3, 3333);

    assert_eq!(predictor.predict(1, 50), InputFrame::new(50, 1 << 1, 1111));
    assert_eq!(predictor.predict(3, 50), InputFrame::new(50, 1 << 3, 3333));

    assert!(predictor.reconcile(InputFrame::new(50, 1 << 1, 1111)));
    assert!(!predictor.reconcile(InputFrame::new(50, 1 << 3, 4444)));

    // Slot 1 retains 1111 while slot 3 updated to 4444.
    assert_eq!(predictor.predict(1, 51).hash, 1111);
    assert_eq!(predictor.predict(3, 51).hash, 4444);
    assert_eq!(predictor.predictions(), 2);
    assert_eq!(predictor.hits(), 1);
    assert_eq!(predictor.mispredicts(), 1);
}

/// Verify `X4MP_SPECULATE` mode parser defaults off (0) for unset or out-of-range values.
#[test]
fn switch_mode_parsing_defaults_off() {
    assert_eq!(mode_of(0, 0), MODE_OFF);
    assert_eq!(mode_of(1, b'0'), MODE_OFF);
    assert_eq!(mode_of(1, b'1'), MODE_SHADOW);
    assert_eq!(mode_of(1, b'2'), MODE_ACTIVE);
    assert_eq!(mode_of(1, b'3'), MODE_OFF);
    assert_eq!(mode_of(1, b'x'), MODE_OFF);
    assert_eq!(mode_of(2, b'2'), MODE_OFF);
}
