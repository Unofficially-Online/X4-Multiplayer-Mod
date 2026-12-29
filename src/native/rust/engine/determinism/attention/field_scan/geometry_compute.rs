//! A fill's geometry from X4's loop frame and region: its capsules in their groups' spaces, each group's move per
//! draw and its inverse, and the margins (C's fsc_take and fsc_build). Doubles in C's exact association.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // C's `!(x < y)` keeps a NaN on the refusing side
#![allow(clippy::needless_range_loop)] // C's index loops over parallel arrays, kept side by side with the C
use core::ffi::CStr;
use core::sync::atomic::AtomicBool;
use core::sync::atomic::Ordering::{Relaxed, SeqCst};

use x4::Address;
use x4::data::{capsule_group, field_generate_frame as frame, region, spline_tube};
use x4::math::sqrt;
use x4::net;

use super::c_api::{self, FALLOFF_EXCLUDED, FALLOFF_EXCLUDED_END, FALLOFF_INCLUDED, FALLOFF_INCLUDED_END};
use super::c_api::{BOUNDARY_SHAPE, FALLOFF_MOVE, FALLOFF_ROTATION, FIELD_NEAR_SLOT, FIELD_OFFSET_SLOT};
use super::c_api::{GROUP_SHAPES_END, ROW_STRIDE, SHAPE_TEST_SLOT};
use super::fault_latch::odd_latch;
use super::shapes_read::vtable_entry;
use super::shapes_read::{FLOAT_BYTES, POINTER_BYTES, abs3_compute, boundary_read, float_read, shape_read};
use super::state::STATE;
use super::types::{Context, GROUPS, Group, INCLUDED, SHAPES_MAX, Shape, boundary, odd, why};

/// The switch of the flat ends: 0 turns them off, and every shape is a capsule around its axis as before.
const ENDS_SWITCH: &CStr = c"X4MP_FIELD_ENDS";
/// See `ENDS_SWITCH`, as read at the last arming.
static ENDS_OFF: AtomicBool = AtomicBool::new(false);

/// Read `ENDS_SWITCH` (C's fsc_reset).
pub(super) fn ends_read() {
    let mut value = [0; 4];
    let is_off = net::environment_variable(ENDS_SWITCH, &mut value) == 1 && value[0] == b'0';
    ENDS_OFF.store(is_off, Relaxed);
}

/// One capsule into the fill's list at `at`: 1 taken, 0 not a shape of ours, -1 not a number (C's fsc_take).
fn shape_take(c: &Context, index: usize, at: usize, shape: Address, group: u32) -> i32 {
    let Some(capsule) = shape_read(shape) else {
        return 0;
    };
    let (a, b, r) = (capsule.a, capsule.b, capsule.r);
    if !(r >= 0.0) || !(r < 1e30) || !(abs3_compute(&a) < 1e30) || !(abs3_compute(&b) < 1e30) {
        return -1;
    }
    let h = &c_api::shapes_of(index)[at];
    h.dd.set(0.0);
    for i in 0..3 {
        h.a.set_at(i, a[i]);
        h.d.set_at(i, b[i] - a[i]);
        h.dd.set(h.dd.get() + h.d.at(i) * h.d.at(i));
    }
    h.reach.set(r);
    h.group.set(group);
    let g = &c.group[group as usize];
    let extent = abs3_compute(&a) + abs3_compute(&b) + r;
    if extent > g.extent.get() {
        g.extent.set(extent);
    }
    1
}

/// The pointer at `at` (an X4 vector's begin or end, a list entry; a plain read).
fn pointer_read(at: Address) -> Address {
    at.load_plain::<Address>()
}

/// Entries of the X4 pointer vector [begin, end): 0 when begin is NULL or end not past it (C's pointer difference).
fn vector_length(begin: Address, end: Address) -> usize {
    if !begin.is_null() && end.value() > begin.value() {
        (end.value() - begin.value()) / POINTER_BYTES
    } else {
        0
    }
}

/// The field's offset function is one of the four known ones (C's four compares of fvt[20]).
fn offset_known(field_vtable: Address) -> bool {
    let entry = |slot: usize| field_vtable.offset(slot * POINTER_BYTES).load_plain::<Address>();
    entry(FIELD_OFFSET_SLOT) == c_api::field_offset_own()
        || entry(FIELD_OFFSET_SLOT) == c_api::field_offset_none()
        || entry(FIELD_OFFSET_SLOT) == c_api::field_offset_fog()
        || entry(FIELD_OFFSET_SLOT) == c_api::field_offset_cloud()
}

/// The first pass over the including boundaries: their capsules and groups counted; None when the fill has no
/// skip (counted, odd function latched). C's first loop of fsc_build.
fn included_count(in0: Address, included: usize) -> Option<usize> {
    let mut shapes = 0usize;
    let mut groups = 1u32;
    for i in 0..included {
        let entry = pointer_read(in0.offset(i * POINTER_BYTES));
        let kind = if entry.is_null() { boundary::OTHER } else { boundary_read(entry) };
        if kind == boundary::SHAPE {
            shapes += 1;
        } else if kind == boundary::TUBE {
            let group = entry.offset(spline_tube::proposed::CAPSULE_GROUP);
            let s0 = pointer_read(group.offset(capsule_group::proposed::SHAPES));
            let s1 = pointer_read(group.offset(GROUP_SHAPES_END));
            if !s0.is_null() && s1.value() > s0.value() {
                shapes += (s1.value() - s0.value()) / POINTER_BYTES;
                groups += 1;
            }
        } else {
            class_odd_latch(entry);
            STATE.no_class.fetch_add(1, SeqCst);
            return None;
        }
        if shapes > SHAPES_MAX || groups as usize > GROUPS {
            STATE.no_many.fetch_add(1, SeqCst);
            return None;
        }
    }
    Some(shapes)
}

/// The function that made an including boundary's class unknown, latched by kind (C's else branch of the loop).
fn class_odd_latch(entry: Address) {
    if entry.is_null() {
        odd_latch(odd::CONTAINS, Address::NULL);
        return;
    }
    let contains = vtable_entry(entry, c_api::CONTAINS_SLOT);
    if contains == c_api::tube_contains() {
        odd_latch(
            odd::GROUP,
            vtable_entry(entry.offset(spline_tube::proposed::CAPSULE_GROUP), SHAPE_TEST_SLOT),
        );
    } else if contains == c_api::shape_contains() {
        odd_latch(odd::SHAPE, vtable_entry(entry.offset(BOUNDARY_SHAPE), SHAPE_TEST_SLOT));
    } else {
        odd_latch(odd::CONTAINS, contains);
    }
}

/// The region's space (0x96e910): its rotation, the rotated move, the largest |entry| (C's rot, moved, scale).
struct RegionSpace {
    /// The rows.
    rot: [[f64; 3]; 3],
    /// rot applied to the move.
    moved: [f64; 3],
    /// The largest |rot entry|, at least 1.
    scale: f64,
}

/// The fill's geometry from X4's frame and region; false: no skip for this fill (counted by reason). C's fsc_build.
pub fn geometry_compute(
    index: usize,
    body: Address,
    region_object: Address,
    field: Address,
    point: Address,
) -> bool {
    let c = &STATE.contexts[index];
    c.usable.set(0);
    c.shapes.set(0);
    c.groups.set(0);
    c.gridded.set(0);
    c.anchored.set(0);
    c.audited.set(0);
    c.predicted.set(0);
    c.prefilter.set(1);
    c.worst.set(0.0);
    // The field's offset (slot 20) and "leaves candidates near the arrival out" (slot 27): only known ones.
    let fvt = field.load_plain::<Address>();
    let near = |slot: usize| fvt.offset(slot * POINTER_BYTES).load_plain::<Address>();
    let close = near(FIELD_NEAR_SLOT) == c_api::field_true();
    c.why.set(why::OTHER);
    if !offset_known(fvt) || (!close && near(FIELD_NEAR_SLOT) != c_api::field_false()) {
        odd_latch(odd::OFFSET, near(FIELD_OFFSET_SLOT));
        odd_latch(odd::NEAR, near(FIELD_NEAR_SLOT));
        c.why.set(why::FIELD);
        STATE.no_field.fetch_add(1, SeqCst);
        return false;
    }
    c.prefilter
        .set(i32::from(close && body.offset(frame::proposed::ARRIVAL_EXCLUSION).load_plain::<u8>() != 0));
    let falloff = pointer_read(region_object.offset(region::DEFINITION));
    if falloff.is_null() {
        return false; // X4 answers 1 everywhere: nothing is rejected
    }
    let in0 = pointer_read(falloff.offset(FALLOFF_INCLUDED));
    let in1 = pointer_read(falloff.offset(FALLOFF_INCLUDED_END));
    let out0 = pointer_read(falloff.offset(FALLOFF_EXCLUDED));
    let out1 = pointer_read(falloff.offset(FALLOFF_EXCLUDED_END));
    let included = vector_length(in0, in1);
    let excluded = vector_length(out0, out1);
    if included == 0 {
        return false; // only excluding boundaries, or none: X4 answers without a boundary of ours
    }
    if included > INCLUDED {
        STATE.no_many.fetch_add(1, SeqCst);
        return false;
    }
    // X4 asks the excluding boundaries first for every candidate: only tests without state may go unasked.
    for i in 0..excluded {
        let entry = pointer_read(out0.offset(i * POINTER_BYTES));
        if entry.is_null() || boundary_read(entry) != boundary::SHAPE {
            STATE.no_negative.fetch_add(1, SeqCst);
            return false;
        }
    }
    let Some(shapes) = included_count(in0, included) else {
        return false;
    };
    if shapes == 0 {
        return false;
    }
    if !c_api::room(index, shapes) {
        STATE.no_many.fetch_add(1, SeqCst);
        return false;
    }
    let Some(size) = steps_compute(c, body, point) else {
        return false;
    };
    let Some((space, size)) = region_space_read(falloff, size) else {
        return false;
    };
    let Some((at, next)) = groups_take(c, index, in0, included, &space) else {
        return false;
    };
    margins_compute(c, index, at, next, size, space.scale)
}

/// The position's move per unit of each draw (c.step) and the running size; None when an extent is zero or not
/// a number (counted). Draw 1 moves along z, draw 2 along y, draw 3 along x (0xee91cd..0xee921d).
fn steps_compute(c: &Context, body: Address, point: Address) -> Option<f64> {
    let ext = [
        float_read(body.offset(frame::proposed::EXTENT_Z)),
        float_read(body.offset(frame::proposed::EXTENT_Y)),
        float_read(body.offset(frame::proposed::EXTENT_X)),
    ];
    let rows = frame::proposed::ROWS;
    let row_at = [rows + 3 * ROW_STRIDE, rows + 2 * ROW_STRIDE, rows + ROW_STRIDE];
    let origin = frame::proposed::ORIGIN;
    let origin_at = [origin + 2 * FLOAT_BYTES, origin + FLOAT_BYTES, origin];
    let mut offset = [0.0f64; 3];
    let mut p = [0.0f64; 3];
    let mut size = 0.0f64;
    for i in 0..3 {
        offset[i] = f64::from(float_read(body.offset(rows + i * FLOAT_BYTES)));
        p[i] = f64::from(float_read(point.offset(i * FLOAT_BYTES)));
    }
    size += abs3_compute(&offset) + 2.0 * abs3_compute(&p);
    let mut step = c.step.get();
    for k in 0..3 {
        let mut row = [0.0f64; 3];
        for i in 0..3 {
            row[i] = f64::from(float_read(body.offset(row_at[k] + i * FLOAT_BYTES)));
        }
        let reach = f64::from(ext[k]).abs() + f64::from(float_read(body.offset(origin_at[k]))).abs();
        for i in 0..3 {
            step[k][i] = f64::from(ext[k]) * row[i];
        }
        c.step.set(step);
        size += 3.0 * reach * abs3_compute(&row);
        if !(f64::from(ext[k]).abs() > 0.0) {
            STATE.no_geometry.fetch_add(1, SeqCst);
            return None;
        }
    }
    Some(size)
}

/// The region's own space (0x96e910: rot (p - move)) read from the falloff, and the size with the move added;
/// None when a number is out of range (counted).
fn region_space_read(falloff: Address, size: f64) -> Option<(RegionSpace, f64)> {
    let mut rot = [[0.0f64; 3]; 3];
    let mut moves = [0.0f64; 3];
    let mut moved = [0.0f64; 3];
    let mut scale = 1.0f64;
    for i in 0..3 {
        moves[i] = f64::from(float_read(falloff.offset(FALLOFF_MOVE + i * FLOAT_BYTES)));
        for j in 0..3 {
            rot[i][j] =
                f64::from(float_read(falloff.offset(FALLOFF_ROTATION + i * ROW_STRIDE + j * FLOAT_BYTES)));
            if !(rot[i][j].abs() <= scale) {
                scale = rot[i][j].abs();
            }
        }
    }
    for i in 0..3 {
        moved[i] = rot[i][0] * moves[0] + rot[i][1] * moves[1] + rot[i][2] * moves[2];
    }
    let mut size = size;
    size += abs3_compute(&moves);
    if !(size < 1e30) || !(scale < 1e6) {
        STATE.no_geometry.fetch_add(1, SeqCst);
        return None; // a NaN or an infinity somewhere
    }
    Some((RegionSpace { rot, moved, scale }, size))
}

/// Group 0 (the region's own shapes) and one group per tube (its capsules in the tube's space, 0x96e800), every
/// capsule taken: (capsules, groups); None when the fill has no skip (counted).
fn groups_take(
    c: &Context,
    index: usize,
    in0: Address,
    included: usize,
    space: &RegionSpace,
) -> Option<(usize, u32)> {
    let (rot, moved) = (&space.rot, &space.moved);
    let own = &c.group[0];
    let mut b = own.b.get();
    let mut m = own.m.get();
    for i in 0..3 {
        b[i] = -moved[i];
        m[i] = rot[i];
    }
    own.b.set(b);
    own.m.set(m);
    own.scale.set(space.scale);
    own.size.set(0.0);
    own.extent.set(0.0);
    let mut at = 0usize;
    let mut next = 1u32;
    for i in 0..included {
        let entry = pointer_read(in0.offset(i * POINTER_BYTES));
        if boundary_read(entry) == boundary::SHAPE {
            let got = shape_take(c, index, at, entry.offset(BOUNDARY_SHAPE), 0);
            if got != 1 {
                if got != 0 { &STATE.no_geometry } else { &STATE.no_class }.fetch_add(1, SeqCst);
                return None;
            }
            at += 1;
            continue;
        }
        let group = entry.offset(spline_tube::proposed::CAPSULE_GROUP);
        let s0 = pointer_read(group.offset(capsule_group::proposed::SHAPES));
        let s1 = pointer_read(group.offset(GROUP_SHAPES_END));
        if s0.is_null() || s1.value() <= s0.value() {
            continue;
        }
        if !tube_space_set(c, next, group, space) {
            return None;
        }
        let mut e = s0;
        while e.value() < s1.value() {
            let piece = pointer_read(e);
            let got = if piece.is_null() {
                0
            } else {
                shape_take(c, index, at, piece.offset(BOUNDARY_SHAPE), next)
            };
            if got == 0 {
                let test = if piece.is_null() {
                    Address::NULL
                } else {
                    vtable_entry(piece.offset(BOUNDARY_SHAPE), SHAPE_TEST_SLOT)
                };
                odd_latch(odd::PIECE, test);
            }
            if got != 1 {
                if got != 0 { &STATE.no_geometry } else { &STATE.no_class }.fetch_add(1, SeqCst);
                return None;
            }
            at += 1;
            e = e.offset(POINTER_BYTES);
        }
        next += 1;
    }
    Some((at, next))
}

/// Group `next`: a tube's space (turn and shift at `group`) after the region's; false when out of range (counted).
fn tube_space_set(c: &Context, next: u32, group: Address, space: &RegionSpace) -> bool {
    let (rot, moved) = (&space.rot, &space.moved);
    let g = &c.group[next as usize];
    let mut turn = [[0.0f64; 3]; 3];
    let mut shift = [0.0f64; 3];
    let mut most = 1.0f64;
    for x in 0..3 {
        shift[x] =
            f64::from(float_read(group.offset(capsule_group::proposed::TRANSLATION + x * FLOAT_BYTES)));
        for j in 0..3 {
            let at = capsule_group::proposed::ROTATION + x * ROW_STRIDE + j * FLOAT_BYTES;
            turn[x][j] = f64::from(float_read(group.offset(at)));
            if !(turn[x][j].abs() <= most) {
                most = turn[x][j].abs();
            }
        }
    }
    let mut b = g.b.get();
    let mut m = g.m.get();
    for x in 0..3 {
        b[x] = -(turn[x][0] * (moved[0] + shift[0])
            + turn[x][1] * (moved[1] + shift[1])
            + turn[x][2] * (moved[2] + shift[2]));
        g.b.set(b);
        for j in 0..3 {
            m[x][j] = turn[x][0] * rot[0][j] + turn[x][1] * rot[1][j] + turn[x][2] * rot[2][j];
        }
        g.m.set(m);
    }
    g.scale.set(space.scale * most);
    g.size.set(abs3_compute(&shift));
    g.extent.set(0.0);
    if !(g.size.get() < 1e30) || !(g.scale.get() < 1e6) {
        STATE.no_geometry.fetch_add(1, SeqCst);
        return false;
    }
    true
}

/// Each group's margin, draw moves and their inverse; then each capsule's reach with its group's margin (C's
/// last part of fsc_build; margins: X4's float error, doubled at the anchor, once more in a tube's space).
fn margins_compute(c: &Context, index: usize, at: usize, next: u32, size: f64, scale: f64) -> bool {
    let mut extent = 0.0f64;
    for n in 0..next as usize {
        let g = &c.group[n];
        if g.extent.get() > extent {
            extent = g.extent.get();
        }
        g.eps.set(
            3e-5 * (size + g.size.get() + g.extent.get()) * g.scale.get() * (if n != 0 { 2.0 } else { 1.0 })
                + 0.01,
        );
        if !(g.eps.get() < 1e30) {
            STATE.no_geometry.fetch_add(1, SeqCst);
            return false;
        }
        let gm = g.m.get();
        let step = c.step.get();
        let mut col = g.col.get();
        for k in 0..3 {
            for i in 0..3 {
                col[k][i] = gm[i][0] * step[k][0] + gm[i][1] * step[k][1] + gm[i][2] * step[k][2];
            }
        }
        g.col.set(col);
        inverse_compute(g, &col);
    }
    c.eps.set(3e-5 * (size + extent) * scale + 0.01);
    let shapes = c_api::shapes_of(index);
    for h in &shapes[..at] {
        let radius = h.reach.get() * 1.003 + c.group[h.group.get() as usize].eps.get();
        h.reach.set(radius);
        h.r2.set(radius * radius);
        h.lo.set([0; 3]);
        h.hi.set([u32::MAX; 3]);
        ends_compute(h, &c.group[h.group.get() as usize], size);
    }
    c.shapes.set(at as u32);
    c.groups.set(next);
    c.usable.set(1);
    STATE.built.fetch_add(1, SeqCst);
    true
}

/// A shape's flat ends, each moved out by X4's float error (C's fsc_ends): a point before a or past b is outside
/// whatever its distance. The error grows with the place, not with the radius: 2e-6 of the sizes it is made from
/// (all of X4's roundings on the way come to 1.3e-6), twice that in a tube's own space. A sphere has d = 0 and no ends.
fn ends_compute(h: &Shape, g: &Group, size: f64) {
    if ENDS_OFF.load(Relaxed) {
        return h.ends.set([f64::NEG_INFINITY, f64::INFINITY]);
    }
    let (a, d) = (h.a.get(), h.d.get());
    let end = [a[0] + d[0], a[1] + d[1], a[2] + d[2]];
    let places = size + g.size.get() + abs3_compute(&a) + abs3_compute(&end);
    let error = 2e-6 * places * g.scale.get() * (if h.group.get() != 0 { 2.0 } else { 1.0 }) + 0.01;
    let slack = error * sqrt(h.dd.get());
    h.ends.set([-slack, h.dd.get() + slack]);
}

/// The inverse of the draws' matrix (its columns are col[0..2]): row k is col[k+1] x col[k+2] over the
/// determinant; boxed 0 for a sheared or flat cell (the capsule test alone).
fn inverse_compute(g: &Group, m: &[[f64; 3]; 3]) {
    let c0 = [
        m[1][1] * m[2][2] - m[1][2] * m[2][1],
        m[1][2] * m[2][0] - m[1][0] * m[2][2],
        m[1][0] * m[2][1] - m[1][1] * m[2][0],
    ];
    let c1 = [
        m[2][1] * m[0][2] - m[2][2] * m[0][1],
        m[2][2] * m[0][0] - m[2][0] * m[0][2],
        m[2][0] * m[0][1] - m[2][1] * m[0][0],
    ];
    let c2 = [
        m[0][1] * m[1][2] - m[0][2] * m[1][1],
        m[0][2] * m[1][0] - m[0][0] * m[1][2],
        m[0][0] * m[1][1] - m[0][1] * m[1][0],
    ];
    let det = m[0][0] * c0[0] + m[0][1] * c0[1] + m[0][2] * c0[2];
    let n0 = sqrt(m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]);
    let n1 = sqrt(m[1][0] * m[1][0] + m[1][1] * m[1][1] + m[1][2] * m[1][2]);
    let n2 = sqrt(m[2][0] * m[2][0] + m[2][1] * m[2][1] + m[2][2] * m[2][2]);
    g.boxed.set(0);
    if !(n0 * n1 * n2 > 0.0) || !(det.abs() > 1e-6 * n0 * n1 * n2) {
        return;
    }
    let inv = [c0, c1, c2];
    let mut w = g.w.get();
    let mut wn = g.wn.get();
    for k in 0..3 {
        let mut norm = 0.0f64;
        for i in 0..3 {
            w[k][i] = inv[k][i] / det;
            norm += w[k][i] * w[k][i];
        }
        g.w.set(w);
        wn[k] = sqrt(norm);
        g.wn.set(wn);
    }
    g.boxed.set(1);
}
