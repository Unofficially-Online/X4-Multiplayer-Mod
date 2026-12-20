//! Pure `core` unit tests for Phase 6c (`perf/merkle_resync`).
//! Exercises O(dirty) sector pinpointing, zero-pause future-tick apply, wake repair, and fail-closed paths.

use super::*;
use x4::lockstep;

/// Minimal simulated entity + AI script wake state used to verify bit-exact convergence.
#[derive(Clone, Copy, PartialEq)]
struct SimEntity {
    /// Canonical entity motion/health/order state.
    entity: EntityPatch,
    /// Associated AI script wake-timer state.
    wake: WakePatch,
}

impl SimEntity {
    /// Construct a deterministic test entity in `sector_id` with runtime ID `rid`.
    const fn new(rid: u64, sector_id: u16, x: f64, vx: f32, wake_tick: u64) -> Self {
        Self {
            entity: EntityPatch {
                rid,
                sector_id,
                flags: 1,
                pos: [x, 10.0, -5.0],
                vel: [vx, 0.0, 0.0],
                hull: 1000.0,
                shield: 500.0,
                order_tag: 7,
            },
            wake: WakePatch { owner_rid: rid, script_id: 42, pc: 12, wake_tick },
        }
    }

    /// Advance this entity deterministically by one 60 Hz simulation step.
    fn step(&mut self, tick: u64) {
        self.entity.pos[0] += f64::from(self.entity.vel[0]);
        if tick == self.wake.wake_tick {
            self.wake.pc = self.wake.pc.wrapping_add(1);
            self.wake.wake_tick = tick.wrapping_add(30);
            self.entity.order_tag = self.entity.order_tag.wrapping_add(1);
        }
    }

    /// Compute the combined canonical hash of entity state plus AI script wake state.
    fn combined_hash(&self) -> u64 {
        lockstep::mix(self.entity.digest() ^ self.wake.digest())
    }
}

/// Deterministic test object hash for `(sector, slot)` used to populate 256-sector Merkle trees.
const fn synthetic_object_hash(sector: usize, slot: usize, salt: u64) -> u64 {
    lockstep::mix(((sector as u64) << 16) ^ (slot as u64) ^ salt)
}

/// Apply one `DiffKind` record into a slice of `SimEntity` objects matching by `rid`.
fn apply_to_sim(world: &mut [SimEntity], record: &DiffKind) {
    match *record {
        DiffKind::Entity(patch) => {
            for item in world.iter_mut() {
                if item.entity.rid == patch.rid {
                    item.entity = patch;
                    break;
                }
            }
        }
        DiffKind::ScriptWake(wake) => {
            for item in world.iter_mut() {
                if item.wake.owner_rid == wake.owner_rid {
                    item.wake = wake;
                    break;
                }
            }
        }
        DiffKind::RemoveClientOnly(_) | DiffKind::StructuralUnrepairable(_) => {}
    }
}

/// Mutating 1 object in sector 137 of 256 pinpoints `[137]` while clean sectors stay untouched.
#[test]
fn merkle_pinpoints_single_object_in_256_sectors() {
    let mut host = SectorMerkle::<MAX_SECTORS>::new();
    let mut client = SectorMerkle::<MAX_SECTORS>::new();

    for sector in 0..MAX_SECTORS {
        let hashes = [
            synthetic_object_hash(sector, 0, 11),
            synthetic_object_hash(sector, 1, 11),
            synthetic_object_hash(sector, 2, 11),
            synthetic_object_hash(sector, 3, 11),
        ];
        host.update_sector(sector, &hashes);
        client.update_sector(sector, &hashes);
    }

    assert_eq!(host.root_hash(), client.root_hash());
    assert_eq!(client.rehash_count(), MAX_SECTORS as u64);

    // Mutate exactly one object in sector 137 on the client; mark only sector 137 dirty.
    let target = 137usize;
    client.mark_dirty(target);
    assert_eq!(client.dirty_count(), 1);
    assert!(client.is_dirty(target));

    let mutated = [
        synthetic_object_hash(target, 0, 11),
        synthetic_object_hash(target, 1, 999),
        synthetic_object_hash(target, 2, 11),
        synthetic_object_hash(target, 3, 11),
    ];

    // Incremental O(dirty) pass skips all 255 clean sectors and rehashes only sector 137.
    let mut rehashed_now = 0usize;
    for sector in 0..MAX_SECTORS {
        let hashes = if sector == target {
            mutated
        } else {
            [
                synthetic_object_hash(sector, 0, 11),
                synthetic_object_hash(sector, 1, 11),
                synthetic_object_hash(sector, 2, 11),
                synthetic_object_hash(sector, 3, 11),
            ]
        };
        if client.update_if_dirty(sector, &hashes) {
            rehashed_now += 1;
        }
    }

    assert_eq!(rehashed_now, 1);
    assert_eq!(client.rehash_count(), (MAX_SECTORS + 1) as u64);
    assert_eq!(client.dirty_count(), 0);
    assert_ne!(host.root_hash(), client.root_hash());

    let mut diff = [0u16; 16];
    let n = SectorMerkle::find_diverging_sectors(&host, client.sector_digests(), &mut diff);
    assert_eq!(n, 1);
    assert_eq!(&diff[..n], &[137]);
}

/// Async streaming over 12 uninterrupted ticks applies at `apply_tick` with zero wait steps.
#[test]
fn async_future_tick_converges_with_zero_wait_steps() {
    let sector = 42usize;
    let mut host_world = [
        SimEntity::new(1001, sector as u16, 100.0, 2.0, 140),
        SimEntity::new(1002, sector as u16, 250.0, -1.5, 145),
    ];
    let mut client_world = host_world;

    // Introduce both positional drift and an AI script wake-timer drift on entity 1002.
    client_world[1].entity.pos[0] += 0.25;
    client_world[1].wake.wake_tick = 149;

    let mut host_tree = SectorMerkle::<MAX_SECTORS>::new();
    let mut client_tree = SectorMerkle::<MAX_SECTORS>::new();
    host_tree.update_sector(sector, &[host_world[0].combined_hash(), host_world[1].combined_hash()]);
    client_tree.update_sector(sector, &[client_world[0].combined_hash(), client_world[1].combined_hash()]);
    assert_ne!(host_tree.root_hash(), client_tree.root_hash());

    let mut diff_sectors = [0u16; 8];
    let n_diff =
        SectorMerkle::find_diverging_sectors(&host_tree, client_tree.sector_digests(), &mut diff_sectors);
    assert_eq!(n_diff, 1);
    assert_eq!(diff_sectors[0], sector as u16);

    let mut session = ResyncSession::new();
    let client_slot = 1u8;
    let client_mask = 1u32 << client_slot;
    let state = session.on_sector_mismatch(100, client_mask, n_diff as u16, 4, false);
    assert_eq!(
        state,
        SessionState::Streaming {
            round: 1,
            detected_tick: 100,
            sector_count: 1,
            chunks_total: 4,
            chunks_acked_mask: 0,
        }
    );

    // Stream diff chunks over 12 uninterrupted 60 Hz ticks (zero simulation pause).
    for tick in 101u64..=112u64 {
        for e in &mut host_world {
            e.step(tick);
        }
        for e in &mut client_world {
            e.step(tick);
        }
        assert_eq!(session.step_at(tick, false), ApplyAction::None);
    }
    assert_eq!(session.wait_steps(), 0);
    assert_eq!(session.streamed_steps(), 12);

    // Client finishes receiving all 4 chunks at tick 112 and ACKs with a 3-tick apply lead.
    let sched = session.on_client_ack(client_slot, 112, 3);
    assert_eq!(sched, SessionState::Scheduled { round: 1, apply_tick: 115 });
    let apply_tick = session.apply_tick().expect("scheduled apply_tick");

    // Step through ticks 113..=115 without pausing; apply diff atomically on tick 115.
    let mut applied_now = false;
    for tick in 113u64..=apply_tick {
        for e in &mut host_world {
            e.step(tick);
        }
        for e in &mut client_world {
            e.step(tick);
        }
        if tick == apply_tick {
            let mut batch = DiffBatch::<16>::new();
            // Push intentionally out of canonical order to prove `apply_in_place` sorts first.
            assert!(batch.push(DiffKind::ScriptWake(host_world[1].wake)));
            assert!(batch.push(DiffKind::Entity(host_world[1].entity)));
            let report = batch.apply_in_place(|rec| apply_to_sim(&mut client_world, rec));
            assert!(!report.aborted_unrepairable);
            assert_eq!(report.entities_applied, 1);
            assert_eq!(report.wakes_applied, 1);

            host_tree.update_sector(sector, &[host_world[0].combined_hash(), host_world[1].combined_hash()]);
            client_tree
                .update_sector(sector, &[client_world[0].combined_hash(), client_world[1].combined_hash()]);
            let roots_equal = host_tree.root_hash() == client_tree.root_hash();
            assert!(roots_equal);
            assert_eq!(session.step_at(tick, roots_equal), ApplyAction::ApplyNow);
            applied_now = true;
        } else {
            assert_eq!(session.step_at(tick, false), ApplyAction::None);
        }
    }

    assert!(applied_now);
    assert_eq!(session.wait_steps(), 0);
    assert_eq!(session.state(), SessionState::Converged { rounds_used: 1, applied_tick: 115 });
    assert_eq!(host_world[1].wake, client_world[1].wake);
    assert_eq!(host_tree.root_hash(), client_tree.root_hash());
}

/// Tests 2-round micro-convergence on mid-flight drift and fail-closed fallback on structural/round>2.
#[test]
fn two_round_micro_convergence_and_structural_fallback() {
    // Part 1: Round 1 leaves mid-flight drift -> triggers round 2 -> converges on round 2.
    let mut session = ResyncSession::new();
    let mask = 0b0110u32; // clients 1 and 2
    assert_eq!(
        session.on_sector_mismatch(200, mask, 2, 3, false),
        SessionState::Streaming {
            round: 1,
            detected_tick: 200,
            sector_count: 2,
            chunks_total: 3,
            chunks_acked_mask: 0,
        }
    );
    // Partial ACK from client 1 keeps state Streaming.
    assert_eq!(
        session.on_client_ack(1, 204, 2),
        SessionState::Streaming {
            round: 1,
            detected_tick: 200,
            sector_count: 2,
            chunks_total: 3,
            chunks_acked_mask: 0b0010,
        }
    );
    // Second client ACK schedules round 1 apply at tick 207.
    assert_eq!(session.on_client_ack(2, 205, 2), SessionState::Scheduled { round: 1, apply_tick: 207 });
    assert_eq!(session.step_at(206, false), ApplyAction::None);
    // Mid-flight drift keeps post_apply_root_equal == false -> round-2 micro-convergence starts.
    assert_eq!(session.step_at(207, false), ApplyAction::ApplyNow);
    assert_eq!(
        session.state(),
        SessionState::Streaming {
            round: 2,
            detected_tick: 207,
            sector_count: 2,
            chunks_total: 3,
            chunks_acked_mask: 0,
        }
    );
    assert_eq!(
        session.on_client_ack(1, 209, 2),
        SessionState::Streaming {
            round: 2,
            detected_tick: 207,
            sector_count: 2,
            chunks_total: 3,
            chunks_acked_mask: 0b0010,
        }
    );
    assert_eq!(session.on_client_ack(2, 210, 2), SessionState::Scheduled { round: 2, apply_tick: 212 });
    assert_eq!(session.step_at(212, true), ApplyAction::ApplyNow);
    assert_eq!(session.state(), SessionState::Converged { rounds_used: 2, applied_tick: 212 });

    // Part 2: Still diverged after round 2 -> fail-closed NeedsFullResync (REASON_MAX_ROUNDS).
    let mut exhausted = ResyncSession::new();
    exhausted.on_sector_mismatch(300, 0b0010, 1, 1, false);
    exhausted.on_client_ack(1, 301, 1);
    assert_eq!(exhausted.step_at(302, false), ApplyAction::ApplyNow);
    assert!(matches!(exhausted.state(), SessionState::Streaming { round: 2, .. }));
    exhausted.on_client_ack(1, 303, 1);
    assert_eq!(exhausted.step_at(304, false), ApplyAction::ApplyNow);
    assert_eq!(exhausted.state(), SessionState::NeedsFullResync { reason: REASON_MAX_ROUNDS });
    assert_eq!(exhausted.step_at(305, false), ApplyAction::FallbackFullResync);

    // Part 3: StructuralUnrepairable aborts DiffBatch apply and fails closed immediately.
    let mut batch = DiffBatch::<8>::new();
    assert!(batch.push(DiffKind::Entity(EntityPatch::EMPTY)));
    assert!(batch.push(DiffKind::StructuralUnrepairable(7777)));
    assert!(batch.has_unrepairable());
    assert_eq!(batch.unrepairable_count(), 1);
    let mut visited = 0u32;
    let report = batch.apply_in_place(|_| visited += 1);
    assert!(report.aborted_unrepairable);
    assert_eq!(visited, 0);

    let mut structural = ResyncSession::new();
    assert_eq!(
        structural.on_sector_mismatch(400, 0b0010, 1, 1, batch.has_unrepairable()),
        SessionState::NeedsFullResync { reason: REASON_UNREPAIRABLE }
    );
    assert!(structural.needs_full_resync());
}

/// Iterative heap sort canonically orders mixed diff records by `(rid, kind_rank)`.
#[test]
fn diff_batch_canonical_sort_order() {
    let mut batch = DiffBatch::<8>::new();
    assert!(batch.push(DiffKind::RemoveClientOnly(50)));
    assert!(batch.push(DiffKind::ScriptWake(WakePatch {
        owner_rid: 10,
        script_id: 2,
        pc: 4,
        wake_tick: 99,
    })));
    assert!(batch.push(DiffKind::Entity(EntityPatch { rid: 10, ..EntityPatch::EMPTY })));
    assert!(batch.push(DiffKind::RemoveClientOnly(10)));
    assert!(batch.push(DiffKind::Entity(EntityPatch { rid: 5, ..EntityPatch::EMPTY })));

    batch.sort_canonical();
    let keys: [(u64, u8); 5] = [
        (batch.as_slice()[0].rid(), batch.as_slice()[0].kind_rank()),
        (batch.as_slice()[1].rid(), batch.as_slice()[1].kind_rank()),
        (batch.as_slice()[2].rid(), batch.as_slice()[2].kind_rank()),
        (batch.as_slice()[3].rid(), batch.as_slice()[3].kind_rank()),
        (batch.as_slice()[4].rid(), batch.as_slice()[4].kind_rank()),
    ];
    assert_eq!(keys, [(5, 0), (10, 0), (10, 1), (10, 2), (50, 2)]);
}

/// Switch parsing defaults off, accepts 1/2, and status row formatting emits all `mrk_*` fields.
#[test]
fn switch_parsing_and_telemetry_fields() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_OBSERVE);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);

    reset_stats();
    set_mode(MODE_ACTIVE);
    record_check(0);
    record_check(2);
    record_apply(ApplyReport {
        entities_applied: 3,
        wakes_applied: 1,
        removals_applied: 0,
        aborted_unrepairable: false,
    });
    record_outcome(SessionState::Converged { rounds_used: 1, applied_tick: 115 });
    record_outcome(SessionState::NeedsFullResync { reason: REASON_UNREPAIRABLE });

    let mut buf = [0u8; 256];
    let mut row = x4::Row::begin(&mut buf);
    fields(&mut row);
    let len = row.finish();
    let text = core::str::from_utf8(&buf[..len]).expect("ascii row");
    assert_eq!(
        text,
        "mrk_mode=2 mrk_checks=2 mrk_mismatches=1 mrk_sectors_diff=2 mrk_patches_applied=4 mrk_wakes_applied=1 mrk_converged=1 mrk_fallbacks=1"
    );
    assert!(restore());
    assert_eq!(mode_cached(), MODE_OFF);
}

/// Apply one `CanonicalPatch` record into a slice of `SimEntity` objects matching by `rid`.
fn apply_canonical_to_sim(world: &mut [SimEntity], record: &CanonicalPatch) {
    match *record {
        CanonicalPatch::Entity(patch) => {
            for item in world.iter_mut() {
                if item.entity.rid == patch.rid {
                    item.entity = patch;
                    break;
                }
            }
        }
        CanonicalPatch::Wake { patch, .. } => {
            for item in world.iter_mut() {
                if item.wake.owner_rid == patch.owner_rid {
                    item.wake = patch;
                    break;
                }
            }
        }
    }
}

/// Recompute sector Merkle digests for `sectors` from `world` (sorted by `rid` inside each sector).
fn sync_sectors_into_tree(world: &[SimEntity], sectors: &[usize], tree: &mut SectorMerkle<MAX_SECTORS>) {
    for &sec in sectors {
        let mut hashes = [0u64; 8];
        let mut count = 0usize;
        for item in world {
            if usize::from(item.entity.sector_id) == sec {
                hashes[count] = item.combined_hash();
                count += 1;
            }
        }
        tree.update_sector(sec, &hashes[..count]);
    }
}

/// Round-trips all 5 framed wire message types and rejects corrupt magic, version, or CRC32.
#[test]
fn wire_encode_decode_roundtrip_and_integrity() {
    let mut chunk = SectorPatchChunk::new(112, 19, 0, 3, 1, CHUNK_FLAG_DELTA);
    assert!(chunk.push(EntityPatch {
        rid: 5002,
        sector_id: 19,
        flags: 3,
        pos: [1234.5, -67.25, 890.125],
        vel: [12.5, -0.5, 4.25],
        hull: 980.0,
        shield: 420.5,
        order_tag: 17,
    }));
    let mut wakes = WakePatchBatch::new(112, 19, 1);
    assert!(wakes.push(WakePatch { owner_rid: 5002, script_id: 77, pc: 14, wake_tick: 140 }));

    let messages = [
        WireMessage::RootAnnounce(RootAnnounce {
            tick: 100,
            merkle_root: 0xDEAD_BEEF_CAFE_BABE,
            sector_count: 256,
            sender_slot: 1,
            round: 0,
            subtree_summary_crc: 0x1234_5678,
        }),
        WireMessage::SubtreeRequest(SubtreeRequest {
            detect_tick: 100,
            exchange_tick: 103,
            sector_mask: [0b1010_0100, 1u64 << 5, 0, 1u64 << 63],
            sender_slot: 2,
            phase: SUBTREE_PHASE_CONFIRMED,
            diverged_count: 5,
        }),
        WireMessage::SectorPatchChunk(chunk),
        WireMessage::WakePatchBatch(wakes),
        WireMessage::ApplyBarrierAck(ApplyBarrierAck {
            apply_tick: 112,
            post_root: 0x0102_0304_0506_0708,
            client_slot: 2,
            round: 1,
            stage: BARRIER_STAGE_APPLIED_OK,
            status: 0,
            applied_count: 9,
        }),
    ];

    let mut stream = [0u8; 2048];
    let mut write_off = 0usize;
    for msg in &messages {
        let written = encode_msg(msg, &mut stream[write_off..]).expect("encode frame");
        assert!(written >= WIRE_OVERHEAD);
        let (decoded, consumed) = decode_msg(&stream[write_off..write_off + written]).expect("decode frame");
        assert_eq!(consumed, written);
        assert_eq!(&decoded, msg);
        write_off += written;
    }

    // Back-to-back stream decoding recovers all 5 messages in sequence.
    let mut read_off = 0usize;
    for expected in &messages {
        let (decoded, consumed) = decode_msg(&stream[read_off..write_off]).expect("stream decode");
        assert_eq!(&decoded, expected);
        read_off += consumed;
    }
    assert_eq!(read_off, write_off);

    // Corruption detection: bit-flip in payload fails CRC32; bad magic and version fail cleanly.
    let mut single = [0u8; 128];
    let len = encode_msg(&messages[0], &mut single).expect("encode announce");
    single[WIRE_HEADER_LEN + 3] ^= 0x40;
    assert!(matches!(decode_msg(&single[..len]), Err(WireError::ChecksumMismatch { .. })));

    single[0] = b'Z';
    assert_eq!(decode_msg(&single[..len]), Err(WireError::BadMagic));

    let len2 = encode_msg(&messages[0], &mut single).expect("re-encode");
    single[4] = 99;
    assert_eq!(decode_msg(&single[..len2]), Err(WireError::UnsupportedVersion(99)));
    single[4] = WIRE_VERSION;
    assert_eq!(decode_msg(&single[..len2 - 1]), Err(WireError::TruncatedFrame));
}

/// End-to-end 2-client divergence (3 dirty sectors + AI wake drift) converges at `T_apply` with 0 pause.
#[test]
fn end_to_end_two_client_three_dirty_sectors_and_wake_drift_zero_pause() {
    let dirty_sectors: [usize; 3] = [12, 77, 195];
    let clean_sector: usize = 4;
    let tracked = [clean_sector, dirty_sectors[0], dirty_sectors[1], dirty_sectors[2]];

    // World entities (2 entities per dirty sector + 1 in a clean sector).
    let mut host_world = [
        SimEntity::new(100, clean_sector as u16, 10.0, 1.0, 200),
        SimEntity::new(201, dirty_sectors[0] as u16, 50.0, 2.0, 130),
        SimEntity::new(202, dirty_sectors[0] as u16, 80.0, -1.0, 140),
        SimEntity::new(301, dirty_sectors[1] as u16, 120.0, 1.5, 135),
        SimEntity::new(302, dirty_sectors[1] as u16, 160.0, -0.5, 145),
        SimEntity::new(401, dirty_sectors[2] as u16, 300.0, 3.0, 150),
        SimEntity::new(402, dirty_sectors[2] as u16, 340.0, -2.0, 160),
    ];
    let mut client_world = host_world;

    // Inject positional + AI wake-timer drift across all 3 dirty sectors on client slot 2.
    client_world[1].entity.pos[0] += 1.25;
    client_world[1].wake.wake_tick = 139;
    client_world[3].entity.hull -= 45.0;
    client_world[3].wake.pc = 99;
    client_world[5].entity.pos[2] -= 0.75;
    client_world[6].wake.wake_tick = 172;

    let mut host_tree = SectorMerkle::<MAX_SECTORS>::new();
    let mut client_tree = SectorMerkle::<MAX_SECTORS>::new();
    sync_sectors_into_tree(&host_world, &tracked, &mut host_tree);
    sync_sectors_into_tree(&client_world, &tracked, &mut client_tree);

    let detect_tick = 100u64;
    let apply_lead_k = 10u64; // T_apply = 110
    let client_slot = 2u8;
    let client_mask = 1u32 << client_slot;

    // Stage 1 (tick T=100): Host sends RootAnnounce over the wire; client detects mismatch.
    let announce = WireMessage::RootAnnounce(RootAnnounce {
        tick: detect_tick,
        merkle_root: host_tree.root_hash(),
        sector_count: MAX_SECTORS as u16,
        sender_slot: 1,
        round: 0,
        subtree_summary_crc: 0,
    });
    let mut wire_buf = [0u8; 1536];
    let frame_len = encode_msg(&announce, &mut wire_buf).expect("encode announce");
    let (WireMessage::RootAnnounce(rx_announce), _) =
        decode_msg(&wire_buf[..frame_len]).expect("decode announce")
    else {
        panic!("expected RootAnnounce");
    };

    let mut session = AsyncResyncSession::<DEFAULT_STAGED_CAP>::new();
    assert!(session.on_root_announce(&rx_announce, client_tree.root_hash(), client_mask, apply_lead_k));
    assert_eq!(session.host_pause_ticks(), 0);
    assert!(matches!(
        session.phase(),
        AsyncPhase::SubtreeExchange { detect_tick: 100, exchange_end_tick: 103, round: 1, .. }
    ));

    // Stage 2 (ticks T+1..=T+3): Both peers keep simulating; exchange differing sector masks.
    for tick in (detect_tick + 1)..=(detect_tick + SUBTREE_EXCHANGE_TICKS) {
        for e in &mut host_world {
            e.step(tick);
        }
        for e in &mut client_world {
            e.step(tick);
        }
        assert_eq!(session.advance_tick(tick), AsyncTickAction::ContinueSim);
        sync_sectors_into_tree(&host_world, &tracked, &mut host_tree);
        sync_sectors_into_tree(&client_world, &tracked, &mut client_tree);

        let phase_step = (tick - detect_tick) as u8;
        let req = session
            .build_subtree_request(
                tick,
                host_tree.sector_digests(),
                client_tree.sector_digests(),
                client_slot,
                phase_step,
            )
            .expect("within 32-sector budget");
        let n = encode_msg(&WireMessage::SubtreeRequest(req), &mut wire_buf).expect("encode subtree");
        let (WireMessage::SubtreeRequest(rx_req), _) = decode_msg(&wire_buf[..n]).expect("decode subtree")
        else {
            panic!("expected SubtreeRequest");
        };
        assert_eq!(rx_req.diverged_count, 3);
        for &sec in &dirty_sectors {
            assert!(mask_has_sector(&rx_req.sector_mask, sec as u16));
        }
        assert!(!mask_has_sector(&rx_req.sector_mask, clean_sector as u16));
        session.on_subtree_request(&rx_req, 3);
    }

    let apply_tick = session.apply_tick().expect("scheduled T_apply");
    assert_eq!(apply_tick, detect_tick + apply_lead_k);
    assert_eq!(session.host_pause_ticks(), 0);

    // Stage 3 (ticks 104..=109): Host keeps stepping at 60 Hz; streams chunks intentionally out of
    // sector order (195, 12, 77) plus AI WakePatchBatch records for barrier tick T_apply=110.
    // Predict host state at apply_tick (zero-pause streaming) so patches reflect authoritative T_apply.
    let mut host_future = host_world;
    for future_tick in 104u64..=apply_tick {
        for e in &mut host_future {
            e.step(future_tick);
        }
    }

    let stream_order: [(usize, u16); 3] = [(195, 0), (12, 1), (77, 2)];
    for (idx, &(sec, chunk_idx)) in stream_order.iter().enumerate() {
        let tick = 104u64 + idx as u64;
        for e in &mut host_world {
            e.step(tick);
        }
        for e in &mut client_world {
            e.step(tick);
        }
        assert_eq!(session.advance_tick(tick), AsyncTickAction::ContinueSim);

        let mut chunk = SectorPatchChunk::new(apply_tick, sec as u16, chunk_idx, 3, 1, CHUNK_FLAG_DELTA);
        let mut wake_batch = WakePatchBatch::new(apply_tick, sec as u16, 1);
        for item in &host_future {
            if usize::from(item.entity.sector_id) == sec {
                assert!(chunk.push(item.entity));
                assert!(wake_batch.push(item.wake));
            }
        }

        let cn = encode_msg(&WireMessage::SectorPatchChunk(chunk), &mut wire_buf).expect("encode chunk");
        let (WireMessage::SectorPatchChunk(rx_chunk), _) = decode_msg(&wire_buf[..cn]).expect("decode chunk")
        else {
            panic!("expected SectorPatchChunk");
        };
        session.on_sector_patch_chunk(&rx_chunk);

        let wn = encode_msg(&WireMessage::WakePatchBatch(wake_batch), &mut wire_buf).expect("encode wakes");
        let (WireMessage::WakePatchBatch(rx_wakes), _) = decode_msg(&wire_buf[..wn]).expect("decode wakes")
        else {
            panic!("expected WakePatchBatch");
        };
        session.on_wake_patch_batch(&rx_wakes);
    }

    // Client sends BARRIER_STAGE_READY ACK at tick 107; both peers continue stepping through 109.
    let ready_ack = ApplyBarrierAck {
        apply_tick,
        post_root: 0,
        client_slot,
        round: 1,
        stage: BARRIER_STAGE_READY,
        status: 0,
        applied_count: 0,
    };
    let an = encode_msg(&WireMessage::ApplyBarrierAck(ready_ack), &mut wire_buf).expect("encode ack");
    let (WireMessage::ApplyBarrierAck(rx_ack), _) = decode_msg(&wire_buf[..an]).expect("decode ack") else {
        panic!("expected ApplyBarrierAck");
    };
    assert_eq!(session.on_barrier_ack(&rx_ack), AsyncPhase::WaitingBarrier { apply_tick, round: 1 });

    for tick in 107u64..apply_tick {
        for e in &mut host_world {
            e.step(tick);
        }
        for e in &mut client_world {
            e.step(tick);
        }
        assert_eq!(session.advance_tick(tick), AsyncTickAction::ContinueSim);
    }

    // Stage 4 (tick T_apply=110): Step world, apply atomically in canonical (sector_id, rid) order.
    for e in &mut host_world {
        e.step(apply_tick);
    }
    for e in &mut client_world {
        e.step(apply_tick);
    }
    assert_eq!(session.advance_tick(apply_tick), AsyncTickAction::ApplyBarrierNow);
    sync_sectors_into_tree(&host_world, &tracked, &mut host_tree);
    let host_root_at_apply = host_tree.root_hash();

    let mut apply_order = [(0u16, 0u64, 0u8); 16];
    let mut order_len = 0usize;
    let verified_ack = session.apply_and_verify_at_barrier(
        apply_tick,
        client_slot,
        &mut client_world,
        |world, rec| {
            apply_order[order_len] = (rec.sector_id(), rec.component_rid(), rec.kind_rank());
            order_len += 1;
            apply_canonical_to_sim(world, rec);
        },
        |world| {
            sync_sectors_into_tree(world, &tracked, &mut client_tree);
            client_tree.root_hash()
        },
        host_root_at_apply,
    );

    // Verify canonical (sector_id, component_rid, kind_rank) ordering was strictly enforced.
    assert_eq!(order_len, 12);
    for pair in apply_order[..order_len].windows(2) {
        assert!(pair[0] <= pair[1], "apply order must be canonical (sector_id, rid, kind)");
    }
    assert_eq!(apply_order[0].0, 12);
    assert_eq!(apply_order[order_len - 1].0, 195);

    // Verify wire round-trip of verified ACK, bit-exact convergence, and 0 host pause ticks.
    let vn =
        encode_msg(&WireMessage::ApplyBarrierAck(verified_ack), &mut wire_buf).expect("encode verified ack");
    let (WireMessage::ApplyBarrierAck(rx_verified), _) =
        decode_msg(&wire_buf[..vn]).expect("decode verified ack")
    else {
        panic!("expected ApplyBarrierAck");
    };
    assert_eq!(rx_verified.stage, BARRIER_STAGE_APPLIED_OK);
    assert_eq!(rx_verified.post_root, host_root_at_apply);
    assert_eq!(rx_verified.applied_count, 12);
    assert_eq!(session.host_pause_ticks(), 0);
    assert_eq!(session.sim_ticks_advanced(), 9);
    assert_eq!(
        session.phase(),
        AsyncPhase::Converged {
            applied_tick: apply_tick,
            rounds_used: 1,
            entities_applied: 6,
            wakes_applied: 6,
        }
    );
    assert_eq!(host_tree.root_hash(), client_tree.root_hash());
    for i in 0..host_world.len() {
        assert_eq!(host_world[i].entity, client_world[i].entity);
        assert_eq!(host_world[i].wake, client_world[i].wake);
    }
}

/// Diverging in more than 32 sectors escalates cleanly to `EscalateFullSave` without pausing host.
#[test]
fn diverged_sectors_above_budget_escalates_cleanly() {
    let mut host = SectorMerkle::<MAX_SECTORS>::new();
    let mut client = SectorMerkle::<MAX_SECTORS>::new();

    for sec in 0..MAX_SECTORS {
        let base = [synthetic_object_hash(sec, 0, 7)];
        host.update_sector(sec, &base);
        // Diverge in 33 sectors (budget is 32).
        if sec < usize::from(MAX_DIVERGED_SECTORS_BUDGET) + 1 {
            let drifted = [synthetic_object_hash(sec, 0, 999)];
            client.update_sector(sec, &drifted);
        } else {
            client.update_sector(sec, &base);
        }
    }

    let mut session = AsyncResyncSession::<DEFAULT_STAGED_CAP>::new();
    let announce = RootAnnounce {
        tick: 500,
        merkle_root: host.root_hash(),
        sector_count: MAX_SECTORS as u16,
        sender_slot: 1,
        round: 0,
        subtree_summary_crc: 0,
    };
    assert!(session.on_root_announce(&announce, client.root_hash(), 1u32 << 2, DEFAULT_APPLY_LEAD_K));

    let err_phase = session
        .build_subtree_request(501, host.sector_digests(), client.sector_digests(), 2, SUBTREE_PHASE_REQUEST)
        .expect_err("33 diverged sectors must exceed 32-sector budget");
    assert_eq!(
        err_phase,
        AsyncPhase::EscalateFullSave {
            reason: EscalationReason::SectorBudgetExceeded {
                diverged: 33,
                budget: MAX_DIVERGED_SECTORS_BUDGET,
            },
        }
    );
    assert_eq!(session.advance_tick(502), AsyncTickAction::EscalateFullSave);
    assert_eq!(session.host_pause_ticks(), 0);
}
