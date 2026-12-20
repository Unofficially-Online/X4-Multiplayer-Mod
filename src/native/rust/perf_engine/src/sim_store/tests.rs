//! Pure `core` unit tests for `perf/sim_store`: lead solver, swept collision, RNG invariance,
//! `RidMap`, movement/zone detection, and bit-exact multi-shard battle determinism.

use x4::{Row, math};

use super::bank::{
    BulletInit, EntityInit, FLAG_ALIVE, FLAG_SHIP, FLAG_TARGETABLE, FLAG_ZONE_CROSSED, IDENTITY_QUAT,
    NO_SLOT, RidMap, WeaponInit, WorldState,
};
use super::combat::{solve_lead_point, step_bullets_shard, swept_segment_sphere};
use super::commit::{CmdBuf, SimCmd, SimCmdKind};
use super::live_bridge::{
    BulletFrame, BulletWriteback, LiveSimBridge, ShipFrame, ShipWriteback, WeaponFrame, X4PostStepBullet,
    X4PostStepShip, f32_ulp_diff, f64_ulp_diff, reset_live_runtime, step_bullets_shard_simd,
    step_live_runtime, step_movement_shard_simd, telemetry_snapshot,
};
use super::movement::{SECTOR_HALF_EXTENT, step_movement_shard};
use super::rng;
use super::{
    MODE_OFF, MODE_PARALLEL, MODE_SERIAL, MODE_VERIFY, fields, mode_of, on_step, restore, set_mode,
    step_world_sharded, steps_recorded,
};

/// Populate a deterministic 64-ship, 128-weapon two-fleet battle into `world` (in-place to keep stack small).
fn build_battle_world(world: &mut WorldState<128, 128, 512>) {
    world.reset();
    let ships = 64usize;
    for i in 0..ships {
        let team = i % 2;
        let lane = (i / 2) as f64;
        let x = if team == 0 { -90.0 - (lane % 4.0) * 12.0 } else { 90.0 + (lane % 4.0) * 12.0 };
        let y = (lane - 16.0) * 28.0;
        let z = ((i % 5) as f64 - 2.0) * 16.0;
        let vx = if team == 0 { 18.0_f32 } else { -18.0_f32 };
        let vy = ((i % 3) as f32 - 1.0) * 12.0;
        let vz = if team == 0 { 4.0_f32 } else { -4.0_f32 };
        let hull = if i % 4 == 0 { 45.0_f32 } else { 140.0_f32 };
        let shield = if i % 4 == 0 { 15.0_f32 } else { 60.0_f32 };

        let spawned = world.spawn_entity(EntityInit {
            rid: 1000 + i as u64,
            parent_idx: NO_SLOT,
            sector_id: 7,
            flags: FLAG_ALIVE | FLAG_SHIP | FLAG_TARGETABLE,
            pos: [x, y, z],
            vel: [vx, vy, vz],
            accel: [if team == 0 { 1.5 } else { -1.5 }, 0.25, -0.15],
            rot: IDENTITY_QUAT,
            ang_vel: [0.05, if team == 0 { 0.12 } else { -0.12 }, 0.03],
            radius: 18.0,
            hull,
            max_hull: hull,
            shield,
            max_shield: shield + 20.0,
            shield_regen: 6.0,
        });
        assert_eq!(spawned, Some(i as u32));
    }

    for i in 0..ships {
        let target = i ^ 1;
        for mount in 0..2usize {
            let w_idx = i * 2 + mount;
            let pushed = world.weapons.push(WeaponInit {
                weapon_rid: 50_000 + w_idx as u64,
                owner_idx: i as u32,
                target_idx: target as u32,
                local_offset: [if mount == 0 { 4.0 } else { -4.0 }, 1.5, 0.0],
                aim_dir: [if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0, 0.0],
                cooldown: (w_idx % 5) as f32 * 0.016,
                fire_interval: 0.08,
                proj_speed: 900.0,
                range: 1500.0,
                damage: 35.0,
            });
            assert_eq!(pushed, Some(w_idx as u32));
        }
    }
}

/// Run the 64-ship, 128-weapon battle for `steps` ticks with the chosen shard count and direction.
#[inline(never)]
fn run_battle(world: &mut WorldState<128, 128, 512>, steps: usize, shard_count: usize, reverse: bool) {
    build_battle_world(world);
    let mut scratch = [SimCmd::EMPTY; 512];
    let dt = 1.0_f32 / 60.0_f32;
    for _ in 0..steps {
        let _ = step_world_sharded::<128, 128, 512, 128, 8>(world, dt, shard_count, reverse, &mut scratch);
    }
}

/// Assert 100% bit-exact equality of entities, weapons, bullets, and counters between two `WorldState`s.
fn assert_world_bit_exact(a: &WorldState<128, 128, 512>, b: &WorldState<128, 128, 512>) {
    assert_eq!(a.tick, b.tick);
    assert_eq!(a.read_idx, b.read_idx);
    assert_eq!(a.next_bullet_rid, b.next_bullet_rid);
    assert_eq!(a.total_shots, b.total_shots);
    assert_eq!(a.total_hits, b.total_hits);
    assert_eq!(a.total_kills, b.total_kills);

    let ba = a.read_bank();
    let bb = b.read_bank();
    assert_eq!(ba.count, bb.count);
    for i in 0..ba.count {
        assert_eq!(ba.rid[i], bb.rid[i]);
        assert_eq!(ba.sector_id[i], bb.sector_id[i]);
        assert_eq!(ba.flags[i], bb.flags[i]);
        for k in 0..3 {
            assert_eq!(ba.pos[i][k].to_bits(), bb.pos[i][k].to_bits());
            assert_eq!(ba.vel[i][k].to_bits(), bb.vel[i][k].to_bits());
        }
        for k in 0..4 {
            assert_eq!(ba.rot[i][k].to_bits(), bb.rot[i][k].to_bits());
        }
        assert_eq!(ba.hull[i].to_bits(), bb.hull[i].to_bits());
        assert_eq!(ba.shield[i].to_bits(), bb.shield[i].to_bits());
    }

    assert_eq!(a.weapons.count, b.weapons.count);
    for w in 0..a.weapons.count {
        assert_eq!(a.weapons.weapon_rid[w], b.weapons.weapon_rid[w]);
        assert_eq!(a.weapons.cooldown[w].to_bits(), b.weapons.cooldown[w].to_bits());
        for k in 0..3 {
            assert_eq!(a.weapons.aim_dir[w][k].to_bits(), b.weapons.aim_dir[w][k].to_bits());
        }
    }

    assert_eq!(a.bullets.count, b.bullets.count);
    for i in 0..a.bullets.count {
        assert_eq!(a.bullets.bullet_rid[i], b.bullets.bullet_rid[i]);
        assert_eq!(a.bullets.shooter_rid[i], b.bullets.shooter_rid[i]);
        assert_eq!(a.bullets.sector_id[i], b.bullets.sector_id[i]);
        assert_eq!(a.bullets.active[i], b.bullets.active[i]);
        assert_eq!(a.bullets.damage[i].to_bits(), b.bullets.damage[i].to_bits());
        assert_eq!(a.bullets.ttl[i].to_bits(), b.bullets.ttl[i].to_bits());
        for k in 0..3 {
            assert_eq!(a.bullets.pos[i][k].to_bits(), b.bullets.pos[i][k].to_bits());
            assert_eq!(a.bullets.vel[i][k].to_bits(), b.bullets.vel[i][k].to_bits());
        }
    }
}

/// Verify the analytic lead solver intercepts stationary, crossing, retreating, and closing targets.
#[test]
fn lead_solver_intercepts_moving_target() {
    let cases = [
        ([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0_f32, 0.0, 0.0], 200.0_f32),
        ([10.0, -20.0, 5.0], [310.0, 40.0, -15.0], [0.0_f32, 85.0, -30.0], 400.0_f32),
        ([0.0, 0.0, 0.0], [500.0, 100.0, 0.0], [120.0_f32, -40.0, 25.0], 300.0_f32),
        ([0.0, 0.0, 0.0], [200.0, 0.0, 0.0], [-300.0_f32, 0.0, 0.0], 150.0_f32),
    ];
    for (shooter, target, tvel, speed) in cases {
        let (lead, t) = solve_lead_point(shooter, target, tvel, speed).expect("expected intercept");
        assert!(t >= 0.0);
        let dx = lead[0] - shooter[0];
        let dy = lead[1] - shooter[1];
        let dz = lead[2] - shooter[2];
        let dist = math::sqrt(dx * dx + dy * dy + dz * dz);
        let proj_t = [
            shooter[0] + (dx / dist) * f64::from(speed) * f64::from(t),
            shooter[1] + (dy / dist) * f64::from(speed) * f64::from(t),
            shooter[2] + (dz / dist) * f64::from(speed) * f64::from(t),
        ];
        let targ_t = [
            target[0] + f64::from(tvel[0]) * f64::from(t),
            target[1] + f64::from(tvel[1]) * f64::from(t),
            target[2] + f64::from(tvel[2]) * f64::from(t),
        ];
        let err = math::sqrt(
            (proj_t[0] - targ_t[0]) * (proj_t[0] - targ_t[0])
                + (proj_t[1] - targ_t[1]) * (proj_t[1] - targ_t[1])
                + (proj_t[2] - targ_t[2]) * (proj_t[2] - targ_t[2]),
        );
        assert!(err < 1.0e-3, "intercept error too large: {err}");
    }

    // Target fleeing strictly faster than the projectile has no intercept.
    assert!(solve_lead_point([0.0; 3], [100.0, 0.0, 0.0], [250.0, 0.0, 0.0], 100.0).is_none());
}

/// Verify a 64-ship, 128-weapon multi-step battle is 100% bit-exact across 1, 2, 4, and reversed 8 shards.
#[test]
fn battle_bit_exact_across_shard_counts() {
    let mut baseline = WorldState::<128, 128, 512>::new();
    run_battle(&mut baseline, 45, 1, false);

    assert!(baseline.total_shots > 0, "expected shots fired");
    assert!(baseline.total_hits > 0, "expected bullet hits");
    assert!(baseline.total_kills > 0, "expected kills during battle");

    let mut candidate = WorldState::<128, 128, 512>::new();
    for &(shards, reverse) in &[(2usize, false), (4, false), (8, false), (8, true)] {
        run_battle(&mut candidate, 45, shards, reverse);
        assert_world_bit_exact(&baseline, &candidate);
    }
}

/// Verify `draw_u64` and `draw_unit_f32` are stateless and completely invariant to call order.
#[test]
fn rng_invariant_to_execution_order() {
    let keys = [
        (1u64, 1001u64, rng::STREAM_WEAPON_SPREAD, 0u32),
        (1, 1001, rng::STREAM_WEAPON_SPREAD, 1),
        (1, 2002, rng::STREAM_WEAPON_JITTER, 0),
        (42, 999_999, rng::STREAM_BULLET, 7),
        (999, 77, rng::STREAM_MOVEMENT, 3),
    ];
    let mut forward_u64 = [0u64; 5];
    let mut forward_f32 = [0u32; 5];
    for (i, &(tick, rid, stream, draw)) in keys.iter().enumerate() {
        forward_u64[i] = rng::draw_u64(tick, rid, stream, draw);
        let u = rng::draw_unit_f32(tick, rid, stream, draw);
        assert!((0.0..1.0).contains(&u));
        forward_f32[i] = u.to_bits();
    }

    for i in (0..keys.len()).rev() {
        let (tick, rid, stream, draw) = keys[i];
        assert_eq!(rng::draw_u64(tick, rid, stream, draw), forward_u64[i]);
        assert_eq!(rng::draw_unit_f32(tick, rid, stream, draw).to_bits(), forward_f32[i]);
    }
}

/// Verify swept segment-vs-sphere hit times and deterministic smallest-`target_rid` tie-breaking.
#[test]
fn swept_collision_and_tie_break_are_deterministic() {
    let t =
        swept_segment_sphere([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [50.0, 0.0, 0.0], 10.0).expect("direct hit");
    assert!(math::fabs(t - 0.4) < 1.0e-9);
    assert!(swept_segment_sphere([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [50.0, 20.0, 0.0], 10.0).is_none());
    assert_eq!(swept_segment_sphere([50.0, 0.0, 0.0], [10.0, 0.0, 0.0], [50.0, 0.0, 0.0], 5.0), Some(0.0));

    // Two overlapping targets at identical distance: smaller `target_rid` must win even when placed later.
    let mut world = WorldState::<8, 4, 8>::new();
    let _ = world.spawn_entity(EntityInit {
        rid: 200,
        parent_idx: NO_SLOT,
        sector_id: 1,
        flags: FLAG_ALIVE | FLAG_TARGETABLE,
        pos: [50.0, 0.0, 0.0],
        vel: [0.0; 3],
        accel: [0.0; 3],
        rot: IDENTITY_QUAT,
        ang_vel: [0.0; 3],
        radius: 10.0,
        hull: 100.0,
        max_hull: 100.0,
        shield: 0.0,
        max_shield: 0.0,
        shield_regen: 0.0,
    });
    let _ = world.spawn_entity(EntityInit {
        rid: 100,
        parent_idx: NO_SLOT,
        sector_id: 1,
        flags: FLAG_ALIVE | FLAG_TARGETABLE,
        pos: [50.0, 0.0, 0.0],
        vel: [0.0; 3],
        accel: [0.0; 3],
        rot: IDENTITY_QUAT,
        ang_vel: [0.0; 3],
        radius: 10.0,
        hull: 100.0,
        max_hull: 100.0,
        shield: 0.0,
        max_shield: 0.0,
        shield_regen: 0.0,
    });
    let _ = world.bullets.push(BulletInit {
        bullet_rid: 9,
        shooter_rid: 1,
        sector_id: 1,
        pos: [0.0, 0.0, 0.0],
        vel: [100.0, 0.0, 0.0],
        damage: 25.0,
        ttl: 2.0,
    });
    let mut cmds = CmdBuf::<8>::new();
    let (prev, _weapons, bullets) = world.split_for_combat();
    step_bullets_shard(prev, bullets, 0, 1, 1.0, &mut cmds);
    assert_eq!(cmds.len(), 1);
    match cmds.as_slice()[0].kind {
        SimCmdKind::BulletHit { target_rid, target_idx, .. } => {
            assert_eq!(target_rid, 100);
            assert_eq!(target_idx, 1);
        }
        other => panic!("unexpected cmd: {other:?}"),
    }
}

/// Verify open-addressed `RidMap` insertion, update, backward-shift deletion, and rebuild.
#[test]
fn rid_map_lookup_remove_and_rebuild() {
    let mut map = RidMap::<16>::new();
    for i in 0..16u32 {
        assert!(map.insert(10_000 + u64::from(i) * 7, i));
    }
    assert_eq!(map.len(), 16);
    for i in 0..16u32 {
        assert_eq!(map.get(10_000 + u64::from(i) * 7), Some(i));
    }
    for i in (0..16u32).step_by(2) {
        assert_eq!(map.remove(10_000 + u64::from(i) * 7), Some(i));
    }
    assert_eq!(map.len(), 8);
    for i in 0..16u32 {
        let expected = if i % 2 == 0 { None } else { Some(i) };
        assert_eq!(map.get(10_000 + u64::from(i) * 7), expected);
    }
    let rids = [55u64, 66, 77];
    map.rebuild(&rids, 3);
    assert_eq!(map.len(), 3);
    assert_eq!(map.get(66), Some(1));
    assert_eq!(map.get(10_007), None);
}

/// Verify movement integrates linear/angular motion, regenerates shields, and flags zone crossings.
#[test]
fn movement_integrates_kinematics_and_zone_boundary() {
    let mut world = WorldState::<4, 2, 2>::new();
    let _ = world.spawn_entity(EntityInit {
        rid: 1,
        parent_idx: NO_SLOT,
        sector_id: 3,
        flags: FLAG_ALIVE | FLAG_SHIP,
        pos: [SECTOR_HALF_EXTENT - 5.0, 0.0, 0.0],
        vel: [10.0, 0.0, 0.0],
        accel: [2.0, 0.0, 0.0],
        rot: IDENTITY_QUAT,
        ang_vel: [0.0, 1.0, 0.0],
        radius: 5.0,
        hull: 100.0,
        max_hull: 100.0,
        shield: 10.0,
        max_shield: 12.0,
        shield_regen: 5.0,
    });
    world.sync_write_count();
    let (prev, next) = world.split_banks_mut();
    step_movement_shard(prev, next, 0, 1, 1.0);
    world.flip();

    let b = world.read_bank();
    assert!(math::fabs(b.pos[0][0] - (SECTOR_HALF_EXTENT + 6.0)) < 1.0e-9);
    assert_eq!(b.vel[0][0], 12.0);
    assert_eq!(b.shield[0], 12.0);
    assert_ne!(b.flags[0] & FLAG_ZONE_CROSSED, 0);
    let q = b.rot[0];
    let qlen = math::sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    assert!(math::fabsf(qlen - 1.0) < 1.0e-5);
}

/// Verify `X4MP_SIM_STORE` switch mode parser covers 0..=3 and rejects invalid or unset values.
#[test]
fn switch_mode_parsing() {
    assert_eq!(mode_of(0, 0), MODE_OFF);
    assert_eq!(mode_of(1, b'0'), MODE_OFF);
    assert_eq!(mode_of(1, b'1'), MODE_VERIFY);
    assert_eq!(mode_of(1, b'2'), MODE_SERIAL);
    assert_eq!(mode_of(1, b'3'), MODE_PARALLEL);
    assert_eq!(mode_of(1, b'4'), MODE_OFF);
    assert_eq!(mode_of(2, b'3'), MODE_OFF);
}

/// Build deterministic live-bridge test fixtures (16 ships, 16 weapons, 8 bullets) for shard/order tests.
fn make_live_fixtures() -> ([ShipFrame; 16], [WeaponFrame; 16], [BulletFrame; 8]) {
    let mut ships = [ShipFrame::EMPTY; 16];
    for (i, slot) in ships.iter_mut().enumerate() {
        let team = i % 2;
        let lane = (i / 2) as f64;
        let rid = 2000 + (i as u64) * 3;
        let parent_rid = if i == 14 { 2000 } else { 0 };
        *slot = ShipFrame {
            rid,
            parent_rid,
            sector_id: 11,
            flags: FLAG_ALIVE | FLAG_SHIP | FLAG_TARGETABLE,
            pos: [
                if team == 0 { -60.0 - lane * 8.0 } else { 60.0 + lane * 8.0 },
                (lane - 4.0) * 24.0,
                ((i % 3) as f64 - 1.0) * 14.0,
            ],
            vel: [if team == 0 { 22.5 } else { -22.5 }, ((i % 4) as f32 - 1.5) * 6.0, 3.25],
            accel: [if team == 0 { 2.0 } else { -2.0 }, -0.5, 0.25],
            rot: IDENTITY_QUAT,
            ang_vel: [0.04, if team == 0 { 0.15 } else { -0.15 }, -0.02],
            radius: 16.0,
            hull: 80.0 + (i as f32) * 5.0,
            max_hull: 160.0,
            shield: 20.0 + (i as f32) * 2.0,
            max_shield: 60.0,
            shield_regen: 8.5,
        };
    }

    let mut weapons = [WeaponFrame::EMPTY; 16];
    for (i, slot) in weapons.iter_mut().enumerate() {
        let owner = ships[i].rid;
        let target = ships[i ^ 1].rid;
        *slot = WeaponFrame {
            weapon_rid: 80_000 + (i as u64) * 5,
            owner_rid: owner,
            target_rid: target,
            local_offset: [3.0, 1.0, -0.5],
            aim_dir: [if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0, 0.0],
            cooldown: if i % 2 == 0 { 0.0 } else { 0.05 },
            fire_interval: 0.1,
            proj_speed: 850.0,
            range: 1200.0,
            damage: 25.0,
        };
    }

    let mut bullets = [BulletFrame::EMPTY; 8];
    for (i, slot) in bullets.iter_mut().enumerate() {
        let target = ships[i * 2 + 1];
        let shooter = ships[i * 2];
        // First 4 bullets strike targets this step; last 4 fly cleanly without hitting.
        let hit_case = i < 4;
        *slot = BulletFrame {
            bullet_rid: 90_000 + (i as u64) * 7,
            shooter_rid: shooter.rid,
            sector_id: 11,
            pos: if hit_case {
                [target.pos[0] - 8.0, target.pos[1], target.pos[2]]
            } else {
                [target.pos[0] - 400.0, target.pos[1] + 250.0, target.pos[2]]
            },
            vel: [1200.0, 0.0, 0.0],
            damage: 45.0,
            ttl: 1.5,
        };
    }
    (ships, weapons, bullets)
}

/// Ingest fixtures in forward or reversed order and run one active `LiveSimBridge` step.
#[inline(never)]
fn run_live_active_once(
    mode: u32,
    workers: usize,
    reverse_ingest: bool,
    reverse_shards: bool,
    ships_out: &mut [ShipWriteback; 32],
    bullets_out: &mut [BulletWriteback; 64],
) -> (usize, usize, usize, u32) {
    let (ships, weapons, bullets) = make_live_fixtures();
    let mut bridge = LiveSimBridge::<32, 32, 64, 64, 8>::new_with_mode(mode);
    if reverse_ingest {
        for &s in ships.iter().rev() {
            assert!(bridge.ingest_ship_frame(s));
        }
        for &w in weapons.iter().rev() {
            assert!(bridge.ingest_weapon_frame(w));
        }
        for &b in bullets.iter().rev() {
            assert!(bridge.ingest_bullet_frame(b));
        }
    } else {
        for &s in &ships {
            assert!(bridge.ingest_ship_frame(s));
        }
        for &w in &weapons {
            assert!(bridge.ingest_weapon_frame(w));
        }
        for &b in &bullets {
            assert!(bridge.ingest_bullet_frame(b));
        }
    }
    let dt = 1.0_f32 / 60.0_f32;
    let out = bridge.step_parallel_or_verify_ordered(workers, dt, 42, reverse_shards);
    let (sn, bn) = bridge.export_writeback_deltas(ships_out, bullets_out);
    (sn, bn, out.commit.commands, out.commit.hits_applied)
}

/// Verify `X4MP_SIM_STORE=1` reports 0 diffs on matching state and catches an injected 1-bit divergence.
#[test]
fn live_bridge_verify_mode_zero_diffs_and_one_bit_divergence() {
    assert_eq!(f64_ulp_diff(123.5, 123.5), 0);
    assert_eq!(f64_ulp_diff(123.5, f64::from_bits(123.5_f64.to_bits() ^ 1)), 1);
    assert_eq!(f64_ulp_diff(0.0, -0.0), 1);
    assert_eq!(f32_ulp_diff(-42.25, f32::from_bits((-42.25_f32).to_bits() ^ 1)), 1);

    let (ships, weapons, bullets) = make_live_fixtures();
    let mut truth_ships = [ShipWriteback::EMPTY; 32];
    let mut truth_bullets = [BulletWriteback::EMPTY; 64];
    let (sn, bn, _cmds, hits) =
        run_live_active_once(MODE_SERIAL, 1, false, false, &mut truth_ships, &mut truth_bullets);
    assert_eq!(sn, 16);
    assert!(bn > 0);
    assert!(hits > 0);

    // Matching live X4 post-step transforms must produce 0 diffs in verify mode.
    let mut verify_bridge = LiveSimBridge::<32, 32, 64, 64, 8>::new_with_mode(MODE_VERIFY);
    for &s in &ships {
        assert!(verify_bridge.ingest_ship_frame(s));
    }
    for &w in &weapons {
        assert!(verify_bridge.ingest_weapon_frame(w));
    }
    for &b in &bullets {
        assert!(verify_bridge.ingest_bullet_frame(b));
    }
    for wb in &truth_ships[..sn] {
        assert!(verify_bridge.ingest_x4_post_step_ship(X4PostStepShip {
            rid: wb.rid,
            pos: wb.pos,
            vel: wb.vel,
            rot: wb.rot,
            hull: wb.hull,
            shield: wb.shield,
            flags: wb.flags,
        }));
    }
    for wb in &truth_bullets[..bn] {
        assert!(verify_bridge.ingest_x4_post_step_bullet(X4PostStepBullet {
            bullet_rid: wb.bullet_rid,
            pos: wb.pos,
            vel: wb.vel,
            ttl: wb.ttl,
            active: wb.active,
        }));
    }

    let before_stats = telemetry_snapshot();
    let ok = verify_bridge.step_parallel_or_verify(4, 1.0_f32 / 60.0_f32, 42);
    assert_eq!(ok.mode, MODE_VERIFY);
    assert_eq!(ok.verify.checked, (sn + bn) as u64);
    assert_eq!(ok.verify.diffs, 0);
    assert_eq!(ok.verify.max_pos_ulp, 0);
    assert_eq!(ok.verify.max_vel_ulp, 0);
    assert_eq!(ok.verify.max_rot_ulp, 0);
    assert_eq!(ok.verify.first_diff_rid, 0);
    // Shadow verify mode must never flip `read_idx`.
    assert_eq!(verify_bridge.world.read_idx, 0);

    // Inject a single 1-bit LSB flip on ship 5's X position and verify exact detection.
    let mut mutated_ships = [X4PostStepShip::EMPTY; 32];
    for (i, wb) in truth_ships[..sn].iter().enumerate() {
        let mut pos = wb.pos;
        if i == 5 {
            pos[0] = f64::from_bits(pos[0].to_bits() ^ 1);
        }
        mutated_ships[i] = X4PostStepShip {
            rid: wb.rid,
            pos,
            vel: wb.vel,
            rot: wb.rot,
            hull: wb.hull,
            shield: wb.shield,
            flags: wb.flags,
        };
    }
    let ship_diff = verify_bridge.verify_post_step_slices(&mutated_ships[..sn], &[]);
    assert_eq!(ship_diff.checked, sn as u64);
    assert_eq!(ship_diff.diffs, 1);
    assert_eq!(ship_diff.max_pos_ulp, 1);
    assert_eq!(ship_diff.first_diff_rid, truth_ships[5].rid);

    // Inject a single 1-bit LSB flip on bullet 0's velocity and verify exact detection.
    let mut mutated_bullets = [X4PostStepBullet::EMPTY; 64];
    for (i, wb) in truth_bullets[..bn].iter().enumerate() {
        let mut vel = wb.vel;
        if i == 0 {
            vel[0] = f32::from_bits(vel[0].to_bits() ^ 1);
        }
        mutated_bullets[i] =
            X4PostStepBullet { bullet_rid: wb.bullet_rid, pos: wb.pos, vel, ttl: wb.ttl, active: wb.active };
    }
    let bullet_diff = verify_bridge.verify_post_step_slices(&[], &mutated_bullets[..bn]);
    assert_eq!(bullet_diff.checked, bn as u64);
    assert_eq!(bullet_diff.diffs, 1);
    assert_eq!(bullet_diff.max_vel_ulp, 1);
    assert_eq!(bullet_diff.first_diff_rid, truth_bullets[0].bullet_rid);

    let after_stats = telemetry_snapshot();
    assert!(after_stats.0 >= before_stats.0 + (sn + bn + sn + bn) as u64);
    assert!(after_stats.1 >= before_stats.1 + 2);
}

/// Verify active mode exports bit-identical RID-ordered writeback deltas across 1/2/4/8 shards and reversed ingestion.
#[test]
fn live_bridge_active_bit_identical_across_shards_and_reversed_ingestion() {
    let mut base_ships = [ShipWriteback::EMPTY; 32];
    let mut base_bullets = [BulletWriteback::EMPTY; 64];
    let (base_sn, base_bn, base_cmds, base_hits) =
        run_live_active_once(MODE_SERIAL, 1, false, false, &mut base_ships, &mut base_bullets);
    assert_eq!(base_sn, 16);
    assert!(base_bn > 0);
    assert!(base_cmds > 0);
    assert!(base_hits >= 4);

    // Verify canonical strictly ascending RID ordering on exported writeback deltas.
    for i in 1..base_sn {
        assert!(base_ships[i - 1].rid < base_ships[i].rid);
    }
    for i in 1..base_bn {
        assert!(base_bullets[i - 1].bullet_rid < base_bullets[i].bullet_rid);
    }

    let cases = [
        (MODE_SERIAL, 1usize, true, false),
        (MODE_SERIAL, 2, false, false),
        (MODE_SERIAL, 2, true, true),
        (MODE_SERIAL, 4, false, false),
        (MODE_SERIAL, 4, true, true),
        (MODE_SERIAL, 8, false, false),
        (MODE_SERIAL, 8, true, true),
        (MODE_PARALLEL, 8, true, true),
    ];
    let mut cand_ships = [ShipWriteback::EMPTY; 32];
    let mut cand_bullets = [BulletWriteback::EMPTY; 64];
    for (mode, workers, rev_ingest, rev_shards) in cases {
        let (sn, bn, cmds, hits) =
            run_live_active_once(mode, workers, rev_ingest, rev_shards, &mut cand_ships, &mut cand_bullets);
        assert_eq!(sn, base_sn);
        assert_eq!(bn, base_bn);
        assert_eq!(cmds, base_cmds);
        assert_eq!(hits, base_hits);
        assert_eq!(
            &cand_ships[..sn],
            &base_ships[..base_sn],
            "ship writeback mismatch for workers={workers} rev_ingest={rev_ingest} rev_shards={rev_shards}"
        );
        assert_eq!(
            &cand_bullets[..bn],
            &base_bullets[..base_bn],
            "bullet writeback mismatch for workers={workers} rev_ingest={rev_ingest} rev_shards={rev_shards}"
        );
    }
}

/// Verify SIMD movement and swept-prefilter bullet kernels match scalar kernels bit-for-bit.
#[test]
fn live_bridge_simd_kernels_match_scalar_bit_exact() {
    let mut world_scalar = WorldState::<16, 4, 16>::new();
    for i in 0..11usize {
        let alive = if i == 7 { 0 } else { FLAG_ALIVE | FLAG_SHIP | FLAG_TARGETABLE };
        let parent_idx = if i == 9 { 0 } else { NO_SLOT };
        let _ = world_scalar.spawn_entity(EntityInit {
            rid: 500 + i as u64,
            parent_idx,
            sector_id: 3,
            flags: alive,
            pos: [
                if i == 10 { SECTOR_HALF_EXTENT - 1.0 } else { (i as f64) * 35.0 },
                -12.5 * (i as f64),
                4.25 * (i as f64),
            ],
            vel: [15.5, -3.25 * (i as f32), 1.5],
            accel: [1.25, 0.5, -0.75],
            rot: IDENTITY_QUAT,
            ang_vel: [0.1, -0.2, 0.05],
            radius: 10.0,
            hull: 100.0,
            max_hull: 100.0,
            shield: 15.0 + (i as f32) * 3.0,
            max_shield: 30.0,
            shield_regen: 6.0,
        });
    }
    for b in 0..5usize {
        let _ = world_scalar.bullets.push(BulletInit {
            bullet_rid: 900 + b as u64,
            shooter_rid: 500,
            sector_id: 3,
            pos: [(b as f64) * 35.0 - 15.0, -12.5 * (b as f64), 4.25 * (b as f64)],
            vel: [1200.0, 0.0, 0.0],
            damage: 20.0,
            ttl: 1.0,
        });
    }
    let mut world_simd = world_scalar;
    let dt = 1.0_f32 / 60.0_f32;

    world_scalar.sync_write_count();
    world_simd.sync_write_count();
    {
        let (prev, next) = world_scalar.split_banks_mut();
        step_movement_shard(prev, next, 0, prev.count, dt);
    }
    {
        let (prev, next) = world_simd.split_banks_mut();
        step_movement_shard_simd(prev, next, 0, prev.count, dt);
    }

    let mut cmds_scalar = CmdBuf::<16>::new();
    let mut cmds_simd = CmdBuf::<16>::new();
    {
        let (prev, _w, bullets) = world_scalar.split_for_combat();
        step_bullets_shard(prev, bullets, 0, bullets.count, dt, &mut cmds_scalar);
    }
    {
        let (prev, _w, bullets) = world_simd.split_for_combat();
        step_bullets_shard_simd(prev, bullets, 0, bullets.count, dt, &mut cmds_simd);
    }

    let bs = world_scalar.write_bank_mut();
    let bv = world_simd.write_bank_mut();
    for i in 0..bs.count {
        assert_eq!(bs.flags[i], bv.flags[i]);
        for k in 0..3 {
            assert_eq!(bs.pos[i][k].to_bits(), bv.pos[i][k].to_bits());
            assert_eq!(bs.vel[i][k].to_bits(), bv.vel[i][k].to_bits());
        }
        for k in 0..4 {
            assert_eq!(bs.rot[i][k].to_bits(), bv.rot[i][k].to_bits());
        }
        assert_eq!(bs.shield[i].to_bits(), bv.shield[i].to_bits());
    }
    assert_eq!(cmds_scalar.as_slice(), cmds_simd.as_slice());
}

/// Verify `on_step` is a no-op when off, verifies 0 diffs in mode=1, steps active mode=2, and emits telemetry.
#[test]
fn live_step_boundary_hook_off_verify_and_active() {
    assert!(restore());
    set_mode(MODE_OFF);
    let steps_before = steps_recorded();
    assert_eq!(on_step(100, 16_667), 0);
    assert_eq!(steps_recorded(), steps_before);

    // Direct runtime verify step checks bit-exact 4-shard reversed vs 1-shard forward parity (`diffs == 0`).
    reset_live_runtime();
    let v1 = step_live_runtime(101, 16_667, MODE_VERIFY).expect("verify tick 101");
    assert_eq!(v1.mode, MODE_VERIFY);
    assert!(v1.verify.checked >= 16);
    assert_eq!(v1.verify.diffs, 0);
    assert_eq!(v1.verify.max_pos_ulp, 0);
    assert_eq!(v1.verify.max_vel_ulp, 0);
    // Duplicate tick is skipped deterministically.
    assert!(step_live_runtime(101, 16_667, MODE_VERIFY).is_none());

    // `on_step` in verify mode increments `sim_steps` and updates status row counters.
    set_mode(MODE_VERIFY);
    let s0 = steps_recorded();
    assert_eq!(on_step(102, 16_667), 1);
    assert_eq!(on_step(102, 16_667), 0);
    assert_eq!(steps_recorded(), s0 + 1);

    // `on_step` in active serial mode (`X4MP_SIM_STORE=2`) steps live world and exports writebacks.
    set_mode(MODE_SERIAL);
    assert_eq!(on_step(103, 16_667), 1);
    assert_eq!(on_step(104, 16_667), 1);
    assert_eq!(steps_recorded(), s0 + 3);

    let mut buf = [0u8; 512];
    let mut row = Row::begin(&mut buf);
    fields(&mut row);
    assert!(row.fits());
    let len = row.len();
    let text = core::str::from_utf8(&buf[..len]).expect("utf8 row");
    assert!(text.contains("sim_mode=2"), "row={text}");
    assert!(text.contains("sim_steps="), "row={text}");
    assert!(text.contains("sim_v_checked="), "row={text}");
    assert!(text.contains("sim_v_diffs="), "row={text}");
    assert!(text.contains("sim_step_us="), "row={text}");

    assert!(restore());
    set_mode(MODE_OFF);
}
