//! Pure deterministic `#![no_std]` math and X4 `AvoidanceContact` (`0x80` B) POD layout.
//!
//! Verified against `X4.exe` (`611726` / `634655`):
//! - `SteeringFlightControlModel::~SteeringFlightControlModel` (`0xec46e4`) sets `vec.end = vec.begin` and
//!   frees only the raw buffer (`0x792ef0`).
//! - `AvoidanceCacheRefresh` (`0xeafc00`) resets `vec.end = vec.begin` with no element destructor loop.
//! - `_Emplace_reallocate` (`0xf236f0`) copies only plain bytes: `AvoidanceContact` holds ZERO refcounts
//!   and ZERO heap pointers; it is 100% trivially copyable / trivially destructible POD.
use x4::math::sqrtf;

/// Number of closest/highest-threat contacts kept per eligible ship.
pub(crate) const TOP_K: usize = 12;
/// Minimum lookahead horizon in seconds for closest-point-of-approach (CPA) threat ranking.
pub(crate) const CPA_HORIZON_S: f32 = 6.0;
/// Cosine of 5 degrees (`cos(5 deg) = 0.9961947`) for compare-mode steering-direction divergence.
pub(crate) const COS_5_DEG: f32 = 0.996_194_7;

/// X4 64-byte 16-byte-aligned transform (`pos` + 3 orthonormal basis rows `r0`, `r1`, `r2`), matching
/// `0xeb027a..0xeb0361` (which reads `ship_tf` via 16-byte aligned SSE `subps xmm2, [rax]` at `0xeb02aa`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Transform {
    /// Position `(x, y, z, w)`.
    pub pos: [f32; 4],
    /// Basis row 0 (local X axis in parent/world space).
    pub r0: [f32; 4],
    /// Basis row 1 (local Y axis in parent/world space).
    pub r1: [f32; 4],
    /// Basis row 2 (local Z axis in parent/world space).
    pub r2: [f32; 4],
}
x4::plain_struct!(Transform { pos, r0, r1, r2 });

/// Static layout check: `Transform` must be 64 B and 16-byte aligned for X4's `subps xmm2, [rax]`.
const _: () = assert!(size_of::<Transform>() == 0x40 && align_of::<Transform>() == 16);

/// X4 128-byte (`0x80` B) `AvoidanceContact` POD stored in `Steering+0x90` / `Spline+0xf0`.
///
/// Ownership: owned by the flight control model's `std::vector<AvoidanceContact>` buffer (allocated on X4's
/// heap via `0xf236f0` and freed by X4's `0x792ef0`). Contains zero refcounted pointers.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AvoidanceContact {
    /// Contact component runtime ID (`Component +0x08`).
    pub id: u64,
    /// Non-zero when contact is a ship (`IsOfClass(0x75)`).
    pub is_ship: u8,
    /// Ship special/hostile flag (`call [vtable+0x2160]` when `is_ship != 0`, else `0`).
    pub is_special: u8,
    /// Padding bytes `+0x0a..+0x0f`.
    pub pad0: [u8; 6],
    /// Contact transform expressed in the querying ship's local frame (`+0x10..+0x4f`).
    pub local_tf: Transform,
    /// Contact linear velocity in context space (`+0x50..+0x5f`).
    pub lin_vel: [f32; 4],
    /// Contact angular velocity (`+0x60..+0x6f`).
    pub ang_vel: [f32; 4],
    /// Contact bounding radius (`[vtable+0x1490] -> +0x20`, `+0x70..+0x73`).
    pub radius: f32,
    /// Trailing padding `+0x74..+0x7f`.
    pub pad1: [u8; 12],
}
x4::plain_struct!(AvoidanceContact {
    id,
    is_ship,
    is_special,
    pad0,
    local_tf,
    lin_vel,
    ang_vel,
    radius,
    pad1
});

impl AvoidanceContact {
    /// Eight of the bytes behind the radius (`+0x78`), which X4 makes zero and does not read: for the time of a sort.
    pub(crate) fn note(&self) -> u64 {
        self.pad1.last_chunk::<8>().map_or(0, |bytes| u64::from_ne_bytes(*bytes))
    }

    /// See `note`; 0 as X4 leaves them.
    pub(crate) fn set_note(&mut self, note: u64) {
        if let Some(bytes) = self.pad1.last_chunk_mut::<8>() {
            *bytes = note.to_ne_bytes();
        }
    }

    /// A thing with this number and radius, all else zero.
    #[cfg(test)]
    pub(crate) fn plain(id: u64, radius: f32) -> Self {
        Self {
            id,
            is_ship: 0,
            is_special: 0,
            pad0: [0; 6],
            local_tf: Transform::default(),
            lin_vel: [0.0; 4],
            ang_vel: [0.0; 4],
            radius,
            pad1: [0; 12],
        }
    }
}

/// Static layout check: X4's `AvoidanceContact` vector stride is strictly `0x80` (128) bytes.
const _: () = assert!(size_of::<AvoidanceContact>() == 0x80);

impl Default for AvoidanceContact {
    fn default() -> Self {
        Self {
            id: 0,
            is_ship: 0,
            is_special: 0,
            pad0: [0; 6],
            local_tf: Transform::default(),
            lin_vel: [0.0; 4],
            ang_vel: [0.0; 4],
            radius: 0.0,
            pad1: [0; 12],
        }
    }
}

/// 3D dot product of two `[f32; 4]` vectors (using lanes 0..3).
#[inline]
pub(crate) fn dot3(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Transform `world` into `ship`'s local frame, matching X4 `0xeb027a..0xeb0361`:
/// `local.pos = R_ship^T * (world.pos - ship.pos)`, `local.r_k = R_ship^T * world.r_k`.
#[inline]
pub(crate) fn world_to_local(ship: &Transform, world: &Transform) -> Transform {
    let dp = [world.pos[0] - ship.pos[0], world.pos[1] - ship.pos[1], world.pos[2] - ship.pos[2], 0.0];
    let rot_v = |v: [f32; 4]| [dot3(v, ship.r0), dot3(v, ship.r1), dot3(v, ship.r2), v[3]];
    Transform { pos: rot_v(dp), r0: rot_v(world.r0), r1: rot_v(world.r1), r2: rot_v(world.r2) }
}

/// Invert `world_to_local`: recover sector/context-space `Transform` from `ship`-local `local`.
#[inline]
pub(crate) fn local_to_world(ship: &Transform, local: &Transform) -> Transform {
    let unrot = |v: [f32; 4]| {
        [
            v[0] * ship.r0[0] + v[1] * ship.r1[0] + v[2] * ship.r2[0],
            v[0] * ship.r0[1] + v[1] * ship.r1[1] + v[2] * ship.r2[1],
            v[0] * ship.r0[2] + v[1] * ship.r1[2] + v[2] * ship.r2[2],
            v[3],
        ]
    };
    let rel = unrot(local.pos);
    Transform {
        pos: [ship.pos[0] + rel[0], ship.pos[1] + rel[1], ship.pos[2] + rel[2], local.pos[3]],
        r0: unrot(local.r0),
        r1: unrot(local.r1),
        r2: unrot(local.r2),
    }
}

/// Dynamic obstacle query radius from ship bounding radius and speed (`[1200, 5000]` m).
#[inline]
pub(crate) fn query_radius(ship_radius: f32, ship_vel: [f32; 4]) -> f32 {
    let speed = sqrtf(dot3(ship_vel, ship_vel));
    (ship_radius + speed * CPA_HORIZON_S + 400.0).clamp(1200.0, 5000.0)
}

/// True when a ship at `ship_pos` with search radius `r_query` lies strictly inside a probe's radar
/// coverage ball (`dist(ship_pos, probe_pos) + r_query <= probe_range`).
///
/// By the triangle inequality, any obstacle within `r_query + obs_radius` of the ship is then within
/// `probe_range + obs_radius <= probe_range + probe_radius + obs_radius` of the probe, so X4's
/// `Gravidar::PairCheck` guarantees the probe saw it.
#[inline]
pub(crate) fn covered_by_probe(
    ship_pos: [f32; 4],
    r_query: f32,
    probe_pos: [f32; 4],
    probe_range: f32,
) -> bool {
    if !probe_range.is_finite() || probe_range <= r_query {
        return false;
    }
    let dp = [ship_pos[0] - probe_pos[0], ship_pos[1] - probe_pos[1], ship_pos[2] - probe_pos[2], 0.0];
    sqrtf(dot3(dp, dp)) + r_query <= probe_range
}

/// Deterministic closest-point-of-approach clearance over `[0, CPA_HORIZON_S]` seconds:
/// `min_{t in [0, T]} |dp + dv * t| - (self_r + obs_r)`.
#[inline]
pub(crate) fn cpa_clearance(
    self_pos: [f32; 4],
    self_vel: [f32; 4],
    self_r: f32,
    obs_pos: [f32; 4],
    obs_vel: [f32; 4],
    obs_r: f32,
) -> f32 {
    let dp = [obs_pos[0] - self_pos[0], obs_pos[1] - self_pos[1], obs_pos[2] - self_pos[2], 0.0];
    let dv = [obs_vel[0] - self_vel[0], obs_vel[1] - self_vel[1], obs_vel[2] - self_vel[2], 0.0];
    let dv_sq = dot3(dv, dv);
    let t = if dv_sq > 1e-4 { (-dot3(dp, dv) / dv_sq).clamp(0.0, CPA_HORIZON_S) } else { 0.0 };
    let cx = dp[0] + dv[0] * t;
    let cy = dp[1] + dv[1] * t;
    let cz = dp[2] + dv[2] * t;
    sqrtf(cx * cx + cy * cy + cz * cz) - (self_r + obs_r)
}

/// Geometric deterministic tie-break key for contacts not in `path_parallel::ids_table()` (e.g. non-ships).
/// Depends strictly on deterministic world-space position, radius, and flags — never on local memory or IDs.
#[inline]
pub(crate) fn geometric_key(world_pos: [f32; 4], radius: f32, is_ship: u8, is_special: u8) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in [
        u64::from(world_pos[0].to_bits()),
        u64::from(world_pos[1].to_bits()),
        u64::from(world_pos[2].to_bits()),
        u64::from(radius.to_bits()),
        u64::from(is_ship) | (u64::from(is_special) << 8),
    ] {
        h = (h ^ w).wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Normalized net local-space avoidance repulsion vector for compare-mode (`mode == 2`) angle check.
/// Returns `None` when no contact exerts significant repulsion.
pub(crate) fn net_avoidance_dir(contacts: &[AvoidanceContact], self_r: f32) -> Option<[f32; 3]> {
    let mut sum = [0.0f32; 3];
    for c in contacts {
        let p = c.local_tf.pos;
        let d_sq = p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
        if d_sq < 1e-4 {
            continue;
        }
        let d = sqrtf(d_sq);
        let clear = (d - (self_r + c.radius)).max(1.0);
        if clear > 2500.0 {
            continue;
        }
        let w = 1.0 / (clear * clear);
        let inv_d = 1.0 / d;
        sum[0] -= p[0] * inv_d * w;
        sum[1] -= p[1] * inv_d * w;
        sum[2] -= p[2] * inv_d * w;
    }
    let mag_sq = sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2];
    if mag_sq < 1e-12 {
        return None;
    }
    let inv = 1.0 / sqrtf(mag_sq);
    Some([sum[0] * inv, sum[1] * inv, sum[2] * inv])
}
