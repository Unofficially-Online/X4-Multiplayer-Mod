#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: NAV, NAVT and KEYS (version 3); PATH's and REGION's offsets and PATH's shape check
 * (version 4). Included by session/join/join_world.h only. */

/* ---- NAV, NAVT, KEYS (version 3) ---- */

/* in Rust: session/join/join_world/nav_capture.rs */
static uint64_t join_nav_key(uint64_t runtime) {
    unsigned klass;
    return runtime ? join_key(runtime, &klass) : 0;
}
/* NAVT: the banks' vectors NAV leaves out, x, y and z lanes by role (the w lanes are left out as in NAV).
 * A load leaves a default there where the session moves a value each step. */
#define JOIN_NAVT_FROM 0x60u
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_navt_written, join_navt_equal, join_navt_missing;
/* in Rust: session/join/join_world/nav_capture.rs */
static int join_navt_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_navt_rec *)a)->portable, y = ((const join_navt_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* The due of the probe of the ship `portable` is the session's, no longer the one its load drew: the ship had
 * its first guidance call, or nobody sets it anew. */
/* in Rust: session/join/join_world/nav_capture.rs */
static int join_nav_probe_set(uint64_t portable) {
    for (unsigned i = 0; nav_probe_armed && i < NAV_PROBE_TABLE; i++) {
        if (nav_probe_table[i] == portable) {
            return 1;
        }
    }
    return !nav_probe_armed;
}
/* A navigation controller as NAV holds it: the census's fields by role, references as portable IDs; with
 * tail, its NAVT record too. 0 with join_fault naming the object. */
static int join_nav_capture(unsigned char *object, unsigned char *controller, uint64_t runtime,
                            uint64_t portable, join_nav_rec *r, join_navt_rec *tail) {
    world_nav_snapshot n;
    const char *why = "nav";
    uint32_t cursor = 0;
    memset(r, 0, sizeof(*r));
    r->portable = portable;
    if (tail) {
        memset(tail, 0, sizeof(*tail));
        tail->portable = portable;
    }
    if (!world_nav_take(join_read, (uintptr_t)image, (uintptr_t)object, (uintptr_t)controller, runtime, &n,
                        &why)) {
        return join_note("nav,id=%llx,why=%s", (unsigned long long)portable, why);
    }
    world_nav_resolve(&n, join_nav_key);
    memcpy(&cursor, n.nav + 8, 4);
    if (cursor > 2) {
        return join_note("nav,id=%llx,why=cursor,cursor=%u", (unsigned long long)portable, cursor);
    }
    memcpy(&r->refresh, n.nav, 8);
    memcpy(&r->params_due, n.nav + 12, 8);
    r->params_on = n.nav[20];
    r->relation = cursor == 2 ? 2u : cursor == n.links.read ? 0u : 1u;
    if (!join_read((void *)(n.links.commands + JOIN_NAV_PROBE_DUE), &r->probe_due, 8) ||
        !join_read((void *)(n.links.commands + JOIN_NAV_PROBE_ON), &r->probe_on, 1)) {
        return join_note("nav,id=%llx,why=probe", (unsigned long long)portable);
    }
    /* A probe that is off keeps a due of its own process, read only when it is re-armed: not carried. Nor is
     * the due of a ship that was never guided yet: X4 drew it while it loaded, and the first call sets it anew
     * (nav_cadence). */
    if (!r->probe_on || !join_nav_probe_set(portable)) {
        r->probe_due = 0;
    }
    for (unsigned role = 0; role < 2; role++) {
        const unsigned p = role ? n.links.write : n.links.read;
        const unsigned char *bank = n.banks[p];
        join_nav_bank *b = &r->bank[role];
        if (tail) {
            for (unsigned v = 0; v < JOIN_NAVT_VECTORS; v++) {
                memcpy(tail->xyz[role] + 3 * v, bank + JOIN_NAVT_FROM + 16 * v, 12);
            }
        }
        uint64_t refs[2];
        memcpy(refs, bank + 0xb0, 16);
        for (unsigned v = 0; v < 6; v++) {
            memcpy(b->xyz + 3 * v, bank + 16 * v, 12);
        }
        for (unsigned j = 0; j < 2; j++) {
            b->ref[j] = n.bank_saved[p][j];
            if (refs[j] && !b->ref[j]) {
                r->flags |= (uint8_t)(1u << (3 * role + j));
            }
        }
        memcpy(&b->eta, bank + 0x150, 8);
        memcpy(&b->mode, bank + 0xcc, 4);
        b->arrived = bank[0x159];
        b->notified = bank[0x15a];
        b->layer = bank[0x15b];
        b->pending_state = n.states[p];
        b->pending_ref = n.saved[p];
        b->pending_count = n.pending[p][1];
        if (n.states[p] == WORLD_NAV_UNKNOWN) {
            r->flags |= (uint8_t)(1u << (3 * role + 2));
        }
    }
    return 1;
}
static int join_key_cmp(const void *a, const void *b) {
    const join_key_rec *x = a, *y = b;
    if (x->table != y->table) {
        return x->table < y->table ? -1 : 1;
    }
    return x->key < y->key ? -1 : x->key > y->key;
}
/* KEYS: the first-call tables of the armed gate modules, sorted by (table, key). 0 with join_fault set. */
static int join_capture_keys(join_tables *t) {
    uint32_t cap = 0;
    if (attention_all_armed) {
        for (unsigned i = 0; i < ATTENTION_ALL_TABLE; i++) {
            if (attention_all_table[i]) {
                join_key_rec k = {attention_all_table[i], JOIN_KEYS_ATTENTION_ALL, 0};
                if (!JOIN_PUSH(t->keys, t->nkeys, cap, k)) {
                    return join_note("memory");
                }
            }
        }
    }
    if (nav_probe_armed) {
        for (unsigned i = 0; i < NAV_PROBE_TABLE; i++) {
            if (nav_probe_table[i]) {
                join_key_rec k = {nav_probe_table[i], JOIN_KEYS_NAV_PROBE, 0};
                if (!JOIN_PUSH(t->keys, t->nkeys, cap, k)) {
                    return join_note("memory");
                }
            }
        }
    }
    if (nav_params_armed) {
        for (unsigned i = 0; i < NAV_PROBE_TABLE; i++) {
            if (nav_params_table[i]) {
                join_key_rec k = {nav_params_table[i], JOIN_KEYS_NAV_PARAMS, 0};
                if (!JOIN_PUSH(t->keys, t->nkeys, cap, k)) {
                    return join_note("memory");
                }
            }
        }
    }
    for (unsigned a = 0; a < ACTOR_CAPACITY; a++) {
        for (unsigned which = 0; which < 2; which++) {
            /* A slot whose object is gone carries nothing. A live actor without a portable ID refuses. */
            if (!(which ? nav_initialized[a] : attention_initialized[a]) || !actor_ids[a]) {
                continue;
            }
            unsigned klass;
            uint64_t key = join_key(actor_ids[a], &klass);
            if (!key) {
                return join_note("keys,actor=%u,why=%s", a + 1, which ? "nav" : "attention");
            }
            join_key_rec k = {key, which ? JOIN_KEYS_NAV_ACTOR : JOIN_KEYS_ATTENTION_ACTOR, a + 1};
            if (!JOIN_PUSH(t->keys, t->nkeys, cap, k)) {
                return join_note("memory");
            }
        }
    }
    if (t->nkeys) {
        qsort(t->keys, t->nkeys, sizeof(*t->keys), join_key_cmp);
    }
    for (uint32_t i = 1; i < t->nkeys; i++) {
        if (!join_key_cmp(&t->keys[i], &t->keys[i - 1])) {
            return join_note("keys_duplicate,table=%u,key=%llx", t->keys[i].table,
                             (unsigned long long)t->keys[i].key);
        }
    }
    return 1;
}
static int join_shield_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_shield_rec *)a)->portable, y = ((const join_shield_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_nav_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_nav_rec *)a)->portable, y = ((const join_nav_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_attn_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_attn_rec *)a)->portable, y = ((const join_attn_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* ---- PATH and REGION: offsets and the shape check (version 4) ---- */

/* PATH carries the pathing manager's batches and its new-agent list, members by their owner's portable ID.
 * REGION carries every hazard region's damage field times. The savers are in pathing.h. */
#define JOIN_PATH_MANAGER PATH_DET_MANAGER /* g_PathingManager */
#define JOIN_PATH_DONE 0x10u /* semaphore: Run releases it after a wake, WaitAndSwapBuffers waits for it */
#define JOIN_PATH_WAKE 0x18u /* semaphore: MoveWorker::Run releases it at a frame's start */
#define JOIN_PATH_STATE 0x84u /* int: 2 while the pathing thread's loop runs */
#define JOIN_PATH_WAITED 0x88u /* byte: 0 from a pass's release until WaitAndSwapBuffers waited for it */
#define JOIN_PATH_PENDING 0x170u /* the new-agent list: its count, then its sentinel */
#define JOIN_PATH_VECTORS 0x180u /* the two batch vectors {begin, end, capacity} */
#define JOIN_PATH_NEXT 0x1b8u /* AssignAgentToBatch's round-robin index of vector 0; vector 1's follows */
#define JOIN_PATH_TIME 0x200u /* the last wake's game time */
/* byte: the next wake runs no pass; every wake clears it */
#define JOIN_PATH_SKIP 0x208u
#define JOIN_PATH_BATCH 0x20u /* a batch: +0 flag byte, +8 count, +0x10 sentinel, +0x18 cursor */
#define JOIN_PATH_BATCHES_MAX 4096u
#define JOIN_PATH_LIST_MAX 1000000u
/* U::Region (determinism/random/region_rng.h) */
#define JOIN_REGION_VTABLE 0x2b2ad60u
/* The structure of a PATH section: the two vector records, each one's batches, each batch's members, the new
 * agents. Positions run on; a member has a portable ID exactly when its local flag is clear; a cursor lies
 * inside a non-empty batch, or on the sentinel (index 0) of an empty one. 0: not a PATH section. */
/* in Rust: session/join/join_world/shapes_flight.rs */
static int join_path_shape(const join_path_rec *r, uint32_t n) {
    uint32_t i = 0, batches[2];
    for (unsigned v = 0; v < 2; v++, i++) {
        if (i >= n || r[i].kind != JOIN_PATH_KIND_MANAGER || r[i].vector != v || r[i].position ||
            r[i].portable || r[i].flags || r[i].batch > JOIN_PATH_BATCHES_MAX ||
            (r[i].batch ? r[i].value >= r[i].batch : r[i].value != 0)) {
            return 0;
        }
        batches[v] = r[i].batch;
    }
    const uint32_t first = i;
    for (unsigned v = 0; v < 2; v++) {
        for (uint32_t b = 0; b < batches[v]; b++, i++) {
            if (i >= n || r[i].kind != JOIN_PATH_KIND_BATCH || r[i].vector != v || r[i].batch != b ||
                r[i].portable || r[i].flags > 255u || r[i].value > JOIN_PATH_LIST_MAX ||
                (r[i].value ? r[i].position >= r[i].value : r[i].position != 0)) {
                return 0;
            }
        }
    }
    uint32_t at = first;
    for (unsigned v = 0; v < 2; v++) {
        for (uint32_t b = 0; b < batches[v]; b++, at++) {
            for (uint32_t p = 0; p < r[at].value; p++, i++) {
                if (i >= n || r[i].kind != JOIN_PATH_KIND_MEMBER || r[i].vector != v || r[i].batch != b ||
                    r[i].position != p || r[i].value || (r[i].flags & ~JOIN_PATH_LOCAL) ||
                    (r[i].portable == 0) != ((r[i].flags & JOIN_PATH_LOCAL) != 0)) {
                    return 0;
                }
            }
        }
    }
    for (uint32_t p = 0; i < n; p++, i++) {
        if (r[i].kind != JOIN_PATH_KIND_PENDING || r[i].vector || r[i].batch || r[i].position != p ||
            r[i].value || (r[i].flags & ~JOIN_PATH_LOCAL) ||
            (r[i].portable == 0) != ((r[i].flags & JOIN_PATH_LOCAL) != 0)) {
            return 0;
        }
    }
    return 1;
}
#endif
