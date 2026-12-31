//! Unit tests for `perf/pres_hooks`: entry & mid-function spec validation, stub building, TLS, and dispatch.
use core::cell::Cell;

use x4::Address;

use super::dispatch::{
    BindingTable, MAX_BINDING_THREADS, PresBinding, eval_docking_guidance_with_autopilot, eval_mid_parent_or,
    eval_mid_player_if_controlled, eval_mid_player_or, eval_mid_standing_cmp, eval_out_ptr, eval_predicate,
    eval_show_own, owned_by_company, record_verify, redirect_player_rcx, reset, resolve_controlled_ship,
    through_timed, through7, verify_checked, verify_diffs,
};
use super::mid::{MID_ALL_MASK, MID_SITES, MID_SPECS, build_stub};
use super::sites::{
    ALL_MASK, IDX_ANCESTOR_TRANSFORM_CHECK, IDX_COMP_ANCESTOR_58, IDX_COMP_ANCESTOR_75,
    IDX_COMP_PARENT_CHECK, IDX_ENTITY_CONTROLLED_OR_PARENT, IDX_ENTITY_FORWARD_CONTROLLED,
    IDX_GET_LOCAL_TRANSFORM, IDX_GET_PLAYER_ANCESTOR_6D33, IDX_GET_PLAYER_ANCESTOR_58,
    IDX_GET_PLAYER_CONTROLLED_SHIP, IDX_GET_PLAYER_SOFT_TARGET, IDX_GET_PLAYER_SOFT_TARGET_OBJ,
    IDX_IS_CAM_OR_PLAYER_SHIP, IDX_OWNED_BY_PLAYER_OR_SHIP, IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE,
    IDX_PLAYER_IS_SEATED, IDX_SHOULD_RENDER_FOR_PLAYER, IDX_WALKABLE_ROOM, IDX_WEAPON_AIM_INDICATOR, SET1,
    SET2, SET3, SITES, SPECS, wrapper,
};
use super::{is_tried, parse_mode};

/// Build a synthetic Client-2 `PresBinding` distinct from `slot 1` for dispatch unit tests.
fn sample_client2_binding() -> PresBinding {
    PresBinding {
        slot_id: 2,
        p1_ptr: 0x1000_1000,
        pk_ptr: 0x2000_2000,
        parent_ptr: 0x2070_0000,
        p1_room_ptr: 0x1070_0000,
        ship_ptr: 0x2200_0000,
        camera_ptr: 0x4000_0000,
        room_is: true,
        slot_walking: false,
        control_position: 7,
        p1_control_position: 3,
        standing_position: 3,
        p1_occupied_ship_ptr: 0x1100_0000,
        faction_ptr: 0,
        p1_ship_player_owned: false,
        occupied_ship_ptr: 0x2200_0000,
        controlled_ship_ptr: 0x2200_0000,
        soft_target_ptr: 0x3300_0000,
        soft_target_obj_ptr: 0x3300_0100,
        p1_ancestor_54_ptr: 0x1400_0000,
        ancestor_54_ptr: 0x2400_0000,
        ancestor_58_ptr: 0x2580_0000,
        ancestor_6d33_ptr: 0x26d0_0000,
        is_seated: true,
        show_own_exterior: false,
        show_own_interior: true,
        input_flight_control: 0,
        autopilot_target: 0,
        can_show_docking_guidance: 1,
        guidance_record_ptr: 0x5500_0420,
    }
}

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Every entry spec is 16-byte aligned, unique, fits one CAS block, has valid digests, and has a wrapper.
#[test]
fn specs_are_aligned_valid_and_unique() {
    assert_eq!(SITES, 20);
    assert_eq!(ALL_MASK, 0xf_ffff);
    let mut set_union = 0u8;
    let mut total_hits = 0u64;
    for (i, spec) in SPECS.iter().enumerate() {
        assert_eq!(spec.rva & 15, 0, "spec {i} ({}) must be 16-byte aligned", spec.name);
        assert!(spec.len >= 5 && spec.len <= 8, "spec {i} stolen len out of range");
        assert!(matches!(spec.arity, 4 | 5 | 7), "spec {i} invalid arity");
        assert!(is_sha256_hex(spec.digest_900), "spec {i} invalid 900 digest");
        assert!(is_sha256_hex(spec.digest_634), "spec {i} invalid 634 digest");
        assert!(wrapper(i).is_some(), "spec {i} missing wrapper");
        for (j, other) in SPECS.iter().enumerate() {
            if i != j {
                assert_ne!(spec.rva, other.rva, "duplicate RVA between {i} and {j}");
            }
        }
        set_union |= spec.set_mask;
        total_hits += u64::from(spec.cs1_hits);
    }
    assert!(wrapper(SITES).is_none());
    assert_eq!(set_union, SET1 | SET2 | SET3);
    assert_eq!(total_hits, 1_171_718);
}

/// Every mid-function spec fits one 16-byte CAS block, has valid dual digests, and emits a valid saving stub.
#[test]
fn mid_specs_fit_single_block_and_build_stubs() {
    assert_eq!(MID_SITES, 16);
    assert_eq!(MID_ALL_MASK, 0xffff);
    let mut mid_hits = 0u64;
    for (i, spec) in MID_SPECS.iter().enumerate() {
        let off = (spec.rva & 15) as usize;
        assert!(spec.len >= 5 && spec.len <= 15, "mid {i} ({}) len out of range", spec.name);
        assert!(off + spec.len <= 16, "mid {i} ({}) crosses 16-byte CAS block", spec.name);
        assert!(spec.load.len() <= 16 && spec.tail.len() <= 16, "mid {i} stub load/tail too long");
        assert!(is_sha256_hex(spec.digest_900), "mid {i} invalid 900 digest");
        assert!(is_sha256_hex(spec.digest_634), "mid {i} invalid 634 digest");
        let resume = Address::new(0x0001_4000_0000 + spec.rva as usize + super::mid::resume_offset(spec));
        let stub = build_stub(spec, resume).expect("saving stub builds");
        assert!(!stub.bytes().is_empty() && stub.bytes().len() <= 192);
        for (j, other) in MID_SPECS.iter().enumerate() {
            if i != j {
                assert_ne!(spec.rva & !15, other.rva & !15, "mid {i} and {j} share a 16-byte block");
            }
        }
        mid_hits += u64::from(spec.cs1_hits);
    }
    assert_eq!(mid_hits, 1_192_120);
    // Combined 36 hooks (20 entry + 16 mid) cover 2,363,838 / 2,396,999 cs1 hits (98.62%) + guidance & docking.
    let entry_hits: u64 = SPECS.iter().map(|s| u64::from(s.cs1_hits)).sum();
    assert_eq!(entry_hits + mid_hits, 2_363_838);
    assert_eq!(super::mid::resume_offset(&MID_SPECS[12]), 0x36);
    assert_eq!(super::mid::resume_offset(&MID_SPECS[13]), 7);
    assert_eq!(super::mid::resume_offset(&MID_SPECS[14]), 7);
    assert_eq!(super::mid::resume_offset(&MID_SPECS[15]), 9);
}

/// `X4MP_PRES_HOOKS` defaults to `2` (active) on experimental, accepts `0..=2`, and fails closed on invalid values.
#[test]
fn switch_parsing_defaults_off_and_rejects_invalid() {
    assert_eq!(parse_mode(0, 0), 2);
    assert_eq!(parse_mode(1, b'0'), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'3'), 0);
    assert_eq!(parse_mode(2, b'2'), 0);
}

/// A set that was refused once is not tried in every step.
#[test]
fn a_refused_set_is_not_tried_again() {
    assert!(is_tried(0));
    assert!(!is_tried(1));
}

/// Lock-free `BindingTable` isolates concurrent TIDs, enforces the 16-thread cap, and fast-paths when empty.
#[test]
fn binding_table_isolates_threads_and_caps_at_16() {
    let table = BindingTable::<MAX_BINDING_THREADS>::new();
    let b1 = PresBinding { slot_id: 1, pk_ptr: 0x1111, ..PresBinding::EMPTY };
    let b2 = sample_client2_binding();

    assert!(!table.any_active());
    assert!(!table.enter_for_tid(0, b2));
    assert!(table.current_for_tid(101).is_none());

    assert!(table.enter_for_tid(101, b1));
    assert!(table.enter_for_tid(202, b2));
    assert!(table.any_active());
    assert_eq!(table.current_for_tid(101), Some(b1));
    assert_eq!(table.current_for_tid(202), Some(b2));

    assert!(table.exit_for_tid(101));
    assert!(table.current_for_tid(101).is_none());
    assert_eq!(table.current_for_tid(202), Some(b2));
    assert!(table.exit_for_tid(202));
    assert!(!table.any_active());

    for i in 0..MAX_BINDING_THREADS {
        let tid = 500 + i as u32;
        assert!(table.enter_for_tid(tid, PresBinding { slot_id: i as u32 + 1, ..b2 }));
    }
    assert!(!table.enter_for_tid(999, b2));
    assert!(table.exit_for_tid(500));
    assert!(table.enter_for_tid(999, b2));
    assert_eq!(table.current_for_tid(999), Some(b2));
}

/// Mode 2 dispatch serves Client 2's entry getters, predicates, redirects, and mid-function evaluators.
#[test]
fn dispatch_evaluates_client2_getters_predicates_and_redirects() {
    let b2 = sample_client2_binding();

    assert_eq!(eval_out_ptr(IDX_GET_PLAYER_CONTROLLED_SHIP, &b2, 0), Some(b2.controlled_ship_ptr));
    assert_eq!(eval_out_ptr(IDX_GET_PLAYER_SOFT_TARGET, &b2, 0), Some(b2.soft_target_ptr));
    assert_eq!(eval_out_ptr(IDX_GET_PLAYER_SOFT_TARGET_OBJ, &b2, 0), Some(b2.soft_target_obj_ptr));
    assert_eq!(eval_out_ptr(IDX_GET_PLAYER_ANCESTOR_58, &b2, 0), Some(b2.ancestor_58_ptr));
    assert_eq!(eval_out_ptr(IDX_GET_PLAYER_ANCESTOR_6D33, &b2, 0), Some(b2.ancestor_6d33_ptr));

    assert_eq!(eval_out_ptr(IDX_COMP_ANCESTOR_75, &b2, b2.p1_ptr as usize), Some(b2.occupied_ship_ptr));
    assert_eq!(eval_out_ptr(IDX_COMP_ANCESTOR_75, &b2, 0x9999), None);
    assert_eq!(eval_out_ptr(IDX_COMP_ANCESTOR_58, &b2, b2.p1_ptr as usize), Some(b2.ancestor_58_ptr));
    assert_eq!(eval_out_ptr(IDX_COMP_ANCESTOR_58, &b2, 0x9999), None);

    assert_eq!(eval_predicate(IDX_PLAYER_IS_SEATED, &b2, 0, None), Some(1));
    assert_eq!(
        eval_predicate(IDX_IS_CAM_OR_PLAYER_SHIP, &b2, b2.occupied_ship_ptr as usize, Some(false)),
        Some(0)
    );
    assert_eq!(
        eval_predicate(IDX_IS_CAM_OR_PLAYER_SHIP, &b2, b2.occupied_ship_ptr as usize, Some(true)),
        Some(0)
    );
    assert_eq!(
        eval_predicate(IDX_IS_CAM_OR_PLAYER_SHIP, &b2, b2.p1_occupied_ship_ptr as usize, Some(true)),
        Some(1)
    );
    assert_eq!(
        eval_predicate(IDX_OWNED_BY_PLAYER_OR_SHIP, &b2, b2.occupied_ship_ptr as usize, None),
        Some(1)
    );
    assert_eq!(
        eval_predicate(IDX_OWNED_BY_PLAYER_OR_SHIP, &b2, b2.p1_occupied_ship_ptr as usize, None),
        Some(0)
    );
    // Co-op shared faction: p1's ship owned by g_PlayerFaction must still return 1 for 0x6defa0.
    let coop_b2 = PresBinding { p1_ship_player_owned: true, ..b2 };
    assert_eq!(
        eval_predicate(IDX_OWNED_BY_PLAYER_OR_SHIP, &coop_b2, coop_b2.p1_occupied_ship_ptr as usize, None),
        Some(1)
    );
    assert_eq!(eval_predicate(IDX_OWNED_BY_PLAYER_OR_SHIP, &b2, 0x7777, None), None);
    assert_eq!(eval_predicate(IDX_SHOULD_RENDER_FOR_PLAYER, &b2, b2.ancestor_54_ptr as usize, None), Some(1));
    assert_eq!(eval_predicate(IDX_WEAPON_AIM_INDICATOR, &b2, 0x8888, None), Some(0));
    // A company of its own (7) beside the simulation's player faction (3): its own things and its seat's ship are its
    // own, player 1's are not, anybody else's is X4's question.
    let company = [(7, false), (3, false), (3, true), (9, true), (9, false)];
    assert_eq!(
        company.map(|(owner, occupied)| owned_by_company(7, 3, owner, occupied)),
        [Some(1), Some(0), Some(1), Some(1), None]
    );
    // Active per-slot flight control lets 0x81bb50 run normally instead of suppressing aim indicator.
    let fc_b2 = PresBinding { input_flight_control: 1, ..b2 };
    assert_eq!(eval_predicate(IDX_WEAPON_AIM_INDICATOR, &fc_b2, 0x8888, None), None);

    // Own-ship visibility respects override flags, F2/F3 external camera mode, and app state flag 0x400.
    assert!(!eval_show_own(false, 0, 0, true));
    assert!(eval_show_own(false, 0, 0, false));
    assert!(!eval_show_own(false, 0, 0x400, false));
    assert!(eval_show_own(false, 1, 0x400, true));
    assert!(eval_show_own(true, 0, 0x400, true));

    for site in [
        IDX_ENTITY_FORWARD_CONTROLLED,
        IDX_ENTITY_CONTROLLED_OR_PARENT,
        IDX_WALKABLE_ROOM,
        IDX_COMP_PARENT_CHECK,
        IDX_GET_LOCAL_TRANSFORM,
        IDX_ANCESTOR_TRANSFORM_CHECK,
    ] {
        assert_eq!(redirect_player_rcx(site, &b2, b2.p1_ptr as usize), Some(b2.pk_ptr as usize));
        assert_eq!(redirect_player_rcx(site, &b2, 0x5555), None);
    }

    // Mid-function evaluators redirect only exact p1_ptr matches and preserve null/non-player values.
    assert_eq!(eval_mid_player_or(&b2, b2.p1_ptr as usize), b2.pk_ptr as usize);
    assert_eq!(eval_mid_player_or(&b2, 0), 0);
    assert_eq!(eval_mid_player_or(&b2, 0x5555), 0x5555);
    assert_eq!(eval_mid_parent_or(&b2, b2.p1_ptr as usize), Some(b2.parent_ptr as usize));
    assert_eq!(eval_mid_parent_or(&b2, 0x5555), None);
    // Seated Client 2 (control_position=7 != standing_pos=3) forces mismatch against frozen p1_pos=3 -> 2.
    assert_eq!(
        eval_mid_standing_cmp(&b2, b2.p1_ptr as usize, b2.standing_position, b2.p1_control_position),
        2
    );
    // Standing Client 2 (control_position=7 == standing_pos=7) forces equality against frozen p1_pos=9 -> 9.
    assert_eq!(eval_mid_standing_cmp(&b2, b2.p1_ptr as usize, 7, 9), 9);
    // Non-player pointer passes standing_pos through untouched.
    assert_eq!(eval_mid_standing_cmp(&b2, 0x5555, 7, 9), 7);
}

/// Docking guidance hooks respect `!slot_walking`, `PlayerIfControlled`, and P1 vs P2 autopilot isolation.
#[test]
fn docking_guidance_hooks_isolate_autopilot_and_on_foot_state() {
    let b2 = sample_client2_binding();

    // `!slot_walking` gate suppresses controlled_ship_ptr when a guest is on foot inside its own ship.
    assert_eq!(resolve_controlled_ship(false, true, 0x2200_0000), 0x2200_0000);
    assert_eq!(resolve_controlled_ship(true, true, 0x2200_0000), 0);
    assert_eq!(resolve_controlled_ship(false, false, 0x2200_0000), 0);

    // M17 (`0x5365d5`) redirects p1 -> pk when seated in a controlled ship, or 0 when on foot.
    assert_eq!(eval_mid_player_if_controlled(&b2, b2.p1_ptr as usize), b2.pk_ptr as usize);
    let on_foot = PresBinding { slot_walking: true, controlled_ship_ptr: 0, ..b2 };
    assert_eq!(eval_mid_player_if_controlled(&on_foot, on_foot.p1_ptr as usize), 0);
    assert_eq!(eval_mid_player_if_controlled(&b2, 0), 0);
    assert_eq!(eval_mid_player_if_controlled(&b2, 0x5555), 0x5555);

    // `player_can_show_docking_guidance` (`0x7304b0`) serves pre-evaluated Client-2 status for p1 or pk,
    // and enforces `autopilot_target == 0`.
    assert_eq!(eval_predicate(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE, &b2, b2.p1_ptr as usize, None), Some(1));
    assert_eq!(eval_predicate(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE, &b2, b2.pk_ptr as usize, None), Some(1));
    assert_eq!(eval_predicate(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE, &b2, 0x5555, None), None);
    let p2_auto = PresBinding { autopilot_target: 0x9999, can_show_docking_guidance: 1, ..b2 };
    assert_eq!(
        eval_predicate(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE, &p2_auto, p2_auto.p1_ptr as usize, None),
        Some(0)
    );
    let no_dock = PresBinding { can_show_docking_guidance: 0, ..b2 };
    assert_eq!(
        eval_predicate(IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE, &no_dock, no_dock.p1_ptr as usize, None),
        Some(0)
    );

    // Frame-thread pre-evaluation: P1 autopilot ON + P2 autopilot OFF temporarily clears P1's word and restores it.
    let p1_auto = Cell::new(0x1234_5678u64);
    let eval_calls = Cell::new(0u32);
    let got = eval_docking_guidance_with_autopilot(
        b2.occupied_ship_ptr,
        0,
        || Some(p1_auto.get()),
        |v| p1_auto.set(v),
        || {
            eval_calls.set(eval_calls.get() + 1);
            assert_eq!(p1_auto.get(), 0, "0x7304b0 must observe 0 autopilot while evaluating manual P2");
            1
        },
    );
    assert_eq!(got, 1);
    assert_eq!(eval_calls.get(), 1);
    assert_eq!(p1_auto.get(), 0x1234_5678, "P1 autopilot word must be restored after pre-evaluation");

    // P1 autopilot OFF + P2 autopilot OFF evaluates directly without writing P1's global.
    let p1_zero = Cell::new(0u64);
    let writes = Cell::new(0u32);
    let got_off = eval_docking_guidance_with_autopilot(
        b2.occupied_ship_ptr,
        0,
        || Some(p1_zero.get()),
        |v| {
            writes.set(writes.get() + 1);
            p1_zero.set(v);
        },
        || 1,
    );
    assert_eq!(got_off, 1);
    assert_eq!(writes.get(), 0);

    // P2 autopilot ON short-circuits to 0 without invoking X4 or touching P1's autopilot word.
    let got_p2_auto = eval_docking_guidance_with_autopilot(
        b2.occupied_ship_ptr,
        0xabcd,
        || panic!("must not read P1 autopilot when P2 autopilot is active"),
        |_| panic!("must not write P1 autopilot when P2 autopilot is active"),
        || panic!("must not call 0x7304b0 when P2 autopilot is active"),
    );
    assert_eq!(got_p2_auto, 0);

    // No occupied ship short-circuits to 0 without invoking X4.
    let got_no_ship = eval_docking_guidance_with_autopilot(
        0,
        0,
        || panic!("must not read P1 autopilot without an occupied ship"),
        |_| panic!("must not write P1 autopilot without an occupied ship"),
        || panic!("must not call 0x7304b0 without an occupied ship"),
    );
    assert_eq!(got_no_ship, 0);
}

/// Mode 1 shadow-verify counters accurately accumulate checks and disagreements and reset cleanly.
#[test]
fn verify_counters_track_matches_and_diffs() {
    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);

    record_verify(IDX_GET_PLAYER_SOFT_TARGET, true);
    record_verify(IDX_GET_PLAYER_SOFT_TARGET, true);
    record_verify(IDX_PLAYER_IS_SEATED, false);
    assert_eq!(verify_checked(), 3);
    assert_eq!(verify_diffs(), 1);

    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);
}

/// A stand-in for `0x3d8cd0`: every argument leaves its own decimal digit.
extern "C" fn seven_digits(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize) -> usize {
    [a, b, c, d, e, f, g].iter().fold(0, |sum, one| sum * 10 + one)
}

/// A stand-in for `0x7461c0`: true when the time came in `xmm2` with the four others in their places.
extern "C" fn timed_whole(a: usize, b: usize, time: f64, d: usize, e: usize) -> usize {
    usize::from((a, b, d, e) == (1, 2, 4, 5) && time.to_bits() == 4_641.89_f64.to_bits())
}

/// The seventh argument of `0x3d8cd0` and the time of `0x7461c0` reach X4 as its caller gave them.
#[test]
fn x4_gets_the_seventh_argument_and_the_time() {
    assert_eq!(through7(seven_digits, IDX_ANCESTOR_TRANSFORM_CHECK, [1, 2, 3, 4, 5, 6, 7]), 1_234_567);
    assert_eq!(through7(seven_digits, IDX_ANCESTOR_TRANSFORM_CHECK, [1, 2, 3, 4, 5, 6, 0]), 1_234_560);
    assert_eq!(through_timed(timed_whole, IDX_GET_LOCAL_TRANSFORM, 1, 2, 4_641.89, 4, 5), 1);
    assert_eq!(SPECS[IDX_ANCESTOR_TRANSFORM_CHECK].arity, 7);
}
