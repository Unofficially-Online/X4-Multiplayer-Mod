//! Unit tests for `perf/pres_context`: client isolation, monotonic sampling, census fields, and TLS slots.
use core::sync::atomic::{
    AtomicBool, AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

use super::handoff::{Handoff, NONE};
use super::ring::{ClientRingTable, ClientSnapshot, SampleRing};
use super::sites::{
    CENSUS_SETS, CENSUS_SITE_TOTAL, FIELD_SETS, FieldBase, FieldSet, HOT_SITES, PRES_HUD_ANCHOR, PRES_PARENT,
    PRES_PLAYER_ROOM, PRES_POSITION, PRES_TARGET, PRES_VECTOR, SiteKind, all_sites_mapped_with, census_field,
    census_field_count, find_census_field,
};
use super::slot::{
    GLOBAL_COEFFICIENTS, GLOBAL_ENV_ZONE, GLOBAL_FIELD_COUNT, GLOBAL_INPUT_FLIGHT_CONTROL,
    GLOBAL_INPUT_FULL_STOP, GLOBAL_INPUT_ROTATION, GLOBAL_TRIGGERS, MAX_PRES_THREADS, PresFields,
    PresSlotTable, PresSnapshot,
};
use super::{
    active_global_field, active_player_field, capture_from_pair, current_pres_context, enter_pres_context,
    exit_pres_context, parse_mode, record_verify_check, verify_checked, verify_diffs, verify_shadow_compare,
};

/// Build a test snapshot for `slot_id` at `(tick, sim_time)` with position `x`.
fn make_snapshot(slot_id: u32, tick: u64, sim_time: f64, x: f64, target_rid: u64) -> ClientSnapshot {
    ClientSnapshot {
        tick,
        sim_time,
        slot_id,
        player_rid: 1000 + u64::from(slot_id),
        ship_rid: 2000 + u64::from(slot_id),
        sector_rid: 3000 + u64::from(slot_id),
        target_rid,
        camera_pos: [x, f64::from(slot_id) * 10.0, -x * 0.5],
        camera_rot: [0.0, 0.0, 0.0, 1.0],
        ship_vel: [f32::from(slot_id as u16) * 100.0, 0.0, 0.0],
    }
}

/// Client 2's presentation snapshots remain completely isolated from Client 1's updates and state.
#[test]
fn client_2_snapshot_isolated_from_client_1() {
    let table = ClientRingTable::<4>::new();
    assert!(table.capture(make_snapshot(1, 10, 1.0, 100.0, 9001)));
    assert!(table.capture(make_snapshot(2, 10, 1.0, 500.0, 9002)));
    assert!(table.capture(make_snapshot(1, 11, 2.0, 200.0, 9011)));
    assert!(table.capture(make_snapshot(2, 11, 2.0, 700.0, 9022)));

    // Mutating client 1 again must not perturb client 2's ring.
    assert!(table.capture(make_snapshot(1, 12, 3.0, 999.0, 9999)));

    let c2 = table.sample_for(2, 1.5).expect("client 2 sample");
    assert_eq!(c2.slot_id, 2);
    assert_eq!(c2.player_rid, 1002);
    assert_eq!(c2.ship_rid, 2002);
    assert_eq!(c2.sector_rid, 3002);
    assert_eq!(c2.target_rid, 9022);
    assert_eq!(c2.prev_tick, 10);
    assert_eq!(c2.curr_tick, 11);
    assert!((c2.alpha - 0.5).abs() < 1e-12);
    assert!((c2.camera_pos[0] - 600.0).abs() < 1e-9);
    assert!((c2.camera_pos[1] - 20.0).abs() < 1e-9);

    let c1 = table.sample_for(1, 2.5).expect("client 1 sample");
    assert_eq!(c1.slot_id, 1);
    assert_eq!(c1.player_rid, 1001);
    assert_eq!(c1.target_rid, 9999);
    assert_eq!(c1.prev_tick, 11);
    assert_eq!(c1.curr_tick, 12);

    // Unpopulated client 3 returns None.
    assert!(table.sample_for(3, 1.5).is_none());
}

/// Sampling enforces strict monotonic presentation time and prevents A-B-A backward jumps.
#[test]
fn sample_ring_monotonic_no_backward_jump() {
    let ring = SampleRing::new();
    assert!(ring.sample_for(10.0).is_none());

    ring.push(make_snapshot(2, 1, 10.0, 0.0, 50));
    ring.push(make_snapshot(2, 2, 10.1, 100.0, 50));

    let s1 = ring.sample_for(10.08).expect("first sample");
    assert!((s1.alpha - 0.8).abs() < 1e-12);
    assert!((s1.camera_pos[0] - 80.0).abs() < 1e-9);
    assert_eq!(ring.clamped_backward(), 0);

    // Regressing caller timestamp must be clamped to 10.08 (no backward camera jump).
    let s2 = ring.sample_for(10.02).expect("regressed sample");
    assert_eq!(s2.present_time, 10.08);
    assert!((s2.alpha - 0.8).abs() < 1e-12);
    assert!((s2.camera_pos[0] - 80.0).abs() < 1e-9);
    assert_eq!(ring.clamped_backward(), 1);

    // Overshooting past S(N) clamps alpha to 1.0 without extrapolating.
    let s3 = ring.sample_for(10.25).expect("overshot sample");
    assert_eq!(s3.alpha, 1.0);
    assert!((s3.camera_pos[0] - 100.0).abs() < 1e-9);

    // Publishing S(3) rotates the 3-slot ring cleanly and keeps monotonic time.
    ring.push(make_snapshot(2, 3, 10.3, 300.0, 50));
    let s4 = ring.sample_for(10.20).expect("regressed after push");
    assert_eq!(s4.present_time, 10.25);
    assert!((s4.alpha - 0.75).abs() < 1e-12);
    assert!((s4.camera_pos[0] - 250.0).abs() < 1e-9);
    assert_eq!(ring.clamped_backward(), 2);
}

/// Double-buffered handoff allows MoveWorker/Presentation overlap and cleanly releases banks.
#[test]
fn handoff_double_buffer_overlap_and_release() {
    let handoff = Handoff::new();
    assert!(handoff.begin_present().is_none());

    // Step 1 publishes bank 0: next_write_bank (1) is free -> 0 wait.
    assert!(handoff.publish_now(0, 1));
    assert_eq!(handoff.stats().wait_ns, 0);

    // Presentation Thread pins bank 0 for step 1.
    let lease1 = handoff.begin_present().expect("lease 1");
    assert_eq!(lease1.bank, 0);
    assert_eq!(lease1.tick, 1);
    assert!(!lease1.extra_frame);
    assert!(handoff.begin_present().is_none());
    assert!(handoff.can_write_bank(1));
    assert!(!handoff.can_write_bank(0));

    // MoveWorker overlaps by writing bank 1 and publishing it while bank 0 is still presented.
    // Next write bank is 0, which Presentation still holds -> publish_now reports busy (false).
    assert!(!handoff.publish_now(1, 2));
    assert_eq!(handoff.stats().published_bank, 1);
    assert_eq!(handoff.stats().published_tick, 2);

    // Presentation runs UI Move and releases bank 0 -> bank 0 becomes writable again.
    handoff.record_ui_frame();
    handoff.end_present(lease1);
    assert!(handoff.can_write_bank(0));
    assert_eq!(handoff.stats().pres_reading_bank, NONE);
    assert!(!handoff.stats().in_flight);

    // Next presentation acquires bank 1 (step 2), then an extra frame re-presents bank 1 cleanly.
    let lease2 = handoff.begin_present().expect("lease 2");
    assert_eq!(lease2.bank, 1);
    assert_eq!(lease2.tick, 2);
    assert!(!lease2.extra_frame);
    handoff.end_present(lease2);

    let extra = handoff.begin_present().expect("extra frame lease");
    assert_eq!(extra.bank, 1);
    assert_eq!(extra.tick, 2);
    assert!(extra.extra_frame);
    handoff.end_present(extra);

    // Publishing bank 0 for step 3 succeeds immediately via publish() with 0 wait.
    handoff.publish(0, 3);
    let stats = handoff.stats();
    assert_eq!(stats.published_count, 3);
    assert_eq!(stats.presented_count, 3);
    assert_eq!(stats.ui_frames, 1);
    assert_eq!(stats.dropped_stale, 0);
    assert_eq!(stats.wait_ns, 0);

    // Superseding tick 3 before Presentation acquires it counts one stale drop.
    handoff.publish(1, 4);
    assert_eq!(handoff.stats().dropped_stale, 1);
}

/// Site registry covers all 3 `cs1` field sets, fails closed on unmapped RVAs, and parses switch modes.
#[test]
fn sites_fail_closed_and_switch_defaults_off() {
    assert_eq!(FIELD_SETS.len(), 3);
    assert_eq!(SiteKind::Position.field_set(), FieldSet::Set1ParentVectorPosition);
    assert_eq!(SiteKind::HudAnchor.field_set(), FieldSet::Set2TargetHudAnchor);
    assert_eq!(SiteKind::Camera.field_set(), FieldSet::Set3CameraPlayerRoom);
    assert!(all_sites_mapped_with(|_| true));
    assert!(!all_sites_mapped_with(|rva| rva != HOT_SITES[0].rva_900));
    assert!(!all_sites_mapped_with(|_| false));
    assert_eq!(parse_mode(0, 0), 0);
    assert_eq!(parse_mode(1, b'0'), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'3'), 0);
}

/// Build a distinct 12-field `PresSnapshot` for a given `slot_id` and `tick` to detect cross-contamination.
fn make_pres_snapshot(slot_id: u32, tick: u64) -> PresSnapshot {
    let base = (u64::from(slot_id) << 32) | tick;
    PresSnapshot {
        slot_id,
        tick,
        player_rid: 1000 + u64::from(slot_id),
        ship_rid: 2000 + u64::from(slot_id),
        sector_rid: 3000 + u64::from(slot_id),
        parent_ptr: base ^ 0x101,
        vector_ptrs: [base ^ 0x201, base ^ 0x202, base ^ 0x203],
        control_position: slot_id.wrapping_mul(17).wrapping_add(tick as u32),
        env_zone_ptr: base ^ 0x301,
        soft_target: base ^ 0x401,
        hud_anchor: base ^ 0x501,
        input_rotation: base ^ 0x601,
        coefficients: base ^ 0x701,
        triggers: base ^ 0x801,
        input_full_stop: base ^ 0x901,
        input_flight_control: base ^ 0xa01,
        player_room: base ^ 0xb01,
        camera_pos: [f64::from(slot_id) * 100.0, tick as f64, -1.0],
        camera_rot: [0.0, 0.0, 0.0, 1.0],
        ..PresSnapshot::EMPTY
    }
}

/// Exact Set 1 / Set 2 / Set 3 descriptor matches `pilot_present/census.h` (`sets[3][4]`) and 40-site census.
#[test]
fn census_field_layout_matches_pilot_present() {
    assert_eq!(CENSUS_SITE_TOTAL, 40);
    assert_eq!(census_field_count(), 12);
    assert_eq!(CENSUS_SETS.len(), 3);
    for (set_idx, spec) in FIELD_SETS.iter().enumerate() {
        assert_eq!(spec.first_field as usize, set_idx * 4);
        assert_eq!(spec.field_count, 4);
    }

    // Set 1: PRES_PARENT(0x70), PRES_VECTOR(0x308), PRES_POSITION(0x6ab8), image 0x6b661e8.
    let s1_0 = census_field(FieldSet::Set1ParentVectorPosition, 0).expect("s1.0");
    assert_eq!((s1_0.base, s1_0.offset), (FieldBase::Player, PRES_PARENT));
    assert_eq!(s1_0.offset, 0x70);
    let s1_1 = census_field(FieldSet::Set1ParentVectorPosition, 1).expect("s1.1");
    assert_eq!((s1_1.base, s1_1.offset), (FieldBase::Player, PRES_VECTOR));
    assert_eq!(s1_1.offset, 0x308);
    let s1_2 = census_field(FieldSet::Set1ParentVectorPosition, 2).expect("s1.2");
    assert_eq!((s1_2.base, s1_2.offset), (FieldBase::Player, PRES_POSITION));
    assert_eq!(s1_2.offset, 0x6ab8);
    let s1_3 = census_field(FieldSet::Set1ParentVectorPosition, 3).expect("s1.3");
    assert_eq!((s1_3.base, s1_3.offset), (FieldBase::ImageGlobal, 0x6b661e8)); // x4_build_table: not an RVA

    // Set 2: PRES_TARGET(0x6dd0), player 0x6aa8, image 0x2f4b750, image 0x31be630.
    let s2_0 = census_field(FieldSet::Set2TargetHudAnchor, 0).expect("s2.0");
    assert_eq!((s2_0.base, s2_0.offset), (FieldBase::Player, PRES_TARGET));
    assert_eq!(s2_0.offset, 0x6dd0);
    let s2_1 = census_field(FieldSet::Set2TargetHudAnchor, 1).expect("s2.1");
    assert_eq!((s2_1.base, s2_1.offset), (FieldBase::Player, PRES_HUD_ANCHOR));
    assert_eq!(s2_1.offset, 0x6aa8);
    let s2_2 = census_field(FieldSet::Set2TargetHudAnchor, 2).expect("s2.2");
    assert_eq!((s2_2.base, s2_2.offset), (FieldBase::ImageGlobal, 0x2f4b750)); // x4_build_table: not an RVA
    let s2_3 = census_field(FieldSet::Set2TargetHudAnchor, 3).expect("s2.3");
    assert_eq!((s2_3.base, s2_3.offset), (FieldBase::ImageGlobal, 0x31be630)); // x4_build_table: not an RVA

    // Set 3: image 0x38f0728, image 0x2f4b7d0, image 0x2f4b828, player 0x6c00.
    let s3_0 = census_field(FieldSet::Set3CameraPlayerRoom, 0).expect("s3.0");
    assert_eq!((s3_0.base, s3_0.offset), (FieldBase::ImageGlobal, 0x38f0728)); // x4_build_table: not an RVA
    let s3_1 = census_field(FieldSet::Set3CameraPlayerRoom, 1).expect("s3.1");
    assert_eq!((s3_1.base, s3_1.offset), (FieldBase::ImageGlobal, 0x2f4b7d0)); // x4_build_table: not an RVA
    let s3_2 = census_field(FieldSet::Set3CameraPlayerRoom, 2).expect("s3.2");
    assert_eq!((s3_2.base, s3_2.offset), (FieldBase::ImageGlobal, 0x2f4b828)); // x4_build_table: not an RVA
    let s3_3 = census_field(FieldSet::Set3CameraPlayerRoom, 3).expect("s3.3");
    assert_eq!((s3_3.base, s3_3.offset), (FieldBase::Player, PRES_PLAYER_ROOM));
    assert_eq!(s3_3.offset, 0x6c00);

    // Out-of-range index returns None; reverse lookup resolves both player and image-global fields.
    assert!(census_field(FieldSet::Set1ParentVectorPosition, 4).is_none());
    assert_eq!(find_census_field(FieldBase::Player, PRES_TARGET).map(|f| f.label), Some("pres_target"));
    assert_eq!(
        find_census_field(FieldBase::ImageGlobal, 0x38f0728).map(|f| f.label), // x4_build_table: not an RVA
        Some("triggers")
    );

    // PresSnapshot::read_field maps all 12 watched fields cleanly.
    let snap = make_pres_snapshot(2, 77);
    assert_eq!(snap.read_field(FieldSet::Set1ParentVectorPosition, 0), Some(snap.parent_ptr));
    assert_eq!(snap.read_field(FieldSet::Set1ParentVectorPosition, 3), Some(snap.env_zone_ptr));
    assert_eq!(snap.read_field(FieldSet::Set2TargetHudAnchor, 0), Some(snap.soft_target));
    assert_eq!(snap.read_field(FieldSet::Set3CameraPlayerRoom, 3), Some(snap.player_room));
    assert_eq!(snap.read_field(FieldSet::Set3CameraPlayerRoom, 4), None);
}

/// TLS `PresSlotTable` isolates Client 1 and Client 2 across distinct TIDs and enforces the 16-thread cap.
#[test]
fn pres_slot_table_isolates_clients_and_caps_at_16_threads() {
    let table = PresSlotTable::<MAX_PRES_THREADS>::new();
    let c1_t10 = make_pres_snapshot(1, 10);
    let c2_t10 = make_pres_snapshot(2, 10);
    let c1_t11 = make_pres_snapshot(1, 11);

    // TID 0 is always rejected cleanly.
    assert!(!table.enter_for_tid(0, 1, c1_t10));
    assert!(table.current_for_tid(0).is_none());
    assert!(!table.exit_for_tid(0));

    // Bind Client 1 on TID 101 and Client 2 on TID 202 concurrently.
    assert!(table.enter_for_tid(101, 1, c1_t10));
    assert!(table.enter_for_tid(202, 2, c2_t10));
    assert_eq!(table.active_threads(), 2);

    let active1 = table.current_for_tid(101).expect("client 1 active");
    let active2 = table.current_for_tid(202).expect("client 2 active");
    assert_eq!(active1.slot, 1);
    assert_eq!(active1.snapshot, c1_t10);
    assert_eq!(active2.slot, 2);
    assert_eq!(active2.snapshot, c2_t10);

    // Updating or exiting Client 1 on TID 101 must never mutate or clear Client 2 on TID 202.
    assert!(table.enter_for_tid(101, 1, c1_t11));
    assert_eq!(table.current_for_tid(101).expect("c1 updated").snapshot, c1_t11);
    assert_eq!(table.current_for_tid(202).expect("c2 intact").snapshot, c2_t10);

    assert!(table.exit_for_tid(101));
    assert!(table.current_for_tid(101).is_none());
    assert_eq!(table.current_for_tid(202).expect("c2 still active").snapshot, c2_t10);
    assert!(table.exit_for_tid(202));
    assert_eq!(table.active_threads(), 0);

    // Fill all 16 thread slots; 17th distinct thread fails closed without heap allocation.
    for i in 0..MAX_PRES_THREADS {
        let tid = 1000 + i as u32;
        let slot = 1 + (i as u32 % 4);
        assert!(table.enter_for_tid(tid, slot, make_pres_snapshot(slot, 50 + i as u64)));
    }
    assert_eq!(table.active_threads(), MAX_PRES_THREADS);
    assert!(!table.enter_for_tid(9999, 2, c2_t10));
    assert_eq!(table.full_reject_count(), 1);

    // Every occupied thread still reads its own exact snapshot; freeing one lets TID 9999 enter.
    for i in 0..MAX_PRES_THREADS {
        let tid = 1000 + i as u32;
        let slot = 1 + (i as u32 % 4);
        let cur = table.current_for_tid(tid).expect("thread snapshot");
        assert_eq!(cur.slot, slot);
        assert_eq!(cur.snapshot, make_pres_snapshot(slot, 50 + i as u64));
    }
    assert!(table.exit_for_tid(1003));
    assert!(table.enter_for_tid(9999, 2, c2_t10));
    assert_eq!(table.current_for_tid(9999).expect("reused slot").snapshot, c2_t10);
}

/// Shared synchronization flags for the live two-thread Client 1 vs Client 2 isolation test.
static WORKER_READY: AtomicBool = AtomicBool::new(false);
/// Signals the Client 2 worker thread to exit after Client 1 finishes its overlapping reads.
static MAIN_DONE: AtomicBool = AtomicBool::new(false);
/// Counts any cross-contamination or mismatch observed on the Client 2 OS worker thread.
static WORKER_FAILURES: AtomicU32 = AtomicU32::new(0);

/// OS worker thread entry running Client 2's presentation context concurrently with Client 1.
extern "system" fn client2_worker(_arg: x4::Address) -> u32 {
    let c2_initial = make_pres_snapshot(2, 1);
    if !enter_pres_context(2, c2_initial) {
        WORKER_FAILURES.fetch_add(1, Relaxed);
        WORKER_READY.store(true, Release);
        return 1;
    }
    WORKER_READY.store(true, Release);

    let mut tick = 1u64;
    while !MAIN_DONE.load(Acquire) || tick < 32 {
        let expected = make_pres_snapshot(2, tick);
        if !enter_pres_context(2, expected) {
            WORKER_FAILURES.fetch_add(1, Relaxed);
            break;
        }
        match current_pres_context() {
            Some(active) if active.slot == 2 && active.snapshot == expected => {}
            _ => {
                WORKER_FAILURES.fetch_add(1, Relaxed);
                break;
            }
        }
        tick += 1;
        x4::thread::yield_processor();
    }
    if !exit_pres_context() || current_pres_context().is_some() {
        WORKER_FAILURES.fetch_add(1, Relaxed);
    }
    0
}

/// Real concurrent OS threads running Client 1 and Client 2 via `enter_pres_context` never cross-contaminate.
#[test]
fn concurrent_os_threads_client1_and_client2_never_cross_contaminate() {
    WORKER_READY.store(false, Release);
    MAIN_DONE.store(false, Release);
    WORKER_FAILURES.store(0, Relaxed);

    let worker = x4::thread::start(0, client2_worker, x4::Address::new(0), 0).expect("spawn client 2 thread");
    while !WORKER_READY.load(Acquire) {
        x4::thread::yield_processor();
    }

    // Run 64 overlapping Client 1 frames on the main thread while Client 2 runs concurrently on its own TID.
    for tick in 1u64..=64 {
        let expected = make_pres_snapshot(1, tick);
        assert!(enter_pres_context(1, expected));
        let active = current_pres_context().expect("client 1 active");
        assert_eq!(active.slot, 1);
        assert_eq!(active.snapshot, expected);
        assert_eq!(
            active.snapshot.read_field(FieldSet::Set1ParentVectorPosition, 0),
            Some(expected.parent_ptr)
        );
        x4::thread::yield_processor();
    }
    assert!(exit_pres_context());
    assert!(current_pres_context().is_none());

    MAIN_DONE.store(true, Release);
    assert_eq!(worker.wait(5000), x4::thread::WAIT_SIGNALLED);
    assert!(worker.close());
    assert_eq!(WORKER_FAILURES.load(Relaxed), 0);
}

/// Build a synthetic `PresFields` pack for unit-testing `(p1, pk)` capture and O(1) field getters.
fn make_fields(seed: u64) -> PresFields {
    PresFields {
        player_ptr: 0x1000_0000 + seed * 0x100,
        occupied_ship_ptr: 0x2000_0000 + seed * 0x100,
        controlled_ship_ptr: 0x3000_0000 + seed * 0x100,
        soft_target_ptr: 0x4000_0000 + seed * 0x100,
        soft_target_obj_ptr: 0x4100_0000 + seed * 0x100,
        ancestor_54_ptr: 0x5000_0000 + seed * 0x100,
        ancestor_58_ptr: 0x5800_0000 + seed * 0x100,
        ancestor_6d33_ptr: 0x6d00_0000 + seed * 0x100,
        parent_ptr: 0x7000_0000 + seed,
        vector_ptrs: [0x8000_0000 + seed, 0x8000_0008 + seed, 0x8000_0010 + seed],
        control_position: (seed as u32) + 3,
        is_seated: seed.is_multiple_of(2),
        show_own_exterior: !seed.is_multiple_of(2),
        show_own_interior: true,
        env_zone_ptr: 0x9000_0000 + seed,
        soft_target: 0xa000_0000 + seed,
        hud_anchor: 0xb000_0000 + seed,
        input_rotation: 0xc000_0000 + seed,
        coefficients: 0xd000_0000 + seed,
        triggers: 0xe000_0000 + seed,
        input_full_stop: 0xe100_0000 + seed,
        input_flight_control: seed & 1,
        player_room: 0xf000_0000 + seed,
    }
}

/// Snapshot capture from `(p1_fields, pk_fields)` isolates Client 2 and serves O(1) player/global getters.
#[test]
fn capture_from_pair_and_o1_active_field_getters() {
    let p1 = make_fields(1);
    let p2 = make_fields(2);

    let snap2 = capture_from_pair(2, 42, &p1, &p2);
    assert_eq!(snap2.slot_id, 2);
    assert_eq!(snap2.tick, 42);
    assert_eq!(snap2.p1_ptr, p1.player_ptr);
    assert_eq!(snap2.pk_ptr, p2.player_ptr);
    assert_eq!(snap2.p1_occupied_ship_ptr, p1.occupied_ship_ptr);
    assert_eq!(snap2.occupied_ship_ptr, p2.occupied_ship_ptr);
    assert_eq!(snap2.controlled_ship_ptr, p2.controlled_ship_ptr);
    assert_eq!(snap2.soft_target_ptr, p2.soft_target_ptr);
    assert_eq!(snap2.soft_target_obj_ptr, p2.soft_target_obj_ptr);
    assert_eq!(snap2.is_seated, p2.is_seated);

    // Unbound thread returns None via the O(1) active_count fast path.
    assert!(active_player_field(PRES_PARENT).is_none());
    assert!(active_global_field(GLOBAL_ENV_ZONE).is_none());

    // Bind Client 2 snapshot on this thread and verify every O(1) player and global offset.
    assert!(enter_pres_context(2, snap2));
    assert_eq!(active_player_field(PRES_PARENT), Some(p2.parent_ptr));
    assert_eq!(active_player_field(PRES_VECTOR), Some(p2.vector_ptrs[0]));
    assert_eq!(active_player_field(0x310), Some(p2.vector_ptrs[1]));
    assert_eq!(active_player_field(0x318), Some(p2.vector_ptrs[2]));
    assert_eq!(active_player_field(PRES_HUD_ANCHOR), Some(p2.hud_anchor));
    assert_eq!(active_player_field(PRES_POSITION), Some(u64::from(p2.control_position)));
    assert_eq!(active_player_field(PRES_PLAYER_ROOM), Some(p2.player_room));
    assert_eq!(active_player_field(PRES_TARGET), Some(p2.soft_target));
    assert_eq!(active_player_field(0x1234), None);

    assert_eq!(active_global_field(GLOBAL_ENV_ZONE), Some(p2.env_zone_ptr));
    assert_eq!(active_global_field(GLOBAL_INPUT_ROTATION), Some(p2.input_rotation));
    assert_eq!(active_global_field(GLOBAL_COEFFICIENTS), Some(p2.coefficients));
    assert_eq!(active_global_field(GLOBAL_TRIGGERS), Some(p2.triggers));
    assert_eq!(active_global_field(GLOBAL_INPUT_FULL_STOP), Some(p2.input_full_stop));
    assert_eq!(active_global_field(GLOBAL_INPUT_FLIGHT_CONTROL), Some(p2.input_flight_control));
    assert_eq!(active_global_field(GLOBAL_FIELD_COUNT), None);

    assert!(exit_pres_context());
    assert!(active_player_field(PRES_PARENT).is_none());
    assert!(active_global_field(GLOBAL_INPUT_FLIGHT_CONTROL).is_none());
}

/// Verify-mode shadow comparison tracks `pcx_v_checked` and `pcx_v_diffs` accurately across matches and diffs.
#[test]
fn verify_shadow_compare_counts_checked_and_diffs() {
    let p1 = make_fields(1);
    let p2 = make_fields(2);
    let snap2 = capture_from_pair(2, 100, &p1, &p2);

    let before_checked = verify_checked();
    let before_diffs = verify_diffs();

    // Exact match against p2 produces 0 diffs.
    assert_eq!(verify_shadow_compare(&snap2, &p2), 0);
    assert_eq!(verify_checked(), before_checked + 1);
    assert_eq!(verify_diffs(), before_diffs);

    // Perturbing 3 census fields produces exactly 3 diffs.
    let mut drifted = p2;
    drifted.parent_ptr ^= 0x10;
    drifted.soft_target ^= 0x20;
    drifted.input_flight_control ^= 1;
    assert_eq!(verify_shadow_compare(&snap2, &drifted), 3);
    assert_eq!(verify_checked(), before_checked + 2);
    assert_eq!(verify_diffs(), before_diffs + 3);

    record_verify_check(true);
    record_verify_check(false);
    assert_eq!(verify_checked(), before_checked + 4);
    assert_eq!(verify_diffs(), before_diffs + 4);
}
