#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the admission of version 12: SPLM; and EVQT. Included by session/join/join_world.h
 * only. */

/* ---- Version 12: SPLM ---- */

/* SPLM, SPLME and SPLMSEG into the joiner's spline models (boot phase 3: no pass runs). The model must be the
 * session's kind with its deques empty, as the load left them. Its carried bytes are written, and each
 * embedded spline takes the session's segments (this process's BezierSpline vtable) and pairs. Each deque is
 * rebuilt as the engine's push builds it, every entry's spline from the engine's allocator with vectors of
 * capacity = count. */

/* in Rust: session/join/join_world/admit/steering_splines.rs */
/* Zeroed memory from X4's allocator; NULL: none. */
static unsigned char *join_splm_alloc(size_t bytes) {
    unsigned char *p = join_flight_alloc(bytes);
    if (p) {
        memset(p, 0, bytes);
    }
    return p;
}
/* One spline's records (parts list*2 and list*2+1; element) into the scratch buffers, with this process's
 * BezierSpline vtable. */
static void join_splm_gather(const join_spline_rec *g, uint32_t ng, unsigned list, uint32_t element,
                             uint32_t nseg, uint32_t npair) {
    uint32_t k = 0;
    for (uint32_t i = 0; i < ng; i++) {
        const join_spline_rec *x = &g[i];
        if (x->index >> 16 != element) {
            continue;
        }
        if (x->part == list * 2u && k < nseg) {
            uintptr_t bezier = (uintptr_t)X4P(JOIN_FLIGHT_BEZIER_VT);
            memcpy(join_splm_segs + (size_t)(x->index & 0xffffu) * JOIN_FLIGHT_SEGMENT, x->data,
                   JOIN_FLIGHT_SEGMENT);
            memcpy(join_splm_segs + (size_t)(x->index & 0xffffu) * JOIN_FLIGHT_SEGMENT +
                           JOIN_FLIGHT_BEZIER_AT,
                   &bezier, 8);
            ++k;
        } else if (x->part == list * 2u + 1u) {
            uint32_t at = (x->index & 0xffffu) * JOIN_FLIGHT_PAIRS_PER, used = npair > at ? npair - at : 0;
            if (used > JOIN_FLIGHT_PAIRS_PER) {
                used = JOIN_FLIGHT_PAIRS_PER;
            }
            memcpy(join_splm_pairs + at, x->data, (size_t)used * 8u);
        }
    }
}
/* A heap CompositeSpline<5> for one entry: the session's head, this process's vtable, its vectors from the
 * allocator. NULL: no memory. */
static unsigned char *join_splm_build(const join_splme_rec *e, const join_spline_rec *g, uint32_t ng) {
    unsigned char *cs = join_splm_alloc(JOIN_SPLM_CS), *segs = NULL, *pairs = NULL;
    if (!cs) {
        return NULL;
    }
    join_splm_gather(g, ng, 2u + e->list, e->index, e->segments, e->pairs);
    if (e->segments && !(segs = join_splm_alloc((size_t)e->segments * JOIN_FLIGHT_SEGMENT))) {
        return NULL;
    }
    if (e->pairs && !(pairs = join_splm_alloc((size_t)e->pairs * 8u))) {
        return NULL;
    }
    memcpy(cs, e->spline, JOIN_SPLM_CS);
    uintptr_t v = (uintptr_t)X4P(JOIN_FLIGHT_SPLINE_VT);
    memcpy(cs, &v, 8);
    if (segs) {
        memcpy(segs, join_splm_segs, (size_t)e->segments * JOIN_FLIGHT_SEGMENT);
        uintptr_t s3[3] = {(uintptr_t)segs, (uintptr_t)segs + (uintptr_t)e->segments * JOIN_FLIGHT_SEGMENT,
                           (uintptr_t)segs + (uintptr_t)e->segments * JOIN_FLIGHT_SEGMENT};
        memcpy(cs + 0x10, s3, 24);
    }
    if (pairs) {
        memcpy(pairs, join_splm_pairs, (size_t)e->pairs * 8u);
        uintptr_t p3[3] = {(uintptr_t)pairs, (uintptr_t)pairs + (uintptr_t)e->pairs * 8u,
                           (uintptr_t)pairs + (uintptr_t)e->pairs * 8u};
        memcpy(cs + 0x28, p3, 24);
    }
    return cs;
}
/* SPLM into the joiner's spline models: the carried bytes, the embedded splines, the deques rebuilt. */
static int join_admit_splm(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    uint32_t ei = 0, gi = 0;
    for (uint32_t i = 0; i < s->nsplm; i++) {
        const join_splm_rec *r = &s->splm[i];
        const uint32_t e0 = ei, g0 = gi;
        while (ei < s->nsplme && s->splme[ei].portable == r->portable) {
            ++ei;
        }
        while (gi < s->nsplmseg && s->splmseg[gi].portable == r->portable) {
            ++gi;
        }
        const join_splme_rec *e = s->splme + e0;
        const join_spline_rec *g = s->splmseg + g0;
        const uint32_t ng = gi - g0;
        if (r->flags & (JOIN_SPLM_UNCARRIED | JOIN_SPLM_REQUESTS)) {
            ++join_rx.splm_other;
#ifdef JW_PLANT_SSREQUEST
            ++join_rx.splm_other;
#endif
            join_world_row(&rows, "splm side=session id=%016llx why=%s requests=%u",
                           (unsigned long long)r->portable,
                           (r->flags & JOIN_SPLM_UNCARRIED) ? "uncarried" : "requests", r->requests);
            if (r->flags & JOIN_SPLM_UNCARRIED) {
                continue;
            }
        }
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *agent = object ? join_nav_agent(object) : NULL,
                      *model = NULL;
        uintptr_t vtable = 0;
        if (!object) {
            ++join_rx.splm_missing;
            join_world_row(&rows, "splm side=session id=%016llx why=missing",
                           (unsigned long long)r->portable);
            continue;
        }
        if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model ||
            !join_read(model, &vtable, 8) ||
            vtable != (uintptr_t)X4P(JOIN_SPLINE_VTABLE)) {
            ++join_rx.splm_kind;
            join_world_row(&rows, "splm side=joiner id=%016llx why=kind kind=%llx",
                           (unsigned long long)r->portable,
                           (unsigned long long)(vtable >= (uintptr_t)image ? X4R(vtable) : 0));
            continue;
        }
        uint32_t own[2] = {0, 0};
        uintptr_t blocks[JOIN_SPLM_ENTRIES];
        if (!join_splm_deque(model + JOIN_SPLM_DEQUE0, blocks, JOIN_SPLM_ENTRIES, &own[0]) ||
            !join_splm_deque(model + JOIN_SPLM_DEQUE0 + 0x28, blocks, JOIN_SPLM_ENTRIES, &own[1]) || own[0] ||
            own[1]) {
            ++join_rx.splm_shape;
            join_world_row(&rows, "splm side=joiner id=%016llx why=route entries=%u/%u",
                           (unsigned long long)r->portable, own[0], own[1]);
            continue;
        }
        int changed = 0, bad = 0;
        { /* the carried bytes: every run between the skipped ranges (sorted by offset) */
            unsigned at = 0;
            for (unsigned k = 0; k <= JOIN_SPLM_SKIPS; k++) {
                const unsigned end = k < JOIN_SPLM_SKIPS ? join_splm_skip[k].at : JOIN_SPLM_BYTES;
                if (end > at && join_poke((uintptr_t)model + at, r->model + at, end - at)) {
                    changed = 1;
                }
                if (k < JOIN_SPLM_SKIPS) {
                    at = join_splm_skip[k].at + join_splm_skip[k].len;
                }
            }
        }
        for (unsigned l = 0; l < 2 && !bad; l++) { /* the embedded splines */
            int allocated = 0;
            unsigned char *cs = model + JOIN_SPLM_EMB0 + l * 0x50u;
            join_splm_gather(g, ng, l, 0, r->segments[l], r->pairs[l]);
            int put = join_flight_put(cs + 0x10, JOIN_FLIGHT_SEGMENT, join_splm_segs, r->segments[l],
                                      &allocated, &changed);
            if (put > 0) {
                put = join_flight_put(cs + 0x28, 8u, (const unsigned char *)join_splm_pairs, r->pairs[l],
                                      &allocated, &changed);
            }
            if (put <= 0) {
                if (put < 0) {
                    ++join_rx.splm_alloc;
                } else {
                    ++join_rx.splm_shape;
                }
                join_world_row(&rows, "splm side=joiner id=%016llx why=%s spline=%u",
                               (unsigned long long)r->portable, put < 0 ? "alloc" : "spline", l);
                bad = 1;
            }
        }
        for (unsigned l = 0; l < 2 && !bad; l++) { /* the deques */
            const uint32_t n = r->entries[l];
            if (!n) {
                continue;
            }
            unsigned char *deque = model + JOIN_SPLM_DEQUE0 + l * 0x28u;
            uint64_t d[5];
            if (!join_read(deque, d, sizeof(d))) {
                bad = 1;
                ++join_rx.splm_shape;
                break;
            }
            uint64_t size = d[2];
            unsigned char *map = (unsigned char *)(uintptr_t)d[1];
            if (!map || size <= n || (size & (size - 1))) {
                size = 8;
                while (size <= n) {
                    size *= 2;
                }
                if (!(map = join_splm_alloc((size_t)size * 8u))) {
                    bad = 1;
                    ++join_rx.splm_alloc;
                    break;
                }
            }
            for (uint32_t k = 0; k < n && !bad; k++) {
                const join_splme_rec *x = NULL;
                for (uint32_t q = 0; q < ei - e0; q++) {
                    if (e[q].list == l && e[q].index == k) {
                        x = &e[q];
                        break;
                    }
                }
                unsigned char *block = NULL, *cs = NULL;
                if (!x || !join_read(map + (size_t)k * 8u, &block, 8)) {
                    bad = 1;
                    ++join_rx.splm_shape;
                    break;
                }
                if (!block && !(block = join_splm_alloc(0x50))) {
                    bad = 1;
                    ++join_rx.splm_alloc;
                    break;
                }
                if ((x->flags & JOIN_SPLME_SPLINE) && !(cs = join_splm_build(x, g, ng))) {
                    bad = 1;
                    ++join_rx.splm_alloc;
                    break;
                }
                unsigned char entry[0x50];
                memcpy(entry, x->entry, 0x50);
                memcpy(entry, &cs, 8);
                (void)join_poke((uintptr_t)block, entry, 0x50);
                (void)join_poke((uintptr_t)map + (uintptr_t)k * 8u, &block, 8);
                ++join_rx.splm_entries;
#ifdef JW_PLANT_SSENTRY
                ++join_rx.splm_entries;
#endif
            }
            if (bad) {
                break;
            }
            uint64_t head[4] = {(uint64_t)(uintptr_t)map, size, 0, n};
            (void)join_poke((uintptr_t)deque + 8, head, sizeof(head));
            changed = 1;
        }
        if (bad) {
            join_world_row(&rows, "splm side=joiner id=%016llx why=rebuild", (unsigned long long)r->portable);
            continue;
        }
        ++join_rx.splm_applied;
        if (changed) {
            ++join_rx.splm_fixed;
#ifdef JW_PLANT_SSSPLINE
            ++join_rx.splm_fixed;
#endif
        }
        join_t1x_add(runtime, r->portable); /* the T+1 rows: the state word +0x218 of both sides */
    }
    return 1;
}

/* ---- EVQT on the joiner ---- */

/* in Rust: session/join/join_world/admit/steering_splines.rs */
/* The joiner's object a record names, NULL for none (a runtime ID keyed here is another object). */
static unsigned char *join_evqt_object(const join_tables *mine, const join_evqt_rec *r) {
    unsigned klass;
    if (r->flags & JOIN_EVQT_UNMAPPED) {
        return NULL;
    }
    if (!(r->flags & JOIN_EVQT_RUNTIME)) {
        return join_object(join_runtime_of(mine, r->portable));
    }
    return join_key(r->portable, &klass) ? NULL : join_object(r->portable);
}
/* The runtime ID of the turret a TurretDeactivatedEvent of this ship is about, 0 when the joiner has none: the
 * PAYLOAD record of the event's time and place whose turret hangs under the ship (the turrets of two ships can
 * fold in at the same time and place). */
static uint64_t join_evqt_turret(const join_tables *s, const join_tables *mine, const join_evqt_rec *r,
                                 const unsigned char *ship) {
    for (uint32_t i = 0; i < s->nevqt; i++) {
        const join_evqt_rec *p = &s->evqt[i];
        if (!(p->flags & JOIN_EVQT_PAYLOAD) || p->cls != r->cls || p->time != r->time ||
            p->index != r->index) {
            continue;
        }
        unsigned char *turret = join_evqt_object(mine, p), *up = turret;
        uint64_t runtime = 0;
        for (uint32_t k = 0; k < 16u && up && up != ship; k++) {
            unsigned char *parent = NULL;
            up = join_read(up + JOIN_KEEP_LIVE_PARENT, &parent, 8) ? parent : NULL;
        }
        if (turret && turret != ship && up == ship && join_read(turret + 8, &runtime, 8) && runtime) {
            return runtime;
        }
    }
    return 0;
}

/* EVQT (main thread, no frame running): every source of the joiner's with events of a rebuilt class loses
 * them through the engine's removal per type, and the session's are posted at their times in the session's
 * order. */
static void join_admit_evqt(const join_tables *s, const join_tables *mine) {
    enum {
        PAIRS = 65536
    };
    static uintptr_t src[PAIRS];
    static uint32_t type[PAIRS];
    uint32_t np = 0;
    uint64_t count = 0;
    unsigned char *node = NULL;
    if (join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) && count &&
        join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        for (uint64_t i = 0; i < count && i < 200000u && node && np < PAIRS;
             i++, node = join_evq_next(node)) {
            unsigned char *so = NULL, *q = NULL, *e = NULL;
            uint64_t n = 0;
            if (!join_read(node + 0x28, &so, 8) || !so || !join_read(so + 0x20, &q, 8) || !q ||
                !join_read(q + 0x28, &n, 8) || !join_read(q + 0x20, &e, 8)) {
                continue;
            }
            for (uint32_t k = 0; k < n && k < 4096u && e && np < PAIRS; k++, e = join_evq_next(e)) {
                unsigned char *ev = NULL;
                uintptr_t v = 0;
                if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8)) {
                    break;
                }
                const uint32_t cls = v >= (uintptr_t)image && X4R(v) < JOIN_FLIGHT_IMAGE ? (uint32_t)(X4R(v))
                                                                                         : 0u,
                               id = join_evqt_type(cls);
                if (!join_evqt_is_rebuilt(cls) || !id) {
                    continue;
                }
                if (cls == JOIN_EVQT_KILLCHECK && !join_evqt_source_is_object(so)) {
                    continue; /* a resource area's: kept as loaded */
                }
                uint32_t j = 0;
                while (j < np && !(src[j] == (uintptr_t)so && type[j] == id)) {
                    ++j;
                }
                if (j == np) {
                    src[np] = (uintptr_t)so;
                    type[np] = id;
                    ++np;
                }
            }
        }
    }
    for (uint32_t j = 0; j < np; j++) {
        join_evqt_remove((void *)src[j], (int)type[j], -1.0);
        ++join_rx.evqt_removed;
#ifdef JW_PLANT_SSREMOVE
        ++join_rx.evqt_removed;
#endif
    }
    for (uint32_t i = 0; i < s->nevqt; i++) {
        const join_evqt_rec *r = &s->evqt[i];
        if (r->flags & JOIN_EVQT_PAYLOAD) {
            continue; /* an NPC (the boot hold reads it, join_npc_event_session) or a turret (join_evqt_turret) */
        }
        if (!join_evqt_is_rebuilt(r->cls) || !r->type) {
            ++join_rx.evqt_other;
            continue;
        }
        unsigned char *object = join_evqt_object(mine, r);
        const int folded = r->cls == JOIN_TURRET_OFF_EVENT;
        const uint64_t turret = object && folded ? join_evqt_turret(s, mine, r, object) : 0;
        if (!object || (folded && !turret)) {
            ++join_rx.evqt_missing;
            continue;
        }
        /* removed above when the joiner had any; when it had none, nothing of the type waits there */
        uint64_t *ev = (uint64_t *)join_flight_alloc(folded ? 0x20 : 0x18);
        if (!ev) {
            ++join_rx.evqt_alloc;
            continue;
        }
        ev[0] = (uintptr_t)X4P(r->cls);
        ev[1] = 0;
        ev[2] = 0;
        if (folded) {
            ev[3] = turret;
        }
        double time;
        memcpy(&time, &r->time, 8);
        join_evqt_post(object, ev, time, 0);
        ++join_rx.evqt_posted;
#ifdef JW_PLANT_SSPOST
        ++join_rx.evqt_posted;
#endif
    }
}
#endif
