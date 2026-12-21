/* SPLINE_PHASE: the drain against queues of our own (the calculator a thread that empties them once the phase opens: the
 * routes first, then the steering path jobs, as 0x1099650 does), the hold. */
static CRITICAL_SECTION tscw_cs, tscw_steer_cs;
static uint64_t tscw_count, tscw_steer_count;
static DWORD WINAPI tscw_calculator(void *p) {
    (void)p;
    if (WaitForSingleObject(scw_phase_event, 2000) != WAIT_OBJECT_0) {
        return 1;
    }
    Sleep(5);
    EnterCriticalSection(&tscw_cs);
    tscw_count = 0;
    LeaveCriticalSection(&tscw_cs);
    Sleep(5);
    EnterCriticalSection(&tscw_steer_cs);
    tscw_steer_count = 0;
    LeaveCriticalSection(&tscw_steer_cs);
    return 0;
}
static DWORD WINAPI tscw_opener(void *p) {
    (void)p;
    Sleep(20);
    SetEvent(scw_phase_event);
    return 0;
}
static void test_spline_phase(void) {
    InitializeCriticalSection(&tscw_cs);
    InitializeCriticalSection(&tscw_steer_cs);
    CRITICAL_SECTION *lock = scw_queue_lock, *steer_lock = scw_steer_lock;
    const uint64_t *at = scw_queue_at, *steer_at = scw_steer_at;
    scw_queue_lock = &tscw_cs;
    scw_queue_at = &tscw_count;
    scw_phase_event = CreateEventW(NULL, TRUE, FALSE, NULL);
    assert(scw_phase_event);
    scw_steer_lock = NULL;
    scw_steer_at = NULL;
    scw_phase_on = 1;
    tscw_count = 0;
    assert(!scw_phase_drain(0) && !strcmp(scw_stage, "phase_queue") &&
           scw_failures == 1); /* the steering queue unknown: refused */
    scw_failures = 0;
    scw_stage = "idle";
    scw_steer_lock = &tscw_steer_cs;
    scw_steer_at = &tscw_steer_count;
    scw_phase_on = 0;
    tscw_count = 3;
    assert(scw_phase_drain(0) && !scw_phase_drains); /* off: nothing */
    scw_phase_on = 1;
    tscw_count = 0;
    assert(scw_phase_drain(0) && !scw_phase_drains); /* empty queues: not opened */
    tscw_count = 2;
    tscw_steer_count = 1;
    HANDLE t = CreateThread(NULL, 0, tscw_calculator, NULL, 0, NULL);
    assert(t);
    assert(scw_phase_drain(0) && scw_phase_drains == 1 && !tscw_count && !tscw_steer_count &&
           WaitForSingleObject(scw_phase_event, 0) == WAIT_TIMEOUT); /* both drained, closed again */
    WaitForSingleObject(t, 2000);
    CloseHandle(t);
    tscw_steer_count = 1;
    t = CreateThread(NULL, 0, tscw_calculator, NULL, 0, NULL);
    assert(t); /* STEER_PHASE: a job alone opens it */
    assert(scw_phase_drain(0) && scw_phase_drains == 2 && !tscw_steer_count &&
           WaitForSingleObject(scw_phase_event, 0) == WAIT_TIMEOUT);
    WaitForSingleObject(t, 2000);
    CloseHandle(t);
    scw_drain_ms = 30;
    tscw_count = 1;
    assert(!scw_phase_drain(0) && !strcmp(scw_stage, "phase_drain_timeout") &&
           scw_failures == 1); /* nobody empties it */
    assert(WaitForSingleObject(scw_phase_event, 0) == WAIT_TIMEOUT);
    scw_failures = 0;
    tscw_count = 0;
    tscw_steer_count = 1;
    assert(!scw_phase_drain(0) && !strcmp(scw_stage, "phase_drain_timeout") &&
           scw_failures == 1); /* nor a job */
    assert(WaitForSingleObject(scw_phase_event, 0) == WAIT_TIMEOUT);
    scw_failures = 0;
    tscw_steer_count = 0;
    assert(SCW_DRAIN_MS == 25000u);
    scw_drain_ms = SCW_DRAIN_MS;
    /* the hold: open passes at once; closed waits for the phase; closed past its bound counts a failure and runs */
    SetEvent(scw_phase_event);
    scw_phase_hold();
    assert(!scw_phase_held);
    ResetEvent(scw_phase_event);
    t = CreateThread(NULL, 0, tscw_opener, NULL, 0, NULL);
    assert(t);
    scw_phase_hold();
    assert(scw_phase_held == 1 && !scw_phase_timeouts);
    WaitForSingleObject(t, 2000);
    CloseHandle(t);
    ResetEvent(scw_phase_event);
    scw_hold_ms = 10;
    scw_phase_hold();
    assert(scw_phase_held == 2 && scw_phase_timeouts == 1 && !scw_failures);
    scw_hold_ms = SCW_PHASE_WAIT_MS; /* counted, not a failure */
    {
        char out[640];
        assert(scw_status(out, sizeof(out)) > 0 && strstr(out, " phase=1:4:") && strstr(out, " steer=0:0"));
    } /* four drains opened: two emptied, two timed out */
    /* the test delay: refused out of range, nothing while off, one sleep and one count per job while on, off at the restore */
    assert(!scw_delay_arm(0) && !scw_delay_arm(1.5) && !scw_delay_arm(SCW_DELAY_MAX_MS + 1) &&
           !strcmp(scw_stage, "delay") && !scw_delay_ms);
    {
        ULONGLONG t0 = GetTickCount64();
        scw_delay_wait();
        assert(!scw_delayed && GetTickCount64() - t0 < 15);
        scw_delay_ms = 30;
        t0 = GetTickCount64();
        scw_delay_wait();
        assert(scw_delayed == 1 && GetTickCount64() - t0 >= 15);
        {
            char out[640];
            assert(scw_status(out, sizeof(out)) > 0 && strstr(out, " delay=30:1"));
        }
    }
    scw_restore();
    assert(!scw_phase_on &&
           WaitForSingleObject(scw_phase_event, 0) == WAIT_OBJECT_0); /* not installed: the event released */
    assert(!scw_delay_ms);
    scw_delayed = 0;
    CloseHandle(scw_phase_event);
    scw_phase_event = NULL;
    scw_queue_lock = lock;
    scw_queue_at = at;
    scw_steer_lock = steer_lock;
    scw_steer_at = steer_at;
    DeleteCriticalSection(&tscw_cs);
    DeleteCriticalSection(&tscw_steer_cs);
    scw_phase_drains = scw_phase_jobs = scw_phase_held = scw_phase_timeouts = scw_phase_max_us = 0;
    scw_failures = 0;
    scw_stage = "idle";
    printf("spline phase: the steering queue required, off, empty, both queues drained by the calculator and closed again, a steering job "
           "alone, the drain bound for either, the hold (open, opened, bound) and the restore's release PASS\n");
}
static void test_spline_phase_native_image(const char *path) {
    unsigned char *prior = image, *saved = scw_page;
    image = test_pmath_map(path);
    scw_page = NULL;
    assert(scw_pins() && scw_state() == 0 && !memcmp(X4P(SCW_ENTRY), scw_original, 7));
    X4P(SCW_ENTRY + 0x80)[0] ^= 1;
    assert(!scw_pins());
    X4P(SCW_ENTRY + 0x80)[0] ^= 1;
    /* STEER_PHASE: the steering path job's entry (the same seven bytes) and the loop's steering part pinned, tamper refused */
    assert(!memcmp(X4P(SCW_STEER_ENTRY), scw_original, 7) && scw_steer_loop_pins() &&
           scw_entry_state(1) == 0);
    X4P(SCW_STEER_ENTRY + 0x80)[0] ^= 1;
    assert(!scw_pins());
    X4P(SCW_STEER_ENTRY + 0x80)[0] ^= 1;
    X4P(0x109985c)[0] ^= 1;
    assert(!scw_steer_loop_pins() && !scw_pins());
    X4P(0x109985c)[0] ^= 1;
    X4P(0x109986e)[0] ^= 1;
    assert(!scw_steer_loop_pins());
    X4P(0x109986e)[0] ^= 1;
    assert(scw_pins());
    const uint32_t sa = stats.active;
    const uint64_t si = stats.issued;
    const DWORD su = ui_thread;
    const int sb = boot_mode;
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    boot_mode = 0;
    stats.issued = 4;
    assert(!scw_phase_arm() && !strcmp(scw_stage, "state"));
    stats.issued = 0;
    assert(scw_phase_arm() && scw_installed && scw_state() == 1 && scw_owned() && scw_check() &&
           !strcmp(scw_stage, "armed"));
    assert(scw_loop_pins() && scw_phase_arm() && scw_phase_on && scw_phase_event && scw_phase_arm() &&
           scw_installed); /* the phase shares the entry */
    {
        char out[640];
        assert(scw_status(out, sizeof(out)) > 0 && strstr(out, " phase=1:0:0:0:0:0"));
    }
    assert(scw_pins() && X4P(SCW_ENTRY)[0] == 0xe9 && X4P(SCW_ENTRY + 5)[0] == 0xcc &&
           X4P(SCW_ENTRY + 6)[0] == 0xcc); /* the view keeps the pin */
    {
        unsigned char viewed[9];
        assert(read_local(X4P(SCW_ENTRY) - 1, viewed, 9) && !memcmp(viewed + 1, scw_original, 7));
    }
    {
        char out[640];
        assert(scw_status(out, sizeof(out)) > 0 &&
               strstr(out, "installed=1 restored=0 stage=armed window=0:0"));
    }
    {
        unsigned char ours[7];
        memcpy(ours, X4P(SCW_ENTRY), 7);
        unsigned char other[7] = {0xe9, 1, 0, 0, 0, 0xcc, 0xcc};
        assert(view_cas_bytes(SCW_ENTRY, ours, other, 7) && !scw_owned() && !scw_check() &&
               !strcmp(scw_stage, "site_changed"));
        assert(view_cas_bytes(SCW_ENTRY, other, ours, 7) && scw_owned() && !scw_check());
        scw_failures = 0;
        assert(scw_check());
    }
    { /* both entries ours: the steering one jumps to its stub, its trampoline replays the seven bytes and resumes at 0xecc6f7 */
        int32_t rel;
        memcpy(&rel, X4P(SCW_STEER_ENTRY) + 1, 4);
        assert(scw_entry_state(0) == 1 && scw_entry_state(1) == 1 && X4P(SCW_STEER_ENTRY)[0] == 0xe9 &&
               X4P(SCW_STEER_ENTRY + 5)[0] == 0xcc &&
               X4P(SCW_STEER_ENTRY) + 5 + rel == scw_page + SCW_STEER_STUB &&
               !memcmp(scw_page + SCW_STEER_TRAMP, scw_original, 7));
        void *stub, *resume;
        memcpy(&stub, scw_page + SCW_STEER_STUB + 6, 8);
        memcpy(&resume, scw_page + SCW_STEER_TRAMP + 7 + 6, 8);
        assert(stub == (void *)scw_steer_hook && resume == (void *)(X4P(SCW_STEER_RESUME)));
        unsigned char viewed[9];
        assert(read_local(X4P(SCW_STEER_ENTRY) - 1, viewed, 9) && !memcmp(viewed + 1, scw_original, 7));
        unsigned char ours[7];
        memcpy(ours, X4P(SCW_STEER_ENTRY), 7);
        unsigned char other[7] = {0xe9, 2, 0, 0, 0, 0xcc, 0xcc};
        assert(view_cas_bytes(SCW_STEER_ENTRY, ours, other, 7) && scw_state() == -1 && !scw_owned() &&
               !scw_check() && !strcmp(scw_stage, "site_changed"));
        assert(view_cas_bytes(SCW_STEER_ENTRY, other, ours, 7) && scw_owned());
        scw_failures = 0;
        assert(scw_check());
    }
    scw_restore();
    assert(!scw_installed && scw_restored && scw_state() == 0 && !strcmp(scw_stage, "restored") && !scw_any &&
           scw_pins() && !scw_phase_on);
    /* A failure stage (e.g. phase_drain_timeout) must survive scw_restore() instead of becoming "restored". */
    assert(scw_phase_arm() && scw_installed && !strcmp(scw_stage, "armed"));
    scw_stage = "phase_drain_timeout";
    scw_failures = 1;
    scw_restore();
    assert(!scw_installed && scw_restored && !strcmp(scw_stage, "phase_drain_timeout") && !scw_phase_on);
    scw_failures = 0;
    assert(scw_entry_state(1) == 0 &&
           !memcmp(X4P(SCW_STEER_ENTRY), scw_original, 7)); /* the steering entry restored too */
    CloseHandle(scw_phase_event);
    scw_phase_event = NULL;
    scw_queue_lock = NULL;
    scw_queue_at = NULL;
    scw_steer_lock = NULL;
    scw_steer_at = NULL;
    stats.active = sa;
    stats.issued = si;
    ui_thread = su;
    boot_mode = sb;
    VirtualFree(scw_page, 0, MEM_RELEASE);
    scw_page = saved;
    scw_restored = 0;
    scw_stage = "idle";
    scw_calls = scw_in_frame_calls = scw_failures = 0;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("spline phase native image: pins, both hooks, foreign entries, restore PASS\n");
}
