//! Strict IEEE-754 non-FMA lane-parallel SoA kernels for `SimStore` (Section 6 #1).
//! Structured over fixed `[f64; 4]` and `[f32; 8]` lanes so LLVM emits AVX2 `vaddps`/`vmulps`/`vaddpd`/`vmulpd`
//! under `-C target-cpu=x86-64-v3 -C target-feature=-fma` with 100% bit-exact scalar parity and zero `unsafe`.

/// Minimum squared segment length treated as non-degenerate in swept prefiltering.
const SEG_LEN_EPS: f64 = 1.0e-18;
/// Conservative relative/absolute radius padding ensuring zero false negatives at grazing tangencies.
const PREFILTER_EPS: f64 = 1.0e-6;

/// Integrate 4 entities along one coordinate axis using exact non-FMA kinematics order.
#[inline]
pub(crate) fn integrate_axis_x4(
    pos: &[f64; 4],
    vel: &[f32; 4],
    acc: &[f32; 4],
    dt: f32,
) -> ([f64; 4], [f32; 4]) {
    let dt64 = f64::from(dt);
    let half_dt2 = 0.5 * dt64 * dt64;
    let mut pos_out = [0.0_f64; 4];
    let mut vel_out = [0.0_f32; 4];
    for i in 0..4 {
        pos_out[i] = (pos[i] + f64::from(vel[i]) * dt64) + f64::from(acc[i]) * half_dt2;
        vel_out[i] = vel[i] + acc[i] * dt;
    }
    (pos_out, vel_out)
}

/// Integrate 4 entities' 3D position and velocity, matching `movement::integrate_entity` bit-for-bit.
#[inline]
pub(crate) fn integrate_pos_vel_x4(
    pos_in: &[[f64; 3]; 4],
    vel_in: &[[f32; 3]; 4],
    acc_in: &[[f32; 3]; 4],
    dt: f32,
) -> ([[f64; 3]; 4], [[f32; 3]; 4]) {
    let px = [pos_in[0][0], pos_in[1][0], pos_in[2][0], pos_in[3][0]];
    let py = [pos_in[0][1], pos_in[1][1], pos_in[2][1], pos_in[3][1]];
    let pz = [pos_in[0][2], pos_in[1][2], pos_in[2][2], pos_in[3][2]];

    let vx = [vel_in[0][0], vel_in[1][0], vel_in[2][0], vel_in[3][0]];
    let vy = [vel_in[0][1], vel_in[1][1], vel_in[2][1], vel_in[3][1]];
    let vz = [vel_in[0][2], vel_in[1][2], vel_in[2][2], vel_in[3][2]];

    let ax = [acc_in[0][0], acc_in[1][0], acc_in[2][0], acc_in[3][0]];
    let ay = [acc_in[0][1], acc_in[1][1], acc_in[2][1], acc_in[3][1]];
    let az = [acc_in[0][2], acc_in[1][2], acc_in[2][2], acc_in[3][2]];

    let (ox, ovx) = integrate_axis_x4(&px, &vx, &ax, dt);
    let (oy, ovy) = integrate_axis_x4(&py, &vy, &ay, dt);
    let (oz, ovz) = integrate_axis_x4(&pz, &vz, &az, dt);

    let pos_out =
        [[ox[0], oy[0], oz[0]], [ox[1], oy[1], oz[1]], [ox[2], oy[2], oz[2]], [ox[3], oy[3], oz[3]]];
    let vel_out = [
        [ovx[0], ovy[0], ovz[0]],
        [ovx[1], ovy[1], ovz[1]],
        [ovx[2], ovy[2], ovz[2]],
        [ovx[3], ovy[3], ovz[3]],
    ];
    (pos_out, vel_out)
}

/// Regenerate and clamp 8 entities' shields branchlessly, matching `movement::integrate_entity` bit-for-bit.
#[inline]
pub(crate) fn regen_shield_x8(
    shield: &[f32; 8],
    max_shield: &[f32; 8],
    regen: &[f32; 8],
    dt: f32,
) -> [f32; 8] {
    let mut out = [0.0_f32; 8];
    for i in 0..8 {
        let max_s = if max_shield[i] > 0.0 { max_shield[i] } else { 0.0 };
        let raw = shield[i] + regen[i] * dt;
        let lo = if raw < 0.0 { 0.0 } else { raw };
        out[i] = if lo > max_s { max_s } else { lo };
    }
    out
}

/// Compute 4 squared Euclidean distances from `origin` to SoA target coordinate lanes.
#[inline]
pub(crate) fn distance_sq_soa_x4(origin: [f64; 3], tx: &[f64; 4], ty: &[f64; 4], tz: &[f64; 4]) -> [f64; 4] {
    let mut out = [0.0_f64; 4];
    for i in 0..4 {
        let dx = tx[i] - origin[0];
        let dy = ty[i] - origin[1];
        let dz = tz[i] - origin[2];
        out[i] = (dx * dx + dy * dy) + dz * dz;
    }
    out
}

/// Compute 4 squared Euclidean distances from `origin` to `targets` for radar and range culling.
#[inline]
pub(crate) fn distance_sq_x4(origin: [f64; 3], targets: &[[f64; 3]; 4]) -> [f64; 4] {
    let tx = [targets[0][0], targets[1][0], targets[2][0], targets[3][0]];
    let ty = [targets[0][1], targets[1][1], targets[2][1], targets[3][1]];
    let tz = [targets[0][2], targets[1][2], targets[2][2], targets[3][2]];
    distance_sq_soa_x4(origin, &tx, &ty, &tz)
}

/// Branchless 4-wide swept-sphere prefilter returning a 4-bit mask of exact-test candidates.
/// Bit `i` is guaranteed set whenever `combat::swept_segment_sphere` can return `Some(_)`.
#[inline]
pub(crate) fn swept_sphere_prefilter_x4(
    seg_start: [f64; 3],
    seg_end: [f64; 3],
    centers: &[[f64; 3]; 4],
    radii: &[f32; 4],
) -> u8 {
    let cx = [centers[0][0], centers[1][0], centers[2][0], centers[3][0]];
    let cy = [centers[0][1], centers[1][1], centers[2][1], centers[3][1]];
    let cz = [centers[0][2], centers[1][2], centers[2][2], centers[3][2]];

    let dpx = seg_end[0] - seg_start[0];
    let dpy = seg_end[1] - seg_start[1];
    let dpz = seg_end[2] - seg_start[2];
    let seg_len_sq = (dpx * dpx + dpy * dpy) + dpz * dpz;

    let dist_sq = if seg_len_sq > SEG_LEN_EPS && seg_len_sq.is_finite() {
        let inv_len_sq = 1.0 / seg_len_sq;
        let mut out = [0.0_f64; 4];
        for i in 0..4 {
            let vx = cx[i] - seg_start[0];
            let vy = cy[i] - seg_start[1];
            let vz = cz[i] - seg_start[2];
            let proj = (vx * dpx + vy * dpy) + vz * dpz;
            let raw_t = proj * inv_len_sq;
            let t0 = if raw_t < 0.0 { 0.0 } else { raw_t };
            let t = if t0 > 1.0 { 1.0 } else { t0 };
            let rx = vx - dpx * t;
            let ry = vy - dpy * t;
            let rz = vz - dpz * t;
            out[i] = (rx * rx + ry * ry) + rz * rz;
        }
        out
    } else {
        distance_sq_soa_x4(seg_start, &cx, &cy, &cz)
    };

    let mut mask = 0u8;
    for i in 0..4 {
        let r = f64::from(radii[i]);
        let r_pad = r + PREFILTER_EPS * (1.0 + r);
        let hit = r > 0.0 && r.is_finite() && dist_sq[i] <= r_pad * r_pad;
        mask |= u8::from(hit) << i;
    }
    mask
}

/// Unit tests verifying bit-exact scalar parity and swept-sphere prefilter invariants.
#[cfg(test)]
mod tests {
    use super::super::bank::{FLAG_ALIVE, IDENTITY_QUAT};
    use super::super::combat::swept_segment_sphere;
    use super::super::movement::{EntityMotionIn, integrate_entity};
    use super::{distance_sq_x4, integrate_pos_vel_x4, regen_shield_x8, swept_sphere_prefilter_x4};

    /// Verify 4-wide kinematics matches `movement::integrate_entity` bit-for-bit across normal and edge `dt` values.
    #[test]
    fn integrate_pos_vel_x4_bit_exact_with_movement() {
        let pos_in = [
            [0.0, 0.0, 0.0],
            [-450_123.75, 128_900.125, -0.5],
            [17.3, -99.7, 420_000.25],
            [-1.25e-4, 3.5e5, -8.125e4],
        ];
        let vel_in =
            [[0.0, 0.0, 0.0], [-215.5, 48.25, -12.75], [900.0, -333.3, 12.1], [0.125, -0.0625, 1024.5]];
        let acc_in = [[0.0, 0.0, 0.0], [4.5, -9.25, 1.125], [-18.75, 22.4, -0.05], [0.0, -100.5, 50.25]];

        for dt in [0.0_f32, 1.0_f32 / 60.0_f32, 1.0e-5_f32, 2.5_f32] {
            let (pos_out, vel_out) = integrate_pos_vel_x4(&pos_in, &vel_in, &acc_in, dt);
            for lane in 0..4 {
                let scalar = integrate_entity(
                    EntityMotionIn {
                        flags: FLAG_ALIVE,
                        pos: pos_in[lane],
                        vel: vel_in[lane],
                        accel: acc_in[lane],
                        rot: IDENTITY_QUAT,
                        ang_vel: [0.0; 3],
                        shield: 0.0,
                        max_shield: 0.0,
                        shield_regen: 0.0,
                        parent_delta: [0.0; 3],
                    },
                    dt,
                );
                for axis in 0..3 {
                    assert_eq!(
                        pos_out[lane][axis].to_bits(),
                        scalar.pos[axis].to_bits(),
                        "pos mismatch at lane {lane} axis {axis} dt {dt}"
                    );
                    assert_eq!(
                        vel_out[lane][axis].to_bits(),
                        scalar.vel[axis].to_bits(),
                        "vel mismatch at lane {lane} axis {axis} dt {dt}"
                    );
                }
            }
        }
    }

    /// Verify 8-wide branchless shield regen matches `movement::integrate_entity` bit-for-bit across clamping edges.
    #[test]
    fn regen_shield_x8_bit_exact_with_movement() {
        let shield = [0.0, 50.0, 99.5, 120.0, 10.0, -5.0, -0.0, 33.333];
        let max_shield = [100.0, 100.0, 100.0, 100.0, 0.0, -10.0, 80.0, 60.0];
        let regen = [15.0, 6.25, 40.0, 10.0, 5.0, 12.0, -0.0, -2500.0];

        for dt in [0.0_f32, 1.0_f32 / 60.0_f32, 1.0_f32] {
            let simd_out = regen_shield_x8(&shield, &max_shield, &regen, dt);
            for lane in 0..8 {
                let scalar = integrate_entity(
                    EntityMotionIn {
                        flags: FLAG_ALIVE,
                        pos: [0.0; 3],
                        vel: [0.0; 3],
                        accel: [0.0; 3],
                        rot: IDENTITY_QUAT,
                        ang_vel: [0.0; 3],
                        shield: shield[lane],
                        max_shield: max_shield[lane],
                        shield_regen: regen[lane],
                        parent_delta: [0.0; 3],
                    },
                    dt,
                );
                assert_eq!(
                    simd_out[lane].to_bits(),
                    scalar.shield.to_bits(),
                    "shield mismatch at lane {lane} dt {dt}"
                );
            }
        }
    }

    /// Verify 4-wide squared-distance prefilter matches scalar `dx*dx + dy*dy + dz*dz` bit-for-bit.
    #[test]
    fn distance_sq_x4_bit_exact_with_scalar() {
        let origin = [-1250.5, 4800.25, -99_000.125];
        let targets = [
            origin,
            [-1240.5, 4810.25, -98_980.125],
            [450_000.0, -320_000.5, 110_000.75],
            [-500_000.0, -500_000.0, -500_000.0],
        ];
        let out = distance_sq_x4(origin, &targets);
        for lane in 0..4 {
            let dx = targets[lane][0] - origin[0];
            let dy = targets[lane][1] - origin[1];
            let dz = targets[lane][2] - origin[2];
            let expected = (dx * dx + dy * dy) + dz * dz;
            assert_eq!(out[lane].to_bits(), expected.to_bits(), "dist_sq mismatch at lane {lane}");
        }
    }

    /// Verify swept prefilter has zero false negatives against `combat::swept_segment_sphere` and rejects >95% of misses.
    #[test]
    fn swept_sphere_prefilter_x4_edges_and_rejection() {
        // Lane 0: direct hit, Lane 1: grazing tangent hit, Lane 2: far miss, Lane 3: behind-start miss.
        let p0 = [0.0, 0.0, 0.0];
        let p1 = [100.0, 0.0, 0.0];
        let dp = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let centers = [[50.0, 0.0, 0.0], [50.0, 10.0, 0.0], [50.0, 500.0, -250.0], [-25.0, 0.0, 0.0]];
        let radii = [10.0_f32, 10.0, 10.0, 10.0];
        let mask = swept_sphere_prefilter_x4(p0, p1, &centers, &radii);
        assert_eq!(mask, 0b0011);
        for lane in 0..4 {
            if swept_segment_sphere(p0, dp, centers[lane], radii[lane]).is_some() {
                assert_ne!(mask & (1u8 << lane), 0, "false negative at lane {lane}");
            }
        }

        // Edge cases: zero-length segment (hit vs miss), non-positive radius, NaN radius.
        let deg_centers = [[5.0, 0.0, 0.0], [50.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
        let deg_radii = [10.0_f32, 10.0, 0.0, f32::NAN];
        let deg_mask = swept_sphere_prefilter_x4(p0, p0, &deg_centers, &deg_radii);
        assert_eq!(deg_mask, 0b0001);

        // Large 256-entity sector sweep: prove 0 false negatives and >= 95% rejection rate.
        let seg_s = [-10.0, 0.0, 0.0];
        let seg_e = [30.0, 12.0, -4.0];
        let seg_dp = [seg_e[0] - seg_s[0], seg_e[1] - seg_s[1], seg_e[2] - seg_s[2]];
        let mut passed = 0usize;
        let mut total = 0usize;
        for batch in 0..64usize {
            let mut batch_centers = [[0.0_f64; 3]; 4];
            let mut batch_radii = [12.0_f32; 4];
            for lane in 0..4 {
                let idx = batch * 4 + lane;
                batch_centers[lane] = if idx < 4 {
                    // Place 4 targets directly along or grazing the segment.
                    let frac = (idx as f64) * 0.3;
                    [
                        seg_s[0] + seg_dp[0] * frac,
                        seg_s[1] + seg_dp[1] * frac + if idx == 3 { 11.999 } else { 0.0 },
                        seg_s[2] + seg_dp[2] * frac,
                    ]
                } else {
                    let ring = (idx as f64) * 47.0;
                    [
                        ring - 3000.0,
                        ((idx % 17) as f64 - 8.0) * 180.0 + 120.0,
                        ((idx % 13) as f64) * 95.0 + 60.0,
                    ]
                };
                batch_radii[lane] = if idx % 19 == 0 && idx > 4 { -1.0 } else { 12.0 };
            }
            let m = swept_sphere_prefilter_x4(seg_s, seg_e, &batch_centers, &batch_radii);
            for lane in 0..4 {
                total += 1;
                let kept = (m & (1u8 << lane)) != 0;
                if kept {
                    passed += 1;
                }
                if swept_segment_sphere(seg_s, seg_dp, batch_centers[lane], batch_radii[lane]).is_some() {
                    assert!(kept, "prefilter false negative at batch {batch} lane {lane}");
                }
            }
        }
        let rejected = total - passed;
        assert!(rejected * 100 >= total * 95, "expected >=95% rejection, got {rejected}/{total}");
    }
}
