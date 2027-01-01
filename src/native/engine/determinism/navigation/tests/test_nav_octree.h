/* native_gate_nav_octree: builds wait for the gate's join in 'sync'. */
#ifdef X4_RUST_BRIDGE
extern void x4ppar_flies_on(int on); /* navigation/path_parallel/alone.rs */
extern uint64_t x4ppar_octrees_lacked(void);
#endif
/* A cache with the two request counts (+0x338, +0x378) and a builder thread
 * that runs the native loop's shape: pop, build, Sleep(1) and retry on 0. */
static __attribute__((aligned(16))) unsigned char test_noct_cache[0x400];
static volatile LONG test_noct_stop, test_noct_loops;
static uint64_t test_noct_queue[64];
static unsigned test_noct_head, test_noct_tail;
static CRITICAL_SECTION test_noct_queue_lock;
static volatile LONG test_noct_invalid; /* this ID's build is deferred */
static volatile LONG test_noct_slow;    /* a build that never ends while set */
static HANDLE test_noct_wake;           /* the request semaphore */
static volatile LONG test_noct_working; /* the builder is between a wake and its empty pop */
static uint64_t test_noct_built[64];
static volatile LONG test_noct_built_count;
static void test_noct_counts(void) {
    uint64_t pending = test_noct_tail - test_noct_head, zero = 0;
    memcpy(test_noct_cache + 0x338, &pending, 8);
    memcpy(test_noct_cache + 0x378, &zero, 8);
}
static void test_noct_request(uint64_t id) {
    EnterCriticalSection(&test_noct_queue_lock);
    test_noct_queue[test_noct_tail++ % 64] = id;
    test_noct_counts();
    LeaveCriticalSection(&test_noct_queue_lock);
    ReleaseSemaphore(test_noct_wake, 1, NULL);
}
static uint64_t test_noct_fake_pop(void *cache, uint8_t *flag) {
    assert(cache == test_noct_cache);
    uint64_t id = 0;
    EnterCriticalSection(&test_noct_queue_lock);
    if (test_noct_head != test_noct_tail) {
        id = test_noct_queue[test_noct_head++ % 64];
        test_noct_counts();
    }
    LeaveCriticalSection(&test_noct_queue_lock);
    *flag = (uint8_t)(id & 1);
    return id;
}
static uint8_t test_noct_fake_build(void *cache, uint64_t id, uint32_t flag) {
    assert(cache == test_noct_cache && flag == (id & 1));
    if ((LONG)id == InterlockedCompareExchange(&test_noct_invalid, 0, 0)) {
        return 0;
    }
    while (InterlockedCompareExchange(&test_noct_slow, 0, 0) &&
           !InterlockedCompareExchange(&test_noct_stop, 0, 0)) {
        Sleep(1);
    }
    Sleep(2); /* a mesh load and the build */
    LONG at = InterlockedIncrement(&test_noct_built_count) - 1;
    test_noct_built[at % 64] = id;
    return 1;
}
static DWORD WINAPI test_noct_builder(LPVOID unused) {
    (void)unused;
    while (!InterlockedCompareExchange(&test_noct_stop, 0, 0)) {
        if (WaitForSingleObject(test_noct_wake, 5) != WAIT_OBJECT_0) {
            continue;
        }
        InterlockedExchange(&test_noct_working, 1);
        uint8_t flag = 0;
        uint64_t id = noct_pop_with(test_noct_fake_pop, test_noct_cache, &flag);
        while (id && !InterlockedCompareExchange(&test_noct_stop, 0, 0)) {
            InterlockedIncrement(&test_noct_loops);
            if (noct_build_with(test_noct_fake_build, test_noct_cache, id, flag)) {
                id = noct_pop_with(test_noct_fake_pop, test_noct_cache, &flag);
            } else {
                Sleep(1);
            }
        }
        InterlockedExchange(&test_noct_working, 0);
    }
    return 0;
}
/* Idle = the queue is empty and the builder has made its empty pop after the
 * last build: a request it has taken but not yet marked held still counts as work. */
static int test_noct_idle(void) {
    EnterCriticalSection(&test_noct_queue_lock);
    int empty = test_noct_head == test_noct_tail;
    LeaveCriticalSection(&test_noct_queue_lock);
    return empty && !InterlockedCompareExchange(&test_noct_working, 0, 0) && !noct_busy && !noct_held;
}
static void test_noct_settle(void) {
    for (int i = 0; i < 5000 && !test_noct_idle(); i++) {
        Sleep(2);
    }
}
/* Waits (at most 10 s) until the builder has popped a request and waits in the closed build. */
static void test_noct_wait_waited(uint64_t count) {
    for (int i = 0; i < 5000 && !(noct_held && noct_waited >= count); i++) {
        Sleep(2);
    }
}
static void test_nav_octree(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    DWORD saved_ui = ui_thread;
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 20;
    ui_thread = GetCurrentThreadId();
    InitializeCriticalSection(&test_noct_queue_lock);
    test_noct_wake = CreateSemaphoreW(NULL, 0, 64, NULL);
    assert(test_noct_wake);
    memset(test_noct_cache, 0, sizeof(test_noct_cache));
    test_noct_head = test_noct_tail = 0;
    test_noct_counts();
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    if (!noct_open) {
        noct_open = CreateEventW(NULL, TRUE, TRUE, NULL);
    }
    assert(noct_open);
    noct_installed = 1;
    noct_failures = 0;
    noct_rows = 0;
    HANDLE builder = CreateThread(NULL, 0, test_noct_builder, NULL, 0, NULL);
    assert(builder);
    /* Observe: builds run as they come, rows carry the tick read on the builder thread. */
    noct_mode = NOCT_OBSERVE;
    noct_closed = 0;
    test_noct_request(0x101);
    test_noct_request(0x102);
    test_noct_settle();
    assert(test_noct_built_count == 2 && noct_builds == 2 && noct_free_builds == 2 && !noct_join_builds &&
           noct_pops == 2 && !noct_held);
    assert(noct_join_with(test_noct_cache, NULL, 0, 1000) && !noct_joins); /* observe never joins */
    char text[192];
    assert(noct_row_text(0, text, sizeof(text)) &&
           strstr(text, "tick=20 key=0000000000000000 klass=2 flag=1 joined=0 us="));
    assert(!noct_row_text(2, text, sizeof(text)));
    /* Sync: the first join closes the builds; requests of a frame wait for the
     * next join and are all built there. */
    noct_mode = NOCT_SYNC;
    assert(noct_join_with(test_noct_cache, NULL, 0, 1000) && noct_joins == 1 && noct_closed);
    stats.issued = 21;
    test_noct_request(0x201);
    test_noct_request(0x202);
    test_noct_request(0x203);
    Sleep(40);
    test_noct_wait_waited(1);
    assert(test_noct_built_count == 2 && noct_held &&
           noct_waited == 1); /* popped one, waiting in the build */
    stats.issued = 22;
    assert(noct_join_with(test_noct_cache, NULL, 0, 2000));
    assert(test_noct_built_count == 5 && noct_builds == 5 && noct_join_builds == 3 && noct_joins == 2 &&
           noct_closed && !noct_held && noct_last_pending == 2);
    assert(noct_row_text(4, text, sizeof(text)) && strstr(text, "tick=22 ") && strstr(text, " joined=1 "));
    Sleep(20);
    assert(test_noct_built_count == 5);
    /* A deferred ID (invalidated sets) holds the requests behind it until it can be built;
     * the join does not wait for it. */
    InterlockedExchange(&test_noct_invalid, 0x301);
    test_noct_request(0x301);
    test_noct_request(0x302);
    assert(noct_join_with(test_noct_cache, NULL, 0, 2000) && noct_held && noct_deferred &&
           noct_held_deferred == 1 && test_noct_built_count == 5);
    assert(noct_deferrals >= 1 && noct_closed && test_noct_tail - test_noct_head == 1);
    InterlockedExchange(&test_noct_invalid, 0);
    Sleep(20);
    assert(test_noct_built_count == 5); /* closed: nothing builds inside a frame */
    assert(noct_join_with(test_noct_cache, NULL, 0, 2000) && test_noct_built_count == 7 && !noct_held &&
           test_noct_head == test_noct_tail);
    /* A build that does not end within the join's time fails closed and leaves the builds open. */
    InterlockedExchange(&test_noct_slow, 1);
    test_noct_request(0x401);
    Sleep(10);
    assert(!noct_join_with(test_noct_cache, NULL, 0, 30) && !strcmp(noct_stage, "join_timeout") &&
           noct_failures == 1 && !noct_closed);
    assert(!noct_join_with(test_noct_cache, NULL, 0, 30)); /* failed: no further joins */
    InterlockedExchange(&test_noct_slow, 0);
    test_noct_settle();
    assert(test_noct_built_count == 8);
    char status[1536];
    assert(noct_status(status, sizeof(status)) && strstr(status, "mode=sync installed=1 ") &&
           strstr(status, " builds=8 ") && strstr(status, " stage=join_timeout failures=1"));
    /* Restore opens a closed gate: a waiting build proceeds. */
    noct_failures = 0;
    noct_stage = "armed";
    assert(noct_join_with(test_noct_cache, NULL, 0, 2000) && noct_closed);
    test_noct_request(0x501);
    Sleep(20);
    test_noct_wait_waited(2);
    assert(test_noct_built_count == 8 && noct_waited >= 2);
    noct_open_builds();
    test_noct_settle();
    assert(test_noct_built_count == 9 && !noct_closed);
    InterlockedExchange(&test_noct_stop, 1);
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    CloseHandle(test_noct_wake);
    DeleteCriticalSection(&test_noct_queue_lock);
    /* Arming refusals on the zero image; sites are calls (and two tail jumps) to their targets. */
    assert(NOCT_JOIN_MS == 180000u);
    noct_installed = 0;
    noct_mode = NOCT_OFF;
    noct_rows = 0;
    noct_failures = 0;
    noct_stage = "idle";
    noct_pops = noct_builds = noct_deferrals = noct_join_builds = noct_free_builds = noct_build_us =
            noct_max_build_us = noct_waited = 0;
    noct_joins = noct_join_passes = noct_join_us = noct_max_join_us = noct_last_pending = noct_max_pending =
            noct_held_deferred = noct_asks_held = 0;
    noct_held = noct_deferred = noct_busy = noct_closed = noct_joining = 0;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    assert(!noct_arm(NOCT_SYNC, 0, 0) && !strcmp(noct_stage, "site") && !noct_installed &&
           !noct_arm(NOCT_OFF, 0, 0) && !noct_arm(NOCT_AGREED + 1, 30, 0));
    assert(!noct_arm(NOCT_DEADLINE, 0, 0) && !strcmp(noct_stage, "delay") &&
           !noct_arm(NOCT_DEADLINE, NOCT_DELAY_MAX + 1, 0));
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        unsigned char call[5] = {noct_sites[i].op};
        int32_t d = noct_rel_to(i, X4P(noct_sites[i].target));
        memcpy(call + 1, &d, 4);
        memcpy(X4P(noct_sites[i].rva), call, 5);
        assert(noct_site_state(i) == 0);
    }
    X4P(noct_sites[5].rva)[0] = 0xe8;
    assert(noct_site_state(5) < 0);
    X4P(noct_sites[5].rva)[0] = 0xe9; /* a tail jump stays a jump */
    assert(!noct_arm(NOCT_SYNC, 0, 0) &&
           !strcmp(noct_stage, "pins")); /* the zero image's blocks do not match */
    assert(!noct_arm(NOCT_DEADLINE, 30, 0) && !strcmp(noct_stage, "pins") && noct_mode == NOCT_OFF);
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        memset(X4P(noct_sites[i].rva), 0, 5);
    }
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    noct_stage = "idle";
    printf("nav octree observe/sync join/deferral/timeout/restore tests PASS\n");
}
/* 'deadline': fake cache (build lock +0x30, request counts), octree maps, objects and busy sets. */
static __attribute__((aligned(16))) unsigned char test_nd_cache[0x400];
/* The octree's layout as NavOctreeBuilder 0x1094100 makes it: refcount +0, origin +0x10, cell size +0x20,
 * cells [+0x28, +0x30) of 12 bytes, depth +0x40 (id/flag are the test's own bookkeeping). */
typedef struct {
    LONG refs;
    uint32_t pad0;
    uint64_t id;
    float origin[4];
    float cell;
    uint32_t pad1;
    unsigned char *begin, *end, *cap;
    uint8_t level;
    unsigned char pad2[3];
    unsigned flag;
    unsigned char cells[3 * 24];
} test_nd_octree;
static test_nd_octree test_nd_pool[64];
static unsigned test_nd_pool_used;
static struct {
    uint64_t key;
    test_nd_octree *octree;
} test_nd_map[64];
static unsigned test_nd_map_count;
static uint64_t test_nd_busy[8];
static unsigned test_nd_busy_count;
static int test_nd_ignore_busy, test_nd_moment;
static unsigned test_nd_requests;
static uint64_t test_nd_last_request;
static unsigned test_nd_builds;
typedef struct {
    void *vtable;
    uint64_t id;
} test_nd_object;
static test_nd_octree **test_nd_slot(uint64_t key) {
    for (unsigned i = 0; i < test_nd_map_count; i++) {
        if (test_nd_map[i].key == key) {
            return &test_nd_map[i].octree;
        }
    }
    return NULL;
}
static int test_nd_is_busy(uint64_t id) {
    for (unsigned i = 0; i < test_nd_busy_count; i++) {
        if (test_nd_busy[i] == id) {
            return 1;
        }
    }
    return 0;
}
static void *test_nd_make(void *builder) {
    test_nd_octree *o = builder;
    o->refs = 1;
    return o;
}
static uint8_t test_nd_build(void *cache, uint64_t id, uint32_t flag) {
    assert(cache == test_nd_cache);
    EnterCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    if (!test_nd_ignore_busy && test_nd_is_busy(id)) {
        LeaveCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
        return 0;
    }
    assert(test_nd_pool_used < 64);
    test_nd_octree *o = &test_nd_pool[test_nd_pool_used++];
    o->id = id;
    o->flag = flag;
    /* Content from the object alone, unless test_nd_moment changes it (a
     * build from another moment's state). */
    memset(o->cells, 0, sizeof(o->cells));
    memcpy(o->cells, &id, 8);
    o->cells[30] = (unsigned char)test_nd_moment;
    o->origin[0] = 1.0f;
    o->cell = 8.0f;
    o->level = 2;
    o->begin = o->cells;
    o->end = o->cells + sizeof(o->cells);
    o->cap = o->end;
    void *made = noct_octree_with(test_nd_make, o);
    assert(made == o);
    uint64_t key = id * 2 + (flag & 1);
    test_nd_octree **slot = test_nd_slot(key);
    if (slot) {
        *slot = o;
    } else {
        test_nd_map[test_nd_map_count].key = key;
        test_nd_map[test_nd_map_count++].octree = o;
    }
    ++test_nd_builds;
    LeaveCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    return 1;
}
static void test_nd_request(void *cache, uint64_t id, uint32_t flag) {
    assert(cache == test_nd_cache && flag < 2);
    ++test_nd_requests;
    test_nd_last_request = id * 2 + flag;
}
static void test_nd_invalidate(void *object) {
    uint64_t id = ((test_nd_object *)object)->id;
    for (unsigned i = test_nd_map_count; i-- > 0;) {
        if (test_nd_map[i].key >> 1 == id) {
            test_nd_map[i] = test_nd_map[--test_nd_map_count];
        }
    }
    test_nd_busy[test_nd_busy_count++] = id;
}
static void **test_nd_get(void *cache, void **out, void *object, uint32_t flag, uint32_t ask) {
    assert(cache == test_nd_cache);
    uint64_t key = ((test_nd_object *)object)->id * 2 + (flag & 1);
    test_nd_octree **slot = test_nd_slot(key);
    if (slot) {
        InterlockedIncrement(&(*slot)->refs);
        *out = *slot;
    } else {
        *out = NULL;
        if (ask & 0xff) {
            test_nd_request(cache, key >> 1, flag & 1);
        }
    }
    return out;
}
static void *test_nd_lookup(test_nd_object *object, uint32_t flag, uint32_t ask) {
    void *out = (void *)1;
    assert(noct_get_with(test_nd_get, test_nd_request, 0, test_nd_cache, &out, object, flag, ask) == &out);
    if (out) {
        InterlockedDecrement(&((test_nd_octree *)out)->refs); /* the consumer lets go */
    }
    return out;
}
/* Nothing is asked for. */
static uint64_t test_nd_pop_none(void *cache, uint8_t *flag) {
    assert(cache == test_nd_cache && flag);
    return 0;
}
/* The builder thread's view of one pop and build (single-threaded here). */
static uint8_t test_nd_builder(uint64_t id, uint32_t flag) {
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    return noct_build_with(test_nd_build, test_nd_cache, id, flag);
}
/* A build during which the game asks for its octree (once more) and for another one; with test_nd_drop the object
 * is invalidated between the build's start and the requests. */
static test_nd_object *test_nd_drop;
static uint8_t test_nd_build_asked(void *cache, uint64_t id, uint32_t flag) {
    const unsigned before = test_nd_requests;
    if (test_nd_drop) {
        noct_invalidate_with(test_nd_invalidate, 4, test_nd_drop);
        test_nd_busy_count = 0;
    }
    noct_request_with(test_nd_request, cache, id, flag);
    assert(test_nd_requests == before + (test_nd_drop ? 1 : 0));
    noct_request_with(test_nd_request, cache, id, flag ^ 1u);
    assert(test_nd_requests == before + (test_nd_drop ? 2 : 1) &&
           test_nd_last_request == id * 2 + (flag ^ 1u));
    return test_nd_build(cache, id, flag);
}
static void test_nav_octree_deadline(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_phase = boot_phase;
    DWORD saved_ui = ui_thread, saved_main = main_thread;
    main_thread = 0; /* this thread plays the builder's as well: only its builds can be dropped */
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    memset(test_nd_cache, 0, sizeof(test_nd_cache));
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_DEADLINE;
    noct_delay = 30;
    noct_installed = 1;
    noct_stage = "armed";
    static test_nd_object a = {NULL, 0x500}, b = {NULL, 0x600}, c = {NULL, 0x700}, d = {NULL, 0x800},
                          e = {NULL, 0x900};
    /* This PC's own HUD looks at a station nobody has asked for: it reads 'none' and asks for nothing. */
    stats.issued = 9;
    uirep_ui_depth = 1;
    assert(!test_nd_lookup(&a, 1, 1) && !test_nd_requests && !noct_requested && !noct_live && noct_view_asks == 1);
    assert(!test_nd_lookup(&a, 1, 0) && noct_view_asks == 1);
#if defined(X4_RUST_BRIDGE) && !defined(X4MP_RUST_NAV_OCTREE)
    /* So does a ship that is flown on through steps it missed; that it found none is counted, and of nobody else. */
    const uint64_t lacked = x4ppar_octrees_lacked();
    x4ppar_flies_on(1);
    assert(!test_nd_lookup(&a, 1, 1) && !test_nd_requests && x4ppar_octrees_lacked() == lacked + 1);
    x4ppar_flies_on(0);
    assert(!test_nd_lookup(&a, 1, 1) && x4ppar_octrees_lacked() == lacked + 1);
#endif
    uirep_ui_depth = 0;
    /* A request at tick 10 is due at 40: built at 12, hidden until the join of 40. */
    stats.issued = 10;
    noct_request_with(test_nd_request, test_nd_cache, 0x500, 1);
    assert(test_nd_requests == 1 && noct_requested == 1 && noct_live == 1 && noct_next_due == 40);
    noct_request_with(test_nd_request, test_nd_cache, 0x500, 1);
    assert(noct_requested == 1 && test_nd_requests == 2); /* one record */
    stats.issued = 12;
    assert(test_nd_builder(0x500, 1) && test_nd_builds == 1 && noct_hidden_count == 1);
    test_nd_octree *p1 = *test_nd_slot(0x500 * 2 + 1);
    assert(p1->refs == 1);
    stats.issued = 20;
    /* Finished and hidden: X4 is not asked to build the same octree again, however often it is looked up. */
    for (unsigned i = 0; i < 5; i++) {
        assert(!test_nd_lookup(&a, 1, 1) && p1->refs == 1 && noct_hides == i + 1 && !noct_rerequests &&
               test_nd_requests == 2);
    }
    assert(!test_nd_lookup(&a, 1, 0) && test_nd_requests == 2); /* no build asked for: none made */
    assert(noct_join_with(test_nd_cache, test_nd_build, 20, 1000) && noct_drained &&
           noct_joins == 1); /* first join: nothing pending */
    assert(noct_join_with(test_nd_cache, test_nd_build, 39, 1000) && !noct_published &&
           !test_nd_lookup(&a, 1, 0));
    assert(noct_join_with(test_nd_cache, test_nd_build, 40, 1000) && noct_published == 1 && !noct_live &&
           !noct_hidden_count && !noct_inline);
    stats.issued = 41;
    assert(test_nd_lookup(&a, 1, 0) == p1);
    char text[256];
    assert(noct_row_text(0, text, sizeof(text)) &&
           strstr(text, "tick=40 key=0000000000000000 klass=2 flag=1 joined=0 us=") &&
           strstr(text, " cells=6 due=40"));
    {
        uint64_t c1 = 0, c2 = 0, c3 = 0, n = 0;
        test_nd_octree x, y;
        memcpy(&x, p1, sizeof(x));
        memcpy(&y, p1, sizeof(y));
        x.begin = x.cells;
        x.end = x.cells + sizeof(x.cells);
        y.begin = y.cells;
        y.end = y.cells + sizeof(y.cells);
        c1 = noct_content((unsigned char *)&x, &n);
        c2 = noct_content((unsigned char *)&y, &n);
        y.cells[30] ^= 1;
        c3 = noct_content((unsigned char *)&y, &n);
        assert(c1 && c1 == c2 && c3 != c1 && n == 6 && strstr(text, "content=") &&
               !strstr(text, "content=0000000000000000"));
    }
    /* Not built by its due tick: the join builds it on the main thread. */
    stats.issued = 50;
    noct_request_with(test_nd_request, test_nd_cache, 0x600, 0);
    assert(noct_next_due == 80);
    assert(noct_join_with(test_nd_cache, test_nd_build, 79, 1000) && !noct_inline && test_nd_builds == 1);
    assert(noct_join_with(test_nd_cache, test_nd_build, 80, 1000) && noct_inline == 1 &&
           test_nd_builds == 2 && noct_published == 2);
    assert(noct_row_text(1, text, sizeof(text)) && strstr(text, "tick=80 ") &&
           strstr(text, " flag=0 joined=1 ") && strstr(text, " due=80"));
    stats.issued = 81;
    assert(test_nd_lookup(&b, 0, 0) == *test_nd_slot(0x600 * 2));
    /* Still in the invalidated sets at its due tick: one frame later, decided by the frames. */
    stats.issued = 60;
    noct_request_with(test_nd_request, test_nd_cache, 0x700, 1);
    test_nd_busy[test_nd_busy_count++] = 0x700;
    assert(!test_nd_builder(0x700, 1) && noct_deferrals == 1);
    assert(noct_join_with(test_nd_cache, test_nd_build, 90, 1000) && noct_postponed == 1 &&
           noct_published == 2 && noct_next_due == 91);
    test_nd_busy_count = 0;
    assert(noct_join_with(test_nd_cache, test_nd_build, 91, 1000) && noct_published == 3 && noct_inline == 3);
    stats.issued = 92;
    assert(test_nd_lookup(&c, 1, 0));
    /* Popped before an invalidation: X4 dropped the request where the invalidation came first, so nothing is built and
     * the thread takes the next one. Asked again before the build: its octree stays hidden until the new request's
     * build replaces it. */
    stats.issued = 100;
    noct_request_with(test_nd_request, test_nd_cache, 0x800, 0);
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    noct_invalidate_with(test_nd_invalidate, 4, &d);
    assert(noct_invalidations == 1 && !noct_find(0x800 * 2) && !noct_live);
    const unsigned made = test_nd_builds;
    const uint64_t deferred = noct_deferrals, built = noct_builds;
    char undone[1536];
    noct_held = noct_deferred = 1;
    assert(noct_build_with(test_nd_build, test_nd_cache, 0x800, 0) == 1 && test_nd_builds == made &&
           noct_deferrals == deferred && noct_builds == built && !noct_held && !noct_deferred && !noct_busy &&
           !noct_stale && !noct_hidden_count);
    assert(noct_status(undone, sizeof(undone)) && strstr(undone, " snap_live=0 snap_unwanted=1 "));
    noct_request_with(test_nd_request, test_nd_cache, 0x800, 0);
    test_nd_ignore_busy = 1;
    assert(noct_build_with(test_nd_build, test_nd_cache, 0x800, 0));
    test_nd_ignore_busy = 0; /* it passed the busy check first */
    assert(noct_stale == 1 && noct_hidden_count == 1);
    stats.issued = 101;
    assert(!test_nd_lookup(&d, 0, 1) && test_nd_last_request == 0x800 * 2 && noct_live == 1);
    assert(noct_join_with(test_nd_cache, test_nd_build, 131, 1000) && noct_postponed == 2 &&
           noct_hidden_count == 1); /* still busy at 131 */
    test_nd_busy_count = 0;
    assert(test_nd_builder(0x800, 0) && noct_hidden_count == 1 &&
           noct_stale == 1); /* the new build replaces the stale octree, hidden until due */
    assert(noct_join_with(test_nd_cache, test_nd_build, 132, 1000) && !noct_hidden_count && !noct_live);
    stats.issued = 133;
    assert(test_nd_lookup(&d, 0, 0) == *test_nd_slot(0x800 * 2));
    /* A build nobody recorded (asked before arming) shows at once; a rebuild of a shown octree too. */
    assert(test_nd_builder(0x900, 1) && noct_unrecorded == 1 &&
           test_nd_lookup(&e, 1, 0) == *test_nd_slot(0x900 * 2 + 1));
    noct_request_with(test_nd_request, test_nd_cache, 0x500, 1);
    assert(!noct_live); /* shown: the record stays */
    assert(test_nd_builder(0x500, 1) && test_nd_lookup(&a, 1, 0) == *test_nd_slot(0x500 * 2 + 1) &&
           test_nd_lookup(&a, 1, 0) != p1);
    /* While an octree is built, a request for it does not reach X4 (it would build it a second time); one for
     * another octree does. After the build the finished octree is hidden until its due tick, as ever. */
    {
        static test_nd_object f = {NULL, 0xb00}, g = {NULL, 0xc00};
        const uint64_t requested = noct_requested, stale = noct_stale;
        stats.issued = 134;
        noct_request_with(test_nd_request, test_nd_cache, 0xb00, 0);
        assert(noct_build_with(test_nd_build_asked, test_nd_cache, 0xb00, 0) && !noct_building);
        assert(noct_requested == requested + 2 && noct_hidden_count == 1 && !test_nd_lookup(&f, 0, 1));
        assert(noct_join_with(test_nd_cache, test_nd_build, 164, 1000) && !noct_live && !noct_hidden_count &&
               test_nd_lookup(&f, 0, 0) && test_nd_lookup(&f, 1, 0));
        /* Its object invalidated during the build: the next request reaches X4, and the build before it is
         * stale and never shows. */
        test_nd_drop = &g;
        stats.issued = 165;
        noct_request_with(test_nd_request, test_nd_cache, 0xc00, 0);
        EnterCriticalSection(&noct_lock);
        noct_ctx.pop_serial = noct_serial;
        LeaveCriticalSection(&noct_lock);
        assert(noct_build_with(test_nd_build_asked, test_nd_cache, 0xc00, 0) && noct_stale == stale + 1);
        test_nd_drop = NULL;
        const unsigned before = test_nd_requests;
        assert(!test_nd_lookup(&g, 0, 1) && test_nd_requests == before + 1); /* not finished: asked for */
        assert(test_nd_builder(0xc00, 0) && !test_nd_lookup(&g, 0, 1) && test_nd_requests == before + 1);
        assert(noct_join_with(test_nd_cache, test_nd_build, 195, 1000) && !noct_live && !noct_hidden_count &&
               test_nd_lookup(&g, 0, 0));
        /* X4 refuses the build of an object just invalidated, and the thread keeps the request: one more request
         * for that octree does not reach X4 either, until the object is invalidated again. */
        static test_nd_object h = {NULL, 0xd00};
        stats.issued = 196;
        noct_request_with(test_nd_request, test_nd_cache, 0xd00, 0);
        noct_invalidate_with(test_nd_invalidate, 4, &h);
        noct_request_with(test_nd_request, test_nd_cache, 0xd00, 0);
        const unsigned asked = test_nd_requests;
        assert(!test_nd_builder(0xd00, 0) && noct_deferred && noct_building == 0xd00 * 2 && !noct_asks_held);
        noct_request_with(test_nd_request, test_nd_cache, 0xd00, 0);
        assert(test_nd_requests == asked && noct_asks_held == 1); /* the status says how often: asks_held= */
        noct_invalidate_with(test_nd_invalidate, 4, &h);
        assert(!noct_building);
        noct_request_with(test_nd_request, test_nd_cache, 0xd00, 0);
        assert(test_nd_requests == asked + 1 && noct_asks_held == 1);
        /* The thread's next one, or none: the mark is gone with the build before. */
        assert(!test_nd_builder(0xd00, 0) && noct_building == 0xd00 * 2);
        uint8_t taken = 0;
        assert(!noct_pop_with(test_nd_pop_none, test_nd_cache, &taken) && !noct_building && !noct_held);
        test_nd_busy_count = 0;
        assert(test_nd_builder(0xd00, 0) && !noct_building && !noct_deferred);
        assert(noct_join_with(test_nd_cache, test_nd_build, 226, 1000) && !noct_live && !noct_hidden_count &&
               test_nd_lookup(&h, 0, 0));
    }
    /* Stop shows everything; the status names the hitch. */
    stats.issued = 140;
    noct_request_with(test_nd_request, test_nd_cache, 0x600, 1);
    assert(test_nd_builder(0x600, 1) && noct_hidden_count == 1);
    char status[1536];
    assert(noct_status(status, sizeof(status)) && strstr(status, "mode=deadline installed=1 ") &&
           strstr(status, " delay=30 ") && strstr(status, " published=9 ") && strstr(status, " live=1 ") &&
           strstr(status, " inline=6 ") && strstr(status, " postponed=2 ") && strstr(status, " stale=2 ") &&
           strstr(status, " max_join_us=") && strstr(status, " hides="));
    noct_open_builds();
    assert(!noct_hidden_count && test_nd_lookup(&b, 1, 0));
    /* A full record table fails closed. */
    noct_record_count = NOCT_RECORDS * 3 / 4;
    EnterCriticalSection(&noct_lock);
    noct_note_request(0xa00, 0);
    LeaveCriticalSection(&noct_lock);
    assert(noct_failures == 1 && !strcmp(noct_stage, "records_full") &&
           !noct_join_with(test_nd_cache, test_nd_build, 150, 1000));
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OFF;
    noct_installed = 0;
    noct_stage = "idle";
    noct_delay = NOCT_DELAY_DEFAULT;
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    main_thread = saved_main;
    printf("nav octree deadline hide/publish/inline/postpone/stale/unrecorded/stop tests PASS\n");
}
/* 'agreed': three slots' reports through the wire decide when an octree shows; no join builds. */
static char test_na_report[64];
static test_nd_octree test_na_shared;
static void **test_na_existing(void *cache, void **out, void *root, uint32_t flag) {
    assert(cache == test_nd_cache && root == (void *)0x7007 && flag == 0);
    InterlockedIncrement(&test_na_shared.refs);
    *out = &test_na_shared;
    return out;
}
/* A build that finds its root-keyed octree already made: no new octree, no octree hook. */
static uint8_t test_na_noop_build(void *cache, uint64_t id, uint32_t flag) {
    void *out = NULL;
    assert(noct_existing_with(test_na_existing, cache, &out, (void *)0x7007, flag) == &out &&
           out == &test_na_shared);
    InterlockedDecrement(&test_na_shared.refs);
    (void)id;
    return 1;
}
static const char *test_na_report_now(void) {
    int n = noct_report_text(test_na_report, sizeof(test_na_report));
    test_na_report[n > 0 ? n : 0] = 0;
    return test_na_report;
}
#ifndef X4MP_RUST_NAV_OCTREE
/* What is this PC's own while a sector has an owner (own.h). */
static int test_no_alone;
static int test_no_is_alone(uint64_t id) {
    (void)id;
    return test_no_alone;
}
static void **test_no_lookup(void **out, uint64_t id) {
    (void)id;
    *out = NULL; /* nothing is known of its model */
    return out;
}
static unsigned test_no_taken;
static void test_no_take(void *cache, void *map, uint64_t id) {
    const int flag = map == test_nd_cache + X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT_FLAG1;
    assert(cache == test_nd_cache && (flag || map == test_nd_cache + X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT));
    ++test_no_taken;
    for (unsigned i = test_nd_map_count; i-- > 0;) {
        if (test_nd_map[i].key == id * 2 + (unsigned)flag) {
            test_nd_map[i] = test_nd_map[--test_nd_map_count];
        }
    }
}
/* While the thread works on this PC's own one everybody asks for it, and the join gives it up. */
static uint8_t test_no_build_met(void *cache, uint64_t id, uint32_t flag) {
    test_nd_octree lost;
    memset(&lost, 0, sizeof(lost));
    test_no_alone = 0;
    noct_request_with(test_nd_request, cache, id, flag);
    noct_own_join(cache);
    return noct_octree_with(test_nd_make, &lost) != NULL;
}
/* While the thread works on everybody's one this PC gives up its own one with the other flag. */
static uint8_t test_no_build_other(void *cache, uint64_t id, uint32_t flag) {
    noct_own_give(cache, id * 2 + (flag ^ 1u));
    return test_nd_build(cache, id, flag);
}
static void test_nav_octree_own(test_nd_object *a1, test_nd_object *a2, test_nd_object *a3) {
    char row[2048], receipt[160], reports[160];
    const noct_lookup_fn lookup = noct_lookup_original;
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    test_nd_pool_used = test_nd_map_count = test_nd_busy_count = 0;
    noct_alone_test = test_no_is_alone;
    noct_own_take_test = test_no_take;
    noct_join_request_test = test_nd_request;
    noct_lookup_original = test_no_lookup;
    test_no_taken = 0;
    /* Asked for in a sector with an owner: no number and no report, and there it is seen once it is built. */
    test_no_alone = 1;
    stats.issued = 60;
    noct_request_with(test_nd_request, test_nd_cache, 0xa01, 0);
    assert(noct_join_with(test_nd_cache, test_nd_build, 60, 1000) && !noct_next_index && !*test_na_report_now());
    assert(!test_nd_lookup(a1, 0, 0) && test_nd_builder(0xa01, 0) &&
           test_nd_lookup(a1, 0, 1) == *test_nd_slot(0xa01 * 2) && noct_own_looks == 1);
    /* Where everybody works it out it is not there; a look that only reads changes nothing. */
    test_no_alone = 0;
    assert(!test_nd_lookup(a1, 0, 0) && !noct_meet_count);
    /* One that asks: X4 is not asked in the step, the next join gives the own one up, asks and numbers it. */
    unsigned asked = test_nd_requests;
    assert(!test_nd_lookup(a1, 0, 1) && !test_nd_lookup(a1, 0, 1) && noct_meet_count == 1 && test_nd_requests == asked);
    stats.issued = 61;
    assert(noct_join_with(test_nd_cache, test_nd_build, 61, 1000) && test_no_taken == 1 && !test_nd_slot(0xa01 * 2) &&
           test_nd_requests == asked + 1 && noct_next_index == 1 && !noct_meet_count && !noct_hidden_count);
    /* From here on it is like any other: seen by all once all have it. */
    assert(test_nd_builder(0xa01, 0) && !test_nd_lookup(a1, 0, 0));
    const char *report = test_na_report_now();
    assert(*report && snprintf(reports, sizeof(reports), "%s,%s,%s", report, report, report) > 0);
    assert(noct_agree_text(62, 3, reports, 0, receipt, sizeof(receipt)));
    stats.issued = 62;
    assert(noct_join_with(test_nd_cache, test_nd_build, 62, 1000) && noct_shown_index == 1 &&
           test_nd_lookup(a1, 0, 0) == *test_nd_slot(0xa01 * 2));
    /* Asked for by everybody while the thread works on the own one: that build is thrown away. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa02, 1);
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    noct_build_with(test_no_build_met, test_nd_cache, 0xa02, 1);
    assert(noct_own_thrown == 1 && !noct_hidden_count && !test_nd_slot(0xa02 * 2 + 1));
    stats.issued = 63;
    assert(noct_join_with(test_nd_cache, test_nd_build, 63, 1000) && noct_next_index == 2 &&
           test_nd_builder(0xa02, 1) && !test_nd_lookup(a2, 1, 0));
    assert(noct_status(row, sizeof(row)) && strstr(row, " own=2:1:2:1"));
    /* Everybody asks for one of its own, and the object changes before the join: nothing is left to ask for on any PC. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
    assert(test_nd_builder(0xa03, 0));
    test_no_alone = 0;
    assert(!test_nd_lookup(a3, 0, 1) && noct_meet_count == 1);
    noct_invalidate_with(test_nd_invalidate, 4, a3);
    test_nd_busy_count = 0;
    asked = test_nd_requests;
    stats.issued = 64;
    assert(!noct_meet_count && noct_join_with(test_nd_cache, test_nd_build, 64, 1000) && noct_next_index == 2 &&
           !noct_find(0xa03 * 2) && test_nd_requests == asked);
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0); /* asked for once more: one number */
    stats.issued = 65;
    assert(noct_join_with(test_nd_cache, test_nd_build, 65, 1000) && noct_next_index == 3 &&
           test_nd_requests == asked + 1);
    noct_invalidate_with(test_nd_invalidate, 4, a3);
    test_nd_busy_count = 0;
    /* It is given up while the thread has yet to put it into X4's map: it stays hidden, and goes when somebody asks. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
    assert(test_nd_builder(0xa03, 0));
    test_no_alone = 0;
    noct_held = 1;
    noct_held_id = 0xa03;
    noct_held_flag = 0;
    noct_own_give(test_nd_cache, 0xa03 * 2);
    noct_held = 0;
    asked = test_nd_requests;
    assert(test_nd_slot(0xa03 * 2) && !noct_find(0xa03 * 2) && !test_nd_lookup(a3, 0, 1) && noct_meet_count == 1);
    stats.issued = 66;
    assert(noct_join_with(test_nd_cache, test_nd_build, 66, 1000) && noct_next_index == 4 &&
           !test_nd_slot(0xa03 * 2) && test_nd_requests == asked + 1);
    /* The thread has taken that request, and X4 has none for it any more. This PC gives up its own octree of the same object,
     * the one with the other flag, while the thread is at work: that one goes at once, and everybody's is kept. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 1);
    assert(test_nd_builder(0xa03, 1) && test_nd_slot(0xa03 * 2 + 1) && !noct_own_spared);
    test_no_alone = 0;
    EnterCriticalSection(&noct_lock);
    noct_held = 1;
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    const uint64_t stale = noct_stale;
    assert(noct_build_with(test_no_build_other, test_nd_cache, 0xa03, 0) && !noct_held && noct_own_spared == 1);
    assert(noct_stale == stale && noct_find(0xa03 * 2)->state == NOCT_R_BUILT && noct_index_done(3) &&
           !noct_find(0xa03 * 2 + 1) && !test_nd_slot(0xa03 * 2 + 1));
    assert(noct_status(row, sizeof(row)) && strstr(row, " own=") && strstr(row, ":0:0:0:1:0"));
    noct_invalidate_with(test_nd_invalidate, 4, a3);
    test_nd_busy_count = 0;
    /* Before somebody joins every PC gives up what is there and its own; what is only asked for stays its own. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
    noct_request_with(test_nd_request, test_nd_cache, 0xa05, 0);
    assert(test_nd_builder(0xa03, 0) && test_nd_slot(0xa03 * 2));
    noct_own_out(test_nd_cache);
    assert(!test_nd_slot(0xa03 * 2) && !noct_find(0xa03 * 2) && noct_is_own(noct_find(0xa05 * 2)));
    /* That request waits in X4's queue still. It is given up, for its sector opens without a proof: when the thread comes to it
     * nothing is worked out, or this PC alone would have an octree there. Asked for again it is built like any other. */
    const DWORD builds_too = main_thread;
    const uint64_t without = noct_unrecorded;
    const unsigned built = test_nd_builds;
    main_thread = 0; /* this thread plays the builder's */
    assert(!noct_left_dropped);
    noct_told_drop_with(test_nd_cache, 0xa05 * 2);
    assert(!noct_find(0xa05 * 2) && test_nd_builder(0xa05, 0) && !test_nd_slot(0xa05 * 2) && test_nd_builds == built);
    assert(noct_left_dropped == 1 && noct_unrecorded == without && !noct_held && !noct_busy);
    noct_request_with(test_nd_request, test_nd_cache, 0xa05, 0);
    assert(test_nd_builder(0xa05, 0) && test_nd_slot(0xa05 * 2) && noct_find(0xa05 * 2)->state == NOCT_R_BUILT);
    assert(noct_left_dropped == 1 && noct_unrecorded == without);
    /* One that is built is no request any more: given up it leaves nothing to drop. */
    const uint64_t left = noct_left_count;
    noct_told_drop_with(test_nd_cache, 0xa05 * 2);
    assert(noct_left_count == left && !test_nd_slot(0xa05 * 2));
    main_thread = builds_too;
    /* One of its own, of parts everybody has: it is hidden like everybody's. A moment after an opening, and for a look that
     * only reads, nothing changes. When everybody asks for it, this PC asks and numbers it with them at the next join. */
    test_no_alone = 1;
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
    assert(test_nd_builder(0xa03, 0) && noct_hidden_find(*test_nd_slot(0xa03 * 2)) >= 0);
    noct_hidden[noct_hidden_find(*test_nd_slot(0xa03 * 2))].due = NOCT_NEVER;
    const uint64_t numbers = noct_next_index;
    asked = test_nd_requests;
    test_no_alone = 2;
    assert(!test_nd_lookup(a3, 0, 1) && !noct_meet_count);
    test_no_alone = 0;
    assert(!test_nd_lookup(a3, 0, 0) && !noct_meet_count && !noct_own_shared_met);
    assert(!test_nd_lookup(a3, 0, 1) && noct_meet_count == 1 && noct_own_shared_met == 1 && test_nd_requests == asked);
    stats.issued = 67;
    assert(noct_join_with(test_nd_cache, test_nd_build, 67, 1000) && noct_next_index == numbers + 1 &&
           test_nd_requests == asked + 1 && !noct_is_own(noct_find(0xa03 * 2)));
    noct_invalidate_with(test_nd_invalidate, 4, a3);
    test_nd_busy_count = 0;
    noct_alone_test = NULL;
    noct_own_take_test = NULL;
    noct_join_request_test = NULL;
    noct_lookup_original = lookup;
}
#endif
static void test_nav_octree_agreed(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_phase = boot_phase;
    DWORD saved_ui = ui_thread;
    unsigned saved_version = wire_version, saved_clients = wire_clients;
    world_identity_entry *prior_identities = world_identities;
    LONG64 prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0xa01, 0x300) && world_identity_record(0xa02, 0x100) &&
           world_identity_record(0xa03, 0x200) && world_identity_record(0xa05, 0x500) &&
           world_identity_record(0xb01, 0x700) && world_identity_record(0xb02, 0x600) &&
           world_identity_record(0xa06, 0x800) && world_identity_record(0xb03, 0x900) &&
           world_identity_record(0xb04, 0xa00));   /* 0xb04: the hot join catch-up case below */
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    wire_version = 3;
    wire_clients = 3;
    memset(test_nd_cache, 0, sizeof(test_nd_cache));
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x2e0));
    test_nd_pool_used = test_nd_map_count = test_nd_busy_count = 0;
    test_nd_builds = 0;
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_AGREED;
    noct_installed = 1;
    noct_stage = "armed";
    static test_nd_object a1 = {NULL, 0xa01}, a2 = {NULL, 0xa02}, a3 = {NULL, 0xa03}, a4 = {NULL, 0xa04},
                          a5 = {NULL, 0xa05};
    /* Tick 22 (sector entry): four requests; the join numbers the keyed ones by (class, key, flag),
     * the keyless one shows natively. */
    stats.issued = 22;
    noct_request_with(test_nd_request, test_nd_cache, 0xa01, 0);
    noct_request_with(test_nd_request, test_nd_cache, 0xa02, 1);
    noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
    noct_request_with(test_nd_request, test_nd_cache, 0xa04, 0);
    assert(!*test_na_report_now()); /* nothing numbered yet */
    char receipt[160];
    assert(!noct_agree_text(22, 3, ",,", 0, receipt, sizeof(receipt)) || 1);
    assert(noct_join_with(test_nd_cache, test_nd_build, 22, 1000) && noct_enumerated &&
           noct_next_index == 3 && noct_local_records == 1);
    assert(noct_entry(0)->key == 0xa02 * 2 + 1 && noct_entry(1)->key == 0xa03 * 2 &&
           noct_entry(2)->key == 0xa01 * 2 && test_nd_builds == 0);
    assert(!strcmp(test_na_report_now(), "00000000"
                                         "00000000000000000000000000000000"));
    /* This client builds index 1 (and the keyless object, which shows at once). */
    assert(test_nd_builder(0xa03, 0) && test_nd_builder(0xa04, 0) && noct_hidden_count == 1);
    assert(!strcmp(test_na_report_now(), "00000000"
                                         "01000000000000000000000000000000"));
    stats.issued = 23;
    assert(!test_nd_lookup(&a3, 0, 0) && test_nd_lookup(&a4, 0, 0));
    /* Admission of tick 23: slot 2 has built everything, slots 1 and 3 only index 1: index 1 is agreed. */
    char payloads[200];
    snprintf(payloads, sizeof(payloads), "%s,%s,%s", "0000000001000000000000000000000000000000",
             "0300000000000000000000000000000000000000", "0000000001000000000000000000000000000000");
    int n = noct_agree_text(23, 3, payloads, 0, receipt, sizeof(receipt));
    assert(n > 0);
    assert(!strncmp(receipt, "OCT_1|23|0|1|3|", 15) && strlen(receipt) == 15 + 16 && noct_agreed_total == 1);
    uint64_t keys = noct_keys_hash;
    assert(noct_join_with(test_nd_cache, test_nd_build, 23, 1000) && noct_published == 1 &&
           noct_shown_index == 0 && test_nd_builds == 2);
    stats.issued = 24;
    assert(test_nd_lookup(&a3, 0, 0) == *test_nd_slot(0xa03 * 2) && !test_nd_lookup(&a2, 1, 0));
    char text[256];
    assert(noct_row_text(0, text, sizeof(text)) &&
           strstr(text, "tick=23 key=0000000000000200 klass=0 flag=0 joined=0 us=") &&
           strstr(text, " index=1 assigned=22"));
    /* The rest builds here; slot 3 sends nothing at 24 (its last report stands), all of them at 25. */
    assert(test_nd_builder(0xa02, 1) && test_nd_builder(0xa01, 0) &&
           !strcmp(test_na_report_now(), "03000000"
                                         "00000000000000000000000000000000"));
    assert(noct_agree_text(
            24, 3, "0300000000000000000000000000000000000000,0300000000000000000000000000000000000000,", 0,
            receipt, sizeof(receipt)));
    assert(noct_agreed_total == 1 && noct_join_with(test_nd_cache, test_nd_build, 24, 1000) &&
           noct_published == 1);
    assert(noct_agree_text(25, 3, ",,0300000000000000000000000000000000000000", 0, receipt,
                           sizeof(receipt)) &&
           !strncmp(receipt, "OCT_1|25|0|3|3|", 15));
    assert(noct_join_with(test_nd_cache, test_nd_build, 25, 1000) && noct_published == 3 &&
           noct_shown_index == 3 && !noct_live && !noct_hidden_count);
    stats.issued = 26;
    assert(test_nd_lookup(&a1, 0, 0) && test_nd_lookup(&a2, 1, 0) && !*test_na_report_now() &&
           noct_keys_hash == keys);
    /* Same station, index and flag, but the station's first assignment came 171 steps earlier. */
    const uint64_t early = noct_keys_fold(keys, 1, 457482u, 0, 40420);
    const uint64_t later = noct_keys_fold(keys, 1, 457482u, 0, 40591);
    assert(early != later && later == noct_keys_fold(keys, 1, 457482u, 0, 40591));
    assert(noct_keys_fold(early, 1, 457982u, 0, 40591) != noct_keys_fold(later, 1, 457982u, 0, 40591));
    assert(noct_keys_fold(14695981039346656037ull, 1, 457482u, 0, 40420) == 15203654842294787170ull);
    /* An invalidated request needs no build: its index counts as done here and shows nothing. */
    noct_request_with(test_nd_request, test_nd_cache, 0xa05, 0);
    assert(noct_join_with(test_nd_cache, test_nd_build, 26, 1000) && noct_next_index == 4);
    assert(noct_keys_hash != keys && !strcmp(test_na_report_now(), "03000000"
                                                                   "00000000000000000000000000000000"));
    noct_invalidate_with(test_nd_invalidate, 4, &a5);
    assert(!strcmp(test_na_report_now(), "04000000"
                                         "00000000000000000000000000000000"));
    assert(noct_agree_text(
            27, 3,
            "0400000000000000000000000000000000000000,0400000000000000000000000000000000000000,"
            "0400000000000000000000000000000000000000",
            0, receipt, sizeof(receipt)));
    assert(noct_join_with(test_nd_cache, test_nd_build, 27, 1000) && noct_shown_index == 4 &&
           noct_published == 3);
    /* A no-op build (the root-keyed octree was already made, e.g. for a request an invalidation dropped,
     * hidden since) shows that octree when its own index is agreed. */
    test_na_shared.refs = 1;
    EnterCriticalSection(&noct_lock);
    noct_hide(&test_na_shared, NOCT_NEVER, 0xdead * 2);
    LeaveCriticalSection(&noct_lock);
    noct_request_with(test_nd_request, test_nd_cache, 0xa06, 0);
    assert(noct_join_with(test_nd_cache, test_nd_build, 27, 1000) && noct_next_index == 5);
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    assert(noct_build_with(test_na_noop_build, test_nd_cache, 0xa06, 0) &&
           noct_find(0xa06 * 2)->state == NOCT_R_NOOP &&
           (void *)noct_find(0xa06 * 2)->octree == &test_na_shared);
    assert(noct_hidden_find(&test_na_shared) >= 0 &&
           !strcmp(test_na_report_now(), "05000000"
                                         "00000000000000000000000000000000"));
    assert(noct_agree_text(
            28, 3,
            "0500000000000000000000000000000000000000,0500000000000000000000000000000000000000,"
            "0500000000000000000000000000000000000000",
            0, receipt, sizeof(receipt)));
    assert(noct_join_with(test_nd_cache, test_nd_build, 28, 1000) && noct_hidden_find(&test_na_shared) < 0 &&
           noct_shown_index == 5 && test_na_shared.refs == 1);
    /* Refusals: a malformed payload, a wrong slot count, another mode. Joins never build. */
    assert(!noct_agree_text(28, 3, "04000000000000000000000000000000000000zz,,", 0, receipt,
                            sizeof(receipt)));
    assert(!noct_agree_text(28, 3, ",", 0, receipt, sizeof(receipt)) &&
           !noct_agree_text(28, 3, ",,,", 0, receipt, sizeof(receipt)));
    assert(!noct_agree_text(28, 3, "0400,,", 0, receipt, sizeof(receipt)) && test_nd_builds == 4 &&
           !noct_inline);
    char status[1536];
    assert(noct_status(status, sizeof(status)) && strstr(status, "mode=agreed installed=1 ") &&
           strstr(status, " assigned=5 shown=5 agreed=5 waiting=0 local=1 ") &&
           strstr(status, " reports=12 ") && strstr(status, " max_wait=3 silent=0 unheard=0 ") &&
           strstr(status, " published=4 ") && strstr(status, " view_ask=0 display_asks=0"));
    /* Silent slots (25 Nov): a slot whose blob is the relay's stand-in (dropped, --solo's
     * other slots, absent before its handover) is not waited for; before, one such slot held
     * every later octree hidden for good. */
    stats.issued = 29;
    noct_request_with(test_nd_request, test_nd_cache, 0xb01, 0);
    assert(noct_join_with(test_nd_cache, test_nd_build, 29, 1000) && noct_next_index == 6 &&
           noct_entry(5)->key == 0xb01 * 2);
    assert(test_nd_builder(0xb01, 0) && !strcmp(test_na_report_now(), "06000000"
                                                                      "00000000000000000000000000000000"));
    /* Slots 2 and 3 play but have not built it: it waits, as before. */
    assert(noct_agree_text(30, 3, "0600000000000000000000000000000000000000,,", 0, receipt,
                           sizeof(receipt)) &&
           noct_agreed_total == 5);
    /* Slots 2 and 3 silent (a --solo 1 run of three): slot 1's own report agrees it. */
    assert(noct_agree_text(31, 3, "0600000000000000000000000000000000000000,,", 6u, receipt,
                           sizeof(receipt)) &&
           noct_agreed_total == 6 && !strncmp(receipt, "OCT_1|31|5|6|6|", 15));
    assert(noct_join_with(test_nd_cache, test_nd_build, 31, 1000) && noct_shown_index == 6 &&
           noct_published == 5);
    /* Slots 1 and 3 silent (--solo 2): slot 2's report alone, though this
     * client (slot 1) has not built it. */
    stats.issued = 32;
    noct_request_with(test_nd_request, test_nd_cache, 0xb02, 0);
    assert(noct_join_with(test_nd_cache, test_nd_build, 32, 1000) && noct_next_index == 7 &&
           noct_entry(6)->key == 0xb02 * 2);
    assert(noct_agree_text(33, 3, ",0700000000000000000000000000000000000000,", 5u, receipt,
                           sizeof(receipt)) &&
           noct_agreed_total == 7);
    assert(noct_status(status, sizeof(status)) && strstr(status, " agreed=7 ") &&
           strstr(status, " silent=5 unheard=2 "));
    /* Nobody plays: refused. Bits above the clients are ignored. */
    assert(!noct_agree_text(34, 3, ",,", 7u, receipt, sizeof(receipt)) &&
           noct_agree_text(34, 3, ",,", 0xfffffff8u, receipt, sizeof(receipt)));
    assert(noct_status(status, sizeof(status)) && strstr(status, " silent=0 "));
    /* Journal replay (adapt_replay, test only): the journal's reports agree an index before this client built
     * it. Outside a replay it shows unbuilt and stays hidden for good (0xb02 at 34: shown, not published);
     * replaying, the join builds it inline first and it shows. */
    {
        static test_nd_object b3 = {NULL, 0xb03};
        char replay_status[2048];
        noct_join_replay_until = 0; /* the join tests' admission left a joiner's bound (no handover there) */
        const uint64_t published = noct_published;
        stats.issued = 34;
        assert(noct_join_with(test_nd_cache, test_nd_build, 34, 1000) && noct_published == published &&
               noct_shown_index == 7);
        noct_request_with(test_nd_request, test_nd_cache, 0xb03, 0);
        stats.issued = 35;
        assert(noct_join_with(test_nd_cache, test_nd_build, 35, 1000) && noct_next_index == 8 &&
               noct_entry(7)->key == 0xb03 * 2);
        assert(noct_agree_text(
                       36, 3,
                       "0800000000000000000000000000000000000000,0800000000000000000000000000000000000000,"
                       "0800000000000000000000000000000000000000",
                       0, receipt, sizeof(receipt)) &&
               noct_agreed_total == 8);
        const unsigned builds = test_nd_builds;
        adapt_replay = 1;
        stats.issued = 36;
        assert(noct_join_with(test_nd_cache, test_nd_build, 36, 1000) && test_nd_builds == builds + 1);
        assert(noct_replay_inline == 1 && !noct_replay_unbuilt && noct_published == published + 1 &&
               noct_shown_index == 8);
        stats.issued = 37;
        assert(test_nd_lookup(&b3, 0, 0) == *test_nd_slot(0xb03 * 2));
        assert(noct_status(replay_status, sizeof(replay_status)) &&
               strstr(replay_status, " replay_inline=1:0:"));
        adapt_replay = 0;
        noct_replay_inline = noct_replay_unbuilt = noct_replay_inline_us = 0;
        assert(noct_status(replay_status, sizeof(replay_status)) && !strstr(replay_status, "replay_inline="));
    }
    /* Hot join catch-up (noct_join_replay_until, run d18): from the admission until the handover
     * the joiner replays the session's reports, so an index agreed before its own build is built
     * inline first as in a journal replay */
    {
        static test_nd_object b4 = {NULL, 0xb04};
        const uint64_t published = noct_published, next = noct_next_index;
        stats.issued = 38;
        assert(noct_join_with(test_nd_cache, test_nd_build, 38, 1000));
        noct_request_with(test_nd_request, test_nd_cache, 0xb04, 0);
        stats.issued = 39;
        assert(noct_join_with(test_nd_cache, test_nd_build, 39, 1000));
        if (noct_next_index != next + 1u || noct_entry(next)->key != 0xb04 * 2) {
            fprintf(stderr, "noct catch-up test: next %llu -> %llu key %llx\n", (unsigned long long)next,
                    (unsigned long long)noct_next_index, (unsigned long long)noct_entry(next)->key);
        }
        assert(noct_next_index == next + 1u && noct_entry(next)->key == 0xb04 * 2);
        {
            char rep[48];
            snprintf(rep, sizeof(rep), "%02x00000000000000000000000000000000000000", (unsigned)(next + 1u));
            char reports[160];
            snprintf(reports, sizeof(reports), "%s,%s,%s", rep, rep, rep);
            assert(noct_agree_text(40, 3, reports, 0, receipt, sizeof(receipt)) &&
                   noct_agreed_total == next + 1u);
        }
        const unsigned builds = test_nd_builds;
        noct_join_replay_until = UINT64_MAX;
        stats.issued = 40;
        assert(noct_join_with(test_nd_cache, test_nd_build, 40, 1000) && test_nd_builds == builds + 1);
        assert(noct_replay_inline == 1 && noct_published == published + 1 && noct_shown_index == next + 1u);
        stats.issued = 41;
        assert(test_nd_lookup(&b4, 0, 0) == *test_nd_slot(0xb04 * 2));
        noct_join_replay_until = 0;
        noct_replay_inline = noct_replay_unbuilt = noct_replay_inline_us = 0;
    }
    /* The gate's mask: slots the relay stands in for at the blobs' proposal tick (tick-1-k).
     * Slot 3 dropped from proposal 40, slot 8 absent (never handed over), slot 2 playing:
     * tick 41 (k=0) carries proposal 40. */
    {
        unsigned saved_dropped = pilot_dropped, saved_absent = pilot_absent, saved_lookahead = wire_lookahead;
        uint64_t saved_from[PILOT_SLOTS], saved_until[PILOT_SLOTS];
        memcpy(saved_from, pilot_from, sizeof(saved_from));
        memcpy(saved_until, pilot_until, sizeof(saved_until));
        pilot_dropped = 0;
        pilot_absent = 0;
        wire_lookahead = 0;
        assert(noct_silent_slots(8, 41) == 0 && noct_silent_slots(8, 0) == 0);
        pilot_drop_note(1u << 2, 40);
        assert(noct_silent_slots(8, 40) == 0 && noct_silent_slots(8, 41) == 4u &&
               noct_silent_slots(3, 41) == 4u && noct_silent_slots(2, 41) == 0);
        wire_lookahead = 2;
        assert(noct_silent_slots(8, 42) == 0 &&
               noct_silent_slots(8, 43) == 4u); /* k=2: tick 43 carries proposal 40 */
        pilot_absent = 1u << 7;
        pilot_from[7] = pilot_until[7] = UINT64_MAX;
        assert(noct_silent_slots(8, 43) == (4u | 128u) && noct_silent_slots(7, 43) == 4u);
        pilot_from[7] = 50;
        assert(noct_silent_slots(8, 52) == (4u | 128u) &&
               noct_silent_slots(8, 53) == 4u); /* handed over: its rows from 50 */
        /* --solo 2 of 2: the relay stands in for slot 1 from proposal 0 */
        pilot_dropped = 0;
        pilot_absent = 0;
        wire_lookahead = 1;
        pilot_drop_note(1u, 0);
        assert(noct_silent_slots(2, 1) == 0 && noct_silent_slots(2, 2) == 1u &&
               noct_silent_slots(2, 500) == 1u);
        pilot_dropped = saved_dropped;
        pilot_absent = saved_absent;
        wire_lookahead = saved_lookahead;
        memcpy(pilot_from, saved_from, sizeof(saved_from));
        memcpy(pilot_until, saved_until, sizeof(saved_until));
    }
    /* Lookup and invalidation rows, per frame: the hidden lookup at 23, the pending miss
     * at 24, the invalidation at 26. */
    char look[256];
    int hidden_row = 0, miss_row = 0, inval_row = 0;
    for (uint64_t i = 0; noct_look_text(i, look, sizeof(look)); i++) {
        hidden_row |=
                strstr(look,
                       "tick=23 site=446a8b key=0000000000000200 klass=0 flag=0 ask=0 result=hidden count=1") !=
                NULL;
        miss_row |=
                strstr(look,
                       "tick=24 site=446a8b key=0000000000000100 klass=0 flag=1 ask=0 result=miss count=1") !=
                NULL;
        inval_row |=
                strstr(look,
                       "site=7450d3 key=0000000000000500 klass=0 flag=0 ask=0 result=invalidated count=1") !=
                NULL;
    }
    assert(hidden_row && miss_row && inval_row && !noct_look_overflow);
    /* First join after arming: requests already in the native set (in-order walk
     * of its tree) are numbered too. */
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    static __attribute__((aligned(16))) unsigned char nodes[2][0x30];
    unsigned char *set = test_nd_cache + 0x310, *na = nodes[0], *nb = nodes[1], *zero = NULL;
    memset(nodes, 0, sizeof(nodes));
    uint64_t two = 2, ka = 0xb01, kb = 0xb02;
    memcpy(set + 8, &na, 8);
    memcpy(set + 0x20, &na, 8);
    memcpy(set + 0x28, &two, 8);
    memcpy(na, &set, 8);
    memcpy(na + 8, &zero, 8);
    memcpy(na + 0x10, &nb, 8);
    memcpy(na + 0x20, &ka, 8);
    memcpy(nb, &na, 8);
    memcpy(nb + 0x20, &kb, 8);
    stats.issued = 0;
    assert(noct_join_with(test_nd_cache, test_nd_build, 0, 1000) && noct_next_index == 2);
    assert(noct_entry(0)->key == 0xb02 * 2 && noct_entry(1)->key == 0xb01 * 2); /* saved 0x600 before 0x700 */
    /* The players part (sector loading): "apart" ends the agreement. What is finished shows at the next join, the rest
     * at the join after its build, however late; no join builds, nobody reports, and a hot joiner is told. */
    memset(set, 0, 0x30);
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    test_nd_map_count = test_nd_busy_count = 0;
    {
        const unsigned builds = test_nd_builds;
        char row[2048];
        stats.issued = 50;
        noct_request_with(test_nd_request, test_nd_cache, 0xa01, 0);
        noct_request_with(test_nd_request, test_nd_cache, 0xa02, 1);
        assert(noct_join_with(test_nd_cache, test_nd_build, 50, 1000) && noct_next_index == 2 &&
               test_nd_builder(0xa01, 0) && *test_na_report_now());
        assert(noct_status(row, sizeof(row)) && !strstr(row, " apart="));
        assert(noct_agree_text(51, 3, "apart", 0, receipt, sizeof(receipt)) == 11 &&
               !strcmp(receipt, "OCT_1|apart") && !*test_na_report_now());
        stats.issued = 51;
        assert(!test_nd_lookup(&a1, 0, 0) && noct_join_with(test_nd_cache, test_nd_build, 51, 1000) &&
               noct_published == 1 && test_nd_lookup(&a1, 0, 0) == *test_nd_slot(0xa01 * 2));
        /* The other PC would have waited for this one: 500 steps without a build are no reason to stand still. */
        stats.issued = 551;
        assert(noct_join_with(test_nd_cache, test_nd_build, 551, 1000) && noct_published == 1 &&
               test_nd_builds == builds + 1 && !test_nd_lookup(&a2, 1, 0));
        assert(test_nd_builder(0xa02, 1) && !test_nd_lookup(&a2, 1, 0) &&
               noct_join_with(test_nd_cache, test_nd_build, 552, 1000) &&
               test_nd_lookup(&a2, 1, 0) == *test_nd_slot(0xa02 * 2 + 1));
        /* Asked for after the split: not numbered. */
        stats.issued = 553;
        noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
        assert(noct_join_with(test_nd_cache, test_nd_build, 553, 1000) && noct_next_index == 2 &&
               !noct_fresh_count && !test_nd_lookup(&a3, 0, 0));
        assert(noct_agree_text(554, 3, "apart", 0, receipt, sizeof(receipt)) && test_nd_builder(0xa03, 0) &&
               noct_join_with(test_nd_cache, test_nd_build, 554, 1000) && test_nd_lookup(&a3, 0, 0));
        /* An object that changed is built anew, and that octree shows. */
        noct_invalidate_with(test_nd_invalidate, 4, &a3);
        test_nd_busy_count = 0;
        noct_request_with(test_nd_request, test_nd_cache, 0xa03, 0);
        assert(!test_nd_lookup(&a3, 0, 0) && test_nd_builder(0xa03, 0) &&
               noct_join_with(test_nd_cache, test_nd_build, 555, 1000) &&
               test_nd_lookup(&a3, 0, 0) == *test_nd_slot(0xa03 * 2));
        /* More builds between two joins than the list of finished keys holds. */
        noct_request_with(test_nd_request, test_nd_cache, 0xa05, 0);
        for (unsigned i = 0; i < 1100; i++) {
            assert(noct_build_with(test_na_noop_build, test_nd_cache, 0xa06, 0));
        }
        assert(test_nd_builder(0xa05, 0) && noct_join_with(test_nd_cache, test_nd_build, 556, 1000) &&
               test_nd_lookup(&a5, 0, 0) == *test_nd_slot(0xa05 * 2));
        assert(!noct_live && !noct_inline && test_nd_builds == builds + 5 && noct_published == 5);
        uint64_t head[4];
        noct_join_entry *entries = NULL;
        noct_join_hide *hidden = NULL, *shown = NULL;
        uint32_t n_entries = 9, n_hidden = 9, n_shown = 9;
        assert(noct_join_export(head, &entries, &n_entries, &hidden, &n_hidden) && !n_entries && !n_hidden &&
               head[0] == 2 && head[1] == 2 && head[2] >> 63 == 1);
        assert(!noct_join_export_shown(&shown, &n_shown) && !shown && !n_shown);
        free(entries);
        free(hidden);
        assert(noct_status(row, sizeof(row)) && strstr(row, " apart=1"));
        EnterCriticalSection(&noct_lock);
        noct_reset_counters(); /* a new session agrees again */
        LeaveCriticalSection(&noct_lock);
        assert(noct_status(row, sizeof(row)) && !strstr(row, " apart="));
    }
#ifndef X4MP_RUST_NAV_OCTREE
    test_nav_octree_own(&a1, &a2, &a3);
#endif
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OFF;
    noct_installed = 0;
    noct_stage = "idle";
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x30));
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nd_cache + 0x2e0));
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior_identities;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    wire_version = saved_version;
    wire_clients = saved_clients;
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    printf("nav octree agreed numbering/report/agreement/publication/invalidation/enumeration tests PASS\n");
}
/* Input snapshot: a fake slot 1 whose output follows the object's live state. */
typedef struct {
    void *holder_vtable;
    uint64_t id;
    unsigned char pad[0x28];
    void *holder;
    LONG refs, alive;
    uint32_t live;
    uint32_t parts;
} test_ns_object;
static test_ns_object test_ns_a, test_ns_b, test_ns_c;
static __attribute__((aligned(16))) unsigned char test_ns_view[0x400];
static volatile LONG test_ns_seen_view = -1, test_ns_slot1_calls, test_ns_destroys;
static double test_ns_seen_time;
static void test_ns_destroy(void *holder) {
    (void)holder;
    InterlockedIncrement(&test_ns_destroys);
}
static void *test_ns_holder_vtable[1] = {(void *)test_ns_destroy};
static void test_ns_init(test_ns_object *o, uint64_t id, uint32_t live, uint32_t parts) {
    memset(o, 0, sizeof(*o));
    o->id = id;
    o->holder = test_ns_holder_vtable;
    o->refs = 1;
    o->alive = 2;
    o->live = live;
    o->parts = parts;
}
static void test_ns_append(void *vector, void *where, void *part, void *transform) {
    unsigned char **v = vector, *begin = v[0], *end = v[1];
    assert(where == end);
    size_t n = (size_t)(end - begin) / NOCT_SNAP_ENTRY;
    unsigned char *grown = malloc((n + 4) * NOCT_SNAP_ENTRY);
    assert(grown);
    if (n) {
        memcpy(grown, begin, n * NOCT_SNAP_ENTRY);
    }
    free(begin);
    memcpy(grown + n * NOCT_SNAP_ENTRY, part, 8);
    memset(grown + n * NOCT_SNAP_ENTRY + 8, 0, 8);
    memcpy(grown + n * NOCT_SNAP_ENTRY + 0x10, transform, 0x40);
    v[0] = grown;
    v[1] = grown + (n + 1) * NOCT_SNAP_ENTRY;
    v[2] = grown + (n + 4) * NOCT_SNAP_ENTRY;
}
/* Like slot 1: reads +0x10 (object) and +0x180 (flag), writes the bounds +0x20..+0x4f and appends parts. */
static void test_ns_slot1(void *builder_) {
    unsigned char *builder = builder_;
    test_ns_object *o = NULL;
    memcpy(&o, builder + 0x10, 8);
    InterlockedIncrement(&test_ns_slot1_calls);
    LONG view;
    memcpy(&view, test_ns_view + 0x314, 4);
    InterlockedExchange(&test_ns_seen_view, view);
    memcpy(&test_ns_seen_time, test_ns_view + X4_OFF_THREAD_STATE_GAME_TIME, 8);
    for (unsigned i = 0; i < 0x30; i++) {
        builder[0x20 + i] = (unsigned char)(o->live + i + builder[0x180]);
    }
    for (uint32_t k = 0; k < o->parts; k++) {
        unsigned char transform[0x40];
        memset(transform, (int)(o->live + k), sizeof(transform));
        void *part = (void *)(uintptr_t)(0x1000 + k);
        unsigned char *end = NULL, *cap = NULL;
        memcpy(&end, builder + 0x190, 8);
        memcpy(&cap, builder + 0x198, 8);
        if (end != cap) {
            memcpy(end, &part, 8);
            memcpy(end + 0x10, transform, 0x40);
            end += NOCT_SNAP_ENTRY;
            memcpy(builder + 0x190, &end, 8);
        } else {
            test_ns_append(builder + 0x188, end, &part, transform);
        }
    }
}
static void **test_ns_lookup(void **out, uint64_t id) {
    test_ns_object *o = id == 0x701 ? &test_ns_a : id == 0x702 ? &test_ns_b : id == 0x703 ? &test_ns_c : NULL;
    if (o && o->alive == 2) {
        InterlockedIncrement(&o->refs);
        *out = o;
    } else {
        *out = NULL;
    }
    return out;
}
static void test_ns_request(void *cache, uint64_t id, uint32_t flag) {
    (void)cache;
    (void)id;
    (void)flag;
}
/* A builder as 0x1093000 makes it: the object at +0x10, the flag at +0x180, the parts vector empty. */
typedef struct {
    unsigned char b[NOCT_BUILDER_SIZE];
} test_ns_builder;
static void test_ns_make(test_ns_builder *x, test_ns_object *o, unsigned flag) {
    memset(x, 0, sizeof(*x));
    memcpy(x->b + 0x10, &o, 8);
    x->b[0x180] = (unsigned char)flag;
}
static void test_ns_free(test_ns_builder *x) {
    unsigned char *begin = NULL;
    memcpy(&begin, x->b + 0x188, 8);
    free(begin);
}
static uint32_t test_ns_count(const test_ns_builder *x) {
    unsigned char *begin = NULL, *end = NULL;
    memcpy(&begin, x->b + 0x188, 8);
    memcpy(&end, x->b + 0x190, 8);
    return (uint32_t)((size_t)(end - begin) / NOCT_SNAP_ENTRY);
}
static test_ns_builder test_ns_waiting;
static volatile LONG test_ns_waiting_done;
static DWORD WINAPI test_ns_builder_thread(LPVOID unused) {
    (void)unused;
    noct_slot1_with(test_ns_slot1, test_ns_append, test_ns_waiting.b);
    InterlockedExchange(&test_ns_waiting_done, 1 + noct_tls_snapshot);
    return 0;
}
static DWORD WINAPI test_ns_drain_builder(LPVOID unused) {
    (void)unused;
    Sleep(15);
    noct_request_with(test_ns_request, NULL, 0x702, 0);
    noct_slot1_with(test_ns_slot1, test_ns_append, test_ns_waiting.b);
    InterlockedExchange(&test_ns_waiting_done, 1 + noct_tls_snapshot);
    EnterCriticalSection(&noct_lock);
    noct_busy = 0;
    LeaveCriticalSection(&noct_lock);
    return 0;
}
/* The thread works a request out: X4's build, tree maker and parts collector in one. While it waits for the join (what
 * 0) or right after the parts (what 1) its object is invalidated. */
static int test_nw_what;
static volatile LONG test_nw_taken, test_nw_go, test_nw_done, test_nw_parts;
static test_nd_octree test_nw_octree;
static void *test_nw_make(void *builder_) {
    test_ns_builder *builder = builder_;
    noct_slot1_with(test_ns_slot1, test_ns_append, builder->b);
    InterlockedExchange(&test_nw_parts, (LONG)test_ns_count(builder));
    if (test_nw_what) {
        InterlockedExchange(&test_nw_taken, 1);
        while (!InterlockedCompareExchange(&test_nw_go, 0, 0)) {
            Sleep(1);
        }
    }
    return &test_nw_octree;
}
static uint8_t test_nw_build(void *cache, uint64_t id, uint32_t flag) {
    test_ns_builder builder;
    (void)cache;
    assert(id == 0x702);
    test_ns_make(&builder, &test_ns_b, flag);
    void *const made = noct_octree_with(test_nw_make, &builder);
    test_ns_free(&builder);
    return made != NULL; /* X4 answers 0 without an octree */
}
static DWORD WINAPI test_nw_thread(LPVOID unused) {
    (void)unused;
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    noct_held = 1;
    LeaveCriticalSection(&noct_lock);
    InterlockedExchange(&test_nw_done, 1 + noct_build_with(test_nw_build, test_nd_cache, 0x702, 0));
    return 0;
}
static void test_nw_until(const volatile LONG64 *counter, const volatile LONG *flag) {
    const ULONGLONG until = GetTickCount64() + 60000; /* by the clock: a loaded PC */
    while (!(counter ? *counter : *flag) && GetTickCount64() < until) {
        Sleep(1);
    }
}
/* A request dropped after the thread took it leaves nothing behind, whether the drop finds the thread waiting for the
 * join or working; asked again in the same step it is worked out from that request's join. */
static void test_nav_octree_unwanted(void) {
    const char *const wanted[3] = {" snap_used=0 snap_live=0 snap_unwanted=1 ", " snap_used=1 snap_live=0 snap_unwanted=1 ",
                                   " snap_used=1 snap_live=0 snap_unwanted=0 "};
    test_ns_object *object = &test_ns_b;
    noct_mode = NOCT_DEADLINE;
    memset(&test_nw_octree, 0, sizeof(test_nw_octree));
    test_nw_octree.refs = 1;
    test_nw_octree.begin = test_nw_octree.cells;
    test_nw_octree.end = test_nw_octree.cap = test_nw_octree.cells + sizeof(test_nw_octree.cells);
    for (int round = 0; round < 3; round++) {
        EnterCriticalSection(&noct_lock);
        noct_reset_counters();
        LeaveCriticalSection(&noct_lock);
        test_ns_init(&test_ns_b, 0x702, 20, 2);
        test_nw_what = round == 1;
        test_nw_taken = test_nw_go = test_nw_done = 0;
        test_nw_parts = -1;
        stats.issued = 60;
        noct_request_with(test_ns_request, NULL, 0x702, 0);
        if (round == 1) {
            noct_snap_capture(60);
        }
        const LONG calls = test_ns_slot1_calls;
        HANDLE thread = CreateThread(NULL, 0, test_nw_thread, NULL, 0, NULL);
        assert(thread);
        if (round == 1) {
            test_nw_until(NULL, &test_nw_taken);
        } else {
            test_nw_until((const volatile LONG64 *)&noct_snap_waits, NULL);
        }
        EnterCriticalSection(&noct_lock); /* the thread sees both or none */
        noct_invalidate_with((void (*)(void *))(void *)test_ns_destroy, 4, object);
        if (round == 2) {
            noct_request_with(test_ns_request, NULL, 0x702, 0);
        }
        LeaveCriticalSection(&noct_lock);
        if (round == 2) {
            noct_snap_capture(60);
        }
        InterlockedExchange(&test_nw_go, 1);
        assert(WaitForSingleObject(thread, 60000) == WAIT_OBJECT_0);
        CloseHandle(thread);
        char status[1536];
        assert(noct_status(status, sizeof(status)) && strstr(status, wanted[round]));
        assert(test_nw_done == 2 && !noct_held && !noct_busy && !noct_deferrals);
        assert(test_nw_parts == (round ? 2 : 0) && test_ns_slot1_calls == calls + (round == 2));
        /* The one asked for again is there and hidden (its thread took an older request). */
        assert(noct_builds == (round == 2) && noct_stale == (round == 2) && noct_hidden_count == (unsigned)(round == 2));
    }
    noct_mode = NOCT_OBSERVE;
    printf("nav octree dropped request tests PASS\n");
}
/* Hot join, the joiner's own load requests (jsn15, 25 Nov): records without an index, not held hidden by the
 * session, show when built (one built shows at once); the first join waits until X4's cache holds the rest
 * (test lookup: the key as the object). */
static uint64_t test_njn_keys[2];
static unsigned test_njn_present;
static LONG test_njn_refs[2];
static void **test_njn_get(void *cache, void **out, void *object, uint32_t flag, uint32_t ask) {
    (void)cache;
    (void)flag;
    (void)ask;
    *out = NULL;
    for (unsigned i = 0; i < 2; i++) {
        if (test_njn_keys[i] == (uint64_t)(uintptr_t)object && (test_njn_present >> i & 1u)) {
            test_njn_refs[i]++;
            *out = &test_njn_refs[i];
        }
    }
    return out;
}
static unsigned test_njn_requests;
static uint64_t test_njn_request_id;
static void test_njn_request(void *cache, uint64_t id, uint32_t flag) {
    (void)cache;
    (void)flag;
    ++test_njn_requests;
    test_njn_request_id = id;
}
static void test_nav_octree_join_native(void) {
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    static unsigned char built_octree[8];
    const uint64_t wait_key = 0xc01 * 2, built_key = 0xc02 * 2 + 1, held_key = 0xc03 * 2,
                   index_key = 0xc04 * 2, other_key = 0xc05 * 2 + 1;
    noct_record *r = noct_insert(wait_key);
    r->state = NOCT_R_REQUESTED;
    r = noct_insert(built_key);
    r->state = NOCT_R_BUILT;
    r->octree = built_octree;
    noct_hide(built_octree, NOCT_NEVER, built_key);
    r = noct_insert(held_key);
    r->state = NOCT_R_REQUESTED;
    r = noct_insert(index_key);
    r->state = NOCT_R_REQUESTED;
    r->index = 7; /* the session's own index: the adoption's */
    r = noct_insert(other_key);
    r->state = NOCT_R_REQUESTED;
    noct_live = 5;
    const noct_join_hide held[1] = {{.id = 0xc03, .due = NOCT_NEVER, .flag = 0}};
    noct_join_native(held, 1);
    assert(noct_find(wait_key)->state == NOCT_R_VISIBLE && noct_find(built_key)->state == NOCT_R_VISIBLE &&
           !noct_find(built_key)->octree);
    assert(noct_hidden_find(built_octree) < 0 && noct_find(held_key)->state == NOCT_R_REQUESTED &&
           noct_find(index_key)->state == NOCT_R_REQUESTED);
    assert(noct_join_native_records == 3 && noct_live == 2 && noct_join_nwaits == 2 && noct_join_hold == 1 &&
           noct_join_wait_left == 2);
    LeaveCriticalSection(&noct_lock);
    /* the wait: nothing in the cache -> the cap; then both there -> done, each
     * shown and its reference given back */
    test_njn_keys[0] = wait_key;
    test_njn_keys[1] = other_key;
    test_njn_present = 0;
    test_njn_refs[0] = test_njn_refs[1] = 0;
    const unsigned cap = noct_join_hold_ms;
    noct_join_hold_ms = 60;
    noct_join_get_test = test_njn_get;
    noct_join_wait(NULL, 40);
    assert(noct_join_wait_left == 2 && noct_join_waited_ms >= 60);
    noct_hide(&test_njn_refs[1], NOCT_NEVER, other_key);
    test_njn_present = 3;
    noct_join_wait(NULL, 41);
    assert(!noct_join_wait_left && noct_join_waited_ms < 60 && !test_njn_refs[0] && !test_njn_refs[1] &&
           noct_hidden_find(&test_njn_refs[1]) < 0);
    {
        char status[4096];
        assert(noct_status(status, sizeof(status)) && strstr(status, " join_native=3:"));
    }
    /* The session's shown keys (jsn17): a key without a record here gets a shown record, a request
     * and a wait; one with a record (shown here already, or the session's index) is left; a key
     * without an object here is skipped. */
    test_njn_requests = 0;
    noct_join_request_test = test_njn_request;
    const noct_join_hide shown[4] = {{.id = 0xc06}, {.id = 0xc01}, {.id = 0xc04}, {.id = 0xc07, .flag = 1}};
    void *const objects[4] = {(void *)1, (void *)1, (void *)1, NULL};
    EnterCriticalSection(&noct_lock);
    const uint64_t prior_records = noct_record_count;
    LeaveCriticalSection(&noct_lock);
    noct_join_nwaits = 0;
    assert(noct_join_shown_with(NULL, shown, 4, objects));
    assert(test_njn_requests == 1 && test_njn_request_id == 0xc06 && noct_join_shown_added == 1 &&
           noct_join_nwaits == 1 && noct_join_hold);
    assert(noct_find(0xc06 * 2)->state == NOCT_R_VISIBLE && noct_find(0xc04 * 2)->state == NOCT_R_REQUESTED &&
           !noct_find(0xc07 * 2 + 1));
    assert(noct_record_count == prior_records + 1);
    {
        char status[4096];
        assert(noct_status(status, sizeof(status)) && strstr(status, " join_native=3:") &&
               strstr(status, ":1"));
    }
    noct_join_request_test = NULL;
    noct_join_get_test = NULL;
    noct_join_hold_ms = cap;
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    printf("nav octree hot join: the joiner's own load requests show when built, the first join waits for them\n");
}
/* X4 keeps one octree for all objects of a model. Whichever of them its thread takes, the parts are the same object's:
 * of the first ones captured together, the one with the lowest portable key. */
typedef struct {
    test_ns_object ns;
    unsigned char pad[X4_OFF_COMPONENT_MACRO - sizeof(test_ns_object)];
    void *macro;
} test_nm_object;
static test_nm_object test_nm_objects[4];
static __attribute__((aligned(16))) unsigned char test_nm_first[0x200], test_nm_variant[2][0x200];
static test_ns_builder test_nm_out;
static void *test_nm_there; /* the model's octree, once X4 has it */
static int test_nm_station; /* an object with an octree of its own: X4 does not look for a model's */
static void **test_nm_lookup(void **out, uint64_t id) {
    test_ns_object *o = id >= 0x711 && id <= 0x714 ? &test_nm_objects[id - 0x711].ns : NULL;
    *out = o && o->alive == 2 ? o : NULL;
    if (*out) {
        InterlockedIncrement(&o->refs);
    }
    return out;
}
static void **test_nm_existing(void *cache, void **out, void *root, uint32_t flag) {
    (void)cache;
    (void)flag;
    assert(root == test_nm_first);
    *out = test_nm_there;
    return out;
}
static uint8_t test_nm_build(void *cache, uint64_t id, uint32_t flag) {
    if (!test_nm_station) {
        void *there = NULL;
        noct_existing_with(test_nm_existing, cache, &there, test_nm_first, flag);
        if (there) {
            return 1;
        }
    }
    test_ns_free(&test_nm_out);
    test_ns_make(&test_nm_out, &test_nm_objects[id - 0x711].ns, flag);
    noct_slot1_with(test_ns_slot1, test_ns_append, test_nm_out.b);
    return 1;
}
/* The thread takes this object: whose parts does its octree get? The first bound names the live state, the count the
 * parts. */
static void test_nm_takes(uint64_t id, unsigned live, uint32_t parts) {
    noct_mode = NOCT_DEADLINE; /* only then a build remembers its request */
    noct_build_with(test_nm_build, NULL, id, 0);
    noct_mode = NOCT_OBSERVE;
    assert(test_ns_count(&test_nm_out) == parts && test_nm_out.b[0x20] == live);
}
/* X4's maps by model as a join finds them: one node, or a second one to its right. */
static __attribute__((aligned(16))) unsigned char test_nl_cache[0x400];
static struct {
    void *parent, *left, *right;
    uint64_t flags, key;
    void *octree;
} test_nl_node[2];
static unsigned char test_nl_octree[2][16];
static unsigned test_nl_taken, test_nl_own[2]; /* models' octrees; objects' own, by flag */
static uint64_t test_nl_last;
static void test_nl_map(unsigned n) {
    unsigned char *map = test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BY_ROOT;
    const uint64_t count = n;
    void *first = n ? (void *)&test_nl_node[0] : (void *)map, *root = n ? (void *)&test_nl_node[0] : NULL;
    memset(test_nl_node, 0, sizeof(test_nl_node));
    memcpy(map + X4_OFF_X4_TREE_NODE_LEFT, &root, 8);
    memcpy(map + X4_OFF_X4_POOLED_TREE_FIRST, &first, 8);
    memcpy(map + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8);
    test_nl_node[0].parent = map;
    test_nl_node[0].key = (uint64_t)(uintptr_t)test_nm_first;
    test_nl_node[0].octree = test_nl_octree[0];
    if (n > 1) {
        test_nl_node[0].right = &test_nl_node[1];
        test_nl_node[1].parent = &test_nl_node[0];
        test_nl_node[1].key = (uint64_t)(uintptr_t)test_nm_variant[0]; /* no object's first macro */
        test_nl_node[1].octree = test_nl_octree[1];
    }
}
static void test_nl_take(void *cache, void *map, uint64_t key) {
    assert(cache == test_nl_cache);
    if (map == test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BY_ROOT) {
        ++test_nl_taken;
    } else {
        const int flag = map == test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT_FLAG1;
        assert(flag || map == test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT);
        ++test_nl_own[flag];
    }
    test_nl_last = key;
}
static void test_nl_record_of(uint64_t key, unsigned state) {
    EnterCriticalSection(&noct_lock);
    noct_record *r = noct_insert(key);
    r->state = (uint8_t)state;
    if (noct_is_live(r)) {
        ++noct_live;
    }
    LeaveCriticalSection(&noct_lock);
}
static void test_nl_record(uint64_t id, unsigned state) {
    test_nl_record_of(id * 2, state);
}
static void test_nl_erase(uint64_t key) {
    EnterCriticalSection(&noct_lock);
    noct_erase(noct_find(key));
    LeaveCriticalSection(&noct_lock);
}
/* A joiner: the session has a record of 0x712, its own load has asked for 0x713 and a station's 0x714 as well. */
static void test_nav_octree_extras(void) {
    const uint64_t named[1] = {0x712 * 2}, own = 0x713 * 2, station = 0x714 * 2 + 1;
    uint64_t c[NOCT_LEAVE_COUNTS], first = 1;
    const unsigned taken = test_nl_taken;
    test_nl_map(1);
    EnterCriticalSection(&noct_lock);
    noct_join_nwaits = 0;
    LeaveCriticalSection(&noct_lock);
    test_nl_record(0x712, NOCT_R_VISIBLE);
    test_nl_record_of(own, NOCT_R_REQUESTED);
    test_nl_record_of(station, NOCT_R_VISIBLE);
    const uint64_t live = noct_live;
    assert(!noct_join_extras(named, 1, &first) && !first && !noct_join_sweep); /* not agreed */
    noct_mode = NOCT_AGREED;
    assert(noct_join_extras(named, 1, &first) == 2 && (first == own || first == station) && noct_join_sweep);
    EnterCriticalSection(&noct_lock);
    assert(noct_find(own)->state == NOCT_R_VISIBLE && noct_live == live - 1 && noct_join_hold &&
           noct_join_nwaits == 1 && noct_join_waits[0] == own); /* the open one is waited for, too */
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OBSERVE;
    noct_join_hold = noct_join_sweep = 0; /* no X4 here to ask */
    noct_join_nwaits = 0;
    /* Both ask at the first join. 0x713 has the lower key, but the session's octree is from 0x712. */
    stats.issued = 61;
    noct_request_with(test_ns_request, NULL, 0x713, 0);
    noct_request_with(test_ns_request, NULL, 0x712, 0);
    assert(noct_join_with(NULL, NULL, 61, 1000));
    test_nm_takes(0x713, 99, 7);
    noct_mode = NOCT_AGREED;
    EnterCriticalSection(&noct_lock);
    noct_hide(test_nl_octree[0], NOCT_NEVER, own);
    LeaveCriticalSection(&noct_lock);
    assert(noct_join_extras_out(test_nl_take, test_nl_cache, c) && test_nl_own[0] == 1 && test_nl_own[1] == 1 &&
           test_nl_taken == taken && c[0] == 1 && !c[1] && !c[2] && c[4] == 1 && !noct_join_nextra);
    EnterCriticalSection(&noct_lock);
    assert(!noct_find(own) && !noct_find(station) && !noct_snap_find(own) && noct_find(0x712 * 2) &&
           noct_snap_find(0x712 * 2) && noct_hidden_find(test_nl_octree[0]) < 0);
    LeaveCriticalSection(&noct_lock);
    /* What the session has stays at the joiner, though its lowest record is another one. */
    test_nl_record_of(own, NOCT_R_VISIBLE);
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 1, c) && test_nl_taken == taken && c[2] == 1 &&
           !c[3]);
    test_nl_erase(own);
    /* A model whose only record went and whose octree never came is forgotten as well. */
    test_nl_erase(0x712 * 2);
    test_nl_map(0);
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == taken && !c[0] && !c[1] &&
           c[5] == 1);
    noct_mode = NOCT_OBSERVE;
}
/* What a join leaves of the models' octrees. The one there is from 0x712, whose portable key is 0x300. */
static void test_nav_octree_leave(void) {
    uint64_t c[NOCT_LEAVE_COUNTS];
    const uint64_t model = (uint64_t)(uintptr_t)test_nm_first;
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK));
    void *none = test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BY_ROOT_FLAG1;
    memcpy((unsigned char *)none + X4_OFF_X4_POOLED_TREE_FIRST, &none, 8);
    test_nm_objects[1].ns.alive = 2;
    test_nl_map(1);
    test_nl_record(0x712, NOCT_R_VISIBLE);
    assert(!noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && !test_nl_taken); /* not agreed */
    noct_mode = NOCT_AGREED;
    /* A joiner takes 0x712's parts too: it stays. */
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && !test_nl_taken && c[0] == 1 && !c[1] &&
           !c[2] && !c[3] && c[4] == 1);
    /* A second model's octree without a record: taken out, and nothing stays hidden under its address. */
    test_nl_map(2);
    EnterCriticalSection(&noct_lock);
    noct_hide(test_nl_octree[1], NOCT_NEVER, 0x799 * 2);
    LeaveCriticalSection(&noct_lock);
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == 1 &&
           test_nl_last == (uint64_t)(uintptr_t)test_nm_variant[0] && c[0] == 2 && c[1] == 1 && !c[2] && !c[3]);
    EnterCriticalSection(&noct_lock);
    assert(noct_hidden_find(test_nl_octree[1]) < 0 && noct_find(0x712 * 2) && noct_snap_find(0x712 * 2));
    LeaveCriticalSection(&noct_lock);
    /* 0x713 has a record as well, and the lower key, 0x100: a joiner would take its parts. With its request open the
     * octree stays; shown, octree, parts and both records go. */
    test_nl_map(1);
    test_nl_record(0x713, NOCT_R_REQUESTED);
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == 1 && !c[1] && !c[2] &&
           c[6] == 1);
    EnterCriticalSection(&noct_lock);
    noct_find(0x713 * 2)->state = NOCT_R_VISIBLE;
    --noct_live;
    LeaveCriticalSection(&noct_lock);
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == 2 && test_nl_last == model &&
           !c[1] && c[2] == 1 && c[3] == 2 && c[4] == 2);
    EnterCriticalSection(&noct_lock);
    assert(!noct_find(0x712 * 2) && !noct_find(0x713 * 2) && !noct_snap_find(0x712 * 2) &&
           !noct_snap_find(0x713 * 2) && noct_snap_find(0x711 * 2));
    LeaveCriticalSection(&noct_lock);
    /* An invalidation took the only record: the octree is lost. */
    assert(noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == 3 && c[1] == 1 && !c[4]);
    /* A broken node: nothing is taken out. */
    test_nl_map(1);
    test_nl_node[0].parent = NULL;
    assert(!noct_join_models_with(test_nl_take, test_nl_cache, 0, c) && test_nl_taken == 3);
    noct_mode = NOCT_OBSERVE;
    test_nav_octree_extras();
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK));
}
#ifndef X4MP_RUST_NAV_OCTREE
static uint8_t test_nm_build_octree(void *cache, uint64_t id, uint32_t flag) {
    static test_nd_octree made;
    test_nm_build(cache, id, flag);
    return noct_octree_with(test_nd_make, &made) != NULL;
}
/* The same for a station: it shares its octree with nobody. */
static uint8_t test_nm_build_station(void *cache, uint64_t id, uint32_t flag) {
    static test_nd_octree made;
    (void)cache;
    (void)id;
    (void)flag;
    noct_model_request = 0;
    return noct_octree_with(test_nd_make, &made) != NULL;
}
/* The same, and the join comes while the thread works on it. */
static uint8_t test_nm_build_behind(void *cache, uint64_t id, uint32_t flag) {
    static test_nd_octree made;
    test_nm_build(cache, id, flag);
    noct_held = 1;
    noct_held_id = id;
    noct_own_join(test_nl_cache);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 74, 1000) && noct_model_count == 1 && !noct_origins[0].own &&
           noct_origins[0].key == 0x712 * 2);
    noct_mode = NOCT_AGREED;
    return noct_octree_with(test_nd_make, &made) != NULL;
}
/* The thread builds the octree of 0x712. */
static void test_nm_builds(noct_build_fn build) {
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_AGREED;
    assert(noct_build_with(build, NULL, 0x712, 0));
}
/* The model's parts are those of 0x711, which this PC has asked for alone and which is not built yet. Everybody asks for
 * 0x712, and the thread takes that one first; is_behind: it is through with it behind the join that gives those parts up. */
static void test_nav_octree_own_parts(int is_behind) {
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    test_nl_map(0);
    test_nm_there = NULL;
    noct_mode = NOCT_AGREED;
    EnterCriticalSection(&noct_lock);
    noct_note_request_of(0x711, 0, 1);
    noct_snap_note(0x711, 0);
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 73, 1000) && noct_origins[0].own);
    noct_mode = NOCT_AGREED;
    noct_request_with(test_ns_request, NULL, 0x712, 0);
    test_nm_builds(is_behind ? test_nm_build_behind : test_nm_build_octree); /* not kept, and asked for once more */
    assert(noct_own_thrown == 1 && noct_meet_count == 1 && !noct_hidden_count &&
           noct_find(0x712 * 2)->state == NOCT_R_REQUESTED);
    noct_own_join(test_nl_cache);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 75, 1000) && noct_model_count == 1 && !noct_origins[0].own &&
           noct_origins[0].key == 0x712 * 2);
    test_nm_builds(test_nm_build_octree);
    assert(noct_own_thrown == 1 && !noct_meet_count && noct_hidden_count == 1 &&
           noct_find(0x712 * 2)->state == NOCT_R_BUILT);
    /* A joiner builds it at a step's end, on another thread than X4's: what it gave up before has nothing to do with it. */
    EnterCriticalSection(&noct_lock);
    noct_show(NULL, 0x712 * 2);
    noct_record *r = noct_find(0x712 * 2);
    r->state = NOCT_R_REQUESTED;
    r->octree = NULL;
    noct_next_index = 1;
    noct_order[0] = (noct_order_entry){.key = r->key, .gen = r->gen, .assigned = 74, .agreed = 1};
    ++noct_own_given;
    noct_tls_given = 0;
    LeaveCriticalSection(&noct_lock);
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BUILD_LOCK));
    noct_replay_build(test_nl_cache, test_nm_build_octree, 75);
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_BUILD_LOCK));
    assert(noct_own_thrown == 1 && !noct_meet_count && noct_find(0x712 * 2)->state == NOCT_R_BUILT);
    noct_mode = NOCT_OBSERVE;
}
/* The join at tick, whose number i all PCs have reported before it. */
static void test_nt_join(uint64_t tick, uint64_t i) {
    noct_mode = NOCT_OBSERVE; /* the captures alone */
    assert(noct_join_with(NULL, NULL, tick, 1000));
    noct_mode = NOCT_AGREED;
    noct_enumerated = 1; /* no X4 here to ask */
    noct_entry(i)->agreed = i < noct_next_index;
    assert(noct_agreed_join(NULL, tick));
}
/* An owner tells the octree of 0x711, and the first join gives it a number on its own PC and on another one. */
static void test_nav_octree_told(void) {
    uint64_t keys[4] = {0};
    noct_told own, gone;
    unsigned klass = WORLD_KEY_NONE;
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    test_nl_map(0);
    test_nm_there = NULL;
    noct_mode = NOCT_AGREED;
    EnterCriticalSection(&noct_lock);
    noct_note_request_of(0x711, 0, 1);
    noct_snap_note(0x711, 0);
    LeaveCriticalSection(&noct_lock);
    assert(noct_told_own(keys, 4) == 1 && keys[0] == 0x711 * 2 && noct_told_about(keys[0], &own) == 2);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 80, 1000));
    noct_mode = NOCT_AGREED;
    assert(noct_build_with(test_nm_build_octree, NULL, 0x711, 0) && noct_told_about(keys[0], &own) == 1);
    const uint64_t portable = world_identity_key(0x711, &klass);
    assert(own.object == 0x711 && own.origin == 0x711 && own.content && own.portable == portable && own.klass == klass &&
           !own.flag);
    /* The owner keeps it. Another one, whose object is not here, gets a number all the same. */
    gone = (noct_told){.portable = 0x999, .klass = klass, .flag = 1, .content = 5};
    const noct_told both[2] = {own, gone};
    noct_tell_with(test_nl_cache, both, 2);
    assert(noct_told_kept == 1 && noct_told_absent == 1 && !noct_origins[0].own && !noct_told_own(keys, 4) &&
           noct_find(0x711 * 2)->state == NOCT_R_BUILT && noct_hidden_count == 1 && noct_hidden[0].due == NOCT_NEVER &&
           noct_requested == 2);
    test_nt_join(81, 0);
    assert(noct_next_index == 2 && !noct_shown_index && noct_index_done(0) && noct_index_done(1));
    test_nt_join(82, 0);
    test_nt_join(83, 1);
    uint64_t numbers[13];
    noct_told_numbers(numbers);
    assert(numbers[0] == 2 && numbers[1] == 2 && !noct_hidden_count && !noct_told_unlike);
    /* Another PC has none, and hears of 0x712: it builds one of the parts of the object its owner's are from, not of those of
     * the lowest key, and compares what is in it. */
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    own = (noct_told){.object = 0x712, .origin = 0x711, .content = 1, .klass = klass};
    own.portable = world_identity_key(0x712, &klass);
    noct_mode = NOCT_AGREED;
    noct_tell_with(test_nl_cache, &own, 1);
    assert(!noct_told_kept && !noct_is_own(noct_find(0x712 * 2)));
    test_nt_join(84, 0);
    assert(noct_next_index == 1 && noct_model_count == 1 && noct_origins[0].key == 0x711 * 2 && !noct_origins[0].own &&
           noct_models[0].state == NOCT_S_CAPTURED && noct_models[0].count == test_nm_objects[0].ns.parts);
    test_nm_builds(test_nm_build_octree);
    test_nt_join(85, 0);
    assert(noct_shown_index == 1 && noct_told_unlike == 1 && !noct_told_missing && !noct_shown_sum);
    /* All had it, and its owner has thrown it away since and built it again. The first object of its model is gone here. */
    const unsigned old = test_nl_own[0];
    own.origin = 0;
    own.flag = 2;
    noct_tell_with(test_nl_cache, &own, 1);
    assert(noct_told_missing == 1 && test_nl_own[0] == old + 1 && noct_find(0x712 * 2)->state == NOCT_R_REQUESTED);
    test_nt_join(86, 0);
    assert(noct_next_index == 2);
    /* The model's first object died while the record was on its way: the owner does not keep its own either. */
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    noct_note_request_of(0x712, 0, 1);
    noct_snap_note(0x712, 0);
    noct_own_keys[noct_own_count - 1] = 0x712 * 2;
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 86, 1000));
    test_nm_builds(test_nm_build_octree);
    assert(noct_told_about(0x712 * 2, &gone) == 1 && gone.content);
    gone.origin = 0;
    gone.flag = 2;
    noct_tell_with(test_nl_cache, &gone, 1);
    assert(!noct_told_kept && noct_told_missing == 1 && noct_find(0x712 * 2)->state == NOCT_R_REQUESTED);
    /* A third PC did not have the object when it was told, and has it now: it builds one, which shows at the join behind that
     * without another number, and nobody asks for one again, not even while it is built. */
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_AGREED;
    own.origin = 0x711;
    own.flag = 0;
    gone = own;
    gone.object = 0;
    noct_tell_with(test_nl_cache, &gone, 1);
    assert(noct_told_has_with(test_nl_cache, &gone, 1) == 1);
    test_nt_join(87, 0);
    assert(noct_next_index == 1 && noct_requested == 1);
    assert(!noct_told_has_with(test_nl_cache, &own, 0) && !noct_find(0x712 * 2));
    noct_told other = own;
    other.content = 5; /* something else was told of it than this PC builds */
    for (unsigned i = 0; i < 2; i++) { /* the second time it has shown, and its object has changed since on every PC */
        assert(noct_told_content_here(&other) == 5);
        assert(!noct_told_has_with(test_nl_cache, &own, 1) && !noct_told_has_with(test_nl_cache, &own, 1) &&
               noct_late_count == 1 && !noct_is_own(noct_find(0x712 * 2)) && noct_origins[0].key == 0x711 * 2);
        noct_note_request(0x712, 0);
        test_nt_join(88 + 3 * i, 0);
        test_nm_builds(test_nm_build_octree);
        assert(noct_hidden_count == 1 && !noct_told_has_with(test_nl_cache, &own, 0));
        test_nt_join(89 + 3 * i, 0);
        assert(noct_told_has_with(test_nl_cache, &own, 1) == 1 && noct_find(0x712 * 2)->state == NOCT_R_VISIBLE &&
               noct_told_after == i + 1 && !noct_late_count && !noct_hidden_count && !noct_shown_sum);
        assert(noct_told_content_here(&other) != 5 && noct_told_content_here(&other) == noct_find(0x712 * 2)->content);
        noct_note_request(0x712, 0);
        test_nt_join(90 + 3 * i, 0);
        assert(noct_next_index == 1 && noct_requested == 1);
        noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
        assert(!noct_find(0x712 * 2) && !noct_told_has_with(test_nl_cache, &own, 0));
    }
    /* It was not here when it was told, and everybody asks: no number, for the others do not. Once it has changed all do. */
    noct_tell_with(test_nl_cache, &gone, 1);
    test_nt_join(93, 0);
    noct_note_request(0x712, 0);
    test_nt_join(94, 0);
    assert(noct_next_index == 2 && noct_requested == 2 && noct_find(0x712 * 2)->index == NOCT_LATE);
    noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
    noct_tell_with(test_nl_cache, &gone, 1);
    test_nt_join(94, 1);
    assert(noct_next_index == 3 && noct_absent_count == 1);
    noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
    noct_note_request(0x712, 0);
    test_nt_join(94, 2);
    assert(noct_next_index == 4 && noct_requested == 4 && !noct_absent_count && noct_find(0x712 * 2)->index == 4);
    assert(noct_told_content_here(&other) == 5 && noct_told_content_here(&gone) == gone.content); /* it has a number */
    noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
    /* The sector opens and nobody has proved anything. One PC has it, another one has thrown it away since: both get one
     * number for it in that step, build it anew, and nobody asks once more. */
    for (unsigned i = 0; i < 2; i++) {
        EnterCriticalSection(&noct_lock);
        noct_reset_counters();
        LeaveCriticalSection(&noct_lock);
        noct_tell_with(test_nl_cache, &own, 1);
        test_nt_join(94, 0);
        test_nm_builds(test_nm_build_octree);
        test_nt_join(94, 0);
        assert(noct_next_index == 1 && noct_find(0x712 * 2)->state == NOCT_R_VISIBLE);
        if (i) {
            noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
        }
        noct_tell_with(test_nl_cache, &own, 1);
        assert(noct_find(0x712 * 2)->state == NOCT_R_REQUESTED && !noct_told_kept);
        noct_note_request(0x712, 0);
        test_nt_join(94, 1);
        noct_note_request(0x712, 0);
        test_nt_join(94, 1);
        assert(noct_next_index == 2 && noct_requested == 2 && noct_find(0x712 * 2)->index == 2 && !noct_shown_sum);
    }
    noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
    noct_next_index = noct_shown_index = 1;
    noct_requested = 1;
    /* The owner has it built as its own again: it is told once more. When the sector goes before that it stays, and shows. */
    assert(!noct_told_has_with(test_nl_cache, &own, 2) && noct_is_own(noct_find(0x712 * 2)) &&
           noct_told_about(0x712 * 2, &gone) == 2);
    test_nt_join(95, 0);
    test_nm_builds(test_nm_build_station);
    assert(noct_told_about(0x712 * 2, &gone) == 1 && !noct_told_has_with(test_nl_cache, &gone, 1) &&
           noct_find(0x712 * 2)->state == NOCT_R_BUILT && noct_hidden[0].due == NOCT_NEVER);
    test_nt_join(96, 0);
    assert(noct_told_has_with(test_nl_cache, &gone, 0) == 1 && noct_next_index == 1 && noct_requested == 1);
    /* It has changed and is asked for again: it stands in the owner's list once. */
    noct_own_count = 0;
    for (unsigned i = 0; i < 2; i++) {
        noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
        noct_told_has_with(test_nl_cache, &own, 2);
    }
    assert(noct_own_count == 1 && noct_told_own(keys, 4) == 1);
    noct_invalidate_with(test_nd_invalidate, 4, &test_nm_objects[1]);
    /* A late one shows the octree of its model, which waits for the number of 0x713: it shows with that one, not before. */
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    noct_note_request(0x713, 0);
    LeaveCriticalSection(&noct_lock);
    test_nt_join(97, 0);
    assert(noct_next_index == 1 && !noct_told_has_with(test_nl_cache, &own, 1));
    EnterCriticalSection(&noct_lock);
    noct_models_clear();
    noct_model_count = 1;
    noct_record *of[2] = {noct_find(0x713 * 2), noct_find(0x712 * 2)};
    of[1]->octree = test_nl_octree[0];
    of[1]->state = NOCT_R_BUILT;
    of[1]->content = noct_origins[0].content = 77;
    noct_hide(test_nl_octree[0], NOCT_NEVER, 0x712 * 2);
    LeaveCriticalSection(&noct_lock);
    /* The thread has not come to 0x713 yet: nobody knows that it is of the same model. */
    test_nt_join(98, 1);
    noct_entry(0)->agreed = 0;
    assert(noct_hidden_count == 1 && !noct_told_has_with(test_nl_cache, &own, 0) && !noct_told_after);
    EnterCriticalSection(&noct_lock);
    noct_models_clear();
    of[0]->octree = test_nl_octree[0];
    of[0]->state = NOCT_R_NOOP;
    LeaveCriticalSection(&noct_lock);
    test_nt_join(98, 1);
    noct_entry(0)->agreed = 0;
    assert(noct_hidden_count == 1 && noct_told_has_with(test_nl_cache, &own, 1) == 1 && !noct_told_after);
    test_nt_join(99, 0);
    assert(!noct_hidden_count && noct_told_after == 1 && noct_find(0x712 * 2)->state == NOCT_R_VISIBLE);
    noct_mode = NOCT_OBSERVE;
}
/* X4 shows this one to whoever asks. */
static void *test_nk_octree;
static void **test_nk_get(void *cache, void **out, void *object, uint32_t flag, uint32_t ask) {
    (void)cache;
    (void)object;
    (void)flag;
    (void)ask;
    InterlockedIncrement((volatile LONG *)test_nk_octree);
    *out = test_nk_octree;
    return out;
}
static void test_nk_request(void *cache, uint64_t id, uint32_t flag) {
    (void)cache;
    (void)id;
    (void)flag;
}
/* All have the station 0x712's. Its sector gets an owner, it leaves the physics on the PCs that do not work the place out any
 * more, and later the sector is everybody's again. */
static void test_nav_octree_stays(void) {
    uint64_t keys[4] = {0};
    noct_told own;
    void *station = &test_nm_objects[1];
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    test_nl_map(0);
    test_nm_there = NULL;
    noct_alone_test = test_no_is_alone;
    test_no_alone = 0;
    noct_mode = NOCT_AGREED;
    assert(noct_told_stands(0x712, 0, &own) == 0 && own.object == 0x712 && own.portable && !own.content);
    assert(noct_told_stands(0x7fff, 0, &own) == -1); /* without a key nobody can ask for it */
    noct_note_request(0x712, 0);
    noct_snap_note(0x712, 0);
    test_nt_join(100, 0);
    assert(noct_told_stands(0x712, 0, &own) == 2 && noct_told_waits(keys, 4) == 1 && keys[0] == 0x712 * 2);
    test_nm_builds(test_nm_build_station);
    assert(noct_told_stands(0x712, 0, &own) == 2 && !own.content);
    test_nt_join(101, 0);
    assert(noct_told_stands(0x712, 0, &own) == 1 && own.content && !noct_told_waits(keys, 4) &&
           noct_told_stands(0x712, 1, &own) == 0);
    /* Another PC works the place out: it keeps it and its number, however often the place changes hands. */
    test_no_alone = 1;
    const uint64_t dropped = noct_invalidations;
    for (unsigned i = 1; i < 3; i++) {
        noct_invalidate_with(test_nd_invalidate, NOCT_SITE_LEAVES, station);
        assert(noct_told_stands(0x712, 0, &own) == 1 && noct_own_stays == i && noct_invalidations == dropped);
    }
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_LEAVES, &test_nm_objects[0]); /* nobody has asked for this one's */
    assert(noct_own_stays == 2 && noct_invalidations == dropped + 1);
    /* Something of the station changes there: on this PC alone it goes, and what it makes of its own is nobody else's. */
    noct_invalidate_with(test_nd_invalidate, 8, station);
    assert(noct_told_stands(0x712, 0, &own) == 0 && noct_own_stays == 2);
    noct_note_request_of(0x712, 0, 1);
    noct_snap_note(0x712, 0);
    assert(noct_is_own(noct_find(0x712 * 2)) && noct_told_stands(0x712, 0, &own) == 0 && noct_next_index == 1);
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_LEAVES, station); /* it goes with the sector, as before */
    assert(!noct_find(0x712 * 2) && noct_own_stays == 2);
    /* The sector opens. For a moment what is asked for there is this PC's own, and nobody sees it nor asks for more. */
    void *octree = NULL;
    test_no_alone = 2;
    noct_request_with(test_nk_request, test_nl_cache, 0x712, 0);
    test_nm_builds(test_nm_build_station);
    test_nk_octree = noct_find(0x712 * 2)->octree;
    assert(test_nk_octree);
    const uint64_t hides = noct_hides, asked = noct_rerequests, looks = noct_own_looks;
    noct_get_with(test_nk_get, test_nk_request, 0, test_nl_cache, &octree, station, 0, 1);
    assert(!octree && noct_hides == hides + 1 && noct_rerequests == asked && !noct_meet_count);
    test_no_alone = 1; /* as long as one PC works the place out it sees it */
    noct_get_with(test_nk_get, test_nk_request, 0, test_nl_cache, &octree, station, 0, 1);
    assert(octree == test_nk_octree && noct_own_looks == looks + 1);
    for (int who = 1; who < 4; who += 2) { /* but not while every PC flies what is there, the owner's or another one */
        test_no_alone = who | NOCT_FLIES;
        noct_get_with(test_nk_get, test_nk_request, 0, test_nl_cache, &octree, station, 0, 1);
        assert(!octree && noct_own_looks == looks + 1 && noct_own_unseen == (who + 1u) / 2);
        assert(noct_rerequests == asked && !noct_meet_count);
    }
    test_no_alone = 2;
    test_nt_join(99, 0);
    assert(noct_is_own(noct_find(0x712 * 2)) && noct_told_stands(0x712, 0, &own) == 0 && noct_next_index == 1);
    /* Then every PC asks for it in one step, whatever it has of it, and it gets one number. */
    test_no_alone = 0;
    for (unsigned i = 1; i < 3; i++) { /* the second time as on a PC that has it still */
        const uint64_t requested = noct_requested;
        noct_told_ask_with(test_nl_cache, 0x712, 0);
        noct_note_request(0x712, 0); /* X4 asks as well, here: the station has just come into the physics */
        assert(!noct_is_own(noct_find(0x712 * 2)) && noct_requested == requested + 1);
        test_nt_join(100 + 2 * i, i);
        assert(noct_next_index == i + 1 && noct_told_stands(0x712, 0, &own) == 2);
        test_nm_builds(test_nm_build_station);
        test_nt_join(101 + 2 * i, i);
        assert(noct_told_stands(0x712, 0, &own) == 1 && noct_shown_index == i + 1 && !noct_hidden_count);
    }
    /* Not all have the same: it goes on every PC, and nobody asks. */
    const uint64_t requested = noct_requested;
    noct_told_drop_with(test_nl_cache, 0x712 * 2);
    noct_told_drop_with(test_nl_cache, 0x712 * 2 + 1);
    assert(noct_told_stands(0x712, 0, &own) == 0 && noct_requested == requested && !noct_hidden_count);
    noct_told_ask_with(test_nl_cache, 0x712, 0);
    test_nt_join(106, 3);
    test_nm_builds(test_nm_build_station);
    assert(noct_told_stands(0x712, 0, &own) == 2 && noct_hidden_count == 1); /* the same for one that waits for the others */
    noct_told_drop_with(test_nl_cache, 0x712 * 2);
    assert(noct_told_stands(0x712, 0, &own) == 0 && !noct_hidden_count);
    /* In a sector that is everybody's all throw it away in the same step, as X4 does. */
    noct_told_ask_with(test_nl_cache, 0x712, 0);
    assert(noct_told_stands(0x712, 0, &own) == 2);
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_LEAVES, station);
    assert(noct_told_stands(0x712, 0, &own) == 0 && noct_own_stays == 2);
    noct_mode = NOCT_OBSERVE;
    noct_alone_test = NULL;
}
/* A model's octree is this PC's own, from 0x711's parts, and 0x713 shows it too. Then everybody asks for 0x712's. */
static void test_nav_octree_own_model(void) {
    const unsigned taken = test_nl_taken;
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK));
    test_nl_map(1);
    for (unsigned i = 0; i < 4; i++) {
        test_nm_objects[i].ns.alive = 2;
    }
    noct_own_take_test = test_nl_take;
    noct_join_request_test = test_ns_request;
    noct_mode = NOCT_AGREED;
    EnterCriticalSection(&noct_lock);
    noct_note_request_of(0x711, 0, 1);
    noct_note_request_of(0x713, 0, 1);
    noct_snap_note(0x711, 0);
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OBSERVE;
    assert(noct_join_with(NULL, NULL, 70, 1000) && noct_model_count == 1 && noct_origins[0].own &&
           noct_origins[0].key == 0x711 * 2);
    EnterCriticalSection(&noct_lock);
    noct_find(0x711 * 2)->state = NOCT_R_BUILT;
    noct_find(0x713 * 2)->state = NOCT_R_NOOP;
    noct_find(0x711 * 2)->octree = noct_find(0x713 * 2)->octree = test_nl_octree[0];
    noct_hide(test_nl_octree[0], NOCT_OWN, 0x711 * 2);
    noct_meet(0x712 * 2);
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_AGREED;
    noct_own_join(test_nl_cache);
    noct_mode = NOCT_OBSERVE;
    assert(test_nl_taken == taken + 1 && test_nl_last == (uint64_t)(uintptr_t)test_nm_first && !noct_model_count &&
           !noct_hidden_count && noct_own_given == 3);
    EnterCriticalSection(&noct_lock);
    assert(!noct_find(0x711 * 2) && !noct_find(0x713 * 2) && noct_find(0x712 * 2) &&
           !noct_is_own(noct_find(0x712 * 2)) && noct_fresh_count == 1);
    LeaveCriticalSection(&noct_lock);
    assert(noct_join_with(NULL, NULL, 71, 1000) && noct_model_count == 1 && !noct_origins[0].own &&
           noct_origins[0].key == 0x712 * 2);
    /* Of those parts one is built for 0x711 alone, before 0x712's number is agreed. When everybody asks for 0x711 it stays
     * hidden, as it is on the PCs that have not built it, until 0x712 is shown. */
    EnterCriticalSection(&noct_lock);
    noct_note_request_of(0x711, 0, 1);
    noct_find(0x711 * 2)->state = NOCT_R_BUILT;
    noct_find(0x711 * 2)->octree = test_nl_octree[0];
    noct_hide(test_nl_octree[0], NOCT_NEVER, 0x711 * 2);
    noct_meet(0x711 * 2);
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_AGREED;
    noct_own_join(test_nl_cache);
    noct_mode = NOCT_OBSERVE;
    EnterCriticalSection(&noct_lock);
    assert(test_nl_taken == taken + 1 && noct_hidden_count == 1 && noct_hidden[0].octree == test_nl_octree[0] &&
           noct_hidden[0].due == NOCT_NEVER && noct_hidden[0].key == 0x712 * 2 && noct_model_count == 1 &&
           !noct_is_own(noct_find(0x711 * 2)));
    noct_find(0x712 * 2)->state = NOCT_R_NOOP;
    noct_find(0x712 * 2)->octree = test_nl_octree[0];
    noct_publish(noct_find(0x712 * 2), 72, 71, 0);
    assert(!noct_hidden_count);
    LeaveCriticalSection(&noct_lock);
    test_nav_octree_own_parts(0);
    test_nav_octree_own_parts(1);
    test_nav_octree_told();
    test_nav_octree_stays();
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nl_cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK));
    noct_own_take_test = NULL;
    noct_join_request_test = NULL;
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
}
#endif
static void test_nav_octree_model(void) {
    world_identity_entry *prior_identities = world_identities;
    LONG64 prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x711, 0x900) && world_identity_record(0x712, 0x300) &&
           world_identity_record(0x713, 0x100) && world_identity_record(0x714, 0x050));
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = NOCT_OBSERVE;
    noct_lookup_original = test_nm_lookup;
    void *first = test_nm_first;
    for (unsigned i = 0; i < 4; i++) {
        test_ns_init(&test_nm_objects[i].ns, 0x711 + i, 30 + 10 * i, 2 + i);
        /* two variants and the first macro itself */
        test_nm_objects[i].macro = i < 2 ? test_nm_variant[i] : test_nm_first;
    }
    memcpy(test_nm_variant[0] + X4_OFF_MACRO_BASE, &first, 8);
    memcpy(test_nm_variant[1] + X4_OFF_MACRO_BASE, &first, 8);
    char status[1536];
    assert(noct_status(status, sizeof(status)) && !strstr(status, " models="));
    /* Two ships of the model ask in one step; the thread takes the one with the higher key on this PC and the other
     * one on the next PC: 0x712's parts both times. */
    stats.issued = 50;
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    noct_request_with(test_ns_request, NULL, 0x712, 0);
    assert(noct_join_with(NULL, NULL, 50, 1000) && noct_snap_captured == 2);
    test_nm_takes(0x711, 40, 3);
    test_nm_takes(0x712, 40, 3);
    /* It changes its parts, then it is gone: the octree is still what it was at that join. */
    test_nm_objects[1].ns.live = 99;
    test_nm_objects[1].ns.parts = 7;
    test_nm_takes(0x711, 40, 3);
    test_nm_objects[1].ns.alive = 3;
    test_nm_takes(0x712, 40, 3);
    /* A lower key that asks later changes nothing. */
    stats.issued = 51;
    noct_request_with(test_ns_request, NULL, 0x713, 0);
    assert(noct_join_with(NULL, NULL, 51, 1000) && noct_snap_captured == 3);
    test_nm_takes(0x713, 40, 3);
    /* An object with an octree of its own has its own parts. */
    noct_request_with(test_ns_request, NULL, 0x714, 0);
    assert(noct_join_with(NULL, NULL, 52, 1000) && noct_snap_captured == 4);
    test_nm_station = 1;
    test_nm_takes(0x714, 60, 5);
    test_nm_station = 0;
    /* One model, five octrees from its parts, three of them asked for by another object, none from an object's own. */
    assert(noct_status(status, sizeof(status)) && strstr(status, " models=1/5/3/0 trees="));
    test_nav_octree_leave();
    assert(noct_status(status, sizeof(status)) && !strstr(status, " models=")); /* none is known any more */
#ifndef X4MP_RUST_NAV_OCTREE
    test_nav_octree_own_model();
#endif
    test_ns_free(&test_nm_out);
    memset(&test_nm_out, 0, sizeof(test_nm_out));
    /* A moving part is taken at rest. */
    unsigned char part[0x130] = {0};
    part[0xe8] = 0x30;
    assert(noct_part_pose(NULL, part) == part + 0xf0);
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior_identities;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    noct_lookup_original = test_ns_lookup;
    printf("nav octree one object's parts for a model tests PASS\n");
}
/* A station: X4 asks for its octree again when a module comes. The rows say whether the parts are still those of the copy,
 * and what stands in a shown octree's place. */
static uint8_t test_nh_own(void *object) {
    (void)object;
    return 1;
}
static void *test_nh_table[NOCT_ASKS_OWN / 8 + 1];
static test_ns_object test_nh_station;
static void **test_nh_lookup(void **out, uint64_t id) {
    *out = NULL;
    if (id == 0x711 && test_nh_station.alive == 2) {
        InterlockedIncrement(&test_nh_station.refs);
        *out = &test_nh_station;
    }
    return out;
}
static void test_nh_join(uint64_t tick) {
    stats.issued = tick;
    noct_snap_capture(tick);
    noct_shapes_look(NULL, tick);
}
static uint64_t test_nh_now(char *text, size_t cap) {
    status_row row = status_begin(text, cap);
    noct_shapes_status(&row);
    assert(status_end(&row) > 0);
    const char *now = strstr(text, "now=");
    assert(now);
    return strtoull(now + 4, NULL, 16);
}
static struct {
    uint64_t issued;
    noct_lookup_fn lookup;
    world_identity_entry *identities;
    LONG64 count;
    LONG sealed;
} test_nh_saved;
/* One station of three parts, with a name; nothing asked for. */
static void test_nh_begin(int mode) {
    test_nh_saved.issued = stats.issued;
    test_nh_saved.lookup = noct_lookup_original;
    test_nh_saved.identities = world_identities;
    test_nh_saved.count = world_identity_count;
    test_nh_saved.sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x711, 0x900));
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_mode = mode;
    noct_snapshot = noct_installed = 1;
    noct_lookup_original = test_nh_lookup;
    test_ns_init(&test_nh_station, 0x711, 40, 3);
    test_nh_table[NOCT_ASKS_OWN / 8] = (void *)test_nh_own;
    test_nh_station.holder_vtable = test_nh_table;
}
static void test_nh_end(void) {
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_lookup_original = test_nh_saved.lookup;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = test_nh_saved.identities;
    world_identity_count = test_nh_saved.count;
    world_identity_sealed = test_nh_saved.sealed;
    test_nd_busy_count = 0;
    stats.issued = test_nh_saved.issued;
}
typedef struct {
    unsigned char before[NOCT_GEOMETRY_NAME];
    const char *name;
#ifdef NPC_STRING_LIBSTDCXX /* native Linux: the address first, then the length */
    uint64_t length, rest, room;
#else
    uint64_t rest, length, room;
#endif
} test_nh_geometry;
/* Which parts there are does not depend on their order, nor on where they are; two long names that begin alike are two. */
static void test_nh_marks(void) {
    static const char dish[] = "assets/structures/a_module_with_a_name_that_is_longer_than_the_sixty_four/part_dish";
    static const char mast[] = "assets/structures/a_module_with_a_name_that_is_longer_than_the_sixty_four/part_mast";
    const test_nh_geometry one = {.name = dish, .length = sizeof(dish) - 1, .room = 95},
                           two = {.name = mast, .length = sizeof(mast) - 1, .room = 95};
    const void *const first = &one, *const second = &two;
    unsigned char parts[2 * NOCT_SNAP_ENTRY] = {0}, turned[2 * NOCT_SNAP_ENTRY] = {0};
    memcpy(parts, &first, 8);
    memcpy(parts + NOCT_SNAP_ENTRY, &second, 8);
    memcpy(turned, &second, 8);
    memcpy(turned + NOCT_SNAP_ENTRY, &first, 8);
    noct_parts own = {.parts = parts, .count = 2};
    const noct_mark mark = noct_parts_mark(&own);
    own.parts = turned;
    assert(noct_parts_mark(&own).names == mark.names && noct_parts_mark(&own).places != mark.places);
    memcpy(turned + NOCT_SNAP_ENTRY, &second, 8);
    assert(noct_parts_mark(&own).names != mark.names);
    /* The one part the station or its copy has alone is named in the row (row 546). */
    const noct_parts less = {.parts = parts, .count = 1};
    const noct_snap whole = {.parts = parts, .count = 2, .state = NOCT_S_CAPTURED},
                    short_of = {.parts = parts, .count = 1, .state = NOCT_S_CAPTURED};
    const uint64_t came[2] = {noct_parts_mark(&less).names, mark.names}, went[2] = {came[1], came[0]};
    own.parts = parts;
    noct_shape_note_other(8, 7, &own, &short_of, came);
    assert(noct_shape_other.side == '+' && noct_shape_other.was == 1 && noct_shape_other.now == 2);
    const char *const end = mast + sizeof(mast) - 1 - NOCT_NAME_SHOWN;
    assert(!strcmp(noct_shape_other.name, end));
    noct_shape_note_other(8, 7, &less, &whole, went);
    assert(noct_shape_other.side == '-' && !strcmp(noct_shape_other.name, end));
    own.parts = turned;
    noct_shape_note_other(8, 7, &own, &whole, (const uint64_t[2]){mark.names, noct_parts_mark(&own).names});
    assert(noct_shape_other.side == '~' && !noct_shape_other.name[0]);
    noct_shape_other = (noct_otherwise){0};
    /* The fourth float of a vector says nothing, the others do, of the place alone. */
    own.parts = parts;
    parts[NOCT_PART_PLACE + 12] = 9;
    own.box[12] = 9;
    assert(noct_parts_mark(&own).places == mark.places);
    parts[NOCT_PART_PLACE + 16] = 9;
    assert(noct_parts_mark(&own).places != mark.places && noct_parts_mark(&own).names == mark.names);
}
/* The counters alone: in 'deadline' no octree is agreed on, and X4 puts the new one in by itself. */
static void test_nav_octree_shapes(void) {
    char text[400];
    test_nh_begin(NOCT_DEADLINE);
    const uint64_t key = 0x711 * 2;
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    assert(!noct_shape_count && !noct_shape_again);
    test_nh_join(10);
    noct_shape *s = noct_shape_find(key);
    assert(s && !s->shown && !s->asked && s->mark.names && s->mark.places && noct_shape_count == 1);
    noct_record *r = noct_find(key);
    r->state = NOCT_R_BUILT;
    r->content = 0x51;
    EnterCriticalSection(&noct_lock);
    noct_publish(r, 11, 10, 0);
    LeaveCriticalSection(&noct_lock);
    assert(s->shown && s->content == 0x51);
    const uint64_t first = test_nh_now(text, sizeof(text));
    assert(strstr(text, "shapes=1:1:0:0:0:0:0:0 "));
    /* A lookup that finds none asks as well: nothing has changed. */
    noct_in_lookup = 1;
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    noct_in_lookup = 0;
    assert(!noct_shape_again && !noct_shape_asks);
    /* Asked again and nothing is new; then with one part more, asked twice in a step. */
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    assert(noct_shape_again == 1 && s->asked);
    test_nh_join(12);
    assert(noct_shape_same == 1 && !noct_shape_changed && !s->asked && !noct_shape_asks);
    test_nh_station.parts = 4;
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    test_nh_join(13);
    assert(noct_shape_again == 3 && noct_shape_same == 1 && noct_shape_changed == 1 && !noct_shape_asks);
    assert(noct_shape_look_us >= noct_shape_look_max);
    /* X4's thread puts its octree in: the same content, then another one. */
    stats.issued = 20;
    noct_shape_put(key, 0x51);
    assert(noct_shape_swaps == 1 && !noct_shape_unlike && test_nh_now(text, sizeof(text)) == first);
    noct_shape_put(key, 0x52);
    assert(noct_shape_swaps == 2 && noct_shape_unlike == 1 && test_nh_now(text, sizeof(text)) != first);
    assert(strstr(text, "shapes=1:1:3:1:1:2:1:20 ") && strstr(text, " look_us="));
    test_nh_marks();
    /* A PC that joins late: what its own load has finished shows at the admission, without the agreement. */
    s->shown = 0;
    s->content = 0;
    r = noct_find(key);
    assert(r && r->state == NOCT_R_VISIBLE);
    r->state = NOCT_R_BUILT;
    r->octree = text; /* any address: it is only compared */
    r->content = 0x52;
    r->index = 0;
    ++noct_live;
    EnterCriticalSection(&noct_lock);
    noct_join_native(NULL, 0);
    LeaveCriticalSection(&noct_lock);
    assert(r->state == NOCT_R_VISIBLE && s->shown && s->content == 0x52 && !noct_join_hold);
    /* It leaves the physics while it is asked for. */
    noct_request_with(test_ns_request, NULL, 0x711, 0);
    test_nd_busy_count = 0;
    noct_invalidate_with(test_nd_invalidate, 4, &test_nh_station);
    assert(!noct_shape_count && !noct_shape_asks && !noct_find(key));
    test_nh_end();
}
/* A station that gets another part while the PCs agree on their octrees. X4's map holds one octree for it; the first cell
 * of each says how many parts the copy had it was worked out from. */
static test_nd_octree test_nh_trees[16];
static test_nd_octree *test_nh_there;
static unsigned test_nh_made, test_nh_requests;
static uint64_t test_nh_during; /* during the next build a part comes, X4 asks, and the join of this tick runs */
static int test_nh_overtaken;   /* during the next build a part comes and a PC joins late */
static void **test_nh_get(void *cache, void **out, void *object, uint32_t flag, uint32_t ask) {
    (void)cache;
    (void)flag;
    (void)ask;
    assert(object == &test_nh_station);
    if (test_nh_there) {
        InterlockedIncrement(&test_nh_there->refs);
    }
    *out = test_nh_there;
    return out;
}
static void test_nh_request(void *cache, uint64_t id, uint32_t flag) {
    (void)cache;
    assert(id == 0x711 && !flag);
    ++test_nh_requests;
}
static void *test_nh_make(void *builder) {
    return builder;
}
static void test_nh_ask(void) {
    noct_request_with(test_nh_request, NULL, 0x711, 0);
}
static uint8_t test_nh_build(void *cache, uint64_t id, uint32_t flag) {
    (void)cache;
    assert(test_nh_made < 16);
    test_nd_octree *o = &test_nh_trees[test_nh_made++];
    memset(o, 0, sizeof(*o));
    o->cells[0] = (unsigned char)noct_snap_find(id * 2 + flag)->count;
    o->cell = 8.0f;
    o->begin = o->cells;
    o->end = o->cap = o->cells + sizeof(o->cells);
    if (test_nh_during) {
        const uint64_t tick = test_nh_during;
        test_nh_during = 0;
        ++test_nh_station.parts;
        test_nh_ask();
        test_nh_join(tick);
    }
    if (test_nh_overtaken) {
        test_nh_overtaken = 0;
        ++test_nh_station.parts;
        noct_shapes_leave(NULL);
    }
    assert(noct_octree_with(test_nh_make, o) == o);
    test_nh_there = o; /* X4 keeps one that somebody holds and frees it later */
    return 1;
}
static void test_nh_builder(void) {
    EnterCriticalSection(&noct_lock);
    noct_ctx.pop_serial = noct_serial;
    LeaveCriticalSection(&noct_lock);
    assert(noct_build_with(test_nh_build, NULL, 0x711, 0) == 1);
}
/* How many parts the octree has that the station's lookups find; 0: none is found. */
static unsigned test_nh_finds(void) {
    void *out = (void *)1;
    assert(noct_get_with(test_nh_get, test_nh_request, 0, NULL, &out, &test_nh_station, 0, 0) == &out);
    if (!out) {
        return 0;
    }
    InterlockedDecrement(&((test_nd_octree *)out)->refs);
    return ((test_nd_octree *)out)->cells[0];
}
static void test_nh_step(uint64_t tick) {
    test_nh_join(tick);
    assert(noct_agreed_join(NULL, tick));
}
/* Every PC has said that it has the last one. */
static void test_nh_agree(uint64_t tick) {
    noct_entry(noct_next_index - 1)->agreed = 1;
    test_nh_step(tick);
}
static unsigned test_nh_refs(void) {
    unsigned refs = 0;
    for (unsigned i = 0; i < test_nh_made; i++) {
        refs += (unsigned)test_nh_trees[i].refs;
    }
    return refs;
}
static void test_nav_octree_renewal(void) {
    const uint64_t key = 0x711 * 2;
    test_nh_begin(NOCT_AGREED);
    noct_enumerated = 1;
    noct_join_get_test = test_nh_get;
    noct_join_request_test = test_nh_request;
    test_nh_there = NULL;
    test_nh_made = test_nh_requests = 0;
    /* The first one, as ever: none is found until all have it. */
    test_nh_ask();
    test_nh_step(10);
    assert(test_nh_requests == 1 && noct_next_index == 1);
    test_nh_builder();
    assert(test_nh_there && !test_nh_finds());
    test_nh_agree(11);
    const noct_shape *s = noct_shape_find(key);
    assert(test_nh_finds() == 3 && s && s->shown);
    /* Asked again with the same parts: X4 is not asked, no number is given. */
    test_nh_ask();
    test_nh_step(12);
    assert(test_nh_requests == 1 && noct_next_index == 1 && noct_shape_same == 1 && !noct_shape_renewed);
    /* A part has turned, perhaps on this PC alone: only the row tells of it, now and when a PC joins late. */
    ++test_nh_station.live;
    test_nh_ask();
    test_nh_step(12);
    noct_shapes_leave(NULL);
    assert(test_nh_requests == 1 && noct_next_index == 1 && noct_shape_moved == 2 && !noct_shape_renewed);
    assert(test_nh_finds() == 3 && !noct_shape_changed && !noct_shape_left);
    noct_shape_same = 1;
    /* A part more: X4 is asked once, at the join, and the old one is found until all have the new one. */
    test_nh_station.parts = 4;
    test_nh_ask();
    assert(test_nh_requests == 1);
    test_nh_step(13);
    assert(test_nh_requests == 2 && noct_next_index == 2 && noct_shape_renewed == 1 && noct_shape_held == 1);
    assert(noct_find(key)->state == NOCT_R_REQUESTED && test_nh_finds() == 3);
    test_nh_ask(); /* and something comes meanwhile: it is looked at when the new one shows */
    test_nh_step(14);
    assert(test_nh_requests == 2 && noct_shape_renewed == 1 && noct_shape_asks == 1);
    test_nh_builder();
    assert(test_nh_there == &test_nh_trees[1] && test_nh_finds() == 3 && test_nh_trees[0].refs == 1 &&
           !test_nh_trees[1].refs);
    test_nh_agree(15);
    assert(test_nh_finds() == 4 && !test_nh_refs() && !noct_shape_held && noct_shape_in_force == 1);
    test_nh_step(16);
    assert(noct_shape_same == 2 && !noct_shape_asks && !noct_shape_swaps && !noct_shape_without);
    /* A part comes while the new one is worked out: that one shows first, then the next is asked for. */
    test_nh_station.parts = 5;
    test_nh_ask();
    test_nh_step(17);
    test_nh_during = 18;
    test_nh_builder();
    assert(noct_find(key)->state == NOCT_R_BUILT && noct_shape_renewed == 2 && noct_shape_asks == 1);
    test_nh_agree(19);
    assert(test_nh_finds() == 5);
    test_nh_step(20);
    assert(noct_shape_renewed == 3 && noct_next_index == 4 && test_nh_finds() == 5);
    test_nh_builder();
    test_nh_agree(21);
    assert(test_nh_finds() == 6 && !test_nh_refs());
    /* A PC joins late: X4 has not asked, but the joiner will see seven parts. From here on none is found. */
    test_nh_station.parts = 7;
    noct_shapes_leave(NULL);
    assert(noct_shape_renewed == 4 && noct_shape_left == 1 && noct_next_index == 5 && !test_nh_finds());
    test_nh_builder();
    assert(!test_nh_finds());
    test_nh_agree(23);
    assert(test_nh_finds() == 7 && !test_nh_refs() && !noct_shape_held);
    /* One that is as in its copy keeps its octree. */
    noct_shapes_leave(NULL);
    assert(noct_shape_renewed == 4 && noct_shape_left == 1 && test_nh_finds() == 7);
    /* A late join while X4 works on a new one, and another part has come: that build is of the parts before. Nobody finds
     * it, and it is not taken for the one that is waited for. */
    test_nh_station.parts = 8;
    test_nh_ask();
    test_nh_step(24);
    test_nh_overtaken = 1;
    test_nh_builder();
    assert(noct_shape_renewed == 6 && noct_shape_left == 2 && noct_next_index == 7 && noct_stale == 1);
    assert(noct_find(key)->state == NOCT_R_REQUESTED && !test_nh_finds());
    test_nh_builder();
    assert(noct_find(key)->state == NOCT_R_BUILT && !test_nh_finds());
    test_nh_agree(25);
    assert(test_nh_finds() == 9 && !test_nh_refs());
    /* The station leaves the physics while its new one is worked out: the old one is let go. */
    test_nh_station.parts = 10;
    test_nh_ask();
    test_nh_step(26);
    assert(noct_shape_held == 1 && test_nh_refs() == 1);
    test_nd_busy_count = 0;
    noct_invalidate_with(test_nd_invalidate, 4, &test_nh_station);
    test_nh_there = NULL;
    assert(!noct_shape_held && !test_nh_refs() && !noct_shape_count && !noct_find(key) && !test_nh_finds());
    assert(!noct_shape_without && !noct_failures);
    noct_join_get_test = NULL;
    noct_join_request_test = NULL;
    test_nh_end();
}
#ifndef X4MP_RUST_NAV_OCTREE
/* X4's two request sets, and its pop with them (NOCT_POP): trees whose first node X4 keeps, not balanced here. */
typedef struct {
    void *parent, *left, *right;
    uint64_t flags, key;
    int is_there;
} test_nq_node;
static test_nq_node test_nq_nodes[2][8];
static __attribute__((aligned(16))) unsigned char test_nq_cache[0x3a0];
/* The set's tree anew, of the nodes that are there; its first node stays as it is. */
static void test_nq_link(unsigned flag) {
    unsigned char *set = noct_requests(test_nq_cache, flag);
    uint64_t count = 0;
    memset(set + X4_OFF_X4_TREE_NODE_LEFT, 0, 8);
    for (unsigned i = 0; i < 8; i++) {
        test_nq_node *own = &test_nq_nodes[flag][i];
        if (!own->is_there) {
            continue;
        }
        void *at = set, **to = (void **)(void *)(set + X4_OFF_X4_TREE_NODE_LEFT);
        while (*to) {
            test_nq_node *next = at = *to;
            to = own->key < next->key ? &next->left : &next->right;
        }
        own->parent = at;
        own->left = own->right = NULL;
        *to = own;
        ++count;
    }
    memcpy(set + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8);
}
static test_nq_node *test_nq_first(unsigned flag) {
    test_nq_node *first = NULL;
    memcpy(&first, noct_requests(test_nq_cache, flag) + X4_OFF_X4_POOLED_TREE_FIRST, 8);
    return first;
}
static void test_nq_set_first(unsigned flag, const void *first) {
    memcpy(noct_requests(test_nq_cache, flag) + X4_OFF_X4_POOLED_TREE_FIRST, &first, 8);
}
/* X4's sets have these requests; each has a record and the next number. */
static void test_nq_ask(const uint64_t *keys, unsigned count) {
    for (unsigned i = 0; i < count; i++) {
        const unsigned flag = keys[i] & 1u;
        test_nq_node *own = test_nq_nodes[flag];
        while (own->is_there) {
            ++own;
        }
        *own = (test_nq_node){.key = keys[i] >> 1, .is_there = 1};
        test_nq_link(flag);
        const void *first = noct_requests(test_nq_cache, flag);
        const test_nq_node *at = NULL;
        for (memcpy(&at, (const unsigned char *)first + X4_OFF_X4_TREE_NODE_LEFT, 8); at; at = at->left) {
            first = at;
        }
        test_nq_set_first(flag, first);
        test_nl_record_of(keys[i], NOCT_R_REQUESTED);
        noct_find(keys[i])->gen = ++noct_gen; /* as noct_note_request: an earlier number of this key is done */
        *noct_entry(noct_next_index++) = (noct_order_entry){.key = keys[i], .gen = noct_gen};
    }
}
static uint64_t test_nq_pop(void *cache, uint8_t *flag) {
    assert(cache == test_nq_cache);
    uint64_t counts[2];
    for (unsigned i = 0; i < 2; i++) {
        memcpy(&counts[i], noct_requests(test_nq_cache, i) + X4_OFF_X4_POOLED_TREE_COUNT, 8);
    }
    if (!counts[0] && !counts[1]) {
        return 0;
    }
    *flag = !counts[0];
    test_nq_node *own = test_nq_first(*flag);
    void *next = own->right;
    if (next) {
        while (((test_nq_node *)next)->left) {
            next = ((test_nq_node *)next)->left;
        }
    } else { /* the set itself stands behind the last one */
        for (void *child = own; next = ((test_nq_node *)child)->parent, ((test_nq_node *)next)->left != child;) {
            child = next;
        }
    }
    test_nq_set_first(*flag, next);
    own->is_there = 0;
    test_nq_link(*flag);
    return own->key;
}
/* The builder thread takes and builds one: its request key, or 0. */
static uint64_t test_nq_turn(void) {
    uint8_t flag = 0;
    const uint64_t id = noct_pop_with(test_nq_pop, test_nq_cache, &flag), key = id * 2 + flag;
    if (id) {
        EnterCriticalSection(&noct_lock);
        noct_find(key)->state = NOCT_R_BUILT;
        LeaveCriticalSection(&noct_lock);
    }
    return id ? key : 0;
}
/* X4 takes the flag 0 requests first, the smallest number first. What a waiting sector lacks goes before them, and so does the
 * number this PC's report stands on when half of what a report can tell lies behind it; before both, when more does. */
static void test_nav_octree_turns(void) {
    enum { a0 = 0x20, a1 = 0x21, b0 = 0x40, b1 = 0x41, c0 = 0x60, c1 = 0x61, gone = 0x90 };
    static const uint64_t all[] = {a1, b0, b1, c0, c1, a0}, waits[] = {gone, c1, b0, a1};
    test_nh_begin(NOCT_AGREED);
    InitializeCriticalSection((CRITICAL_SECTION *)(test_nq_cache + X4_OFF_NAV_OCTREE_CACHE_REQUESTS_LOCK));
    memset(test_nq_nodes, 0, sizeof(test_nq_nodes));
    test_nq_link(0);
    test_nq_link(1);
    for (unsigned flag = 0; flag < 2; flag++) {
        test_nq_set_first(flag, noct_requests(test_nq_cache, flag));
    }
    assert(!test_nq_turn());
    test_nq_ask(all, 6);
    assert(test_nq_turn() == a0 && !noct_first_taken && !noct_oldest_taken); /* nobody waits: as X4 does */
    test_nl_record_of(gone, NOCT_R_REQUESTED);
    noct_told_first(waits, 4); /* the one X4 has no request for is passed over */
    assert(test_nq_turn() == c1 && test_nq_turn() == b0 && test_nq_turn() == a1 && noct_first_taken == 3);
    assert(test_nq_turn() == c0 && test_nq_turn() == b1 && !test_nq_turn() && noct_first_taken == 3);
    /* X4's own order goes on behind each of these: the first, one in the middle, the last. */
    test_nl_erase(gone);
    for (unsigned i = 0; i < 6; i++) {
        test_nl_erase(all[i]);
    }
    static const uint64_t five[] = {0x20, 0x40, 0x60, 0x80, 0xa0}, some[] = {0x20, 0x60, 0xa0};
    test_nq_ask(five, 5);
    noct_told_first(some, 3);
    assert(test_nq_turn() == 0x20 && test_nq_turn() == 0x60 && test_nq_turn() == 0xa0 && noct_first_taken == 6);
    assert(test_nq_turn() == 0x40 && test_nq_turn() == 0x80 && !test_nq_turn() &&
           test_nq_first(0) == (void *)noct_requests(test_nq_cache, 0));
    for (unsigned i = 0; i < 5; i++) {
        test_nl_erase(five[i]);
    }
    /* A report stands on the oldest one, of flag 1: the numbers behind it are built, and the thread takes X4's next one until
     * they are half of what a report tells. A waiting sector goes first until they are more than all of it. */
    static const uint64_t old[] = {c1, b1, a0, 0x80, b0};
    noct_told_first(waits, 0);
    test_nq_ask(old, 5);
    const uint64_t oldest = noct_next_index - 5;
    noct_next_index = oldest + NOCT_REPORT_BITS / 2; /* numbers without a record are done */
    assert(noct_report_at() == oldest && test_nq_turn() == a0 && !noct_oldest_taken);
    noct_next_index = oldest + NOCT_REPORT_BITS + 1;
    noct_told_first(old + 3, 1);
    assert(!noct_is_short(oldest) && test_nq_turn() == 0x80 && noct_first_taken == 7 && !noct_oldest_taken);
    noct_told_first(old + 4, 1);
    ++noct_next_index;
    assert(noct_is_short(oldest) && test_nq_turn() == c1 && noct_oldest_taken == 1);
    assert(noct_report_at() == oldest + 1 && !noct_is_short(oldest + 1));
    noct_told_first(waits, 0);
    assert(test_nq_turn() == b1 && noct_oldest_taken == 2 && noct_report_at() == oldest + 4);
    /* The players are in different sectors, each PC for itself: as X4 does. */
    noct_apart = 1;
    noct_told_first(old + 4, 1);
    assert(test_nq_turn() == b0 && !test_nq_turn() && noct_first_taken == 7);
    noct_apart = 0;
    uint64_t numbers[13];
    noct_told_numbers(numbers);
    assert(numbers[8] == 7 && numbers[9] == 2 && !numbers[10]);
    for (unsigned i = 0; i < 5; i++) {
        test_nl_erase(old[i]);
    }
    DeleteCriticalSection((CRITICAL_SECTION *)(test_nq_cache + X4_OFF_NAV_OCTREE_CACHE_REQUESTS_LOCK));
    test_nh_end();
}
static void test_nh_take(void *cache, void *map, uint64_t id) {
    (void)cache;
    (void)map;
    assert(id == 0x711);
    test_nh_there = NULL;
}
/* The station changes while one PC works its sector out: that PC renews its octree alone, without a number, and finds the old
 * one until X4 has the new one. */
static void test_nav_octree_alone(void) {
    static unsigned char cache[0x400];
    const uint64_t key = 0x711 * 2;
    noct_told own;
    test_nh_begin(NOCT_AGREED);
    noct_enumerated = 1;
    noct_join_get_test = test_nh_get;
    noct_join_request_test = test_nh_request;
    noct_own_take_test = test_nh_take;
    noct_alone_test = test_no_is_alone;
    test_no_alone = 0;
    test_nh_there = NULL;
    test_nh_made = test_nh_requests = 0;
    test_nh_ask();
    test_nh_step(10);
    test_nh_builder();
    test_nh_agree(11);
    assert(test_nh_finds() == 3 && noct_next_index == 1 && noct_requested == 1);
    test_no_alone = 1;
    for (unsigned parts = 4; parts < 6; parts++) { /* first everybody's, then this PC's own gives way */
        test_nh_station.parts = parts;
        test_nh_ask();
        assert(test_nh_requests == parts - 3);
        test_nh_step(10 * parts);
        assert(test_nh_requests == parts - 2 && noct_shape_alone == parts - 3 && !noct_shape_asks);
        assert(noct_is_own(noct_find(key)) && test_nh_finds() == parts - 1);
        test_no_alone = 1 | NOCT_FLIES; /* in flight all find the one all had, and nobody one of its own */
        assert(test_nh_finds() == (parts == 4 ? 3u : 0u) && noct_own_unseen == (parts - 4) * 2);
        test_no_alone = 1;
        assert(noct_told_about(key, &own) == 2 && noct_told_stands(0x711, 0, &own) == 0);
        test_nh_ask(); /* one more look when it is built */
        test_nh_step(10 * parts + 1);
        assert(noct_shape_asks == 1 && test_nh_requests == parts - 2);
        test_no_alone = 0; /* as if the sector opened now: nobody else has the old one any more */
        assert(!test_nh_finds());
        test_no_alone = 1;
        test_nh_builder();
        assert(test_nh_finds() == parts && noct_hidden_count == 1 && !test_nh_refs());
        test_no_alone = 1 | NOCT_FLIES;
        assert(!test_nh_finds() && noct_own_unseen == (parts - 4) * 2 + 1 && !test_nh_refs());
        test_no_alone = 1;
        assert(noct_told_about(key, &own) == 1 && own.content == noct_find(key)->content);
        test_nh_step(10 * parts + 2);
        assert(!noct_shape_asks && noct_shape_alone == parts - 3);
    }
    assert(noct_next_index == 1 && noct_requested == 1 && !noct_shape_renewed && !noct_shape_changed && !noct_shape_same);
    test_no_alone = 3; /* another PC's sector: that one tells it */
    test_nh_station.parts = 6;
    test_nh_ask();
    test_nh_step(70);
    assert(test_nh_requests == 3 && noct_shape_alone == 2 && test_nh_finds() == 5);
    /* The sector is everybody's again, and all ask for it. */
    test_no_alone = 0;
    noct_told_ask_with(cache, 0x711, 0);
    assert(!test_nh_there && !noct_shape_count);
    test_nh_step(80);
    test_nh_builder();
    test_nh_agree(81);
    assert(test_nh_finds() == 6 && noct_next_index == 2 && !noct_hidden_count);
    /* Another PC works it out, and here something of it comes and goes outside the physics: its octree and the number of that
     * stay, nobody asks anew when the sector is everybody's again and its parts are the same. */
    test_no_alone = 3;
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_TAIL, &test_nh_station);
    test_nh_step(82);
    assert(test_nh_finds() == 6 && noct_shape_asks == 1 && noct_find(key) && noct_find(key)->index == 2);
    test_no_alone = 0;
    test_nh_step(83);
    assert(test_nh_finds() == 6 && !noct_shape_asks && noct_next_index == 2 && !noct_shape_renewed);
    /* It changes a moment after its sector was opened: it is not in the physics on every PC yet, and all wait. */
    test_no_alone = 2;
    test_nh_station.parts = 7;
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_TAIL, &test_nh_station);
    test_nh_step(84);
    assert(test_nh_finds() == 6 && noct_shape_asks == 1 && noct_next_index == 2 && !noct_shape_renewed);
    test_no_alone = 0;
    test_nh_step(85);
    assert(test_nh_finds() == 6 && !noct_shape_asks && noct_next_index == 3 && noct_shape_renewed == 1);
    test_nh_builder();
    test_nh_agree(86);
    assert(test_nh_finds() == 7 && !test_nh_refs() && !noct_hidden_count && noct_shape_alone == 2);
    /* A new one all have asked for is on its way, somebody joins late, so nobody finds the old one, and then the sector gets
     * an owner: that PC finds what is there, the new one as soon as it is built, and renews it alone when a part comes. */
    test_nh_station.parts = 8;
    test_nh_ask();
    test_nh_step(90);
    const noct_shape *s = noct_shape_find(key);
    assert(noct_shape_held == 1 && s && s->old && test_nh_finds() == 7);
    noct_shapes_leave(NULL);
    assert(s->gone && !test_nh_finds());
    test_no_alone = 1;
    assert(test_nh_finds() == 7);
    test_nh_builder();
    assert(test_nh_finds() == 8);
    noct_entry(noct_next_index - 1)->agreed = 1;
    test_nh_step(91);
    test_nh_station.parts = 9;
    test_nh_ask();
    test_nh_step(92);
    s = noct_shape_find(key);
    assert(noct_shape_alone == 3 && s && !s->old && !noct_shape_held && test_nh_finds() == 8);
    test_nh_builder();
    assert(test_nh_finds() == 9 && !test_nh_refs());
    /* A net: an owner who renews while an old one is held for all lets that one go. At a late join, the only time all are
     * looked at whether one is to come or not, no sector has an owner. */
    test_no_alone = 0;
    noct_told_ask_with(cache, 0x711, 0);
    test_nh_step(93);
    test_nh_builder();
    test_nh_agree(94);
    test_nh_station.parts = 10;
    test_nh_ask();
    test_nh_step(95);
    assert(noct_shape_held == 1 && test_nh_finds() == 9);
    test_no_alone = 1;
    test_nh_station.parts = 11;
    noct_shapes_leave(NULL);
    assert(noct_shape_alone == 4 && !noct_shape_held && test_nh_finds() == 9);
    test_nh_builder();
    assert(test_nh_finds() == 11 && !test_nh_refs());
    /* The sector flies, the others have one all agreed on, and this PC alone builds it still: it finds it as soon as it is
     * there, and a look before that is counted. */
    assert(!noct_told_stands(0x711, 0, &own));
    test_no_alone = 3 | NOCT_FLIES;
    const uint64_t unseen = noct_own_unseen;
    assert(!noct_told_has_with(cache, &own, 1) && !noct_own_lacked);
    test_nh_step(96);
    assert(!test_nh_finds() && noct_own_lacked == 1);
    test_nh_builder();
    assert(test_nh_finds() == 11 && noct_own_lacked == 1 && noct_own_unseen == unseen && !test_nh_refs());
    test_nh_step(97);
    assert(test_nh_finds() == 11 && !noct_hidden_count);
    /* The sector was opened a moment ago, and all look at its stations: where nothing is new nobody asks for a number. What is
     * new and X4 never asked for here gets one, as on the PCs where it did. */
    test_no_alone = 0;
    const uint64_t numbers = noct_next_index, renewed = noct_shape_renewed;
    assert(noct_told_look(0x711, 0) == 1 && !noct_told_look(0x711, 1) && !noct_told_look(0, 0) && noct_shape_asks == 1);
    test_nh_step(98);
    assert(!noct_shape_asks && noct_next_index == numbers && noct_shape_renewed == renewed);
    test_nh_station.parts = 12;
    test_nh_step(99);
    assert(!noct_shape_asks && noct_next_index == numbers);
    assert(noct_told_look(0x711, 0) == 1 && noct_told_look(0x711, 0) == 1 && noct_shape_asks == 1);
    test_nh_step(100);
    assert(!noct_shape_asks && noct_next_index == numbers + 1 && noct_shape_renewed == renewed + 1);
    assert(test_nh_finds() == 11);
    test_nh_builder();
    test_nh_agree(101);
    assert(test_nh_finds() == 12 && !test_nh_refs() && !noct_hidden_count);
    /* The sector got an owner, was handed over and is looked at: this PC, its owner's, has said what it has of the station. What
     * comes there now is looked at by all together, a moment behind the opening, whether X4 asks again or throws away. */
    const uint64_t alone = noct_shape_alone;
    test_nh_station.parts = 13;
    test_no_alone = 1 | NOCT_RESTS;
    test_nh_ask();
    test_nh_step(102);
    noct_invalidate_with(test_nd_invalidate, NOCT_SITE_TAIL, &test_nh_station);
    test_nh_step(103);
    test_no_alone |= NOCT_FLIES;
    test_nh_step(104);
    assert(noct_shape_asks == 1 && noct_shape_alone == alone && noct_shape_rested == 1 && test_nh_finds() == 12);
    test_no_alone = 2;
    test_nh_step(105);
    assert(noct_shape_asks == 1 && noct_told_stands(0x711, 0, &own) == 1 && noct_next_index == numbers + 1);
    test_no_alone = 0;
    test_nh_step(106);
    assert(!noct_shape_asks && noct_next_index == numbers + 2 && noct_shape_renewed == renewed + 2);
    test_nh_builder();
    test_nh_agree(107);
    assert(test_nh_finds() == 13 && !test_nh_refs() && !noct_hidden_count && noct_shape_alone == alone);
    /* All look, and each look gives one number on every PC: on this one nothing is new, so it is done at once, nothing is asked
     * of X4, and what is found stays. Then this PC alone finds other parts: one number again, and the old one until all have
     * the new one. And one of which it has no copy to look at. */
    uint64_t at = noct_next_index, evens[13];
    const uint64_t were = noct_shape_renewed, asked = noct_requested, out = noct_published;
    assert(noct_told_look(0x711, 2) == 1 && noct_told_look(0x711, 2) == 1);
    test_nh_step(108);
    assert(noct_next_index == at + 1 && noct_index_done(at) && noct_shape_renewed == were && noct_requested == asked);
    assert(!noct_stays_count && !noct_shape_asks && test_nh_finds() == 13 && noct_report_at() == at + 1);
    noct_entry(at)->agreed = 1;
    test_nh_step(109);
    assert(noct_entry(at)->shown && noct_published == out && test_nh_finds() == 13 && !noct_hidden_count);
    test_nh_station.parts = 14;
    assert(noct_told_look(0x711, 2) == 1);
    test_nh_step(110);
    assert(noct_next_index == at + 2 && !noct_index_done(at + 1) && noct_shape_renewed == were + 1 && test_nh_finds() == 13);
    test_nh_builder();
    test_nh_agree(111);
    assert(test_nh_finds() == 14 && !test_nh_refs() && !noct_hidden_count && noct_entry(at + 1)->shown);
    assert(!noct_told_look(0x711, 3));
    test_nh_step(112);
    assert(noct_next_index == at + 3 && noct_index_done(at + 2));
    noct_told_numbers(evens);
    assert(evens[11] == 3 && evens[12] == 2);
    /* Its number does not show yet as all look again, so that look waits; then the sector gets an owner, this PC or another
     * one: no number on either, not then and not when the octree shows. */
    test_nh_station.parts = 15;
    assert(noct_told_look(0x711, 2) == 1);
    test_nh_step(113);
    assert(noct_next_index == at + 4 && !noct_index_done(at + 3));
    for (int whose = 1; whose <= 3; whose += 2) {
        test_no_alone = 0;
        assert(noct_told_look(0x711, 2) == 1);
        test_nh_step(113 + (uint64_t)whose);
        assert(noct_shape_find(key)->all_look && noct_next_index == at + 4);
        test_no_alone = whose;
        test_nh_step(114 + (uint64_t)whose);
        assert(!noct_shape_find(key)->all_look && noct_next_index == at + 4);
    }
    test_no_alone = 0;
    test_nh_builder();
    noct_entry(at + 3)->agreed = 1;
    test_nh_step(118);
    test_nh_step(119);
    assert(test_nh_finds() == 15 && noct_next_index == at + 4 && !noct_shape_asks && !test_nh_refs() && !noct_hidden_count);
    noct_join_get_test = NULL;
    noct_join_request_test = NULL;
    noct_own_take_test = NULL;
    noct_alone_test = NULL;
    test_nh_end();
}
#endif
static void test_nav_octree_snapshot(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_phase = boot_phase;
    DWORD saved_ui = ui_thread, saved_main = main_thread;
    stats.active = 1;
    boot_phase = 3;
    ui_thread = main_thread = GetCurrentThreadId();
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    if (!noct_snap_scratch) {
        noct_snap_scratch = VirtualAlloc(NULL, (size_t)NOCT_SNAP_PARTS * NOCT_SNAP_ENTRY,
                                         MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    if (!noct_snap_event) {
        noct_snap_event = CreateEventW(NULL, TRUE, FALSE, NULL);
    }
    assert(noct_snap_scratch && noct_snap_event);
    noct_view_override = test_ns_view;
    memset(test_ns_view, 0, sizeof(test_ns_view));
    noct_mode = NOCT_OBSERVE;
    noct_snapshot = 1;
    noct_installed = 1;
    noct_stage = "armed";
    noct_slot1_original = test_ns_slot1;
    noct_lookup_original = test_ns_lookup;
    noct_append_original = test_ns_append;
    test_ns_init(&test_ns_a, 0x701, 10, 3);
    test_ns_init(&test_ns_b, 0x702, 20, 2);
    test_ns_init(&test_ns_c, 0x703, 30, 1);
    /* Tick 22: a request marks (A, 0); its build starts on the builder thread before the join and waits. */
    stats.issued = 22;
    noct_request_with(test_ns_request, NULL, 0x701, 0);
    assert(noct_snap_count == 1 && noct_snap_fresh_count == 1 &&
           noct_snap_find(0x701 * 2)->state == NOCT_S_PENDING);
    LONG view = 1;
    memcpy(test_ns_view + 0x314, &view, 4);
    test_ns_make(&test_ns_waiting, &test_ns_a, 0);
    test_ns_waiting_done = 0;
    HANDLE builder = CreateThread(NULL, 0, test_ns_builder_thread, NULL, 0, NULL);
    assert(builder);
    { /* by the clock: a loaded PC may not run the builder within 80 ms */
        const ULONGLONG until = GetTickCount64() + 60000;
        while (!(noct_snap_waits >= 1 && InterlockedCompareExchange(&noct_builder_view, 0, 0) == 1) &&
               GetTickCount64() < until) {
            Sleep(1);
        }
    }
    Sleep(20);
    assert(!test_ns_waiting_done && noct_snap_waits >= 1 &&
           InterlockedCompareExchange(&noct_builder_view, 0, 0) == 1);
    /* The join collects A at tick 22's state, with the builder thread's view; the main
     * thread's view comes back after. */
    view = 0;
    memcpy(test_ns_view + 0x314, &view, 4);
    test_ns_a.live = 11;
    /* The thread drew its last picture long ago: the collection works at the step's time, and its clock stays its own. */
    const double saved_game = stats.game, last_picture = 40.0;
    double clock = 0;
    stats.game = 95.5;
    memcpy(test_ns_view + X4_OFF_THREAD_STATE_GAME_TIME, &last_picture, 8);
    assert(noct_join_with(NULL, NULL, 22, 1000) && noct_snap_captured == 1 && test_ns_seen_view == 1 &&
           noct_main_view == 0);
    memcpy(&clock, test_ns_view + X4_OFF_THREAD_STATE_GAME_TIME, 8);
    assert(test_ns_seen_time == 95.5 && clock == last_picture);
    stats.game = saved_game;
    memcpy(&view, test_ns_view + 0x314, 4);
    assert(view == 0 && test_ns_a.refs == 1 && !test_ns_destroys);
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    assert(test_ns_waiting_done == 2 && test_ns_count(&test_ns_waiting) == 3 &&
           test_ns_waiting.b[0x20] == 11 && noct_snap_used == 1);
    /* Later builds of A use the same snapshot, whatever A's live state is by then. */
    test_ns_a.live = 99;
    test_ns_a.parts = 7;
    LONG calls = test_ns_slot1_calls;
    test_ns_builder again;
    test_ns_make(&again, &test_ns_a, 0);
    noct_slot1_with(test_ns_slot1, test_ns_append, again.b);
    assert(noct_tls_snapshot == 1 && test_ns_slot1_calls == calls && test_ns_count(&again) == 3 &&
           !memcmp(again.b + 0x20, test_ns_waiting.b + 0x20, 0x30));
    unsigned char *p1 = NULL, *p2 = NULL;
    memcpy(&p1, again.b + 0x188, 8);
    memcpy(&p2, test_ns_waiting.b + 0x188, 8);
    for (unsigned k = 0; k < 3; k++) {
        assert(!memcmp(p1 + k * NOCT_SNAP_ENTRY, p2 + k * NOCT_SNAP_ENTRY, 8) &&
               !memcmp(p1 + k * NOCT_SNAP_ENTRY + 0x10, p2 + k * NOCT_SNAP_ENTRY + 0x10, 0x40));
    }
    /* A builder whose vector has room gets the parts written in place (as slot 1 does). */
    test_ns_builder roomy;
    test_ns_make(&roomy, &test_ns_a, 0);
    unsigned char *room = malloc(8 * NOCT_SNAP_ENTRY), *room_cap = room + 8 * NOCT_SNAP_ENTRY;
    assert(room);
    memcpy(roomy.b + 0x188, &room, 8);
    memcpy(roomy.b + 0x190, &room, 8);
    memcpy(roomy.b + 0x198, &room_cap, 8);
    noct_slot1_with(test_ns_slot1, test_ns_append, roomy.b);
    assert(test_ns_count(&roomy) == 3 && !memcmp(room, p2, 8));
    /* Not asked for since arming (B), or the other flag of A: live. */
    test_ns_builder live;
    test_ns_make(&live, &test_ns_b, 0);
    noct_slot1_with(test_ns_slot1, test_ns_append, live.b);
    assert(!noct_tls_snapshot && noct_snap_live == 1 && test_ns_count(&live) == 2 && live.b[0x20] == 20);
    char line[320];
    assert(noct_live_text(live.b, line, sizeof(line)) && strstr(line, " NAV_OCTREE_LIVE tick=") &&
           strstr(line, " n=1 id=702 flag=0 main=1 macro=") && !noct_live_text(live.b, line, 40));
    /* An invalidation drops A's snapshot; the next request takes a new one at its join. */
    test_ns_object *ao = &test_ns_a;
    noct_invalidate_with((void (*)(void *))(void *)test_ns_destroy, 4, ao);
    assert(noct_snap_dropped == 1 && !noct_snap_find(0x701 * 2));
    stats.issued = 40;
    assert(WaitForSingleObject(noct_snap_event, 0) == WAIT_OBJECT_0); /* as the last join left it */
    noct_request_with(test_ns_request, NULL, 0x701, 0);
    assert(WaitForSingleObject(noct_snap_event, 0) == WAIT_TIMEOUT); /* the builder thread sleeps until the join */
    assert(noct_join_with(NULL, NULL, 40, 1000) && noct_snap_captured == 2);
    assert(WaitForSingleObject(noct_snap_event, 0) == WAIT_OBJECT_0);
    test_ns_builder fresh;
    test_ns_make(&fresh, &test_ns_a, 0);
    noct_slot1_with(test_ns_slot1, test_ns_append, fresh.b);
    assert(noct_tls_snapshot && test_ns_count(&fresh) == 7 && fresh.b[0x20] == 99);
    /* An object gone by its join: no snapshot, its build runs live. */
    test_ns_c.alive = 3;
    noct_request_with(test_ns_request, NULL, 0x703, 1);
    assert(noct_join_with(NULL, NULL, 41, 1000) && noct_snap_gone == 1);
    assert(noct_snap_find(0x703 * 2 + 1)->state == NOCT_S_GONE);
    test_ns_builder gone;
    test_ns_make(&gone, &test_ns_c, 1);
    noct_slot1_with(test_ns_slot1, test_ns_append, gone.b);
    assert(!noct_tls_snapshot && noct_snap_live == 2);
    /* On the main thread a pending snapshot is never waited for; stop releases a waiting builder (live). */
    test_ns_c.alive = 2;
    noct_request_with(test_ns_request, NULL, 0x702, 1);
    test_ns_builder mainb;
    test_ns_make(&mainb, &test_ns_b, 1);
    noct_slot1_with(test_ns_slot1, test_ns_append, mainb.b);
    assert(noct_snap_live == 3);
    test_ns_make(&test_ns_waiting, &test_ns_b, 1);
    test_ns_waiting_done = 0;
    view = 1;
    memcpy(test_ns_view + 0x314, &view, 4);
    builder = CreateThread(NULL, 0, test_ns_builder_thread, NULL, 0, NULL);
    assert(builder);
    Sleep(60);
    assert(!test_ns_waiting_done);
    noct_installed = 0;
    noct_open_builds();
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    assert(test_ns_waiting_done == 1 && noct_snap_live == 4);
    noct_installed = 1;
    char status[1536];
    assert(noct_status(status, sizeof(status)) && strstr(status, " snapshot=1 snaps=") &&
           strstr(status, " snap_captured=2 snap_gone=1 snap_used=") &&
           strstr(status, " builder_view=1 main_view=0 "));
    /* A full row carries snapshot=. */
    noct_ring[0] = (noct_row){.tick = 41, .id = 0x701, .us = 5, .snapshot = 1};
    noct_rows = 1;
    char row[256];
    assert(noct_row_text(0, row, sizeof(row)) && strstr(row, " snapshot=1"));
    /* A request queued while a deadline tick-0 drain waits is captured by the drain instead of deadlocking. */
    memset(test_nd_cache, 0, sizeof(test_nd_cache));
    noct_mode = NOCT_DEADLINE;
    noct_drained = 0;
    noct_busy = 1;
    test_ns_free(&test_ns_waiting);
    test_ns_make(&test_ns_waiting, &test_ns_b, 0);
    test_ns_waiting_done = 0;
    builder = CreateThread(NULL, 0, test_ns_drain_builder, NULL, 0, NULL);
    assert(builder);
    assert(noct_join_with(test_nd_cache, test_nd_build, 42, 2000) && noct_drained == 1 && !noct_failures);
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    assert(test_ns_waiting_done == 2 && noct_snap_find(0x702 * 2)->state == NOCT_S_CAPTURED);
    test_ns_free(&test_ns_waiting);
    test_ns_free(&again);
    test_ns_free(&live);
    test_ns_free(&fresh);
    test_ns_free(&gone);
    test_ns_free(&mainb);
    free(room);
    test_nav_octree_model();
    test_nav_octree_unwanted();
    test_nav_octree_shapes();
    test_nav_octree_renewal();
#ifndef X4MP_RUST_NAV_OCTREE
    test_nav_octree_alone();
    test_nav_octree_turns();
#endif
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    LeaveCriticalSection(&noct_lock);
    noct_view_override = NULL;
    noct_mode = NOCT_OFF;
    noct_snapshot = 0;
    noct_installed = 0;
    noct_stage = "idle";
    noct_rows = 0;
    noct_slot1_original = NULL;
    noct_lookup_original = NULL;
    noct_append_original = NULL;
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    main_thread = saved_main;
    printf("nav octree input snapshot capture/wait/inject/live/invalidate/gone/view/stop tests PASS\n");
}
#include "x4/tests/test_nav_view.h"
static void test_nav_octree_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        assert(noct_site_state(i) == 0);
    }
    assert(noct_pins_ok());
    test_noct_view_ask();
    /* The thread loop: wait on the semaphore at this+0x50 (cache+0x58), pop and build with rcx=this-8 (the cache). */
    assert(!memcmp(X4P(0x1092210), "\x48\x8b\x4e\x50\xba\xff\xff\xff\xff", 9) &&
           !memcmp(X4P(0x109222f), "\x48\x8d\x4e\xf8", 4));
    assert(!memcmp(X4P(0x1092249), "\x48\x8d\x4e\xf8\x48\x8b\xd3", 7) &&
           !memcmp(X4P(0x1092255), "\x84\xc0\x74\x16", 4));
    assert(!memcmp(X4P(0x109226f), "\xb9\x01\x00\x00\x00\xff\x15", 7)); /* Sleep(1) and retry the same ID */
    /* The pop: the two counts; the request: sets +0x310/+0x350 under +0x2e0, then the semaphore +0x58. */
    assert(!memcmp(X4P(0x1092041), "\x48\x39\xaf\x38\x03\x00\x00", 7) &&
           !memcmp(X4P(0x10920d3), "\x48\x39\xb7\x78\x03\x00\x00", 7));
    assert(!memcmp(X4P(0x109288b), "\x48\x8d\x99\xe0\x02\x00\x00", 7) &&
           !memcmp(X4P(0x10928a4), "\x48\x8d\xbe\x50\x03\x00\x00", 7));
    assert(!memcmp(X4P(0x10928ad), "\x48\x8d\xbe\x10\x03\x00\x00", 7) &&
           !memcmp(X4P(0x10928fc), "\x48\x8b\x4e\x58", 4));
    /* Creation asks for both octrees of an object (flag 0, then 1) from the singleton. */
    assert(X4REL(0x75b2cdu, *(int32_t *)(X4P(0x75b2c9))) == NOCT_CACHE && X4P(0x75b2cd)[0] == 0xe8 &&
           X4REL(0x75b2d2u, *(int32_t *)(X4P(0x75b2ce))) == 0x1092870u);
    assert(!memcmp(X4P(0x75b2d6), "\x41\xb0\x01", 3) && X4P(0x75b2e5)[0] == 0xe9 &&
           X4REL(0x75b2eau, *(int32_t *)(X4P(0x75b2e6))) == 0x1092870u);
    /* The build: invalidated sets +0x260/+0x2a0 under +0x238 return 0 (retry); the result is dil. */
    assert(!memcmp(X4P(0x109305f), "\x49\x8d\xbf\x38\x02\x00\x00", 7) &&
           !memcmp(X4P(0x109306f), "\x49\x8d\x97\x60\x02\x00\x00", 7));
    assert(!memcmp(X4P(0x10930a5), "\x49\x8d\x97\xa0\x02\x00\x00", 7) &&
           !memcmp(X4P(0x10930f2), "\x40\x32\xff", 3) && !memcmp(X4P(0x10935a5), "\x40\x0f\xb6\xc7", 4));
    /* ObjectNavOctreeBuilder slot 2 asks GetAssetIntern(.., 0, 1) and sleeps 1 ms until the mesh is loaded. */
    assert(!memcmp(X4P(0x1096358), "\x41\xb9\x01\x00\x00\x00\x45\x33\xc0\x48\x8b\x0d", 12) &&
           X4REL(0x1096368u, *(int32_t *)(X4P(0x1096364))) == 0x391bd78u);
    assert(X4P(0x1096368)[0] == 0xe8 && X4REL(0x109636du, *(int32_t *)(X4P(0x1096369))) == 0x14bab90u &&
           !memcmp(X4P(0x1096343), "\xb9\x01\x00\x00\x00\xff\x15", 7));
    /* The octree the content digest reads: 0x50 bytes, origin +0x10, cell size +0x20, cells vector +0x28/+0x30/+0x38 of 12-byte
     * cells (count = bytes * 0x2aaaaaaaaaaaaaab >> 64 >> 1), depth +0x40. */
    assert(!memcmp(X4P(0x109420f), "\xb9\x50\x00\x00\x00", 5) &&
           !memcmp(X4P(0x109424c), "\x0f\x11\x40\x10", 4));
    assert(!memcmp(X4P(0x1094250), "\xf3\x0f\x11\x48\x20", 5) &&
           !memcmp(X4P(0x1094255), "\x48\x89\x58\x28\x48\x89\x58\x30\x48\x89\x58\x38", 12));
    assert(!memcmp(X4P(0x1094261), "\xc6\x40\x40\x00", 4) &&
           !memcmp(X4P(0x10942b6), "\x48\x8b\x4f\x38\x48\x2b\x4f\x28", 8));
    assert(!memcmp(X4P(0x109426f), "\x48\xbd\xab\xaa\xaa\xaa\xaa\xaa\xaa\x2a", 10) &&
           !memcmp(X4P(0x10942c4), "\x48\xd1\xfa", 3));
    /* The busy-set swap is the cache's slot 1. */
    assert(*(uint64_t *)(X4P(0x2c68fe8)) == 0x140000000ull + x4_rva(0x10922a0u));
    X4P(0x1092250 + 5)[0] ^= 1;
    assert(!noct_pins_ok());
    X4P(0x1092250 + 5)[0] ^= 1;
    assert(noct_pins_ok());
    /* 'deadline': its sites and blocks; the lookup takes a reference (+0 of the octree) and asks for a build on a miss
     * only when its fifth argument is set ([rdi+8] the object ID, r15b the flag); the octree builder's result is published
     * as is (ID maps: node +0x28; root maps: the slot); the invalidation reads the object ID at +8; builds hold +0x30. */
    int saved_mode = noct_mode;
    noct_mode = NOCT_DEADLINE;
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        assert(noct_site_state(i) == 0);
    }
    assert(noct_pins_ok());
    /* Lookup/invalidation rows name their call site by its return address. */
    for (unsigned i = 0; i < 4; i++) {
        assert(noct_look_returns[i] == noct_sites[12 + i].rva + 5 && noct_sites[12 + i].kind == NOCT_K_GET);
    }
    assert(noct_look_returns[4] == 0x7450d3u + 5 && noct_look_returns[5] == 0x745255u + 5 &&
           noct_look_returns[6] == 0x753510u + 5 && noct_look_returns[7] == 0x784691u + 5);
    assert(noct_site_of(X4P(0x53fcff), 0) == 2 && noct_site_of(X4P(0x753515), 1) == 6 &&
           noct_site_of(X4P(0x75b2f7), 1) == 8 && noct_site_of(X4P(1), 0) == 9);
    assert(!memcmp(X4P(0x1092450), "\x80\x7c\x24\x60\x00", 5) &&
           !memcmp(X4P(0x1092457), "\x45\x0f\xb6\xc7\x48\x8b\x57\x08", 8));
    assert(!memcmp(X4P(0x109238f), "\xb8\x01\x00\x00\x00\xf0\x0f\xc1\x01", 9));
    assert(!memcmp(X4P(0x1093304), "\x48\x8d\x4d\x80", 4) && !memcmp(X4P(0x109330d), "\x4c\x8b\xe0", 3));
    assert(!memcmp(X4P(0x10933cb), "\x4c\x89\x60\x28", 4) && !memcmp(X4P(0x109341b), "\x4c\x89\x20", 3));
    assert(!memcmp(X4P(0x75b146), "\x48\x8b\x71\x08", 4) && !memcmp(X4P(0x1093045), "\x48\x8d\x59\x30", 4));
    /* A root-keyed object whose octree exists builds nothing: 0x1093e60's result (a held reference) is tested and the build returns 1. */
    assert(!memcmp(X4P(0x10931c5), "\x41\xbc\x01\x00\x00\x00\x48\x83\x38\x00", 10) &&
           !memcmp(X4P(0x10931fc), "\x84\xd2\x0f\x85", 4));
    noct_mode = NOCT_AGREED;
    assert(noct_pins_ok());
    noct_mode = NOCT_DEADLINE;
    /* Input snapshot: slot 1 of ObjectNavOctreeBuilder (vtable entry 0x2c68f70) reads the builder at +0x10, +0x40 and +0x180 and
     * writes +0x20..+0x4f and the 0x50-byte parts vector at +0x188 (grown by 0x85b760 with &part and &transform); 0x86fc70 takes an
     * object by ID with a reference (count +0x40, state +0x44 == 2 alive); banks follow the thread's TLS +0x314. */
    assert(*(uint64_t *)(X4P(NOCT_SLOT1_ENTRY)) == 0x140000000ull + x4_rva(NOCT_SLOT1));
    assert(!memcmp(X4P(0x109587a), "\x4c\x8b\xe9", 3) && !memcmp(X4P(0x1095926), "\x49\x8b\x4d\x10", 4) &&
           !memcmp(X4P(0x10959f1), "\x49\x8d\x5d\x20", 4));
    assert(!memcmp(X4P(0x1095c37), "\x41\x80\xbd\x80\x01\x00\x00\x00", 8) &&
           !memcmp(X4P(0x1095bb4), "\x49\x8d\x8d\x88\x01\x00\x00", 7));
    assert(!memcmp(X4P(0x1095bf1), "\x48\x83\x41\x08\x50", 5) &&
           !memcmp(X4P(0x1096035), "\x41\x0f\x11\x55\x20", 5) &&
           !memcmp(X4P(0x109605b), "\xf3\x41\x0f\x11\x55\x40", 6));
    assert(!memcmp(X4P(0x1095bf8), "\x4c\x8d\x4c\x24\x50\x4c\x8d\x85\xc8\x01\x00\x00\xe8", 13) &&
           X4REL(0x1095c09u, *(int32_t *)(X4P(0x1095c05))) == NOCT_APPEND);
    assert(!memcmp(X4P(0x10c9950), "\x48\x8b\x08\xba\x14\x03\x00\x00", 8) &&
           !memcmp(X4P(0x10c995e), "\x83\x3c\x0a\x00", 4));
    assert(!memcmp(X4P(0x86fcb8), "\x8b\x47\x44\x90", 4) &&
           !memcmp(X4P(0x86fcc6), "\xf0\x0f\xc1\x47\x40", 5) &&
           !memcmp(X4P(0x1093572), "\x48\x8d\x4b\x38", 4));
    noct_snapshot = 1;
    assert(noct_pins_ok());
    X4P(0x1095a00)[0] ^= 1;
    assert(!noct_pins_ok());
    X4P(0x1095a00)[0] ^= 1;
    assert(noct_pins_ok());
    noct_snapshot = 0;
    X4P(0x446a8b + 5)[0] ^= 1;
    assert(!noct_pins_ok());
    X4P(0x446a8b + 5)[0] ^= 1;
    X4P(0x784681)[0] ^= 1;
    assert(!noct_pins_ok());
    X4P(0x784681)[0] ^= 1;
    assert(noct_pins_ok());
    noct_mode = saved_mode;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("nav octree native pins, thread loop, request sets, creation requests and deferral verified\n");
}
