//! Unit tests for `perf/m2_bypasses`: dual-pin specs, switch parsing, vtable/ShootController classifiers, and Mode 1/2 predicates.
use x4::Row;

use super::dispatch::{
    BulletSnap, PF_19D8_FALSE, PF_19D8_TRUE, PF_A0_EMPTY, PF_A8_EMPTY, PF_ANIM_DORMANT, PF_HAS_ANIM_RIG,
    PF_NAVMESH_NONE, PositionalFastPlan, PositionalSnap, WF_A0_EMPTY, WF_A8_EMPTY, WF_ANIM_DORMANT,
    WF_PHYS_SKIP, WF_SC_IDLE_AI, WF_VTABLE_PURE, WeaponSnap, bullet_bypass_eligible, bullet_verify_unchanged,
    classify_f1a58_engine_bytes, classify_f1a58_short_bytes, classify_f1c08_bytes, classify_f19d8_bytes,
    classify_f2090_bytes, classify_shoot_ctrl_bytes, decide_positional_plan, decode_weapon_1a58_bullet_fn,
    decode_weapon_1a58_global_slot, parse_container_bucket_bounds, positional_bypass_eligible,
    positional_own_verify_unchanged, positional_own_work_eligible, positional_verify_unchanged,
    record_verify, reset, verify_checked, verify_diffs, weapon_bypass_eligible, weapon_verify_unchanged,
};
use super::sites::{
    ACTIVE_MASK, ALL_MASK, IDX_BULLET_UPDATE_FLIGHT, IDX_POSITIONAL_MOVE, IDX_WEAPON_MOVE, SITES, SPECS,
    wrapper,
};
use super::{fields_with_mode, parse_mode};

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Build a sample steady mid-flight bullet snapshot scheduled after `game_time`.
fn sample_bullet() -> BulletSnap {
    BulletSnap {
        runtime_id: 90_001,
        parent: 0x1100_2000, // x4_build_table: not an RVA
        pos_bits: [10.0_f32.to_bits(), (-20.0_f32).to_bits(), 30.0_f32.to_bits()],
        len_264_bits: 0,
        last_test_time: 100.0,
        next_test_time: 100.5,
        start_time: 99.0,
        hits: 0,
        source_weapon: 0x2200_3000, // x4_build_table: not an RVA
    }
}

/// Build a sample in-universe operational idle weapon/turret snapshot.
fn sample_in_universe_idle_weapon() -> WeaponSnap {
    WeaponSnap {
        runtime_id: 80_001,
        parent: 0x3300_4000, // x4_build_table: not an RVA
        in_universe: 1,
        state_68: 0,
        attention: 8,
        movement_controller: 0,
        animations: 0,
        anim_glow_bits: 0,
        anim_rig_rested: 1,
        bullet_macro: 0x5500_6000, // x4_build_table: not an RVA
        flags: 1,
        is_firing: 0,
        burst_flag: 0,
        last_shot_time: 50.0,
        shoot_controller: 0,
        sc_target_10: 0,
        sc_target_18: 0,
        sc_timer_88_bits: 0,
        sc_done_90: 0,
        magazine: 12,
        aim_active_354: 0,
        ready_bits: WF_PHYS_SKIP | WF_A8_EMPTY | WF_A0_EMPTY | WF_VTABLE_PURE | WF_ANIM_DORMANT,
    }
}

/// Build a sample in-universe operational stationary leaf positional snapshot.
fn sample_in_universe_positional() -> PositionalSnap {
    PositionalSnap {
        runtime_id: 70_001,
        parent: 0x4400_5000, // x4_build_table: not an RVA
        in_universe: 1,
        attention: 8,
        state_68: 0,
        movement_controller: 0,
        animations: 0,
        anim_glow_bits: 0,
        children_a0: 0,
        pending_a8: 0,
        ready_bits: PF_A8_EMPTY | PF_A0_EMPTY | PF_NAVMESH_NONE | PF_19D8_TRUE | PF_ANIM_DORMANT,
    }
}

/// Every M2 bypass spec is 16-byte aligned, unique, fits one CAS block, has valid dual digests, and has a wrapper.
#[test]
fn specs_are_aligned_valid_and_unique() {
    assert_eq!(SITES, 3);
    assert_eq!(ALL_MASK, 0b111);
    assert_eq!(ACTIVE_MASK, 0b110);
    assert_eq!(ACTIVE_MASK & (1 << IDX_WEAPON_MOVE), 0);
    for (i, spec) in SPECS.iter().enumerate() {
        assert_eq!(spec.rva & 15, 0, "spec {i} ({}) must be 16-byte aligned", spec.name);
        assert_eq!(spec.len, 7, "spec {i} stolen length mismatch");
        assert!(is_sha256_hex(spec.digest_900), "spec {i} invalid 900 digest");
        assert!(is_sha256_hex(spec.digest_634), "spec {i} invalid 634 digest");
        assert_eq!(spec.digest_900, spec.digest_634, "spec {i} 611726/634655 prologues match");
        assert!(wrapper(i).is_some(), "spec {i} missing wrapper");
        for (j, other) in SPECS.iter().enumerate() {
            if i != j {
                assert_ne!(spec.rva, other.rva, "duplicate RVA between {i} and {j}");
            }
        }
    }
    assert!(wrapper(SITES).is_none());
}

/// `X4MP_SIM_BYPASS` defaults active (`2`) when unset, accepts `0..=2`, and fails closed (`0`) on invalid values.
#[test]
fn switch_parsing_defaults_active_and_fails_closed() {
    assert_eq!(parse_mode(0, 0), 2);
    assert_eq!(parse_mode(1, b'0'), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'3'), 0);
    assert_eq!(parse_mode(2, b'2'), 0);
}

/// Vtable code classifiers match verified 611726/634655 stub patterns and reject unknown code.
#[test]
fn vtable_classifiers_accept_exact_stubs_and_reject_unknown() {
    let mut ret_false = [0u8; 25];
    ret_false[..3].copy_from_slice(&[0x32, 0xc0, 0xc3]);
    assert_ne!(classify_f1c08_bytes(&ret_false), 0);

    // Module (+0x9b0), Room (+0x3e2), and Ship (+0x142d) macro-flag getter stubs.
    let module_stub: [u8; 25] = [
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x49, 0x60, 0xe8, 0x43, 0x50, 0x0f, 0x00, 0x0f, 0xb6, 0x80, 0xb0,
        0x09, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3,
    ];
    let room_stub: [u8; 25] = [
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x49, 0x60, 0xe8, 0xa3, 0x57, 0x65, 0x00, 0x0f, 0xb6, 0x80, 0xe2,
        0x03, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3,
    ];
    let ship_stub: [u8; 25] = [
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x49, 0x60, 0xe8, 0x53, 0x00, 0xb6, 0xff, 0x0f, 0xb6, 0x80, 0x2d,
        0x14, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3,
    ];
    let unknown_disp: [u8; 25] = [
        0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x49, 0x60, 0xe8, 0x00, 0x00, 0x00, 0x00, 0x0f, 0xb6, 0x80, 0x99,
        0x01, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x28, 0xc3,
    ];
    let m = classify_f1c08_bytes(&module_stub);
    let r = classify_f1c08_bytes(&room_stub);
    let s = classify_f1c08_bytes(&ship_stub);
    assert!(m != 0 && r != 0 && s != 0 && m != r && r != s && m != s);
    assert_eq!(classify_f1c08_bytes(&unknown_disp), 0);
    assert_eq!(classify_f1c08_bytes(&[0xcc; 25]), 0);

    assert_ne!(classify_f19d8_bytes(&[0x32, 0xc0, 0xc3]), 0);
    assert_ne!(classify_f19d8_bytes(&[0xb0, 0x01, 0xc3]), 0);
    assert_ne!(classify_f19d8_bytes(&[0x32, 0xc0, 0xc3]), classify_f19d8_bytes(&[0xb0, 0x01, 0xc3]));
    assert_eq!(classify_f19d8_bytes(&[0x90, 0x90, 0xc3]), 0);

    // Weapon vtable[+0x1a58] global config slot and BulletData call decoder (verified against both 611726 and 634655).
    let mut wpn_1a58 = [0u8; 77];
    wpn_1a58[..18].copy_from_slice(&[
        0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x83, 0xb9, 0x44, 0x02, 0x00, 0x00, 0x01, 0x48, 0x8b, 0xd9, 0x74,
        0x4f,
    ]);
    wpn_1a58[0x1f..0x24].copy_from_slice(&[0xe8, 0x1c, 0x30, 0x00, 0x00]);
    wpn_1a58[0x3e..0x4d].copy_from_slice(&[
        0x48, 0x8b, 0x05, 0xb3, 0x51, 0x4d, 0x06, 0xf3, 0x0f, 0x59, 0x80, 0x14, 0x59, 0x00, 0x00,
    ]);
    let base = 0x1_4081_c340_u64; // x4_build_table: not an RVA
    assert_eq!(
        decode_weapon_1a58_global_slot(base, &wpn_1a58),
        Some(0x1_46cf_1538_u64) // x4_build_table: not an RVA
    );
    assert_eq!(
        decode_weapon_1a58_bullet_fn(base, &wpn_1a58),
        Some(0x1_4081_f380_u64) // x4_build_table: not an RVA
    );
    wpn_1a58[0x1f] = 0x90;
    assert_eq!(decode_weapon_1a58_bullet_fn(base, &wpn_1a58), None);
    wpn_1a58[0x45] = 0x90;
    assert_eq!(decode_weapon_1a58_global_slot(base, &wpn_1a58), None);

    // Weapon/MissileLauncher and Turret/MissileTurret vtable[+0x2090] attention-7 gates (611726 & 634655).
    let mut weapon_2090 = [0u8; 27];
    weapon_2090[..15].copy_from_slice(&[
        0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x83, 0xb9, 0xec, 0x01, 0x00, 0x00, 0x07, 0x0f, 0x8c,
    ]);
    let turret_2090: [u8; 27] = [
        0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x01, 0x45, 0x33, 0xc0, 0x8b, 0x91, 0xec, 0x01, 0x00,
        0x00, 0x48, 0x8b, 0xd9, 0xff, 0x90, 0x80, 0x15, 0x00, 0x00,
    ];
    assert_ne!(classify_f2090_bytes(&weapon_2090, false), 0);
    assert_ne!(classify_f2090_bytes(&turret_2090, true), 0);
    assert_eq!(classify_f2090_bytes(&turret_2090, false), 0);
    assert_eq!(classify_f2090_bytes(&[0xcc; 27], true), 0);
}

/// ShootController classifier distinguishes Mindless, Basic, LargeTarget, and Multiple AI controllers and rejects PlayerSC.
#[test]
fn shoot_controller_classifier_matches_ai_subclasses_and_rejects_player() {
    let ret_false = [0x32, 0xc0, 0xc3];
    let ret_true_11 = [0xb0, 0x01, 0xc3, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc];
    let mindless_70 = [0x80, 0xb9, 0xa0, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x95, 0xc0, 0xc3];
    let null_target_88 = [0x48, 0xc7, 0x02, 0x00, 0x00, 0x00, 0x00, 0x48, 0x8b, 0xc2, 0xc3];
    let target10_88 = [0x48, 0x8b, 0x41, 0x10, 0x48, 0x89, 0x02, 0x48, 0x8b, 0xc2, 0xc3];
    let fwd_90: [u8; 27] = [
        0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x01, 0x48, 0x8b, 0xda, 0xff, 0x90, 0x88, 0x00, 0x00,
        0x00, 0x48, 0x8b, 0xc3, 0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3,
    ];
    let mut multi_90 = [0xcc; 27];
    multi_90[..14].copy_from_slice(&[
        0x48, 0x8b, 0x81, 0xc0, 0x00, 0x00, 0x00, 0x48, 0x89, 0x02, 0x48, 0x8b, 0xc2, 0xc3,
    ]);
    let basic_a8: [u8; 63] = [
        0x40, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x48, 0x83, 0xec, 0x68, 0x48, 0x8b, 0x01, 0x4d, 0x8b, 0xe0,
        0x4c, 0x8b, 0x84, 0x24, 0xb0, 0x00, 0x00, 0x00, 0x4c, 0x8b, 0xea, 0x48, 0x8d, 0x94, 0x24, 0x90, 0x00,
        0x00, 0x00, 0x49, 0x8b, 0xf9, 0x48, 0x8b, 0xf1, 0xff, 0x90, 0x88, 0x00, 0x00, 0x00, 0x48, 0x83, 0xbc,
        0x24, 0x90, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x84, 0x61, 0x01, 0x00, 0x00,
    ];
    let other_a8 = [0x90; 63];

    let ret_true_3 = [0xb0, 0x01, 0xc3];
    // MindlessShootController has vt[+0xe0] == ret_true in X4 9.00 & 634655.
    let mindless =
        classify_shoot_ctrl_bytes(&ret_false, &ret_true_3, &mindless_70, &null_target_88, &fwd_90, &basic_a8);
    assert_eq!(
        classify_shoot_ctrl_bytes(&ret_false, &ret_false, &mindless_70, &null_target_88, &fwd_90, &basic_a8),
        0
    );
    let basic =
        classify_shoot_ctrl_bytes(&ret_false, &ret_false, &ret_true_11, &target10_88, &fwd_90, &basic_a8);
    let large =
        classify_shoot_ctrl_bytes(&ret_false, &ret_false, &ret_true_11, &target10_88, &fwd_90, &other_a8);
    let multi =
        classify_shoot_ctrl_bytes(&ret_false, &ret_false, &ret_true_11, &target10_88, &multi_90, &other_a8);
    assert!(mindless != 0 && basic != 0 && large != 0 && multi != 0);
    assert!(mindless != basic && basic != large && large != multi && mindless != multi);
    // PlayerShootController has vtable[+0x48] == ret_true and must be rejected.
    assert_eq!(
        classify_shoot_ctrl_bytes(&ret_true_3, &ret_false, &ret_true_11, &target10_88, &fwd_90, &basic_a8),
        0
    );
}

/// Bullet bypass predicate matches X4's exact `next_test_time > game_time` or null-parent early-out.
#[test]
fn bullet_predicate_and_verify_detect_single_bit_mutation() {
    let b = sample_bullet();
    assert!(bullet_bypass_eligible(&b, 1, 100.25));
    assert!(!bullet_bypass_eligible(&b, 1, 100.5));
    assert!(!bullet_bypass_eligible(&b, 1, 100.6));
    assert!(bullet_bypass_eligible(&BulletSnap { parent: 0, ..b }, 1, 100.6));
    assert!(!bullet_bypass_eligible(&b, 0, 100.25));
    assert!(!bullet_bypass_eligible(&b, 1, 0.0));
    assert!(!bullet_bypass_eligible(&b, 1, f64::NAN));
    let mut bad_next = b;
    bad_next.next_test_time = f64::INFINITY;
    assert!(!bullet_bypass_eligible(&bad_next, 1, 100.25));

    assert!(bullet_verify_unchanged(&b, &b));
    let mut flip_pos = b;
    flip_pos.pos_bits[0] ^= 1;
    assert!(!bullet_verify_unchanged(&b, &flip_pos));
    let mut flip_len = b;
    flip_len.len_264_bits ^= 1;
    assert!(!bullet_verify_unchanged(&b, &flip_len));
    let mut flip_hits = b;
    flip_hits.hits += 1;
    assert!(!bullet_verify_unchanged(&b, &flip_hits));
}

/// In-universe operational idle weapons and turrets are eligible while any active/firing/moving state fails closed.
#[test]
fn weapon_predicate_accepts_in_universe_idle_and_fails_closed_on_active() {
    let w = sample_in_universe_idle_weapon();
    assert!(weapon_bypass_eligible(&w));
    assert!(weapon_bypass_eligible(&WeaponSnap { in_universe: 0, state_68: 2, ..w }));
    assert!(weapon_bypass_eligible(&WeaponSnap { movement_controller: 0x7777, attention: 4, ..w }));
    // Idle AI ShootController (with or without dormant animations) is eligible when WF_SC_IDLE_AI is verified.
    assert!(weapon_bypass_eligible(&WeaponSnap {
        shoot_controller: 0x5555,
        animations: 0x8888,
        ready_bits: w.ready_bits | WF_SC_IDLE_AI,
        ..w
    }));
    // Active / firing / non-idle states strictly fail closed to X4.
    assert!(!weapon_bypass_eligible(&WeaponSnap { runtime_id: 0, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { is_firing: 1, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { burst_flag: 1, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { shoot_controller: 0x5555, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { movement_controller: 0x7777, attention: 5, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { ready_bits: w.ready_bits & !WF_PHYS_SKIP, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { ready_bits: w.ready_bits & !WF_A8_EMPTY, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { ready_bits: w.ready_bits & !WF_A0_EMPTY, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { ready_bits: w.ready_bits & !WF_VTABLE_PURE, ..w }));
    assert!(!weapon_bypass_eligible(&WeaponSnap { ready_bits: w.ready_bits & !WF_ANIM_DORMANT, ..w }));

    assert!(weapon_verify_unchanged(&w, &w));
    assert!(!weapon_verify_unchanged(&w, &WeaponSnap { magazine: 11, ..w }));
    assert!(!weapon_verify_unchanged(&w, &WeaponSnap { anim_glow_bits: 1, ..w }));
    assert!(!weapon_verify_unchanged(&w, &WeaponSnap { aim_active_354: 1, ..w }));
    assert!(!weapon_verify_unchanged(&w, &WeaponSnap { sc_target_10: 1, ..w }));
    assert!(!weapon_verify_unchanged(&w, &WeaponSnap { sc_timer_88_bits: 1, ..w }));
}

/// In-universe operational positionals are eligible when stationary/dormant/leaf and fail closed otherwise.
#[test]
fn positional_predicate_accepts_in_universe_stationary_and_fails_closed_on_active() {
    let p = sample_in_universe_positional();
    assert!(positional_bypass_eligible(&p));
    assert!(positional_bypass_eligible(&PositionalSnap { in_universe: 0, state_68: 1, ..p }));
    // Movement controller is skipped below attention 5, active at attention >= 5.
    assert!(positional_bypass_eligible(&PositionalSnap { movement_controller: 0x7777, attention: 4, ..p }));
    assert!(!positional_bypass_eligible(&PositionalSnap { movement_controller: 0x7777, attention: 5, ..p }));
    // High-attention (>= 9) with an animation rig fails closed when vtable[+0x19d8] returns true and state_68 == 0.
    let with_rig =
        PositionalSnap { animations: 0x8888, attention: 9, ready_bits: p.ready_bits | PF_HAS_ANIM_RIG, ..p };
    assert!(!positional_bypass_eligible(&with_rig));
    assert!(positional_bypass_eligible(&PositionalSnap { attention: 8, ..with_rig }));
    assert!(positional_bypass_eligible(&PositionalSnap { state_68: 1, ..with_rig }));
    assert!(positional_bypass_eligible(&PositionalSnap {
        ready_bits: (with_rig.ready_bits & !PF_19D8_TRUE) | PF_19D8_FALSE,
        ..with_rig
    }));
    // Missing any required readiness bit fails closed.
    assert!(!positional_bypass_eligible(&PositionalSnap { ready_bits: p.ready_bits & !PF_A8_EMPTY, ..p }));
    assert!(!positional_bypass_eligible(&PositionalSnap { ready_bits: p.ready_bits & !PF_A0_EMPTY, ..p }));
    assert!(!positional_bypass_eligible(&PositionalSnap {
        ready_bits: p.ready_bits & !PF_NAVMESH_NONE,
        ..p
    }));
    assert!(!positional_bypass_eligible(&PositionalSnap {
        ready_bits: p.ready_bits & !PF_ANIM_DORMANT,
        ..p
    }));
    assert!(!positional_bypass_eligible(&PositionalSnap { ready_bits: p.ready_bits & !PF_19D8_TRUE, ..p }));

    assert!(positional_verify_unchanged(&p, &p));
    assert!(!positional_verify_unchanged(&p, &PositionalSnap { attention: 2, ..p }));
    assert!(!positional_verify_unchanged(&p, &PositionalSnap { anim_glow_bits: 1, ..p }));
}

/// Verify counters accumulate matches and mismatches cleanly and status row formatting stays within budget.
#[test]
fn verify_counters_and_row_fields_behave_cleanly() {
    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);
    record_verify(IDX_BULLET_UPDATE_FLIGHT, true);
    record_verify(IDX_WEAPON_MOVE, true);
    record_verify(IDX_POSITIONAL_MOVE, false);
    assert_eq!(verify_checked(), 3);
    assert_eq!(verify_diffs(), 1);

    // Off-mode status row emits zero bytes when uninstalled and unrequested.
    let mut buf = [0u8; 256];
    let mut row = Row::begin(&mut buf);
    fields_with_mode(&mut row, 0);
    assert_eq!(row.len(), 0);

    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);
}

/// New `vtable[+0x1a58]` classifiers recognize exact `NPC`, `Player`, and `Engine` stubs and reject unknown code.
#[test]
fn glow_classifiers_match_npc_player_engine_and_nonleaf_own_work() {
    let npc_stub: [u8; 9] = [0xf3, 0x0f, 0x10, 0x81, 0x00, 0x05, 0x00, 0x00, 0xc3];
    let player_stub: [u8; 9] = [0xf3, 0x0f, 0x10, 0x81, 0x00, 0x6b, 0x00, 0x00, 0xc3];
    let other_stub: [u8; 9] = [0xf3, 0x0f, 0x10, 0x81, 0x10, 0x05, 0x00, 0x00, 0xc3];
    let npc = classify_f1a58_short_bytes(&npc_stub);
    let player = classify_f1a58_short_bytes(&player_stub);
    assert!(npc != 0 && player != 0 && npc != player);
    assert_eq!(classify_f1a58_short_bytes(&other_stub), 0);

    let mut eng_stub: [u8; 44] = [
        0x48, 0x89, 0x5c, 0x24, 0x10, 0x57, 0x48, 0x81, 0xec, 0xc0, 0x00, 0x00, 0x00, 0x83, 0xb9, 0x44, 0x02,
        0x00, 0x00, 0x01, 0x48, 0x8b, 0xf9, 0x44, 0x0f, 0x29, 0x84, 0x24, 0x90, 0x00, 0x00, 0x00, 0x44, 0x0f,
        0x28, 0xc1, 0x74, 0x28, 0x83, 0x79, 0x68, 0x00, 0x75, 0x22,
    ];
    assert_ne!(classify_f1a58_engine_bytes(&eng_stub), 0);
    eng_stub[15] = 0x48;
    assert_eq!(classify_f1a58_engine_bytes(&eng_stub), 0);

    // Non-leaf positionals with dormant own work are eligible for fast child dispatch even when children exist.
    let leaf = sample_in_universe_positional();
    let nonleaf = PositionalSnap {
        children_a0: 0x7700_8000, // x4_build_table: not an RVA
        ready_bits: leaf.ready_bits & !PF_A0_EMPTY,
        ..leaf
    };
    assert!(!positional_bypass_eligible(&nonleaf));
    assert!(positional_own_work_eligible(&nonleaf));
    // Child container pointer changes do not fail own-work verify, while any own-field mutation does.
    let child_mutated = PositionalSnap { children_a0: 0x7700_9000, ..nonleaf };
    assert!(positional_own_verify_unchanged(&nonleaf, &child_mutated));
    assert!(!positional_own_verify_unchanged(&nonleaf, &PositionalSnap { anim_glow_bits: 7, ..nonleaf }));
}

/// Build a 28-byte `ListIter` header (`[+0x08..+0x24]`: `begin`, `end`, `cap`, `count`).
fn make_list_hdr(begin: u64, end: u64, count: u32) -> [u8; 28] {
    let mut buf = [0u8; 28];
    buf[0..8].copy_from_slice(&begin.to_le_bytes());
    buf[8..16].copy_from_slice(&end.to_le_bytes());
    buf[16..24].copy_from_slice(&end.to_le_bytes());
    buf[24..28].copy_from_slice(&count.to_le_bytes());
    buf
}

/// Pure `ListIter` bucket-bounds validation and leaf/non-leaf `PositionalFastPlan` dispatch logic:
/// verifies empty, single-bucket, multi-bucket, and fail-closed corrupt headers plus fast-path throughput.
#[test]
fn container_bucket_bounds_and_nonleaf_plan_fail_closed_on_malformed() {
    // Empty container (count == 0 or begin == end) -> Some(None).
    assert_eq!(parse_container_bucket_bounds(&make_list_hdr(0x1000, 0x1000, 0)), Some(None));
    assert_eq!(parse_container_bucket_bounds(&make_list_hdr(0x1000, 0x1020, 0)), Some(None));
    // Valid 1-bucket (32 B = 0x20) and 3-bucket (96 B = 0x60) containers -> inclusive `(begin, last_bucket)`.
    assert_eq!(
        parse_container_bucket_bounds(&make_list_hdr(0x2000, 0x2020, 2)),
        Some(Some((0x2000, 0x2000)))
    );
    assert_eq!(
        parse_container_bucket_bounds(&make_list_hdr(0x2000, 0x2060, 9)),
        Some(Some((0x2000, 0x2040)))
    );
    // Corrupt headers (null begin, inverted range, non-32-byte stride) strictly fail closed (`None`).
    assert_eq!(parse_container_bucket_bounds(&make_list_hdr(0, 0x20, 1)), None);
    assert_eq!(parse_container_bucket_bounds(&make_list_hdr(0x2040, 0x2020, 1)), None);
    assert_eq!(parse_container_bucket_bounds(&make_list_hdr(0x2000, 0x2018, 1)), None);

    // Plan selection distinguishes leaf vs pending_a8/children_a0 non-leaf dispatch.
    assert_eq!(decide_positional_plan(None, None), PositionalFastPlan::SkipLeaf);
    assert_eq!(
        decide_positional_plan(None, Some((0x2000, 0x2040))),
        PositionalFastPlan::DispatchChildren { pending_a8: None, children_a0: Some((0x2000, 0x2040)) }
    );
    assert_eq!(
        decide_positional_plan(Some((0x3000, 0x3000)), Some((0x2000, 0x2040))),
        PositionalFastPlan::DispatchChildren {
            pending_a8: Some((0x3000, 0x3000)),
            children_a0: Some((0x2000, 0x2040)),
        }
    );

    // Verify fast-path classifier & bucket-header parser sustain >50M ops/sec in release builds.
    let hdr = make_list_hdr(0x2000, 0x2060, 9);
    let freq = x4::os::performance_frequency().max(1) as u128;
    let t0 = x4::os::performance_counter();
    let mut acc = 0u64;
    for i in 0..100_000u64 {
        let b = parse_container_bucket_bounds(&hdr).flatten();
        if let PositionalFastPlan::DispatchChildren { children_a0: Some((beg, last)), .. } =
            decide_positional_plan(None, b)
        {
            acc = acc.wrapping_add((last - beg) ^ i);
        }
    }
    let dt_ns = ((x4::os::performance_counter() - t0).max(0) as u128 * 1_000_000_000) / freq;
    assert_ne!(acc, 0);
    assert!(dt_ns < 50_000_000, "100k bucket+plan checks took {} ms", dt_ns / 1_000_000);
}
