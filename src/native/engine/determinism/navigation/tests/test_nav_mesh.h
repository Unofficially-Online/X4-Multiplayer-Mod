/* native_gate_nav_mesh: interior nav helper builds wait for the gate's join in 'sync'
 * (determinism/navigation/nav_mesh.h). */
/* A cache with the five sizes the thread loop tests (four priority sets +0x248.., the rebuild list +0x328),
 * its run flag (+0x60) and a builder thread with the native loop's shape: wait on the semaphore (through the
 * module's wait, as the patched call at 0x10878d9 does), take the first ID, build it outside the lock, erase
 * it after, and take the next one without waiting while any is left. The fake builds Sleep while their ID is
 * busy, as X4's builds do; with the debounce on, a request marks its ID busy until the second frame update
 * after it, as X4's requests do. */
static __attribute__((aligned(16))) unsigned char test_nmesh_cache[0x400];
static volatile LONG test_nmesh_stop;
static struct {
    uint64_t id;
    unsigned kind;
} test_nmesh_queue[64];
static unsigned test_nmesh_head, test_nmesh_tail;
static CRITICAL_SECTION test_nmesh_queue_lock, test_nmesh_mark_lock;
static HANDLE test_nmesh_wake;
static volatile LONG test_nmesh_busy_id; /* this ID is in the busy sets */
static volatile LONG test_nmesh_debounce; /* requests mark their ID busy for two frame updates */
static volatile LONG
        test_nmesh_unpatched; /* the thread waits in X4's own call (before the patch, or not come round yet) */
static struct {
    uint64_t id;
    LONG left;
} test_nmesh_marks[64];
static unsigned test_nmesh_mark_count;
static volatile LONG test_nmesh_slow; /* a build that never ends while set */
static uint64_t test_nmesh_built[64];
static double test_nmesh_built_time[64];
static volatile LONG test_nmesh_built_count;
static __attribute__((
        aligned(16))) unsigned char test_nmesh_tls_block[0x400]; /* the builder thread's TLS block */
static unsigned char *test_nmesh_tls(void) {
    return test_nmesh_tls_block;
}
static void test_nmesh_counts(void) {
    uint64_t sets = 0, rebuilds = 0;
    for (unsigned i = test_nmesh_head; i != test_nmesh_tail; i++) {
        if (test_nmesh_queue[i % 64].kind) {
            ++rebuilds;
        } else {
            ++sets;
        }
    }
    memset(test_nmesh_cache + 0x248, 0, 0x100);
    memcpy(test_nmesh_cache + 0x248 + 0x40 * 1, &sets, 8);
    memcpy(test_nmesh_cache + 0x328, &rebuilds, 8);
}
static void test_nmesh_request(uint64_t id, unsigned kind) {
    if (InterlockedCompareExchange(&test_nmesh_debounce, 0, 0)) {
        EnterCriticalSection(&test_nmesh_mark_lock);
        assert(test_nmesh_mark_count < 64);
        test_nmesh_marks[test_nmesh_mark_count].id = id;
        test_nmesh_marks[test_nmesh_mark_count++].left = 2;
        LeaveCriticalSection(&test_nmesh_mark_lock);
    }
    EnterCriticalSection(&test_nmesh_queue_lock);
    test_nmesh_queue[test_nmesh_tail % 64].id = id;
    test_nmesh_queue[test_nmesh_tail++ % 64].kind = kind;
    test_nmesh_counts();
    LeaveCriticalSection(&test_nmesh_queue_lock);
    ReleaseSemaphore(test_nmesh_wake, 1, NULL);
}
/* The cache's frame update (once per UniverseFrameUpdate): every mark one update older. */
static void test_nmesh_frame_update(void) {
    EnterCriticalSection(&test_nmesh_mark_lock);
    for (unsigned i = 0; i < test_nmesh_mark_count; i++) {
        if (test_nmesh_marks[i].left > 0) {
            --test_nmesh_marks[i].left;
        }
    }
    LeaveCriticalSection(&test_nmesh_mark_lock);
}
/* 0x205: a client's own map lets the object go while its mesh is made, its created identity with it; or it ends and stays there (over: 1
 * before, 2 behind it). */
static volatile LONG test_nmesh_ends, test_nmesh_left, test_nmesh_over;
static void test_nmesh_record(uint64_t id) {
    double t;
    if (id == 0x205u) {
        InterlockedCompareExchange(&test_nmesh_over, 2, 1);
    }
    if (id == 0x205u && InterlockedCompareExchange(&test_nmesh_ends, 0, 0)) {
        InterlockedExchange(&test_nmesh_left, 1);
        world_portable_created = 0;
    }
    memcpy(&t, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
    LONG at = InterlockedIncrement(&test_nmesh_built_count) - 1;
    test_nmesh_built[at % 64] = id;
    test_nmesh_built_time[at % 64] = t;
}
/* The objects X4 has (nmesh_exists): every test ID but 0x9f0..0x9ff, the menu's torn-down scene. */
static int test_nmesh_exists(uint64_t id) {
    return (id & 0xff0u) != 0x9f0u && !(id == 0x205u && InterlockedCompareExchange(&test_nmesh_left, 0, 0));
}
/* The sectors one PC works out for all (nmesh_is_owned): what is in them has the IDs 0xb00..0xbff, but for one that lies in a sector
 * that opened since. */
static uint64_t test_nmesh_opened, test_nmesh_handed;
static int test_nmesh_is_owned(uint64_t id) {
    return (id & 0xf00u) == 0xb00u && id != test_nmesh_opened;
}
/* 0x205 has ended while its mesh was made, and the client's map has it still: each client's own to nmesh_is_owned, and in no sector. */
static int test_nmesh_has_ended(uint64_t id) {
    return id == 0x205u && InterlockedCompareExchange(&test_nmesh_over, 0, 0) == 2;
}
static int test_nmesh_lies_nowhere(uint64_t id) {
    (void)id;
    return 0;
}
/* Those of them that are about to be everybody's (nmesh_is_shared): 0xb80..0xbff, and one whose sector was handed over since. */
static int test_nmesh_is_shared(uint64_t id) {
    return (id & 0xf80u) == 0xb80u || id == test_nmesh_handed;
}
/* And whether a plan of everybody's waits in the queue, or one of a sector that is about to be. The queue's first one stays in it
 * until it is built, as in X4's sets: while the thread has it in hand it does not wait behind itself. */
static int test_nmesh_common_waits(unsigned char *cache, int only_everybodys) {
    int any = 0;
    unsigned kind;
    const uint64_t in_hand = nmesh_in_hand(&kind);
    assert(cache == test_nmesh_cache);
    EnterCriticalSection(&test_nmesh_queue_lock);
    for (unsigned i = test_nmesh_head; i != test_nmesh_tail; i++) {
        if (i == test_nmesh_head && in_hand && test_nmesh_queue[i % 64].id == in_hand) {
            continue;
        }
        any |= !test_nmesh_is_owned(test_nmesh_queue[i % 64].id) ||
               (!only_everybodys && test_nmesh_is_shared(test_nmesh_queue[i % 64].id));
    }
    LeaveCriticalSection(&test_nmesh_queue_lock);
    return any;
}
static unsigned char test_nmesh_fake_busy(void *cache, uint64_t id) {
    assert(cache == test_nmesh_cache);
    if ((LONG)id == InterlockedCompareExchange(&test_nmesh_busy_id, 0, 0)) {
        return 1;
    }
    unsigned char busy = 0;
    EnterCriticalSection(&test_nmesh_mark_lock);
    for (unsigned i = 0; i < test_nmesh_mark_count; i++) {
        if (test_nmesh_marks[i].id == id && test_nmesh_marks[i].left > 0) {
            busy = 1;
        }
    }
    LeaveCriticalSection(&test_nmesh_mark_lock);
    return busy;
}
/* X4's builds Sleep(10) while their ID is busy (0x108bc10). */
static void test_nmesh_busy_wait(void *cache, uint64_t id) {
    while (test_nmesh_fake_busy(cache, id) && !InterlockedCompareExchange(&test_nmesh_stop, 0, 0)) {
        Sleep(1);
    }
}
static uint64_t test_nmesh_fake_generate(void *cache, uint64_t id) {
    assert(cache == test_nmesh_cache);
    test_nmesh_busy_wait(cache, id);
    while (InterlockedCompareExchange(&test_nmesh_slow, 0, 0) &&
           !InterlockedCompareExchange(&test_nmesh_stop, 0, 0)) {
        Sleep(1);
    }
    Sleep(2);
    nmesh_b.tiles = 1;
    test_nmesh_record(id);
    return 1;
}
static uint64_t test_nmesh_fake_regenerate(void *cache, uint64_t id, void *params) {
    assert(cache == test_nmesh_cache && params == (void *)test_nmesh_cache);
    test_nmesh_busy_wait(cache, id);
    Sleep(1);
    nmesh_b.tiles = 1;
    test_nmesh_record(id | 0x8000);
    return 1;
}
/* 'async' fakes with X4's build shape: the busy wait, the lookup and the GATHER (through the module's
 * hook, site 3/4), the background work, then the generate's publish (site 5) or the rebuild's tiles
 * (site 7) and its event (site 8). The gather reports test_nma_geoms[id] parts; the test model makes
 * that many ticks the build's K. */
static volatile LONG test_nmesh_async_fakes;
static unsigned test_nma_geoms[0x1000];
static volatile LONG test_nma_work_ms, test_nma_skip_tiles;
/* A build held in the background until the join of test_nma_release_at has opened (then 20 ms more): that
 * join finds it due and not done, whatever the machine's load. */
static HANDLE test_nma_hold;
static volatile LONG test_nma_hold_armed;
static volatile LONG64 test_nma_release_at;
static void test_nma_held(void) {
    if (InterlockedCompareExchange(&test_nma_hold_armed, 0, 0)) {
        assert(WaitForSingleObject(test_nma_hold, 30000) == WAIT_OBJECT_0);
    }
}
static DWORD WINAPI test_nma_releaser(LPVOID unused) {
    (void)unused;
    const uint64_t at = (uint64_t)InterlockedCompareExchange64(&test_nma_release_at, 0, 0);
    for (int i = 0;
         i < 30000 && !(*(volatile int *)&nmesh_joining && *(volatile uint64_t *)&nmesh_join_tick == at);
         i++) {
        Sleep(1);
    }
    Sleep(20);
    InterlockedExchange(&test_nma_hold_armed, 0);
    SetEvent(test_nma_hold);
    return 0;
}
static HANDLE test_nma_hold_until(uint64_t tick) {
    if (!test_nma_hold) {
        test_nma_hold = CreateEventW(NULL, TRUE, FALSE, NULL);
    }
    assert(test_nma_hold);
    ResetEvent(test_nma_hold);
    InterlockedExchange64(&test_nma_release_at, (LONG64)tick);
    InterlockedExchange(&test_nma_hold_armed, 1);
    HANDLE releaser = CreateThread(NULL, 0, test_nma_releaser, NULL, 0, NULL);
    assert(releaser);
    return releaser;
}
static void test_nma_released(HANDLE releaser) {
    assert(WaitForSingleObject(releaser, 30000) == WAIT_OBJECT_0);
    CloseHandle(releaser);
}
static __attribute__((aligned(16))) unsigned char test_nma_parts[16 * 0x90];
static struct {
    uint64_t id, join_tick;
    double tls_time, record_time;
    int in_join;
} test_nma_pub[64];
static volatile LONG test_nma_npub;
static struct {
    uint64_t id, join_tick;
    double time;
    int in_join;
} test_nma_posts[64];
static volatile LONG test_nma_nposts;
static struct {
    int op, x, z;
    uint64_t join_tick;
} test_nma_ops[256];
static volatile LONG test_nma_nops;
static volatile LONG test_nma_frees, test_nma_deletes, test_nma_made;
static unsigned char test_nma_flags;
static __attribute__((aligned(16))) unsigned char test_nma_record[0x80], test_nma_node[0x40];
static char test_nma_navmesh;
static volatile DWORD test_nma_gather_thread;
static void test_nma_gather(void *object, void *list, void *bounds, void *obstacles, void *config) {
    test_nma_gather_thread = GetCurrentThreadId();
    const uint64_t id = *(uint64_t *)object;
    unsigned g = test_nma_geoms[id & 0xfff];
    if (g > 16) {
        g = 16;
    }
    uint64_t begin = (uint64_t)(uintptr_t)test_nma_parts, end = begin + (uint64_t)g * 0x90u;
    memcpy(list, &begin, 8);
    memcpy((unsigned char *)list + 8, &end, 8);
    memset(bounds, 0, 0x30);
    memset(obstacles, 0, 0x18);
    memset(config, 0, 0x40);
}
static uint64_t test_nma_publish(void *cache, uint64_t id, void *record) {
    assert(cache == test_nmesh_cache);
    LONG at = InterlockedIncrement(&test_nma_npub) - 1;
    test_nma_pub[at % 64].id = id;
    memcpy(&test_nma_pub[at % 64].tls_time, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
    memcpy(&test_nma_pub[at % 64].record_time, (unsigned char *)record + NMESH_RECORD_TIME, 8);
    test_nma_pub[at % 64].join_tick = nmesh_join_tick;
    test_nma_pub[at % 64].in_join = nmesh_joining;
    test_nmesh_record(id);
    free(record);
    return 1;
}
static void *test_nma_tile(int x, int z, void *a3, int *size, void *parts, void *rc, void *a7, void *a8,
                           void *a9) {
    (void)z;
    (void)a3;
    (void)parts;
    (void)rc;
    (void)a7;
    (void)a8;
    (void)a9;
    *size = 16 + x;
    InterlockedIncrement(&test_nma_made);
    return malloc(16);
}
static uint64_t test_nma_post(void *object, void *event, double time) {
    (void)event;
    LONG at = InterlockedIncrement(&test_nma_nposts) - 1;
    test_nma_posts[at % 64].id = *(uint64_t *)object;
    test_nma_posts[at % 64].time = time;
    test_nma_posts[at % 64].join_tick = nmesh_join_tick;
    test_nma_posts[at % 64].in_join = nmesh_joining;
    test_nmesh_record(*(uint64_t *)object | 0x8000);
    return 1;
}
static void test_nma_op(int op, int x, int z) {
    LONG at = InterlockedIncrement(&test_nma_nops) - 1;
    test_nma_ops[at % 256].op = op;
    test_nma_ops[at % 256].x = x;
    test_nma_ops[at % 256].z = z;
    test_nma_ops[at % 256].join_tick = nmesh_join_tick;
}
static uint32_t test_nma_ref(void *navmesh, int x, int z) {
    assert(navmesh == &test_nma_navmesh);
    test_nma_op(1, x, z);
    return (uint32_t)(0x100 * x + z);
}
static uint32_t test_nma_remove(void *navmesh, uint32_t ref) {
    assert(navmesh == &test_nma_navmesh);
    test_nma_op(2, (int)(ref >> 8), (int)(ref & 0xff));
    return 0;
}
static uint32_t test_nma_add(void *navmesh, void *data, int size) {
    assert(navmesh == &test_nma_navmesh);
    test_nma_op(3, size - 16, 0);
    if (size - 16 == 2) {
        return 0x80000000u; /* refused: the caller frees it */
    }
    free(data);
    return 0x40000000u;
}
static void test_nma_free(void *data) {
    InterlockedIncrement(&test_nma_frees);
    free(data);
}
static void test_nma_delete(void *node, size_t size) {
    assert(size == 0x50);
    InterlockedIncrement(&test_nma_deletes);
    free(node);
}
/* The one plan here that has tiles, a long one: behind its first tile it waits until the join has left it off, 30 s at most. */
static volatile LONG test_nma_long_id;
static int test_nma_is_left(void) {
    EnterCriticalSection(&nmesh_lock);
    const int is_left = nmesh_b.is_left;
    LeaveCriticalSection(&nmesh_lock);
    return is_left;
}
static void test_nma_plan(uint64_t id) {
    if (id != (uint64_t)InterlockedCompareExchange(&test_nma_long_id, 0, 0)) {
        return;
    }
    for (int x = 0; x < 390; x++) {
        int size = 0;
        free(nmesh_tile_generate(x, 0, NULL, &size, NULL, NULL, NULL, NULL, NULL));
        for (int i = 0; !x && i < 30000 && !test_nma_is_left(); i++) {
            Sleep(1);
        }
    }
}
static uint64_t test_nma_generate(void *cache, uint64_t id) {
    test_nmesh_busy_wait(cache, id);
    uint64_t handle = id, list[3] = {0}, obstacles[3] = {0};
    unsigned char bounds[0x30], config[0x40];
    nmesh_gather(&handle, list, bounds, obstacles, config);
    Sleep((DWORD)InterlockedCompareExchange(&test_nma_work_ms, 0, 0));
    test_nma_held();
    test_nma_plan(id);
    unsigned char *record = calloc(1, 0x60);
    assert(record);
    memcpy(record + NMESH_RECORD_TIME, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
    nmesh_publish(cache, id, record);
    return 1;
}
static uint64_t test_nma_regenerate(void *cache, uint64_t id, void *params) {
    (void)params;
    test_nmesh_busy_wait(cache, id);
    uint64_t handle = id, list[3] = {0}, obstacles[3] = {0};
    unsigned char bounds[0x30], config[0x40];
    nmesh_gather(&handle, list, bounds, obstacles, config);
    Sleep((DWORD)InterlockedCompareExchange(&test_nma_work_ms, 0, 0));
    test_nma_held();
    if (!InterlockedCompareExchange(&test_nma_skip_tiles, 0, 0)) {
        for (int x = 0; x < 3; x++) {
            int size = 0;
            __attribute__((aligned(16))) unsigned char rc[0x40] = {0};
            void *data = nmesh_tile_rebuild(x, 7, NULL, &size, NULL, rc, NULL, NULL, NULL);
            if (data) {
                test_nma_op(9, x, 7);
                free(data);
            } /* swapped at once: what X4's rebuild does when the hook hands it the tile */
        }
    }
    double time;
    memcpy(&time, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
    nmesh_post(&handle, NULL, time);
    return 1;
}
static DWORD WINAPI test_nmesh_builder(LPVOID unused) {
    (void)unused;
    while (!InterlockedCompareExchange(&test_nmesh_stop, 0, 0)) {
        DWORD woke = InterlockedCompareExchange(&test_nmesh_unpatched, 0, 0)
                             ? WaitForSingleObject(test_nmesh_wake, 5)
                             : nmesh_wait_on(test_nmesh_cache, test_nmesh_wake, 5);
        if (woke != WAIT_OBJECT_0) {
            continue;
        }
        for (;;) {
            EnterCriticalSection(&test_nmesh_queue_lock);
            int any = test_nmesh_head != test_nmesh_tail;
            uint64_t id = any ? test_nmesh_queue[test_nmesh_head % 64].id : 0;
            unsigned kind = any ? test_nmesh_queue[test_nmesh_head % 64].kind : 0;
            LeaveCriticalSection(&test_nmesh_queue_lock);
            if (!any || InterlockedCompareExchange(&test_nmesh_stop, 0, 0)) {
                break;
            }
            const int async_fakes = InterlockedCompareExchange(&test_nmesh_async_fakes, 0, 0) != 0;
            if (kind) {
                nmesh_run(NMESH_K_REGENERATE, test_nmesh_cache, id, test_nmesh_cache,
                          async_fakes ? (void *)test_nma_regenerate : (void *)test_nmesh_fake_regenerate,
                          test_nmesh_fake_busy);
            } else {
                nmesh_run(NMESH_K_GENERATE, test_nmesh_cache, id, NULL,
                          async_fakes ? (void *)test_nma_generate : (void *)test_nmesh_fake_generate,
                          test_nmesh_fake_busy);
            }
            EnterCriticalSection(&test_nmesh_queue_lock);
            ++test_nmesh_head;
            test_nmesh_counts();
            LeaveCriticalSection(&test_nmesh_queue_lock);
        }
    }
    return 0;
}
/* Load-proof waits (30 Nov: the 400 ms stall case failed while the full Python suite ran beside the gate
 * build): a condition another thread makes true is waited for by the clock (up to 60 s: Sleep(1) loops ran
 * out early on a loaded PC), then the lock is taken once: the thread that made it true wrote it under the
 * lock together with others (the gate ARRIVED, then nmesh_closed), so after the barrier the test reads all
 * of them, not one written and one not yet. */
#define TEST_NMESH_WAIT_MS 60000
static void test_nmesh_lock_barrier(void) {
    if (nmesh_lock_ready) {
        EnterCriticalSection(&nmesh_lock);
        LeaveCriticalSection(&nmesh_lock);
    }
}
#define TEST_NMESH_WAIT(cond)                                                    \
    do {                                                                         \
        const ULONGLONG test_wait_until = GetTickCount64() + TEST_NMESH_WAIT_MS; \
        while (!(cond) && GetTickCount64() < test_wait_until)                    \
            Sleep(1);                                                            \
        test_nmesh_lock_barrier();                                               \
    } while (0)
#define TEST_NMESH_UNTIL(cond) \
    do {                       \
        TEST_NMESH_WAIT(cond); \
        assert(cond);          \
    } while (0)
static void test_nmesh_settle(void) {
    for (int i = 0; i < 1000 && (test_nmesh_head != test_nmesh_tail || nmesh_busy_now || nmesh_held); i++) {
        Sleep(2);
    }
    Sleep(10);
}
/* An already gated thread with the builds open, as the steady-state tests start. */
static void test_nmesh_reset(void) {
    EnterCriticalSection(&nmesh_lock);
    nmesh_reset_counters();
    nmesh_gate = NMESH_GATE_ARRIVED;
    LeaveCriticalSection(&nmesh_lock);
    test_nmesh_built_count = 0;
    nmesh_stage = "armed";
}
/* What nmesh_arm does after the sites are ours, in the menu (boot phase 0, no
 * tick): the first state, one release. */
static void test_nmesh_arm_sync(void) {
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    EnterCriticalSection(&nmesh_lock);
    nmesh_reset_counters();
    nmesh_begin_locked(NMESH_SYNC);
    LeaveCriticalSection(&nmesh_lock);
    test_nmesh_built_count = 0;
    nmesh_stage = "armed";
    ReleaseSemaphore(test_nmesh_wake, 1, NULL);
}
static uint64_t test_nmesh_ms_since(LARGE_INTEGER t0) {
    LARGE_INTEGER t, f;
    QueryPerformanceCounter(&t);
    QueryPerformanceFrequency(&f);
    return (uint64_t)((t.QuadPart - t0.QuadPart) * 1000 / f.QuadPart);
}
static void test_nav_mesh(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    DWORD saved_ui = ui_thread;
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 20;
    ui_thread = GetCurrentThreadId();
    InitializeCriticalSection(&test_nmesh_queue_lock);
    InitializeCriticalSection(&test_nmesh_mark_lock);
    test_nmesh_wake = CreateSemaphoreW(NULL, 0, 1024, NULL);
    assert(test_nmesh_wake);
    memset(test_nmesh_cache, 0, sizeof(test_nmesh_cache));
    test_nmesh_cache[NMESH_RUN_FLAG] = 1;
    test_nmesh_head = test_nmesh_tail = 0;
    test_nmesh_counts();
    if (!nmesh_lock_ready) {
        InitializeCriticalSection(&nmesh_lock);
        nmesh_lock_ready = 1;
    }
    if (!nmesh_open) {
        nmesh_open = CreateEventW(NULL, TRUE, TRUE, NULL);
    }
    assert(nmesh_open);
    nmesh_installed = 1;
    nmesh_tls = test_nmesh_tls;
    test_nmesh_reset();
    double native_time = -7.5;
    memcpy(test_nmesh_tls_block + NMESH_TLS_TIME, &native_time, 8);
    HANDLE builder = CreateThread(NULL, 0, test_nmesh_builder, NULL, 0, NULL);
    assert(builder);
    /* Observe: builds run as they come, at the builder's own TLS time; rows carry the
     * tick read on the builder thread. */
    nmesh_mode = NMESH_OBSERVE;
    nmesh_closed = 0;
    test_nmesh_request(0x101, 0);
    test_nmesh_request(0x102, 1);
    test_nmesh_settle();
    assert(test_nmesh_built_count == 2 && nmesh_generated == 1 && nmesh_regenerated == 1 &&
           nmesh_free_builds == 2 && !nmesh_join_builds && !nmesh_held);
    assert(test_nmesh_built_time[0] == native_time && test_nmesh_built[1] == (0x102 | 0x8000) &&
           !nmesh_gated && !nmesh_pre_gate);
    assert(nmesh_join_with(test_nmesh_cache, 20, 1.0, 1000) && !nmesh_joins); /* observe never joins */
    char text[256];
    assert(nmesh_row_text(0, text, sizeof(text)) &&
           strstr(text,
                  "tick=20 kind=generate key=0000000000000000 klass=2 joined=0 time=c01e000000000000 us="));
    assert(nmesh_row_text(1, text, sizeof(text)) && strstr(text, " kind=regenerate ") &&
           !nmesh_row_text(2, text, sizeof(text)));
    assert(!nmesh_frame_text(text, sizeof(text))); /* no receipt outside 'sync' */
    /* Sync: the first join closes the builds; a frame's requests wait for the next join (the
     * thread takes nothing: it waits at the take gate) and are all built there, at the join's game
     * time, which goes back afterwards. */
    nmesh_mode = NMESH_SYNC;
    test_nmesh_reset();
    assert(nmesh_join_with(test_nmesh_cache, 20, 10.0, 1000) && nmesh_joins == 1 && nmesh_closed &&
           nmesh_frame_text(text, sizeof(text)) && !strcmp(text, "NMESH_1:0:cbf29ce484222325"));
    stats.issued = 21;
    test_nmesh_request(0x201, 0);
    test_nmesh_request(0x202, 0);
    test_nmesh_request(0x203, 1);
    TEST_NMESH_UNTIL(nmesh_gated >= 1);
    Sleep(40);
    assert(nmesh_pending(test_nmesh_cache) == 3 && test_nmesh_built_count == 0 && !nmesh_held &&
           nmesh_gated >= 1 && !nmesh_waited); /* woke, took nothing */
    stats.issued = 22;
    assert(nmesh_join_with(test_nmesh_cache, 21, 10.5, 2000));
    assert(test_nmesh_built_count == 3 && nmesh_join_builds == 3 && !nmesh_free_builds && nmesh_joins == 2 &&
           nmesh_closed && !nmesh_held && nmesh_last_pending <= 3 && nmesh_tls_set == 3 &&
           nmesh_receipt_builds == 3 && nmesh_unkeyed == 3);
    for (int i = 0; i < 3; i++) {
        assert(test_nmesh_built_time[i] == 10.5);
    }
    double back;
    memcpy(&back, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
    assert(back == native_time);
    assert(nmesh_row_text(2, text, sizeof(text)) && strstr(text, "tick=21 ") &&
           strstr(text, " joined=1 time=4025000000000000 "));
    char first[64];
    assert(nmesh_frame_text(first, sizeof(first)) && !strncmp(first, "NMESH_1:3:", 10) &&
           strcmp(first, "NMESH_1:0:cbf29ce484222325"));
    TEST_NMESH_UNTIL(test_nmesh_built_count == 3);
    /* The receipt does not depend on the order the thread took the IDs in: the same set
     * in the same join, another order. */
    test_nmesh_reset();
    assert(nmesh_join_with(test_nmesh_cache, 20, 10.0, 1000));
    test_nmesh_request(0x203, 1);
    test_nmesh_request(0x202, 0);
    test_nmesh_request(0x201, 0);
    assert(nmesh_join_with(test_nmesh_cache, 21, 10.5, 2000) && test_nmesh_built_count == 3 &&
           nmesh_frame_text(text, sizeof(text)) && !strcmp(text, first));
    /* Builds of objects X4 no longer has (the start menu's scene after the load: X4's build finds no object
     * by the ID) leave the receipt: a client that also built two such IDs at that join has the receipt of one
     * that built none (SWI test, 3 Dec 2026: client 2's seven menu IDs at ticks 0 and 9 parted the receipt
     * from tick 1); a join with only those keeps it as it was; they are counted (gone=). Objects that exist
     * fold as before, keyed or not (these are all unkeyed). */
    nmesh_exists = test_nmesh_exists;
    test_nmesh_reset();
    assert(nmesh_join_with(test_nmesh_cache, 20, 10.0, 1000));
    test_nmesh_request(0x9f1, 0);
    test_nmesh_request(0x201, 0);
    test_nmesh_request(0x202, 0);
    test_nmesh_request(0x9f2, 1);
    test_nmesh_request(0x203, 1);
    assert(nmesh_join_with(test_nmesh_cache, 21, 10.5, 2000) && test_nmesh_built_count == 5 &&
           nmesh_join_builds == 5 && nmesh_gone == 2 && nmesh_unkeyed == 5 && nmesh_receipt_builds == 3 &&
           nmesh_frame_text(text, sizeof(text)) && !strcmp(text, first));
    test_nmesh_request(0x9f3, 0);
    assert(nmesh_join_with(test_nmesh_cache, 22, 11.0, 2000) && test_nmesh_built_count == 6 &&
           nmesh_gone == 3 && nmesh_receipt_builds == 3 && nmesh_frame_text(text, sizeof(text)) &&
           !strcmp(text, first));
    {
        char status[2048];
        assert(nmesh_status(status, sizeof(status)) && strstr(status, " unkeyed=6 gone=3 "));
    }
    /* A build of an object that exists still parts the receipt when it is
     * another join's on another client. */
    test_nmesh_request(0x204, 0);
    assert(nmesh_join_with(test_nmesh_cache, 23, 11.5, 2000) && test_nmesh_built_count == 7 &&
           nmesh_gone == 3 && nmesh_receipt_builds == 4 && nmesh_frame_text(text, sizeof(text)) &&
           strcmp(text, first));
    /* One of a sector that one PC works out for all does not count, though a build that is not told is never judged. */
    nmesh_is_owned = test_nmesh_is_owned;
    test_nmesh_request(0xb04, 0);
    assert(nmesh_join_with(test_nmesh_cache, 24, 11.5, 2000) && test_nmesh_built_count == 8 &&
           nmesh_gone == 4 && nmesh_receipt_builds == 4);
    nmesh_is_owned = NULL;
    /* An object that ends while its mesh is made (26 Dec 2026, players' game bd1e6f: a dock area; the dead object had left
     * X4's map on one PC when the mesh came out, not on the other, and the receipts alone parted): it folds as it was at
     * the take, so the client whose map let it go has the receipt of the one whose map did not. And so has one on which it ended and
     * is there still, though no plan waits for it any more (row 644; the third turn). */
    {
        char stays[64] = "";
        const LONG armed = created_armed, portable = world_portable_created;
        created_armed = 1;
        assert(created_live_add(0x205, CREATED_BIT | 0x205, 1));
        for (unsigned turn = 0; turn < 3; turn++) {
            const unsigned ends = turn == 1;
            test_nmesh_reset();
            world_portable_created = 1;
            InterlockedExchange(&test_nmesh_ends, (LONG)ends);
            InterlockedExchange(&test_nmesh_left, 0);
            InterlockedExchange(&test_nmesh_over, turn == 2);
            nmesh_is_owned = turn == 2 ? test_nmesh_has_ended : NULL;
            nmesh_lies_owned = turn == 2 ? test_nmesh_lies_nowhere : NULL;
            assert(nmesh_join_with(test_nmesh_cache, 30, 12.0, 1000));
            test_nmesh_request(0x205, 0);
            assert(nmesh_join_with(test_nmesh_cache, 31, 12.5, 2000) && test_nmesh_built_count == 1);
            assert(!nmesh_gone && !nmesh_unkeyed && nmesh_ended == ends && nmesh_receipt_builds == 1);
            assert(nmesh_frame_text(text, sizeof(text)) && (!turn || !strcmp(text, stays)));
            assert(turn != 2 || nmesh_is_owned(0x205));
            strcpy(stays, text);
        }
        nmesh_is_owned = nmesh_lies_owned = NULL;
        InterlockedExchange(&test_nmesh_over, 0);
        InterlockedExchange(&test_nmesh_ends, 0);
        InterlockedExchange(&test_nmesh_left, 0);
        created_live_remove(created_live_count - 1u);
        created_armed = armed;
        world_portable_created = portable;
    }
    nmesh_exists = NULL;
    /* Another join for the same set is another receipt. */
    test_nmesh_reset();
    assert(nmesh_join_with(test_nmesh_cache, 20, 10.0, 1000));
    test_nmesh_request(0x201, 0);
    test_nmesh_request(0x202, 0);
    test_nmesh_request(0x203, 1);
    assert(nmesh_join_with(test_nmesh_cache, 22, 10.5, 2000) && nmesh_frame_text(text, sizeof(text)) &&
           strcmp(text, first));
    /* A held ID in the busy sets is not built at that join and holds the IDs behind it; nothing builds inside
     * the frame; the next join (sets cleared) builds them all. */
    test_nmesh_reset();
    assert(nmesh_join_with(test_nmesh_cache, 30, 11.0, 1000));
    InterlockedExchange(&test_nmesh_busy_id, 0x301);
    test_nmesh_request(0x301, 0);
    test_nmesh_request(0x302, 0);
    Sleep(20);
    assert(nmesh_join_with(test_nmesh_cache, 31, 11.5, 2000) && nmesh_held_deferred == 1 &&
           nmesh_deferrals == 1 && !test_nmesh_built_count && nmesh_closed);
    assert(test_nmesh_tail - test_nmesh_head == 2 && nmesh_held && nmesh_held_id == 0x301);
    InterlockedExchange(&test_nmesh_busy_id, 0);
    Sleep(20);
    assert(!test_nmesh_built_count); /* closed: nothing inside a frame */
    assert(nmesh_join_with(test_nmesh_cache, 32, 12.0, 2000) && test_nmesh_built_count == 2 && !nmesh_held &&
           test_nmesh_head == test_nmesh_tail);
    assert(test_nmesh_built[0] == 0x301 && test_nmesh_built_time[0] == 12.0 && nmesh_receipt_builds == 2);
    /* A build that does not end within the join's time fails closed and leaves the builds open. */
    InterlockedExchange(&test_nmesh_slow, 1);
    test_nmesh_request(0x401, 0);
    Sleep(10);
    assert(!nmesh_join_with(test_nmesh_cache, 33, 12.5, 30) && !strcmp(nmesh_stage, "join_timeout") &&
           nmesh_failures == 1 && !nmesh_closed);
    assert(!nmesh_join_with(test_nmesh_cache, 34, 13.0, 30)); /* failed: no further joins */
    InterlockedExchange(&test_nmesh_slow, 0);
    test_nmesh_settle();
    assert(test_nmesh_built_count == 3 && !nmesh_free_builds); /* it began in the join */
    char status[2048];
    assert(nmesh_status(status, sizeof(status)) && strstr(status, "mode=sync installed=1 ") &&
           strstr(status, " join_builds=3 free_builds=0 ") &&
           strstr(status, " stage=join_timeout failures=1"));
    /* A deferred build whose join fails does not wait for a join that never comes: with
     * the builds open it runs natively. */
    nmesh_failures = 0;
    nmesh_stage = "armed";
    assert(nmesh_join_with(test_nmesh_cache, 40, 15.0, 2000) && nmesh_closed);
    InterlockedExchange(&test_nmesh_busy_id, 0x601);
    InterlockedExchange(&test_nmesh_slow, 0);
    test_nmesh_request(0x601, 0);
    Sleep(20);
    EnterCriticalSection(&nmesh_lock);
    nmesh_joining = 1;
    nmesh_closed = 0;
    SetEvent(nmesh_open);
    LeaveCriticalSection(&nmesh_lock); /* a join opens */
    TEST_NMESH_WAIT(nmesh_deferred);
    assert(nmesh_deferred && test_nmesh_built_count == 3);
    InterlockedExchange(&test_nmesh_busy_id, 0);
    nmesh_open_builds();
    test_nmesh_settle(); /* the join failed: open for good */
    assert(test_nmesh_built_count == 4 && test_nmesh_built[3] == 0x601 && !nmesh_held && !nmesh_deferred);
    /* Unreadable sizes fail closed. */
    nmesh_failures = 0;
    nmesh_stage = "armed";
    assert(!nmesh_join_with(NULL, 35, 13.5, 100) && !strcmp(nmesh_stage, "counts"));
    /* Opening the builds (stop, restore) lets a waiting take go on. */
    nmesh_failures = 0;
    nmesh_stage = "armed";
    assert(nmesh_join_with(test_nmesh_cache, 36, 14.0, 2000) && nmesh_closed);
    test_nmesh_request(0x501, 0);
    TEST_NMESH_UNTIL(test_nmesh_built_count == 4 && !nmesh_held && nmesh_gated >= 1);
    nmesh_open_builds();
    test_nmesh_settle();
    assert(test_nmesh_built_count == 5 && !nmesh_closed);
    /* ---- The boot (a boot once stopped here: join_timeout, joins=0 held=1 last_pending=13) ----
     * Armed in the menu: one release brings the thread round to its wait and the gate closes there. The
     * snapshot load asks for 13 helpers before any join; X4 marks each requested ID busy until the second
     * frame update after its request and the boot runs one. Nothing is taken or built before the first join;
     * that join defers the ID it takes at once (no timeout); tick 1's update lets the load's IDs go and join
     * 1 builds all of them at its game time; an ID asked for in tick 1 follows two joins later. */
    test_nmesh_arm_sync();
    TEST_NMESH_WAIT(nmesh_gate != NMESH_GATE_WAIT);
    assert(nmesh_gate == NMESH_GATE_ARRIVED && nmesh_closed && !nmesh_pre_gate && !nmesh_joins);
    boot_phase = 1;
    InterlockedExchange(&test_nmesh_debounce, 1); /* the load: requests, no join yet */
    for (unsigned i = 0; i < 12; i++) {
        test_nmesh_request(0x700 + i, 0);
    }
    test_nmesh_request(0x7a0, 1);
    boot_phase = 2;
    TEST_NMESH_UNTIL(nmesh_gated >= 1);
    Sleep(40);
    assert(!test_nmesh_built_count && !nmesh_held && !nmesh_busy_now && nmesh_gated >= 1 && !nmesh_waited &&
           !nmesh_generated && !nmesh_regenerated && !nmesh_free_builds && !nmesh_pre_gate &&
           nmesh_pending(test_nmesh_cache) == 13 && nmesh_closed);
    test_nmesh_frame_update();
    boot_phase = 3; /* the boot's one UniverseFrameUpdate; the first gated frame follows */
    LARGE_INTEGER t0;
    QueryPerformanceCounter(&t0);
    assert(nmesh_join_with(test_nmesh_cache, 0, 5.0, NMESH_JOIN_MS) && test_nmesh_ms_since(t0) < 2000);
    assert(nmesh_joins == 1 && !test_nmesh_built_count && nmesh_held && nmesh_held_id == 0x700 &&
           nmesh_deferrals == 1 && nmesh_held_deferred == 1 && nmesh_last_pending == 13 &&
           nmesh_max_pending == 13 && nmesh_closed && !nmesh_failures);
    assert(nmesh_frame_text(text, sizeof(text)) && !strcmp(text, "NMESH_1:0:cbf29ce484222325"));
    stats.issued = 1;
    Sleep(20);
    assert(!test_nmesh_built_count); /* tick 1's frame: nothing builds */
    test_nmesh_frame_update();
    test_nmesh_request(0x7f0, 0); /* tick 1's update; one more request in that tick */
    assert(nmesh_join_with(test_nmesh_cache, 1, 5.25, NMESH_JOIN_MS));
    assert(test_nmesh_built_count == 13 && nmesh_join_builds == 13 && nmesh_generated == 12 &&
           nmesh_regenerated == 1 && !nmesh_free_builds && nmesh_held && nmesh_held_id == 0x7f0 &&
           nmesh_held_deferred == 2 && nmesh_receipt_builds == 13 && nmesh_tls_set == 13 && nmesh_closed);
    for (int i = 0; i < 13; i++) {
        assert(test_nmesh_built_time[i] == 5.25);
    }
    assert(test_nmesh_built[0] == 0x700 && test_nmesh_built[12] == (0x7a0 | 0x8000));
    assert(nmesh_row_text(0, text, sizeof(text)) && strstr(text, "tick=1 kind=generate ") &&
           strstr(text, " joined=1 time=4015000000000000 "));
    char boot[64];
    assert(nmesh_frame_text(boot, sizeof(boot)) && !strncmp(boot, "NMESH_1:13:", 11));
    /* Joins 2 and 3 back to back: the deferral of join 2 counts only there; join 3 tries again even if the
     * thread has not seen join 2 close yet. */
    stats.issued = 2;
    test_nmesh_frame_update();
    assert(nmesh_join_with(test_nmesh_cache, 2, 5.5, NMESH_JOIN_MS) && test_nmesh_built_count == 13 &&
           nmesh_held);
    stats.issued = 3;
    test_nmesh_frame_update();
    assert(nmesh_join_with(test_nmesh_cache, 3, 5.75, NMESH_JOIN_MS));
    assert(test_nmesh_built_count == 14 && test_nmesh_built[13] == 0x7f0 &&
           test_nmesh_built_time[13] == 5.75 && !nmesh_held && nmesh_receipt_builds == 14);
    assert(nmesh_status(status, sizeof(status)) && strstr(status, " free_builds=0 ") &&
           strstr(status, " gate=arrived ") && strstr(status, " pre_gate=0 ") &&
           strstr(status, " receipt=14/") && strstr(status, " failures=0"));
    /* Another client whose thread woke later took another ID first: the same
     * joins build the same set (receipt). */
    char other[64];
    test_nmesh_arm_sync();
    TEST_NMESH_WAIT(nmesh_gate != NMESH_GATE_WAIT);
    boot_phase = 2;
    for (unsigned i = 0; i < 12; i++) {
        test_nmesh_request(0x70b - i, 0);
    }
    test_nmesh_request(0x7a0, 1);
    test_nmesh_frame_update();
    boot_phase = 3;
    assert(nmesh_join_with(test_nmesh_cache, 0, 5.0, NMESH_JOIN_MS) && !test_nmesh_built_count &&
           nmesh_held_id == 0x70b);
    stats.issued = 1;
    test_nmesh_frame_update();
    test_nmesh_request(0x7f0, 0);
    assert(nmesh_join_with(test_nmesh_cache, 1, 5.25, NMESH_JOIN_MS) && test_nmesh_built_count == 13);
    assert(nmesh_frame_text(other, sizeof(other)) && !strcmp(other, boot));
    stats.issued = 2;
    test_nmesh_frame_update();
    assert(nmesh_join_with(test_nmesh_cache, 2, 5.5, NMESH_JOIN_MS));
    stats.issued = 3;
    test_nmesh_frame_update();
    assert(nmesh_join_with(test_nmesh_cache, 3, 5.75, NMESH_JOIN_MS) && test_nmesh_built_count == 14 &&
           !nmesh_held);
    InterlockedExchange(&test_nmesh_debounce, 0);
    /* The transition: what the load asked for and is no longer busy is all built at the first join. */
    test_nmesh_arm_sync();
    TEST_NMESH_WAIT(nmesh_gate != NMESH_GATE_WAIT);
    boot_phase = 2;
    for (unsigned i = 0; i < 4; i++) {
        test_nmesh_request(0xb01 + i, 0);
    }
    Sleep(20);
    assert(!test_nmesh_built_count && !nmesh_held && nmesh_pending(test_nmesh_cache) == 4);
    boot_phase = 3;
    assert(nmesh_join_with(test_nmesh_cache, 0, 7.0, NMESH_JOIN_MS));
    assert(test_nmesh_built_count == 4 && nmesh_join_builds == 4 && !nmesh_held && nmesh_closed &&
           nmesh_last_pending <= 4 &&
           nmesh_receipt_builds == 4); /* last_pending: the builds not done when the join first counted */
    for (int i = 0; i < 4; i++) {
        assert(test_nmesh_built_time[i] == 7.0);
    }
    /* A thread that does not come round before the load is requested (busy in a native build of
     * the menu's world): that build runs natively (pre_gate); the request closes the gate (forced)
     * and the next ID waits for a join. */
    InterlockedExchange(&test_nmesh_unpatched, 1);
    Sleep(20); /* the thread sits in X4's own wait */
    test_nmesh_arm_sync();
    Sleep(20);
    assert(nmesh_gate == NMESH_GATE_WAIT && !nmesh_closed);
    InterlockedExchange(&test_nmesh_slow, 1);
    test_nmesh_request(0xc01, 0);
    TEST_NMESH_WAIT(nmesh_pre_gate);
    assert(nmesh_pre_gate == 1 && !test_nmesh_built_count);
    InterlockedExchange(&test_nmesh_unpatched, 0);
    boot_phase = 1;
    test_nmesh_request(0xc02, 0); /* the load is requested */
    InterlockedExchange(&test_nmesh_slow, 0);
    TEST_NMESH_WAIT(nmesh_held);
    TEST_NMESH_UNTIL(test_nmesh_built_count == 1 && nmesh_held && nmesh_held_id == 0xc02);
    assert(test_nmesh_built_count == 1 && test_nmesh_built[0] == 0xc01 && nmesh_held &&
           nmesh_held_id == 0xc02 && nmesh_waited == 1 && nmesh_gate == NMESH_GATE_FORCED && nmesh_closed &&
           !nmesh_free_builds && !nmesh_generated);
    boot_phase = 3;
    assert(nmesh_join_with(test_nmesh_cache, 0, 8.0, NMESH_JOIN_MS) && test_nmesh_built_count == 2 &&
           test_nmesh_built_time[1] == 8.0 && nmesh_join_builds == 1 && !nmesh_free_builds && !nmesh_held);
    assert(nmesh_status(status, sizeof(status)) && strstr(status, " gate=forced ") &&
           strstr(status, " pre_gate=1 "));
    /* A build sleeping on the busy sets inside a join (it entered X4's build outside a join, as
     * every build did before the first join in build162) stops that join at once, left open,
     * instead of after the join's 30 s. */
    test_nmesh_reset();
    nmesh_closed = 0;
    stats.issued = 50;
    InterlockedExchange(&test_nmesh_debounce, 1);
    test_nmesh_request(0xd01, 0);
    TEST_NMESH_WAIT(nmesh_busy_now);
    assert(nmesh_busy_now && nmesh_held && !test_nmesh_built_count);
    QueryPerformanceCounter(&t0);
    assert(!nmesh_join_with(test_nmesh_cache, 50, 9.0, NMESH_JOIN_MS) && test_nmesh_ms_since(t0) < 2000 &&
           !strcmp(nmesh_stage, "build_busy") && !nmesh_closed);
    test_nmesh_frame_update();
    test_nmesh_frame_update();
    test_nmesh_settle();
    assert(test_nmesh_built_count == 1 && nmesh_free_builds == 1 && !nmesh_join_builds);
    InterlockedExchange(&test_nmesh_debounce, 0);
    /* The cache's shutdown (run flag cleared) lets a take waiting at the gate, and a held build, go: X4 waits
     * for the thread. The module fails (shutdown), so a gate still running would stop. */
    test_nmesh_arm_sync();
    TEST_NMESH_WAIT(nmesh_gate != NMESH_GATE_WAIT);
    boot_phase = 3;
    stats.issued = 60;
    assert(nmesh_join_with(test_nmesh_cache, 60, 10.0, NMESH_JOIN_MS) && nmesh_closed);
    InterlockedExchange(&test_nmesh_busy_id, 0xe01);
    test_nmesh_request(0xe01, 0);
    assert(nmesh_join_with(test_nmesh_cache, 61, 10.25, NMESH_JOIN_MS) && nmesh_held &&
           nmesh_held_id == 0xe01 && nmesh_closed); /* held, deferred */
    InterlockedExchange(&test_nmesh_busy_id, 0);
    test_nmesh_request(0xe02, 0);
    test_nmesh_cache[NMESH_RUN_FLAG] = 0;
    test_nmesh_settle();
    assert(test_nmesh_built_count == 2 && nmesh_free_builds == 2 && nmesh_released == 1 &&
           !strcmp(nmesh_stage, "shutdown") && nmesh_failures == 1 && !nmesh_closed);
    assert(!nmesh_join_with(test_nmesh_cache, 62, 10.5, NMESH_JOIN_MS));
    test_nmesh_arm_sync();
    TEST_NMESH_WAIT(nmesh_gate != NMESH_GATE_WAIT);
    assert(nmesh_gate ==
           NMESH_GATE_ARRIVED); /* the flag is still clear: the take gate lets the next wake go */
    test_nmesh_request(0xe03, 0);
    test_nmesh_settle();
    assert(test_nmesh_built_count == 1 && nmesh_released == 1 && nmesh_gated == 0 &&
           !strcmp(nmesh_stage, "shutdown"));
    test_nmesh_cache[NMESH_RUN_FLAG] = 1;
    nmesh_open_builds();
    InterlockedExchange(&test_nmesh_stop, 1);
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    CloseHandle(test_nmesh_wake);
    DeleteCriticalSection(&test_nmesh_queue_lock);
    DeleteCriticalSection(&test_nmesh_mark_lock);
    /* Arming refusals on the zero image: no call at the sites, then calls but the blocks do not match. */
    nmesh_installed = 0;
    nmesh_mode = NMESH_OFF;
    nmesh_tls = nmesh_tls_native;
    test_nmesh_reset();
    nmesh_stage = "idle";
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    assert(!nmesh_arm(NMESH_SYNC) && !strcmp(nmesh_stage, "site") && !nmesh_installed &&
           !nmesh_arm(NMESH_OFF) && !nmesh_arm(NMESH_ASYNC + 1));
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        nmesh_site_original(i, X4P(nmesh_sites[i].rva));
        assert(nmesh_site_state(i) == 0);
    }
    X4P(nmesh_sites[1].rva)[0] = 0xe9;
    assert(nmesh_site_state(1) < 0);
    X4P(nmesh_sites[1].rva)[0] = 0xe8; /* a call stays a call */
    X4P(nmesh_sites[NMESH_WAIT_SITE].rva + 1)[0] = 0x25;
    assert(nmesh_site_state(NMESH_WAIT_SITE) < 0); /* an import call stays a call */
    X4P(nmesh_sites[NMESH_WAIT_SITE].rva + 1)[0] = 0x15;
    assert(nmesh_site_state(NMESH_WAIT_SITE) == 0);
    assert(!nmesh_arm(NMESH_SYNC) && !strcmp(nmesh_stage, "pins") &&
           nmesh_mode == NMESH_OFF); /* the zero image's blocks do not match */
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        memset(X4P(nmesh_sites[i].rva), 0, nmesh_sites[i].len);
    }
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    nmesh_stage = "idle";
    printf("nav mesh observe/sync join/TLS time/order-free receipt/busy deferral/timeout/open/boot drain/forced gate/build_busy/shutdown/arming tests PASS\n");
}
/* NPCSlotsValidatedEvent: posted (its time and flag), or freed through its own table. */
static unsigned test_nma_slots_posts, test_nma_slots_freed;
static uint64_t test_nma_slots_post(void *object, void *event, double time, unsigned char at_once) {
    assert(object && event && time == 350.5 && at_once == 1);
    ++test_nma_slots_posts;
    return 7;
}
static int32_t test_nma_slots_keep(uintptr_t object, uintptr_t event) {
    return object && event;
}
static void *test_nma_slots_free(void *event, unsigned flags) {
    assert(flags == 1);
    ++test_nma_slots_freed;
    return event;
}
/* 'async': the same harness with X4's build shape (test_nma_*). The model makes K the build's part count (one tick of 60 Hz
 * a part); join t's game time is t/2. */
static void test_nma_join(uint64_t tick) {
    assert(nmesh_join_with(test_nmesh_cache, tick, 0.5 * (double)tick, 5000));
}
static void test_nma_restart(void) {
    test_nmesh_reset();
    nmesh_mode = NMESH_ASYNC;
    test_nmesh_built_count = 0;
    test_nma_npub = test_nma_nposts = test_nma_nops = test_nma_frees = test_nma_deletes = test_nma_made = 0;
}
/* 'sim' poses, the gather's sites 9 and 10 on fakes: X4's composition and part pose answer (stock),
 * GetNodeTransform's rows (translation first) and the live composition at the join's time (sim). */
static double test_nmp_time;
static int test_nmp_calls[4];
static void *test_nmp_hier(void *c, float *m, void *s, uint64_t f) {
    (void)c;
    (void)s;
    (void)f;
    ++test_nmp_calls[0];
    for (int i = 0; i < 16; i++) {
        m[i] = 100.0f + (float)i;
    }
    return m;
}
static void test_nmp_gtr(void *c, float *m, double t, void *s, unsigned char f) {
    (void)c;
    (void)s;
    assert(!f);
    test_nmp_time = t;
    ++test_nmp_calls[1];
    for (int i = 0; i < 16; i++) {
        m[i] = 200.0f + (float)i;
    }
}
static __attribute__((aligned(16))) float test_nmp_bank[16];
static float *test_nmp_part_pose(void *c, void *p) {
    (void)c;
    (void)p;
    ++test_nmp_calls[2];
    return test_nmp_bank;
}
static float *test_nmp_node(void *c, float *out, void *p, double t, unsigned char post,
                            unsigned char animated, void *x) {
    (void)c;
    (void)p;
    assert(post == 1 && animated == 1 && !x);
    test_nmp_time = t;
    ++test_nmp_calls[3];
    for (int i = 0; i < 16; i++) {
        out[i] = (float)i; /* rows: 0..3 translation, 4..15 the axes */
    }
    return out;
}
static void test_nav_mesh_pose_units(void) {
    nmesh_hier_fn h = nmesh_hier_call;
    nmesh_gtr_fn g = nmesh_gtr_call;
    nmesh_part_pose_fn pp = nmesh_part_pose_call;
    nmesh_node_fn nd = nmesh_node_call;
    nmesh_hier_call = test_nmp_hier;
    nmesh_gtr_call = test_nmp_gtr;
    nmesh_part_pose_call = test_nmp_part_pose;
    nmesh_node_call = test_nmp_node;
    __attribute__((aligned(16))) float m[16];
    __attribute__((aligned(16))) unsigned char part[0x200];
    memset(part, 0, sizeof(part));
    const int saved_sim = nmesh_pose_sim;
    const double saved_time = nmesh_time;
    /* Outside a handed-over gather (another thread, or 'stock'): X4's own answers. */
    nmesh_pose_sim = 1;
    nmesh_gq_thread = 0;
    memset(test_nmp_calls, 0, sizeof(test_nmp_calls));
    assert(nmesh_hier((void *)1, m, (void *)2, 0) == m && m[0] == 100.0f && test_nmp_calls[0] == 1 &&
           !test_nmp_calls[1]);
    assert(nmesh_part_pose((void *)1, part) == test_nmp_bank && test_nmp_calls[2] == 1 && !test_nmp_calls[3]);
    nmesh_pose_sim = 0;
    nmesh_gq_thread = GetCurrentThreadId();
    assert(nmesh_hier((void *)1, m, (void *)2, 0) == m && m[0] == 100.0f && test_nmp_calls[0] == 2);
    /* Inside: the live composition and the sampled part at the join's time; the
     * part's rows in the published layout. */
    nmesh_pose_sim = 1;
    nmesh_time = 33.25;
    assert(nmesh_hier((void *)1, m, (void *)2, 0) == m && m[0] == 200.0f && m[15] == 215.0f &&
           test_nmp_time == 33.25 && test_nmp_calls[1] == 1 && test_nmp_calls[0] == 2);
    assert(nmesh_hier((void *)1, m, (void *)2, 1) == m && test_nmp_calls[0] == 3); /* a flag: X4's own */
    test_nmp_time = 0;
    float *r = nmesh_part_pose((void *)1, part);
    assert(r == nmesh_pose_out && test_nmp_time == 33.25 && test_nmp_calls[3] == 1 && test_nmp_calls[2] == 1);
    for (int i = 0; i < 12; i++) {
        assert(r[i] == (float)(i + 4));
    }
    for (int i = 0; i < 4; i++) {
        assert(r[12 + i] == (float)i);
    }
    nmesh_gq_thread = 0;
    nmesh_pose_sim = saved_sim;
    nmesh_time = saved_time;
    nmesh_hier_call = h;
    nmesh_gtr_call = g;
    nmesh_part_pose_call = pp;
    nmesh_node_call = nd;
    /* The watch's request rows and geometry rows read nothing before they are armed. */
    {
        char t[64];
        assert(!nmesh_req_row_text(0, t, sizeof(t)) && !nmesh_geom_row_text(0, t, sizeof(t)));
    }
    printf("nav mesh sim poses: stock outside a handed-over gather, the live composition and the sampled part at the join's time inside, published layout PASS\n");
}
static void test_nav_mesh_async_units(void) {
    test_nav_mesh_pose_units();
    /* The model string: eight or nine decimal fields, safety 100..1000 %, kmin
     * <= kmax <= 100000, coalesce 0/1. */
    nmesh_model_t m;
    assert(nmesh_model_parse("5000:100:20000:200:2:1800:0:1", 29, &m) && m.base_us == 5000 &&
           m.tile_us == 20000 && m.kmax == 1800 && m.coalesce == 1 && !m.pair_us);
    assert(nmesh_model_parse("150000:0:1000:150:2:1800:0:1:70", 31, &m) && m.base_us == 150000 &&
           m.tile_us == 1000 && m.safety_pct == 150 && m.coalesce == 1 && m.pair_us == 70);
    assert(!nmesh_model_parse("150000:0:1000:150:2:1800:0:1:70:1", 33, &m) &&
           !nmesh_model_parse("150000:0:1000:150:2:1800:0:1:70:", 32, &m));
    assert(!memcmp(&nmesh_model_default, &(nmesh_model_t){150000u, 0u, 1000u, 150u, 2u, 1800u, 0u, 1u, 70u},
                   sizeof(nmesh_model_t)));
    /* The estimate: base + geom x parts + tile x tiles + pair x tiles x parts, saturated. A 20 m half extent
     * in cells of 0.25 m (160 a side) in tiles of 5 cells: 32 x 32 tiles; 92 parts. */
    {
        const nmesh_model_t keep = nmesh_model;
        nmesh_build keepb = nmesh_b;
        unsigned char list[16] = {0}, bounds[16] = {0}, config[16] = {0};
        const float half[4] = {20.0f, 1.0f, 20.0f, 0.0f};
        const int ts = 5;
        const float cs = 0.25f;
        memcpy(bounds, half, 16);
        memcpy(config + 4, &ts, 4);
        memcpy(config + 0xc, &cs, 4);
        const uint64_t begin = 0x10000u, end = begin + 92u * 0x90u;
        memcpy(list, &begin, 8);
        memcpy(list + 8, &end, 8);
        memset(&nmesh_b, 0, sizeof(nmesh_b));
        nmesh_b.kind = NMESH_K_GENERATE;
        nmesh_model = nmesh_model_default;
        nmesh_estimate(list, bounds, config);
        assert(nmesh_b.geoms == 92 && nmesh_b.tiles_est == 32u * 32u &&
               nmesh_b.est_us == 150000u + 1000u * 1024u + 70u * 1024u * 92u);
        const unsigned hz = gate_tick_hz;
        gate_tick_hz = 30;
        nmesh_b.take = 100;
        assert(nmesh_k_locked() ==
               (nmesh_b.est_us * 150u / 100u + 33332u) / 33333u); /* 7.8 s x 150% at 30 Hz: 350 ticks */
        nmesh_model.pair_us = 0xffffffffu;
        const uint64_t huge = 0x10000u + 0x90u * (1ull << 40);
        memcpy(list + 8, &huge, 8);
        nmesh_estimate(list, bounds, config);
        assert(nmesh_b.est_us == UINT64_MAX && nmesh_k_locked() == nmesh_model.kmax);
        gate_tick_hz = hz;
        nmesh_model = keep;
        nmesh_b = keepb;
    }
    assert(!nmesh_model_parse("5000:100:20000:200:2:1800:0", 27, &m) &&
           !nmesh_model_parse("5000:100:20000:99:2:1800:0:1", 28, &m) &&
           !nmesh_model_parse("5000:100:20000:200:9:2:0:1", 27, &m) &&
           !nmesh_model_parse("5000:100:20000:200:2:1800:0:2", 29, &m) &&
           !nmesh_model_parse("5000:100:20000:200:2:1800:0:1:", 30, &m) &&
           !nmesh_model_parse("5000:-100:20000:200:2:1800:0:1", 30, &m) && !nmesh_model_parse(NULL, 0, &m));
    /* The snapshot hash: what the gather copied, process addresses left out. */
    __attribute__((aligned(16))) unsigned char parts[2 * 0x90] = {0}, bounds[0x30] = {0},
                                                         obstacles_mem[0x70] = {0};
    uint64_t list[3] = {(uint64_t)(uintptr_t)parts, (uint64_t)(uintptr_t)parts + 2 * 0x90, 0},
             ob[3] = {(uint64_t)(uintptr_t)obstacles_mem, (uint64_t)(uintptr_t)obstacles_mem + 0x70, 0};
    const uint64_t h0 = nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob);
    parts[0] = 0x55;
    parts[0x90 + 5] = 0x66;
    assert(nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob) ==
           h0); /* the geometry pointers */
    parts[0x90 + 0x1c] = 0x77;
    parts[0x90 + 0x6c] = 0x78;
    bounds[0x0c] = 0x79;
    assert(nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob) == h0); /* the w of a vector */
    /* The lanes that are no floats: a part's +0x84..+0x8c, the bounds'
     * +0x24..+0x2c, an obstacle's +0x64..+0x6c. */
    parts[0x90 + 0x84] = 0x21;
    parts[0x90 + 0x88] = 0x22;
    bounds[0x24] = 0x23;
    bounds[0x28] = 0x24;
    {
        unsigned char *o0 = (unsigned char *)(uintptr_t)ob[0];
        o0[0x64] = 0x25;
        o0[0x68] = 0x26;
    }
    assert(nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob) == h0);
    parts[0x90 + 0x80] = 0x27;
    assert(nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob) != h0);
    parts[0x90 + 0x80] = 0;
    parts[0x90 + 0x20] = 1;
    const uint64_t h1 = nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob);
    assert(h1 != h0); /* a transform */
    obstacles_mem[3] = 1;
    assert(nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob) != h1);
    bounds[0x2f] = 1;
    assert(nmesh_snap_hash((unsigned char *)list, bounds, NULL) !=
           nmesh_snap_hash((unsigned char *)list, bounds, (unsigned char *)ob));
    /* The merge: the later entries of the front's ID leave the list (sized delete), the box is their union, and inside it
     * only tiles near one of the boxes are built. */
    nmesh_delete_call = test_nma_delete;
    test_nma_deletes = 0;
    static __attribute__((aligned(16))) unsigned char head[0x50], cache[0x400];
    memset(head, 0, sizeof(head));
    memset(cache, 0, sizeof(cache));
    InitializeCriticalSection((CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK));
    unsigned char *node[4];
    const uint64_t ids[4] = {0xa1, 0xb2, 0xa1, 0xa1};
    const float boxes[4][8] = {{1, 0, 1, 0, 10, 0, 10, 0},
                               {1, 0, 1, 0, 30, 0, 10, 0},
                               {1, 0, 1, 0, 50, 0, 10, 0},
                               {2, 0, 2, 0, 10, 0, 12, 0}};
    for (unsigned i = 0; i < 4; i++) {
        node[i] = calloc(1, 0x50);
        assert(node[i]);
        memcpy(node[i] + 0x10, &ids[i], 8);
        memcpy(node[i] + 0x20, boxes[i], 32);
    }
    for (unsigned i = 0; i < 4; i++) {
        unsigned char *next = i < 3 ? node[i + 1] : head, *prev = i ? node[i - 1] : head;
        memcpy(node[i], &next, 8);
        memcpy(node[i] + 8, &prev, 8);
    }
    {
        unsigned char *first = node[0], *last = node[3];
        memcpy(head, &first, 8);
        memcpy(head + 8, &last, 8);
    }
    unsigned char *hp = head;
    memcpy(cache + NMESH_LIST, &hp, 8);
    uint64_t size = 4;
    memcpy(cache + NMESH_LIST_SIZE, &size, 8);
    __attribute__((aligned(16))) unsigned char params[0x30] = {0};
    memcpy(params, boxes[0], 32);
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    nmesh_b.async = 1;
    nmesh_model.coalesce = 1;
    const uint64_t merged_before = nmesh_merged;
    nmesh_coalesce(cache, 0xa1, params);
    assert(nmesh_b.merged == 2 && nmesh_b.members == 3 && test_nma_deletes == 2 &&
           nmesh_merged == merged_before + 2);
    memcpy(&size, cache + NMESH_LIST_SIZE, 8);
    assert(size == 2);
    unsigned char *walk;
    memcpy(&walk, head, 8);
    assert(walk == node[0]);
    memcpy(&walk, node[0], 8);
    assert(walk == node[1]);
    memcpy(&walk, node[1], 8);
    assert(walk == head);
    memcpy(&walk, head + 8, 8);
    assert(walk == node[1]);
    memcpy(&walk, node[1] + 8, 8);
    assert(walk == node[0]);
    float e[4], c[4];
    memcpy(e, params, 16);
    memcpy(c, params + 16, 16);
    assert(c[0] == 29.5f && c[2] == 11.5f && e[0] > 21.5f && e[0] < 21.6f && e[2] > 2.5f && e[2] < 2.6f &&
           e[1] == 0.0f && c[1] == 0.0f);
    __attribute__((aligned(16))) unsigned char rc[0x40] = {0};
    const int ts = 1;
    const float cs = 1.0f;
    memcpy(rc + 8, &ts, 4);
    memcpy(rc + 0x10, &cs, 4);
    const float far_min[3] = {30, 0, 10}, far_max[3] = {31, 0, 11}, near_min[3] = {48.5f, 0, 10},
                near_max[3] = {49.5f, 0, 11}, edge_min[3] = {12.5f, 0, 13}, edge_max[3] = {13, 0, 13.5f};
    memcpy(rc + 0x18, far_min, 12);
    memcpy(rc + 0x24, far_max, 12);
    assert(!nmesh_tile_wanted(rc)); /* between the boxes, the gap the union spans */
    memcpy(rc + 0x18, near_min, 12);
    memcpy(rc + 0x24, near_max, 12);
    assert(nmesh_tile_wanted(rc));
    memcpy(rc + 0x18, edge_min, 12);
    memcpy(rc + 0x24, edge_max, 12);
    assert(nmesh_tile_wanted(rc)); /* a tile's width around a box */
    /* Without the merge (coalesce 0) or another front ID nothing moves. */
    memcpy(params, boxes[1], 32);
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    nmesh_b.async = 1;
    nmesh_coalesce(cache, 0xb2, params);
    assert(!nmesh_b.merged && nmesh_b.members == 1 && test_nma_deletes == 2);
    memcpy(params, boxes[0], 32);
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    nmesh_model.coalesce = 0;
    nmesh_coalesce(cache, 0xa1, params);
    assert(!nmesh_b.merged && nmesh_b.members == 1);
    nmesh_model.coalesce = 1;
    free(node[0]);
    free(node[1]);
    DeleteCriticalSection((CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK));
    memset(&nmesh_b, 0, sizeof(nmesh_b));
}
/* The IDs that wait in X4's four sets and in its rebuild list (owned.h). */
static void test_nmesh_waiting(void) {
    static __attribute__((aligned(16))) unsigned char cache[0x400], nodes[4][0x30], list[2][0x20];
    uint64_t ids[8] = {0};
    unsigned char where[8];
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    InitializeCriticalSection(lock);
    assert(!nmesh_waiting(cache, ids, where, 8));
    void *at[4], *head = list[0], *behind = list[1];
    for (unsigned i = 0; i < 4; i++) {
        const uint64_t id = 1ull << i;
        at[i] = nodes[i];
        memcpy(nodes[i] + NMESH_NODE_KEY, &id, 8);
    }
    /* The second set has three, the last has one. */
    memcpy(cache + NMESH_SETS + 0x40 + 8, &at[0], 8);
    memcpy(nodes[0] + NMESH_NODE_LEFT, &at[1], 8);
    memcpy(nodes[0] + NMESH_NODE_RIGHT, &at[2], 8);
    memcpy(cache + NMESH_SETS + 0xc0 + 8, &at[3], 8);
    /* The list has one behind its head. */
    const uint64_t last = 16;
    memcpy(list[1] + 0x10, &last, 8);
    memcpy(cache + NMESH_LIST, &head, 8);
    memcpy(list[0], &head, 8);
    assert(nmesh_waiting(cache, ids, where, 8) == 4 && ids[0] + ids[1] + ids[2] + ids[3] == 15 &&
           where[0] == 1 && where[2] == 1 && where[3] == 3 && ids[3] == 8);
    memcpy(list[0], &behind, 8);
    memcpy(list[1], &head, 8);
    assert(nmesh_waiting(cache, ids, where, 8) == 5 && ids[4] == 16 &&
           where[4] == NMESH_IN_LIST);
    assert(nmesh_waiting(cache, ids, where, 2) == 2 && !nmesh_waiting(cache, ids, where, 0));
    DeleteCriticalSection(lock);
}
#ifdef X4_RUST_BRIDGE
/* One number of the plans every PC asks for (in_turn.h nmesh_lane_number): the same where X4 takes the same ones in the same order,
 * whatever its trees look like and whatever this PC has of its own. */
static void test_nmesh_lane(void) {
    static __attribute__((aligned(16))) unsigned char cache[0x400], nodes[4][0x30];
    static const uint64_t id[4] = {0x901, 0x902, 0x903, 0xb01}; /* the last one is this PC's own */
    const uint64_t other = 0x904;
    void *at[4], *none = NULL;
    unsigned char *root = cache + NMESH_SETS + 0x40 + 8;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    const nmesh_build before = nmesh_b;
    const nmesh_exists_fn owned = nmesh_is_owned, shared = nmesh_is_shared;
    InitializeCriticalSection(lock);
    nmesh_is_owned = test_nmesh_is_owned;
    nmesh_is_shared = test_nmesh_is_shared;
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    assert(nmesh_lane_number(cache) == 1 && !nmesh_asides);
    for (unsigned i = 0; i < 4; i++) {
        at[i] = nodes[i];
        memcpy(nodes[i] + NMESH_NODE_KEY, &id[i], 8);
    }
    /* The second one above the first and the third; then the first, the second and the third in a chain. */
    memcpy(root, &at[1], 8);
    memcpy(nodes[1] + NMESH_NODE_LEFT, &at[0], 8);
    memcpy(nodes[1] + NMESH_NODE_RIGHT, &at[2], 8);
    const uint64_t number = nmesh_lane_number(cache);
    assert(number > 1);
    memcpy(root, &at[0], 8);
    memcpy(nodes[0] + NMESH_NODE_RIGHT, &at[1], 8);
    memcpy(nodes[1] + NMESH_NODE_LEFT, &none, 8);
    assert(nmesh_lane_number(cache) == number);
    memcpy(nodes[2] + NMESH_NODE_KEY, &other, 8);
    assert(nmesh_lane_number(cache) != number);
    memcpy(nodes[2] + NMESH_NODE_KEY, &id[2], 8);
    /* One of this PC's own has no part in it, waiting or in hand. */
    memcpy(nodes[2] + NMESH_NODE_RIGHT, &at[3], 8);
    nmesh_b.active = 1;
    nmesh_b.id = 0xb02;
    assert(nmesh_lane_number(cache) == number);
    /* One of everybody's in hand has: which one, and since when. */
    nmesh_b.id = 0x901;
    nmesh_b.take = 5;
    nmesh_b.release = 15;
    const uint64_t in_hand = nmesh_lane_number(cache);
    nmesh_b.take = 6;
    const uint64_t later = nmesh_lane_number(cache);
    assert(in_hand != number && later != number && later != in_hand);
    /* Taken as this PC's own, of a sector that is handed over since: never the same twice. */
    nmesh_b.id = 0xb81;
    nmesh_b.owned = 1;
    nmesh_b.t0.QuadPart = 7;
    const uint64_t own = nmesh_lane_number(cache);
    nmesh_b.t0.QuadPart = 8;
    assert(nmesh_lane_number(cache) != own);
    nmesh_b.shared = 1;
    const uint64_t of_all = nmesh_lane_number(cache);
    nmesh_b.t0.QuadPart = 9;
    assert(nmesh_lane_number(cache) == of_all && of_all != number);
    nmesh_b.owned = nmesh_b.shared = 0;
    /* One less, and the same ones in another set. */
    nmesh_b.active = 0;
    memcpy(nodes[1] + NMESH_NODE_RIGHT, &none, 8);
    assert(nmesh_lane_number(cache) != number);
    memcpy(nodes[1] + NMESH_NODE_RIGHT, &at[2], 8);
    memcpy(root, &none, 8);
    memcpy(root + 0x40, &at[0], 8);
    assert(nmesh_lane_number(cache) != number);
    nmesh_b = before;
    nmesh_is_owned = owned;
    nmesh_is_shared = shared;
    DeleteCriticalSection(lock);
}
#endif
/* X4's four sets and the tree of what is wanted, each a chain to the right, as X4's request and its erase leave them (in_turn.h). */
#define TEST_NTURN_MANY 345u /* that many waited at one time (owned.h NMESH_IDS) */
#define TEST_NTURN_ROOM (TEST_NTURN_MANY + 8u)
static __attribute__((aligned(16))) unsigned char test_nturn_cache[0x400],
        test_nturn_nodes[5][TEST_NTURN_ROOM][0x30], test_nturn_list[5][0x20];
static uint64_t test_nturn_ids[5][TEST_NTURN_ROOM];
static unsigned test_nturn_n[5];
static int32_t test_nturn_owner; /* some sector has an owner */
static int32_t test_nturn_has_owner(void) {
    return test_nturn_owner;
}
static unsigned char *test_nturn_tree(unsigned t) {
    return test_nturn_cache + (t < 4 ? NMESH_SETS + 0x40u * t : NMESH_WANTED);
}
static void test_nturn_link(unsigned t) {
    unsigned char *next = NULL;
    for (unsigned i = test_nturn_n[t]; i-- > 0;) {
        memcpy(test_nturn_nodes[t][i] + NMESH_NODE_KEY, &test_nturn_ids[t][i], 8);
        memcpy(test_nturn_nodes[t][i] + NMESH_NODE_RIGHT, &next, 8);
        next = test_nturn_nodes[t][i];
    }
    memcpy(test_nturn_tree(t) + 8, &next, 8);
}
static uint64_t test_nturn_erase(void *tree, const uint64_t *id) {
    for (unsigned t = 0; t < 5; t++) {
        for (unsigned i = 0; test_nturn_tree(t) == tree && i < test_nturn_n[t]; i++) {
            if (test_nturn_ids[t][i] == *id) {
                memmove(&test_nturn_ids[t][i], &test_nturn_ids[t][i + 1], (--test_nturn_n[t] - i) * 8u);
                test_nturn_link(t);
                return 1;
            }
        }
    }
    return 0;
}
static void test_nturn_put(unsigned t, uint64_t id) {
    unsigned i = test_nturn_n[t]++;
    assert(i + 1 < TEST_NTURN_ROOM);
    for (; i && test_nturn_ids[t][i - 1] > id; i--) {
        test_nturn_ids[t][i] = test_nturn_ids[t][i - 1];
    }
    test_nturn_ids[t][i] = id;
    test_nturn_link(t);
}
static uint64_t test_nturn_ask(void *cache, uint64_t id, unsigned char really, unsigned set) {
    assert(cache == test_nturn_cache && really == 1 && set < 4);
    for (unsigned t = 0; t < 5; t++) {
        test_nturn_erase(test_nturn_tree(t), &id);
    }
    test_nturn_put(set, id);
    test_nturn_put(4, id);
    return 0;
}
/* The rebuild list has these IDs, in this order. */
static void test_nturn_fill(const uint64_t *ids, unsigned n) {
    for (unsigned i = 0; i <= n; i++) {
        void *next = test_nturn_list[(i + 1) % (n + 1)], *prev = test_nturn_list[(i + n) % (n + 1)];
        memcpy(test_nturn_list[i], &next, 8);
        memcpy(test_nturn_list[i] + 8, &prev, 8);
        if (i) {
            memcpy(test_nturn_list[i] + 0x10, &ids[i - 1], 8);
        }
    }
    void *head = test_nturn_list[0];
    const uint64_t size = n;
    memcpy(test_nturn_cache + NMESH_LIST, &head, 8);
    memcpy(test_nturn_cache + NMESH_LIST_SIZE, &size, 8);
}
static int test_nturn_is(const uint64_t *ids, unsigned n) {
    const unsigned char *node = *(unsigned char **)test_nturn_list[0], *before = test_nturn_list[0];
    if (*(const uint64_t *)(test_nturn_cache + NMESH_LIST_SIZE) != n) {
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        if (*(const uint64_t *)(node + 0x10) != ids[i] || *(unsigned char *const *)(node + 8) != before) {
            return 0;
        }
        before = node;
        node = *(unsigned char *const *)node;
    }
    return node == test_nturn_list[0] && *(unsigned char **)(test_nturn_list[0] + 8) == before;
}
/* As X4's side answers (receipt.h): what lies in a sector with an owner is left out, and so is not there for the receipt; nor is
 * it when that sector has opened. */
static int test_nturn_exists(uint64_t id) {
    return test_nmesh_exists(id) && !test_nmesh_is_owned(id) && id != test_nmesh_opened;
}
static void test_nturn_hold(uint64_t id, unsigned kind) {
    EnterCriticalSection(&nmesh_lock);
    nmesh_held = id != 0;
    nmesh_held_id = id;
    nmesh_held_kind = kind;
    LeaveCriticalSection(&nmesh_lock);
}
/* The admission of step `tick`: this client's own report, and what the other of the two says. */
static void test_nturn_agree(uint64_t tick, const char *other) {
    char own[16], pay[32], rc[32];
    assert(nmesh_report_text(own, sizeof(own)) == 8);
    snprintf(pay, sizeof(pay), "%s,%s", own, other);
    assert(nmesh_agree_text(tick, 2, pay, 0, rc, sizeof(rc)));
}
static const char *test_nma_hex(uint64_t step, char *out);
/* 'apart' (in_turn.h): everybody's plans wait on every PC until none has another in hand, then go on until there is none any more.
 * THE FAULT, docks19-walk, step 902: one was in hand, everybody's were asked for, and the join stood 13 seconds until it was
 * built. */
static void test_nmesh_common_turn(void) {
    const int agreed = nmesh_agreed;
    const uint64_t joined = nmesh_join_tick, common = 0x101, handed = 0xb85, own = 0xb01, rebuild = 0x105;
    const uint64_t mixed[2] = {0x105, 0xb06}, own_list[1] = {0xb06};
    const uint64_t t = 5000, late = t + 100, admissions = nmesh_agree_admissions, reports = nmesh_agree_reports;
    const unsigned silent = nmesh_agree_silent;
    char hex[16];
    uint64_t ready[GATE_CLIENTS_MAX];
    uint8_t slots_seen[GATE_CLIENTS_MAX];
    memcpy(ready, nmesh_slot_ready, sizeof(ready));
    memcpy(slots_seen, nmesh_slot_seen, sizeof(slots_seen));
    nmesh_agreed = NMESH_APART;
    nmesh_has_owner = test_nturn_has_owner;
    nmesh_is_shared = test_nmesh_is_shared;
    test_nturn_owner = 1;
    nmesh_common_run = 1;
    nmesh_join_tick = t;
    test_nturn_fill(NULL, 0);
    /* No plan of everybody's: this PC has its own. */
    nmesh_in_turn(test_nturn_cache, t);
    assert(!nmesh_common_run && !nmesh_shut);
    test_nturn_ask(test_nturn_cache, own, 1, 1);
    nmesh_in_turn(test_nturn_cache, t);
    assert(!nmesh_asides && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == own);
    /* It is in hand as one of everybody's is asked for, a rebuild of everybody's, and one of a sector that is handed over: they wait,
     * and so does what this PC wants for itself. No join has to wait for the one in hand. */
    test_nturn_hold(own, NMESH_K_GENERATE);
    test_nturn_ask(test_nturn_cache, common, 1, 1);
    test_nturn_ask(test_nturn_cache, handed, 1, 0);
    test_nturn_fill(mixed, 2);
    assert(nmesh_common_waits_native(test_nturn_cache, 0));
    nmesh_in_turn(test_nturn_cache, t + 1);
    nmesh_join_tick = t + 1;
    assert(nmesh_shut == t + 1 && nmesh_shuts == 1 && nmesh_asides == 4 && !test_nturn_n[0] && !test_nturn_n[1]);
    /* For one in a set and a rebuild. */
    assert(nmesh_shut_by.step == t + 1 && nmesh_shut_by.many == 2 && nmesh_shut_by.set == 1);
    assert(test_nturn_is(NULL, 0) && test_nturn_n[3] == 1 && !nmesh_common_waits_native(test_nturn_cache, 0));
    /* The other PC has none in hand. This one says that it has: nothing goes on. */
    test_nturn_agree(t + 2, test_nma_hex(t + 1, hex));
    assert(!nmesh_opens);
    nmesh_in_turn(test_nturn_cache, t + 2);
    nmesh_join_tick = t + 2;
    assert(nmesh_shut == t + 1 && nmesh_asides == 4);
    /* It is out; what the other one said before the step they wait since does not count, nor that it has one in hand. */
    test_nturn_erase(test_nturn_tree(3), &own);
    test_nturn_hold(0, 0);
    memset(nmesh_slot_ready, 0, sizeof(nmesh_slot_ready));
    test_nturn_agree(t + 3, test_nma_hex(t, hex));
    assert(!nmesh_opens);
    test_nturn_agree(t + 3, test_nma_hex((t + 2) | NMESH_HOLDS, hex));
    assert(!nmesh_opens && nmesh_slot_ready[1] == t + 2);
    test_nturn_agree(t + 4, test_nma_hex(t + 3, hex));
    assert(nmesh_opens);
    nmesh_in_turn(test_nturn_cache, t + 4);
    assert(!nmesh_shut && nmesh_common_run && test_nturn_n[1] == 1 && test_nturn_ids[1][0] == common);
    assert(test_nturn_is(&rebuild, 1) && nmesh_asides == 2 && !test_nturn_n[0]);
    assert(nmesh_shut_steps == 3 && nmesh_shut_most == 3 && !nmesh_shut_capped);
    /* One more of everybody's during the run goes on at once, and the others wait until none is in hand either. */
    test_nturn_fill(NULL, 0);
    test_nturn_erase(test_nturn_tree(1), &common);
    test_nturn_hold(common, NMESH_K_GENERATE);
    nmesh_in_turn(test_nturn_cache, t + 5);
    assert(nmesh_common_run && !nmesh_shut && nmesh_asides == 2);
    test_nturn_hold(0, 0);
    nmesh_in_turn(test_nturn_cache, t + 6);
    assert(!nmesh_common_run && !nmesh_shut && test_nturn_n[0] == 1 && test_nturn_ids[0][0] == handed);
    assert(nmesh_asides == 1 && test_nturn_is(NULL, 0)); /* the sector's go before this PC's own */
    test_nturn_erase(test_nturn_tree(0), &handed);
    nmesh_in_turn(test_nturn_cache, t + 7);
    assert(!nmesh_asides && test_nturn_is(own_list, 1));
    test_nturn_fill(NULL, 0);
    /* A PC that never says it: they go on all the same, in the same step everywhere. */
    test_nturn_ask(test_nturn_cache, common, 1, 2);
    nmesh_in_turn(test_nturn_cache, late);
    assert(nmesh_shut == late && nmesh_shuts == 2 && !test_nturn_n[2]);
    nmesh_in_turn(test_nturn_cache, late + NMESH_AGREE_CAP - 1);
    assert(nmesh_shut == late && !test_nturn_n[2]);
    nmesh_in_turn(test_nturn_cache, late + NMESH_AGREE_CAP);
    assert(!nmesh_shut && nmesh_shut_capped == 1 && test_nturn_n[2] == 1 && nmesh_common_run);
    test_nturn_erase(test_nturn_tree(2), &common);
    nmesh_in_turn(test_nturn_cache, late + NMESH_AGREE_CAP + 1);
    assert(!nmesh_common_run);
    /* No sector has an owner any more, as when somebody joins: nothing waits. */
    test_nturn_ask(test_nturn_cache, common, 1, 2);
    nmesh_in_turn(test_nturn_cache, late + 2000);
    assert(nmesh_shut && nmesh_asides == 1);
    test_nturn_owner = 0;
    nmesh_in_turn(test_nturn_cache, late + 2001);
    assert(!nmesh_shut && nmesh_common_run && !nmesh_asides && test_nturn_n[2] == 1 && nmesh_shut_capped == 1);
    test_nturn_erase(test_nturn_tree(2), &common);
    /* Some sector has an owner again while it is in hand: it was taken during the run, on every PC, and the run goes on for it. */
    test_nturn_hold(common, NMESH_K_GENERATE);
    test_nturn_owner = 1;
    nmesh_in_turn(test_nturn_cache, late + 2002);
    assert(nmesh_common_run && !nmesh_own_in_hand);
    test_nturn_hold(0, 0);
    nmesh_in_turn(test_nturn_cache, late + 2003);
    assert(!nmesh_common_run);
    /* This PC's own is in hand as no sector has an owner, and still when one has: the other PCs have none in hand, and no run. */
    test_nturn_hold(own, NMESH_K_GENERATE);
    test_nturn_owner = 0;
    nmesh_in_turn(test_nturn_cache, late + 2004);
    assert(nmesh_common_run && nmesh_own_in_hand == own);
    test_nturn_owner = 1;
    nmesh_in_turn(test_nturn_cache, late + 2005);
    assert(!nmesh_common_run && !nmesh_shut);
    test_nturn_hold(0, 0);
    nmesh_in_turn(test_nturn_cache, late + 2006);
    assert(!nmesh_own_in_hand);
    /* THE FAULT, shipped83, step 1,608: more of this PC's own wait than there was room for, one is in hand, and one of everybody's is
     * asked for. All are set aside: no join has to wait for the one in hand, nor for any other. */
    for (uint64_t i = 0; i < TEST_NTURN_MANY; i++) {
        test_nturn_ask(test_nturn_cache, (i / 0x80u + 1) * 0x1000u + 0xb00u + i % 0x80u, 1, (unsigned)i % 4u);
    }
    nmesh_in_turn(test_nturn_cache, late + 2007);
    assert(nmesh_asides == TEST_NTURN_MANY - 1 && test_nturn_n[3] == 1);
    test_nturn_hold(test_nturn_ids[3][0], NMESH_K_GENERATE);
    test_nturn_ask(test_nturn_cache, common, 1, 2);
    nmesh_in_turn(test_nturn_cache, late + 2008);
    assert(nmesh_shut == late + 2008 && nmesh_asides == TEST_NTURN_MANY && !nmesh_aside_full);
    assert(test_nturn_n[3] == 1 && !test_nturn_n[2] && !nmesh_common_waits_native(test_nturn_cache, 0));
    test_nturn_hold(0, 0);
    memset(test_nturn_n, 0, sizeof(test_nturn_n));
    for (unsigned set = 0; set < 5; set++) {
        test_nturn_link(set);
    }
    nmesh_shut = nmesh_own_in_hand = 0;
    /* No room: it stays where it is, and that is counted. */
    nmesh_asides = NMESH_IDS;
    assert(!nmesh_set_aside(0x777, 0, NMESH_OWN, NULL) && nmesh_aside_full == 1);
    nmesh_asides = 0;
    nmesh_aside_full = 0;
    nmesh_common_run = 1;
    nmesh_shuts = nmesh_shut_steps = nmesh_shut_most = nmesh_shut_capped = 0;
    nmesh_set_asides = nmesh_asides_back = nmesh_asides_dropped = 0;
    memcpy(nmesh_slot_ready, ready, sizeof(ready));
    memcpy(nmesh_slot_seen, slots_seen, sizeof(slots_seen));
    memset(nmesh_slot_holds, 0, sizeof(nmesh_slot_holds));
    nmesh_opens = 0;
    nmesh_agree_admissions = admissions;
    nmesh_agree_reports = reports;
    nmesh_agree_silent = silent;
    nmesh_agreed = agreed;
    nmesh_has_owner = NULL;
    nmesh_is_shared = NULL;
    nmesh_join_tick = joined;
}
#ifdef X4_RUST_BRIDGE
static int32_t test_nturn_put_off; /* what waits in a sector that is handed over waits for its opening */
static int32_t test_nturn_rests(void) {
    return test_nturn_put_off;
}
/* The PCs have other plans of a sector that is handed over (in_turn.h). THE FAULT, near21-fly-shot, step 2,060: 76 waited on
 * one PC and 88 on the other, and they came in other steps on each PC for 1,500 steps. */
static void test_nmesh_put_off(void) {
    const int agreed = nmesh_agreed;
    const uint64_t own = 0xb01, no_key = 0xb85, odd = 0xb86, listed[2] = {0xb88, 0xb87},
                   sorted[2] = {0xb87, 0xb88};
    uint64_t ids[8], marks[8], step = 9000;
    world_identity_entry *const identities = world_identities;
    const LONG64 count = world_identity_count;
    const LONG sealed = world_identity_sealed;
    world_identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*world_identities));
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    for (uint64_t id = odd; id <= listed[0]; id++) {
        assert(world_identity_record(id, id + 0x70000));
    }
    nmesh_agreed = NMESH_APART;
    nmesh_has_owner = test_nturn_has_owner;
    nmesh_is_shared = test_nmesh_is_shared;
    nmesh_handed_rests = test_nturn_rests;
    test_nturn_owner = 1;
    test_nturn_put_off = 0;
    /* As before: they go in X4's own order, and this PC's own after them. */
    test_nturn_fill(listed, 2);
    test_nturn_ask(test_nturn_cache, no_key, 1, 1);
    test_nturn_ask(test_nturn_cache, odd, 1, 0);
    test_nturn_ask(test_nturn_cache, own, 1, 1);
    nmesh_in_turn(test_nturn_cache, step++);
    assert(nmesh_asides == 1 && test_nturn_n[0] == 1 && test_nturn_n[1] == 1 && test_nturn_is(listed, 2));
    /* They wait, the rebuilds in the order of their keys; this PC's own does not wait for them. */
    test_nturn_put_off = 1;
    nmesh_in_turn(test_nturn_cache, step++);
    assert(nmesh_asides == 4 && !test_nturn_n[0] && !test_nturn_n[1] && test_nturn_is(NULL, 0));
    assert(test_nturn_n[3] == 1 && test_nturn_ids[3][0] == own);
    assert(nmesh_aside[2].id == sorted[0] && nmesh_aside[3].id == sorted[1]);
    /* The row that is told: without this PC's own, and what has no key has no number. */
    assert(nmesh_row_of(test_nturn_cache, ids, marks, 8) == 4 && ids[0] == odd && ids[1] == no_key);
    assert(ids[2] == sorted[0] && ids[3] == sorted[1] && !marks[1]);
    assert(marks[0] && marks[2] && marks[3] && marks[0] != marks[2] && marks[2] != marks[3]);
    assert(nmesh_row_of(test_nturn_cache, ids, marks, 2) == 2);
    const uint64_t mark = marks[0];
    nmesh_aside[0].set = 2;
    assert(nmesh_row_of(test_nturn_cache, ids, marks, 8) == 4 && marks[0] && marks[0] != mark);
    nmesh_aside[0].set = 0;
    /* One the others do not have goes at once, before this PC's own. */
    nmesh_hurry(&odd, 1);
    nmesh_in_turn(test_nturn_cache, step++);
    assert(nmesh_nhurried == 1 && test_nturn_n[0] == 1 && test_nturn_ids[0][0] == odd && !test_nturn_n[3]);
    assert(nmesh_asides == 4 && nmesh_row_of(test_nturn_cache, ids, marks, 8) == 3 && ids[0] == no_key);
    test_nturn_erase(test_nturn_tree(0), &odd);
    nmesh_in_turn(test_nturn_cache, step++);
    assert(!nmesh_nhurried && nmesh_asides == 3 && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == own);
    /* What is in hand as the row is told is no part of it, and hurries. */
    test_nturn_ask(test_nturn_cache, odd, 1, 0);
    test_nturn_hold(odd, NMESH_K_GENERATE);
    assert(nmesh_row_of(test_nturn_cache, ids, marks, 8) == 3 && nmesh_nhurried == 1 && nmesh_is_hurried(odd));
    test_nturn_hold(0, 0);
    test_nturn_erase(test_nturn_tree(0), &odd);
    /* The sector opens: the rest goes on. */
    test_nturn_put_off = 0;
    nmesh_in_turn(test_nturn_cache, step++);
    assert(test_nturn_n[1] == 1 && test_nturn_ids[1][0] == no_key && test_nturn_is(sorted, 2));
    assert(nmesh_asides == 1 && nmesh_aside[0].id == own && !nmesh_nhurried);
    test_nturn_erase(test_nturn_tree(1), &no_key);
    test_nturn_fill(NULL, 0);
    nmesh_asides = 0;
    nmesh_common_run = 1;
    nmesh_agreed = agreed;
    nmesh_has_owner = nmesh_handed_rests = NULL;
    nmesh_is_shared = NULL;
    free(world_identities);
    world_identities = identities;
    world_identity_count = count;
    world_identity_sealed = sealed;
}
#endif
/* A plan stands aside behind one of everybody's, and its sector opens. THE FAULT, with the switch off: X4 wanted it still, and nobody
 * made it. Now it goes back into the set it was in. One that X4 wants no longer does not. */
static void test_nturn_opens(void) {
    const uint64_t dropped = nmesh_asides_dropped, lost = nmesh_asides_lost, back = nmesh_asides_back,
                   opened = nmesh_asides_opened, common = 0x101, own = 0xb03;
    const int off = nmesh_opened_off;
    nmesh_is_there = test_nmesh_exists;
    for (unsigned turn = 0; turn < 3; turn++) { /* nobody wants it; X4 does, with the switch off, and without */
        const unsigned wants = turn > 0, goes = turn > 1;
        nmesh_opened_off = !goes;
        test_nturn_ask(test_nturn_cache, common, 1, 1);
        test_nturn_ask(test_nturn_cache, own, 1, 2);
        nmesh_in_turn(test_nturn_cache, 1);
        assert(nmesh_asides == 1 && nmesh_aside[0].id == own && !test_nturn_n[2]);
        if (!wants) {
            test_nturn_erase(test_nturn_tree(4), &own);
        }
        test_nmesh_opened = own;
        nmesh_in_turn(test_nturn_cache, 1);
        test_nmesh_opened = 0;
        assert(!nmesh_asides && test_nturn_n[1] == 1);
        assert(test_nturn_n[2] == goes && (!goes || test_nturn_ids[2][0] == own));
        assert(nmesh_asides_dropped == dropped + (goes ? 2 : turn + 1) && nmesh_asides_lost == lost + wants);
        assert(nmesh_asides_opened == opened + goes && nmesh_asides_back == back + goes);
        test_nturn_erase(test_nturn_tree(1), &common);
    }
    test_nturn_erase(test_nturn_tree(2), &own);
    nmesh_opened_off = off;
    nmesh_asides_back = back;
    nmesh_is_there = NULL;
}
/* A plan of everybody's in a sector that had an owner, asked for while this PC has one of its own in hand. THE FAULT, walkin633,
 * step 5,956, with the switch off: it stayed in X4's set, to be taken as soon as this PC's own was done, in another step on each PC. Now
 * it waits until nobody has one in hand, and goes back on every PC in one step. */
static void test_nturn_reopened(void) {
    const int agreed = nmesh_agreed, off = nmesh_reopened_off;
    const uint64_t joined = nmesh_join_tick, common = 0x101, own = 0xb01, t = 7000, runs = nmesh_shuts,
                   steps = nmesh_shut_steps, most = nmesh_shut_most, reports = nmesh_agree_reports,
                   admissions = nmesh_agree_admissions, aside = nmesh_set_asides, back = nmesh_asides_back,
                   opened = nmesh_asides_opened, reopened = nmesh_shut_reopened;
    const unsigned silent = nmesh_agree_silent;
    const nmesh_exists_fn exists = nmesh_exists;
    uint64_t ready[GATE_CLIENTS_MAX];
    uint8_t slots_seen[GATE_CLIENTS_MAX];
    char hex[16];
    memcpy(ready, nmesh_slot_ready, sizeof(ready));
    memcpy(slots_seen, nmesh_slot_seen, sizeof(slots_seen));
    nmesh_agreed = NMESH_APART;
    nmesh_has_owner = test_nturn_has_owner;
    nmesh_exists = test_nturn_exists;
    nmesh_is_there = test_nmesh_exists;
    test_nturn_owner = 1;
    test_nmesh_opened = common;
    test_nturn_fill(NULL, 0);
    for (unsigned turn = 0; turn < 2; turn++) {
        nmesh_reopened_off = !turn;
        nmesh_common_run = 0;
        nmesh_shut = nmesh_own_in_hand = 0;
        test_nturn_hold(0, 0);
        nmesh_in_turn(test_nturn_cache, t);
        test_nturn_hold(own, NMESH_K_REGENERATE);
        nmesh_in_turn(test_nturn_cache, t);
        test_nturn_ask(test_nturn_cache, common, 1, 1);
        nmesh_in_turn(test_nturn_cache, t + 1);
        if (!turn) {
            assert(nmesh_turn_of(common) == NMESH_GONE && nmesh_shuts == runs);
            assert(test_nturn_n[1] == 1 && !nmesh_asides);
            /* With the switch on a join would wait for this PC's own in front of it, but not while nobody has a sector. */
            assert(!nmesh_common_waits_native(test_nturn_cache, 0));
            nmesh_reopened_off = 0;
            assert(nmesh_common_waits_native(test_nturn_cache, 0));
            test_nturn_owner = 0;
            assert(!nmesh_common_waits_native(test_nturn_cache, 0));
            test_nturn_owner = 1;
            test_nturn_erase(test_nturn_tree(1), &common);
        }
    }
    nmesh_join_tick = t + 1;
    assert(nmesh_turn_of(common) == NMESH_COMMON && nmesh_shut == t + 1 && nmesh_shuts == runs + 1);
    assert(!test_nturn_n[1] && nmesh_asides == 1 && nmesh_shut_reopened == reopened + 1);
    test_nturn_hold(0, 0);
    nmesh_join_tick = t + 3;
    test_nturn_agree(t + 4, test_nma_hex(t + 3, hex));
    assert(nmesh_opens);
    nmesh_in_turn(test_nturn_cache, t + 4);
    assert(!nmesh_shut && nmesh_common_run && !nmesh_asides && test_nturn_n[1] == 1);
    test_nturn_erase(test_nturn_tree(1), &common);
    test_nturn_erase(test_nturn_tree(4), &common);
    test_nmesh_opened = 0;
    test_nturn_owner = 0;
    nmesh_common_run = 1;
    nmesh_opens = 0;
    nmesh_shuts = runs;
    nmesh_shut_steps = steps;
    nmesh_shut_most = most;
    nmesh_agree_reports = reports;
    nmesh_agree_admissions = admissions;
    nmesh_agree_silent = silent;
    nmesh_set_asides = aside;
    nmesh_asides_back = back;
    nmesh_asides_opened = opened;
    nmesh_shut_reopened = reopened;
    memcpy(nmesh_slot_ready, ready, sizeof(ready));
    memcpy(nmesh_slot_seen, slots_seen, sizeof(slots_seen));
    memset(nmesh_slot_holds, 0, sizeof(nmesh_slot_holds));
    nmesh_reopened_off = off;
    nmesh_agreed = agreed;
    nmesh_exists = exists;
    nmesh_is_there = NULL;
    nmesh_has_owner = NULL;
    nmesh_join_tick = joined;
}
/* This PC's own plans wait until none of everybody's does, then go one by one through the last set (in_turn.h). The thread is
 * parked, nmesh_is_owned is the test's: 0xb00..0xbff are this PC's own. */
static void test_nmesh_in_turn(void) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(test_nturn_cache + NMESH_LIST_LOCK);
    const nmesh_exists_fn exists = nmesh_exists;
    const uint64_t held_id = nmesh_held_id, mixed[4] = {0xb05, 0x105, 0xb06, 0x106},
                   sorted[4] = {0x105, 0x106, 0xb05, 0xb06}, in_hand[3] = {0xb05, 0x105, 0x106};
    assert(!nmesh_held && nmesh_mode == NMESH_ASYNC && !nmesh_asides);
    InitializeCriticalSection(lock);
    nmesh_exists = test_nturn_exists;
    nmesh_ask_call = test_nturn_ask;
    nmesh_erase_call = test_nturn_erase;
    test_nturn_fill(NULL, 0);
    test_nturn_ask(test_nturn_cache, 0xb01, 1, 2);
    test_nturn_ask(test_nturn_cache, 0x101, 1, 1);
    test_nturn_ask(test_nturn_cache, 0xb02, 1, 0);
    test_nturn_ask(test_nturn_cache, 0x102, 1, 2);
    test_nturn_ask(test_nturn_cache, 0xb03, 1, 3);
    /* X4's thread is on its way: nothing is moved. */
    EnterCriticalSection(&nmesh_lock);
    assert(nmesh_stands_locked());
    const int state = nmesh_tstate;
    nmesh_tstate = NS_NATIVE;
    LeaveCriticalSection(&nmesh_lock);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(!nmesh_asides && nmesh_aside_skipped == 1 && test_nturn_n[0] == 1 && test_nturn_n[3] == 1);
    EnterCriticalSection(&nmesh_lock);
    nmesh_tstate = state;
    LeaveCriticalSection(&nmesh_lock);
    /* Everybody's stay as they are, the others are set aside. */
    nmesh_in_turn(test_nturn_cache, 1);
    assert(nmesh_asides == 3 && nmesh_set_asides == 3 && !test_nturn_n[0] && test_nturn_n[1] == 1 &&
           test_nturn_n[2] == 1 && test_nturn_ids[2][0] == 0x102 && !test_nturn_n[3]);
    /* One is asked for again: it is there once. */
    test_nturn_ask(test_nturn_cache, 0xb03, 1, 1);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(nmesh_asides == 3 && nmesh_set_asides == 3 && test_nturn_n[1] == 1);
    /* Everybody's are built: the most urgent goes back, into the last set, and is alone there until it is built. */
    const uint64_t common[2] = {0x101, 0x102};
    test_nturn_erase(test_nturn_tree(1), &common[0]);
    test_nturn_erase(test_nturn_tree(2), &common[1]);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(nmesh_asides == 2 && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == 0xb02);
    assert(nmesh_asides_back == 1 && !nmesh_asides_dropped);
    test_nturn_hold(0xb02, NMESH_K_GENERATE);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(nmesh_asides == 2 && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == 0xb02);
    /* The next one is wanted no longer when its turn comes, and the last goes back. */
    test_nturn_erase(test_nturn_tree(3), &test_nturn_ids[3][0]);
    test_nturn_hold(0, 0);
    const uint64_t left = 0xb03;
    test_nturn_erase(test_nturn_tree(4), &left);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(!nmesh_asides && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == 0xb01);
    assert(nmesh_asides_back == 2 && nmesh_asides_dropped == 1);
    test_nturn_erase(test_nturn_tree(3), &test_nturn_ids[3][0]);
    /* One of a sector that is about to be everybody's stays where it is, and this PC's own wait for it. */
    nmesh_is_shared = test_nmesh_is_shared;
    test_nturn_ask(test_nturn_cache, 0xb85, 1, 2);
    test_nturn_ask(test_nturn_cache, 0xb01, 1, 1);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(nmesh_asides == 1 && !test_nturn_n[1] && test_nturn_n[2] == 1 && test_nturn_ids[2][0] == 0xb85);
    test_nturn_erase(test_nturn_tree(2), &test_nturn_ids[2][0]);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(!nmesh_asides && test_nturn_n[3] == 1 && test_nturn_ids[3][0] == 0xb01);
    test_nturn_erase(test_nturn_tree(3), &test_nturn_ids[3][0]);
    nmesh_is_shared = NULL;
    test_nturn_opens();
    /* Rebuilds: this PC's own are out of the list while one of everybody's waits, but for the one in hand, and then come back all at
     * once; with none of everybody's nothing moves. */
    test_nturn_fill(mixed, 4);
    nmesh_in_turn(test_nturn_cache, 1);
    assert(test_nturn_is(sorted, 2) && nmesh_asides == 2 && nmesh_aside[0].node == test_nturn_list[1]);
    unsigned char *last = nmesh_aside[1].node;
    nmesh_in_turn(test_nturn_cache, 2);
    assert(test_nturn_is(sorted, 2) && nmesh_asides == 2 && last == test_nturn_list[3]);
    void *empty = test_nturn_list[0];
    const uint64_t none = 0;
    memcpy(test_nturn_list[0], &empty, 8);
    memcpy(test_nturn_list[0] + 8, &empty, 8);
    memcpy(test_nturn_cache + NMESH_LIST_SIZE, &none, 8);
    nmesh_in_turn(test_nturn_cache, 3);
    assert(test_nturn_is(sorted + 2, 2) && !nmesh_asides);
    test_nturn_fill(mixed, 4);
    test_nturn_hold(0xb05, NMESH_K_REGENERATE);
    nmesh_in_turn(test_nturn_cache, 4);
    assert(test_nturn_is(in_hand, 3) && nmesh_asides == 1);
    test_nturn_hold(0, 0);
    nmesh_asides = 0;
    test_nturn_fill(sorted + 2, 2);
    nmesh_in_turn(test_nturn_cache, 5);
    assert(test_nturn_is(sorted + 2, 2) && !nmesh_asides);
    test_nmesh_common_turn();
    test_nturn_reopened();
#ifdef X4_RUST_BRIDGE
    test_nmesh_put_off();
#endif
    nmesh_ask_call = NULL;
    nmesh_erase_call = NULL;
    nmesh_exists = exists;
    nmesh_held_id = held_id;
    nmesh_set_asides = nmesh_aside_skipped = nmesh_asides_back = nmesh_asides_dropped = 0;
    DeleteCriticalSection(lock);
}
/* A report of the step `step`, and what this client is through with. */
static const char *test_nma_hex(uint64_t step, char *out) {
    snprintf(out, 9, "%02x%02x%02x%02x", (unsigned)(step & 0xffu), (unsigned)(step >> 8 & 0xffu),
             (unsigned)(step >> 16 & 0xffu), (unsigned)(step >> 24 & 0xffu));
    return out;
}
static uint64_t test_nma_through(void) {
    EnterCriticalSection(&nmesh_lock);
    const uint64_t step = nmesh_through_locked();
    LeaveCriticalSection(&nmesh_lock);
    return step;
}
static void test_nma_hold_now(int is_held) {
    if (is_held) {
        ResetEvent(test_nma_hold);
    }
    InterlockedExchange(&test_nma_hold_armed, is_held);
    if (!is_held) {
        SetEvent(test_nma_hold);
    }
}
/* 'apart' (agreed.h): the PCs ask for different plans, a PC that has none says so, and no step waits for a plan. THE FAULT,
 * docks14-walk, step 930: a plan was released at T + K, and the step stood ten seconds until it was built. */
static void test_nav_mesh_apart(uint64_t at) {
    char rep[16], own[16], rc[32], pay[40], status[2048];
    nmesh_installed = 0;
    assert(nmesh_set_release(NMESH_APART) && nmesh_agreed == NMESH_APART);
    nmesh_installed = 1;
    assert(nmesh_set_release(NMESH_APART) && !nmesh_set_release(1) && !nmesh_set_release(0));
    assert(nmesh_status(status, sizeof(status)) && strstr(status, " release_mode=apart "));
    const uint64_t stalls = nmesh_stalls, agreed = nmesh_agreements, capped = nmesh_agree_capped;
    const uint64_t shared = nmesh_shared_builds, late = nmesh_shared_late;
    const LONG made = test_nma_npub;
    /* Nothing is in hand: this client says it is through with every step. */
    test_nma_join(at);
    assert(!nmesh_ag_take && test_nma_through() == at && nmesh_report_text(rep, sizeof(rep)) == 8 &&
           !strcmp(rep, test_nma_hex(at, own)));
    /* Its plan takes longer than T + K: it is through with the step before, and no join waits. */
    test_nma_geoms[0x9b1] = test_nma_geoms[0xb04] = test_nma_geoms[0xb84] = 4;
    test_nma_hold_now(1);
    test_nmesh_request(0x9b1, 0);
    test_nma_join(at + 1);
    const uint64_t k = nmesh_b.k;
    assert(nmesh_ag_take == at + 1 && k > 1 && nmesh_b.release == at + 1 + NMESH_AGREE_CAP);
    test_nma_join(at + 2);
    assert(test_nma_through() == at);
    /* Slots 2 and 3 have nothing of it and are through with its step, this one is not. */
    snprintf(pay, sizeof(pay), "%s,%s,%s", test_nma_hex(at, rep), test_nma_hex(at + 1, own),
             test_nma_hex(at + 2, rc));
    assert(nmesh_agree_text(at + 3, 3, pay, 0, rc, sizeof(rc)) && nmesh_ag_take == at + 1);
    test_nma_join(at + 2 + k);
    assert(test_nma_npub == made && nmesh_stalls == stalls && test_nma_through() == at);
    test_nma_hold_now(0);
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    assert(test_nma_through() == at + 2 + k && nmesh_report_text(rep, sizeof(rep)) == 8);
    snprintf(pay, sizeof(pay), "%s,,", rep);
    assert(nmesh_agree_text(at + 3 + k, 3, pay, 0, rc, sizeof(rc)) && nmesh_b.release == at + 3 + k &&
           nmesh_agreements == agreed + 1);
    test_nma_join(at + 3 + k);
    assert(test_nma_npub == made + 1 && test_nma_pub[made % 64].id == 0x9b1 &&
           test_nma_pub[made % 64].join_tick == at + 3 + k && nmesh_stalls == stalls);
    /* One of a sector this client alone works out is nobody else's: it holds no report up. */
    const uint64_t alone = at + 10 + k;
    test_nma_hold_now(1);
    test_nmesh_request(0xb04, 0);
    test_nma_join(alone);
    assert(nmesh_b.owned && !nmesh_b.shared && !nmesh_ag_take && test_nma_through() == alone);
    test_nma_hold_now(0);
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    test_nma_join(alone + 1);
    assert(test_nma_npub == made + 2 && nmesh_stalls == stalls && nmesh_agreements == agreed + 1);
    /* One of a sector that is about to be everybody's is agreed on like those of everybody's. */
    const uint64_t shut = alone + 10;
    test_nma_hold_now(1);
    test_nmesh_request(0xb84, 0);
    test_nma_join(shut);
    assert(nmesh_b.owned && nmesh_b.shared == 1 && nmesh_ag_take == shut &&
           nmesh_b.release == shut + NMESH_AGREE_CAP && nmesh_shared_builds == shared + 1);
    test_nma_join(shut + k + 1);
    assert(test_nma_npub == made + 2 && test_nma_through() == shut - 1);
    test_nma_hold_now(0);
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    test_nma_hex(shut, own);
    snprintf(pay, sizeof(pay), "%s,%s,%s", own, own, own);
    assert(nmesh_agree_text(shut + k + 2, 3, pay, 0, rc, sizeof(rc)) && nmesh_b.release == shut + k + 2);
    /* The cache's thread lets it out before the join has looked: it was built in time, so it is no late one. */
    const nmesh_asked nothing = {0, 0, 0, 0, 0, 0};
    EnterCriticalSection(&nmesh_lock);
    nmesh_tstate = NS_RELEASING;
    assert(!nmesh_owned_locked(shut + k + 2, &nothing));
    assert(nmesh_shared_late == late && nmesh_b.shared == 1 && nmesh_b.release == shut + k + 2);
    nmesh_tstate = NS_RELEASE_WAIT;
    LeaveCriticalSection(&nmesh_lock);
    test_nma_join(shut + k + 2);
    assert(test_nma_npub == made + 3);
    assert(test_nma_pub[(made + 2) % 64].id == 0xb84);
    assert(test_nma_pub[(made + 2) % 64].join_tick == shut + k + 2);
    assert(nmesh_stalls == stalls);
    assert(nmesh_shared_late == late);
    assert(nmesh_agree_capped == capped && nmesh_agreements == agreed + 2);
    /* One this client had in hand as its own when its sector was handed over: agreed on from that step on, and the sector may open with
     * it in hand. THE FAULT, docks19-walk, step 902: X4 keeps it in its set until it is built, so it was one of everybody's
     * that waited behind itself, and the join stood 13 seconds. */
    const uint64_t over = shut + k + 10, handed = nmesh_handed, first = nmesh_owned_first;
    test_nma_hold_now(1);
    test_nmesh_request(0xb04, 0);
    test_nma_join(over);
    assert(nmesh_b.owned && !nmesh_b.shared && test_nma_through() == over);
    test_nmesh_handed = 0xb04;
    test_nma_join(over + 3);
    assert(nmesh_b.shared == 1 && nmesh_handed == handed + 1 && nmesh_b.take == over);
    assert(nmesh_b.from == over + 3 && nmesh_ag_take == over + 3 && test_nma_through() == over + 2);
    assert(nmesh_b.release == over + 3 + NMESH_AGREE_CAP);
    test_nmesh_handed = 0;
    test_nmesh_opened = 0xb04;
    test_nma_join(over + 5);
    assert(test_nma_npub == made + 3 && nmesh_stalls == stalls && nmesh_b.shared == 1);
    test_nma_hold_now(0);
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    test_nma_hex(over + 5, own);
    assert(test_nma_through() == over + 5);
    snprintf(pay, sizeof(pay), "%s,%s,%s", own, own, own);
    assert(nmesh_agree_text(over + 6, 3, pay, 0, rc, sizeof(rc)) && nmesh_b.release == over + 6);
    test_nma_join(over + 6);
    assert(test_nma_npub == made + 4 && test_nma_pub[(made + 3) % 64].id == 0xb04);
    assert(test_nma_pub[(made + 3) % 64].join_tick == over + 6 && nmesh_stalls == stalls);
    assert(nmesh_owned_first == first && nmesh_agreements == agreed + 3);
    test_nmesh_opened = 0;
    /* One the others have already, in a sector that opens before it is built here: this client's join waits for it. */
    const uint64_t last = over + 10;
    HANDLE held = test_nma_hold_until(last + 2);
    test_nmesh_request(0xb84, 0);
    test_nma_join(last);
    assert(nmesh_b.id == 0xb84 && nmesh_b.shared == 1);
    nmesh_hurried[nmesh_nhurried++] = 0xb84;
    test_nma_join(last + 1);
    assert(test_nma_npub == made + 4 && nmesh_stalls == stalls);
    test_nmesh_opened = 0xb84;
    test_nma_join(last + 2);
    test_nma_released(held);
    assert(test_nma_npub == made + 5 && test_nma_pub[(made + 4) % 64].join_tick == last + 2);
    /* One plan and one wait, however often that join looked. */
    assert(nmesh_stalls == stalls + 1);
    assert(nmesh_owned_first == first + 1);
    assert(nmesh_shared_late == late + 1);
    assert(!nmesh_ag_take);
    test_nmesh_opened = 0;
    nmesh_hurried_left(NULL, 0);
    assert(!nmesh_nhurried);
}
static uint64_t test_nma_ask(void *cache, uint64_t id, unsigned char really, unsigned set) {
    (void)cache;
    (void)id;
    (void)really;
    (void)set;
    assert(!"it goes back by its turn");
    return 0;
}
/* This client's own is in hand, a long one, when a sector is handed over and the plans of that one are asked for: it is left off,
 * and theirs is taken in the step it is asked for. THE FAULT, steer402-0587, step 6,480: a station's plan of 390 tiles was in
 * hand, and the join stood 16.3 seconds until it was built. */
static void test_nav_mesh_left_off(uint64_t at) {
    char status[2048], rc[32];
    const LONG made = test_nma_npub, tiles = test_nma_made;
    const uint64_t cuts = nmesh_cuts, first = nmesh_owned_first, receipt = nmesh_receipt;
    nmesh_ask_call = test_nma_ask;
    test_nma_geoms[0xb05] = test_nma_geoms[0xb85] = 4;
    InterlockedExchange(&test_nma_long_id, 0xb05);
    test_nmesh_request(0xb05, 0);
    test_nma_join(at);
    assert(nmesh_b.id == 0xb05 && nmesh_b.owned && !nmesh_b.shared && nmesh_b.release > at + 1);
    test_nma_join(at + 1);
    TEST_NMESH_UNTIL(test_nma_made == tiles + 1);
    assert(test_nma_npub == made && nmesh_cuts == cuts && !nmesh_asides);
    /* Not while another one that was left off is not set aside yet: that one would be lost. */
    const nmesh_asked behind = {0, 0, 0, 0, 1, 1};
    EnterCriticalSection(&nmesh_lock);
    const uint64_t release = nmesh_b.release, steps = nmesh_b.k;
    nmesh_cut_id = 0xb06;
    assert(!nmesh_owned_locked(at + 1, &behind) && nmesh_b.release == at + 1 && !nmesh_b.is_left);
    nmesh_cut_id = 0;
    nmesh_b.release = release;
    nmesh_b.k = steps;
    nmesh_owned_first = first;
    LeaveCriticalSection(&nmesh_lock);
    test_nmesh_request(0xb85, 0);
    test_nma_join(at + 2);
    InterlockedExchange(&test_nma_long_id, 0);
    /* One tile was made. X4 got the plan for nobody, and the other sector's was taken in this step. */
    assert(test_nma_made == tiles + 1);
    assert(test_nma_npub == made + 1);
    assert(!test_nma_pub[made % 64].id);
    assert(nmesh_b.id == 0xb85 && nmesh_b.take == at + 2 && nmesh_b.shared == 1 && !nmesh_b.is_left);
    assert(nmesh_cuts == cuts + 1 && nmesh_owned_first == first + 1 && nmesh_receipt == receipt);
    /* It waits for its next turn, behind all others of this client's own. */
    assert(nmesh_asides == 1 && nmesh_aside[0].id == 0xb05 && nmesh_aside[0].set == NMESH_LAST_SET);
    assert(nmesh_aside[0].kind == NMESH_OWN && !nmesh_aside[0].node && !nmesh_cut_id);
    assert(nmesh_status(status, sizeof(status)) && strstr(status, " plans_left=1 "));
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    assert(nmesh_agree_text(at + 3, 3, ",,", 7, rc, sizeof(rc)));
    assert(nmesh_window_at(at + 3));
    test_nma_join(at + 3);
    nmesh_win_on = 0;
    assert(test_nma_npub == made + 2 && test_nma_pub[(made + 1) % 64].id == 0xb85);
    /* One that is built by then goes out as ever: in the join it was taken in, when it is built so fast, or in the next. */
    test_nmesh_request(0xb05, 0);
    test_nma_join(at + 10);
    TEST_NMESH_UNTIL(test_nma_npub == made + 3 || nmesh_tstate == NS_RELEASE_WAIT);
    test_nmesh_request(0xb85, 0);
    test_nma_join(at + 11);
    assert(test_nma_npub == made + 3 && test_nma_pub[(made + 2) % 64].id == 0xb05);
    assert(nmesh_b.id == 0xb85 && nmesh_b.take == at + 11 && nmesh_cuts == cuts + 1);
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    assert(nmesh_window_at(at + 12));
    test_nma_join(at + 12);
    nmesh_win_on = 0;
    nmesh_asides = 0;
    nmesh_ask_call = NULL;
}
static void test_nav_mesh_async(void) {
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    DWORD saved_ui = ui_thread;
    unsigned saved_hz = gate_tick_hz;
    const nmesh_model_t saved_model = nmesh_model;
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 100;
    ui_thread = GetCurrentThreadId();
    gate_tick_hz = 60;
    test_nav_mesh_async_units();
    InitializeCriticalSection(&test_nmesh_queue_lock);
    InitializeCriticalSection(&test_nmesh_mark_lock);
    test_nmesh_wake = CreateSemaphoreW(NULL, 0, 1024, NULL);
    assert(test_nmesh_wake);
    memset(test_nmesh_cache, 0, sizeof(test_nmesh_cache));
    test_nmesh_cache[NMESH_RUN_FLAG] = 1;
    test_nmesh_head = test_nmesh_tail = 0;
    test_nmesh_counts();
    InitializeCriticalSection((CRITICAL_SECTION *)(void *)(test_nmesh_cache + NMESH_MAP_LOCK));
    InitializeCriticalSection((CRITICAL_SECTION *)(void *)(test_nmesh_cache + NMESH_LIST_LOCK));
    /* The published map holds one record (ID 0x921) with its navmesh and lock. */
    memset(test_nma_record, 0, sizeof(test_nma_record));
    memset(test_nma_node, 0, sizeof(test_nma_node));
    {
        void *nav = &test_nma_navmesh, *rec = test_nma_record, *root = test_nma_node;
        const uint64_t key = 0x921;
        memcpy(test_nma_record, &nav, 8);
        InitializeCriticalSection((CRITICAL_SECTION *)(void *)(test_nma_record + NMESH_RECORD_LOCK));
        memcpy(test_nma_node + 0x20, &key, 8);
        memcpy(test_nma_node + 0x28, &rec, 8);
        memcpy(test_nmesh_cache + NMESH_MAP + 8, &root, 8);
    }
    nmesh_installed = 1;
    nmesh_tls = test_nmesh_tls;
    nmesh_gather_call = test_nma_gather;
    nmesh_publish_call = test_nma_publish;
    nmesh_tile_call = test_nma_tile;
    nmesh_post_call = test_nma_post;
    nmesh_tile_ref_call = test_nma_ref;
    nmesh_tile_remove_call = test_nma_remove;
    nmesh_tile_add_call = test_nma_add;
    nmesh_free_call = test_nma_free;
    nmesh_delete_call = test_nma_delete;
    nmesh_app_flags = &test_nma_flags;
    test_nma_flags = 0;
    nmesh_model = (nmesh_model_t){0, 16666, 0, 100, 0, 100, 0, 1, 0};
    /* The probe arms again after a UI reload: the same model is accepted while
     * installed, another is refused. */
    {
        nmesh_model_t keep = nmesh_model;
        assert(nmesh_set_model("0:16666:0:100:0:100:0:1", 23) && !memcmp(&keep, &nmesh_model, sizeof(keep)));
        assert(!nmesh_set_model("0:16666:0:150:0:100:0:1", 23) && !memcmp(&keep, &nmesh_model, sizeof(keep)));
    }
    double native_time = -7.5;
    memcpy(test_nmesh_tls_block + NMESH_TLS_TIME, &native_time, 8);
    InterlockedExchange(&test_nmesh_async_fakes, 1);
    InterlockedExchange(&test_nma_work_ms, 0);
    InterlockedExchange(&test_nmesh_stop, 0);
    InterlockedExchange(&test_nmesh_busy_id, 0);
    InterlockedExchange(&test_nmesh_debounce, 0);
    InterlockedExchange(&test_nmesh_slow, 0);
    InterlockedExchange(&test_nmesh_unpatched, 0);
    test_nmesh_mark_count = 0;
    test_nma_restart();
    HANDLE builder = CreateThread(NULL, 0, test_nmesh_builder, NULL, 0, NULL);
    assert(builder);
    char text[512];
    /* The first join closes the builds (nothing asked for). */
    test_nma_join(100);
    assert(nmesh_closed && nmesh_joins == 1);
    /* K = 3, a build held until join 104 has opened: join 101 takes it and returns while it builds
     * (snapshot inside 101; it could not return otherwise), joins 102 and 103 see a build not due, join
     * 104 waits for the rest (a stall) and publishes it there, at 104's time; the loop's erase and its
     * next wait are inside 104 as well. */
    test_nma_geoms[0x901] = 3;
    InterlockedExchange(&test_nma_work_ms, 0);
    HANDLE releaser = test_nma_hold_until(104);
    stats.issued = 101;
    test_nmesh_request(0x901, 0);
    TEST_NMESH_WAIT(nmesh_gated >= 1);
    Sleep(20);
    assert(!test_nma_npub && !test_nmesh_built_count && nmesh_gated >= 1);
    test_nma_join(101);
    EnterCriticalSection(&nmesh_lock);
    assert(nmesh_b.active && nmesh_b.id == 0x901 && nmesh_b.take == 101 && nmesh_b.k == 3 &&
           nmesh_b.release == 104 && nmesh_b.snapped && nmesh_b.geoms == 3 && nmesh_tstate == NS_BACKGROUND &&
           nmesh_b.est_us == 3u * 16666u && nmesh_closed);
    LeaveCriticalSection(&nmesh_lock);
    test_nma_join(102);
    test_nma_join(103);
    assert(!test_nma_npub && nmesh_joins == 4);
    test_nma_join(104);
    test_nma_released(releaser);
    assert(test_nma_npub == 1 && test_nma_pub[0].id == 0x901 && test_nma_pub[0].join_tick == 104 &&
           test_nma_pub[0].in_join && test_nma_pub[0].tls_time == 52.0 &&
           test_nma_pub[0].record_time == 52.0);
    assert(nmesh_stalls == 1 && nmesh_stall_us > 0 && test_nmesh_head == test_nmesh_tail && !nmesh_held &&
           !nmesh_busy_now && nmesh_receipt_builds == 1 && nmesh_join_builds == 1 && !nmesh_free_builds &&
           nmesh_async_builds == 1);
    assert(nmesh_row_text(0, text, sizeof(text)));
    printf("nav mesh async row: %s\n", text);
    assert(nmesh_row_text(0, text, sizeof(text)) && strstr(text, "tick=104 kind=generate ") &&
           strstr(text, " joined=1 time=404a000000000000 ") && strstr(text, " take=101 async=1 ") &&
           strstr(text, " k=3 ") && strstr(text, " geoms=3 ") && !strstr(text, " stall_us=0 "));
    {
        double back;
        memcpy(&back, test_nmesh_tls_block + NMESH_TLS_TIME, 8);
        assert(back == native_time);
    }
    char receipt[64];
    assert(nmesh_frame_text(receipt, sizeof(receipt)) && !strncmp(receipt, "NMESH_A1:", 9) &&
           strstr(receipt, ":1:"));
    /* K = 5 with no work: ready at once, it waits for 110 (no stall). */
    test_nma_geoms[0x902] = 5;
    InterlockedExchange(&test_nma_work_ms, 0);
    test_nmesh_request(0x902, 0);
    test_nma_join(105);
    for (uint64_t t = 106; t < 110; t++) {
        test_nma_join(t);
    }
    TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
    assert(test_nma_npub == 1);
    test_nma_join(110);
    assert(test_nma_npub == 2 && test_nma_pub[1].join_tick == 110 && test_nma_pub[1].tls_time == 55.0 &&
           nmesh_stalls == 1);
    assert(nmesh_row_text(1, text, sizeof(text)) && strstr(text, "tick=110 ") && strstr(text, " take=105 ") &&
           strstr(text, " stall_us=0 ") && !strstr(text, " wait_us=0 "));
    /* Two at once: the second is taken at the first's release (one build at a time:
     * X4's build lock), K from there. */
    test_nma_geoms[0x911] = 2;
    test_nma_geoms[0x912] = 1;
    test_nmesh_request(0x911, 0);
    test_nmesh_request(0x912, 0);
    test_nma_join(111);
    assert(nmesh_b.id == 0x911 && nmesh_b.release == 113);
    test_nma_join(112);
    assert(test_nma_npub == 2);
    test_nma_join(113);
    assert(test_nma_npub == 3 && test_nma_pub[2].id == 0x911 && test_nma_pub[2].join_tick == 113);
    assert(nmesh_b.active && nmesh_b.id == 0x912 && nmesh_b.take == 113 && nmesh_b.release == 114);
    test_nma_join(114);
    assert(test_nma_npub == 4 && test_nma_pub[3].id == 0x912 && test_nma_pub[3].join_tick == 114 &&
           test_nmesh_head == test_nmesh_tail);
    /* A rebuild: its tiles are made in the background and held (the rebuild swaps nothing), then at its
     * release swapped into the record the map holds, in X4's order (ref, remove, add; a refused tile freed),
     * and its event posted at the release's time. */
    test_nma_geoms[0x921] = 2;
    test_nmesh_request(0x921, 1);
    test_nma_join(115);
    TEST_NMESH_UNTIL(test_nma_made == 3 && nmesh_b.kept == 3);
    assert(!test_nma_nops && !test_nma_nposts);
    test_nma_join(116);
    assert(!test_nma_nops && !test_nma_nposts);
    test_nma_join(117);
    assert(test_nma_nops == 9 && test_nma_nposts == 1 && test_nma_posts[0].id == 0x921 &&
           test_nma_posts[0].time == 58.5 && test_nma_posts[0].join_tick == 117 &&
           test_nma_posts[0].in_join && test_nma_frees == 1 && nmesh_tiles_swapped == 2 &&
           nmesh_tiles_failed == 1);
    for (int i = 0; i < 9; i++) {
        assert(test_nma_ops[i].op == 1 + i % 3 && test_nma_ops[i].join_tick == 117 &&
               (test_nma_ops[i].op == 3 || test_nma_ops[i].x == i / 3));
    }
    assert(nmesh_row_text(4, text, sizeof(text)) && strstr(text, "tick=117 kind=regenerate ") &&
           strstr(text, " take=115 ") && strstr(text, " tiles=3 kept=3 "));
    /* K = 0 (no parts): built inside its join, as in 'sync'. */
    test_nma_geoms[0x931] = 0;
    test_nmesh_request(0x931, 0);
    test_nma_join(118);
    assert(test_nma_npub == 5 && test_nma_pub[4].join_tick == 118 && nmesh_async_inline == 1 &&
           test_nmesh_head == test_nmesh_tail);
    /* A hot join's window from 122: what is in flight then is released at 122 (flushed), what is taken from
     * 122 to 132 is built inside its join. */
    test_nma_geoms[0x941] = 5;
    test_nmesh_request(0x941, 0);
    test_nma_join(120);
    assert(nmesh_b.release == 125);
    assert(nmesh_window_at(122) && nmesh_win_on && nmesh_win_from == 122 && nmesh_win_until == 132);
    test_nma_join(121);
    assert(test_nma_npub == 5);
    test_nma_join(122);
    assert(test_nma_npub == 6 && test_nma_pub[5].id == 0x941 && test_nma_pub[5].join_tick == 122 &&
           nmesh_flushed == 1);
    test_nma_geoms[0x942] = 4;
    test_nmesh_request(0x942, 0);
    test_nma_join(123);
    assert(test_nma_npub == 7 && test_nma_pub[6].join_tick == 123 && nmesh_async_inline == 2);
    test_nma_geoms[0x943] = 4;
    test_nmesh_request(0x943, 0);
    nmesh_win_on = 0;
    test_nma_join(133);
    assert(nmesh_b.release == 137);
    for (uint64_t t = 134; t <= 137; t++) {
        test_nma_join(t);
    }
    assert(test_nma_npub == 8 && test_nma_pub[7].join_tick == 137);
    /* Zero-tile, zero-geometry no-op regenerate: logged in NAV_MESH_ROW, excluded from NMESH_A1 receipt. */
    {
        char before_receipt[64], after_receipt[64];
        const uint64_t builds_before = nmesh_receipt_builds, hash_before = nmesh_receipt;
        const LONG64 rows_before = nmesh_rows;
        assert(nmesh_frame_text(before_receipt, sizeof(before_receipt)));
        test_nma_geoms[0x944] = 0;
        InterlockedExchange(&test_nma_skip_tiles, 1);
        test_nmesh_request(0x944, 1);
        test_nma_join(138);
        InterlockedExchange(&test_nma_skip_tiles, 0);
        assert(nmesh_rows == rows_before + 1 && nmesh_receipt_builds == builds_before &&
               nmesh_receipt == hash_before && nmesh_frame_text(after_receipt, sizeof(after_receipt)) &&
               !strcmp(before_receipt, after_receipt));
        assert(nmesh_row_text((uint64_t)rows_before, text, sizeof(text)) &&
               strstr(text, "kind=regenerate ") && strstr(text, " joined=1 ") &&
               strstr(text, " tiles=0 ") && strstr(text, " geoms=0 "));
    }
    /* A deferral as in 'sync': a busy ID is held at its join, built at the next one it is not busy at. */
    InterlockedExchange(&test_nmesh_busy_id, 0x971);
    test_nma_geoms[0x971] = 0;
    test_nmesh_request(0x971, 0);
    Sleep(10);
    test_nma_join(138);
    assert(nmesh_held && nmesh_held_id == 0x971 && nmesh_held_deferred >= 1 && test_nma_npub == 8);
    InterlockedExchange(&test_nmesh_busy_id, 0);
    test_nma_join(139);
    assert(test_nma_npub == 9 && test_nma_pub[8].join_tick == 139);
    /* The receipt names the model: another model (or 'sync') is another receipt from the first tick. */
    char a[64], b[64];
    assert(nmesh_frame_text(a, sizeof(a)));
    nmesh_model.safety_pct = 150;
    assert(nmesh_frame_text(b, sizeof(b)) && strcmp(a, b));
    nmesh_model.safety_pct = 100;
    nmesh_mode = NMESH_SYNC;
    assert(nmesh_frame_text(b, sizeof(b)) && !strncmp(b, "NMESH_1:", 8));
    nmesh_mode = NMESH_ASYNC;
    {
        char status[2048];
        assert(nmesh_status(status, sizeof(status)) && strstr(status, "mode=async ") &&
               strstr(status, " thread=parked ") && strstr(status, " flushed=1 ") &&
               strstr(status, " failures=0"));
    }
    /* Escapes. Open for good (a stop) while a build waits for its release: it
     * publishes at once, outside a join. */
    test_nma_geoms[0x951] = 16;
    test_nmesh_request(0x951, 0);
    test_nma_join(140);
    assert(nmesh_b.release == 156);
    Sleep(20);
    nmesh_open_builds();
    test_nmesh_settle();
    assert(test_nma_npub == 10 && test_nma_pub[9].id == 0x951 && !test_nma_pub[9].in_join && !nmesh_held &&
           !nmesh_failures);
    /* The world torn down (appStateFlags & 8) while a build waits: let go (X4's cache clear
     * takes the build lock it holds). */
    test_nma_restart();
    test_nma_join(149);
    test_nma_geoms[0x961] = 16;
    test_nmesh_request(0x961, 0);
    test_nma_join(150);
    assert(nmesh_b.release == 166);
    Sleep(20);
    test_nma_flags = 8;
    test_nmesh_settle();
    assert(test_nma_npub == 1 && !test_nma_pub[0].in_join && !strcmp(nmesh_stage, "reset") &&
           nmesh_failures == 1 && nmesh_resets == 1 && !nmesh_closed);
    assert(!nmesh_join_with(test_nmesh_cache, 151, 75.5, 1000)); /* failed: no further joins */
    test_nma_flags = 0;
    nmesh_failures = 0;
    nmesh_stage = "armed";
    /* The cache's shutdown while a build waits: let go, the module fails (shutdown). */
    test_nma_restart();
    test_nma_join(160);
    test_nma_geoms[0x962] = 16;
    test_nmesh_request(0x962, 0);
    test_nma_join(161);
    Sleep(20);
    test_nmesh_cache[NMESH_RUN_FLAG] = 0;
    test_nmesh_settle();
    assert(test_nma_npub == 1 && !strcmp(nmesh_stage, "shutdown") && nmesh_released == 1 &&
           nmesh_failures == 1);
    test_nmesh_cache[NMESH_RUN_FLAG] = 1;
    nmesh_failures = 0;
    nmesh_stage = "armed";
    /* A joiner: adopting the session's receipt opens its window from 0 to T + 10
     * (its catch-up inside its joins). */
    test_nma_restart();
    {
        const uint64_t terms[1] = {0x1234};
        assert(nmesh_join_adopt(0xabcdef, 7, terms, 1, 710) && nmesh_win_on && nmesh_win_from == 0 &&
               nmesh_win_until == 710);
    }
    test_nma_join(700);
    test_nma_geoms[0x981] = 9;
    test_nmesh_request(0x981, 0);
    test_nma_join(701);
    assert(test_nma_npub == 1 && test_nma_pub[0].join_tick == 701 && nmesh_receipt_builds == 8);
    /* The plan's event to the scripts: none for a plan the session had (0x982) and the catch-up built again; one for a
     * plan it did not have (0x983), for one without a key (0x984, all of those share a term), and for 0x982 when its
     * term is only used up or the catch-up is over. */
    {
        void *(*const table[1])(void *, unsigned) = {test_nma_slots_free};
        struct {
            const void *table;
            uint64_t two[2], owner, flag;
        } event = {table, {0, 0}, 0x982, 0};
        world_identity_entry *const identities = world_identities;
        const LONG64 count = world_identity_count;
        const LONG sealed = world_identity_sealed;
        const uint64_t none = nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, 0), WORLD_KEY_NONE),
                                        NMESH_K_GENERATE);
        uint64_t had[2] = {nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, 0x70982), WORLD_KEY_SAVED),
                                     NMESH_K_GENERATE),
                           none};
        if (had[0] > had[1]) {
            had[1] = had[0];
            had[0] = none;
        }
        world_identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*world_identities));
        assert(world_identities && offsetof(__typeof__(event), owner) == NMESH_SLOTS_OWNER);
        world_identity_count = 0;
        world_identity_sealed = 0;
        assert(world_identity_record(0x982, 0x70982) && world_identity_record(0x983, 0x70983));
        nmesh_slots_post_call = test_nma_slots_post;
        assert(nmesh_join_adopt(nmesh_receipt, nmesh_receipt_builds, had, 2, 711));
        assert(nmesh_slots_post(&event, &event, 350.5, 1) == 7 && test_nma_slots_posts == 1); /* not built yet */
        for (uint64_t id = 0x982; id <= 0x984; id++) {
            test_nma_geoms[id] = 1;
            test_nmesh_request(id, 0);
        }
        test_nma_join(702);
        assert(nmesh_skipped == 2 && nmesh_receipt_builds == 9); /* 0x983's build is new */
        assert(!nmesh_slots_post(&event, &event, 350.5, 1) && !nmesh_slots_post(&event, &event, 350.5, 1) &&
               test_nma_slots_posts == 1 && test_nma_slots_freed == 2 && nmesh_slots_quiet == 2);
        for (event.owner = 0x983; event.owner <= 0x984; event.owner++) {
            assert(nmesh_slots_post(&event, &event, 350.5, 1) == 7);
        }
        assert(test_nma_slots_posts == 3);
        event.owner = 0x982;
        const uint32_t at = had[0] == none;
        assert(nmesh_skip_used[at] == NMESH_SKIP_BUILT);
        nmesh_skip_used[at] = 1;
        assert(nmesh_slots_post(&event, &event, 350.5, 1) == 7 && test_nma_slots_posts == 4);
        nmesh_skip_used[at] = NMESH_SKIP_BUILT;
        event.flag = 1; /* a rebuilt plan: the session hears of it too */
        assert(offsetof(__typeof__(event), flag) == NMESH_SLOTS_AGAIN &&
               nmesh_slots_post(&event, &event, 350.5, 1) == 7 && test_nma_slots_posts == 5);
        nmesh_slots_kept = test_nma_slots_keep; /* one that waits for the other PCs is not posted, and not freed */
        assert(!nmesh_slots_post(&event, &event, 350.5, 1) && test_nma_slots_posts == 5 &&
               test_nma_slots_freed == 2);
        event.flag = 0; /* and one the session had is freed as before, it waits for nobody */
        assert(!nmesh_slots_post(&event, &event, 350.5, 1) && test_nma_slots_posts == 5 &&
               test_nma_slots_freed == 3);
        nmesh_slots_kept = NULL;
        test_nma_join(712);
        assert(nmesh_slots_post(&event, &event, 350.5, 1) == 7 && test_nma_slots_posts == 6 &&
               test_nma_slots_freed == 3);
        free(world_identities);
        world_identities = identities;
        world_identity_count = count;
        world_identity_sealed = sealed;
    }
    /* 'sim' poses: the gather of a build taken inside a join runs on the join's thread (this one), handed
     * over by the cache's thread; the build goes on as before (K from its snapshot, published at T + K). The
     * pose bit joins the model's hash. */
    {
        char before[64], after[64];
        assert(nmesh_frame_text(before, sizeof(before)));
        if (!nmesh_gq_wake) {
            nmesh_gq_wake = CreateEventW(NULL, FALSE, FALSE, NULL);
        }
        if (!nmesh_gq_done) {
            nmesh_gq_done = CreateEventW(NULL, FALSE, FALSE, NULL);
        }
        assert(nmesh_gq_wake && nmesh_gq_done);
        nmesh_pose_sim = 1;
        assert(nmesh_frame_text(after, sizeof(after)) && strncmp(before, after, 17));
        nmesh_win_on = 0;
        const uint64_t g0 = nmesh_gathers, pub0 = (uint64_t)test_nma_npub;
        test_nma_gather_thread = 0;
        test_nma_geoms[0x991] = 3;
        test_nmesh_request(0x991, 0);
        test_nma_join(720);
        assert(nmesh_gathers == g0 + 1 && test_nma_gather_thread == GetCurrentThreadId() &&
               nmesh_b.release == 723 && nmesh_b.geoms == 3);
        test_nma_join(721);
        test_nma_join(722);
        assert((uint64_t)test_nma_npub == pub0);
        test_nma_join(723);
        assert((uint64_t)test_nma_npub == pub0 + 1 && test_nma_pub[pub0].join_tick == 723 &&
               nmesh_gq.state == NMESH_GQ_NONE);
        /* Open for good (a stop): a build outside a join gathers on the cache's thread. */
        nmesh_open_builds();
        test_nma_gather_thread = 0;
        test_nma_geoms[0x992] = 0;
        test_nmesh_request(0x992, 0);
        test_nmesh_settle();
        assert(test_nma_gather_thread && test_nma_gather_thread != GetCurrentThreadId() &&
               nmesh_gathers == g0 + 1 && nmesh_gathers_native >= 1);
        nmesh_pose_sim = 0;
    }
    /* 'agreed' release (native_gate_nav_mesh_release): admission t, then join t, as the gate runs them. */
    {
        char rep[16], rc[32], before[64], after[64];
        test_nma_restart();
        nmesh_win_on = 0;
        assert(nmesh_frame_text(before, sizeof(before)));
        nmesh_agreed = 1;
        assert(nmesh_frame_text(after, sizeof(after)) &&
               strncmp(before, after, 17)); /* the bit joins the model's hash */
        assert(nmesh_set_release(1) && !nmesh_set_release(0) &&
               nmesh_agreed == 1); /* installed: the same rule only */
        test_nma_join(800);
        /* K = 4 from the model; released neither at 804 nor before every playing slot reported it built. */
        test_nma_geoms[0x9a1] = 4;
        InterlockedExchange(&test_nma_work_ms, 0);
        test_nmesh_request(0x9a1, 0);
        test_nma_join(801);
        EnterCriticalSection(&nmesh_lock);
        assert(nmesh_b.take == 801 && nmesh_b.release == 801 + NMESH_AGREE_CAP && nmesh_ag_take == 801 &&
               nmesh_b.snapped);
        LeaveCriticalSection(&nmesh_lock);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT && nmesh_ready_take == 801);
        assert(nmesh_report_text(rep, sizeof(rep)) == 8 &&
               !strcmp(rep, "21030000")); /* 801 = 0x321, u32 little endian */
        assert(nmesh_agree_text(802, 3, ",,", 0, rc, sizeof(rc)) && !strcmp(rc, "NMA_1"));
        test_nma_join(802);
        assert(nmesh_agree_text(803, 3, "21030000,,", 0, rc, sizeof(rc)));
        test_nma_join(803);
        assert(nmesh_agree_text(804, 3, ",21030000,", 0, rc, sizeof(rc)));
        test_nma_join(804); /* slot 1 kept; slot 3 not yet */
        assert(nmesh_agree_text(805, 3, ",,", 0, rc, sizeof(rc)));
        test_nma_join(805);
        assert(!test_nma_npub && nmesh_ag_take == 801 && !nmesh_agreements);
        /* Refused payloads change nothing: a short report, a non-hex one, one slot too many. */
        assert(!nmesh_agree_text(806, 3, "2103000,,", 0, rc, sizeof(rc)) &&
               !nmesh_agree_text(806, 3, "zz030000,,", 0, rc, sizeof(rc)) &&
               !nmesh_agree_text(806, 3, ",,,", 0, rc, sizeof(rc)) && nmesh_ag_take == 801);
        /* Slot 3 silent (the relay stands in): not waited for; released at the join of 806, no stall. */
        const uint64_t stalls0 = nmesh_stalls;
        assert(nmesh_agree_text(806, 3, ",,", 4, rc, sizeof(rc)));
        assert(nmesh_b.release == 806 && nmesh_b.k == 5 && !nmesh_ag_take && nmesh_agreements == 1 &&
               nmesh_agree_unheard == 1 && nmesh_agree_max_wait == 5);
        test_nma_join(806);
        assert(test_nma_npub == 1 && test_nma_pub[0].id == 0x9a1 && test_nma_pub[0].join_tick == 806 &&
               test_nma_pub[0].tls_time == 403.0 && nmesh_stalls == stalls0 &&
               !nmesh_report_text(rep, sizeof(rep)));
        char text[512];
        assert(nmesh_row_text(0, text, sizeof(text)) && strstr(text, "tick=806 ") &&
               strstr(text, " take=801 ") && strstr(text, " k=5 "));
        /* A slot's report of an earlier build covers no later one; every slot's
         * report of 807 releases it at 809. */
        test_nma_geoms[0x9a2] = 3;
        test_nmesh_request(0x9a2, 0);
        test_nma_join(807);
        assert(nmesh_ag_take == 807);
        assert(nmesh_agree_text(808, 3, ",,", 0, rc, sizeof(rc)));
        test_nma_join(808);
        assert(test_nma_npub == 1);
        /* every slot reports it: this client too, so only once its build is done
         * (else join 809 waits: a stall) */
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT && nmesh_ready_take == 807);
        assert(nmesh_agree_text(809, 3, "27030000,27030000,27030000", 0, rc, sizeof(rc)) &&
               nmesh_b.release == 809);
        test_nma_join(809);
        assert(test_nma_npub == 2 && test_nma_pub[1].join_tick == 809 && nmesh_agreements == 2 &&
               nmesh_agree_unheard == 1);
        /* Agreed while this client's build still works (a silent client's catch-up):
         * its join waits for it (a stall). */
        test_nma_geoms[0x9a3] = 2;
        HANDLE held = test_nma_hold_until(811);
        test_nmesh_request(0x9a3, 0);
        test_nma_join(810);
        assert(nmesh_agree_text(811, 3, "2a030000,2a030000,2a030000", 0, rc, sizeof(rc)) &&
               nmesh_b.release == 811);
        test_nma_join(811);
        test_nma_released(held);
        assert(test_nma_npub == 3 && test_nma_pub[2].join_tick == 811 && nmesh_stalls == stalls0 + 1 &&
               nmesh_agreements == 3);
        /* Nobody plays (every slot silent): nothing is agreed; the cap releases it at T + max(K, cap). */
        test_nma_geoms[0x9a4] = 2;
        test_nmesh_request(0x9a4, 0);
        test_nma_join(812);
        assert(nmesh_agree_text(813, 3, "2c030000,2c030000,2c030000", 7, rc, sizeof(rc)) &&
               nmesh_ag_take == 812 && nmesh_b.release == 812 + NMESH_AGREE_CAP);
        for (uint64_t t = 813; t < 812 + NMESH_AGREE_CAP; t++) {
            test_nma_join(t);
        }
        assert(test_nma_npub == 3);
        test_nma_join(812 + NMESH_AGREE_CAP);
        assert(test_nma_npub == 4 && test_nma_pub[3].join_tick == 812 + NMESH_AGREE_CAP &&
               nmesh_agree_capped == 1 && !nmesh_ag_take && nmesh_agreements == 3);
        /* A hot join's window releases a waiting build at its T (flushed), and what it takes
         * then is built inside its join. */
        const uint64_t w = 812 + NMESH_AGREE_CAP + 1;
        test_nma_geoms[0x9a5] = 3;
        test_nmesh_request(0x9a5, 0);
        test_nma_join(w);
        assert(nmesh_ag_take == w);
        assert(nmesh_window_at(w + 2));
        test_nma_join(w + 1);
        assert(test_nma_npub == 4);
        test_nma_join(w + 2);
        assert(test_nma_npub == 5 && test_nma_pub[4].join_tick == w + 2 && nmesh_agree_flushed == 1 &&
               !nmesh_ag_take);
        test_nma_geoms[0x9a6] = 3;
        test_nmesh_request(0x9a6, 0);
        test_nma_join(w + 3);
        assert(test_nma_npub == 6 && test_nma_pub[5].join_tick == w + 3 && !nmesh_ag_take);
        {
            char status[2048];
            assert(nmesh_status(status, sizeof(status)) && strstr(status, " release_mode=agreed agreed=3:") &&
                   strstr(status, " capped=1 flushed_agreed=1 unheard=1 ") && strstr(status, " failures=0"));
        }
        /* Test only, a slow client: its background build waits 2 s more before its release wait (and its
         * report); checked while it waits (2 s: room for a loaded machine). */
        InterlockedExchange(&nmesh_slow_ms, 2000);
        nmesh_win_on = 0;
        test_nma_geoms[0x9a7] = 2;
        test_nmesh_request(0x9a7, 0);
        test_nma_join(w + 20);
        TEST_NMESH_UNTIL(nmesh_slowed == 1);
        assert(nmesh_ag_take == w + 20 && nmesh_tstate != NS_RELEASE_WAIT &&
               !nmesh_report_text(rep, sizeof(rep)));
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        assert(nmesh_report_text(rep, sizeof(rep)) == 8);
        {
            char status[2048];
            assert(nmesh_status(status, sizeof(status)) && strstr(status, " slow=2000:1 "));
        }
        InterlockedExchange(&nmesh_slow_ms, 0);
        {
            char pay[32];
            snprintf(pay, sizeof(pay), "%s,,", rep);
            assert(nmesh_agree_text(w + 21, 3, pay, 6, rc, sizeof(rc)) && nmesh_b.release == w + 21);
        } /* slots 2 and 3 silent */
        test_nma_join(w + 21);
        assert(test_nma_npub == 7 && test_nma_pub[6].join_tick == w + 21);
        /* A plan of a sector one PC works out for all (owned.h): reported to nobody, out of the receipt, and released at the
         * first join at which it is built. */
        test_nmesh_waiting();
#ifdef X4_RUST_BRIDGE
        test_nmesh_lane();
#endif
        nmesh_is_owned = test_nmesh_is_owned;
        nmesh_common_waits = test_nmesh_common_waits;
        test_nmesh_in_turn();
        const uint64_t own = w + 30, receipt = nmesh_receipt, folded = nmesh_receipt_builds;
        const uint64_t stalls1 = nmesh_stalls;
        test_nma_geoms[0xb01] = 4;
        ResetEvent(test_nma_hold);
        InterlockedExchange(&test_nma_hold_armed, 1);
        test_nmesh_request(0xb01, 0);
        test_nma_join(own);
        test_nma_join(own + 1);
        assert(nmesh_b.owned && !nmesh_ag_take && nmesh_owned_builds == 1 && test_nma_npub == 7);
        InterlockedExchange(&test_nma_hold_armed, 0);
        SetEvent(test_nma_hold);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        assert(nmesh_ready_take < own && test_nma_npub == 7);
        test_nma_join(own + 2);
        assert(test_nma_npub == 8 && test_nma_pub[7].id == 0xb01 && test_nma_pub[7].join_tick == own + 2 &&
               nmesh_stalls == stalls1 && nmesh_agree_capped == 1 && !nmesh_owned_first);
        assert(nmesh_receipt == receipt && nmesh_receipt_builds == folded);
        /* One of everybody's behind it is taken in the step it is asked for, as where nobody had the other: the join waits
         * for that. */
        test_nma_geoms[0xb02] = test_nma_geoms[0x9a8] = 4;
        const uint64_t took = nmesh_took, took_sum = nmesh_took_sum;
        held = test_nma_hold_until(own + 4);
        test_nmesh_request(0xb02, 0);
        test_nma_join(own + 3);
        test_nmesh_request(0x9a8, 0);
        test_nma_join(own + 4);
        test_nma_released(held);
        assert(test_nma_npub == 9 && test_nma_pub[8].id == 0xb02 && test_nma_pub[8].join_tick == own + 4 &&
               nmesh_stalls == stalls1 + 1 && nmesh_owned_builds == 2 && nmesh_owned_first == 1);
        assert(nmesh_b.id == 0x9a8 && nmesh_b.take == own + 4 && nmesh_ag_take == own + 4 && nmesh_b.judged &&
               !nmesh_b.owned);
        /* It is counted with its step, and this PC's own before it is not. */
        assert(nmesh_took == took + 1 && nmesh_took_sum != took_sum && !nmesh_took_reopened);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT && nmesh_ready_take == own + 4);
        assert(nmesh_agree_text(own + 5, 3, ",,", 7, rc, sizeof(rc)) && nmesh_ag_take == own + 4);
        assert(nmesh_window_at(own + 5));
        test_nma_join(own + 5);
        assert(test_nma_npub == 10 && test_nma_pub[9].id == 0x9a8 && nmesh_receipt_builds == folded + 1);
        nmesh_win_on = 0;
        /* One of a sector that is about to be everybody's: built before, it is released at T + K all the same, as on every PC,
         * and stays out of the receipt. */
        nmesh_is_shared = test_nmesh_is_shared;
        const uint64_t shut = own + 10, folds = nmesh_receipt_builds, alone = nmesh_owned_builds;
        const uint64_t stalls2 = nmesh_stalls, first = nmesh_owned_first, agreed1 = nmesh_agreements;
        test_nma_geoms[0xb81] = test_nma_geoms[0xb82] = test_nma_geoms[0xb83] = test_nma_geoms[0x9a9] = 4;
        test_nmesh_request(0xb81, 0);
        test_nmesh_request(0xb82, 0);
        test_nma_join(shut);
        const uint64_t k = nmesh_b.k;
        assert(nmesh_b.id == 0xb81 && nmesh_b.owned && nmesh_b.shared && !nmesh_ag_take && k > 1 &&
               nmesh_b.release == shut + k && nmesh_shared_builds == 1);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        assert(nmesh_ready_take < shut && !nmesh_report_text(rep, sizeof(rep)));
        test_nma_join(shut + k - 1);
        assert(test_nma_npub == 10);
        /* The next one of that sector waited behind it and held no join up. */
        test_nma_join(shut + k);
        assert(test_nma_npub == 11 && test_nma_pub[10].id == 0xb81 &&
               test_nma_pub[10].join_tick == shut + k && nmesh_stalls == stalls2 &&
               nmesh_owned_first == first && !nmesh_shared_late);
        assert(nmesh_b.id == 0xb82 && nmesh_b.take == shut + k && nmesh_b.shared);
        /* One of everybody's still goes first behind it: it is taken in the step it is asked for. */
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        test_nmesh_request(0x9a9, 0);
        test_nma_join(shut + k + 1);
        assert(test_nma_npub == 12 && test_nma_pub[11].id == 0xb82 &&
               test_nma_pub[11].join_tick == shut + k + 1);
        assert(nmesh_b.id == 0x9a9 && nmesh_b.take == shut + k + 1 && !nmesh_b.owned && !nmesh_b.shared &&
               nmesh_ag_take == shut + k + 1);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        assert(nmesh_window_at(shut + k + 2));
        test_nma_join(shut + k + 2);
        assert(test_nma_npub == 13 && nmesh_receipt_builds == folds + 1);
        nmesh_win_on = 0;
        /* One that takes longer than K: the join waits, so that it is there in the same step as on the others. */
        const uint64_t last = shut + 40, stalls3 = nmesh_stalls;
        held = test_nma_hold_until(last + k);
        test_nmesh_request(0xb83, 0);
        test_nma_join(last);
        assert(nmesh_b.id == 0xb83 && nmesh_b.shared == 1 && nmesh_b.release == last + k);
        test_nma_join(last + k);
        test_nma_released(held);
        assert(test_nma_npub == 14 && test_nma_pub[13].id == 0xb83 &&
               test_nma_pub[13].join_tick == last + k && nmesh_shared_late == 1 &&
               nmesh_shared_builds == 3 && nmesh_stalls == stalls3 + 1);
        assert(nmesh_owned_builds == alone + 3 && nmesh_receipt_builds == folds + 1 &&
               nmesh_agreements == agreed1);
#ifdef X4_RUST_BRIDGE
        /* One the other PCs do not have so: released when it is built, and no join waits for it. */
        const uint64_t hurry = last + k + 2, stalls4 = nmesh_stalls;
        const uint64_t hurried[4] = {0xb81, 0xb81, 0xb01, 0x101}; /* the last two: this PC's own, and everybody's */
        ResetEvent(test_nma_hold);
        InterlockedExchange(&test_nma_hold_armed, 1);
        test_nmesh_request(0xb81, 0);
        test_nma_join(hurry);
        assert(nmesh_b.id == 0xb81 && nmesh_b.shared == 1 && nmesh_b.release == hurry + k);
        nmesh_hurry(hurried, 4);
        assert(nmesh_nhurried == 1 && nmesh_is_hurried(0xb81) && nmesh_turn_of(0xb81) == NMESH_HURRIES);
        test_nma_join(hurry + k);
        assert(test_nma_npub == 14 && nmesh_b.release == hurry + k + 1);
        nmesh_hurried_left(NULL, 0);
        assert(nmesh_nhurried == 1); /* it is in hand */
        InterlockedExchange(&test_nma_hold_armed, 0);
        SetEvent(test_nma_hold);
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        test_nma_join(hurry + k + 1);
        assert(test_nma_npub == 15 && test_nma_pub[14].id == 0xb81 && nmesh_shared_late == 1 &&
               nmesh_stalls == stalls4 && nmesh_shared_builds == 4 && !nmesh_hurried_out);
        nmesh_hurried_left(NULL, 0);
        assert(!nmesh_nhurried);
        test_nmesh_request(0xb82, 0);
        test_nma_join(hurry + k + 2);
        assert(nmesh_b.id == 0xb82 && nmesh_b.release == hurry + 2 * k + 2);
        nmesh_hurried[nmesh_nhurried++] = 0xb82;
        TEST_NMESH_UNTIL(nmesh_tstate == NS_RELEASE_WAIT);
        test_nma_join(hurry + k + 3);
        assert(test_nma_npub == 16 && test_nma_pub[15].join_tick == hurry + k + 3 && nmesh_hurried_out == 1);
        nmesh_hurried_left(NULL, 0);
        assert(!nmesh_nhurried);
#endif
        test_nav_mesh_apart(last + 3 * k + 10);
        test_nav_mesh_left_off(last + 20 * k + 200);
        nmesh_is_owned = nmesh_is_shared = NULL;
        nmesh_common_waits = NULL;
        nmesh_installed = 0;
        assert(nmesh_set_release(0) && !nmesh_agreed);
        nmesh_installed = 1;
        assert(!nmesh_agree_text(w + 4, 3, ",,", 0, rc, sizeof(rc)) &&
               !nmesh_report_text(rep, sizeof(rep))); /* 'model': no section */
    }
    nmesh_open_builds();
    InterlockedExchange(&test_nmesh_stop, 1);
    WaitForSingleObject(builder, 2000);
    CloseHandle(builder);
    InterlockedExchange(&test_nmesh_stop, 0);
    CloseHandle(test_nmesh_wake);
    DeleteCriticalSection(&test_nmesh_queue_lock);
    DeleteCriticalSection(&test_nmesh_mark_lock);
    DeleteCriticalSection((CRITICAL_SECTION *)(void *)(test_nmesh_cache + NMESH_MAP_LOCK));
    DeleteCriticalSection((CRITICAL_SECTION *)(void *)(test_nmesh_cache + NMESH_LIST_LOCK));
    DeleteCriticalSection((CRITICAL_SECTION *)(void *)(test_nma_record + NMESH_RECORD_LOCK));
    InterlockedExchange(&test_nmesh_async_fakes, 0);
    nmesh_installed = 0;
    nmesh_mode = NMESH_OFF;
    nmesh_tls = nmesh_tls_native;
    nmesh_app_flags = NULL;
    nmesh_model = saved_model;
    test_nmesh_reset();
    nmesh_stage = "idle";
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    gate_tick_hz = saved_hz;
    printf("nav mesh async: snapshot in its join, background, release at T+K (publish, held tiles swapped, event, record/TLS time), stall, "
           "one build at a time, inline K=0, hot join window and flush, deferral, model receipt, stop/reset/shutdown escapes, joiner window, "
           "agreed release (reports, silent slots, a stale report, a late build, the cap, the window, an owned sector's, "
           "one about to be everybody's), "
           "merge/tile filter, model parse, snapshot hash PASS\n");
}
/* Split call sites (nmesh_split_cas): threads call through site 0 while its displacement goes back and forth between two
 * targets 16 MB apart (all four bytes differ). Every call must reach one of them: either torn displacement lands on a page
 * that is not executable (the test dies there), and before the fix one did (4 Dec, u4b client 3 at the gate's stop). */
static volatile LONG test_nsplit_stop;
static volatile LONG64 test_nsplit_calls[3];
static DWORD WINAPI test_nsplit_caller(LPVOID unused) {
    (void)unused;
    int (*call)(void) = (int (*)(void))(void *)X4P(nmesh_sites[0].rva);
    while (!InterlockedCompareExchange(&test_nsplit_stop, 0, 0)) {
        const int r = call();
        InterlockedIncrement64(&test_nsplit_calls[r == 1 ? 0 : r == 2 ? 1 : 2]);
    }
    return 0;
}
/* 400 rounds of going back and forth; then, on a loaded PC where a target has not been called yet, on until
 * it was, by the clock (60 s), with a Sleep(1) after each change so the callers run. */
static void test_nsplit_flip(int32_t ra, int32_t rb) {
    const ULONGLONG split_until = GetTickCount64() + TEST_NMESH_WAIT_MS;
    for (int round = 0; round < 400 || ((!InterlockedCompareExchange64(&test_nsplit_calls[0], 0, 0) ||
                                         !InterlockedCompareExchange64(&test_nsplit_calls[1], 0, 0)) &&
                                        GetTickCount64() < split_until);
         round++) {
        assert(nmesh_cas(0, ra, rb)); /* by nmesh_split_cas */
        if (round >= 400) {
            Sleep(1); /* a loaded PC: let the callers run on each target */
        }
        assert(nmesh_cas(0, rb, ra));
        if (round >= 400) {
            Sleep(1);
        }
    }
}
static void test_nav_mesh_split(void) {
    unsigned split = 0;
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        if (nmesh_split(i)) {
            split |= 1u << i;
        }
    }
    assert(split ==
           ((1u << 0) |
            (1u << 9) | /* 9.00: the generate's call (0x108793c), the gather's link (0x1088c5d) */
            (1u << 12) | (1u << 16))); /* and an event of a ship's rooms (0x6b869c), of a rebuilt plan (0x6b881c) */
    const unsigned site = nmesh_sites[0].rva, a = 0x108bb90u, b = 0x2090040u;
    const int32_t ra = (int32_t)(a - (site + 5)), rb = (int32_t)(b - (site + 5));
    const unsigned torn[2] = {site + 5u + (((uint32_t)ra & 0xffffffu) | ((uint32_t)rb & 0xff000000u)),
                              site + 5u + (((uint32_t)rb & 0xffffffu) | ((uint32_t)ra & 0xff000000u))};
    for (unsigned t = 0; t < 2; t++) {
        assert(torn[t] != a && torn[t] != b && (torn[t] >> 12) != (site >> 12) &&
               (torn[t] >> 12) != (a >> 12) && (torn[t] >> 12) != (b >> 12));
    }
    DWORD old;
    unsigned char saved[3][0x1000];
    const unsigned pages[3] = {site & ~0xfffu, a & ~0xfffu, b & ~0xfffu};
    for (unsigned p = 0; p < 3; p++) {
        memcpy(saved[p], X4P(pages[p]), 0x1000);
        assert(VirtualProtect(X4P(pages[p]), 0x1000, PAGE_EXECUTE_READWRITE, &old));
    }
    static const unsigned char one[6] = {0xb8, 1, 0, 0, 0, 0xc3},
                               two[6] = {0xb8, 2, 0, 0, 0, 0xc3}; /* mov eax,n; ret */
    memcpy(X4P(a), one, 6);
    memcpy(X4P(b), two, 6);
    X4P(site)[0] = 0xe8;
    memcpy(X4P(site + 1), &ra, 4);
    X4P(site + 5)[0] = 0xc3; /* call a; ret */
    FlushInstructionCache(GetCurrentProcess(), X4P(site & ~0xfffu), 0x1000);
    /* refusals: a site that does not hold the expected call, a site that fits one block, an equal rewrite */
    assert(!nmesh_split_cas(0, rb, ra) && !memcmp(X4P(site + 1), &ra, 4) && X4P(site)[0] == 0xe8);
    assert(!nmesh_split_cas(1, 0, 0) && nmesh_split_cas(0, ra, ra));
    X4P(site)[0] = 0xe9;
    assert(!nmesh_split_cas(0, ra, rb));
    X4P(site)[0] = 0xe8;
    assert(((int (*)(void))(void *)X4P(site))() == 1);
    InterlockedExchange(&test_nsplit_stop, 0);
    for (unsigned k = 0; k < 3; k++) {
        test_nsplit_calls[k] = 0;
    }
    HANDLE callers[3];
    for (unsigned k = 0; k < 3; k++) {
        assert((callers[k] = CreateThread(NULL, 0, test_nsplit_caller, NULL, 0, NULL)) != NULL);
    }
    test_nsplit_flip(ra, rb);
    InterlockedExchange(&test_nsplit_stop, 1);
    for (unsigned k = 0; k < 3; k++) {
        assert(WaitForSingleObject(callers[k], 5000) == WAIT_OBJECT_0);
        CloseHandle(callers[k]);
    }
    assert(test_nsplit_calls[2] == 0 && test_nsplit_calls[0] > 0 && test_nsplit_calls[1] > 0);
    assert(X4P(site)[0] == 0xe8 && !memcmp(X4P(site + 1), &ra, 4));
    /* the fixture's image pages back as they were (not runnable): the system's call, below the gate's wrapper, which
     * never takes the right to run from a page that has it */
    for (unsigned p = 0; p < 3; p++) {
        memcpy(X4P(pages[p]), saved[p], 0x1000);
        assert(test_system_protect(X4P(pages[p]), 0x1000, PAGE_READWRITE, &old));
    }
    printf("nav mesh split call site rewrite (%lld + %lld calls through it) PASS\n",
           (long long)test_nsplit_calls[0], (long long)test_nsplit_calls[1]);
}
/* The facts on the pinned image: the cache thread's loop and its three calls, the sizes it tests, the singleton, the
 * request and its debounce, the frame update and where it runs, the build's time and post, the events' dispatch, the
 * NPC slots event, the run flag and the shutdown. */
static void test_nav_mesh_native_image(const char *path) {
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
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        assert(nmesh_site_state(i) == 0);
    }
    assert(nmesh_pins_ok());
#define TNM_RIP(at, len) ((unsigned)X4REL((at) + (len), *(int32_t *)(X4P((at)) + (len) - 4)))
    /* 'sim' poses. The gather's link (site 9): rcx the component [r15], r8 the object [r14], r9 0, rdx its matrix; skipped for
     * the object itself. Its animated part (site 10): 0x74ccb0(component [r15], part) and the answer read as three
     * axis rows and the translation at +0x30. 0x74ccb0 answers the published bank (+0x110 + 0x80 i, i by TLS+0x314) or +0xf0. */
    assert(!memcmp(X4P(0x1088c4a),
                   "\x4d\x8b\x06\x49\x8b\x0f\x4c\x3b\xc1\x74\x10\x45\x33\xc9\x48\x8d\x54\x24\x60\xe8", 20) &&
           TNM_RIP(0x1088c5d, 5) == NMESH_HIER);
    assert(X4P(0x1088ff2)[0] == 0xe8 && TNM_RIP(0x1088ff2, 5) == NMESH_PART_POSE);
    assert(!memcmp(X4P(0x74ccb0), "\xf6\x82\xe8\x00\x00\x00\x30", 7) &&
           !memcmp(X4P(0x74cd1b), "\x48\x8d\x82\xf0\x00\x00\x00", 7));
    /* The part's physics shape samples its node as site 10 does: GetNodeTransform(component, out, part, TLS time in xmm3, 1, 1, 0). */
    assert(!memcmp(X4P(0xc65e9),
                   "\x48\xc7\x44\x24\x30\x00\x00\x00\x00\x48\x8b\xcb\xc6\x44\x24\x28\x01\xc6\x44\x24\x20\x01\xf2\x0f\x10\x1c\x30\xe8",
                   28) &&
           TNM_RIP(0xc6604, 5) == NMESH_NODE && !memcmp(X4P(0xc65df), "\xb8\x00\x03\x00\x00", 5));
    /* The watch: the bounds call (rcx the component [r15], once per component at the loop's head) and the request's entry. */
    assert(!memcmp(X4P(0x1088bf0), "\x49\x8b\x0f\x48\x8b\x01", 6) &&
           !memcmp(X4P(NMESH_BOUNDS_SITE), nmesh_bounds_original, 6));
    assert(((NMESH_BOUNDS_SITE + 4u) & ~15u) == (NMESH_BOUNDS_SITE & ~15u) &&
           ((NMESH_REQUEST + 4u) & ~15u) == (NMESH_REQUEST & ~15u));
    assert(!memcmp(X4P(NMESH_REQUEST), nmesh_req_head, 7) && X4P(NMESH_REQUEST + 7)[0] == 0x55 &&
           hash_ok(X4P(NMESH_REQUEST), NMESH_REQ_PIN_SIZE, NMESH_REQ_PIN_SHA));
    for (unsigned i = 0; i < sizeof(nmesh_req_sites) / sizeof(*nmesh_req_sites); i++) {
        const unsigned call = nmesh_req_sites[i].back - 5u;
        assert(X4P(call)[0] == 0xe8 && TNM_RIP(call, 5) == NMESH_REQUEST);
    }
    /* The fence listener keeps itself in rsi (mov rsi,rcx at 0x116e669), the cockpit's and the activation's in r15 (mov r15,rcx). */
    assert(!memcmp(X4P(0x116e669), "\x48\x8b\xf1", 3) && !memcmp(X4P(0x116e239), "\x4c\x8b\xf9", 3) &&
           !memcmp(X4P(0x116dc10), "\x4c\x8b\xf9", 3));
    /* The loop (r13 = cache+8): waits on the semaphore cache+0x58 through WaitForSingleObject's import (the site), tests a
     * set's size at +0x18 of its block, builds with rcx = cache. */
    assert(!memcmp(X4P(0x10878d0), "\xba\xff\xff\xff\xff\x49\x8b\x4d\x50\xff\x15", 11) &&
           TNM_RIP(0x10878d9, 6) == NMESH_WAIT_IAT);
    assert(!memcmp(X4P(0x1087909), "\x49\x83\x7e\x18\x00", 5));
    assert(!memcmp(X4P(0x1087930), "\x49\x8d\x4d\xf8\x49\x8b\x56\x10\x48\x8b\x52\x20", 12));
    assert(!memcmp(X4P(0x1087a6a), "\x49\x8d\x4d\xf8\x4c\x8d\x44\x24\x40\x48\x8b\xd3", 12));
    assert(!memcmp(X4P(0x1087adb), "\x49\x8b\x85\x20\x03\x00\x00", 7) &&
           !memcmp(X4P(0x1087af0), "\x49\x8d\x85\x40\x02\x00\x00", 7));
    /* The run flag cache+0x60: set when the thread starts, tested at the loop's end, cleared by the cache's shutdown (the
     * singleton), which then releases the semaphore and waits for the thread. */
    assert(!memcmp(X4P(0x10878b3), "\x41\xc6\x45\x58\x01", 5) &&
           !memcmp(X4P(0x1087d25), "\x41\x80\x7d\x58\x00", 5));
    assert(TNM_RIP(0x1226dcb, 7) == NMESH_CACHE && !memcmp(X4P(0x1226dd7), "\x80\x7b\x60\x00", 4) &&
           !memcmp(X4P(0x1226ddd), "\xc6\x43\x60\x00", 4));
    /* The singleton the cache's constructor stores and the request reads; the request is 0x1087df0 by tail jump. */
    assert(TNM_RIP(0x1233c25, 7) == NMESH_CACHE && TNM_RIP(0x75b414, 7) == NMESH_CACHE &&
           X4P(0x75b425)[0] == 0xe9 && TNM_RIP(0x75b425, 5) == 0x1087df0u);
    /* Both requests release the semaphore cache+0x58 (ReleaseSemaphore's import) and mark the ID busy in +0x170 under +0x148. */
    assert(!memcmp(X4P(0x1088010), "\x41\x8d\x50\x01\x49\x8b\x4f\x58\xff\x15", 10) &&
           TNM_RIP(0x1088018, 6) == 0x1bc14d8u);
    assert(!memcmp(X4P(0x75b586), "\x41\x8d\x50\x01\x48\x8b\x4e\x58\xff\x15", 10) &&
           TNM_RIP(0x75b58e, 6) == 0x1bc14d8u);
    assert(!memcmp(X4P(0x1087fa5), "\x49\x8d\x9f\x48\x01\x00\x00", 7) &&
           !memcmp(X4P(0x1087fbb), "\x49\x8d\xb7\x70\x01\x00\x00", 7));
    assert(!memcmp(X4P(0x75b51f), "\x48\x8d\x9e\x48\x01\x00\x00", 7) &&
           !memcmp(X4P(0x75b538), "\x48\x8d\xbe\x70\x01\x00\x00", 7));
    /* The frame update (primary vtable slot 1) clears +0x1b0 and swaps it with +0x170; 0xef41e0 calls every updater's
     * slot 1 only on the Movement worker (TLS+0x314, set by its thread 0xef4400), once per UniverseFrameUpdate. */
    assert(*(uint64_t *)(X4P(0x2c69010) + 8) == 0x140000000ull + x4_rva(0x1087d90u));
    assert(!memcmp(X4P(0x1087daf), "\x48\x8d\x8e\xb0\x01\x00\x00", 7) && TNM_RIP(0x1087db6, 5) == 0x11d720u);
    assert(!memcmp(X4P(0x1087dbb), "\x48\x8d\x8e\x70\x01\x00\x00", 7) && TNM_RIP(0x1087dc9, 5) == 0x79e1f0u);
    assert(!memcmp(X4P(0xef41ea), "\xba\x14\x03\x00\x00", 5) &&
           !memcmp(X4P(0xef41fb), "\x83\x3c\x0a\x00", 4) && !memcmp(X4P(0xef423b), "\xff\x50\x08", 3));
    assert(!memcmp(X4P(0xef4496), "\xb8\x14\x03\x00\x00\x42\xc7\x04\x30\x01\x00\x00\x00", 13));
    assert(X4P(0x9fe5a4)[0] == 0xe8 && TNM_RIP(0x9fe5a4, 5) == 0xef41e0u);
    /* GeneratePropsEvent dispatches to slot 521 (0x1048); Positional slot 521 asks for the helper. */
    assert(!memcmp(X4P(0x34e0b0),
                   "\x48\x8b\x02\x48\x8b\xca\x0f\x28\xd3\x49\x8b\xd0\x48\xff\xa0\x48\x10\x00\x00", 19));
    assert(X4P(0x753e68)[0] == 0xe8 && TNM_RIP(0x753e68, 5) == 0x75b3d0u);
    /* The builds: busy sets test 0x108ca70 with Sleep(10) under the build lock; the record's time is the thread's TLS +0x300. */
    assert(X4P(0x108bbfe)[0] == 0xe8 && TNM_RIP(0x108bbfe, 5) == NMESH_BUSY &&
           !memcmp(X4P(0x108bc10), "\xb9\x0a\x00\x00\x00\xff\x15", 7));
    assert(X4P(0x108ae27)[0] == 0xe8 && TNM_RIP(0x108ae27, 5) == NMESH_BUSY &&
           !memcmp(X4P(0x108ae30), "\xb9\x0a\x00\x00\x00\xff\x15", 7));
    assert(!memcmp(X4P(0x108c5fa), "\xb8\x00\x03\x00\x00\x48\x8b\x04\x18\x48\x89\x46\x18", 13));
    assert(X4P(0x108c628)[0] == 0xe8 && TNM_RIP(0x108c628, 5) == 0x108c800u);
    /* Publish: NavHelperGeneratedEvent posted with the thread's TLS time through PostEventDeferred; the rebuild likewise. */
    assert(TNM_RIP(0x108c97f, 7) == 0x2baf4c8u &&
           !memcmp(X4P(0x108c989), "\xb9\x00\x03\x00\x00\xf2\x0f\x10\x14", 9) &&
           TNM_RIP(0x108c999, 5) == 0x99a720u);
    assert(TNM_RIP(0x108b63e, 7) == 0x2baf570u && !memcmp(X4P(0x108b64d), "\xb9\x00\x03\x00\x00", 5) &&
           TNM_RIP(0x108b65f, 5) == 0x99a720u);
    /* Dispatch: slot 454 (0xe30), and NavContext's slot 454 posts NPCSlotsValidatedEvent (vtable 0x2ba6bf0). */
    assert(!memcmp(X4P(0x9754c0),
                   "\x48\x8b\x02\x48\x8b\xca\x0f\x28\xd3\x49\x8b\xd0\x48\xff\xa0\x30\x0e\x00\x00", 19));
    assert(TNM_RIP(0x6b85c0, 7) == 0x2ba6bf0u);
    /* The two posts of a ship's or room's plan (sites 11 and 12), its own update behind them, and those of a station's
     * walkable module (13 and 14): the ID at +0x18, the rebuilt flag at +0x20, at once. */
    assert(TNM_RIP(0x6b304a, 5) == NMESH_SLOTS_POST && TNM_RIP(0x6b30c9, 5) == NMESH_SLOTS_POST);
    for (unsigned i = 0; i < 2; i++) {
        const unsigned char *call = X4P(i ? 0x6b30c9 : 0x6b304a);
        assert(!memcmp(call - 25, "\x49\x8b\x47\x08\x48\x89\x42\x18\x40\x88\x72\x20", 12) &&
               !memcmp(call - 9, "\x41\xb1\x01\x0f\x28\xd6", 6));
    }
    assert(TNM_RIP(0x6b8606, 5) == NMESH_SLOTS_POST && TNM_RIP(0x6b869c, 5) == NMESH_SLOTS_POST &&
           TNM_RIP(0x6b86a4, 5) == 0x6b8850u);
    /* X4 makes that event in three places, twice in each: for a room's first plan, for its rebuilt one, and for a walkable
     * module's. Every one of the six is a site of ours: past one that is not, each PC's scripts hear it in a step of their own. */
    static const unsigned makers[3][2] = {{0x6b8550u, 0x17du}, {0x6b86d0u, 0x17du}, {0x6b2c60u, 0x4a0u}};
    unsigned slots_posts = 0;
    for (unsigned m = 0; m < 3; m++) {
        for (unsigned i = 0; i + 5 <= makers[m][1]; i++) {
            const unsigned char *call = (const unsigned char *)X4P(makers[m][0]) + i;
            int32_t to;
            memcpy(&to, call + 1, 4);
            if (call[0] != 0xe8 || call + 5 + to != (const unsigned char *)X4P(NMESH_SLOTS_POST)) {
                continue;
            }
            unsigned site = 0;
            while (site < NMESH_SITES && call != (const unsigned char *)X4P(nmesh_sites[site].rva)) {
                site++;
            }
            assert(site < NMESH_SITES && nmesh_sites[site].target == NMESH_SLOTS_POST);
            slots_posts++;
        }
    }
    assert(slots_posts == 6);
    /* The singleton's thread is the cache's secondary vtable slot 1. */
    assert(*(uint64_t *)(X4P(0x2c68ff8) + 8) == 0x140000000ull + x4_rva(0x1087810u));
/* 'async'. The six build sites are calls to the gather, the publish, the tile and PostEventDeferred (site states 0 above).
 * Both builds test appStateFlags & 8 first; the world reset sets it (0x9ec215) before its cache clear 0x1088360 takes the
 * build lock +0x30 (EnterCriticalSection's import 0x1bc1408), which the rebuild takes at its start too. */
#define TNM_RIP_IMM(at) ((unsigned)X4REL((at) + 7, *(int32_t *)(X4P((at)) + 2)))
    assert(!memcmp(X4P(0x108adfe), "\xf6\x05", 2) && X4P(0x108ae04)[0] == 8 &&
           TNM_RIP_IMM(0x108adfe) == NMESH_APP_FLAGS);
    assert(!memcmp(X4P(0x108bbd5), "\xf6\x05", 2) && X4P(0x108bbdb)[0] == 8 &&
           TNM_RIP_IMM(0x108bbd5) == NMESH_APP_FLAGS);
    assert(!memcmp(X4P(0x9ec215), "\x89\x15", 2) && TNM_RIP(0x9ec215, 6) == NMESH_APP_FLAGS);
    assert(!memcmp(X4P(0x1088377), "\x48\x8d\x79\x30", 4) && TNM_RIP(0x1088383, 6) == 0x1bc1408u);
    assert(!memcmp(X4P(0x108ae0b), "\x48\x8d\x59\x30", 4) && TNM_RIP(0x108ae16, 6) == 0x1bc1408u);
    /* The rebuild finds the published record: the map's head cache+0xd0, root at +8, key +0x20, left +8, right +0x10, record +0x28. */
    assert(!memcmp(X4P(0x108af0a), "\x48\x8d\x96\xd0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x108af14), "\x48\x8b\x42\x08", 4) && !memcmp(X4P(0x108af21), "\x48\x39\x78\x20", 4) &&
           !memcmp(X4P(0x108af2a), "\x48\x8b\x40\x08", 4) && !memcmp(X4P(0x108af30), "\x48\x8b\x40\x10", 4) &&
           !memcmp(X4P(0x108af4c), "\x48\x8b\x71\x28", 4));
    /* Its tiles: a tile of none skips the swap; the swap is ref(navmesh, x, z), remove(navmesh, ref), add(navmesh, data, size) under
     * the record's lock +0x20; then the event with the TLS time in xmm2. */
    assert(!memcmp(X4P(0x108b567), "\x48\x8b\xf0\x48\x85\xc0\x74", 7) &&
           !memcmp(X4P(0x108b46a), "\x48\x8d\x5e\x20", 4));
    assert(!memcmp(X4P(0x108b585), "\x45\x8b\xc6\x8b\xd7\x49\x8b\xcf\xe8", 9) &&
           TNM_RIP(0x108b58d, 5) == NMESH_TILE_REF);
    assert(!memcmp(X4P(0x108b592), "\x8b\xd0\x49\x8b\xcf\xe8", 6) &&
           TNM_RIP(0x108b597, 5) == NMESH_TILE_REMOVE);
    assert(!memcmp(X4P(0x108b59c), "\x44\x8b\x85\xf8\x02\x00\x00\x48\x8b\xd6\x49\x8b\xcf\xe8", 14) &&
           TNM_RIP(0x108b5a9, 5) == NMESH_TILE_ADD);
    assert(!memcmp(X4P(0x108b64d), "\xb9\x00\x03\x00\x00\xf2\x0f\x10\x14\x19", 10));
    /* The loop's rebuild list: head cache+0x320 (r13 = cache+8), size +0x328, a node's ID +0x10, freed with the sized delete (0x50). */
    assert(!memcmp(X4P(0x1087a84), "\x4d\x8b\x85\x20\x03\x00\x00", 7) &&
           !memcmp(X4P(0x1087a90), "\x49\x8b\x85\x18\x03\x00\x00", 7) &&
           !memcmp(X4P(0x1087a9a), "\x48\x39\x59\x10", 4) &&
           !memcmp(X4P(0x1087abd), "\xba\x50\x00\x00\x00\xe8", 6) && TNM_RIP(0x1087ac2, 5) == NMESH_DELETE);
#undef TNM_RIP_IMM
#undef TNM_RIP
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("nav mesh image: sites, pins, loop, wait, run flag, shutdown, singleton, request, debounce, frame update, busy wait, record time, posts, dispatch, NPC slots event; async: the reset flag, the build lock, the map, the tile swap, the rebuild list PASS\n");
}
