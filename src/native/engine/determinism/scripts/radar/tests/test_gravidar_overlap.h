/* The gated Gravidar pass split for native_gate_gravidar_overlap (determinism/scripts/radar/gravidar.h): gravidar_kick publishes and returns
 * while the pass runs (a fake worker whose publish starts a thread that is busy for a while, then sets the ready byte
 * under the ready lock as the Gravidar thread does), gravidar_join waits for it; the unit apply's in_frame flag spans the
 * pass; gravidar_frame keeps publishing and waiting in one call. No X4 code runs. */
static CRITICAL_SECTION *test_gov_lock(unsigned char *worker) {
    return (CRITICAL_SECTION *)(worker + 0x6960);
}
/* The ready byte under the worker's lock, as X4's thread writes it. */
static void test_gov_ready(unsigned char *worker, unsigned char ready) {
    EnterCriticalSection(test_gov_lock(worker));
    worker[0x6988] = ready;
    LeaveCriticalSection(test_gov_lock(worker));
}
/* A radar worker that runs, is enabled and has nothing to do (28 KB). */
static void test_gov_make(unsigned char *worker) {
    const uint32_t running = 2, enabled = 1;
    void *vt = X4P(0x2c68860);
    memset(worker, 0, 0x7000);
    memcpy(worker, &vt, 8);
    memcpy(worker + 0x40, &running, 4);
    memcpy(worker + 0x44, &enabled, 4);
    InitializeCriticalSection(test_gov_lock(worker));
    worker[0x6988] = 1;
}
static struct {
    unsigned char *worker;
    volatile LONG publishes, in_frame_seen, done;
    HANDLE thread;
} test_gov;
static DWORD WINAPI test_gov_pass(void *arg) {
    (void)arg;
    if (InterlockedCompareExchange(&gravidar_in_frame, 0, 0)) {
        InterlockedIncrement(&test_gov.in_frame_seen);
    }
    Sleep(30);
    EnterCriticalSection(test_gov_lock(test_gov.worker));
    test_gov.worker[0x6988] = 1;
    InterlockedIncrement(&test_gov.done);
    LeaveCriticalSection(test_gov_lock(test_gov.worker));
    return 0;
}
static void test_gov_publish(void *worker, unsigned char reset) {
    assert(worker == test_gov.worker && !reset);
    test_gov_ready(test_gov.worker, 0);
    InterlockedIncrement(&test_gov.publishes);
    test_gov.thread = CreateThread(NULL, 0, test_gov_pass, NULL, 0, NULL);
    assert(test_gov.thread);
}
static void test_gravidar_overlap(void) {
    static unsigned char worker[0x7000];
    test_gov.worker = worker;
    uint32_t running;
    test_gov_make(worker);
    const LONG saved_key = gravidar_key_all, saved_sync = gravidar_time_sync;
    gravidar_key_all = 0;
    gravidar_time_sync = 0;
    /* Kick: published, the pass still running when it returns; the unit apply's flag is up for the pass. */
    assert(gravidar_kick(test_gov_publish, worker, 1000) && gravidar_pending && test_gov.publishes == 1);
    assert(InterlockedCompareExchange(&gravidar_in_frame, 0, 0) == 1 &&
           !InterlockedCompareExchange(&test_gov.done, 0, 0));
    /* Join: waits for the ready byte, then the flag goes down; a second join has nothing to do. */
    assert(gravidar_join(worker, 1000) && !gravidar_pending && test_gov.done == 1 &&
           !InterlockedCompareExchange(&gravidar_in_frame, 0, 0));
    assert(gravidar_overlap_joins == 1 && gravidar_overlap_kicks == 1 && gravidar_overlap_wait_us >= 5000 &&
           !gravidar_overlap_idle);
    assert(WaitForSingleObject(test_gov.thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(test_gov.thread);
    assert(gravidar_join(worker, 1000) && gravidar_overlap_joins == 1);
    /* A pass done before the join: counted as idle (the whole pass hidden behind the pathing pass). */
    assert(gravidar_kick(test_gov_publish, worker, 1000));
    assert(WaitForSingleObject(test_gov.thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(test_gov.thread);
    assert(gravidar_join(worker, 1000) && gravidar_overlap_idle == 1 && test_gov.in_frame_seen == 2);
    /* The one-call frame: publishes and waits. */
    assert(gravidar_frame(test_gov_publish, worker, 1000) && test_gov.done == 3 && !gravidar_pending &&
           !gravidar_in_frame);
    assert(WaitForSingleObject(test_gov.thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(test_gov.thread);
    /* A worker that stopped running: the kick refuses before it publishes. */
    running = 1;
    memcpy(worker + 0x40, &running, 4);
    assert(!gravidar_kick(test_gov_publish, worker, 1000) && test_gov.publishes == 3 && !gravidar_pending);
    char status[320];
    assert(gravidar_overlap_status(status, sizeof(status)) && strstr(status, "kicks=2 joins=2") &&
           strstr(status, "idle=1"));
    /* The modes: 'early' (also no text) and 'pass'; anything else refused. */
    assert(gravidar_overlap_mode_of(NULL, 0) == GRAVIDAR_OVERLAP_EARLY &&
           gravidar_overlap_mode_of("early", 5) == GRAVIDAR_OVERLAP_EARLY);
    assert(gravidar_overlap_mode_of("pass", 4) == GRAVIDAR_OVERLAP_PASS &&
           gravidar_overlap_mode_of("late", 4) == GRAVIDAR_OVERLAP_OFF);
    assert(gravidar_overlap_mode_of("before", 6) == GRAVIDAR_OVERLAP_BEFORE &&
           gravidar_overlap_mode_of("after", 5) == GRAVIDAR_OVERLAP_AFTER);
    assert(!gravidar_overlap_arm(GRAVIDAR_OVERLAP_OFF) && !gravidar_overlap_arm(7));
    /* 'before': kicked and joined at once (the pass done when it returns). */
    running = 2;
    memcpy(worker + 0x40, &running, 4);
    assert(gravidar_pass_kick(GRAVIDAR_OVERLAP_BEFORE, test_gov_publish, worker, 1000) && !gravidar_pending &&
           test_gov.done == 4 && !gravidar_held);
    assert(WaitForSingleObject(test_gov.thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(test_gov.thread);
    /* 'after': kicked with the worker lock held, so the pass cannot set its ready byte until the hold ends. */
    assert(gravidar_pass_kick(GRAVIDAR_OVERLAP_AFTER, test_gov_publish, worker, 1000) && gravidar_pending &&
           gravidar_held);
    Sleep(80);
    assert(test_gov.done == 4);
    gravidar_hold_end();
    assert(!gravidar_held && gravidar_join(worker, 1000) && test_gov.done == 5 && !gravidar_pending);
    assert(WaitForSingleObject(test_gov.thread, 5000) == WAIT_OBJECT_0);
    CloseHandle(test_gov.thread);
    /* 'after' on a worker that stopped: refused, nothing held. */
    running = 1;
    memcpy(worker + 0x40, &running, 4);
    assert(!gravidar_pass_kick(GRAVIDAR_OVERLAP_AFTER, test_gov_publish, worker, 1000) && !gravidar_held);
    running = 2;
    memcpy(worker + 0x40, &running, 4);
    {
        const LONG saved = gravidar_overlap;
        gravidar_overlap = GRAVIDAR_OVERLAP_PASS;
        assert(gravidar_overlap_status(status, sizeof(status)) && strstr(status, "armed=2 mode=pass ") &&
               !strstr(status, "first="));
        gravidar_first = 1;
        assert(gravidar_overlap_status(status, sizeof(status)) && strstr(status, " first=1"));
        gravidar_first = 0;
        gravidar_overlap = GRAVIDAR_OVERLAP_EARLY;
        assert(!gravidar_first_arm() && !gravidar_first);
        gravidar_overlap = saved;
    } /* a mode that publishes at the pass only */
    DeleteCriticalSection(test_gov_lock(worker));
    gravidar_key_all = saved_key;
    gravidar_time_sync = saved_sync;
    gravidar_overlap_kicks = gravidar_overlap_joins = gravidar_overlap_idle = 0;
    gravidar_frames = gravidar_waits = gravidar_timeouts = 0;
    gravidar_overlap_wait_us = gravidar_overlap_sum_wait_us = 0; /* the later frame test counts from 0 */
    printf("gravidar overlap kick/join tests PASS\n");
}
