/* Gravidar, part: the worker's wait, the radar thread's clock and word, and the gated frame. */

#include "determinism/scripts/radar/gravidar/c_kept.h"

/* ---- The radar thread's clock and word ---- */

static volatile LONG gravidar_key_all, gravidar_time_sync;
static uint64_t *volatile gravidar_thread_rng;
static unsigned char *gravidar_thread_slot;
/* A gate copy after a successful clock reset may still see the prior world's thread slot. */
static int gravidar_again_reused;
static uint64_t gravidar_time_again;
static uint64_t gravidar_time_syncs, gravidar_time_stale;
static volatile LONG64 gravidar_time_failures;
/* The in-place reload's radar clock (gravidar_again_zero, gravidar_early_clamp): armed by the start menu's
 * reset (native_gate_gravidar_again_zero), the thread's block found there, the clocks zeroed / left (worker
 * busy), the clock found (ms), the clamps before the first gated frame; at the first sync X4's threads ahead. */
static int gravidar_again_armed;
static unsigned char *gravidar_again_slot;
static uint64_t gravidar_again_zeroed, gravidar_again_busy, gravidar_again_clock_ms, gravidar_early_clamped;
static uint64_t gravidar_threads_ahead, gravidar_threads_lead_ms, gravidar_again_queue_dropped;
#define GRAVIDAR_TIME_LOCK X4_RVA_TIMER_BASE_LOCK
#define GRAVIDAR_TIME_GLOBAL X4_RVA_TIMER_GAME_TIME
/* The idle worker's thread: its RNG word keyed and its game time synced for the pass (gravidar_frame,
 * gravidar_kick). */
static int gravidar_thread_prepare(void) {
    if ((gravidar_key_all || gravidar_time_sync) && !gravidar_thread_slot) {
        gravidar_thread_slot = gravidar_find_slot();
        if (!gravidar_thread_slot) {
            InterlockedIncrement64(&gravidar_time_failures);
            return 0;
        }
        if (!gravidar_thread_rng) {
            gravidar_thread_rng = (uint64_t *)(gravidar_thread_slot + X4_OFF_THREAD_STATE_RNG_STATE);
        }
    }
    /* The worker reported ready: its thread is idle, so its TLS copies can be written. */
    if (gravidar_key_all && gravidar_thread_rng) {
        *gravidar_thread_rng = lockstep_seed(0x4752415646524d45ULL, stats.issued, 0, 0, 0, 0);
    }
    if (gravidar_time_sync) {
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(GRAVIDAR_TIME_LOCK));
        double now, before;
        EnterCriticalSection(lock);
        now = *(double *)(X4P(GRAVIDAR_TIME_GLOBAL));
        LeaveCriticalSection(lock);
        memcpy(&before, gravidar_thread_slot + 0x300, 8);
        if (!gravidar_time_syncs) {
            gravidar_threads_ahead = gravidar_threads_ahead_scan(now, &gravidar_threads_lead_ms);
        }
        if (isfinite(now) && now < before && gravidar_again_reused && !gravidar_time_syncs &&
            !gravidar_time_again) {
            before = 0.0;
            ++gravidar_time_again;
        }
        if (!isfinite(now) || now < before) {
            InterlockedIncrement64(&gravidar_time_failures);
            return 0;
        }
        if (before != now) {
            ++gravidar_time_stale;
        }
        memcpy(gravidar_thread_slot + X4_OFF_THREAD_GAME_TIME_PREVIOUS, &before, 8);
        memcpy(gravidar_thread_slot + 0x300, &now, 8);
        ++gravidar_time_syncs;
    }
    return 1;
}

/* Unlink any stale nodes from AI::Gravidar's private COMMAND_LIST (std::list: {sentinel, size} at +0x69b0),
 * returning the number of dropped nodes (0 when null, empty, or unreadable). */
static uint64_t gravidar_clear_command_list(void *worker) {
    unsigned char *const w = worker;
    uintptr_t sentinel = 0, size = 0, next = 0, prev = 0;
    if (!w || !read_local(w + X4_OFF_GRAVIDAR_COMMAND_LIST, &sentinel, sizeof(sentinel)) ||
        !read_local(w + X4_OFF_GRAVIDAR_COMMAND_LIST + 8u, &size, sizeof(size)) || !sentinel || !size) {
        return 0;
    }
    unsigned char *const head = (unsigned char *)sentinel;
    if (!read_local(head, &next, sizeof(next)) || !read_local(head + 8u, &prev, sizeof(prev))) {
        return 0;
    }
    const uintptr_t zero = 0;
    memcpy(head, &sentinel, sizeof(sentinel));
    memcpy(head + 8u, &sentinel, sizeof(sentinel));
    memcpy(w + X4_OFF_GRAVIDAR_COMMAND_LIST + 8u, &zero, sizeof(zero));
    return (uint64_t)size;
}
/* Clear worker's private COMMAND_LIST under READY_LOCK while IDLE == 1; returns dropped node count. */
static uint64_t gravidar_clear_command_list_locked(void *worker) {
    unsigned char *const w = worker;
    void *vtable = NULL;
    unsigned char idle = 0;
    if (!w || !image || !read_local(w, &vtable, sizeof(vtable)) || vtable != X4P(X4_RVA_GRAVIDAR_VTABLE)) {
        return 0;
    }
    CRITICAL_SECTION *const cs = (CRITICAL_SECTION *)(w + X4_OFF_GRAVIDAR_READY_LOCK);
    EnterCriticalSection(cs);
    uint64_t dropped = 0;
    if (read_local(w + X4_OFF_GRAVIDAR_IDLE, &idle, sizeof(idle)) && idle == 1) {
        dropped = gravidar_clear_command_list(w);
    }
    LeaveCriticalSection(cs);
    return dropped;
}

/* ---- The in-place reload's radar clock ----
 * The radar thread outlives an in-place reload (the resync) and keeps the finished session's clock, ahead of
 * the save's time. A pass of the load, before the first gated frame, stamps its events with that clock: due
 * at a later, per-PC step (a fight script woke on one PC only). At the start menu before the next session
 * (core/gate.c lua_again_clock_reset, the radar worker idle) the clock goes back to a fresh process's 0;
 * until the first gated frame a pass never starts on a clock ahead of the world's. A first load is untouched. */
static int gravidar_again_zero_at(void *block, int idle, int armed) {
    unsigned char *const slot = block;
    gravidar_again_armed = armed;
    gravidar_again_slot = armed ? slot : NULL;
    if (!armed || !slot) {
        return 0;
    }
    if (!idle) {
        ++gravidar_again_busy;
        return 0;
    }
    void *worker = NULL;
    if (image && read_local(X4P(X4_RVA_GRAVIDAR_INSTANCE), &worker, sizeof(worker)) && worker) {
        gravidar_again_queue_dropped += gravidar_clear_command_list_locked(worker);
    }
    double before;
    const double zero = 0.0;
    memcpy(&before, slot + 0x300, 8);
    if (before == 0.0) {
        return 0;
    }
    const int plain = isfinite(before) && before > 0.0 && before < 1e12;
    gravidar_again_clock_ms = plain ? (uint64_t)(before * 1000.0) : 0;
    memcpy(slot + X4_OFF_THREAD_GAME_TIME_PREVIOUS, &zero, 8);
    memcpy(slot + 0x300, &zero, 8);
    ++gravidar_again_zeroed;
    return 1;
}
static int gravidar_again_zero(int armed) {
    if (!armed) {
        return gravidar_again_zero_at(NULL, 0, 0);
    }
    return gravidar_again_zero_at(gravidar_find_slot(), gravidar_worker_idle(2000), 1);
}
/* A pass let through before the first gated frame (gravidar_defer): the reused thread's clock no later than the
 * world's. */
static int gravidar_early_clamp(void) {
    unsigned char *const slot = gravidar_again_slot;
    if (!gravidar_again_armed || !gravidar_again_reused || !slot) {
        return 0;
    }
    double now, before, previous;
    memcpy(&before, slot + 0x300, 8);
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(GRAVIDAR_TIME_LOCK));
    EnterCriticalSection(lock);
    now = *(double *)(X4P(GRAVIDAR_TIME_GLOBAL));
    LeaveCriticalSection(lock);
    if (!isfinite(now) || !(before > now) || !gravidar_worker_idle(0)) {
        return 0;
    }
    memcpy(&previous, slot + X4_OFF_THREAD_GAME_TIME_PREVIOUS, 8);
    if (!(previous <= now)) {
        memcpy(slot + X4_OFF_THREAD_GAME_TIME_PREVIOUS, &now, 8);
    }
    memcpy(slot + 0x300, &now, 8);
    ++gravidar_early_clamped;
    return 1;
}

/* ---- The gated frame ---- */

static int gravidar_frame(gravidar_publish_fn original, void *worker, unsigned timeout) {
    if (!gravidar_wait(worker, timeout) || !gravidar_thread_prepare()) {
        return 0;
    }
    LONG previous = InterlockedExchange(&gravidar_in_frame, 1);
    int ok = 0;
    __try {
        original(worker, 0);
        ++gravidar_frames;
        ok = gravidar_wait(worker, timeout);
    } __finally {
        DWORD error = GetLastError();
        InterlockedExchange(&gravidar_in_frame, previous);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&gravidar_failures);
        }
        SetLastError(error);
    }
    return ok;
}
