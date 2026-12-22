/* Gravidar shadow, kept C part (both builds; RESHAPE CORE-REQUESTS gravidar_shadow): the lookup's entry
 * (it needs its caller's return address) and the verify of the side table's copies. */

/* The lookup's entry jumps here: X4's caller's return address is this function's. */
static __attribute__((noinline)) void *gshadow_entry_hook(void *worker, uint64_t id) {
    const uintptr_t caller = (uintptr_t)__builtin_return_address(0);
    void *unit = gshadow_entry_next(worker, id);
    if (*(volatile LONG *)&gshadow_open) {
        gshadow_note(caller, unit);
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
