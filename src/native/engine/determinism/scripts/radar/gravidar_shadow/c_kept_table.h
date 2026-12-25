/* Gravidar shadow, kept C part (both builds; RESHAPE CORE-REQUESTS gravidar_shadow): the side table of unit
 * copies, keyed by (ID, unit), emptied at each window: entries in our own chunks whose contact lists X4
 * reads. It reads the counters by their C names. */

static unsigned gshadow_slot(uint64_t id) {
    return (unsigned)((id * 0x9e3779b97f4a7c15ULL) >> 50);
}
_Static_assert(GSHADOW_BUCKETS == 1u << 14, "gshadow_slot takes 14 bits");
/* Bump allocation in reused 4 MB chunks (the exclusive lock held); NULL when out of memory. */
static void *gshadow_alloc(size_t bytes) {
    bytes = (bytes + 15) & ~(size_t)15;
    if (bytes > GSHADOW_CHUNK - sizeof(gshadow_chunk)) {
        return NULL;
    }
    gshadow_chunk *c = gshadow_chunk_now;
    if (!c || c->used + bytes > c->size) {
        gshadow_chunk *next = c ? c->next : gshadow_chunks;
        if (!next) {
            next = VirtualAlloc(NULL, GSHADOW_CHUNK, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!next) {
                return NULL;
            }
            next->next = NULL;
            next->size = GSHADOW_CHUNK - sizeof(gshadow_chunk);
            if (c) {
                c->next = next;
            } else {
                gshadow_chunks = next;
            }
            ++gshadow_chunk_count;
        }
        next->used = 0;
        gshadow_chunk_now = c = next;
    }
    void *p = (unsigned char *)c + sizeof(gshadow_chunk) + c->used;
    c->used += bytes;
    return p;
}
/* Either lock held. */
static gshadow_entry *gshadow_find(uint64_t id, const void *unit) {
    const gshadow_bucket *b = &gshadow_table[gshadow_slot(id)];
    if (b->gen != gshadow_gen) {
        return NULL;
    }
    for (gshadow_entry *e = b->head; e; e = e->next) {
        if (e->id == id && e->unit == unit) {
            return e;
        }
    }
    return NULL;
}
/* Lock-free reader (safe while the window is open: gshadow_gen is constant and entries are never freed or
 * mutated in place; gshadow_link publishes e->* and b->head before b->gen with __ATOMIC_RELEASE). */
static gshadow_entry *gshadow_find_lf(uint64_t id, const void *unit) {
    const gshadow_bucket *b = &gshadow_table[gshadow_slot(id)];
    if (__atomic_load_n(&b->gen, __ATOMIC_ACQUIRE) != gshadow_gen) {
        return NULL;
    }
    for (gshadow_entry *e = __atomic_load_n(&b->head, __ATOMIC_ACQUIRE); e; e = e->next) {
        if (e->id == id && e->unit == unit) {
            return e;
        }
    }
    return NULL;
}
/* The exclusive lock held. Publishes entry fields and list link before bucket head/gen for lock-free readers. */
static void gshadow_link(gshadow_entry *e) {
    gshadow_bucket *b = &gshadow_table[gshadow_slot(e->id)];
    if (b->gen != gshadow_gen) {
        e->next = NULL;
        __atomic_store_n(&b->head, e, __ATOMIC_RELEASE);
        __atomic_store_n(&b->gen, gshadow_gen, __ATOMIC_RELEASE);
    } else {
        e->next = b->head;
        __atomic_store_n(&b->head, e, __ATOMIC_RELEASE);
    }
    ++gshadow_entries;
    if (gshadow_entries > gshadow_max_entries) {
        gshadow_max_entries = gshadow_entries;
    }
}
/* The unit's time and contacts, read under its own lock into this thread's scratch.
 * 0 on a damaged vector or no memory. */
static int gshadow_capture(void *unit, double time[3], uint64_t *count) {
    unsigned char *u = unit;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(u + X4_OFF_GRAVIDAR_UNIT_LOCK);
    for (;;) {
        EnterCriticalSection(lock);
        const uint64_t *begin, *end;
        memcpy(&begin, u + X4_OFF_ACTIVE_GRAVIDAR_UNIT_CONTACTS, 8);
        memcpy(&end, u + 0x70, 8);
        const uintptr_t span = (uintptr_t)end - (uintptr_t)begin;
        if (end < begin || (!begin && end) || (span & 7) || span / 8 > GSHADOW_IDS_MAX) {
            LeaveCriticalSection(lock);
            return 0;
        }
        const size_t n = span / 8;
        if (n <= gshadow_scratch_cap) {
            memcpy(time, u + X4_OFF_ACTIVE_GRAVIDAR_UNIT_LAST_SCAN_TIME, 24);
            if (n) {
                memcpy(gshadow_scratch, begin, n * 8);
            }
            LeaveCriticalSection(lock);
            *count = n;
            return 1;
        }
        LeaveCriticalSection(lock);
        const size_t want = n + n / 2 + 64;
        uint64_t *grown = gshadow_scratch ? HeapReAlloc(GetProcessHeap(), 0, gshadow_scratch, want * 8)
                                          : HeapAlloc(GetProcessHeap(), 0, want * 8);
        if (!grown) {
            return 0;
        }
        gshadow_scratch = grown;
        gshadow_scratch_cap = want;
    }
}
/* The window's copy of (id, unit): the one filed, else one taken now and filed unless another came first.
 * NULL: no copy. */
static const gshadow_entry *gshadow_snap(uint64_t id, void *unit, volatile LONG64 *counter) {
    gshadow_entry *e = gshadow_find_lf(id, unit);
    if (e) {
        return e;
    }
    double time[3];
    uint64_t n = 0;
    if (!gshadow_capture(unit, time, &n)) {
        return NULL;
    }
    AcquireSRWLockExclusive(&gshadow_lock);
    e = gshadow_find(id, unit);
    if (!e && (e = gshadow_alloc(sizeof(gshadow_entry) + n * 8))) {
        e->id = id;
        e->unit = unit;
        e->pinned = NULL;
        e->count = n;
        memcpy(e->time, time, 24);
        e->written = 0;
        e->pad = 0;
        if (n) {
            memcpy(e->ids, gshadow_scratch, n * 8);
        }
        gshadow_link(e);
        gshadow_ids += n;
        if (gshadow_ids > gshadow_max_ids) {
            gshadow_max_ids = gshadow_ids;
        }
        InterlockedIncrement64(counter);
    }
    ReleaseSRWLockExclusive(&gshadow_lock);
    return e;
}
/* The ID's unit at the window's start: kept by the first pin. */
static int gshadow_pin(uint64_t id, void *unit) {
    AcquireSRWLockExclusive(&gshadow_lock);
    gshadow_entry *e = gshadow_find(id, NULL);
    if (!e && (e = gshadow_alloc(sizeof(gshadow_entry)))) {
        e->id = id;
        e->unit = NULL;
        e->pinned = unit;
        e->count = 0;
        memset(e->time, 0, sizeof(e->time));
        e->written = 0;
        e->pad = 0;
        InterlockedIncrement(&gshadow_pins_window);
        gshadow_link(e);
        InterlockedIncrement64(&gshadow_pins);
    }
    ReleaseSRWLockExclusive(&gshadow_lock);
    return e != NULL;
}
