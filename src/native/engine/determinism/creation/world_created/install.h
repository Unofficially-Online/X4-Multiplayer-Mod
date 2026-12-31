/* World created, part: install, arm, stop. */

/* ---- Install, arm, stop ---- */

#ifdef CREATED_OWN_PLATFORM
static void *created_alloc(size_t bytes);
#else
static int created_pins(void) {
    return hash_ok(X4P(CREATED_ENTRY), 268,
                   "5ead430da168fdfe1f4dfb0eb328b7dd6b04cf1dc6a5ee56ea3bcfb133916bd2") &&
           hash_ok(X4P(X4_RVA_UNIVERSE_ID_MAP_FIND), 184,
                   "3209f7be0616de6d0ecc20ce3cfd82fd16d0524c09635d86995210598b0a5f36");
}
static int created_swap(uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(CREATED_ENTRY), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(CREATED_ENTRY)),
                                                             (LONG64)value, (LONG64)expected);
    VirtualProtect(X4P(CREATED_ENTRY), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(CREATED_ENTRY), 8);
    return actual == expected;
}
static void *created_alloc(size_t bytes) {
    return VirtualAlloc(NULL, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
}
#endif
/* A frame's list: its address range, with memory for the first CREATED_PENDING notes. */
static created_note_t *created_notes_alloc(unsigned *room) {
    created_note_t *notes = created_reserve(sizeof(*notes) * CREATED_NOTES);
    if (notes && !created_commit(notes, sizeof(*notes) * CREATED_PENDING)) {
        created_unreserve(notes);
        notes = NULL;
    }
    if (notes) {
        *room = CREATED_PENDING;
    }
    return notes;
}
static int created_allocate(int rows) {
    if (!created_pending) {
        created_pending = created_notes_alloc(&created_pending_room);
    }
    if (!created_batch) {
        created_batch = created_notes_alloc(&created_batch_room);
    }
    if (!created_live) {
        created_live = created_alloc(sizeof(*created_live) * CREATED_LIVE);
    }
    if (!created_by_runtime) {
        created_by_runtime = created_alloc(sizeof(*created_by_runtime) * CREATED_INDEX);
    }
    if (!created_by_id) {
        created_by_id = created_alloc(sizeof(*created_by_id) * CREATED_INDEX);
    }
    if (!created_candidates) {
        created_candidates = created_alloc(sizeof(*created_candidates) * CREATED_PENDING);
    }
    if (!created_parents) {
        created_parents = created_alloc(sizeof(*created_parents) * CREATED_BATCH_MAP);
    }
    if (!created_ordinals) {
        created_ordinals = created_alloc(sizeof(*created_ordinals) * CREATED_BATCH_MAP);
    }
    if (rows && !created_ring) {
        created_ring = created_alloc(sizeof(*created_ring) * CREATED_LOG);
    }
    SESSION_BUFFER(created_pending);
    SESSION_BUFFER(created_batch);
    SESSION_BUFFER(created_live);
    SESSION_BUFFER(created_by_runtime);
    SESSION_BUFFER(created_by_id);
    SESSION_BUFFER(created_candidates);
    SESSION_BUFFER(created_parents);
    SESSION_BUFFER(created_ordinals);
    SESSION_BUFFER(created_ring);
    return created_pending && created_batch && created_live && created_by_runtime && created_by_id &&
           created_candidates && created_parents && created_ordinals && (!rows || created_ring);
}
#ifndef CREATED_OWN_PLATFORM
static int created_arm(int rows) {
    /* A loading-UI reload configures again: the installed hook is accepted. */
    if (created_armed) {
        return stats.active && created_installed && (!rows || created_rows_armed);
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !world_identity_installed || !world_identities || !thunk || !created_pins()) {
        return 0;
    }
    if (!thunk_slot_ready(448)) {
        return 0;
    }
    intptr_t distance = (intptr_t)(thunk + CREATED_THUNK + 32) - (intptr_t)(X4P(CREATED_ENTRY) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX || !created_allocate(rows)) {
        return 0;
    }
    static const unsigned char native[8] = {0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x74};
    memcpy(&created_original_word, X4P(CREATED_ENTRY), 8);
    if (memcmp(&created_original_word, native, 8)) {
        return 0;
    }
    created_patched_word = created_original_word;
    unsigned char *patch = (unsigned char *)&created_patched_word;
    patch[0] = 0xe9;
    int32_t rel = (int32_t)distance;
    memcpy(patch + 1, &rel, 4);
    if (!created_swap(created_original_word, created_patched_word)) {
        return 0;
    }
    created_installed = 1;
    created_stage = "armed";
    if (rows) {
        InterlockedExchange(&created_rows_armed, 1);
    }
    InterlockedExchange(&created_armed, 1);
    return 1;
}
#endif
/* native_gate_created_load: after the created identities, before loading. */
static int created_load_arm(void) {
    if (created_load_armed) {
        return stats.active && created_armed && created_installed;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !created_armed || !created_installed) {
        return 0;
    }
    if (!created_load && !(created_load = created_alloc(sizeof(*created_load) * CREATED_LOAD_NOTES))) {
        return 0;
    }
    SESSION_BUFFER(created_load);
    InterlockedExchange(&created_load_armed, 1);
    InterlockedExchange(&created_load_recording, 1);
    return 1;
}
/* At the seal (first live frame): the load's imports are over. Load-created
 * objects get their IDs first; 0 stops the gate (shared assignment failed). */
static int created_begin_with(world_hash_find_fn find, void *map) {
    int ok = 1;
    if (created_armed && created_installed && created_load_armed) {
        ok = created_load_resolve_with(find, map);
        created_load_stacks_flush();
    }
    if (created_armed && created_installed) {
        created_removed_arm();
        InterlockedExchange(&created_recording, 1);
        if (ok) {
            created_stage = "recording";
        }
    }
    return ok;
}
#ifndef CREATED_OWN_PLATFORM
static int created_begin(void) {
    return created_begin_with((world_hash_find_fn)(X4P(X4_RVA_UNIVERSE_ID_MAP_FIND)),
                              created_load_armed ? *(void **)(X4P(X4_RVA_UNIVERSE_ID_MAP)) : NULL);
}
#endif
static void created_stop(void) {
    created_removed_disarm();
    InterlockedExchange(&created_recording, 0);
    InterlockedExchange(&created_load_recording, 0);
}
/* native_gate_portable_created: world_identity_key (determinism/creation/world_identity.h) answers created
 * IDs too. Armed after the created identities, before the load; it stays set for the session. */
static int portable_created_arm(void) {
    if (world_portable_created) {
        return stats.active && created_armed && created_installed;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !created_armed || !created_installed) {
        return 0;
    }
    InterlockedExchange(&world_portable_created, 1);
    return 1;
}
#ifndef CREATED_OWN_PLATFORM
static void created_restore(void) {
    created_stop();
    if (!created_installed) {
        return;
    }
    created_restored = created_swap(created_patched_word, created_original_word);
    if (created_restored) {
        created_installed = 0;
    }
    /* The tables stay allocated: Lua may ask after the stop, and a hook in flight may still append. */
}
#endif
