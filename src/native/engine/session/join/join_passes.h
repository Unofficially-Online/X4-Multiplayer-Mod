/* Join passes: a joiner runs the session's synced passes of the join tick before its first step.
 * The session's first step after the join starts from seeded, joined passes; the joiner's were not.
 * At its admission they are seeded, latched, kicked and joined as the session's were.
 * Turn on: native_gate_join_passes_admit, a join default: on in every play session with joinable slots.
 * Limits: a module that is not armed is skipped. A failed step refuses the admission.
 * History: docs/native/history/join_passes.md */

#ifndef X4MP_RUST_JOIN_PASSES /* the C module; Rust: src/native/rust/engine */
/* How it works: four steps on the main thread, the MoveWorker parked at its frame start.
 *   1. The loading frame's synced passes waited out and seeded for the pass of T with key(T-1).
 *   2. The slot ships resolved, the view points latched without a refresh, the stand-ins written and the
 *      region camera's pending sites installed.
 *   3. The travel snapshot taken and its read moved to the copy.
 *   4. Traffic and region kicked as MoveWorker::Run kicks them, then joined as the gate tick after T
 *      joins them. */

/* Entry points.
 * The gate.* methods are in session/join/lua/join_passes_lua.h.
 *   jpass_arm()                gate.join_passes_admit(1), before the first step: hooks the
 *                              admission
 *   jadmit_dispatch(tick)      session/join/join.h join_admit, through join_admit_passes: main thread,
 *                              once the session's tick is published and the MoveWorker is parked;
 *                              runs jadmit_extra first
 *   jadmit_extra               set by session/join/join_pctl.h: the controller words before the passes
 *   jpass_status(out, size)    gate.join_passes_admit_status(): the passes_admit= fields */

/* Switches and status (join defaults: tools/dev/native_gate_join_overlays.py JOIN_DEFAULT_ON).
 *   native_gate_join_passes_admit   on with joinable slots
 *   Refusal: JOIN_WHY_CAPTURE "passes"; jpass_why names the step that failed.
 *   Status: jpass_status, " passes_admit=armed/done why= steps= kicks= us=". */

/* ---- State (main thread; armed on the UI thread before the first step) ---- */

static int jpass_armed, jpass_done;
static const char *jpass_why = "-";
static uint64_t jpass_wait_us, jpass_kicks, jpass_steps;

/* ---- Waiting for a pass ---- */

static int jpass_fail(const char *why) {
    jpass_why = why;
    return 0;
}
/* A synced pass's ready byte set (its last pass done), bounded. */
static int jpass_wait_ready(mt_pass *p) {
    unsigned char *task = mt_task(p);
    if (p->mode != MT_SYNC || !task) {
        return 1;
    }
    const ULONGLONG started = GetTickCount64();
    while (!mt_ready(p, task)) {
        if (GetTickCount64() - started >= p->timeout_ms) {
            return 0;
        }
        Sleep(1);
    }
    return 1;
}

/* ---- MoveWorker's kicks ---- */

/* MoveWorker::Run's kicks, from this thread with the MoveWorker parked: the same conditions, lock, ready byte and wake. */
static void jpass_kick_traffic(void) {
    unsigned char *task = mt_task(&mt_traffic);
    int32_t a = 0, b = 0, c = 0;
    if (mt_traffic.mode != MT_SYNC || !task || !read_local(task + 0x18, &a, 4) ||
        !read_local(task + 0x1c, &b, 4) || !read_local(task + 0x20, &c, 4)) {
        return;
    }
    if ((a || b) && !c) {
        return; /* MoveWorker::Run skips the kick here too */
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(task + MT_TASK_LOCK);
    EnterCriticalSection(lock);
    if (task[MT_READY]) {
        task[MT_READY] = 0;
        int32_t parked = 0;
        HANDLE wake = NULL;
        if (read_local(task + 0xa0, &parked, 4) && parked && read_local(task + 0xa8, &wake, 8) && wake) {
            SetEvent(wake);
        }
        ++jpass_kicks;
    }
    LeaveCriticalSection(lock);
}
static void jpass_kick_region(void) {
    unsigned char *task = mt_task(&mt_region);
    int32_t a = 0, b = 0, busy = 0;
    if (mt_region.mode != MT_SYNC || !task || !read_local(task + 0xf8, &a, 4) ||
        !read_local(task + 0xfc, &b, 4)) {
        return;
    }
    if (!a && !b) {
        return; /* no work: MoveWorker::Run skips the kick too */
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(task + MT_REGION_LOCK);
    EnterCriticalSection(lock);
    if (read_local(task + 0x144, &busy, 4) && !busy && task[MT_REGION_READY]) {
        task[MT_REGION_READY] = 0;
        int32_t parked = 0;
        HANDLE wake = NULL;
        if (read_local(task + 0x158, &parked, 4) && parked && read_local(task + 0x160, &wake, 8) && wake) {
            SetEvent(wake);
        }
        ++jpass_kicks;
    }
    LeaveCriticalSection(lock);
}

/* ---- The pass of T ---- */

/* The four steps; 0 refuses the admission. */
static int jpass_admit(uint64_t t) {
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    QueryPerformanceFrequency(&frequency);
    if (!jpass_armed || jpass_done) {
        return jpass_fail("not_armed");
    }
    if (!t || stats.issued != t || GetCurrentThreadId() != main_thread) {
        return jpass_fail("guard");
    }
    const int mt_synced = InterlockedCompareExchange(&mt_active, 0, 0) &&
                          (mt_traffic.mode == MT_SYNC || mt_region.mode == MT_SYNC);
    /* 1: the loading frame's passes done, then seeded as the session's join after T-1 seeded them */
    if (mt_synced) {
        const ULONGLONG started = GetTickCount64();
        while (!mt_worker_parked()) {
            if (GetTickCount64() - started >= MT_TIMEOUT_MS) {
                return jpass_fail("worker");
            }
            Sleep(1);
        }
        if (!jpass_wait_ready(&mt_traffic) || !jpass_wait_ready(&mt_region)) {
            return jpass_fail("loading_pass");
        }
        if ((mt_traffic.mode == MT_SYNC && mt_task(&mt_traffic) && !mt_rng_point(&mt_traffic, t - 1)) ||
            (mt_region.mode == MT_SYNC && mt_task(&mt_region) && !mt_rng_point(&mt_region, t - 1))) {
            return jpass_fail("seed");
        }
    }
    ++jpass_steps;
    /* 2: data only, so the latch at T+1 finds the view points unchanged, as the session's does */
    if (pilot_armed && pilot_slot_count) {
        unsigned char *controller = pilot_player_controller(), *object = NULL;
        if (controller && !read_local(controller + 0x28, &object, 8)) {
            object = NULL;
        }
        void *map = *(void **)(X4P(0x6cf1500));
        for (unsigned i = 0; i < pilot_slot_count; i++) {
            pilot_resolve(&pilot_slots[i], (pilot_find_fn)(X4P(0xced70)), map, object);
        }
    }
    if (view_installed && view_lock_ready) {
        int ok = 0;
        EnterCriticalSection(&view_lock);
        __try {
            ok = view_frame_latch(t, 0);
        } __finally {
            LeaveCriticalSection(&view_lock);
        }
        if (!ok) {
            return jpass_fail("view_latch");
        }
    }
    if (rc_installed) {
        if (!rc_frame_body(t, 0)) {
            return jpass_fail("stand_in");
        }
        if (!rc_join_install(t) || (rc_armed_groups & ~rc_installed_groups)) {
            return jpass_fail("rc_install");
        }
    }
    ++jpass_steps;
    /* 3: the pathing thread is idle */
    if (InterlockedCompareExchange(&tsnap_active, 0, 0) && !tsnap_read_installed) {
        unsigned char *manager = *(unsigned char **)(X4P(0x6cf21c8));
        if (!tsnap_take(manager)) {
            return jpass_fail("travel_snapshot");
        }
        if (!tsnap_swap8(TSNAP_READ_WORD, tsnap_read_original, tsnap_read_patched)) {
            return jpass_fail("travel_read");
        }
        tsnap_read_installed = 1;
        tsnap_idle = 1;
        tsnap_released = 0;
        tsnap_stage = "joined";
    }
    ++jpass_steps;
    /* 4: kicked on the pass stride's ticks only */
    if (mt_synced) {
        if (mt_stride <= 1 || !(t % mt_stride)) {
            /* the view points' poses for the passes, as the MoveWorker copies them before its kicks */
            rc_pose_latch(0, 0);
            jpass_kick_traffic();
            jpass_kick_region();
        }
        if (!mt_join(t, MT_TIMEOUT_MS)) {
            return jpass_fail("join");
        }
    }
    ++jpass_steps;
    QueryPerformanceCounter(&t1);
    jpass_wait_us =
            frequency.QuadPart ? (uint64_t)((t1.QuadPart - t0.QuadPart) * 1000000 / frequency.QuadPart) : 0;
    jpass_done = 1;
    jpass_why = "done";
    return 1;
}

/* ---- Admission hook ---- */

/* join_admit_passes as the joiner armed it: the extra admission writes (session/join/join_pctl.h), then the pass of T. */
static void (*jadmit_extra)(void);
static int jadmit_dispatch(uint64_t t) {
    if (jadmit_extra) {
        jadmit_extra();
    }
    return !jpass_armed || jpass_admit(t);
}
/* gate.join_passes_admit(1): a joiner, before its admission (the probe, with native_gate_join_passes_admit).
 * Behind the first step: yes when it is armed, for scripts that start again. */
static int jpass_arm(void) {
    if (stats.issued) {
        return jpass_armed;
    }
    if (jpass_done) {
        return 0;
    }
    jpass_armed = 1;
    join_admit_passes = jadmit_dispatch;
    return 1;
}

/* ---- Status ---- */

static int jpass_status(char *out, size_t capacity) {
    return snprintf(out, capacity, " passes_admit=%d/%d why=%s steps=%llu kicks=%llu us=%llu", jpass_armed,
                    jpass_done, jpass_why, (unsigned long long)jpass_steps, (unsigned long long)jpass_kicks,
                    (unsigned long long)jpass_wait_us);
}
#else
#include "session/join/join_passes/rust.h"
#endif
