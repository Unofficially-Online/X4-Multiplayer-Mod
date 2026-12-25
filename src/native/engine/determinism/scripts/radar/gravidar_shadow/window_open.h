/* Gravidar shadow, part: the window's open at the publish and close at the pathing join. */

/* At the publish, the Gravidar thread held at Run's first lock: a new, empty table. */
static void gshadow_window_open(void) {
    if (!gshadow_installed) {
        return;
    }
    InterlockedExchange(&gshadow_marking, 0);
    AcquireSRWLockExclusive(&gshadow_lock);
    if (!++gshadow_gen) {
        memset(gshadow_table, 0, GSHADOW_BUCKETS * sizeof(gshadow_bucket));
        gshadow_gen = 1;
    }
    gshadow_chunk_now = NULL;
    gshadow_entries = gshadow_ids = 0;
    gshadow_pins_window = 0;
    ReleaseSRWLockExclusive(&gshadow_lock);
    ++gshadow_windows;
    InterlockedExchange(&gshadow_open, 1);
}
/* At the pathing join (gravidar_hold_end): no reader is left; the hooks pass through once those inside have
 * left. */
static void gshadow_window_close(void) {
    if (!*(volatile LONG *)&gshadow_open) {
        return;
    }
    if (*(volatile LONG *)&gshadow_verify_on) {
        InterlockedExchange(&gshadow_marking, 1); /* before the close: a write after it is marked */
    }
    InterlockedExchange(&gshadow_open, 0);
    for (unsigned spins = 0; InterlockedCompareExchange(&gshadow_active, 0, 0); spins++) {
        if (spins < 4096) {
            YieldProcessor();
        } else {
            SwitchToThread();
        }
    }
}
