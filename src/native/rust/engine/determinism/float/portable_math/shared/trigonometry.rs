//! Reduced trigonometric polynomials and inverse functions from the shared musl sources.
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Copyright 2004 Sun Microsystems, Inc. All Rights Reserved.
// Permission to use, copy, modify, and distribute this
// software is freely granted, provided that this notice
// is preserved.
use super::{angle_reduce::reduce, clear_low, power_of_two, sqrt};

/// High part of pi/2.
const HALF_PI: f64 = 1.57079632679489655800e+00;
/// Low part of pi/2.
const LOW: f64 = 6.12323399573676603587e-17;

/// Sine on the primary interval, with a correction only for a reduced argument.
fn sine(x: f64, tail: Option<f64>) -> f64 {
    let z = x * x;
    let w = z * z;
    let r = 8.33333333332248946124e-03
        + z * (-1.98412698298579493134e-04 + z * 2.75573137070700676789e-06)
        + z * w * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10);
    let v = z * x;
    let first = -1.66666666666666324348e-01;
    match tail {
        None => x + v * (first + z * r),
        Some(y) => x - ((z * (0.5 * y - v * r) - y) - v * first),
    }
}

/// Cosine on the primary interval.
fn cosine(x: f64, y: f64) -> f64 {
    let z = x * x;
    let w = z * z;
    let r = z
        * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * 2.48015872894767294178e-05))
        + w * w
            * (-2.75573143513906633035e-07
                + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11));
    let half = 0.5 * z;
    let w = 1.0 - half;
    w + (((1.0 - w) - half) + (z * r - x * y))
}

/// Sine or cosine of a reduced argument, in the indicated quadrant.
fn quadrant(n: i32, x: f64, y: f64) -> f64 {
    match n & 3 {
        0 => sine(x, Some(y)),
        1 => cosine(x, y),
        2 => -sine(x, Some(y)),
        _ => -cosine(x, y),
    }
}

/// Sine, preserving a tiny argument including signed zero.
pub(in super::super) fn sin(x: f64) -> f64 {
    let high = x.abs().to_bits() >> 32;
    if high <= 0x3fe9_21fb {
        return if high < 0x3e50_0000 { x } else { sine(x, None) };
    }
    if !x.is_finite() {
        return x - x;
    }
    let (n, hi, lo) = reduce(x);
    quadrant(n, hi, lo)
}

/// Cosine, advancing one quadrant after reduction.
pub(in super::super) fn cos(x: f64) -> f64 {
    let high = x.abs().to_bits() >> 32;
    if high <= 0x3fe9_21fb {
        return if high < 0x3e46_a09e { 1.0 } else { cosine(x, 0.0) };
    }
    if !x.is_finite() {
        return x - x;
    }
    let (n, hi, lo) = reduce(x);
    quadrant(n + 1, hi, lo)
}

/// Both results from one reduction, evaluating sine before cosine.
pub(in super::super) fn sincos(x: f64) -> (f64, f64) {
    if x.abs().to_bits() >> 32 <= 0x3fe9_21fb {
        return (sin(x), cos(x));
    }
    if !x.is_finite() {
        let nan = x - x;
        return (nan, nan);
    }
    let (n, hi, lo) = reduce(x);
    let s = sine(hi, Some(lo));
    let c = cosine(hi, lo);
    match n & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Coefficients of the odd tangent polynomial.
const T: [f64; 13] = [
    3.33333333333334091986e-01,
    1.33333333333201242699e-01,
    5.39682539762260521377e-02,
    2.18694882948595424599e-02,
    8.86323982359930005737e-03,
    3.59207910759131235356e-03,
    1.45620945432529025516e-03,
    5.88041240820264096874e-04,
    2.46463134818469906812e-04,
    7.81794442939557092300e-05,
    7.14072491382608190305e-05,
    -1.85586374855275456654e-05,
    2.59073051863633712884e-05,
];

/// Tangent on the primary interval, or its negative reciprocal on odd quadrants.
fn tangent(mut x: f64, mut y: f64, odd: bool) -> f64 {
    let big = x.abs().to_bits() >> 32 >= 0x3fe5_9428;
    let negative = x.is_sign_negative();
    if big {
        if negative {
            x = -x;
            y = -y;
        }
        x = (7.85398163397448278999e-01 - x) + (3.06161699786838301793e-17 - y);
        y = 0.0;
    }
    let z = x * x;
    let w = z * z;
    let r = T[1] + w * (T[3] + w * (T[5] + w * (T[7] + w * (T[9] + w * T[11]))));
    let v = z * (T[2] + w * (T[4] + w * (T[6] + w * (T[8] + w * (T[10] + w * T[12])))));
    let s = z * x;
    let r = y + z * (s * (r + v) + y) + s * T[0];
    let w = x + r;
    if big {
        let s = if odd { -1.0 } else { 1.0 };
        let v = s - 2.0 * (x + (r - w * w / (w + s)));
        return if negative { -v } else { v };
    }
    if !odd {
        return w;
    }
    let w0 = clear_low(w);
    let v = r - (w0 - x);
    let a = -1.0 / w;
    let a0 = clear_low(a);
    a0 + a * (1.0 + a0 * w0 + a0 * v)
}

/// Tangent of a finite angle or the invalid result for a nonfinite input.
pub(super) fn tan(x: f64) -> f64 {
    let high = x.abs().to_bits() >> 32;
    if high <= 0x3fe9_21fb {
        return if high < 0x3e40_0000 { x } else { tangent(x, 0.0, false) };
    }
    if !x.is_finite() {
        return x - x;
    }
    let (n, hi, lo) = reduce(x);
    tangent(hi, lo, n & 1 != 0)
}

/// Shared rational correction for the inverse sine and cosine.
fn rational(z: f64) -> f64 {
    let p = z
        * (1.66666666666666657415e-01
            + z * (-3.25565818622400915405e-01
                + z * (2.01212532134862925881e-01
                    + z * (-4.00555345006794114027e-02
                        + z * (7.91534994289814532176e-04 + z * 3.47933107596021167570e-05)))));
    let q = 1.0
        + z * (-2.40339491173441421878e+00
            + z * (2.02094576023350569471e+00
                + z * (-6.88283971605453293030e-01 + z * 7.70381505559019352791e-02)));
    p / q
}

/// Inverse sine with a split-root correction around the middle interval.
pub(super) fn asin(x: f64) -> f64 {
    let high = x.abs().to_bits() >> 32;
    if high >= 0x3ff0_0000 {
        if x.abs() == 1.0 {
            return x * HALF_PI + power_of_two(-120);
        }
        return 0.0 / (x - x);
    }
    if high < 0x3fe0_0000 {
        if (0x0010_0000..0x3e50_0000).contains(&high) {
            return x;
        }
        return x + x * rational(x * x);
    }
    let z = (1.0 - x.abs()) * 0.5;
    let s = sqrt(z);
    let r = rational(z);
    let value = if high >= 0x3fef_3333 {
        HALF_PI - (2.0 * (s + s * r) - LOW)
    } else {
        let f = clear_low(s);
        let c = (z - f * f) / (s + f);
        0.5 * HALF_PI - (2.0 * s * r - (LOW - 2.0 * c) - (0.5 * HALF_PI - 2.0 * f))
    };
    if x.is_sign_negative() { -value } else { value }
}

/// Inverse cosine retaining the asymmetric endpoint formulas.
pub(super) fn acos(x: f64) -> f64 {
    let high = x.abs().to_bits() >> 32;
    if high >= 0x3ff0_0000 {
        if x.abs() == 1.0 {
            return if x.is_sign_negative() { 2.0 * HALF_PI + power_of_two(-120) } else { 0.0 };
        }
        return 0.0 / (x - x);
    }
    if high < 0x3fe0_0000 {
        if high <= 0x3c60_0000 {
            return HALF_PI + power_of_two(-120);
        }
        return HALF_PI - (x - (LOW - x * rational(x * x)));
    }
    if x.is_sign_negative() {
        let z = (1.0 + x) * 0.5;
        let s = sqrt(z);
        let w = rational(z) * s - LOW;
        return 2.0 * (HALF_PI - (s + w));
    }
    let z = (1.0 - x) * 0.5;
    let s = sqrt(z);
    let df = clear_low(s);
    let c = (z - df * df) / (s + df);
    let w = rational(z) * s + c;
    2.0 * (df + w)
}
