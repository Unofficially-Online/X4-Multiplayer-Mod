//! Pure `core` unit tests for `perf/traffic_par`: double-buffered `LaneBuf[2]` canonical indexing,
//! headway spacing, loop-wrap & despawn/spawn commit queue, and bit-exact 1/2/4/8 worker invariance.

use super::lanes::{
    DoubleLaneTable, LANE_ACTIVE, LANE_LOOPING, LaneDesc, POD_ALIVE, POD_LOOPING, PodState,
    partition_lane_groups,
};
use super::step::{
    SPAWN_SORT_RID, TrafficCmd, TrafficCmdKind, WorkerCommitQueue, drain_commit_queues, lane_buf_digest,
    lane_point, lane_vel, step_table_sharded,
};
use super::{MODE_OFF, MODE_REPLACE, MODE_VERIFY, parse_mode};

/// Populate a multi-sector, multi-lane mass-traffic network with both looping and open lanes.
fn build_network(table: &mut DoubleLaneTable<32, 256>, reverse_lanes: bool) {
    table.clear();
    let lane_total = 16usize;
    let buf = table.read_buf_mut();

    for k in 0..lane_total {
        let i = if reverse_lanes { lane_total - 1 - k } else { k };
        let sector_id = (i % 4) as u32 + 1;
        let lane_id = (i / 4) as u32 + 10;
        let y = (i as f64) * 50.0;
        let looping = i % 2 == 0;
        let flags = LANE_ACTIVE | if looping { LANE_LOOPING } else { 0 };
        let lane = LaneDesc::from_endpoints(
            sector_id,
            lane_id,
            [0.0, y, 0.0],
            [200.0 + (i as f64) * 15.0, y, 25.0],
            40.0 + (i % 5) as f32 * 8.0,
            4,
            flags,
        );
        assert!(buf.push_lane(lane));

        for p in 0..3u32 {
            let rid = 1000 + (i as u64) * 10 + u64::from(p);
            let s = 30.0 + f64::from(p) * 55.0;
            let spd = lane.speed_limit * (0.9 + 0.04 * (p as f32));
            let pod = PodState {
                rid,
                sector_id,
                lane_id,
                dist_s: s,
                speed: spd,
                pos: lane_point(&lane, s),
                vel: lane_vel(&lane, spd),
                flags: POD_ALIVE | if looping { POD_LOOPING } else { 0 },
            };
            assert!(buf.push_pod(pod));
        }
    }
    buf.reindex_canonical();
    table.next_rid = 50_000;
}

/// Assert 100% bit-exact equality between two double-buffered traffic tables.
fn assert_table_bit_exact<const L: usize, const P: usize>(
    a: &DoubleLaneTable<L, P>,
    b: &DoubleLaneTable<L, P>,
) {
    assert_eq!(a.tick, b.tick);
    assert_eq!(a.read_idx, b.read_idx);
    assert_eq!(a.next_rid, b.next_rid);
    let ba = a.read_buf();
    let bb = b.read_buf();
    assert_eq!(ba.lane_count, bb.lane_count);
    assert_eq!(ba.pod_count, bb.pod_count);
    assert_eq!(lane_buf_digest(ba), lane_buf_digest(bb));

    for i in 0..ba.lane_count {
        assert_eq!(ba.lanes[i].sector_id, bb.lanes[i].sector_id);
        assert_eq!(ba.lanes[i].lane_id, bb.lanes[i].lane_id);
        assert_eq!(ba.lanes[i].pod_start, bb.lanes[i].pod_start);
        assert_eq!(ba.lanes[i].pod_count, bb.lanes[i].pod_count);
    }
    for i in 0..ba.pod_count {
        assert_eq!(ba.pods[i].rid, bb.pods[i].rid);
        assert_eq!(ba.pods[i].sector_id, bb.pods[i].sector_id);
        assert_eq!(ba.pods[i].lane_id, bb.pods[i].lane_id);
        assert_eq!(ba.pods[i].flags, bb.pods[i].flags);
        assert_eq!(ba.pods[i].dist_s.to_bits(), bb.pods[i].dist_s.to_bits());
        assert_eq!(ba.pods[i].speed.to_bits(), bb.pods[i].speed.to_bits());
        for k in 0..3 {
            assert_eq!(ba.pods[i].pos[k].to_bits(), bb.pods[i].pos[k].to_bits());
            assert_eq!(ba.pods[i].vel[k].to_bits(), bb.pods[i].vel[k].to_bits());
        }
    }
}

/// Verify canonical reindexing produces identical lane/pod layout regardless of insertion order.
#[test]
fn canonical_reindex_invariant_to_insertion_order() {
    let mut fwd = DoubleLaneTable::<32, 256>::new();
    let mut rev = DoubleLaneTable::<32, 256>::new();
    build_network(&mut fwd, false);
    build_network(&mut rev, true);

    assert_table_bit_exact(&fwd, &rev);
    let b = fwd.read_buf();
    assert_eq!(b.lane_count, 16);
    assert_eq!(b.pod_count, 48);
    for i in 1..b.lane_count {
        assert!(
            (b.lanes[i - 1].sector_id, b.lanes[i - 1].lane_id) < (b.lanes[i].sector_id, b.lanes[i].lane_id)
        );
    }
}

/// Verify lane-group partitioning covers every lane once with strictly disjoint worker slices.
#[test]
fn lane_group_partitions_are_disjoint_and_complete() {
    for workers in [1usize, 2, 3, 4, 7, 8] {
        let (slices, active) = partition_lane_groups(19, workers);
        assert!(active <= workers);
        let mut expected = 0usize;
        for s in &slices[..active] {
            assert_eq!(s.first_lane, expected);
            assert!(s.end_lane > s.first_lane);
            expected = s.end_lane;
        }
        assert_eq!(expected, 19);
    }
}

/// Verify multi-step stepping with wraps, despawns, and spawns is bit-exact across 1/2/4/8 workers.
#[test]
fn multi_step_traffic_bit_exact_across_worker_counts() {
    let mut baseline = DoubleLaneTable::<32, 256>::new();
    build_network(&mut baseline, false);
    let mut scratch = [TrafficCmd::EMPTY; 256];
    let mut total_spawned = 0u32;
    let mut total_despawned = 0u32;
    let mut total_events = 0u32;

    for _ in 0..40 {
        let st = step_table_sharded::<32, 256, 64>(&mut baseline, 0.25, 1, false, &mut scratch);
        total_spawned += st.spawned;
        total_despawned += st.despawned;
        total_events += st.events;
    }
    assert!(total_spawned > 0, "expected deterministic pod spawns");
    assert!(total_despawned > 0, "expected non-looping pod despawns");
    assert!(total_events > 0, "expected looping pod wrap events");

    let mut candidate = DoubleLaneTable::<32, 256>::new();
    for &(workers, reverse) in &[(2usize, false), (4, false), (8, false), (4, true), (8, true)] {
        build_network(&mut candidate, true);
        for _ in 0..40 {
            let _ = step_table_sharded::<32, 256, 64>(&mut candidate, 0.25, workers, reverse, &mut scratch);
        }
        assert_table_bit_exact(&baseline, &candidate);
    }
}

/// Verify commit queue draining assigns identical RIDs regardless of worker queue arrival order.
#[test]
fn commit_queue_order_invariant_across_permuted_workers() {
    let mut t1 = DoubleLaneTable::<8, 32>::new();
    let mut t2 = DoubleLaneTable::<8, 32>::new();
    for t in [&mut t1, &mut t2] {
        let b = t.read_buf_mut();
        assert!(b.push_lane(LaneDesc::from_endpoints(
            1,
            2,
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            20.0,
            2,
            LANE_ACTIVE
        )));
        assert!(b.push_lane(LaneDesc::from_endpoints(
            2,
            1,
            [0.0, 50.0, 0.0],
            [100.0, 50.0, 0.0],
            25.0,
            2,
            LANE_ACTIVE | LANE_LOOPING
        )));
        b.reindex_canonical();
        t.prepare_write_buf();
    }

    let mut q_a = WorkerCommitQueue::<8>::new();
    let mut q_b = WorkerCommitQueue::<8>::new();
    assert!(q_a.push(TrafficCmd {
        sector_id: 1,
        lane_id: 2,
        rid: SPAWN_SORT_RID,
        local_seq: 0,
        kind: TrafficCmdKind::SpawnPod { initial_s: 2.0, speed: 19.0, flags: POD_ALIVE },
    }));
    assert!(q_b.push(TrafficCmd {
        sector_id: 2,
        lane_id: 1,
        rid: SPAWN_SORT_RID,
        local_seq: 0,
        kind: TrafficCmdKind::SpawnPod { initial_s: 3.0, speed: 24.0, flags: POD_ALIVE | POD_LOOPING },
    }));

    let mut scratch = [TrafficCmd::EMPTY; 16];
    let st1 = drain_commit_queues(&mut t1, &[q_a, q_b], &mut scratch, true);
    let st2 = drain_commit_queues(&mut t2, &[q_b, q_a], &mut scratch, true);
    assert_eq!(st1, st2);
    assert_eq!(st1.spawned, 2);
    assert_table_bit_exact(&t1, &t2);
}

/// Verify dry-run verify mode (`commit_live = false`) does not flip the live double buffer.
#[test]
fn verify_mode_dry_run_preserves_live_buffer() {
    let mut table = DoubleLaneTable::<32, 256>::new();
    build_network(&mut table, false);
    let before_digest = lane_buf_digest(table.read_buf());
    let before_idx = table.read_idx;
    table.prepare_write_buf();

    let mut scratch = [TrafficCmd::EMPTY; 32];
    let empty_q = [WorkerCommitQueue::<8>::new(); 1];
    let _ = drain_commit_queues(&mut table, &empty_q, &mut scratch, false);
    assert_eq!(table.read_idx, before_idx);
    assert_eq!(lane_buf_digest(table.read_buf()), before_digest);
}

/// Verify `X4MP_TRAFFIC_PAR` switch mode parser covers `0..=2` and fails closed to `0` on invalid values.
#[test]
fn switch_mode_parsing() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
}
