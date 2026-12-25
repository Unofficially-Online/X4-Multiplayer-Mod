/* Nav octrees, part: the hot join. */

/* ---- Hot join ---- */

/* The saver exports the index table (next, shown, agreed, keys hash, every index not shown) and the hidden
 * keys; the joiner adopts them, so its receipt, records and hidden octrees match the session's, and it skips
 * the first join's enumeration. With the players apart only that is told: the joiner shows its own octrees as they
 * are finished, too. Main thread, at the admission ('agreed' only). */
static int noct_join_export(uint64_t head[4], noct_join_entry **entries, uint32_t *ne,
                            noct_join_hide **hidden, uint32_t *nh) {
    *entries = NULL;
    *hidden = NULL;
    *ne = *nh = 0;
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    const uint64_t n = noct_next_index - noct_shown_index;
    noct_join_entry *e = n ? calloc((size_t)n, sizeof(*e)) : NULL;
    const unsigned held = noct_apart ? 0 : noct_hidden_count;
    noct_join_hide *h = held ? calloc(held, sizeof(*h)) : NULL;
    if ((n && !e) || (held && !h)) {
        LeaveCriticalSection(&noct_lock);
        free(e);
        free(h);
        return 0;
    }
    head[0] = noct_next_index;
    head[1] = noct_shown_index;
    head[2] = noct_agreed_total | (noct_apart ? NOCT_HEAD_APART : 0);
    head[3] = noct_keys_hash;
    for (uint64_t i = 0; i < n; i++) {
        const noct_order_entry *o = noct_entry(noct_shown_index + i);
        const noct_record *r = noct_find(o->key);
        e[i] = (noct_join_entry){.index = noct_shown_index + i,
                                 .id = o->key >> 1,
                                 .assigned = o->assigned,
                                 .flag = (uint8_t)(o->key & 1),
                                 .agreed = o->agreed,
                                 .shown = o->shown,
                                 .live = (uint8_t)(r && r->gen == o->gen && noct_is_live(r))};
    }
    for (unsigned i = 0; i < held; i++) {
        h[i] = (noct_join_hide){.id = noct_hidden[i].key >> 1,
                                .due = noct_hidden[i].due,
                                .flag = (uint8_t)(noct_hidden[i].key & 1)};
    }
    *ne = (uint32_t)n;
    *nh = held;
    *entries = e;
    *hidden = h;
    LeaveCriticalSection(&noct_lock);
    return 1;
}
/* The joiner's own load's requests (records without an index, not held hidden by the session) show when
 * built, as the session's boot's did; the first join waits for those not built yet. Under the lock. */
static void noct_join_native(const noct_join_hide *h, uint32_t nh) {
    noct_join_nwaits = 0;
    noct_join_native_records = 0;
    noct_join_wait_left = 0;
    for (unsigned i = 0; i < NOCT_RECORDS; i++) {
        noct_record *r = &noct_records[i];
        if (!noct_is_live(r) || r->index) {
            continue;
        }
        int held = 0;
        for (uint32_t k = 0; k < nh && !held; k++) {
            held = h[k].id && h[k].id * 2 + (h[k].flag & 1u) == r->key;
        }
        if (held) {
            continue;
        }
        noct_show(r->octree, r->key);
        if (!r->octree && noct_join_nwaits < NOCT_JOIN_WAITS) {
            noct_join_waits[noct_join_nwaits++] = r->key;
        }
        r->state = NOCT_R_VISIBLE;
        r->octree = NULL;
        --noct_live;
        ++noct_join_native_records;
    }
    noct_join_hold = noct_join_nwaits > 0;
    noct_join_wait_left = noct_join_nwaits;
}
/* The saver: every octree it shows (its records in state VISIBLE), by object and flag; none with the players
 * apart. */
static int noct_join_export_shown(noct_join_hide **shown, uint32_t *ns) {
    *shown = NULL;
    *ns = 0;
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    uint32_t n = 0;
    for (unsigned i = 0; i < NOCT_RECORDS; i++) {
        if (noct_records[i].state == NOCT_R_VISIBLE) {
            ++n;
        }
    }
    noct_join_hide *s = n ? calloc(n, sizeof(*s)) : NULL;
    if (n && !s) {
        LeaveCriticalSection(&noct_lock);
        return 0;
    }
    uint32_t k = 0;
    for (unsigned i = 0; i < NOCT_RECORDS && k < n; i++) {
        if (noct_records[i].state == NOCT_R_VISIBLE) {
            s[k++] = (noct_join_hide){
                    .id = noct_records[i].key >> 1, .due = 0, .flag = (uint8_t)(noct_records[i].key & 1u)};
        }
    }
    LeaveCriticalSection(&noct_lock);
    *shown = s;
    *ns = k;
    return 1;
}
/* The joiner, after the adoption: a shown record of its own for each that has none, asked of X4 with a
 * snapshot and waited for at the first join. Main thread, at the admission. */
static int noct_join_shown_with(unsigned char *cache, const noct_join_hide *s, uint32_t ns,
                                void *const *objects) {
    const noct_request_fn request =
            noct_join_request_test ? noct_join_request_test : (noct_request_fn)(void *)(X4P(NOCT_REQUEST));
    uint8_t *ask = calloc(ns ? ns : 1u, 1);
    if (!ask) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    for (uint32_t i = 0; i < ns; i++) {
        if (!s[i].id || !objects[i]) {
            continue;
        }
        const uint64_t key = s[i].id * 2 + (s[i].flag & 1u);
        noct_record *r = noct_find(key);
        if (r) {
            continue; /* the joiner's own record: shown when built (noct_join_native), or the session's index (the adoption's) */
        }
        if (!(r = noct_insert(key))) {
            continue;
        }
        r->state = NOCT_R_VISIBLE;
        r->gen = ++noct_gen;
        r->opened = noct_frame();
        ++noct_join_shown_added;
        noct_snap_note(s[i].id, s[i].flag & 1u);
        if (noct_join_nwaits < NOCT_JOIN_WAITS) {
            noct_join_waits[noct_join_nwaits++] = key;
        }
        ask[i] = 1;
    }
    noct_join_hold = noct_join_nwaits > 0;
    noct_join_wait_left = noct_join_nwaits;
    LeaveCriticalSection(&noct_lock);
    for (uint32_t i = 0; i < ns; i++) {
        if (ask[i]) {
            request(cache, s[i].id, s[i].flag & 1u);
        }
    }
    free(ask);
    return 1;
}
static int noct_join_adopt_shown(const noct_join_hide *s, uint32_t ns, void *const *objects) {
    unsigned char *cache = NULL;
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED ||
        !read_local(X4P(NOCT_CACHE), &cache, 8) || !cache) {
        return 0;
    }
    return noct_join_shown_with(cache, s, ns, objects);
}
/* objects_e, objects_h: the joiner's objects of the entries and hidden keys (NULL: not here); e[i].id is the
 * joiner's runtime ID. counts: 0 live records made, 1 requested natively, 2 octrees hidden, 3 hidden keys
 * without an octree here. */
static int noct_join_adopt(const uint64_t head[4], const noct_join_entry *e, uint32_t ne,
                           const noct_join_hide *h, uint32_t nh, void *const *objects_e,
                           void *const *objects_h, uint64_t counts[4]) {
    unsigned char *cache = NULL;
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED ||
        !read_local(X4P(NOCT_CACHE), &cache, 8) || !cache) {
        return 0;
    }
    noct_get_fn get = (noct_get_fn)(void *)(X4P(NOCT_GET));
    noct_request_fn request = (noct_request_fn)(void *)(X4P(NOCT_REQUEST));
    void **found_e = calloc(ne ? ne : 1u, sizeof(void *)), **found_h = calloc(nh ? nh : 1u, sizeof(void *));
    if (!found_e || !found_h) {
        free(found_e);
        free(found_h);
        return 0;
    }
    /* The octrees the joiner holds already (the get takes the cache's own locks; no request on a miss). */
    for (uint32_t i = 0; i < ne; i++) {
        if (e[i].live && objects_e[i]) {
            void *o = NULL;
            get(cache, &o, objects_e[i], e[i].flag, 0);
            found_e[i] = o;
        }
    }
    for (uint32_t i = 0; i < nh; i++) {
        if (objects_h[i]) {
            void *o = NULL;
            get(cache, &o, objects_h[i], h[i].flag, 0);
            found_h[i] = o;
        }
    }
    EnterCriticalSection(&noct_lock);
    noct_next_index = head[0];
    noct_shown_index = head[1];
    noct_agreed_total = head[2] & ~NOCT_HEAD_APART;
    noct_keys_hash = head[3];
    noct_local_w = noct_shown_index;
    noct_enumerated = 1;
    noct_fresh_count = 0;
    for (uint32_t i = 0; i < ne; i++) {
        const uint64_t key = e[i].id * 2 + (e[i].flag & 1u);
        uint64_t gen = 0;
        if (e[i].live && e[i].id && objects_e[i]) {
            noct_record *r = noct_find(key);
            if (!r) {
                r = noct_insert(key);
            } else if (noct_is_live(r)) {
                --noct_live;
            }
            if (r) {
                r->state = found_e[i] ? NOCT_R_BUILT : NOCT_R_REQUESTED;
                r->gen = ++noct_gen;
                r->due = NOCT_NEVER;
                r->index = e[i].index + 1;
                r->opened = noct_frame();
                r->octree = found_e[i];
                ++noct_live;
                ++noct_requested;
                gen = r->gen;
                ++counts[0];
                if (found_e[i]) {
                    noct_hide(found_e[i], NOCT_NEVER, key);
                    ++counts[2];
                }
            }
        }
        *noct_entry(e[i].index) = (noct_order_entry){.key = key,
                                                     .gen = gen,
                                                     .assigned = e[i].assigned,
                                                     .agreed = e[i].agreed,
                                                     .shown = e[i].shown};
    }
    for (uint32_t i = 0; i < nh; i++) {
        if (!found_h[i]) {
            ++counts[3];
            if (h[i].id) {
                noct_join_mark(h[i].id * 2 + (h[i].flag & 1u));
            }
            continue;
        }
        if (noct_hidden_find(found_h[i]) < 0) {
            noct_hide(found_h[i], h[i].due, h[i].id * 2 + (h[i].flag & 1u));
            ++counts[2];
        }
    }
    if (head[2] & NOCT_HEAD_APART) {
        noct_go_apart();
    } else {
        noct_join_native(h, nh);
    }
    LeaveCriticalSection(&noct_lock);
    for (uint32_t i = 0; i < ne; i++) {
        if (e[i].live && e[i].id && objects_e[i] && !found_e[i]) {
            request(cache, e[i].id, e[i].flag);
            ++counts[1];
        }
    }
    for (uint32_t i = 0; i < ne; i++) {
        if (found_e[i]) {
            InterlockedDecrement((volatile LONG *)found_e[i]); /* the get's reference */
        }
    }
    for (uint32_t i = 0; i < nh; i++) {
        if (found_h[i]) {
            InterlockedDecrement((volatile LONG *)found_h[i]);
        }
    }
    free(found_e);
    free(found_h);
    return !InterlockedCompareExchange64(&noct_failures, 0, 0);
}
/* A hot joiner's first join: wait until X4's cache holds every octree of noct_join_waits, at most
 * noct_join_hold_ms. Main thread. */
static void noct_join_wait(unsigned char *cache, uint64_t tick) {
    const noct_get_fn get = noct_join_get_test ? noct_join_get_test : (noct_get_fn)(void *)(X4P(NOCT_GET));
    const ULONGLONG start = GetTickCount64();
    for (;;) {
        unsigned left = 0;
        for (unsigned i = 0; i < noct_join_nwaits; i++) {
            const uint64_t key = noct_join_waits[i];
            void *object = NULL, *octree = NULL;
            if (!key) {
                continue;
            }
            if (noct_join_get_test) {
                object = (void *)(uintptr_t)key;
            } else {
                noct_lookup_original(&object, key >> 1);
            }
            if (!object) {
                noct_join_waits[i] = 0;
                continue;
            } /* gone: nothing to wait for */
            get(cache, &octree, object, (uint32_t)(key & 1u), 0);
            if (!noct_join_get_test) {
                noct_object_release(object);
            }
            if (octree) {
                EnterCriticalSection(&noct_lock);
                noct_show(octree, key);
                LeaveCriticalSection(&noct_lock);
                InterlockedDecrement((volatile LONG *)octree);
                noct_join_waits[i] = 0;
                continue;
            }
            ++left;
        }
        noct_join_wait_left = left;
        if (!left || GetTickCount64() - start >= noct_join_hold_ms) {
            break;
        }
        Sleep(20);
        noct_snap_capture(tick); /* a request the builder made meanwhile is captured too */
    }
    noct_join_waited_ms = GetTickCount64() - start;
}
