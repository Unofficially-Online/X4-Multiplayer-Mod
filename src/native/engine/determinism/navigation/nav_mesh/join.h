/* Nav meshes, part: the join. */

/* ---- The join ---- */

/* Under the lock: the thread holds nothing this join must wait for. */
static int nmesh_idle_locked(const unsigned char *cache, uint64_t tick, int64_t pending, int *due_background,
                             int *busy_fail) {
    *due_background = 0;
    *busy_fail = 0;
    /* A running build whose ID is busy sleeps in X4's build until a frame update this join holds back. */
    const int at_start =
            nmesh_mode != NMESH_ASYNC || nmesh_tstate == NS_SNAPSHOT || nmesh_tstate == NS_NATIVE;
    if (at_start && nmesh_busy_now && nmesh_held && nmesh_held_busy &&
        nmesh_held_busy((void *)cache, nmesh_held_id)) {
        *busy_fail = 1;
        return 0;
    }
    if (nmesh_mode != NMESH_ASYNC || nmesh_tstate == NS_NATIVE) {
        return !nmesh_busy_now &&
               (nmesh_held ? nmesh_deferred && nmesh_deferred_seq == nmesh_join_seq : pending == 0);
    }
    switch (nmesh_tstate) {
        case NS_PARKED:
            return pending ==
                   0; /* an ID asked for since it parked has signaled it: it is on its way to the take */
        case NS_DEFERRED:
            return nmesh_deferred && nmesh_deferred_seq == nmesh_join_seq;
        case NS_BACKGROUND:
        case NS_RELEASE_WAIT:
            if (nmesh_release_eff_locked() > tick) {
                return 1;
            }
            *due_background = nmesh_tstate == NS_BACKGROUND && nmesh_b.k;
            return 0; /* K = 0: its own join's work, not a stall */
        default:
            return 0; /* RUN, TAKE_WAIT, BUILD_WAIT (open: on its way), SNAPSHOT, RELEASING */
    }
}
/* The join (testable core): opens the builds, serves a handed-over gather, waits until the thread holds
 * nothing this join must wait for, closes them and folds what it built into the receipt. 0 failed. */
static int nmesh_join_with(unsigned char *cache, uint64_t tick, double now, unsigned timeout_ms) {
    if (!nmesh_installed || !nmesh_lock_ready || !nmesh_gated_mode()) {
        return 1;
    }
    if (InterlockedCompareExchange64(&nmesh_failures, 0, 0)) {
        return 0;
    }
    LARGE_INTEGER t0, t, frequency, stall0 = {0};
    QueryPerformanceCounter(&t0);
    QueryPerformanceFrequency(&frequency);
    nmesh_join_thread = GetCurrentThreadId();
    nmesh_in_turn(cache, tick);
    EnterCriticalSection(&nmesh_lock);
    nmesh_gate_close_locked(NMESH_GATE_FORCED); /* a join is never before the gate */
    nmesh_time = now;
    nmesh_join_tick = tick;
    nmesh_join_count = 0;
    ++nmesh_join_seq;
    nmesh_joining = 1;
    nmesh_closed = 0;
    nmesh_join_opened = t0;
    SetEvent(nmesh_open);
    LeaveCriticalSection(&nmesh_lock);
    uint64_t passes = 0, us = 0, stall = 0;
    int stalled = 0;
    for (;;) {
        nmesh_gq_serve(); /* 'sim' poses: a build's gather, handed over by the cache's thread */
        const nmesh_asked asked = nmesh_ask(cache);
        EnterCriticalSection(&nmesh_lock);
        int64_t pending = nmesh_pending(cache);
        if (pending < 0) {
            nmesh_joining = 0;
            LeaveCriticalSection(&nmesh_lock);
            return nmesh_fail("counts");
        } /* left open */
        if (!passes) {
            nmesh_last_pending = (uint64_t)pending;
            if ((uint64_t)pending > nmesh_max_pending) {
                nmesh_max_pending = (uint64_t)pending;
            }
        }
        int due = 0, busy_fail = 0;
        const int is_new = nmesh_owned_locked(tick, &asked);
        const int idle = nmesh_idle_locked(cache, tick, pending, &due, &busy_fail) && !is_new;
        if (busy_fail) {
            nmesh_joining = 0;
            LeaveCriticalSection(&nmesh_lock);
            return nmesh_fail("build_busy");
        } /* left open */
        if (due && !stall0.QuadPart) {
            QueryPerformanceCounter(&stall0);
        }
        if (!due && stall0.QuadPart) {
            stall += nmesh_us_since(stall0);
            stall0.QuadPart = 0;
            stalled = 1;
        }
        if (idle) {
            if (nmesh_held && nmesh_deferred) {
                ++nmesh_held_deferred;
            }
            nmesh_joining = 0;
            nmesh_closed = 1;
            ResetEvent(nmesh_open);
        }
        LeaveCriticalSection(&nmesh_lock);
        QueryPerformanceCounter(&t);
        us = nmesh_us(t0, t, frequency);
        if (idle) {
            break;
        }
        const uint64_t limit =
                (uint64_t)timeout_ms * 1000u + (due || stalled ? (uint64_t)NMESH_RELEASE_MS * 1000u : 0u);
        if (us > limit) {
            EnterCriticalSection(&nmesh_lock);
            nmesh_joining = 0;
            LeaveCriticalSection(&nmesh_lock); /* left open */
            return nmesh_fail("join_timeout");
        }
        if (passes++ < 64) {
            Sleep(0);
        } else if (nmesh_gq_wake) {
            WaitForSingleObject(nmesh_gq_wake, 1); /* a posted gather wakes the wait at once */
        } else {
            Sleep(1);
        }
    }
    if (stalled) {
        ++nmesh_stalls;
        nmesh_stall_us += stall;
        if (stall > nmesh_max_stall_us) {
            nmesh_max_stall_us = stall;
        }
    }
    nmesh_cut_aside(cache);
    if (InterlockedCompareExchange64(&nmesh_failures, 0, 0)) {
        return 0; /* join_full, shutdown, reset */
    }
    /* The builds of this join, closed: their portable keys, folded order-independently. */
    if (nmesh_join_count) {
        uint64_t sum = 0;
        unsigned folded = 0;
        for (unsigned i = 0; i < nmesh_join_count; i++) {
            const unsigned klass = nmesh_join_classes[i];
            const uint64_t key = nmesh_join_keys[i]; /* both as at the take */
            if (klass == WORLD_KEY_NONE) {
                ++nmesh_unkeyed;
            }
            /* One PC's own (owned.h): a build that is not told, as every one in the steps of a late join is not, was never
             * judged, so it is asked for here, in the same step on every PC. Or no object at the take: the menu's (above).
             * Only the sector counts here. MEASURED (row 644, r60on-server4-0595wsp10-1, 909): a room X4 took away while its mesh
             * was made, 902 to 908, was there still on two PCs, which took it for their own since row 583 and left it out, and
             * gone on the third, which folded it: the receipts alone parted. Ended, it folds on all, as it was at the take. */
            const int is_own = nmesh_join_owned[i] || nmesh_comes_out_owned(nmesh_join_ids[i]);
            if (is_own || !nmesh_join_here[i]) {
                ++nmesh_gone;
                continue;
            }
            if (nmesh_exists && !nmesh_exists(nmesh_join_ids[i])) {
                ++nmesh_ended; /* ended while its mesh was made, and this PC's map let it go already: it folds */
            }
            const uint64_t term =
                    nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, key), klass), nmesh_join_kinds[i]);
            nmesh_known_add(term);
            if (tick <=
                nmesh_skip_until) { /* a hot joiner's catch-up build of a helper the session had (session/join/join.h NMESH) */
                const int64_t k = nmesh_term_find(nmesh_skip, nmesh_nskip, term);
                if (k >= 0 && !nmesh_skip_used[k]) {
                    nmesh_skip_used[k] = NMESH_SKIP_BUILT;
                    ++nmesh_skipped;
                    continue;
                }
                if (k >= 0) {
                    nmesh_skip_used[k] = 1; /* asked for once more in the session itself: its event goes out */
                }
            }
            sum += term;
            ++folded;
        }
        if (folded) {
            nmesh_receipt = nmesh_fnv(nmesh_fnv(nmesh_fnv(nmesh_receipt, tick), folded), sum);
            nmesh_receipt_builds += folded;
        }
    }
    nmesh_join_passes += passes;
    ++nmesh_joins;
    nmesh_join_us += us;
    if (us > nmesh_max_join_us) {
        nmesh_max_join_us = us;
    }
    return 1;
}
/* The gate's join, main thread every gate tick: X4's cache and the frame's TLS game time. */
static int nmesh_join(uint64_t tick, unsigned timeout_ms) {
    unsigned char *cache = NULL;
    double now = 0;
    if (!nmesh_installed || !nmesh_gated_mode()) {
        return 1;
    }
    if (!read_local(X4P(NMESH_CACHE), &cache, 8) || !cache) {
        return nmesh_fail("cache");
    }
    if (!pnat_time_tls(&now)) {
        return nmesh_fail("time");
    }
    return nmesh_join_with(cache, tick, now, timeout_ms);
}
/* Builds and takes run freely (stop, failure, restore). */
static void nmesh_open_builds(void) {
    if (!nmesh_lock_ready) {
        return;
    }
    EnterCriticalSection(&nmesh_lock);
    nmesh_closed = 0;
    nmesh_joining = 0;
    if (nmesh_open) {
        SetEvent(nmesh_open);
    }
    LeaveCriticalSection(&nmesh_lock);
}
