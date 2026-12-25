/* Join IDs, kept C part: the hooks' test stand-ins, the stage setter, placing a saved object, the load list,
 * the replay, the saved MD cues, the routing of a shared allocation and the load's three hooks (TLS state,
 * X4's calls, the map's lock). Included by session/join/join_ids.h at this spot, and by join_ids/rust.h. */

static uint32_t join_ids_recycle_blocks;
static join_ids_insert_fn join_ids_insert_native; /* tests: replace the engine's */
static join_ids_ensure_fn join_ids_ensure_native;
static join_ids_attribute_fn join_ids_attribute_native;
static int join_ids_fail(const char *why) {
    join_ids_stage = why;
    return 0;
}

/* ---- Placing a saved object ---- */

/* Under the map's critical section: the object into its saved slot, if that slot is free for it;
 * 0 leaves the map as it was. */
static uint64_t join_ids_place(unsigned char *map, void *object, uint64_t saved) {
    const uint32_t slot = (uint32_t)saved & 0x1ffffffu, generation = (uint32_t)(saved >> 25);
    if (!slot || saved >> 41 || slot < rid_base || slot >= join_ids_want) {
        return 0;
    }
    unsigned entry;
    unsigned char *bucket = rid_bucket(map, slot, &entry);
    if (!bucket || rid_slot_used(map, slot) ||
        (rid_slot_generation(map, slot) != generation && !join_ids_recycle_blocks)) {
        return 0;
    }
    const uint64_t word = *rid_slot(map, slot);
    const uint32_t prev = (uint32_t)word, next = (uint32_t)(word >> 32);
    const volatile uint64_t *p = prev ? rid_slot(map, prev) : NULL, *q = next ? rid_slot(map, next) : NULL;
    if (prev ? (!p || rid_slot_used(map, prev) || (uint32_t)(*p >> 32) != slot)
             : *(volatile uint32_t *)(map + RID_F_HEAD) != slot) {
        return 0;
    }
    if (next ? (!q || rid_slot_used(map, next) || (uint32_t)*q != slot)
             : *(volatile uint32_t *)(map + RID_F_TAIL) != slot) {
        return 0;
    }
    struct {
        unsigned char *bucket;
        uint32_t entry, pad;
    } ref = {bucket, entry, 0};
    if (join_ids_recycle_blocks) {
        rid_slot_set_generation(map, slot, generation);
    }
    const uint64_t id =
            join_ids_insert_native
                    ? join_ids_insert_native(map, object, slot, &ref)
                    : ((join_ids_insert_fn)(void *)(X4P(JOIN_IDS_INSERT)))(map, object, slot, &ref);
    memcpy((unsigned char *)object + 8, &id, 8); /* as AssignNewID */
    return id;
}
static uint64_t join_ids_assign_load(void *object) {
    return rid_local_assign(&join_ids_list, object);
}
static uint64_t join_ids_assign_pinned(void *object) {
    unsigned char *map = rid_map();
    const uint64_t saved = join_ids_placing;
    join_ids_placing = 0;
    if (map) {
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
        EnterCriticalSection(lock);
        const uint64_t id = join_ids_place(map, object, saved);
        LeaveCriticalSection(lock);
        if (id) {
            InterlockedIncrement64(&join_ids_placed);
            join_rw_load_hit(object, id); /* the join's reference watch follows it in the load */
            return id;
        }
    }
    InterlockedIncrement64(&join_ids_refused);
    return join_ids_assign_load(object);
}
/* ---- Replay for objects rebuilt after the admission ---- */

/* Why a named ID can not be replayed (join_ids_replay_got[1], the ID in [0]). */
enum {
    JOIN_IDS_NO_SLOT = 1, /* no such slot of the shared list */
    JOIN_IDS_IN_USE,
    JOIN_IDS_AGE,   /* free, of another generation */
    JOIN_IDS_TWICE, /* named twice */
    JOIN_IDS_FREE   /* free on the session as well: no object of it can have this ID */
};
static int join_ids_named(const uint64_t *ids, unsigned n, uint32_t slot) {
    for (unsigned i = 0; i < n; i++) {
        if (((uint32_t)ids[i] & 0x1ffffffu) == slot) {
            return (int)i + 1;
        }
    }
    return 0;
}
/* With recycling the free slots are the session's, taken over at the admission (rrc_join_import): its list, in no
 * order, and the freed ones that still wait. 0: none of the n named slots is in either; else which one is, from 1 on.
 * Under the map's critical section. */
__attribute__((unused)) static int join_ids_spare(unsigned char *map, const uint64_t *ids, unsigned n) {
    int found = 0;
    for (uint32_t i = 0; i < rrc->pool_n && !found; i++) {
        found = join_ids_named(ids, n, rrc->pool[i].slot);
    }
    uint32_t left = *(volatile uint32_t *)(map + RID_F_FREE);
    for (uint32_t at = *(volatile uint32_t *)(map + RID_F_HEAD); at && !found; left--) {
        const volatile uint64_t *link = rid_slot(map, at);
        if (!left || !link) {
            return 1; /* no whole list: nothing is known to be the session's */
        }
        found = join_ids_named(ids, n, at);
        at = (uint32_t)(*link >> 32);
    }
    return found;
}

/* Objects the join save leaves out (the slots' virtual players) are rebuilt after the admission with the
 * session's IDs. The calling thread's next n shared allocations take those slots in order, from a private
 * list. */
/* The replay's state is the module's (session/join/join_ids.h, or join_ids/rust.h in Rust), its list
 * join_ids/c_shared.h's. */
static uint64_t join_ids_assign_replay(void *object) {
    unsigned char *map = rid_map();
    const created_assign_fn original = rid_assign_original();
    if (!map) {
        return original(object);
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    EnterCriticalSection(lock);
    uint64_t result;
    if (join_ids_replay_list.free && join_ids_replay_list.head) {
        rid_fields_t shared;
        rid_local_in(map, &join_ids_replay_list, &shared);
        result = original(object);
        rid_local_out(map, &join_ids_replay_list, &shared);
        /* The ID is the one AssignNewID stored at +8: the native returns no ID in rax. */
        uint64_t id = 0;
        (void)read_local((unsigned char *)object + 8, &id, 8);
        if (join_ids_replay_done < JOIN_IDS_REPLAY_MAX) {
            join_ids_replay_got[join_ids_replay_done] = id;
        }
        if (join_ids_replay_done < join_ids_replay_n && id != join_ids_replay_ids[join_ids_replay_done]) {
            ++join_ids_replay_wrong;
        }
        ++join_ids_replay_done;
    } else {
        result = original(object);
        ++join_ids_replay_other;
    } /* past the n: the shared head, counted against the replay */
    LeaveCriticalSection(lock);
    return result;
}
/* ---- Saved MD cues ---- */

/* A loaded cue's handler takes its ID before the import reads the cue's id, and that id is a save ordinal:
 * the package's CUEI maps it to the session's runtime ID, read from the import's frame by unwinding. */
#define JOIN_IDS_CUE_HANDLER 0xcaab18u /* AssignNewID returns here: the ScriptEventHandler constructor */
#define JOIN_IDS_CUE_IMPORT 0x11121d0u /* MD::Cue's import constructor */
#define JOIN_IDS_CUE_IMPORT_RET 0x1112253u /* its call of the handler constructor returns here */
#define JOIN_IDS_INT_ATTRIBUTE 0x125360u /* (node, key, fallback) -> the attribute as an integer */
static int join_cue_ids_on;
/* session/join/join.h: CUEI, the session's runtime ID of a save ordinal */
static uint64_t join_cuei_runtime(uint32_t ordinal);
static volatile LONG64 join_cue_ids_placed, join_cue_ids_refused, join_cue_ids_noid;
typedef uint32_t (*join_ids_int_fn)(void *node, uint32_t key, uint64_t fallback);
#ifndef RID_OWN_PLATFORM
static uint64_t join_cue_saved_native(void) {
    void *node = rid_frame_register(JOIN_IDS_CUE_IMPORT_RET, 1);
    return node ? ((join_ids_int_fn)(void *)(X4P(JOIN_IDS_INT_ATTRIBUTE)))(node, (uint32_t)JOIN_IDS_KEY, 0)
                : 0;
}
#else
static uint64_t join_cue_saved_native(void) {
    return 0;
}   /* the Linux gate: its own sites (not yet) */
#endif
static uint64_t (*join_cue_saved)(void) = join_cue_saved_native; /* tests replace it */
static int join_cue_ids_pins(void) {
    return hash_ok(X4P(JOIN_IDS_CUE_IMPORT), 131,
                   "84c25647e0e24d45d501acbbaee9422b070de8bed50e0b09be0147912f36baf0") &&
           hash_ok(X4P(JOIN_IDS_INT_ATTRIBUTE), 118,
                   "9d4f0736b1ef1a4c1e70683284d9ff0c8158080c25f3a2c9048e0ae19e3fbdb5");
}
static uint64_t join_cue_assign(void *object) {
    unsigned char *map = rid_map();
    const uint64_t saved = join_ids_placing;
    join_ids_placing = 0;
    if (map && saved) {
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
        EnterCriticalSection(lock);
        const uint64_t id = join_ids_place(map, object, saved);
        LeaveCriticalSection(lock);
        if (id) {
            InterlockedIncrement64(&join_cue_ids_placed);
            return id;
        }
    }
    InterlockedIncrement64(saved ? &join_cue_ids_refused : &join_cue_ids_noid);
    return join_ids_assign_load(object);
}

/* ---- Routing a shared allocation ---- */

/* rid_assign, a shared allocation: as before, while the joiner loads its saved slot or the load list, or a replay's slot. */
static created_assign_fn join_ids_route(created_assign_fn shared, uint32_t caller) {
    if (__atomic_load_n(&join_ids_replay_on, __ATOMIC_ACQUIRE) &&
        GetCurrentThreadId() == join_ids_replay_thread) {
        return join_ids_assign_replay;
    }
    if (join_ids_admit_load && join_ids_built) {
        return join_ids_assign_load; /* ATTN states at the admission (session/join/join_world.h) */
    }
    if (!__atomic_load_n(&join_ids_active, __ATOMIC_ACQUIRE)) {
        return shared;
    }
    if (join_cue_ids_on && caller == JOIN_IDS_CUE_HANDLER) {
        join_ids_placing = join_cuei_runtime((uint32_t)join_cue_saved());
        return join_cue_assign;
    }
    const unsigned kind = caller == JOIN_IDS_COMPONENT_A || caller == JOIN_IDS_COMPONENT_B
                                  ? JOIN_IDS_COMPONENT
                          : caller == JOIN_IDS_CONNECTION ? JOIN_IDS_CONN
                                                          : JOIN_IDS_NONE;
    if (kind && join_ids_pending.kind == kind) {
        join_ids_placing = join_ids_pending.saved;
        join_ids_pending.kind = JOIN_IDS_NONE;
        return join_ids_assign_pinned;
    }
    return join_ids_assign_load;
}

/* ---- The load's hooks ---- */

/* A node about to be made into a saved object: its id attribute is this thread's pending ID. */
static void join_ids_note(void *node, unsigned kind) {
    InterlockedIncrement64(kind == JOIN_IDS_COMPONENT ? &join_ids_nodes : &join_ids_conns);
    const void *fallback = X4P(JOIN_IDS_EMPTY);
    const void *text = join_ids_attribute_native ? join_ids_attribute_native(node, JOIN_IDS_KEY, fallback)
                                                 : ((join_ids_attribute_fn)(void *)(X4P(JOIN_IDS_ATTRIBUTE)))(
                                                           node, JOIN_IDS_KEY, fallback);
    uint64_t saved = 0;
    if (text && world_identity_parse((void *)text, &saved)) {
        join_ids_pending.saved = saved;
        join_ids_pending.kind = kind;
    } else {
        join_ids_pending.kind = JOIN_IDS_NONE;
        InterlockedIncrement64(&join_ids_noid);
    }
}
static __attribute__((noinline)) uint64_t join_ids_node_hook(void *node, uint64_t key, uint64_t a,
                                                             uint64_t b) {
    const uint64_t result = ((join_ids_node_fn)(void *)(X4P(JOIN_IDS_NODE_ENTRY)))(node, key, a, b);
    if (__atomic_load_n(&join_ids_active, __ATOMIC_ACQUIRE)) {
        const DWORD error = GetLastError();
        join_ids_note(node, JOIN_IDS_COMPONENT);
        SetLastError(error);
    }
    return result;
}
static __attribute__((noinline)) const void *join_ids_conn_hook(void *node, uint64_t key,
                                                                const void *fallback) {
    const void *result = ((join_ids_attribute_fn)(void *)(X4P(JOIN_IDS_ATTRIBUTE)))(node, key, fallback);
    if (__atomic_load_n(&join_ids_active, __ATOMIC_ACQUIRE)) {
        const DWORD error = GetLastError();
        join_ids_note(node, JOIN_IDS_CONN);
        SetLastError(error);
    }
    return result;
}
static __attribute__((noinline)) void *join_ids_made_hook(void *a, void *b, void *c, void *d) {
    void *result = ((join_ids_made_fn)(void *)(X4P(JOIN_IDS_MADE_ENTRY)))(a, b, c, d);
    join_ids_pending.kind = JOIN_IDS_NONE;
    return result;
}
/* The ID import of a saved object (world_identity_observe): its ID against the save's; whatever is still
 * pending is dropped. */
static void join_ids_imported(void *object, uint64_t saved) {
    if (!__atomic_load_n(&join_ids_active, __ATOMIC_ACQUIRE)) {
        return;
    }
    join_ids_pending.kind = JOIN_IDS_NONE;
    uint64_t runtime = 0;
    InterlockedIncrement64(read_local((unsigned char *)object + 8, &runtime, 8) && runtime == saved
                                   ? &join_ids_equal
                                   : &join_ids_other);
}
