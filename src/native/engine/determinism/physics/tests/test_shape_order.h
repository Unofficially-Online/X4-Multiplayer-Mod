/* native_gate_shape_order: a stand-in child replaced after its file loaded
 * ends at the stand-in's index, the same order a cached build gives; plain
 * appends, other threads and loading frames stay native; mismatches fail
 * closed; rows, call-site swaps and the pinned build. Owned memory only. */
typedef struct {
    __attribute__((aligned(16))) unsigned char compound[0x80];
    unsigned char subs[16 * SORDER_SUBSHAPE];
} test_so_compound;
static struct {
    uint32_t bounds_start, bounds_count;
    unsigned bounds_calls;
    __attribute__((aligned(16))) unsigned char system[0x800], scene[0x80];
    unsigned pass_calls, files, unread;
    unsigned char asks[4][0x28];
    __attribute__((aligned(16))) unsigned char cache[0x100], node[0x40], desc[0x40],
            entry[2][SORDER_ENTRY_SIZE];
    unsigned char *manager;
    uint64_t limits[16];
    CRITICAL_SECTION sync_lock;
    HANDLE done;
    unsigned request_calls, queue_calls, loader_delay, loader_files;
    uint64_t queue_key;
    HANDLE thread;
    uint32_t direct_request[4];
    unsigned direct_calls, direct_files;
    DWORD direct_thread;
    uint64_t notify_update, notify_activation;
} so_mock = {
        .loader_files = 1,
        .queue_key = 0x0000000700012345ULL,
        .direct_files = 1,
};

static void test_so_init(test_so_compound *c, const uintptr_t *children, unsigned n) {
    memset(c, 0, sizeof(*c));
    uint64_t count = n;
    unsigned char *subs = c->subs;
    memcpy(c->compound + 0x50, &count, 8);
    memcpy(c->compound + 0x60, &subs, 8);
    for (unsigned i = 0; i < n; i++) {
        memcpy(c->subs + i * SORDER_SUBSHAPE, &children[i], 8);
        float x = (float)children[i];
        memcpy(c->subs + i * SORDER_SUBSHAPE + 8, &x, 4);
    }
}
static uintptr_t test_so_child(const test_so_compound *c, unsigned i) {
    uintptr_t p;
    memcpy(&p, c->subs + i * SORDER_SUBSHAPE, 8);
    return p;
}
/* Jolt's RemoveShape and the engine's append-only AddShape on the synthetic compound. */
static void test_so_remove(void *compound, uint32_t index) {
    unsigned char *c = compound, *subs;
    uint64_t count;
    memcpy(&count, c + 0x50, 8);
    memcpy(&subs, c + 0x60, 8);
    memmove(subs + index * SORDER_SUBSHAPE, subs + (index + 1) * SORDER_SUBSHAPE,
            (size_t)(count - 1 - index) * SORDER_SUBSHAPE);
    --count;
    memcpy(c + 0x50, &count, 8);
}
static uint64_t test_so_add(void *compound, void *position, void *rotation, void *shape, uint64_t a5,
                            uint64_t a6) {
    unsigned char *c = compound, *subs;
    uint64_t count;
    memcpy(&count, c + 0x50, 8);
    memcpy(&subs, c + 0x60, 8);
    (void)rotation;
    (void)a5;
    (void)a6;
    memset(subs + count * SORDER_SUBSHAPE, 0, SORDER_SUBSHAPE);
    memcpy(subs + count * SORDER_SUBSHAPE, &shape, 8);
    float x = (float)(uintptr_t)shape;
    memcpy(subs + count * SORDER_SUBSHAPE + 8, position ? position : &x, 4);
    ++count;
    memcpy(c + 0x50, &count, 8);
    return count - 1;
}
static void test_so_bounds(void *compound, uint32_t start, uint32_t count) {
    (void)compound;
    so_mock.bounds_start = start;
    so_mock.bounds_count = count;
    ++so_mock.bounds_calls;
}
/* A request's node in a system's map (left +8, right +0x10): the key of the file asked for at +0x20. */
static void test_so_ask(unsigned i, uint8_t type, uint32_t index) {
    memset(so_mock.asks[i], 0, sizeof(so_mock.asks[i]));
    memcpy(so_mock.asks[i] + 0x20, &index, 4);
    so_mock.asks[i][0x24] = type;
}
/* A step's system with two request maps (root +8, count +0x28 of +0x6c0 and
 * +0x700): the synthetic pre-pass applies one file per call. The loader's mark
 * is on the file while more are to come; with unread the request stays for
 * good and the mark goes when unread has come down to 1. */
static void test_so_pass(void *scene) {
    assert(scene == so_mock.scene);
    ++so_mock.pass_calls;
    if (so_mock.files && so_mock.files != UINT32_MAX) {
        --so_mock.files;
    }
    if (so_mock.unread > 1) {
        --so_mock.unread;
    }
    uint64_t count = so_mock.unread ? 1 : so_mock.files;
    void *root = count ? (void *)so_mock.asks[0] : NULL;
    uint32_t flags = (so_mock.unread ? so_mock.unread > 1 : count != 0) ? SORDER_ENTRY_QUEUED : 0;
    memcpy(so_mock.system + 0x6c8, &root, 8);
    memcpy(so_mock.system + 0x6e8, &count, 8);
    memcpy(so_mock.entry[0] + SORDER_ENTRY_FLAGS, &flags, 4);
}
/* A file cache (lock at +0, map head at +0x30, one node) and the engine's
 * synchronous load: an asset manager with two entries (types 7 and 8), and a
 * loader thread that puts the file in after a short delay and releases the
 * semaphore (as XLib::AssetLoadThread does after a 0x20 file). */
static void test_so_insert(void) {
    EnterCriticalSection((CRITICAL_SECTION *)so_mock.cache);
    unsigned char *node = so_mock.node;
    memcpy(so_mock.cache + 0x30 + 8, &node, 8);
    LeaveCriticalSection((CRITICAL_SECTION *)so_mock.cache);
}
static DWORD WINAPI test_so_loader(LPVOID unused) {
    (void)unused;
    Sleep(so_mock.loader_delay);
    if (so_mock.loader_files) {
        test_so_insert();
    }
    ReleaseSemaphore(so_mock.done, 1, NULL);
    return 0;
}
static uint8_t test_so_queue(void *manager, const uint64_t *key, uint32_t flags) {
    assert(manager == so_mock.manager && *key == so_mock.queue_key && flags == SORDER_SYNC_FLAGS);
    ++so_mock.queue_calls;
    assert((DWORD)(uintptr_t)so_mock.sync_lock.OwningThread ==
           GetCurrentThreadId()); /* queued under the engine's lock */
    if (so_mock.loader_delay == UINT32_MAX) {
        return 1; /* never finishes */
    }
    so_mock.thread = CreateThread(NULL, 0, test_so_loader, NULL, 0, NULL);
    assert(so_mock.thread);
    return 1;
}
/* Complete the load on the calling thread, optionally without populating the cache. */
static void test_so_direct(void *manager, const uint32_t *request) {
    assert(manager == so_mock.manager &&
           !so_mock.sync_lock.OwningThread);   /* no lock of the queued load held */
    memcpy(so_mock.direct_request, request, sizeof(so_mock.direct_request));
    ++so_mock.direct_calls;
    so_mock.direct_thread = GetCurrentThreadId();
    if (so_mock.direct_files) {
        test_so_insert();
    }
}
static void test_so_join(void) {
    WaitForSingleObject(so_mock.thread, 1000);
    CloseHandle(so_mock.thread);
    so_mock.thread = NULL;
}
enum {
    TEST_SO_KEY_AT = 0x28,
    TEST_SO_MAP = 0x30,
    TEST_SO_ROOT = 0x38,
    TEST_SO_BUILT = 0x5ab
};
static uint64_t test_so_request(void *cache, void *desc, void *r8, void *r9, uint64_t a5, uint64_t a6,
                                uint64_t a7) {
    assert(cache == so_mock.cache && desc == so_mock.desc && r8 == (void *)8 && r9 == (void *)9 && a5 == 5 &&
           a6 == 6 && a7 == 7);
    ++so_mock.request_calls;
    void *root = NULL;
    memcpy(&root, so_mock.cache + TEST_SO_ROOT, 8);
    return root ? TEST_SO_BUILT : 0; /* built in place when cached */
}
static void test_so_notify(void *iface, void *body_id, void *com, uint64_t update, uint64_t activation) {
    assert(iface == (void *)0x1d0 && body_id == (void *)0x8 && com == (void *)0x40);
    so_mock.notify_update = update;
    so_mock.notify_activation = activation;
}
static void test_shape_order(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    stats.issued = 15;
    sorder_installed = 1;
    sorder_failures = 0;
    sorder_rows = 0;
    sorder_moves = sorder_removals = sorder_appends = sorder_native = 0;
    memset(&sorder_cur, 0, sizeof(sorder_cur));
    /* Built from cache: hull 0x10 first. Built with a stand-in 0x99 at the hull's place, replaced later. */
    static test_so_compound cached, late;
    const uintptr_t direct[4] = {0x10, 0x20, 0x30, 0x40}, stand_in[4] = {0x99, 0x20, 0x30, 0x40};
    void *const hull = (void *)direct[0];
    test_so_init(&cached, direct, 4);
    test_so_init(&late, stand_in, 4);
    sorder_remove_with(test_so_remove, late.compound, 0);
    assert(sorder_cur.pending && sorder_removals == 1);
    float position = 16.0f;
    sorder_add_with(test_so_add, test_so_bounds, late.compound, &position, NULL, hull, 0, 0);
    for (unsigned i = 0; i < 4; i++) {
        assert(test_so_child(&late, i) == test_so_child(&cached, i));
    }
    assert(!memcmp(late.subs, cached.subs, 4 * SORDER_SUBSHAPE)); /* poses moved with their shapes */
    assert(so_mock.bounds_calls == 1 && so_mock.bounds_start == 0 && so_mock.bounds_count == 4 &&
           sorder_moves == 1 && !sorder_cur.pending);
    char text[160];
    assert(sorder_row_text(0, text, sizeof(text)) && strstr(text, "tick=15 from=3 to=0 children=4"));
    /* A stand-in that was already last: nothing to move. A new child without a removal: native append. */
    const uintptr_t tail[3] = {0x10, 0x20, 0x99};
    test_so_compound t;
    test_so_init(&t, tail, 3);
    sorder_remove_with(test_so_remove, t.compound, 2);
    sorder_add_with(test_so_add, test_so_bounds, t.compound, NULL, NULL, (void *)0x30, 0, 0);
    assert(test_so_child(&t, 2) == 0x30 && so_mock.bounds_calls == 1 && sorder_moves == 1);
    sorder_add_with(test_so_add, test_so_bounds, t.compound, NULL, NULL, (void *)0x50, 0, 0);
    assert(test_so_child(&t, 3) == 0x50 && sorder_appends == 1);
    /* Boot frames after arming move in place too (long-L17); other threads run natively (the original append order). */
    test_so_init(&late, stand_in, 4);
    boot_phase = 2;
    sorder_remove_with(test_so_remove, late.compound, 0);
    sorder_add_with(test_so_add, test_so_bounds, late.compound, NULL, NULL, hull, 0, 0);
    assert(test_so_child(&late, 0) == 0x10 && test_so_child(&late, 3) == 0x40 && sorder_moves == 2 &&
           sorder_boot_moves == 1 && !sorder_native);
    boot_phase = 3;
    test_so_init(&late, stand_in, 4);
    ui_thread = GetCurrentThreadId() + 1;
    sorder_remove_with(test_so_remove, late.compound, 0);
    sorder_add_with(test_so_add, test_so_bounds, late.compound, NULL, NULL, hull, 0, 0);
    assert(test_so_child(&late, 0) == 0x20 && test_so_child(&late, 3) == 0x10 && sorder_native == 2 &&
           !sorder_cur.pending);
    /* But at a late join's admission: X4 makes the session's things on the main thread. */
    test_so_init(&late, stand_in, 4);
    join_ids_admit_load = 1;
    sorder_remove_with(test_so_remove, late.compound, 0);
    sorder_add_with(test_so_add, test_so_bounds, late.compound, NULL, NULL, hull, 0, 0);
    join_ids_admit_load = 0;
    assert(test_so_child(&late, 0) == direct[0] && test_so_child(&late, 3) == direct[3]);
    assert(sorder_moves == 3 && sorder_native == 2);
    sorder_moves = 2;
    ui_thread = GetCurrentThreadId();
    /* An append for another compound than the removal's, or two removals in a row, fail closed. */
    test_so_init(&late, stand_in, 4);
    sorder_remove_with(test_so_remove, late.compound, 0);
    sorder_add_with(test_so_add, test_so_bounds, t.compound, NULL, NULL, (void *)0x60, 0, 0);
    assert(sorder_failures == 1 && !strcmp(sorder_stage, "compound_mismatch") && !sorder_check());
    sorder_failures = 0;
    sorder_remove_with(test_so_remove, late.compound, 0);
    sorder_remove_with(test_so_remove, late.compound, 0);
    assert(sorder_failures == 1 && !strcmp(sorder_stage, "removal_unpaired"));
    sorder_failures = 0;
    sorder_cur.pending = 0;
    InitializeCriticalSection((CRITICAL_SECTION *)so_mock.cache);
    memset(so_mock.node, 0, sizeof(so_mock.node));
    InitializeCriticalSection(&so_mock.sync_lock);
    so_mock.done = CreateSemaphoreW(NULL, 0, 1, NULL);
    assert(so_mock.done);
    so_mock.manager = VirtualAlloc(NULL, SORDER_LOADING + 0x1000u, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(so_mock.manager); /* the entry tables and the loading flag */
    memset(so_mock.entry, 0, sizeof(so_mock.entry));
    memset(so_mock.limits, 0, sizeof(so_mock.limits));
    so_mock.limits[7] = so_mock.limits[8] = 0x100000;
    uintptr_t table7 = (uintptr_t)so_mock.entry[0] - 0x12345u * SORDER_ENTRY_SIZE,
              table8 = (uintptr_t)so_mock.entry[1] - 0x54321u * SORDER_ENTRY_SIZE;
    memcpy(so_mock.manager + (SORDER_ENTRY_TABLE + 7u) * 24u, &table7, 8);
    memcpy(so_mock.manager + (SORDER_ENTRY_TABLE + 8u) * 24u, &table8, 8);
    sorder_loader loader = {test_so_queue,
                            so_mock.manager,
                            &so_mock.sync_lock,
                            so_mock.done,
                            (const unsigned char *)so_mock.limits,
                            NULL};
    /* Wait mode: the pass repeats until the loader is through with every file asked for; place mode never waits. */
    unsigned char *system = so_mock.system;
    memcpy(so_mock.scene + 0x20, &system, 8);
    memset(so_mock.system, 0, sizeof(so_mock.system));
    InitializeCriticalSection((CRITICAL_SECTION *)(so_mock.system + SORDER_REQUESTS_LOCK));
    test_so_ask(0, 7, 0x12345);
    sorder_mode = SORDER_PLACE;
    so_mock.files = 3;
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 1 && !sorder_waits && !so_mock.scene[SORDER_SCENE_SYNC] &&
           !sorder_scene_syncs);   /* place: no sync */
    sorder_mode = SORDER_WAIT;
    so_mock.files = 4;
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 4 && !so_mock.files && sorder_waits == 1 && sorder_wait_passes == 3 &&
           sorder_last_pending == 3 && !sorder_failures);
    /* The scene's first admitted step asks its write-back to sync every body (+0x4b), once per scene. */
    assert(so_mock.scene[SORDER_SCENE_SYNC] == 1 && sorder_scene_syncs == 1);
    so_mock.scene[SORDER_SCENE_SYNC] = 0;   /* the step clears it */
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 1 && sorder_waits == 1);
    assert(!so_mock.scene[SORDER_SCENE_SYNC] && sorder_scene_syncs == 1);
    static unsigned char other_scene[0x80];
    memset(other_scene, 0, sizeof(other_scene));
    memcpy(other_scene + 0x20, &system, 8);
    assert(sorder_scene_first(other_scene) && other_scene[SORDER_SCENE_SYNC] == 1 &&
           sorder_scene_syncs == 2);   /* same tick */
    other_scene[SORDER_SCENE_SYNC] = 0;
    sorder_scenes_count = 1;
    ++stats.issued;   /* a scene first stepping at a later tick: no sync */
    assert(!sorder_scene_first(other_scene) && !other_scene[SORDER_SCENE_SYNC] && sorder_scene_syncs == 2);
    --stats.issued;
    sorder_scene_syncs = 1;
    /* Files X4 could not read: their requests stay, the loader has nothing left to do. The step waits for the
     * loader's mark only, then goes on, and no later step waits for them. Each file counts once, whatever the
     * number of parts that ask for it; a key the manager rejects is one too. */
    test_so_ask(1, 7, 0x12345);
    test_so_ask(2, 8, 0x54321);
    test_so_ask(3, 0, 5);
    void *asks[3] = {so_mock.asks[1], so_mock.asks[2], so_mock.asks[3]};
    memcpy(so_mock.asks[0] + 8, &asks[0], 8);
    memcpy(so_mock.asks[0] + 0x10, &asks[1], 8);
    memcpy(so_mock.system + 0x708, &asks[2], 8); /* the second map */
    so_mock.unread = 4;
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 4 && sorder_waits == 2 && sorder_given_up == 3 && sorder_given_up_file == 5 &&
           !sorder_failures && !sorder_late);
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 2 && sorder_waits == 2 && sorder_given_up == 3 && !sorder_failures);
    /* A file the loader never finishes: named after the limit, the game goes on, and no step waits for it again
     * until the loader is through with it. */
    so_mock.unread = 0;
    memset(so_mock.asks[0] + 8, 0, 16);
    memset(so_mock.system + 0x708, 0, 8);
    so_mock.files = UINT32_MAX;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 20);
    assert(sorder_late == 1 && sorder_late_file == 0x0000000700012345ULL && sorder_waits == 3 &&
           !sorder_failures);
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 1 && sorder_waits == 3 && sorder_late == 1);
    so_mock.files = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(!sorder_behind_file && sorder_late_file == 0x0000000700012345ULL);
    so_mock.files = 3; /* the same file once more */
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(!so_mock.files && sorder_waits == 4 && sorder_late == 1 && !sorder_failures);
    /* A mark left on a file that is there: nothing to wait for. */
    void *there = so_mock.system;
    memcpy(so_mock.entry[0], &there, 8);
    so_mock.files = UINT32_MAX;
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 2 && sorder_waits == 4 && sorder_late == 1 && !sorder_failures);
    memset(so_mock.entry[0], 0, 8);
    boot_phase = 2;
    so_mock.files = 5;
    so_mock.pass_calls = 0;
    sorder_prepass_with(test_so_pass, &loader, so_mock.scene, 1000);
    assert(so_mock.pass_calls == 1);
    boot_phase = 3;
    char sync_status[1024];
    assert(sorder_status(sync_status, sizeof(sync_status)) && strstr(sync_status, " scene_syncs=1"));
    memset(sorder_scenes_seen, 0, sizeof(sorder_scenes_seen));
    sorder_scenes_count = 0;
    sorder_scene_syncs = 0;
    char status[1024];
    assert(sorder_status(status, sizeof(status)) && strstr(status, "mode=wait installed=1 ") &&
           strstr(status, " total_moves=2 ") && strstr(status, " waits=4 ") &&
           strstr(status, " boot_moves=1 ") &&
           strstr(status, " given_up=3 given_up_file=0:000005 late=1 late_file=7:012345"));
    DeleteCriticalSection((CRITICAL_SECTION *)(so_mock.system + SORDER_REQUESTS_LOCK));
    memset(so_mock.entry, 0, sizeof(so_mock.entry));
    /* Sync: a missing file goes through the engine's synchronous load (queued with 0x21 under its lock, the
     * loader's semaphore waited for), then the original finds it; cached files, no-load keys, resident
     * assets and keys outside the manager's table pass straight through; a load that never ends times out. */
    assert(sorder_entry(&loader, 0x0000000700012345ULL) == so_mock.entry[0] &&
           sorder_entry(&loader, 0x0000000800054321ULL) == so_mock.entry[1]);
    assert(!sorder_entry(&loader, 0x0000000000012345ULL) && !sorder_entry(&loader, 0x0000001000012345ULL) &&
           !sorder_entry(&loader, 0x0000000700100000ULL));
    uint32_t low = 0x12345;
    memcpy(so_mock.node + 0x20, &low, 4);
    so_mock.node[0x24] = 7;
    uint64_t key = 0x0000000700012345ULL;
    memcpy(so_mock.desc + 0x28, &key, 8);
    sorder_mode = SORDER_SYNC;
    so_mock.loader_delay = 15;
    so_mock.request_calls = so_mock.queue_calls = 0;
    assert(sorder_cached(so_mock.cache, 0x30, key) == 0);
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    test_so_join();
    assert(so_mock.queue_calls == 1 && so_mock.request_calls == 1 && sorder_loads == 1 &&
           sorder_requests == 1 && sorder_load_us > 0 && !sorder_failures);
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    assert(so_mock.queue_calls == 1 && sorder_cached_hits == 1);
    assert(sorder_files == 1 && sorder_first_loads == 1 && !sorder_repeat_loads &&
           !sorder_held);   /* one file, asked for twice */
    uint64_t other = 0x0000000700012346ULL;
    memcpy(so_mock.desc + 0x28, &other, 8);
    assert(sorder_cached(so_mock.cache, 0x30, other) == 0);
    uint64_t lower = 0x0000000600012345ULL;
    assert(sorder_cached(so_mock.cache, 0x30, lower) == 0);
    memcpy(so_mock.desc + 0x28, &key, 8);
    /* The null key: the original's second key at desc+0x30 is loaded and waited for. */
    uint8_t null_gen = X4P(0x2f529dc)[0];
    uint32_t null_low;
    memcpy(&null_low, X4P(0x2f529d8), 4);
    X4P(0x2f529dc)[0] = 7;
    uint32_t mine = 0x00012345;
    memcpy(X4P(0x2f529d8), &mine, 4);
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    uint64_t alt = 0x0000000800054321ULL;
    memcpy(so_mock.desc + 0x30, &alt, 8);
    low = 0x54321;
    memcpy(so_mock.node + 0x20, &low, 4);
    so_mock.node[0x24] = 8;
    so_mock.queue_key = alt;
    so_mock.loader_delay = 5;
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    test_so_join();
    assert(sorder_alt_keys == 1 && sorder_loads == 2 && so_mock.queue_calls == 2 && !sorder_failures);
    X4P(0x2f529dc)[0] = null_gen;
    memcpy(X4P(0x2f529d8), &null_low, 4);
    /* A no-load key passes through untouched. */
    uint8_t skip_gen = X4P(0x31beb04)[0];
    uint32_t skip_low;
    memcpy(&skip_low, X4P(0x31beb00), 4);
    X4P(0x31beb04)[0] = 7;
    memcpy(X4P(0x31beb00), &mine, 4);
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == 0);
    assert(sorder_passed == 1 && so_mock.queue_calls == 2);
    X4P(0x31beb04)[0] = skip_gen;
    memcpy(X4P(0x31beb00), &skip_low, 4);
    low = 0x12345;
    memcpy(so_mock.node + 0x20, &low, 4);
    so_mock.node[0x24] = 7;
    so_mock.queue_key = key;
    /* A resident asset (not in the cache) and keys the manager rejects are not queued. */
    void *resident = (void *)0x77;
    memcpy(so_mock.entry[0], &resident, 8);
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == 0);
    assert(sorder_resident == 1 && so_mock.queue_calls == 2);
    memset(so_mock.entry[0], 0, 8);
    uint64_t typeless = 0x0000000000012345ULL, beyond = 0x0000000700100000ULL;
    memcpy(so_mock.desc + 0x28, &typeless, 8);
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 1000);
    memcpy(so_mock.desc + 0x28, &beyond, 8);
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 1000);
    sorder_loader unmanaged = loader;
    unmanaged.manager = NULL;
    memcpy(so_mock.desc + 0x28, &key, 8);
    sorder_request_with(test_so_request, &unmanaged, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 1000);
    assert(sorder_invalid == 3 && so_mock.queue_calls == 2 && !sorder_failures);
    /* A load that ends without the file in the cache: counted, the original asks as usual. */
    so_mock.loader_files = 0;
    so_mock.loader_delay = 5;
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == 0);
    test_so_join();
    assert(sorder_unloaded == 1 && sorder_loads == 2 && so_mock.queue_calls == 3 && !sorder_failures);
    so_mock.loader_files = 1;
    so_mock.loader_delay = UINT32_MAX;
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 20) == 0);
    assert(sorder_failures == 1 && !strcmp(sorder_stage, "sync_timeout") && so_mock.queue_calls == 4);
    sorder_failures = 0;
    sorder_mode = SORDER_WAIT;
    so_mock.request_calls = 0;
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 20);
    assert(so_mock.request_calls == 1 && so_mock.queue_calls == 4); /* not sync: straight to the original */
    /* The snapshot's boot frames (boot phase 2): while the manager's loading flag is set X4 loads synchronously itself (the
     * original, boot_native=); once it is clear the file is loaded and waited for as in an admitted frame (boot_loads=).
     * Without boot mode or before the load (phase 1): the original. */
    sorder_mode = SORDER_SYNC;
    boot_mode = 1;
    boot_phase = 2;
    so_mock.request_calls = 0;
    so_mock.manager[SORDER_LOADING] = 1;
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 20);
    assert(so_mock.request_calls == 1 && so_mock.queue_calls == 4 && sorder_boot_native == 1 &&
           !sorder_boot_loads);
    so_mock.manager[SORDER_LOADING] = 0;
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    so_mock.loader_delay = 5; /* not cached: a load */
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    test_so_join();
    assert(so_mock.request_calls == 2 && so_mock.queue_calls == 5 && sorder_boot_loads == 1 &&
           sorder_loads == 3 && !sorder_failures);
    char boot_status[1024];
    assert(sorder_status(boot_status, sizeof(boot_status)) &&
           strstr(boot_status, " boot_loads=1 boot_native=1"));
    boot_mode = 0;
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 20);
    boot_mode = 1;
    boot_phase = 1;
    sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT, TEST_SO_MAP,
                        (void *)8, (void *)9, 5, 6, 7, 20);
    assert(so_mock.request_calls == 4 && so_mock.queue_calls == 5 && sorder_boot_native == 1);
    boot_phase = 3;
    /* Keep: the file the builder gets (cached or loaded) takes one more reference (count +8 of the node's file +0x28), once
     * per file; a file collected without keep and loaded again counts as a repeat load. The layout check refuses keep on
     * the zero image. */
    assert(!sorder_keep(1) && !sorder_keep_on && sorder_keep(0));
    static __attribute__((aligned(8))) unsigned char test_so_file[0x10];
    uint32_t refs = 1;
    memcpy(test_so_file + 8, &refs, 4);
    void *file_at = test_so_file;
    memcpy(so_mock.node + 0x28, &file_at, 8);
    uint64_t files0 = sorder_files, first0 = sorder_first_loads, repeat0 = sorder_repeat_loads;
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    so_mock.loader_delay = 5; /* collected (keep off): the next ask loads it again */
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    test_so_join();
    assert(sorder_repeat_loads == repeat0 + 1 && sorder_first_loads == first0 && sorder_files == files0 &&
           !sorder_held && !sorder_failures);
    sorder_keep_on = 1;
    for (unsigned i = 0; i < 2; i++) {
        assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                                   TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    }
    memcpy(&refs, test_so_file + 8, 4);
    assert(refs == 2 && sorder_held == 1 && !sorder_failures); /* held once */
    uint64_t fresh = 0x0000000700012346ULL;
    memcpy(so_mock.desc + 0x28, &fresh, 8);
    low = 0x12346;
    memcpy(so_mock.node + 0x20, &low, 4);
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    so_mock.queue_key = fresh; /* a new file: loaded, then held */
    assert(sorder_request_with(test_so_request, &loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 1000) == TEST_SO_BUILT);
    test_so_join();
    memcpy(&refs, test_so_file + 8, 4);
    assert(refs == 3 && sorder_held == 2 && sorder_first_loads == first0 + 1 && sorder_files == files0 + 1);
    char keep_status[1536];
    assert(sorder_status(keep_status, sizeof(keep_status)) && strstr(keep_status, " keep=1 files=") &&
           strstr(keep_status, " held=2 held_full=0"));
    memset(so_mock.node + 0x28, 0, 8);
    sorder_keep_on = 0;
    so_mock.queue_key = key;
    memcpy(so_mock.desc + 0x28, &key, 8);
    low = 0x12345;
    memcpy(so_mock.node + 0x20, &low, 4);
    memset(sorder_seen, 0, sizeof(sorder_seen));
    sorder_files = sorder_first_loads = sorder_repeat_loads = sorder_held = sorder_held_full = 0;
    /* A stalled loader cannot delay a direct request. An absent file still counts as unloaded. */
    assert(!sorder_direct_target());
    /* Read X4LAN_SHAPE_DIRECT once. Only zero selects the queue. */
    sorder_direct_env = 0;
    assert(SetEnvironmentVariableA("X4LAN_SHAPE_DIRECT", "0") && !sorder_direct_allowed() &&
           !sorder_direct_allowed());
    assert(SetEnvironmentVariableA("X4LAN_SHAPE_DIRECT", NULL));
    assert(!sorder_direct_allowed()); /* read once */
    sorder_direct_env = 0;
    assert(sorder_direct_allowed());
    sorder_direct_env = 0;
    sorder_loader direct_loader = loader;
    direct_loader.direct = test_so_direct;
    so_mock.loader_delay = UINT32_MAX;
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    const unsigned queued0 = so_mock.queue_calls;
    const uint64_t loads0 = sorder_loads, unloaded0 = sorder_unloaded;
    assert(sorder_request_with(test_so_request, &direct_loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 20) == TEST_SO_BUILT);
    assert(so_mock.direct_calls == 1 && so_mock.queue_calls == queued0 && sorder_loads == loads0 + 1 &&
           sorder_direct == 1 && !sorder_failures);
    assert(so_mock.direct_thread == GetCurrentThreadId() && so_mock.direct_request[0] == (uint32_t)key &&
           so_mock.direct_request[1] == (uint32_t)(key >> 32) &&
           so_mock.direct_request[2] == SORDER_SYNC_FLAGS &&
           so_mock.direct_request[3] == SORDER_DIRECT_QUEUE);
    assert(sorder_request_with(test_so_request, &direct_loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 20) == TEST_SO_BUILT);
    assert(so_mock.direct_calls == 1); /* cached now: no second load */
    so_mock.direct_files = 0;
    memset(so_mock.cache + TEST_SO_ROOT, 0, 8);
    assert(sorder_request_with(test_so_request, &direct_loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                               TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 20) == 0);
    assert(so_mock.direct_calls == 2 && sorder_unloaded == unloaded0 + 1 && sorder_loads == loads0 + 1 &&
           sorder_direct == 2 && !sorder_failures);
    so_mock.direct_files = 1;
    void *resident_direct = (void *)0x77;
    memcpy(so_mock.entry[0], &resident_direct, 8); /* resident: no load either way */
    sorder_request_with(test_so_request, &direct_loader, so_mock.cache, so_mock.desc, TEST_SO_KEY_AT,
                        TEST_SO_MAP, (void *)8, (void *)9, 5, 6, 7, 20);
    assert(so_mock.direct_calls == 2);
    memset(so_mock.entry[0], 0, 8);
    char direct_status[1536];
    assert(sorder_status(direct_status, sizeof(direct_status)) &&
           strstr(direct_status, " held_full=0 direct=2"));
    so_mock.loader_delay = 5;
    sorder_direct = 0;
    memset(sorder_seen, 0, sizeof(sorder_seen));
    sorder_files = sorder_first_loads = sorder_repeat_loads = sorder_held = sorder_held_full = 0;
    CloseHandle(so_mock.done);
    DeleteCriticalSection(&so_mock.sync_lock);
    VirtualFree(so_mock.manager, 0, MEM_RELEASE);
    so_mock.manager = NULL;
    /* Every mode: the apply's NotifyShapeChanged always asks for new mass properties (live frames only). */
    sorder_notify_with(test_so_notify, (void *)0x1d0, (void *)0x8, (void *)0x40, 0xab00, 1);
    assert(so_mock.notify_update == 0xab01 && so_mock.notify_activation == 1 && sorder_mass_forced == 1);
    sorder_notify_with(test_so_notify, (void *)0x1d0, (void *)0x8, (void *)0x40, 1, 0);
    assert(so_mock.notify_update == 1 && sorder_mass_forced == 1);
    boot_phase = 2;
    sorder_notify_with(test_so_notify, (void *)0x1d0, (void *)0x8, (void *)0x40, 0,
                       1); /* boot frames too (long-L17) */
    assert(so_mock.notify_update == 1 && sorder_mass_forced == 2 && sorder_boot_forced == 1);
    boot_phase = 3;
    ui_thread = GetCurrentThreadId() + 1;
    sorder_notify_with(test_so_notify, (void *)0x1d0, (void *)0x8, (void *)0x40, 0, 1);
    assert(so_mock.notify_update == 0 && sorder_mass_forced == 2);
    ui_thread = GetCurrentThreadId();
    DeleteCriticalSection((CRITICAL_SECTION *)so_mock.cache);
    sorder_requests = sorder_cached_hits = sorder_loads = sorder_load_us = sorder_load_max_us =
            sorder_passed = sorder_alt_keys = sorder_mass_forced = 0;
    sorder_resident = sorder_invalid = sorder_unloaded = sorder_boot_moves = sorder_boot_forced =
            sorder_boot_loads = sorder_boot_native = 0;
    sorder_mode = SORDER_OFF;
    sorder_waits = sorder_wait_passes = sorder_wait_us = sorder_wait_max_us = sorder_last_pending = 0;
    sorder_given_up = sorder_given_up_file = sorder_late = sorder_late_file = sorder_behind_file = 0;
    sorder_installed = 0;
    /* Arming refusals on the zero image. */
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    assert(!sorder_arm(SORDER_WAIT) && !strcmp(sorder_stage, "site") && !sorder_installed &&
           sorder_mode == SORDER_OFF);
    assert(!sorder_arm(SORDER_OFF) && !sorder_arm(SORDER_SYNC + 1));
    stats.issued = 1;
    assert(!sorder_arm(SORDER_PLACE));
    stats.issued = 0;
    boot_phase = 2;
    assert(!sorder_arm(SORDER_PLACE));
    boot_phase = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!sorder_arm(SORDER_PLACE));
    ui_thread = GetCurrentThreadId();
    /* Call sites: swap, ownership, restore (the plain image's original calls). */
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        unsigned char call[5] = {0xe8};
        int32_t rel = (int32_t)(sorder_calls[i].target - (sorder_calls[i].rva + 5));
        memcpy(call + 1, &rel, 4);
        memcpy(X4P(sorder_calls[i].rva), call, 5);
    }
    if (!sorder_stubs) {
        sorder_stubs = sorder_alloc_near(SORDER_STUB_SIZE);
    }
    assert(sorder_stubs && sorder_write_stubs() && sorder_stubs_owned());
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        assert(sorder_call_state(i) == 0 && sorder_cas(i, sorder_rel_to(i, X4P(sorder_calls[i].target)),
                                                       sorder_rel_to(i, sorder_stub(i))));
        sorder_done |= 1u << i;
        assert(sorder_call_state(i) == 1);
    }
    sorder_installed = 1;
    assert(sorder_owned());
    X4P(sorder_calls[0].rva + 3)[0] ^= 1;
    assert(!sorder_owned());
    X4P(sorder_calls[0].rva + 3)[0] ^= 1;
    assert(sorder_owned());
    sorder_restore();
    assert(!sorder_installed && sorder_restored && !sorder_done);
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        assert(sorder_call_state(i) == 0);
        memset(X4P(sorder_calls[i].rva), 0, 5);
    }
    sorder_restored = 0;
    sorder_stage = "idle";
    sorder_rows = 0;
    sorder_moves = sorder_removals = sorder_appends = sorder_native = 0;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("shape order in-place replacement/native/fail-closed/swap tests PASS\n");
}
#include "x4/tests/test_shape_direct.h"

static void test_shape_order_native_image(const char *path) {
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
    assert(sorder_pins_ok());
    sorder_mode = SORDER_WAIT;
    assert(sorder_pins_ok());
    sorder_mode = SORDER_SYNC;
    assert(sorder_pins_ok());
    /* The builder's lookups: cache *0x6cf1518, shape map +0x30 with the key at desc+0x28, mesh map +0x70 with desc+0x20;
     * a miss asks GetAssetIntern(*0x391bd78, key, 0, 1). */
    assert(X4REL(0xc0da1u, *(int32_t *)(X4P(0xc0d9d))) == SORDER_CACHE);
    assert(!memcmp(X4P(0xb1da5), "\x4d\x8d\x4f\x30", 4) && !memcmp(X4P(0xb20c6), "\x4d\x8d\x4f\x70", 4));
    assert(!memcmp(X4P(0xb1e4c), "\x41\xb9\x01\x00\x00\x00\x45\x33\xc0\x48\x8b\x56\x28\x48\x8b\x0d", 16) &&
           X4REL(0xb1e60u, *(int32_t *)(X4P(0xb1e5c))) == SORDER_ASSET_MANAGER);
    assert(!memcmp(X4P(0xb217c), "\x41\xb9\x01\x00\x00\x00\x45\x33\xc0\x48\x8b\x56\x20\x48\x8b\x0d", 16) &&
           X4REL(0xb2190u, *(int32_t *)(X4P(0xb218c))) == SORDER_ASSET_MANAGER);
    assert(X4P(0xb1e60)[0] == 0xe8 && X4REL(0xb1e65u, *(int32_t *)(X4P(0xb1e61))) == SORDER_ASSET);
    /* GetAssetIntern queues and returns NULL during play (r8b=0, loading flag clear); its r8b=1 branch is the
     * synchronous load sorder_request uses: lock 0x6b60ec0, queue 0x14bb1d0 with |0x20, wait on *0x6b60ee8. */
    assert(!memcmp(X4P(0x14bad02), "\x80\xbd\x60\x46\x10\x00\x00", 7) &&
           !memcmp(X4P(0x14bad0b), "\x45\x84\xff", 3) && !memcmp(X4P(0x14bad10), "\x83\xcf\x40", 3));
    assert(*(uint32_t *)(X4P(0x14bad04)) ==
           SORDER_LOADING); /* the loading flag the boot frames read (sorder_sync_frame) */
    assert(!memcmp(X4P(0x14babdb), "\x4c\x8d\x05", 3) &&
           X4REL(0x14babe2u, *(int32_t *)(X4P(0x14babde))) == SORDER_ASSET_LIMITS);
    assert(!memcmp(X4P(0x14babf1), "\x48\x05\x68\xad\x00\x00", 6) &&
           !memcmp(X4P(0x14babfb), "\x48\x6b\xf2\x58", 4));
    assert(!memcmp(X4P(0x14bad57), "\x48\x8d\x1d", 3) &&
           X4REL(0x14bad5eu, *(int32_t *)(X4P(0x14bad5a))) == SORDER_SYNC_LOCK);
    assert(!memcmp(X4P(0x14bad6d), "\x83\xcf\x20", 3) && X4P(0x14bad7b)[0] == 0xe8 &&
           X4REL(0x14bad80u, *(int32_t *)(X4P(0x14bad7c))) == SORDER_QUEUE);
    assert(!memcmp(X4P(0x14bad85), "\x48\x8b\x0d", 3) &&
           X4REL(0x14bad8cu, *(int32_t *)(X4P(0x14bad88))) == SORDER_SYNC_DONE);
    test_shape_direct_image();
    /* The loader releases the semaphore after a 0x20 file; the semaphore is CreateSemaphoreW(0, 0, 1, 0), the lock set up at startup. */
    assert(!memcmp(X4P(0x14dc8c5), "\x40\xf6\xc6\x20", 4) &&
           X4REL(0x14dc8d9u, *(int32_t *)(X4P(0x14dc8d5))) == SORDER_SYNC_DONE);
    assert(!memcmp(X4P(0x933c4), "\x45\x33\xc9\x33\xd2\x33\xc9\x45\x8d\x41\x01\xff\x15", 13) &&
           X4REL(0x933e3u, *(int32_t *)(X4P(0x933df))) == SORDER_SYNC_DONE);
    assert(X4REL(0x933a0u, *(int32_t *)(X4P(0x9339c))) == SORDER_SYNC_LOCK);
    /* The per-type table sizes are read-only data (types 7 and 8: 4000 entries). */
    assert(*(uint64_t *)(X4P(SORDER_ASSET_LIMITS) + 7 * 8) == 0xfa0 &&
           *(uint64_t *)(X4P(SORDER_ASSET_LIMITS) + 8 * 8) == 0xfa0);
    X4P(0xb1d70)[0] ^= 1;
    assert(!sorder_pins_ok());
    X4P(0xb1d70)[0] ^= 1;
    sorder_mode = SORDER_WAIT;
    /* Keep's layout: the collector 0xb2b90 is Scene::Step's (after the pre-pass, both maps) and the scene's end; it erases a
     * node whose file's count (+8 of node+0x28) is 1. The shape lookup returns node+0x28; the builder takes a reference. */
    assert(sorder_keep_layout_ok() && sorder_keep(1) && sorder_keep_on && sorder_keep(0) && !sorder_keep_on);
    assert(X4P(0xba67a)[0] == 0xe8 && X4REL(0xba67fu, *(int32_t *)(X4P(0xba67b))) == 0xb2b90u &&
           X4REL(0xba688u, *(int32_t *)(X4P(0xba684))) == 0xb2b90u);
    assert(!memcmp(X4P(0xba676), "\x48\x8d\x4b\x30", 4) && !memcmp(X4P(0xba67f), "\x48\x8d\x4b\x70", 4));
    assert(X4REL(0xba669u, *(int32_t *)(X4P(0xba665))) == SORDER_CACHE);
    assert(!memcmp(X4P(0xb2c38), "\x48\x8d\x51\x08\xb8\xff\xff\xff\xff\xf0\x0f\xc1\x02",
                   13)); /* the erase drops the cache's reference */
    X4P(SORDER_COLLECT + 13)[0] ^= 1;
    assert(!sorder_keep_layout_ok() && !sorder_keep(1));
    X4P(SORDER_COLLECT + 13)[0] ^= 1;
    /* The null key's second key at desc+0x30 (both lookups), loaded by 0xf522d0 through the same GetAssetIntern. */
    assert(!memcmp(X4P(0xb1d8e), "\x48\x8b\x5a\x30", 4) && !memcmp(X4P(0xb20af), "\x48\x8b\x5a\x30", 4));
    assert(X4P(0xf5233a)[0] == 0xe8 && X4REL(0xf5233fu, *(int32_t *)(X4P(0xf5233b))) == SORDER_ASSET &&
           !memcmp(X4P(0xf5231f), "\x48\x8b\x51\x30", 4));
    /* The apply asks for new mass properties only when record +0x3a and +0x39 are 0; NotifyShapeChanged then calls
     * SetMassProperties(motion, allowed DOFs, shape mass properties) when the body has motion properties. */
    assert(!memcmp(X4P(0xc7ec4), "\x0f\xb6\x43\x3a", 4) && !memcmp(X4P(0xc7ed9), "\x38\x43\x39", 3) &&
           !memcmp(X4P(0xc7ede), "\x41\xb1\x01", 3));
    assert(!memcmp(X4P(0x140628b), "\x84\xdb", 2) &&
           !memcmp(X4P(0x140628f), "\x48\x8b\x5f\x48\x48\x85\xdb", 7) && X4P(0x14062b4)[0] == 0xe8);
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        assert(sorder_call_state(i) == 0);
    }
    /* The ready-list producers: request map +0x6c0 -> ready list +0x740, +0x700 -> +0x1750, under system+0x698. */
    assert(!memcmp(X4P(0xbdaf4), "\x4c\x8b\x5f\x20\x4d\x8d\x93\xc0\x06\x00\x00", 11) &&
           !memcmp(X4P(0xbdb66), "\x49\x8d\x8b\x40\x07\x00\x00", 7));
    assert(!memcmp(X4P(0xbdbd4), "\x4c\x8b\x5f\x20\x4d\x8d\x93\x00\x07\x00\x00", 11) &&
           *(uint32_t *)(X4P(0xbdade) + 3) == 0x698);
    assert(*(uint32_t *)(X4P(0xbdbbe) + 3) == 0x698 && *(uint32_t *)(X4P(0xbdb69)) == 0x740);
    X4P(0xbdc90)[0] ^= 1;
    assert(!sorder_pins_ok());
    X4P(0xbdc90)[0] ^= 1;
    sorder_mode = SORDER_OFF;
    assert(sorder_pins_ok());
    /* The apply removes child edi of the compound (r15), then appends the new child to the same compound. */
    assert(!memcmp(X4P(0xc803f), "\x8b\xd7\x49\x8b\xcf", 5) && !memcmp(X4P(0xc8284), "\x49\x8b\xcf", 3));
    /* Pre-pass 0xbdc80 hands ready requests to 0xc7e30 (two lists). */
    assert(X4REL(0xbde8au, *(int32_t *)(X4P(0xbde86))) == 0xc7e30u &&
           X4REL(0xbe2cau, *(int32_t *)(X4P(0xbe2c6))) == 0xc7e30u);
    /* RemoveShape and the append both finish with CalculateSubShapeBounds. */
    assert(X4P(0x140cf0e)[0] == 0xe9 && X4REL(0x140cf13u, *(int32_t *)(X4P(0x140cf0f))) == SORDER_BOUNDS);
    assert(X4P(0x140ce1c)[0] == 0xe8 && X4REL(0x140ce21u, *(int32_t *)(X4P(0x140ce1d))) == SORDER_BOUNDS);
    X4P(0x140cb20)[0] ^= 1;
    assert(!sorder_pins_ok());
    X4P(0x140cb20)[0] ^= 1;
    X4P(sorder_calls[1].rva + 1)[0] ^= 1;
    assert(sorder_call_state(1) < 0 && !sorder_pins_ok());
    X4P(sorder_calls[1].rva + 1)[0] ^= 1;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("shape order native pins, apply sequence, pre-pass callers and bounds calls verified");
}
