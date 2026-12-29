/* Field scan, part: a fill's geometry: capsules, boxes and the groups' spaces. */

/* ---- A fill's geometry ---- */

/* A shape X4 asks through slot 1 of its vtable: a capsule (0x971440: within r of the axis a..b and with its
 * foot on a..b, so the capsule around the segment holds X4's volume) or a sphere (a = b). 0: another shape.
 */
static int fsc_shape_read(const unsigned char *shape, double *a, double *b, double *r) {
    void *const test = (*(void *const *const *)shape)[1];
    if (test == (void *)X4P(RCF_SPHERE_TEST)) {
        for (unsigned i = 0; i < 3; i++) {
            a[i] = b[i] = fsc_f(shape + 8 + i * 4u);
        }
        *r = fsc_f(shape + 0x18);
        return 1;
    }
    if (test != (void *)X4P(RCF_CAPSULE_TEST)) {
        return 0;
    }
    for (unsigned i = 0; i < 3; i++) {
        a[i] = fsc_f(shape + 8 + i * 4u);
        b[i] = fsc_f(shape + 0x18 + i * 4u);
    }
    *r = fsc_f(shape + 0x28);
    return 1;
}
/* A boundary's kind by its "contains" (slot 6): one shape of ours at +8 (0x5be660 asks it and nothing else),
 * a box (a test without state that the gate has no bound for), a spline tube (0x972880: its box at +0x128
 * first, then the group of capsules at +0x70 by 0x96e800; the gate reads the group alone: outside every
 * capsule is outside the tube whatever the box says), or another class. */
static int fsc_boundary(const unsigned char *boundary) {
    void *const *const vt = *(void *const *const *)boundary;
    if (vt[6] == (void *)X4P(RCF_TUBE_CONTAINS)) {
        return (*(void *const *const *)(boundary + FSC_TUBE_GROUP))[1] == (void *)X4P(RCF_GROUP_TEST)
                       ? FSC_B_TUBE
                       : FSC_B_OTHER;
    }
    if (vt[6] != (void *)X4P(RCF_SHAPE_CONTAINS)) {
        return FSC_B_OTHER;
    }
    void *const test = (*(void *const *const *)(boundary + 8))[1];
    return test == (void *)X4P(RCF_BOX_TEST)                                               ? FSC_B_BOX
           : test == (void *)X4P(RCF_SPHERE_TEST) || test == (void *)X4P(RCF_CAPSULE_TEST) ? FSC_B_SHAPE
                                                                                           : FSC_B_OTHER;
}
static double fsc_abs3(const double *v) {
    double m = 0;
    for (unsigned i = 0; i < 3; i++) {
        const double x = fabs(v[i]);
        if (!(x <= m)) {
            m = x;
        }
    } /* a NaN stays */
    return m;
}
/* A shape's flat ends, each moved out by X4's float error: X4's capsule is a cylinder (0x971440: t < 0 or
 * t > 1.0 is outside), a point before a or past b is outside whatever its distance. The error grows with the
 * place, not with the radius: 2e-6 of the sizes it is made from (all of X4's roundings on the way come to
 * 1.3e-6), twice that in a tube's own space. A sphere has d = 0 and no ends. */
static void fsc_ends(fsc_shape_t *h, const fsc_group_t *g, double size) {
    const double end[3] = {h->a[0] + h->d[0], h->a[1] + h->d[1], h->a[2] + h->d[2]};
    const double places = size + g->size + fsc_abs3(h->a) + fsc_abs3(end);
    const double error = 2e-6 * places * g->scale * (h->group ? 2.0 : 1.0) + 0.01,
                 slack = error * sqrt(h->dd);
    h->ends[0] = fsc_ends_off ? -1e300 : -slack;
    h->ends[1] = fsc_ends_off ? 1e300 : h->dd + slack;
}
#include "determinism/attention/field_scan/c_kept_room.h"
/* One capsule into the fill's list. 0: not a shape of ours, or not a number. */
static int fsc_take(fsc_ctx_t *c, size_t at, const unsigned char *shape, unsigned group) {
    fsc_shape_t *const h = &c->shape[at];
    double a[3], b[3], r;
    if (!fsc_shape_read(shape, a, b, &r)) {
        return 0;
    }
    if (!(r >= 0) || !(r < 1e30) || !(fsc_abs3(a) < 1e30) || !(fsc_abs3(b) < 1e30)) {
        return -1;
    }
    h->dd = 0;
    for (unsigned i = 0; i < 3; i++) {
        h->a[i] = a[i];
        h->d[i] = b[i] - a[i];
        h->dd += h->d[i] * h->d[i];
    }
    h->reach = r;
    h->group = group;
    fsc_group_t *const g = &c->group[group];
    const double extent = fsc_abs3(a) + fsc_abs3(b) + r;
    if (extent > g->extent) {
        g->extent = extent;
    }
    return 1;
}
/* The fill's geometry from X4's frame and region. 0: no skip for this fill (counted by reason). */
static int fsc_build(fsc_ctx_t *c, const unsigned char *body, const unsigned char *region,
                     const unsigned char *field, const float *point) {
    c->usable = 0;
    c->shapes = 0;
    c->groups = 0;
    c->gridded = 0;
    c->anchored = 0;
    c->audited = 0;
    c->predicted = 0;
    c->prefilter = 1;
    c->worst = 0;
    /* The field's two calls per candidate: its offset (slot 20: the address of a vector of the field, or of
     * the shared zero; the object fields', the fog's and the cloud's own, each "lea rax, [rcx + its place];
     * ret") and "leaves candidates near the arrival out" (slot 27). The offset's value is not read: every
     * position follows from the anchor's, and X4's position at every candidate it evaluates is compared with
     * that. */
    void *const *const fvt = *(void *const *const *)field;
    const int close = fvt[27] == (void *)X4P(RCF_FIELD_TRUE);
    c->why = FSC_WHY_OTHER;
    if ((fvt[20] != (void *)X4P(RCF_FIELD_OFFSET_OWN) && fvt[20] != (void *)X4P(RCF_FIELD_OFFSET_NONE) &&
         fvt[20] != (void *)X4P(RCF_FIELD_OFFSET_FOG) && fvt[20] != (void *)X4P(RCF_FIELD_OFFSET_CLOUD)) ||
        (!close && fvt[27] != (void *)X4P(RCF_FIELD_FALSE))) {
        fsc_odd_note(FSC_ODD_OFFSET, fvt[20]);
        fsc_odd_note(FSC_ODD_NEAR, fvt[27]);
        c->why = FSC_WHY_FIELD;
        InterlockedIncrement64(&fsc_no_field);
        return 0;
    }
    c->prefilter = close && body[FSC_F_ARRIVAL] != 0;
    const unsigned char *const falloff = *(const unsigned char *const *)(region + X4_OFF_REGION_DEFINITION);
    if (!falloff) {
        return 0; /* X4 answers 1 everywhere: nothing is rejected */
    }
    const unsigned char *const *const in0 = *(const unsigned char *const *const *)(falloff + 0x28),
                                      *const *const in1 =
                                              *(const unsigned char *const *const *)(falloff + 0x30);
    const unsigned char *const *const out0 = *(const unsigned char *const *const *)(falloff + 0x40),
                                      *const *const out1 =
                                              *(const unsigned char *const *const *)(falloff + 0x48);
    const size_t included = in0 && in1 > in0 ? (size_t)(in1 - in0) : 0u,
                 excluded = out0 && out1 > out0 ? (size_t)(out1 - out0) : 0u;
    if (!included) {
        return 0; /* X4 answers 0 (only excluding boundaries) or 1 (none at all) without a boundary of ours */
    }
    if (included > FSC_INCLUDED) {
        InterlockedIncrement64(&fsc_no_many);
        return 0;
    }
    /* X4 asks the excluding boundaries first, for every candidate: only tests without state may go unasked.
     */
    for (size_t i = 0; i < excluded; i++) {
        if (!out0[i] || fsc_boundary(out0[i]) != FSC_B_SHAPE) {
            InterlockedIncrement64(&fsc_no_negative);
            return 0;
        }
    }
    /* The including boundaries: a shape each, or a tube's capsules (a tube without capsules contains
     * nothing). */
    size_t shapes = 0;
    unsigned groups = 1;
    for (size_t i = 0; i < included; i++) {
        const int kind = in0[i] ? fsc_boundary(in0[i]) : FSC_B_OTHER;
        if (kind == FSC_B_SHAPE) {
            ++shapes;
        } else if (kind == FSC_B_TUBE) {
            const unsigned char *const *const s0 = *(const unsigned char *const *const *)(in0[i] +
                                                                                          FSC_TUBE_GROUP + 8),
                                              *const *const s1 =
                                                      *(const unsigned char *const *const *)(in0[i] +
                                                                                             FSC_TUBE_GROUP +
                                                                                             0x10);
            if (s0 && s1 > s0) {
                shapes += (size_t)(s1 - s0);
                ++groups;
            }
        } else {
            if (!in0[i]) {
                fsc_odd_note(FSC_ODD_CONTAINS, NULL);
            } else {
                void *const *const vt = *(void *const *const *)in0[i];
                if (vt[6] == (void *)X4P(RCF_TUBE_CONTAINS)) {
                    fsc_odd_note(FSC_ODD_GROUP, (*(void *const *const *)(in0[i] + FSC_TUBE_GROUP))[1]);
                } else if (vt[6] == (void *)X4P(RCF_SHAPE_CONTAINS)) {
                    fsc_odd_note(FSC_ODD_SHAPE, (*(void *const *const *)(in0[i] + 8))[1]);
                } else {
                    fsc_odd_note(FSC_ODD_CONTAINS, vt[6]);
                }
            }
            InterlockedIncrement64(&fsc_no_class);
            return 0;
        }
        if (shapes > FSC_SHAPES_MAX || groups > FSC_GROUPS) {
            InterlockedIncrement64(&fsc_no_many);
            return 0;
        }
    }
    if (!shapes) {
        return 0;
    }
    if (!fsc_room(c, shapes)) {
        InterlockedIncrement64(&fsc_no_many);
        return 0;
    }
    /* Draw 1 moves along z, draw 2 along y, draw 3 along x (0xee91cd..0xee921d); the position is their sum
     * with the rows, plus the offset, minus the field's own offset (which the anchor carries). */
    const float ext[3] = {fsc_f(body + FSC_F_EXT_Z), fsc_f(body + FSC_F_EXT_Y), fsc_f(body + FSC_F_EXT_X)};
    const unsigned row_at[3] = {FSC_F_ROWS + 0x30u, FSC_F_ROWS + 0x20u, FSC_F_ROWS + 0x10u},
                   origin_at[3] = {FSC_F_ORIGIN + 8u, FSC_F_ORIGIN + 4u, FSC_F_ORIGIN};
    double offset[3], p[3], size = 0;
    for (unsigned i = 0; i < 3; i++) {
        offset[i] = fsc_f(body + FSC_F_ROWS + i * 4u);
        p[i] = point[i];
    }
    size += fsc_abs3(offset) + 2.0 * fsc_abs3(p);
    for (unsigned k = 0; k < 3; k++) {
        double row[3];
        for (unsigned i = 0; i < 3; i++) {
            row[i] = fsc_f(body + row_at[k] + i * 4u);
        }
        const double reach = fabs((double)ext[k]) + fabs((double)fsc_f(body + origin_at[k]));
        for (unsigned i = 0; i < 3; i++) {
            c->step[k][i] = (double)ext[k] * row[i];
        }
        size += 3.0 * reach * fsc_abs3(row);
        if (!(fabs((double)ext[k]) > 0)) {
            InterlockedIncrement64(&fsc_no_geometry);
            return 0;
        }
    }
    /* The region's own space (0x96e910): rot (p - move). */
    double rot[3][3], move[3], moved[3], scale = 1.0;
    for (unsigned i = 0; i < 3; i++) {
        move[i] = fsc_f(falloff + 0x60 + i * 4u);
        for (unsigned j = 0; j < 3; j++) {
            rot[i][j] = fsc_f(falloff + 0x70 + i * 0x10u + j * 4u);
            if (!(fabs(rot[i][j]) <= scale)) {
                scale = fabs(rot[i][j]);
            }
        }
    }
    for (unsigned i = 0; i < 3; i++) {
        moved[i] = rot[i][0] * move[0] + rot[i][1] * move[1] + rot[i][2] * move[2];
    }
    size += fsc_abs3(move);
    if (!(size < 1e30) || !(scale < 1e6)) {
        InterlockedIncrement64(&fsc_no_geometry);
        return 0;
    } /* a NaN or an infinity somewhere */
    /* Group 0: the region's own shapes, in the region's space. A tube's capsules: in the tube's space
     * (0x96e800: rows at +0x50, offset at +0x40 of the group), applied to the region's. */
    fsc_group_t *const own = &c->group[0];
    for (unsigned i = 0; i < 3; i++) {
        own->b[i] = -moved[i];
        for (unsigned j = 0; j < 3; j++) {
            own->m[i][j] = rot[i][j];
        }
    }
    own->scale = scale;
    own->size = 0;
    own->extent = 0;
    size_t at = 0;
    unsigned next = 1;
    for (size_t i = 0; i < included; i++) {
        if (fsc_boundary(in0[i]) == FSC_B_SHAPE) {
            const int got = fsc_take(c, at, in0[i] + 8, 0);
            if (got != 1) {
                InterlockedIncrement64(got ? &fsc_no_geometry : &fsc_no_class);
                return 0;
            }
            ++at;
            continue;
        }
        const unsigned char *const group = in0[i] + FSC_TUBE_GROUP;
        const unsigned char *const *const s0 = *(const unsigned char *const *const *)(group + 8),
                                          *const *const s1 =
                                                  *(const unsigned char *const *const *)(group + 0x10);
        if (!s0 || s1 <= s0) {
            continue;
        }
        fsc_group_t *const g = &c->group[next];
        double turn[3][3], shift[3], most = 1.0;
        for (unsigned x = 0; x < 3; x++) {
            shift[x] = fsc_f(group + 0x40 + x * 4u);
            for (unsigned j = 0; j < 3; j++) {
                turn[x][j] = fsc_f(group + 0x50 + x * 0x10u + j * 4u);
                if (!(fabs(turn[x][j]) <= most)) {
                    most = fabs(turn[x][j]);
                }
            }
        }
        for (unsigned x = 0; x < 3; x++) {
            g->b[x] = -(turn[x][0] * (moved[0] + shift[0]) + turn[x][1] * (moved[1] + shift[1]) +
                        turn[x][2] * (moved[2] + shift[2]));
            for (unsigned j = 0; j < 3; j++) {
                g->m[x][j] = turn[x][0] * rot[0][j] + turn[x][1] * rot[1][j] + turn[x][2] * rot[2][j];
            }
        }
        g->scale = scale * most;
        g->size = fsc_abs3(shift);
        g->extent = 0;
        if (!(g->size < 1e30) || !(g->scale < 1e6)) {
            InterlockedIncrement64(&fsc_no_geometry);
            return 0;
        }
        for (const unsigned char *const *e = s0; e < s1; e++) {
            const int got = *e ? fsc_take(c, at, *e + 8, next) : 0;
            if (!got) {
                fsc_odd_note(FSC_ODD_PIECE, *e ? (*(void *const *const *)(*e + 8))[1] : NULL);
            }
            if (got != 1) {
                InterlockedIncrement64(got ? &fsc_no_geometry : &fsc_no_class);
                return 0;
            }
            ++at;
        }
        ++next;
    }
    /* X4's float error on a position of this size is below 2e-6 of it (ten operations of 6e-8 each on three
     * terms); the gate's position hangs on X4's for the anchor, so twice that; a tube's own space is one more
     * such step. The capsule test's rsqrt and rcp (or their exact recipes) add below 1e-3 of the radius. */
    double extent = 0;
    for (unsigned n = 0; n < next; n++) {
        fsc_group_t *const g = &c->group[n];
        if (g->extent > extent) {
            extent = g->extent;
        }
        g->eps = 3e-5 * (size + g->size + g->extent) * g->scale * (n ? 2.0 : 1.0) + 0.01;
        if (!(g->eps < 1e30)) {
            InterlockedIncrement64(&fsc_no_geometry);
            return 0;
        }
        for (unsigned k = 0; k < 3; k++) {
            for (unsigned i = 0; i < 3; i++) {
                g->col[k][i] =
                        g->m[i][0] * c->step[k][0] + g->m[i][1] * c->step[k][1] + g->m[i][2] * c->step[k][2];
            }
        }
        /* The inverse of the draws' matrix (its columns are col[0..2]): row k is col[k+1] x col[k+2] over the
         * determinant. */
        const double (*const m)[3] = g->col;
        const double c0[3] = {m[1][1] * m[2][2] - m[1][2] * m[2][1], m[1][2] * m[2][0] - m[1][0] * m[2][2],
                              m[1][0] * m[2][1] - m[1][1] * m[2][0]};
        const double c1[3] = {m[2][1] * m[0][2] - m[2][2] * m[0][1], m[2][2] * m[0][0] - m[2][0] * m[0][2],
                              m[2][0] * m[0][1] - m[2][1] * m[0][0]};
        const double c2[3] = {m[0][1] * m[1][2] - m[0][2] * m[1][1], m[0][2] * m[1][0] - m[0][0] * m[1][2],
                              m[0][0] * m[1][1] - m[0][1] * m[1][0]};
        const double det = m[0][0] * c0[0] + m[0][1] * c0[1] + m[0][2] * c0[2];
        const double n0 = sqrt(m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]),
                     n1 = sqrt(m[1][0] * m[1][0] + m[1][1] * m[1][1] + m[1][2] * m[1][2]),
                     n2 = sqrt(m[2][0] * m[2][0] + m[2][1] * m[2][1] + m[2][2] * m[2][2]);
        g->boxed = 0;
        if (!(n0 * n1 * n2 > 0) || !(fabs(det) > 1e-6 * n0 * n1 * n2)) {
            continue; /* a sheared or flat cell: the capsule test alone */
        }
        const double *const inv[3] = {c0, c1, c2};
        for (unsigned k = 0; k < 3; k++) {
            double norm = 0;
            for (unsigned i = 0; i < 3; i++) {
                g->w[k][i] = inv[k][i] / det;
                norm += g->w[k][i] * g->w[k][i];
            }
            g->wn[k] = sqrt(norm);
        }
        g->boxed = 1;
    }
    c->eps = 3e-5 * (size + extent) * scale + 0.01;
    for (size_t s = 0; s < at; s++) {
        fsc_shape_t *const h = &c->shape[s];
        const double radius = h->reach * 1.003 + c->group[h->group].eps;
        h->reach = radius;
        h->r2 = radius * radius;
        for (unsigned k = 0; k < 3; k++) {
            h->lo[k] = 0;
            h->hi[k] = 0xffffffffu;
        }
        fsc_ends(h, &c->group[h->group], size);
    }
    c->shapes = (unsigned)at;
    c->groups = next;
    c->usable = 1;
    InterlockedIncrement64(&fsc_built);
    return 1;
}
