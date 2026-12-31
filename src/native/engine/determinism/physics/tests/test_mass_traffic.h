/* native_gate_mass_traffic: the counted TryEnter and frame-start wait, the
 * join and RNG point (sync and observe), patch CAS/restore, refusals, the
 * status bounds and the pinned build. */
static __declspec(align(16)) unsigned char test_mt_task[0x100];
static uint64_t test_mt_slot[0x400 / 8];
static volatile LONG test_mt_held, test_mt_go;
static DWORD WINAPI test_mt_holder(LPVOID unused) {
    (void)unused;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(MT_LOCK));
    EnterCriticalSection(lock);
    InterlockedExchange(&test_mt_held, 1);
    while (!InterlockedCompareExchange(&test_mt_go, 0, 0)) {
        Sleep(1);
    }
    LeaveCriticalSection(lock);
    return 0;
}
static DWORD WINAPI test_mt_finisher(LPVOID ms) {
    Sleep(ms ? *(const DWORD *)ms : 500); /* the join must find the pass still running, on a loaded PC too */
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(test_mt_task + MT_TASK_LOCK);
    EnterCriticalSection(lock);
    test_mt_task[MT_READY] = 1;
    LeaveCriticalSection(lock);
    return 0;
}
static DWORD WINAPI test_mt_spin(LPVOID stop) {
    while (!InterlockedCompareExchange((volatile LONG *)stop, 0, 0)) {
        YieldProcessor();
    }
    return 0;
}
static DWORD WINAPI test_mt_region_late(LPVOID task) {
    Sleep(1300);
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)((unsigned char *)task + MT_REGION_LOCK);
    EnterCriticalSection(lock);
    ((unsigned char *)task)[MT_REGION_READY] = 1;
    LeaveCriticalSection(lock);
    return 0;
}
/* X4's teardown wait on a task (0x9ecb87..0x9ecbd7): under the lock, ready 0 means a pass runs. */
static DWORD WINAPI test_mt_teardown_wait(LPVOID task) {
    unsigned char *t = (unsigned char *)task;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(t + MT_REGION_LOCK);
    HANDLE done;
    memcpy(&done, t + MT_REGION_READY + MT_DONE, sizeof(done));
    EnterCriticalSection(lock);
    if (t[MT_REGION_READY]) {
        LeaveCriticalSection(lock);
        return 0xbad;
    }
    ResetEvent(done);
    InterlockedExchange((volatile LONG *)(t + MT_REGION_READY + MT_WAITER), 1);
    LeaveCriticalSection(lock);
    DWORD got = WaitForSingleObject(done, 10000);
    InterlockedExchange((volatile LONG *)(t + MT_REGION_READY + MT_WAITER), 0);
    return got;
}
/* In place of the region thread after the join's wake: the pass is done at once (the byte under the lock, parked again),
 * with the draws of one pass on its word; the wake event must have been set. */
#ifndef X4MP_RUST_MASS_TRAFFIC
/* A region is new and X4 rests: who ends that (perf/sector_owner/region_rests.rs) lets a pass run again. */
static unsigned test_mt_dues;
static void test_mt_due(void *manager) {
    const LONG one = 1;
    memcpy((unsigned char *)manager + MT_REGION_WORK, &one, sizeof(one));
    ++test_mt_dues;
}
#endif
static unsigned test_mt_own_runs, test_mt_own_unwoken;
static uint64_t *test_mt_own_slot;
static void test_mt_own_pass(unsigned char *task) {
    HANDLE wake;
    memcpy(&wake, task + MT_REGION_WAKE, sizeof(wake));
    if (WaitForSingleObject(wake, 0) != WAIT_OBJECT_0) {
        ++test_mt_own_unwoken;
    }
    ResetEvent(wake);
    ++test_mt_own_runs;
    if (test_mt_own_slot) {
        test_mt_own_slot[0x318 / 8] = render_rng_step(test_mt_own_slot[0x318 / 8]);
    }
    EnterCriticalSection((CRITICAL_SECTION *)(task + MT_REGION_LOCK));
    task[MT_REGION_READY] = 1;
    LeaveCriticalSection((CRITICAL_SECTION *)(task + MT_REGION_LOCK));
}
static void test_mt_reset(void) {
    mt_installed = mt_restored = mt_patched = 0;
    mt_active = 0;
    mt_failures = 0;
    mt_stage = "idle";
    mt_worker_waits = mt_worker_wakes = mt_try_total = mt_try_failed = mt_frame_try = mt_frame_failed = 0;
    mt_stride = 1;
    mt_stride_skips = 0;
    mt_teardown_gives = 0;
    mt_region_own = mt_region_own_only = 0;
    mt_region_starts = mt_region_outside = mt_region_outside_tick = 0;
    mt_region_start_test = NULL;
    mt_frame = UINT64_MAX;
    mt_first_skip = 0;
    mt_pass_reset(&mt_traffic);
    mt_pass_reset(&mt_region);
    memset(mt_site_done, 0, sizeof(mt_site_done));
    mt_quit_done = 0;
    mt_quit_waits = mt_quit_gives = 0;
}
static void test_mt_write_sites(void) {
    for (unsigned i = 0; i < MT_SITES; i++) {
        unsigned char *p = X4P(mt_sites[i].rva);
        p[0] = 0xff;
        p[1] = 0x15;
        int32_t d = mt_disp_to(mt_sites[i].rva, X4P(mt_sites[i].iat));
        memcpy(p + 2, &d, 4);
    }
}
static void test_mass_traffic(void) {
    uint64_t saved_issued = stats.issued, saved_completed = stats.completed;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    unsigned char *saved_slot = mt_traffic.slot;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(MT_LOCK));
    InitializeCriticalSection(lock);
    test_mt_reset();
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    /* Arm refusals: inactive, wrong thread, after the boot, bad mode; a zero image fails the pins. */
    stats.active = 0;
    assert(!mt_arm(MT_SYNC));
    stats.active = 1;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!mt_arm(MT_SYNC));
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!mt_arm(MT_SYNC));
    boot_phase = 0;
    stats.issued = 1;
    assert(!mt_arm(MT_OBSERVE));
    stats.issued = 0;
    assert(!mt_arm(MT_OFF) && !mt_arm(7));
    assert(!mt_arm(MT_SYNC) && !strcmp(mt_stage, "pins") && !mt_installed && !mt_active);
    /* TryEnter: counted only while active and admitted, on g_MassTrafficLock only. */
    boot_phase = 3;
    stats.issued = 7;
    assert(mt_try_enter(lock) && !mt_try_total);
    LeaveCriticalSection(lock);
    mt_active = 1;
    mt_traffic.mode = MT_OBSERVE;
    assert(mt_try_enter(lock) && mt_try_total == 1 && mt_frame_try == 1 && mt_frame == 7 && !mt_try_failed);
    LeaveCriticalSection(lock);
    CRITICAL_SECTION other;
    InitializeCriticalSection(&other);
    assert(mt_try_enter(&other) && mt_try_total == 1);
    LeaveCriticalSection(&other);
    boot_phase = 2;
    assert(mt_try_enter(lock) && mt_try_total == 1);
    LeaveCriticalSection(lock);
    boot_phase = 3;
    /* Held by another thread (the pass): skipped, counted; observe never fails. */
    test_mt_held = test_mt_go = 0;
    HANDLE holder = CreateThread(NULL, 0, test_mt_holder, NULL, 0, NULL);
    assert(holder);
    while (!InterlockedCompareExchange(&test_mt_held, 0, 0)) {
        Sleep(1);
    }
    assert(!mt_try_enter(lock) && mt_try_failed == 1 && mt_frame_failed == 1 && mt_first_skip == 7 &&
           !mt_failures);
    /* Sync: before the first join a skip is legitimate (load-time pass), after it fails closed. */
    mt_traffic.mode = MT_SYNC;
    assert(!mt_try_enter(lock) && !mt_failures);
    mt_traffic.joins = 1;
    assert(!mt_try_enter(lock) && mt_failures == 1 && !strcmp(mt_stage, "skipped") && !mt_check());
    InterlockedExchange(&test_mt_go, 1);
    WaitForSingleObject(holder, 5000);
    CloseHandle(holder);
    stats.issued = 8;
    assert(mt_try_enter(lock) && mt_frame == 8 && mt_frame_try == 1 && !mt_frame_failed && mt_try_total == 5);
    LeaveCriticalSection(lock);
    /* The frame-start wait: only g_semSimStart is counted. */
    HANDLE start = CreateEventW(NULL, TRUE, TRUE, NULL), unrelated = CreateEventW(NULL, TRUE, TRUE, NULL);
    assert(start && unrelated);
    *(HANDLE *)(X4P(MT_SEM_START)) = start;
    assert(mt_wait(start, 0) == WAIT_OBJECT_0 && mt_worker_waits == 1 && mt_worker_wakes == 1);
    assert(mt_wait(unrelated, 0) == WAIT_OBJECT_0 && mt_worker_waits == 1);
    /* Sync join. No task: nothing to join. */
    test_mt_reset();
    mt_active = 1;
    mt_traffic.mode = MT_SYNC;
    stats.issued = 10;
    *(void **)(X4P(MT_TASK)) = NULL;
    assert(mt_join(10, 50) && mt_traffic.absent == 1);
    memset(test_mt_task, 0, sizeof(test_mt_task));
    InitializeCriticalSection((CRITICAL_SECTION *)(test_mt_task + MT_TASK_LOCK));
    *(void **)(X4P(MT_TASK)) = test_mt_task;
    mt_traffic.slot = (unsigned char *)test_mt_slot;
    memset(test_mt_slot, 0, sizeof(test_mt_slot));
    /* The MoveWorker has not reached its frame-start wait: fail closed. */
    assert(!mt_join(10, 30) && !strcmp(mt_stage, "worker") && mt_failures == 1);
    mt_failures = 0;
    /* Worker parked, pass done: joined, the next pass seeded with the completed tick's key. */
    mt_worker_waits = 3;
    mt_worker_wakes = 2;
    test_mt_task[MT_READY] = 1;
    assert(mt_join(10, 1000) && mt_traffic.joins == 1 && !mt_traffic.busy && mt_traffic.seeds == 1 &&
           mt_traffic.seeded && !mt_traffic.draws);
    assert(test_mt_slot[0x318 / 8] == lockstep_seed(MT_DOMAIN, 10, 0, 0, 0, 0) &&
           mt_traffic.seed == test_mt_slot[0x318 / 8]);
    /* A running pass is waited for; its draws are counted from our seed. */
    uint64_t w = mt_traffic.seed;
    for (unsigned i = 0; i < 5; i++) {
        w = render_rng_step(w);
    }
    test_mt_slot[0x318 / 8] = w;
    test_mt_task[MT_READY] = 0;
    HANDLE finisher = CreateThread(NULL, 0, test_mt_finisher, NULL, 0, NULL);
    assert(finisher);
    assert(mt_join(11, 5000) && mt_traffic.joins == 2 && mt_traffic.busy == 1 && mt_traffic.draws == 5 &&
           mt_traffic.total_draws == 5 && mt_traffic.word == w);
    WaitForSingleObject(finisher, 5000);
    CloseHandle(finisher);
    assert(test_mt_slot[0x318 / 8] == lockstep_seed(MT_DOMAIN, 11, 0, 0, 0, 0) && mt_traffic.seeds == 2 &&
           mt_traffic.total_wait_us >= mt_traffic.wait_us);
    /* A word the generator does not reach from the seed: unknown draws, still joined. */
    test_mt_slot[0x318 / 8] = 0x1234;
    assert(mt_join(12, 1000) && mt_traffic.draws_unknown == 1 && mt_traffic.total_draws == 5);
    /* A slow PC: the pass ends after 5.2 s (a player's game, 23 December), and the game goes on. */
    {
        const mt_pass before = mt_traffic;
        const uint64_t word = test_mt_slot[0x318 / 8];
        test_mt_task[MT_READY] = 0;
        DWORD ms = 5200;
        HANDLE slow = CreateThread(NULL, 0, test_mt_finisher, &ms, 0, NULL);
        assert(slow);
        assert(mt_join(13, MT_TIMEOUT_MS) && !mt_failures && mt_traffic.wait_us >= 5000000 &&
               mt_traffic.joins == before.joins + 1);
        WaitForSingleObject(slow, 5000);
        CloseHandle(slow);
        mt_traffic = before;
        test_mt_slot[0x318 / 8] = word;
    }
    /* The pass never completes: fail closed. */
    test_mt_task[MT_READY] = 0;
    assert(!mt_join(13, 30) && !strcmp(mt_stage, "pass"));
    mt_failures = 0;
    test_mt_task[MT_READY] = 1;
    /* No MassTraffic thread: sync fails closed, observe only reports. */
    mt_traffic.slot = NULL;
    {
        unsigned char *found = mt_find_slot(L"MassTrafficUpdateTask", NULL);
        assert(!found); /* the test process has no such thread */
        assert(!mt_join(14, 1000) && !strcmp(mt_stage, "thread"));
        mt_failures = 0;
    }
    /* Observe: never waits; busy or unknown are counted, words sampled when idle. */
    test_mt_reset();
    mt_active = 1;
    mt_traffic.mode = MT_OBSERVE;
    mt_traffic.slot = (unsigned char *)test_mt_slot;
    mt_worker_waits = mt_worker_wakes = 4;
    assert(mt_join(20, 5000) && mt_traffic.unknown == 1 && !mt_traffic.joins);
    mt_worker_waits = 5;
    test_mt_task[MT_READY] = 0;
    assert(mt_join(21, 5000) && mt_traffic.busy == 1);
    test_mt_task[MT_READY] = 1;
    test_mt_slot[0x318 / 8] = 0x77;
    assert(mt_join(22, 5000) && mt_traffic.sampled && mt_traffic.word == 0x77 && !mt_traffic.draws &&
           !mt_traffic.seeds);
    w = 0x77;
    for (unsigned i = 0; i < 3; i++) {
        w = render_rng_step(w);
    }
    test_mt_slot[0x318 / 8] = w;
    assert(mt_join(23, 5000) && mt_traffic.draws == 3 &&
           test_mt_slot[0x318 / 8] == w); /* observe never writes the word */
    mt_active = 0;
    assert(mt_join(24, 5000) && mt_traffic.draws == 3);
    /* Region pass: its own task, lock +0x118 and ready byte +0x140, its own thread word and key. */
    test_mt_reset();
    mt_active = 1;
    mt_region.mode = MT_SYNC;
    mt_traffic.mode = MT_OFF;
    static __declspec(align(16)) unsigned char region_task[0x200];
    static uint64_t region_slot[0x400 / 8];
    memset(region_task, 0, sizeof(region_task));
    memset(region_slot, 0, sizeof(region_slot));
    InitializeCriticalSection((CRITICAL_SECTION *)(region_task + MT_REGION_LOCK));
    *(void **)(X4P(MT_REGION_TASK)) = region_task;
    mt_region.slot = (unsigned char *)region_slot;
    mt_worker_waits = mt_worker_wakes = 7;
    assert(!mt_join(30, 30) && !strcmp(mt_stage, "worker"));
    mt_failures = 0;
    mt_worker_waits = 8;
    region_task[MT_REGION_READY] = 1;
    assert(mt_join(30, 1000) && mt_region.joins == 1 && mt_region.seeds == 1 &&
           region_slot[0x318 / 8] == lockstep_seed(MT_REGION_DOMAIN, 30, 0, 0, 0, 0));
    assert(!mt_traffic.joins && !mt_traffic.absent); /* traffic off */
    w = mt_region.seed;
    for (unsigned i = 0; i < 9; i++) {
        w = render_rng_step(w);
    }
    region_slot[0x318 / 8] = w;
    region_task[MT_REGION_READY] = 0;
    mt_region.timeout_ms = 30;
    assert(!mt_join(31, 30) && !strcmp(mt_stage, "region_pass"));
    mt_region.timeout_ms = MT_REGION_TIMEOUT_MS;
    mt_failures = 0;
    region_task[MT_REGION_READY] = 1;
    assert(mt_join(31, 1000) && mt_region.draws == 9 && mt_region.joins == 2);
    /* Both passes: traffic first, then region; a missing region task is only counted. */
    mt_traffic.mode = MT_SYNC;
    mt_traffic.slot = (unsigned char *)test_mt_slot;
    test_mt_task[MT_READY] = 1;
    assert(mt_join(32, 1000) && mt_traffic.joins == 1 && mt_region.joins == 3);
    *(void **)(X4P(MT_REGION_TASK)) = NULL;
    assert(mt_join(33, 1000) && mt_region.absent == 1 && mt_traffic.joins == 2);
    /* Observe region: busy counted without waiting, no seed. */
    *(void **)(X4P(MT_REGION_TASK)) = region_task;
    mt_region.mode = MT_OBSERVE;
    region_task[MT_REGION_READY] = 0;
    assert(mt_join(34, 5000) && mt_region.busy == 1 && mt_region.seeds == 3);
    mt_region.slot = NULL;
    {
        DWORD id = 0;
        unsigned char *found = mt_find_slot(L"RegionManager", &id);
        assert(!found && !id);
    }
    mt_region.mode = MT_SYNC;
    region_task[MT_REGION_READY] = 1;
    assert(!mt_join(35, 1000) && !strcmp(mt_stage, "region_thread"));
    mt_failures = 0;
    DeleteCriticalSection((CRITICAL_SECTION *)(region_task + MT_REGION_LOCK));
    *(void **)(X4P(MT_REGION_TASK)) = NULL;
    /* A slow pass is sampled once after 1 s: its thread's RIP and image code addresses on its stack. */
    {
        static volatile LONG spin_stop;
        spin_stop = 0;
        HANDLE spinner = CreateThread(NULL, 0, test_mt_spin, (LPVOID)&spin_stop, 0, NULL);
        assert(spinner);
        mt_pass_reset(&mt_region);
        mt_region.mode = MT_SYNC;
        mt_region.slot = (unsigned char *)region_slot;
        mt_region.thread_id = GetThreadId(spinner);
        *(void **)(X4P(MT_REGION_TASK)) = region_task;
        InitializeCriticalSection((CRITICAL_SECTION *)(region_task + MT_REGION_LOCK));
        region_task[MT_REGION_READY] = 0;
        mt_traffic.mode = MT_OFF;
        HANDLE late = CreateThread(NULL, 0, test_mt_region_late, region_task, 0, NULL);
        assert(late);
        assert(mt_join(36, 5000) && mt_region.stalls == 1 && mt_region.stall_ms >= MT_STALL_MS &&
               mt_region.stall_tick == stats.issued && mt_region.max_wait_us >= 1000000);
        WaitForSingleObject(late, 5000);
        CloseHandle(late);
        char text[512];
        assert(mt_pass_text(&mt_region, text, sizeof(text)) > 0 && strstr(text, " stalls=1 stall="));
        /* A pass that never completes is sampled again and fails closed after the (shortened) limit. */
        region_task[MT_REGION_READY] = 0;
        mt_region.timeout_ms = 1500;
        assert(!mt_join(37, 1500) && !strcmp(mt_stage, "region_pass") && mt_region.stalls == 3);
        mt_region.timeout_ms = MT_REGION_TIMEOUT_MS;
        mt_failures = 0;
        InterlockedExchange(&spin_stop, 1);
        WaitForSingleObject(spinner, 5000);
        CloseHandle(spinner);
        DeleteCriticalSection((CRITICAL_SECTION *)(region_task + MT_REGION_LOCK));
        *(void **)(X4P(MT_REGION_TASK)) = NULL;
    }
    /* Stride 3: the kick of the frame after tick T passes unless T+1 is on the stride; the byte
     * is held at 0 only between two joins and comes back at the join and at the restore. */
    {
        test_mt_reset();
        mt_active = 1;
        mt_traffic.mode = MT_SYNC;
        mt_traffic.slot = (unsigned char *)test_mt_slot;
        *(void **)(X4P(MT_TASK)) = test_mt_task;
        test_mt_task[MT_READY] = 1;
        mt_worker_waits = 1;
        mt_worker_wakes = 0;
        DWORD ui = ui_thread;
        uint64_t saved_stride_issued = stats.issued;
        stats.issued = 0;
        stats.active = 0;
        assert(!mt_stride_arm(3));
        stats.active = 1;
        ui_thread = GetCurrentThreadId() + 1;
        assert(!mt_stride_arm(3));
        ui_thread = ui;
        assert(!mt_stride_arm(0) && !mt_stride_arm(MT_STRIDE_MAX + 1));
        mt_traffic.mode = MT_OBSERVE;
        assert(!mt_stride_arm(3));
        mt_traffic.mode = MT_SYNC;
        assert(mt_stride_arm(3) && mt_stride == 3 && mt_stride_arm(3) && !mt_stride_arm(2));
        stats.issued = saved_stride_issued;
        unsigned char expect[] = {0, 0, 1, 0,
                                  0, 1, 0}; /* ready after the join at tick 30+i: kick only before 33, 36 */
        for (unsigned i = 0; i < 7; i++) {
            assert(mt_join(30 + i, 1000));
            assert(test_mt_task[MT_READY] == expect[i] && mt_traffic.held == !expect[i]);
        }
        assert(mt_traffic.joins == 7 && mt_stride_skips == 4);
        {
            char text[1024];
            assert(mt_status(text, sizeof(text)) > 0 && strstr(text, " stride=3 stride_skips=4"));
        }
        /* A real kick at the end of a frame: the join then waits for the pass. */
        mt_join(37, 1000);
        assert(test_mt_task[MT_READY] == 0 && mt_traffic.held);
        /* stopped while held: the byte comes back */
        mt_restore();
        assert(test_mt_task[MT_READY] == 1 && !mt_traffic.held);
        /* X4's world teardown (0x9ec1d0) inside a held frame: the main thread's frame wait gives the byte back as the
         * park does once appStateFlags & 8 is up, and sets the done event for a waiting teardown. */
        {
            HANDLE done = CreateEventW(NULL, TRUE, FALSE, NULL);
            assert(done);
            uint32_t *flags = (uint32_t *)(X4P(MT_APP_FLAGS));
            uint32_t saved_flags = *flags;
            LONG one = 1, zero = 0;
            memcpy(test_mt_task + MT_READY + MT_DONE, &done, sizeof(done));
            mt_teardown_gives = 0;
            mt_hold(&mt_traffic);
            assert(test_mt_task[MT_READY] == 0 && mt_traffic.held);
            memcpy(test_mt_task + MT_READY + MT_WAITER, &one, sizeof(one));   /* the teardown waits */
            *flags = 0x20;
            mt_teardown_watch();   /* no teardown: nothing changes */
            assert(test_mt_task[MT_READY] == 0 && mt_traffic.held &&
                   WaitForSingleObject(done, 0) == WAIT_TIMEOUT && !mt_teardown_gives);
            *flags = 0x28;
            mt_teardown_watch();
            assert(test_mt_task[MT_READY] == 1 && !mt_traffic.held &&
                   WaitForSingleObject(done, 0) == WAIT_OBJECT_0 && mt_teardown_gives == 1);
            mt_teardown_watch();
            assert(mt_teardown_gives == 1);   /* nothing held, nothing given */
            /* no waiter: the byte alone (the teardown then finds the task idle and does not wait) */
            ResetEvent(done);
            memcpy(test_mt_task + MT_READY + MT_WAITER, &zero, sizeof(zero));
            mt_hold(&mt_traffic);
            mt_teardown_watch();
            assert(test_mt_task[MT_READY] == 1 && !mt_traffic.held &&
                   WaitForSingleObject(done, 0) == WAIT_TIMEOUT && mt_teardown_gives == 2);
            {
                char text[1024];
                assert(mt_status(text, sizeof(text)) > 0 && strstr(text, " teardown_gives=2"));
            }
            /* The hang itself on the region manager: a thread waits as the teardown does (lock, ready 0: reset the
             * done event, waiter 1, unlock, wait); the main thread's watch ends its wait. */
            static __declspec(align(16)) unsigned char teardown_region[0x200];
            memset(teardown_region, 0, sizeof(teardown_region));
            InitializeCriticalSection((CRITICAL_SECTION *)(teardown_region + MT_REGION_LOCK));
            HANDLE region_done = CreateEventW(NULL, TRUE, TRUE, NULL);
            assert(region_done);
            memcpy(teardown_region + MT_REGION_READY + MT_DONE, &region_done, sizeof(region_done));
            teardown_region[MT_REGION_READY] = 1;
            *(void **)(X4P(MT_REGION_TASK)) = teardown_region;
            mt_region.mode = MT_SYNC;
            mt_hold(&mt_region);
            assert(teardown_region[MT_REGION_READY] == 0 && mt_region.held);
            HANDLE waiter = CreateThread(NULL, 0, test_mt_teardown_wait, teardown_region, 0, NULL);
            assert(waiter);
            while (!InterlockedCompareExchange(
                    (volatile LONG *)(teardown_region + MT_REGION_READY + MT_WAITER), 0, 0)) {
                Sleep(1);
            }
            assert(WaitForSingleObject(waiter, 100) ==
                   WAIT_TIMEOUT); /* without the give it would wait for good */
            mt_teardown_watch();
            DWORD code = 0;
            assert(WaitForSingleObject(waiter, 5000) == WAIT_OBJECT_0 && GetExitCodeThread(waiter, &code) &&
                   code == WAIT_OBJECT_0);
            assert(teardown_region[MT_REGION_READY] == 1 && !mt_region.held && mt_teardown_gives == 3);
            CloseHandle(waiter);
            CloseHandle(region_done);
            DeleteCriticalSection((CRITICAL_SECTION *)(teardown_region + MT_REGION_LOCK));
            *(void **)(X4P(MT_REGION_TASK)) = NULL;
            mt_region.mode = MT_OFF;
            *flags = saved_flags;
            memset(test_mt_task + MT_READY + MT_WAITER, 0, MT_DONE + sizeof(HANDLE) - MT_WAITER);
            CloseHandle(done);
            mt_teardown_gives = 0;
        }
        /* Both passes in phase, or the join would still cost the longer one on every tick. */
        {
            static __declspec(align(16)) unsigned char stride_region[0x200];
            static uint64_t stride_slot[0x80];
            memset(stride_region, 0, sizeof(stride_region));
            InitializeCriticalSection((CRITICAL_SECTION *)(stride_region + MT_REGION_LOCK));
            *(void **)(X4P(MT_REGION_TASK)) = stride_region;
            stride_region[MT_REGION_READY] = 1;
            mt_active = 1;
            mt_region.mode = MT_SYNC;
            mt_region.slot = (unsigned char *)stride_slot;
            mt_stride_skips = 0;
            for (unsigned i = 0; i < 6; i++) {
                assert(mt_join(40 + i, 1000));
                int on = (41 + i) % 3 == 0;
                assert(test_mt_task[MT_READY] == on && stride_region[MT_REGION_READY] == on &&
                       mt_traffic.held == !on && mt_region.held == !on);
            }
            assert(mt_stride_skips == 3); /* each held frame once, not per pass */
            mt_restore();
            assert(test_mt_task[MT_READY] == 1 && stride_region[MT_REGION_READY] == 1 && !mt_region.held);
            DeleteCriticalSection((CRITICAL_SECTION *)(stride_region + MT_REGION_LOCK));
            *(void **)(X4P(MT_REGION_TASK)) = NULL;
            /* Region alone is enough to arm it; traffic need not be synced. */
            test_mt_reset();
            stats.issued = 0;
            mt_region.mode = MT_SYNC;
            assert(mt_stride_arm(2));
        }
        /* region_pass_start: the byte held in every frame, the pass of a stride tick started by the join itself. */
        {
            static __declspec(align(16)) unsigned char own_region[0x200];
            static uint64_t own_slot[0x80];
            test_mt_reset();
            memset(own_region, 0, sizeof(own_region));
            memset(own_slot, 0, sizeof(own_slot));
            InitializeCriticalSection((CRITICAL_SECTION *)(own_region + MT_REGION_LOCK));
            HANDLE wake = CreateEventW(NULL, TRUE, FALSE, NULL);
            assert(wake);
            LONG one = 1, zero = 0;
            memcpy(own_region + MT_REGION_WAKE, &wake, sizeof(wake));
            memcpy(own_region + MT_REGION_PARKED, &one, sizeof(one));
            *(void **)(X4P(MT_REGION_TASK)) = own_region;
            own_region[MT_REGION_READY] = 1;
            *(void **)(X4P(MT_TASK)) = test_mt_task;
            test_mt_task[MT_READY] = 1;
            mt_worker_waits = 1;
            mt_worker_wakes = 0;
            stats.active = 1;
            /* arm: before the first frame, on the UI thread, with the region pass synced */
            DWORD ui = ui_thread;
            stats.issued = 0;
            mt_region.mode = MT_OBSERVE;
            assert(!mt_region_own_arm());
            mt_region.mode = MT_SYNC;
            stats.issued = 5;
            assert(!mt_region_own_arm());
            stats.issued = 0;
            ui_thread = GetCurrentThreadId() + 1;
            assert(!mt_region_own_arm());
            ui_thread = ui;
            stats.active = 0;
            assert(!mt_region_own_arm());
            stats.active = 1;
            assert(mt_stride_arm(2) && mt_region_own_arm() && mt_region_own && mt_region_own_arm());
            stats.issued = saved_stride_issued;
            mt_active = 1;
            mt_traffic.mode = MT_SYNC;
            mt_traffic.slot = (unsigned char *)test_mt_slot;
            mt_region.slot = (unsigned char *)own_slot;
            test_mt_own_runs = test_mt_own_unwoken = 0;
            test_mt_own_slot = own_slot;
            mt_region_start_test = test_mt_own_pass;
            /* the first join: nothing held yet, the pass X4 started is joined; from then on the byte is held */
            assert(mt_join(49, 1000) && !mt_region_starts && !test_mt_own_runs &&
                   own_region[MT_REGION_READY] == 0 && mt_region.held);
            /* no work yet (the world's first frames): no pass on a stride tick either */
            assert(mt_join(50, 1000) && !mt_region_starts && own_region[MT_REGION_READY] == 0 &&
                   mt_region.held);
            memcpy(own_region + MT_REGION_WORK, &one, sizeof(one));
            /* ticks 51..56: a pass on 52, 54, 56 only; the byte 0 after every join; the draws of each pass counted.
             * Idle for the region camera's installs where the stride had left the byte set: after the join before a stride frame. */
            for (unsigned i = 0; i < 6; i++) {
                const uint64_t before = mt_region.total_draws;
                assert(mt_join(51 + i, 1000) && own_region[MT_REGION_READY] == 0 && mt_region.held);
                assert(mt_region_own_only == ((52 + i) % 2 == 0) &&
                       mt_pass_idle(&mt_region, own_region) == ((52 + i) % 2 == 0) &&
                       mt_pass_idle(&mt_traffic, test_mt_task) == ((52 + i) % 2 == 0));
                assert(test_mt_own_runs == (i + 1) / 2 && mt_region_starts == (i + 1) / 2 &&
                       mt_region.total_draws == before + ((51 + i) % 2 ? 0 : 1));
            }
            assert(!test_mt_own_unwoken && !mt_region_outside && mt_region.joins == 8);
            /* the traffic byte keeps the stride's hold: 1 after the join before a stride frame */
            assert(test_mt_task[MT_READY] == 0 && mt_traffic.held);
            /* removals alone are work; a suspended manager (the world's load and teardown) gets no pass */
            memcpy(own_region + MT_REGION_WORK, &zero, sizeof(zero));
            memcpy(own_region + MT_REGION_REMOVALS, &one, sizeof(one));
            assert(mt_join(58, 1000) && mt_region_starts == 4);
            memcpy(own_region + MT_REGION_SUSPENDED, &one, sizeof(one));
            assert(mt_join(60, 1000) && mt_region_starts == 4 && mt_region.held && !mt_region_outside);
            memcpy(own_region + MT_REGION_SUSPENDED, &zero, sizeof(zero));
            {
                char text[1024];
                assert(mt_region_status(text, sizeof(text)) > 0 &&
                       strstr(text, " start=join starts=4 started_outside=0 outside_tick=0"));
            }
            /* a pass that began while the byte was held: the byte 1 at the join (it ran and parked) ... */
            own_region[MT_REGION_READY] = 1;
            assert(mt_join(62, 1000) && mt_region_outside == 1 && mt_region_outside_tick == 62 &&
                   mt_region_starts == 4 && mt_region.held);
            /* ... or the thread not parked (it still runs): the join waits for it, counted */
            memcpy(own_region + MT_REGION_PARKED, &zero, sizeof(zero));
            {
                HANDLE late = CreateThread(NULL, 0, test_mt_region_late, own_region, 0, NULL);
                assert(late);
                assert(mt_join(64, 5000) && mt_region_outside == 2 && mt_region_outside_tick == 64 &&
                       mt_region.busy >= 1 && mt_region.held);
                WaitForSingleObject(late, 5000);
                CloseHandle(late);
            }
            memcpy(own_region + MT_REGION_PARKED, &one, sizeof(one));
            {
                char text[1024];
                assert(mt_region_status(text, sizeof(text)) > 0 &&
                       strstr(text, " started_outside=2 outside_tick=64"));
            }
            /* a byte given back (the teardown watch) is not held: the join takes what it finds and holds again */
            mt_unhold(&mt_region);
            assert(own_region[MT_REGION_READY] == 1 && !mt_region.held && !mt_region_own_only &&
                   mt_pass_idle(&mt_region, own_region));
            assert(mt_join(66, 1000) && mt_region_starts == 4 && mt_region_outside == 2 && mt_region.held &&
                   own_region[MT_REGION_READY] == 0);
            assert(mt_join(68, 1000) && mt_region_starts == 5);
            /* stride 1 (reset): a pass at every join */
            mt_stride = 1;
            assert(mt_join(69, 1000) && mt_join(70, 1000) && mt_region_starts == 7 && mt_region.held);
#ifndef X4MP_RUST_MASS_TRAFFIC
            /* X4 rests, for a region is new: a pass that is due ends that and runs, one of a suspended manager does not */
            memcpy(own_region + MT_REGION_WORK, &zero, sizeof(zero));
            memcpy(own_region + MT_REGION_REMOVALS, &zero, sizeof(zero));
            assert(mt_join(71, 1000) && mt_region_starts == 7 && mt_region.held);
            test_mt_dues = 0;
            mt_region_due_test = test_mt_due;
            assert(mt_join(72, 1000) && test_mt_dues == 1 && mt_region_starts == 8 && mt_region.held);
            memcpy(own_region + MT_REGION_SUSPENDED, &one, sizeof(one));
            assert(mt_join(73, 1000) && test_mt_dues == 1 && mt_region_starts == 8 && mt_region.held);
            memcpy(own_region + MT_REGION_SUSPENDED, &zero, sizeof(zero));
            mt_region_due_test = NULL;
#endif
            /* the stop gives the byte back */
            mt_restore();
            assert(own_region[MT_REGION_READY] == 1 && !mt_region.held);
            /* not armed: the join starts nothing and holds nothing beyond the stride */
            test_mt_reset();
            mt_active = 1;
            mt_region.mode = MT_SYNC;
            mt_region.slot = (unsigned char *)own_slot;
            mt_worker_waits = 1;
            mt_region_start_test = test_mt_own_pass;
            test_mt_own_runs = 0;
            assert(mt_join(72, 1000) && mt_join(73, 1000) && !test_mt_own_runs && !mt_region_starts &&
                   own_region[MT_REGION_READY] == 1 && !mt_region.held);
            {
                char text[1024];
                assert(mt_region_status(text, sizeof(text)) > 0 && strstr(text, " start=frame starts=0"));
            }
            test_mt_own_slot = NULL;
            CloseHandle(wake);
            DeleteCriticalSection((CRITICAL_SECTION *)(own_region + MT_REGION_LOCK));
            *(void **)(X4P(MT_REGION_TASK)) = NULL;
            test_mt_reset();
        }
        stats.issued = saved_stride_issued;
        *(void **)(X4P(MT_TASK)) = NULL;
        test_mt_reset();
    }
    /* Arming: a pass reruns identically; the shared patches need the pins (zero image). */
    test_mt_reset();
    stats.active = 1;
    boot_phase = 0;
    stats.issued = 0;
    assert(!mt_region_arm(MT_SYNC) && !strcmp(mt_stage, "pins") && mt_region.mode == MT_OFF && !mt_installed);
    mt_installed = 1;
    assert(mt_region_arm(MT_OBSERVE) && mt_region.mode == MT_OBSERVE && mt_region_arm(MT_OBSERVE) &&
           !mt_region_arm(MT_SYNC));
    assert(mt_arm(MT_SYNC) && mt_traffic.mode == MT_SYNC);
    mt_installed = 0;
    boot_phase = 3;
    stats.issued = 8;
    /* Patches: both displacements to our page slots by CAS, ownership, foreign value, restore. */
    test_mt_reset();
    test_mt_write_sites();
    if (!mt_page) {
        mt_page = mt_page_near();
    }
    assert(mt_page);
    void *entries[MT_SITES] = {(void *)mt_try_enter, (void *)mt_wait};
    memcpy(mt_page, entries, sizeof(entries));
    for (unsigned i = 0; i < MT_SITES; i++) {
        assert(mt_site_state(i) == 0 && ((mt_sites[i].rva + 2) & 15u) <= 12u);
    }
    assert(mt_install_patches() && mt_site_state(0) == 1 && mt_site_state(1) == 1);
    mt_patched = mt_installed = 1;
    assert(mt_owned());
    *(void **)mt_page = NULL;
    assert(!mt_owned());
    *(void **)mt_page = (void *)mt_try_enter;
    int32_t foreign = 0x01020304;
    memcpy(X4P(MT_WAIT_SITE) + 2, &foreign, 4);
    assert(mt_site_state(1) == -1 && !mt_owned());
    mt_restore();
    assert(!mt_restored && mt_installed && mt_site_state(0) == 0); /* the foreign site stays marked */
    int32_t ours = mt_disp_to(MT_WAIT_SITE, mt_page + 8);
    memcpy(X4P(MT_WAIT_SITE) + 2, &ours, 4);
    mt_restore();
    assert(mt_restored && !mt_installed && mt_site_state(1) == 0 && !mt_active);
    /* finish() restores through mt_restore. */
    test_mt_reset();
    assert(mt_install_patches());
    mt_patched = mt_installed = 1;
    mt_active = 1;
    uint32_t saved_reason = stats.reason;
    stats.restored = 0;
    finish(MT_STOP_REASON);
    assert(stats.reason == MT_STOP_REASON && mt_restored && mt_site_state(0) == 0 && mt_site_state(1) == 0 &&
           !mt_active);
    /* Status bounds at extreme values. */
    mt_traffic.mode = MT_OBSERVE;
    mt_region.mode = MT_SYNC;
    mt_frame = mt_first_skip = UINT64_MAX;
    for (unsigned k = 0; k < 2; k++) {
        mt_pass *q = k ? &mt_region : &mt_traffic;
        q->joins = q->busy = q->unknown = q->absent = UINT64_MAX;
        q->wait_us = q->max_wait_us = q->total_wait_us = q->seeds = q->draws = q->total_draws =
                q->draws_unknown = q->word = UINT64_MAX - 1;
    }
    mt_frame_try = mt_frame_failed = mt_try_total = mt_try_failed = mt_worker_waits = mt_worker_wakes =
            mt_failures = INT64_MAX;
    mt_stage = "block_changed";
    char status[1024];
    int n = mt_region_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE REGION_PASS tick=18446744073709551615 \n") < 2048 &&
           !strncmp(status, "mode=sync ", 10) && strstr(status, " camera=- "));
    n = mt_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE MASS_TRAFFIC tick=18446744073709551615 \n") < 2048 &&
           strstr(status, " camera=- "));
    /* The camera sample: mode and the hash of the local PosRot. */
    static __declspec(align(16)) unsigned char universe[0x400], camera[0x900];
    memset(universe, 0, sizeof(universe));
    memset(camera, 0, sizeof(camera));
    *(void **)(X4P(0x3d198f8)) = universe;
    *(void **)(universe + 0x3d0) = camera;
    *(uint32_t *)(camera + 0x868) = 4294967295u;
    uint32_t mode;
    uint64_t h0 = mt_camera_hash(&mode);
    camera[0x5cf] = 1;
    uint64_t h1 = mt_camera_hash(&mode);
    camera[0x5d0] = 1;
    assert(h0 && h1 && h0 != h1 && mt_camera_hash(&mode) == h1 && mode == 4294967295u);
    n = mt_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE MASS_TRAFFIC tick=18446744073709551615 \n") < 2048 &&
           strstr(status, " camera=4294967295:"));
    *(void **)(X4P(0x3d198f8)) = NULL;
    test_mt_reset();
    *(void **)(X4P(MT_TASK)) = NULL;
    *(HANDLE *)(X4P(MT_SEM_START)) = NULL;
    CloseHandle(start);
    CloseHandle(unrelated);
    for (unsigned i = 0; i < MT_SITES; i++) {
        memset(X4P(mt_sites[i].rva), 0, 6);
    }
    DeleteCriticalSection(&other);
    DeleteCriticalSection((CRITICAL_SECTION *)(test_mt_task + MT_TASK_LOCK));
    DeleteCriticalSection(lock);
    memset(X4P(MT_LOCK), 0, sizeof(CRITICAL_SECTION));
    mt_traffic.slot = saved_slot;
    stats.issued = saved_issued;
    stats.completed = saved_completed;
    ui_thread = saved_ui;
    stats.active = saved_active;
    stats.reason = saved_reason;
    stats.restored = 0;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("mass traffic try/wait counting, sync/observe join, RNG point, patch/restore/finish and status tests PASS\n");
}
/* The MoveWorker's exit path as the test sees it: the teardown's wait on a held task (lock, ready 0: reset the done
 * event, waiter 1, unlock), then appStateFlags & 8 (X4 sets it first; here after the waiter, so that the give meets a
 * waiting teardown), then the wait. */
static DWORD WINAPI test_mt_quit_worker(LPVOID task) {
    unsigned char *t = (unsigned char *)task;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(t + MT_REGION_LOCK);
    HANDLE done;
    memcpy(&done, t + MT_REGION_READY + MT_DONE, sizeof(done));
    EnterCriticalSection(lock);
    if (t[MT_REGION_READY]) {
        LeaveCriticalSection(lock);
        return 0xbad;
    }
    ResetEvent(done);
    InterlockedExchange((volatile LONG *)(t + MT_REGION_READY + MT_WAITER), 1);
    LeaveCriticalSection(lock);
    InterlockedOr((volatile LONG *)(X4P(MT_APP_FLAGS)), (LONG)MT_TEARDOWN);
    DWORD got = WaitForSingleObject(done, 10000);
    InterlockedExchange((volatile LONG *)(t + MT_REGION_READY + MT_WAITER), 0);
    return got;
}
/* X4's shutdown wait for the MoveWorker's thread (0x1226a0a) with a held pass: the quit wait gives the byte back once
 * the teardown's flag is up and returns with the thread's end (without it the teardown waits for good). A timed wait
 * ends on time, another thread's passes through, nothing is given without the flag; the site by CAS, refused when its
 * bytes differ, a foreign value left alone; mt_restore puts it back; the status counts. */
static void test_mass_traffic_quit(void) {
    const DWORD saved_main = main_thread;
    main_thread = GetCurrentThreadId();
    uint32_t *flags = (uint32_t *)(X4P(MT_APP_FLAGS));
    const uint32_t saved_flags = *flags;
    *flags = 0x20;
    test_mt_reset();
    static __declspec(align(16)) unsigned char region[0x200];
    memset(region, 0, sizeof(region));
    InitializeCriticalSection((CRITICAL_SECTION *)(region + MT_REGION_LOCK));
    HANDLE done = CreateEventW(NULL, TRUE, TRUE, NULL), never = CreateEventW(NULL, TRUE, FALSE, NULL),
           set = CreateEventW(NULL, TRUE, TRUE, NULL);
    assert(done && never && set);
    memcpy(region + MT_REGION_READY + MT_DONE, &done, sizeof(done));
    region[MT_REGION_READY] = 1;
    *(void **)(X4P(MT_REGION_TASK)) = region;
    mt_region.mode = MT_SYNC;
    mt_hold(&mt_region);
    assert(!region[MT_REGION_READY] && mt_region.held);
    HANDLE worker = CreateThread(NULL, 0, test_mt_quit_worker, region, 0, NULL);
    assert(worker);
    ULONGLONG t0 = GetTickCount64();
    assert(mt_quit_wait(worker, INFINITE) == WAIT_OBJECT_0 && GetTickCount64() - t0 < 5000);
    DWORD code = 0;
    assert(GetExitCodeThread(worker, &code) &&
           code == WAIT_OBJECT_0); /* the teardown's wait ended by the give */
    assert(region[MT_REGION_READY] == 1 && !mt_region.held && mt_teardown_gives == 1 && mt_quit_waits == 1 &&
           mt_quit_gives == 1);
    CloseHandle(worker);
    /* No teardown flag: nothing given; a timed wait ends on time, a zero wait at once. */
    *flags = 0x20;
    mt_hold(&mt_region);
    t0 = GetTickCount64();
    assert(mt_quit_wait(never, 40) == WAIT_TIMEOUT && GetTickCount64() - t0 >= 30);
    assert(mt_quit_wait(never, 0) == WAIT_TIMEOUT && mt_quit_wait(set, 0) == WAIT_OBJECT_0);
    assert(!region[MT_REGION_READY] && mt_region.held && mt_teardown_gives == 1 && mt_quit_waits == 4 &&
           mt_quit_gives == 1);
    /* Another thread's wait at the site passes through, the flag up or not. */
    *flags = 0x28;
    main_thread = GetCurrentThreadId() + 4;
    assert(mt_quit_wait(set, INFINITE) == WAIT_OBJECT_0 && mt_quit_waits == 4 && mt_region.held &&
           !region[MT_REGION_READY]);
    main_thread = GetCurrentThreadId();
    assert(mt_quit_wait(set, INFINITE) == WAIT_OBJECT_0 && mt_quit_waits == 5 && !mt_region.held &&
           region[MT_REGION_READY] == 1 && mt_quit_gives == 2);
    /* The quit wait's walk (X4's quit x the save: armed and held, armed with the world going, none): the held
     * save needs the teardown seen on two slices, then only the owed pass; the world going cancels at once;
     * rows every MT_QUIT_NOTE_MS of an endless wait and the end of X4 at MT_QUIT_GIVE_UP_MS, never for a
     * timed wait. */
    mt_quit_walk walk = {0, 0, 0, 0};
    assert(mt_quit_next(&walk, 1, 0, 0, 1) == MT_QUIT_WAIT);      /* owed, no teardown yet: a frame may run */
    assert(mt_quit_next(&walk, 1, 1, 16, 1) == MT_QUIT_WAIT && walk.held_seen && !walk.saved);
    assert(mt_quit_next(&walk, 1, 1, 32, 1) == MT_QUIT_SAVE_HELD && walk.saved);
    assert(mt_quit_next(&walk, 1, 1, 48, 1) == MT_QUIT_WAIT);     /* the token not taken yet: never twice */
    assert(mt_quit_next(&walk, 0, 1, 64, 1) == MT_QUIT_WAIT);     /* paid: the MoveWorker tears down */
    assert(mt_quit_next(&walk, 0, 1, MT_QUIT_NOTE_MS, 1) == MT_QUIT_NOTE && walk.noted == MT_QUIT_NOTE_MS);
    assert(mt_quit_next(&walk, 0, 1, MT_QUIT_NOTE_MS + 16, 1) == MT_QUIT_WAIT);
    assert(mt_quit_next(&walk, 0, 1, MT_QUIT_GIVE_UP_MS, 1) == MT_QUIT_GIVE_UP);
    mt_quit_walk going = {0, 0, 0, 0};
    assert(mt_quit_next(&going, 0, 1, 0, 1) == MT_QUIT_SAVE_GOING && going.saved);
    assert(mt_quit_next(&going, 0, 1, 16, 1) == MT_QUIT_WAIT);
    assert(mt_quit_next(&going, 1, 1, 32, 1) == MT_QUIT_PAY && going.paid); /* owed later: once */
    assert(mt_quit_next(&going, 1, 1, 48, 1) == MT_QUIT_WAIT);
    mt_quit_walk timed = {0, 0, 0, 0};
    assert(mt_quit_next(&timed, 0, 0, MT_QUIT_GIVE_UP_MS, 0) == MT_QUIT_WAIT && !timed.saved);
    /* psave_quit with nothing armed or hashing: no row, no wait. */
    t0 = GetTickCount64();
    assert(psave_quit(1, 5) == PSAVE_QUIT_NONE && psave_quit(0, 5) == PSAVE_QUIT_NONE);
    assert(GetTickCount64() - t0 < 1000);
    /* The site: the shutdown's call as X4 has it, ours by CAS, back by CAS; refused when its bytes differ; a foreign
     * value stays (and stays marked). */
    unsigned char *shape = X4P(MT_QUIT_SHAPE);
    memcpy(shape, mt_quit_shape, sizeof(mt_quit_shape));
    assert(MT_QUIT_SHAPE + sizeof(mt_quit_shape) - 2 == MT_QUIT_SITE && ((MT_QUIT_SITE + 2) & 15u) <= 12u);
    int32_t d = mt_disp_to(MT_QUIT_SITE, X4P(MT_WAIT_IAT));
    memcpy(shape + sizeof(mt_quit_shape), &d, 4);
    if (!mt_page) {
        mt_page = mt_page_near();
    }
    assert(mt_page);
    assert(mt_quit_state() == 0 && mt_quit_install() && mt_quit_done && mt_quit_state() == 1 &&
           mt_quit_install());
    void *entry;
    memcpy(&entry, mt_page + 8 * MT_SITES, sizeof(entry));
    assert(entry == (void *)mt_quit_wait);
    mt_quit_remove();
    assert(!mt_quit_done && mt_quit_state() == 0);
    assert(mt_quit_install());
    int32_t foreign = 0x01020304;
    memcpy(X4P(MT_QUIT_SITE) + 2, &foreign, 4);
    assert(mt_quit_state() == -1);
    mt_quit_remove();
    assert(mt_quit_done);
    int32_t ours = mt_disp_to(MT_QUIT_SITE, mt_page + 8 * MT_SITES);
    memcpy(X4P(MT_QUIT_SITE) + 2, &ours, 4);
    mt_restore();
    assert(!mt_quit_done && mt_quit_state() == 0); /* finish()'s mass traffic restore puts it back */
    shape[11] ^= 1;
    assert(mt_quit_state() == -1 && !mt_quit_install() && !mt_quit_done);
    shape[11] ^= 1;
    {
        char text[1024];
        assert(mt_status(text, sizeof(text)) > 0 &&
               strstr(text, " teardown_gives=2 quit_site=0 quit_waits=5 quit_gives=2 player_gone="));
    }
    assert(mt_quit_install());
    {
        char text[1024];
        assert(mt_status(text, sizeof(text)) > 0 && strstr(text, " quit_site=1 "));
    }
    mt_quit_remove();
    assert(!mt_quit_done);
    memset(shape, 0, sizeof(mt_quit_shape) + 4);
    *(void **)(X4P(MT_REGION_TASK)) = NULL;
    *flags = saved_flags;
    main_thread = saved_main;
    DeleteCriticalSection((CRITICAL_SECTION *)(region + MT_REGION_LOCK));
    CloseHandle(done);
    CloseHandle(never);
    CloseHandle(set);
    test_mt_reset();
    puts("mass traffic quit: the shutdown's wait gives a held pass back at the teardown, timed/foreign waits, site CAS PASS");
}
/* closed_window (core/gate.c): what the gate's waits take for the window going, from the thread's queue. */
static void test_closed_window(void) {
    MSG m;
    PeekMessageW(&m, NULL, 0, 0, PM_NOREMOVE); /* the thread's queue */
    while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) {
    }
    const DWORD self = GetCurrentThreadId();
    const LPARAM alt = (LPARAM)1 << 29;
#define TCW_POST(msg, w, l) assert(PostThreadMessageW(self, (msg), (WPARAM)(w), (LPARAM)(l)))
#define TCW_DRAIN()                                   \
    while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) { \
    }
    assert(!closed_window());
    TCW_POST(WM_CLOSE, 0, 0);
    assert(closed_window());
    TCW_DRAIN();
    assert(!closed_window());
    TCW_POST(WM_QUIT, 0, 0);
    assert(closed_window());
    TCW_DRAIN();
    TCW_POST(WM_SYSCOMMAND, SC_MINIMIZE, 0);
    assert(!closed_window());
    TCW_DRAIN();
    TCW_POST(WM_SYSCOMMAND, SC_CLOSE | 2, 0);
    assert(closed_window());
    TCW_DRAIN(); /* the low four bits are the system's */
    TCW_POST(WM_NCLBUTTONDOWN, HTCLOSE, 0);
    assert(!closed_window()); /* pressed: not yet a click */
    TCW_POST(WM_NCLBUTTONUP, HTCLOSE, 0);
    assert(closed_window());
    TCW_DRAIN();
    TCW_POST(WM_NCLBUTTONDOWN, HTCAPTION, 0);
    TCW_POST(WM_NCLBUTTONUP, HTCLOSE, 0);
    assert(!closed_window());
    TCW_DRAIN();
    TCW_POST(WM_SYSKEYDOWN, VK_MENU, alt);
    TCW_POST(WM_SYSKEYDOWN, VK_F4, alt);
    assert(!closed_window()); /* Alt's own key first */
    TCW_POST(WM_SYSKEYUP, VK_F4, alt);
    assert(closed_window());
    TCW_DRAIN(); /* F4 let go, Alt still down */
    TCW_POST(WM_SYSKEYDOWN, VK_F4, alt);
    assert(closed_window());
    TCW_DRAIN(); /* Alt went down before the hold */
    TCW_POST(WM_SYSKEYDOWN, VK_F4, 0);
    TCW_POST(WM_SYSKEYUP, VK_F4, 0);
    assert(!closed_window());
    TCW_DRAIN();
    TCW_POST(WM_KEYDOWN, VK_F4, 0);
    assert(!closed_window());
    TCW_DRAIN();
    TCW_POST(WM_SYSCOMMAND, SC_CLOSE, 0);
    assert(closed_window() && closed_window()); /* peeked only: X4 still gets it */
    assert(PeekMessageW(&m, NULL, WM_SYSCOMMAND, WM_SYSCOMMAND, PM_REMOVE) && m.message == WM_SYSCOMMAND &&
           !closed_window());
    TCW_DRAIN();
#undef TCW_POST
#undef TCW_DRAIN
    puts("closed window: WM_QUIT, WM_CLOSE, SC_CLOSE, a close-button click and Alt+F4 in the queue, peeked only PASS");
}
/* The pose site (0xef4771): X4's ReleaseSemaphore(g_semSimDone) call, ours through the page slot by CAS, the latch on
 * g_semSimDone only while active, then the semaphore released; restore, a foreign value stays. */
/* X4MP_TRAFFIC_EARLY: a pass begins inside the step only when X4's own start at the frame's end would begin one; begun, the
 * byte is the thread's; waited for, it is held for X4's start and given back by the next join. */
static void test_mass_traffic_early(void) {
    static __declspec(align(16)) unsigned char task[0x100];
    static uint64_t slot[0x400 / 8];
    void *saved_task = *(void **)(X4P(MT_TASK));
    const uint32_t active = stats.active;
    const int saved_mode = boot_mode;
    const unsigned saved_nowait = mt_nowait;
    const int32_t one = 1, none = 0;
    const HANDLE wake = CreateEventW(NULL, FALSE, FALSE, NULL);
    test_mt_reset();
    memset(task, 0, sizeof(task));
    InitializeCriticalSection((CRITICAL_SECTION *)(task + MT_TASK_LOCK));
    memcpy(task + MT_WAKE, &wake, sizeof(wake));
    memcpy(task + MT_PARKED, &one, sizeof(one));
    task[MT_READY] = 1;
    *(void **)(X4P(MT_TASK)) = task;
    stats.active = 1;
    boot_mode = 0;
    mt_nowait = 0;
    mt_active = 1;
    mt_traffic.mode = MT_SYNC;
    mt_traffic.slot = NULL; /* an earlier test's thread */
    assert(!mt_early_due()); /* the pass's thread not known yet */
    mt_traffic.slot = (unsigned char *)slot;
    assert(mt_early_due() && mt_early_block() == (unsigned char *)slot && !mt_early_busy());
    memcpy(task + MT_SUSPENDED, &one, sizeof(one));
    assert(!mt_early_due());
    memcpy(task + MT_GARBAGE, &one, sizeof(one));
    assert(mt_early_due());
    memcpy(task + MT_SUSPENDED, &none, sizeof(none));
    memcpy(task + MT_GARBAGE, &none, sizeof(none));
    mt_hold(&mt_traffic);
    assert(!mt_early_due() && !mt_early_go() && WaitForSingleObject(wake, 0) == WAIT_TIMEOUT); /* off the stride */
    assert(mt_unhold(&mt_traffic) && mt_early_go() && !task[MT_READY] && mt_early_busy());
    assert(WaitForSingleObject(wake, 0) == WAIT_OBJECT_0 && !mt_early_due() && !mt_early_go());
    task[MT_READY] = 1; /* the pass parks */
    assert(!mt_early_busy() && mt_early_wait());
    mt_early_hold();
    assert(mt_traffic.held && !task[MT_READY] && !mt_early_due());
    assert(mt_unhold(&mt_traffic) && task[MT_READY] == 1);
    DeleteCriticalSection((CRITICAL_SECTION *)(task + MT_TASK_LOCK));
    CloseHandle(wake);
    *(void **)(X4P(MT_TASK)) = saved_task;
    stats.active = active;
    boot_mode = saved_mode;
    mt_nowait = saved_nowait;
    test_mt_reset();
    puts("mass traffic begun inside the step: due as X4's own start, byte held after it PASS");
}
static void test_mass_traffic_pose(void) {
    unsigned char *site = X4P(MT_POSE_SITE - 14u);
    memcpy(site, "\x45\x33\xc0\x41\x8d\x50\x01\x48\x8b\x0d", 10);
    int32_t d = (int32_t)((intptr_t)X4P(MT_SEM_DONE) - (intptr_t)X4P(MT_POSE_SITE));
    memcpy(site + 10, &d, 4);
    site[14] = 0xff;
    site[15] = 0x15;
    d = mt_disp_to(MT_POSE_SITE, X4P(MT_RELEASE_IAT));
    memcpy(site + 16, &d, 4);
    if (!mt_page) {
        mt_page = mt_page_near();
    }
    assert(mt_page);
    mt_pose_done = 0;
    assert(mt_pose_state() == 0 && ((MT_POSE_SITE + 2u) & 15u) <= 12u);
    site[1] ^= 1;
    assert(mt_pose_state() == -1 && !mt_pose_install());
    site[1] ^= 1;
    assert(mt_pose_install() && mt_pose_done && mt_pose_state() == 1 && mt_pose_install());
    void *slot;
    memcpy(&slot, mt_page + 8 * MT_POSE_SLOT, 8);
    assert(slot == (void *)mt_pose_release);
    HANDLE done = CreateSemaphoreW(NULL, 0, 4, NULL), other = CreateSemaphoreW(NULL, 0, 4, NULL);
    assert(done && other);
    void *saved_tasks[2] = {*(void **)(X4P(MT_TASK)), *(void **)(X4P(MT_REGION_TASK))};
    *(void **)(X4P(MT_TASK)) = NULL;
    *(void **)(X4P(MT_REGION_TASK)) = NULL;
    *(HANDLE *)(X4P(MT_SEM_DONE)) = done;
    const int saved_installed = rc_installed;
    const unsigned saved_latched = view_latched;
    rc_installed = 1;
    view_latched = 0;
    mt_pose_latches = 0;
    mt_active = 0;
    LONG before = -1;
    assert(mt_pose_release(done, 1, &before) && before == 0 && !mt_pose_latches); /* not active: no copy */
    mt_active = 1;
    assert(mt_pose_release(other, 1, NULL) && !mt_pose_latches); /* another semaphore */
    assert(mt_pose_release(done, 1, &before) && before == 1 && mt_pose_latches == 1 && rc_pose_side >= 0 &&
           !rc_poses[rc_pose_side].count);
    assert(WaitForSingleObject(done, 0) == WAIT_OBJECT_0 && WaitForSingleObject(done, 0) == WAIT_OBJECT_0 &&
           WaitForSingleObject(done, 0) == WAIT_TIMEOUT);
    rc_pose_reset();
    rc_installed = saved_installed;
    view_latched = saved_latched;
    mt_active = 0;
    mt_pose_latches = 0;
    /* mt_check names a changed site; restore by CAS; a foreign value stays. */
    mt_installed = 1;
    mt_patched = 0;
    mt_failures = 0;
    int32_t foreign = 0x01020304;
    memcpy(site + 16, &foreign, 4);
    assert(!mt_check() && !strcmp(mt_stage, "pose_site_changed"));
    mt_pose_remove();
    assert(mt_pose_done && mt_pose_state() == -1);
    d = mt_disp_to(MT_POSE_SITE, mt_page + 8 * MT_POSE_SLOT);
    memcpy(site + 16, &d, 4);
    mt_pose_remove();
    assert(!mt_pose_done && mt_pose_state() == 0);
    mt_installed = 0;
    mt_failures = 0;
    mt_stage = "idle";
    *(HANDLE *)(X4P(MT_SEM_DONE)) = NULL;
    CloseHandle(done);
    CloseHandle(other);
    memset(site, 0, 20);
    *(void **)(X4P(MT_TASK)) = saved_tasks[0];
    *(void **)(X4P(MT_REGION_TASK)) = saved_tasks[1];
    puts("mass traffic pose site: shape, CAS install/remove, latch on g_semSimDone while active, release kept, mt_check PASS");
}
static void test_mass_traffic_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image, *prior_page = mt_page;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    /* Both sites are the original IAT calls; the pins hold. */
    mt_page = NULL;
    assert(mt_site_state(0) == 0 && mt_site_state(1) == 0 && mt_pins_ok());
    /* The quit site: the shutdown (called right after the main loop, which leaves at WM_QUIT) clears g_MoveWorker's
     * running byte, releases g_semSimStart and waits for the MoveWorker's thread; the MoveWorker's exit path sets
     * appStateFlags & 8 and calls the world's teardown. */
    int32_t q;
    assert(mt_quit_state() == 0);
    assert(!memcmp(X4P(0x12ae9de), "\x83\x7c\x24\x58\x12\x0f\x85", 7));
    memcpy(&q, X4P(0x12adb2c), 4);
    assert(X4P(0x12adb2b)[0] == 0xe8 && X4REL(0x12adb30u, q) == 0x1226980u);
    memcpy(&q, X4P(0x122699a), 4);
    assert(!memcmp(X4P(0x1226997), "\x48\x8b\x05", 3) && X4REL(0x122699eu, q) == 0x38f4ee8u);
    assert(!memcmp(X4P(0x12269a7), "\x44\x88\x60\x30", 4));
    memcpy(&q, X4P(0x12269b6), 4);
    assert(!memcmp(X4P(0x12269b3), "\x48\x8b\x0d", 3) && X4REL(0x12269bau, q) == MT_SEM_START);
    memcpy(&q, X4P(0xef4899), 4);
    assert(!memcmp(X4P(0xef4897), "\x8b\x0d", 2) && X4REL(0xef489du, q) == MT_APP_FLAGS);
    assert(!memcmp(X4P(0xef489d), "\x8b\xd9\xf7\xd3\x83\xe3\x08", 7));
    memcpy(&q, X4P(0xef48ba), 4);
    assert(!memcmp(X4P(0xef48b8), "\x89\x0d", 2) && X4REL(0xef48beu, q) == MT_APP_FLAGS);
    assert(!memcmp(X4P(0xef493e), "\xb2\x01\xff\x50\x20", 5));
    X4P(0x1226a00)[0] ^= 1;
    assert(mt_quit_state() == -1);
    X4P(0x1226a00)[0] ^= 1;
    assert(mt_quit_state() == 0);
    assert(mt_pose_state() == 0); /* the MoveWorker's ReleaseSemaphore(g_semSimDone) before the kicks */
    /* Zone::Move TryEnters g_MassTrafficLock; the MoveWorker waits on g_semSimStart; the kick reads the task. */
    int32_t d;
    memcpy(&d, X4P(0x834c6a), 4);
    assert(!memcmp(X4P(0x834c67), "\x48\x8d\x0d", 3) && X4REL(0x834c6eu, d) == MT_LOCK);
    memcpy(&d, X4P(0xef45e6), 4);
    assert(!memcmp(X4P(0xef45e3), "\x48\x8b\x0d", 3) && X4REL(0xef45eau, d) == MT_SEM_START);
    memcpy(&d, X4P(0xef477a), 4);
    assert(!memcmp(X4P(0xef4777), "\x48\x8b\x3d", 3) && X4REL(0xef477eu, d) == MT_TASK);
    /* The kick clears the ready byte and signals +0xa8; the pass sets the ready byte and parks on +0xa0. */
    assert(!memcmp(X4P(0xef47a0), "\x80\xbf\x88\x00\x00\x00\x00", 7) &&
           !memcmp(X4P(0xef47a9), "\xc6\x87\x88\x00\x00\x00\x00", 7) &&
           !memcmp(X4P(0xef47bb), "\x48\x8b\x8f\xa8\x00\x00\x00", 7));
    assert(!memcmp(X4P(0x8c07a7), "\x41\xc6\x85\x88\x00\x00\x00\x01", 8) &&
           !memcmp(X4P(0x8c07da), "\x41\x87\x85\xa0\x00\x00\x00", 7));
    assert(!memcmp(X4P(0x2b8d160), "MassTrafficUpdateTask", 22) &&
           !memcmp(X4P(0x2c53ab0), "RegionManager", 14));
    /* The region kick reads its task, clears +0x140 and signals +0x160; Run (runnable at task+0x20) sets +0x140 and parks on +0x158. */
    memcpy(&d, X4P(0xef47d7), 4);
    assert(!memcmp(X4P(0xef47d4), "\x48\x8b\x3d", 3) && X4REL(0xef47dbu, d) == MT_REGION_TASK);
    assert(!memcmp(X4P(0xef4807), "\x80\xbf\x40\x01\x00\x00\x00", 7) &&
           !memcmp(X4P(0xef4810), "\xc6\x87\x40\x01\x00\x00\x00", 7) &&
           !memcmp(X4P(0xef4822), "\x48\x8b\x8f\x60\x01\x00\x00", 7));
    assert(!memcmp(X4P(0xef315a), "\x48\x8d\x8e\xf8\x00\x00\x00", 7) &&
           !memcmp(X4P(0xef317f), "\xc6\x86\x20\x01\x00\x00\x01", 7) &&
           !memcmp(X4P(0xef31b0), "\x87\x86\x38\x01\x00\x00", 6));
    X4P(0xef3200)[0] ^= 1;
    assert(!mt_pins_ok());
    X4P(0xef3200)[0] ^= 1;
    X4P(0xef4800)[0] ^= 1;
    assert(!mt_pins_ok());
    X4P(0xef4800)[0] ^= 1;
    /* Tampering anywhere in a pinned block refuses. */
    X4P(0x8c0b00)[0] ^= 1;
    assert(!mt_pins_ok());
    X4P(0x8c0b00)[0] ^= 1;
    X4P(0x834c6e)[0] ^= 1;
    assert(mt_site_state(0) == -1 && !mt_pins_ok());
    X4P(0x834c6e)[0] ^= 1;
    assert(mt_pins_ok());
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    mt_page = prior_page;
    puts("mass traffic native sites, task protocol, thread name, pins and tamper refusal verified");
}
/* X4MP_TRAFFIC_NOWAIT: off by default (the stride and the status line unchanged); 1 = both passes every frame
 * with the region pass joined at the frame join and the traffic pass's join deferred to the next step's path
 * release: one defer and one collection per step, a pending collection refused at the next join, a
 * collection in a later frame failing closed, no defer on a load frame or another join, the stop collecting
 * once, a repeated collection a no-op; 2 = every frame with the wait. */
static void test_mass_traffic_nowait(void) {
    static __declspec(align(16)) unsigned char nw_traffic[0x100], nw_region[0x200];
    static uint64_t tslot[0x80], rslot[0x80];
    const uint64_t saved_issued = stats.issued;
    char text[2048];
    test_mt_reset();
    mt_quiet_from = mt_quiet_to = 0;
    /* Off: the switch absent, or any value but 1 or 2. */
    SetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", NULL);
    mt_nowait_prepare();
    assert(!mt_nowait);
    mt_stride = 2;
    assert(mt_stride_now() == 2);
    const char *refused[] = {"0", "3", "12", "x", ""};
    for (unsigned i = 0; i < sizeof(refused) / sizeof(*refused); i++) {
        SetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", refused[i]);
        mt_nowait_prepare();
        assert(!mt_nowait && mt_stride_now() == 2);
    }
    assert(mt_status(text, sizeof(text)) > 0 && strstr(text, " stride=2 ") && !strstr(text, "nowait="));
    SetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", "2");
    mt_nowait_prepare();
    assert(mt_nowait == 2 && mt_stride_now() == 2);
    SetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", "1");
    mt_nowait_prepare();
    assert(mt_nowait == 1 && mt_stride_now() == 2);
    SetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", NULL);
    /* Both tasks: traffic done at once (ready 1); region parked with work, its pass run by the join's start
     * (test_mt_own_pass). */
    memset(nw_traffic, 0, sizeof(nw_traffic));
    memset(nw_region, 0, sizeof(nw_region));
    memset(tslot, 0, sizeof(tslot));
    memset(rslot, 0, sizeof(rslot));
    InitializeCriticalSection((CRITICAL_SECTION *)(nw_traffic + MT_TASK_LOCK));
    InitializeCriticalSection((CRITICAL_SECTION *)(nw_region + MT_REGION_LOCK));
    HANDLE wake = CreateEventW(NULL, TRUE, FALSE, NULL);
    assert(wake);
    LONG one = 1;
    memcpy(nw_region + MT_REGION_WAKE, &wake, sizeof(wake));
    memcpy(nw_region + MT_REGION_PARKED, &one, sizeof(one));
    memcpy(nw_region + MT_REGION_WORK, &one, sizeof(one));
    *(void **)(X4P(MT_TASK)) = nw_traffic;
    *(void **)(X4P(MT_REGION_TASK)) = nw_region;
    nw_traffic[MT_READY] = 1;
    nw_region[MT_REGION_READY] = 1;
    mt_active = 1;
    mt_traffic.mode = mt_region.mode = MT_SYNC;
    mt_traffic.slot = (unsigned char *)tslot;
    mt_region.slot = (unsigned char *)rslot;
    mt_worker_waits = 1;
    mt_worker_wakes = 0;
    mt_region_own = 1;
    mt_stride = 1; /* a region pass every step: the switch leaves the session's stride alone */
    mt_nowait = 1;
    test_mt_own_runs = test_mt_own_unwoken = 0;
    test_mt_own_slot = rslot;
    mt_region_start_test = test_mt_own_pass;
    /* The first frame join defers (nothing held yet: no region start): the region pass joined now, traffic
     * at the path release. */
    stats.issued = 100;
    assert(mt_join_frame(100, 1000, 0) && mt_late_defers == 1 && mt_late_pending() && !mt_traffic.joins &&
           mt_region.joins == 1 && !mt_late_frame);
    /* A join while the collection is pending (the path release did not run): refused, counted. */
    assert(!mt_join(101, 1000) && mt_failures == 1 && !strcmp(mt_stage, "traffic_boundary") &&
           mt_late_pending());
    mt_failures = 0;
    mt_stage = "armed";
    /* The next step's path release: traffic of 100 joined once (region not again), the region byte held for
     * the next join's start. */
    stats.issued = 101;
    mt_late_finish(0);
    assert(!mt_late_pending() && mt_late_joins == 1 && !mt_late_bad && mt_traffic.joins == 1 &&
           mt_region.joins == 1 && mt_region.held && !mt_failures);
    mt_late_finish(0);
    assert(mt_late_joins == 1 && mt_traffic.joins == 1); /* nothing pending: a no-op */
    /* Every step (stride 1): a region pass started at each join, nothing else held. */
    for (uint64_t t = 101; t < 107; t++) {
        assert(mt_join_frame(t, 1000, 0) && mt_late_pending() && mt_region_starts == t - 100 &&
               mt_region.joins == t - 99 && mt_traffic.joins == t - 100);
        stats.issued = t + 1;
        mt_late_finish(0);
        assert(!mt_late_pending() && mt_late_joins == t - 99 && mt_traffic.joins == t - 99 &&
               mt_region.joins == t - 99 && !mt_traffic.held && mt_region.held);
    }
    assert(test_mt_own_runs == 6 && !test_mt_own_unwoken && !mt_region_outside && mt_late_defers == 7 &&
           !mt_failures);
    assert(mt_status(text, sizeof(text)) > 0 && strstr(text, " stride=1 ") &&
           strstr(text, " nowait=1 late=7/7/0 pending=0"));
    /* Collected in a later frame than the next one: fails closed. */
    assert(mt_join_frame(107, 1000, 0) && mt_late_pending());
    stats.issued = 109;
    mt_late_finish(0);
    assert(!mt_late_pending() && mt_late_bad == 1 && mt_failures == 1 &&
           !strcmp(mt_stage, "traffic_boundary") && mt_traffic.joins == 8);
    mt_failures = 0;
    mt_stage = "armed";
    /* No defer: a load frame, a join that is not the gate's frame join, a tick that is not the issued one,
     * tick 0. */
    assert(mt_join_frame(109, 1000, 1) && !mt_late_pending() && mt_traffic.joins == 9);
    assert(mt_join(109, 1000) && !mt_late_pending() && mt_traffic.joins == 10);
    assert(mt_join_frame(108, 1000, 0) && !mt_late_pending() && mt_traffic.joins == 11);
    stats.issued = 0;
    assert(mt_join_frame(0, 1000, 0) && !mt_late_pending() && mt_traffic.joins == 12);
    stats.issued = 109;
    /* Not synced traffic: no defer. */
    mt_traffic.mode = MT_OBSERVE;
    assert(mt_join_frame(109, 1000, 0) && !mt_late_pending());
    mt_traffic.mode = MT_SYNC;
    /* A join's quiet window at the tick or the next: no defer. */
    mt_quiet_from = 110;
    mt_quiet_to = 110;
    stats.issued = 109;
    assert(mt_join_frame(109, 1000, 0) && !mt_late_pending());
    stats.issued = 110;
    assert(mt_join_frame(110, 1000, 0) && !mt_late_pending());
    mt_quiet_from = mt_quiet_to = 0;
    /* Mode 2: every frame, never deferred. */
    mt_nowait = 2;
    stats.issued = 111;
    assert(mt_join_frame(111, 1000, 0) && !mt_late_pending() && !mt_traffic.held);
    mt_nowait = 1;
    /* The region thread asking for a synced record while a collection is pending: synced (no wait for another
     * park). */
    stats.issued = 112;
    assert(mt_join_frame(112, 1000, 0) && mt_late_pending());
    mt_worker_wakes = 1;
    mt_region_self = 1;
    assert(mt_region_synced_now() == 1);
    mt_region_self = -1;
    mt_worker_wakes = 0;
    /* The stop with a collection pending: collected once, not counted as a step's collection, the bytes given
     * back. */
    const uint64_t joins = mt_traffic.joins, late = mt_late_joins, rjoins = mt_region.joins;
    mt_restore();
    assert(!mt_late_pending() && mt_traffic.joins == joins + 1 && mt_region.joins == rjoins &&
           mt_late_joins == late && mt_late_bad == 1 && nw_region[MT_REGION_READY] == 1 && !mt_region.held);
    mt_restore();
    assert(mt_traffic.joins == joins + 1); /* a second stop: nothing left to collect */
    /* Off again: the frame join waits as before. */
    test_mt_reset();
    mt_nowait = 0;
    mt_late_defers = mt_late_joins = mt_late_bad = 0;
    mt_active = 1;
    mt_traffic.mode = MT_SYNC;
    mt_traffic.slot = (unsigned char *)tslot;
    mt_worker_waits = 1;
    nw_traffic[MT_READY] = 1;
    stats.issued = 120;
    assert(mt_join_frame(120, 1000, 0) && !mt_late_pending() && mt_traffic.joins == 1 && !mt_late_defers);
    test_mt_own_slot = NULL;
    mt_region_start_test = NULL;
    CloseHandle(wake);
    DeleteCriticalSection((CRITICAL_SECTION *)(nw_traffic + MT_TASK_LOCK));
    DeleteCriticalSection((CRITICAL_SECTION *)(nw_region + MT_REGION_LOCK));
    *(void **)(X4P(MT_TASK)) = NULL;
    *(void **)(X4P(MT_REGION_TASK)) = NULL;
    test_mt_reset();
    mt_nowait = 0;
    mt_late_defers = mt_late_joins = mt_late_bad = 0;
    mt_late_tick = 0;
    mt_late_running = 0;
    stats.issued = saved_issued;
    puts("mass traffic nowait: off by default, every frame, one deferred join and one collection per step, "
         "refusals and stop verified");
}
