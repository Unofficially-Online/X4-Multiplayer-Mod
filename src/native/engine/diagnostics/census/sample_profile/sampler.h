/* Sample profile, part: one sample of the target thread, and the sampler thread. The target is suspended only
 * for its context and the walk; every count is made after it runs again. */

/* One sample of the target thread. */
static void sprof_sample(int busy) {
    LARGE_INTEGER a, b, f;
    QueryPerformanceCounter(&a);
    if (!cprot_try_enter()) { /* the target halts all threads: no sample (code_protect.h) */
        ++sprof_failed;
        return;
    }
    if (SuspendThread(sprof_target) == (DWORD)-1) {
        cprot_leave();
        ++sprof_failed;
        return;
    }
    unsigned n = 0;
    int why = 0, step = 0;
    uint64_t started = 0;
    memset(&sprof_context, 0, sizeof(sprof_context));
    sprof_context.ContextFlags = CONTEXT_FULL;
    if (GetThreadContext(sprof_target, &sprof_context)) {
        started = (uint64_t)gate_sim_started.QuadPart;
        step = busy < 0 ? started != 0 : busy;
        if (busy >= 0) { /* another thread's pass: its spike window is the pass itself */
            if (!busy) {
                sprof_other_started = 0;
            } else if (!sprof_other_started) {
                sprof_other_started = (uint64_t)a.QuadPart;
            }
            started = sprof_other_started;
        }
        __try {
            const uintptr_t lo = *(volatile uintptr_t *)(sprof_teb + 0x10),
                            hi = *(volatile uintptr_t *)(sprof_teb + 0x08); /* NT_TIB StackLimit, StackBase */
            n = sprof_walk(&sprof_context, lo, hi, sprof_pcs, SPROF_DEPTH, &why);
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            ++sprof_faults;
            n = 0;
        }
    } else {
        ++sprof_failed;
    }
    ResumeThread(sprof_target);
    cprot_leave();
    QueryPerformanceCounter(&b);
    QueryPerformanceFrequency(&f);
    const uint64_t us = f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
    sprof_pause_us += us;
    if (us > sprof_pause_max_us) {
        sprof_pause_max_us = us;
    }
    uint64_t seen;
    uint32_t inner;
    sprof_tally(sprof_pcs, n, why, step, &seen, &inner);
    sprof_note_depth = sprof_spike_us && step ? sprof_stack_encode(sprof_pcs, n, sprof_note_stack) : 0u;
    sprof_spike_note(step, started, (uint64_t)a.QuadPart, seen, inner);
}
/* The sampler thread: one sample every period while the gate runs admitted steps, until the stop event. */
static DWORD WINAPI sprof_main(LPVOID unused) {
    (void)unused;
    HANDLE timer = CreateWaitableTimerExW(NULL, NULL, 0x00000002u /* CREATE_WAITABLE_TIMER_HIGH_RESOLUTION */,
                                          0x1F0003u /* TIMER_ALL_ACCESS */);
    if (timer) {
        LARGE_INTEGER due;
        due.QuadPart = -(LONGLONG)sprof_period_ms * 10000;
        if (!SetWaitableTimer(timer, &due, (LONG)sprof_period_ms, NULL, NULL, FALSE)) {
            CloseHandle(timer);
            timer = NULL;
        }
    }
    HANDLE waits[2] = {sprof_stop_event, timer};
    for (;;) {
        DWORD w = timer ? WaitForMultipleObjects(2, waits, FALSE, 1000)
                        : WaitForSingleObject(sprof_stop_event, sprof_period_ms);
        if (w == WAIT_OBJECT_0 || w == WAIT_FAILED) {
            break;
        }
        if (!InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0) || !stats.issued) {
            continue;
        }
        DWORD id = ui_thread;
        int busy = -1;
        DWORD (*const other)(int *) = sprof_other;
        if (other && !(id = other(&busy))) {
            continue; /* that pass's thread has not been seen yet */
        }
        if (!sprof_follow(id)) {
            ++sprof_failed;
            continue;
        }
        sprof_sample(busy);
    }
    if (timer) {
        CloseHandle(timer);
    }
    return 0;
}
