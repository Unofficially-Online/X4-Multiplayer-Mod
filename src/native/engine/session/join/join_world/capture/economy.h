#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: FOBJ, PMOD and NEED: region fields' spawned objects, processing modules, containers'
 * resource needs. Included by session/join/join_world.h only. */

/* ---- FOBJ: the region fields' spawned-object lists ---- */

/* A region's fields keep the objects they spawned in a list, and the salvage search finds a recyclable only
 * through those lists, else spawns one. A load leaves every list empty, so the joiner spawned a recyclable
 * alone and every later object code shifted. X4 fills them in the player's sector only, by its own cells:
 * join_load/hold.h leaves that out. The saver records every list in order. With native_gate_join_fobj (a join
 * default) the joiner appends the session's objects to a list it holds empty, leaves an equal one and counts
 * any other. An entry is a counted reference, as the engine's are: the insertion takes the reference that the
 * field's pass later gives back.
 *
 * An object that leaves its field where no cell takes it back stays in the world, and the region keeps its
 * runtime ID in a waiting list until a cell takes it or nobody attends it. No save holds that list: it goes
 * along as a field of its own (JOIN_FOBJ_WAITING), without the IDs whose object is gone, as X4 drops them.
 * Counted in the JOIN status row (fobj=). */
#define JOIN_FOBJ_FIELDS 0x288u
#define JOIN_FOBJ_LIST 0x90u
#define JOIN_FOBJ_SIZE 0x98u
#define JOIN_FOBJ_ALLOC 0x14b7140u
#define JOIN_FOBJ_MAX 4096u
enum {
    JOIN_FOBJ_UNMAPPED = 1u
};
/* in Rust: session/join/join_world/state.rs */
static int join_fobj_on;
static uint64_t join_fobj_groups, join_fobj_written, join_fobj_equal, join_fobj_missing, join_fobj_conflict,
        join_fobj_inserted;
static int join_fobj_cmp(const void *a, const void *b) {
    const join_fobj_rec *x = a, *y = b;
    if (x->region != y->region) {
        return x->region < y->region ? -1 : 1;
    }
    if (x->field != y->field) {
        return x->field < y->field ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
static void *join_fobj_alloc_native(size_t n) {
    return ((void *(*)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned))(void *)(X4P(JOIN_FOBJ_ALLOC)))(
            n, 0, 0, 0, 0x10);
}
/* in Rust: session/join/join_world/state.rs */
static void *(*join_fobj_alloc)(size_t) = join_fobj_alloc_native; /* tests replace it */
static uintptr_t join_fobj_region_vt; /* tests: a synthetic region vtable (0: the image's U::Region) */
static int join_fobj_fields(unsigned char *region, uintptr_t f[2]) {
    uintptr_t vt = 0;
    f[0] = f[1] = 0;
    const uintptr_t want = join_fobj_region_vt ? join_fobj_region_vt : (uintptr_t)X4P(JOIN_RGN_VTABLE);
    return region && join_read(region, &vt, 8) && vt == want && join_read(region + JOIN_FOBJ_FIELDS, f, 16) &&
           f[1] >= f[0] && !((f[1] - f[0]) & 7u) && (f[1] - f[0]) / 8u <= 4096u;
}
/* A field's list: the objects in order (at most JOIN_FOBJ_MAX), their count; -1 unreadable. */
static int join_fobj_list(unsigned char *field, unsigned char **objs, uint32_t *n, unsigned char **sentinel) {
    unsigned char *sent = NULL, *node = NULL;
    *n = 0;
    if (!field || !join_read(field + JOIN_FOBJ_LIST, &sent, 8) || !sent || !join_read(sent, &node, 8)) {
        return -1;
    }
    if (sentinel) {
        *sentinel = sent;
    }
    for (; node && node != sent;) {
        if (*n >= JOIN_FOBJ_MAX) {
            return -1;
        }
        unsigned char *obj = NULL;
        if (!join_read(node + 0x10, &obj, 8)) {
            return -1;
        }
        objs[(*n)++] = obj;
        if (!join_read(node, &node, 8)) {
            return -1;
        }
    }
    return node ? 0 : -1;
}
/* in Rust: session/join/join_world/state.rs */
static unsigned char *join_fobj_objs[JOIN_FOBJ_MAX];
/* One place of a list; an object without a portable ID keeps it as an unmapped entry. */
static int join_fobj_add(join_tables *t, uint32_t *cap, uint64_t region, uint32_t field, uint32_t index,
                         uint64_t runtime) {
    join_fobj_rec r;
    unsigned klass;
    memset(&r, 0, sizeof(r));
    r.region = region;
    r.field = field;
    r.index = index;
    if (runtime) {
        r.object = join_key(runtime, &klass);
    }
    if (!r.object) {
        r.flags = JOIN_FOBJ_UNMAPPED;
    }
    return JOIN_PUSH(t->fobj, t->nfobj, *cap, r);
}
static int join_capture_waiting(join_tables *t, uint32_t *cap, uint64_t portable, unsigned char *region) {
    unsigned char *v[2];
    uint32_t n = 0;
    if (!join_read(region + X4_OFF_REGION_OBJECTS, v, 16) || v[1] < v[0] || (v[1] - v[0]) % 8 ||
        (v[1] - v[0]) / 8 > (ptrdiff_t)JOIN_FOBJ_MAX) {
        return 1;
    }
    for (const unsigned char *q = v[0]; q < v[1]; q += 8) {
        uint64_t runtime = 0;
        if (join_read(q, &runtime, 8) && runtime && join_object(runtime) &&
            !join_fobj_add(t, cap, portable, JOIN_FOBJ_WAITING, n++, runtime)) {
            return 0;
        }
    }
    return 1;
}
static void join_capture_fobj(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *o = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        uintptr_t f[2];
        if (!o || !join_fobj_fields(o, f)) {
            continue;
        }
        for (uintptr_t q = f[0]; q < f[1]; q += 8) {
            unsigned char *field = NULL;
            uint32_t n = 0;
            if (!join_read((void *)q, &field, 8) || !field ||
                join_fobj_list(field, join_fobj_objs, &n, NULL) < 0) {
                continue;
            }
            for (uint32_t k = 0; k < n; k++) {
                uint32_t place = k;
                uint64_t rt = 0;
#ifdef JW_PLANT_FOBJORDER
                place = k + 1u;
#endif
                if (join_fobj_objs[k] && !join_read(join_fobj_objs[k] + 8, &rt, 8)) {
                    rt = 0;
                }
                if (!join_fobj_add(t, &cap, t->ids[i].portable, (uint32_t)((q - f[0]) / 8u), place, rt)) {
                    return;
                }
            }
        }
        if (!join_capture_waiting(t, &cap, t->ids[i].portable, o)) {
            return;
        }
    }
    if (t->nfobj > 1) {
        qsort(t->fobj, t->nfobj, sizeof(*t->fobj), join_fobj_cmp);
    }
}
/* The joiner's region: its own table's runtime ID, else the session's (a region its identity table leaves
 * out; the load keeps saved IDs). */
static unsigned char *join_fobj_region(const join_tables *s, const join_tables *mine, uint64_t portable) {
    uint64_t r = join_runtime_of(mine, portable);
    for (uint32_t k = 0; !r && k < s->nids; k++) {
        if (s->ids[k].portable == portable) {
            r = s->ids[k].runtime;
        }
    }
    return r ? join_object(r) : NULL;
}
/* in Rust: session/join/join_world/state.rs */
static unsigned char *join_fobj_want[JOIN_FOBJ_MAX];
static int join_flight_put(unsigned char *at, unsigned element, const unsigned char *data, uint32_t n,
                           int *allocated, int *changed); /* admit/flight.h */
/* The region's waiting list takes the m wanted objects, by the runtime IDs they have here. */
static void join_fobj_wait(unsigned char *region, uint32_t m) {
    static unsigned char ids[JOIN_FOBJ_MAX * 8u];
    int allocated = 0, changed = 0;
    for (uint32_t k = 0; k < m; k++) {
        memcpy(ids + 8u * k, join_fobj_want[k] + X4_OFF_COMPONENT_RUNTIME_ID, 8);
    }
    const int put = join_flight_put(region + X4_OFF_REGION_OBJECTS, 8u, ids, m, &allocated, &changed);
    if (put > 0) {
        ++*(changed ? &join_fobj_written : &join_fobj_equal);
    } else {
        ++*(put ? &join_fobj_missing : &join_fobj_conflict);
    }
}
static void join_admit_fobj(const join_tables *s, const join_tables *mine) {
    join_fobj_groups = join_fobj_written = join_fobj_equal = join_fobj_missing = join_fobj_conflict =
            join_fobj_inserted = 0;
    if (!join_fobj_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nfobj;) {
        uint32_t j = i + 1u;
        while (j < s->nfobj && s->fobj[j].region == s->fobj[i].region &&
               s->fobj[j].field == s->fobj[i].field) {
            ++j;
        }
        ++join_fobj_groups;
        const join_fobj_rec *g = &s->fobj[i];
        const uint32_t ng = j - i;
        i = j;
        unsigned char *region = join_fobj_region(s, mine, g->region), *field = NULL, *sent = NULL;
        uintptr_t f[2];
        uint32_t n = 0, m = 0;
        const int waiting = g->field == JOIN_FOBJ_WAITING;
        if (!join_fobj_fields(region, f) ||
            (!waiting && (f[0] + 8u * (uintptr_t)g->field >= f[1] ||
                          !join_read((void *)(f[0] + 8u * (uintptr_t)g->field), &field, 8) ||
                          join_fobj_list(field, join_fobj_objs, &n, &sent) < 0))) {
            ++join_fobj_missing;
            continue;
        }
        int unmapped = 0;
        for (uint32_t k = 0; k < ng && m < JOIN_FOBJ_MAX; k++) {
            unsigned char *o =
                    g[k].flags & JOIN_FOBJ_UNMAPPED ? NULL : join_object(join_runtime_of(mine, g[k].object));
            if (!o) {
                unmapped = 1;
                break;
            }
            join_fobj_want[m++] = o;
        }
        if (unmapped) {
            ++join_fobj_missing;
            continue;
        }
        if (waiting) {
            join_fobj_wait(region, m);
            continue;
        }
        if (n) {
            if (n == m && !memcmp(join_fobj_objs, join_fobj_want, (size_t)n * sizeof(*join_fobj_want))) {
                ++join_fobj_equal;
            } else {
                ++join_fobj_conflict;
            }
            continue;
        }
        uint64_t size = 0;
        if (!join_read(field + JOIN_FOBJ_SIZE, &size, 8) || size) {
            ++join_fobj_conflict;
            continue;
        }
        for (uint32_t k = 0; k < m; k++) { /* push_back: node {next, prev, value} before the sentinel */
            unsigned char **node = join_fobj_alloc(0x18u), *last = NULL;
            if (!node || !join_read(sent + 8, &last, 8) || !last) {
                break;
            }
            node[0] = sent;
            node[1] = last;
            node[2] = join_fobj_want[k];
            /* the entry's reference, taken as the engine takes it */
            (void)InterlockedCompareExchange((volatile LONG *)(join_fobj_want[k] + JOIN_REF_STATE), 2, 1);
#ifdef JW_PLANT_FOBJREF
            (void)join_fobj_want[k];
#else
            (void)InterlockedIncrement((volatile LONG *)(join_fobj_want[k] + JOIN_REF_COUNT));
#endif
            *(unsigned char **)last = (unsigned char *)node;
            *(unsigned char **)(sent + 8) = (unsigned char *)node;
            ++*(uint64_t *)(field + JOIN_FOBJ_SIZE);
#ifdef JW_PLANT_FOBJINSERT
            join_fobj_inserted += 2u;
#else
            ++join_fobj_inserted;
#endif
        }
        ++join_fobj_written;
    }
}

/* ---- PMOD: the processing modules' due times ---- */

/* A processing module, such as a scrap works, works when its due time comes and yields what the time since
 * its last work gives. The save holds that last time and the state, but neither the due time nor the state's
 * time, so a loaded module is due at once and the joiner's stations yielded their wares at other ticks. The
 * saver records both times of every module; with native_gate_join_pmod (a join default) the joiner writes
 * them. Counted in the JOIN status row (pmod=). */
#define JOIN_PMOD_VTABLE 0x2acec88u
#define JOIN_PMOD_NEXT 0x390u
#define JOIN_PMOD_SINCE 0x3c0u
/* in Rust: session/join/join_world/state.rs */
static int join_pmod_on;
static uint64_t join_pmod_written, join_pmod_equal, join_pmod_missing;
static uintptr_t join_pmod_vt; /* tests: a synthetic vtable (0: the image's U::ProcessingModule) */
static int join_pmod_is(unsigned char *o) {
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) &&
           vt == (join_pmod_vt ? join_pmod_vt : (uintptr_t)X4P(JOIN_PMOD_VTABLE));
}
static int join_pmod_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_pmod_rec *)a)->portable, y = ((const join_pmod_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_pmod(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *o = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        join_pmod_rec r;
        if (!join_pmod_is(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + JOIN_PMOD_NEXT, &r.next, 8) || !join_read(o + JOIN_PMOD_SINCE, &r.since, 8)) {
            continue;
        }
#ifdef JW_PLANT_PMODNEXT
        r.next ^= 1u;
#endif
        if (!JOIN_PUSH(t->pmod, t->npmod, cap, r)) {
            return;
        }
    }
    if (t->npmod > 1) {
        qsort(t->pmod, t->npmod, sizeof(*t->pmod), join_pmod_cmp);
    }
    uint32_t n = 0; /* each module once */
    for (uint32_t i = 0; i < t->npmod; i++) {
        if (!n || t->pmod[n - 1].portable != t->pmod[i].portable) {
            t->pmod[n++] = t->pmod[i];
        }
    }
    t->npmod = n;
}
static void join_admit_pmod(const join_tables *s, const join_tables *mine) {
    join_pmod_written = join_pmod_equal = join_pmod_missing = 0;
    if (!join_pmod_on) {
        return;
    }
    for (uint32_t i = 0; i < s->npmod; i++) {
        const join_pmod_rec *r = &s->pmod[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        uint64_t have[2];
        if (!join_pmod_is(o) || !join_read(o + JOIN_PMOD_NEXT, &have[0], 8) ||
            !join_read(o + JOIN_PMOD_SINCE, &have[1], 8)) {
            ++join_pmod_missing;
            continue;
        }
        if (have[0] == r->next && have[1] == r->since) {
            ++join_pmod_equal;
            continue;
        }
        memcpy(o + JOIN_PMOD_NEXT, &r->next, 8);
#ifdef JW_PLANT_PMODSINCE
        memcpy(o + JOIN_PMOD_SINCE, &r->next, 8);
#else
        memcpy(o + JOIN_PMOD_SINCE, &r->since, 8);
#endif
        ++join_pmod_written;
    }
}

/* ---- NEED: the containers' resource needs ---- */

/* A container keeps what it needs of each resource in two ware maps, made the first time something asks, and
 * a byte that says they are up to date. No save holds them. Container::Update settles the build shortages
 * before it makes the maps, so the first question after a load empties the shortage list and the next fills
 * it again at another time; the shortages price the buy offers. The saver records, per container with the
 * byte or a map, a head and each map's entries. With native_gate_join_need (a join default) the joiner makes
 * its maps with the engine's own call where the session had them and it has none; where both maps hold the
 * same wares, the amounts and the byte take the session's. Other wares are counted apart. Counted in the JOIN
 * status row (need=). */
#define JOIN_NEED_FILL 0x420aa0u
#define JOIN_NEED_VALID 0x931u
#define JOIN_NEED_MAP 0x940u
#define JOIN_NEED_MAP2 0x948u
#define JOIN_NEED_SLOT 1103u
#define JOIN_NEED_SLOT_FN 0x41a260u
#define JOIN_NEED_MAX 4096u
/* in Rust: session/join/join_world/state.rs */
static int join_need_on;
static uint64_t join_need_seen, join_need_filled, join_need_equal, join_need_patched, join_need_apart,
        join_need_missing;
static uintptr_t join_need_vt; /* tests: a synthetic vtable (0: the image's container classes) */
typedef void (*join_need_fill_fn)(void *container);
static void join_need_fill_native(void *container) {
    unsigned char *parameters = NULL;
    double horizon = 0.0;
    if (!join_read(X4P(0x6cf1538), &parameters, 8) || !parameters ||
        !join_read(parameters + 0x5160, &horizon, 8)) {
        return;
    }
    ((void (*)(void *, double, unsigned char, int))(void *)(X4P(JOIN_NEED_FILL)))(container, horizon, 1, 0);
}
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_need_fill_fn join_need_fill = join_need_fill_native; /* tests replace it */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
/* A container: its vtable holds Container's own function in slot 1103, which no class of the game
 * overrides. */
static int join_need_is(const unsigned char *o, uint32_t *kind) {
    uintptr_t vt = 0, fn = 0;
    *kind = 0;
    if (!o || !join_read(o, &vt, 8)) {
        return 0;
    }
    if (join_need_vt) {
        *kind = 1;
        return vt == join_need_vt;
    }
    vt = pslot_canonical_vtable(vt);
    if (vt < (uintptr_t)image || vt >= (uintptr_t)(X4P(0x6fa9000)) - 8u * (JOIN_NEED_SLOT + 1u)) {
        return 0;
    }
    *kind = (uint32_t)(X4R(vt));
    return join_read((void *)(vt + 8u * JOIN_NEED_SLOT), &fn, 8) && fn == (uintptr_t)(X4P(JOIN_NEED_SLOT_FN));
}
/* A ware by the FNV-1a hash of its ID (never 0); 0: unreadable. */
static uint64_t join_need_ware(const unsigned char *ware) {
    unsigned char s[0x20];
    uint64_t size, cap;
    unsigned char text[64];
    const void *at;
    if (!ware || !join_read(ware + 0x10, s, sizeof(s))) {
        return 0;
    }
    memcpy(&size, s + 0x10, 8);
    memcpy(&cap, s + 0x18, 8);
    if (!size || size > sizeof(text) || cap < size) {
        return 0;
    }
    if (cap < 16u) {
        memcpy(text, s, (size_t)size);
    } else {
        memcpy(&at, s, 8);
        if (!join_read(at, text, (size_t)size)) {
            return 0;
        }
    }
    uint64_t h = 0xcbf29ce484222325ull;
    for (uint64_t i = 0; i < size; i++) {
        h = (h ^ text[i]) * 0x100000001b3ull;
    }
#ifdef JW_PLANT_NEEDWARE
    return (h ? h : 1) ^ 1u;
#else
    return h ? h : 1;
#endif
}
/* A ware map's entries: 1 with *base and *n (a NULL map: none), 0 unreadable or not a map. */
static int join_need_entries(unsigned char *map, unsigned char **base, uint64_t *n) {
    uint64_t cap = 0;
    *base = NULL;
    *n = 0;
    if (!map) {
        return 1;
    }
    if (!join_read(map + 0x20, &cap, 8) || !join_read(map + 0x28, n, 8) || cap < 2u || *n > cap ||
        *n > JOIN_NEED_MAX) {
        return 0;
    }
    if (cap == 2u) {
        *base = map;
    } else if (!join_read(map, base, 8) || !*base) {
        return 0;
    }
    return 1;
}
static int join_need_entry(unsigned char *at, uint64_t *ware, int32_t *amount) {
    uint64_t q0;
    uint32_t d8;
    if (!join_read(at, &q0, 8) || !join_read(at + 8, &d8, 4)) {
        return 0;
    }
    *ware = join_need_ware((const unsigned char *)((uintptr_t)at ^ (uintptr_t)q0));
    *amount = (int32_t)(((uint32_t)q0 & 0x7fffffffu) ^ d8);
    return *ware != 0;
}
static int join_need_cmp(const void *a, const void *b) {
    const join_need_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->which != y->which) {
        return x->which < y->which ? -1 : 1;
    }
    return x->ware < y->ware ? -1 : x->ware > y->ware;
}
static int join_need_state(unsigned char *o, unsigned char *valid, unsigned char *maps[2]) {
    return join_read(o + JOIN_NEED_VALID, valid, 1) && join_read(o + JOIN_NEED_MAP, &maps[0], 8) &&
           join_read(o + JOIN_NEED_MAP2, &maps[1], 8);
}
static void join_capture_need(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *o = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL,
                      *maps[2] = {NULL, NULL}, valid = 0;
        uint32_t kind;
        join_need_rec r;
        if (!join_need_is(o, &kind) || !join_need_state(o, &valid, maps)) {
            continue;
        }
        if (!valid && !maps[0] && !maps[1]) {
            continue; /* as a load leaves it */
        }
        uint32_t first = t->nneed;
        int ok = 1;
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        r.ware = kind;
        r.flags = (uint8_t)((valid ? 1u : 0u) | (maps[0] ? 2u : 0u) | (maps[1] ? 4u : 0u));
        if (!JOIN_PUSH(t->need, t->nneed, cap, r)) {
            return;
        }
        for (unsigned m = 0; m < 2u && ok; m++) {
            unsigned char *base;
            uint64_t n;
            if (!join_need_entries(maps[m], &base, &n)) {
                ok = 0;
                break;
            }
            for (uint64_t e = 0; e < n; e++) {
                memset(&r, 0, sizeof(r));
                r.portable = t->ids[i].portable;
                r.which = (uint8_t)(m + 1u);
                if (!join_need_entry(base + 16u * e, &r.ware, &r.amount)) {
                    ok = 0;
                    break;
                }
                if (!JOIN_PUSH(t->need, t->nneed, cap, r)) {
                    return;
                }
            }
        }
        if (!ok) {
            t->nneed = first; /* unreadable: no record, the joiner keeps what its load left */
        }
    }
    if (t->nneed > 1) {
        qsort(t->need, t->nneed, sizeof(*t->need), join_need_cmp);
    }
    uint32_t n = 0; /* each head and each ware of a map once */
    for (uint32_t i = 0; i < t->nneed; i++) {
        if (!n || join_need_cmp(&t->need[n - 1], &t->need[i])) {
            t->need[n++] = t->need[i];
        }
    }
    t->nneed = n;
}
/* One of the joiner's maps against the session's entries [a,b) of it: -1 other wares (or unreadable), else
 * how many amounts differ; write: those take the session's. */
static int join_need_map(unsigned char *map, int had, const join_need_rec *a, const join_need_rec *b,
                         int write) {
    unsigned char *base;
    uint64_t n;
    int differ = 0;
    if (had != (map != NULL) || !join_need_entries(map, &base, &n) || n != (uint64_t)(b - a)) {
        return -1;
    }
    for (uint64_t e = 0; e < n; e++) {
        unsigned char *at = base + 16u * e;
        uint64_t ware;
        int32_t amount;
        const join_need_rec *r = a;
        if (!join_need_entry(at, &ware, &amount)) {
            return -1;
        }
        while (r < b && r->ware != ware) {
            ++r;
        }
        if (r == b) {
            return -1;
        }
        if (r->amount == amount) {
            continue;
        }
        ++differ;
        if (write) {
            uint32_t q0, d8;
            memcpy(&q0, at, 4);
            d8 = (q0 & 0x7fffffffu) ^ (uint32_t)r->amount;
#ifdef JW_PLANT_NEEDAMOUNT
            d8 ^= 1u;
#endif
            memcpy(at + 8, &d8, 4);
        }
    }
    return differ;
}
static void join_admit_need(const join_tables *s, const join_tables *mine) {
    join_need_seen = join_need_filled = join_need_equal = join_need_patched = join_need_apart =
            join_need_missing = 0;
    if (!join_need_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nneed;) {
        const join_need_rec *h = &s->need[i], *part[3];
        uint32_t end = i + 1, kind;
        while (end < s->nneed && s->need[end].portable == h->portable) {
            ++end;
        }
        part[0] = h + 1;
        part[1] = part[0];
        while (part[1] < &s->need[end] && part[1]->which == 1u) {
            ++part[1];
        }
        part[2] = &s->need[end];
        i = end;
        ++join_need_seen;
        unsigned char *o = join_object(join_runtime_of(mine, h->portable)), *maps[2] = {NULL, NULL},
                      valid = 0;
        if (h->which || !join_need_is(o, &kind) || kind != (uint32_t)h->ware ||
            !join_need_state(o, &valid, maps)) {
            ++join_need_missing;
            continue;
        }
        if ((h->flags & 2u) && !maps[0]) { /* nothing asked since the load: the engine's own maps */
            join_need_fill(o);
#ifdef JW_PLANT_NEEDFILL
            join_need_filled += 2u;
#else
            ++join_need_filled;
#endif
            if (!join_need_state(o, &valid, maps)) {
                ++join_need_missing;
                continue;
            }
        }
        int d0 = join_need_map(maps[0], (h->flags & 2u) != 0, part[0], part[1], 0),
            d1 = join_need_map(maps[1], (h->flags & 4u) != 0, part[1], part[2], 0);
        if (d0 < 0 || d1 < 0) {
            ++join_need_apart;
            continue;
        }
        unsigned char want = (unsigned char)(h->flags & 1u);
        if (!d0 && !d1 && (valid != 0) == (want != 0)) {
            ++join_need_equal;
            continue;
        }
        join_need_map(maps[0], (h->flags & 2u) != 0, part[0], part[1], 1);
        join_need_map(maps[1], (h->flags & 4u) != 0, part[1], part[2], 1);
        if ((valid != 0) != (want != 0)) {
            memcpy(o + JOIN_NEED_VALID, &want, 1);
        }
        ++join_need_patched;
    }
}
#endif
