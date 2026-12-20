//! The portable library used by the gate and the standalone preload. See src/native/portable_math for
//! the original algorithms and musl/LICENSE-musl.txt for the source notices. All operations use the
//! original precision and grouping, including the invalid expressions that raise IEEE exceptions.
#![allow(clippy::approx_constant, clippy::excessive_precision, clippy::eq_op)]

use super::Window;
use x4::math::sqrt;

mod angle_reduce;
mod decimal_round;
mod exact_reciprocal_emit;
mod exponential;
mod hyperbolic;
mod known_answers;
mod logarithm;
mod portable_decimal;
mod portable_math;
mod power;
mod roots;
mod tables;
pub(super) mod trigonometry;

/// First FNV-1a state, common to the known answers and the window digest.
const BASIS: u64 = 0xcbf29ce484222325;

/// Fold bytes in memory order, wrapping after every multiply.
fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    hash
}

/// Biased exponent of the magnitude.
fn top(x: f64) -> i32 {
    ((x.to_bits() >> 52) & 0x7ff) as i32
}

/// Exact normal power of two.
const fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(((1023 + exponent) as u64) << 52)
}

/// Discard the low word of a split double.
fn clear_low(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & (u64::MAX << 32))
}

/// Produce the invalid result inside the protected floating-point environment.
fn invalid(x: f64) -> f64 {
    (x - x) / (x - x)
}
