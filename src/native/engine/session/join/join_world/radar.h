#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: GRAV, GRAVC, GRAVS (version 11) and the GRAVP capture (version 12). Included by
 * session/join/join_world.h only. */

/* ---- GRAV, GRAVC, GRAVS (version 11) ---- */

/* The Gravidar unit table and its units as determinism/scripts/radar/gravidar_digest.h reads them, captured
 * under the bucket lock and the unit's lock; nothing is written. What cannot be read is counted (grav_cap)
 * and does not fail the save. */
#define JOIN_GRAV_WORKER 0x6cf1650u
#define JOIN_GRAV_WORKER_VT 0x2c68860u
#define JOIN_GRAV_ACTIVE_VT 0x2c67610u
#define JOIN_GRAV_PASSIVE_VT 0x2c67660u
#define JOIN_GRAV_PASSIVE_BYTES 0x68u
#define JOIN_GRAV_BUCKETS 256u
#define JOIN_GRAV_NODES 400000u
#define JOIN_GRAV_CONTACTS_MAX 65536u
#define JOIN_GRAV_SECTOR_VT 0x2b1ea48u
#define JOIN_GRAV_LOOKUP 0x10b2dc0u
/* in Rust: session/join/join_world/state.rs */
static unsigned char *join_grav_worker_test; /* tests: a synthetic worker */
/* in Rust: native_calls.rs */
static void join_grav_lock_native(void *cs, int enter) {
    if (enter) {
        EnterCriticalSection((CRITICAL_SECTION *)cs);
    } else {
        LeaveCriticalSection((CRITICAL_SECTION *)cs);
    }
}
typedef void (*join_grav_lock_fn)(void *, int);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_grav_lock_fn join_grav_lock = join_grav_lock_native; /* tests: no locks */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static void *join_grav_lookup_native(void *worker, uint64_t runtime) {
#ifdef JW_PLANT_R10_LOOKUP
    runtime = (uint32_t)runtime;
#endif
    return ((void *(*)(void *, uint64_t))(void *)(X4P(JOIN_GRAV_LOOKUP)))(worker, runtime);
}
typedef void *(*join_grav_lookup_fn)(void *, uint64_t);
/* in Rust: session/join/join_world/state.rs */
static join_grav_lookup_fn join_grav_lookup = join_grav_lookup_native;
/* in Rust: session/join/join_world/radar_capture.rs */
static unsigned char *join_grav_worker(void) {
    unsigned char *w = join_grav_worker_test;
    uintptr_t vtable = 0;
    if (!w && !join_read(X4P(JOIN_GRAV_WORKER), &w, 8)) {
        return NULL;
    }
    return w && join_read(w, &vtable, 8) && vtable == (uintptr_t)X4P(JOIN_GRAV_WORKER_VT) ? w : NULL;
}
static int join_grav_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_grav_rec *)a)->portable, y = ((const join_grav_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_gravc_cmp(const void *a, const void *b) {
    const join_gravc_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->list != y->list) {
        return x->list < y->list ? -1 : 1;
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
/* A vector {begin, end, capacity} of 8-byte entries at at: 1 with *n and *begin, 0 unreadable or implausible.
 */
static int join_grav_vector(const unsigned char *at, uintptr_t *begin, uint64_t *n) {
    uintptr_t v[3];
    if (!join_read(at, v, sizeof(v)) || v[1] < v[0] || v[2] < v[1] || ((v[1] - v[0]) & 7u) ||
        ((v[2] - v[0]) & 7u) || (!v[0] && (v[1] || v[2])) || (v[1] - v[0]) / 8u > JOIN_GRAV_CONTACTS_MAX) {
        return 0;
    }
    *begin = v[0];
    *n = (v[1] - v[0]) / 8u;
    return 1;
}
/* native_gate_join_grav_dead: the joiner's radar lists keep the session's destroyed contacts
 * (JOIN_GRAVC_DEAD) for the next scan to remove: by runtime ID, also when the destroyed object still has its name in
 * the save's table (the joiner has no object of that name and left the contact out). Status grav_dead=on:captured:written. */
static int join_grav_dead_on;
static uint64_t join_grav_ids[JOIN_GRAV_CONTACTS_MAX];
static uint32_t join_grav_ccap;
/* in Rust: session/join/join_world/radar_capture.rs */
/* One list of a unit into GRAVC (the session's order) and its count. 0: unreadable (counted, the record keeps
 * what was read). */
static int join_grav_list(join_tables *t, join_grav_rec *r, unsigned list, const unsigned char *at) {
    uintptr_t begin = 0;
    uint64_t n = 0;
    if (!at) {
        return 1;
    }
    if (!join_grav_vector(at, &begin, &n) ||
        (n && !join_read((void *)begin, join_grav_ids, (size_t)n * 8u))) {
        return 0;
    }
    for (uint64_t i = 0; i < n; i++) {
        unsigned klass;
        join_gravc_rec c;
        memset(&c, 0, sizeof(c));
        c.portable = r->portable;
        c.list = list;
        c.index = (uint32_t)i;
        const int dead = join_grav_ids[i] && !join_object(join_grav_ids[i]);
        c.contact = join_grav_ids[i] && !dead ? join_key(join_grav_ids[i], &klass) : 0;
        if (dead) {
            c.contact = join_grav_ids[i];
            c.flags = JOIN_GRAVC_DEAD;
            ++join_cap.grav_dead;
        } else if (!c.contact) {
            c.flags = JOIN_GRAVC_UNMAPPED;
        }
        if (!JOIN_PUSH(t->gravc, t->ngravc, join_grav_ccap, c)) {
            return 0;
        }
    }
    r->count[list] = (uint32_t)n;
    return 1;
}
static uint32_t join_grav_cap_units;

/* ---- GRAVP: the published poses the radar reads (version 12) ---- */

/* the component view cache: one block per view, its parent first, its pose pointer at +0x28 */
#define JOIN_VIEW_SLOTS 0xe0u
#define JOIN_VIEW_POSE 0x28u
/* in Rust: session/join/join_world/state.rs */
static unsigned char **join_gravp_objects;
static uint32_t join_gravp_nobjects, join_gravp_ocap, join_gravp_cap;
/* in Rust: session/join/join_world/radar_capture.rs */
static int join_ptr_cmp(const void *a, const void *b) {
    uintptr_t x = (uintptr_t)*(unsigned char *const *)a, y = (uintptr_t)*(unsigned char *const *)b;
    return x < y ? -1 : x > y;
}
/* in Rust: session/join/join_world/shapes_census.rs */
static int join_gravp_cmp(const void *a, const void *b) {
    const join_gravp_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    return x->rel < y->rel ? -1 : x->rel > y->rel;
}
/* in Rust: session/join/join_world/radar_capture.rs */
static uint32_t join_view_index(void) {
    uint32_t v = 0;
    return join_read(X4P(JOIN_VIEW_INDEX), &v, 4) && v < 2u ? v : 0u;
}
/* The radar's objects and their ancestors below the sector (deduplicated), both views' poses relative to the
 * current view. */
static void join_capture_gravp(join_tables *t) {
    const uint32_t cur = join_view_index();
    if (join_gravp_nobjects > 1) {
        qsort(join_gravp_objects, join_gravp_nobjects, sizeof(*join_gravp_objects), join_ptr_cmp);
    }
    join_gravp_cap = 0;
    for (uint32_t i = 0; i < join_gravp_nobjects; i++) {
        if (i && join_gravp_objects[i] == join_gravp_objects[i - 1]) {
            continue;
        }
        unsigned char *link = join_gravp_objects[i];
        uint64_t key = 0;
        unsigned klass;
        uint64_t runtime = 0;
        if (!join_read(link + 8, &runtime, 8) || !runtime || !(key = join_key(runtime, &klass))) {
            ++join_cap.grav_unmapped;
            continue;
        }
        for (uint32_t rel = 0; rel < 2u; rel++) {
            join_gravp_rec r;
            memset(&r, 0, sizeof(r));
            unsigned char *pose = NULL;
            r.portable = key;
            r.rel = rel;
            if (!join_read(link + JOIN_VIEW_SLOTS + (size_t)(cur ^ rel) * 0x80u + JOIN_VIEW_POSE, &pose, 8)) {
                ++join_cap.grav_fault;
                continue;
            }
            if (pose) {
                if (join_read(pose, r.pose, sizeof(r.pose))) {
                    r.flags = JOIN_GRAVP_PRESENT;
                } else {
                    ++join_cap.grav_fault;
                    continue;
                }
            }
            if (!JOIN_PUSH(t->gravp, t->ngravp, join_gravp_cap, r)) {
                ++join_cap.grav_fault;
                break;
            }
        }
    }
    free(join_gravp_objects);
    join_gravp_objects = NULL;
    join_gravp_nobjects = join_gravp_ocap = 0;
    if (t->ngravp) {
        qsort(t->gravp, t->ngravp, sizeof(*t->gravp), join_gravp_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->ngravp; i++) {
            if (k && !join_gravp_cmp(&t->gravp[k - 1], &t->gravp[i])) {
                continue;
            }
            t->gravp[k++] = t->gravp[i];
        }
        t->ngravp = k;
    }
}
/* A unit's owner and its ancestors below the sector into the list GRAVP walks. */
static void join_gravp_note(unsigned char *object) {
    for (unsigned depth = 0; object && depth < 8u; depth++) {
        uintptr_t vtable = 0;
        if (!join_read(object, &vtable, 8) || vtable == (uintptr_t)X4P(JOIN_GRAV_SECTOR_VT)) {
            break;
        }
        if (!JOIN_PUSH(join_gravp_objects, join_gravp_nobjects, join_gravp_ocap, object)) {
            return;
        }
        if (!join_read(object + JOIN_PARENT, &object, 8)) {
            return;
        }
    }
}
#endif
