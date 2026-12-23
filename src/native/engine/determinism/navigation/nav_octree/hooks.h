/* Nav octrees, part: X4's build, request, invalidation and lookup. */

/* ---- X4's build, request, invalidation and lookup ---- */

/* Builder thread: pops under the module's lock (see the join). */
static uint64_t noct_pop_with(noct_pop_fn original, void *cache, uint8_t *flag) {
    if (!noct_lock_ready) {
        return original(cache, flag);
    }
    EnterCriticalSection(&noct_lock);
    uint64_t id = original(cache, flag);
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
        noct_ctx = (noct_context){.key = key,
                                  .gen = r ? r->gen : 0,
                                  .serial = noct_ctx.pop_serial,
                                  .pop_serial = noct_ctx.pop_serial,
                                  .has = r != NULL,
                                  .valid = 1,
                                  .built = 0,
                                  .existing = NULL};
    }
    LeaveCriticalSection(&noct_lock);
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    uint8_t result = original(cache, id, flag);
    QueryPerformanceCounter(&t1);
    QueryPerformanceFrequency(&frequency);
    uint64_t us = noct_us(t0, t1, frequency);
    EnterCriticalSection(&noct_lock);
    noct_busy = 0;
    if (result) {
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
                if (!noct_ctx.built && r->state == NOCT_R_REQUESTED) {
                    r->state = NOCT_R_NOOP;
                    r->octree = noct_ctx.existing;
                }
            }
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
    } else {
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
    void *octree = original(builder);
    if (!octree || !noct_ctx.valid || !noct_lock_ready) {
        return octree;
    }
    uint64_t cells = 0, content = noct_content(octree, &cells); /* outside the lock: the cells may be many */
    EnterCriticalSection(&noct_lock);
    uint64_t key = noct_ctx.key, id = key >> 1;
    noct_ctx.built = 1;
    noct_record *r = noct_find(key);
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
        noct_hide(octree, r->due, key);
    } else if (
            !r &&
            noct_join_marked(
                    key)) { /* a hot joiner: a key the session held hidden had no octree at the admission */
        noct_hide(octree, NOCT_NEVER, key);
        ++noct_join_marked_hides;
    } else { /* shown already, or asked before arming */
        noct_show(octree, key);
        if (!r) {
            ++noct_unrecorded;
        }
    }
    LeaveCriticalSection(&noct_lock);
    return octree;
}
/* MoveWorker (and lookups): a request opens its record before the native request. */
static void noct_request_with(noct_request_fn original, void *cache, uint64_t id, uint32_t flag) {
    if (noct_installed && noct_lock_ready && (noct_deadline() || noct_snapshot)) {
        EnterCriticalSection(&noct_lock);
        if (noct_deadline()) {
            noct_note_request(id, flag);
        }
        noct_snap_note(id, flag);
        LeaveCriticalSection(&noct_lock);
    }
    original(cache, id, flag);
}
/* The invalidation drops the object's octrees and requests natively; its
 * records go after it, and builds popped before it become stale. */
static void noct_invalidate_with(noct_invalidate_fn original, unsigned site, void *object) {
    original(object);
    uint64_t id = 0;
    if (!noct_installed || !noct_lock_ready || !(noct_deadline() || noct_snapshot) || !object ||
        !created_read((unsigned char *)object + 8, &id, 8) || !id) {
        return;
    }
    EnterCriticalSection(&noct_lock);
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
    if (noct_record_count) {
        for (unsigned flag = 0; flag < 2; flag++) {
            noct_record *r = noct_find(id * 2 + flag);
            if (r) {
                noct_look_note(id, site, flag, 0, NOCT_L_INVALIDATED);
                noct_erase(r);
                kept = 1;
            }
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
/* A lookup: a hidden octree reads as absent (the reference it took is given
 * back; the request a miss would make is made). */
static void **noct_get_with(noct_get_fn original, noct_request_fn request, unsigned site, void *cache,
                            void **out, void *object, uint32_t flag, uint32_t ask) {
    void **result = original(cache, out, object, flag, ask);
    if (!noct_deadline() || !out) {
        return result;
    }
    void *octree = *out;
    int hidden = 0;
    uint64_t id = 0;
    if (object) {
        created_read((unsigned char *)object + 8, &id, 8);
    }
    EnterCriticalSection(&noct_lock);
    if (octree) {
        hidden = noct_hidden_find(octree) >= 0;
        if (hidden) {
            ++noct_hides;
        }
    }
    const noct_record *r = id ? noct_find(id * 2 + (flag & 1u)) : NULL;
    if (hidden || (r && noct_is_live(r))) {
        noct_look_note(id, site, flag & 1u, ask & 0xffu ? 1u : 0u,
                       hidden   ? NOCT_L_HIDDEN
                       : octree ? NOCT_L_VISIBLE
                                : NOCT_L_MISS);
    }
    LeaveCriticalSection(&noct_lock);
    if (!hidden) {
        return result;
    }
    InterlockedDecrement((volatile LONG *)octree);
    *out = NULL;
    if ((ask & 0xffu) && id) {
        EnterCriticalSection(&noct_lock);
        ++noct_rerequests;
        LeaveCriticalSection(&noct_lock);
        noct_request_with(request, cache, id, flag & 0xffu);
    }
    return result;
}
/* Inside a build (deadline, agreed): the root-keyed octree the build found already made (a no-op
 * build). Its record shows that octree when published, so a copy hidden for an earlier request
 * (e.g. one that raced an invalidation) shows with it on every client. */
static void **noct_existing_with(noct_existing_fn original, void *cache, void **out, void *root,
                                 uint32_t flag) {
    void **result = original(cache, out, root, flag);
    if (noct_ctx.valid && result && *result) {
        noct_ctx.existing = *result;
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
