/* World created, part: guarded reads, the identity scheme and the live table. */

/* ---- Guarded reads ---- */

#ifndef CREATED_OWN_PLATFORM
/* Guarded copy: clang's __try covers faults only inside calls, so the copy goes through an opaque pointer. */
static __attribute__((noinline)) void created_copy(void *dest, const void *source, size_t bytes) {
    memcpy(dest, source, bytes);
}
static void (*volatile created_copy_fn)(void *, const void *, size_t) = created_copy;
static int created_read(const void *source, void *dest, size_t bytes) {
    if (!source) {
        return 0;
    }
    __try {
        created_copy_fn(dest, source, bytes);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return 0;
    }
    return 1;
}
/* An address range without memory, memory in a part of it (zeroed; 0: none left), and the range given back. */
static void *created_reserve(size_t bytes) {
    return VirtualAlloc(NULL, bytes, MEM_RESERVE, PAGE_NOACCESS);
}
static int created_commit(void *at, size_t bytes) {
    return VirtualAlloc(at, bytes, MEM_COMMIT, PAGE_READWRITE) != NULL;
}
static void created_unreserve(void *range) {
    VirtualFree(range, 0, MEM_RELEASE);
}
#endif
static int created_fail(const char *stage) {
    created_stage = stage;
    InterlockedIncrement64(&created_failures);
    return 0;
}
static int created_enabled(void) {
    return InterlockedCompareExchange(&created_armed, 0, 0) != 0;
}

/* ---- The identity scheme ---- */

/* key: what was created where; id: which one of them. */
static uint64_t created_key_at(uint64_t parent, uint32_t type, uint64_t macro, uint64_t slot) {
    return lockstep_seed(CREATED_DOMAIN, slot, parent, type, macro, 0);
}
/* The key without a connection: the unit tests' only (inline: no warning in a build without them). */
static inline uint64_t created_key(uint64_t parent, uint32_t type, uint64_t macro) {
    return created_key_at(parent, type, macro, 0);
}
static uint64_t created_make_id(uint64_t tick, uint64_t key, uint32_t ordinal, uint32_t salt) {
    return CREATED_BIT | (tick << CREATED_TICK_SHIFT) |
           (lockstep_seed(CREATED_DOMAIN ^ 1, tick, key, ordinal, salt, 0) & CREATED_HASH_MASK);
}
static uint64_t created_text_hash(const char *text) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    for (; *text; text++) {
        hash ^= (unsigned char)*text;
        hash *= 0x100000001b3ULL;
    }
    return hash < 2 ? hash + 2 : hash; /* 0: no macro, 1: unreadable macro */
}
static void created_fold(uint64_t a, uint64_t b, uint64_t c) {
    const uint64_t words[3] = {a, b, c};
    const unsigned char *p = (const unsigned char *)words;
    for (unsigned i = 0; i < sizeof(words); i++) {
        created_digest ^= p[i];
        created_digest *= 0x100000001b3ULL;
    }
}

/* ---- The live table ---- */

/* A dense array plus two linear-probe indexes, at most half full. */
static unsigned created_home(uint64_t key) {
    return (unsigned)lockstep_mix(key) & (CREATED_INDEX - 1u);
}
static uint64_t created_index_key(unsigned position, int by_id) {
    return by_id ? created_live[position].created : created_live[position].runtime;
}
static unsigned created_index_slot(const uint32_t *index, int by_id, uint64_t key) {
    unsigned slot = created_home(key);
    while (index[slot] && created_index_key(index[slot] - 1u, by_id) != key) {
        slot = (slot + 1u) & (CREATED_INDEX - 1u);
    }
    return slot;
}
static void created_index_erase(uint32_t *index, int by_id, unsigned hole) {
    for (unsigned next = (hole + 1u) & (CREATED_INDEX - 1u); index[next];
         next = (next + 1u) & (CREATED_INDEX - 1u)) {
        unsigned home = created_home(created_index_key(index[next] - 1u, by_id));
        /* Shift back unless the entry's home lies cyclically in (hole,next]. */
        if (((next - home) & (CREATED_INDEX - 1u)) >= ((next - hole) & (CREATED_INDEX - 1u))) {
            index[hole] = index[next];
            hole = next;
        }
    }
    index[hole] = 0;
}
static uint64_t created_find_runtime(uint64_t runtime) {
    if (!created_by_runtime || !runtime) {
        return 0;
    }
    unsigned slot = created_index_slot(created_by_runtime, 0, runtime);
    return created_by_runtime[slot] ? created_live[created_by_runtime[slot] - 1u].created : 0;
}
static int created_find_runtime_pos(uint64_t runtime, unsigned *out_pos) {
    if (!created_by_runtime || !runtime) {
        return 0;
    }
    unsigned slot = created_index_slot(created_by_runtime, 0, runtime);
    if (!created_by_runtime[slot]) {
        return 0;
    }
    *out_pos = created_by_runtime[slot] - 1u;
    return 1;
}
static uint64_t created_find_id(uint64_t id) {
    if (!created_by_id || !id) {
        return 0;
    }
    unsigned slot = created_index_slot(created_by_id, 1, id);
    return created_by_id[slot] ? created_live[created_by_id[slot] - 1u].runtime : 0;
}
static int created_live_add(uint64_t runtime, uint64_t id, uint32_t tick) {
    if (created_live_count >= CREATED_LIVE) {
        return 0;
    }
    unsigned a = created_index_slot(created_by_runtime, 0, runtime),
             b = created_index_slot(created_by_id, 1, id);
    if (created_by_runtime[a] || created_by_id[b]) {
        return 0;
    }
    created_live[created_live_count] = (created_live_t){runtime, id, tick, 0};
    created_by_runtime[a] = created_by_id[b] = ++created_live_count;
    if (created_live_count > created_peak) {
        created_peak = created_live_count;
    }
    return 1;
}
static void created_live_remove(unsigned position) {
    created_index_erase(created_by_runtime, 0,
                        created_index_slot(created_by_runtime, 0, created_live[position].runtime));
    created_index_erase(created_by_id, 1,
                        created_index_slot(created_by_id, 1, created_live[position].created));
    unsigned last = --created_live_count;
    if (position == last) {
        return;
    }
    created_live[position] = created_live[last];
    created_by_runtime[created_index_slot(created_by_runtime, 0, created_live[position].runtime)] =
            position + 1u;
    created_by_id[created_index_slot(created_by_id, 1, created_live[position].created)] = position + 1u;
}
/* Portable lookups for captures and Lua. */
static uint64_t created_lookup(uint64_t runtime) {
    if (!created_enabled() || !runtime) {
        return 0;
    }
    AcquireSRWLockShared(&created_lock);
    uint64_t id = created_find_runtime(runtime);
    ReleaseSRWLockShared(&created_lock);
    return id;
}
static uint64_t created_runtime_of(uint64_t id) {
    if (!created_enabled() || !(id & CREATED_BIT)) {
        return 0;
    }
    AcquireSRWLockShared(&created_lock);
    uint64_t runtime = created_find_id(id);
    ReleaseSRWLockShared(&created_lock);
    return runtime;
}
#ifndef CREATED_OWN_PLATFORM
static uint64_t world_identity_portable(uint64_t runtime) {
    uint64_t saved = world_identity_lookup(runtime);
    return saved ? saved : created_lookup(runtime);
}
#endif

/* Per-frame maps, valid for the current stamp only (no clearing). */
static created_slot_t *created_map_slot(created_slot_t *map, uint64_t key) {
    unsigned slot = (unsigned)lockstep_mix(key ^ 0x9e3779b97f4a7c15ULL) & (CREATED_BATCH_MAP - 1u);
    while (map[slot].stamp == created_stamp && map[slot].key != key) {
        slot = (slot + 1u) & (CREATED_BATCH_MAP - 1u);
    }
    return &map[slot];
}
