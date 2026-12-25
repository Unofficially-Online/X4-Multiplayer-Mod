//! Unit tests for `perf/bubble_remerge`: dual-pin SHA-256 verification, zero-conflict audit,
//! ephemeral lane isolation, `X4SA` live capture/apply, 2-round Merkle merge convergence, and telemetry.

use x4::Row;
use x4::crypto::Sha256Algorithm;
use x4::data::{
    component, destructible, id_base, id_registry, navigation_controller, pathing_state, positional,
    shield_group, universe_id_map,
};

use crate::determinism::creation::runtime_ids::sites::{BODIES as RID_BODIES, SITES as RID_SITES};

use super::autoid_lane::{
    ALL_MASK, EphemeralKind, EphemeralLaneTracker, IDX_BULLET_ON_HIT, IDX_CREATE_BODY, IDX_MAKE_REAL_SHIP,
    IDX_START_SHOOTING, LUA_EXACT_ID_LIMIT, SITES, SPECS, VANILLA_ID_LIMIT, record_test_routed, wrapper,
};
use super::puppet_sync::{
    ApplyOutcome, ENTITY_FLAG_ALIVE, ENTITY_FLAG_DESTROYED, EntityMem, ORDER_MOVE, ORDER_PATROL,
    PuppetEntityDelta, apply_puppet_mem, capture_entity_mem, decode_x4sa_frame, encode_x4sa_frame, pack_quat,
    quat_to_rot_matrix, rot_matrix_to_quat, unpack_quat,
};
use super::sector_heal::{
    EscalateCause, MAX_HEAL_ENTITIES_PER_MERGE, MergeOutcome, OrphanRidMap, is_ephemeral_or_local_rid,
    reconcile_merge_sector, sector_merkle_root,
};
use super::{
    MIN_SETTLED_TICK, MODE_ACTIVE, MODE_OBSERVE, MODE_OFF, can_engage_split, fields, is_settled_sector,
    parse_mode, restore, set_mode,
};

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Real 16-byte entry prologues verified on both X4 9.00 (`611726`) and hotfix `634655` (`+0x120`).
const VERIFIED_PROLOGUES: [[u8; 16]; SITES] = [
    // `U::Destructible::CreateBody` (0x51b730 / 0x51b850)
    [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x18, 0x48, 0x89, 0x50, 0x10, 0x55, 0x56, 0x57, 0x41, 0x54],
    // `U::MassTraffic::MakeRealShip` (0x8bfb40 / 0x8bfc60)
    [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x50, 0x10, 0x48, 0x89, 0x48, 0x08, 0x53, 0x55, 0x56, 0x57, 0x41],
    // `U::Bullet::OnHit` (0xd50500 / 0xd50620)
    [0x48, 0x89, 0x5c, 0x24, 0x18, 0x48, 0x89, 0x6c, 0x24, 0x20, 0x56, 0x57, 0x41, 0x56, 0x48, 0x83],
    // `U::Weapon::StartShooting` (0x819480 / 0x8195a0)
    [0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c, 0x24, 0x18, 0x56, 0x57, 0x41, 0x54, 0x41, 0x56],
];

/// Compute lowercase 64-byte hex SHA-256 of `bytes` via Windows BCrypt (`x4::crypto::Sha256Algorithm`).
fn sha256_hex_16(bytes: &[u8; 16]) -> [u8; 64] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let alg = Sha256Algorithm::open().expect("BCrypt SHA-256 algorithm");
    let hash = alg.create_hash().expect("BCrypt SHA-256 hash");
    assert!(hash.update(bytes));
    let mut raw = [0u8; 32];
    assert!(hash.finish(&mut raw));
    hash.destroy();
    alg.close();
    let mut out = [0u8; 64];
    for (i, &b) in raw.iter().enumerate() {
        out[i * 2] = HEX[(b >> 4) as usize];
        out[i * 2 + 1] = HEX[(b & 0x0f) as usize];
    }
    out
}

/// Safe flat byte-arena implementing `EntityMem` at verified `x4::data` offsets without C-stub reads.
struct MockArena {
    /// Backing memory storing component (`0x100`), controller (`0x400`), banks (`0x500`), shield (`0x900`).
    buf: [u8; 0xa00],
}

impl MockArena {
    /// Base address of `U::Component` / `U::Destructible` inside `buf`.
    const COMP_ADDR: usize = 0x100;
    /// Base address of `U::NavigationController` inside `buf`.
    const CTRL_ADDR: usize = 0x400;
    /// Base address of the two `U::PathingState` banks (`2 * 0x1a0 = 0x340` B) inside `buf`.
    const BANKS_ADDR: usize = 0x500;
    /// Base address of `U::ShieldGroup` inside `buf`.
    const SHIELD_ADDR: usize = 0x900;

    /// Construct a live mock ship populated at every verified `x4::data` struct offset.
    fn new_live(rid: u64, pos: [f32; 3], vel: [f32; 3], hull: f64, shield: f64, shield_max: f64) -> Self {
        let mut m = Self { buf: [0u8; 0xa00] };
        assert!(m.write_bytes(Self::COMP_ADDR + component::RUNTIME_ID.offset, &rid.to_le_bytes()));
        assert!(m.write_bytes(Self::COMP_ADDR + component::IN_UNIVERSE.offset, &[1u8]));
        assert!(m.write_bytes(Self::COMP_ADDR + component::LIFECYCLE, &[0u8]));
        assert!(
            m.write_bytes(Self::COMP_ADDR + positional::MOVEMENT_CONTROLLER, &Self::CTRL_ADDR.to_le_bytes())
        );
        assert!(m.write_f64(Self::COMP_ADDR + destructible::HULL, hull));
        assert!(
            m.write_bytes(Self::COMP_ADDR + destructible::SHIELD_GROUP, &Self::SHIELD_ADDR.to_le_bytes())
        );
        assert!(m.write_bytes(
            Self::CTRL_ADDR + navigation_controller::STATE_SLOTS,
            &Self::BANKS_ADDR.to_le_bytes(),
        ));
        assert!(m.write_f64(Self::SHIELD_ADDR + shield_group::proposed::VALUE, shield));
        assert!(m.write_f64(Self::SHIELD_ADDR + shield_group::proposed::MAXIMUM, shield_max));
        for bank_idx in 0..2usize {
            let bank = Self::BANKS_ADDR + bank_idx * pathing_state::BANK_SIZE as usize;
            assert!(m.write_f32x4(bank + pathing_state::TRANSFORM, [pos[0], pos[1], pos[2], 1.0f32]));
            assert!(m.write_f32x4(bank + pathing_state::proposed::ROTATION, [1.0, 0.0, 0.0, 0.0]));
            assert!(m.write_f32x4(bank + pathing_state::proposed::ROTATION + 0x10, [0.0, 1.0, 0.0, 0.0]));
            assert!(m.write_f32x4(bank + pathing_state::proposed::ROTATION + 0x20, [0.0, 0.0, 1.0, 0.0]));
            assert!(
                m.write_f32x4(bank + pathing_state::proposed::LINEAR_VELOCITY, [vel[0], vel[1], vel[2], 0.0])
            );
            assert!(m.write_bytes(bank + pathing_state::FLIGHT_BEHAVIOUR, &2u32.to_le_bytes()));
        }
        m
    }
}

impl EntityMem for MockArena {
    /// Guarded bounds-checked read from `self.buf[addr..addr + out.len()]`.
    fn read_bytes(&self, addr: usize, out: &mut [u8]) -> bool {
        let Some(end) = addr.checked_add(out.len()) else { return false };
        if addr == 0 || end > self.buf.len() {
            return false;
        }
        out.copy_from_slice(&self.buf[addr..end]);
        true
    }

    /// Guarded bounds-checked write to `self.buf[addr..addr + data.len()]`.
    fn write_bytes(&mut self, addr: usize, data: &[u8]) -> bool {
        let Some(end) = addr.checked_add(data.len()) else { return false };
        if addr == 0 || end > self.buf.len() {
            return false;
        }
        self.buf[addr..end].copy_from_slice(data);
        true
    }
}

/// Verify all 4 dual-pinned specs are aligned, valid, match real `611726`/`634655` prologues, and have 0 conflicts.
#[test]
fn dual_pin_specs_aligned_valid_unique_and_zero_conflict() {
    assert_eq!(SITES, 4);
    assert_eq!(ALL_MASK, 0b1111);
    assert_eq!(SPECS[IDX_CREATE_BODY].rva, 0x51b730);
    assert_eq!(SPECS[IDX_MAKE_REAL_SHIP].rva, 0x8bfb40);
    assert_eq!(SPECS[IDX_BULLET_ON_HIT].rva, 0xd50500);
    assert_eq!(SPECS[IDX_START_SHOOTING].rva, 0x819480);

    // Existing `runtime_ids` + `m2_bypasses` + `m3_bypasses` hooked RVAs that must never overlap.
    let existing_hooks: [u32; 11] = [
        id_base::proposed::function::ASSIGN_NEW_ID.rva,
        id_registry::proposed::function::ENSURE_FREE_SLOTS.rva,
        id_registry::proposed::pin::INSERT_AT_SLOT.rva,
        universe_id_map::function::FIND.rva,
        0x8132d0, // m2_bypasses Weapon::Move
        0xd4f240, // m2_bypasses Bullet::UpdateFlight
        0x748120, // m2_bypasses Positional::Move
        0x83b710, // m3_bypasses Zone::ContainsPosition
        0x9dd220, // m3_bypasses FactionClass::HasLicence
        0x4ef380, // m3_bypasses TurretManager::UpdateWeaponMode
        0xcca610, // m3_bypasses Scripts::Value::Less
    ];

    for (i, spec) in SPECS.iter().enumerate() {
        assert_eq!(spec.rva & 15, 0, "spec {i} ({}) must be 16-byte aligned", spec.name);
        assert!((5..=8).contains(&spec.len), "spec {i} stolen len out of range");
        assert!(is_sha256_hex(spec.digest_900), "spec {i} invalid 900 digest");
        assert!(is_sha256_hex(spec.digest_634), "spec {i} invalid 634 digest");
        assert_eq!(spec.digest_900, spec.digest_634, "spec {i} 611726/634655 prologues identical");
        let actual_hex = sha256_hex_16(&VERIFIED_PROLOGUES[i]);
        assert_eq!(actual_hex.as_slice(), spec.digest_900.to_bytes(), "spec {i} 611726 SHA-256 mismatch");
        assert_eq!(actual_hex.as_slice(), spec.digest_634.to_bytes(), "spec {i} 634655 SHA-256 mismatch");
        assert!(wrapper(i).is_some(), "spec {i} missing wrapper");

        // Zero overlap against sibling specs.
        for (j, other) in SPECS.iter().enumerate() {
            if i != j {
                assert_ne!(spec.rva, other.rva);
            }
        }
        // Zero overlap against existing `runtime_ids`, `m2_bypasses`, and `m3_bypasses` entry hooks.
        for &hook_rva in &existing_hooks {
            assert_ne!(spec.rva, hook_rva, "spec {i} collided with existing hook {hook_rva:#x}");
        }
        // Zero overlap against every `runtime_ids` site table row and routed body range.
        for row in &RID_SITES {
            assert!(
                spec.rva < row.lo || spec.rva > row.hi,
                "spec {i} ({:#x}) overlaps runtime_ids site {:#x}..={:#x}",
                spec.rva,
                row.lo,
                row.hi
            );
        }
        for body in &RID_BODIES {
            let end = body.rva + body.size;
            assert!(
                spec.rva < body.rva || spec.rva >= end,
                "spec {i} ({:#x}) overlaps runtime_ids body {:#x}..{:#x}",
                spec.rva,
                body.rva,
                end
            );
        }
    }
    assert!(wrapper(SITES).is_none());
}

/// Prove ephemeral lane allocation produces LuaJIT-exact `< 2^53` IDs disjoint from vanilla `< 2^41`.
#[test]
fn ephemeral_lane_tracker_issues_lua_exact_disjoint_ids() {
    let tracker = EphemeralLaneTracker::new();
    tracker.set_sector_bucket(42);

    let mut ids = [0u64; 8];
    let kinds = [
        EphemeralKind::PhysicsBody,
        EphemeralKind::MassTrafficShip,
        EphemeralKind::BulletImpact,
        EphemeralKind::WeaponShoot,
    ];
    for (idx, &kind) in kinds.iter().enumerate() {
        let first = tracker.alloc(kind).expect("first alloc");
        let second = tracker.alloc(kind).expect("second alloc");
        assert_ne!(first, second);
        for rid in [first, second] {
            assert!(rid >= VANILLA_ID_LIMIT, "collided with vanilla < 2^41 space");
            assert!(rid < LUA_EXACT_ID_LIMIT, "exceeded 2^53 LuaJIT exact ceiling");
            assert_eq!((rid as f64) as u64, rid, "lost precision in f64");
            assert!(is_ephemeral_or_local_rid(rid));
        }
        ids[idx * 2] = first;
        ids[idx * 2 + 1] = second;
    }
    // Every issued ID across all 4 categories is unique.
    for i in 0..ids.len() {
        for j in (i + 1)..ids.len() {
            assert_ne!(ids[i], ids[j]);
        }
    }
}

/// Verify rotation-matrix/quaternion conversion, smallest-three packing, and `X4SA` CRC32 round-trip.
#[test]
fn x4sa_codec_and_orientation_roundtrip() {
    let q_in = [0.182_574_18f32, 0.365_148_37, -0.547_722_6, 0.730_296_74];
    let packed = pack_quat(q_in);
    let q_out = unpack_quat(packed);
    let mat = quat_to_rot_matrix(q_out);
    let q_back = rot_matrix_to_quat(mat[0], mat[1], mat[2]);
    let dot = (q_in[0] * q_back[0] + q_in[1] * q_back[1] + q_in[2] * q_back[2] + q_in[3] * q_back[3]).abs();
    assert!(dot > 0.999, "orientation round-trip error too large: dot={dot}");

    let d1 = PuppetEntityDelta {
        rid: 0x1_0042,
        sector_id: 7,
        pos: [1250.5, -340.25, 8900.0],
        vel: [145.0, -12.5, 60.0],
        quat_packed: packed,
        hull_pct: 84,
        shield_pct: 61,
        order_tag: ORDER_PATROL,
        flags: ENTITY_FLAG_ALIVE,
    };
    let mut wire = [0u8; 256];
    let len = encode_x4sa_frame(1200, 1, 2, 0, &[d1], &mut wire).expect("encode");
    let mut decoded = [PuppetEntityDelta::EMPTY; 4];
    let (tick, bubble, count) = decode_x4sa_frame(&wire[..len], &mut decoded).expect("decode");
    assert_eq!((tick, bubble, count), (1200, 2, 1));
    assert_eq!(decoded[0], d1);

    // 1-bit flip fails CRC32 fail-closed.
    wire[len - 6] ^= 0x01;
    assert!(decode_x4sa_frame(&wire[..len], &mut decoded).is_none());
}

/// Verify safe guarded live capture and apply on synthetic X4 component/navigation/shield memory.
#[test]
fn live_puppet_capture_and_apply_guarded_roundtrip() {
    let mut mem = MockArena::new_live(0x2_0100, [100.0, 20.0, -50.0], [10.0, 0.0, -5.0], 800.0, 300.0, 600.0);
    let addr = MockArena::COMP_ADDR;

    let cap = capture_entity_mem(&mem, addr, 0, 9, 1000.0, false).expect("capture live");
    assert_eq!(cap.rid, 0x2_0100);
    assert_eq!(cap.sector_id, 9);
    assert_eq!(cap.pos, [100.0, 20.0, -50.0]);
    assert_eq!(cap.vel, [10.0, 0.0, -5.0]);
    assert_eq!(cap.hull_pct, 80);
    assert_eq!(cap.shield_pct, 50);
    assert_eq!(cap.order_tag, ORDER_MOVE);

    let incoming = PuppetEntityDelta {
        rid: 0x2_0100,
        sector_id: 9,
        pos: [450.0, -15.0, 1200.0],
        vel: [80.0, 5.0, -25.0],
        quat_packed: pack_quat([0.0, 0.707_106_77, 0.0, 0.707_106_77]),
        hull_pct: 65,
        shield_pct: 90,
        order_tag: ORDER_MOVE,
        flags: ENTITY_FLAG_ALIVE,
    };

    // Mode 1 (observe): validates identity without mutating live X4 memory.
    assert_eq!(apply_puppet_mem(&mut mem, addr, &incoming, 1000.0, false), ApplyOutcome::ObservedOnly);
    let unchanged = capture_entity_mem(&mem, addr, 0, 9, 1000.0, false).expect("unchanged");
    assert_eq!(unchanged.pos, [100.0, 20.0, -50.0]);

    // Mode 2 (active): updates both banks, hull, and shield cleanly.
    assert_eq!(apply_puppet_mem(&mut mem, addr, &incoming, 1000.0, true), ApplyOutcome::Applied);
    let after0 = capture_entity_mem(&mem, addr, 0, 9, 1000.0, false).expect("bank 0");
    let after1 = capture_entity_mem(&mem, addr, 1, 9, 1000.0, false).expect("bank 1");
    assert_eq!(after0.pos, incoming.pos);
    assert_eq!(after1.pos, incoming.pos);
    assert_eq!(after0.vel, incoming.vel);
    assert_eq!(after0.hull_pct, 65);
    assert_eq!(after0.shield_pct, 90);

    // Fail-closed checks: wrong RID, destroyed flag, NaN float, null pointer, and dead lifecycle.
    assert_eq!(
        apply_puppet_mem(&mut mem, addr, &PuppetEntityDelta { rid: 0x2_0101, ..incoming }, 1000.0, true),
        ApplyOutcome::IdentityMismatch
    );
    assert_eq!(
        apply_puppet_mem(
            &mut mem,
            addr,
            &PuppetEntityDelta { flags: ENTITY_FLAG_DESTROYED, ..incoming },
            1000.0,
            true
        ),
        ApplyOutcome::RejectedPayload
    );
    assert_eq!(
        apply_puppet_mem(
            &mut mem,
            addr,
            &PuppetEntityDelta { pos: [f32::NAN, 0.0, 0.0], ..incoming },
            1000.0,
            true
        ),
        ApplyOutcome::RejectedPayload
    );
    assert_eq!(apply_puppet_mem(&mut mem, 0, &incoming, 1000.0, true), ApplyOutcome::DeadOrInvalid);
    assert!(mem.write_bytes(addr + component::LIFECYCLE, &[2u8]));
    assert!(capture_entity_mem(&mem, addr, 0, 9, 1000.0, false).is_none());
    assert_eq!(apply_puppet_mem(&mut mem, addr, &incoming, 1000.0, true), ApplyOutcome::DeadOrInvalid);
}

/// Verify 2-round Merkle merge heals drifted ships in place, maps transient orphans, and achieves bit-exact root.
#[test]
fn sector_merkle_remerge_converges_in_place_with_orphans() {
    let mut map = OrphanRidMap::<64>::new();
    let tracker = EphemeralLaneTracker::new();
    let orphan_local = tracker.alloc(EphemeralKind::BulletImpact).expect("orphan bullet");
    let orphan_view_block30: u64 = (30u64 << 20) + 77;
    assert!(is_ephemeral_or_local_rid(orphan_view_block30));

    let s1 = PuppetEntityDelta {
        rid: 0x1_1001,
        sector_id: 5,
        pos: [500.0, 10.0, -200.0],
        vel: [45.0, 0.0, 12.0],
        quat_packed: pack_quat([0.0, 0.0, 0.0, 1.0]),
        hull_pct: 92,
        shield_pct: 75,
        order_tag: ORDER_MOVE,
        flags: ENTITY_FLAG_ALIVE,
    };
    let s2 = PuppetEntityDelta { rid: 0x1_1002, pos: [-800.0, 50.0, 300.0], hull_pct: 50, ..s1 };
    let s3_auth = PuppetEntityDelta { rid: 0x1_1003, pos: [120.0, -40.0, 640.0], hull_pct: 100, ..s1 };
    // Ship 3 had a distinct local ID during split bubble, linked via `OrphanRidMap`.
    let s3_local_rid = 0x1_9003u64;
    assert!(map.insert(s3_auth.rid, s3_local_rid).is_some());

    let auth = [s1, s2, s3_auth];
    let mut local = [
        PuppetEntityDelta { pos: [492.0, 10.0, -198.0], hull_pct: 95, ..s1 },
        PuppetEntityDelta { vel: [0.0, 0.0, 0.0], shield_pct: 80, ..s2 },
        PuppetEntityDelta { rid: s3_local_rid, pos: [110.0, -40.0, 630.0], ..s3_auth },
        PuppetEntityDelta { rid: orphan_local, ..s1 },
        PuppetEntityDelta { rid: orphan_view_block30, ..s1 },
    ];

    let mut applied_callbacks = 0u32;
    let outcome = reconcile_merge_sector(5, &auth, &mut local, &mut map, |_, _| {
        applied_callbacks += 1;
        true
    });
    match outcome {
        MergeOutcome::Converged { round, patched, orphans_mapped, root } => {
            assert_eq!(round, 1);
            assert_eq!(patched, 3);
            assert_eq!(applied_callbacks, 3);
            assert_eq!(orphans_mapped, 3); // 2 ephemeral orphans + 1 translated persistent link
            assert_eq!(Some(root), sector_merkle_root(5, &auth, Some(&map)));
            assert_eq!(Some(root), sector_merkle_root(5, &local, Some(&map)));
        }
        other => panic!("expected Converged, got {other:?}"),
    }
}

/// Verify merge reconciliation fails closed on missing structural entity and on work-budget overflow (> 32).
#[test]
fn sector_merkle_remerge_escalates_fail_closed_on_structural_and_budget() {
    let mut map = OrphanRidMap::<64>::new();
    let base = PuppetEntityDelta {
        rid: 0x1_2000,
        sector_id: 3,
        pos: [10.0, 0.0, 0.0],
        vel: [1.0, 0.0, 0.0],
        quat_packed: pack_quat([0.0, 0.0, 0.0, 1.0]),
        hull_pct: 100,
        shield_pct: 100,
        order_tag: ORDER_MOVE,
        flags: ENTITY_FLAG_ALIVE,
    };

    // Case 1: Missing structural/persistent entity escalates cleanly.
    let missing_ship = PuppetEntityDelta { rid: 0x1_2001, ..base };
    let mut local_one = [base];
    let res = reconcile_merge_sector(3, &[base, missing_ship], &mut local_one, &mut map, |_, _| true);
    assert_eq!(
        res,
        MergeOutcome::EscalateResync { cause: EscalateCause::StructuralEntityMissing, rid: 0x1_2001 }
    );

    // Case 2: 33 drifted entities exceed `MAX_HEAL_ENTITIES_PER_MERGE (32)` -> BudgetExceeded.
    let mut auth_many = [PuppetEntityDelta::EMPTY; MAX_HEAL_ENTITIES_PER_MERGE + 1];
    let mut local_many = [PuppetEntityDelta::EMPTY; MAX_HEAL_ENTITIES_PER_MERGE + 1];
    for i in 0..auth_many.len() {
        let rid = 0x1_3000 + i as u64;
        auth_many[i] = PuppetEntityDelta { rid, pos: [i as f32 + 1.0, 0.0, 0.0], ..base };
        local_many[i] = PuppetEntityDelta { rid, pos: [i as f32, 0.0, 0.0], ..base };
    }
    let budget_res = reconcile_merge_sector(3, &auth_many, &mut local_many, &mut map, |_, _| true);
    assert!(matches!(budget_res, MergeOutcome::EscalateResync { cause: EscalateCause::BudgetExceeded, .. }));
}

/// Stress-test `OrphanRidMap` bidirectional lookup, eviction, automatic tombstone compaction, and reinsert.
#[test]
fn orphan_rid_map_tombstone_compaction_stress() {
    let mut map = OrphanRidMap::<64>::new();
    for i in 1..=36u64 {
        assert!(map.insert(0x1_4000 + i, 0x1_8000 + i).is_some());
    }
    assert_eq!(map.len(), 36);
    for i in 1..=20u64 {
        assert_eq!(map.remove_authority(0x1_4000 + i), Some(0x1_8000 + i));
    }
    assert_eq!(map.len(), 16);
    assert!(map.compactions() >= 1);
    for i in 21..=36u64 {
        assert_eq!(map.lookup_local(0x1_4000 + i), Some(0x1_8000 + i));
        assert_eq!(map.lookup_authority(0x1_8000 + i), Some(0x1_4000 + i));
    }
    for i in 1..=20u64 {
        assert!(map.insert(0x1_4000 + i, 0x1_9000 + i).is_some());
        assert_eq!(map.lookup_local(0x1_4000 + i), Some(0x1_9000 + i));
    }
    assert_eq!(map.len(), 36);
}

/// Serialize unit tests that mutate module-global `MODE` and telemetry counters across test threads.
fn with_state_lock<R>(body: impl FnOnce() -> R) -> R {
    use core::sync::atomic::{AtomicBool, Ordering};
    static LOCK: AtomicBool = AtomicBool::new(false);
    while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        core::hint::spin_loop();
    }
    /// Spinlock release guard.
    struct Guard;
    impl Drop for Guard {
        /// Release the test state lock on scope exit.
        fn drop(&mut self) {
            LOCK.store(false, Ordering::Release);
        }
    }
    let _guard = Guard;
    body()
}

/// Verify switch defaults OFF with 0-byte telemetry, active `brm_*` row fits 192 B, and `restore()` resets all.
#[test]
fn switch_off_zero_bytes_and_active_telemetry_budget() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_OBSERVE);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);

    with_state_lock(|| {
        assert!(restore());
        let mut off_buf = [0u8; 192];
        let mut off_row = Row::begin(&mut off_buf);
        fields(&mut off_row);
        assert_eq!(off_row.len(), 0, "X4MP_BUBBLE_REMERGE=0 must emit 0 telemetry bytes");

        set_mode(MODE_ACTIVE);
        record_test_routed(7);
        let mut on_buf = [0u8; 192];
        let mut on_row = Row::begin(&mut on_buf);
        fields(&mut on_row);
        assert!(on_row.fits(), "brm_* telemetry must fit inside 192-byte guard");
        let len = on_row.finish();
        let text = core::str::from_utf8(&on_buf[..len]).expect("ascii");
        assert!(text.contains("brm_mode=2"), "row={text}");
        assert!(text.contains("brm_lane_routed=7"), "row={text}");
        assert!(text.contains("brm_puppets_cap="), "row={text}");
        assert!(text.contains("brm_puppets_app="), "row={text}");
        assert!(text.contains("brm_merges_healed="), "row={text}");
        assert!(text.contains("brm_orphans_mapped="), "row={text}");
        assert!(text.contains("brm_escalated="), "row={text}");

        assert!(restore());
        let mut reset_buf = [0u8; 192];
        let mut reset_row = Row::begin(&mut reset_buf);
        fields(&mut reset_row);
        assert_eq!(reset_row.len(), 0, "after restore() mode is OFF and emits 0 bytes");
    });
}

/// A ship's state from another PC never reaches the world in a normal game: the frame is not even kept. It would come
/// at another step on every PC, and the PC that sent it keeps its own values. Only the comparing mode keeps it.
#[test]
fn ship_frames_of_other_players_are_not_taken_into_the_world() {
    use core::sync::atomic::Ordering::Acquire;

    with_state_lock(|| {
        let ship = PuppetEntityDelta { rid: 0x1_4001, sector_id: 14, ..PuppetEntityDelta::EMPTY };
        let mut wire = [0u8; 68];
        let len = encode_x4sa_frame(400, 2, 2, 0, &[ship], &mut wire).expect("one ship fits");
        let kept = |mode| {
            assert!(restore());
            set_mode(mode);
            super::on_x4sa_datagram(&wire[..len]);
            super::INBOX_COUNT.load(Acquire)
        };
        assert_eq!(kept(MODE_ACTIVE), 0, "a normal game takes nothing from the frame");
        assert_eq!(kept(MODE_OBSERVE), 1, "the comparing mode keeps it to compare");
        assert!(restore());
    });
}

/// Prove unresolved boot sectors (`0` / `-1` at `tick = 2`, as seen on `save_009`) never trigger false splits.
#[test]
fn boot_guard_blocks_unresolved_sector_t2_false_split() {
    assert!(!is_settled_sector(0));
    assert!(!is_settled_sector(u32::MAX));
    assert!(is_settled_sector(14));
    assert!(is_settled_sector(12));

    // Exact `save_009` T+2 scenario (`here=2:0:-1:0`): must stay unsplit!
    assert!(!can_engage_split(2, 0, u32::MAX));
    assert!(!can_engage_split(2, 14, 12));
    assert!(!can_engage_split(MIN_SETTLED_TICK - 1, 14, 12));
    assert!(!can_engage_split(380, 14, 0));
    assert!(!can_engage_split(380, u32::MAX, 12));

    // Once tick >= MIN_SETTLED_TICK and both sectors resolved (e.g. Argon Prime 14 vs True Sight 12), engages!
    assert!(can_engage_split(MIN_SETTLED_TICK, 14, 12));
    assert!(can_engage_split(380, 14, 12));

    // Exercise top-level facade entrypoints (`requested`, `ensure_installed`, `on_step`, `register_orphan_link`).
    with_state_lock(|| {
        assert!(restore());
        assert!(!super::requested());
        assert!(super::ensure_installed());
        set_mode(MODE_ACTIVE);
        assert!(super::requested());
        super::on_step_sectors(2, 0, u32::MAX, true, 0);
        super::on_step(380, true, 1);
        assert!(super::register_orphan_link(0x1_6001, 0x1_7001).is_some());
        assert!(super::autoid_lane::alloc_ephemeral_rid(EphemeralKind::PhysicsBody).is_some());
        assert!(restore());
    });
}
