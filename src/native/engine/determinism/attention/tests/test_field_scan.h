/* field_scan (determinism/attention/field_scan.h). SYNTHETIC: the candidate loop of 0xee7290 as its disassembly reads (the chain, the
 * three draws, the position, the arrival's exclusion, the density call, the acceptance draw, the tail that reads the
 * counter and the chain state back from the frame), written in C with float arithmetic around the real stub, with
 * hand-built regions, boundaries and fields. It shows that the stub's hand-back gives the loop the same accepted
 * candidates, states and final chain state as the loop alone, and that the comparisons find what they are for. It is
 * no evidence of X4's own frame or boundary layouts: those are pinned, and proven live by 'check' mode. */
#pragma once
#include <xmmintrin.h>
enum {
    TEST_FSC_CYLINDER,
    TEST_FSC_SPHERE,
    TEST_FSC_TUBE,
    TEST_FSC_BOX,
    TEST_FSC_UNKNOWN
};
enum {
    TEST_FSC_NO_FAULT,
    TEST_FSC_CHAIN,
    TEST_FSC_COUNTER,
    TEST_FSC_FRAME,
    TEST_FSC_POSITION,
    TEST_FSC_LIE
};
#define TEST_FSC_SEGMENTS 200u
typedef struct {
    _Alignas(8) unsigned char raw[0x1b0];
    int kind;
    float inner;
} test_fsc_boundary_t;
typedef struct {
    float origin[3], ext[3], offset[3], rows[3][3],
            own[3]; /* the cell's centre and half extents (x, y, z); the offset, the rows of x, y, z; the field's own offset */
    int arrival;
    float near_at[3], near_r2;
    uint32_t count;
    uint64_t seed;
    int fault;
    uint32_t fault_at;
} test_fsc_cell_t;
typedef struct {
    uint64_t hash, final;
    unsigned accepted, natives, excluded;
} test_fsc_result_t;
static void *test_fsc_vt_shape[8], *test_fsc_vt_tube[8], *test_fsc_vt_unknown[8], *test_fsc_vt_capsule[2],
        *test_fsc_vt_sphere[2], *test_fsc_vt_box[2], *test_fsc_vt_other_shape[2], *test_fsc_vt_group[2],
        *test_fsc_vt_field[28];
static test_fsc_boundary_t test_fsc_bounds[8];
static const unsigned char *test_fsc_in[FSC_INCLUDED + 2], *test_fsc_out[4];
/* A tube's pieces: objects with a capsule at +8 (as a CylinderBoundary), the group's lists of them, and the tube's own
 * space (rows and offset of its group) for the tubes made next. */
static _Alignas(8) unsigned char test_fsc_pieces[8][TEST_FSC_SEGMENTS][0x38];
static const unsigned char *test_fsc_piece_list[8][TEST_FSC_SEGMENTS];
static unsigned test_fsc_tube_pieces = 40u;
static int test_fsc_tube_cut;
static float test_fsc_tube_turn[3][3] = {{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, test_fsc_tube_shift[3];
static _Alignas(16) unsigned char test_fsc_falloff[0x100], test_fsc_region[0x288], test_fsc_field[0x20];
static _Alignas(16) unsigned char test_fsc_stack[2][8 + FSC_F_SIZE + 8];
#define TEST_FSC_SEEN 24u
static uint32_t test_fsc_seen[TEST_FSC_SEEN];
static unsigned test_fsc_seen_n; /* the first candidates the density was asked for */
static unsigned test_fsc_natives;
static int test_fsc_lie;
static uint32_t test_fsc_lie_at;
static unsigned char *test_fsc_body;
static uint64_t test_fsc_rng_state = 0x9e3779b97f4a7c15ull;
static uint64_t test_fsc_rng(void) {
    uint64_t x = test_fsc_rng_state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    return test_fsc_rng_state = x;
}
static float test_fsc_unit(void) {
    return (float)(test_fsc_rng() >> 40) * (1.0f / 16777216.0f);
} /* 0..1 */
static float test_fsc_span(float lo, float hi) {
    return lo + (hi - lo) * test_fsc_unit();
}
/* Random::FloatState 0x14ddc90. */
static float test_fsc_draw(unsigned char *state, float range) {
    uint64_t s;
    memcpy(&s, state, 8);
    s = fsc_step(s);
    memcpy(state, &s, 8);
    return (float)(uint32_t)s * 2.3283064e-10f * range;
}
static float test_fsc_root(float x) {
    return _mm_cvtss_f32(_mm_rcp_ss(_mm_rsqrt_ss(_mm_set_ss(x))));
} /* rcpss(rsqrtss(x)) as 0x971440 has it */
/* 0x971440. */
static int test_fsc_capsule_in(const float *a, const float *b, float r, const float *p) {
    float d[3], v[3], dv = 0, dd = 0, w = 0;
    int small = 1;
    for (unsigned i = 0; i < 3; i++) {
        d[i] = b[i] - a[i];
        v[i] = p[i] - a[i];
        small &= fabsf(d[i]) < 1e-6f;
    }
    if (small) {
        return 0;
    }
    dv = d[0] * v[0] + (d[1] * v[1] + d[2] * v[2]);
    dd = d[0] * d[0] + (d[1] * d[1] + d[2] * d[2]);
    const float t = dv / dd;
    if (!(t >= 0) || t > 1.0f) {
        return 0;
    }
    for (unsigned i = 0; i < 3; i++) {
        const float x = v[i] - t * d[i];
        w += x * x;
    }
    return !(test_fsc_root(w) > r);
}
static int test_fsc_contains(const test_fsc_boundary_t *b, const float *p) {
    float a[3], e[3], r;
    if (b->kind == TEST_FSC_TUBE) {
        /* 0x972880: the box at +0x128 first (here: centre and half sizes at its +8 and +0x18; the gate never reads
         * it), then 0x96e800 on the group at +0x70: its own space, its excluding shapes, its including ones. */
        const unsigned char *const box = b->raw + 0x128, *const group = b->raw + FSC_TUBE_GROUP;
        for (unsigned i = 0; i < 3; i++) {
            float c, h;
            memcpy(&c, box + 8 + i * 4u, 4);
            memcpy(&h, box + 0x18 + i * 4u, 4);
            if (!(fabsf(p[i] - c) <= h)) {
                return 0;
            }
        }
        const unsigned char *const *const in0 = *(const unsigned char *const *const *)(group + 8),
                                          *const *const in1 =
                                                  *(const unsigned char *const *const *)(group + 0x10);
        const unsigned char *const *const out0 = *(const unsigned char *const *const *)(group + 0x20),
                                          *const *const out1 =
                                                  *(const unsigned char *const *const *)(group + 0x28);
        if (in0 == in1 && out0 == out1) {
            return 0;
        }
        float l[3], d[3];
        for (unsigned i = 0; i < 3; i++) {
            float t;
            memcpy(&t, group + 0x40 + i * 4u, 4);
            d[i] = p[i] - t;
        }
        for (unsigned i = 0; i < 3; i++) {
            float row[3];
            memcpy(row, group + 0x50 + i * 0x10u, 12);
            l[i] = d[1] * row[1] + d[0] * row[0] + d[2] * row[2];
        }
        for (const unsigned char *const *x = out0; x < out1; x++) {
            memcpy(a, *x + 0x10, 12);
            memcpy(e, *x + 0x20, 12);
            memcpy(&r, *x + 0x30, 4);
            if (test_fsc_capsule_in(a, e, r, l)) {
                return 0;
            }
        }
        for (const unsigned char *const *x = in0; x < in1; x++) {
            memcpy(a, *x + 0x10, 12);
            memcpy(e, *x + 0x20, 12);
            memcpy(&r, *x + 0x30, 4);
            if (test_fsc_capsule_in(a, e, r, l)) {
                return 1;
            }
        }
        return 0;
    }
    memcpy(a, b->raw + 0x10, 12);
    if (b->kind == TEST_FSC_SPHERE) {
        float d2 = 0;
        memcpy(&r, b->raw + 0x20, 4);
        for (unsigned i = 0; i < 3; i++) {
            d2 += (a[i] - p[i]) * (a[i] - p[i]);
        }
        return test_fsc_root(d2) <= r;
    }
    memcpy(e, b->raw + 0x20, 12);
    memcpy(&r, b->raw + 0x30, 4);
    if (b->kind == TEST_FSC_BOX || b->kind == TEST_FSC_UNKNOWN) {
        return fabsf(p[0] - a[0]) <= r && fabsf(p[1] - a[1]) <= r && fabsf(p[2] - a[2]) <= r;
    }
    return test_fsc_capsule_in(a, e, r, p);
}
/* 0x768f40 with 0x96e910: the region's density at a position. */
static float test_fsc_native(void *region, float *point) {
    uint32_t k;
    memcpy(&k, test_fsc_body + FSC_F_COUNTER, 4);
    ++test_fsc_natives;
    if (test_fsc_seen_n < TEST_FSC_SEEN) {
        test_fsc_seen[test_fsc_seen_n++] = k;
    }
    if (test_fsc_lie && k == test_fsc_lie_at) {
        return 1.0f;
    }
    const unsigned char *const x = *(const unsigned char *const *)((unsigned char *)region + 0x280);
    if (!x) {
        return 1.0f;
    }
    const unsigned char *const *const in0 = *(const unsigned char *const *const *)(x + 0x28),
                                      *const *const in1 = *(const unsigned char *const *const *)(x + 0x30);
    const unsigned char *const *const out0 = *(const unsigned char *const *const *)(x + 0x40),
                                      *const *const out1 = *(const unsigned char *const *const *)(x + 0x48);
    if (in0 == in1 && out0 == out1) {
        return 1.0f;
    }
    float local[3], d[3];
    for (unsigned i = 0; i < 3; i++) {
        float t;
        memcpy(&t, x + 0x60 + i * 4u, 4);
        d[i] = point[i] - t;
    }
    for (unsigned i = 0; i < 3; i++) {
        float row[3];
        memcpy(row, x + 0x70 + i * 0x10u, 12);
        local[i] = d[1] * row[1] + d[0] * row[0] + d[2] * row[2];
    }
    for (const unsigned char *const *b = out0; b < out1; b++) {
        if (test_fsc_contains((const test_fsc_boundary_t *)(const void *)*b, local)) {
            return 0.0f;
        }
    }
    for (const unsigned char *const *b = in0; b < in1; b++) {
        if (test_fsc_contains((const test_fsc_boundary_t *)(const void *)*b, local)) {
            return 0.25f +
                   0.5f * (float)(((uint32_t)fabsf(local[0]) + (uint32_t)fabsf(local[2])) & 255u) / 255.0f;
        }
    }
    return 0.0f;
}
static void test_fsc_boundary(unsigned i, int kind, const float *a, const float *b, float r, float inner) {
    test_fsc_boundary_t *const o = &test_fsc_bounds[i];
    memset(o, 0, sizeof(*o));
    o->kind = kind;
    o->inner = inner;
    void *const vt = kind == TEST_FSC_TUBE      ? (void *)test_fsc_vt_tube
                     : kind == TEST_FSC_UNKNOWN ? (void *)test_fsc_vt_unknown
                                                : (void *)test_fsc_vt_shape;
    memcpy(o->raw, &vt, 8);
    if (kind == TEST_FSC_TUBE) {
        /* test_fsc_tube_pieces capsules along a..b with a sideways wave, in the tube's own space; with a cut the
         * last piece is an excluding shape of the group as well. */
        /* The box: around a..b and the wave, its half sizes times "inner" (below 1 it cuts the tube's ends and sides off). */
        unsigned char *const group = o->raw + FSC_TUBE_GROUP, *const box = o->raw + 0x128;
        const unsigned n = test_fsc_tube_pieces;
        {
            void *const vt_box = test_fsc_vt_box;
            memcpy(box, &vt_box, 8);
        }
        for (unsigned x = 0; x < 3; x++) {
            const float c = 0.5f * (a[x] + b[x]), h = (0.5f * fabsf(b[x] - a[x]) + 1.8f * r) * inner;
            memcpy(box + 8 + x * 4u, &c, 4);
            memcpy(box + 0x18 + x * 4u, &h, 4);
        }
        void *const vt_group = test_fsc_vt_group, *const vt_piece = test_fsc_vt_capsule;
        float side[3] = {b[1] - a[1], a[0] - b[0], 0.0f}, len = sqrtf(side[0] * side[0] + side[1] * side[1]);
        if (len < 1.0f) {
            side[0] = 1.0f;
            side[1] = 0.0f;
            len = 1.0f;
        }
        float last[3] = {0, 0, 0};
        for (unsigned j = 0; j <= n; j++) {
            const float t = (float)j / (float)n, wave = 0.7f * r * sinf(6.2831853f * t);
            float at[3], q[3];
            for (unsigned i = 0; i < 3; i++) {
                at[i] = a[i] + (b[i] - a[i]) * t + wave * side[i] / len - test_fsc_tube_shift[i];
            }
            for (unsigned i = 0; i < 3; i++) {
                q[i] = test_fsc_tube_turn[i][0] * at[0] + test_fsc_tube_turn[i][1] * at[1] +
                       test_fsc_tube_turn[i][2] * at[2];
            }
            if (j) {
                unsigned char *const piece = test_fsc_pieces[i][j - 1u];
                memset(piece, 0, 0x38);
                memcpy(piece + 8, &vt_piece, 8);
                memcpy(piece + 0x10, last, 12);
                memcpy(piece + 0x20, q, 12);
                memcpy(piece + 0x30, &r, 4);
                test_fsc_piece_list[i][j - 1u] = piece;
            }
            memcpy(last, q, 12);
        }
        const unsigned char *const *const first = test_fsc_piece_list[i], *const *const end = first + n,
                                          *const *const cut = test_fsc_tube_cut ? end - 1 : end;
        memcpy(group, &vt_group, 8);
        memcpy(group + 8, &first, 8);
        memcpy(group + 0x10, &end, 8);
        memcpy(group + 0x20, &cut, 8);
        memcpy(group + 0x28, &end, 8);
        memcpy(group + 0x40, test_fsc_tube_shift, 12);
        for (unsigned x = 0; x < 3; x++) {
            memcpy(group + 0x50 + x * 0x10u, test_fsc_tube_turn[x], 12);
        }
        return;
    }
    void *const shape = kind == TEST_FSC_SPHERE ? (void *)test_fsc_vt_sphere
                        : kind == TEST_FSC_BOX  ? (void *)test_fsc_vt_box
                                                : (void *)test_fsc_vt_capsule;
    memcpy(o->raw + 8, &shape, 8);
    memcpy(o->raw + 0x10, a, 12);
    if (kind == TEST_FSC_SPHERE) {
        memcpy(o->raw + 0x20, &r, 4);
    } else {
        memcpy(o->raw + 0x20, b, 12);
        memcpy(o->raw + 0x30, &r, 4);
    }
}
/* The region: n including boundaries (test_fsc_bounds[0..n)), m excluding ones after them; its offset and rotation. */
static void test_fsc_world(unsigned n, unsigned m, const float *move, float rot[3][3], int excludes) {
    test_fsc_vt_shape[6] = X4P(RCF_SHAPE_CONTAINS);
    test_fsc_vt_tube[6] = X4P(RCF_TUBE_CONTAINS);
    test_fsc_vt_unknown[6] = X4P(RCF_FALLOFF_CONTAINS);
    test_fsc_vt_capsule[1] = X4P(RCF_CAPSULE_TEST);
    test_fsc_vt_sphere[1] = X4P(RCF_SPHERE_TEST);
    test_fsc_vt_box[1] = X4P(RCF_BOX_TEST);
    test_fsc_vt_other_shape[1] = X4P(RCF_TUBE_CONTAINS);
    test_fsc_vt_group[1] = X4P(RCF_GROUP_TEST);
    test_fsc_vt_field[20] = X4P(RCF_FIELD_OFFSET_OWN);
    test_fsc_vt_field[27] = X4P(excludes ? RCF_FIELD_TRUE : RCF_FIELD_FALSE);
    for (unsigned i = 0; i < n; i++) {
        test_fsc_in[i] = test_fsc_bounds[i].raw;
    }
    for (unsigned i = 0; i < m; i++) {
        test_fsc_out[i] = test_fsc_bounds[n + i].raw;
    }
    memset(test_fsc_falloff, 0, sizeof(test_fsc_falloff));
    memset(test_fsc_region, 0, sizeof(test_fsc_region));
    memset(test_fsc_field, 0, sizeof(test_fsc_field));
    const unsigned char *const *p = test_fsc_in, *const *q = test_fsc_in + n, *const *u = test_fsc_out,
                               *const *w = test_fsc_out + m;
    memcpy(test_fsc_falloff + 0x28, &p, 8);
    memcpy(test_fsc_falloff + 0x30, &q, 8);
    memcpy(test_fsc_falloff + 0x40, &u, 8);
    memcpy(test_fsc_falloff + 0x48, &w, 8);
    memcpy(test_fsc_falloff + 0x60, move, 12);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(test_fsc_falloff + 0x70 + i * 0x10u, rot[i], 12);
    }
    void *x = test_fsc_falloff, *vt = test_fsc_vt_field, *region = test_fsc_region;
    memcpy(test_fsc_region + 0x280, &x, 8);
    memcpy(test_fsc_field, &vt, 8);
    memcpy(test_fsc_field + 0x10, &region, 8);
}
static const unsigned char *test_fsc_r13; /* another object in r13 than the world's field */
/* The loop 0xee917a..0xee9e0f on stack `which`. */
static test_fsc_result_t test_fsc_run(const test_fsc_cell_t *cell, unsigned which) {
    unsigned char *const sp = test_fsc_stack[which], *const body = sp + 8;
    test_fsc_result_t out = {0xcbf29ce484222325ull, 0, 0, 0, 0};
    memset(sp, 0xa5, sizeof(test_fsc_stack[which]));
    test_fsc_natives = 0;
    test_fsc_seen_n = 0;
    test_fsc_body = body;
    /* The field is the loop's r13. The frame holds it nowhere: [rbp-0x20], which r13 is loaded from, has other values
     * by then (here the 0xa5 fill, no address). */
    const unsigned char *const field = test_fsc_r13 ? test_fsc_r13 : test_fsc_field;
    const float zero = 0;
    memcpy(body + FSC_F_COUNT, &cell->count, 4);
    body[FSC_F_ARRIVAL] = (unsigned char)cell->arrival;
    memcpy(body + FSC_F_ORIGIN, cell->origin, 12);
    memcpy(body + FSC_F_ORIGIN + 12, &zero, 4);
    memcpy(body + FSC_F_ROWS, cell->offset, 12);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(body + FSC_F_ROWS + 0x10u + i * 0x10u, cell->rows[i], 12);
    }
    memcpy(body + FSC_F_EXT_X, &cell->ext[0], 4);
    memcpy(body + FSC_F_EXT_Y, &cell->ext[1], 4);
    memcpy(body + FSC_F_EXT_Z, &cell->ext[2], 4);
    memcpy(body + FSC_F_COPY, &cell->seed, 8);
    uint32_t counter = 0;
    memcpy(body + FSC_F_COUNTER, &counter, 4);
    if (!cell->count) {
        out.final = cell->seed;
        return out;
    }
    uint64_t rax;
    memcpy(&rax, body + FSC_F_COPY, 8);
    const int excludes = test_fsc_vt_field[27] == (void *)X4P(RCF_FIELD_TRUE);
    for (;;) {
        memcpy(&counter, body + FSC_F_COUNTER, 4);
        rax = fsc_step(rax);
        if (cell->fault == TEST_FSC_CHAIN && counter == cell->fault_at) {
            rax = fsc_step(rax);
        }
        memcpy(body + FSC_F_CHAIN, &rax, 8);
        memcpy(body + FSC_F_COPY, &rax, 8);
        memcpy(body + FSC_F_LOCAL, &rax, 8);
        const float z = (test_fsc_draw(body + FSC_F_LOCAL, 2.0f) - 1.0f) * cell->ext[2] + cell->origin[2];
        const float y = (test_fsc_draw(body + FSC_F_LOCAL, 2.0f) - 1.0f) * cell->ext[1] + cell->origin[1];
        const float x = (test_fsc_draw(body + FSC_F_LOCAL, 2.0f) - 1.0f) * cell->ext[0] + cell->origin[0];
        int next = 0;
        if (cell->arrival && excludes) {
            const float dx = x - cell->near_at[0], dy = y - cell->near_at[1], dz = z - cell->near_at[2];
            if (dx * dx + (dy * dy + dz * dz) < cell->near_r2) {
                next = 1;
                ++out.excluded;
            }
        }
        if (!next) {
            _Alignas(16) float point[4] = {0, 0, 0, 0};
            for (unsigned i = 0; i < 3; i++) {
                point[i] = (z * cell->rows[2][i] + (x * cell->rows[0][i] + y * cell->rows[1][i])) +
                           cell->offset[i] - cell->own[i];
            }
            if (cell->fault == TEST_FSC_POSITION && counter == cell->fault_at) {
                point[1] += 1.0e5f;
            }
            if (cell->fault == TEST_FSC_FRAME && counter == cell->fault_at) {
                body[FSC_F_LOCAL] ^= 1;
            }
            const float density = fsc_density(test_fsc_region, point, sp, field);
            if (!(fabsf(density) >= 0.0001f)) {
                next = 1;
            } else if (test_fsc_draw(body + FSC_F_LOCAL, 1.0f) > density) {
                next = 1;
            } else {
                uint64_t local, bits = 0;
                uint32_t k;
                memcpy(&local, body + FSC_F_LOCAL, 8);
                memcpy(&k, body + FSC_F_COUNTER, 4);
                memcpy(&bits, point, 8);
                const uint64_t parts[3] = {k, local, bits};
                for (unsigned i = 0; i < 3; i++) {
                    out.hash ^= parts[i];
                    out.hash *= 0x100000001b3ull;
                }
                ++out.accepted;
            }
        }
        memcpy(&counter, body + FSC_F_COUNTER, 4);
        ++counter;
        memcpy(&rax, body + FSC_F_CHAIN, 8);
        if (cell->fault == TEST_FSC_COUNTER && counter == cell->fault_at) {
            ++counter;
            rax = fsc_step(rax);
        } /* an index left out, its chain step taken */
        memcpy(body + FSC_F_COUNTER, &counter, 4);
        if (!(counter < cell->count)) {
            break;
        }
    }
    memcpy(&out.final, body + FSC_F_COPY, 8);
    out.natives = test_fsc_natives;
    return out;
}
static void test_fsc_start(int mode) {
    fsc_reset();
    fsc_mode = mode;
    fsc_native_test = test_fsc_native;
    test_fsc_lie = 0;
}
static LONG64 test_fsc_failures(void) {
    return fsc_bad_verdict + fsc_bad_chain + fsc_bad_counter + fsc_bad_frame + fsc_bad_position;
}
/* A random unit rotation (rows). */
static void test_fsc_rotation(float rot[3][3]) {
    float q[4], n = 0;
    for (unsigned i = 0; i < 4; i++) {
        q[i] = test_fsc_span(-1.0f, 1.0f);
        n += q[i] * q[i];
    }
    n = 1.0f / sqrtf(n > 1e-6f ? n : 1.0f);
    for (unsigned i = 0; i < 4; i++) {
        q[i] *= n;
    }
    const float w = q[0], x = q[1], y = q[2], z = q[3];
    rot[0][0] = 1 - 2 * (y * y + z * z);
    rot[0][1] = 2 * (x * y - z * w);
    rot[0][2] = 2 * (x * z + y * w);
    rot[1][0] = 2 * (x * y + z * w);
    rot[1][1] = 1 - 2 * (x * x + z * z);
    rot[1][2] = 2 * (y * z - x * w);
    rot[2][0] = 2 * (x * z - y * w);
    rot[2][1] = 2 * (y * z + x * w);
    rot[2][2] = 1 - 2 * (x * x + y * y);
}
/* The boundary-space position of a point of the cell (u in -1..1 per axis), for placing boundaries where the cell is. */
static void test_fsc_place(const test_fsc_cell_t *cell, const float *move, float rot[3][3], const float *u,
                           float *out) {
    float c[3], p[3];
    for (unsigned i = 0; i < 3; i++) {
        c[i] = u[i] * cell->ext[i] + cell->origin[i];
    }
    for (unsigned i = 0; i < 3; i++) {
        p[i] = c[0] * cell->rows[0][i] + c[1] * cell->rows[1][i] + c[2] * cell->rows[2][i] + cell->offset[i] -
               cell->own[i] - move[i];
    }
    for (unsigned i = 0; i < 3; i++) {
        out[i] = rot[i][0] * p[0] + rot[i][1] * p[1] + rot[i][2] * p[2];
    }
}
static void test_field_scan(void) {
    const fsc_native_fn saved_native = fsc_native_test;
    const fsc_ctx_t *const T = &fsc_ctxs[0]; /* this thread's context: the first one taken after a reset */
    static float identity[3][3] = {{1, 0, 0}, {0, 1, 0}, {0, 0, 1}};
    /* The chain's step and the frame's layout as the loop has them. */
    assert(fsc_step(0) == ((FSC_C >> 30) | (FSC_C << 34)) &&
           fsc_step(1) == (((FSC_A + FSC_C) >> 30) | ((FSC_A + FSC_C) << 34)));
    assert(FSC_F_COUNT == 0x100u - 0x70u && FSC_F_CHAIN == 0x100u + 0xa0u && FSC_F_COPY == 0x100u + 0x78u &&
           FSC_F_ARRIVAL == 0x100u + 0x8b0u && FSC_F_ARRIVAL == 0x978u + 0x38u &&
           FSC_F_ROWS == 0x100u + 0x200u && FSC_F_EXT_Z == 0x100u + 0x140u);
    assert(rc_calls[RC_SCAN_CALL].rva == RCF_SCAN_SITE &&
           rc_calls[RC_SCAN_CALL].target == RCF_REGION_DENSITY &&
           rc_calls[RC_SCAN_CALL].group == RC_FIELD_SCAN &&
           !memcmp(rc_calls[RC_SCAN_CALL].move, "\x49\x89\xe0\x4d\x89\xe9", 6) &&
           rc_stub_move(RC_SCAN_CALL) == 6u && /* mov r8, rsp; mov r9, r13 */
           rc_stub_target(RC_SCAN_CALL) == (void *)fsc_density);
    assert(RCF_SCAN_SITE > RCF_SCAN_LOOP && RCF_SCAN_SITE + 5u <= RCF_SCAN_LOOP + 0x1beu &&
           !strcmp(rc_group_names[RC_FIELD_SCAN], "field_scan"));
    /* One cylinder across a big cell, everything turned: off, check and skip give the same objects and final state. */
    test_fsc_cell_t cell;
    memset(&cell, 0, sizeof(cell));
    float move[3] = {12000.0f, -7000.0f, 3000.0f}, rot[3][3];
    test_fsc_rotation(rot);
    cell.origin[0] = 40000.0f;
    cell.origin[1] = -25000.0f;
    cell.origin[2] = 90000.0f;
    cell.ext[0] = cell.ext[1] = cell.ext[2] = 250000.0f;
    cell.offset[0] = -300000.0f;
    cell.offset[1] = 150000.0f;
    cell.offset[2] = 80000.0f;
    test_fsc_rotation(cell.rows);
    cell.own[0] = 5000.0f;
    cell.own[1] = -2000.0f;
    cell.own[2] = 700.0f;
    cell.count = 200000u;
    cell.seed = 0x0123456789abcdefull;
    float a[3], b[3];
    {
        const float ua[3] = {-0.6f, -0.2f, 0.1f}, ub[3] = {0.5f, 0.3f, -0.2f};
        test_fsc_place(&cell, move, rot, ua, a);
        test_fsc_place(&cell, move, rot, ub, b);
    }
    test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
    test_fsc_world(1, 0, move, rot, 0);
    test_fsc_start(FSC_OFF);
    const test_fsc_result_t plain = test_fsc_run(&cell, 0);
    assert(plain.natives == cell.count && plain.accepted > 100u && plain.accepted < cell.count / 20u &&
           !T->owner && !T->calls && !T->rejected && !fsc_built);
    test_fsc_start(FSC_CHECK);
    test_fsc_result_t got = test_fsc_run(&cell, 0);
    assert(got.hash == plain.hash && got.final == plain.final && got.accepted == plain.accepted &&
           got.natives == cell.count);
    assert(!fsc_fault && !test_fsc_failures() && !T->skipped && !T->handed && fsc_built == 1 &&
           T->scans > 0 && T->owner == (LONG)GetCurrentThreadId() && T->calls == cell.count);
    assert(T->checked > cell.count - 100u && T->would_skip > cell.count * 9u / 10u && T->position_ppm > 0 &&
           T->position_ppm < 200000);
    const uint64_t would = T->would_skip;
    test_fsc_start(FSC_SKIP);
    got = test_fsc_run(&cell, 0);
    assert(got.hash == plain.hash && got.final == plain.final && got.accepted == plain.accepted &&
           !fsc_fault && !test_fsc_failures());
    /* Skipped: every certainly outside candidate but the fill's first ones and those right after one X4 kept. */
    assert(got.natives + T->skipped == cell.count && T->skipped > would * 98u / 100u && T->skipped <= would &&
           T->handed > 0);
    assert(got.natives < cell.count / 10u && T->checked == FSC_AUDIT && T->scans > 0 && T->longest > 0);
    {
        char line[1280];
        assert(fsc_status(line, sizeof(line)) &&
               strstr(line, "mode=skip fault=none fault_at=0/0 failures=0 calls=") &&
               strstr(line, "bad=verdict:0,chain:0,counter:0,frame:0,position:0") &&
               strstr(line, " threads=1 contended=0 odd=contains:0,shape:0,group:0,piece:0"));
        assert(!fsc_status(line, 40));
    }
    /* A ring as flat as Saturn's, aslant in its cell and as far from the region's middle: its radius and with it the
     * capsule's margin are larger than the cell, its flat ends tell the candidates apart. */
    {
        const float still[3] = {0, 0, 0}, low[3] = {0, -1000.0f, 0}, high[3] = {0, 1000.0f, 0};
        float tilt[3][3] = {{1, 0, 0}, {0, 0.891007f, -0.453991f}, {0, 0.453991f, 0.891007f}};
        const float at[3] = {1.1e8f, 0, 6.0e7f}; /* a place in the ring, in its own space */
        test_fsc_cell_t ring = cell;
        memcpy(ring.rows, identity, sizeof(ring.rows));
        for (unsigned i = 0; i < 3; i++) {
            ring.origin[i] = ring.own[i] = 0;
            ring.ext[i] = 256000.0f;
            ring.offset[i] = tilt[0][i] * at[0] + tilt[1][i] * at[1] + tilt[2][i] * at[2];
        }
        test_fsc_boundary(0, TEST_FSC_CYLINDER, low, high, 1.95e8f, 1.0f);
        test_fsc_world(1, 0, still, tilt, 0);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t base = test_fsc_run(&ring, 0);
        assert(base.accepted > 200u && base.accepted < ring.count / 100u);
        test_fsc_start(FSC_CHECK);
        got = test_fsc_run(&ring, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               fsc_flats == 1 && T->shapes == 1u && T->would_skip > ring.count * 97u / 100u);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&ring, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               T->skipped > ring.count * 95u / 100u && got.natives + T->skipped == ring.count);
        char line[1280];
        assert(fsc_status(line, sizeof(line)) && strstr(line, " flat=1"));
        /* The switch turns the ends off: the capsule around the axis holds the cell, X4 is asked for every candidate. */
        assert(SetEnvironmentVariableA("X4MP_FIELD_ENDS", "0"));
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&ring, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !T->skipped && !fsc_flats);
        assert(SetEnvironmentVariableA("X4MP_FIELD_ENDS", NULL));
        /* A cell the ring does not reach: X4 is asked for the fill's first candidates alone. */
        ring.offset[1] += 700000.0f;
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&ring, 0);
        assert(!got.accepted && !fsc_fault && got.natives < 2u * FSC_AUDIT + 4u);
        test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == plain.hash && fsc_built == 1 && fsc_flats == 1);
    }
    /* The same fill again in the same frame (a cell made twice), and one in another frame: each built anew. */
    got = test_fsc_run(&cell, 0);
    assert(got.hash == plain.hash && got.final == plain.final && !fsc_fault && fsc_built == 2);
    got = test_fsc_run(&cell, 1);
    assert(got.hash == plain.hash && got.final == plain.final && !fsc_fault && fsc_built == 3);
    assert(T->body == test_fsc_stack[1] + 8 && fsc_mine() == T && !fsc_ctxs[1].owner && !fsc_contended);
    /* Every slot another thread's: this thread's fills run as X4 runs them. */
    test_fsc_start(FSC_SKIP);
    for (unsigned i = 0; i < FSC_CTXS; i++) {
        fsc_ctxs[i].owner = (LONG)GetCurrentThreadId() + 1 + (LONG)i;
    }
    assert(!fsc_mine());
    got = test_fsc_run(&cell, 0);
    assert(got.hash == plain.hash && got.natives == cell.count && fsc_contended == cell.count &&
           !FSC_SUM(calls) && !fsc_built);
    {
        char line[1280];
        assert(fsc_status(line, sizeof(line)) && strstr(line, " threads=16 contended=200000"));
    }
    fsc_ctxs[5].owner = 0;
    assert(fsc_mine() == &fsc_ctxs[5] && fsc_mine() == &fsc_ctxs[5]);
    /* A small fill is left alone. */
    {
        test_fsc_cell_t small = cell;
        small.count = FSC_MIN - 1u;
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&small, 0);
        assert(got.natives == small.count && T->small == small.count && T->calls == small.count &&
               !fsc_built && !T->skipped);
    }
    /* The arrival's exclusion: gaps in the indices X4 evaluates, the same result. */
    {
        test_fsc_cell_t around = cell;
        around.arrival = 1;
        around.near_r2 = 1.2e10f;
        {
            const float at[3] = {0.17f, 0.15f, -0.11f};
            for (unsigned i = 0; i < 3; i++) {
                around.near_at[i] = around.origin[i] + at[i] * around.ext[i];
            }
        } /* on the cylinder's axis */
        test_fsc_world(1, 0, move, rot, 1);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t base = test_fsc_run(&around, 0);
        assert(base.excluded > 1000u && base.natives + base.excluded == around.count &&
               base.hash != plain.hash);
        test_fsc_start(FSC_CHECK);
        got = test_fsc_run(&around, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               fsc_ctxs[0].prefilter == 1 && T->would_skip > 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&around, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               T->skipped > around.count / 2u);
        assert(got.natives + got.excluded + T->skipped == around.count);
        /* The field's answer "no": the flag alone excludes nothing. */
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&around, 0);
        assert(got.hash == plain.hash && !got.excluded && !fsc_fault && fsc_ctxs[0].prefilter == 0);
    }
    /* Several boundaries: a sphere, a tube (its capsule, then a narrower "spline") and a cylinder, with a sphere cut out. */
    {
        float c[3], d[3], e[3], g[3];
        {
            const float u0[3] = {0.7f, 0.6f, -0.5f}, u1[3] = {-0.8f, 0.7f, 0.6f}, u2[3] = {-0.1f, 0.8f, 0.9f};
            test_fsc_place(&cell, move, rot, u0, c);
            test_fsc_place(&cell, move, rot, u1, d);
            test_fsc_place(&cell, move, rot, u2, e);
        }
        for (unsigned i = 0; i < 3; i++) {
            g[i] = 0.5f * (a[i] + b[i]);
        }
        test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
        test_fsc_boundary(1, TEST_FSC_SPHERE, c, c, 30000.0f, 1.0f);
        test_fsc_boundary(2, TEST_FSC_TUBE, d, e, 25000.0f, 0.5f);
        test_fsc_boundary(3, TEST_FSC_SPHERE, g, g, 15000.0f, 1.0f);
        test_fsc_world(3, 1, move, rot, 0);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t base = test_fsc_run(&cell, 0);
        assert(base.accepted > plain.accepted / 2u && base.hash != plain.hash);
        test_fsc_start(FSC_CHECK);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               fsc_ctxs[0].shapes == 2u + test_fsc_tube_pieces && fsc_ctxs[0].groups == 2u &&
               fsc_ctxs[0].gridded && fsc_grids == 1 && T->would_skip > cell.count * 8u / 10u &&
               T->grid_checked == T->checked && T->grid_would_skip == T->would_skip);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
               T->skipped > cell.count * 8u / 10u);
        /* A tube among the excluding boundaries, a box or an unknown class among the including ones, an unknown shape,
         * a field of another class: no skip for the fill, the loop as X4 runs it. */
        test_fsc_boundary(3, TEST_FSC_TUBE, g, c, 15000.0f, 0.5f);
        test_fsc_world(3, 1, move, rot, 0);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t cut = test_fsc_run(&cell, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == cut.hash && got.final == cut.final && got.natives == cell.count &&
               fsc_no_negative == 1 && !fsc_built && !T->skipped && !fsc_fault);
        assert(T->idle == cell.count - 1u &&
               T->calls == cell.count); /* after its first candidate such a fill costs a compare each */
        test_fsc_boundary(3, TEST_FSC_UNKNOWN, g, c, 15000.0f, 1.0f);
        test_fsc_world(3, 1, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_negative == 1 && !T->skipped && !fsc_fault);
        test_fsc_boundary(1, TEST_FSC_BOX, c, c, 30000.0f, 1.0f);
        test_fsc_world(3, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_class == 1 && !fsc_no_negative && !T->skipped &&
               !fsc_fault);
        test_fsc_boundary(1, TEST_FSC_UNKNOWN, c, c, 30000.0f, 1.0f);
        test_fsc_world(3, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_class == 1 && !T->skipped && !fsc_fault);
        test_fsc_boundary(1, TEST_FSC_CYLINDER, c, d, 30000.0f, 1.0f);
        {
            void *other = test_fsc_vt_other_shape;
            memcpy(test_fsc_bounds[1].raw + 8, &other, 8);
        }
        test_fsc_bounds[1].kind = TEST_FSC_UNKNOWN;
        test_fsc_world(3, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_class == 1 && !T->skipped && !fsc_fault);
        test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_vt_field[20] = X4P(RCF_FIELD_TRUE);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == plain.hash && got.natives == cell.count && fsc_no_field == 1 && !fsc_no_class &&
               !T->skipped && !fsc_fault);
        assert(T->idle > 0 && T->idle_by[FSC_WHY_FIELD] == T->idle && T->idle_out[FSC_WHY_FIELD] > 0 &&
               T->idle_out[FSC_WHY_FIELD] <= T->idle && !T->idle_by[FSC_WHY_FULL] &&
               !T->idle_by[FSC_WHY_OTHER]);
        assert(fsc_odd[FSC_ODD_OFFSET] == (LONG)RCF_FIELD_TRUE &&
               fsc_odd[FSC_ODD_NEAR] == (LONG)X4R(test_fsc_vt_field[27]));
        {
            char line[1280];
            assert(fsc_status(line, sizeof(line)) && strstr(line, " idle_by=field:") &&
                   !strstr(line, " idle_by=field:0/") &&
                   strstr(line, ",full:0/0,other:0/0 full_by=whole:0,numbers:0 fine=fills:0,"));
        }
        /* The volumetric fields' own offsets (the fog's, the cloud's): taken like the object fields'. */
        for (unsigned kind = 0; kind < 2u; kind++) {
            test_fsc_vt_field[20] = X4P(kind ? RCF_FIELD_OFFSET_CLOUD : RCF_FIELD_OFFSET_FOG);
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&cell, 0);
            assert(got.hash == plain.hash && fsc_built == 1 && !fsc_no_field && T->skipped > 0 &&
                   got.natives + T->skipped == cell.count && !T->idle && !fsc_fault);
        }
        test_fsc_vt_field[20] = X4P(RCF_FIELD_OFFSET_NONE);
        test_fsc_vt_field[27] = X4P(RCF_FIELD_OFFSET_OWN);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_field == 1 && !T->skipped && !fsc_fault);
        /* No boundaries at all (density 1 everywhere), only excluding ones, a region without a falloff: nothing to skip. */
        test_fsc_world(0, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && !fsc_built && !T->skipped && !fsc_fault &&
               got.accepted > cell.count / 3u);
        test_fsc_boundary(0, TEST_FSC_SPHERE, g, g, 15000.0f, 1.0f);
        test_fsc_world(0, 1, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && !fsc_built && !T->skipped && !fsc_fault && !got.accepted);
        test_fsc_world(1, 0, move, rot, 0);
        memset(test_fsc_region + 0x280, 0, 8);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && !fsc_built && !T->skipped && !fsc_fault);
        /* A cell without extent on an axis, a radius that is not a number: no skip. */
        test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
        test_fsc_world(1, 0, move, rot, 0);
        {
            test_fsc_cell_t flat = cell;
            flat.ext[1] = 0;
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&flat, 0);
            assert(got.natives == flat.count && fsc_no_geometry == 1 && !T->skipped && !fsc_fault);
        }
        test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, NAN, 1.0f);
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_geometry == 1 && !T->skipped && !fsc_fault);
    }
    /* A spline tube alone, in its own turned and shifted space: X4 asks its pieces one after the other for every
     * candidate; the gate marks them in the grid once and tells most candidates apart by one bit. */
    {
        float c[3], d[3];
        {
            const float u0[3] = {-0.8f, -0.7f, 0.6f}, u1[3] = {0.7f, 0.8f, -0.5f};
            test_fsc_place(&cell, move, rot, u0, c);
            test_fsc_place(&cell, move, rot, u1, d);
        }
        test_fsc_rotation(test_fsc_tube_turn);
        test_fsc_tube_shift[0] = 30000.0f;
        test_fsc_tube_shift[1] = -45000.0f;
        test_fsc_tube_shift[2] = 8000.0f;
        for (unsigned pass = 0; pass < 4u; pass++) {
            /* 120 pieces; 5 pieces (each candidate against each: no grid); 120 with the last one cut out; 200 fat ones. */
            test_fsc_tube_pieces = pass == 1u ? 5u : pass == 3u ? TEST_FSC_SEGMENTS : 120u;
            test_fsc_tube_cut = pass == 2u;
            test_fsc_boundary(0, TEST_FSC_TUBE, c, d, pass == 3u ? 60000.0f : 18000.0f, 0.6f);
            test_fsc_world(1, 0, move, rot, 0);
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t base = test_fsc_run(&cell, 0);
            assert(base.accepted > 50u && base.natives == cell.count);
            test_fsc_start(FSC_CHECK);
            got = test_fsc_run(&cell, 0);
            assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
                   fsc_built == 1 && fsc_ctxs[0].shapes == test_fsc_tube_pieces);
            assert(fsc_ctxs[0].groups == 2u && fsc_ctxs[0].gridded == (pass != 1u) &&
                   fsc_grids == (pass != 1u) && T->would_skip > cell.count * (pass == 3u ? 4u : 8u) / 10u);
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&cell, 0);
            assert(got.hash == base.hash && got.final == base.final && got.accepted == base.accepted &&
                   !fsc_fault && !test_fsc_failures());
            assert(got.natives + T->skipped == cell.count &&
                   T->skipped > cell.count * (pass == 3u ? 4u : 8u) / 10u && T->handed > 0);
            {
                char line[1280];
                assert(fsc_status(line, sizeof(line)) &&
                       strstr(line, pass != 1u ? " grid=fills:1,checked:16,would_skip:"
                                               : " grid=fills:0,checked:0,would_skip:0 ") &&
                       strstr(line, pass != 1u ? " fine=fills:1,boxed:0,marked:"
                                               : " fine=fills:0,boxed:0,marked:0,checked:0,would_skip:0"));
            }
            /* A big fill's grid is marked row by row (above); a small one's by its pieces' boxes, and row by row only
             * when the boxes say nothing. The same objects either way. */
            assert(cell.count >= FSC_FINE_MIN && fsc_fines == (pass != 1u) && T->fine == (pass != 1u));
            test_fsc_cell_t few = cell;
            few.count = FSC_FINE_MIN - 1u;
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t small = test_fsc_run(&few, 0);
            test_fsc_start(FSC_CHECK);
            got = test_fsc_run(&few, 0);
            assert(got.hash == small.hash && got.final == small.final && !fsc_fault && !test_fsc_failures() &&
                   fsc_grids == (pass != 1u) && (pass == 3u || !fsc_fines));
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&few, 0);
            assert(got.hash == small.hash && got.final == small.final && got.accepted == small.accepted &&
                   !fsc_fault && !test_fsc_failures() && got.natives + T->skipped == few.count &&
                   T->skipped > 0);
            if (pass == 3u) {
                /* Many fat pieces in a fill just big enough for the rows: the rows' budget runs out, the capsules past
                 * it are marked by their boxes. */
                few.count = FSC_FINE_MIN;
                test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 150000.0f, 0.6f);
                test_fsc_world(1, 0, move, rot, 0);
                test_fsc_start(FSC_OFF);
                const test_fsc_result_t edge = test_fsc_run(&few, 0);
                test_fsc_start(FSC_CHECK);
                got = test_fsc_run(&few, 0);
                assert(got.hash == edge.hash && got.final == edge.final && !fsc_fault &&
                       !test_fsc_failures() && fsc_fines == 1);
                assert(fsc_fine_boxed > 50 && fsc_fine_boxed < 200 && T->would_skip > few.count / 4u);
                test_fsc_start(FSC_SKIP);
                got = test_fsc_run(&few, 0);
                assert(got.hash == edge.hash && got.final == edge.final && !fsc_fault &&
                       !test_fsc_failures() && got.natives + T->skipped == few.count);
            }
        }
        {
            /* A small fill beside a tube wider than the cell: every piece's box holds the whole cell, so the boxes say
             * nothing; row by row the far corner stays free. */
            float e[3], f[3];
            const float v0[3] = {-1.2f, -1.2f, -1.5f}, v1[3] = {-1.2f, -1.2f, 1.5f};
            test_fsc_place(&cell, move, rot, v0, e);
            test_fsc_place(&cell, move, rot, v1, f);
            test_fsc_tube_cut = 0;
            test_fsc_tube_pieces = 12u;
            test_fsc_boundary(0, TEST_FSC_TUBE, e, f, 575000.0f, 1.0f);
            test_fsc_world(1, 0, move, rot, 0);
            test_fsc_cell_t few = cell;
            few.count = FSC_FINE_MIN - 1u;
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t beside = test_fsc_run(&few, 0);
            test_fsc_start(FSC_CHECK);
            got = test_fsc_run(&few, 0);
            assert(fsc_fines == 1 && fsc_grids == 1 && !fsc_no_full && !fsc_fine_boxed &&
                   T->fine_would_skip > few.count / 5u && T->fine_checked == T->grid_checked);
            assert(got.hash == beside.hash && got.final == beside.final && !fsc_fault &&
                   !test_fsc_failures());
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&few, 0);
            assert(got.hash == beside.hash && got.final == beside.final && !fsc_fault &&
                   !test_fsc_failures() && got.natives + T->skipped == few.count &&
                   T->skipped > few.count / 10u);
        }
        test_fsc_tube_cut = 0;
        test_fsc_tube_pieces = 40u;
        /* A piece that is no capsule, a group of another class, more boundaries than the gate takes: no skip. */
        test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 18000.0f, 0.6f);
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t base = test_fsc_run(&cell, 0);
        {
            void *other = test_fsc_vt_box;
            memcpy(test_fsc_pieces[0][17] + 8, &other, 8);
        }
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && fsc_no_class == 1 && !fsc_built && !T->skipped && !fsc_fault);
        assert(fsc_odd[FSC_ODD_PIECE] == (LONG)RCF_BOX_TEST && !fsc_odd[FSC_ODD_GROUP] &&
               !fsc_odd[FSC_ODD_CONTAINS] && !fsc_odd[FSC_ODD_SHAPE]);
        test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 18000.0f, 0.6f);
        {
            void *other = test_fsc_vt_other_shape;
            memcpy(test_fsc_bounds[0].raw + FSC_TUBE_GROUP, &other, 8);
        }
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == base.hash && got.natives == cell.count && fsc_no_class == 1 && !fsc_built &&
               !T->skipped && !fsc_fault);
        assert(fsc_odd[FSC_ODD_GROUP] == (LONG)RCF_TUBE_CONTAINS && !fsc_odd[FSC_ODD_PIECE] &&
               !fsc_odd[FSC_ODD_CONTAINS] && !fsc_odd[FSC_ODD_SHAPE]);
        {
            char line[1280];
            assert(fsc_status(line, sizeof(line)) && strstr(line, " odd=contains:0,shape:0,group:") &&
                   strstr(line, ",piece:0") && !strstr(line, "group:0,"));
        }
        test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 18000.0f, 0.6f);
        test_fsc_world(1, 0, move, rot, 0);
        {
            test_fsc_cell_t few = cell;
            few.count = 20000u;
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t same = test_fsc_run(&few, 0);
            const unsigned char *const one = test_fsc_bounds[0].raw;
            for (unsigned i = 0; i < FSC_INCLUDED + 1u; i++) {
                test_fsc_in[i] = one;
            }
            const unsigned char *const *first = test_fsc_in, *const *end = test_fsc_in + FSC_INCLUDED + 1u;
            memcpy(test_fsc_falloff + 0x28, &first, 8);
            memcpy(test_fsc_falloff + 0x30, &end, 8);
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&few, 0);
            assert(got.hash == same.hash && got.natives == few.count && fsc_no_many == 1 && !fsc_built &&
                   !T->skipped && !fsc_fault);
            /* 33 tubes: more groups than the gate takes. 32 of them: taken (the same tube 32 times). */
            end = test_fsc_in + FSC_GROUPS;
            memcpy(test_fsc_falloff + 0x30, &end, 8);
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&few, 0);
            assert(got.hash == same.hash && got.natives == few.count && fsc_no_many == 1 && !fsc_built &&
                   !fsc_fault);
            end = test_fsc_in + FSC_GROUPS - 1u;
            memcpy(test_fsc_falloff + 0x30, &end, 8);
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&few, 0);
            assert(got.hash == same.hash && fsc_built == 1 && fsc_ctxs[0].groups == FSC_GROUPS &&
                   fsc_ctxs[0].shapes == (FSC_GROUPS - 1u) * 40u && T->skipped > few.count / 2u &&
                   !fsc_fault);
        }
        /* A tube without pieces contains nothing; alone it leaves the gate nothing to mark (no skip, X4 answers 0). */
        test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 18000.0f, 0.6f);
        test_fsc_world(1, 0, move, rot, 0);
        {
            const unsigned char *const *none = test_fsc_piece_list[0];
            memcpy(test_fsc_bounds[0].raw + FSC_TUBE_GROUP + 0x10, &none, 8);
            memcpy(test_fsc_bounds[0].raw + FSC_TUBE_GROUP + 0x20, &none, 8);
            memcpy(test_fsc_bounds[0].raw + FSC_TUBE_GROUP + 0x28, &none, 8);
        }
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.natives == cell.count && !got.accepted && !fsc_built && !T->skipped && !fsc_fault);
        /* Pieces as wide as the cell: every grid cell is marked by one of them, nothing to tell apart (no skip, and the
         * fill's further candidates cost a compare each). */
        test_fsc_boundary(0, TEST_FSC_TUBE, c, d, 3.0e6f, 0.004f);
        test_fsc_world(1, 0, move, rot, 0);
        test_fsc_start(FSC_OFF);
        const test_fsc_result_t wide = test_fsc_run(&cell, 0);
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == wide.hash && got.natives == cell.count && fsc_built == 1 && fsc_no_full == 1 &&
               !fsc_grids && !T->skipped && !fsc_fault && T->idle > 0);
        assert(fsc_full_whole == 1 && !fsc_full_numbers && !fsc_fines &&
               T->idle_by[FSC_WHY_FULL] == T->idle && T->idle_out[FSC_WHY_FULL] <= T->idle);
        {
            char line[1280];
            assert(fsc_status(line, sizeof(line)) &&
                   strstr(line, ",other:0/0 full_by=whole:1,numbers:0 fine=fills:0,"));
        }
        memcpy(test_fsc_tube_turn, identity, sizeof(identity));
        memset(test_fsc_tube_shift, 0, sizeof(test_fsc_tube_shift));
    }
    /* What the comparisons are for. Each fault: counted, named with its candidate, and the stub is X4's call alone from
     * then on (nothing skipped after it). */
    test_fsc_boundary(0, TEST_FSC_CYLINDER, a, b, 20000.0f, 1.0f);
    test_fsc_world(1, 0, move, rot, 0);
    {
        static const struct {
            int fault, mode;
            uint32_t at;
            int expect;
        } cases[] = {
                {TEST_FSC_CHAIN, FSC_CHECK, 5000u,
                 FSC_FAULT_CHAIN}, /* X4's chain is not the gate's run of it */
                {TEST_FSC_COUNTER, FSC_CHECK, 5000u,
                 FSC_FAULT_COUNTER}, /* X4 leaves an index out that nothing excludes */
                {TEST_FSC_FRAME, FSC_CHECK, 5000u,
                 FSC_FAULT_FRAME}, /* the candidate's own state is not three draws from the chain state */
                {TEST_FSC_POSITION, FSC_CHECK, 5000u,
                 FSC_FAULT_POSITION}, /* X4's position is not where the gate's draws put it */
                {TEST_FSC_LIE, FSC_CHECK, 5000u,
                 FSC_FAULT_VERDICT}, /* X4 keeps a candidate the gate calls certainly outside */
                {TEST_FSC_FRAME, FSC_SKIP, 3u,
                 FSC_FAULT_FRAME}, /* the same in skip mode, among the fill's first candidates */
                {TEST_FSC_POSITION, FSC_SKIP, 6u, FSC_FAULT_POSITION},
                {TEST_FSC_LIE, FSC_SKIP, 6u, FSC_FAULT_VERDICT},
                {TEST_FSC_CHAIN, FSC_SKIP, 6u, FSC_FAULT_CHAIN}};
        for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); i++) {
            test_fsc_cell_t bad = cell;
            bad.fault = cases[i].fault;
            bad.fault_at = cases[i].at;
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t base = test_fsc_run(&bad, 0);
            test_fsc_start(cases[i].mode);
            if (cases[i].fault == TEST_FSC_LIE) {
                test_fsc_lie = 1;
                test_fsc_lie_at = cases[i].at;
            }
            got = test_fsc_run(&bad, 0);
            assert(fsc_fault == cases[i].expect && test_fsc_failures() == 1 && fsc_fault_count == bad.count);
            assert(fsc_fault_index == (LONG64)cases[i].at + (cases[i].fault == TEST_FSC_COUNTER ? 1 : 0));
            if (cases[i].fault != TEST_FSC_LIE) {
                assert(got.final == base.final);
            }
            if (cases[i].mode == FSC_SKIP) {
                assert(!T->skipped && got.natives == bad.count);
            }
            char line[1280];
            assert(fsc_status(line, sizeof(line)) && strstr(line, fsc_fault_names[cases[i].expect]) &&
                   strstr(line, " failures=1 "));
        }
        /* r13 is not a field of the region the density is asked of (another object's +0x10): a frame fault at the
         * fill's first candidate; without r13 the stub is X4's call alone. */
        {
            static _Alignas(16) unsigned char other[0x20];
            memcpy(other, test_fsc_field, sizeof(other));
            memset(other + 0x10, 0, 8);
            test_fsc_start(FSC_SKIP);
            test_fsc_r13 = other;
            got = test_fsc_run(&cell, 0);
            test_fsc_r13 = NULL;
            assert(fsc_fault == FSC_FAULT_FRAME && fsc_bad_frame == 1 && test_fsc_failures() == 1 &&
                   !fsc_fault_index && fsc_fault_count == cell.count);
            assert(got.hash == plain.hash && got.natives == cell.count && !T->skipped && !fsc_built);
            test_fsc_start(FSC_SKIP);
            _Alignas(16) float point[4] = {0, 0, 0, 0};
            assert(fsc_density(test_fsc_region, point, test_fsc_stack[0], NULL) ==
                           test_fsc_native(test_fsc_region, point) &&
                   !fsc_fault && !T->calls);
        }
        /* With a fault set the stub is X4's call alone. */
        test_fsc_start(FSC_SKIP);
        fsc_fault = FSC_FAULT_CHAIN;
        got = test_fsc_run(&cell, 0);
        assert(got.hash == plain.hash && got.natives == cell.count && !T->skipped && !fsc_built);
        /* X4's loop going on from a hand-back with another chain state than the handed one. */
        test_fsc_start(FSC_SKIP);
        got = test_fsc_run(&cell, 0);
        assert(got.hash == plain.hash && test_fsc_seen_n == TEST_FSC_SEEN &&
               test_fsc_seen[TEST_FSC_SEEN - 1u] > test_fsc_seen[0] + TEST_FSC_SEEN);
        test_fsc_cell_t bad = cell;
        bad.fault = TEST_FSC_CHAIN;
        bad.fault_at = test_fsc_seen[TEST_FSC_SEEN - 1u];
        test_fsc_start(FSC_SKIP);
        test_fsc_run(&bad, 0);
        assert(fsc_fault == FSC_FAULT_CHAIN && fsc_fault_index == bad.fault_at && fsc_bad_chain == 1 &&
               test_fsc_failures() == 1 && T->skipped > 0);
    }
    /* Random cells, regions and boundaries: the gate never calls a candidate outside that the float tests keep, and
     * skip gives the loop's own result. */
    {
        uint64_t worst_ppm = 0, skipped = 0, total = 0;
        unsigned used = 0;
        for (unsigned trial = 0; trial < 160u; trial++) {
            test_fsc_cell_t c;
            memset(&c, 0, sizeof(c));
            float m[3], r[3][3];
            const float reach = trial % 4u == 3u ? 3.0e6f : 4.0e5f;
            for (unsigned i = 0; i < 3; i++) {
                c.origin[i] = test_fsc_span(-reach, reach);
                c.ext[i] = test_fsc_span(2000.0f, 300000.0f);
                c.offset[i] = test_fsc_span(-reach, reach);
                c.own[i] = trial % 3u ? test_fsc_span(-20000.0f, 20000.0f) : 0.0f;
                m[i] = test_fsc_span(-reach, reach);
            }
            if (trial % 5u == 0u) {
                memcpy(c.rows, identity, sizeof(identity));
            } else {
                test_fsc_rotation(c.rows);
            }
            if (trial % 7u == 0u) {
                memcpy(r, identity, sizeof(identity));
            } else {
                test_fsc_rotation(r);
            }
            c.count = 4000u + (unsigned)(test_fsc_rng() % 6000u);
            c.seed = test_fsc_rng();
            const unsigned n = 1u + trial % 3u, cut = trial % 4u == 1u ? 1u : 0u;
            for (unsigned s = 0; s < n + cut; s++) {
                float ua[3], ub[3], pa[3], pb[3];
                for (unsigned i = 0; i < 3; i++) {
                    ua[i] = test_fsc_span(-1.2f, 1.2f);
                    ub[i] = test_fsc_span(-1.2f, 1.2f);
                }
                test_fsc_place(&c, m, r, ua, pa);
                test_fsc_place(&c, m, r, ub, pb);
                const float radius = test_fsc_span(0.02f, 0.6f) * (c.ext[0] < c.ext[1] ? c.ext[0] : c.ext[1]);
                const int kind = s >= n                   ? TEST_FSC_SPHERE
                                 : (trial + s) % 3u == 0u ? TEST_FSC_TUBE
                                 : (trial + s) % 3u == 1u ? TEST_FSC_SPHERE
                                                          : TEST_FSC_CYLINDER;
                test_fsc_tube_pieces =
                        1u + (unsigned)(test_fsc_rng() % (trial % 8u == 0u ? 4u : TEST_FSC_SEGMENTS));
                test_fsc_tube_cut = trial % 11u == 5u && test_fsc_tube_pieces > 1u;
                if (trial % 9u == 0u) {
                    memcpy(test_fsc_tube_turn, identity, sizeof(identity));
                } else {
                    test_fsc_rotation(test_fsc_tube_turn);
                }
                for (unsigned i = 0; i < 3; i++) {
                    test_fsc_tube_shift[i] = test_fsc_span(-reach, reach) * 0.2f;
                }
                test_fsc_boundary(s, kind, pa, pb, radius, 0.7f);
            }
            c.arrival = trial % 6u == 2u;
            c.near_r2 = c.ext[0] * c.ext[0] * 0.1f;
            for (unsigned i = 0; i < 3; i++) {
                c.near_at[i] = c.origin[i];
            }
            test_fsc_world(n, cut, m, r, trial % 6u == 2u || trial % 4u == 1u);
            test_fsc_start(FSC_OFF);
            const test_fsc_result_t base = test_fsc_run(&c, trial & 1u);
            test_fsc_start(FSC_CHECK);
            got = test_fsc_run(&c, trial & 1u);
            assert(got.hash == base.hash && got.final == base.final && !fsc_fault && !test_fsc_failures() &&
                   fsc_built == 1);
            if (T->position_ppm > worst_ppm) {
                worst_ppm = T->position_ppm;
            }
            test_fsc_start(FSC_SKIP);
            got = test_fsc_run(&c, trial & 1u);
            assert(got.hash == base.hash && got.final == base.final && got.accepted == base.accepted &&
                   !fsc_fault && !test_fsc_failures());
            assert(got.natives + got.excluded + T->skipped == c.count);
            skipped += T->skipped;
            total += c.count;
            used += T->skipped > 0;
        }
        assert(worst_ppm < 250000 && used > 120u && skipped > total / 4);
        printf("field_scan (synthetic loop): 160 random fills, %lld of %lld candidates skipped, position error at most %lld ppm of the margin\n",
               (long long)skipped, (long long)total, (long long)worst_ppm);
    }
    test_fsc_tube_pieces = 40u;
    test_fsc_tube_cut = 0;
    memcpy(test_fsc_tube_turn, identity, sizeof(identity));
    memset(test_fsc_tube_shift, 0, sizeof(test_fsc_tube_shift));
    fsc_reset();
    fsc_native_test = saved_native;
}
