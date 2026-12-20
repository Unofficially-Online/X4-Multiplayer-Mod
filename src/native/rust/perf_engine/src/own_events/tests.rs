//! Unit tests for `perf::own_events` (`no_std`, zero `std`/`alloc`).
use super::*;

/// Total number of mixed worker operations exercised by `multi_worker_order_invariance`.
const INVARIANCE_OPS: usize = 240;

/// Build a deterministic mixed stream of 240 Post, Cancel, and MarkDead operations.
fn build_mixed_ops() -> [QueuedOp; INVARIANCE_OPS] {
    let mut ops = [QueuedOp::EMPTY; INVARIANCE_OPS];
    for (i, slot) in ops.iter_mut().enumerate() {
        let idx = i as u64;
        let source_rid = 100 + (idx % 17);
        let local_seq = (i / 17) as u32 + 1;
        let target_rid = 200 + ((idx.wrapping_mul(7) + 3) % 19);
        let event_type = ((idx.wrapping_mul(5) + 1) % 6) as u32;
        let op = if i % 11 == 10 {
            BusOp::MarkDead { rid: 100 + (idx % 5) }
        } else if i % 7 == 6 {
            BusOp::Cancel { target_rid: 200 + ((idx.wrapping_mul(3)) % 19), event_type: (idx % 6) as u32 }
        } else {
            let bucket = (i % 15) as f64;
            let due = if i % 19 == 0 {
                -0.0
            } else if i % 23 == 0 {
                -2.5 + bucket * 0.25
            } else {
                bucket * 0.5
            };
            BusOp::Post(EventRecord::new(due, source_rid, target_rid, event_type, local_seq, idx * 13 + 7))
        };
        *slot = QueuedOp { source_rid, local_seq, op };
    }
    ops
}

/// Submit `ops` across `workers` queues in `order_mode` (0 forward, 1 reverse, 2 strided) and drain all due events.
fn run_worker_config(
    ops: &[QueuedOp; INVARIANCE_OPS],
    workers: usize,
    order_mode: u32,
    out: &mut [EventRecord; INVARIANCE_OPS],
) -> (usize, u64, u64, u64, u64) {
    let queues: WorkerQueues<8, 256> = WorkerQueues::new();
    let mut schedule: Schedule<256> = Schedule::new();
    let mut scratch = [QueuedOp::EMPTY; 256];
    let n = ops.len();
    for step in 0..n {
        let src_idx = match order_mode {
            0 => step,
            1 => n - 1 - step,
            _ => (step * 37) % n,
        };
        let worker = match order_mode {
            0 => step % workers,
            1 => (workers - 1) - (step % workers),
            _ => ((step * 3) + (src_idx % workers)) % workers,
        };
        assert!(queues.push(worker, ops[src_idx]));
    }
    let committed = queues.commit_all(&mut schedule, &mut scratch);
    assert_eq!(committed as usize, n);
    assert_eq!(queues.overflow(), 0);
    assert_eq!(schedule.overflow(), 0);
    let first = schedule.drain_due(3.0, out);
    let second = schedule.drain_due(100.0, &mut out[first..]);
    assert!(schedule.is_empty());
    (first + second, schedule.posted(), schedule.cancelled(), schedule.delivered(), schedule.dead_dropped())
}

/// IEEE-754 encoding orders negative, -0.0/+0.0, subnormal, positive, large, infinite, and NaN values.
#[test]
fn encode_time_orders_floats() {
    let ordered = [
        f64::NEG_INFINITY,
        -f64::MAX,
        -1.0e100,
        -1.0,
        -f64::MIN_POSITIVE,
        -f64::from_bits(1),
        0.0,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        1.0,
        1.0e100,
        f64::MAX,
        f64::INFINITY,
    ];
    for pair in ordered.windows(2) {
        assert!(encode_time(pair[0]) < encode_time(pair[1]));
    }
    assert_eq!(encode_time(-0.0), encode_time(0.0));
    assert!(encode_time(-f64::from_bits(1)) < encode_time(-0.0));
    assert!(encode_time(0.0) < encode_time(f64::from_bits(1)));
    assert_eq!(encode_time(f64::NAN), u64::MAX);
    assert_eq!(encode_time(-f64::NAN), u64::MAX);
    assert_eq!(encode_time(f64::from_bits(f64::NAN.to_bits() | 42)), u64::MAX);
    assert!(encode_time(f64::INFINITY) < encode_time(f64::NAN));
    for &val in &ordered {
        assert_eq!(decode_time(encode_time(val)).to_bits(), val.to_bits());
    }
    assert!(decode_time(encode_time(f64::NAN)).is_nan());
}

/// Mixed Post/Cancel/MarkDead ops yield bit-identical drain order across 1, 2, 4, and 8 workers and permutations.
#[test]
fn multi_worker_order_invariance() {
    let ops = build_mixed_ops();
    let mut baseline = [EventRecord::EMPTY; INVARIANCE_OPS];
    let base_stats = run_worker_config(&ops, 1, 0, &mut baseline);
    assert!(base_stats.0 > 0);
    assert!(base_stats.2 > 0);
    assert!(base_stats.4 > 0);

    for workers in [1usize, 2, 4, 8] {
        for order_mode in [0u32, 1, 2] {
            let mut actual = [EventRecord::EMPTY; INVARIANCE_OPS];
            let stats = run_worker_config(&ops, workers, order_mode, &mut actual);
            assert_eq!(stats, base_stats);
            assert_eq!(&actual[..stats.0], &baseline[..base_stats.0]);
        }
    }
}

/// Marking sources or targets dead mid-step drops all dead events safely and counts `dead_dropped` accurately.
#[test]
fn dead_source_dropped_safely() {
    let mut sched: Schedule<64> = Schedule::new();
    assert!(sched.push(EventRecord::new(1.0, 10, 100, 1, 1, 11)));
    assert!(sched.push(EventRecord::new(1.5, 20, 100, 2, 1, 22)));
    assert!(sched.push(EventRecord::new(2.0, 30, 10, 3, 1, 33)));
    assert!(sched.push(EventRecord::new(2.5, 10, 40, 4, 2, 44)));
    assert!(sched.push(EventRecord::new(3.0, 50, 60, 5, 1, 55)));
    assert!(sched.push(EventRecord::new(10.0, 10, 70, 6, 3, 66)));

    assert!(sched.mark_dead(10));
    assert!(sched.is_dead(10));

    let mut out = [EventRecord::EMPTY; 16];
    let n = sched.drain_due(5.0, &mut out);
    assert_eq!(n, 2);
    assert_eq!(out[0].source_rid, 20);
    assert_eq!(out[1].source_rid, 50);
    for rec in &out[..n] {
        assert_ne!(rec.source_rid, 10);
        assert_ne!(rec.key.target_rid, 10);
    }
    assert_eq!(sched.dead_dropped(), 3);

    // Dead entity events that become due on a later step are still dropped safely.
    let later = sched.drain_due(15.0, &mut out);
    assert_eq!(later, 0);
    assert_eq!(sched.dead_dropped(), 4);
    assert!(sched.is_empty());
}

/// Listener queue preserves FIFO order across wraparound and fails closed on overflow.
#[test]
fn listener_queue_fifo_and_overflow() {
    let queue: ListenerQueue<8> = ListenerQueue::new();
    for i in 0u64..8 {
        let op = if i % 2 == 0 {
            ListenerOp::AddListener { source_rid: 100 + i, listener_rid: 200 + i, event_type: i as u32 }
        } else {
            ListenerOp::RemoveListener { source_rid: 100 + i, listener_rid: 200 + i, event_type: i as u32 }
        };
        assert!(queue.enqueue(op));
    }
    for i in 0u64..3 {
        assert!(!queue.enqueue(ListenerOp::AddListener {
            source_rid: 900 + i,
            listener_rid: 950 + i,
            event_type: 99,
        }));
    }
    assert_eq!(queue.queued(), 8);
    assert_eq!(queue.lst_overflow(), 3);

    let mut first_batch = [ListenerOp::EMPTY; 3];
    assert_eq!(queue.drain(&mut first_batch), 3);
    assert_eq!(first_batch[0], ListenerOp::AddListener { source_rid: 100, listener_rid: 200, event_type: 0 });
    assert_eq!(
        first_batch[1],
        ListenerOp::RemoveListener { source_rid: 101, listener_rid: 201, event_type: 1 }
    );
    assert_eq!(first_batch[2], ListenerOp::AddListener { source_rid: 102, listener_rid: 202, event_type: 2 });

    assert!(queue.enqueue(ListenerOp::AddListener { source_rid: 108, listener_rid: 208, event_type: 8 }));
    assert!(queue.enqueue(ListenerOp::RemoveListener { source_rid: 109, listener_rid: 209, event_type: 9 }));

    let mut rest = [ListenerOp::EMPTY; 10];
    assert_eq!(queue.drain(&mut rest), 7);
    assert_eq!(rest[0], ListenerOp::RemoveListener { source_rid: 103, listener_rid: 203, event_type: 3 });
    assert_eq!(rest[4], ListenerOp::RemoveListener { source_rid: 107, listener_rid: 207, event_type: 7 });
    assert_eq!(rest[5], ListenerOp::AddListener { source_rid: 108, listener_rid: 208, event_type: 8 });
    assert_eq!(rest[6], ListenerOp::RemoveListener { source_rid: 109, listener_rid: 209, event_type: 9 });
    assert_eq!(queue.queued(), 10);
    assert_eq!(queue.drained(), 10);
    assert_eq!(queue.drain(&mut rest), 0);
}

/// Verify mode reports 0 on identical delivery streams and exact mismatch count on content or length drift.
#[test]
fn verify_mode_detects_drift() {
    let mut expected = [
        EventRecord::new(1.0, 10, 100, 1, 1, 50),
        EventRecord::new(2.0, 20, 200, 2, 1, 60),
        EventRecord::new(3.0, 30, 300, 3, 1, 70),
        EventRecord::new(4.0, 40, 400, 4, 1, 80),
    ];
    expected[0].key.seq = 1;
    expected[1].key.seq = 2;
    expected[2].key.seq = 3;
    expected[3].key.seq = 4;

    let mut actual = expected;
    // Internal heap sequence numbers may differ from X4's observed stream without counting as drift.
    actual[0].key.seq = 0;
    actual[1].key.seq = 0;
    assert_eq!(verify_delivery(&expected, &actual), 0);

    // Introduce 2 content mismatches.
    actual[1].key.target_rid = 999;
    actual[3].payload = 81;
    assert_eq!(verify_delivery(&expected, &actual), 2);

    // Truncating actual by 2 leaves 1 content mismatch in the prefix + 2 missing entries = 3.
    assert_eq!(verify_delivery(&expected, &actual[..2]), 3);
}

/// Schedule overflow fails closed, increments the overflow counter, and preserves already-queued events.
#[test]
fn schedule_overflow_fails_closed() {
    let mut sched: Schedule<4> = Schedule::new();
    for i in 0..4u64 {
        assert!(sched.push(EventRecord::new(4.0 - i as f64, 1, 10 + i, 1, i as u32, i)));
    }
    assert!(!sched.push(EventRecord::new(0.5, 1, 99, 1, 5, 99)));
    assert!(!sched.push(EventRecord::new(0.1, 1, 98, 1, 6, 98)));
    assert_eq!(sched.overflow(), 2);
    assert_eq!(sched.len(), 4);

    let mut out = [EventRecord::EMPTY; 4];
    assert_eq!(sched.drain_due(10.0, &mut out), 4);
    assert_eq!(out[0].payload, 3);
    assert_eq!(out[1].payload, 2);
    assert_eq!(out[2].payload, 1);
    assert_eq!(out[3].payload, 0);
}

/// Switch parsing defaults off when unset or invalid and accepts modes 0, 1, and 2.
#[test]
fn mode_parsing_defaults_off() {
    assert_eq!(parse_mode(0, 0), 0);
    assert_eq!(parse_mode(1, b'0'), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'3'), 0);
    assert_eq!(parse_mode(1, b'x'), 0);
    assert_eq!(parse_mode(2, b'1'), 0);
}
