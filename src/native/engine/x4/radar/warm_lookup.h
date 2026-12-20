/* Warm the scan's next unit lookups without changing the objects passed to the maker.
 * Hold only the bucket locks acquired without waiting. Always leave the real lookup
 * and any write to the game's data to the original call. */
#define RWARM_SITE 0x10b37bau /* Maker call in the object scan. */
#define RWARM_MAKER 0x10b2aa0u
#define RWARM_MAKER_SHA "3a4635c46f9ca1a6aeb62d46cd02ceed6e7a9fa05b437e7cb80b3768928d3248"
/* the scan's static vector of gathered objects: begin, end, room (9.00; .bss, not in the
 * build map: the running build's address is read from the scan's own load of it) */
#define RWARM_VECTOR 0x6d24540u
#define RWARM_VECTOR_LOAD 0x10b378au /* Displacement of the pinned vector load. */
#define RWARM_LOCKS 0x88u
#define RWARM_LOCK_STRIDE 0x28u
#define RWARM_TREES 0x2890u
#define RWARM_TREE_STRIDE 0x40u
#define RWARM_WORKER_STATE 0x44u       /* 2: the maker answers NULL at once */
#define RWARM_SKIP_FLAGS 0x1e4u        /* bit 0x20000: the loop does not ask the maker */
#define RWARM_BATCH 16u
#define RWARM_LEVELS 96u
#define RWARM_PAGE 0x1000u
static unsigned char *rwarm_page;
static unsigned char rwarm_original[5], rwarm_patched[5];
static volatile LONG rwarm_any, rwarm_mode;
static int rwarm_installed, rwarm_restored, rwarm_intact;
static const char *rwarm_stage = "idle";
static volatile LONG64 rwarm_calls, rwarm_found, rwarm_batches, rwarm_warmed, rwarm_levels, rwarm_busy;
static uint64_t rwarm_failures;
static void **rwarm_vector;                      /* the running build's 0x6d24540, found at the arm */
static size_t rwarm_next, rwarm_last,
        rwarm_to;   /* the radar thread's alone: the place expected next, the last place, warmed up to */
static void *rwarm_cache_worker;
static size_t rwarm_cache_from, rwarm_cache_len;
static void *rwarm_cache_obj[RWARM_BATCH], *rwarm_cache_unit[RWARM_BATCH];
typedef void *(*rwarm_maker_fn)(void *, void *);
static rwarm_maker_fn rwarm_maker_test;          /* tests only: in place of 0x10b2aa0 */
static void **rwarm_vector_test;                 /* tests only: in place of 0x6d24540 */

static int rwarm_overlaps(const void *source, size_t bytes) {
    if (!*(volatile LONG *)&rwarm_any || !image || !source || !bytes) {
        return 0;
    }
    const unsigned char *p = source, *at = X4P(RWARM_SITE);
    return p < at + 5 && p + bytes > at;
}
static void rwarm_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!rwarm_overlaps(source, bytes)) {
        return;
    }
    const unsigned char *p = source, *at = X4P(RWARM_SITE);
    const size_t lo = at < p ? (size_t)(p - at) : 0, hi = at + 5 > p + bytes ? (size_t)(p + bytes - at) : 5;
    unsigned char *c = (unsigned char *)copy + (at + lo - p);
    if (!memcmp(c, rwarm_patched + lo, hi - lo)) {
        memcpy(c, rwarm_original + lo, hi - lo);
    }
}
/* The searches of up to RWARM_BATCH objects, together: reads only, each bucket's lock held while its
 * tree is read. */
#ifndef X4MP_RUST_RADAR_WALK
static const uint64_t *rwarm_next_node(const uint64_t *node, uint64_t id, LONG64 *warmed,
                                       const unsigned char **found_unit) {
    const uint64_t key = node[4];
    const uint64_t *next;
    if (id < key) {
        next = (const uint64_t *)node[1];
    } else if (id > key) {
        next = (const uint64_t *)node[2];
    } else {
        next = NULL;
        const unsigned char *const unit = (const unsigned char *)node[5];
        if (unit) {
            __builtin_prefetch(unit);
            __builtin_prefetch(unit + 0x40);
            __builtin_prefetch(unit + 0x80);
            *found_unit = unit;
        }
        ++*warmed;
    }
    return next;
}

static void rwarm_search(unsigned char *worker, unsigned char *items, size_t n, unsigned char *counts) {
    void *const *objects = (void *const *)items;
    LONG64 *warmed = (LONG64 *)counts, *levels = warmed + 1, *busy = warmed + 2;
    uintptr_t *resolved = (uintptr_t *)(warmed + 3);
    struct {
        size_t index;
        uint64_t id;
        const uint64_t *node;
        const unsigned char *unit;
        LPCRITICAL_SECTION lock;
    } s[RWARM_BATCH];
    const size_t take = n < RWARM_BATCH ? n : RWARM_BATCH;
    for (size_t i = 0; i < take; i++) {
        resolved[i] = 0;
        const unsigned char *const o = objects[i];
        if (o) {
            __builtin_prefetch(o);
            __builtin_prefetch(o + RWARM_SKIP_FLAGS);
        }
    }
    unsigned m = 0;
    for (size_t i = 0; i < take; i++) {
        const unsigned char *const o = objects[i];
        if (!o || (*(const uint32_t *)(o + RWARM_SKIP_FLAGS) & 0x20000u)) {
            continue;
        }
        const uint64_t id = *(const uint64_t *)(o + 8);
        const size_t bucket = (size_t)(id & 255u);
        const LPCRITICAL_SECTION lock =
                (LPCRITICAL_SECTION)(worker + RWARM_LOCKS + bucket * RWARM_LOCK_STRIDE);
        if (!TryEnterCriticalSection(lock)) {
            ++*busy;
            continue;
        }
        const uint64_t *const root =
                *(const uint64_t *const *)(worker + RWARM_TREES + bucket * RWARM_TREE_STRIDE + 8);
        if (!root) {
            LeaveCriticalSection(lock);
            continue;
        }
        __builtin_prefetch(root);
        s[m].index = i;
        s[m].id = id;
        s[m].node = root;
        s[m].unit = NULL;
        s[m].lock = lock;
        m++;
    }
    for (unsigned round = 0, active = m; active && round < RWARM_LEVELS; round++) {
        active = 0;
        for (unsigned j = 0; j < m; j++) {
            const uint64_t *const node = s[j].node;
            if (!node) {
                continue;
            }
            ++*levels;
            const uint64_t *const next = rwarm_next_node(node, s[j].id, warmed, &s[j].unit);
            if (next) {
                __builtin_prefetch(next);
                active++;
            }
            s[j].node = next;
        }
    }
    for (unsigned j = 0; j < m; j++) {
        if (s[j].unit && *(const uint32_t *)(s[j].unit + 0x5c) == 0) {
            resolved[s[j].index] = (uintptr_t)s[j].unit;
        }
    }
    for (unsigned j = 0; j < m; j++) {
        LeaveCriticalSection(s[j].lock);
    }
}
#endif
static __attribute__((unused)) void rwarm_batch(unsigned char *worker, void *const *objects, size_t n,
                                                LONG64 *warmed, LONG64 *levels, LONG64 *busy) {
    LONG64 counts[3 + RWARM_BATCH] = {0};
    rwarm_search(worker, (unsigned char *)objects, n, (unsigned char *)counts);
    *warmed += counts[0];
    *levels += counts[1];
    *busy += counts[2];
}
/* The scan's call: batch-lookup under bucket locks and return existing non-retired units directly when safe. */
static __attribute__((noinline)) void *rwarm_entry(void *worker, void *object) {
    const rwarm_maker_fn maker =
            rwarm_maker_test ? rwarm_maker_test : (rwarm_maker_fn)(void *)(X4P(RWARM_MAKER));
    if (!rwarm_mode || !worker || !object ||
        *(const int *)((unsigned char *)worker + RWARM_WORKER_STATE) == 2) {
        return maker(worker, object);
    }
    rwarm_calls = rwarm_calls + 1;
    void **const vector = rwarm_vector_test ? rwarm_vector_test : rwarm_vector;
    if (!vector) {
        return maker(worker, object);
    }
    void **const b = (void **)vector[0], **const e = (void **)vector[1];
    const size_t n = b && e > b ? (size_t)(e - b) : 0;
    size_t i = rwarm_next;
    if (i >= n || b[i] != object) {
        for (i = 0; i < n && b[i] != object; i++) {
        }
    }
    if (i < n) {
        rwarm_found = rwarm_found + 1;
        if (!i || i <= rwarm_last || rwarm_to > n) {
            rwarm_to = i;   /* the loop began again (the next zone group or scan) */
            rwarm_cache_len = 0;
        }
        if (i >= rwarm_to) {
            const size_t from = i, to = from + RWARM_BATCH < n ? from + RWARM_BATCH : n;
            const size_t len = to - from;
            LONG64 counts[3 + RWARM_BATCH] = {0};
            rwarm_search((unsigned char *)worker, (unsigned char *)(b + from), len, (unsigned char *)counts);
            rwarm_batches = rwarm_batches + 1;
            if (counts[0]) {
                rwarm_warmed = rwarm_warmed + counts[0];
            }
            if (counts[1]) {
                rwarm_levels = rwarm_levels + counts[1];
            }
            if (counts[2]) {
                rwarm_busy = rwarm_busy + counts[2];
            }
            rwarm_cache_worker = worker;
            rwarm_cache_from = from;
            rwarm_cache_len = len;
            for (size_t k = 0; k < len; k++) {
                rwarm_cache_obj[k] = b[from + k];
                rwarm_cache_unit[k] = (void *)(uintptr_t)counts[3 + k];
            }
            if (to < n && b[to]) {
                __builtin_prefetch(b[to]);
            }
            rwarm_to = to;
        }
        rwarm_last = i;
        rwarm_next = i + 1;
        if (!rwarm_maker_test && rwarm_cache_worker == worker && i >= rwarm_cache_from &&
            i < rwarm_cache_from + rwarm_cache_len) {
            const size_t slot = i - rwarm_cache_from;
            void *const cached = rwarm_cache_unit[slot];
            if (cached && rwarm_cache_obj[slot] == object &&
                (slot == 0 || (gravidar_in_frame && !gshadow_foreign &&
                               *(const volatile uint32_t *)((const unsigned char *)cached + 0x5c) == 0))) {
                return cached;
            }
        }
    }
    return maker(worker, object);
}
