/* Runtime IDs, part: seal, gate boundary, restore. */

/* ---- Seal, boundary, restore ---- */

/* The saved map and the load-created identities: order-independent, so table layout does not count. */
static void rid_map_fold(void) {
    rid_map_sum = rid_load_sum = 0;
    rid_map_min = UINT64_MAX;
    rid_map_max = 0;
    rid_map_count = rid_map_generations = rid_load_count = 0;
    memset(rid_buckets, 0, sizeof(rid_buckets));
    for (unsigned i = 0; world_identities && i < WORLD_IDENTITY_CAPACITY; i++) {
        const uint64_t runtime = world_identities[i].runtime, saved = world_identities[i].saved;
        if (!runtime) {
            continue;
        }
        const uint64_t h = lockstep_mix(saved * 0x9e3779b97f4a7c15ULL ^ runtime);
        rid_map_sum += h;
        ++rid_map_count;
        rid_buckets[(saved >> 15) % RID_BUCKETS] += (uint32_t)h;
        if (runtime < rid_map_min) {
            rid_map_min = runtime;
        }
        if (runtime > rid_map_max) {
            rid_map_max = runtime;
        }
        if (runtime >> 25) {
            ++rid_map_generations;
        }
    }
#ifndef RID_OWN_PLATFORM
    for (unsigned i = 0; created_live && i < created_live_count; i++) {
        rid_load_sum +=
                lockstep_mix(created_live[i].created * 0x9e3779b97f4a7c15ULL ^ created_live[i].runtime);
        ++rid_load_count;
    }
#endif
}
/* The list holds no slot below the agreed one and as many slots as the map says. */
static int rid_walk(unsigned char *map) {
    const rid_counts_t c = rid_counts(map);
    uint32_t at = c.head, seen = 0;
    rid_below_base = 0;
    for (; at && seen <= c.free; seen++) {
        const volatile uint64_t *p = rid_slot(map, at);
        if (!p) {
            return rid_fail("walk_slot");
        }
        if (at < rid_base) {
            ++rid_below_base;
        }
        at = (uint32_t)(*p >> 32);
    }
    if (seen != c.free) {
        return rid_fail("walk_count");
    }
    return rid_below_base ? rid_fail("below_base") : 1;
}
/* First live frame, main thread, after the identities are complete. */
static int rid_seal(void) {
    if (!rid_mode) {
        return 1;
    }
    rid_map_fold();
    int ok = !InterlockedCompareExchange64(&rid_failures, 0, 0);
    unsigned char *map = rid_map();
    if (map) {
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
        EnterCriticalSection(lock);
        rid_now = rid_counts(map);
        rid_next_id = rid_next(map);
        memcpy(rid_local_now, rid_local, sizeof(rid_local_now));
        if (rid_mode == RID_SET && ok) {
            ok = rid_walk(map);
        }
        if (rid_mode == RID_SET) {
            rid_limit_seal(rid_now.head);
            if (!rrc->on || rid_now.head > rid_high) {
                rid_high = rid_now.head;
            }
        }
        LeaveCriticalSection(lock);
    } else {
        ok = rid_fail("map");
    }
    if (ok) {
        rid_spares_free();
    }
    rid_sealed = 1;
    return ok;
}
/* Gate boundary (MoveWorker and passes joined): the ID the next allocation would get, the one thing clients
 * must share. */
static int rid_frame(uint64_t tick) {
    if (!rid_mode) {
        return 1;
    }
    unsigned char *map = rid_map();
    if (!map) {
        return rid_fail("map");
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    EnterCriticalSection(lock);
    if (rid_mode == RID_SET) {
        rid_free_close(tick);
        if (!rrc_frame(rrc, map, tick)) {
            rid_fail(rrc->stage);
        }
    }
    rid_now = rid_counts(map);
    rid_next_id = rid_next(map);
    memcpy(rid_local_now, rid_local, sizeof(rid_local_now));
    if (rid_now.head > rid_high) {
        rid_high = rid_now.head;
    }
    LeaveCriticalSection(lock);
    rid_digest = lockstep_mix(lockstep_mix(rid_digest ^ tick) ^ rid_next_id);
    ++rid_frames_done;
    rid_row_close(tick, rid_next_id);
    rid_remove_frame(tick + 1u);
#ifndef RID_OWN_PLATFORM
    if (!glocal_frame()) {
        rid_fail(glocal_stage);
    }
#endif
    if (rid_mode == RID_SET && rid_high && rid_high > rid_limit) {
        rid_fail("ids_exhausted");
    }
    return !InterlockedCompareExchange64(&rid_failures, 0, 0);
}
static void rid_restore(void) {
    if (rid_again_on && rid_mode == RID_SET && rid_map()) {
        unsigned char *map = rid_map();
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
        EnterCriticalSection(lock);
        rid_give_low(map);
        LeaveCriticalSection(lock);
    }
    InterlockedExchange(&rid_active, 0);
    if (rid_installed && rid_swap(rid_patched_word, rid_original_word)) {
        rid_installed = 0;
        rid_restored = 1;
#ifdef CREATED_REMOVED_TRACKING
        created_removed_set_hook(0);
#endif
    }
}
