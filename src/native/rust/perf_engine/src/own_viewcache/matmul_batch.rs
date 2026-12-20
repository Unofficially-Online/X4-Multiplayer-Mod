//! Strict IEEE-754 non-FMA 4x4 matrix composition kernels for `perf/own_viewcache`.
//! Matrices use column-major `[f32; 16]` storage (`m[col * 4 + row]`, translation in `m[12..15]`).
//! Structured over 4-wide `[f32; 4]` lanes so LLVM emits non-FMA SSE/AVX2 instructions matching scalar bit-for-bit.

/// Column-major 4x4 identity matrix.
pub(crate) const IDENTITY_MAT4: [f32; 16] =
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Identity unit quaternion `[x, y, z, w]`.
pub(crate) const IDENTITY_QUAT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Uniform unit scale `[sx, sy, sz]`.
pub(crate) const UNIT_SCALE: [f32; 3] = [1.0, 1.0, 1.0];

/// Convert local `(pos, rot, scale)` into a column-major 4x4 matrix using explicit non-FMA IEEE-754 order.
#[inline]
pub(crate) fn trs_to_mat4(pos: [f32; 3], rot: [f32; 4], scale: [f32; 3]) -> [f32; 16] {
    let x = rot[0];
    let y = rot[1];
    let z = rot[2];
    let w = rot[3];

    let x2 = x + x;
    let y2 = y + y;
    let z2 = z + z;

    let xx = x * x2;
    let xy = x * y2;
    let xz = x * z2;
    let yy = y * y2;
    let yz = y * z2;
    let zz = z * z2;
    let wx = w * x2;
    let wy = w * y2;
    let wz = w * z2;

    let sx = scale[0];
    let sy = scale[1];
    let sz = scale[2];

    [
        (1.0 - (yy + zz)) * sx,
        (xy + wz) * sx,
        (xz - wy) * sx,
        0.0,
        (xy - wz) * sy,
        (1.0 - (xx + zz)) * sy,
        (yz + wx) * sy,
        0.0,
        (xz + wy) * sz,
        (yz - wx) * sz,
        (1.0 - (xx + yy)) * sz,
        0.0,
        pos[0],
        pos[1],
        pos[2],
        1.0,
    ]
}

/// Multiply two column-major 4x4 matrices (`parent * local`) using exact left-to-right non-FMA dot products.
#[inline]
pub(crate) fn mat4_mul_scalar(parent: &[f32; 16], local: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0_f32; 16];
    for col in 0..4 {
        let base = col * 4;
        let l0 = local[base];
        let l1 = local[base + 1];
        let l2 = local[base + 2];
        let l3 = local[base + 3];
        for row in 0..4 {
            let t0 = parent[row] * l0;
            let t1 = parent[4 + row] * l1;
            let t2 = parent[8 + row] * l2;
            let t3 = parent[12 + row] * l3;
            out[base + row] = ((t0 + t1) + t2) + t3;
        }
    }
    out
}

/// Compose one child world matrix from `parent` world matrix and local `(pos, rot, scale)` (scalar reference).
#[inline]
pub(crate) fn compose_world_scalar(
    parent: &[f32; 16],
    pos: [f32; 3],
    rot: [f32; 4],
    scale: [f32; 3],
) -> [f32; 16] {
    let local = trs_to_mat4(pos, rot, scale);
    mat4_mul_scalar(parent, &local)
}

/// Multiply 4 pairs of column-major 4x4 matrices in lane-parallel form, bit-identical to `mat4_mul_scalar`.
#[inline]
pub(crate) fn mat4_mul_batch4(parents: &[[f32; 16]; 4], locals: &[[f32; 16]; 4]) -> [[f32; 16]; 4] {
    let mut p_soa = [[0.0_f32; 4]; 16];
    let mut l_soa = [[0.0_f32; 4]; 16];
    for elem in 0..16 {
        p_soa[elem] = [parents[0][elem], parents[1][elem], parents[2][elem], parents[3][elem]];
        l_soa[elem] = [locals[0][elem], locals[1][elem], locals[2][elem], locals[3][elem]];
    }

    let mut o_soa = [[0.0_f32; 4]; 16];
    for col in 0..4 {
        let base = col * 4;
        let l0 = l_soa[base];
        let l1 = l_soa[base + 1];
        let l2 = l_soa[base + 2];
        let l3 = l_soa[base + 3];
        for row in 0..4 {
            let p0 = p_soa[row];
            let p1 = p_soa[4 + row];
            let p2 = p_soa[8 + row];
            let p3 = p_soa[12 + row];
            let dst = &mut o_soa[base + row];
            for lane in 0..4 {
                let t0 = p0[lane] * l0[lane];
                let t1 = p1[lane] * l1[lane];
                let t2 = p2[lane] * l2[lane];
                let t3 = p3[lane] * l3[lane];
                dst[lane] = ((t0 + t1) + t2) + t3;
            }
        }
    }

    let mut out = [[0.0_f32; 16]; 4];
    for elem in 0..16 {
        out[0][elem] = o_soa[elem][0];
        out[1][elem] = o_soa[elem][1];
        out[2][elem] = o_soa[elem][2];
        out[3][elem] = o_soa[elem][3];
    }
    out
}

/// Compose 4 child world matrices in a single 4-wide non-FMA batch, bit-identical to `compose_world_scalar`.
#[inline]
pub(crate) fn compose_world_batch4(
    parents: &[[f32; 16]; 4],
    pos: &[[f32; 3]; 4],
    rot: &[[f32; 4]; 4],
    scale: &[[f32; 3]; 4],
) -> [[f32; 16]; 4] {
    let locals = [
        trs_to_mat4(pos[0], rot[0], scale[0]),
        trs_to_mat4(pos[1], rot[1], scale[1]),
        trs_to_mat4(pos[2], rot[2], scale[2]),
        trs_to_mat4(pos[3], rot[3], scale[3]),
    ];
    mat4_mul_batch4(parents, &locals)
}

/// Return `true` when two 4x4 matrices have identical IEEE-754 bit patterns in all 16 lanes.
#[allow(dead_code)]
#[inline]
pub(crate) fn matrices_bit_equal(a: &[f32; 16], b: &[f32; 16]) -> bool {
    for i in 0..16 {
        if a[i].to_bits() != b[i].to_bits() {
            return false;
        }
    }
    true
}

/// Maximum elementwise absolute difference between two 4x4 matrices (`f32::INFINITY` if any lane is NaN).
#[inline]
pub(crate) fn max_abs_diff(a: &[f32; 16], b: &[f32; 16]) -> f32 {
    let mut best = 0.0_f32;
    for i in 0..16 {
        let diff = (a[i] - b[i]).abs();
        if diff.is_nan() {
            return f32::INFINITY;
        }
        if diff > best {
            best = diff;
        }
    }
    best
}
