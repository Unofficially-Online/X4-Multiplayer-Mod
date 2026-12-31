/* Mass traffic, part: the region pass started by the join (native_gate_region_pass_start).
 * Any frame's tail starts a region pass while its ready byte is 1, so an extra frame could run an extra pass
 * on one client. Here the byte stays 0 from one join to the next; the join starts the pass of its tick, with
 * X4's conditions, on the stride's ticks. A pass that began while the byte was held is counted and loud. */

/* perf/sector_owner/region_rests.rs: X4 lets no pass run for two frames when a region is new, and where sectors have owners
 * a region may be new on one PC alone. A pass that is due ends that rest there, so it runs on every PC. */
#ifdef X4_RUST_BRIDGE
extern void x4sown_region_pass_due(void *manager);
#else
static void x4sown_region_pass_due(void *manager) {
    (void)manager;
}
#endif
static void (*mt_region_due_test)(void *manager);

static void mt_region_start(uint64_t tick) {
    mt_pass *const p = &mt_region;
    unsigned char *const task = mt_task(p);
    if (!task || !p->held) {
        return; /* not held: the first join, or the byte was given back */
    }
    int32_t work = 0, removals = 0, suspended = 0, parked = 0;
    HANDLE wake = NULL;
    int started = 0;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(task + p->lock);
    EnterCriticalSection(lock);
    memcpy(&parked, task + MT_REGION_PARKED, sizeof(parked));
    if (task[p->ready] || !parked) {
        /* Held means the byte 0 and the thread parked: a pass began without the join. Joined as it stands. */
        p->held = 0;
        mt_region_own_only = 0;
        ++mt_region_outside;
        mt_region_outside_tick = tick;
        LeaveCriticalSection(lock);
        return;
    }
    memcpy(&suspended, task + MT_REGION_SUSPENDED, sizeof(suspended));
    memcpy(&wake, task + MT_REGION_WAKE, sizeof(wake));
    const unsigned stride = mt_stride_now();
    const int due = (stride <= 1 || !(tick % stride)) && !suspended;
    if (due) {
        (mt_region_due_test ? mt_region_due_test : x4sown_region_pass_due)(task);
    }
    memcpy(&work, task + MT_REGION_WORK, sizeof(work));
    memcpy(&removals, task + MT_REGION_REMOVALS, sizeof(removals));
    if (due && (work || removals)) {
        p->held = 0;
        mt_region_own_only = 0;
        started = 1;
        ++mt_region_starts; /* the byte stays 0: a pass runs, as after X4's own kick */
        if (wake) {
            SetEvent(wake);
        }
    }
    LeaveCriticalSection(lock);
    if (started && mt_region_start_test) {
        mt_region_start_test(task);
    }
}
/* No pass of p runs and none can start before the next join. */
static int mt_pass_idle(mt_pass *p, unsigned char *task) {
    return (p == &mt_region && mt_region_own_only) || mt_ready(p, task);
}
/* Before the first admitted frame, after the region pass's mode. */
static int mt_region_own_arm(void) {
    if (mt_region_own) {
        return 1;
    }
    if (mt_region.mode != MT_SYNC || stats.issued || !stats.active || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    mt_region_own = 1;
    return 1;
}
