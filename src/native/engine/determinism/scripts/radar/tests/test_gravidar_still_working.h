/* A step's wait goes on while X4's radar thread still works (gravidar/still_working.h): a thread with that
 * name, here one that works on a processor or one that only sleeps, sets the ready byte late or never. The
 * limits are short ones. No X4 code runs. */
typedef struct {
    unsigned char *worker;
    HANDLE begin;      /* set: the pass runs; reset: the wait is over, the thread may end */
    unsigned ms;       /* so long after `begin` the pass is done */
    int works;         /* 1: on a processor all the time, 2: in turns of 250 ms, 0: asleep */
    int comes_back;    /* 0: the ready byte is never set */
} test_gsw_pass;
static DWORD WINAPI test_gsw_thread(void *arg) {
    test_gsw_pass *pass = arg;
    volatile unsigned turns = 0;
    while (WaitForSingleObject(pass->begin, 0) == WAIT_TIMEOUT) {
        ++turns;
    }
    const ULONGLONG t0 = GetTickCount64();
    while (GetTickCount64() - t0 < pass->ms) {
        if (pass->works == 1 || (pass->works == 2 && (GetTickCount64() - t0) % 500 >= 250)) {
            ++turns;
        } else {
            Sleep(10);
        }
    }
    if (pass->comes_back) {
        test_gov_ready(pass->worker, 1);
    }
    while (WaitForSingleObject(pass->begin, 0) == WAIT_OBJECT_0) {
        Sleep(1); /* X4's thread never ends: the time of one that has ended may read 0 */
    }
    return 0;
}
/* A system that tells no other thread's processor time, as a Mac's Wine. */
static uint64_t test_gsw_untold(HANDLE thread) {
    (void)thread;
    return 0;
}
/* One wait of `timeout` ms for such a pass: what gravidar_wait says, and its length. The thread has worked
 * before, as X4's has: its processor time reads above 0. */
static int test_gsw_wait(test_gsw_pass pass, const wchar_t *name, unsigned timeout, ULONGLONG *ms) {
    const test_swatch_describe_fn describe = test_swatch_describe();
    pass.begin = CreateEventW(NULL, TRUE, FALSE, NULL);
    test_gov_ready(pass.worker, 0);
    HANDLE thread = CreateThread(NULL, 0, test_gsw_thread, &pass, 0, NULL);
    assert(describe && pass.begin && thread && describe(thread, name) >= 0);
    for (int i = 0; i < 2000 && !gravidar_work_cpu(thread); ++i) {
        Sleep(5);
    }
    assert(gravidar_work_cpu(thread));
    SetEvent(pass.begin);
    const ULONGLONG t0 = GetTickCount64();
    const int ok = gravidar_wait(pass.worker, timeout);
    *ms = GetTickCount64() - t0;
    ResetEvent(pass.begin);
    assert(WaitForSingleObject(thread, 20000) == WAIT_OBJECT_0);
    CloseHandle(thread);
    CloseHandle(pass.begin);
    return ok;
}

/* What ends the wait at once: the step's time is over, a caller's own limit, a thread nobody finds. */
static void test_gsw_limits(unsigned char *worker) {
    ULONGLONG ms = 0;
    /* The time counts from the step's start: nothing is left of it here. */
    LARGE_INTEGER now, f;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    gate_sim_started.QuadPart = now.QuadPart - 2 * f.QuadPart;
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 1500, 1, 0}, L"Gravidar", 300, &ms) && ms < 900 &&
           gravidar_timeouts == 3);
    gate_sim_started.QuadPart = 0;
    gravidar_work_state.most_ms = 6000;
    /* A caller with a shorter limit of its own, and no thread of that name: as before. */
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 1500, 1, 0}, L"Gravidar", 100, &ms) && ms < 900 &&
           gravidar_timeouts == 4);
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 1500, 1, 0}, L"Another", 300, &ms) && ms < 1200 &&
           gravidar_timeouts == 5 && gravidar_work_state.uses == 1);
}

static void test_gsw_untold_time(unsigned char *worker) {
    ULONGLONG ms = 0;
    char status[512];
    /* Nobody tells whether it works: waited for to the shorter time, and the row says so. */
    gravidar_work_state.cpu_of = test_gsw_untold;
    gravidar_work_state.untold_ms = 2500;
    assert(test_gsw_wait((test_gsw_pass){worker, NULL, 1200, 0, 1}, L"Gravidar", 300, &ms) && ms >= 1000 &&
           gravidar_timeouts == 5 && gravidar_work_state.uses == 2);
    assert(gravidar_overlap_status(status, sizeof(status)) && strstr(status, " worked=2/") &&
           strstr(status, "/untold"));
    gravidar_work_state.untold_ms = 900;
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 3000, 0, 1}, L"Gravidar", 300, &ms) && ms >= 800 &&
           ms < 2800 && gravidar_timeouts == 6 && gravidar_work_state.uses == 2);
}

/* A full PC: the thread has no processor for an asking now and then, and is waited for all the same. */
static void test_gsw_in_turns(unsigned char *worker) {
    ULONGLONG ms = 0;
    assert(test_gsw_wait((test_gsw_pass){worker, NULL, 2500, 2, 1}, L"Gravidar", 300, &ms) && ms >= 2300 &&
           !gravidar_timeouts);
    gravidar_work_state.uses = 0;
}

static void test_gravidar_still_working(void) {
    static unsigned char worker[0x7000];
    test_gov_make(worker);
    const uint64_t saved_waits = gravidar_waits, saved_timeouts = gravidar_timeouts;
    const LARGE_INTEGER saved_step = gate_sim_started;
    ULONGLONG ms = 0;
    char status[512];
    /* As shipped: from the step's own limit on, 90 s since the step began, below the relay's 120 s. */
    assert(gravidar_work_state.from_ms == STEP_PASS_WAIT_MS && gravidar_work_state.most_ms == 90000u &&
           gravidar_work_state.ask_ms == 1000u && gravidar_work_state.untold_ms == 60000u &&
           gravidar_work_state.cpu_of == gravidar_work_cpu && !gravidar_work_state.uses);
    assert(gravidar_overlap_status(status, sizeof(status)) && !strstr(status, "worked="));
    gravidar_work_state.from_ms = 300;
    gravidar_work_state.most_ms = 6000;
    gravidar_work_state.ask_ms = 200;
    gate_sim_started.QuadPart = 0;
    gravidar_timeouts = 0;
    test_gsw_in_turns(worker);
    /* It works past the limit and comes back: waited for, counted, said in the row. */
    assert(test_gsw_wait((test_gsw_pass){worker, NULL, 1500, 1, 1}, L"Gravidar", 300, &ms) && ms >= 1300 &&
           !gravidar_timeouts && gravidar_work_state.uses == 1 && gravidar_work_state.ms >= 1300 &&
           gravidar_work_state.cpu_ms > 0);
    assert(gravidar_overlap_status(status, sizeof(status)) && strstr(status, " worked=1/"));
    /* It sleeps past the limit: given up at the third asking, though it would have come back. */
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 3000, 0, 1}, L"Gravidar", 300, &ms) && ms < 2500 &&
           gravidar_timeouts == 1 && gravidar_work_state.uses == 1);
    /* It works and works: the step's whole time ends the wait. */
    gravidar_work_state.most_ms = 1000;
    assert(!test_gsw_wait((test_gsw_pass){worker, NULL, 3000, 1, 0}, L"Gravidar", 300, &ms) && ms >= 900 &&
           ms < 2900 && gravidar_timeouts == 2);
    test_gsw_limits(worker);
    test_gsw_untold_time(worker);
    gravidar_work_state.cpu_of = gravidar_work_cpu;
    gravidar_work_state.untold_ms = GRAVIDAR_WORK_UNTOLD_MS;
    gravidar_work_state.untold = 0;
    gravidar_work_state.from_ms = STEP_PASS_WAIT_MS;
    gravidar_work_state.most_ms = GRAVIDAR_WORK_MS;
    gravidar_work_state.ask_ms = GRAVIDAR_WORK_ASK_MS;
    gravidar_work_state.uses = gravidar_work_state.ms = gravidar_work_state.cpu_ms = 0;
    gate_sim_started = saved_step;
    gravidar_waits = saved_waits;
    gravidar_timeouts = saved_timeouts;
    DeleteCriticalSection(test_gov_lock(worker));
}
