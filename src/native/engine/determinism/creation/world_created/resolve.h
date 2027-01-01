/* World created, part: the gate boundary: classify, retire, resolve, assign. */

/* ---- Boundary: class, macro and parent of a still-present object ---- */

static unsigned created_classify(uintptr_t vtable) {
    unsigned slot = (unsigned)lockstep_mix(vtable) & (CREATED_CLASS_CACHE - 1u);
    for (unsigned probe = 0; probe < CREATED_CLASS_CACHE;
         probe++, slot = (slot + 1u) & (CREATED_CLASS_CACHE - 1u)) {
        if (created_classes[slot].vtable == vtable) {
            return created_classes[slot].kind;
        }
        if (!created_classes[slot].vtable) {
            break;
        }
    }
    uint32_t words[8];
    unsigned kind = CREATED_KIND_OTHER;
    if (world_class_words(vtable, words) && world_class_has(words, 22)) {
        kind = CREATED_KIND_COMPONENT;
        for (unsigned i = 0; i < sizeof(created_excluded_classes) / sizeof(*created_excluded_classes); i++) {
            if (world_class_has(words, created_excluded_classes[i])) {
                kind = CREATED_KIND_EXCLUDED;
            }
        }
    }
    if (!created_classes[slot].vtable) {
        created_classes[slot] = (created_class_t){vtable, kind};
    }
    return kind;
}
#ifdef CREATED_OWN_PLATFORM
static int created_macro(const unsigned char *object, char name[96], uint64_t *hash);
#else
/* 1 named (hash of the name), 0 no macro (hash 0), -1 unreadable (hash 1).
 * U::Macro vtable 0x2ba5430, slot 18 0xefb10 returns the MSVC string +0x20. */
static int created_macro(const unsigned char *object, char name[96], uint64_t *hash) {
    unsigned char *macro = NULL;
    void *vtable = NULL, *getter = NULL;
    uint64_t length = 0, capacity = 0;
    const unsigned char *data;
    name[0] = 0;
    *hash = 1;
    if (!created_read(object + X4_OFF_COMPONENT_MACRO, &macro, 8)) {
        return -1;
    }
    if (!macro) {
        *hash = 0;
        return 0;
    }
    if (!created_read(macro, &vtable, 8) || vtable != X4P(X4_RVA_MACRO_VTABLE) ||
        !created_read((unsigned char *)vtable + 18 * 8, &getter, 8) || getter != X4P(0xefb10) ||
        !created_read(macro + X4_OFF_MACRO_NAME_LENGTH, &length, 8) || !length || length >= 96 ||
        !created_read(macro + X4_OFF_MACRO_NAME_CAPACITY, &capacity, 8) || capacity < length) {
        return -1;
    }
    data = macro + X4_OFF_MACRO_NAME;
    if (capacity >= 16 && (!created_read(data, &data, 8) || !data)) {
        return -1;
    }
    if (!created_read(data, name, (size_t)length)) {
        name[0] = 0;
        return -1;
    }
    name[length] = 0;
    for (uint64_t i = 0; i < length; i++) {
        char c = name[i];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_')) {
            name[0] = 0;
            return -1;
        }
    }
    *hash = created_text_hash(name);
    return 1;
}
#endif
#ifdef CREATED_OWN_PLATFORM
static uint64_t created_connection(const unsigned char *object);
#else
/* The name hash of the parent connection the object hangs on (X4 sets it at every parent change); 0 when
 * there is none or its name is not 1..95 bytes of [a-z0-9_]. Siblings of one macro on other connections get
 * other keys, so their IDs never depend on the order X4 made them in. */
static uint64_t created_connection(const unsigned char *object) {
    unsigned char *record = NULL;
    uint64_t length = 0, capacity = 0;
    const unsigned char *data;
    char name[96];
    if (!created_read(object + X4_OFF_COMPONENT_PARENT_CONNECTION, &record, 8) || !record ||
        !created_read(record + X4_OFF_CONNECTION_NAME + X4_OFF_STD_STRING_SIZE, &length, 8) || !length ||
        length >= sizeof(name) ||
        !created_read(record + X4_OFF_CONNECTION_NAME + X4_OFF_STD_STRING_CAPACITY, &capacity, 8) ||
        capacity < length) {
        return 0;
    }
    data = record + X4_OFF_CONNECTION_NAME;
    if (capacity >= 16 && (!created_read(data, &data, 8) || !data)) {
        return 0;
    }
    if (!created_read(data, name, (size_t)length)) {
        return 0;
    }
    name[length] = 0;
    for (uint64_t i = 0; i < length; i++) {
        char c = name[i];
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_')) {
            return 0;
        }
    }
    return created_text_hash(name);
}
#endif
static int created_present(world_hash_find_fn find, void *map, uint64_t runtime, unsigned char **out) {
    unsigned char *object = find(map, runtime, 4);
    uint64_t id = 0;
    if (out) {
        *out = object;
    }
    return object && created_read(object + 8, &id, 8) && id == runtime;
}
static void created_row(unsigned kind, uint32_t tick, uint64_t id, uint64_t parent, uint32_t type,
                        uint32_t ordinal, uint32_t thread, const unsigned char *object) {
    if (!created_ring || !InterlockedCompareExchange(&created_rows_armed, 0, 0)) {
        return;
    }
    LONG64 index = InterlockedCompareExchange64(&created_row_cursor, 0, 0);
    created_row_t *r = &created_ring[(uint64_t)index % CREATED_LOG];
    uint64_t ignored, number = 0;
    if (kind != CREATED_ROW_ASSIGN || !object || !created_read(object + 8, &number, 8)) {
        number = 0;
    }
    *r = (created_row_t){id, parent, number, kind, tick, type, ordinal, thread, {0}};
    if (object && created_macro(object, r->macro, &ignored) < 0) {
        strcpy(r->macro, "?");
    }
    InterlockedExchange64(&created_row_cursor, index + 1);
}

/* ---- Boundary: retire, resolve, assign ---- */

/* Event-driven O(1) retirement queue fed by runtime_ids/remove.h (exact C twin of Rust
 * world_created/frame_resolve.rs RemovedQueue): avoids linearly scanning all ~57k live created
 * identities every tick while retiring dead IDs in the exact same table order as created_sweep. */
#define CREATED_REMOVED_TRACKING 1
#define CREATED_REMOVED_CAP 8192u
#define CREATED_REMOVED_DEAD_MAX 64u
static SRWLOCK created_removed_lock = SRWLOCK_INIT;
static volatile LONG created_removed_armed;
static volatile LONG created_removed_full_sweep = 1;
static volatile LONG created_removed_hooked;
static unsigned created_removed_active;
static unsigned created_removed_count;
static int created_removed_overflow;
static uint64_t created_removed_banks[2][CREATED_REMOVED_CAP];

static void created_note_remove(uint64_t runtime) {
    if (!InterlockedCompareExchange(&created_removed_armed, 0, 0) || !runtime) {
        return;
    }
    AcquireSRWLockExclusive(&created_removed_lock);
    if (InterlockedCompareExchange(&created_removed_armed, 0, 0)) {
        if (created_removed_count < CREATED_REMOVED_CAP) {
            created_removed_banks[created_removed_active][created_removed_count++] = runtime;
        } else {
            created_removed_overflow = 1;
        }
    }
    ReleaseSRWLockExclusive(&created_removed_lock);
}
static void created_removed_set_hook(int on) {
    InterlockedExchange(&created_removed_hooked, on ? 1L : 0L);
    if (!on) {
        InterlockedExchange(&created_removed_full_sweep, 1L);
    }
}
static void created_removed_arm(void) {
    AcquireSRWLockExclusive(&created_removed_lock);
    created_removed_count = 0;
    created_removed_overflow = 0;
    InterlockedExchange(&created_removed_full_sweep, 1L);
    InterlockedExchange(&created_removed_armed, 1L);
    ReleaseSRWLockExclusive(&created_removed_lock);
}
static void created_removed_disarm(void) {
    InterlockedExchange(&created_removed_armed, 0L);
}
static void created_drain_removed(unsigned *bank_out, unsigned *count_out, int *overflow_out) {
    AcquireSRWLockExclusive(&created_removed_lock);
    unsigned bank = created_removed_active;
    *bank_out = bank;
    *count_out = created_removed_count;
    *overflow_out = created_removed_overflow;
    created_removed_active = 1u - bank;
    created_removed_count = 0;
    created_removed_overflow = 0;
    ReleaseSRWLockExclusive(&created_removed_lock);
}
static void created_retire_at(uint64_t tick, unsigned position) {
    created_fold(tick, created_live[position].created, 2);
    created_row(CREATED_ROW_RETIRE, (uint32_t)tick, created_live[position].created, 0, 0, 0, 0, NULL);
    ++created_retired;
    created_live_remove(position);
}

/* Destroyed identities leave the table; capture rows keep them as absent. The live objects are looked up a
 * batch at a time so the cache misses overlap; they are judged one by one in the table's order. */
#define CREATED_SWEEP_BATCH 16u
static void created_sweep(uint64_t tick, world_hash_find_fn find, void *map) {
    for (unsigned i = 0; i < created_live_count;) {
        unsigned char *object[CREATED_SWEEP_BATCH];
        unsigned n = created_live_count - i, k = 0;
        if (n > CREATED_SWEEP_BATCH) {
            n = CREATED_SWEEP_BATCH;
        }
        for (unsigned j = 0; j < n; j++) {
            object[j] = find(map, created_live[i + j].runtime, 4);
            if (object[j]) {
                __builtin_prefetch(object[j] + 8);
            }
        }
        for (; k < n; k++) {   /* created_present's answer */
            uint64_t id = 0;
            if (!object[k] || !created_read(object[k] + 8, &id, 8) || id != created_live[i + k].runtime) {
                break;
            }
        }
        i += k;
        if (k == n) {
            continue;
        }
        created_retire_at(tick, i);
    }
}
/* Retire `dead[0..count)` in exact ascending current table index order (bit-identical to created_sweep). */
static void created_retire_in_sweep_order(uint64_t tick, uint64_t *dead, unsigned count) {
    while (count > 0) {
        unsigned best_idx = 0;
        unsigned best_pos = UINT32_MAX;
        for (unsigned j = 0; j < count; j++) {
            unsigned pos = 0;
            if (created_find_runtime_pos(dead[j], &pos) && pos < best_pos) {
                best_pos = pos;
                best_idx = j;
            }
        }
        if (best_pos == UINT32_MAX) {
            break;
        }
        created_retire_at(tick, best_pos);
        --count;
        dead[best_idx] = dead[count];
    }
}
static void created_sweep_removed(uint64_t tick, world_hash_find_fn find, void *map, unsigned bank,
                                  unsigned removed_count) {
    if (!removed_count || !created_live_count) {
        return;
    }
    const uint64_t *ids = created_removed_banks[bank];
    uint64_t dead[CREATED_REMOVED_DEAD_MAX];
    unsigned dead_n = 0;
    for (unsigned k = 0; k < removed_count; k++) {
        uint64_t runtime = ids[k];
        unsigned pos = 0;
        if (!created_find_runtime_pos(runtime, &pos)) {
            continue;
        }
        int seen = 0;
        for (unsigned d = 0; d < dead_n; d++) {
            if (dead[d] == runtime) {
                seen = 1;
                break;
            }
        }
        if (seen || created_present(find, map, runtime, NULL)) {
            continue;
        }
        if (dead_n == CREATED_REMOVED_DEAD_MAX) {
            created_sweep(tick, find, map);
            return;
        }
        dead[dead_n++] = runtime;
    }
    if (dead_n == 1) {
        unsigned pos = 0;
        if (created_find_runtime_pos(dead[0], &pos)) {
            created_retire_at(tick, pos);
        }
    } else if (dead_n > 1) {
        created_retire_in_sweep_order(tick, dead, dead_n);
    }
}
/* 1 resolved into *parent, 0 waits for a parent pending in this frame. */
static int created_parent(const created_candidate_t *c, uint64_t *parent) {
    if (!c->parent_runtime) {
        *parent = 0;
        return 1;
    }
    if (c->parent_runtime != UINT64_MAX) {
        uint64_t id = world_identity_lookup(c->parent_runtime);
        if (!id) {
            id = created_find_runtime(c->parent_runtime);
        }
        if (id) {
            *parent = id;
            return 1;
        }
        created_slot_t *s = created_map_slot(created_parents, c->parent_runtime);
        if (s->stamp == created_stamp && !created_candidates[s->value].assigned) {
            return 0;
        }
    }
    *parent = CREATED_ORPHAN;
    ++created_orphans;
    return 1;
}
static int created_give(uint64_t tick, created_candidate_t *c, uint64_t parent) {
    uint64_t key = created_key_at(parent, c->type, c->macro, c->slot);
    created_slot_t *s = created_map_slot(created_ordinals, key);
    if (s->stamp != created_stamp) {
        s->key = key;
        s->value = 0;
        s->stamp = created_stamp;
    }
    uint32_t ordinal = s->value++;
    for (uint32_t salt = 0; salt < CREATED_SALTS; salt++) {
        uint64_t id = created_make_id(tick, key, ordinal, salt);
        if (created_find_id(id)) {
            ++created_rehash;
            continue;
        }
        if (!created_live_add(c->runtime, id, (uint32_t)tick)) {
            return created_fail("live_full");
        }
        c->created = id;
        c->assigned = 1;
        ++created_assigned;
        ++created_last_assigned;
        created_fold(tick, id, parent ^ ((uint64_t)c->type << 32) ^ ordinal);
        created_row(CREATED_ROW_ASSIGN, (uint32_t)tick, id, parent, c->type, ordinal, CREATED_MOVEWORKER,
                    (const unsigned char *)c->object);
        return 1;
    }
    return created_fail("collision");
}
static int created_resolve(uint64_t tick, const created_note_t *batch, unsigned count,
                           world_hash_find_fn find, void *map) {
    if (!++created_stamp) {
        memset(created_parents, 0, sizeof(*created_parents) * CREATED_BATCH_MAP);
        memset(created_ordinals, 0, sizeof(*created_ordinals) * CREATED_BATCH_MAP);
        created_stamp = 1;
    }
    unsigned n = 0;
    created_last_assigned = 0;
    for (unsigned i = 0; i < count; i++) {
        unsigned char *object = NULL, *parent = NULL;
        uintptr_t vtable = 0;
        uint64_t runtime = batch[i].runtime;
        if (!created_present(find, map, runtime, &object) || !created_read(object, &vtable, 8)) {
            ++created_transient;
            continue;
        }
        unsigned kind = created_classify(vtable);
        if (kind == CREATED_KIND_OTHER) {
            ++created_other;
            continue;
        }
        if (kind == CREATED_KIND_EXCLUDED) {
            ++created_excluded;
            continue;
        }
        if (world_identity_lookup(runtime)) {
            ++created_imported;
            continue;
        }
        if (created_find_runtime(runtime)) {
            ++created_duplicate;
            continue;
        }
        uint32_t type = CREATED_TYPE_OF(vtable);
        if (batch[i].thread != CREATED_MOVEWORKER) {
            if (batch[i].thread == CREATED_MAIN) {
                ++created_foreign_main;
            } else {
                ++created_foreign_other;
            }
            created_row(CREATED_ROW_FOREIGN, (uint32_t)tick, 0, 0, type, 0, batch[i].thread, object);
            continue;
        }
        if (n == CREATED_PENDING) {
            return created_fail("kept_full");
        }
        created_candidate_t *c = &created_candidates[n];
        char name[96];
        *c = (created_candidate_t){.runtime = runtime, .object = (uintptr_t)object, .type = type};
        c->slot = created_connection(object);
        if (c->slot) {
            ++created_connected;
        }
        if (created_macro(object, name, &c->macro) < 0) {
            ++created_macro_unknown;
        }
        if (!created_read(object + X4_OFF_COMPONENT_PARENT, &parent, 8)) {
            c->parent_runtime = UINT64_MAX;
        } else if (parent && (!created_read(parent + 8, &c->parent_runtime, 8) || !c->parent_runtime)) {
            c->parent_runtime = UINT64_MAX;
        }
        created_slot_t *s = created_map_slot(created_parents, runtime);
        if (s->stamp == created_stamp) {
            ++created_duplicate;
            continue;
        }
        s->key = runtime;
        s->value = n++;
        s->stamp = created_stamp;
    }
    /* Parents first, then creation order: every ordinal depends on the MoveWorker's order and the parent
     * links only, never on runtime IDs or addresses. */
    for (int progress = 1; progress;) {
        progress = 0;
        for (unsigned i = 0; i < n; i++) {
            created_candidate_t *c = &created_candidates[i];
            uint64_t parent;
            if (c->assigned || !created_parent(c, &parent)) {
                continue;
            }
            if (!created_give(tick, c, parent)) {
                return 0;
            }
            progress = 1;
        }
    }
    for (unsigned i = 0; i < n; i++) {
        if (!created_candidates[i].assigned) { /* parent cycle: not a tree */
            ++created_orphans;
            if (!created_give(tick, &created_candidates[i], CREATED_ORPHAN)) {
                return 0;
            }
        }
    }
    return 1;
}
/* Gate boundary, main thread, MoveWorker joined. tick = the frame just run. */
static int created_frame_with(uint64_t tick, world_hash_find_fn find, void *map) {
    if (!InterlockedCompareExchange(&created_recording, 0, 0)) {
        return 1;
    }
    if (InterlockedCompareExchange64(&created_failures, 0, 0)) {
        return 0;
    }
    if (tick > CREATED_TICK_LIMIT) {
        return created_fail("tick_range");
    }
    if (!map) {
        return created_fail("map");
    }
    AcquireSRWLockExclusive(&created_pending_lock);
    created_note_t *batch = created_pending;
    unsigned count = created_pending_count;
    created_pending = created_batch;
    created_batch = batch;
    unsigned room = created_pending_room;
    created_pending_room = created_batch_room;
    created_batch_room = room;
    created_pending_count = 0;
    ReleaseSRWLockExclusive(&created_pending_lock);
    if (count > created_most) {
        created_most = count;
        created_most_tick = tick;
    }
    if (InterlockedCompareExchange64(&created_pending_overflow, 0, 0)) {
        return created_fail("pending_overflow");
    }
    unsigned rem_bank = 0, rem_count = 0;
    int rem_overflow = 0;
    created_drain_removed(&rem_bank, &rem_count, &rem_overflow);
    AcquireSRWLockExclusive(&created_lock);
    uint64_t changes = created_assigned + created_retired;
    int need_full = !InterlockedCompareExchange(&created_removed_hooked, 0, 0) ||
                    !InterlockedCompareExchange(&created_removed_armed, 0, 0) ||
                    InterlockedExchange(&created_removed_full_sweep, 0) != 0 || rem_overflow;
    if (need_full) {
        created_sweep(tick, find, map);
    } else {
        created_sweep_removed(tick, find, map, rem_bank, rem_count);
    }
    int ok = created_resolve(tick, batch, count, find, map);
    /* Consumers that cache lookups (world_identity_generation) revalidate. */
    if (created_assigned + created_retired != changes) {
        InterlockedIncrement64(&world_created_generation);
    }
    ReleaseSRWLockExclusive(&created_lock);
    ++created_frames;
    created_last_tick = tick;
    if (ok) {
        created_stage = "frame";
    }
    return ok;
}
#ifndef CREATED_OWN_PLATFORM
static int created_frame(uint64_t tick) {
    return created_frame_with(tick, (world_hash_find_fn)(X4P(X4_RVA_UNIVERSE_ID_MAP_FIND)),
                              *(void **)(X4P(X4_RVA_UNIVERSE_ID_MAP)));
}
#endif
