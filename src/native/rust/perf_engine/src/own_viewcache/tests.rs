//! Unit tests for `perf/own_viewcache`: switch parsing, bit-exact 4-wide matrix batching,
//! shard-count invariance (`1/2/4/8`), O(1) clean-subtree skip, and shadow comparator.

use super::matmul_batch::{
    IDENTITY_MAT4, compose_world_batch4, compose_world_scalar, mat4_mul_batch4, mat4_mul_scalar,
    matrices_bit_equal, trs_to_mat4,
};
use super::soa_tree::{NO_PARENT, NodeDesc, ViewCacheTree};
use super::{MODE_OFF, MODE_REPLACE, MODE_VERIFY, parse_mode};

/// Deterministic LCG helper generating non-trivial finite floats for matrix tests.
fn next_f32(seed: &mut u64, scale: f32) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let bits = ((*seed >> 40) as u32) & 0xFFFF;
    let norm = (bits as f32 / 32768.0) - 1.0;
    norm * scale
}

/// Deterministic normalized quaternion generator from `seed`.
fn next_quat(seed: &mut u64) -> [f32; 4] {
    let x = next_f32(seed, 1.0);
    let y = next_f32(seed, 1.0);
    let z = next_f32(seed, 1.0);
    let w = next_f32(seed, 1.0) + 1.5;
    let len_sq = ((x * x + y * y) + z * z) + w * w;
    // Newton-Raphson inverse sqrt without relying on std.
    let mut inv = 1.0_f32 / (len_sq + 1.0e-6);
    for _ in 0..8 {
        inv = 0.5 * inv * (3.0 - len_sq * inv * inv);
    }
    [x * inv, y * inv, z * inv, w * inv]
}

/// Verify `X4MP_OWN_VIEWCACHE` switch parses `0|1|2` and fails closed to `0` on unset or invalid text.
#[test]
fn switch_parses_default_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_REPLACE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
    assert_eq!(parse_mode(1, b'x'), MODE_OFF);
}

/// Verify `mat4_mul_batch4` and `compose_world_batch4` match scalar reference bit-for-bit.
#[test]
fn batch4_matches_scalar_bit_for_bit() {
    let mut seed = 0x51A7_900D_u64;
    for _ in 0..64 {
        let mut parents = [IDENTITY_MAT4; 4];
        let mut pos = [[0.0_f32; 3]; 4];
        let mut rot = [[0.0_f32; 4]; 4];
        let mut scale = [[1.0_f32; 3]; 4];
        let mut locals = [IDENTITY_MAT4; 4];

        for lane in 0..4 {
            let p_pos =
                [next_f32(&mut seed, 5000.0), next_f32(&mut seed, 5000.0), next_f32(&mut seed, 5000.0)];
            let p_rot = next_quat(&mut seed);
            let p_scl = [1.0 + next_f32(&mut seed, 0.25), 1.0 + next_f32(&mut seed, 0.25), 1.0];
            parents[lane] = trs_to_mat4(p_pos, p_rot, p_scl);

            pos[lane] = [next_f32(&mut seed, 250.0), next_f32(&mut seed, 250.0), next_f32(&mut seed, 250.0)];
            rot[lane] = next_quat(&mut seed);
            scale[lane] = [
                1.0 + next_f32(&mut seed, 0.5),
                1.0 + next_f32(&mut seed, 0.5),
                1.0 + next_f32(&mut seed, 0.5),
            ];
            locals[lane] = trs_to_mat4(pos[lane], rot[lane], scale[lane]);
        }

        let mul_b4 = mat4_mul_batch4(&parents, &locals);
        let comp_b4 = compose_world_batch4(&parents, &pos, &rot, &scale);

        for lane in 0..4 {
            let mul_ref = mat4_mul_scalar(&parents[lane], &locals[lane]);
            let comp_ref = compose_world_scalar(&parents[lane], pos[lane], rot[lane], scale[lane]);
            assert!(matrices_bit_equal(&mul_b4[lane], &mul_ref), "mat4_mul_batch4 diverged on lane {lane}");
            assert!(
                matrices_bit_equal(&comp_b4[lane], &comp_ref),
                "compose_world_batch4 diverged on lane {lane}"
            );
        }
    }
}

/// Build a 200-node 8-level (`depth 0..=7`) hierarchy mixing static stations/asteroids and mobile ships.
fn build_sample_tree() -> ViewCacheTree<256> {
    let mut tree = ViewCacheTree::<256>::new();
    let mut seed = 0xCAFE_BEEF_u64;
    let mut level_ids: [[u32; 64]; 8] = [[0; 64]; 8];
    let counts = [20usize, 32, 32, 32, 24, 24, 20, 16];
    let mut rid = 1000u64;

    for (d, &cnt) in counts.iter().enumerate() {
        for k in 0..cnt {
            let parent = if d == 0 { NO_PARENT } else { level_ids[d - 1][k % counts[d - 1]] };
            let desc = NodeDesc {
                rid,
                parent,
                depth: d as u8,
                pos: [next_f32(&mut seed, 1000.0), next_f32(&mut seed, 1000.0), next_f32(&mut seed, 1000.0)],
                rot: next_quat(&mut seed),
                scale: [1.0, 1.0, 1.0],
            };
            let idx = tree.push_level_ordered(desc).expect("fits in 256-node tree");
            level_ids[d][k] = idx;
            rid += 1;
        }
    }
    tree
}

/// Verify world matrices are 100% bit-identical across `1/2/4/8` shards and match scalar reference bit-for-bit.
#[test]
fn sharded_update_bit_identical_across_1_2_4_8_shards() {
    let mut base_tree = build_sample_tree();
    let n = base_tree.len();
    assert_eq!(n, 200);

    let rep1 = base_tree.update_sharded(1);
    assert_eq!(rep1.computed, 200);
    assert_eq!(rep1.skipped, 0);

    let mut scalar_ref = [IDENTITY_MAT4; 256];
    assert_eq!(base_tree.compute_scalar_reference(&mut scalar_ref), n);
    for (i, ref_mat) in scalar_ref.iter().enumerate().take(n) {
        let got = base_tree.world_matrix(i).expect("valid index");
        assert!(matrices_bit_equal(got, ref_mat), "shard=1 diverged from scalar ref at node {i}");
    }

    for shards in [2usize, 4, 8] {
        let mut other = build_sample_tree();
        let rep = other.update_sharded(shards);
        assert_eq!(rep.computed, 200);
        for i in 0..n {
            let a = base_tree.world_matrix(i).expect("valid");
            let b = other.world_matrix(i).expect("valid");
            assert!(matrices_bit_equal(a, b), "shard={shards} diverged from shard=1 at node {i}");
        }
    }
}

/// Verify O(1) clean-subtree skip skips 90%+ static nodes while propagating dirty roots down all descendants.
#[test]
fn clean_subtree_skip_and_dirty_propagation() {
    let mut tree = build_sample_tree();
    let n = tree.len();
    let initial = tree.update_sharded(4);
    assert_eq!(initial.computed as usize, n);

    // Next epoch with zero mutations: 100% of nodes and all 8 levels skipped in O(1).
    tree.advance_epoch();
    let idle = tree.update_sharded(4);
    assert_eq!(idle.computed, 0);
    assert_eq!(idle.skipped as usize, n);
    assert_eq!(idle.levels_skipped, 8);

    // Move only root 0 (one ship/fleet out of 20 roots = ~5% of the tree).
    tree.advance_epoch();
    assert!(tree.set_local_transform(0, [42.0, -17.5, 99.25], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]));
    let partial = tree.update_sharded(4);
    assert!(partial.computed > 0 && partial.computed <= 20, "unexpected recomputed={}", partial.computed);
    assert!(partial.skipped as usize >= n * 90 / 100, "expected >=90% skipped, got {}", partial.skipped);

    // Every node (both recomputed descendants and untouched static nodes) must match full scalar reference.
    let mut scalar_ref = [IDENTITY_MAT4; 256];
    tree.compute_scalar_reference(&mut scalar_ref);
    let verify = tree.verify_against_native(&scalar_ref[..n], 0.0);
    assert_eq!(verify.checked as usize, n);
    assert_eq!(verify.mismatches, 0);
    assert_eq!(verify.max_abs_diff, 0.0);
}

/// Verify `verify_against_native` detects single-lane drift and length mismatches cleanly.
#[test]
fn shadow_verifier_detects_drift() {
    let mut tree = build_sample_tree();
    let n = tree.len();
    tree.update_sharded(2);

    let mut native = [IDENTITY_MAT4; 256];
    tree.compute_scalar_reference(&mut native);
    assert_eq!(tree.verify_against_native(&native[..n], 1.0e-6).mismatches, 0);

    // Perturb node 17's translation beyond tolerance.
    native[17][12] += 0.25;
    let bad = tree.verify_against_native(&native[..n], 1.0e-4);
    assert_eq!(bad.mismatches, 1);
    assert!((bad.max_abs_diff - 0.25).abs() < 1.0e-5);

    // Truncated native slice reports exact missing node count.
    let short = tree.verify_against_native(&native[..n - 3], 1.0);
    assert_eq!(short.mismatches, 3);
}

/// Verify static runtime `STATE` lifecycle: `push_node`, `step_update`, `fields`, and `restore`.
#[test]
fn runtime_state_and_status_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_VERIFY);
        assert_eq!(super::mode(), MODE_VERIFY);
        assert_eq!(super::push_node(NodeDesc::new(100, NO_PARENT, 0, [1.0, 2.0, 3.0])), Some(0));
        let rep = super::step_update(2);
        assert_eq!(rep.computed, 1);

        let mut buf = [0u8; 256];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii row");
        assert!(text.contains("ovc_mode=1"), "row={text}");
        assert!(text.contains("ovc_nodes=1"), "row={text}");
        assert!(super::restore());
        assert_eq!(super::mode(), MODE_OFF);
    });
}
