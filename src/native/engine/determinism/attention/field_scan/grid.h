/* Field scan, part: the grid of draws a capsule may reach. */

/* ---- The grid ---- */

/* An interval of a draw (in draw units, 0..2) as u32 values, with slack for the draw's float rounding and the
 * bound's own. 0: it does not reach the cell. */
static int fsc_span(double lo, double hi, uint32_t *first, uint32_t *last) {
    const double ulo = floor((lo - (fabs(lo) + 2.0) * 2.5e-7) * 2147483648.0) - 2.0,
                 uhi = ceil((hi + (fabs(hi) + 2.0) * 2.5e-7) * 2147483648.0) + 2.0;
    *first = 0;
    *last = 0xffffffffu;
    if (!(ulo == ulo) || !(uhi == uhi)) {
        return 1; /* not a number: the whole range */
    }
    if (ulo > 4294967295.0 || uhi < 0) {
        *first = 1u;
        *last = 0u;
        return 0;
    }
    *first = ulo <= 0 ? 0u : (uint32_t)ulo;
    *last = uhi >= 4294967295.0 ? 0xffffffffu : (uint32_t)uhi;
    return 1;
}
/* The grid cells a box of draws may touch, marked. 0: the box is the whole grid (nothing left to tell apart).
 */
static int fsc_mark(fsc_ctx_t *c, const uint32_t *lo, const uint32_t *hi, unsigned *marks) {
    const unsigned shift = 32u - FSC_GRID_BITS, last = FSC_GRID - 1u;
    const unsigned z0 = lo[0] >> shift, z1 = hi[0] >> shift, y0 = lo[1] >> shift, y1 = hi[1] >> shift,
                   x0 = lo[2] >> shift, x1 = hi[2] >> shift;
    const uint64_t row = (x1 >= 63u ? ~0ull : (1ull << (x1 + 1u)) - 1ull) & ~((1ull << x0) - 1ull);
    if (!z0 && z1 == last && !y0 && y1 == last && row == ~0ull) {
        return 0;
    }
    for (unsigned z = z0; z <= z1; z++) {
        c->slab |= 1ull << z;
        for (unsigned y = y0; y <= y1; y++) {
            c->grid[z][y] |= row;
        }
    }
    *marks += (z1 - z0 + 1u) * (y1 - y0 + 1u);
    return 1;
}
/* One capsule against the rows of the grid it may reach (draw 1's cells z0..z1, draw 2's cells y0..y1),
 * marked. A row is a line of draw 3 through the middle of its cell of draws 1 and 2; a candidate of that row
 * lies within the row's half width of the line. So it can only be in the capsule where the line is within the
 * capsule's radius plus that half width of the capsule's axis: the stretch of the endless axis's tube (a
 * quadratic in draw 3), held to the segment's ends moved out by the half width and the position's margin.
 * X4's capsule (0x971440) is flat at its ends: a point whose foot on the axis is before a or past b is
 * outside it (t < 0, t > 1.0), whatever its distance. All in the capsule's own space, in doubles. */
static void fsc_rows(fsc_ctx_t *c, const fsc_shape_t *h, const fsc_group_t *g, unsigned z0, unsigned z1,
                     unsigned y0, unsigned y1) {
    const unsigned shift = 32u - FSC_GRID_BITS;
    const double cell = 2.0 / FSC_GRID, *const e = g->col[2];
    double n0 = 0, n1 = 0, ee = 0, ed = 0;
    for (unsigned i = 0; i < 3; i++) {
        n0 += g->col[0][i] * g->col[0][i];
        n1 += g->col[1][i] * g->col[1][i];
        ee += e[i] * e[i];
        ed += e[i] * h->d[i];
    }
    const double half = (0.5 * cell + 1e-6) * (sqrt(n0) + sqrt(n1)), wide = (h->reach + half) * (1.0 + 1e-9),
                 wide2 = wide * wide;
    const int line = h->dd > 0;
    const double a2 = line ? ee - ed * ed / h->dd : ee,
                 along = line ? (half + 2.0 * g->eps) * (1.0 + 1e-9) / sqrt(h->dd) : 0;
    for (unsigned z = z0; z <= z1; z++) {
        for (unsigned y = y0; y <= y1; y++) {
            const double f1 = ((double)z + 0.5) * cell, f2 = ((double)y + 0.5) * cell;
            double qe = 0, qd = 0, qq = 0, lo = 0, hi = 2.0;
            for (unsigned i = 0; i < 3; i++) {
                const double q = g->base[i] + f1 * g->col[0][i] + f2 * g->col[1][i] - h->a[i];
                qe += q * e[i];
                qd += q * h->d[i];
                qq += q * q;
            }
            /* Within "wide" of the endless axis: a2 x^2 + 2 b x + cc <= 0. A row along the axis: all of it or
             * none. */
            const double b = line ? qe - qd * ed / h->dd : qe,
                         cc = (line ? qq - qd * qd / h->dd : qq) - wide2;
            if (a2 > 1e-12 * ee) {
                const double disc = b * b - a2 * cc + 1e-9 * (b * b + fabs(a2 * cc));
                if (disc < 0) {
                    continue;
                }
                if (disc == disc) {
                    const double root = sqrt(disc);
                    lo = (-b - root) / a2;
                    hi = (-b + root) / a2;
                } /* not a number: the whole row */
            } else if (cc > 0) {
                continue;
            }
            /* Between the segment's ends, each moved out: t = (qd + x ed) / dd within -along .. 1 + along. */
            if (line) {
                if (fabs(ed) > 1e-12 * h->dd) {
                    const double x0 = (-along * h->dd - qd) / ed, x1 = ((1.0 + along) * h->dd - qd) / ed;
                    if ((x0 < x1 ? x0 : x1) > lo) {
                        lo = x0 < x1 ? x0 : x1;
                    }
                    if ((x0 < x1 ? x1 : x0) < hi) {
                        hi = x0 < x1 ? x1 : x0;
                    }
                } else {
                    const double t = qd / h->dd;
                    if (t < -along || t > 1.0 + along) {
                        continue;
                    }
                }
            }
            uint32_t first, last;
            if (lo > hi || !fsc_span(lo, hi, &first, &last)) {
                continue;
            }
            const unsigned x0 = first >> shift, x1 = last >> shift;
            c->grid[z][y] |= (x1 >= 63u ? ~0ull : (1ull << (x1 + 1u)) - 1ull) & ~((1ull << x0) - 1ull);
            c->slab |= 1ull << z;
        }
    }
}
/* The anchor: a candidate with X4's position for it. Every other candidate's position is this one plus the
 * moves of its draws' differences. The per-draw intervals of each capsule follow (the capsule's extent along
 * each draw): for a few capsules they are the first test of each candidate. Many capsules (a tube) are marked
 * in a grid of FSC_GRID^3 cells over the draws instead: a candidate in a cell that no capsule's mark reaches
 * is certainly outside.
 *   - A small fill: each capsule cut into pieces of about a grid cell (or half its radius) along its axis
 *     where that runs through the cell, each piece's box of draws marked (cheap; loose for wide capsules).
 *   - A fill of FSC_FINE_MIN candidates or more, or one whose boxes cover everything or are too many: row by
 *     row (fsc_rows), exact up to a row's width. Its work is held to a share of what X4 spends on the fill;
 *     capsules past that are marked by their whole box.
 * A grid marked all over leaves nothing to tell apart: no skip for that fill. */
static void fsc_full(fsc_ctx_t *c, volatile LONG64 *why) {
    c->usable = 0;
    c->why = FSC_WHY_FULL;
    InterlockedIncrement64(&fsc_no_full);
    InterlockedIncrement64(why);
}
/* A candidate's (x - a) . d as a sum over its u32 draws. */
static void fsc_along(fsc_shape_t *h, const fsc_group_t *g) {
    for (unsigned k = 0; k < 4; k++) {
        h->along[k] = 0;
    }
    for (unsigned i = 0; i < 3; i++) {
        h->along[0] += (g->base[i] - h->a[i]) * h->d[i];
        for (unsigned k = 0; k < 3; k++) {
            h->along[k + 1u] += g->col[k][i] * h->d[i];
        }
    }
    for (unsigned k = 0; k < 3; k++) {
        h->along[k + 1u] *= 1.0 / 2147483648.0;
    }
}
static void fsc_anchor(fsc_ctx_t *c, const float *point, uint64_t state) {
    const unsigned shift = 32u - FSC_GRID_BITS;
    uint64_t l = state;
    for (unsigned k = 0; k < 3; k++) {
        l = fsc_step(l);
        c->f0[k] = (double)(uint32_t)l * (1.0 / 2147483648.0);
    }
    for (unsigned i = 0; i < 3; i++) {
        c->point0[i] = point[i];
    }
    for (unsigned n = 0; n < c->groups; n++) {
        fsc_group_t *const g = &c->group[n];
        for (unsigned i = 0; i < 3; i++) {
            g->base[i] = g->m[i][0] * c->point0[0] + g->m[i][1] * c->point0[1] + g->m[i][2] * c->point0[2] +
                         g->b[i] - c->f0[0] * g->col[0][i] - c->f0[1] * g->col[1][i] -
                         c->f0[2] * g->col[2][i];
        }
    }
    const int grid = c->shapes > FSC_EXACT;
    int fine = grid && c->count >= FSC_FINE_MIN;
    unsigned marks = 0;
    if (grid) {
        memset(c->grid, 0, sizeof(c->grid));
        c->slab = 0;
    }
    c->anchored = 1;
    c->fine = 0;
    for (unsigned s = 0; s < c->shapes; s++) {
        fsc_shape_t *const h = &c->shape[s];
        const fsc_group_t *const g = &c->group[h->group];
        double va[3] = {0, 0, 0}, vb[3] = {0, 0, 0}, reach[3] = {0, 0, 0};
        int reaches = 1, numbers = g->boxed;
        for (unsigned k = 0; k < 3; k++) {
            h->lo[k] = 0;
            h->hi[k] = 0xffffffffu;
            if (!g->boxed) {
                continue;
            }
            for (unsigned i = 0; i < 3; i++) {
                va[k] += g->w[k][i] * (h->a[i] - g->base[i]);
                vb[k] += g->w[k][i] * (h->a[i] + h->d[i] - g->base[i]);
            }
            reach[k] = h->reach * g->wn[k];
            if (!(fabs(va[k]) < 1e30) || !(fabs(vb[k]) < 1e30) || !(reach[k] < 1e30)) {
                numbers = 0;
                continue;
            }
            reaches &= fsc_span((va[k] < vb[k] ? va[k] : vb[k]) - reach[k],
                                (va[k] < vb[k] ? vb[k] : va[k]) + reach[k], &h->lo[k], &h->hi[k]);
        }
        if (!grid) {
            c->lo0[s] = h->lo[0];
            c->hi0[s] = h->hi[0];
            fsc_along(h, g);
            continue;
        }
        if (!numbers) {
            fsc_full(c, &fsc_full_numbers);
            return;
        } /* no bound for this capsule */
        if (!reaches || fine) {
            continue;
        }
        /* The part of the axis that runs through the cell (each draw within 0..2 and the capsule's reach). */
        double t0 = 0, t1 = 1, longest = 0, wide = 0;
        int out = 0;
        for (unsigned k = 0; k < 3; k++) {
            const double lo = -reach[k] - 1e-3, hi = 2.0 + reach[k] + 1e-3, dk = vb[k] - va[k];
            if (reach[k] > wide) {
                wide = reach[k];
            }
            if (fabs(dk) < 1e-12) {
                out |= va[k] < lo || va[k] > hi;
                continue;
            }
            const double x = (lo - va[k]) / dk, y = (hi - va[k]) / dk;
            if ((x < y ? x : y) > t0) {
                t0 = x < y ? x : y;
            }
            if ((x < y ? y : x) < t1) {
                t1 = x < y ? y : x;
            }
        }
        if (out || t0 > t1) {
            continue;
        }
        for (unsigned k = 0; k < 3; k++) {
            const double e = fabs(vb[k] - va[k]) * (t1 - t0);
            if (e > longest) {
                longest = e;
            }
        }
        const double piece = wide * 0.5 > 2.0 / FSC_GRID ? wide * 0.5 : 2.0 / FSC_GRID;
        const unsigned parts = longest / piece < 255.0 ? (unsigned)(longest / piece) + 1u : 256u;
        for (unsigned i = 0; i < parts && !fine; i++) {
            const double ta = t0 + (t1 - t0) * (double)i / (double)parts,
                         tb = t0 + (t1 - t0) * (double)(i + 1u) / (double)parts;
            uint32_t lo[3], hi[3];
            int in = 1;
            for (unsigned k = 0; k < 3; k++) {
                const double p = va[k] + (vb[k] - va[k]) * ta, q = va[k] + (vb[k] - va[k]) * tb;
                in &= fsc_span((p < q ? p : q) - reach[k], (p < q ? q : p) + reach[k], &lo[k], &hi[k]);
            }
            if (!in) {
                continue;
            }
            if (!fsc_mark(c, lo, hi, &marks) || marks > FSC_MARKS) {
                fine = 1; /* the boxes say nothing: row by row, from the start */
            }
        }
    }
    if (!grid) {
        if (c->shapes == 1u && c->shape[0].dd > 0 && c->shape[0].ends[1] < 1e300) {
            InterlockedIncrement64(&fsc_flats);
        }
        return;
    }
    if (fine) {
        /* Every capsule's draws are known by now (lo, hi; lo above hi: it does not reach the cell). */
        const uint64_t budget = 65536ull + (uint64_t)c->count * c->shapes / 16u;
        uint64_t rows = 0, marked = 0;
        memset(c->grid, 0, sizeof(c->grid));
        c->slab = 0;
        for (unsigned s = 0; s < c->shapes; s++) {
            const fsc_shape_t *const h = &c->shape[s];
            if (h->lo[0] > h->hi[0] || h->lo[1] > h->hi[1] || h->lo[2] > h->hi[2]) {
                continue;
            }
            const unsigned z0 = h->lo[0] >> shift, z1 = h->hi[0] >> shift, y0 = h->lo[1] >> shift,
                           y1 = h->hi[1] >> shift;
            const uint64_t own = (uint64_t)(z1 - z0 + 1u) * (y1 - y0 + 1u);
            if (rows + own <= budget) {
                rows += own;
                fsc_rows(c, h, &c->group[h->group], z0, z1, y0, y1);
                continue;
            }
            const unsigned x0 = h->lo[2] >> shift, x1 = h->hi[2] >> shift;
            const uint64_t row = (x1 >= 63u ? ~0ull : (1ull << (x1 + 1u)) - 1ull) & ~((1ull << x0) - 1ull);
            for (unsigned z = z0; z <= z1; z++) {
                c->slab |= 1ull << z;
                for (unsigned y = y0; y <= y1; y++) {
                    c->grid[z][y] |= row;
                }
            }
            InterlockedIncrement64(&fsc_fine_boxed);
        }
        for (unsigned z = 0; z < FSC_GRID; z++) {
            for (unsigned y = 0; y < FSC_GRID; y++) {
                marked += (uint64_t)__builtin_popcountll(c->grid[z][y]);
            }
        }
        if (marked == (uint64_t)FSC_GRID * FSC_GRID * FSC_GRID) {
            fsc_full(c, &fsc_full_whole);
            return;
        }
        c->fine = 1;
        InterlockedIncrement64(&fsc_fines);
        InterlockedExchangeAdd64(&fsc_fine_marked,
                                 (LONG64)(marked * 1000ull / ((uint64_t)FSC_GRID * FSC_GRID * FSC_GRID)));
    }
    c->gridded = 1;
    InterlockedIncrement64(&fsc_grids);
}
