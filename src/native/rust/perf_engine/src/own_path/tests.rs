//! Pure `core` unit tests for `perf/own_path`: canonical snapshot sealing, obstacle-free steering,
//! bit-exact 1/2/4/8 worker shard invariance, canonical `apply_sorted`, and `verify_against_native`.

use x4::{Row, math};

use super::apply::{NativePathSample, VerifyTolerance, apply_sorted, verify_against_native};
use super::snapshot::{AgentSnap, ObstacleDesc, PathSnapshot, SnapView};
use super::solver::{
    FLAG_ARRIVED, FLAG_AVOIDED_OBSTACLE, FLAG_GROUP_SEPARATED, PathResult, partition_shards, solve_agent_at,
    solve_shard,
};
use super::{
    MODE_OFF, MODE_REPLACE, MODE_VERIFY, begin_live_pass, fields, live_telemetry, on_pass, parse_mode,
    push_live_agent, restore, set_mode,
};

/// Build a deterministic multi-sector, multi-group pathing scenario with static obstacles.
fn build_scenario(snap: &mut PathSnapshot<64, 16, 8>, reverse_input: bool) {
    snap.clear();

    let obstacles = [
        ObstacleDesc {
            obstacle_id: 9003,
            sector_id: 2,
            kind: 0,
            pos: [250.0, 0.0, 0.0],
            radius: 45.0,
            clearance: 15.0,
        },
        ObstacleDesc {
            obstacle_id: 9001,
            sector_id: 1,
            kind: 1,
            pos: [120.0, 2.0, 0.0],
            radius: 30.0,
            clearance: 10.0,
        },
        ObstacleDesc {
            obstacle_id: 9002,
            sector_id: 1,
            kind: 2,
            pos: [300.0, -40.0, 20.0],
            radius: 25.0,
            clearance: 12.0,
        },
    ];
    for obs in obstacles {
        assert!(snap.push_obstacle(obs));
    }

    let n = 48usize;
    for k in 0..n {
        let i = if reverse_input { n - 1 - k } else { k };
        let sector_id = (i % 3) as u32 + 1;
        let group_id = if i % 4 == 0 { 0 } else { (i % 5) as u32 + 1 };
        let rid = 10_000 + ((i * 37) % 1000) as u64;
        let y = ((i % 7) as f64 - 3.0) * 6.0;
        let z = ((i % 5) as f64 - 2.0) * 4.0;
        let agent = AgentSnap {
            rid,
            sector_id,
            pos: [(i as f64) * 2.5, y, z],
            vel: [15.0 + (i % 4) as f32 * 5.0, -2.0, 1.0],
            goal: [500.0 + (i as f64) * 4.0, y * 0.5, z + 15.0],
            radius: 8.0 + (i % 3) as f32 * 2.0,
            max_speed: 80.0 + (i % 6) as f32 * 10.0,
            group_id,
        };
        assert!(snap.push_agent(agent));
    }
    snap.seal(42, 1.0 / 60.0);
}

/// Run the solver across `workers` shards (optionally reversed) and return canonical `apply_sorted` output.
fn run_with_workers(
    snap: &PathSnapshot<64, 16, 8>,
    workers: usize,
    reverse_shards: bool,
) -> ([PathResult; 64], u64, u32) {
    let mut staged = [PathResult::EMPTY; 64];
    let mut published = [PathResult::EMPTY; 64];
    let n = snap.agent_count();
    let (shards, active) = partition_shards(n, workers);
    for idx in 0..active {
        let s = if reverse_shards { active - 1 - idx } else { idx };
        let range = shards[s];
        solve_shard(snap, range.start, range.end, &mut staged);
    }
    let stats = apply_sorted(&mut staged[..n], &mut published[..n]);
    (published, stats.digest, stats.applied)
}

/// Verify snapshot sealing sorts agents by `(sector_id, group_id, rid)` and obstacles by `(sector_id, id)`.
#[test]
fn snapshot_seals_in_canonical_order_and_indexes_sectors() {
    let mut fwd = PathSnapshot::<64, 16, 8>::new();
    let mut rev = PathSnapshot::<64, 16, 8>::new();
    build_scenario(&mut fwd, false);
    build_scenario(&mut rev, true);

    assert_eq!(fwd.agent_count(), 48);
    assert_eq!(rev.agent_count(), 48);

    for i in 0..48 {
        assert_eq!(fwd.agent(i), rev.agent(i));
        if i > 0 {
            let prev = fwd.agent(i - 1);
            let curr = fwd.agent(i);
            assert!((prev.sector_id, prev.group_id, prev.rid) <= (curr.sector_id, curr.group_id, curr.rid));
        }
    }

    let (s1_start, s1_end) = fwd.obstacle_range(1);
    assert_eq!(s1_end - s1_start, 2);
    assert!(fwd.obstacle(s1_start).obstacle_id < fwd.obstacle(s1_start + 1).obstacle_id);
    let (s2_start, s2_end) = fwd.obstacle_range(2);
    assert_eq!(s2_end - s2_start, 1);
    assert_eq!(fwd.obstacle_range(99), (0, 0));
}

/// Verify solver produces 100% bit-for-bit identical results across 1, 2, 4, and 8 workers (forward & reversed).
#[test]
fn solver_bit_exact_across_worker_counts() {
    let mut snap = PathSnapshot::<64, 16, 8>::new();
    build_scenario(&mut snap, false);

    let (base_pub, base_digest, base_applied) = run_with_workers(&snap, 1, false);
    assert_eq!(base_applied, 48);
    assert_ne!(base_digest, 0);

    for &(workers, rev) in &[(2usize, false), (4, false), (8, false), (4, true), (8, true)] {
        let (cand_pub, cand_digest, cand_applied) = run_with_workers(&snap, workers, rev);
        assert_eq!(cand_applied, base_applied);
        assert_eq!(cand_digest, base_digest);
        for i in 0..48 {
            assert_eq!(cand_pub[i].rid, base_pub[i].rid);
            assert_eq!(cand_pub[i].flags, base_pub[i].flags);
            assert_eq!(cand_pub[i].avoided_obstacle, base_pub[i].avoided_obstacle);
            assert_eq!(cand_pub[i].digest, base_pub[i].digest);
            for k in 0..3 {
                assert_eq!(cand_pub[i].next_pos[k].to_bits(), base_pub[i].next_pos[k].to_bits());
                assert_eq!(cand_pub[i].steer_vel[k].to_bits(), base_pub[i].steer_vel[k].to_bits());
                assert_eq!(cand_pub[i].waypoint[k].to_bits(), base_pub[i].waypoint[k].to_bits());
            }
        }
    }
}

/// Verify obstacle avoidance deflects around a dead-ahead obstacle and marks `FLAG_AVOIDED_OBSTACLE`.
#[test]
fn head_on_obstacle_deflects_deterministically() {
    let mut snap = PathSnapshot::<8, 4, 4>::new();
    assert!(snap.push_obstacle(ObstacleDesc {
        obstacle_id: 777,
        sector_id: 5,
        kind: 0,
        pos: [60.0, 0.0, 0.0],
        radius: 25.0,
        clearance: 10.0,
    }));
    assert!(snap.push_agent(AgentSnap {
        rid: 42,
        sector_id: 5,
        pos: [0.0, 0.0, 0.0],
        vel: [50.0, 0.0, 0.0],
        goal: [400.0, 0.0, 0.0],
        radius: 10.0,
        max_speed: 100.0,
        group_id: 0,
    }));
    snap.seal(1, 0.1);

    let res = solve_agent_at(&snap, 0);
    assert_ne!(res.flags & FLAG_AVOIDED_OBSTACLE, 0);
    assert_eq!(res.avoided_obstacle, 777);
    let lateral = math::sqrt(
        f64::from(res.steer_vel[1]) * f64::from(res.steer_vel[1])
            + f64::from(res.steer_vel[2]) * f64::from(res.steer_vel[2]),
    );
    assert!(lateral > 1.0, "expected lateral deflection, got {lateral}");
}

/// Verify arrival flag triggers within arrival radius and group peers separate cleanly.
#[test]
fn arrival_and_group_separation_behave_deterministically() {
    let mut snap = PathSnapshot::<8, 4, 4>::new();
    assert!(snap.push_agent(AgentSnap {
        rid: 1,
        sector_id: 3,
        pos: [10.0, 0.0, 0.0],
        vel: [5.0, 0.0, 0.0],
        goal: [12.0, 0.0, 0.0],
        radius: 5.0,
        max_speed: 50.0,
        group_id: 0,
    }));
    assert!(snap.push_agent(AgentSnap {
        rid: 2,
        sector_id: 3,
        pos: [100.0, 0.0, 0.0],
        vel: [20.0, 0.0, 0.0],
        goal: [500.0, 0.0, 0.0],
        radius: 10.0,
        max_speed: 60.0,
        group_id: 9,
    }));
    assert!(snap.push_agent(AgentSnap {
        rid: 3,
        sector_id: 3,
        pos: [100.0, 4.0, 0.0],
        vel: [20.0, 0.0, 0.0],
        goal: [500.0, 4.0, 0.0],
        radius: 10.0,
        max_speed: 60.0,
        group_id: 9,
    }));
    snap.seal(7, 0.1);

    let arrived = solve_agent_at(&snap, 0);
    assert_ne!(arrived.flags & FLAG_ARRIVED, 0);
    assert_eq!(arrived.steer_vel, [0.0; 3]);

    let p0 = solve_agent_at(&snap, 1);
    let p1 = solve_agent_at(&snap, 2);
    assert_ne!(p0.flags & FLAG_GROUP_SEPARATED, 0);
    assert_ne!(p1.flags & FLAG_GROUP_SEPARATED, 0);
    assert!(p0.steer_vel[1] < 0.0 && p1.steer_vel[1] > 0.0);
}

/// Verify `apply_sorted` produces the same canonical output regardless of staged slot permutation.
#[test]
fn apply_sorted_recovers_canonical_order_from_permuted_slots() {
    let mut snap = PathSnapshot::<64, 16, 8>::new();
    build_scenario(&mut snap, false);
    let n = snap.agent_count();
    let (canonical, canonical_digest, _) = run_with_workers(&snap, 1, false);

    let mut permuted = canonical;
    permuted[..n].reverse();
    let mut republished = [PathResult::EMPTY; 64];
    let stats = apply_sorted(&mut permuted[..n], &mut republished[..n]);
    assert_eq!(stats.digest, canonical_digest);
    assert_eq!(stats.applied, n as u32);
    for i in 0..n {
        assert_eq!(republished[i].rid, canonical[i].rid);
        assert_eq!(republished[i].digest, canonical[i].digest);
    }
}

/// Verify `verify_against_native` passes within tolerance and catches position, velocity, and missing mismatches.
#[test]
fn verify_against_native_reports_exact_and_divergent_samples() {
    let mut snap = PathSnapshot::<64, 16, 8>::new();
    build_scenario(&mut snap, false);
    let (published, _, applied) = run_with_workers(&snap, 4, false);
    let n = applied as usize;

    let mut native =
        [NativePathSample { rid: 0, sector_id: 0, pos: [0.0; 3], vel: [0.0; 3], waypoint: [0.0; 3] }; 64];
    for i in 0..n {
        native[i] = NativePathSample {
            rid: published[i].rid,
            sector_id: published[i].sector_id,
            pos: published[i].next_pos,
            vel: published[i].steer_vel,
            waypoint: published[i].waypoint,
        };
    }

    let ok = verify_against_native(&published[..n], &native[..n], VerifyTolerance::DEFAULT);
    assert_eq!(ok.compared, applied);
    assert_eq!(ok.mismatches, 0);
    assert_eq!(ok.missing_native, 0);
    assert_eq!(ok.extra_native, 0);
    assert_eq!(ok.max_pos_err_mm, 0);

    // Perturb one native sample beyond tolerance and drop one trailing sample.
    native[3].pos[0] += 1.5;
    let bad = verify_against_native(&published[..n], &native[..n - 1], VerifyTolerance::DEFAULT);
    assert_eq!(bad.compared, applied - 1);
    assert_eq!(bad.mismatches, 1);
    assert_eq!(bad.missing_native, 1);
    assert_eq!(bad.first_mismatch_rid, published[3].rid);
    assert!(bad.max_pos_err_mm >= 1499);
}

/// Verify `X4MP_OWN_PATH` switch mode parser defaults to `2` (active), covers `0..=2`, and fails closed to `0`.
#[test]
fn switch_mode_parsing() {
    assert_eq!(parse_mode(0, 0), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
}

/// Verify live `path_parallel` pass hooks are 0-cost no-op when off and report 0 diffs in verify/active modes.
#[test]
fn live_pass_hooks_off_verify_and_active_telemetry() {
    assert!(restore());
    set_mode(MODE_OFF);
    let before_off = live_telemetry();
    assert_eq!(begin_live_pass(10, 16_667), 0);
    push_live_agent(1001, 1, 2, 0);
    assert_eq!(on_pass(10, 64, 4800), 0);
    assert_eq!(live_telemetry(), before_off);

    // Mode 1 (verify): stage live agents + groups and verify zero divergence across reverse check.
    set_mode(MODE_VERIFY);
    let before_v = live_telemetry();
    assert_eq!(begin_live_pass(11, 16_667), u32::from(MODE_VERIFY));
    for i in 0..48u64 {
        let rid = 50_000 + i * 17;
        let sector = (i % 4) as u32 + 1;
        let group = if i % 5 == 0 { 0 } else { (i / 6) as u32 + 1 };
        push_live_agent(rid, sector, group, u32::from(i % 2 == 0));
    }
    let d1 = on_pass(11, 48, 5120);
    assert_ne!(d1, 0);
    let after_v = live_telemetry();
    assert_eq!(after_v.0, before_v.0 + 1);
    assert_eq!(after_v.1, before_v.1 + 48);
    assert!(after_v.3 >= before_v.3 + 48);
    assert_eq!(after_v.4, before_v.4);

    // Direct `on_pass` without prior `push_live_agent` seeds fallback batch and keeps `v_diffs == 0`.
    let d_fb = on_pass(12, 300, 4900);
    assert_ne!(d_fb, 0);
    let after_fb = live_telemetry();
    assert_eq!(after_fb.0, after_v.0 + 1);
    assert_eq!(after_fb.1, after_v.1 + 64);
    assert_eq!(after_fb.4, 0);

    // Mode 2 (active): commits canonical generation and populates status row telemetry fields.
    set_mode(MODE_REPLACE);
    assert_eq!(begin_live_pass(13, 16_667), u32::from(MODE_REPLACE));
    for i in 0..24u64 {
        push_live_agent(80_000 + i, 2, (i / 4) as u32 + 1, 0);
    }
    let d2 = on_pass(13, 24, 4300);
    assert_ne!(d2, 0);

    let mut buf = [0u8; 512];
    let mut row = Row::begin(&mut buf);
    fields(&mut row);
    assert!(row.fits());
    let len = row.len();
    let text = core::str::from_utf8(&buf[..len]).expect("utf8 row");
    assert!(text.contains("ownpath_mode=2"), "row={text}");
    assert!(text.contains("ownpath_passes="), "row={text}");
    assert!(text.contains("ownpath_agents="), "row={text}");
    assert!(text.contains("ownpath_solve_us="), "row={text}");
    assert!(text.contains("ownpath_v_diffs=0"), "row={text}");
    assert!(text.contains("ownpath_x4_pass_us=4300"), "row={text}");

    // Mode 2 (active) fast telemetry commit without synthetic staging records live count with 0 solve_us.
    let before_fast = live_telemetry();
    let d_fast = on_pass(14, 9919, 1250);
    assert_ne!(d_fast, 0);
    let after_fast = live_telemetry();
    assert_eq!(after_fast.0, before_fast.0 + 1);
    assert_eq!(after_fast.1, before_fast.1 + 9919);
    assert_eq!(after_fast.2, 0);
    assert_eq!(after_fast.4, 0);

    assert!(restore());
    set_mode(MODE_OFF);
}
