/* Region spawn order: the store search of find_*_with_yield_in_sector makes its field objects in one order on
 * every PC. X4's search (0xeee270, from FindRegionObjectWithYieldInSectorAction) walks each cell entry's
 * fields in heap-address order and makes every record in range at once, so the rocks' runtime, created IDs,
 * the result list and their shared temp zone followed each process's heap (miners parted: desync-motion-15).
 * Here the search's makes are held and made right after it: entry by entry as X4 walks them, each entry's
 * records by their bytes. Part of region_camera's mining group (native_gate_mining_camera, on in every
 * session): installed, checked and removed with it; its status in the REGION_CAMERA row (spawn_order=).
 * Limits: past RSO_HELD records in one search the rest are made at once, in X4's order (overflow=). */
#define RSO_ACTION_CALL 0xbf6388u /* in FindRegionObjectWithYieldInSectorAction::Execute: e8 -> RSO_SEARCH */
#define RSO_SEARCH 0xeee270u      /* the store search: (store, result, position, frame, ... 13 arguments) */
#define RSO_MAKE_SITE 0xeee663u   /* in it: call [rax+0xa8] (the field's slot 21), nop */
#define RSO_MAKE_RESUME 0xeee66au
#define RSO_PUSH 0x794700u   /* (result, &object): the action's result list */
#define RSO_FREE 0x174f310u  /* (node, 0xa0): a record node */
#define RSO_CTX_DONE 0x47a760u /* (temp zone context), then RSO_CTX_FREE */
#define RSO_CTX_FREE 0x14dbee0u
#define RSO_HEAP_INIT 0x14dc5f0u /* the thread's heap, once (TLS block +0x310) */
#define RSO_HELD 4096u
#define RSO_PAGE 4096u
typedef void *(*rso_make_fn)(void *field, void **out, void *record, void *cell, void *ctx);
typedef void (*rso_search_fn)(void *store, void *result, float *position, void *frame, float a, float b,
                              float c, char d, char e, char f, int32_t g, int64_t h, char i);
typedef struct {
    unsigned char *field, *record, *cell, *entry, *node;
    uint32_t seq;
} rso_held_t;
/* X4's functions (tests replace them; NULL: the image's). */
static struct {
    rso_search_fn search;
    void (*push)(void *result, void **object);
    void (*free_node)(void *node, size_t size);
    void (*ctx_done)(void *ctx);
    void (*ctx_free)(void *ctx);
    void (*heap_init)(void);
} rso_x4;
static rso_held_t rso_held[RSO_HELD];
static unsigned rso_count;
static volatile DWORD rso_thread; /* the thread whose search is held, 0 none */
static unsigned char *rso_page;
static int rso_installed, rso_restored;
static uint64_t rso_searches, rso_made, rso_failed, rso_unresolved;
static volatile LONG64 rso_held_total, rso_overflow;
static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n); /* determinism/attention/view_points/view_points.h */

/* ---- X4's lists: an entry's map of fields (header +0x10, leftmost +0x30; node: parent +0, left +8,
 * right +0x10, the field +0x20, its record list +0x28, the count +0x30); a list node: next +0, prev +8 */
static unsigned char *rso_next(unsigned char *n) {
    unsigned char *right = *(unsigned char **)(n + 0x10);
    if (right) {
        for (unsigned char *left; (left = *(unsigned char **)(right + 8)) != NULL;) {
            right = left;
        }
        return right;
    }
    unsigned char *parent = *(unsigned char **)n;
    while (*(unsigned char **)(parent + 8) != n) {
        n = parent;
        parent = *(unsigned char **)n;
    }
    return parent;
}
/* The entry's map node of field whose record list holds node, NULL when none. */
static unsigned char *rso_map_node(unsigned char *entry, const unsigned char *field,
                                   const unsigned char *node) {
    unsigned char *const header = entry + 0x10;
    unsigned steps = 0;
    for (unsigned char *m = *(unsigned char **)(entry + 0x30); m != header && steps < 65536;
         m = rso_next(m), steps++) {
        if (*(unsigned char **)(m + 0x20) != field) {
            continue;
        }
        unsigned char *const list = *(unsigned char **)(m + 0x28);
        unsigned k = 0;
        for (unsigned char *r = *(unsigned char **)list; r != list && k < 1000000;
             r = *(unsigned char **)r, k++) {
            if (r == node) {
                return m;
            }
        }
    }
    return NULL;
}
/* An object reference given back (X4's: the count +0x40, the state +0x44, the release through +0x38). */
static void rso_release(unsigned char *object) {
    if (!object) {
        return;
    }
    unsigned char *const block = object + 0x38;
    if (InterlockedDecrement((volatile LONG *)(block + 8)) != 0) {
        return;
    }
    if (InterlockedCompareExchange((volatile LONG *)(block + 0xc), 3, 2) == 2) {
        (**(void (***)(void *))block)(block);
    }
}
static void *rso_make(void *field, void **out, void *record, void *cell, void *ctx) {
    return ((rso_make_fn)(*(void ***)field)[0xa8 / 8])(field, out, record, cell, ctx);
}

/* ---- The hooks ---- */

/* X4's call of slot 21 in the search: held while its search runs on this thread, else made. */
static void *rso_hold(void *field, void **out, void *record, void *cell, void *ctx) {
    if (rso_thread && rso_thread == GetCurrentThreadId()) {
        if (rso_count < RSO_HELD) {
            rso_held[rso_count] = (rso_held_t){field, record, cell, NULL, NULL, rso_count};
            ++rso_count;
            InterlockedIncrement64(&rso_held_total);
            *out = NULL;
            return out;
        }
        InterlockedIncrement64(&rso_overflow);
    }
    return rso_make(field, out, record, cell, ctx);
}
/* Each held record's entry (the store's active list, copied under its lock) and its map node. */
static void rso_resolve(unsigned char *store) {
    static unsigned char *entries[65536];
    size_t count = 0;
    EnterCriticalSection((LPCRITICAL_SECTION)(store + 0x68));
    unsigned char **const begin = *(unsigned char ***)(store + 0x40),
                          **const end = *(unsigned char ***)(store + 0x48);
    count = (size_t)(end - begin);
    if (count > sizeof(entries) / sizeof(*entries)) {
        count = sizeof(entries) / sizeof(*entries);
    }
    memcpy(entries, begin, count * sizeof(*entries));
    LeaveCriticalSection((LPCRITICAL_SECTION)(store + 0x68));
    for (unsigned h = 0; h < rso_count; h++) {
        rso_held_t *const r = &rso_held[h];
        for (size_t i = 0; i < count && !r->entry; i++) {
            if (*(unsigned char **)(entries[i] + 0x8e0) != r->cell) {
                continue;
            }
            EnterCriticalSection((LPCRITICAL_SECTION)(entries[i] + 0x8f0));
            if (rso_map_node(entries[i], r->field, r->record - 0x10)) {
                r->entry = entries[i];
            }
            LeaveCriticalSection((LPCRITICAL_SECTION)(entries[i] + 0x8f0));
        }
    }
}
/* Held records of one entry: by their bytes (position, rotation, drift, spin, time, yield), then by seq. The
 * word at +0x6c is not compared: X4 never writes it (its bytes differ per process). */
#define RSO_RECORD_KEY 0x6cu
static int rso_less(const rso_held_t *a, const rso_held_t *b) {
    const int c = memcmp(a->record, b->record, RSO_RECORD_KEY);
    return c ? c < 0 : a->seq < b->seq;
}
static void rso_sort(rso_held_t *run, unsigned n) {
    for (unsigned i = 1; i < n; i++) {
        const rso_held_t x = run[i];
        unsigned j = i;
        for (; j > 0 && rso_less(&x, &run[j - 1]); j--) {
            run[j] = run[j - 1];
        }
        run[j] = x;
    }
}
/* One held record made, as X4's search does on a make: into the result, the context's last object, the record
 * out of its list. The entry's lock is held. */
static void rso_make_one(rso_held_t *r, void *result, void *ctx[2]) {
    unsigned char *const node = r->record - 0x10;
    unsigned char *const map = rso_map_node(r->entry, r->field, node);
    if (!map) {
        ++rso_unresolved;
        return;
    }
    void *object = NULL;
    rso_make(r->field, &object, r->record, r->cell, ctx);
    if (!object) {
        ++rso_failed;
        return;
    }
    ++rso_made;
    ctx[1] = object;
    void *copy = object;
    (rso_x4.push ? rso_x4.push : (void (*)(void *, void **))(void *)X4P(RSO_PUSH))(result, &copy);
    unsigned char *const next = *(unsigned char **)node, *const prev = *(unsigned char **)(node + 8);
    *(unsigned char **)prev = next;
    *(unsigned char **)(next + 8) = prev;
    --*(uint64_t *)(map + 0x30);
    (rso_x4.free_node ? rso_x4.free_node : (void (*)(void *, size_t))(void *)X4P(RSO_FREE))(node, 0xa0);
    rso_release(object);
}
/* The end of an entry's makes: its temp zone context given back, as X4's search does. */
static void rso_ctx_end(void *ctx[2]) {
    if (!ctx[0]) {
        return;
    }
    (rso_x4.ctx_done ? rso_x4.ctx_done : (void (*)(void *))(void *)X4P(RSO_CTX_DONE))(ctx[0]);
    if (rso_x4.heap_init) {
        rso_x4.heap_init();
    } else {
        void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        unsigned char *const block = tls ? (unsigned char *)tls[0] : NULL;
        if (block && !block[0x310]) {
            block[0x310] = 1;
            ((void (*)(void))(void *)X4P(RSO_HEAP_INIT))();
        }
    }
    (rso_x4.ctx_free ? rso_x4.ctx_free : (void (*)(void *))(void *)X4P(RSO_CTX_FREE))(ctx[0]);
    ctx[0] = NULL;
}
/* The held records made: runs of one entry in X4's walk order, each run by the records' bytes. */
static void rso_flush(unsigned char *store, void *result) {
    rso_resolve(store);
    for (unsigned start = 0; start < rso_count;) {
        unsigned end = start + 1;
        while (end < rso_count && rso_held[end].entry == rso_held[start].entry) {
            ++end;
        }
        unsigned char *const entry = rso_held[start].entry;
        if (!entry) {
            rso_unresolved += end - start;
            start = end;
            continue;
        }
        rso_sort(rso_held + start, end - start);
        void *ctx[2] = {NULL, NULL};
        EnterCriticalSection((LPCRITICAL_SECTION)(entry + 0x8f0));
        for (unsigned h = start; h < end; h++) {
            rso_make_one(&rso_held[h], result, ctx);
        }
        rso_ctx_end(ctx);
        LeaveCriticalSection((LPCRITICAL_SECTION)(entry + 0x8f0));
        start = end;
    }
    rso_count = 0;
}
/* What the action asks the search. */
typedef struct {
    void *store, *result;
    float *position;
    void *frame;
    float a, b, c;
    char d, e, f, i;
    int32_t g;
    int64_t h;
} rso_ask_t;
typedef void (*rso_look_fn)(const rso_ask_t *ask);
/* A script that asks from outside about a sector one PC works out for all gets nothing of what this PC has
 * there: perf/sector_owner/offered.rs has this PC look and takes the result back, or does not look at all.
 * It stands around the search AND the makes, for only behind them is all in the result. X4's call belongs to
 * this file alone: with two owners the second finds no X4 bytes there, and region_camera takes all back. */
#ifdef X4_RUST_BRIDGE
extern void x4sown_store_search(rso_look_fn look, const rso_ask_t *ask, void *result);
#else
static unsigned test_rso_asked, test_rso_silent; /* tests: how often it was asked; nobody looks */
static void x4sown_store_search(rso_look_fn look, const rso_ask_t *ask, void *result) {
    (void)result;
    ++test_rso_asked;
    if (!test_rso_silent) {
        look(ask);
    }
}
#endif
/* X4's search with its makes held, then the held records made. */
static void rso_look(const rso_ask_t *q) {
    const rso_search_fn search = rso_x4.search ? rso_x4.search : (rso_search_fn)(void *)X4P(RSO_SEARCH);
    const DWORD self = GetCurrentThreadId();
    if (rso_thread) { /* another search holds: X4's own order for this one (not seen in play) */
        search(q->store, q->result, q->position, q->frame, q->a, q->b, q->c, q->d, q->e, q->f, q->g, q->h,
               q->i);
        return;
    }
    ++rso_searches;
    rso_count = 0;
    rso_thread = self;
    search(q->store, q->result, q->position, q->frame, q->a, q->b, q->c, q->d, q->e, q->f, q->g, q->h, q->i);
    rso_thread = 0;
    if (rso_count) {
        rso_flush((unsigned char *)q->store, q->result);
    }
}
/* The action's call of the search. */
static void rso_search(void *store, void *result, float *position, void *frame, float a, float b, float c,
                       char d, char e, char f, int32_t g, int64_t h, char i) {
    const rso_ask_t ask = {store, result, position, frame, a, b, c, d, e, f, i, g, h};
    x4sown_store_search(rso_look, &ask, result);
}

/* ---- Install, check, remove (main thread, the MoveWorker parked: region_camera's group install) ---- */

static int32_t rso_rel(unsigned site, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(site) + 5));
}
static const unsigned char rso_make_original[7] = {0xff, 0x90, 0xa8, 0x00, 0x00, 0x00, 0x90};
static void rso_make_patched(unsigned char code[7]) {
    const int32_t rel = rso_rel(RSO_MAKE_SITE, rso_page + 16);
    code[0] = 0xe9;
    memcpy(code + 1, &rel, 4);
    code[5] = code[6] = 0x90;
}
/* page +0: jmp [rip] -> rso_search; +16: mov rax, rso_hold; call rax; jmp [rip] -> the site's resume. */
static void rso_page_bytes(unsigned char *p) {
    void *const search = (void *)rso_search, *const hold = (void *)rso_hold;
    const void *const resume = X4P(RSO_MAKE_RESUME);
    memset(p, 0xcc, 64);
    p[0] = 0xff, p[1] = 0x25, memset(p + 2, 0, 4), memcpy(p + 6, &search, 8);
    p[16] = 0x48, p[17] = 0xb8, memcpy(p + 18, &hold, 8);
    p[26] = 0xff, p[27] = 0xd0;
    p[28] = 0xff, p[29] = 0x25, memset(p + 30, 0, 4), memcpy(p + 34, &resume, 8);
}
static unsigned char *rso_alloc_near(void) {
    const uintptr_t at = (uintptr_t)(X4P(RSO_SEARCH)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), RSO_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t lo = (intptr_t)p - (intptr_t)(X4P(RSO_ACTION_CALL) + 5),
                           hi = (intptr_t)(p + RSO_PAGE) - (intptr_t)(X4P(RSO_SEARCH));
            if (lo >= INT32_MIN && lo <= INT32_MAX && hi >= INT32_MIN && hi <= INT32_MAX) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* 1 both sites ours, 0 both X4's, -1 anything else. */
static int rso_sites_state(void) {
    unsigned char call[5], make[7], ours[7];
    if (!read_local(X4P(RSO_ACTION_CALL), call, 5) || !read_local(X4P(RSO_MAKE_SITE), make, 7) ||
        call[0] != 0xe8) {
        return -1;
    }
    int32_t rel;
    memcpy(&rel, call + 1, 4);
    const int x4_call = rel == rso_rel(RSO_ACTION_CALL, X4P(RSO_SEARCH)),
              x4_make = !memcmp(make, rso_make_original, 7);
    if (x4_call && x4_make) {
        return 0;
    }
    if (!rso_page) {
        return -1;
    }
    rso_make_patched(ours);
    return rel == rso_rel(RSO_ACTION_CALL, rso_page) && !memcmp(make, ours, 7) ? 1 : -1;
}
static int rso_install(void) {
    if (rso_installed) {
        return 1;
    }
    if (rso_sites_state() != 0 || (!rso_page && !(rso_page = rso_alloc_near()))) {
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(rso_page, RSO_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    rso_page_bytes(rso_page);
    if (!VirtualProtect(rso_page, RSO_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), rso_page, RSO_PAGE);
    unsigned char make[7];
    rso_make_patched(make);
    if (!view_cas_bytes(RSO_MAKE_SITE, rso_make_original, make, 7)) {
        return 0;
    }
    const int32_t x4 = rso_rel(RSO_ACTION_CALL, X4P(RSO_SEARCH)), ours = rso_rel(RSO_ACTION_CALL, rso_page);
    if (!view_cas_bytes(RSO_ACTION_CALL + 1, (const unsigned char *)&x4, (const unsigned char *)&ours, 4)) {
        (void)view_cas_bytes(RSO_MAKE_SITE, make, rso_make_original, 7);
        return 0;
    }
    rso_installed = 1;
    rso_restored = 0;
    return 1;
}
static int rso_owned(void) {
    if (!rso_installed) {
        return 1;
    }
    unsigned char page[64];
    rso_page_bytes(page);
    return rso_sites_state() == 1 && !memcmp(rso_page, page, 64);
}
static int rso_remove(void) {
    if (!rso_installed) {
        return 1;
    }
    unsigned char make[7];
    rso_make_patched(make);
    const int32_t x4 = rso_rel(RSO_ACTION_CALL, X4P(RSO_SEARCH)), ours = rso_rel(RSO_ACTION_CALL, rso_page);
    if (!view_cas_bytes(RSO_ACTION_CALL + 1, (const unsigned char *)&ours, (const unsigned char *)&x4, 4) ||
        !view_cas_bytes(RSO_MAKE_SITE, make, rso_make_original, 7)) {
        return 0;
    }
    rso_installed = 0;
    rso_restored = 1;
    return 1;
}
/* REGION_CAMERA's spawn_order= field: installed/searches/held/made/failed/unresolved/overflow. */
static int rso_status(char *out, size_t capacity) {
    return snprintf(out, capacity, "%d/%llu/%lld/%llu/%llu/%llu/%lld",
                    rso_installed, (unsigned long long)rso_searches,
                    (long long)InterlockedCompareExchange64(&rso_held_total, 0, 0),
                    (unsigned long long)rso_made,
                    (unsigned long long)rso_failed, (unsigned long long)rso_unresolved,
                    (long long)InterlockedCompareExchange64(&rso_overflow, 0, 0));
}
