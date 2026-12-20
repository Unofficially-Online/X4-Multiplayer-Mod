/* Gravidar shadow, kept C part (both builds; RESHAPE CORE-REQUESTS gravidar_shadow): the hooks that copy or
 * read the side table in a window (the refresh's lookup, the maker's create path, slot 7's copy on write). */

/* The refresh's lookup (the bucket lock held by the caller). */
static void *gshadow_lookup(void *worker, uint64_t id) {
    gshadow_lookup_fn original = gshadow_original;
    if (!gshadow_enter()) {
        return original(worker, id);
    }
    InterlockedIncrement64(&gshadow_lookups);
    AcquireSRWLockShared(&gshadow_lock);
    const gshadow_entry *pin = gshadow_find(id, NULL);
    void *unit = pin ? pin->pinned : NULL;
    ReleaseSRWLockShared(&gshadow_lock);
    if (!pin) {
        unit = original(worker, id);
    }
    /* A pinned unit was active when it was pinned and its copy was filed first (gshadow_replacing): it is not
     * read again (the node no longer holds it). */
    void *vt = pin ? gshadow_active_vt : NULL;
    if (unit && !pin) {
        memcpy(&vt, unit, 8);
    }
    /* None or passive: the same path in the refresh. */
    if (!unit || vt != gshadow_active_vt) {
        gshadow_leave();
        return unit;
    }
    const gshadow_entry *e = gshadow_snap(id, unit, &gshadow_cors);
    if (!e) {
        gshadow_fail();
        gshadow_leave();
        return pin ? NULL : unit;
    }
    gshadow_standin_t *s = &gshadow_standin;
    if (!s->ready) {
        memset(s->unit, 0, sizeof(s->unit));
        InitializeCriticalSection((CRITICAL_SECTION *)(s->unit + 0x18));
        s->ready = 1;
    }
    const uint64_t *begin = e->ids, *end = e->ids + e->count;
    memcpy(s->unit, &vt, 8);
    memcpy(s->unit + 8, &id, 8);
    memcpy(s->unit + 0x68, &begin, 8);
    memcpy(s->unit + 0x70, &end, 8);
    memcpy(s->unit + 0x78, &end, 8);
    memcpy(s->unit + 0xa8, e->time, 24);
    InterlockedIncrement64(&gshadow_shadowed);
    gshadow_leave();
    return s->unit;
}
/* The maker's create path (the bucket lock held): the node's active unit copied and pinned before it is
 * replaced. */
static void gshadow_replacing(void *old, void *worker, void *object) {
    (void)worker;
    if (!old || !object || !gshadow_enter()) {
        return;
    }
    void *vt = NULL;
    memcpy(&vt, old, 8);
    if (vt == gshadow_active_vt) {
        uint64_t id;
        memcpy(&id, (const unsigned char *)object + X4_OFF_COMPONENT_RUNTIME_ID, 8);
        if (!gshadow_snap(id, old, &gshadow_replaced) || !gshadow_pin(id, old)) {
            gshadow_fail();
        }
    }
    gshadow_leave();
}
/* Slot 7 (gravidar_unit), before the unit is written. After the window's close (the pass goes on past the
 * pathing join) a copy of the unit is only marked written, for the verify. */
static volatile LONG gshadow_marking; /* from a window's close to the next open: the verify's marks */
static void gshadow_mark(uint64_t id, void *unit) {
    if (!gshadow_entries) {
        return;
    }
    if (!*(volatile LONG *)&gshadow_active) {
        gshadow_entry *e = gshadow_find(id, unit);
        if (e) {
            e->written = 1;
        }
        return;
    }
    AcquireSRWLockShared(&gshadow_lock);
    gshadow_entry *e = gshadow_find(id, unit);
    if (e) {
        InterlockedExchange(&e->written, 1);
    }
    ReleaseSRWLockShared(&gshadow_lock);
}
static void gshadow_cow(void *unit) {
    uint64_t id;
    memcpy(&id, (const unsigned char *)unit + 8, 8);
    if (!gshadow_enter()) {
        if (*(volatile LONG *)&gshadow_marking) {
            gshadow_mark(id, unit);
        }
        return;
    }
    const gshadow_entry *e = gshadow_snap(id, unit, &gshadow_cows);
    if (!e) {
        gshadow_fail();
    } else {
        InterlockedExchange(&((gshadow_entry *)e)->written, 1);
    }
    gshadow_leave();
}
