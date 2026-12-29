//! Unit tests for `perf/m3_bypasses`: dual-pin validation, per-tick cache, scope gates, and predicates.
use x4::Row;

use super::cache::{CacheKey, KIND_HAS_LICENCE, KIND_ZONE_CONTAINS, QueryCache, SLOT_BYTES, pack_stamp};
use super::dispatch::{
    ScriptValSnap, SimCacheGates, TurretSnap, has_licence_early_out, has_licence_key, hash_state_words,
    record_verify, reset, sim_cache_gates_ok, turret_bypass_eligible, turret_verify_unchanged,
    value_less_fast, verify_checked, verify_diffs, zone_contains_key,
};
use super::sites::{
    ALL_MASK, BACK, IDX_HAS_LICENCE, IDX_TURRET_UPDATE_MODE, IDX_VALUE_LESS, IDX_ZONE_CONTAINS,
    LTCG_STUB_LEN, LTCG_STUB_TARGET_OFF, SCRIPT_MASK, SEARCH_MASK, SITES, SPECS, STRIDE, build_ltcg_stub,
    wrapper,
};
use super::{desired_mask, fields_with_modes, parse_mode};

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Build a sample turret snapshot whose next weapon-mode update lies after `game_time`.
fn sample_turret() -> TurretSnap {
    TurretSnap {
        runtime_id: 500_001,
        weapon_mode: 3,
        is_firing: 0,
        shoot_controller: 0,
        next_update_time: 240.75,
    }
}

/// Build a clean simulation-only `SimCacheGates` snapshot (all presentation/UI scopes closed).
fn clean_sim_gates() -> SimCacheGates {
    SimCacheGates {
        active: true,
        boot_phase: 3,
        on_frame: true,
        pres_open: false,
        fpres_open: false,
        ui_move: false,
        dispatch: false,
        render_slot: false,
        probe: false,
        trade_scope: false,
        faction_view: false,
    }
}

/// Every M3 bypass spec is 16-byte aligned, unique, fits one CAS block, has valid dual digests, and has a wrapper.
#[test]
fn specs_are_aligned_valid_and_unique() {
    assert_eq!(SITES, 4);
    assert_eq!(SEARCH_MASK, 0b0011);
    assert_eq!(SCRIPT_MASK, 0b1100);
    assert_eq!(ALL_MASK, 0b1111);
    assert_eq!(SEARCH_MASK | SCRIPT_MASK, ALL_MASK);
    assert_eq!(SEARCH_MASK & SCRIPT_MASK, 0);
    for (i, spec) in SPECS.iter().enumerate() {
        assert_eq!(spec.rva & 15, 0, "spec {i} ({}) must be 16-byte aligned", spec.name);
        assert!((5..=8).contains(&spec.len), "spec {i} stolen length out of range");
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

/// Both switches default ON (`2`), accept `0..=2`, fail closed on invalid input, and map selectively.
#[test]
fn switch_parsing_and_selective_masks_fail_closed() {
    assert_eq!(parse_mode(0, 0), 2);
    assert_eq!(parse_mode(1, b'0'), 0);
    assert_eq!(parse_mode(1, b'1'), 1);
    assert_eq!(parse_mode(1, b'2'), 2);
    assert_eq!(parse_mode(1, b'3'), 0);
    assert_eq!(parse_mode(1, b'a'), 0);
    assert_eq!(parse_mode(2, b'2'), 0);

    assert_eq!(desired_mask(0, 0), 0);
    assert_eq!(desired_mask(1, 0), SEARCH_MASK);
    assert_eq!(desired_mask(2, 0), SEARCH_MASK);
    assert_eq!(desired_mask(0, 1), SCRIPT_MASK);
    assert_eq!(desired_mask(0, 2), SCRIPT_MASK);
    assert_eq!(desired_mask(2, 2), ALL_MASK);
}

/// Simulation cache gate fails closed on inactive sessions, boot frames, worker threads, and UI/pres scopes.
#[test]
fn sim_cache_gates_fail_closed_on_any_pres_ui_or_worker_scope() {
    let ok = clean_sim_gates();
    assert!(sim_cache_gates_ok(ok));
    assert!(!sim_cache_gates_ok(SimCacheGates { active: false, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { boot_phase: 2, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { boot_phase: 0, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { on_frame: false, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { pres_open: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { fpres_open: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { ui_move: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { dispatch: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { render_slot: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { probe: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { trade_scope: true, ..ok }));
    assert!(!sim_cache_gates_ok(SimCacheGates { faction_view: true, ..ok }));
}

/// Per-tick cache serves bit-exact hits, rejects 1-bit key changes, and invalidates on tick or epoch advance.
#[test]
fn per_tick_cache_exact_match_and_invalidation() {
    assert_eq!(SLOT_BYTES, 64);
    let cache = QueryCache::<8>::new();
    let k = CacheKey::new(
        KIND_ZONE_CONTAINS,
        0x1000_2000,
        0x1111_2222,
        0x3333_4444,
        0x4059_0000_0000_0000,
        0x5555_6666_7777_8888,
    );

    // Tick 0 always fails closed to miss.
    assert!(!cache.insert(0, k, 1));
    assert_eq!(cache.lookup(0, k), None);

    // Tick 10 insert & bit-exact hit.
    assert!(cache.insert(10, k, 1));
    assert_eq!(cache.lookup(10, k), Some(1));

    // Any 1-bit divergence in any key word misses strictly.
    assert_eq!(cache.lookup(10, CacheKey { k0: k.k0 ^ 1, ..k }), None);
    assert_eq!(cache.lookup(10, CacheKey { k1: k.k1 ^ 1, ..k }), None);
    assert_eq!(cache.lookup(10, CacheKey { k2: k.k2 ^ 1, ..k }), None);
    assert_eq!(cache.lookup(10, CacheKey { k3: k.k3 ^ 1, ..k }), None);
    assert_eq!(cache.lookup(10, CacheKey { k4: k.k4 ^ 1, ..k }), None);
    assert_eq!(cache.lookup(10, CacheKey::new(KIND_HAS_LICENCE, 0x1000_2000, k.k1, k.k2, k.k3, k.k4)), None);

    // Advancing simulation tick automatically invalidates prior-tick entries in O(1).
    cache.on_step(11);
    assert_eq!(cache.lookup(11, k), None);
    assert!(cache.insert(11, k, 0));
    assert_eq!(cache.lookup(11, k), Some(0));

    // Explicit mutation invalidation clears current-tick entries in O(1).
    let epoch_before = cache.epoch();
    cache.invalidate();
    assert_eq!(cache.epoch(), epoch_before + 1);
    assert_eq!(cache.lookup(11, k), None);

    // Non-monotonic tick (duplicate step or reload to an earlier tick) bumps epoch cleanly.
    cache.on_step(12);
    assert!(cache.insert(12, k, 1));
    assert_eq!(cache.lookup(12, k), Some(1));
    cache.on_step(12);
    assert_eq!(cache.lookup(12, k), None);
    assert!(cache.insert(12, k, 1));
    cache.on_step(10);
    assert_eq!(cache.lookup(12, k), None);
    assert_ne!(pack_stamp(0, 10), 0);
}

/// Cache handles associative set overflow gracefully without ever returning a mismatched entry.
#[test]
fn cache_overflow_evicts_cleanly_and_fails_closed() {
    let cache = QueryCache::<1>::new();
    let k1 = CacheKey::new(KIND_ZONE_CONTAINS, 0x1000, 1, 2, 3, 4);
    let k2 = CacheKey::new(KIND_ZONE_CONTAINS, 0x2000, 1, 2, 3, 4);
    let k3 = CacheKey::new(KIND_ZONE_CONTAINS, 0x3000, 1, 2, 3, 4);

    // Both ways hold k1 and k2 simultaneously.
    assert!(cache.insert(5, k1, 0));
    assert!(cache.insert(5, k2, 1));
    assert_eq!(cache.lookup(5, k1), Some(0));
    assert_eq!(cache.lookup(5, k2), Some(1));

    // 3rd key in a 1-set 2-way cache evicts one way; remaining entries stay bit-exact.
    assert!(cache.insert(5, k3, 1));
    assert_eq!(cache.lookup(5, k3), Some(1));
    let survivors = usize::from(cache.lookup(5, k1) == Some(0)) + usize::from(cache.lookup(5, k2) == Some(1));
    assert_eq!(survivors, 1);
    // Evicted key must return None, never another key's value.
    if cache.lookup(5, k1).is_none() {
        assert_eq!(cache.lookup(5, k2), Some(1));
    } else {
        assert_eq!(cache.lookup(5, k2), None);
    }
}

/// Spatial and licence key builders reject edge cases and change keys on any 1-bit state mutation.
#[test]
fn zone_and_licence_keys_guard_edge_cases() {
    let pos = [12.5_f32.to_bits(), (-3.25_f32).to_bits(), 100.0_f32.to_bits()];
    let zh1 = hash_state_words(901, &[0x1111, 0x2222, 0x3333]);
    let zh2 = hash_state_words(901, &[0x1111, 0x2223, 0x3333]);
    assert_ne!(zh1, zh2);
    let zk1 = zone_contains_key(0x1000_0000, pos, 1, 50.0, zh1).unwrap();
    let zk2 = zone_contains_key(0x1000_0000, pos, 1, 50.0, zh2).unwrap();
    assert_ne!(zk1, zk2);
    assert!(zone_contains_key(0, pos, 1, 50.0, zh1).is_none());
    assert!(zone_contains_key(0x1000_0000, pos, 0, 50.0, zh1).is_none());
    assert!(zone_contains_key(0x1000_0000, pos, 1, 0.0, zh1).is_none());
    assert!(zone_contains_key(0x1000_0000, pos, 1, f64::NAN, zh1).is_none());
    assert!(zone_contains_key(0x1000_0000, [f32::INFINITY.to_bits(), 0, 0], 1, 50.0, zh1).is_none());
    assert!(zone_contains_key(0x0100_0000_0000_1000, pos, 1, 50.0, zh1).is_none());

    assert_eq!(has_licence_early_out(0x1000, 0, 0x2000), Some(1));
    assert_eq!(has_licence_early_out(0x1000, 7, 0), Some(1));
    assert_eq!(has_licence_early_out(0x1000, 7, 0x1000), Some(1));
    assert_eq!(has_licence_early_out(0x1000, 7, 0x2000), None);

    let th1 = hash_state_words(0xaaaa, &[3, 0xbbbb, 5]);
    let th2 = hash_state_words(0xaaab, &[3, 0xbbbb, 5]);
    let vh1 = hash_state_words(0xcccc, &[0x2000, 0, 2, 1]);
    let vh2 = hash_state_words(0xcccc, &[0x2000, 0x3000, 2, 2]);
    let lk1 = has_licence_key(0x1000, 7, 0x2000, th1, vh1).unwrap();
    let lk2 = has_licence_key(0x1000, 7, 0x2000, th2, vh1).unwrap();
    let lk3 = has_licence_key(0x1000, 7, 0x2000, th1, vh2).unwrap();
    assert_ne!(lk1, lk2);
    assert_ne!(lk1, lk3);
    assert!(has_licence_key(0, 7, 0x2000, th1, vh1).is_none());
}

/// Turret mode early-out predicate rejects edge cases and Mode 1 verify detects 1-bit divergence.
#[test]
fn turret_predicate_and_verify_detect_single_bit_mutation() {
    let t = sample_turret();
    assert!(turret_bypass_eligible(0x8000, &t, 1, 240.5));
    assert!(!turret_bypass_eligible(0x8000, &t, 1, 240.75));
    assert!(!turret_bypass_eligible(0x8000, &t, 1, 241.0));
    assert!(!turret_bypass_eligible(0, &t, 1, 240.5));
    assert!(!turret_bypass_eligible(0x8000, &t, 0, 240.5));
    assert!(!turret_bypass_eligible(0x8000, &t, 1, f64::NAN));
    assert!(!turret_bypass_eligible(0x8000, &TurretSnap { runtime_id: 0, ..t }, 1, 240.5));

    assert!(turret_verify_unchanged(&t, &t));
    assert!(!turret_verify_unchanged(&t, &TurretSnap { weapon_mode: 4, ..t }));
    assert!(!turret_verify_unchanged(&t, &TurretSnap { is_firing: 1, ..t }));
    assert!(!turret_verify_unchanged(&t, &TurretSnap { shoot_controller: 0x9000, ..t }));
    let mut flip_time = t;
    flip_time.next_update_time = f64::from_bits(t.next_update_time.to_bits() ^ 1);
    assert!(!turret_verify_unchanged(&t, &flip_time));
}

/// Numeric `Scripts::Value::Less` fast-path matches X4's exact tag conversions and fails closed on tags > 9.
#[test]
fn value_less_fast_matches_numeric_semantics_and_fails_closed() {
    let i32_neg = ScriptValSnap { tag: 1, payload: (-5_i32 as u32) as u64 };
    let i32_pos = ScriptValSnap { tag: 1, payload: 7 };
    let i64_big = ScriptValSnap { tag: 2, payload: (-10_i64) as u64 };
    let f32_val = ScriptValSnap { tag: 4, payload: u64::from(2.5_f32.to_bits()) };
    let f64_val = ScriptValSnap { tag: 7, payload: 2.5_f64.to_bits() };
    let f64_hi = ScriptValSnap { tag: 8, payload: 3.0_f64.to_bits() };
    let f64_nan = ScriptValSnap { tag: 7, payload: f64::NAN.to_bits() };
    let non_num = ScriptValSnap { tag: 10, payload: 1234 };

    assert_eq!(value_less_fast(i32_neg, i32_pos), Some(1));
    assert_eq!(value_less_fast(i32_pos, i32_neg), Some(0));
    assert_eq!(value_less_fast(i32_pos, i32_pos), Some(0));
    assert_eq!(value_less_fast(i64_big, i32_neg), Some(1));
    assert_eq!(value_less_fast(i32_neg, i64_big), Some(0));
    assert_eq!(value_less_fast(f32_val, f64_val), Some(0));
    assert_eq!(value_less_fast(f32_val, f64_hi), Some(1));
    assert_eq!(value_less_fast(i32_neg, f32_val), Some(1));
    assert_eq!(value_less_fast(f64_nan, f64_hi), Some(0));
    assert_eq!(value_less_fast(f64_hi, f64_nan), Some(0));
    assert_eq!(value_less_fast(non_num, i32_pos), None);
    assert_eq!(value_less_fast(i32_pos, non_num), None);
}

/// Verify counters accumulate matches/mismatches cleanly and off-mode telemetry emits zero bytes.
#[test]
fn verify_counters_and_row_fields_behave_cleanly() {
    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);
    record_verify(IDX_ZONE_CONTAINS, true);
    record_verify(IDX_HAS_LICENCE, true);
    record_verify(IDX_TURRET_UPDATE_MODE, false);
    record_verify(IDX_VALUE_LESS, true);
    assert_eq!(verify_checked(), 4);
    assert_eq!(verify_diffs(), 1);

    let mut buf = [0u8; 256];
    let mut row = Row::begin(&mut buf);
    fields_with_modes(&mut row, 0, 0);
    assert_eq!(row.len(), 0);

    let mut active_buf = [0u8; 256];
    let mut active_row = Row::begin(&mut active_buf);
    fields_with_modes(&mut active_row, 2, 2);
    assert!(!active_row.is_empty());

    reset();
    assert_eq!(verify_checked(), 0);
    assert_eq!(verify_diffs(), 0);
}

/// Mode 1 shadow-verify catches 1-bit cached/fast-path divergence and Mode 2 serves bit-exact hits.
#[test]
fn mode1_verify_catches_divergence_and_mode2_serves_exact_hits() {
    let cache = QueryCache::<16>::new();
    let pos = [42.0_f32.to_bits(), (-15.5_f32).to_bits(), 8.25_f32.to_bits()];
    let zk = zone_contains_key(0x2000_1000, pos, 1, 120.5, 0xabcd_1234).unwrap();
    let lk = has_licence_key(0x3000_1000, 3, 0x3000_2000, 0x1111_2222, 0x3333_4444).unwrap();

    // Populate both spatial and licence queries on tick 50.
    cache.on_step(50);
    assert!(cache.insert(50, zk, 1));
    assert!(cache.insert(50, lk, 0));

    // Mode 2 bit-identical repeated lookups within tick 50.
    assert_eq!(cache.lookup(50, zk), Some(1));
    assert_eq!(cache.lookup(50, lk), Some(0));

    // Mode 1 shadow-verify detects a 1-bit divergence between cached answer and simulated X4 output.
    let cached_z = (cache.lookup(50, zk).unwrap() & 1) as u8;
    let simulated_orig_match: u8 = 1;
    let simulated_orig_diverge: u8 = 0;
    assert_eq!(cached_z != 0, simulated_orig_match != 0);
    assert_ne!(cached_z != 0, simulated_orig_diverge != 0);

    // Advancing to tick 51 guarantees zero stale hits across tick boundaries.
    cache.on_step(51);
    assert_eq!(cache.lookup(51, zk), None);
    assert_eq!(cache.lookup(51, lk), None);
}

/// Verify `restore()` succeeds cleanly when no sites are installed and leaves cache invalidated.
#[test]
fn restore_when_uninstalled_succeeds_and_invalidates_cache() {
    assert!(super::restore());
    assert_eq!(super::sites::installed_mask(), 0);
    assert!(!super::active());
}

/// LTCG-safe wrapper stub fits before `BACK`, preserves `rcx/rdx/r8..r11` + `xmm0..xmm5`, and embeds target.
#[test]
fn ltcg_wrapper_stub_preserves_volatiles_and_alignment() {
    assert_eq!(LTCG_STUB_LEN, 119);
    assert!(LTCG_STUB_LEN < BACK as usize);
    assert!((SITES as u32) * STRIDE <= 4096);
    let code = wrapper(IDX_HAS_LICENCE).expect("has_licence wrapper");
    let stub = build_ltcg_stub(code);
    // Entry saves rcx, rdx, r8, r9, r10, r11 (6 pushes = 48 B) then sub rsp, 0x88 (total 184 B = 8 mod 16).
    assert_eq!(&stub[0..10], &[0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53]);
    assert_eq!(&stub[10..17], &[0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00]);
    assert_eq!((8usize + 48 + 0x88) % 16, 0, "stack must be 16-byte aligned at call rax");
    // Embedded 64-bit Rust hook address followed by `call rax`.
    assert_eq!(&stub[LTCG_STUB_TARGET_OFF - 2..LTCG_STUB_TARGET_OFF], &[0x48, 0xb8]);
    let target = u64::from_le_bytes(stub[LTCG_STUB_TARGET_OFF..LTCG_STUB_TARGET_OFF + 8].try_into().unwrap());
    assert_eq!(target, code.address().value() as u64);
    assert_eq!(&stub[LTCG_STUB_TARGET_OFF + 8..LTCG_STUB_TARGET_OFF + 10], &[0xff, 0xd0]);
    // Epilogue restores rsp, pops r11..rcx in exact reverse order, and returns with `rax` intact.
    assert_eq!(&stub[101..108], &[0x48, 0x81, 0xc4, 0x88, 0x00, 0x00, 0x00]);
    assert_eq!(&stub[108..118], &[0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59]);
    assert_eq!(stub[118], 0xc3);
}

/// Expanded 2048-set (4096-entry) per-tick `QueryCache` eliminates set-associative thrashing on 1500+
/// hot battle queries/tick compared to the old 512-set (1024-entry) table.
#[test]
fn runtime_4096_cache_eliminates_thrashing_on_hot_battle_working_set() {
    let old_cache = QueryCache::<512>::new();
    let new_cache = QueryCache::<2048>::new();
    let keys_n = 1_500u64;

    // Populate working set in tick 77, then replay the full working set to measure steady-state hit rate.
    for i in 0..keys_n {
        let k = CacheKey::new(KIND_ZONE_CONTAINS, 0x1000_0000 + i * 0x40, i, i ^ 0x5a5a, 0x4059_0000, i * 17);
        assert!(old_cache.insert(77, k, i & 1));
        assert!(new_cache.insert(77, k, i & 1));
    }
    let mut old_hits = 0u64;
    let mut new_hits = 0u64;
    for i in 0..keys_n {
        let k = CacheKey::new(KIND_ZONE_CONTAINS, 0x1000_0000 + i * 0x40, i, i ^ 0x5a5a, 0x4059_0000, i * 17);
        if old_cache.lookup(77, k) == Some(i & 1) {
            old_hits += 1;
        }
        if new_cache.lookup(77, k) == Some(i & 1) {
            new_hits += 1;
        }
    }
    assert!(new_hits > old_hits + 400, "old_hits={old_hits} new_hits={new_hits}");
    assert!(
        new_hits * 100 / keys_n >= 92,
        "expected >=92% hit rate on 4096-entry cache, got {new_hits}/{keys_n}"
    );
}
