//! Pure-`core` unit tests for `perf/physics_scenes`: symmetric multi-player scene membership,
//! deterministic `BodyId` assignment across reversed admission order, and canonical contact ordering.
use super::live_bridge::{
    ContactImpulse, LiveBodyFrame, LivePhysicsBridge, MODE_ACTIVE, MODE_VERIFY, PlayerAnchor,
    impulses_digest, verify_contact_impulses,
};
use super::membership::{BodySpec, SceneTable, verify_membership};
use super::mode_of;
use super::scheduler::{
    ContactPair, IslandRef, contacts_digest, partition_scenes, sort_contacts, sort_islands,
};

/// Player 1 and player 2 view-point sectors yield identical active scene sets regardless of slot order.
#[test]
fn symmetric_player_scene_membership_ignores_slot_order() {
    let mut host_order = SceneTable::<8, 32>::new();
    let mut swapped_order = SceneTable::<8, 32>::new();
    let mut three_player_dup = SceneTable::<8, 32>::new();

    assert_eq!(host_order.compute_active_scenes(&[402, 105]), 2);
    assert_eq!(swapped_order.compute_active_scenes(&[105, 402]), 2);
    assert_eq!(three_player_dup.compute_active_scenes(&[402, 105, 402, 0]), 2);

    assert_eq!(host_order.active_scenes(), swapped_order.active_scenes());
    assert_eq!(host_order.active_scenes(), three_player_dup.active_scenes());
    assert_eq!(host_order.active_scenes()[0].sector_id, 105);
    assert_eq!(host_order.active_scenes()[1].sector_id, 402);
    assert_eq!(host_order.total_digest(), swapped_order.total_digest());
}

/// Deterministic `BodyId` assignment and per-scene digests are identical across forward and reversed admission order.
#[test]
fn deterministic_body_ids_and_digests_across_reversed_admission() {
    let base_specs = [
        BodySpec { owner_rid: 9001, sector_id: 105, parent_rid: 500, flags: 1 },
        BodySpec { owner_rid: 9002, sector_id: 402, parent_rid: 0, flags: 2 },
        BodySpec { owner_rid: 9003, sector_id: 105, parent_rid: 0, flags: 1 },
        BodySpec { owner_rid: 9004, sector_id: 402, parent_rid: 600, flags: 3 },
        BodySpec { owner_rid: 9005, sector_id: 105, parent_rid: 500, flags: 1 },
        // Inactive sector body must be ignored symmetrically.
        BodySpec { owner_rid: 9999, sector_id: 777, parent_rid: 0, flags: 0 },
    ];

    let mut fwd_specs = base_specs;
    let mut rev_specs = base_specs;
    rev_specs.reverse();

    let mut table_a = SceneTable::<8, 32>::new();
    let mut table_b = SceneTable::<8, 32>::new();
    table_a.compute_active_scenes(&[402, 105]);
    table_b.compute_active_scenes(&[105, 402]);

    assert_eq!(table_a.admit_bodies(&mut fwd_specs), 5);
    assert_eq!(table_b.admit_bodies(&mut rev_specs), 5);

    assert_eq!(table_a.bodies(), table_b.bodies());
    assert_eq!(table_a.scene_digest(105), table_b.scene_digest(105));
    assert_eq!(table_a.scene_digest(402), table_b.scene_digest(402));
    assert_eq!(table_a.total_digest(), table_b.total_digest());
    assert!(table_a.body_of(9999).is_none());

    // Re-parenting in reversed order still produces identical BodyIds and digests.
    let mut reparent_a = [
        BodySpec { owner_rid: 9001, sector_id: 105, parent_rid: 501, flags: 1 },
        BodySpec { owner_rid: 9003, sector_id: 402, parent_rid: 600, flags: 1 },
    ];
    let mut reparent_b = [reparent_a[1], reparent_a[0]];
    table_a.admit_bodies(&mut reparent_a);
    table_b.admit_bodies(&mut reparent_b);
    assert_eq!(table_a.bodies(), table_b.bodies());
    assert_eq!(table_a.total_digest(), table_b.total_digest());
}

/// `verify_membership` counts wrong-scene bodies accurately and yields zero when all observed bodies match.
#[test]
fn verify_membership_detects_wrong_scene_bodies() {
    let mut table = SceneTable::<8, 16>::new();
    table.compute_active_scenes(&[10, 20]);
    let mut specs = [
        BodySpec { owner_rid: 100, sector_id: 10, parent_rid: 0, flags: 0 },
        BodySpec { owner_rid: 200, sector_id: 20, parent_rid: 0, flags: 0 },
    ];
    table.admit_bodies(&mut specs);

    let ok = verify_membership(&table, &[(100, 10), (200, 20)]);
    assert_eq!(ok.checked_bodies, 2);
    assert_eq!(ok.bad_scene, 0);
    assert_eq!(ok.digest, table.total_digest());

    let bad = verify_membership(&table, &[(100, 20), (200, 20), (300, 99)]);
    assert_eq!(bad.checked_bodies, 3);
    assert_eq!(bad.bad_scene, 2);
}

/// Parallel scene partitioning spreads distant player sectors across distinct shards deterministically.
#[test]
fn parallel_partition_places_distant_sectors_on_separate_shards() {
    let mut table = SceneTable::<8, 16>::new();
    table.compute_active_scenes(&[300, 100, 200, 400]);
    let plan = partition_scenes::<8>(table.active_scenes(), 2);
    assert_eq!(plan.shard_count, 2);
    assert_eq!(plan.shards[0].sector_ids(), &[100, 300]);
    assert_eq!(plan.shards[1].sector_ids(), &[200, 400]);
}

/// Canonical contact and island sorting is invariant to discovery permutation and swapped `(A, B)` body order.
#[test]
fn canonical_contact_and_island_ordering_is_permutation_invariant() {
    let mut order_a = [
        ContactPair {
            sector_id: 20,
            body_a_rid: 500,
            body_b_rid: 100,
            sub_shape_id: 2,
            penetration: 0.05,
            normal: [0.0, 1.0, 0.0],
        },
        ContactPair {
            sector_id: 10,
            body_a_rid: 300,
            body_b_rid: 400,
            sub_shape_id: 1,
            penetration: 0.02,
            normal: [1.0, 0.0, 0.0],
        },
        ContactPair {
            sector_id: 20,
            body_a_rid: 100,
            body_b_rid: 500,
            sub_shape_id: 0,
            penetration: 0.01,
            normal: [0.0, -1.0, 0.0],
        },
    ];
    // Same contacts discovered in reversed order and with body_a/body_b flipped on the first entry.
    let mut order_b = [
        order_a[2],
        ContactPair {
            sector_id: 20,
            body_a_rid: 100,
            body_b_rid: 500,
            sub_shape_id: 2,
            penetration: 0.05,
            normal: [0.0, -1.0, 0.0],
        },
        ContactPair {
            sector_id: 10,
            body_a_rid: 400,
            body_b_rid: 300,
            sub_shape_id: 1,
            penetration: 0.02,
            normal: [-1.0, 0.0, 0.0],
        },
    ];

    sort_contacts(&mut order_a);
    sort_contacts(&mut order_b);
    assert_eq!(order_a, order_b);
    assert_eq!(contacts_digest(&order_a), contacts_digest(&order_b));
    assert!(order_a[0].sort_key() < order_a[1].sort_key());
    assert!(order_a[1].sort_key() < order_a[2].sort_key());

    let mut islands = [
        IslandRef { sector_id: 20, min_body_rid: 90, body_count: 4, first_contact: 2, contact_count: 3 },
        IslandRef { sector_id: 10, min_body_rid: 50, body_count: 2, first_contact: 0, contact_count: 1 },
        IslandRef { sector_id: 20, min_body_rid: 12, body_count: 3, first_contact: 1, contact_count: 1 },
    ];
    sort_islands(&mut islands);
    assert_eq!(islands[0].sector_id, 10);
    assert_eq!(islands[1].min_body_rid, 12);
    assert_eq!(islands[2].min_body_rid, 90);
}

/// Switch `X4MP_OWN_PHYS_SCENES` defaults to off (0) when unset or invalid.
#[test]
fn switch_defaults_off() {
    assert_eq!(mode_of(0, 0, 2, 0), 0);
    assert_eq!(mode_of(1, b'0', 2, 0), 0);
    assert_eq!(mode_of(1, b'1', 2, 0), 1);
    assert_eq!(mode_of(1, b'2', 2, 0), 2);
    assert_eq!(mode_of(1, b'9', 2, 0), 0);
}

/// Build a 4-sector multi-player high-attention fixture with colliding bodies and external contacts.
fn make_physics_fixtures() -> ([PlayerAnchor; 4], [LiveBodyFrame; 12], [ContactPair; 2]) {
    let anchors = [
        PlayerAnchor {
            player_slot: 0,
            anchor_rid: 1001,
            sector_id: 303,
            attention_radius: 40_000.0,
            pos: [0.0; 3],
        },
        PlayerAnchor {
            player_slot: 1,
            anchor_rid: 1002,
            sector_id: 101,
            attention_radius: 40_000.0,
            pos: [100.0, 0.0, 0.0],
        },
        PlayerAnchor {
            player_slot: 2,
            anchor_rid: 1003,
            sector_id: 404,
            attention_radius: 40_000.0,
            pos: [0.0, 50.0, 0.0],
        },
        PlayerAnchor {
            player_slot: 3,
            anchor_rid: 1004,
            sector_id: 202,
            attention_radius: 40_000.0,
            pos: [0.0, 0.0, 25.0],
        },
    ];

    let sectors = [101u32, 202, 303, 404];
    let mut bodies = [LiveBodyFrame::EMPTY; 12];
    for (s_idx, &sec) in sectors.iter().enumerate() {
        let base_rid = 5000 + (s_idx as u64) * 100;
        // Pair of overlapping bodies moving toward each other + one third overlapping neighbor.
        bodies[s_idx * 3] = LiveBodyFrame {
            owner_rid: base_rid + 1,
            sector_id: sec,
            observed_scene_sector: sec,
            parent_rid: 0,
            flags: 1,
            pos: [0.0, 0.0, 0.0],
            vel: [18.0 + (s_idx as f32) * 2.0, 1.5, -0.5],
            radius: 10.0,
            inv_mass: 0.25,
            restitution: 0.4,
        };
        bodies[s_idx * 3 + 1] = LiveBodyFrame {
            owner_rid: base_rid + 2,
            sector_id: sec,
            observed_scene_sector: sec,
            parent_rid: 0,
            flags: 1,
            pos: [14.0, 1.0, 0.0],
            vel: [-12.0, -2.5, 0.75],
            radius: 10.0,
            inv_mass: 0.5,
            restitution: 0.6,
        };
        bodies[s_idx * 3 + 2] = LiveBodyFrame {
            owner_rid: base_rid + 3,
            sector_id: sec,
            observed_scene_sector: if s_idx == 2 { 101 } else { sec },
            parent_rid: 0,
            flags: 1,
            pos: [27.0, 2.0, 0.5],
            vel: [-25.0, 0.5, 0.0],
            radius: 10.0,
            inv_mass: 0.2,
            restitution: 0.3,
        };
    }

    let external = [
        ContactPair {
            sector_id: 202,
            body_a_rid: 5102,
            body_b_rid: 5101,
            sub_shape_id: 7,
            penetration: 0.15,
            normal: [-1.0, 0.0, 0.0],
        },
        ContactPair {
            sector_id: 404,
            body_a_rid: 5303,
            body_b_rid: 5302,
            sub_shape_id: 3,
            penetration: 0.08,
            normal: [-1.0, 0.0, 0.0],
        },
    ];
    (anchors, bodies, external)
}

/// Run one full active `LivePhysicsBridge` step with configurable worker count and ingestion/shard order.
#[inline(never)]
fn run_live_physics_active(
    workers: usize,
    reverse_inputs: bool,
    reverse_shards: bool,
    impulses_out: &mut [ContactImpulse; 32],
) -> (usize, u64, u64, u64, usize) {
    let (mut anchors, mut bodies, mut external) = make_physics_fixtures();
    if reverse_inputs {
        anchors.reverse();
        bodies.reverse();
        external.reverse();
        for c in &mut external {
            // Swap (A, B) and negate normal to prove canonical orientation invariance.
            let tmp = c.body_a_rid;
            c.body_a_rid = c.body_b_rid;
            c.body_b_rid = tmp;
            c.normal = [-c.normal[0], -c.normal[1], -c.normal[2]];
        }
    }

    let mut bridge = LivePhysicsBridge::<8, 32, 32>::new_with_mode(MODE_ACTIVE);
    assert_eq!(bridge.ingest_player_anchors(&anchors), 4);
    let (admitted, _report) = bridge.assign_bodies_to_scenes(&bodies);
    assert_eq!(admitted, 12);
    assert_eq!(bridge.ingest_external_contacts(&external), 2);
    let _plan = bridge.step_scenes_parallel_ordered(workers, reverse_shards);
    let summary = bridge.commit_canonical_contacts(impulses_out);
    (
        summary.impulses_committed,
        summary.scene_digest,
        summary.contact_digest,
        summary.impulse_digest,
        bridge.rebody_ops().len(),
    )
}

/// Verify `X4MP_OWN_PHYS_SCENES=1` reports 0 diffs on matching scenes/impulses and catches wrong-scene + 1-bit divergence.
#[test]
fn live_bridge_verify_mode_detects_wrong_scene_and_one_bit_impulse_diff() {
    let (anchors, mut bodies, _external) = make_physics_fixtures();
    // Make every observed scene match the rule table first.
    for b in &mut bodies {
        b.observed_scene_sector = b.sector_id;
    }

    let mut verify_ok = LivePhysicsBridge::<8, 32, 32>::new_with_mode(MODE_VERIFY);
    assert_eq!(verify_ok.ingest_player_anchors(&anchors), 4);
    let (_admitted, report_ok) = verify_ok.assign_bodies_to_scenes(&bodies);
    assert_eq!(report_ok.checked_bodies, 12);
    assert_eq!(report_ok.bad_scene, 0);
    let _ = verify_ok.step_scenes_parallel(4);
    let mut unused = [ContactImpulse::EMPTY; 32];
    let sum_ok = verify_ok.commit_canonical_contacts(&mut unused);
    assert_eq!(sum_ok.mode, MODE_VERIFY);
    assert_eq!(sum_ok.verify_bad_scene, 0);
    assert_eq!(sum_ok.impulses_committed, 0);
    assert!(sum_ok.contacts_found >= 8);

    // Inject one wrong-scene placement and confirm verify mode catches it immediately.
    bodies[4].observed_scene_sector = 999;
    let mut verify_bad = LivePhysicsBridge::<8, 32, 32>::new_with_mode(MODE_VERIFY);
    assert_eq!(verify_bad.ingest_player_anchors(&anchors), 4);
    let (_admitted, report_bad) = verify_bad.assign_bodies_to_scenes(&bodies);
    assert_eq!(report_bad.bad_scene, 1);
    let _ = verify_bad.step_scenes_parallel(2);
    let sum_bad = verify_bad.commit_canonical_contacts(&mut unused);
    assert_eq!(sum_bad.verify_bad_scene, 1);

    // Compare active impulse output: 0 diffs on exact match, 1 diff on injected 1-bit LSB flip.
    let mut expected = [ContactImpulse::EMPTY; 32];
    let (n, _, _, _, _) = run_live_physics_active(1, false, false, &mut expected);
    assert!(n >= 8);
    assert_eq!(verify_contact_impulses(&expected[..n], &expected[..n]), (n as u64, 0));

    let mut mutated = expected;
    mutated[2].impulse_mag = f32::from_bits(mutated[2].impulse_mag.to_bits() ^ 1);
    assert_eq!(verify_contact_impulses(&expected[..n], &mutated[..n]), (n as u64, 1));
}

/// Verify `X4MP_OWN_PHYS_SCENES=2` produces bit-identical contact impulses across 1/2/4/8 workers and reversed ingestion.
#[test]
fn live_bridge_active_bit_identical_impulses_across_1_2_4_8_workers_and_reversed_ingestion() {
    let mut base_impulses = [ContactImpulse::EMPTY; 32];
    let (base_n, base_s_dig, base_c_dig, base_i_dig, base_rebody) =
        run_live_physics_active(1, false, false, &mut base_impulses);
    assert!(base_n >= 8);
    assert_eq!(base_rebody, 1);
    assert_eq!(base_i_dig, impulses_digest(&base_impulses[..base_n]));

    // Every committed impulse must be canonically oriented and strictly sorted.
    for i in 0..base_n {
        assert!(base_impulses[i].body_a_rid <= base_impulses[i].body_b_rid);
        if i > 0 {
            let prev = (
                base_impulses[i - 1].sector_id,
                base_impulses[i - 1].body_a_rid,
                base_impulses[i - 1].body_b_rid,
                base_impulses[i - 1].sub_shape_id,
            );
            let cur = (
                base_impulses[i].sector_id,
                base_impulses[i].body_a_rid,
                base_impulses[i].body_b_rid,
                base_impulses[i].sub_shape_id,
            );
            assert!(prev < cur, "impulses out of canonical order at index {i}");
        }
    }

    let cases = [
        (1usize, true, false),
        (2, false, false),
        (2, true, true),
        (4, false, false),
        (4, true, true),
        (8, false, false),
        (8, true, true),
    ];
    let mut cand_impulses = [ContactImpulse::EMPTY; 32];
    for (workers, rev_in, rev_shards) in cases {
        let (n, s_dig, c_dig, i_dig, rebody) =
            run_live_physics_active(workers, rev_in, rev_shards, &mut cand_impulses);
        assert_eq!(n, base_n);
        assert_eq!(s_dig, base_s_dig);
        assert_eq!(c_dig, base_c_dig);
        assert_eq!(i_dig, base_i_dig);
        assert_eq!(rebody, base_rebody);
        assert_eq!(
            &cand_impulses[..n],
            &base_impulses[..base_n],
            "contact impulses diverged for workers={workers} rev_in={rev_in} rev_shards={rev_shards}"
        );
    }
}
