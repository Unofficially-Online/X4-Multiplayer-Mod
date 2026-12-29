/* Gravidar shadow, kept C part (both builds; RESHAPE CORE-REQUESTS gravidar_shadow): the lookup's entry
 * (it needs its caller's return address) and the verify of the side table's copies. */

/* X4MP_PIPE_PATH keeps the window open to the bank swap, so Move runs in it: game code that registers an object's
 * unit or retires it (its lookup comes first). The ID's unit as at the publish is pinned before the change, an
 * active one with its copy, none or a passive one as none: every refresh of the pass answers the same, whether it
 * looked before or after. A refresh holds the ID's bucket lock from before its lookup and the change takes it. */
static int gshadow_registry(uintptr_t caller) {
    return caller - (uintptr_t)X4P(X4_RVA_GRAVIDAR_REGISTER_OBJECT) < GSHADOW_REGISTER_SIZE ||
           caller - (uintptr_t)X4P(X4_RVA_GRAVIDAR_UNREGISTER_OBJECT) < GSHADOW_UNREGISTER_SIZE;
}
static void gshadow_moved(uint64_t id, void *unit) {
    if (!gshadow_enter()) {
        return;
    }
    void *vt = NULL;
    if (unit) {
        memcpy(&vt, unit, 8);
    }
    void *active = vt && vt == gshadow_active_vt ? unit : NULL;
    if ((active && !gshadow_snap(id, active, &gshadow_replaced)) || !gshadow_pin(id, active)) {
        gshadow_fail();
    }
    gshadow_leave();
}

/* The lock of the ID's bucket in X4's registry. */
static CRITICAL_SECTION *gshadow_id_lock(void *worker, uint64_t id) {
    return (CRITICAL_SECTION *)((unsigned char *)worker + 0x88 + (id & 0xff) * 0x28);
}
/* X4MP_V4_RADAR (Rust perf/v3_scripts/radar): the AI scripts run beside the radar's pass.
 * A script only reads the unit: the pathing jobs' copy as at the publish, with the unit's own factor. That pass may put
 * a new unit in a retired one's place at any moment: it does so under the bucket lock, held here (most of the readers do
 * not hold it) around both looks. A passive unit is a stand-in too, so that no script keeps one that is replaced. */
static void *gshadow_beside_copy(void *worker, uint64_t id) {
    CRITICAL_SECTION *lock = gshadow_id_lock(worker, id);
    EnterCriticalSection(lock);
    void *unit = gshadow_lookup(worker, id);
    const float factor = gshadow_beside_factor(gshadow_entry_next(worker, id));
    if (unit && unit != (void *)gshadow_standin.unit) {
        void *vt;
        memcpy(&vt, unit, 8);
        /* an active one here: no window any more, or no copy (the gate stops) */
        if (vt != gshadow_active_vt) {
            gshadow_standin_t *s = gshadow_standin_ready();
            memcpy(s->unit, &vt, 8);
            memcpy(s->unit + 8, &id, 8);
            memset(s->unit + 0x68, 0, 0x18); /* no contacts */
            unit = s->unit;
        }
    }
    if (unit == (void *)gshadow_standin.unit) {
        memcpy(gshadow_standin.unit + 0x44, &factor, 4);
    }
    LeaveCriticalSection(lock);
    return unit;
}
/* A script may write the unit: the radar's pass is joined first. Some callers hold the ID's bucket lock, which that
 * pass takes: given back for the wait (nothing was read under it yet), then taken as often as it was held. */
static void gshadow_beside_wait(void *worker, uint64_t id) {
    CRITICAL_SECTION *bucket = gshadow_id_lock(worker, id);
    const LONG held =
            bucket->OwningThread == (HANDLE)(uintptr_t)GetCurrentThreadId() ? bucket->RecursionCount : 0;
    for (LONG i = 0; i < held; i++) {
        LeaveCriticalSection(bucket);
    }
    gshadow_beside_join();
    for (LONG i = 0; i < held; i++) {
        EnterCriticalSection(bucket);
    }
}

/* The lookup's entry jumps here: X4's caller's return address is this function's. */
static __attribute__((noinline)) void *gshadow_entry_hook(void *worker, uint64_t id) {
    const uintptr_t caller = (uintptr_t)__builtin_return_address(0);
    if (*(volatile LONG *)&gshadow_open) {
        const int beside = gshadow_beside(caller);
        if (beside == 1) {
            return gshadow_beside_copy(worker, id);
        }
        if (beside == 2) {
            gshadow_beside_wait(worker, id);
        }
    }
    void *unit = gshadow_entry_next(worker, id);
    if (*(volatile LONG *)&gshadow_open) {
        gshadow_note(caller, unit);
        if (gshadow_registry(caller)) {
            gshadow_moved(id, unit);
        }
    }
    return unit;
}
/* After the Gravidar join (MoveWorker; both passes over, the next window not open): each copy on read only
 * whose unit is still its ID's unit, read again and compared. */
static void gshadow_verify(void *worker) {
    if (!*(volatile LONG *)&gshadow_marking || !gshadow_installed || !worker || !gshadow_windows ||
        gshadow_windows % GSHADOW_VERIFY_EVERY || *(volatile LONG *)&gshadow_open) {
        return;
    }
    ++gshadow_verifies;
    if (!gshadow_entries) {
        return;
    }
    LARGE_INTEGER a, b, f;
    QueryPerformanceCounter(&a);
    AcquireSRWLockShared(&gshadow_lock);
    for (unsigned i = 0; i < GSHADOW_BUCKETS; i++) {
        const gshadow_bucket *bucket = &gshadow_table[i];
        if (bucket->gen != gshadow_gen) {
            continue;
        }
        for (const gshadow_entry *e = bucket->head; e; e = e->next) {
            if (!e->unit || e->written || gshadow_find(e->id, NULL)) {
                continue; /* written, or replaced (pinned) */
            }
            if (gshadow_original(worker, e->id) != e->unit) {
                ++gshadow_verify_gone;
                continue;
            }
            double time[3];
            uint64_t n = 0;
            if (!gshadow_capture(e->unit, time, &n)) {
                ++gshadow_missed;
                if (!gshadow_missed_id) {
                    gshadow_missed_id = e->id;
                }
                continue;
            }
            ++gshadow_verified;
            if (n != e->count || memcmp(time, e->time, 8) || (n && memcmp(gshadow_scratch, e->ids, n * 8))) {
                ++gshadow_missed;
                if (!gshadow_missed_id) {
                    gshadow_missed_id = e->id;
                }
            }
        }
    }
    ReleaseSRWLockShared(&gshadow_lock);
    QueryPerformanceCounter(&b);
    QueryPerformanceFrequency(&f);
    if (f.QuadPart) {
        gshadow_verify_us += (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart);
    }
}
