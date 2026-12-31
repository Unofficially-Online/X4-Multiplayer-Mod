#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: SPLM, the spline flight models, and the FLIGHT capture. Included by
 * session/join/join_world.h only. */

/* ---- SPLM, SPLME, SPLMSEG: the spline flight control models (version 12) ---- */

/* A spline model's own bytes, its two deques of route entries with their splines, and its two embedded
 * splines. Pointers are not carried (join_splm_skip): the joiner keeps its own, and its own empty avoidance
 * cache, which it refreshes at its first step as the steering models do. The words the constructor leaves
 * unset, and a caller's argument kept for a later SetTarget, are not carried either. */
#define JOIN_SPLM_DEQUE0 0x70u
#define JOIN_SPLM_EMB0 0x158u
#define JOIN_SPLM_REQ_COUNT 0x448u
#define JOIN_SPLM_CS 0x50u
/* the C twin's only */
#define JOIN_SPLM_SKIPS 11u /* the facts table spline_flight_control_model.unset_ranges */
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs spline_skips */
static const struct {
    unsigned at, len;
} join_splm_skip[JOIN_SPLM_SKIPS] = {{0, 0x20},     {0x70, 0x50}, {0xf0, 0x20},  {0x158, 8},
                                     {0x168, 0x30}, {0x1a8, 8},   {0x1b8, 0x30}, {0x210, 8},
                                     {0x268, 8},    {0x418, 8},   {0x428, 0x28}};
/* in Rust: session/join/join_world/state.rs */
static unsigned char join_splm_segs[JOIN_FLIGHT_SEGMENTS * JOIN_FLIGHT_SEGMENT];
static uint64_t join_splm_pairs[JOIN_FLIGHT_PAIRS];
/* A deque: its count, and for each entry in order its block into out. 0: implausible; an empty one reads n
 * 0. */
static int join_splm_deque(const unsigned char *at, uintptr_t *out, uint32_t cap, uint32_t *n) {
    uint64_t d[5];
    *n = 0;
    if (!join_read(at, d, sizeof(d))) {
        return 0;
    }
    if (!d[4]) {
        return 1;
    }
    if (!d[1] || !d[2] || (d[2] & (d[2] - 1)) || d[4] >= d[2] || d[4] > cap) {
        return 0;
    }
    for (uint64_t i = 0; i < d[4]; i++) {
        uintptr_t block = 0;
        if (!join_read((void *)(d[1] + ((d[3] + i) & (d[2] - 1)) * 8u), &block, 8) || !block) {
            return 0;
        }
#ifdef JW_PLANT_SPLMDEQUE
        out[i] = block + 1u;
#else
        out[i] = block;
#endif
    }
    *n = (uint32_t)d[4];
    return 1;
}
/* A CompositeSpline<5> at cs (heap or embedded): its 0x50 bytes with vtable and vectors 0 into head, its
 * segments (BezierSpline vtables 0) and pairs into the scratch buffers. 0: not that class or more than the
 * record holds. */
static int join_splm_composite(const unsigned char *cs, unsigned char head[JOIN_SPLM_CS], uint64_t *nseg,
                               uint64_t *npair) {
    uintptr_t vtable = 0, seg[3], pair[3];
    uint64_t room = 0;
    if (!join_read(cs, head, JOIN_SPLM_CS)) {
        return 0;
    }
    memcpy(&vtable, head, 8);
    if (vtable != (uintptr_t)X4P(JOIN_FLIGHT_SPLINE_VT) ||
        !join_flight_vector(cs + 0x10, JOIN_FLIGHT_SEGMENT, seg, nseg, &room) ||
        !join_flight_vector(cs + 0x28, 8u, pair, npair, &room) || *nseg > JOIN_FLIGHT_SEGMENTS ||
        *npair > JOIN_FLIGHT_PAIRS) {
        return 0;
    }
    if ((*nseg && !join_read((void *)seg[0], join_splm_segs, (size_t)*nseg * JOIN_FLIGHT_SEGMENT)) ||
        (*npair && !join_read((void *)pair[0], join_splm_pairs, (size_t)*npair * 8u))) {
        return 0;
    }
    for (uint64_t k = 0; k < *nseg; k++) {
        uintptr_t bezier;
        memcpy(&bezier, join_splm_segs + k * JOIN_FLIGHT_SEGMENT + JOIN_FLIGHT_BEZIER_AT, 8);
        if (bezier != (uintptr_t)X4P(JOIN_FLIGHT_BEZIER_VT)) {
            return 0;
        }
        memset(join_splm_segs + k * JOIN_FLIGHT_SEGMENT + JOIN_FLIGHT_BEZIER_AT, 0, 8);
    }
    memset(head, 0, 8);
    memset(head + 0x10, 0, 0x30);
    return 1;
}
/* in Rust: session/join/join_world/state.rs */
static uint32_t join_splm_mcap, join_splm_ecap, join_splm_scap;
/* The scratch segments and pairs of one spline into SPLMSEG (part list*2 + kind, index element << 16 | k). */
static int join_splm_push(join_tables *t, uint64_t portable, unsigned list, uint32_t element, uint64_t nseg,
                          uint64_t npair) {
    for (uint64_t k = 0; k < nseg; k++) {
        join_spline_rec g;
        memset(&g, 0, sizeof(g));
        g.portable = portable;
        g.part = list * 2u;
        g.index = element << 16 | (uint32_t)k;
        memcpy(g.data, join_splm_segs + k * JOIN_FLIGHT_SEGMENT, JOIN_FLIGHT_SEGMENT);
        if (!JOIN_PUSH(t->splmseg, t->nsplmseg, join_splm_scap, g)) {
            return 0;
        }
    }
    for (uint64_t k = 0; k * JOIN_FLIGHT_PAIRS_PER < npair; k++) {
        join_spline_rec g;
        memset(&g, 0, sizeof(g));
        g.portable = portable;
#ifdef JW_PLANT_SPLMPAIR
        g.part = list * 2u;
#else
        g.part = list * 2u + 1u;
#endif
        g.index = element << 16 | (uint32_t)k;
        uint64_t used = npair - k * JOIN_FLIGHT_PAIRS_PER;
        if (used > JOIN_FLIGHT_PAIRS_PER) {
            used = JOIN_FLIGHT_PAIRS_PER;
        }
        memcpy(g.data, join_splm_pairs + k * JOIN_FLIGHT_PAIRS_PER, (size_t)used * 8u);
        if (!JOIN_PUSH(t->splmseg, t->nsplmseg, join_splm_scap, g)) {
            return 0;
        }
    }
    return 1;
}
/* A spline model into SPLM (and its entries and segments). What the record cannot hold is flagged UNCARRIED
 * (no entries, no segments), never refused; 0 only without memory (join_fault). */
static int join_capture_splm(join_tables *t, const unsigned char *model, uint64_t portable) {
    join_splm_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    const uint32_t e0 = t->nsplme, s0 = t->nsplmseg;
    uint64_t requests = 0;
    int ok = join_read(model, r.model, JOIN_SPLM_BYTES);
    for (unsigned k = 0; k < JOIN_SPLM_SKIPS; k++) {
        memset(r.model + join_splm_skip[k].at, 0, join_splm_skip[k].len);
    }
    if (ok && join_read(model + JOIN_SPLM_REQ_COUNT, &requests, 8) && requests) {
        r.flags |= JOIN_SPLM_REQUESTS;
#ifdef JW_PLANT_SPLMREQ
        r.requests = (uint32_t)requests;
#else
        r.requests = (uint32_t)(requests > 0xffffffffu ? 0xffffffffu : requests);
#endif
    }
    for (unsigned l = 0; l < 2 && ok; l++) { /* the embedded splines */
        unsigned char head[JOIN_SPLM_CS];
        uint64_t nseg = 0, npair = 0;
        ok = join_splm_composite(model + JOIN_SPLM_EMB0 + l * 0x50u, head, &nseg, &npair);
        if (ok) {
            r.segments[l] = (uint32_t)nseg;
            r.pairs[l] = (uint32_t)npair;
            if (!join_splm_push(t, portable, l, 0, nseg, npair)) {
                return join_note("memory");
            }
        }
    }
    for (unsigned l = 0; l < 2 && ok; l++) { /* the deques */
        uintptr_t blocks[JOIN_SPLM_ENTRIES];
        uint32_t n = 0;
        ok = join_splm_deque(model + JOIN_SPLM_DEQUE0 + l * 0x28u, blocks, JOIN_SPLM_ENTRIES, &n);
        for (uint32_t k = 0; k < n && ok; k++) {
            join_splme_rec e;
            memset(&e, 0, sizeof(e));
            uintptr_t cs = 0;
            uint64_t nseg = 0, npair = 0;
            e.portable = portable;
            e.list = l;
            e.index = k;
            ok = join_read((void *)blocks[k], e.entry, 0x50);
            if (!ok) {
                break;
            }
            memcpy(&cs, e.entry, 8);
            /* the spline pointer and the word the push leaves unset (+8: savers differ) */
            memset(e.entry, 0, 16);
            if (cs) {
                ok = join_splm_composite((const unsigned char *)cs, e.spline, &nseg, &npair);
                if (!ok) {
                    break;
                }
#ifdef JW_PLANT_SPLMENTRY
                e.flags = 0;
#else
                e.flags = JOIN_SPLME_SPLINE;
#endif
                e.segments = (uint32_t)nseg;
                e.pairs = (uint32_t)npair;
                if (!join_splm_push(t, portable, 2u + l, k, nseg, npair)) {
                    return join_note("memory");
                }
            }
            if (!JOIN_PUSH(t->splme, t->nsplme, join_splm_ecap, e)) {
                return join_note("memory");
            }
        }
        if (ok) {
            r.entries[l] = n;
        }
    }
    if (!ok) { /* a route this record cannot hold: the model's own bytes only */
        r.flags |= JOIN_SPLM_UNCARRIED;
        memset(r.entries, 0, sizeof(r.entries));
        memset(r.segments, 0, sizeof(r.segments));
        memset(r.pairs, 0, sizeof(r.pairs));
        t->nsplme = e0;
#ifdef JW_PLANT_SPLMROLL
        (void)s0;
#else
        t->nsplmseg = s0;
#endif
    }
    return JOIN_PUSH(t->splm, t->nsplm, join_splm_mcap, r) ? 1 : join_note("memory");
}
static int join_splme_cmp(const void *a, const void *b) {
    const join_splme_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->list != y->list) {
        return x->list < y->list ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
static int join_splm_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_splm_rec *)a)->portable, y = ((const join_splm_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_splmseg_cmp(const void *a, const void *b) {
    const join_spline_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->part != y->part) {
        return x->part < y->part ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}

/* ---- SPLM's shape check ---- */

/* in Rust: session/join/join_world/shapes_flight.rs */
/* SPLM by portable ID, known flags, nothing under an uncarried record; SPLME exactly entries[0] then
 * entries[1] entries per model; SPLMSEG exactly each spline's segments (part list*2) and ceil(pairs/20) pair
 * records (part list*2+1), in (part, index) order, the BezierSpline vtable 0 in each segment, a pair record's
 * unused tail 0. */
static int join_splm_shape(const join_splm_rec *m, uint32_t nm, const join_splme_rec *e, uint32_t ne,
                           const join_spline_rec *g, uint32_t ng) {
    uint32_t ei = 0, gi = 0;
    for (uint32_t i = 0; i < nm; i++) {
        const join_splm_rec *r = &m[i];
        if (!r->portable || (i && r->portable <= m[i - 1].portable) || (r->flags & ~3u) || r->reserved[0] ||
            r->reserved[1] || !(r->flags & JOIN_SPLM_REQUESTS) != !r->requests ||
            r->entries[0] > JOIN_SPLM_ENTRIES || r->entries[1] > JOIN_SPLM_ENTRIES) {
            return 0;
        }
        if ((r->flags & JOIN_SPLM_UNCARRIED) && (r->entries[0] || r->entries[1] || r->segments[0] ||
                                                 r->segments[1] || r->pairs[0] || r->pairs[1])) {
            return 0;
        }
        uint32_t seg[4][JOIN_SPLM_ENTRIES + 1], pair[4][JOIN_SPLM_ENTRIES + 1], count[4];
        count[0] = count[1] = 1;
        seg[0][0] = r->segments[0];
        pair[0][0] = r->pairs[0];
        seg[1][0] = r->segments[1];
        pair[1][0] = r->pairs[1];
        for (unsigned l = 0; l < 2; l++) {
            count[2 + l] = r->entries[l];
            for (uint32_t k = 0; k < r->entries[l]; k++, ei++) {
                if (ei >= ne) {
                    return 0;
                }
                const join_splme_rec *x = &e[ei];
                if (x->portable != r->portable || x->list != l || x->index != k || (x->flags & ~1u) ||
                    x->reserved || (!(x->flags & JOIN_SPLME_SPLINE) && (x->segments || x->pairs)) ||
                    x->segments > JOIN_FLIGHT_SEGMENTS || x->pairs > JOIN_FLIGHT_PAIRS) {
                    return 0;
                }
                for (unsigned b = 0; b < 8; b++) {
                    if (x->entry[b]) {
                        return 0;
                    }
                }
                seg[2 + l][k] = x->segments;
                pair[2 + l][k] = x->pairs;
            }
        }
        for (unsigned l = 0; l < 4; l++) {
            for (unsigned kind = 0; kind < 2; kind++) {
                for (uint32_t el = 0; el < count[l]; el++) {
                    const uint32_t want =
                            kind ? (pair[l][el] + JOIN_FLIGHT_PAIRS_PER - 1) / JOIN_FLIGHT_PAIRS_PER
                                 : seg[l][el];
                    for (uint32_t k = 0; k < want; k++, gi++) {
                        if (gi >= ng) {
                            return 0;
                        }
                        const join_spline_rec *x = &g[gi];
                        if (x->portable != r->portable || x->part != l * 2u + kind ||
                            x->index != (el << 16 | k)) {
                            return 0;
                        }
                        if (!kind) {
                            for (unsigned b = JOIN_FLIGHT_BEZIER_AT; b < JOIN_FLIGHT_BEZIER_AT + 8; b++) {
                                if (x->data[b]) {
                                    return 0;
                                }
                            }
                        } else {
                            uint32_t used = pair[l][el] - k * JOIN_FLIGHT_PAIRS_PER;
                            if (used > JOIN_FLIGHT_PAIRS_PER) {
                                used = JOIN_FLIGHT_PAIRS_PER;
                            }
                            for (unsigned b = used * 8u; b < JOIN_FLIGHT_SEGMENT; b++) {
                                if (x->data[b]) {
                                    return 0;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    return ei == ne && gi == ng;
}

/* ---- FLIGHT: a navigation controller's flight model and its Agent ---- */

#define JOIN_HWF_WORDS X4_HIGHWAY_FLIGHT_CONTROL_MODEL_WORDS
#define JOIN_HWF_LEADER \
    (X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_LEADER - X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET)
#define JOIN_HWF_UNWRITTEN \
    (X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_UNWRITTEN - X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET)
/* A highway model's words, the ship it follows by its portable ID and the byte X4 never writes as 0; 0, and
 * nothing in state, when that ship has no such ID. */
static int join_highway_words(const unsigned char *model, unsigned char state[JOIN_FLIGHT_STATE]) {
    unsigned char words[JOIN_HWF_WORDS];
    uint64_t leader = 0;
    unsigned klass;
    if (!join_read(model + X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET, words, sizeof(words))) {
        return 0;
    }
    memcpy(&leader, words + JOIN_HWF_LEADER, 8);
    if (leader && !(leader = join_key(leader, &klass))) {
        return 0;
    }
    memcpy(words + JOIN_HWF_LEADER, &leader, 8);
    words[JOIN_HWF_UNWRITTEN] = 0; /* X4 never writes it: each PC has what lay there before */
    memcpy(state, words, sizeof(words));
    return 1;
}

/* One navigation controller's FLIGHT record and the records that pair with it: AGENT, AGTT, PARAM, ROUTE and
 * SOLVER, then by model STEER, OMGS or SPLM, and for the linear model its spline. 0: a fault (join_note). */
static int join_capture_flight(join_tables *t, const unsigned char *controller, uint64_t runtime,
                               uint64_t portable, uint32_t *fcap, uint32_t *scap, uint32_t *acap,
                               uint32_t *rcap, uint32_t *pcap, uint32_t *stcap, uint32_t *stpcap,
                               uint32_t *socap) {
    unsigned char *agent = NULL, *model = NULL, *owner = NULL;
    uintptr_t vtable = 0, spline = 0, seg[3], pair[3];
    uint64_t word = 0, nseg = 0, npair = 0, room = 0;
    if (!join_read(controller + 0x40, &agent, 8) || !agent ||
        !join_read(agent + JOIN_AGENT_MODEL, &model, 8)) {
        return join_note("flight,id=%llx,check=agent", (unsigned long long)portable);
    }
    if (!model) {
        /* A pilot slot ship's Agent has no flight model: its records go with a NOMODEL FLIGHT record. */
        uintptr_t cvt = 0;
        if (!join_read(controller, &cvt, 8) || pslot_canonical_vtable(cvt) != (uintptr_t)X4P(PSLOT_VTABLE)) {
            return 1;
        }
        join_agent_rec a;
        memset(&a, 0, sizeof(a));
        a.portable = portable;
        if (!join_agent_read(agent, &a)) {
            return join_note("agent,id=%llx", (unsigned long long)portable);
        }
        if (!JOIN_PUSH(t->agent, t->nagent, *acap, a) || !join_agtt_push(t, agent, portable)) {
            return join_note("memory");
        }
        if (!join_capture_param(t, agent, portable, pcap)) {
            return 0;
        }
        if (!join_capture_route(t, agent, portable, 0, 0, rcap)) {
            return 0;
        }
        if (!join_capture_solver(t, agent, runtime, portable, JOIN_FLIGHT_NOMODEL, socap)) {
            return 0;
        }
        join_flight_rec r;
        memset(&r, 0, sizeof(r));
        r.portable = portable;
#ifdef JW_PLANT_FLIGHTNONE
        r.kind = 0;
#else
        r.kind = JOIN_FLIGHT_NOMODEL;
#endif
        r.flags = JOIN_FLIGHT_OTHER;
        return JOIN_PUSH(t->flight, t->nflight, *fcap, r) ? 1 : join_note("memory");
    }
    if (!join_read(model, &vtable, 8) || vtable < (uintptr_t)image ||
        vtable >= (uintptr_t)X4P(JOIN_FLIGHT_IMAGE)) {
        return join_note("flight,id=%llx,check=vtable", (unsigned long long)portable);
    }
    { /* version 6: the Agent's step inputs, one record per FLIGHT record */
        join_agent_rec a;
        memset(&a, 0, sizeof(a));
        a.portable = portable;
        if (!join_agent_read(agent, &a)) {
            return join_note("agent,id=%llx", (unsigned long long)portable);
        }
        if (!JOIN_PUSH(t->agent, t->nagent, *acap, a) || !join_agtt_push(t, agent, portable)) {
            return join_note("memory"); /* AGTT with it */
        }
        if (!join_capture_param(t, agent, portable, pcap)) {
            return 0; /* version 8: its flight parameter slots, one record per AGENT record */
        }
    }
    { /* version 7: its waypoint entries, the IDs around them and the linear model's SetState word */
        const int linear = vtable == (uintptr_t)X4P(JOIN_FLIGHT_LINEAR);
        uint64_t w = 0;
        if (linear && !join_read(model + JOIN_FLIGHT_WORD_AT, &w, 8)) {
            return join_note("flight,id=%llx,check=word", (unsigned long long)portable);
        }
        if (!join_capture_route(t, agent, portable, linear, w, rcap)) {
            return 0;
        }
    }
    if (!join_capture_solver(t, agent, runtime, portable, (uint32_t)(X4R(vtable)), socap)) {
        return 0; /* version 10 */
    }
    join_flight_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    r.kind = (uint32_t)(X4R(vtable));
    if (r.kind != JOIN_FLIGHT_LINEAR) {
        const int highway = r.kind == X4_RVA_HIGHWAY_FLIGHT_CONTROL_MODEL_VTABLE;
        r.flags = highway && join_highway_words(model, r.state) ? 0 : JOIN_FLIGHT_OTHER;
        if (r.kind == JOIN_STEER_VTABLE && !join_capture_steer(t, agent, model, portable, stcap, stpcap)) {
            return 0; /* version 9 */
        }
        if (r.kind == JOIN_STEER_VTABLE && !join_capture_omgs(t, agent, portable, &join_omgs_cap)) {
            return 0; /* version 13 */
        }
        if (r.kind == JOIN_SPLINE_VTABLE && !join_capture_splm(t, model, portable)) {
            return 0; /* version 12 */
        }
        return JOIN_PUSH(t->flight, t->nflight, *fcap, r) ? 1 : join_note("memory");
    }
    if (!join_read(model + JOIN_FLIGHT_OWNER, &owner, 8) || owner != agent ||
        !join_flight_state_read(model, r.state) || !join_read(model + JOIN_FLIGHT_WORD_AT, &word, 8) ||
        !join_read(model + JOIN_FLIGHT_SPLINE, &spline, 8) ||
        spline != (uintptr_t)X4P(JOIN_FLIGHT_SPLINE_VT) ||
        !join_flight_vector(model + JOIN_FLIGHT_SEGMENTS_AT, JOIN_FLIGHT_SEGMENT, seg, &nseg, &room) ||
        !join_flight_vector(model + JOIN_FLIGHT_PAIRS_AT, 8u, pair, &npair, &room)) {
        return join_note("flight,id=%llx,check=linear", (unsigned long long)portable);
    }
    if (word) {
#ifdef JW_PLANT_FLIGHTWORD
        r.flags |= 0;
#else
        r.flags |= JOIN_FLIGHT_WORD;
#endif
    }
    if (nseg > JOIN_FLIGHT_SEGMENTS || npair > JOIN_FLIGHT_PAIRS) {
        r.flags |= JOIN_FLIGHT_UNCARRIED;
    }
    if (!(r.flags & JOIN_FLIGHT_UNCARRIED)) {
        if ((nseg && !join_read((void *)seg[0], join_flight_segments, (size_t)nseg * JOIN_FLIGHT_SEGMENT)) ||
            (npair && !join_read((void *)pair[0], join_flight_pairs, (size_t)npair * 8u))) {
            return join_note("flight,id=%llx,check=spline", (unsigned long long)portable);
        }
        for (uint64_t k = 0; k < nseg; k++) {
            uintptr_t bezier;
            memcpy(&bezier, join_flight_segments + k * JOIN_FLIGHT_SEGMENT + JOIN_FLIGHT_BEZIER_AT, 8);
            if (bezier != (uintptr_t)X4P(JOIN_FLIGHT_BEZIER_VT)) {
                r.flags |= JOIN_FLIGHT_UNCARRIED;
            }
        }
    }
    if (r.flags & JOIN_FLIGHT_UNCARRIED) {
        nseg = npair = 0;
    }
    r.segments = (uint32_t)nseg;
    r.pairs = (uint32_t)npair;
    if (!JOIN_PUSH(t->flight, t->nflight, *fcap, r)) {
        return join_note("memory");
    }
    /* the T+1 probe's list; diagnostic: without memory fewer are listed (t1's first count) */
    (void)join_t1_add(runtime, r.state);
    for (uint32_t k = 0; k < r.segments; k++) {
        join_spline_rec g;
        memset(&g, 0, sizeof(g));
        g.portable = portable;
        g.part = 0;
        g.index = k;
        memcpy(g.data, join_flight_segments + (size_t)k * JOIN_FLIGHT_SEGMENT, JOIN_FLIGHT_SEGMENT);
#ifdef JW_PLANT_FLIGHTBEZ
        (void)g.data;
#else
        memset(g.data + JOIN_FLIGHT_BEZIER_AT, 0, 8);
#endif
        if (!JOIN_PUSH(t->spline, t->nspline, *scap, g)) {
            return join_note("memory");
        }
    }
    for (uint32_t k = 0; k * JOIN_FLIGHT_PAIRS_PER < r.pairs; k++) {
        join_spline_rec g;
        memset(&g, 0, sizeof(g));
        g.portable = portable;
#ifdef JW_PLANT_FLIGHTPAIR
        g.part = 0;
#else
        g.part = 1;
#endif
        g.index = k;
        uint32_t used = r.pairs - k * JOIN_FLIGHT_PAIRS_PER;
        if (used > JOIN_FLIGHT_PAIRS_PER) {
            used = JOIN_FLIGHT_PAIRS_PER;
        }
        memcpy(g.data, join_flight_pairs + (size_t)k * JOIN_FLIGHT_PAIRS_PER * 8u, used * 8u);
        if (!JOIN_PUSH(t->spline, t->nspline, *scap, g)) {
            return join_note("memory");
        }
    }
    return 1;
}
static int join_flight_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_flight_rec *)a)->portable, y = ((const join_flight_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_spline_cmp(const void *a, const void *b) {
    const join_spline_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->part != y->part) {
        return x->part < y->part ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
#endif
