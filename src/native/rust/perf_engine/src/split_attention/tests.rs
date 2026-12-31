//! Unit tests for `split_attention`: bubble merge/split hysteresis, authority election, and puppet delta codec.

use x4::Row;

use super::{
    ACK_WIRE_LEN, AuthorityMode, BubbleConfig, BubblePlanner, CrossShardEconomyDigest, DELTA_WIRE_BYTES,
    DockedChildState, ENTITY_FLAG_ALIVE, ENTITY_FLAG_BOOSTING, ENTITY_FLAG_DESTROYED, ENTITY_FLAG_FIRING,
    ENTITY_FLAG_PLAYER_PILOTED, FRAME_FLAG_DEDICATED_SERVER, FRAME_FLAG_KEYFRAME, FRAME_OVERHEAD,
    GalaxyEconomySummary, GateHandoffLedger, GateTransferFrame, HANDOFF_TIMEOUT_TICKS, HandoffState,
    MAX_DELTAS_PER_FRAME, MAX_DOCKED_CHILDREN, MAX_ECON_WIRE_LEN, MAX_FRAME_BYTES, MAX_OOS_PEERS,
    MAX_PLAYERS, MAX_TRANSFER_WIRE_LEN, MERGE_RADIUS_M, MODE_ACTIVE, MODE_OBSERVE, MODE_OFF, NO_OOS_OWNER,
    NO_SHARD, ORDER_ATTACK, ORDER_MOVE, ORDER_PATROL, ORDER_TRADE, OosSectorLoad, OosShardConfig,
    OosShardPlanner, OosShardTelemetry, OosStridePolicy, PUPPET_MAGIC, PeerCapacity, PlayerPresence,
    PuppetCodecError, PuppetDeltaCodec, PuppetEntityDelta, PuppetFrameHeader, PuppetTable, SERVER_SLOT,
    SPLIT_HOLD_TICKS, SPLIT_RADIUS_M, STRIDE_EMPTY_4X, STRIDE_EVERY_TICK, STRIDE_QUIET_2X, SectorLoad,
    ShardError, ShardTopology, WareShardDelta, configure_planner, decode_ack, decode_economy_digest,
    decode_transfer_frame, encode_ack, encode_economy_digest, encode_puppet_frame, encode_transfer_frame,
    evict_puppet_sector, fields, in_local_bubble, mode, mode_of, on_step, pack_quat, parse_mode, plan_step,
    puppet_table_digest, receive_puppet_frame, restore, set_mode, should_tick_oos_sector, unpack_quat,
    update_player, would_split_count,
};

/// Build a sample `PlayerPresence` at `(sector_id, zone_id, x)` on the X axis.
fn player_at(slot_id: u8, sector_id: u32, zone_id: u32, x: f64) -> PlayerPresence {
    PlayerPresence { slot_id, sector_id, zone_id, pos: [x, 0.0, 0.0] }
}

/// Build a deterministic `PuppetEntityDelta` for entity `rid` in `sector_id` with non-trivial kinematics.
fn sample_delta(rid: u64, sector_id: u32, idx: usize) -> PuppetEntityDelta {
    let f = idx as f32;
    let q = pack_quat([0.1 * f, -0.25, 0.15, 0.92]);
    PuppetEntityDelta {
        rid,
        sector_id,
        pos: [12_500.5 + f * 310.25, -450.75 + f * 12.5, 88_200.0 - f * 95.0],
        vel: [240.25 + f * 7.5, -18.5, 92.125],
        quat_packed: q,
        hull_pct: (100u8).saturating_sub((idx as u8) * 3),
        shield_pct: (95u8).saturating_sub((idx as u8) * 4),
        order_tag: if idx.is_multiple_of(2) { ORDER_ATTACK } else { ORDER_MOVE },
        flags: ENTITY_FLAG_ALIVE | ENTITY_FLAG_FIRING | ENTITY_FLAG_BOOSTING,
    }
}

/// By the rule `far` sector loading is off and by `near` on, whatever its switch says; by any other text it is what the
/// switch says.
#[test]
fn owners_that_change_work_every_players_place_alike() {
    for loading in [&b""[..], b"0", b"1", b"2"] {
        assert_eq!((mode_of(loading, b"far"), mode_of(loading, b"far@900")), (MODE_OFF, MODE_OFF));
        assert_eq!((mode_of(loading, b"near"), mode_of(loading, b"near@900")), (MODE_ACTIVE, MODE_ACTIVE));
    }
    for owners in [&b""[..], b"0", b"all", b"all@600", b"494953:1@600", b"farther", b"nearer"] {
        let modes = [&b""[..], b"0", b"1", b"2", b"3", b"on", b"-"].map(|loading| mode_of(loading, owners));
        assert_eq!(modes, [MODE_ACTIVE, MODE_OFF, MODE_OBSERVE, MODE_ACTIVE, MODE_OFF, MODE_OFF, MODE_OFF]);
    }
}

/// Verify `parse_mode` decodes `0|1|2` and fails closed to OFF (`0`) for unset or invalid strings.
#[test]
fn switch_parse_mode_defaults_off_and_clamps() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_OBSERVE);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
    assert_eq!(parse_mode(1, b'x'), MODE_OFF);
}

/// Verify spatial deadband (`100..135 km`) and temporal dwell prevent rapid flapping at the boundary.
#[test]
fn bubble_spatial_and_temporal_hysteresis_prevents_flapping() {
    let mut cfg = BubbleConfig::zone_radius(AuthorityMode::PeerHost);
    cfg.split_hold_ticks = 5;
    let mut planner = BubblePlanner::new(cfg);

    // Tick 1: 180 km apart in different zones of sector 100 -> 2 disjoint bubbles.
    let p_far = [player_at(1, 100, 1, 0.0), player_at(2, 100, 2, 180_000.0)];
    let plan1 = planner.plan(1, &p_far);
    assert_eq!(plan1.bubble_count, 2);
    assert!(!plan1.is_same_bubble(1, 2));
    assert_eq!(plan1.merges_this_tick, 0);

    // Tick 2: Player 2 enters MERGE_RADIUS_M (99 km) -> immediate merge into shared lockstep!
    let p_close = [player_at(1, 100, 1, 0.0), player_at(2, 100, 2, MERGE_RADIUS_M - 1_000.0)];
    let plan2 = planner.plan(2, &p_close);
    assert_eq!(plan2.bubble_count, 1);
    assert!(plan2.is_same_bubble(1, 2));
    assert!(plan2.bubbles[0].shared_lockstep);
    assert_eq!(plan2.merges_this_tick, 1);

    // Ticks 3..=22: Oscillate repeatedly across 98 km <-> 125 km (inside 100..135 km deadband): ZERO splits!
    for tick in 3..=22u64 {
        let dist = if tick.is_multiple_of(2) { 98_000.0 } else { 125_000.0 };
        let plan = planner.plan(tick, &[player_at(1, 100, 1, 0.0), player_at(2, 100, 2, dist)]);
        assert_eq!(plan.bubble_count, 1, "flapped inside deadband at tick {tick}");
        assert_eq!(plan.splits_this_tick, 0);
    }

    // Ticks 23..=26: Beyond SPLIT_RADIUS_M (140 km) for 4 ticks (< hold=5) -> still merged!
    let p_beyond = [player_at(1, 100, 1, 0.0), player_at(2, 100, 2, SPLIT_RADIUS_M + 5_000.0)];
    for tick in 23..=26u64 {
        let plan = planner.plan(tick, &p_beyond);
        assert_eq!(plan.bubble_count, 1, "split too early before hold dwell at tick {tick}");
    }

    // Tick 27: Brief dip back into deadband (120 km) resets split dwell counter!
    let p_dip = [player_at(1, 100, 1, 0.0), player_at(2, 100, 2, 120_000.0)];
    assert_eq!(planner.plan(27, &p_dip).bubble_count, 1);

    // Ticks 28..=31: 4 more ticks beyond SPLIT_RADIUS_M -> still merged because dwell reset on tick 27!
    for tick in 28..=31u64 {
        assert_eq!(planner.plan(tick, &p_beyond).bubble_count, 1);
    }

    // Tick 32: 5th consecutive separated tick -> clean split!
    let split_plan = planner.plan(32, &p_beyond);
    assert_eq!(split_plan.bubble_count, 2);
    assert!(!split_plan.is_same_bubble(1, 2));
    assert_eq!(split_plan.splits_this_tick, 1);
    assert_eq!(planner.total_merges(), 1);
    assert_eq!(planner.total_splits(), 1);
}

/// Verify same-sector gate crossing merges immediately and resists rapid gate-border oscillation.
#[test]
fn bubble_same_sector_merge_and_gate_dwell_hysteresis() {
    let mut cfg = BubbleConfig::default_peer();
    cfg.split_hold_ticks = SPLIT_HOLD_TICKS;
    let mut planner = BubblePlanner::new(cfg);

    // Different sectors -> 2 bubbles.
    assert_eq!(planner.plan(1, &[player_at(1, 10, 1, 0.0), player_at(2, 20, 1, 0.0)]).bubble_count, 2);

    // Player 2 jumps into Sector 10 (even 400 km away) -> immediate shared-sector bubble merge!
    let merged = planner.plan(2, &[player_at(1, 10, 1, 0.0), player_at(2, 10, 5, 400_000.0)]);
    assert_eq!(merged.bubble_count, 1);
    assert_eq!(merged.bubbles[0].member_slice(), &[1, 2]);

    // Player 2 leaves to Sector 20 for 119 ticks -> held merged for clean handover/anti-flap!
    for t in 3..(3 + u64::from(SPLIT_HOLD_TICKS) - 1) {
        let p = planner.plan(t, &[player_at(1, 10, 1, 0.0), player_at(2, 20, 1, 0.0)]);
        assert_eq!(p.bubble_count, 1);
    }
    // On tick SPLIT_HOLD_TICKS -> cleanly splits into 2 disjoint bubbles!
    let after =
        planner.plan(2 + u64::from(SPLIT_HOLD_TICKS), &[player_at(1, 10, 1, 0.0), player_at(2, 20, 1, 0.0)]);
    assert_eq!(after.bubble_count, 2);
    assert_eq!(after.splits_this_tick, 1);
}

/// Verify dedicated-server authority (`SERVER_SLOT = 0`) vs peer-host (`min(slot_id)`) across 16 players.
#[test]
fn authority_election_dedicated_server_vs_peer_host() {
    // 8 players arranged into 3 groups: {2, 5, 7} in Sec 10, {4, 8} in Sec 20, {1}, {3}, {6} solo.
    let players = [
        player_at(7, 10, 1, 0.0),
        player_at(2, 10, 2, 10_000.0),
        player_at(5, 10, 3, 20_000.0),
        player_at(8, 20, 1, 0.0),
        player_at(4, 20, 2, 5_000.0),
        player_at(6, 60, 1, 0.0),
        player_at(3, 30, 1, 0.0),
        player_at(1, 1, 1, 0.0),
    ];

    // Peer-host mode: each bubble elects min(slot_id).
    let mut peer_planner = BubblePlanner::new(BubbleConfig::default_peer());
    let peer_plan = peer_planner.plan(10, &players);
    assert_eq!(peer_plan.bubble_count, 5);
    assert_eq!(peer_plan.bubbles[0].member_slice(), &[1]);
    assert_eq!(peer_plan.bubbles[0].authority_slot, 1);
    assert_eq!(peer_plan.bubbles[1].member_slice(), &[2, 5, 7]);
    assert_eq!(peer_plan.bubbles[1].authority_slot, 2);
    assert!(peer_plan.bubbles[1].shared_lockstep);
    assert_eq!(peer_plan.bubbles[2].member_slice(), &[3]);
    assert_eq!(peer_plan.bubbles[2].authority_slot, 3);
    assert_eq!(peer_plan.bubbles[3].member_slice(), &[4, 8]);
    assert_eq!(peer_plan.bubbles[3].authority_slot, 4);
    assert_eq!(peer_plan.bubbles[4].member_slice(), &[6]);
    assert_eq!(peer_plan.bubbles[4].authority_slot, 6);

    // Permutation invariance: reversed input produces identical BubblePlan and digest.
    let mut reversed = players;
    reversed.reverse();
    let mut peer_planner_rev = BubblePlanner::new(BubbleConfig::default_peer());
    let peer_plan_rev = peer_planner_rev.plan(10, &reversed);
    assert_eq!(peer_plan, peer_plan_rev);
    assert_eq!(peer_plan.plan_digest, peer_plan_rev.plan_digest);

    // Dedicated-server mode: SERVER_SLOT = 0 owns canonical authority for every bubble.
    let mut srv_planner = BubblePlanner::new(BubbleConfig::default_dedicated());
    let srv_plan = srv_planner.plan(10, &players);
    assert_eq!(srv_plan.bubble_count, 5);
    for b in srv_plan.as_slice() {
        assert_eq!(b.authority_slot, SERVER_SLOT);
        assert!(b.is_local_authority(SERVER_SLOT));
        assert!(srv_plan.is_high_attention_peer(SERVER_SLOT, b.members[0]));
    }
    // Non-server clients only elevate peers inside their own bubble.
    assert!(srv_plan.is_high_attention_peer(2, 7));
    assert!(!srv_plan.is_high_attention_peer(2, 4));

    // Verify full 16-player capacity cleanly forms 16 solo bubbles across 16 sectors.
    let mut all16 = [PlayerPresence::EMPTY; MAX_PLAYERS];
    for (i, slot) in all16.iter_mut().enumerate() {
        *slot = player_at((i + 1) as u8, 1000 + i as u32, 1, 0.0);
    }
    let mut p16 = BubblePlanner::new(BubbleConfig::default_dedicated());
    let plan16 = p16.plan(1, &all16);
    assert_eq!(plan16.bubble_count, MAX_PLAYERS);
}

/// Verify transitive 3-player chain merge (`P1-P2-P3`) and clean disconnect hysteresis clearing.
#[test]
fn bubble_transitive_chain_merge_and_disconnect_cleanup() {
    let mut cfg = BubbleConfig::zone_radius(AuthorityMode::PeerHost);
    cfg.split_hold_ticks = 3;
    let mut planner = BubblePlanner::new(cfg);

    // P1 at 0 km, P2 at 90 km, P3 at 180 km: P1-P2 and P2-P3 within 100 km -> all 3 merge!
    let chain = [player_at(1, 50, 1, 0.0), player_at(2, 50, 2, 90_000.0), player_at(3, 50, 3, 180_000.0)];
    let plan = planner.plan(1, &chain);
    assert_eq!(plan.bubble_count, 1);
    assert_eq!(plan.bubbles[0].member_slice(), &[1, 2, 3]);
    assert_eq!(plan.bubbles[0].authority_slot, 1);

    // P2 disconnects -> P1 and P3 (180 km apart) were never directly linked, so they split immediately!
    let without_p2 = [player_at(1, 50, 1, 0.0), player_at(3, 50, 3, 180_000.0)];
    let after = planner.plan(2, &without_p2);
    assert_eq!(after.bubble_count, 2);
    assert!(!after.is_same_bubble(1, 3));
}

/// Verify smallest-three quaternion packing accuracy and sign-equivalence (`q` == `-q`).
#[test]
fn quaternion_pack_unpack_roundtrip_accuracy() {
    let samples = [
        [0.0f32, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.5, 0.5, 0.5, 0.5],
        [-0.5, -0.5, -0.5, -0.5],
        [0.707_106_77, 0.0, 0.707_106_77, 0.0],
        [0.182_574_18, -0.365_148_37, 0.547_722_5, 0.730_296_73],
    ];
    for q in samples {
        let packed = pack_quat(q);
        let u = unpack_quat(packed);
        // Dot product |q . u| must be very close to 1.0 (< 0.07 deg angular error).
        let dot = (q[0] * u[0] + q[1] * u[1] + q[2] * u[2] + q[3] * u[3]).abs();
        assert!(dot > 0.999_99, "quat dot={dot} for {q:?} -> {u:?}");
    }
    // Opposite-sign quaternions represent the same rotation and pack identically.
    assert_eq!(pack_quat([0.5, -0.5, 0.5, 0.5]), pack_quat([-0.5, 0.5, -0.5, -0.5]));
}

/// Verify bit-exact `PuppetDeltaCodec` round-trip across 1..=8 player bubbles and ascending-RID sorting.
#[test]
fn puppet_delta_codec_bit_exact_roundtrip_across_1_to_8_players() {
    for player_count in 1..=8usize {
        let mut planner = BubblePlanner::new(BubbleConfig::default_dedicated());
        let mut presences = [PlayerPresence::EMPTY; 8];
        for (i, slot) in presences.iter_mut().enumerate().take(player_count) {
            *slot = player_at((i + 1) as u8, 100 + i as u32, 1, 0.0);
        }
        let plan = planner.plan(500 + player_count as u64, &presences[..player_count]);
        assert_eq!(plan.bubble_count, player_count);

        let mut table: PuppetTable<128> = PuppetTable::new();
        let mut wire = [0u8; MAX_FRAME_BYTES];
        let mut decoded = [PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME];

        // Emit unsorted deltas for every bubble (3 entities per bubble = up to 24 across 8 players).
        for (b_idx, bubble) in plan.as_slice().iter().enumerate() {
            let base_rid = (b_idx as u64 + 1) * 1000;
            let mut input = [
                sample_delta(base_rid + 30, bubble.primary_sector_id, b_idx * 3 + 2),
                sample_delta(base_rid + 10, bubble.primary_sector_id, b_idx * 3),
                sample_delta(base_rid + 20, bubble.primary_sector_id, b_idx * 3 + 1),
            ];
            // Include a -0.0 coordinate to confirm canonicalization on encode.
            input[1].pos[1] = -0.0;

            let hdr = PuppetFrameHeader {
                tick: plan.tick,
                authority_slot: bubble.authority_slot,
                bubble_id: bubble.bubble_id,
                frame_flags: FRAME_FLAG_DEDICATED_SERVER | FRAME_FLAG_KEYFRAME,
                entry_count: input.len() as u16,
            };
            let n = PuppetDeltaCodec::encode_frame(hdr, &input, &mut wire).expect("encode");
            assert_eq!(n, FRAME_OVERHEAD + 3 * DELTA_WIRE_BYTES);
            assert!(n <= MAX_FRAME_BYTES);
            assert_eq!(&wire[0..4], &PUPPET_MAGIC);

            let (dec_hdr, dec_n) = PuppetDeltaCodec::decode_frame(&wire[..n], &mut decoded).expect("decode");
            assert_eq!(dec_hdr, hdr);
            assert_eq!(dec_n, 3);

            // Wire order is strictly ascending rid and bit-exact with canonicalized inputs.
            assert_eq!(decoded[0].rid, base_rid + 10);
            assert_eq!(decoded[1].rid, base_rid + 20);
            assert_eq!(decoded[2].rid, base_rid + 30);
            assert!(decoded[0].bit_eq(&input[1].canonicalize()));
            assert!(decoded[1].bit_eq(&input[2].canonicalize()));
            assert!(decoded[2].bit_eq(&input[0].canonicalize()));
            assert_eq!(decoded[0].pos[1].to_bits(), 0.0f32.to_bits());

            // Apply on client 1 (local_bubble_id = 1): bubble 1 is ignored, bubbles 2..=N are inserted.
            let report = table.apply_frame(dec_hdr, &decoded[..dec_n], 1);
            if bubble.bubble_id == 1 {
                assert_eq!(report.ignored_local, 3);
                assert_eq!(report.inserted, 0);
            } else {
                assert_eq!(report.ignored_local, 0);
                assert_eq!(report.inserted, 3);
            }
        }

        // Verify table holds exactly 3 * (player_count - 1) remote proxies in strictly ascending rid order.
        assert_eq!(table.len(), (player_count - 1) * 3);
        let entries = table.as_slice();
        for w in entries.windows(2) {
            assert!(w[0].delta.rid < w[1].delta.rid);
        }
    }
}

/// Verify fail-closed CRC32 tamper detection and error paths on malformed `X4SA` frames.
#[test]
fn puppet_codec_rejects_corrupt_crc_and_malformed_frames() {
    let delta = sample_delta(42, 105, 0);
    let hdr = PuppetFrameHeader {
        tick: 99,
        authority_slot: SERVER_SLOT,
        bubble_id: 2,
        frame_flags: FRAME_FLAG_DEDICATED_SERVER,
        entry_count: 1,
    };
    let mut wire = [0u8; MAX_FRAME_BYTES];
    let mut out = [PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME];

    // Buffer too small on encode.
    assert_eq!(
        PuppetDeltaCodec::encode_frame(hdr, &[delta], &mut wire[..16]),
        Err(PuppetCodecError::BufferTooSmall)
    );
    // Too many deltas on encode.
    let too_many = [delta; MAX_DELTAS_PER_FRAME + 1];
    assert_eq!(
        PuppetDeltaCodec::encode_frame(hdr, &too_many, &mut wire),
        Err(PuppetCodecError::TooManyDeltas)
    );

    let len = PuppetDeltaCodec::encode_frame(hdr, &[delta], &mut wire).expect("encode");

    // Flip 1 bit in payload -> CRC32 mismatch.
    wire[25] ^= 0x01;
    assert!(matches!(
        PuppetDeltaCodec::decode_frame(&wire[..len], &mut out),
        Err(PuppetCodecError::ChecksumMismatch { .. })
    ));
    wire[25] ^= 0x01;

    // Bad magic.
    wire[0] = b'Z';
    assert_eq!(PuppetDeltaCodec::decode_frame(&wire[..len], &mut out), Err(PuppetCodecError::BadMagic));
    wire[0] = b'X';

    // Unsupported version.
    wire[4] = 9;
    assert_eq!(
        PuppetDeltaCodec::decode_frame(&wire[..len], &mut out),
        Err(PuppetCodecError::UnsupportedVersion(9))
    );
    wire[4] = 1;

    // Truncated frame.
    assert_eq!(
        PuppetDeltaCodec::decode_frame(&wire[..len - 1], &mut out),
        Err(PuppetCodecError::TruncatedFrame)
    );
}

/// Verify `PuppetTable` stale-tick drop, destroyed eviction, and sector eviction on bubble merge.
#[test]
fn puppet_table_stale_drop_destroy_and_sector_evict() {
    let mut tbl: PuppetTable<32> = PuppetTable::new();
    let d1 = sample_delta(500, 200, 0);
    let d2 = sample_delta(300, 200, 1);
    let d3 = sample_delta(700, 300, 2);

    let h10 = PuppetFrameHeader { tick: 10, authority_slot: 2, bubble_id: 2, frame_flags: 0, entry_count: 3 };
    let r1 = tbl.apply_frame(h10, &[d1, d2, d3], 1);
    assert_eq!(r1.inserted, 3);
    assert_eq!(tbl.as_slice()[0].delta.rid, 300);
    assert_eq!(tbl.as_slice()[1].delta.rid, 500);
    assert_eq!(tbl.as_slice()[2].delta.rid, 700);

    // Out-of-order stale frame (tick 9 < 10) is dropped without mutating state.
    let h9 = PuppetFrameHeader { tick: 9, authority_slot: 2, bubble_id: 2, frame_flags: 0, entry_count: 1 };
    let mut stale_d = d1;
    stale_d.hull_pct = 1;
    let r_stale = tbl.apply_frame(h9, &[stale_d], 1);
    assert_eq!(r_stale.stale_dropped, 1);
    assert_eq!(tbl.get(500).expect("500").delta.hull_pct, d1.hull_pct);

    // Destroyed flag on tick 11 evicts rid 500 while preserving ascending order.
    let h11 = PuppetFrameHeader { tick: 11, authority_slot: 2, bubble_id: 2, frame_flags: 0, entry_count: 1 };
    let mut dead_d = d1;
    dead_d.flags = ENTITY_FLAG_DESTROYED;
    let r_dead = tbl.apply_frame(h11, &[dead_d], 1);
    assert_eq!(r_dead.removed, 1);
    assert!(tbl.get(500).is_none());
    assert_eq!(tbl.len(), 2);

    // Merging sector 200 into local high attention evicts remaining sector 200 proxies cleanly.
    assert_eq!(tbl.evict_sector(200), 1);
    assert!(tbl.get(300).is_none());
    assert!(tbl.get(700).is_some());
    assert_eq!(tbl.len(), 1);
}

/// Verify module facade (`mode`, `on_step`, `plan_step`, `encode/receive`, `fields`, `restore`) and row budget.
#[test]
fn runtime_facade_telemetry_and_row_budget() {
    crate::with_runtime_lock(|| {
        assert!(restore());
        set_mode(MODE_OFF);
        assert_eq!(mode(), MODE_OFF);
        assert_eq!(on_step(1, 16_667), 0);

        set_mode(MODE_OBSERVE);
        assert_eq!(mode(), MODE_OBSERVE);
        assert_eq!(on_step(10, 16_667), 1);
        // Same-tick duplicate call is a 0-cost no-op.
        assert_eq!(on_step(10, 16_667), 0);
        assert_ne!(puppet_table_digest(), 0);

        // Switch to active mode, plan with dedicated server, encode/receive a frame, then check corrupt CRC stat.
        set_mode(MODE_ACTIVE);
        configure_planner(BubbleConfig::default_dedicated());
        let plan = plan_step(20, &[player_at(1, 101, 1, 0.0), player_at(2, 202, 1, 0.0)]);
        assert_eq!(plan.bubble_count, 2);
        assert_eq!(plan.bubbles[0].authority_slot, SERVER_SLOT);

        let mut wire = [0u8; MAX_FRAME_BYTES];
        let hdr = PuppetFrameHeader {
            tick: 20,
            authority_slot: SERVER_SLOT,
            bubble_id: 2,
            frame_flags: FRAME_FLAG_DEDICATED_SERVER,
            entry_count: 1,
        };
        let delta = PuppetEntityDelta {
            rid: 7777,
            sector_id: 202,
            pos: [10.0, 20.0, 30.0],
            vel: [1.0, 2.0, 3.0],
            quat_packed: pack_quat([0.0, 0.0, 0.0, 1.0]),
            hull_pct: 80,
            shield_pct: 60,
            order_tag: ORDER_PATROL,
            flags: ENTITY_FLAG_ALIVE | ENTITY_FLAG_PLAYER_PILOTED,
        };
        let len = encode_puppet_frame(hdr, &[delta], &mut wire).expect("encode");
        let rep = receive_puppet_frame(&wire[..len], 1).expect("receive");
        assert_eq!(rep.inserted, 1);

        // Corrupt byte increments satt_crc_err.
        wire[len - 1] ^= 0xff;
        assert!(receive_puppet_frame(&wire[..len], 1).is_err());

        // Evict sector 202 and verify `fields` emits all `satt_*` keys cleanly inside 192-byte ROW_ROOM_GUARD.
        assert!(evict_puppet_sector(202) >= 1);
        let mut buf = [0u8; 192];
        let mut row = Row::begin(&mut buf);
        fields(&mut row);
        assert!(row.fits(), "satt_* row must fit inside 192-byte ROW_ROOM_GUARD");
        let written = row.finish();
        let text = core::str::from_utf8(&buf[..written]).expect("ascii");
        assert!(text.contains("satt_mode=2"), "row={text}");
        assert!(text.contains("satt_bubbles=2"), "row={text}");
        assert!(text.contains("satt_puppets_tx="), "row={text}");
        assert!(text.contains("satt_puppets_rx="), "row={text}");
        assert!(text.contains("satt_puppets_applied="), "row={text}");
        assert!(text.contains("satt_crc_err=1"), "row={text}");

        assert!(restore());
        set_mode(MODE_OFF);
    });
}

/// Build a sample cross-shard carrier `GateTransferFrame` carrying two docked escorts.
fn sample_carrier_transfer(entity_rid: u64, src_shard: u8, dst_shard: u8) -> GateTransferFrame {
    let mut children = [DockedChildState::EMPTY; MAX_DOCKED_CHILDREN];
    children[0] = DockedChildState {
        rid: entity_rid + 1,
        hull_pct: 94,
        shield_pct: 100,
        order_tag: ORDER_PATROL,
        flags: ENTITY_FLAG_ALIVE,
        cargo_units: 120,
    };
    children[1] = DockedChildState {
        rid: entity_rid + 2,
        hull_pct: 88,
        shield_pct: 75,
        order_tag: ORDER_ATTACK,
        flags: ENTITY_FLAG_ALIVE | ENTITY_FLAG_FIRING,
        cargo_units: 40,
    };
    GateTransferFrame {
        handoff_id: 0,
        tick: 0,
        src_shard,
        dst_shard,
        src_sector: 12,
        dst_sector: 48,
        exit_gate_id: 9001,
        entity_rid,
        owner_slot: 3,
        hull_pct: 99,
        shield_pct: 85,
        order_tag: ORDER_TRADE,
        flags: ENTITY_FLAG_ALIVE | ENTITY_FLAG_PLAYER_PILOTED,
        pos: [1500.0, -25.5, 42_000.0],
        vel: [310.0, 0.0, -145.5],
        quat_packed: pack_quat([0.0, 0.707_106_77, 0.0, 0.707_106_77]),
        ai_exec_hash: 0xdead_beef_cafe_1234,
        ai_wake_tick: 12_500,
        cargo_hash: 0x1122_3344_5566_7788,
        cargo_units: 8_400,
        child_count: 2,
        children,
    }
}

/// Verify atomic 2PC Jump-Gate transfer with docked escorts: zero duplication, idempotent retry, rollback.
#[test]
fn sharding_gate_handoff_2pc_zero_duplication_retry_and_rollback() {
    let mut us_shard = GateHandoffLedger::new(0, 60);
    let mut eu_shard = GateHandoffLedger::new(1, 60);

    // Phase 1: US shard freezes carrier + 2 docked fighters into PendingOut.
    let raw = sample_carrier_transfer(50_000, 0, 1);
    let frozen = us_shard.begin_transfer(1000, raw).expect("begin");
    assert!(us_shard.is_frozen(50_000));
    assert_eq!(us_shard.pending_count(), 1);
    // Attempting a concurrent duplicate transfer for the same frozen ship fails closed.
    assert_eq!(us_shard.begin_transfer(1001, raw), Err(ShardError::DuplicateInFlight));

    // Wire round-trip of X4GT frame with CRC32 check.
    let mut tx_buf = [0u8; MAX_TRANSFER_WIRE_LEN];
    let tx_len = encode_transfer_frame(&frozen, &mut tx_buf).expect("encode X4GT");
    let decoded = decode_transfer_frame(&tx_buf[..tx_len]).expect("decode X4GT");
    assert_eq!(decoded, frozen);
    assert_eq!(decoded.child_slice().len(), 2);
    assert_eq!(decoded.child_slice()[0].rid, 50_001);
    assert_eq!(decoded.child_slice()[1].rid, 50_002);

    // Corrupting 1 byte in X4GT fails CRC32.
    tx_buf[50] ^= 0x80;
    assert!(matches!(decode_transfer_frame(&tx_buf[..tx_len]), Err(ShardError::ChecksumMismatch { .. })));

    // Phase 2: EU shard commits inbound carrier + escorts once and emits X4GA ACK.
    let ack1 = eu_shard.receive_transfer(1002, &decoded).expect("commit");
    assert!(ack1.accepted);
    assert!(!ack1.already_committed);
    assert_eq!(eu_shard.inbound_inserted(), 1);

    // Lost ACK triggers source retry: EU shard deduplicates and returns already_committed=true, NO duplicate!
    let ack_retry = eu_shard.receive_transfer(1010, &decoded).expect("retry ack");
    assert!(ack_retry.accepted);
    assert!(ack_retry.already_committed);
    assert_eq!(eu_shard.inbound_inserted(), 1);
    assert_eq!(eu_shard.inbound_deduped(), 1);

    // Wire round-trip of X4GA ACK.
    let mut ack_buf = [0u8; ACK_WIRE_LEN];
    let ack_len = encode_ack(ack_retry, &mut ack_buf).expect("encode X4GA");
    assert_eq!(ack_len, ACK_WIRE_LEN);
    let dec_ack = decode_ack(&ack_buf).expect("decode X4GA");
    assert_eq!(dec_ack, ack_retry);

    // Phase 3: US shard applies ACK -> Finalized (tombstone purged, ship lives solely on EU shard).
    assert_eq!(us_shard.apply_ack(dec_ack), Ok(HandoffState::Finalized));
    assert!(!us_shard.is_frozen(50_000));
    assert_eq!(us_shard.pending_count(), 0);
    assert_eq!(us_shard.outbound_finalized(), 1);

    // Timeout rollback test: ship 60_000 never receives ACK -> cleanly unfrozen after timeout_ticks=60.
    let lost_raw = sample_carrier_transfer(60_000, 0, 1);
    let _ = us_shard.begin_transfer(2000, lost_raw).expect("begin 2");
    assert!(us_shard.is_frozen(60_000));
    assert_eq!(us_shard.expire_timeouts(2059), 0);
    assert!(us_shard.is_frozen(60_000));
    assert_eq!(us_shard.expire_timeouts(2060), 1);
    assert!(!us_shard.is_frozen(60_000));
    assert_eq!(us_shard.outbound_rolled_back(), 1);
}

/// Verify cluster-aware `ShardTopology::rebalance_by_load` co-locates clusters and migrates hot battles.
#[test]
fn sharding_topology_cluster_colocation_and_hot_sector_migration() {
    let mut topo = ShardTopology::new(4);
    // Two gate-connected home clusters: Cluster A = {10, 11, 12}, Cluster B = {20, 21, 22}.
    assert!(topo.add_gate_link(10, 11, 10));
    assert!(topo.add_gate_link(11, 12, 10));
    assert!(topo.add_gate_link(20, 21, 10));
    assert!(topo.add_gate_link(21, 22, 10));
    // One quiet border sector 30 linked weakly to sector 12.
    assert!(topo.add_gate_link(12, 30, 1));

    // Initial calm load: Cluster A and Cluster B stay co-located inside their own shards!
    let calm_loads = [
        SectorLoad { sector_id: 10, load_units: 100, player_count: 1, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 11, load_units: 100, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 12, load_units: 100, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 20, load_units: 120, player_count: 1, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 21, load_units: 110, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 22, load_units: 100, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 30, load_units: 50, player_count: 0, pinned_shard: NO_SHARD },
    ];
    let rep1 = topo.rebalance_by_load(&calm_loads);
    assert_eq!(rep1.active_shards, 4);
    // Sectors 20/21/22 stay co-located on one shard.
    assert_eq!(topo.owner_of(20), topo.owner_of(21));
    assert_eq!(topo.owner_of(21), topo.owner_of(22));
    assert!(!topo.is_cross_shard_gate(20, 21));

    // Sudden massive Xenon invasion erupts in sector 12 (load = 2000) while sector 10 is pinned on shard 0!
    let battle_loads = [
        SectorLoad { sector_id: 10, load_units: 400, player_count: 2, pinned_shard: 0 },
        SectorLoad { sector_id: 11, load_units: 200, player_count: 1, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 12, load_units: 2000, player_count: 4, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 20, load_units: 120, player_count: 1, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 21, load_units: 110, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 22, load_units: 100, player_count: 0, pinned_shard: NO_SHARD },
        SectorLoad { sector_id: 30, load_units: 50, player_count: 0, pinned_shard: NO_SHARD },
    ];
    let rep2 = topo.rebalance_by_load(&battle_loads);
    assert_eq!(topo.owner_of(10), 0, "pinned sector must stay on shard 0");
    assert!(rep2.migrations >= 1, "hot battle sector should migrate to a quieter shard");
    assert_ne!(topo.owner_of(12), topo.owner_of(10), "hot battle sector 12 moved off overloaded shard 0");
    assert!(rep2.max_shard_load <= 2050);
    assert_ne!(rep2.topology_digest, 0);
}

/// Verify `CrossShardEconomyDigest` wire round-trip and order-independent US/EU galaxy merge.
#[test]
fn sharding_cross_shard_economy_digest_wire_and_merge() {
    let mut us = CrossShardEconomyDigest::new(5000, 0);
    assert!(us.upsert_ware(WareShardDelta {
        ware_id: 42,
        net_supply: 15_000,
        median_price_tier: 90,
        faction_war_mask: 0b0011,
    }));
    assert!(us.upsert_ware(WareShardDelta {
        ware_id: 7,
        net_supply: -3_200,
        median_price_tier: 210,
        faction_war_mask: 0b0100,
    }));

    let mut eu = CrossShardEconomyDigest::new(5000, 1);
    assert!(eu.upsert_ware(WareShardDelta {
        ware_id: 7,
        net_supply: 5_000,
        median_price_tier: 150,
        faction_war_mask: 0b1000,
    }));
    assert!(eu.upsert_ware(WareShardDelta {
        ware_id: 42,
        net_supply: -4_000,
        median_price_tier: 170,
        faction_war_mask: 0b0101,
    }));

    // Encode/decode X4EC frames with CRC32 verification.
    let mut wire = [0u8; MAX_ECON_WIRE_LEN];
    let n_us = encode_economy_digest(&us, &mut wire).expect("encode us");
    let dec_us = decode_economy_digest(&wire[..n_us]).expect("decode us");
    assert_eq!(dec_us, us);
    assert_eq!(dec_us.as_slice()[0].ware_id, 7);
    assert_eq!(dec_us.as_slice()[1].ware_id, 42);

    let n_eu = encode_economy_digest(&eu, &mut wire).expect("encode eu");
    let dec_eu = decode_economy_digest(&wire[..n_eu]).expect("decode eu");
    assert_eq!(dec_eu, eu);

    // Merge in both [US, EU] and [EU, US] arrival orders -> bit-identical galaxy economy summary!
    let merged_a = GalaxyEconomySummary::merge(&[dec_us, dec_eu]);
    let merged_b = GalaxyEconomySummary::merge(&[dec_eu, dec_us]);
    assert_eq!(merged_a, merged_b);
    assert_eq!(merged_a.ware_count, 2);

    let w7 = merged_a.get(7).expect("ware 7");
    assert_eq!(w7.total_net_supply, 1_800);
    assert_eq!(w7.global_price_tier, 180);
    assert_eq!(w7.faction_war_mask, 0b1100);
    assert_eq!(w7.reporting_shards, 2);

    let w42 = merged_a.get(42).expect("ware 42");
    assert_eq!(w42.total_net_supply, 11_000);
    assert_eq!(w42.global_price_tier, 130);
    assert_eq!(w42.faction_war_mask, 0b0111);
    assert_eq!(w42.reporting_shards, 2);
}

/// Ring-Highway Loop stress test across 10 sectors and 2 shards: opposite-direction pass-by dwell hysteresis,
/// same-sector catch-up merge, `X4SA` puppet deltas, `X4GT`/`X4GA` 2PC handoffs, and live `satt_would_split`.
#[test]
fn ring_highway_loop_passby_hysteresis_catchup_and_gate_handoffs() {
    crate::with_runtime_lock(|| {
        assert!(restore());
        set_mode(MODE_OBSERVE);

        // Configure 10-sector ring highway split across 2 shards (Shard 0 = 1..=5, Shard 1 = 6..=10).
        let mut topo = ShardTopology::new(2);
        for sec in 1..=10u16 {
            let next = if sec == 10 { 1 } else { sec + 1 };
            assert!(topo.add_gate_link(sec, next, 100));
            assert!(topo.set_owner(sec, u8::from(sec > 5)));
        }
        let mut ledger_s0 = GateHandoffLedger::new(0, HANDOFF_TIMEOUT_TICKS);
        let mut ledger_s1 = GateHandoffLedger::new(1, HANDOFF_TIMEOUT_TICKS);

        let mut p1_sec = 1u32;
        let mut p2_sec = 5u32;
        let mut handoffs_done = 0u32;
        let mut wire_gt = [0u8; MAX_TRANSFER_WIRE_LEN];
        let mut wire_ga = [0u8; ACK_WIRE_LEN];
        let mut wire_sa = [0u8; MAX_FRAME_BYTES];

        // Phase A (ticks 1..=360): opposite-direction high-speed ring highway loop (1 sector jump every 30 ticks).
        // Brief opposite-direction pass-bys happen every 150 ticks; 120-tick split dwell prevents rapid thrashing.
        for tick in 1..=360u64 {
            let prev_p1 = p1_sec;
            let prev_p2 = p2_sec;
            if tick.is_multiple_of(30) {
                p1_sec = if p1_sec == 10 { 1 } else { p1_sec + 1 };
                p2_sec = if p2_sec == 1 { 10 } else { p2_sec - 1 };
            }

            // Execute 2PC X4GT -> X4GA handoff whenever either highway ship crosses between Shard 0 and Shard 1.
            for (old_s, new_s, rid, slot) in
                [(prev_p1, p1_sec, 10_001u64, 1u8), (prev_p2, p2_sec, 20_002u64, 2u8)]
            {
                if old_s != new_s && topo.is_cross_shard_gate(old_s as u16, new_s as u16) {
                    let src = topo.owner_of(old_s as u16);
                    let dst = topo.owner_of(new_s as u16);
                    let mut req = sample_carrier_transfer(rid, src, dst);
                    req.src_sector = old_s as u16;
                    req.dst_sector = new_s as u16;
                    req.owner_slot = slot;
                    req.child_count = 0;

                    let (src_l, dst_l) = if src == 0 {
                        (&mut ledger_s0, &mut ledger_s1)
                    } else {
                        (&mut ledger_s1, &mut ledger_s0)
                    };
                    let started = src_l.begin_transfer(tick, req).expect("begin ring handoff");
                    let n_gt = encode_transfer_frame(&started, &mut wire_gt).expect("encode X4GT");
                    let rx_gt = decode_transfer_frame(&wire_gt[..n_gt]).expect("decode X4GT");
                    let ack = dst_l.receive_transfer(tick, &rx_gt).expect("commit ring handoff");
                    let n_ga = encode_ack(ack, &mut wire_ga).expect("encode X4GA");
                    let rx_ga = decode_ack(&wire_ga[..n_ga]).expect("decode X4GA");
                    assert_eq!(
                        src_l.apply_ack(rx_ga).expect("finalize ring handoff"),
                        HandoffState::Finalized
                    );
                    handoffs_done += 1;
                }
            }

            update_player(1, p1_sec, (tick as f32) * 200.0, 0.0, 0.0, tick);
            update_player(2, p2_sec, (tick as f32) * -200.0, 0.0, 0.0, tick);
            let same = in_local_bubble(1, 2);
            if !same {
                let d = sample_delta(20_002, p2_sec, (tick as usize) & 7);
                let hdr = PuppetFrameHeader {
                    tick,
                    authority_slot: 2,
                    bubble_id: 2,
                    frame_flags: FRAME_FLAG_KEYFRAME,
                    entry_count: 1,
                };
                let n_sa = encode_puppet_frame(hdr, &[d], &mut wire_sa).expect("encode X4SA");
                let report = receive_puppet_frame(&wire_sa[..n_sa], 1).expect("receive X4SA");
                assert_eq!(report.inserted + report.updated, 1);
            }
        }

        // Verify cross-shard gate handoffs, non-zero split observation, and anti-flap dwell hysteresis.
        assert!(handoffs_done >= 4, "expected >=4 cross-shard highway gate handoffs, got {handoffs_done}");
        assert_eq!(ledger_s0.pending_count(), 0);
        assert_eq!(ledger_s1.pending_count(), 0);
        assert_eq!(ledger_s0.inbound_deduped() + ledger_s1.inbound_deduped(), 0);
        let splits_after_phase_a = would_split_count();
        assert!(splits_after_phase_a > 0, "expected observe mode to count remote viewpoints outside bubble");

        // Phase B (ticks 361..=450): switch to MODE_ACTIVE and have P2 catch up into P1's sector on the ring highway.
        set_mode(MODE_ACTIVE);
        for tick in 361..=450u64 {
            if tick.is_multiple_of(30) {
                p1_sec = if p1_sec == 10 { 1 } else { p1_sec + 1 };
            }
            p2_sec = p1_sec;
            update_player(1, p1_sec, 0.0, 0.0, 0.0, tick);
            update_player(2, p2_sec, 1_500.0, 0.0, 0.0, tick);
            assert!(in_local_bubble(1, 2), "same-sector catch-up must keep players in one merged bubble");
        }
        // Evicting merged sector clears stale distant proxies cleanly.
        let _ = evict_puppet_sector(p1_sec);
        assert_eq!(would_split_count(), splits_after_phase_a);

        // Verify `fields()` emits `satt_would_split` cleanly within the 256-byte row budget.
        let mut buf = [0u8; 256];
        let mut row = Row::begin(&mut buf);
        fields(&mut row);
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii");
        assert!(text.contains("satt_mode=2"), "row={text}");
        assert!(text.contains("satt_would_split="), "row={text}");
        assert!(text.contains("satt_bubbles=1"), "row={text}");

        assert!(restore());
        set_mode(MODE_OFF);
    });
}

/// Build a synthetic `soak3`-scale 120-sector / 1,481-station OOS galaxy workload for sharding tests.
fn soak3_galaxy_sectors() -> [OosSectorLoad; 120] {
    let mut sectors = [OosSectorLoad::EMPTY; 120];
    let mut total_stations = 0u32;
    for (idx, slot) in sectors.iter_mut().enumerate() {
        let sector_id = idx as u16;
        // 15 dense core industrial clusters (45..=59 stations), 45 mid trade sectors (10..=18 stations),
        // and 60 frontier/quiet sectors (0..=2 stations) summing to exact 1,481 stations.
        let stations = if idx < 15 {
            45 + (idx as u32)
        } else if idx < 60 {
            10 + ((idx - 15) as u32 % 9)
        } else {
            ((idx - 60) as u32) % 3
        };
        let ships = if idx < 15 {
            140 + (idx as u32) * 8
        } else if idx < 60 {
            40 + ((idx as u32) % 15) * 3
        } else {
            (idx as u32) % 4
        };
        let turrets = stations * 6 + ships;
        let active_combat = idx < 6 || idx == 20 || idx == 41;
        let has_player_assets = idx < 10;
        *slot = OosSectorLoad {
            sector_id,
            ship_count: ships,
            station_count: stations,
            turret_count: turrets,
            active_combat,
            has_player_assets,
        };
        total_stations += stations;
    }
    // Adjust sector 0 so total station count equals exact `soak3` baseline (1,481 stations).
    let diff = 1_481i32 - (total_stations as i32);
    sectors[0].station_count = (sectors[0].station_count as i32 + diff) as u32;
    sectors
}

/// Verify CPU-weighted LPT OOS sharding on a `soak3`-scale 120-sector / 1,481-station galaxy across
/// heterogeneous 4-player hardware (16-core desktop, 2 mid desktops, and 6-core laptop at 0 and 10 weight).
#[test]
fn oos_sharding_heterogeneous_4p_soak3_galaxy() {
    let sectors = soak3_galaxy_sectors();
    let total_stations: u32 = sectors.iter().map(|s| s.station_count).sum();
    assert_eq!(total_stations, 1_481);

    // Case A: 6-core laptop opts out of OOS ownership (`weight = 0`) -> owns 0 sectors!
    let peers_opt_out = [
        PeerCapacity::new(1, 16, 3_000),        // 16-core desktop (high headroom)
        PeerCapacity::new(2, 8, 6_500),         // Mid desktop A
        PeerCapacity::new(3, 8, 6_500),         // Mid desktop B
        PeerCapacity::with_weight(4, 0, false), // 6-core laptop / Steam Deck (client-only)
    ];
    let mut planner_a = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let plan_a = planner_a.plan(1, &peers_opt_out, &sectors);
    assert_eq!(plan_a.assigned_sector_count, 120);
    assert_eq!(plan_a.sector_count_for_slot(4), 0);
    assert_eq!(plan_a.load_for_slot(4), 0);
    let p1_share_a = plan_a.load_share_permille(1);
    let p2_share_a = plan_a.load_share_permille(2);
    let p3_share_a = plan_a.load_share_permille(3);
    // 16-core desktop (~131) vs two 8-core mids (~48 each) -> ~57.7% / ~21.1% / ~21.1%.
    assert!((550..=605).contains(&p1_share_a), "p1 share={p1_share_a}");
    assert!((195..=230).contains(&p2_share_a), "p2 share={p2_share_a}");
    assert!((195..=230).contains(&p3_share_a), "p3 share={p3_share_a}");
    assert_eq!(plan_a.owner_of(0), Some(1), "heaviest station cluster must land on fastest peer");

    // Case B: 6-core laptop contributes light weight (`10`) alongside explicit 45 / 23 / 22 desktops.
    let peers_light = [
        PeerCapacity::with_weight(1, 45, false),
        PeerCapacity::with_weight(2, 23, false),
        PeerCapacity::with_weight(3, 22, false),
        PeerCapacity::with_weight(4, 10, false),
    ];
    let mut planner_b = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let plan_b = planner_b.plan(1, &peers_light, &sectors);
    assert_eq!(plan_b.assigned_sector_count, 120);
    assert!((430..=470).contains(&plan_b.load_share_permille(1)));
    assert!((210..=250).contains(&plan_b.load_share_permille(2)));
    assert!((200..=240).contains(&plan_b.load_share_permille(3)));
    assert!((85..=115).contains(&plan_b.load_share_permille(4)));
    assert!(plan_b.load_for_slot(4) < plan_b.load_for_slot(2));
}

/// Verify dedicated EPYC server (`weight = 80`) + 2 clients (`weight = 10` each) and dynamic server bonus.
#[test]
fn oos_sharding_dedicated_epyc_server_plus_two_clients() {
    let sectors = soak3_galaxy_sectors();
    let peers = [
        PeerCapacity::with_weight(SERVER_SLOT, 80, true),
        PeerCapacity::with_weight(1, 10, false),
        PeerCapacity::with_weight(2, 10, false),
    ];
    let mut planner = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let plan = planner.plan(10, &peers, &sectors);
    assert_eq!(plan.assigned_sector_count, 120);
    let srv_share = plan.load_share_permille(SERVER_SLOT);
    let c1_share = plan.load_share_permille(1);
    let c2_share = plan.load_share_permille(2);
    assert!((785..=815).contains(&srv_share), "epyc share={srv_share}");
    assert!((85..=115).contains(&c1_share), "c1 share={c1_share}");
    assert!((85..=115).contains(&c2_share), "c2 share={c2_share}");

    // Dynamic `is_dedicated_server = true` applies the 1.5x zero-render bonus deterministically.
    let mut srv_dyn = PeerCapacity::new(SERVER_SLOT, 32, 2_000);
    srv_dyn.is_dedicated_server = true;
    let client_dyn = PeerCapacity::new(1, 8, 6_000);
    assert!(srv_dyn.compute_weight() > client_dyn.compute_weight() * 4);
}

/// Verify shuffled peer and sector input arrays produce bit-identical `plan_digest` and sector ownership.
#[test]
fn oos_sharding_permutation_invariance() {
    let sectors = soak3_galaxy_sectors();
    let mut reversed_sectors = sectors;
    reversed_sectors.reverse();

    let mut interleaved_sectors = [OosSectorLoad::EMPTY; 120];
    for i in 0..120usize {
        interleaved_sectors[i] = sectors[(i * 37 + 19) % 120];
    }

    let peers_a = [
        PeerCapacity::with_weight(1, 50, false),
        PeerCapacity::with_weight(2, 25, false),
        PeerCapacity::with_weight(3, 15, false),
        PeerCapacity::with_weight(4, 10, false),
    ];
    let peers_b = [peers_a[3], peers_a[1], peers_a[0], peers_a[2]];
    let peers_c = [peers_a[2], peers_a[3], peers_a[1], peers_a[0]];

    let mut pa = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let mut pb = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let mut pc = OosShardPlanner::new(OosShardConfig::DEFAULT);

    let res_a = pa.plan(100, &peers_a, &sectors);
    let res_b = pb.plan(100, &peers_b, &reversed_sectors);
    let res_c = pc.plan(100, &peers_c, &interleaved_sectors);

    assert_eq!(res_a.plan_digest, res_b.plan_digest);
    assert_eq!(res_a.plan_digest, res_c.plan_digest);
    assert_eq!(res_a.owner, res_b.owner);
    assert_eq!(res_a.owner, res_c.owner);
    assert_eq!(res_a.peer_loads, res_b.peer_loads);
    assert_eq!(res_a.peer_loads, res_c.peer_loads);
}

/// Verify anti-flap hysteresis: transient spikes migrate 0 sectors, sustained >20% overload for 30 s migrates
/// cleanly, and peer disconnect immediately redistributes orphaned sectors.
#[test]
fn oos_sharding_anti_flap_hysteresis_and_disconnect_failover() {
    let mut sectors = [OosSectorLoad::EMPTY; 12];
    for (i, s) in sectors.iter_mut().enumerate() {
        *s = OosSectorLoad {
            sector_id: i as u16,
            ship_count: 20,
            station_count: 10,
            turret_count: 20,
            active_combat: false,
            has_player_assets: false,
        };
    }
    let peers = [PeerCapacity::with_weight(1, 50, false), PeerCapacity::with_weight(2, 50, false)];
    let mut planner = OosShardPlanner::new(OosShardConfig::DEFAULT);
    let init = planner.plan(0, &peers, &sectors);
    assert_eq!(init.sector_count_for_slot(1), 6);
    assert_eq!(init.sector_count_for_slot(2), 6);
    assert_eq!(init.moves_slice().len(), 0);

    // Inject a massive transient Xenon battle spike on slot 1's sectors for 1,200 ticks (20 s < 30 s hold).
    let mut spiked = sectors;
    for s in &mut spiked {
        if init.owner_of(s.sector_id) == Some(1) {
            s.ship_count = 150;
            s.active_combat = true;
        }
    }
    for tick in [100u64, 600, 1_200, 1_899] {
        let p = planner.plan(tick, &peers, &spiked);
        assert_eq!(p.moves_slice().len(), 0, "must not flap before 1,800-tick hold expires at tick {tick}");
        assert_eq!(p.owner, init.owner);
    }

    // Spike clears before 30 s -> dwell timer resets cleanly!
    let calm = planner.plan(1_850, &peers, &sectors);
    assert_eq!(calm.moves_slice().len(), 0);

    // Now sustain >20% imbalance for >= 1,800 ticks (tick 2,000 -> 3,800) -> migrates cleanly!
    let start_imb = planner.plan(2_000, &peers, &spiked);
    assert_eq!(start_imb.moves_slice().len(), 0);
    let before_hold = planner.plan(3_799, &peers, &spiked);
    assert_eq!(before_hold.moves_slice().len(), 0);
    let rebalanced = planner.plan(3_800, &peers, &spiked);
    assert!(!rebalanced.moves_slice().is_empty(), "sustained 30 s overload must migrate sectors");
    for mv in rebalanced.moves_slice() {
        assert_eq!(mv.from_slot, 1);
        assert_eq!(mv.to_slot, 2);
    }
    assert!(rebalanced.load_for_slot(1) < start_imb.load_for_slot(1));
    assert!(planner.total_migrations() >= rebalanced.moves_slice().len() as u64);

    // Peer 2 disconnects -> its orphaned sectors redistribute immediately to Peer 1 with zero dwell wait!
    let remaining = [PeerCapacity::with_weight(1, 50, false)];
    let failover = planner.plan(3_801, &remaining, &spiked);
    assert_eq!(failover.sector_count_for_slot(1), 12);
    assert!(!failover.moves_slice().is_empty());
    for s in &spiked {
        assert_eq!(failover.owner_of(s.sector_id), Some(1));
    }
    assert_eq!(failover.owner_of(200), None);
    assert_eq!(failover.owner[200], NO_OOS_OWNER);
}

/// Verify `OosStridePolicy` ticks player/combat/heavy sectors every step (`stride = 1`) and staggers
/// empty (`4x`) and quiet (`2x`) player-free sectors evenly across ticks with zero load spikes.
#[test]
fn oos_stride_policy_player_safety_and_even_stagger() {
    let policy = OosStridePolicy::DEFAULT;

    let player_sec = OosSectorLoad { sector_id: 3, ..OosSectorLoad::EMPTY };
    let combat_sec = OosSectorLoad { sector_id: 5, active_combat: true, ..OosSectorLoad::EMPTY };
    let heavy_sec = OosSectorLoad { sector_id: 7, station_count: 5, ..OosSectorLoad::EMPTY };
    let quiet_sec = OosSectorLoad { sector_id: 11, ship_count: 3, ..OosSectorLoad::EMPTY };
    let empty_sec = OosSectorLoad { sector_id: 12, ..OosSectorLoad::EMPTY };

    assert_eq!(policy.stride_for_sector(player_sec, true), STRIDE_EVERY_TICK);
    assert_eq!(policy.stride_for_sector(combat_sec, false), STRIDE_EVERY_TICK);
    assert_eq!(policy.stride_for_sector(heavy_sec, false), STRIDE_EVERY_TICK);
    assert_eq!(policy.stride_for_sector(quiet_sec, false), STRIDE_QUIET_2X);
    assert_eq!(policy.stride_for_sector(empty_sec, false), STRIDE_EMPTY_4X);

    // Player-occupied and combat sectors MUST tick on every single step.
    for tick in 0..64u64 {
        assert!(should_tick_oos_sector(tick, 3, player_sec, true));
        assert!(should_tick_oos_sector(tick, 5, combat_sec, false));
        assert!(should_tick_oos_sector(tick, 7, heavy_sec, false));
    }

    // 40 empty sectors (stride = 4) must distribute EXACTLY 10 per tick across every tick (zero spike!).
    for tick in 0..16u64 {
        let mut active_this_tick = 0u32;
        for sid in 0..40u16 {
            let s = OosSectorLoad { sector_id: sid, ..OosSectorLoad::EMPTY };
            if should_tick_oos_sector(tick, sid, s, false) {
                active_this_tick += 1;
            }
        }
        assert_eq!(active_this_tick, 10, "empty OOS sectors must stagger evenly at tick {tick}");
    }

    // 20 quiet sectors (stride = 2) must distribute EXACTLY 10 per tick across every tick.
    for tick in 0..16u64 {
        let mut active_this_tick = 0u32;
        for sid in 0..20u16 {
            let s = OosSectorLoad { sector_id: sid, ..OosSectorLoad::EMPTY };
            let q = OosSectorLoad { ship_count: 3, ..s };
            if should_tick_oos_sector(tick, sid, q, false) {
                active_this_tick += 1;
            }
        }
        assert_eq!(active_this_tick, 10, "quiet OOS sectors must stagger evenly at tick {tick}");
    }
}

/// Verify `X4MP_OOS_STRIDE` flattens an 800-ship thundering-herd OOS AI wake burst by 8x deterministically
/// while never delaying High-Attention (`attention >= 5`) wakes or mutating Mode 0/1 behavior.
#[test]
fn oos_stride_flattens_thundering_herd_wakes_and_respects_modes() {
    use super::oos_stride;

    crate::with_runtime_lock(|| {
        assert!(restore()); // no list of players yet
        assert_eq!(oos_stride::parse_mode(0, 0), oos_stride::OOS_MODE_ACTIVE);
        assert_eq!(oos_stride::parse_mode(1, b'0'), oos_stride::OOS_MODE_OFF);
        assert_eq!(oos_stride::parse_mode(1, b'1'), oos_stride::OOS_MODE_OBSERVE);
        assert_eq!(oos_stride::parse_mode(1, b'2'), oos_stride::OOS_MODE_ACTIVE);
        assert_eq!(oos_stride::parse_mode(1, b'9'), oos_stride::OOS_MODE_OFF);

        let dt = 1.0 / 60.0;
        let burst_time = 90.0f64; // tick 5400 simultaneous OOS wake burst

        // Mode 0 (default OFF): zero mutation, zero telemetry.
        oos_stride::set_mode(oos_stride::OOS_MODE_OFF);
        assert_eq!(oos_stride::stagger_wake(burst_time, dt, 10, 1001, 1).to_bits(), burst_time.to_bits());
        assert!(oos_stride::should_tick_sector(1, 10, 1));
        assert_eq!(oos_stride::counters(), (0, 0, 0, 0));

        // Mode 1 (observe): counts would-stagger & would-skip without mutating wake time or skipping sectors.
        oos_stride::set_mode(oos_stride::OOS_MODE_OBSERVE);
        for i in 0..80u64 {
            let out = oos_stride::stagger_wake(burst_time, dt, 100 + (i % 10), 10_000 + i, 2);
            assert_eq!(out.to_bits(), burst_time.to_bits());
            assert!(oos_stride::should_tick_sector(5400, 100 + i, 2));
        }
        let (w_seen, w_stag, s_seen, s_skip) = oos_stride::counters();
        assert_eq!(w_seen, 80);
        assert!(w_stag >= 60, "expected most OOS wakes to show stagger eligibility, got {w_stag}");
        assert_eq!(s_seen, 80);
        assert_eq!(s_skip, 60); // 3/4 of 80 empty OOS sectors would skip at 4x stride

        // Mode 2 (active): 800 simultaneous far-OOS AI wakes flatten evenly across 16 ticks (~50/tick vs 800)!
        assert!(oos_stride::restore());
        oos_stride::set_mode(oos_stride::OOS_MODE_ACTIVE);
        assert_eq!(oos_stride::OOS_WAKE_WINDOW, 16);
        let mut buckets = [0u32; 16];
        for i in 0..800u64 {
            let sec = 100 + (i / 10);
            let rid = 20_000 + i;
            let shifted_a = oos_stride::stagger_wake(burst_time, dt, sec, rid, 2);
            let shifted_b = oos_stride::compute_staggered_wake(burst_time, dt, sec, rid);
            assert_eq!(shifted_a.to_bits(), shifted_b.to_bits(), "must be bit-exact across clients");
            assert!(shifted_a >= burst_time, "must never wake earlier than original deadline");
            let delta = ((shifted_a - burst_time) / dt + 0.5) as usize;
            assert!(delta < 16);
            buckets[delta] += 1;
        }
        let peak = *buckets.iter().max().expect("buckets");
        assert!(peak <= 70, "800-ship wake spike should flatten ~16x (~50/tick), got peak={peak}");

        // Before the first list of players X4's level (>= 5) still keeps the player's sector at every step.
        for att in [5, 6, 8, 10] {
            let hi = oos_stride::stagger_wake(burst_time, dt, 101, 9999, att);
            assert_eq!(hi.to_bits(), burst_time.to_bits());
            for tick in 0..8u64 {
                assert!(oos_stride::should_tick_sector(tick, 101, att));
            }
        }

        // Verify `oos_*` status row fits cleanly in 192 bytes.
        let mut buf = [0u8; 192];
        let mut row = Row::begin(&mut buf);
        oos_stride::fields(&mut row);
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii");
        assert!(text.contains("oos_mode=2"), "row={text}");
        assert!(text.contains("oos_w_seen=800"), "row={text}");

        assert!(oos_stride::restore());
        oos_stride::set_mode(oos_stride::OOS_MODE_OFF);
    });
}

/// Two players far apart, Dynamic Sector Loading on: X4's attention is raised around the own player only, so the PCs
/// see other levels in the sectors next to a player. Both must still move the same sectors in the same steps and
/// put every script wake at the same time, and both players' sectors move in every step on both.
#[test]
fn far_sectors_keep_one_pace_whatever_the_local_attention() {
    use super::{oos_shard_live, oos_stride};

    /// Sectors of the world; players sit in the first and the last.
    const SECTORS: u64 = 152;
    /// First sector's key.
    const FIRST: u64 = 5_000;
    /// Steps played.
    const STEPS: u64 = 16;
    /// A sector's or script's place in one PC's list, for every step.
    const PLACES: usize = (SECTORS * STEPS) as usize;

    crate::with_runtime_lock(|| {
        let step = 1.0 / 60.0;
        // The level this PC's X4 holds: 5 in the own sector, 3 or 4 beside it, 1 or 2 elsewhere.
        let run = |own: u64| -> ([bool; PLACES], [u64; PLACES]) {
            assert!(restore());
            oos_stride::set_mode(oos_stride::OOS_MODE_ACTIVE);
            oos_shard_live::set_mode(oos_shard_live::SHARD_MODE_OFF);
            let level = |i: u64| match i.abs_diff(own) {
                0 => 5,
                1 => 4,
                2 | 3 => 3,
                _ => 1 + (i % 2) as i32,
            };
            let (mut moved, mut wakes) = ([false; PLACES], [0u64; PLACES]);
            for n in 0..STEPS {
                let tick = 100 + n;
                for (slot, sector) in [(1, 0), (2, SECTORS - 1)] {
                    let id = oos_shard_live::fold_sector_id_u32(FIRST + sector);
                    update_player(slot, id, 0.0, 0.0, 0.0, tick);
                }
                for i in 0..SECTORS {
                    let (key, at) = (FIRST + i, (n * SECTORS + i) as usize);
                    moved[at] = oos_stride::should_tick_sector(tick, key, level(i));
                    let due = tick as f64 * step;
                    wakes[at] = oos_stride::stagger_wake(due, step, key, 70_000 + i, level(i)).to_bits();
                }
            }
            assert!(restore());
            oos_stride::set_mode(oos_stride::OOS_MODE_OFF);
            (moved, wakes)
        };
        let (moved, wakes) = run(0);
        let (moved_two, wakes_two) = run(SECTORS - 1);
        assert_eq!(moved, moved_two, "both PCs move the same sectors in every step");
        assert_eq!(wakes, wakes_two, "both PCs wake every script at the same time");
        for of_step in moved.chunks(SECTORS as usize) {
            assert!(of_step[0] && of_step[SECTORS as usize - 1], "a player's sector moves in every step");
        }
        assert!(moved.iter().any(|&m| !m), "far sectors do skip steps");
    });
}

/// Verify `X4MP_CPU_WEIGHTS` parsing, two-PC LAN shard-digest parity (16:12 weight split),
/// Mode 1 observe vs Mode 2 lockstep-safe `1x`/`2x`/`4x`/`8x` cadence, and player-sector HA protection.
#[test]
fn oos_shard_live_lan_parity_and_lockstep_safe_cadence() {
    use super::oos_shard_live::{
        self, SHARD_MODE_ACTIVE, SHARD_MODE_OBSERVE, SHARD_MODE_OFF, parse_cpu_weights,
    };
    use super::oos_stride;

    crate::with_runtime_lock(|| {
        let mut parsed = [PeerCapacity::EMPTY; MAX_OOS_PEERS];
        assert_eq!(parse_cpu_weights(b"16,12", &mut parsed), 2);
        assert_eq!((parsed[0].slot_id, parsed[0].compute_weight()), (1, 16));
        assert_eq!((parsed[1].slot_id, parsed[1].compute_weight()), (2, 12));

        let n = parse_cpu_weights(b"3:10, 1:80D; 2:0", &mut parsed);
        assert_eq!(n, 3);
        assert_eq!(
            (parsed[0].slot_id, parsed[0].compute_weight(), parsed[0].is_dedicated_server),
            (1, 80, true)
        );
        assert_eq!((parsed[1].slot_id, parsed[1].compute_weight(), parsed[1].opt_out_oos), (2, 0, true));
        assert_eq!((parsed[2].slot_id, parsed[2].compute_weight()), (3, 10));

        // Simulate Peer 1 (slot 1, weight 12) and Peer 2 (slot 2, weight 16) in opposite arrival order.
        let lan_peers = [PeerCapacity::with_weight(1, 12, false), PeerCapacity::with_weight(2, 16, false)];
        let run_pc = |local_slot: u8, reverse: bool, mode_val: u8| -> (OosShardTelemetry, [bool; 64]) {
            assert!(restore());
            oos_stride::set_mode(oos_stride::OOS_MODE_OFF);
            oos_shard_live::set_mode(mode_val);
            oos_shard_live::configure_peers(local_slot, &lan_peers);
            set_mode(MODE_OBSERVE);
            update_player(1, oos_shard_live::fold_sector_id_u32(1000), 0.0, 0.0, 0.0, 60);

            // Seed deterministic wakes for sectors 1001..1020 (busy), 1021..1040 (quiet), 1041..1063 (deep-idle).
            for i in 1..=20u64 {
                for _ in 0..10 {
                    let _ = oos_stride::stagger_wake(10.0, 1.0 / 60.0, 1000 + i, 50_000 + i, 2);
                }
            }
            for i in 21..=40u64 {
                let _ = oos_stride::stagger_wake(10.0, 1.0 / 60.0, 1000 + i, 60_000 + i, 2);
            }

            // Replan at tick 60, then inspect verdicts at tick 61 across all 64 sectors.
            let mut verdicts = [false; 64];
            for tick in [60u64, 61] {
                for step in 0..64usize {
                    let idx = if reverse { 63 - step } else { step };
                    let rid = 1000 + idx as u64;
                    let att = if idx == 0 {
                        6
                    } else if idx <= 10 {
                        3
                    } else {
                        2
                    };
                    let run = oos_stride::should_tick_sector(tick, rid, att);
                    if tick == 61 {
                        verdicts[idx] = run;
                    }
                }
            }
            let snap = oos_shard_live::snapshot();
            assert!(restore());
            set_mode(MODE_OFF);
            oos_shard_live::set_mode(SHARD_MODE_OFF);
            (snap, verdicts)
        };

        // Mode 1 (observe): identical digest, complementary own/remote counts, 0 skips.
        let (obs1, obs_v1) = run_pc(1, false, SHARD_MODE_OBSERVE);
        let (obs2, obs_v2) = run_pc(2, true, SHARD_MODE_OBSERVE);
        assert_eq!(obs1.plan_digest, obs2.plan_digest);
        assert_ne!(obs1.plan_digest, 0);
        assert!(obs_v1.iter().all(|&v| v));
        assert!(obs_v2.iter().all(|&v| v));
        assert_eq!(obs1.shard_ha, 2);
        assert_eq!(obs2.shard_ha, 2);
        assert_eq!(obs1.shard_own + obs1.shard_remote, 126);
        assert_eq!(obs1.shard_own, obs2.shard_remote);
        assert_eq!(obs1.shard_remote, obs2.shard_own);
        assert!(
            obs1.offload_permille > 500 && obs1.offload_permille < 650,
            "pc1 offload={}",
            obs1.offload_permille
        );
        assert!(
            obs2.offload_permille > 350 && obs2.offload_permille < 500,
            "pc2 offload={}",
            obs2.offload_permille
        );

        // Mode 2 (active): 100% bit-identical tick verdicts on BOTH PCs (= 0 desyncs!) + HA sector always ticks.
        let (act1, act_v1) = run_pc(1, false, SHARD_MODE_ACTIVE);
        let (act2, act_v2) = run_pc(2, true, SHARD_MODE_ACTIVE);
        assert_eq!(act1.plan_digest, act2.plan_digest);
        assert_eq!(act_v1, act_v2, "Mode 2 verdicts MUST be bit-identical across all PCs");
        assert!(act_v1[0], "High-Attention player sector MUST never skip");
        assert!(act1.deep_idle_skips > 0, "deep-idle zero-wake OOS sectors must engage 8x stride");

        // Unmapped portable keys (0 / KEY_NONE) MUST fail closed (never stagger, never skip).
        oos_shard_live::set_mode(SHARD_MODE_ACTIVE);
        oos_stride::set_mode(oos_stride::OOS_MODE_ACTIVE);
        assert_eq!(oos_stride::stagger_wake(10.0, 1.0 / 60.0, 0, 50_001, 2).to_bits(), 10.0f64.to_bits());
        assert_eq!(oos_stride::stagger_wake(10.0, 1.0 / 60.0, 1001, 0, 2).to_bits(), 10.0f64.to_bits());
        for tick in 0..8u64 {
            assert!(oos_stride::should_tick_sector(tick, 0, 2));
        }

        // Player-sector guard MUST protect every player sector even when X4MP_SPLIT_ATTENTION=0!
        set_mode(MODE_OFF);
        let player_sec_key = 0xCAFE_BABEu64;
        update_player(1, oos_shard_live::fold_sector_id_u32(player_sec_key), 0.0, 0.0, 0.0, 70);
        for tick in 70..78u64 {
            assert!(oos_stride::should_tick_sector(tick, player_sec_key, 2));
        }
        assert_eq!(
            oos_stride::stagger_wake(10.0, 1.0 / 60.0, player_sec_key, 77_777, 2).to_bits(),
            10.0f64.to_bits()
        );
        oos_stride::set_mode(oos_stride::OOS_MODE_OFF);

        // Status row formatting fits comfortably in 192 B and emits 0 B when off.
        oos_shard_live::set_mode(SHARD_MODE_ACTIVE);
        let mut buf = [0u8; 192];
        let mut row = Row::begin(&mut buf);
        oos_stride::fields(&mut row);
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("ascii");
        assert!(text.contains("oos_sh_mode=2"), "row={text}");
        assert!(text.contains("oos_sh_dig="), "row={text}");
        oos_shard_live::set_mode(SHARD_MODE_OFF);
        assert!(restore());
    });
}
