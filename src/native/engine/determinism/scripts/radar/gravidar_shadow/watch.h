/* Gravidar shadow, part: the watch (diagnostic, counted only): the lookup's other callers and the verify. */

/* X4MP_V4_RADAR has no C form: every lookup is answered as ever. */
static int gshadow_beside(uintptr_t caller) {
    (void)caller;
    return 0;
}
static void gshadow_beside_join(void) {
}
static float gshadow_beside_factor(const void *unit) {
    (void)unit;
    return 1.0f;
}

/* The census (an open window): a lookup by another caller than the refresh, on another thread than the
 * Gravidar thread. */
static int gshadow_on_gthread(void) {
    if (!gshadow_gthread) {
        return 0;
    }
    void **slots = (void **)__readgsqword(0x58);
    return slots && slots[0] == gshadow_gthread;
}
static void gshadow_note(uintptr_t caller, const void *unit) {
    InterlockedIncrement64(&gshadow_entry_calls);
    if (gshadow_on_gthread()) {
        InterlockedIncrement64(&gshadow_own);
        return;
    }
    void *vt = NULL;
    if (unit) {
        memcpy(&vt, unit, 8);
    }
    const int active = unit && vt == gshadow_active_vt;
    InterlockedIncrement64(&gshadow_foreign);
    if (active) {
        InterlockedIncrement64(&gshadow_foreign_active);
    }
    const uint64_t rva = image && caller >= (uintptr_t)image && caller < (uintptr_t)X4P(X4_RVA_IMAGE_END)
                                 ? (uint64_t)X4R(caller)
                                 : 0xffffffffu;
    const LONG64 key = (LONG64)((rva << 3) | path_thread_class()) + 1;
    unsigned h = (unsigned)((rva * 0x9e3779b1u) >> 7) & (GSHADOW_CENSUS - 1u);
    for (unsigned probe = 0; probe < GSHADOW_CENSUS; probe++, h = (h + 1u) & (GSHADOW_CENSUS - 1u)) {
        const LONG64 seen = InterlockedCompareExchange64(&gshadow_census[h].key, key, 0);
        if (seen == 0 || seen == key) {
            InterlockedIncrement64(&gshadow_census[h].calls);
            if (active) {
                InterlockedIncrement64(&gshadow_census[h].active);
            }
            return;
        }
    }
    InterlockedIncrement64(&gshadow_census_full);
}
