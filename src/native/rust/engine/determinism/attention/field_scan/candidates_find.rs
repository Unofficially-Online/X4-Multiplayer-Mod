//! The candidates certainly outside every capsule, and the scan over X4's random chain to the first one that is
//! not (C's fsc_outside and fsc_scan).
#![allow(clippy::neg_cmp_op_on_partial_ord)] // C's `!(x > y)` counts a NaN as in reach
use super::c_api;
use super::types::{CELL_SHIFT, Context, DRAW_UNIT, chain_step};

/// Whether grid row [z][y] has draw-3 cell x marked.
fn grid_marked(c: &Context, z: u32, y: u32, x: u32) -> bool {
    (c.grid.at2(z as usize, y as usize) >> x) & 1 != 0
}

/// The candidate of draws u1, u2, u3 is certainly outside every capsule: by the grid for many capsules; for a
/// few, the draws' intervals first, then the flat ends (a point before or past them is outside whatever its
/// distance), then the distance to the capsule's segment (C's fsc_outside).
pub fn outside_find(c: &Context, index: usize, u1: u32, u2: u32, u3: u32) -> bool {
    if c.gridded.get() != 0 {
        return !grid_marked(c, u1 >> CELL_SHIFT, u2 >> CELL_SHIFT, u3 >> CELL_SHIFT);
    }
    let shapes = c_api::shapes_of(index);
    for h in &shapes[..c.shapes.get() as usize] {
        let g = &c.group[h.group.get() as usize];
        let (lo, hi) = (h.lo.get(), h.hi.get());
        if u1 < lo[0] || u1 > hi[0] || u2 < lo[1] || u2 > hi[1] || u3 < lo[2] || u3 > hi[2] {
            continue;
        }
        let (at, ends) = (h.along.get(), h.ends.get());
        let t = at[0] + f64::from(u1) * at[1] + f64::from(u2) * at[2] + f64::from(u3) * at[3];
        if t < ends[0] || t > ends[1] {
            continue;
        }
        let f1 = f64::from(u1) * DRAW_UNIT;
        let f2 = f64::from(u2) * DRAW_UNIT;
        let f3 = f64::from(u3) * DRAW_UNIT;
        let (base, col, a, d) = (g.base.get(), g.col.get(), h.a.get(), h.d.get());
        let (mut vd, mut vv) = (0.0f64, 0.0f64);
        for i in 0..3 {
            let v = base[i] + f1 * col[0][i] + f2 * col[1][i] + f3 * col[2][i] - a[i];
            vd += v * d[i];
            vv += v * v;
        }
        // The nearest point of the segment a..b: at t = v.d / d.d held to 0..1.
        let dd = h.dd.get();
        let mut dist2 = vv;
        if dd > 0.0 && vd > 0.0 {
            dist2 = if vd >= dd { vv - 2.0 * vd + dd } else { vv - vd * vd / dd };
        }
        if !(dist2 > h.r2.get()) {
            return false; // in reach of this capsule, or not a number
        }
    }
    true
}

/// All draws of one axis (2^32), as f64.
const DRAWS: f64 = 4_294_967_296.0;

/// `scan_find` for a fill of one shape: two draws and the flat ends tell most candidates apart, the third draw is
/// made only for the rest. A ring as flat as Saturn's (195,000 km wide, 2 km thick) that lies aslant in its cells has
/// 178 million candidates of which one in a thousand is in it (C's fsc_scan_flat).
fn scan_flat_find(c: &Context, index: usize, k: u32, count: u32, state: u64) -> (u32, u64) {
    let shape = &c_api::shapes_of(index)[0];
    let (at, ends) = (shape.along.get(), shape.ends.get());
    let (lo, hi) = (c.lo0.get()[0], c.hi0.get()[0]);
    // What draw 3 can still add, either way, and a hair for the sums' own rounding.
    let last = at[3] * DRAWS;
    let hair = 1e-9 * shape.dd.get();
    let low = ends[0] - (if last > 0.0 { last } else { 0.0 }) - hair;
    let high = ends[1] - (if last < 0.0 { last } else { 0.0 }) + hair;
    let mut s = state;
    let mut j = k.wrapping_add(1);
    while j < count {
        let next = chain_step(s);
        let l1 = chain_step(next);
        let u1 = l1 as u32;
        if u1 >= lo && u1 <= hi {
            let l2 = chain_step(l1);
            let t = at[0] + f64::from(u1) * at[1] + f64::from(l2 as u32) * at[2];
            let is_past = t < low || t > high; // a number that is none is not
            if !is_past && !outside_find(c, index, u1, l2 as u32, chain_step(l2) as u32) {
                break;
            }
        }
        s = next;
        j += 1;
    }
    (j, s)
}

/// From candidate k with chain state `state`: the first later candidate not certainly outside (or count), and the
/// chain state of the candidate before it, as X4's loop holds it there (C's fsc_scan).
pub fn scan_find(c: &Context, index: usize, k: u32, count: u32, state: u64) -> (u32, u64) {
    let mut s = state;
    let mut j = k.wrapping_add(1);
    if c.gridded.get() != 0 {
        let slab = c.slab.get();
        while j < count {
            let next = chain_step(s);
            let l1 = chain_step(next);
            let z = (l1 as u32) >> CELL_SHIFT;
            if (slab >> z) & 1 != 0 {
                let l2 = chain_step(l1);
                let l3 = chain_step(l2);
                if grid_marked(c, z, (l2 as u32) >> CELL_SHIFT, (l3 as u32) >> CELL_SHIFT) {
                    break;
                }
            }
            s = next;
            j += 1;
        }
        return (j, s);
    }
    let (lo0, hi0) = (c.lo0.get(), c.hi0.get());
    let shapes = c.shapes.get() as usize;
    if shapes == 1 {
        return scan_flat_find(c, index, k, count, state);
    }
    while j < count {
        let next = chain_step(s);
        let l1 = chain_step(next);
        let u1 = l1 as u32;
        let mut reach = 0u32;
        for i in 0..shapes {
            reach |= u32::from(u1 >= lo0[i]) & u32::from(u1 <= hi0[i]);
        }
        if reach != 0 {
            let l2 = chain_step(l1);
            let l3 = chain_step(l2);
            if !outside_find(c, index, u1, l2 as u32, l3 as u32) {
                break;
            }
        }
        s = next;
        j += 1;
    }
    (j, s)
}
