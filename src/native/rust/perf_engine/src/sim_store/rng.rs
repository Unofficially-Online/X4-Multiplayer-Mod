//! Per-object deterministic RNG for parallel SimStore kernels.
//! Every draw is a pure stateless function of `(tick, rid, stream, draw)`, invariant to shard count and thread order.

use x4::lockstep;

/// Domain salt for SimStore per-object draws (ASCII "X4SIMRNG").
const SIM_RNG_SALT: u64 = 0x5834_5349_4d52_4e47;
/// Exact binary scale `1.0 / 2^24` mapping 24-bit unsigned integers into `[0.0, 1.0)`.
const UNIT_F32_SCALE: f32 = 1.0 / ((1u32 << 24) as f32);

/// RNG stream for weapon directional spread on fire.
pub(crate) const STREAM_WEAPON_SPREAD: u32 = 1;
/// RNG stream for weapon refire cooldown jitter.
pub(crate) const STREAM_WEAPON_JITTER: u32 = 2;
/// RNG stream for projectile effects or ricochet rolls.
pub(crate) const STREAM_BULLET: u32 = 3;
/// RNG stream for flight/movement perturbations.
pub(crate) const STREAM_MOVEMENT: u32 = 4;

/// Stateless 64-bit deterministic draw keyed by `(tick, rid, stream, draw)` via `x4::lockstep::mix`.
#[inline]
pub(crate) const fn draw_u64(tick: u64, rid: u64, stream: u32, draw: u32) -> u64 {
    let x = lockstep::mix(SIM_RNG_SALT ^ tick);
    let x = lockstep::mix(x ^ rid);
    let tag = ((stream as u64) << 32) | (draw as u64);
    lockstep::mix(x ^ tag)
}

/// Stateless deterministic uniform float in `[0.0, 1.0)` derived from the top 24 bits of `draw_u64`.
#[inline]
pub(crate) fn draw_unit_f32(tick: u64, rid: u64, stream: u32, draw: u32) -> f32 {
    let bits24 = (draw_u64(tick, rid, stream, draw) >> 40) as u32;
    (bits24 as f32) * UNIT_F32_SCALE
}

/// Stateless deterministic signed float in `[-1.0, 1.0)` derived from `draw_unit_f32`.
#[inline]
pub(crate) fn draw_signed_f32(tick: u64, rid: u64, stream: u32, draw: u32) -> f32 {
    draw_unit_f32(tick, rid, stream, draw) * 2.0 - 1.0
}
