#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the VIEWP and VIEWF captures, VIEWK's shape check, the EVQ census, the GRAV capture and
 * its shape check. Included by session/join/join_world.h only. */

/* ---- VIEWP, VIEWF: the views' settled poses and flags ---- */

static int join_viewp_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_viewp_rec *)a)->portable, y = ((const join_viewp_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* The settled published pose of every component whose cached parent is a zone: both views hold the same
 * one. */
static void join_capture_viewp(join_tables *t) {
    const uint32_t cur = join_view_index();
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *object = join_object(t->ids[i].runtime), *parent = NULL, *p0 = NULL, *p1 = NULL;
        uintptr_t pvt = 0;
        join_viewp_rec r;
        if (!object || !t->ids[i].portable ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u, &parent, 8) || !parent ||
            !join_read(parent, &pvt, 8) || pvt != (uintptr_t)X4P(JOIN_ZONE_VTABLE) ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u + JOIN_VIEW_POSE, &p0, 8) ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)(cur ^ 1u) * 0x80u + JOIN_VIEW_POSE, &p1, 8) ||
            !p0 || !p1) {
            continue;
        }
        unsigned char b1[0x40];
        if (!join_read(p0, r.pose, 0x40) || !join_read(p1, b1, 0x40) || memcmp(r.pose, b1, 0x40)) {
            continue; /* settled only */
        }
#ifdef JW_PLANT_VIEWPPOSE
        r.pose[0] ^= 1u;
#endif
        r.portable = t->ids[i].portable;
        if (!JOIN_PUSH(t->viewp, t->nviewp, cap, r)) {
            return;
        }
    }
    if (t->nviewp > 1) {
        qsort(t->viewp, t->nviewp, sizeof(*t->viewp), join_viewp_cmp);
    }
}

/* ---- VIEWM: the views' published motion ---- */

/* VIEWM (native_gate_join_viewm, default on; session/join/join/records.h join_viewm_rec). The saver: every
 * component with a portable ID whose two view blocks hold a motion (+0x50..+0x6f) that is not all zero, the
 * current view's first. The joiner at its admission (after VIEWP): each record's motion into its views (the
 * current one first), and zeros into the motion of its own components the session left without a record (only
 * when the package has VIEWM). The poses stay GRAVP's and VIEWP's. Row JOIN_VIEWM on records written equal
 * zeroed missing. */
#define JOIN_VIEWM_AT 0x50u
#define JOIN_VIEWM_BYTES 0x20u
static int join_viewm_on = 1;
static uint64_t join_viewm_written, join_viewm_equal, join_viewm_zeroed, join_viewm_missing;
static int join_viewm_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_viewm_rec *)a)->portable, y = ((const join_viewm_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* An object's motion block of view v (the block its view slot's pose pointer names); NULL without one. */
static unsigned char *join_viewm_block(unsigned char *object, uint32_t v) {
    unsigned char *pose = NULL;
    if (!object || !join_read(object + JOIN_VIEW_SLOTS + (size_t)v * 0x80u + JOIN_VIEW_POSE, &pose, 8)) {
        return NULL;
    }
    return pose ? pose + JOIN_VIEWM_AT : NULL;
}
static void join_capture_viewm(join_tables *t) {
    if (!join_viewm_on) {
        return;
    }
    const uint32_t cur = join_view_index();
    uint32_t cap = 0;
    static const unsigned char zero[JOIN_VIEWM_BYTES];
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *object = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        join_viewm_rec r;
        int any = 0;
        if (!object) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        for (uint32_t rel = 0; rel < 2u; rel++) {
            unsigned char *m = join_viewm_block(object, cur ^ rel);
            if (m && join_read(m, r.motion[rel], JOIN_VIEWM_BYTES) &&
                memcmp(r.motion[rel], zero, JOIN_VIEWM_BYTES)) {
                any = 1;
            } else if (!m) {
                memset(r.motion[rel], 0, JOIN_VIEWM_BYTES);
            }
        }
        if (!any) {
            continue;
        }
        r.portable = t->ids[i].portable;
        if (!JOIN_PUSH(t->viewm, t->nviewm, cap, r)) {
            return;
        }
    }
    if (t->nviewm > 1) {
        qsort(t->viewm, t->nviewm, sizeof(*t->viewm), join_viewm_cmp);
    }
}
static const join_viewm_rec *join_viewm_find(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->nviewm;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (s->viewm[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < s->nviewm && s->viewm[lo].portable == portable ? &s->viewm[lo] : NULL;
}
static void join_viewm_put(unsigned char *m, const unsigned char *want) {
    unsigned char own[JOIN_VIEWM_BYTES];
    if (!m || !join_read(m, own, sizeof(own))) {
        ++join_viewm_missing;
        return;
    }
    if (!memcmp(own, want, sizeof(own))) {
        ++join_viewm_equal;
        return;
    }
    if (join_poke((uintptr_t)m, want, JOIN_VIEWM_BYTES)) {
        ++join_viewm_written;
    } else {
        ++join_viewm_missing;
    }
}
static void join_admit_viewm(const join_tables *s, const join_tables *mine) {
    join_viewm_written = join_viewm_equal = join_viewm_zeroed = join_viewm_missing = 0;
    if (join_viewm_on && s->nviewm) {
        const uint32_t cur = join_view_index();
        static const unsigned char zero[JOIN_VIEWM_BYTES];
        for (uint32_t i = 0; i < s->nviewm; i++) {
            unsigned char *object = join_object(join_runtime_of(mine, s->viewm[i].portable));
            if (!object) {
                ++join_viewm_missing;
                continue;
            }
            for (uint32_t rel = 0; rel < 2u; rel++) {
                join_viewm_put(join_viewm_block(object, cur ^ rel), s->viewm[i].motion[rel]);
            }
        }
        for (uint32_t i = 0; i < mine->nids; i++) { /* the session's zero motion where it has no record */
            if (!mine->ids[i].portable || join_viewm_find(s, mine->ids[i].portable)) {
                continue;
            }
            unsigned char *object = join_object(mine->ids[i].runtime);
            for (uint32_t v = 0; object && v < 2u; v++) {
                unsigned char *m = join_viewm_block(object, v), own[JOIN_VIEWM_BYTES];
                if (m && join_read(m, own, sizeof(own)) && memcmp(own, zero, sizeof(own)) &&
                    join_poke((uintptr_t)m, zero, JOIN_VIEWM_BYTES)) {
                    ++join_viewm_zeroed;
                }
            }
        }
    }
    char row[256];
    const int n =
            snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_VIEWM on=%d records=%u written=%llu equal=%llu zeroed=%llu "
                     "missing=%llu\r\n",
                     join_viewm_on, s->nviewm, (unsigned long long)join_viewm_written,
                     (unsigned long long)join_viewm_equal, (unsigned long long)join_viewm_zeroed,
                     (unsigned long long)join_viewm_missing);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* Every component's view flags and published attention in both views, marked in flight where the views
 * differ. */
static void join_capture_viewf(join_tables *t) {
    const uint32_t cur = join_view_index();
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *object = join_object(t->ids[i].runtime);
        join_viewf_rec r;
        memset(&r, 0, sizeof(r));
        if (!object || !t->ids[i].portable ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u + JOIN_VIEW_FLAGS, &r.flags[0], 4) ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)(cur ^ 1u) * 0x80u + JOIN_VIEW_FLAGS, &r.flags[1],
                       4) ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u + JOIN_VIEW_ATTENTION, &r.attention[0],
                       4) ||
            !join_read(object + JOIN_VIEW_SLOTS + (size_t)(cur ^ 1u) * 0x80u + JOIN_VIEW_ATTENTION,
                       &r.attention[1], 4)) {
            continue;
        }
        r.portable = t->ids[i].portable;
        { /* in flight: the two views differ (flags, attention or the published pose) */
            unsigned char *p0 = NULL, *p1 = NULL, b0[0x40], b1[0x40];
            int differ = r.flags[0] != r.flags[1] || r.attention[0] != r.attention[1];
            if (!differ &&
                join_read(object + JOIN_VIEW_SLOTS + (size_t)cur * 0x80u + JOIN_VIEW_POSE, &p0, 8) &&
                join_read(object + JOIN_VIEW_SLOTS + (size_t)(cur ^ 1u) * 0x80u + JOIN_VIEW_POSE, &p1, 8)) {
                differ = !p0 != !p1 ||
                         (p0 && p1 &&
                          (!join_read(p0, b0, 0x40) || !join_read(p1, b1, 0x40) || memcmp(b0, b1, 0x40)));
            }
            if (differ) {
#ifdef JW_PLANT_VIEWFFLAG
                r.attention[0] |= JOIN_VIEWF_INFLIGHT;
#else
                r.attention[1] |= JOIN_VIEWF_INFLIGHT;
#endif
            }
        }
        if (!JOIN_PUSH(t->viewf, t->nviewf, cap, r)) {
            return;
        }
    }
    if (t->nviewf > 1) {
        qsort(t->viewf, t->nviewf, sizeof(*t->viewf), join_viewf_cmp);
    }
}

/* ---- VIEWK's shape check ---- */

/* in Rust: session/join/join_world/shapes_census.rs */
/* By (component, view) each once, view 0 or 1, known flags, UNREAD without children; VIEWKC exactly each
 * record's children in order, a child 0 exactly under UNMAPPED. */
static int join_viewk_shape(const join_viewk_rec *k, uint32_t nk, const join_viewkc_rec *c, uint32_t nc) {
    uint32_t j = 0;
    for (uint32_t i = 0; i < nk; i++) {
        const join_viewk_rec *r = &k[i];
        int zero = 0;
        if (!r->portable || r->rel > 1u || (r->flags & ~3u) || r->count > JOIN_VIEWK_CHILDREN ||
            ((r->flags & JOIN_VIEWK_UNREAD) && r->count) ||
            (i && (k[i - 1].portable > r->portable ||
                   (k[i - 1].portable == r->portable && k[i - 1].rel >= r->rel)))) {
            return 0;
        }
        for (uint32_t x = 0; x < r->count; x++, j++) {
            if (j >= nc || c[j].portable != r->portable || c[j].rel != r->rel || c[j].index != x) {
                return 0;
            }
            if (!c[j].child) {
                zero = 1;
            }
        }
        if (zero != !!(r->flags & JOIN_VIEWK_UNMAPPED)) {
            return 0;
        }
    }
    return j == nc;
}

/* ---- The EVQ census and the GRAV capture ---- */

/* The pending events at the saver's capture: the census for the JOIN status row. */
static void join_capture_evq_census(double now) {
    join_evq_census(now, &join_cap.evq_sources, &join_cap.evq_events, &join_cap.evq_due, &join_cap.evq_fault,
                    join_cap.evq_top, sizeof(join_cap.evq_top));
#ifdef JW_PLANT_EVQCAP
    ++join_cap.evq_due;
#endif
}
/* The Gravidar's units and their contacts, the active sources, the field sectors' factor-pass deadlines and
 * the cursor; then GRAVN, GRAVP and GRAVQ. */
static void join_capture_grav(join_tables *t) {
    unsigned char *w = join_grav_worker();
    uint32_t scap = 0;
    join_grav_cap_units = join_grav_ccap = 0;
    join_cap.grav_unmapped = join_cap.grav_fault = join_cap.grav_passive = join_cap.grav_dead = 0;
    free(join_gravp_objects);
    join_gravp_objects = NULL;
    join_gravp_nobjects = join_gravp_ocap = 0;
    if (!w) {
        ++join_cap.grav_fault;
        return;
    }
    for (unsigned b = 0; b < JOIN_GRAV_BUCKETS; b++) {
        int ok;
        join_grav_lock(w + 0x88 + b * 0x28, 1);
        ok = join_grav_tree(t, w + 0x2890 + b * 0x40);
        join_grav_lock(w + 0x88 + b * 0x28, 0);
        if (!ok) {
            ++join_cap.grav_fault;
            break;
        }
    }
    for (unsigned kind = 0; kind < 2; kind++) { /* the active sources: components */
        uintptr_t begin = 0;
        uint64_t n = 0;
        if (!join_grav_vector(w + 0x48 + kind * 0x18, &begin, &n)) {
            ++join_cap.grav_fault;
            continue;
        }
        for (uint64_t i = 0; i < n; i++) {
            unsigned char *component = NULL;
            uint64_t runtime = 0;
            unsigned klass;
            join_gravs_rec r;
            memset(&r, 0, sizeof(r));
            r.kind = kind;
            r.index = (uint32_t)i;
            if (join_read((void *)(begin + (uintptr_t)i * 8u), &component, 8) && component &&
                join_read(component + 8, &runtime, 8) && runtime) {
                r.portable = join_key(runtime, &klass);
            }
            if (!r.portable) {
#ifdef JW_PLANT_GRAVSOURCE
                r.flags = 0;
#else
                r.flags = JOIN_GRAVS_UNMAPPED;
#endif
            }
            if (!JOIN_PUSH(t->gravs, t->ngravs, scap, r)) {
                ++join_cap.grav_fault;
                return;
            }
        }
    }
    { /* the field sectors' factor-pass deadlines */
        uintptr_t v[2];
        uint32_t index = 0;
        if (!join_read(w + 0x68b8, v, sizeof(v)) || v[1] < v[0] || ((v[1] - v[0]) & 31u) ||
            (v[1] - v[0]) / 32u > 65536u) {
            ++join_cap.grav_fault;
            goto sorted;
        }
        for (uintptr_t p = v[0]; p < v[1]; p += 32, ++index) {
            unsigned char *sector = NULL, field = 0;
            uintptr_t vtable = 0;
            uint64_t runtime = 0;
            unsigned klass;
            join_gravs_rec r;
            memset(&r, 0, sizeof(r));
            if (!join_read((void *)p, &sector, 8) || !sector || !join_read(sector, &vtable, 8) ||
                vtable != (uintptr_t)X4P(JOIN_GRAV_SECTOR_VT)) {
                continue;
            }
            if (!join_read(sector + 0x442, &field, 1) || !field) {
                continue;
            }
            if (!join_read(sector + 0x448, &r.value, 8) || !join_read(sector + 8, &runtime, 8)) {
                ++join_cap.grav_fault;
                continue;
            }
#ifdef JW_PLANT_GRAVDUE
            r.value ^= 1u;
#endif
            r.kind = JOIN_GRAVS_SECTOR;
            r.index = index;
            r.portable = runtime ? join_key(runtime, &klass) : 0;
            if (!r.portable) {
                r.flags |= JOIN_GRAVS_UNMAPPED;
                r.value = 0;
            }
            if (join_gdl_seen(runtime)) {
#ifdef JW_PLANT_GRAVSEEN
                r.flags |= 0;
#else
                r.flags |= JOIN_GRAVS_SEEN;
#endif
            }
            if (!JOIN_PUSH(t->gravs, t->ngravs, scap, r)) {
                ++join_cap.grav_fault;
                goto sorted;
            }
        }
    }
sorted:
    /* the cursor the next frame expects (ai_sched_frame) */
    if (ai_sched_armed && ai_sched_admitted && ai_sched_count) {
        join_gravs_rec r;
        memset(&r, 0, sizeof(r));
        r.kind = JOIN_GRAVS_CURSOR;
#ifdef JW_PLANT_GRAVCURSOR
        r.index = 0;
#else
        r.index = (uint32_t)ai_sched_count;
#endif
        r.value = ai_sched_pending ? ai_sched_advance(ai_sched_cursor, ai_sched_count) : ai_sched_cursor;
        if (!JOIN_PUSH(t->gravs, t->ngravs, scap, r)) {
            ++join_cap.grav_fault;
        }
        /* and the sectors of its round: the joiner's load may list one more */
        for (uint32_t i = 0; ai_sched_orders && i + ai_sched_left < ai_sched_order_count; i++) {
            memset(&r, 0, sizeof(r));
            r.kind = JOIN_GRAVS_LISTED;
            r.index = i;
            r.portable = ai_sched_keys[ai_sched_perm[i]];
#ifdef JW_PLANT_GRAVLISTED
            r.portable += !i;
#endif
            if (!JOIN_PUSH(t->gravs, t->ngravs, scap, r)) {
                ++join_cap.grav_fault;
                break;
            }
        }
    }
    if (t->ngrav) {
        qsort(t->grav, t->ngrav, sizeof(*t->grav), join_grav_cmp);
    }
    if (t->ngravc) {
        qsort(t->gravc, t->ngravc, sizeof(*t->gravc), join_gravc_cmp);
    }
    { /* one unit per owner: two units with one owner are both dropped with their contacts (counted) */
        uint32_t k = 0, kc = 0, i = 0;
        while (i < t->ngrav) {
            uint32_t j = i + 1;
            while (j < t->ngrav && t->grav[j].portable == t->grav[i].portable) {
                ++j;
            }
            if (j - i == 1) {
                t->grav[k++] = t->grav[i];
            } else {
#ifdef JW_PLANT_GRAVDUP
                ++join_cap.grav_fault;
#else
                join_cap.grav_fault += j - i;
#endif
            }
            i = j;
        }
        if (k != t->ngrav) {
            /* keep the contacts of kept units (both arrays sorted by portable) */
            for (uint32_t c = 0; c < t->ngravc; c++) {
                const join_grav_rec key = {.portable = t->gravc[c].portable};
                if (bsearch(&key, t->grav, k, sizeof(*t->grav), join_grav_cmp)) {
#ifdef JW_PLANT_GRAVCONTACT
                    (void)c;
#else
                    t->gravc[kc++] = t->gravc[c];
#endif
                }
            }
            t->ngrav = k;
            t->ngravc = kc;
        }
    }
    join_capture_gravn(t, w); /* version 12 */
    join_capture_gravp(t);
    join_capture_gravq(t, w);
}

/* ---- GRAV's shape check ---- */

/* in Rust: session/join/join_world/shapes_census.rs */
/* GRAV by portable ID, kinds and flags known, a passive or uncarried unit without contacts; GRAVC exactly
 * each unit's counted contacts in (list, index) order, a contact 0 only with its flag; GRAVS by kind then
 * index (sources counted from 0), known flags, SEEN and a value only on sectors, portable 0 only with its
 * flag. */
static int join_grav_shape(const join_grav_rec *g, uint32_t ng, const join_gravc_rec *c, uint32_t nc,
                           const join_gravs_rec *s, uint32_t ns) {
    uint32_t at = 0;
    for (uint32_t i = 0; i < ng; i++) {
        const join_grav_rec *r = &g[i];
        const int active = r->kind == JOIN_GRAV_ACTIVE_VT;
        if (!r->portable || (i && r->portable <= g[i - 1].portable) ||
            (!active && r->kind != JOIN_GRAV_PASSIVE_VT) || (r->flags & ~3u) ||
            !!(r->flags & JOIN_GRAV_ACTIVE) != active) {
            return 0;
        }
        for (unsigned l = 0; l < JOIN_GRAV_LISTS; l++) {
            if ((!active || (r->flags & JOIN_GRAV_UNCARRIED)) && r->count[l]) {
                return 0;
            }
            for (uint32_t k = 0; k < r->count[l]; k++, at++) {
                if (at >= nc) {
                    return 0;
                }
                const join_gravc_rec *x = &c[at];
                if (x->portable != r->portable || x->list != l || x->index != k || (x->flags & ~3u) ||
                    x->flags == 3u || x->reserved || !x->contact != !!(x->flags & JOIN_GRAVC_UNMAPPED)) {
                    return 0;
                }
            }
        }
    }
    if (at != nc) {
        return 0;
    }
    for (uint32_t i = 0; i < ns; i++) {
        const join_gravs_rec *r = &s[i];
        if (r->kind == JOIN_GRAVS_LISTED) { /* behind the cursor, counted from 0, in the order of their keys */
            const join_gravs_rec *b = i ? r - 1 : NULL;
            if (!b || b->kind < JOIN_GRAVS_CURSOR || !r->portable || r->value || r->flags || r->reserved ||
                r->index != (b->kind == JOIN_GRAVS_LISTED ? b->index + 1u : 0u) ||
                (r->index && r->portable < b->portable)) {
                return 0;
            }
            continue;
        }
        if (r->kind == JOIN_GRAVS_CURSOR) { /* once, last but for its round's sectors, portable 0, no flags, a
                                             * cursor inside the list */
            if (r->portable || r->flags || r->reserved || !r->index || r->value >= r->index ||
                (i + 1 != ns && r[1].kind != JOIN_GRAVS_LISTED)) {
                return 0;
            }
            if (i && s[i - 1].kind >= JOIN_GRAVS_CURSOR) {
                return 0;
            }
            continue;
        }
        if (r->kind > JOIN_GRAVS_SECTOR || (r->flags & ~3u) || r->reserved ||
            !r->portable != !!(r->flags & JOIN_GRAVS_UNMAPPED) ||
            ((r->flags & JOIN_GRAVS_SEEN) && r->kind != JOIN_GRAVS_SECTOR) ||
            ((r->kind != JOIN_GRAVS_SECTOR || !r->portable) && r->value)) {
            return 0;
        }
        if (i && (r->kind < s[i - 1].kind || (r->kind == s[i - 1].kind && r->index <= s[i - 1].index))) {
            return 0;
        }
        if (r->kind != JOIN_GRAVS_SECTOR &&
            r->index != (i && s[i - 1].kind == r->kind ? s[i - 1].index + 1u : 0u)) {
            return 0;
        }
    }
    return 1;
}
#endif
