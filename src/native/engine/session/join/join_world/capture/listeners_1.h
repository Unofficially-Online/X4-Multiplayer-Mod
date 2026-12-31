#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: CONN, WARP and LSTN: the NPCs' connections, pending warps, the order of script listeners.
 * Included by session/join/join_world.h only. */

/* ---- CONN: the NPCs' connections ---- */

/* A pilot walks to its post unless its connection to the ship's control post is connected. The joiner's load
 * creates both connections with the session's IDs but leaves a waiting ship's pairs unconnected, so such
 * ships launched late. The capture takes every NPC's connection that has a partner, and each partner's own
 * partner, by owner and ID. With native_gate_join_conn (a join default) the admission sets a joiner
 * connection's partner where it is null and the record's partner resolves. Counted in the JOIN status row
 * (conn=). */
#define JOIN_CONN_VTABLE 0x2bab2e0u /* U::Connection */
#define JOIN_CONN_NPC_VTABLE 0x2b38a48u /* U::NPC */
#define JOIN_CONN_CONTAINER 0xc0u
#define JOIN_CONN_BUCKET 0x18u
#define JOIN_CONN_BUCKETS 64u
#define JOIN_CONN_LIST_MAX 4096u
#define JOIN_CONN_NODE 0x10u /* the node's embedded connection */
#define JOIN_CONN_ID 0x08u
#define JOIN_CONN_PEER 0x10u
#define JOIN_CONN_OWNER 0x18u
#define JOIN_CONN_TEMPLATE 0x20u /* the record with its name */
/* in Rust: session/join/join_world/state.rs */
static int join_conn_on;
static uint64_t join_conn_written, join_conn_equal, join_conn_missing, join_conn_conflict, join_conn_left;
/* in Rust: session/join/join_world/connections_warps.rs */
static int join_conn_is(const unsigned char *c) {
    uintptr_t vt = 0;
    return c && join_read(c, &vt, 8) && vt == (uintptr_t)X4P(JOIN_CONN_VTABLE);
}
static int join_conn_npc(const unsigned char *o) {
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) && vt == (uintptr_t)X4P(JOIN_CONN_NPC_VTABLE);
}
/* Each U::Connection of a component with its place, the bucket above bit 32, then the number in the ring from
 * 1 on; visit returns 0 to stop. The count, or -1 on a broken container. */
static long join_conn_walk_places(const unsigned char *component,
                                  int (*visit)(unsigned char *, uint64_t, void *), void *ctx) {
    unsigned char *c = NULL, *b = NULL, *e = NULL;
    long seen = 0;
    if (!component || !join_read(component + JOIN_CONN_CONTAINER, &c, 8)) {
        return -1;
    }
    if (!c) {
        return 0;
    }
    if (!join_read(c, &b, 8) || !join_read(c + 8, &e, 8) || !b || e < b ||
        (size_t)(e - b) % JOIN_CONN_BUCKET || (size_t)(e - b) / JOIN_CONN_BUCKET > JOIN_CONN_BUCKETS) {
        return -1;
    }
    for (unsigned char *k = b; k < e; k += JOIN_CONN_BUCKET) {
        unsigned char *head = NULL, *node = NULL;
        uint64_t size = 0, n = 0;
        if (!join_read(k, &head, 8) || !join_read(k + 8, &size, 8) || size > JOIN_CONN_LIST_MAX) {
            return -1;
        }
        if (!size) {
            continue;
        }
        if (!head || !join_read(head, &node, 8)) {
            return -1;
        }
        while (node && node != head) {
            unsigned char *conn = node + JOIN_CONN_NODE;
            if (++n > size || !join_conn_is(conn)) {
                return -1;
            }
            ++seen;
            if (!visit(conn, (uint64_t)((size_t)(k - b) / JOIN_CONN_BUCKET) << 32 | n, ctx)) {
                return seen;
            }
            if (!join_read(node, &node, 8)) {
                return -1;
            }
        }
        if (node != head || n != size) {
            return -1;
        }
    }
    return seen;
}
typedef struct {
    int (*visit)(unsigned char *, void *);
    void *ctx;
} join_conn_plain_ctx;
static int join_conn_plain_visit(unsigned char *conn, uint64_t place, void *p) {
    const join_conn_plain_ctx *c = (const join_conn_plain_ctx *)p;
    (void)place;
    return !c->visit || c->visit(conn, c->ctx);
}
/* Each U::Connection of a component; visit returns 0 to stop. The count, or -1 on a broken container. */
static long join_conn_walk(const unsigned char *component, int (*visit)(unsigned char *, void *), void *ctx) {
    join_conn_plain_ctx c = {visit, ctx};
    return join_conn_walk_places(component, join_conn_plain_visit, &c);
}
/* The name hash of the record X4 made a connection of (0x997210 sets it); 0 without one, or when its name is not
 * 1..95 bytes of [a-z0-9_]. */
static uint64_t join_conn_made_of(const unsigned char *conn) {
    unsigned char *record = NULL, *data = NULL;
    uint64_t length = 0, capacity = 0;
    char name[96];
    if (!join_read(conn + JOIN_CONN_TEMPLATE, &record, 8) || !record) {
        return 0;
    }
    data = record + X4_OFF_CONNECTION_NAME;
    if (!join_read(data + X4_OFF_STD_STRING_SIZE, &length, 8) || !length || length >= sizeof(name) ||
        !join_read(data + X4_OFF_STD_STRING_CAPACITY, &capacity, 8) || capacity < length ||
        (capacity >= 16 && (!join_read(data, &data, 8) || !data)) || !join_read(data, name, (size_t)length)) {
        return 0;
    }
    name[length] = 0;
    for (uint64_t i = 0; i < length; i++) {
        const char c = name[i];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_')) {
            return 0;
        }
    }
    return created_text_hash(name);
}
/* A connection's name by its place. No ID has the top bit. What X4 made it of is in it, too: when a save has one
 * tie less than the ring had, the next one is not taken for it. */
#define JOIN_CONN_BY_PLACE (1ull << 63)
static uint64_t join_conn_place_name(const unsigned char *conn, uint64_t place) {
    const uint64_t made_of = join_conn_made_of(conn);
    return JOIN_CONN_BY_PLACE | ((made_of ^ made_of >> 32) << 39) >> 1 | place;
}
typedef struct {
    const unsigned char *conn;
    uint64_t name;
} join_conn_name_ctx;
static int join_conn_name_visit(unsigned char *conn, uint64_t place, void *p) {
    join_conn_name_ctx *c = (join_conn_name_ctx *)p;
    if (conn != c->conn) {
        return 1;
    }
    c->name = join_conn_place_name(conn, place);
    return 0;
}
/* The name a connection goes by in a record: its ID, where every PC gave it that one. With sectors that have owners
 * each PC gives ties numbers of its own lists, and the joiner's load gives them others again: then it is its place at
 * its owner, which is the same everywhere; 0 when it is not there. */
static uint64_t join_conn_name(const unsigned char *conn, const unsigned char *owner, uint64_t id) {
    const uint32_t slot = (uint32_t)id & 0x1ffffffu, block = slot ? (slot - 1u) >> 20 : 0u;
    join_conn_name_ctx c = {conn, 0};
    if (block != RID_LOCAL_UI_BLOCK && block != RID_LOCAL_VIEW_BLOCK) {
        return id;
    }
    (void)join_conn_walk_places(owner, join_conn_name_visit, &c);
    return c.name;
}
/* A connection's owner as a portable ID (0: none) and its ID (join_conn_name). */
static uint64_t join_conn_key(const unsigned char *conn, uint64_t *id) {
    unsigned char *owner = NULL;
    uint64_t runtime = 0;
    unsigned klass = 0;
    *id = 0;
    if (!join_conn_is(conn) || !join_read(conn + JOIN_CONN_ID, id, 8) ||
        !join_read(conn + JOIN_CONN_OWNER, &owner, 8) || !owner || !join_read(owner + 8, &runtime, 8) ||
        !runtime) {
        return 0;
    }
    *id = join_conn_name(conn, owner, *id);
    return join_key(runtime, &klass);
}
typedef struct {
    join_tables *t;
    uint32_t *cap;
    int failed;
} join_conn_capture_ctx;
static int join_conn_record(join_conn_capture_ctx *c, const unsigned char *conn) {
    unsigned char *peer = NULL;
    join_conn_rec r;
    memset(&r, 0, sizeof(r));
    if (!join_read(conn + JOIN_CONN_PEER, &peer, 8) || !peer) {
        return 1;
    }
    r.owner = join_conn_key(conn, &r.id);
    r.peer_owner = join_conn_key(peer, &r.peer_id);
    if (!r.owner || !r.id || !r.peer_owner || !r.peer_id) {
        return 1;
    }
    if (!JOIN_PUSH(c->t->conn, c->t->nconn, *c->cap, r)) {
        c->failed = 1;
        return 0;
    }
    return 1;
}
static int join_conn_capture_visit(unsigned char *conn, void *p) {
    join_conn_capture_ctx *c = (join_conn_capture_ctx *)p;
    unsigned char *peer = NULL;
    if (!join_conn_record(c, conn)) {
        return 0;
    }
    if (join_read(conn + JOIN_CONN_PEER, &peer, 8) && peer && !join_conn_record(c, peer)) {
        return 0; /* the partner's own partner */
    }
    return 1;
}
static int join_conn_cmp(const void *a, const void *b) {
    const join_conn_rec *x = a, *y = b;
    if (x->owner != y->owner) {
        return x->owner < y->owner ? -1 : 1;
    }
    return x->id < y->id ? -1 : x->id > y->id;
}
static void join_capture_conn(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        if (!join_conn_npc(o)) {
            continue;
        }
        join_conn_capture_ctx c = {t, &cap, 0};
        (void)join_conn_walk(o, join_conn_capture_visit, &c);
        if (c.failed) {
            return;
        }
    }
    if (t->nconn > 1) {
        qsort(t->conn, t->nconn, sizeof(*t->conn), join_conn_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nconn; i++) {
            if (k && !join_conn_cmp(&t->conn[k - 1], &t->conn[i])) {
                continue;
            }
            t->conn[k++] = t->conn[i];
        }
        t->nconn = k;
    }
}
typedef struct {
    uint64_t id;
    unsigned char *hit;
} join_conn_find_ctx;
static int join_conn_find_visit(unsigned char *conn, uint64_t place, void *p) {
    join_conn_find_ctx *c = (join_conn_find_ctx *)p;
    uint64_t id = 0;
    if (c->id & JOIN_CONN_BY_PLACE ? join_conn_place_name(conn, place) == c->id
                                   : join_read(conn + JOIN_CONN_ID, &id, 8) && id == c->id) {
        c->hit = conn;
        return 0;
    }
    return 1;
}
static unsigned char *join_conn_find(const join_tables *mine, uint64_t owner, uint64_t id) {
    join_conn_find_ctx c = {id, NULL};
    const uint64_t runtime = join_runtime_of(mine, owner);
    unsigned char *o = runtime ? join_object(runtime) : NULL;
    if (o) {
        (void)join_conn_walk_places(o, join_conn_find_visit, &c);
    }
    return c.hit;
}
static int join_conn_left_visit(unsigned char *conn, void *p) {
    unsigned char *peer = NULL;
    if (join_read(conn + JOIN_CONN_PEER, &peer, 8) && !peer) {
        ++*(uint64_t *)p;
    }
    return 1;
}
static void join_admit_conn(const join_tables *s, const join_tables *mine) {
    join_conn_written = join_conn_equal = join_conn_missing = join_conn_conflict = join_conn_left = 0;
    if (!join_conn_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nconn; i++) {
        const join_conn_rec *r = &s->conn[i];
        unsigned char *now = NULL;
        unsigned char *a = join_conn_find(mine, r->owner, r->id),
                      *b = a ? join_conn_find(mine, r->peer_owner, r->peer_id) : NULL;
        if (!a || !b || !join_read(a + JOIN_CONN_PEER, &now, 8)) {
            ++join_conn_missing;
            continue;
        }
        if (now == b) {
            ++join_conn_equal;
            continue;
        }
        if (now) {
            ++join_conn_conflict;
            continue;
        }
        if (join_poke((uintptr_t)(a + JOIN_CONN_PEER), &b, 8)) {
            ++join_conn_written;
        } else {
            ++join_conn_equal;
        }
    }
    for (uint32_t i = 0; i < mine->nids; i++) {
        unsigned char *o = mine->ids[i].portable ? join_object(mine->ids[i].runtime) : NULL;
        if (join_conn_npc(o)) {
            (void)join_conn_walk(o, join_conn_left_visit, &join_conn_left);
        }
    }
}

/* ---- WARP: the pending warps' destinations ---- */

/* The save writes a warp's destination as a position and an angle, so the joiner's event, rebuilt from the
 * angle, held a rotation an ulp off the session's and the ship arrived turned. The capture takes the
 * destination transform of every pending WarpEvent of a keyed source, with its place among that source's
 * warps. With native_gate_join_warp (a join default) the admission writes the session's into the joiner's
 * event at the same place. A source's places are first its warps the boot event hold keeps
 * (session/join/join.h), then those still in its tree. Counted in the JOIN status row (warp=, warp_cap=). */
#define JOIN_WARP_VTABLE 0x2baa8c0u
#define JOIN_WARP_XFORM 0x20u
/* in Rust: session/join/join_world/state.rs */
static int join_warp_on;
static uint64_t join_warp_written, join_warp_equal, join_warp_missing, join_warp_extra;
/* in Rust: session/join/join_world/connections_warps.rs */
static int join_warp_cmp(const void *a, const void *b) {
    const join_warp_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
/* A source's pending WarpEvent at place, its due time into *time; NULL past the last; their count into *n. */
static unsigned char *join_warp_event(unsigned char *source, uint32_t place, uint32_t *n, uint64_t *time) {
    unsigned char *q = NULL, *e = NULL, *hit = NULL;
    uint64_t count = 0;
    uint32_t seen = 0;
    if (n) {
        *n = 0;
    }
    if (!source || !join_read(source + 0x20, &q, 8) || !q || !join_read(q + 0x28, &count, 8) ||
        !join_read(q + 0x20, &e, 8)) {
        return NULL;
    }
    for (uint64_t k = 0; k < count && k < 4096u && e; k++, e = join_evq_next(e)) {
        unsigned char *ev = NULL;
        uintptr_t v = 0;
        if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8)) {
            break;
        }
        if (v != (uintptr_t)X4P(JOIN_WARP_VTABLE)) {
            continue;
        }
        if (seen == place && !hit) {
            hit = ev;
            if (time && !join_read(e + 0x20, time, 8)) {
                *time = 0;
            }
        }
        ++seen;
    }
    if (n) {
        *n = seen;
    }
    return hit;
}
static void join_capture_warp(join_tables *t) {
    uint64_t count = 0;
    unsigned char *node = NULL;
    uint32_t cap = 0;
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        unsigned char *src = NULL;
        uint64_t runtime = 0;
        unsigned klass;
        uint32_t n = 0;
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 8, &runtime, 8)) {
            continue;
        }
        const uint64_t key = runtime ? join_key(runtime, &klass) : 0;
        if (!key) {
            continue;
        }
        (void)join_warp_event(src, 0xffffffffu, &n, NULL);
        for (uint32_t k = 0; k < n && k < 64u; k++) {
            join_warp_rec r;
            unsigned char *xf = NULL;
            memset(&r, 0, sizeof(r));
            unsigned char *ev = join_warp_event(src, k, NULL, &r.time);
            if (!ev || !join_read(ev + JOIN_WARP_XFORM, &xf, 8) || !xf ||
                !join_read(xf, r.xform, sizeof(r.xform))) {
                continue;
            }
            r.portable = key;
            r.index = k;
            if (!JOIN_PUSH(t->warp, t->nwarp, cap, r)) {
                return;
            }
        }
    }
    if (t->nwarp > 1) {
        qsort(t->warp, t->nwarp, sizeof(*t->warp), join_warp_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nwarp; i++) {
            if (k && !join_warp_cmp(&t->warp[k - 1], &t->warp[i])) {
                continue;
            }
            t->warp[k++] = t->warp[i];
        }
        t->nwarp = k;
    }
}
/* session/join/join.h: the warps the boot event hold keeps */
/* the C twin's only */
static unsigned char *join_bootev_warp(unsigned char *source, uint32_t place, uint32_t *n);
/* in Rust: session/join/join_world/connections_warps.rs */
static void join_admit_warp(const join_tables *s, const join_tables *mine) {
    join_warp_written = join_warp_equal = join_warp_missing = join_warp_extra = 0;
    if (!join_warp_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nwarp; i++) {
        const join_warp_rec *r = &s->warp[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable)), *xf = NULL, now[0x40], *ev = NULL;
        uint32_t n = 0, held = 0, tree = 0;
        if (o) {
            (void)join_bootev_warp(o, 0xffffffffu, &held);
            (void)join_warp_event(o, 0xffffffffu, &tree, NULL);
            n = held + tree;
            ev = r->index < held ? join_bootev_warp(o, r->index, NULL)
                                 : join_warp_event(o, r->index - held, NULL, NULL);
        }
        if (o && (i + 1 == s->nwarp || s->warp[i + 1].portable != r->portable) && n > r->index + 1u) {
            join_warp_extra += n - (r->index + 1u); /* the source's last */
        }
        if (!ev || !join_read(ev + JOIN_WARP_XFORM, &xf, 8) || !xf || !join_read(xf, now, sizeof(now))) {
            ++join_warp_missing;
            continue;
        }
        if (!memcmp(now, r->xform, sizeof(now))) {
            ++join_warp_equal;
            continue;
        }
        if (join_poke((uintptr_t)xf, r->xform, sizeof(r->xform))) {
            ++join_warp_written;
        } else {
            ++join_warp_equal;
        }
    }
}

/* ---- LSTN: the order of a source's script listeners ---- */

/* DeliverEvent hands an event to a source's listeners of its type in registration order. The session built
 * the order over time; the joiner's load registers every script's listeners anew in its own order, so another
 * handler ran first. The capture records every listener vector of a keyed source with at least two script
 * listeners (AI scripts and story cues), each listener by kind, owner and script hash. With
 * native_gate_join_lstn (a join default) the joiner keys its own vector the same way and writes the listeners
 * both sides key alike into the session's relative order, in the slots they hold. Counted in the JOIN status
 * row (lstn=).
 * A cue keeps such a list too, of the cues that wait for its events ({cue, event ID} pairs, walked in order by
 * MD::Cue_RaiseCueEvent 0x111e370): the same records, the source by its runtime ID, type JOIN_LSTN_WAITING, the
 * event ID in `script`. The last two numbers of lstn=: the cue lists written, and the vectors too long to read
 * (must stay 0). */
#define JOIN_LSTN_WAITING 0xffffffffu /* no event type of X4's */
#define JOIN_LSTN_WAIT_AT 0x280u /* MD::Cue: the list */
#define JOIN_LSTN_WAIT_PAIR 0x10u
#define JOIN_LSTN_TABLE 0x28u
#define JOIN_LSTN_ENTRY 0x28u
#define JOIN_LSTN_MAX 1024u
enum {
    JOIN_LSTN_UNMAPPED = 1u
};
/* in Rust: session/join/join_world/state.rs */
static int join_lstn_on;
static uint64_t join_lstn_groups, join_lstn_written, join_lstn_equal, join_lstn_missing, join_lstn_partial,
        join_lstn_dup, join_lstn_cues, join_lstn_over;
/* in Rust: session/join/join_world/listener_order.rs */
static int join_lstn_cmp(const void *a, const void *b) {
    const join_lstn_rec *x = a, *y = b;
    if (x->source != y->source) {
        return x->source < y->source ? -1 : 1;
    }
    if (x->type != y->type) {
        return x->type < y->type ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
static int join_lstn_table(unsigned char *o, uintptr_t v[2]) {
    uintptr_t table = 0;
    v[0] = v[1] = 0;
    return join_read(o + JOIN_LSTN_TABLE, &table, 8) && table && join_read((void *)table, v, 16) &&
           v[1] >= v[0] && !((v[1] - v[0]) % JOIN_LSTN_ENTRY) && (v[1] - v[0]) / JOIN_LSTN_ENTRY <= 1024u;
}
static int join_lstn_entry(uintptr_t p, uint32_t *type, uintptr_t lv[2]) {
    if (!join_read((void *)p, type, 4) || !join_read((void *)(p + 8), lv, 16) || lv[1] < lv[0] ||
        ((lv[1] - lv[0]) & 7u)) {
        return 0;
    }
    if ((lv[1] - lv[0]) / 8u > JOIN_LSTN_MAX) {
        ++join_lstn_over;
        return 0;
    }
    return 1;
}
static unsigned char *join_lstn_buf[JOIN_LSTN_MAX];
static uint32_t join_lstn_events[JOIN_LSTN_MAX]; /* a cue list's event IDs, beside join_lstn_buf */
static uintptr_t join_lstn_at[JOIN_LSTN_MAX]; /* the joiner's places, beside join_lstn_buf */
/* The list of the cues waiting for the events of cue `runtime` into join_lstn_buf and join_lstn_events, its start
 * into *at; the count, 0 for no such cue, a list of fewer than two or an unread one. */
static uint32_t join_lstn_waiting(uint64_t runtime, uintptr_t *at) {
    const unsigned char *cue = join_object_of(runtime, 0);
    static struct {
        unsigned char *cue;
        uint32_t event, pad;
    } pairs[JOIN_LSTN_MAX];
    uintptr_t vt = 0, lv[2];
    if (!cue || !join_read(cue, &vt, 8) || vt != (uintptr_t)X4P(JOIN_LSTN_CUE_VT) ||
        !join_read(cue + JOIN_LSTN_WAIT_AT, lv, 16) || lv[1] < lv[0] ||
        (lv[1] - lv[0]) % JOIN_LSTN_WAIT_PAIR) {
        return 0;
    }
    const uintptr_t n = (lv[1] - lv[0]) / JOIN_LSTN_WAIT_PAIR;
    if (n > JOIN_LSTN_MAX) {
        ++join_lstn_over;
        return 0;
    }
    if (n < 2u || !join_read((void *)lv[0], pairs, (size_t)n * JOIN_LSTN_WAIT_PAIR)) {
        return 0;
    }
    for (uint32_t k = 0; k < n; k++) {
        join_lstn_buf[k] = pairs[k].cue;
        join_lstn_events[k] = pairs[k].event;
    }
    *at = lv[0];
    return (uint32_t)n;
}
static void join_capture_lstn(join_tables *t) {
    const join_engine e = join_lstn_engine();
    uint32_t cap = 0;
    static join_lstn_rec rs[JOIN_LSTN_MAX];
    join_lstn_over = 0;
    join_lstn_groups_find(&e);
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *o = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        uintptr_t v[2];
        if (!o || !join_lstn_table(o, v)) {
            continue;
        }
        for (uintptr_t p = v[0]; p < v[1]; p += JOIN_LSTN_ENTRY) {
            uint32_t type = 0, scripts = 0;
            uintptr_t lv[2];
            if (!join_lstn_entry(p, &type, lv) || (lv[1] - lv[0]) / 8u < 2u) {
                continue;
            }
            const uint32_t n = (uint32_t)((lv[1] - lv[0]) / 8u);
            if (!join_read((void *)lv[0], join_lstn_buf, (size_t)n * 8u)) {
                continue;
            }
            for (uint32_t k = 0; k < n; k++) {
                join_lstn_rec *r = &rs[k];
                memset(r, 0, sizeof(*r));
                r->source = t->ids[i].portable;
                r->type = type;
                r->index = k;
                join_lstn_record(r, &e, join_lstn_buf[k]);
                if (!r->flags && r->kind != 3u) {
                    ++scripts;
                }
            }
            if (scripts < 2u) {
                continue;
            }
            for (uint32_t k = 0; k < n; k++) {
                if (!JOIN_PUSH(t->lstn, t->nlstn, cap, rs[k])) {
                    join_lstn_groups_forget();
                    return;
                }
            }
        }
    }
    for (uint32_t i = 0; i < join_lstn_nnames; i++) { /* the groups' own lists, a type at a time */
        unsigned char *const header = join_lstn_names[i].group + JOIN_LSTN_GROUP_TREE, *node = NULL;
        uint32_t type = 0, last = 0xffffffffu;
        (void)join_read(header + 0x20, &node, 8);
        for (; node && node != header; node = join_lstn_after(node)) {
            if (!join_read(node + JOIN_LSTN_NODE_TYPE, &type, 4) || type == last || (type & JOIN_LSTN_GROUPED)) {
                continue;
            }
            last = type;
            const uint32_t n =
                    join_lstn_group_list(join_lstn_names[i].name, type, join_lstn_buf, join_lstn_at, JOIN_LSTN_MAX);
            for (uint32_t k = 0; n >= 2u && k < n; k++) {
                join_lstn_rec *r = &rs[0];
                memset(r, 0, sizeof(*r));
                r->source = join_lstn_names[i].name;
                r->type = JOIN_LSTN_GROUPED | type;
                r->index = k;
                join_lstn_record(r, &e, join_lstn_buf[k]);
                if (!JOIN_PUSH(t->lstn, t->nlstn, cap, *r)) {
                    join_lstn_groups_forget();
                    return;
                }
            }
        }
    }
    join_lstn_groups_forget();
    for (uint32_t i = 0; i < t->ncuei; i++) {
        uintptr_t at = 0;
        const uint32_t n = join_lstn_waiting(t->cuei[i].runtime, &at);
        for (uint32_t k = 0; k < n; k++) {
            join_lstn_rec *r = &rs[0];
            memset(r, 0, sizeof(*r));
            r->source = t->cuei[i].runtime;
            r->type = JOIN_LSTN_WAITING;
            r->index = k;
            r->kind = join_lstn_key(&e, join_lstn_buf[k], &r->owner, &r->script);
            r->script = join_lstn_events[k];
            if (!r->kind || !r->owner) {
                r->flags = JOIN_LSTN_UNMAPPED;
            }
            if (!JOIN_PUSH(t->lstn, t->nlstn, cap, *r)) {
                return;
            }
        }
    }
    if (t->nlstn > 1) {
        qsort(t->lstn, t->nlstn, sizeof(*t->lstn), join_lstn_cmp);
    }
}
static int join_lstn_same(const join_lstn_rec *a, unsigned kind, uint64_t owner, uint64_t script) {
    return join_lstn_kind(a) == kind && a->owner == owner && a->script == script;
}
/* One (source, type) group of the session's records against the joiner's vector (`o`: the source component; a
 * cue's list finds its cue itself): -1 missing, else the slots written. */
static int join_lstn_apply(const join_lstn_rec *g, uint32_t ng, unsigned char *o) {
    const join_engine e = join_lstn_engine();
    const int waiting = g[0].type == JOIN_LSTN_WAITING, grouped = !waiting && (g[0].type & JOIN_LSTN_GROUPED);
    uintptr_t v[2], lv[2] = {0, 0};
    uint32_t n = 0;
    if (waiting) {
        n = join_lstn_waiting(g[0].source, &lv[0]);
    } else if (grouped) {
        n = join_lstn_group_list(g[0].source, g[0].type & ~JOIN_LSTN_GROUPED, join_lstn_buf, join_lstn_at,
                                 JOIN_LSTN_MAX);
    } else if (o && join_lstn_table(o, v)) {
        for (uintptr_t p = v[0]; p < v[1]; p += JOIN_LSTN_ENTRY) {
            uint32_t type = 0;
            if (join_lstn_entry(p, &type, lv) && type == g[0].type) {
                n = (uint32_t)((lv[1] - lv[0]) / 8u);
                break;
            }
        }
        if (n && !join_read((void *)lv[0], join_lstn_buf, (size_t)n * 8u)) {
            n = 0;
        }
    }
    if (!n) {
        return -1;
    }
    static unsigned kinds[JOIN_LSTN_MAX];
    static uint64_t owners[JOIN_LSTN_MAX], scripts[JOIN_LSTN_MAX];
    static int at_session[JOIN_LSTN_MAX];
    for (uint32_t k = 0; !grouped && k < n; k++) {
        join_lstn_at[k] = lv[0] + (waiting ? JOIN_LSTN_WAIT_PAIR : 8u) * (uintptr_t)k;
    }
    for (uint32_t k = 0; k < n; k++) {
        kinds[k] = join_lstn_named(&e, join_lstn_buf[k], &owners[k], &scripts[k]);
        if (waiting) {
            scripts[k] = join_lstn_events[k];
        }
        at_session[k] = -1;
        if (!kinds[k] || !owners[k]) {
            continue;
        }
        for (uint32_t q = 0; q < ng; q++) {
            if (g[q].flags || !join_lstn_same(&g[q], kinds[k], owners[k], scripts[k])) {
                continue;
            }
            uint32_t k2 = join_lstn_many(kinds[k]) ? 0 : k;
            while (k2 < k && at_session[k2] != (int)q) { /* a cue or group listed twice: each place once */
                ++k2;
            }
            if (k2 == k) {
                at_session[k] = (int)q;
                break;
            }
        }
    }
    for (uint32_t a = 0; a < ng; a++) {
        for (uint32_t b = a + 1u; b < ng; b++) { /* a script's key twice on either side: left as it is */
            if (!g[a].flags && !g[b].flags && !join_lstn_many(join_lstn_kind(&g[a])) &&
                join_lstn_same(&g[a], join_lstn_kind(&g[b]), g[b].owner, g[b].script)) {
                ++join_lstn_dup;
                return 0;
            }
        }
    }
    uint32_t common = 0, mapped = 0, session_mapped = 0;
    for (uint32_t k = 0; k < n; k++) {
        if (kinds[k] && owners[k]) {
            ++mapped;
        }
        if (at_session[k] < 0) {
            continue;
        }
        for (uint32_t k2 = k + 1u; k2 < n; k2++) {
            if (at_session[k2] == at_session[k]) {
                ++join_lstn_dup;
                return 0;
            }
        }
        ++common;
    }
    for (uint32_t q = 0; q < ng; q++) {
        if (!g[q].flags) {
            ++session_mapped;
        }
    }
    if (common != session_mapped || common != mapped) {
        ++join_lstn_partial;
        for (uint32_t k = 0; k < n; k++) {
            if (kinds[k] && owners[k] && at_session[k] < 0) {
                join_lstn_note("joiner", g, kinds[k], owners[k], scripts[k]);
            }
        }
        for (uint32_t q = 0; q < ng; q++) {
            uint32_t k = 0;
            while (k < n && at_session[k] != (int)q) {
                ++k;
            }
            if (!g[q].flags && k == n) {
                join_lstn_note("session", g, join_lstn_kind(&g[q]), g[q].owner, g[q].script);
            }
        }
    }
    if (common < 2u) {
        return 0;
    }
    /* the common listeners' slots, in the joiner's order, take them in the session's order */
    static unsigned char *want[JOIN_LSTN_MAX];
    static uint32_t slots[JOIN_LSTN_MAX], events[JOIN_LSTN_MAX];
    uint32_t ns = 0;
    for (uint32_t k = 0; k < n; k++) {
        if (at_session[k] >= 0) {
            slots[ns++] = k;
        }
    }
    uint32_t w = 0;
    for (uint32_t q = 0; q < ng && w < ns; q++) {
        for (uint32_t k = 0; k < n; k++) {
            if (at_session[k] == (int)q) {
                events[w] = join_lstn_events[k];
                want[w++] = join_lstn_buf[k];
                break;
            }
        }
    }
    int written = 0;
    for (uint32_t s = 0; s < ns; s++) {
        const uintptr_t at = join_lstn_at[slots[s]];
        int moved = want[s] != join_lstn_buf[slots[s]] && join_poke(at, &want[s], 8);
        if (waiting && events[s] != join_lstn_events[slots[s]]) {
            moved |= join_poke(at + 8u, &events[s], 4);
        }
        written += moved;
    }
    return written;
}
static void join_admit_lstn(const join_tables *s, const join_tables *mine) {
    join_lstn_groups = join_lstn_written = join_lstn_equal = join_lstn_missing = join_lstn_partial =
            join_lstn_dup = join_lstn_cues = join_lstn_over = 0;
    join_lstn_group_written = join_lstn_group_equal = join_lstn_group_missing = 0;
    join_lstn_notes = 0;
    if (!join_lstn_on) {
        return;
    }
    {
        const join_engine e = join_lstn_engine();
        join_lstn_groups_find(&e);
    }
    for (uint32_t i = 0; i < s->nlstn;) {
        uint32_t j = i + 1u;
        while (j < s->nlstn && s->lstn[j].source == s->lstn[i].source && s->lstn[j].type == s->lstn[i].type) {
            ++j;
        }
        ++join_lstn_groups;
        const int waiting = s->lstn[i].type == JOIN_LSTN_WAITING;
        const int grouped = !waiting && (s->lstn[i].type & JOIN_LSTN_GROUPED);
        const uint64_t component = waiting || grouped ? 0 : join_runtime_of(mine, s->lstn[i].source);
        const int w = join_lstn_apply(&s->lstn[i], j - i, component ? join_object(component) : NULL);
        if (w < 0) {
            ++join_lstn_missing;
            join_lstn_group_missing += (uint64_t)grouped;
        } else if (w) {
            ++join_lstn_written;
            join_lstn_group_written += (uint64_t)grouped;
            join_lstn_cues += (uint64_t)waiting;
        } else {
            ++join_lstn_equal;
            join_lstn_group_equal += (uint64_t)grouped;
        }
        i = j;
    }
    join_lstn_found = join_lstn_nnames;
    join_lstn_groups_forget();
}
#endif
