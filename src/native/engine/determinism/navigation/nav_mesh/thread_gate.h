/* Nav meshes, part: the cache thread's gate. */

/* ---- The cache thread's gate ---- */

/* The cache's shutdown cleared its run flag: it waits for this thread, which must not wait for a join. */
static int nmesh_stopping(const unsigned char *cache) {
    return !cache || !*(volatile const unsigned char *)(cache + NMESH_RUN_FLAG);
}
/* The world is torn down: the reset sets the flag first, then its cache clear takes the build lock that a
 * waiting build holds. */
static int nmesh_resetting(void) {
    return nmesh_app_flags && (*nmesh_app_flags & 8u);
}
/* Under the lock: let the thread go for good (the session cannot go on deterministically). */
static void nmesh_release_locked(void) {
    ++nmesh_released;
    nmesh_closed = 0;
    nmesh_joining = 0;
    if (nmesh_open) {
        SetEvent(nmesh_open);
    }
    nmesh_fail("shutdown");
}
/* Under the lock, gated modes only: the thread came round to its wait, or the load was requested before it
 * did. From now on it takes and builds only inside joins. A failed module stays open. */
static void nmesh_gate_close_locked(int how) {
    if (nmesh_gate != NMESH_GATE_WAIT) {
        return;
    }
    nmesh_gate = how;
    if (!InterlockedCompareExchange64(&nmesh_failures, 0, 0) && !nmesh_joining) {
        nmesh_closed = 1;
        if (nmesh_open) {
            ResetEvent(nmesh_open);
        }
    }
}
/* Under the lock: true while a take or build before the gate closed may run natively (the menu, before the
 * load). */
static int nmesh_pre_gate_locked(void) {
    if (!nmesh_gated_mode() || nmesh_gate != NMESH_GATE_WAIT) {
        return 0;
    }
    if (boot_mode && !boot_phase && !stats.issued) {
        return 1;
    }
    nmesh_gate_close_locked(NMESH_GATE_FORCED);
    return 0;
}
/* Under the lock: wait while the builds are closed, or until the cache shuts down. The counter counts a take
 * or build once, however many joins it waits for. */
static void nmesh_wait_closed_locked(const unsigned char *cache, uint64_t *counter, int *counted) {
    while (nmesh_gated_mode() && nmesh_closed) {
        if (nmesh_stopping(cache)) {
            nmesh_release_locked();
            break;
        }
        if (!*counted) {
            ++*counter;
            *counted = 1;
        }
        LeaveCriticalSection(&nmesh_lock);
        WaitForSingleObject(nmesh_open, NMESH_POLL_MS);
        EnterCriticalSection(&nmesh_lock);
    }
}
/* 'async', under the lock: the join the build in flight is released at (a hot join's T releases what is in
 * flight then). */
static uint64_t nmesh_release_eff_locked(void) {
    uint64_t r = nmesh_b.release;
    if (nmesh_win_on && nmesh_b.take < nmesh_win_from && r > nmesh_win_from) {
        r = nmesh_win_from;
    }
    return r;
}
/* 'async', under the lock: wait for the join the build is released at, or until the builds are open for good,
 * the module failed, the cache shuts down or the world is torn down. 1 inside its join. */
static int nmesh_release_wait_locked(const unsigned char *cache) {
    nmesh_tstate = NS_RELEASE_WAIT;
    if (nmesh_b.snapped && !nmesh_b.owned && nmesh_b.take > nmesh_ready_take) {
        nmesh_ready_take = nmesh_b.take; /* 'agreed': this client's report */
    }
    LARGE_INTEGER w0;
    QueryPerformanceCounter(&w0);
    int in = 0;
    if (nmesh_joining && nmesh_join_tick >= nmesh_release_eff_locked() && nmesh_b.k &&
        nmesh_join_opened.QuadPart) {
        nmesh_b.stall_us =
                nmesh_us_since(nmesh_join_opened); /* its R is open already: that join waited for it */
    }
    for (;;) {
        if (!nmesh_gated_mode() || InterlockedCompareExchange64(&nmesh_failures, 0, 0)) {
            break;
        }
        if (!nmesh_closed && !nmesh_joining) {
            break; /* open for good (a stop) */
        }
        if (nmesh_stopping(cache)) {
            nmesh_release_locked();
            break;
        }
        if (nmesh_resetting()) {
            ++nmesh_resets;
            nmesh_closed = 0;
            nmesh_joining = 0;
            if (nmesh_open) {
                SetEvent(nmesh_open);
            }
            nmesh_fail("reset");
            break;
        }
        if (nmesh_joining && nmesh_join_tick >= nmesh_release_eff_locked()) {
            in = 1;
            break;
        }
        LeaveCriticalSection(&nmesh_lock);
        if (nmesh_joining) {
            Sleep(1);
        } else {
            WaitForSingleObject(nmesh_open, NMESH_POLL_MS); /* a join before R closes soon */
        }
        EnterCriticalSection(&nmesh_lock);
    }
    const uint64_t waited = nmesh_us_since(w0);
    nmesh_b.wait_us += waited;
    nmesh_wait_us += waited;
    if (in && nmesh_b.take < nmesh_win_from && nmesh_b.release > nmesh_join_tick) {
        ++nmesh_flushed;
    }
    if (nmesh_ag_take &&
        nmesh_ag_take == nmesh_b.from) { /* 'agreed': released without an agreement (window, cap, escape) */
        nmesh_ag_take = 0;
        if (in && nmesh_b.take < nmesh_win_from && nmesh_b.release > nmesh_join_tick) {
            ++nmesh_agree_flushed;
        } else if (in) {
            ++nmesh_agree_capped;
        }
        if (in && nmesh_join_tick > nmesh_b.take) {
            nmesh_b.k = nmesh_join_tick - nmesh_b.take; /* the row's k: when it was released */
        }
    }
    nmesh_b.release_time = nmesh_time;
    nmesh_tstate = NS_RELEASING;
    return in;
}
/* The test knob's wait (the cache's thread, before a background build's release wait). */
static void nmesh_slow_down(void) {
    const LONG ms = InterlockedCompareExchange(&nmesh_slow_ms, 0, 0);
    if (ms > 0 && nmesh_b.active && nmesh_b.async && nmesh_b.snapped && nmesh_b.k && !nmesh_b.released) {
        ++nmesh_slowed;
        Sleep((DWORD)ms);
    }
}
/* Site 2, the thread's wait on its semaphore: its first arrival closes the gate, and after the wait it takes
 * nothing while the builds are closed. 'async': inside a join it parks only when nothing is signaled (the
 * join counts a parked thread as done). */
static DWORD nmesh_wait_on(const unsigned char *cache, HANDLE semaphore, DWORD ms) {
    int park = 0;
    if (nmesh_lock_ready) {
        EnterCriticalSection(&nmesh_lock);
        if (nmesh_gated_mode()) {
            nmesh_gate_close_locked(NMESH_GATE_ARRIVED);
        }
        park = nmesh_mode == NMESH_ASYNC;
        LeaveCriticalSection(&nmesh_lock);
    }
    DWORD result;
    if (park) {
        result = WaitForSingleObject(semaphore, 0);
        if (result == WAIT_TIMEOUT) {
            EnterCriticalSection(&nmesh_lock);
            nmesh_tstate = NS_PARKED;
            LeaveCriticalSection(&nmesh_lock);
            result = WaitForSingleObject(semaphore, ms);
        }
    } else {
        result = WaitForSingleObject(semaphore, ms);
    }
    if (nmesh_lock_ready) {
        EnterCriticalSection(&nmesh_lock);
        if (result == WAIT_OBJECT_0) {
            int counted = 0;
            nmesh_tstate = NS_TAKE_WAIT;
            if (!nmesh_pre_gate_locked()) {
                nmesh_wait_closed_locked(cache, &nmesh_gated, &counted);
            }
            nmesh_tstate = NS_RUN;
        } else if (!park) {
            nmesh_tstate = NS_RUN; /* a timed out wait comes straight back (X4 waits without a limit) */
        }
        LeaveCriticalSection(&nmesh_lock);
    }
    return result;
}
/* Site 2's pointer cell: X4's import call of WaitForSingleObject lands here. */
static DWORD WINAPI nmesh_wait(HANDLE semaphore, DWORD ms) {
    return nmesh_wait_on(*(unsigned char *volatile *)(X4P(NMESH_CACHE)), semaphore, ms);
}
