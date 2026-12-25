/* World created, part: the load's creations, at the seal. */

/* ---- The load's creations, at the seal ---- */

/* 1 on a joining PC for an object of the join save that the session has without a created ID (a region cell's
 * zone, made on X4's region thread). A key here would stand in this PC's step check alone. */
#ifdef CREATED_OWN_PLATFORM /* the Linux gate has its own join */
static int created_session_unkeyed(uint64_t runtime) {
    (void)runtime;
    return 0;
}
#else
static int join_import_active(void); /* session/join/join/joiner_import.h */
static int join_unmapped_has(uint64_t runtime);
static int created_session_unkeyed(uint64_t runtime) {
    return join_import_active() && join_unmapped_has(runtime);
}
#endif

/* A load note that would become a created ID: present, a Component, not excluded, neither imported nor
 * already created, nor an object the session has without an ID (counted). */
static int created_load_candidate(world_hash_find_fn find, void *map, uint64_t runtime) {
    if (!runtime || world_identity_lookup(runtime) || created_find_runtime(runtime)) {
        return 0;
    }
    unsigned char *object = find(map, runtime, 4);
    if (!object) {
        return 0;
    }
    struct {
        uintptr_t vtable;
        uint64_t id;
    } head;
    if (!created_read(object, &head, sizeof(head)) || head.id != runtime ||
        created_classify(head.vtable) != CREATED_KIND_COMPONENT) {
        return 0;
    }
    if (created_session_unkeyed(runtime)) {
        const uint32_t type = CREATED_TYPE_OF(head.vtable);
        ++created_load_unkeyed;
        for (unsigned i = 0; i < 4u; i++) {
            if (!created_load_unkeyed_by[i][1] || created_load_unkeyed_by[i][0] == type) {
                created_load_unkeyed_by[i][0] = type;
                ++created_load_unkeyed_by[i][1];
                break;
            }
        }
        return 0;
    }
    return 1;
}
/* The seal: load-created objects get created IDs (tick 0). 1 also when the set is skipped; 0 only for a
 * failure of the shared assignment (stop 96). */
static int created_load_resolve_with(world_hash_find_fn find, void *map) {
    InterlockedExchange(&created_load_recording, 0);
    MemoryBarrier();
    if (created_load_done) {
        return 1;
    }
    created_load_done = 1;
    LONG64 noted = InterlockedCompareExchange64(&created_load_noted, 0, 0);
    if (!created_load || !map || InterlockedCompareExchange64(&created_load_overflow, 0, 0) ||
        noted > (LONG64)CREATED_LOAD_NOTES) {
        created_load_skipped = 1;
        return 1;
    }
    unsigned count = (unsigned)noted;
    uint32_t ids[CREATED_LOAD_THREADS];
    uint64_t per[CREATED_LOAD_THREADS];
    memset(ids, 0, sizeof(ids));
    memset(per, 0, sizeof(per));
    created_load_threads = 0;
    created_load_candidates = created_load_unkeyed = 0;
    memset(created_load_unkeyed_by, 0, sizeof(created_load_unkeyed_by));
    for (unsigned i = 0; i < count; i++) {
        created_note_t *note = &created_load[i];
        note->reserved = 0;
        if (!created_load_candidate(find, map, note->runtime)) {
            continue;
        }
        unsigned t = 0;
        while (t < created_load_threads && ids[t] != note->thread) {
            ++t;
        }
        if (t == created_load_threads) {
            if (created_load_threads == CREATED_LOAD_THREADS) {
                ++created_load_candidates;
                continue;
            }
            ids[created_load_threads++] = note->thread;
        }
        ++per[t];
        ++created_load_candidates;
        note->reserved = t + 1u;
    }
    unsigned dominant = 0;
    for (unsigned t = 1; t < created_load_threads; t++) {
        if (per[t] > per[dominant]) {
            dominant = t;
        }
    }
    uint64_t chosen = created_load_threads ? per[dominant] : 0;
    created_load_foreign = created_load_candidates - chosen;
    if (chosen > CREATED_LOAD_MAX) {
        created_load_skipped = 1;
        return 1;
    }
    /* Compact the chosen thread's notes in place, in creation order. */
    unsigned n = 0;
    for (unsigned i = 0; i < count; i++) {
        if (created_load[i].reserved == dominant + 1u) {
            created_load[n] = (created_note_t){created_load[i].runtime, CREATED_MOVEWORKER, 0};
            ++n;
        }
    }
    AcquireSRWLockExclusive(&created_lock);
    uint64_t before = created_assigned;
    int ok = created_resolve(0, created_load, n, find, map);
    created_load_chosen = n;
    created_load_assigned = created_assigned - before;
    if (created_load_assigned) {
        InterlockedIncrement64(&world_created_generation);
    }
    ReleaseSRWLockExclusive(&created_lock);
    if (ok) {
        created_stage = "load";
    }
    return ok;
}
