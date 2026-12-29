/* Field scan, part: the scan, the hand-back and the density entry. */

/* ---- The scan and the hand-back ---- */

/* Certainly outside every capsule: by the grid for many capsules; for a few, the draws' intervals first, then
 * the flat ends (a point before or past them is outside whatever its distance), then the distance to the
 * capsule's axis. */
static inline int fsc_outside(const fsc_ctx_t *c, uint32_t u1, uint32_t u2, uint32_t u3) {
    if (c->gridded) {
        return !((c->grid[u1 >> (32u - FSC_GRID_BITS)][u2 >> (32u - FSC_GRID_BITS)] >>
                  (u3 >> (32u - FSC_GRID_BITS))) &
                 1u);
    }
    for (unsigned s = 0; s < c->shapes; s++) {
        const fsc_shape_t *const h = &c->shape[s];
        const fsc_group_t *const g = &c->group[h->group];
        if (u1 < h->lo[0] || u1 > h->hi[0] || u2 < h->lo[1] || u2 > h->hi[1] || u3 < h->lo[2] ||
            u3 > h->hi[2]) {
            continue;
        }
        const double t =
                h->along[0] + (double)u1 * h->along[1] + (double)u2 * h->along[2] + (double)u3 * h->along[3];
        if (t < h->ends[0] || t > h->ends[1]) {
            continue;
        }
        const double f1 = (double)u1 * (1.0 / 2147483648.0), f2 = (double)u2 * (1.0 / 2147483648.0),
                     f3 = (double)u3 * (1.0 / 2147483648.0);
        double v[3], vd = 0, vv = 0;
        for (unsigned i = 0; i < 3; i++) {
            v[i] = g->base[i] + f1 * g->col[0][i] + f2 * g->col[1][i] + f3 * g->col[2][i] - h->a[i];
            vd += v[i] * h->d[i];
            vv += v[i] * v[i];
        }
        /* The nearest point of the segment a..b: at t = v.d / d.d held to 0..1. */
        double dist2 = vv;
        if (h->dd > 0 && vd > 0) {
            dist2 = vd >= h->dd ? vv - 2.0 * vd + h->dd : vv - vd * vd / h->dd;
        }
        if (!(dist2 > h->r2)) {
            return 0; /* in reach of this capsule, or not a number */
        }
    }
    return 1;
}
/* fsc_scan for a fill of one shape: two draws and the flat ends tell most candidates apart, the third draw
 * is made only for the rest. A ring as flat as Saturn's (195,000 km wide, 2 km thick) that lies aslant in its
 * cells has 178 million candidates of which one in a thousand is in it. */
static uint32_t fsc_scan_flat(const fsc_ctx_t *c, uint32_t k, uint32_t count, uint64_t *state) {
    const fsc_shape_t *const h = &c->shape[0];
    const uint32_t lo = c->lo0[0], hi = c->hi0[0];
    /* What draw 3 can still add, either way, and a hair for the sums' own rounding. */
    const double last = h->along[3] * 4294967296.0, hair = 1e-9 * h->dd,
                 low = h->ends[0] - (last > 0 ? last : 0) - hair,
                 high = h->ends[1] - (last < 0 ? last : 0) + hair;
    uint64_t s = *state;
    uint32_t j = k + 1u;
    for (; j < count; j++) {
        const uint64_t next = fsc_step(s), l1 = fsc_step(next);
        const uint32_t u1 = (uint32_t)l1;
        if (u1 >= lo && u1 <= hi) {
            const uint64_t l2 = fsc_step(l1);
            const double t = h->along[0] + (double)u1 * h->along[1] + (double)(uint32_t)l2 * h->along[2];
            if (!(t < low || t > high) && !fsc_outside(c, u1, (uint32_t)l2, (uint32_t)fsc_step(l2))) {
                break;
            }
        }
        s = next;
    }
    *state = s;
    return j;
}
/* From candidate k with chain state *state: the first later candidate that is not certainly outside (or
 * count). On return *state is the chain state of the candidate before it, as X4's loop holds it there. */
static uint32_t fsc_scan(const fsc_ctx_t *c, uint32_t k, uint32_t count, uint64_t *state) {
    uint64_t s = *state;
    uint32_t j = k + 1u;
    if (c->gridded) {
        const unsigned shift = 32u - FSC_GRID_BITS;
        for (; j < count; j++) {
            const uint64_t next = fsc_step(s), l1 = fsc_step(next);
            const unsigned z = (uint32_t)l1 >> shift;
            if ((c->slab >> z) & 1u) {
                const uint64_t l2 = fsc_step(l1), l3 = fsc_step(l2);
                if ((c->grid[z][(uint32_t)l2 >> shift] >> ((uint32_t)l3 >> shift)) & 1u) {
                    break;
                }
            }
            s = next;
        }
        *state = s;
        return j;
    }
    if (c->shapes == 1u) {
        return fsc_scan_flat(c, k, count, state);
    }
    for (; j < count; j++) {
        const uint64_t next = fsc_step(s), l1 = fsc_step(next);
        const uint32_t u1 = (uint32_t)l1;
        unsigned reach = 0;
        for (unsigned i = 0; i < c->shapes; i++) {
            reach |= (unsigned)(u1 >= c->lo0[i]) & (unsigned)(u1 <= c->hi0[i]);
        }
        if (reach) {
            const uint64_t l2 = fsc_step(l1), l3 = fsc_step(l2);
            if (!fsc_outside(c, u1, (uint32_t)l2, (uint32_t)l3)) {
                break;
            }
        }
        s = next;
    }
    *state = s;
    return j;
}
/* This thread's context (a slot taken at its first fill and kept: no lock in the loop). NULL: more threads
 * fill than there are slots, and this one's fills run as X4 runs them. */
static fsc_ctx_t *fsc_mine(void) {
    const LONG thread = (LONG)GetCurrentThreadId();
    for (unsigned i = 0; i < FSC_CTXS; i++) {
        if (fsc_ctxs[i].owner == thread) {
            return &fsc_ctxs[i];
        }
    }
    for (unsigned i = 0; i < FSC_CTXS; i++) {
        if (!fsc_ctxs[i].owner && !InterlockedCompareExchange(&fsc_ctxs[i].owner, thread, 0)) {
            return &fsc_ctxs[i];
        }
    }
    return NULL;
}
/* n bytes (a multiple of 4) equal, by words: the fill's key at every candidate. */
static inline int fsc_same(const unsigned char *a, const unsigned char *b, unsigned n) {
    uint64_t differ = 0;
    unsigned i = 0;
    for (; i + 8u <= n; i += 8u) {
        uint64_t x, y;
        memcpy(&x, a + i, 8);
        memcpy(&y, b + i, 8);
        differ |= x ^ y;
    }
    if (i < n) {
        uint32_t x, y;
        memcpy(&x, a + i, 4);
        memcpy(&y, b + i, 4);
        differ |= x ^ y;
    }
    return !differ;
}
static void fsc_candidate(fsc_ctx_t *c, const unsigned char *region, const unsigned char *field,
                          const float *point, unsigned char *body, float density) {
    uint32_t k, count;
    uint64_t s, copy, local;
    memcpy(&k, body + FSC_F_COUNTER, 4);
    memcpy(&count, body + FSC_F_COUNT, 4);
    memcpy(&s, body + FSC_F_CHAIN, 8);
    memcpy(&copy, body + FSC_F_COPY, 8);
    memcpy(&local, body + FSC_F_LOCAL, 8);
    /* The candidate's own state is the chain state after its three draws, the copy is the chain state, the
     * index is below the count, the field is one of this region: anything else is not the loop this was
     * written for. */
    const uint64_t l1 = fsc_step(s), l2 = fsc_step(l1), l3 = fsc_step(l2);
    if (k >= count || copy != s || local != l3 || !field ||
        *(const unsigned char *const *)(field + 0x10) != region) {
        fsc_fail(FSC_FAULT_FRAME, &fsc_bad_frame, k, count);
        return;
    }
    const int same = c->have && c->body == body && c->region == region && c->field == field &&
                     c->count == count && fsc_same(c->frame, body + FSC_F_ROWS, sizeof(c->frame)) &&
                     fsc_same(c->origin, body + FSC_F_ORIGIN, sizeof(c->origin)) &&
                     fsc_same(c->ext_z, body + FSC_F_EXT_Z, sizeof(c->ext_z));
    if (same && k > c->counter) {
        /* X4's index and chain against the gate's own run of the chain from the candidate last seen (or
         * handed back). Without the arrival's exclusion every candidate comes here, so the index is the next
         * one. */
        if (!c->prefilter && k != c->counter + 1u) {
            fsc_fail(FSC_FAULT_COUNTER, &fsc_bad_counter, k, count);
            return;
        }
        uint64_t e = c->state;
        for (uint32_t i = c->counter; i < k; i++) {
            e = fsc_step(e);
        }
        if (e != s) {
            fsc_fail(FSC_FAULT_CHAIN, &fsc_bad_chain, k, count);
            return;
        }
    } else {
        c->body = body;
        c->region = region;
        c->field = field;
        c->count = count;
        memcpy(c->frame, body + FSC_F_ROWS, sizeof(c->frame));
        memcpy(c->origin, body + FSC_F_ORIGIN, sizeof(c->origin));
        memcpy(c->ext_z, body + FSC_F_EXT_Z, sizeof(c->ext_z));
        c->have = 1;
        fsc_build(c, body, region, field, point);
    }
    c->counter = k;
    c->state = s;
    if (!c->usable) {
        return;
    }
    const int rejected = !(fabsf(density) >=
                           0.0001f); /* 0xee9320: comiss |density|, 0.0001; jb next (a NaN goes on too) */
    const int skipping = fsc_mode == FSC_SKIP && c->audited >= FSC_AUDIT;
    if (c->anchored) {
        const int passed = c->predicted && k < c->stop,
                  at_stop = c->predicted &&
                            k == c->stop; /* a candidate the last scan went over; the one it stopped at */
        if (c->predicted && !passed) {
            /* What a hand-back at that scan's end leaves X4 with, against where X4 is: the chain from the
             * handed state, and (without the arrival's exclusion) this very candidate as the next one. */
            uint64_t e = c->stop_state;
            for (uint32_t i = c->stop - 1u; i < k; i++) {
                e = fsc_step(e);
            }
            if (e != s) {
                fsc_fail(FSC_FAULT_CHAIN, &fsc_bad_chain, k, count);
                return;
            }
            if (!c->prefilter && k != c->stop) {
                fsc_fail(FSC_FAULT_COUNTER, &fsc_bad_counter, k, count);
                return;
            }
            c->predicted = 0;
        }
        if (passed && !rejected) {
            fsc_fail(FSC_FAULT_VERDICT, &fsc_bad_verdict, k, count);
            return;
        }
        if (!skipping) {
            const uint32_t u[3] = {(uint32_t)l1, (uint32_t)l2, (uint32_t)l3};
            double moved[3] = {0, 0, 0}, worst = 0;
            /* The position the gate derives for this candidate against X4's. */
            for (unsigned i = 0; i < 3; i++) {
                const double f = (double)u[i] * (1.0 / 2147483648.0) - c->f0[i];
                for (unsigned x = 0; x < 3; x++) {
                    moved[x] += f * c->step[i][x];
                }
            }
            for (unsigned x = 0; x < 3; x++) {
                const double e = fabs(c->point0[x] + moved[x] - (double)point[x]);
                if (!(e <= worst)) {
                    worst = e;
                }
            }
            if (!(worst <= c->worst)) { /* the largest so far, in millionths of the margin */
                c->worst = worst;
                const uint64_t ppm = worst == worst && worst < c->eps * 1000.0
                                             ? (uint64_t)(worst / c->eps * 1000000.0)
                                             : 1000000000ull;
                if (ppm > c->position_ppm) {
                    c->position_ppm = ppm;
                }
                if (!(worst <= c->eps)) {
                    fsc_fail(FSC_FAULT_POSITION, &fsc_bad_position, k, count);
                    return;
                }
            }
            const int outside = fsc_outside(c, u[0], u[1], u[2]);
            if ((outside && !rejected) || (passed && !outside) || (at_stop && outside)) {
                fsc_fail(FSC_FAULT_VERDICT, &fsc_bad_verdict, k, count);
                return;
            }
            ++c->checked;
            c->would_skip += (unsigned)outside;
            if (c->gridded) {
                ++c->grid_checked;
                c->grid_would_skip += (unsigned)outside;
            }
            if (c->gridded && c->fine) {
                ++c->fine_checked;
                c->fine_would_skip += (unsigned)outside;
            }
            ++c->audited;
        }
    }
    if (!rejected) {
        return; /* X4 goes on with this candidate itself */
    }
    ++c->rejected;
    if (!c->anchored) {
        fsc_anchor(c, point, s);
        if (!c->usable) {
            return;
        }
    } /* a capsule over the whole cell: X4 alone from here */
    if (!c->predicted) {
        uint64_t state = s;
        c->stop = fsc_scan(c, k, count, &state);
        c->stop_state = state;
        c->predicted = 1;
        ++c->scans;
    }
    if (skipping && c->stop - 1u > k) {
        /* The loop's index and chain state as X4 holds them at candidate stop - 1: its tail goes on to
         * candidate stop. */
        const uint32_t last = c->stop - 1u;
        const uint64_t state = c->stop_state, own = fsc_step(fsc_step(fsc_step(state))), n = last - k;
        memcpy(body + FSC_F_COUNTER, &last, 4);
        memcpy(body + FSC_F_CHAIN, &state, 8);
        memcpy(body + FSC_F_COPY, &state, 8);
        memcpy(body + FSC_F_LOCAL, &own, 8);
        c->counter = last;
        c->state = state;
        c->skipped += n;
        ++c->handed;
        if (n > c->longest) {
            c->longest = n;
        }
    }
}
/* The stub of the call at 0xee92ff (sp: the stub's rsp, the return address on top; field: the loop's r13, the
 * field whose region and offset X4 has just read through it at 0xee92d7: the frame has no slot that still
 * holds it, X4 uses [rbp-0x20] for other values after loading r13 from it): X4's answer for its candidate,
 * then the candidates after it. */
static float fsc_density(void *region, float *point, unsigned char *sp, const unsigned char *field) {
    const fsc_native_fn native =
            fsc_native_test ? fsc_native_test : (fsc_native_fn)(void *)(X4P(RCF_REGION_DENSITY));
    const float density = native(region, point);
    if (fsc_mode == FSC_OFF || fsc_fault || !region || !point || !sp || !field) {
        return density;
    }
    fsc_ctx_t *const c = fsc_mine();
    if (!c) {
        InterlockedIncrement64(&fsc_contended);
        return density;
    }
    unsigned char *const body = sp + 8;
    uint32_t count, k;
    memcpy(&count, body + FSC_F_COUNT, 4);
    memcpy(&k, body + FSC_F_COUNTER, 4);
    ++c->calls;
    if (count < FSC_MIN) {
        ++c->small;
        return density;
    }
    /* A fill the scan has nothing for (no boundary of ours, another class): its further candidates cost a
     * compare. */
    if (c->have && !c->usable && c->body == body && c->count == count && k > c->counter) {
        c->counter = k;
        ++c->idle;
        ++c->idle_by[c->why];
        c->idle_out[c->why] += !(fabsf(density) >= 0.0001f);
        return density;
    }
    fsc_candidate(c, region, field, point, body, density);
    return density;
}
