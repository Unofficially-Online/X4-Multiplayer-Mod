//! Unit tests for `perf/oos_stride`: dual-pin invariants, LTCG stub layout, switch parsing, and spike logger.
use x4::Row;

use super::dispatch::{
    SLOT_BODY, SLOT_CL, SLOT_CONV, SLOT_ECO, SLOT_EV, SLOT_MD_AI, SLOT_PHYS, SLOT_REL, SpikeBreakdown,
    TIMED_SLOTS, evaluate_step, reset, sanitize_step_dt, spike_count, spike_last, spike_max_us,
};
use super::sites::{
    ALL_MASK, BACK, LTCG_STUB_LEN, LTCG_STUB_TARGET_OFF, OOS_MASK, SITES, SPECS, SPIKE_MASK, STRIDE,
    build_ltcg_stub, wrapper,
};
use super::{DEFAULT_SPIKE_THRESHOLD_US, desired_mask, parse_spike_threshold_us};

/// Validate a 64-character lowercase hexadecimal SHA-256 CStr digest.
fn is_sha256_hex(s: &core::ffi::CStr) -> bool {
    let bytes = s.to_bytes();
    bytes.len() == 64 && bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Every OOS stride and spike-logger site is 16-byte aligned, unique, fits one page, and has valid dual pins.
#[test]
fn specs_are_aligned_valid_unique_and_fit_single_page() {
    assert_eq!(SITES, 12);
    assert_eq!(OOS_MASK, 0b0000_0000_0011);
    assert_eq!(SPIKE_MASK, 0b1111_1111_1100);
    assert_eq!(ALL_MASK, 0x0fff);
    assert_eq!(OOS_MASK | SPIKE_MASK, ALL_MASK);
    assert_eq!(OOS_MASK & SPIKE_MASK, 0);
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

/// `X4MP_SPIKE_LOG` defaults OFF (`0`), maps `"1"` to `25_000 us`, accepts `5..=10000 ms`, and fails closed.
#[test]
fn spike_switch_parsing_and_selective_masks() {
    assert_eq!(parse_spike_threshold_us(b""), 0);
    assert_eq!(parse_spike_threshold_us(b"0"), 0);
    assert_eq!(parse_spike_threshold_us(b"1"), DEFAULT_SPIKE_THRESHOLD_US);
    assert_eq!(parse_spike_threshold_us(b"4"), 0);
    assert_eq!(parse_spike_threshold_us(b"5"), 5_000);
    assert_eq!(parse_spike_threshold_us(b"25"), 25_000);
    assert_eq!(parse_spike_threshold_us(b"10000"), 10_000_000);
    assert_eq!(parse_spike_threshold_us(b"10001"), 0);
    assert_eq!(parse_spike_threshold_us(b"abc"), 0);

    assert_eq!(desired_mask(0, 0), 0);
    assert_eq!(desired_mask(1, 0), OOS_MASK);
    assert_eq!(desired_mask(2, 0), OOS_MASK);
    assert_eq!(desired_mask(0, 25_000), SPIKE_MASK);
    assert_eq!(desired_mask(2, 25_000), ALL_MASK);
}

/// Normal ticks (`< 25 ms`) emit nothing; `153 ms` tick `5411` and `98 ms` tick `790` format exact 9-slot lines.
#[test]
fn spike_logger_gates_normal_ticks_and_formats_nine_slot_breakdowns() {
    reset();
    let normal_ns = [1_000_000u64; TIMED_SLOTS];
    assert!(evaluate_step(100, 14_500, DEFAULT_SPIKE_THRESHOLD_US, normal_ns, false).is_none());
    assert_eq!(spike_count(), 0);

    let mut tick_790 = [0u64; TIMED_SLOTS];
    tick_790[SLOT_EV] = 1_200_000;
    tick_790[SLOT_CL] = 6_400_000;
    tick_790[SLOT_REL] = 300_000;
    tick_790[SLOT_MD_AI] = 74_100_000;
    tick_790[SLOT_ECO] = 9_500_000;
    tick_790[SLOT_BODY] = 1_500_000;
    tick_790[SLOT_PHYS] = 2_000_000;
    tick_790[SLOT_CONV] = 500_000;
    let b790 =
        evaluate_step(790, 98_000, DEFAULT_SPIKE_THRESHOLD_US, tick_790, false).expect("tick 790 spike");
    assert_eq!(b790.s4_md_ai, 74_100);
    assert_eq!(b790.s9_other, 2_500);
    assert_eq!(spike_count(), 1);
    assert_eq!(spike_max_us(), 98_000);

    let mut tick_5411 = [0u64; TIMED_SLOTS];
    tick_5411[SLOT_EV] = 2_000_000;
    tick_5411[SLOT_CL] = 11_000_000;
    tick_5411[SLOT_REL] = 1_000_000;
    tick_5411[SLOT_MD_AI] = 121_000_000;
    tick_5411[SLOT_ECO] = 8_000_000;
    tick_5411[SLOT_BODY] = 2_000_000;
    tick_5411[SLOT_PHYS] = 3_000_000;
    tick_5411[SLOT_CONV] = 1_000_000;
    let b5411 =
        evaluate_step(5411, 153_000, DEFAULT_SPIKE_THRESHOLD_US, tick_5411, false).expect("tick 5411 spike");
    assert_eq!(b5411.s4_md_ai, 121_000);
    assert_eq!(b5411.s9_other, 4_000);
    assert_eq!(spike_count(), 2);
    assert_eq!(spike_max_us(), 153_000);
    assert_eq!(spike_last(), (5411, 153_000));

    let mut buf = [0u8; 320];
    let len = b5411.format_line(&mut buf);
    let line = core::str::from_utf8(&buf[..len]).expect("utf8 spike line");
    assert!(line.starts_with("NATIVE_GATE SPIKE tick=5411 sim_us=153000 "));
    assert!(line.contains("s4_md_ai=121000"));
    assert!(line.contains("s9_other=4000\n"));

    let mut row_buf = [0u8; 192];
    let mut row = Row::begin(&mut row_buf);
    let snap = SpikeBreakdown::from_ns(5411, 153_000, tick_5411);
    row.u64("tick", snap.tick).u64("s9", snap.s9_other);
    assert!(row.fits());
    reset();
}

/// Canonical step `dt` sanitization preserves dynamic-rate and SETA `dt` values and falls back on `<= 0`/NaN.
#[test]
fn canonical_step_dt_sanitization_handles_dynamic_rate_and_seta() {
    let fallback = 1.0 / 60.0;
    assert_eq!(sanitize_step_dt(1.0 / 60.0).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(1.0 / 30.0).to_bits(), (1.0 / 30.0f64).to_bits());
    assert_eq!(sanitize_step_dt(6.0 / 30.0).to_bits(), (6.0 / 30.0f64).to_bits());
    assert_eq!(sanitize_step_dt(0.0).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(-0.01).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(f64::NAN).to_bits(), fallback.to_bits());
    assert_eq!(sanitize_step_dt(f64::INFINITY).to_bits(), fallback.to_bits());
}
