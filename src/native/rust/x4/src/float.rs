//! Floating point under the gate's rules, and the proof routine.
//!
//! Rules (the same as the C unit's -ffp-contract=off build and portable_math.c's guards):
//! - Rust never contracts a*b+c into an FMA, never reassociates, has no fast-math flag on stable; each `+ - * /`
//!   and `sqrt` is one IEEE-754 double (or float) operation rounded to nearest, as written.
//! - The target is x86_64 with SSE2 only (no `-C target-cpu=native`, no `+fma` / `+avx` target features in
//!   .cargo/config): no x87, no FMA instructions, no excess precision.
//! - `f64::mul_add`, `powi`, and the libm-backed methods (`sin`, `exp`, ...) are not used in deterministic code:
//!   the first is an FMA by definition, the others call whatever libm the link provides. Use portable_math.
//! - MXCSR is X4's: like the C, Rust code computes under whatever rounding mode and FTZ/DAZ bits the thread has;
//!   code that needs the default mode switches as portable_math's entries do.
//!
//! Given the same source-level expression, rustc and zig cc both hand LLVM the same IEEE operations in the same
//! order; what can differ is only what the source does not say (C's contraction default, which the build turns
//! off; C's implicit float->double promotions, which Rust makes explicit). `atan2` below is musl's (via
//! portable_math/musl/pm_invtrig.h) written in Rust; the gate test compares it with the C one bit for bit.

// musl's constants as musl writes them (decimal, more digits than a double holds; PI is musl's own pi).
#![allow(clippy::excessive_precision, clippy::approx_constant)]

const ATANHI: [f64; 4] = [
    4.63647609000806093515e-01,
    7.85398163397448278999e-01,
    9.82793723247329054082e-01,
    1.57079632679489655800e+00,
];
const ATANLO: [f64; 4] = [
    2.26987774529616870924e-17,
    3.06161699786838301793e-17,
    1.39033110312309984516e-17,
    6.12323399573676603587e-17,
];
const AT: [f64; 11] = [
    3.33333333333329318027e-01,
    -1.99999999998764832476e-01,
    1.42857142725034663711e-01,
    -1.11111104054623557880e-01,
    9.09088713343650656196e-02,
    -7.69187620504482999495e-02,
    6.66107313738753120669e-02,
    -5.83357013379057348645e-02,
    4.97687799461593236017e-02,
    -3.65315727442169155270e-02,
    1.62858201153657823623e-02,
];
const PI: f64 = 3.1415926535897931160E+00;
const PI_LO: f64 = 1.2246467991473531772E-16;

#[inline(always)]
fn high_word(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

#[inline(always)]
fn low_word(x: f64) -> u32 {
    x.to_bits() as u32
}

/// musl's atan (pm_atan).
pub fn atan(x: f64) -> f64 {
    let mut x = x;
    let mut ix = high_word(x);
    let sign = ix >> 31;
    ix &= 0x7fff_ffff;
    let id: i32;
    if ix >= 0x4410_0000 {
        if x.is_nan() {
            return x;
        }
        // 0x1p-120f, a float constant promoted to double in C.
        let z = ATANHI[3] + f64::from(f32::from_bits(0x0380_0000)); // x4_build_table: not an RVA
        return if sign != 0 { -z } else { z };
    }
    if ix < 0x3fdc_0000 {
        if ix < 0x3e40_0000 {
            if ix < 0x0010_0000 {
                core::hint::black_box(x as f32);
            }
            return x;
        }
        id = -1;
    } else {
        x = x.abs();
        if ix < 0x3ff3_0000 {
            if ix < 0x3fe6_0000 {
                id = 0;
                x = (2.0 * x - 1.0) / (2.0 + x);
            } else {
                id = 1;
                x = (x - 1.0) / (x + 1.0);
            }
        } else if ix < 0x4003_8000 {
            id = 2;
            x = (x - 1.5) / (1.0 + 1.5 * x);
        } else {
            id = 3;
            x = -1.0 / x;
        }
    }
    let z = x * x;
    let w = z * z;
    let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
    let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
    if id < 0 {
        return x - x * (s1 + s2);
    }
    let id = id as usize;
    let z = ATANHI[id] - (x * (s1 + s2) - ATANLO[id] - x);
    if sign != 0 { -z } else { z }
}

/// musl's atan2 (pm_atan2).
pub fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    let (mut ix, lx) = (high_word(x), low_word(x));
    let (mut iy, ly) = (high_word(y), low_word(y));
    if (ix.wrapping_sub(0x3ff0_0000) | lx) == 0 {
        return atan(y);
    }
    let m = ((iy >> 31) & 1) | ((ix >> 30) & 2);
    ix &= 0x7fff_ffff;
    iy &= 0x7fff_ffff;
    if (iy | ly) == 0 {
        match m {
            0 | 1 => return y,
            2 => return PI,
            _ => return -PI,
        }
    }
    if (ix | lx) == 0 {
        return if m & 1 != 0 { -PI / 2.0 } else { PI / 2.0 };
    }
    if ix == 0x7ff0_0000 {
        if iy == 0x7ff0_0000 {
            match m {
                0 => return PI / 4.0,
                1 => return -PI / 4.0,
                2 => return 3.0 * PI / 4.0,
                _ => return -3.0 * PI / 4.0,
            }
        } else {
            match m {
                0 => return 0.0,
                1 => return -0.0,
                2 => return PI,
                _ => return -PI,
            }
        }
    }
    if ix.wrapping_add(64 << 20) < iy || iy == 0x7ff0_0000 {
        return if m & 1 != 0 { -PI / 2.0 } else { PI / 2.0 };
    }
    let z = if (m & 2) != 0 && iy.wrapping_add(64 << 20) < ix { 0.0 } else { atan((y / x).abs()) };
    match m {
        0 => z,
        1 => -z,
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}

const QNAN_BIT: u64 = 0x0008_0000_0000_0000;
const DEFAULT_NAN: u64 = 0xfff8_0000_0000_0000;
/// Round to nearest, FTZ/DAZ off, all exceptions masked.
pub const CSR_DEFAULT: u32 = 0x1f80;
/// Everything but the six sticky exception flags.
const CSR_CONTROL: u32 = 0xffc0;

/// The thread's MXCSR.
#[inline(always)]
pub fn mxcsr() -> u32 {
    let mut csr = 0u32;
    // SAFETY: stmxcsr stores 4 bytes into a local.
    unsafe { core::arch::asm!("stmxcsr [{}]", in(reg) &raw mut csr, options(nostack)) };
    csr
}

/// Set the thread's MXCSR.
#[inline(always)]
pub fn set_mxcsr(csr: u32) {
    // SAFETY: ldmxcsr loads 4 bytes from a local; every value the callers pass is a valid control word.
    unsafe { core::arch::asm!("ldmxcsr [{}]", in(reg) &raw const csr, options(nostack)) };
}

/// portable_math's entry rule: evaluate under the default MXCSR whatever the caller (X4) set, then put the
/// caller's back (flags raised inside are discarded); the result passes through `core::hint::black_box` so the
/// computation cannot move across the two MXCSR writes.
#[inline(always)]
pub fn in_default_mxcsr(f: impl FnOnce() -> f64) -> f64 {
    let csr = mxcsr();
    if csr & CSR_CONTROL == CSR_DEFAULT {
        return f();
    }
    set_mxcsr(CSR_DEFAULT | (csr & 0x3f));
    let r = core::hint::black_box(f());
    set_mxcsr(csr);
    r
}

/// A NaN result is canonical: the first NaN argument quieted, else the x86 default NaN (pm_nan2).
#[inline(always)]
fn nan2(r: f64, a: f64, b: f64) -> f64 {
    if !r.is_nan() {
        return r;
    }
    f64::from_bits(if a.is_nan() {
        a.to_bits() | QNAN_BIT
    } else if b.is_nan() {
        b.to_bits() | QNAN_BIT
    } else {
        DEFAULT_NAN
    })
}

/// The gate test's entry: x4pm_atan2 in Rust (the MXCSR rule, musl's atan2, the canonical NaN).
#[unsafe(no_mangle)]
pub extern "C" fn x4_rust_atan2(y: f64, x: f64) -> f64 {
    in_default_mxcsr(|| {
        // The arguments pass a barrier after the MXCSR write, so no operation on them moves before it.
        let (y, x) = (core::hint::black_box(y), core::hint::black_box(x));
        nan2(atan2(y, x), y, x)
    })
}
/// floor() for the arming checks (`floor(x)==x`: integral), exact for every double.
pub fn floor(x: f64) -> f64 {
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if exponent >= 52 {
        return x; // integral, infinite or NaN
    }
    if exponent < 0 {
        // |x| < 1
        return if x.is_sign_negative() { if x == 0.0 { x } else { -1.0 } } else { 0.0 };
    }
    let fraction = (1u64 << (52 - exponent)) - 1;
    if bits & fraction == 0 {
        return x;
    }
    let truncated = f64::from_bits(bits & !fraction);
    if x < 0.0 { truncated - 1.0 } else { truncated }
}

// ---- C's float-to-integer conversions (Rust's `as` saturates and maps NaN to 0; C's instruction does not) ----

/// cvttsd2si with a 64-bit destination: truncation; NaN and out of range give i64::MIN.
#[inline(always)]
fn cvttsd2si64(x: f64) -> i64 {
    let r: i64;
    // SAFETY: one SSE2 instruction on registers.
    unsafe {
        core::arch::asm!("cvttsd2si {r}, {x}", r = out(reg) r, x = in(xmm_reg) x, options(pure, nomem, nostack))
    };
    r
}

/// cvttsd2si with a 32-bit destination: truncation; NaN and out of range give i32::MIN.
#[inline(always)]
fn cvttsd2si32(x: f64) -> i32 {
    let r: i32;
    // SAFETY: one SSE2 instruction on registers.
    unsafe {
        core::arch::asm!("cvttsd2si {r:e}, {x}", r = out(reg) r, x = in(xmm_reg) x, options(pure, nomem, nostack))
    };
    r
}

/// C's `(int)x` as the gate's C build compiles it (cvttsd2si: NaN and out of range give INT_MIN).
#[inline(always)]
pub fn to_i32_c(x: f64) -> i32 {
    cvttsd2si32(x)
}

/// C's `(int64_t)x` / `(long long)x` (cvttsd2si: NaN and out of range give INT64_MIN).
#[inline(always)]
pub fn to_i64_c(x: f64) -> i64 {
    cvttsd2si64(x)
}

/// C's `(unsigned)x`: clang converts to 64 bits and keeps the low 32 (a negative x wraps).
#[inline(always)]
pub fn to_u32_c(x: f64) -> u32 {
    cvttsd2si64(x) as u32
}

/// C's `(uint64_t)x` as clang compiles it for SSE2: `a = (int64)x`, `b = (int64)(x - 2^63)`, `a | (b & (a >> 63))`
/// (a negative x wraps; NaN and 2^64 and above give 2^63).
#[inline(always)]
pub fn to_u64_c(x: f64) -> u64 {
    const TWO_63: f64 = 9_223_372_036_854_775_808.0;
    let a = cvttsd2si64(x);
    let b = cvttsd2si64(x - TWO_63);
    (a | (b & (a >> 63))) as u64
}

/// The gate test's entry: one C-style conversion by number (0 i32, 1 i64, 2 u32, 3 u64), as bits.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_cast(kind: core::ffi::c_int, x: f64) -> u64 {
    match kind {
        0 => to_i32_c(x) as u32 as u64,
        1 => to_i64_c(x) as u64,
        2 => u64::from(to_u32_c(x)),
        _ => to_u64_c(x),
    }
}
