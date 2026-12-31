//! Unit tests for `perf/oos_stride`: dual-pin invariants, LTCG stub, `X4MP_AI_BUDGET`, and 14-bucket spikes.
use x4::Row;

use super::dispatch::{
    MAX_OOS_CANDIDATES, SLOT_BCACHE, SLOT_BODY, SLOT_CL, SLOT_CONV, SLOT_ECO, SLOT_EV, SLOT_GATE, SLOT_MD_AI,
    SLOT_PHYS, SLOT_PREB, SLOT_PUB, SLOT_REL, SLOT_SWAP, SpikeBreakdown, TIMED_SLOTS, WakeCandidate,
    adaptive_defer_spread, deferred_wake_time, deferred_wake_time_spread, evaluate_step, parent_cache_slot,
    reset, sanitize_step_dt, sort_wake_candidates, spike_count, spike_last, spike_max_us,
};
use super::sites::{
    AI_BUDGET_MASK, ALL_MASK, BACK, COUNTED_MASK, IDX_PHYS_STEP, LTCG_STUB_LEN, LTCG_STUB_TARGET_OFF,
    OOS_MASK, SITES, SPECS, SPIKE_MASK, STRIDE, WAKE_ERASE_DIGEST, WAKE_ERASE_RVA, build_ltcg_stub, wrapper,
};
use super::{
    DEFAULT_AI_BUDGET, DEFAULT_SPIKE_THRESHOLD_US, desired_mask, parse_ai_budget, parse_spike_threshold_us,
};

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Every OOS stride, AI budget, and spike-logger site is 16-byte aligned, unique, fits one page, and dual-pinned.
#[test]
fn specs_are_aligned_valid_unique_and_fit_single_page() {
    assert_eq!(SITES, 15);
    assert_eq!(OOS_MASK, 0x0003);
    assert_eq!(AI_BUDGET_MASK, 0x0011);
    assert_eq!(SPIKE_MASK, 0x7ffc);
    assert_eq!(ALL_MASK, 0x7fff);
    assert_eq!(OOS_MASK | SPIKE_MASK, ALL_MASK);
    assert_eq!(OOS_MASK & SPIKE_MASK, 0);
    assert_eq!(COUNTED_MASK & (OOS_MASK | AI_BUDGET_MASK), 0);
    assert_eq!((COUNTED_MASK, SPECS[IDX_PHYS_STEP].name), (1 << IDX_PHYS_STEP, "physics_step"));
    assert_eq!(WAKE_ERASE_RVA & 15, 0);
    assert!(WAKE_ERASE_RVA < 0x1bc_1000);
    assert!(is_sha256_hex(WAKE_ERASE_DIGEST));
    assert!((SITES as u32) * STRIDE <= 4096);
    assert!(LTCG_STUB_LEN < BACK as usize);
    for (i, spec) in SPECS.iter().enumerate() {
        assert_eq!(spec.rva & 15, 0, "spec {i} ({}) must be 16-byte aligned", spec.name);
        assert!(spec.rva < 0x1bc_1000, "spec {i} ({}) must lie in .text", spec.name);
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

/// LTCG stub embeds the 64-bit hook address at `LTCG_STUB_TARGET_OFF` and ends with `ret` (`0xc3`).
#[test]
fn ltcg_stub_encodes_target_and_ret() {
    let code = wrapper(0).expect("wake_insert wrapper");
    let stub = build_ltcg_stub(code);
    assert_eq!(stub.len(), LTCG_STUB_LEN);
    assert_eq!(stub[LTCG_STUB_LEN - 1], 0xc3);
    let mut ptr_bytes = [0u8; 8];
    ptr_bytes.copy_from_slice(&stub[LTCG_STUB_TARGET_OFF..LTCG_STUB_TARGET_OFF + 8]);
    assert_eq!(u64::from_le_bytes(ptr_bytes), code.address().value() as u64);
}

/// `X4MP_SPIKE_LOG` defaults OFF (`0`), `X4MP_AI_BUDGET` defaults ON (`2`, `160`) with `=0` disable, and masks stay selective.
#[test]
fn switch_parsing_and_selective_masks() {
    assert_eq!(parse_spike_threshold_us(b""), 0);
    assert_eq!(parse_spike_threshold_us(b"0"), 0);
    assert_eq!(parse_spike_threshold_us(b"1"), DEFAULT_SPIKE_THRESHOLD_US);
    assert_eq!(parse_spike_threshold_us(b"4"), 0);
    assert_eq!(parse_spike_threshold_us(b"5"), 5_000);
    assert_eq!(parse_spike_threshold_us(b"25"), 25_000);
    assert_eq!(parse_spike_threshold_us(b"10000"), 10_000_000);
    assert_eq!(parse_spike_threshold_us(b"10001"), 0);
    assert_eq!(parse_spike_threshold_us(b"abc"), 0);

    assert_eq!(parse_ai_budget(b""), (2, DEFAULT_AI_BUDGET));
    assert_eq!(parse_ai_budget(b"0"), (0, 0));
    assert_eq!(parse_ai_budget(b"1"), (1, DEFAULT_AI_BUDGET));
    assert_eq!(parse_ai_budget(b"2"), (2, DEFAULT_AI_BUDGET));
    assert_eq!(parse_ai_budget(b"19"), (0, 0));
    assert_eq!(parse_ai_budget(b"20"), (2, 20));
    assert_eq!(parse_ai_budget(b"250"), (2, 250));
    assert_eq!(parse_ai_budget(b"2000"), (2, 2000));
    assert_eq!(parse_ai_budget(b"2001"), (0, 0));
    assert_eq!(parse_ai_budget(b"abc"), (0, 0));

    assert_eq!(desired_mask(0, 0, 0), 0);
    assert_eq!(desired_mask(1, 0, 0), OOS_MASK);
    assert_eq!(desired_mask(0, 25_000, 0), SPIKE_MASK);
    assert_eq!(desired_mask(0, 0, parse_ai_budget(b"").0), AI_BUDGET_MASK);
    assert_eq!(desired_mask(0, 0, parse_ai_budget(b"2").0), AI_BUDGET_MASK);
    assert_eq!(desired_mask(0, 0, parse_ai_budget(b"0").0), 0);
    assert_eq!(desired_mask(2, 25_000, 2), ALL_MASK);
}

/// Normal ticks emit nothing; spike ticks emit exact 14-bucket breakdowns isolating `s4_md_ai` and `s9a..s9e`.
#[test]
fn spike_logger_gates_normal_ticks_and_formats_fourteen_buckets() {
    reset();
    let normal_ns = [500_000u64; TIMED_SLOTS];
    assert!(evaluate_step(100, 14_500, DEFAULT_SPIKE_THRESHOLD_US, normal_ns, false).is_none());
    assert_eq!(spike_count(), 0);

    let mut tick_438 = [0u64; TIMED_SLOTS];
    tick_438[SLOT_EV] = 1_000_000;
    tick_438[SLOT_CL] = 2_000_000;
    tick_438[SLOT_REL] = 100_000;
    tick_438[SLOT_MD_AI] = 148_000_000;
    tick_438[SLOT_ECO] = 500_000;
    tick_438[SLOT_CONV] = 200_000;
    tick_438[SLOT_SWAP] = 22_000_000;
    tick_438[SLOT_PREB] = 400_000;
    tick_438[SLOT_BODY] = 300_000;
    tick_438[SLOT_PHYS] = 500_000;
    tick_438[SLOT_BCACHE] = 1_500_000;
    tick_438[SLOT_PUB] = 600_000;
    tick_438[SLOT_GATE] = 2_200_000;
    let b438 =
        evaluate_step(438, 180_000, DEFAULT_SPIKE_THRESHOLD_US, tick_438, false).expect("tick 438 spike");
    assert_eq!(b438.s4_md_ai, 148_000);
    assert_eq!(b438.s9a_swap, 22_000);
    assert_eq!(b438.s9c_bcache, 1_500);
    assert_eq!(b438.s9d_pub, 600);
    assert_eq!(b438.s9e_gate, 2_200);
    assert_eq!(b438.s9_other, 700);
    assert_eq!(spike_count(), 1);
    assert_eq!(spike_max_us(), 180_000);
    assert_eq!(spike_last(), (438, 180_000));

    let mut buf = [0u8; 448];
    let len = b438.format_line(&mut buf);
    let line = core::str::from_utf8(&buf[..len]).expect("utf8 spike line");
    assert!(line.starts_with("NATIVE_GATE SPIKE tick=438 sim_us=180000 "));
    assert!(line.contains("s4_md_ai=148000"));
    assert!(line.contains("s9a_swap=22000"));
    assert!(line.contains("s9c_bcache=1500"));
    assert!(line.contains("s9d_pub=600"));
    assert!(line.contains("s9e_gate=2200"));
    assert!(line.contains("s9_other=700\n"));

    let mut row_buf = [0u8; 192];
    let mut row = Row::begin(&mut row_buf);
    let snap = SpikeBreakdown::from_ns(438, 180_000, tick_438);
    row.u64("tick", snap.tick).u64("s9e", snap.s9e_gate);
    assert!(row.fits());
    reset();
}

/// Canonical step `dt` sanitization preserves dynamic-rate and SETA `dt` values and falls back on `<= 0`/NaN.
#[test]
fn canonical_step_dt_sanitization_handles_dynamic_rate_and_seta() {
    let fallback: f64 = 1.0 / 60.0;
    assert_eq!(sanitize_step_dt(1.0 / 60.0).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(1.0 / 30.0).to_bits(), (1.0 / 30.0f64).to_bits());
    assert_eq!(sanitize_step_dt(6.0 / 30.0).to_bits(), (6.0 / 30.0f64).to_bits());
    assert_eq!(sanitize_step_dt(0.0).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(-0.01).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(f64::NAN).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(f64::INFINITY).to_bits(), fallback.to_bits());
}

/// `X4MP_AI_BUDGET` candidate sort produces identical order regardless of RB-tree pointer order, and spreads evenly.
#[test]
fn ai_budget_sort_is_permutation_invariant_and_spreads_excess_wakes() {
    let t0 = 90.0f64.to_bits();
    let t1 = 90.016f64.to_bits();
    let mut pc1 = [
        WakeCandidate { wake_bits: t1, entity_key: 30, ctx_ptr: 0x1000, node_ptr: 0x10 },
        WakeCandidate { wake_bits: t0, entity_key: 99, ctx_ptr: 0x2000, node_ptr: 0x20 },
        WakeCandidate { wake_bits: t0, entity_key: 12, ctx_ptr: 0x3000, node_ptr: 0x30 },
        WakeCandidate { wake_bits: t1, entity_key: 5, ctx_ptr: 0x4000, node_ptr: 0x40 },
    ];
    let mut pc2 = [pc1[3], pc1[1], pc1[0], pc1[2]];
    sort_wake_candidates(&mut pc1);
    sort_wake_candidates(&mut pc2);
    for (a, b) in pc1.iter().zip(pc2.iter()) {
        assert_eq!((a.wake_bits, a.entity_key), (b.wake_bits, b.entity_key));
    }
    assert_eq!(pc1[0].entity_key, 12);
    assert_eq!(pc1[1].entity_key, 99);
    assert_eq!(pc1[2].entity_key, 5);
    assert_eq!(pc1[3].entity_key, 30);

    let dt = 1.0 / 60.0;
    let w0 = deferred_wake_time(90.0, dt, 0);
    let w7 = deferred_wake_time(90.0, dt, 7);
    let w8 = deferred_wake_time(90.0, dt, 8);
    assert!(w0 > 90.0 && w7 > w0);
    assert_eq!(w0.to_bits(), w8.to_bits());

    // Capacity matches MAX_WAKE_WALK (2048), burst deferral widens spread from 8 -> 16 ticks, and cache hash fits 128 slots.
    assert_eq!(MAX_OOS_CANDIDATES, 2048);
    assert_eq!(adaptive_defer_spread(320, 160), 8);
    assert_eq!(adaptive_defer_spread(321, 160), 16);
    let wb0 = deferred_wake_time_spread(90.0, dt, 0, 16);
    let wb15 = deferred_wake_time_spread(90.0, dt, 15, 16);
    let wb16 = deferred_wake_time_spread(90.0, dt, 16, 16);
    assert!(wb15 > wb0);
    assert_eq!(wb0.to_bits(), wb16.to_bits());
    assert!(parent_cache_slot(0x1234_5670) < 128);
}

/// Sorting a full `MAX_OOS_CANDIDATES` (2048) burst produces exact ascending `(wake_bits, entity_key)` order.
#[test]
fn ai_budget_2048_candidate_sort_is_exact_and_fast() {
    let mut cands = [WakeCandidate::EMPTY; MAX_OOS_CANDIDATES];
    for (i, slot) in cands.iter_mut().enumerate() {
        let rev = (MAX_OOS_CANDIDATES - 1 - i) as u64;
        let t = (100.0 + ((rev & 7) as f64) * (1.0 / 60.0)).to_bits();
        *slot = WakeCandidate {
            wake_bits: t,
            entity_key: 10_000 + rev,
            ctx_ptr: 0x2000 + i,
            node_ptr: 0x4000 + i,
        };
    }
    sort_wake_candidates(&mut cands);
    for w in cands.windows(2) {
        assert!((w[0].wake_bits, w[0].entity_key) <= (w[1].wake_bits, w[1].entity_key));
    }
}

/// A refused hook is remembered to the session's stop, so that the session ends instead of pacing the far sectors in
/// another way than the other PCs.
#[test]
fn a_refused_hook_counts_until_the_stop() {
    use super::{ai_budget_config, prepared, refused, sites};

    assert_ne!(ai_budget_config().0, 0, "unset: on");
    assert!(!prepared(), "asked for and X4's code is not there: told at the arm, before the load");
    assert!(!refused());
    assert!(!sites::install_mask(super::sites::AI_BUDGET_MASK), "no X4 in a unit test: refused");
    assert!(refused());
    assert!(sites::remove());
    assert!(!refused());
}
