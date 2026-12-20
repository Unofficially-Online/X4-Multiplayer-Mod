//! Unit tests proving 53-bit LuaJIT exactness and zero-cascade isolation across all 3 resilient ID layers.

use x4::Row;

use crate::merkle_resync::{DiffBatch, DiffKind};
use crate::split_attention::puppet::{ENTITY_FLAG_ALIVE, ORDER_PATROL, PuppetEntityDelta};
use crate::with_runtime_lock;

use super::*;

/// Assert `rid` is strictly below `2^53`, round-trips through IEEE-754 `f64` bit-exact, and avoids vanilla.
fn assert_lua_exact_resilient(rid: u64) {
    assert!(rid != 0, "resilient rid must be non-zero");
    assert!(rid < LUA_EXACT_ID_LIMIT, "rid {rid:#x} exceeded 2^53 LuaJIT exact limit");
    assert!(rid >= VANILLA_ID_LIMIT, "rid {rid:#x} collided with X4 vanilla < 2^41 ID space");
    assert!(is_lua_exact(rid));
    assert_eq!((rid as f64) as u64, rid, "rid {rid:#x} lost precision in f64/LuaJIT double");
}

/// Prove every Layer 1 lane, Layer 2 creator-hashed ID, and Layer 3 proxy ID is LuaJIT `double`-exact.
#[test]
fn lua_double_exactness_across_all_lanes_and_creator_hashes() {
    let mut pools = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();
    for cat_code in 0..16u8 {
        let cat = EntityCategory::from_u8(cat_code);
        for &sector in &[0u8, 1, 127, 255] {
            for &owner in &[0u8, 1, MAX_OWNER_SLOT] {
                let rid = pools.alloc(sector, owner, cat).expect("pool alloc");
                assert_lua_exact_resilient(rid);
                match classify_rid(rid) {
                    RidOrigin::Pool { class, sector_slot, owner_slot, category, seq } => {
                        assert_eq!(class, cat.persistence_class());
                        assert_eq!(sector_slot, sector);
                        assert_eq!(owner_slot, owner);
                        assert_eq!(category, cat);
                        assert_eq!(seq, 1);
                    }
                    other => panic!("unexpected classification: {other:?}"),
                }
            }
        }
    }

    // Boundary maximum sequence `u32::MAX` in the highest structural lane `(255, 63, GenericStructural)`.
    let max_lane = LaneKey::for_category(255, MAX_OWNER_SLOT, EntityCategory::GenericStructural);
    let max_pool_rid = pack_pool_rid(max_lane, u32::MAX);
    assert_lua_exact_resilient(max_pool_rid);

    // Layer 2 creator-keyed IDs across all 3 persistence tiers and 1,500 distinct inputs.
    for class in [PersistenceClass::Ephemeral, PersistenceClass::Persistent, PersistenceClass::Structural] {
        for tick in 1..=100u64 {
            for creator in [1u64, 42, 0x0001_2345_6789u64, max_pool_rid] {
                let res = assign_creator_id_in_lane(
                    class,
                    (tick as u8).wrapping_mul(3),
                    tick,
                    creator,
                    (tick as u32) ^ 0x55,
                    (tick as u32) & 7,
                    |_| false,
                )
                .expect("creator assign");
                assert_lua_exact_resilient(res.rid);
                assert!(
                    matches!(classify_rid(res.rid), RidOrigin::CreatorKeyed { class: c, .. } if c == class)
                );
            }
        }
    }

    // Layer 3 translated local IDs up to maximum 50-bit payload.
    for seq in [1u64, 42, (1u64 << TAG_SHIFT) - 1] {
        let local = pack_translated_local_rid(seq);
        assert_lua_exact_resilient(local);
        assert!(matches!(classify_rid(local), RidOrigin::TranslatedLocal { .. }));
    }

    // Vanilla X4 IDs (< 2^41) stay strictly classified as `Vanilla`; >= 2^53 is `Invalid`.
    assert_eq!(classify_rid(0x1_0001), RidOrigin::Vanilla);
    assert_eq!(classify_rid(VANILLA_ID_LIMIT - 1), RidOrigin::Vanilla);
    assert_eq!(classify_rid(VANILLA_ID_LIMIT), RidOrigin::Invalid);
    assert_eq!(classify_rid(LUA_EXACT_ID_LIMIT), RidOrigin::Invalid);
    assert!(!is_lua_exact(LUA_EXACT_ID_LIMIT));
}

/// Prove injecting `+1` (and `+5`) extra spawns in Sector 1 leaves Sectors `2..=255` 100% bit-identical.
#[test]
fn zero_cross_sector_cascade() {
    let mut client_a = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();
    let mut client_b = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();

    // Client B experiences extra spawns in Sector 1 (Argon Prime) that Client A did not.
    for _ in 0..5 {
        let _ = client_b.alloc(1, 0, EntityCategory::Ship).expect("extra sector 1 ship");
        let _ = client_b.alloc(1, 1, EntityCategory::Bullet).expect("extra sector 1 bullet");
    }

    // Now both clients spawn identical ships and stations across Sectors 2..=255.
    for sector in 2..=255u8 {
        let ship_a = client_a.alloc(sector, 0, EntityCategory::Ship).expect("ship A");
        let ship_b = client_b.alloc(sector, 0, EntityCategory::Ship).expect("ship B");
        assert_eq!(ship_a, ship_b, "sector {sector} ship ID shifted due to Sector 1 offset");

        let st_a = client_a.alloc(sector, 0, EntityCategory::Station).expect("station A");
        let st_b = client_b.alloc(sector, 0, EntityCategory::Station).expect("station B");
        assert_eq!(st_a, st_b, "sector {sector} station ID shifted due to Sector 1 offset");
    }
}

/// Prove injecting `+10` extra bullets/crates/drones leaves ships, stations, and missions bit-identical.
#[test]
fn zero_ephemeral_to_persistent_cascade() {
    let mut client_a = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();
    let mut client_b = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();

    // Client B spawns 10 extra bullets, crates, drones, and mass-traffic civilians in Sector 7, Owner 1.
    for _ in 0..10 {
        let _ = client_b.alloc(7, 1, EntityCategory::Bullet).expect("extra bullet");
        let _ = client_b.alloc(7, 1, EntityCategory::Crate).expect("extra crate");
        let _ = client_b.alloc(7, 1, EntityCategory::Drone).expect("extra drone");
        let _ = client_b.alloc(7, 1, EntityCategory::MassTraffic).expect("extra traffic");
    }

    // Persistent and structural spawns in the EXACT same sector & owner stay 100% bit-identical.
    for cat in [
        EntityCategory::Ship,
        EntityCategory::Npc,
        EntityCategory::Fleet,
        EntityCategory::Station,
        EntityCategory::Module,
        EntityCategory::MissionCue,
    ] {
        for _ in 0..4 {
            let a = client_a.alloc(7, 1, cat).expect("A");
            let b = client_b.alloc(7, 1, cat).expect("B");
            assert_eq!(a, b, "ephemeral noise shifted {cat:?} ID");
        }
    }
}

/// Prove Ship A firing 1 extra bullet on tick 500 does not shift Ship B (tick 500) or Ship C (tick 501).
#[test]
fn zero_intra_sector_cascade_creator_keyed() {
    let mut ring_a = CreatorSeqRing::<DEFAULT_SEQ_RING_CAP>::new();
    let mut ring_b = CreatorSeqRing::<DEFAULT_SEQ_RING_CAP>::new();

    let ship_a = pack_pool_rid(LaneKey::for_category(12, 1, EntityCategory::Ship), 10);
    let ship_b = pack_pool_rid(LaneKey::for_category(12, 2, EntityCategory::Ship), 11);
    let ship_c = pack_pool_rid(LaneKey::for_category(12, 3, EntityCategory::Ship), 12);
    let bullet_cls = (12u32 << 8) | (EntityCategory::Bullet as u32);

    // Tick 500: Ship A fires 1 bullet on Client A, but 2 bullets (+1 extra) on Client B.
    let a_shot_0 = ring_a
        .assign_next(PersistenceClass::Ephemeral, 12, 500, ship_a, bullet_cls, |_| false)
        .expect("A ship_a 0");
    let b_shot_0 = ring_b
        .assign_next(PersistenceClass::Ephemeral, 12, 500, ship_a, bullet_cls, |_| false)
        .expect("B ship_a 0");
    assert_eq!(a_shot_0.rid, b_shot_0.rid);
    let b_extra = ring_b
        .assign_next(PersistenceClass::Ephemeral, 12, 500, ship_a, bullet_cls, |_| false)
        .expect("B ship_a extra");
    assert_ne!(b_extra.rid, b_shot_0.rid);

    // Tick 500: Ship B fires in the exact same sector and tick -> MUST be bit-identical!
    let a_ship_b = ring_a
        .assign_next(PersistenceClass::Ephemeral, 12, 500, ship_b, bullet_cls, |_| false)
        .expect("A ship_b");
    let b_ship_b = ring_b
        .assign_next(PersistenceClass::Ephemeral, 12, 500, ship_b, bullet_cls, |_| false)
        .expect("B ship_b");
    assert_eq!(a_ship_b.rid, b_ship_b.rid, "Ship A's extra bullet shifted Ship B's ID");
    assert_lua_exact_resilient(a_ship_b.rid);

    // Tick 501: Ship C fires (and Ship A fires again on tick 501) -> BOTH are bit-identical!
    let a_ship_c = ring_a
        .assign_next(PersistenceClass::Ephemeral, 12, 501, ship_c, bullet_cls, |_| false)
        .expect("A ship_c");
    let b_ship_c = ring_b
        .assign_next(PersistenceClass::Ephemeral, 12, 501, ship_c, bullet_cls, |_| false)
        .expect("B ship_c");
    assert_eq!(a_ship_c.rid, b_ship_c.rid, "Ship A's tick-500 extra bullet shifted Ship C at tick 501");

    let a_ship_a_501 = ring_a
        .assign_next(PersistenceClass::Ephemeral, 12, 501, ship_a, bullet_cls, |_| false)
        .expect("A ship_a 501");
    let b_ship_a_501 = ring_b
        .assign_next(PersistenceClass::Ephemeral, 12, 501, ship_a, bullet_cls, |_| false)
        .expect("B ship_a 501");
    assert_eq!(
        a_ship_a_501.rid, b_ship_a_501.rid,
        "Ship A itself re-syncs cleanly on tick 501 with zero lingering offset"
    );
}

/// Prove collision probing deterministically selects identical fallback IDs and fails closed on exhaustion.
#[test]
fn creator_hash_collision_probe_determinism_and_exhaustion() {
    let creator = pack_pool_rid(LaneKey::for_category(3, 1, EntityCategory::Ship), 77);
    let class_id = (3u32 << 8) | (EntityCategory::Crate as u32);

    // First 3 candidates occupied -> both clients deterministically land on step 3.
    let base = hash_creator_payload(900, creator, class_id, 0);
    let blocked = [
        probe_candidate(PersistenceClass::Ephemeral, 3, base, 0),
        probe_candidate(PersistenceClass::Ephemeral, 3, base, 1),
        probe_candidate(PersistenceClass::Ephemeral, 3, base, 2),
    ];
    let res_a =
        assign_creator_id(900, creator, class_id, 0, |cand| blocked.contains(&cand)).expect("client A probe");
    let res_b =
        assign_creator_id(900, creator, class_id, 0, |cand| blocked.contains(&cand)).expect("client B probe");
    assert_eq!(res_a, res_b);
    assert_eq!(res_a.probes, 3);
    assert_eq!(res_a.rid, probe_candidate(PersistenceClass::Ephemeral, 3, base, 3));
    assert_lua_exact_resilient(res_a.rid);

    // All MAX_PROBE_STEPS occupied -> fail closed with ProbeExhausted.
    let exhausted = assign_creator_id(900, creator, class_id, 0, |_| true);
    assert_eq!(exhausted, Err(CreatorHashError::ProbeExhausted));
}

/// Prove Layer 1 lane exhaustion and table saturation fail closed without wrapping or corrupting other lanes.
#[test]
fn pool_overflow_fails_closed() {
    let mut pools = PartitionedPoolTable::<16>::new();
    let hot_lane = LaneKey::for_category(5, 0, EntityCategory::Bullet);
    let safe_lane = LaneKey::for_category(5, 0, EntityCategory::Ship);

    pools.set_lane_next_seq(hot_lane, u32::MAX).expect("seed near exhaustion");
    let last_valid = pools.alloc_lane(hot_lane).expect("u32::MAX still valid");
    assert_lua_exact_resilient(last_valid);
    assert_eq!(pools.peek_next(hot_lane), 0);
    assert_eq!(pools.alloc_lane(hot_lane), Err(PoolError::LaneExhausted));

    // Sibling persistent lane remains completely unaffected.
    let ship = pools.alloc_lane(safe_lane).expect("sibling lane still allocates");
    assert_lua_exact_resilient(ship);

    // Invalid owner slot (> 63) fails closed.
    assert_eq!(pools.alloc(5, 64, EntityCategory::Ship), Err(PoolError::InvalidOwnerSlot));
}

/// Prove Layer 3 heals ephemeral orphans live with 0 reload, honors remaps, and escalates structural splits.
#[test]
fn merkle_orphan_reconciliation_heals_ephemeral_and_escalates_structural() {
    let mut pools = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();
    let shared_ship = pools.alloc(7, 1, EntityCategory::Ship).expect("shared ship");
    let shared_station = pools.alloc(7, 0, EntityCategory::Station).expect("shared station");
    let missing_crate = pools.alloc(7, 0, EntityCategory::Crate).expect("host-only crate");
    let orphan_bullet = pools.alloc(7, 1, EntityCategory::Bullet).expect("client-only bullet");

    // Case 1: 1 orphan bullet on client + 1 missing crate on host -> healed in-place, 0 reload!
    let host_rids = [shared_station, shared_ship, missing_crate];
    let client_rids = [orphan_bullet, shared_ship, shared_station];
    let plan = reconcile_sector_rids::<MAX_RECONCILE_ACTIONS, DEFAULT_TRANSLATION_CAP>(
        7,
        &host_rids,
        &client_rids,
        None,
    );
    assert!(!plan.needs_reload());
    assert_eq!(plan.ephemeral_deleted, 1);
    assert_eq!(plan.ephemeral_spawned, 1);
    assert_eq!(plan.escalated, 0);
    assert_eq!(plan.healed_count(), 2);

    // Verify clean bridge into `merkle_resync::DiffBatch` with zero unrepairable records.
    let mut batch = DiffBatch::<32>::new();
    assert!(plan.push_to_diff_batch(&mut batch));
    assert!(!batch.has_unrepairable());
    let report = batch.apply_in_place(|_| {});
    assert!(!report.aborted_unrepairable);
    assert_eq!(report.entities_applied, 1);
    assert_eq!(report.removals_applied, 1);

    // Case 2: Persistent ship present under an active `RidTranslationTable` mapping -> RemapPersistent, 0 reload!
    let host_ship = pools.alloc(7, 2, EntityCategory::Ship).expect("host ship");
    let local_ship = pack_translated_local_rid(9001);
    let mut tbl = RidTranslationTable::<64>::new();
    tbl.insert(host_ship, local_ship).expect("register translation");
    let remap_plan = reconcile_sector_rids::<MAX_RECONCILE_ACTIONS, 64>(
        7,
        &[shared_station, host_ship],
        &[shared_station, local_ship],
        Some(&tbl),
    );
    assert!(!remap_plan.needs_reload());
    assert_eq!(remap_plan.persistent_remapped, 1);
    assert_eq!(remap_plan.escalated, 0);

    // Case 3: Structural station mismatch escalates cleanly to full reload!
    let extra_station = pools.alloc(7, 0, EntityCategory::Station).expect("extra station");
    let bad_plan = reconcile_sector_rids::<MAX_RECONCILE_ACTIONS, 64>(
        7,
        &[shared_station, extra_station],
        &[shared_station],
        Some(&tbl),
    );
    assert!(bad_plan.needs_reload());
    assert_eq!(bad_plan.escalated, 1);
    assert!(matches!(
        bad_plan.as_slice()[0],
        ReconcileAction::EscalateReload { reason: EscalateReason::StructuralEntityMismatch, .. }
    ));
    let mut bad_batch = DiffBatch::<16>::new();
    assert!(bad_plan.push_to_diff_batch(&mut bad_batch));
    assert!(bad_batch.has_unrepairable());
    assert!(matches!(bad_batch.as_slice()[0], DiffKind::StructuralUnrepairable(r) if r == extra_station));
}

/// Stress-test bidirectional `RidTranslationTable` insert, lookup, conflict, evict, compaction, and puppet bridge.
#[test]
fn rid_translation_table_bidirectional_stress_and_tombstone_compaction() {
    let mut tbl = RidTranslationTable::<64>::new();

    // Reject zero and non-Lua-exact (>= 2^53) IDs fail-closed.
    assert_eq!(tbl.insert(0, 10), Err(TranslationError::InvalidRid));
    assert_eq!(tbl.insert(10, LUA_EXACT_ID_LIMIT), Err(TranslationError::InvalidRid));

    // Insert 40 bidirectional bindings and verify O(1) forward/reverse lookups and monotonic generations.
    let mut prev_gen = 0u32;
    for i in 1..=40u64 {
        let srv = pack_pool_rid(LaneKey::for_category(1, 0, EntityCategory::Ship), i as u32);
        let loc = pack_translated_local_rid(1000 + i);
        let generation = tbl.insert(srv, loc).expect("insert");
        assert!(generation > prev_gen);
        prev_gen = generation;
        assert_eq!(tbl.server_to_local(srv), Some(loc));
        assert_eq!(tbl.local_to_server(loc), Some(srv));
        assert_eq!(tbl.server_entry(srv), Some((loc, generation)));
        // Idempotent re-insert returns the same generation.
        assert_eq!(tbl.insert(srv, loc), Ok(generation));
        // Conflicting partner rejected fail-closed.
        assert_eq!(tbl.insert(srv, pack_translated_local_rid(9999 + i)), Err(TranslationError::Conflict));
    }
    assert_eq!(tbl.len(), 40);

    // Evict 24 entries (crossing CAP/4 = 16 tombstone threshold -> triggers automatic compaction!).
    for i in 1..=24u64 {
        let srv = pack_pool_rid(LaneKey::for_category(1, 0, EntityCategory::Ship), i as u32);
        let loc = pack_translated_local_rid(1000 + i);
        if i.is_multiple_of(2) {
            assert_eq!(tbl.remove_by_server(srv), Some(loc));
        } else {
            assert_eq!(tbl.remove_by_local(loc), Some(srv));
        }
        assert_eq!(tbl.server_to_local(srv), None);
        assert_eq!(tbl.local_to_server(loc), None);
    }
    assert_eq!(tbl.len(), 16);
    assert!(tbl.compactions() >= 1, "expected automatic tombstone compaction");

    // Re-insert evicted slots with new local IDs and verify all remaining + reinserted entries resolve cleanly.
    for i in 1..=24u64 {
        let srv = pack_pool_rid(LaneKey::for_category(1, 0, EntityCategory::Ship), i as u32);
        let new_loc = pack_translated_local_rid(5000 + i);
        let generation = tbl.insert(srv, new_loc).expect("reinsert after compaction");
        assert!(generation > prev_gen);
        prev_gen = generation;
    }
    assert_eq!(tbl.len(), 40);
    for i in 25..=40u64 {
        let srv = pack_pool_rid(LaneKey::for_category(1, 0, EntityCategory::Ship), i as u32);
        let loc = pack_translated_local_rid(1000 + i);
        assert_eq!(tbl.server_to_local(srv), Some(loc));
        assert_eq!(tbl.local_to_server(loc), Some(srv));
    }

    // Bridge test with `split_attention::puppet::PuppetEntityDelta`.
    let srv_1 = pack_pool_rid(LaneKey::for_category(1, 0, EntityCategory::Ship), 1);
    let loc_1 = pack_translated_local_rid(5001);
    let delta = PuppetEntityDelta {
        rid: srv_1,
        sector_id: 1,
        pos: [100.0, 0.0, -50.0],
        vel: [10.0, 0.0, 0.0],
        quat_packed: 0,
        hull_pct: 100,
        shield_pct: 80,
        order_tag: ORDER_PATROL,
        flags: ENTITY_FLAG_ALIVE,
    };
    let local_delta = tbl.translate_puppet_to_local(delta).expect("to local");
    assert_eq!(local_delta.rid, loc_1);
    let roundtrip = tbl.translate_puppet_to_server(local_delta).expect("to server");
    assert!(roundtrip.bit_eq(&delta));
}

/// Verify switch defaults OFF, `restore()` zeroes all state, and `rid_*` telemetry fits the row budget.
#[test]
fn switch_default_off_restore_and_row_budget() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_SHADOW);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);

    with_runtime_lock(|| {
        assert!(restore());
        assert_eq!(mode(), MODE_OFF);

        set_mode(MODE_ACTIVE);
        assert_eq!(mode(), MODE_ACTIVE);

        let ship = alloc_pooled(4, 1, EntityCategory::Ship).expect("pooled ship");
        let bullet = alloc_pooled(4, 1, EntityCategory::Bullet).expect("pooled bullet");
        let created = alloc_creator(PersistenceClass::Ephemeral, 4, 100, ship, 0x0400, |c| c == bullet)
            .expect("creator bullet");
        assert_lua_exact_resilient(created.rid);

        let extra_crate = alloc_pooled(4, 1, EntityCategory::Crate).expect("crate");
        let plan = reconcile_sector(4, &[ship, extra_crate], &[ship, bullet]);
        assert!(!plan.needs_reload());
        assert_eq!(plan.healed_count(), 2);

        let mut buf = [0u8; 192];
        let mut row = Row::begin(&mut buf);
        fields(&mut row);
        assert!(row.fits(), "rid_* fields must stay under 192-byte ROW_ROOM_GUARD");
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii");
        assert!(text.contains("rid_mode=2"), "row={text}");
        assert!(text.contains("rid_ephem=3"), "row={text}");
        assert!(text.contains("rid_persist=1"), "row={text}");
        assert!(text.contains("rid_creator=1"), "row={text}");
        assert!(text.contains("rid_probes=0"), "row={text}");
        assert!(text.contains("rid_healed=2"), "row={text}");
        assert!(text.contains("rid_escalated=0"), "row={text}");

        assert!(restore());
        assert_eq!(mode(), MODE_OFF);
        let mut reset_buf = [0u8; 192];
        let mut reset_row = Row::begin(&mut reset_buf);
        fields(&mut reset_row);
        let rlen = reset_row.finish();
        let rtext = core::str::from_utf8(&reset_buf[..rlen]).expect("ascii");
        assert!(rtext.contains("rid_mode=0"), "reset={rtext}");
        assert!(rtext.contains("rid_ephem=0"), "reset={rtext}");
        assert!(rtext.contains("rid_healed=0"), "reset={rtext}");
    });
}

/// Prove extra spawns for Owner 1 never shift Owner 2 or World AI in the same sector and digest is order-free.
#[test]
fn zero_cross_owner_cascade_and_order_independent_digest() {
    let mut a = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();
    let mut b = PartitionedPoolTable::<DEFAULT_POOL_LANES>::new();

    for _ in 0..20 {
        let _ = b.alloc(9, 1, EntityCategory::Ship).expect("owner 1 extra ship");
        let _ = b.alloc(9, 1, EntityCategory::Bullet).expect("owner 1 extra bullet");
    }

    for owner in [0u8, 2, 16, MAX_OWNER_SLOT] {
        let sa = a.alloc(9, owner, EntityCategory::Ship).expect("A ship");
        let sb = b.alloc(9, owner, EntityCategory::Ship).expect("B ship");
        assert_eq!(sa, sb, "owner 1 offset shifted owner {owner}");
    }

    // Order-independent digest check across two tables that allocate the same lanes in opposite order.
    let mut d1 = PartitionedPoolTable::<64>::new();
    let mut d2 = PartitionedPoolTable::<64>::new();
    let _ = d1.alloc(1, 0, EntityCategory::Ship).expect("d1 ship");
    let _ = d1.alloc(2, 1, EntityCategory::Bullet).expect("d1 bullet");
    let _ = d2.alloc(2, 1, EntityCategory::Bullet).expect("d2 bullet");
    let _ = d2.alloc(1, 0, EntityCategory::Ship).expect("d2 ship");
    assert_eq!(d1.digest(), d2.digest());
}

/// Prove `CreatorSeqRing` lazily recycles stale-tick slots in O(1) across 200 ticks without saturation.
#[test]
fn creator_seq_ring_tick_recycling_and_isolation() {
    let mut ring = CreatorSeqRing::<16>::new();
    let ship_a = pack_pool_rid(LaneKey::for_category(2, 1, EntityCategory::Ship), 1);
    let ship_b = pack_pool_rid(LaneKey::for_category(2, 2, EntityCategory::Ship), 2);
    for tick in 1..=200u64 {
        assert_eq!(ring.next_seq(tick, ship_a, 10), Ok(0));
        assert_eq!(ring.next_seq(tick, ship_a, 10), Ok(1));
        assert_eq!(ring.next_seq(tick, ship_a, 11), Ok(0));
        assert_eq!(ring.next_seq(tick, ship_b, 10), Ok(0));
    }
}

/// Prove `shadow_record_vanilla` is off by default, binds in shadow mode, and vanilla shifts escalate cleanly.
#[test]
fn shadow_mode_and_vanilla_shift_escalation() {
    with_runtime_lock(|| {
        assert!(restore());
        assert_eq!(shadow_record_vanilla(0x1_0005, 3, 1, EntityCategory::Ship), None);

        set_mode(MODE_SHADOW);
        let shadow = shadow_record_vanilla(0x1_0005, 3, 1, EntityCategory::Ship).expect("shadow rid");
        assert_lua_exact_resilient(shadow);
        assert_eq!(translate_to_local(shadow), Some(0x1_0005));
        assert_eq!(translate_to_server(0x1_0005), Some(shadow));

        // A raw unpartitioned vanilla `< 2^41` ID mismatch escalates fail-closed as `VanillaIdShift`.
        let vanilla_plan = reconcile_sector(3, &[0x1_0010], &[0x1_0011]);
        assert!(vanilla_plan.needs_reload());
        assert_eq!(vanilla_plan.escalated, 2);
        assert!(matches!(
            vanilla_plan.as_slice()[0],
            ReconcileAction::EscalateReload { reason: EscalateReason::VanillaIdShift, .. }
        ));
        assert!(restore());
    });
}
