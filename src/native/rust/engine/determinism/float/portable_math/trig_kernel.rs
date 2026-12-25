//! Float inputs only. Reduce in binary64 and keep rounded results only when well away from a binary32
//! midpoint. Large arguments, subnormals, nonfinite values and ambiguous rounding use the original library.
//! The opt-in X4MP_PM_EXHAUSTIVE test checks the entire binary32 domain against all three entries.

use x4::lanes::Two;

/// IEEE-754 binary32 representation of +1.0.
const ONE_BITS: u32 = 0x3f80_0000;
/// Exact f32 magnitude boundary below which shared::trigonometry::cos returns 1.0 without FP ops
/// (f64 high word < 0x3e46_a09e, i.e., |x| < sqrt(2) * 2^-27).
const TINY_COS: u32 = (100 << 23) | (0x6a09e << 3);
/// Exact f32 magnitude boundary below which shared::trigonometry::sin returns x without FP ops
/// (f64 high word < 0x3e50_0000, i.e., |x| < 2^-26).
const TINY_SIN: u32 = 101 << 23;
/// Largest f32 magnitude in the primary interval (k == 0, f64 high word <= 0x3fe9_21fb).
const PRIMARY_MAX: u32 = 0x3f49_0fdb;
/// Upper exclusive magnitude bound for 3-chunk reduction (|x| < 2^19, k fits in 19 bits).
const REDUCE_MAX: u32 = 146 << 23;

/// First 33 significant bits of pi/2. With k < 2^19, k * HIGH is exact in binary64.
#[allow(clippy::excessive_precision)] // the digits as fdlibm gives them
const HIGH: f64 = 1.57079632673412561417e+00;
/// Next 33 significant bits of pi/2. With k < 2^19, k * LOW1 is exact in binary64.
#[allow(clippy::excessive_precision)] // the digits as fdlibm gives them
const LOW1: f64 = 6.07710050630396597660e-11;
/// Residual tail of pi/2 after HIGH + LOW1 (error < 8.5e-32 * k).
#[allow(clippy::excessive_precision)] // the digits as fdlibm gives them
const LOW2: f64 = 2.02226624879595063154e-21;
/// Binary64 spacing at this value is one. The low two bits yield the quadrant after rounding.
const SHIFT: f64 = 6_755_399_441_055_744.0;

/// Taylor through degree 13 on |r| <= 0.786. The first omitted term is smaller than 2.2e-14.
/// Split even and odd powers of z so the two chains can execute independently.
#[inline]
fn sin(r: f64, z: f64, w: f64) -> f64 {
    let a = -1.0 / 6.0 + w * (-1.0 / 5040.0 - w * (1.0 / 39_916_800.0));
    let b = 1.0 / 120.0 + w * (1.0 / 362_880.0 + w * (1.0 / 6_227_020_800.0));
    r + (r * z) * (a + z * b)
}

/// Taylor through degree 14 on the same interval, with a first omitted term smaller than 1.1e-15.
#[inline]
fn cos(z: f64, w: f64) -> f64 {
    let a = -0.5 + w * (-1.0 / 720.0 + w * (-1.0 / 3_628_800.0 - w * (1.0 / 87_178_291_200.0)));
    let b = 1.0 / 24.0 + w * (1.0 / 40_320.0 + w * (1.0 / 479_001_600.0));
    1.0 + z * (a + z * b)
}

/// All admitted magnitudes round to normal f32. Bit 28 is halfway across the 29 discarded bits.
/// Guard 65536 binary64 ulps on either side, covering reduction, polynomial and library error.
#[inline]
fn rounded(y: f64) -> Option<u32> {
    let tail = y.to_bits() & ((1 << 29) - 1);
    if tail.abs_diff(1 << 28) <= 1 << 16 {
        return None;
    }
    Some((y as f32).to_bits())
}

/// Pack exact sin=bits, cos=1.0 without executing any FP instructions (zero MXCSR change).
#[inline(always)]
fn exact_small<const N: usize>(bits: u32, cosine: bool) -> [u32; N] {
    let mut result = [0; N];
    if N == 1 {
        result[0] = if cosine { ONE_BITS } else { bits };
    } else {
        result[0] = bits;
        result[1] = ONE_BITS;
    }
    result
}

/// Evaluate the requested scalar or the two lanes together. Caller has checked the rounding controls.
/// Exclude exceptional inputs before a conversion can quiet a NaN or raise a denormal exception.
#[inline]
pub fn compute<const N: usize>(bits: u32, cosine: bool) -> Option<[u32; N]> {
    let magnitude = bits & i32::MAX as u32;
    if magnitude == 0 {
        return Some(exact_small::<N>(bits, cosine));
    }
    if !((1 << 23)..REDUCE_MAX).contains(&magnitude) {
        return None;
    }
    if magnitude < TINY_COS || (N == 1 && !cosine && magnitude < TINY_SIN) {
        return Some(exact_small::<N>(bits, cosine));
    }
    let sign = bits & (1 << 31);
    let x = f64::from(f32::from_bits(core::hint::black_box(magnitude)));
    if magnitude <= PRIMARY_MAX {
        let z = x * x;
        let w = z * z;
        let mut result = [0; N];
        if N == 1 {
            let y = if cosine { cos(z, w) } else { sin(x, z, w) };
            result[0] = rounded(y)? ^ if cosine { 0 } else { sign };
        } else {
            result[0] = rounded(sin(x, z, w))? ^ sign;
            result[1] = rounded(cos(z, w))?;
        }
        return Some(result);
    }
    let scaled = SHIFT + x * core::f64::consts::FRAC_2_PI;
    let k = scaled - SHIFT;
    let r = ((x - k * HIGH) - k * LOW1) - k * LOW2;
    let z = r * r;
    let w = z * z;
    let q = (scaled.to_bits() as u32 & 3) + u32::from(cosine);
    let mut result = [0; N];
    for (i, out) in result.iter_mut().enumerate() {
        let quadrant = q + i as u32;
        let y = if quadrant & 1 == 0 { sin(r, z, w) } else { cos(z, w) };
        let flip = (quadrant & 2) << 30;
        *out = rounded(y)? ^ flip ^ if !cosine && i == 0 { sign } else { 0 };
    }
    Some(result)
}

/// Sine and cosine of two angles, `[sin a, cos a, sin b, cos b]`: `compute::<2>`'s reduction and polynomials with an
/// angle in each lane. An answer that stands is the library's rounding of the same value, as `compute`'s is, so the
/// bits are equal. None: an angle `compute` refuses, an ambiguous rounding, or two angles so small that `compute`
/// answers without a floating-point instruction (the inexact flag; with one ordinary angle both ways raise it).
#[inline]
pub fn compute_two(a: u32, b: u32) -> Option<[u32; 4]> {
    let (of_a, of_b) = (a & i32::MAX as u32, b & i32::MAX as u32);
    let (small, large) = (of_a.min(of_b), of_a.max(of_b));
    if !(TINY_COS..REDUCE_MAX).contains(&large) || (1..1 << 23).contains(&small) {
        return None;
    }
    let magnitude = |bits: u32| f64::from(f32::from_bits(core::hint::black_box(bits)));
    let both = Two::both;
    let x = Two::new(magnitude(of_a), magnitude(of_b));
    let scaled = both(SHIFT) + x * both(core::f64::consts::FRAC_2_PI);
    let k = scaled - both(SHIFT);
    let r = ((x - k * both(HIGH)) - k * both(LOW1)) - k * both(LOW2);
    let z = r * r;
    let w = z * z;
    let sine = {
        let a = both(-1.0 / 6.0) + w * (both(-1.0 / 5040.0) - w * both(1.0 / 39_916_800.0));
        let b = both(1.0 / 120.0) + w * (both(1.0 / 362_880.0) + w * both(1.0 / 6_227_020_800.0));
        r + (r * z) * (a + z * b)
    };
    let cosine = {
        let inner = both(-1.0 / 3_628_800.0) - w * both(1.0 / 87_178_291_200.0);
        let a = both(-0.5) + w * (both(-1.0 / 720.0) + w * inner);
        let b = both(1.0 / 24.0) + w * (both(1.0 / 40_320.0) + w * both(1.0 / 479_001_600.0));
        both(1.0) + z * (a + z * b)
    };
    let lane = |bits: u32, quadrant: u64, sine: f64, cosine: f64| {
        let q = quadrant as u32 & 3;
        let (for_sine, for_cosine) = if q & 1 == 0 { (sine, cosine) } else { (cosine, sine) };
        let (flip, flip_next) = ((q & 2) << 30, ((q + 1) & 2) << 30);
        Some([rounded(for_sine)? ^ flip ^ (bits & (1 << 31)), rounded(for_cosine)? ^ flip_next])
    };
    let [of_first, of_second] = scaled.bits();
    let [sin_a, cos_a] = lane(a, of_first, sine.first(), cosine.first())?;
    let [sin_b, cos_b] = lane(b, of_second, sine.second(), cosine.second())?;
    Some([sin_a, cos_a, sin_b, cos_b])
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;
    use crate::determinism::float::portable_math::shared::trigonometry;
    use x4::float::{mxcsr, set_mxcsr};

    const DEFAULT_MXCSR: u32 = 0x1f80;

    fn ref_sin(x: f32) -> (u32, u32) {
        set_mxcsr(DEFAULT_MXCSR);
        let y = (trigonometry::sin(f64::from(core::hint::black_box(x))) as f32).to_bits();
        (y, mxcsr())
    }

    fn ref_cos(x: f32) -> (u32, u32) {
        set_mxcsr(DEFAULT_MXCSR);
        let y = (trigonometry::cos(f64::from(core::hint::black_box(x))) as f32).to_bits();
        (y, mxcsr())
    }

    fn ref_sincos(x: f32) -> ([u32; 2], u32) {
        set_mxcsr(DEFAULT_MXCSR);
        let (s, c) = trigonometry::sincos(f64::from(core::hint::black_box(x)));
        ([(s as f32).to_bits(), (c as f32).to_bits()], mxcsr())
    }

    fn check_bits(bits: u32) -> (u64, u64) {
        let x = f32::from_bits(bits);
        let mut hits = 0u64;
        let mut misses = 0u64;

        set_mxcsr(DEFAULT_MXCSR);
        if let Some([got]) = compute::<1>(bits, false) {
            let csr = mxcsr();
            let (want, want_csr) = ref_sin(x);
            assert_eq!(got, want, "sin bit diff for 0x{bits:08x} ({x:e})");
            assert_eq!(csr, want_csr, "sin MXCSR diff for 0x{bits:08x} ({x:e})");
            hits += 1;
        } else {
            misses += 1;
        }

        set_mxcsr(DEFAULT_MXCSR);
        if let Some([got]) = compute::<1>(bits, true) {
            let csr = mxcsr();
            let (want, want_csr) = ref_cos(x);
            assert_eq!(got, want, "cos bit diff for 0x{bits:08x} ({x:e})");
            assert_eq!(csr, want_csr, "cos MXCSR diff for 0x{bits:08x} ({x:e})");
            hits += 1;
        } else {
            misses += 1;
        }

        set_mxcsr(DEFAULT_MXCSR);
        if let Some(got) = compute::<2>(bits, false) {
            let csr = mxcsr();
            let (want, want_csr) = ref_sincos(x);
            assert_eq!(got, want, "sincos bit diff for 0x{bits:08x} ({x:e})");
            assert_eq!(csr, want_csr, "sincos MXCSR diff for 0x{bits:08x} ({x:e})");
            hits += 1;
        } else {
            misses += 1;
        }

        (hits, misses)
    }

    #[test]
    fn trig_kernel_edges_cardinals_and_boundaries_match_bits_and_mxcsr() {
        let saved = mxcsr();
        // Signed zeros, subnormals, tiny normal boundaries, primary interval boundaries, cardinals.
        let bases: &[u32] = &[
            0x0000_0000,
            0x0000_0001,
            0x007f_ffff,
            0x0080_0000,
            TINY_COS,
            TINY_SIN,
            115 << 23,
            PRIMARY_MAX,
            core::f32::consts::FRAC_PI_2.to_bits(),
            core::f32::consts::PI.to_bits(),
            (3.0 * core::f32::consts::FRAC_PI_2).to_bits(),
            core::f32::consts::TAU.to_bits(),
            (10.0 * core::f32::consts::PI).to_bits(),
            REDUCE_MAX,
            0x7f7f_ffff,
            0x7f80_0000,
            0x7fc0_0000,
        ];
        for &base in bases {
            for sign in [0u32, 1u32 << 31] {
                for delta in -8i32..=8 {
                    let bits = base.wrapping_add_signed(delta) | sign;
                    check_bits(bits);
                }
            }
        }
        // Verify fast-path hits on ±0.0, tiny normals, primary interval, and cardinal angles.
        assert_eq!(compute::<2>(0, false), Some([0, ONE_BITS]));
        assert_eq!(compute::<2>(1 << 31, false), Some([1 << 31, ONE_BITS]));
        assert_eq!(compute::<2>(1 << 23, false), Some([1 << 23, ONE_BITS]));
        assert!(compute::<2>(PRIMARY_MAX, false).is_some());
        assert!(compute::<2>(core::f32::consts::FRAC_PI_2.to_bits(), false).is_some());
        assert!(compute::<2>(core::f32::consts::PI.to_bits(), false).is_some());
        assert!(compute::<2>(core::f32::consts::TAU.to_bits(), false).is_some());
        set_mxcsr(saved);
    }

    /// Two angles side by side against one after the other: 1 answered (bits and MXCSR equal), 0 left to the kernel.
    fn check_two(a: u32, b: u32) -> u64 {
        set_mxcsr(DEFAULT_MXCSR);
        let Some(got) = compute_two(a, b) else { return 0 };
        let csr = mxcsr();
        set_mxcsr(DEFAULT_MXCSR);
        let ([sin_a, cos_a], [sin_b, cos_b]) = (pair(a), pair(b));
        assert_eq!(got, [sin_a, cos_a, sin_b, cos_b], "two angles, 0x{a:08x} and 0x{b:08x}");
        assert_eq!(csr, mxcsr(), "two angles' MXCSR, 0x{a:08x} and 0x{b:08x}");
        1
    }

    /// The kernel's pair, or the library's where the kernel leaves it.
    fn pair(bits: u32) -> [u32; 2] {
        let before = mxcsr();
        compute::<2>(bits, false).unwrap_or_else(|| {
            set_mxcsr(before);
            let (s, c) = trigonometry::sincos(f64::from(core::hint::black_box(f32::from_bits(bits))));
            [(s as f32).to_bits(), (c as f32).to_bits()]
        })
    }

    /// Every pair of the edges and a few million mixed ones.
    #[test]
    fn two_angles_side_by_side_match_one_after_the_other() {
        let saved = mxcsr();
        let edges: Vec<u32> = [
            0,
            1,
            1 << 23,
            TINY_COS,
            TINY_SIN,
            PRIMARY_MAX,
            core::f32::consts::FRAC_PI_2.to_bits(),
            core::f32::consts::PI.to_bits(),
            core::f32::consts::TAU.to_bits(),
            (3.0 * core::f32::consts::FRAC_PI_2).to_bits(),
            REDUCE_MAX,
            0x7f80_0000,
        ]
        .iter()
        .flat_map(|&base: &u32| (-3i32..=3).map(move |d| base.wrapping_add_signed(d)))
        .flat_map(|bits| [bits, bits ^ (1 << 31)])
        .collect();
        for &a in &edges {
            for &b in &edges {
                check_two(a, b);
            }
        }
        // Angles as the game asks them: up to a few turns, both signs.
        let (mut x, mut answered) = (0x9e37_79b9_7f4a_7c15u64, 0);
        const MIXED: u64 = 2_000_000;
        for _ in 0..MIXED {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let angle = |half: u64| ((half as u32 as i32) as f32 / i32::MAX as f32 * 7.0).to_bits();
            answered += check_two(angle(x), angle(x >> 32));
        }
        set_mxcsr(saved);
        assert!(answered > MIXED / 1000 * 999, "{answered}");
        assert_eq!(
            (compute_two(0, 1 << 31), compute_two(1, PRIMARY_MAX), compute_two(0, REDUCE_MAX)),
            (None, None, None)
        );
    }

    #[test]
    fn trig_kernel_exhaustive_2_32() {
        if std::env::var_os("X4MP_PM_EXHAUSTIVE").is_none() {
            return;
        }
        let saved = mxcsr();
        let threads = std::thread::available_parallelism().map_or(8, |n| n.get()).min(32);
        let chunk = (1u64 << 32) / threads as u64;
        let mut handles = Vec::with_capacity(threads);
        for t in 0..threads {
            let start = t as u64 * chunk;
            let end = if t + 1 == threads { 1u64 << 32 } else { start + chunk };
            handles.push(std::thread::spawn(move || {
                let mut hits = 0u64;
                let mut misses = 0u64;
                for raw in start..end {
                    let (h, m) = check_bits(raw as u32);
                    // Each input in either lane, beside a partner that varies.
                    let mixed = (raw as u32).wrapping_mul(0x9e37_79b9) >> 5;
                    let other = (0x3900_0000 + mixed) | (raw as u32) << 31;
                    check_two(raw as u32, other);
                    check_two(other, raw as u32);
                    hits += h;
                    misses += m;
                }
                (hits, misses)
            }));
        }
        let mut total_hits = 0u64;
        let mut total_misses = 0u64;
        for h in handles {
            let (hi, mi) = h.join().expect("exhaustive worker panicked");
            total_hits += hi;
            total_misses += mi;
        }
        set_mxcsr(saved);
        assert_eq!(total_hits + total_misses, 3 * (1u64 << 32));
        std::eprintln!(
            "X4MP_PM_EXHAUSTIVE 2^32 PASS: calls={} hits={} misses={} ({:.4}% hit across all 2^32 f32s, 0 bit diffs, 0 MXCSR diffs)",
            total_hits + total_misses,
            total_hits,
            total_misses,
            100.0 * total_hits as f64 / (total_hits + total_misses) as f64
        );
    }
}
