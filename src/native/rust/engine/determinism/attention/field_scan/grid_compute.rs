//! The anchor and the draws a capsule may reach: per capsule its draw intervals, and for many capsules a grid of
//! 64^3 cells over the draws, marked box by box or row by row (C's fsc_span, fsc_mark, fsc_rows, fsc_full and
//! fsc_anchor). Doubles in C's exact association; float to integer casts as C's.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // C's `!(x < y)` keeps a NaN on the refusing side
#![allow(clippy::needless_range_loop)] // C's index loops over parallel arrays, kept side by side with the C
use core::sync::atomic::AtomicI64;
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::float::to_u32_c;
use x4::math::{ceil, floor, sqrt};

use super::c_api;
use super::shapes_read::{FLOAT_BYTES, float_read};
use super::state::STATE;
use super::types::{
    CELL_SHIFT, Context, DRAW_UNIT, EXACT, FINE_MIN, GRID, Group, MARKS, Shape, chain_step, why,
};

/// Bytes of a draw's grid as cells: the whole grid's cell count (C's FSC_GRID^3).
const GRID_CELLS: u64 = (GRID * GRID * GRID) as u64;
/// One grid cell in draw units (C's `2.0 / FSC_GRID`).
const CELL: f64 = 2.0 / GRID as f64;
/// The last grid cell of a draw (C's `FSC_GRID - 1u`).
const LAST_CELL: u32 = GRID as u32 - 1;

/// A draw interval as u32 values (C's fsc_span's out parameters and answer).
#[derive(Clone, Copy)]
pub struct Span {
    /// The interval reaches the cell (C's answer 1).
    pub reaches: bool,
    /// The first u32 value.
    pub first: u32,
    /// The last u32 value.
    pub last: u32,
}

/// An interval of a draw (in draw units, 0..2) as u32 values, with slack for the draw's float rounding and the
/// bound's own; NaN: the whole range (C's fsc_span).
pub fn span_compute(lo: f64, hi: f64) -> Span {
    let ulo = floor((lo - (lo.abs() + 2.0) * 2.5e-7) * 2_147_483_648.0) - 2.0;
    let uhi = ceil((hi + (hi.abs() + 2.0) * 2.5e-7) * 2_147_483_648.0) + 2.0;
    if ulo.is_nan() || uhi.is_nan() {
        return Span { reaches: true, first: 0, last: u32::MAX }; // not a number: the whole range
    }
    if ulo > 4_294_967_295.0 || uhi < 0.0 {
        return Span { reaches: false, first: 1, last: 0 };
    }
    let first = if ulo <= 0.0 { 0 } else { to_u32_c(ulo) };
    let last = if uhi >= 4_294_967_295.0 { u32::MAX } else { to_u32_c(uhi) };
    Span { reaches: true, first, last }
}

/// The 64-bit row mask of draw-3 cells x0..=x1 (C's `(x1 >= 63u ? ~0ull : (1ull << (x1 + 1u)) - 1ull) & ~((1ull
/// << x0) - 1ull)`).
pub fn row_mask(x0: u32, x1: u32) -> u64 {
    (if x1 >= 63 { !0u64 } else { (1u64 << (x1 + 1)) - 1 }) & !((1u64 << x0) - 1)
}

/// The grid cells a box of draws may touch, marked; false: the box is the whole grid (C's fsc_mark).
fn box_mark(c: &Context, lo: &[u32; 3], hi: &[u32; 3], marks: &mut u32) -> bool {
    let (z0, z1, y0, y1) =
        (lo[0] >> CELL_SHIFT, hi[0] >> CELL_SHIFT, lo[1] >> CELL_SHIFT, hi[1] >> CELL_SHIFT);
    let (x0, x1) = (lo[2] >> CELL_SHIFT, hi[2] >> CELL_SHIFT);
    let row = row_mask(x0, x1);
    if z0 == 0 && z1 == LAST_CELL && y0 == 0 && y1 == LAST_CELL && row == !0u64 {
        return false;
    }
    for z in z0..=z1 {
        c.slab.set(c.slab.get() | 1u64 << z);
        for y in y0..=y1 {
            c.grid.set_at2(z as usize, y as usize, c.grid.at2(z as usize, y as usize) | row);
        }
    }
    *marks = marks.wrapping_add(
        (z1.wrapping_sub(z0).wrapping_add(1)).wrapping_mul(y1.wrapping_sub(y0).wrapping_add(1)),
    );
    true
}

/// One capsule against the rows it may reach (draw 1's cells z0..=z1, draw 2's y0..=y1), marked: within the
/// radius plus a row's half width of the axis, held to the segment's ends moved out (C's fsc_rows; doubles).
fn rows_mark(c: &Context, h: &Shape, g: &Group, cells: [u32; 4]) {
    let [z0, z1, y0, y1] = cells;
    let col = g.col.get();
    let e = col[2];
    let d = h.d.get();
    let a = h.a.get();
    let base = g.base.get();
    let dd = h.dd.get();
    let (mut n0, mut n1, mut ee, mut ed) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..3 {
        n0 += col[0][i] * col[0][i];
        n1 += col[1][i] * col[1][i];
        ee += e[i] * e[i];
        ed += e[i] * d[i];
    }
    let half = (0.5 * CELL + 1e-6) * (sqrt(n0) + sqrt(n1));
    let wide = (h.reach.get() + half) * (1.0 + 1e-9);
    let wide2 = wide * wide;
    let line = dd > 0.0;
    let a2 = if line { ee - ed * ed / dd } else { ee };
    let along = if line { (half + 2.0 * g.eps.get()) * (1.0 + 1e-9) / sqrt(dd) } else { 0.0 };
    for z in z0..=z1 {
        for y in y0..=y1 {
            let f1 = (f64::from(z) + 0.5) * CELL;
            let f2 = (f64::from(y) + 0.5) * CELL;
            let (mut qe, mut qd, mut qq, mut lo, mut hi) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 2.0f64);
            for i in 0..3 {
                let q = base[i] + f1 * col[0][i] + f2 * col[1][i] - a[i];
                qe += q * e[i];
                qd += q * d[i];
                qq += q * q;
            }
            // Within "wide" of the endless axis: a2 x^2 + 2 b x + cc <= 0; a row along the axis: all or none.
            let b = if line { qe - qd * ed / dd } else { qe };
            let cc = (if line { qq - qd * qd / dd } else { qq }) - wide2;
            if a2 > 1e-12 * ee {
                let disc = b * b - a2 * cc + 1e-9 * (b * b + (a2 * cc).abs());
                if disc < 0.0 {
                    continue;
                }
                if !disc.is_nan() {
                    let root = sqrt(disc);
                    lo = (-b - root) / a2;
                    hi = (-b + root) / a2;
                } // not a number: the whole row
            } else if cc > 0.0 {
                continue;
            }
            // Between the segment's ends, each moved out: t = (qd + x ed) / dd within -along .. 1 + along.
            if line {
                if ed.abs() > 1e-12 * dd {
                    let x0 = (-along * dd - qd) / ed;
                    let x1 = ((1.0 + along) * dd - qd) / ed;
                    if (if x0 < x1 { x0 } else { x1 }) > lo {
                        lo = if x0 < x1 { x0 } else { x1 };
                    }
                    if (if x0 < x1 { x1 } else { x0 }) < hi {
                        hi = if x0 < x1 { x1 } else { x0 };
                    }
                } else {
                    let t = qd / dd;
                    if t < -along || t > 1.0 + along {
                        continue;
                    }
                }
            }
            if lo > hi {
                continue;
            }
            let span = span_compute(lo, hi);
            if !span.reaches {
                continue;
            }
            let row = row_mask(span.first >> CELL_SHIFT, span.last >> CELL_SHIFT);
            c.grid.set_at2(z as usize, y as usize, c.grid.at2(z as usize, y as usize) | row);
            c.slab.set(c.slab.get() | 1u64 << z);
        }
    }
}

/// No skip for this fill: the grid says nothing (C's fsc_full).
fn full_latch(c: &Context, reason: &AtomicI64) {
    c.usable.set(0);
    c.why.set(why::FULL);
    STATE.no_full.fetch_add(1, SeqCst);
    reason.fetch_add(1, SeqCst);
}

/// The anchor (chain state `state`, X4's position `point`): every capsule's draw intervals, and for many capsules
/// the grid, by boxes of axis pieces or row by row within a budget (C's fsc_anchor).
pub fn anchor_compute(index: usize, point: Address, state: u64) {
    let c = &STATE.contexts[index];
    let mut l = state;
    let mut f0 = c.f0.get();
    for k in 0..3 {
        l = chain_step(l);
        f0[k] = f64::from(l as u32) * DRAW_UNIT;
    }
    c.f0.set(f0);
    let mut point0 = c.point0.get();
    for i in 0..3 {
        point0[i] = f64::from(float_read(point.offset(i * FLOAT_BYTES)));
    }
    c.point0.set(point0);
    for g in &c.group[..c.groups.get() as usize] {
        let (m, b, col) = (g.m.get(), g.b.get(), g.col.get());
        let mut base = g.base.get();
        for i in 0..3 {
            base[i] = m[i][0] * point0[0] + m[i][1] * point0[1] + m[i][2] * point0[2] + b[i]
                - f0[0] * col[0][i]
                - f0[1] * col[1][i]
                - f0[2] * col[2][i];
        }
        g.base.set(base);
    }
    let grid = c.shapes.get() as usize > EXACT;
    let mut fine = grid && c.count.get() >= FINE_MIN;
    let mut marks = 0u32;
    if grid {
        c.grid_clear();
        c.slab.set(0);
    }
    c.anchored.set(1);
    c.fine.set(0);
    let shapes = c_api::shapes_of(index);
    for s in 0..c.shapes.get() as usize {
        let h = &shapes[s];
        let g = &c.group[h.group.get() as usize];
        let bounds = shape_bounds(h, g);
        if !grid {
            let (mut lo0, mut hi0) = (c.lo0.get(), c.hi0.get());
            lo0[s] = h.lo.at(0);
            hi0[s] = h.hi.at(0);
            c.lo0.set(lo0);
            c.hi0.set(hi0);
            along_compute(h, g);
            continue;
        }
        if !bounds.numbers {
            full_latch(c, &STATE.full_numbers);
            return; // no bound for this capsule
        }
        if !bounds.reaches || fine {
            continue;
        }
        if !pieces_mark(c, &bounds, &mut marks) {
            fine = true; // the boxes say nothing: row by row, from the start
        }
    }
    if !grid {
        if c.shapes.get() == 1 && shapes[0].dd.get() > 0.0 && shapes[0].ends.get()[1] < f64::INFINITY {
            STATE.flats.fetch_add(1, SeqCst);
        }
        return;
    }
    if fine && !rows_fill(c, shapes) {
        return;
    }
    c.gridded.set(1);
    STATE.grids.fetch_add(1, SeqCst);
}

/// A candidate's (x - a) . d as a sum over its u32 draws (C's fsc_along).
fn along_compute(h: &Shape, g: &Group) {
    let (a, d, base, col) = (h.a.get(), h.d.get(), g.base.get(), g.col.get());
    let mut along = [0.0f64; 4];
    for i in 0..3 {
        along[0] += (base[i] - a[i]) * d[i];
        for k in 0..3 {
            along[k + 1] += col[k][i] * d[i];
        }
    }
    for k in 0..3 {
        along[k + 1] *= DRAW_UNIT;
    }
    h.along.set(along);
}

/// A capsule's draws in its group's space: where its axis ends fall and how far its radius reaches per draw.
struct Bounds {
    /// Draws of a.
    va: [f64; 3],
    /// Draws of b.
    vb: [f64; 3],
    /// The radius in draws.
    reach: [f64; 3],
    /// Every draw's interval reaches the cell.
    reaches: bool,
    /// Every number is in range (and the group is boxed).
    numbers: bool,
}

/// A capsule's per-draw intervals into its lo / hi, with its draws (C's first loop of fsc_anchor per capsule).
fn shape_bounds(h: &Shape, g: &Group) -> Bounds {
    let boxed = g.boxed.get() != 0;
    let mut bounds = Bounds { va: [0.0; 3], vb: [0.0; 3], reach: [0.0; 3], reaches: true, numbers: boxed };
    let (a, d, base, w, wn) = (h.a.get(), h.d.get(), g.base.get(), g.w.get(), g.wn.get());
    let (mut lo, mut hi) = (h.lo.get(), h.hi.get());
    for k in 0..3 {
        lo[k] = 0;
        hi[k] = u32::MAX;
        h.lo.set(lo);
        h.hi.set(hi);
        if !boxed {
            continue;
        }
        let (va, vb) = (&mut bounds.va, &mut bounds.vb);
        for i in 0..3 {
            va[k] += w[k][i] * (a[i] - base[i]);
            vb[k] += w[k][i] * (a[i] + d[i] - base[i]);
        }
        bounds.reach[k] = h.reach.get() * wn[k];
        if !(va[k].abs() < 1e30) || !(vb[k].abs() < 1e30) || !(bounds.reach[k] < 1e30) {
            bounds.numbers = false;
            continue;
        }
        let (low, high) = if va[k] < vb[k] { (va[k], vb[k]) } else { (vb[k], va[k]) };
        let span = span_compute(low - bounds.reach[k], high + bounds.reach[k]);
        lo[k] = span.first;
        hi[k] = span.last;
        h.lo.set(lo);
        h.hi.set(hi);
        bounds.reaches &= span.reaches;
    }
    bounds
}

/// A small fill: the part of the capsule's axis that runs through the cell, cut into pieces of about a grid cell
/// (or half its radius), each piece's box of draws marked; false when the boxes say nothing (C's piece loop).
fn pieces_mark(c: &Context, bounds: &Bounds, marks: &mut u32) -> bool {
    let (va, vb, reach) = (&bounds.va, &bounds.vb, &bounds.reach);
    let (mut t0, mut t1, mut longest, mut wide) = (0.0f64, 1.0f64, 0.0f64, 0.0f64);
    let mut out = false;
    for k in 0..3 {
        let lo = -reach[k] - 1e-3;
        let hi = 2.0 + reach[k] + 1e-3;
        let dk = vb[k] - va[k];
        if reach[k] > wide {
            wide = reach[k];
        }
        if dk.abs() < 1e-12 {
            out |= va[k] < lo || va[k] > hi;
            continue;
        }
        let x = (lo - va[k]) / dk;
        let y = (hi - va[k]) / dk;
        if (if x < y { x } else { y }) > t0 {
            t0 = if x < y { x } else { y };
        }
        if (if x < y { y } else { x }) < t1 {
            t1 = if x < y { y } else { x };
        }
    }
    if out || t0 > t1 {
        return true;
    }
    for k in 0..3 {
        let e = (vb[k] - va[k]).abs() * (t1 - t0);
        if e > longest {
            longest = e;
        }
    }
    let piece = if wide * 0.5 > CELL { wide * 0.5 } else { CELL };
    let parts = if longest / piece < 255.0 { to_u32_c(longest / piece) + 1 } else { 256 };
    for i in 0..parts {
        let ta = t0 + (t1 - t0) * f64::from(i) / f64::from(parts);
        let tb = t0 + (t1 - t0) * f64::from(i + 1) / f64::from(parts);
        let (mut lo, mut hi) = ([0u32; 3], [0u32; 3]);
        let mut inside = true;
        for k in 0..3 {
            let p = va[k] + (vb[k] - va[k]) * ta;
            let q = va[k] + (vb[k] - va[k]) * tb;
            let (low, high) = if p < q { (p, q) } else { (q, p) };
            let span = span_compute(low - reach[k], high + reach[k]);
            lo[k] = span.first;
            hi[k] = span.last;
            inside &= span.reaches;
        }
        if !inside {
            continue;
        }
        if !box_mark(c, &lo, &hi, marks) || *marks > MARKS {
            return false;
        }
    }
    true
}

/// Row by row: every capsule's rows within the budget (65536 + count * capsules / 16), the rest by its whole box;
/// false when the grid is marked all over (no skip). C's `if (fine)` part of fsc_anchor.
fn rows_fill(c: &Context, shapes: &[Shape]) -> bool {
    let budget = 65536u64 + u64::from(c.count.get()) * u64::from(c.shapes.get()) / 16;
    let (mut rows, mut marked) = (0u64, 0u64);
    c.grid_clear();
    c.slab.set(0);
    for h in &shapes[..c.shapes.get() as usize] {
        let (lo, hi) = (h.lo.get(), h.hi.get());
        if lo[0] > hi[0] || lo[1] > hi[1] || lo[2] > hi[2] {
            continue;
        }
        let (z0, z1, y0, y1) =
            (lo[0] >> CELL_SHIFT, hi[0] >> CELL_SHIFT, lo[1] >> CELL_SHIFT, hi[1] >> CELL_SHIFT);
        let own =
            u64::from(z1.wrapping_sub(z0).wrapping_add(1)) * u64::from(y1.wrapping_sub(y0).wrapping_add(1));
        if rows + own <= budget {
            rows += own;
            rows_mark(c, h, &c.group[h.group.get() as usize], [z0, z1, y0, y1]);
            continue;
        }
        let row = row_mask(lo[2] >> CELL_SHIFT, hi[2] >> CELL_SHIFT);
        for z in z0..=z1 {
            c.slab.set(c.slab.get() | 1u64 << z);
            for y in y0..=y1 {
                c.grid.set_at2(z as usize, y as usize, c.grid.at2(z as usize, y as usize) | row);
            }
        }
        STATE.fine_boxed.fetch_add(1, SeqCst);
    }
    for z in 0..GRID {
        for y in 0..GRID {
            marked += u64::from(c.grid.at2(z, y).count_ones());
        }
    }
    if marked == GRID_CELLS {
        full_latch(c, &STATE.full_whole);
        return false;
    }
    c.fine.set(1);
    STATE.fines.fetch_add(1, SeqCst);
    STATE.fine_marked.fetch_add((marked * 1000 / GRID_CELLS) as i64, SeqCst);
    true
}
