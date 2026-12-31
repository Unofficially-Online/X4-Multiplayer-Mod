/* Nav octrees, part: X4's build, request, invalidation and lookup. */

/* ---- X4's build, request, invalidation and lookup ---- */

/* Builder thread: pops under the module's lock (see the join). */
static uint64_t noct_pop_with(noct_pop_fn original, void *cache, uint8_t *flag) {
    if (!noct_lock_ready) {
        return original(cache, flag);
    }
    noct_test_sleep();
    EnterCriticalSection(&noct_lock);
    uint64_t id = noct_pop_next(original, cache, flag);
    noct_building = 0; /* the one before is built */
    if (id) {
        noct_held = 1;
        noct_deferred = 0;
        ++noct_pops;
        noct_ctx.pop_serial = noct_serial;
        noct_held_id = id;
        noct_held_flag = *flag & 1u;
        noct_bloom_mark(id);
    } else {
        noct_held = 0;
    }
    LeaveCriticalSection(&noct_lock);
    return id;
}
/* The builder thread is through with a dropped request: X4's loop takes the next one. Under noct_lock. */
static uint8_t noct_unwanted_end(void) {
    noct_busy = noct_held = noct_deferred = 0;
    noct_building = 0;
    noct_ctx.valid = 0;
    noct_tls_unwanted = 0;
    ++noct_snap_unwanted;
    return 1;
}
/* The octree a build found there is this PC's own, or was one that has been given up since the build began. Under the
 * lock. */
static int noct_is_owns(const void *octree) {
    const int at = octree ? noct_hidden_find(octree) : -1;
    return octree && ((at >= 0 && noct_hidden[at].due == NOCT_OWN) || noct_tls_given != noct_own_given);
}
/* What was just worked out for the request key is of a model's parts no other PC has, or some were given up since. Under
 * the lock. */
static int noct_model_of_ones(uint64_t key) {
    const uint64_t model = noct_model_building(key);
    const unsigned i = model ? noct_model_find(model) : NOCT_MODELS;
    return model && ((i < NOCT_MODELS && noct_origins[i].own) || noct_tls_given != noct_own_given);
}
/* Builder thread: in 'sync' a build waits while the builds are closed; in
 * 'deadline' it carries its record into the octree hook. */
static uint8_t noct_build_with(noct_build_fn original, void *cache, uint64_t id, uint32_t flag) {
    if (!noct_lock_ready) {
        return original(cache, id, flag);
    }
    int joined = 0;
    uint64_t key = id * 2 + (flag & 1);
    EnterCriticalSection(&noct_lock);
    if (noct_mode == NOCT_SYNC && noct_closed) {
        ++noct_waited;
        while (noct_closed) {
            LeaveCriticalSection(&noct_lock);
            WaitForSingleObject(noct_open, INFINITE);
            EnterCriticalSection(&noct_lock);
        }
    }
    noct_busy = 1;
    joined = noct_joining;
    if (noct_mode >= NOCT_DEADLINE) {
        noct_record *r = noct_find(key);
        noct_building = r && r->state == NOCT_R_REQUESTED ? key : 0;
        noct_tls_own = r && noct_is_own(r);
        noct_tls_given = noct_own_given;
        noct_ctx = (noct_context){.key = key,
                                  .gen = r ? r->gen : 0,
                                  .serial = noct_ctx.pop_serial,
                                  .pop_serial = noct_ctx.pop_serial,
                                  .has = r != NULL,
                                  .valid = 1,
                                  .built = 0,
                                  .existing = NULL};
        if (noct_unwanted(key)) {
            const uint8_t done = noct_unwanted_end();
            LeaveCriticalSection(&noct_lock);
            return done;
        }
    }
    LeaveCriticalSection(&noct_lock);
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    uint8_t result = original(cache, id, flag);
    QueryPerformanceCounter(&t1);
    QueryPerformanceFrequency(&frequency);
    uint64_t us = noct_us(t0, t1, frequency);
    EnterCriticalSection(&noct_lock);
    if (noct_tls_unwanted) { /* dropped while it was worked out: X4 got no octree and answers 0 */
        result = noct_unwanted_end();
        LeaveCriticalSection(&noct_lock);
        return result;
    }
    noct_busy = 0;
    if (result) {
        noct_building = 0;
        noct_held = 0;
        noct_deferred = 0;
        ++noct_builds;
        noct_build_us += us;
        if (us > noct_max_build_us) {
            noct_max_build_us = us;
        }
        if (joined) {
            ++noct_join_builds;
        } else {
            ++noct_free_builds;
        }
        if (noct_mode >= NOCT_DEADLINE) {
            noct_record *r = noct_find(key);
            if (r && noct_ctx.has && r->gen == noct_ctx.gen) {
                r->us = us;
                if (!noct_ctx.built && r->state == NOCT_R_REQUESTED && !noct_is_own(r) &&
                    noct_is_owns(noct_ctx.existing)) {
                    noct_meet(key); /* it is of parts no other PC has: the next join asks again */
                } else if (!noct_ctx.built &&
                           (r->state == NOCT_R_REQUESTED || (r->state == NOCT_R_NOOP && noct_is_own(r)))) {
                    r->state = NOCT_R_NOOP;
                    r->octree = noct_ctx.existing;
                }
            }
            noct_note_ready(key);
        } else {
            LONG64 at = InterlockedIncrement64(&noct_rows) - 1;
            noct_ring[(uint64_t)at % NOCT_RING] = (noct_row){.tick = noct_frame(),
                                                             .id = id,
                                                             .us = us,
                                                             .due = 0,
                                                             .index = 0,
                                                             .content = 0,
                                                             .cells = 0,
                                                             .flag = (uint8_t)flag,
                                                             .joined = (uint8_t)joined,
                                                             .snapshot = (uint8_t)noct_tls_snapshot};
        }
    } else { /* the thread keeps it and tries again: a request meanwhile (noct_building) would build it twice */
        noct_deferred = 1;
        ++noct_deferrals;
    }
    noct_ctx.valid = 0;
    LeaveCriticalSection(&noct_lock);
    return result;
}
/* FNV-1a over an octree's content (header fields and its cell array). */
static uint64_t noct_content(const unsigned char *octree, uint64_t *cells) {
    uint64_t h = 0xcbf29ce484222325ull;
    unsigned char head[0x18], level = 0;
    const unsigned char *begin = NULL, *end = NULL;
    *cells = 0;
    if (!created_read(octree + 0x10, head, 0x14) ||
        !created_read(octree + X4_OFF_NAV_OCTREE_DEPTH, &level, 1) ||
        !created_read(octree + X4_OFF_NAV_OCTREE_CELLS, &begin, 8) ||
        !created_read(octree + X4_OFF_NAV_OCTREE_CELLS_END, &end, 8) || end < begin) {
        return 0;
    }
    head[0x14] = level;
    for (unsigned i = 0; i < 0x15; i++) {
        h ^= head[i];
        h *= 0x100000001b3ull;
    }
    uint64_t bytes = (uint64_t)(end - begin);
    if (bytes > (64ull << 20)) {
        return 0;
    }
    *cells = bytes / 12;
    unsigned char *chunk = noct_hash_buffer;
    for (uint64_t at = 0; at < bytes;) {
        size_t n = bytes - at > NOCT_CHUNK_BYTES ? NOCT_CHUNK_BYTES : (size_t)(bytes - at);
        if (!created_read(begin + at, chunk, n)) {
            return 0;
        }
        for (size_t i = 0; i < n; i++) {
            h ^= chunk[i];
            h *= 0x100000001b3ull;
        }
        at += n;
    }
    return h | 1u;
}
/* Inside a build ('deadline', 'agreed'): the octree just made, hidden until its record shows. The builder
 * thread, or a join's inline build. */
static void *noct_octree_with(noct_octree_fn original, void *builder) {
    void *octree = noct_snap_octree(original, builder);
    if (noct_tls_unwanted) {
        return NULL; /* without parts */
    }
    if (!octree || !noct_ctx.valid || !noct_lock_ready) {
        return octree;
    }
    uint64_t cells = 0, content = noct_content(octree, &cells); /* outside the lock: the cells may be many */
    EnterCriticalSection(&noct_lock);
    uint64_t key = noct_ctx.key, id = key >> 1;
    if (noct_unwanted(key)) { /* it stays allocated: the store of shapes may hold it */
        noct_tls_unwanted = 1;
        LeaveCriticalSection(&noct_lock);
        return NULL;
    }
    noct_record *r = noct_find(key);
    const int given_up = noct_tls_own && (!r || r->gen != noct_ctx.gen); /* everybody's comes from other parts */
    const int of_ones = r && noct_is_live(r) && !noct_is_own(r) && noct_model_of_ones(key);
    if (given_up || of_ones) {
        ++noct_own_thrown;
        if (of_ones) {
            noct_meet(key); /* the next join gives those parts up and asks again */
        }
        noct_tls_unwanted = 1;
        LeaveCriticalSection(&noct_lock);
        return NULL;
    }
    noct_ctx.built = 1;
    noct_model_made(key, content, cells);
    if (r) {
        r->content = content;
        r->cells = cells;
        r->snapshot = (uint8_t)noct_tls_snapshot;
    }
    if (noct_invalidated_since(id, noct_ctx.serial) || (noct_ctx.has && (!r || r->gen != noct_ctx.gen))) {
        /* Popped before an invalidation that drops it natively: hidden unless a newer record takes it. */
        ++noct_stale;
        if (r && r->state == NOCT_R_VISIBLE) {
            noct_show(octree, key);
        } else if (r && (r->state == NOCT_R_BUILT || r->state == NOCT_R_NOOP)) {
            r->octree = octree;
            noct_hide(octree, r->due, key);
        } else {
            noct_hide(octree, NOCT_NEVER, key);
        }
    } else if (r &&
               r->state !=
                       NOCT_R_VISIBLE) { /* its record (also one opened while a build begun before it ran) */
        r->state = NOCT_R_BUILT;
        r->octree = octree;
        noct_hide(octree, noct_is_own(r) && !noct_model_is_own(key) ? NOCT_NEVER : r->due, key);
    } else if (
            !r &&
            noct_join_marked(
                    key)) { /* a hot joiner: a key the session held hidden had no octree at the admission */
        noct_hide(octree, NOCT_NEVER, key);
        ++noct_join_marked_hides;
    } else { /* shown already, or asked before arming */
        noct_show(octree, key);
        noct_shape_put(key, content);
        if (!r) {
            ++noct_unrecorded;
        }
    }
    LeaveCriticalSection(&noct_lock);
    return octree;
}
/* MoveWorker (and lookups): a request opens its record before the native request. X4 is not asked for the
 * octree its builder thread is working on, or keeps because X4 refused the build: it would build it once more
 * from nothing. */
static void noct_request_with(noct_request_fn original, void *cache, uint64_t id, uint32_t flag) {
    int building = 0, met = 0;
    if (noct_installed && noct_lock_ready && (noct_deadline() || noct_snapshot)) {
        const int own = id && noct_mode == NOCT_AGREED && noct_alone(NULL, id);
        EnterCriticalSection(&noct_lock);
        if (noct_deadline()) {
            const noct_record *r = id ? noct_find(id * 2 + (flag & 1u)) : NULL;
            met = !own && r && noct_is_own(r);
            const int later = !met && noct_shape_ask(id * 2 + (flag & 1u)); /* a station: the join sees whether it is another */
            if (met) {
                noct_meet(r->key);
            } else {
                noct_note_request_of(id, flag, own);
            }
            building = id && noct_building == id * 2 + (flag & 1u);
            noct_asks_held += building && noct_deferred;
            building |= later;
        }
        if (!met) {
            noct_snap_note(id, flag);
        }
        LeaveCriticalSection(&noct_lock);
    }
    if (!building && !met) {
        original(cache, id, flag);
    }
}
/* What stands for the object in the question whose it is: itself. Another build's invalidation is handed the ID alone, and there
 * object is only a pair of ours that has it at +8: NULL, and it is looked for by that ID. */
#ifndef NOCT_STAYS_OBJECT
#define NOCT_STAYS_OBJECT(object) (object)
#endif
/* The object leaves the physics only because another PC works the place out, or its owner has flown on: 1, and it keeps its
 * octrees, its requests and their numbers, as on the PCs where it stays in the physics (own.h). The same where something of a
 * station comes or goes while another PC works the place out, or a moment after its sector was opened: here it is not in the
 * physics, or not yet, and its parts are looked at together with the others when all have it there (shapes.h). Until then the
 * one who works it out tells what is new, but not from the sector's hand-over on: then he waits, too. Without the lock. */
static int noct_stays(void *object, unsigned site) {
    uint64_t id = 0;
    if (noct_mode != NOCT_AGREED || noct_apart || !noct_installed || !noct_lock_ready || !object ||
        !created_read((unsigned char *)object + 8, &id, 8) || !id) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    int has = 0;
    for (uint64_t key = id * 2; noct_bloom_maybe(id) && key <= id * 2 + 1; key++) { /* what is this PC's own goes */
        const noct_record *r = noct_find(key);
        has |= r && !noct_is_own(r);
    }
    LeaveCriticalSection(&noct_lock);
    const int whose = has ? noct_whose(NOCT_STAYS_OBJECT(object), id) : 0, leaves = site == NOCT_SITE_LEAVES;
    if (!(whose & (leaves ? 1 : (2 | NOCT_RESTS)))) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    noct_own_stays += leaves;
    for (uint64_t key = id * 2; !leaves && key <= id * 2 + 1; key++) {
        noct_shape_ask(key);
    }
    LeaveCriticalSection(&noct_lock);
    return 1;
}
/* The invalidation drops the object's octrees and requests natively; its
 * records go after it, and builds popped before it become stale. */
static void noct_invalidate_with(noct_invalidate_fn original, unsigned site, void *object) {
    if ((site == NOCT_SITE_LEAVES || site == NOCT_SITE_TAIL) && noct_stays(object, site)) {
        return;
    }
    original(object);
    uint64_t id = 0;
    if (!noct_installed || !noct_lock_ready || !(noct_deadline() || noct_snapshot) || !object ||
        !created_read((unsigned char *)object + 8, &id, 8) || !id) {
        return;
    }
    EnterCriticalSection(&noct_lock);
    noct_unmeet(id);
    if (noct_absent_count) { /* every PC has thrown its octree away, or does so when it hears of the change */
        unsigned klass = WORLD_KEY_NONE;
        const uint64_t portable = world_identity_key(id, &klass);
        (void)noct_was_absent(portable, klass, 0);
        (void)noct_was_absent(portable, klass, 1);
    }
    if (!noct_bloom_maybe(id)) {
        ++noct_invalidations;
        LeaveCriticalSection(&noct_lock);
        return;
    }
    if (noct_snapshot && noct_snap_count) {
        noct_snap_drop(id);
    }
    if (!noct_deadline()) {
        ++noct_invalidations;
        LeaveCriticalSection(&noct_lock);
        return;
    }
    int kept = noct_held && noct_held_id == id; /* a build popped before this invalidation becomes stale */
    if (noct_building >> 1 == id) {
        noct_building = 0; /* the next request needs a build of its own */
    }
    if (noct_record_count) {
        for (unsigned flag = 0; flag < 2; flag++) {
            noct_record *r = noct_find(id * 2 + flag);
            if (r) {
                noct_look_note(id, site, flag, 0, NOCT_L_INVALIDATED);
                noct_erase(r);
                kept = 1;
            }
            noct_shape_drop(id * 2 + flag);
        }
    }
    ++noct_invalidations;
    if (kept) {
        ++noct_serial;
        noct_invals[noct_inval_count % NOCT_INVALS] = (noct_inval){id, noct_serial};
        ++noct_inval_count;
    }
    LeaveCriticalSection(&noct_lock);
}
static unsigned nlh_scope(void); /* determinism/navigation/nav_local_hold.h */
/* The ask flag X4 may act on. A missing octree is asked for by the simulation only: what this PC's own HUD, camera or
 * picture asks for would take a place in the list every PC shares, on this PC alone. The display reads what is there.
 * The step of an agreed click runs inside X4's UI move on every PC: its asks are taken away too, on all PCs alike. */
static uint32_t noct_asks(uint32_t ask) {
    if (!(ask & 0xffu) || !noct_deadline() || !nlh_scope()) {
        return ask;
    }
    EnterCriticalSection(&noct_lock);
    ++noct_view_asks;
    LeaveCriticalSection(&noct_lock);
    return ask & ~0xffu;
}
/* The octree that is hidden here at 'at', found for the request key, is one the other PCs find as well: what its station had
 * before it changed under its owner, while the new one is built (shapes.h noct_shape_renew), or what this PC alone lacked
 * (told.h noct_told_late). r: the key's record. Under the lock. */
static int noct_others_have(int at, const noct_record *r, uint64_t key) {
    const noct_shape *s = noct_shape_find(key);
    return r && (r->index == NOCT_LATE ||
                 (s && s->all_had && r->state == NOCT_R_REQUESTED && noct_hidden[at].key == key));
}
/* A ship that is flown on through steps it missed (navigation/path_parallel/alone.rs) flies in a phase of the UI, too, and its
 * ask is taken away with the others; where it found no octree, that is counted (sown_cu_no_octree). */
#ifdef X4_RUST_BRIDGE
extern void x4ppar_lacks_octree(void);
#else
static void x4ppar_lacks_octree(void) {}
#endif
/* A lookup: a hidden octree reads as absent (the reference it took is given
 * back; the request a miss would make is made). Not for the finished octree of a live record: X4's build does
 * not look whether the cache holds it, so every lookup until its due tick would build the same octree again
 * while the requests behind it wait. */
static void **noct_get_with(noct_get_fn original, noct_request_fn request, unsigned site, void *cache,
                            void **out, void *object, uint32_t flag, uint32_t ask) {
    const uint32_t asked = ask;
    ask = noct_asks(ask);
    noct_in_lookup = 1;
    void **result = original(cache, out, object, flag, ask);
    noct_in_lookup = 0;
    if (!noct_deadline() || !out) {
        return result;
    }
    void *octree = *out;
    int hidden = 0, finished = 0, own = 0;
    uint64_t id = 0;
    if (object) {
        created_read((unsigned char *)object + 8, &id, 8);
    }
    const int whose = id && noct_mode == NOCT_AGREED ? noct_whose(object, id) : 0, alone = whose & 1;
    EnterCriticalSection(&noct_lock);
    const noct_record *r = id ? noct_find(id * 2 + (flag & 1u)) : NULL;
    if (octree) {
        const int at = noct_hidden_find(octree);
        hidden = at >= 0;
        own = hidden && alone; /* also one that waits for its number since (told.h) */
        if (own && (whose & NOCT_FLIES) && !noct_others_have(at, r, id * 2 + (flag & 1u))) {
            own = 0; /* all work the place out, and each has its own when its builder thread is through (own.h) */
            ++noct_own_unseen;
        } else if (own) { /* whoever works the place out sees what it has */
            hidden = 0;
            ++noct_own_looks;
        } else if (!alone) {
            *out = octree = noct_shape_found(id * 2 + (flag & 1u), octree, &hidden);
        }
        if (hidden) {
            ++noct_hides;
            const int is_ones = at >= 0 && noct_hidden[at].due == NOCT_OWN;
            const int is_shared = !is_ones && !whose && r && noct_is_own(r); /* its own, of parts everybody has (own.h) */
            if ((is_ones || is_shared) && (ask & 0xffu) && id) {
                if (!whose) {
                    noct_meet(id * 2 + (flag & 1u));
                }
                noct_own_shared_met += is_shared;
                finished = 1; /* the next join asks for it, or all do a moment later */
            }
        }
    } else if ((whose & NOCT_FLIES) && r && r->index == NOCT_LATE && noct_is_live(r)) {
        ++noct_own_lacked; /* the others find one */
    }
    finished |= hidden && r && r->state == NOCT_R_BUILT && r->octree == octree;
    if (hidden || (r && noct_is_live(r) && !own)) {
        noct_look_note(id, site, flag & 1u, ask & 0xffu ? 1u : 0u,
                       hidden   ? NOCT_L_HIDDEN
                       : octree ? NOCT_L_VISIBLE
                                : NOCT_L_MISS);
    }
    LeaveCriticalSection(&noct_lock);
    if (ask != asked && id && (hidden || !octree)) {
        x4ppar_lacks_octree();
    }
    if (!hidden) {
        return result;
    }
    InterlockedDecrement((volatile LONG *)octree);
    *out = NULL;
    if ((ask & 0xffu) && id && !finished) {
        EnterCriticalSection(&noct_lock);
        ++noct_rerequests;
        LeaveCriticalSection(&noct_lock);
        noct_in_lookup = 1;
        noct_request_with(request, cache, id, flag & 0xffu);
        noct_in_lookup = 0;
    }
    return result;
}
/* Inside a build (deadline, agreed): the root-keyed octree the build found already made (a no-op
 * build). Its record shows that octree when published, so a copy hidden for an earlier request
 * (e.g. one that raced an invalidation) shows with it on every client. */
static void **noct_existing_with(noct_existing_fn original, void *cache, void **out, void *root,
                                 uint32_t flag) {
    void **result = original(cache, out, root, flag);
    if (noct_ctx.valid && result) {
        noct_ctx.existing = *result;
        if (noct_lock_ready) {
            EnterCriticalSection(&noct_lock);
            noct_model_looked(noct_ctx.key, (uint64_t)(uintptr_t)root, *result);
            LeaveCriticalSection(&noct_lock);
        }
    }
    return result;
}
static void **noct_existing(void *cache, void **out, void *root, uint32_t flag) {
    return noct_existing_with((noct_existing_fn)(void *)(X4P(NOCT_EXISTING)), cache, out, root, flag);
}
static uint64_t noct_pop(void *cache, uint8_t *flag) {
    return noct_pop_with((noct_pop_fn)(void *)(X4P(NOCT_POP)), cache, flag);
}
static uint8_t noct_build(void *cache, uint64_t id, uint32_t flag) {
    return noct_build_with((noct_build_fn)(void *)(X4P(NOCT_BUILD)), cache, id, flag);
}
static void *noct_octree(void *builder) {
    return noct_octree_with((noct_octree_fn)(void *)(X4P(NOCT_OCTREE)), builder);
}
static void noct_request(void *cache, uint64_t id, uint32_t flag) {
    noct_request_with((noct_request_fn)(void *)(X4P(NOCT_REQUEST)), cache, id, flag);
}
static void noct_invalidate(void *object) {
    noct_invalidate_with((noct_invalidate_fn)(void *)(X4P(NOCT_INVALIDATE)),
                         noct_site_of(__builtin_return_address(0), 1), object);
}
static void **noct_get(void *cache, void **out, void *object, uint32_t flag, uint32_t ask) {
    return noct_get_with((noct_get_fn)(void *)(X4P(NOCT_GET)), (noct_request_fn)(void *)(X4P(NOCT_REQUEST)),
                         noct_site_of(__builtin_return_address(0), 0), cache, out, object, flag, ask);
}
/* The collector's moving parts: X4 answers with the place the animation has now, on the PC that moves it (one that
 * draws the station). An octree takes every part at rest: its own place at +0xf0, X4's answer for one that rests. */
static void *noct_part_pose(void *component, void *part) {
    if (noct_old_way()) {
        return ((void *(*)(void *, void *))(void *)(X4P(NOCT_PART_POSE)))(component, part);
    }
    return (unsigned char *)part + 0xf0;
}
/* Where the collector takes a child to stand in its object: X4 composes the places this PC last published for its
 * picture (old ones, or none, on a PC that does not draw the object). Inside our collection the live chain answers at
 * the step's time, as the walk meshes' gather does; everywhere else X4's own answer. */
static void *noct_child_place(void *child, float *out, void *object, uint64_t flag) {
    if (out && !(flag & 0xffu) && !noct_old_way() &&
        (DWORD)InterlockedCompareExchange(&noct_collector, 0, 0) == GetCurrentThreadId()) {
        unsigned char *tls = noct_tls_block();
        double now = 0;
        if (tls) {
            memcpy(&now, tls + X4_OFF_THREAD_STATE_GAME_TIME, 8);
        }
        ((void (*)(void *, float *, double, void *, uint8_t))(void *)(X4P(NOCT_LIVE_PLACE)))(child, out, now,
                                                                                            object, 0);
        return out;
    }
    return ((void *(*)(void *, float *, void *, uint64_t))(void *)(X4P(NOCT_CHILD_PLACE)))(child, out, object,
                                                                                          flag);
}
