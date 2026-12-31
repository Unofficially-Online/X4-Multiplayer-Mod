/* Nav octrees, part: which request the builder thread takes next.
 *
 * X4's thread takes the requests with flag 0 first, the smallest object number first, and one with flag 1 only when no other
 * is left (READING, NOCT_POP). Alone X4 has few, and the thread is soon through. Where players share the sectors it is not:
 * it had 100 s of work in the first 1,640 steps, so what came last in that order never came.
 * MEASURED (loop3-0557x-asks, three players on the ring): the octrees with flag 1 of one sector's stations, asked for in 142
 * and 586, were there in 2,725 to 3,217. All PCs had found the sector's ships alike, waited 1,200 steps for these, and it
 * opened without a proof. All octrees with flag 1 together were 7 to 12 s of 97 to 139 s of work.
 * AND THE REPORTS STOOD: a PC tells the NOCT_REPORT_BITS numbers behind the first one it has not built (agreed.h). That one
 * had flag 1, so from 2,018 to 3,217 no PC heard of a number behind those, built or not.
 * SO AT EACH TURN: when more lies behind the number this PC's report stands on than a report can tell, that number, or nobody
 * hears of the rest. Else what the sectors lack that wait to open, in the order Rust tells them (perf/sector_owner/octrees.rs
 * `hurry`). Else that number again, when half as much lies behind it. Else as X4 does. The order is each PC's own: when an
 * octree shows, all agree on as before.
 * WHO WAITS LONGER: whoever needs another octree meanwhile, by the work these are. MEASURED in the game above: the seven that
 * are known to have kept two sectors waiting were 0.18 s of work together.
 * X4 finds its next one in the set's first node, and looks at the flag 1 set when the other one's count is 0. For one pop,
 * under X4's own lock, these say what we want. */

#define NOCT_FIRSTS 64u /* what waiting sectors lack; more wait for X4's order */
/* Under noct_lock: their request keys, and how many the thread has taken out of X4's order: for a sector, for the report. */
static uint64_t noct_firsts[NOCT_FIRSTS];
static uint32_t noct_first_count;
static uint64_t noct_first_taken, noct_oldest_taken;
static uint64_t noct_reports_short; /* this PC's reports that could not tell of every number (agreed.h) */

static int noct_index_done(uint64_t index); /* agreed.h */

/* X4's requests with this flag. */
static unsigned char *noct_requests(unsigned char *cache, uint64_t flag) {
    return cache + (flag & 1u ? X4_OFF_NAV_OCTREE_CACHE_REQUESTS_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_REQUESTS);
}
/* The node with this key in one of X4's trees, whose head has the root as its left child; NULL: none. Under the tree's lock. */
static unsigned char *noct_tree_node(const unsigned char *head, uint64_t key) {
    unsigned char *node = NULL;
    created_read(head + X4_OFF_X4_TREE_NODE_LEFT, &node, 8);
    for (unsigned depth = 0; node && depth < 128u; depth++) {
        uint64_t at = 0;
        if (!created_read(node + X4_OFF_X4_TREE_NODE_KEY, &at, 8)) {
            return NULL;
        }
        if (at == key) {
            return node;
        }
        if (!created_read(node + (at < key ? X4_OFF_X4_TREE_NODE_RIGHT : X4_OFF_X4_TREE_NODE_LEFT), &node, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* X4's pop takes this request, whatever comes first there; 0: X4 has no such request. Under noct_lock. */
static uint64_t noct_pop_this(noct_pop_fn original, unsigned char *cache, uint64_t key, uint8_t *flag) {
    CRITICAL_SECTION *sets = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_REQUESTS_LOCK);
    unsigned char *set = noct_requests(cache, key), *others = noct_requests(cache, 0);
    const uint64_t none = 0;
    uint64_t id = 0, count = 0;
    unsigned char *first = NULL;
    EnterCriticalSection(sets);
    unsigned char *node = noct_tree_node(set, key >> 1);
    if (node && created_read(set + X4_OFF_X4_POOLED_TREE_FIRST, &first, 8) &&
        created_read(others + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8)) {
        const int hides = (key & 1u) && count; /* X4 would take one of these */
        memcpy(set + X4_OFF_X4_POOLED_TREE_FIRST, &node, 8);
        if (hides) {
            memcpy(others + X4_OFF_X4_POOLED_TREE_COUNT, &none, 8);
        }
        id = original(cache, flag);
        if (hides) {
            memcpy(others + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8);
        }
        if (first != node) { /* else X4 has put the one behind it there */
            memcpy(set + X4_OFF_X4_POOLED_TREE_FIRST, &first, 8);
        }
    }
    LeaveCriticalSection(sets);
    return id;
}
/* The number this PC's report stands on: the first one it has not built. Under noct_lock. */
static uint64_t noct_report_at(void) {
    uint64_t at = noct_local_w > noct_shown_index ? noct_local_w : noct_shown_index;
    while (at < noct_next_index && noct_index_done(at)) {
        ++at;
    }
    return at;
}
/* A report that stands on the number at cannot tell of all behind it. Under noct_lock. */
static int noct_is_short(uint64_t at) {
    return noct_next_index > at + 1 + NOCT_REPORT_BITS;
}
/* The thread takes the number at; 0: X4 has no request for it. Under noct_lock. */
static uint64_t noct_pop_oldest(noct_pop_fn original, unsigned char *cache, uint64_t at, uint8_t *flag) {
    const uint64_t id = noct_pop_this(original, cache, noct_order[at & (NOCT_ORDER - 1)].key, flag);
    noct_oldest_taken += id != 0;
    return id;
}
/* Builder thread, under noct_lock: the next request, of those that cannot wait or else X4's next. */
static uint64_t noct_pop_next(noct_pop_fn original, void *cache, uint8_t *flag) {
    if (noct_mode == NOCT_AGREED && !noct_apart) {
        const uint64_t at = noct_report_at();
        uint64_t id = noct_is_short(at) ? noct_pop_oldest(original, cache, at, flag) : 0;
        for (uint32_t i = 0; !id && i < noct_first_count; i++) {
            const noct_record *r = noct_find(noct_firsts[i]);
            if (r && r->state == NOCT_R_REQUESTED) {
                id = noct_pop_this(original, cache, noct_firsts[i], flag);
                noct_first_taken += id != 0;
            }
        }
        if (!id && noct_next_index > at + NOCT_REPORT_BITS / 2) {
            id = noct_pop_oldest(original, cache, at, flag);
        }
        if (id) {
            return id;
        }
    }
    return original(cache, flag);
}
/* Main thread, each step: what the sectors that wait to open lack, by request keys, the first ones first. */
static void noct_told_first(const uint64_t *keys, uint32_t count) {
    if (!noct_lock_ready) {
        return;
    }
    EnterCriticalSection(&noct_lock);
    noct_first_count = count < NOCT_FIRSTS ? count : NOCT_FIRSTS;
    memcpy(noct_firsts, keys, noct_first_count * sizeof(*noct_firsts));
    LeaveCriticalSection(&noct_lock);
}
