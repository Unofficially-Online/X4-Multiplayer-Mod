//! Unit tests for `perf/own_wakewheel`: switch parsing, exact 1-tick wake accuracy across L0/L1/overflow
//! boundaries, zero dormant-entity touches while sleeping, O(1) cancel/reschedule, and canonical `entity_rid` order.

use super::wheel::{HORIZON_TICKS, WakeEntry, WakeWheel, verify_due};
use super::{MODE_OFF, MODE_REPLACE, MODE_VERIFY, parse_mode};

/// Verify `X4MP_OWN_WAKEWHEEL` switch parses `0|1|2` and fails closed to `0` on unset or invalid values.
#[test]
fn switch_parses_default_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'4'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
}

/// Verify exact 1-tick wake accuracy across L0 (`0..255`), L1 (`256..65535`), and overflow (`>= 65536`).
#[test]
fn exact_wake_tick_across_l0_l1_and_overflow() {
    let mut wheel = WakeWheel::<64, 128>::new();
    let targets: &[(u64, u64, u16)] = &[
        (900, 0, 1),
        (100, 1, 2),
        (50, 255, 3),
        (40, 256, 4),
        (30, 257, 5),
        (20, 1024, 6),
        (10, HORIZON_TICKS - 1, 7),
        (5, HORIZON_TICKS, 8),
        (3, HORIZON_TICKS + 1, 9),
        (2, HORIZON_TICKS + 256, 10),
        (1, 140_000, 11),
    ];

    for &(rid, wake_tick, kind) in targets {
        assert!(wheel.schedule(rid, wake_tick, kind));
    }
    assert_eq!(wheel.active_count(), targets.len());

    let mut fired_count = 0usize;
    let mut buf = [WakeEntry::EMPTY; 16];
    for tick in 0..=140_005u64 {
        let n = wheel.pop_due(tick, &mut buf);
        for entry in buf.iter().take(n) {
            assert_eq!(
                entry.wake_tick, tick,
                "entity {} woke at {tick}, expected {}",
                entry.entity_rid, entry.wake_tick
            );
            fired_count += 1;
        }
    }

    assert_eq!(fired_count, targets.len());
    assert_eq!(wheel.active_count(), 0);
    assert!(wheel.cascades_total() >= 3, "expected L1 + overflow cascades");
}

/// Verify dormant entities incur ZERO node touches per tick until their exact wake tick arrives.
#[test]
fn dormant_entities_never_touched_while_sleeping() {
    let mut wheel = WakeWheel::<1024, 2048>::new();

    // Schedule 500 dormant entities sleeping at tick 5000..5499 (all well inside L1).
    for i in 0..500u64 {
        assert!(wheel.schedule(10_000 + i, 5000 + i, 1));
    }
    wheel.reset_touched();

    let mut buf = [WakeEntry::EMPTY; 32];
    // Step 4,800 ticks before the L1 bucket containing tick 5000 cascades (bucket 19 = ticks 4864..5119).
    for tick in 0..4864u64 {
        let n = wheel.pop_due(tick, &mut buf);
        assert_eq!(n, 0);
    }
    assert_eq!(wheel.nodes_touched(), 0, "dormant entities must incur 0 touches while sleeping");
}

/// Verify O(1) cancel and reschedule leave zero stale/duplicate wakes and fire on the new exact tick.
#[test]
fn cancel_and_reschedule_are_exact() {
    let mut wheel = WakeWheel::<64, 128>::new();
    assert!(wheel.schedule(10, 50, 1));
    assert!(wheel.schedule(20, 50, 2));
    assert!(wheel.schedule(30, 50, 3));
    assert_eq!(wheel.active_count(), 3);

    // Cancel entity 20 completely.
    assert!(wheel.cancel(20));
    assert!(!wheel.cancel(20));
    assert!(wheel.lookup(20).is_none());
    assert_eq!(wheel.active_count(), 2);

    // Reschedule entity 30 from tick 50 -> tick 300 (L0 -> L1 move).
    assert!(wheel.schedule(30, 300, 9));
    assert_eq!(wheel.active_count(), 2);
    assert_eq!(wheel.lookup(30), Some(WakeEntry { entity_rid: 30, wake_tick: 300, kind: 9 }));

    let mut buf = [WakeEntry::EMPTY; 8];
    // At tick 50, ONLY entity 10 must wake.
    for t in 0..50u64 {
        assert_eq!(wheel.pop_due(t, &mut buf), 0);
    }
    let n50 = wheel.pop_due(50, &mut buf);
    assert_eq!(n50, 1);
    assert_eq!(buf[0], WakeEntry { entity_rid: 10, wake_tick: 50, kind: 1 });

    // Entity 30 must wake at exact tick 300 with updated kind 9.
    for t in 51..300u64 {
        assert_eq!(wheel.pop_due(t, &mut buf), 0);
    }
    let n300 = wheel.pop_due(300, &mut buf);
    assert_eq!(n300, 1);
    assert_eq!(buf[0], WakeEntry { entity_rid: 30, wake_tick: 300, kind: 9 });
    assert_eq!(wheel.active_count(), 0);
}

/// Verify multiple entities due on the same tick are returned in canonical strictly ascending `entity_rid` order.
#[test]
fn due_entries_returned_in_canonical_ascending_rid_order() {
    let mut wheel = WakeWheel::<64, 128>::new();
    let rids = [999u64, 42, 7, 5000, 1, 250, 88, 13];
    for (idx, &rid) in rids.iter().enumerate() {
        assert!(wheel.schedule(rid, 320, idx as u16));
    }

    let mut buf = [WakeEntry::EMPTY; 16];
    let n = wheel.pop_due(320, &mut buf);
    assert_eq!(n, rids.len());

    let expected_rids = [1u64, 7, 13, 42, 88, 250, 999, 5000];
    for (got, &exp_rid) in buf[..n].iter().zip(expected_rids.iter()) {
        assert_eq!(got.entity_rid, exp_rid);
        assert_eq!(got.wake_tick, 320);
    }

    // Shadow verifier reports 0 mismatches on identical slices and detects single-entry edits.
    let mut shadow = buf;
    assert_eq!(verify_due(&buf[..n], &shadow[..n]), 0);
    shadow[3].wake_tick += 1;
    assert_eq!(verify_due(&buf[..n], &shadow[..n]), 1);
}

/// Verify static runtime `STATE` lifecycle: `schedule`, `pop_due`, `fields`, and `restore`.
#[test]
fn runtime_state_and_status_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_REPLACE);
        assert_eq!(super::mode(), MODE_REPLACE);
        assert!(super::schedule(77, 15, 2));
        assert!(super::schedule(12, 15, 1));
        let mut due = [WakeEntry::EMPTY; 4];
        assert_eq!(super::pop_due(15, &mut due), 2);
        assert_eq!(due[0].entity_rid, 12);
        assert_eq!(due[1].entity_rid, 77);

        let mut buf = [0u8; 256];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii row");
        assert!(text.contains("owake_mode=2"), "row={text}");
        assert!(text.contains("owake_fired=2"), "row={text}");
        assert!(super::restore());
        assert_eq!(super::mode(), MODE_OFF);

        // Live WakeTreeInsert mirror (`observe_live_wake`) is a strict no-op when OFF and schedules when Verify/Replace.
        assert!(!super::observe_live_wake(500, 120, 1));
        super::set_mode(MODE_VERIFY);
        assert!(!super::observe_live_wake(0, 120, 1));
        assert!(super::observe_live_wake(500, 120, 1));
        assert!(super::observe_live_wake(300, 120, 2));
        let mut live_due = [WakeEntry::EMPTY; 4];
        assert_eq!(super::pop_due(120, &mut live_due), 2);
        assert_eq!((live_due[0].entity_rid, live_due[1].entity_rid), (300, 500));
        assert!(super::restore());
    });
}
