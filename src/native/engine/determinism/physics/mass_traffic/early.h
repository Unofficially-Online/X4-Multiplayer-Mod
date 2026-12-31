/* Mass traffic, part: X4's traffic pass begun inside the step (X4MP_TRAFFIC_EARLY, Rust perf/traffic_early). X4 begins it at
 * the end of a frame and the gate waits for it before the next one; begun behind the step's own work in slot 6 and
 * waited for before X4's job engine it runs beside the menus, the sound and the drawing. One pass a stride either way,
 * from the same seed; X4's own start at the frame's end then finds the byte held. */

#ifdef X4_RUST_BRIDGE
/* Another part's sum over X4's bytes [rva, rva + size): the calls that X4MP_TRAFFIC_EARLY has taken read as X4's own. */
extern void x4te_original_view(unsigned rva, unsigned char *copy, unsigned size);
#else
static __inline void x4te_original_view(unsigned rva, unsigned char *copy, unsigned size) {
    (void)rva;
    (void)copy;
    (void)size;
}
#endif

#ifndef X4MP_RUST_MASS_TRAFFIC
/* The task when the end of this frame would begin a pass, else NULL: an admitted step, the byte X4's and set, X4's own
 * conditions. The same answer in every client: nothing here depends on how far a thread is. */
static unsigned char *mt_early_task(void) {
    unsigned char *task = mt_task(&mt_traffic);
    int32_t suspended = 0, ending = 0, garbage = 0;
    if (!task || !InterlockedCompareExchange(&mt_active, 0, 0) || mt_traffic.mode != MT_SYNC || mt_traffic.held ||
        !mt_traffic.slot || mt_nowait || !stats.active || GetCurrentThreadId() != ui_thread ||
        (boot_mode && boot_phase < 3) || InterlockedCompareExchange(&rf_frame_open, 0, 0) || mt_world_going()) {
        return NULL;
    }
    memcpy(&suspended, task + MT_SUSPENDED, sizeof(suspended));
    memcpy(&ending, task + MT_ENDING, sizeof(ending));
    memcpy(&garbage, task + MT_GARBAGE, sizeof(garbage));
    return ((suspended || ending) && !garbage) || !mt_ready(&mt_traffic, task) ? NULL : task;
}
static __attribute__((unused)) int mt_early_due(void) {
    return mt_early_task() != NULL;
}
/* The view points' poses for the pass threads (pose.h), then X4's own start of the pass (0xef4777). 0: none began. */
static __attribute__((unused)) int mt_early_go(void) {
    unsigned char *task = mt_early_task();
    if (!task) {
        return 0;
    }
    rc_pose_latch(1, mt_pass_running(&mt_region));
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(task + MT_TASK_LOCK);
    int32_t parked = 0;
    HANDLE wake = NULL;
    EnterCriticalSection(lock);
    task[MT_READY] = 0;
    memcpy(&parked, task + MT_PARKED, sizeof(parked));
    memcpy(&wake, task + MT_WAKE, sizeof(wake));
    if (parked && wake) {
        SetEvent(wake);
    }
    LeaveCriticalSection(lock);
    return 1;
}
/* The pass still at work (a look without the lock). */
static __attribute__((unused)) int mt_early_busy(void) {
    const unsigned char *task = mt_task(&mt_traffic);
    return task && !*(const volatile unsigned char *)(task + MT_READY);
}
/* The begun pass waited for. 0: not over in time; the gate stops (MT_STOP_REASON). */
static __attribute__((unused)) int mt_early_wait(void) {
    unsigned char *task = mt_task(&mt_traffic);
    const ULONGLONG started = GetTickCount64();
    LARGE_INTEGER from;
    QueryPerformanceCounter(&from);
    while (task && !mt_ready(&mt_traffic, task)) {
        do {
            const ULONGLONG elapsed = GetTickCount64() - started;
            if (elapsed >= MT_TIMEOUT_MS) {
                mt_sample(&mt_traffic, elapsed);
                return mt_fail("early_pass");
            }
            gate_wait_pause(&from);
        } while (!*(volatile unsigned char *)(task + MT_READY));
    }
    return 1;
}
/* The pass of this stride is over: the byte held, so X4's start at the frame's end begins no second one. The gate's next
 * join gives it back (mt_unhold) and draws the next pass's seed as after any other. */
static __attribute__((unused)) void mt_early_hold(void) {
    if (InterlockedCompareExchange(&mt_active, 0, 0) && !mt_traffic.held) {
        mt_hold(&mt_traffic);
    }
}
/* X4's block of the pass's thread. */
static __attribute__((unused)) unsigned char *mt_early_block(void) {
    return mt_traffic.slot;
}
#else
/* The Rust module keeps its state to itself: no pass is begun early for it. */
static __attribute__((unused)) int mt_early_due(void) {
    return 0;
}
static __attribute__((unused)) int mt_early_go(void) {
    return 0;
}
static __attribute__((unused)) int mt_early_busy(void) {
    return 0;
}
static __attribute__((unused)) int mt_early_wait(void) {
    return 1;
}
static __attribute__((unused)) void mt_early_hold(void) {
}
static __attribute__((unused)) unsigned char *mt_early_block(void) {
    return NULL;
}
#endif
