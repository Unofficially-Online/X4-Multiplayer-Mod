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
            if (held && h[k].due == NOCT_OWN) {
                r->due = NOCT_OWN; /* no index either: whoever asks next asks with everybody (own.h) */
            }
        }
        if (held) {
            continue;
        }
        noct_show(r->octree, r->key);
        if (r->octree) {
            noct_shape_shown(r->key, r->content); /* one still to come is told when X4 puts it in (noct_shape_put) */
        }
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
                } else {
                    noct_snap_note(e[i].id, e[i].flag & 1u); /* from a copy, as the session's: shapes.h knows it by that */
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

/* ---- The models' octrees a joiner can not make (Rust twin: models_leave.rs) ---- */

/* X4 keeps a model's octree for good: its invalidation takes the octrees under an object's own ID out of its maps, not
 * the one all ships of the model share, while our record of the object goes. The package names octrees by records. So
 * a joiner never got such a one: it missed it where the session found it, asked for it and gave it a number, and from
 * that step on the two counted differently (0.29.1 and 0.29.2's kits, 25 Dec: a late join parted within ten steps).
 * And a joiner works a model's octree out from the lowest of the model's recorded objects, the session has it from the
 * lowest of those that asked first.
 * So at the boundary after T, before the package is made, every client of the session takes out of X4's maps the models'
 * octrees that a joiner would not make alike, with the parts and the records they had. Whoever looks next misses it on
 * every PC, in the same step, and it is asked for like a new one. An octree with a request still open stays.
 * The joiner's own load has asked for some of the same, and what the session has thrown away may not stay there: at the
 * admission noct_join_extras notes the records of its own the package does not name; its first join has them worked out
 * with the others, then takes them out, and every model's octree no record names. */
#define NOCT_LEAVE_TREES 8192u
typedef struct {
    uint64_t key, model, portable; /* model: the first macro and the flag, 0 for none */
    unsigned klass;
    int live;
} noct_holder;
typedef struct {
    uint64_t model;
    void *octree;
} noct_model_tree;

/* The map's octrees by model, under the maps' lock. 0: a node could not be read. */
static int noct_model_trees(unsigned char *map, unsigned flag, noct_model_tree *out, unsigned *n) {
    uint64_t count = 0;
    unsigned char *node = NULL;
    if (!created_read(map + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8) ||
        !created_read(map + X4_OFF_X4_POOLED_TREE_FIRST, &node, 8) || count > NOCT_LEAVE_TREES - *n) {
        return 0;
    }
    for (uint64_t k = 0; k < count; k++) {
        uint64_t root = 0;
        void *octree = NULL;
        unsigned char *next = NULL, *left = NULL;
        if (!node || node == map || !created_read(node + X4_OFF_X4_TREE_NODE_KEY, &root, 8) ||
            !created_read(node + X4_OFF_X4_TREE_NODE_VALUE, &octree, 8) ||
            !created_read(node + X4_OFF_X4_TREE_NODE_RIGHT, &next, 8)) {
            return 0;
        }
        out[(*n)++] = (noct_model_tree){.model = root | flag, .octree = octree};
        if (next) {
            while (created_read(next + X4_OFF_X4_TREE_NODE_LEFT, &left, 8) && left) {
                next = left;
            }
            node = next;
            continue;
        }
        for (unsigned depth = 0;; depth++) {
            unsigned char *parent = NULL;
            if (depth > 128u || !created_read(node + X4_OFF_X4_TREE_NODE_PARENT, &parent, 8) || !parent ||
                !created_read(parent + X4_OFF_X4_TREE_NODE_LEFT, &left, 8)) {
                return 0;
            }
            const int from_left = left == node;
            node = parent;
            if (from_left) {
                break;
            }
        }
    }
    return 1;
}
/* The records with the model and the portable name of their objects. Outside the lock: X4 looks the objects up. */
static unsigned noct_holders_read(noct_holder *h) {
    unsigned n = 0;
    EnterCriticalSection(&noct_lock);
    for (unsigned i = 0; i < NOCT_RECORDS && n < NOCT_RECORDS * 3 / 4; i++) {
        if (noct_records[i].state != NOCT_R_FREE && !noct_is_own(&noct_records[i])) {
            h[n++] = (noct_holder){.key = noct_records[i].key, .live = noct_is_live(&noct_records[i])};
        }
    }
    LeaveCriticalSection(&noct_lock);
    for (unsigned i = 0; i < n; i++) {
        void *object = NULL;
        noct_lookup_original(&object, h[i].key >> 1);
        if (object) {
            const uint64_t root = noct_model_of(object);
            noct_object_release(object);
            h[i].model = root ? root | (h[i].key & 1u) : 0;
        }
        h[i].klass = WORLD_KEY_NONE;
        h[i].portable = world_identity_key(h[i].key >> 1, &h[i].klass);
    }
    return n;
}
/* What is to be done with the model's octree. The numbers are the places in the counts. */
enum {
    NOCT_LEAVE_KEPT,       /* a joiner makes it alike */
    NOCT_LEAVE_LOST,       /* no record names it */
    NOCT_LEAVE_OTHERS,     /* a joiner would take another object's parts */
    NOCT_LEAVE_RECORDS,    /* a count: records forgotten with the octrees */
    NOCT_LEAVE_HOLDERS,    /* a count: records there */
    NOCT_LEAVE_NO_OCTREE,  /* a count: models forgotten whose octree was not there */
    NOCT_LEAVE_OPEN        /* a request for it is open: it stays */
};
static int noct_model_leave(uint64_t model, const noct_holder *h, unsigned n) {
    const noct_holder *lowest = NULL;
    for (unsigned i = 0; i < n; i++) {
        if (h[i].model != model) {
            continue;
        }
        if (h[i].live) {
            return NOCT_LEAVE_OPEN;
        }
        if (h[i].klass != WORLD_KEY_NONE &&
            (!lowest || h[i].klass < lowest->klass ||
             (h[i].klass == lowest->klass && h[i].portable < lowest->portable))) {
            lowest = &h[i];
        }
    }
    if (!lowest) {
        return NOCT_LEAVE_LOST;
    }
    const unsigned at = noct_model_find(model);
    return at < NOCT_MODELS && noct_origins[at].klass == lowest->klass &&
                           noct_origins[at].portable == lowest->portable
                   ? NOCT_LEAVE_KEPT
                   : NOCT_LEAVE_OTHERS;
}
/* An octree the builder thread works out for a request that is gone comes into the maps when it is finished, on one PC
 * before the walk and on another behind it: it is waited for, a build's time. */
#define NOCT_STALE_MS 2000u
static void noct_join_stale_wait(void) {
    const ULONGLONG start = GetTickCount64();
    for (;;) {
        EnterCriticalSection(&noct_lock);
        const noct_record *r = noct_held ? noct_find(noct_held_id * 2 + (noct_held_flag & 1u)) : NULL;
        const int stale = noct_held && !noct_deferred && !(r && noct_is_live(r));
        LeaveCriticalSection(&noct_lock);
        if (!stale || GetTickCount64() - start >= NOCT_STALE_MS) {
            return;
        }
        Sleep(1);
    }
}
/* Main thread, the MoveWorker parked. counts: 0 models' octrees there, the others by NOCT_LEAVE_. The joiner takes out
 * only what no record names: the session has the others. 0: nothing done, or the maps could not be read. */
static int noct_join_models_with(noct_take_fn take, unsigned char *cache, int joiner,
                                 uint64_t counts[NOCT_LEAVE_COUNTS]) {
    memset(counts, 0, NOCT_LEAVE_COUNTS * sizeof(counts[0]));
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart || noct_old_way() ||
        !cache) {
        return 0;
    }
    noct_holder *h = calloc(NOCT_RECORDS * 3 / 4, sizeof(*h));
    noct_model_tree *trees = calloc(NOCT_LEAVE_TREES, sizeof(*trees));
    if (!h || !trees) {
        free(h);
        free(trees);
        return 0;
    }
    noct_join_stale_wait();
    if (!joiner) {
        noct_own_out(cache);
    }
    const unsigned n = noct_holders_read(h);
    unsigned there = 0;
    CRITICAL_SECTION *maps = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK);
    EnterCriticalSection(maps);
    const int read = noct_model_trees(cache + X4_OFF_NAV_OCTREE_CACHE_BY_ROOT, 0, trees, &there) &&
                     noct_model_trees(cache + X4_OFF_NAV_OCTREE_CACHE_BY_ROOT_FLAG1, 1, trees, &there);
    LeaveCriticalSection(maps);
    counts[0] = there;
    counts[NOCT_LEAVE_HOLDERS] = n;
    for (unsigned t = 0; read && t < there; t++) {
        const uint64_t model = trees[t].model;
        EnterCriticalSection(&noct_lock);
        const int leave = noct_model_leave(model, h, n);
        LeaveCriticalSection(&noct_lock);
        if (leave == NOCT_LEAVE_KEPT) {
            continue;
        }
        ++counts[leave];
        if (leave == NOCT_LEAVE_OPEN || (joiner && leave == NOCT_LEAVE_OTHERS)) {
            continue;
        }
        take(cache,
             cache + (model & 1u ? X4_OFF_NAV_OCTREE_CACHE_BY_ROOT_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_BY_ROOT),
             model & ~1ull);
        EnterCriticalSection(&noct_lock);
        noct_show(trees[t].octree, NOCT_NEVER); /* no key: its address may be another octree's soon */
        noct_model_forget(model);
        for (unsigned i = 0; i < n; i++) {
            noct_record *r = h[i].model == model ? noct_find(h[i].key) : NULL;
            noct_snap *e = r ? noct_snap_find(h[i].key) : NULL;
            if (r) {
                noct_erase(r);
                ++counts[NOCT_LEAVE_RECORDS];
            }
            if (e) {
                noct_snap_erase(e); /* its parts are taken anew with its next request */
            }
        }
        LeaveCriticalSection(&noct_lock);
    }
    /* A model whose request went before its octree was there: this PC knows its parts, one that had worked the octree out
     * has just forgotten them. */
    EnterCriticalSection(&noct_lock);
    for (unsigned i = noct_model_count; read && i-- > 0;) {
        const uint64_t model = noct_models[i].key;
        int has = 0;
        for (unsigned t = 0; t < there && !has; t++) {
            has = trees[t].model == model;
        }
        if (!has && noct_model_leave(model, h, n) == NOCT_LEAVE_LOST) {
            noct_model_forget(model);
            ++counts[NOCT_LEAVE_NO_OCTREE];
        }
    }
    LeaveCriticalSection(&noct_lock);
    free(h);
    free(trees);
    return read;
}
static int noct_join_models(uint64_t counts[NOCT_LEAVE_COUNTS]) {
    unsigned char *cache = NULL;
    if (!read_local(X4P(NOCT_CACHE), &cache, 8)) {
        cache = NULL;
    }
    if (cache && noct_installed && noct_lock_ready && !noct_old_way()) {
        noct_shapes_leave(cache);
    }
    return noct_join_models_with((noct_take_fn)(void *)(X4P(NOCT_TAKE_OUT)), cache, 0, counts);
}
/* The joiner, after the adoption. named: the keys the session has a record of. Every record of its own load that is not
 * among them is noted; one the session holds hidden is waited for as well. How many; first: one of them. */
static unsigned noct_join_extras(const uint64_t *named, uint32_t n, uint64_t *first) {
    *first = 0;
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    noct_join_nextra = 0;
    for (unsigned i = 0; i < NOCT_RECORDS && noct_join_nextra < NOCT_JOIN_WAITS; i++) {
        noct_record *r = &noct_records[i];
        if (r->state == NOCT_R_FREE) {
            continue;
        }
        int known = 0;
        for (uint32_t k = 0; k < n && !known; k++) {
            known = named[k] == r->key;
        }
        if (known) {
            continue;
        }
        if (noct_is_live(r)) {
            if (noct_join_nwaits < NOCT_JOIN_WAITS) {
                noct_join_waits[noct_join_nwaits++] = r->key;
            }
            r->state = NOCT_R_VISIBLE;
            r->octree = NULL;
            --noct_live;
        }
        if (!*first) {
            *first = r->key;
        }
        noct_join_extra[noct_join_nextra++] = r->key;
    }
    noct_join_hold = noct_join_nwaits > 0;
    noct_join_wait_left = noct_join_nwaits;
    noct_join_sweep = 1;
    const unsigned count = noct_join_nextra;
    LeaveCriticalSection(&noct_lock);
    return count;
}
/* The joiner's first join, behind its wait: they are worked out now; their octrees, parts and records go. */
static int noct_join_extras_out(noct_take_fn take, unsigned char *cache, uint64_t counts[NOCT_LEAVE_COUNTS]) {
    for (unsigned i = 0; i < noct_join_nextra; i++) {
        const uint64_t key = noct_join_extra[i];
        EnterCriticalSection(&noct_lock);
        noct_record *r = noct_find(key);
        if (r) {
            noct_erase(r);
        }
        noct_snap *e = noct_snap_find(key);
        if (e) {
            noct_snap_erase(e);
        }
        noct_shape_drop(key);
        noct_show(NULL, key);
        LeaveCriticalSection(&noct_lock);
        take(cache,
             cache + (key & 1u ? X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT),
             key >> 1);
    }
    noct_join_nextra = 0;
    return noct_join_models_with(take, cache, 1, counts);
}
