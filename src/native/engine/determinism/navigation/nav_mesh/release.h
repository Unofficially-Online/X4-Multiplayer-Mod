/* Nav meshes, part: tiles, publish and event at the release. */

/* ---- Tiles, publish and event at the release ---- */

/* 'async', a rebuild with merged boxes: only the tiles within a tile's width of one of the boxes (the tile's
 * bounds and size from rcConfig), a superset of what each box's own rebuild builds. */
static int nmesh_tile_wanted(const unsigned char *rc) {
    if (nmesh_b.members <= 1 || !rc) {
        return 1;
    }
    float bmin[3], bmax[3], cs = 0;
    int ts = 0;
    memcpy(bmin, rc + X4_OFF_RECAST_CONFIG_BMIN, 12);
    memcpy(bmax, rc + X4_OFF_RECAST_CONFIG_BMAX, 12);
    memcpy(&ts, rc + 8, 4);
    memcpy(&cs, rc + 0x10, 4);
    const float tw = (float)ts * cs;
    if (!(tw > 0) || !isfinite(tw)) {
        return 1;
    }
    for (unsigned m = 0; m < nmesh_b.members; m++) {
        if (bmax[0] >= nmesh_b.lo[m][0] - tw && bmin[0] <= nmesh_b.hi[m][0] + tw &&
            bmax[2] >= nmesh_b.lo[m][1] - tw && bmin[2] <= nmesh_b.hi[m][1] + tw) {
            return 1;
        }
    }
    return 0;
}
/* The join has this PC's own plan left off: it gets no tile any more (owned.h). The cache's thread. */
static int nmesh_cuts_tile(int rebuild) {
    EnterCriticalSection(&nmesh_lock);
    nmesh_b.is_cut |= nmesh_b.is_left && !rebuild;
    const int is_cut = nmesh_b.is_cut;
    LeaveCriticalSection(&nmesh_lock);
    return is_cut;
}
/* Sites 6 and 7: a tile. In 'async' a merged rebuild skips the tiles far from its boxes, and a rebuild holds
 * the tiles it made until its release. */
static void *nmesh_tile_common(int x, int z, void *a3, int *size, void *parts, void *rc, void *a7, void *a8,
                               void *a9, int rebuild) {
    if (!nmesh_b.active) {
        return nmesh_tile_call(x, z, a3, size, parts, rc, a7, a8, a9);
    }
    if (!nmesh_b.tiled) {
        nmesh_b.tiled = 1;
        if (nmesh_b.gather_end.QuadPart) {
            nmesh_b.prep_us = nmesh_us_since(nmesh_b.gather_end);
        }
    }
    if (nmesh_cuts_tile(rebuild) || (rebuild && nmesh_b.async && !nmesh_tile_wanted(rc))) {
        ++nmesh_b.skipped;
        return NULL;
    }
    void *data = nmesh_tile_call(x, z, a3, size, parts, rc, a7, a8, a9);
    ++nmesh_b.tiles;
    if (!rebuild || !nmesh_b.async || !data || !nmesh_b.snapped) {
        return data;
    }
    /* Held until the release: the rebuild sees no tile and swaps nothing. */
    if (nmesh_b.nheld == nmesh_b.held_cap) {
        unsigned cap = nmesh_b.held_cap ? nmesh_b.held_cap * 2u : 64u;
        nmesh_tile *grown = realloc(nmesh_b.tiles_held, (size_t)cap * sizeof(*grown));
        if (!grown) {
            nmesh_fail("tiles");
            return data;
        } /* swapped now; the module stops at the next tick */
        nmesh_b.tiles_held = grown;
        nmesh_b.held_cap = cap;
    }
    nmesh_b.tiles_held[nmesh_b.nheld++] = (nmesh_tile){x, z, size ? *size : 0, data};
    ++nmesh_b.kept;
    return NULL;
}
static void *nmesh_tile_generate(int x, int z, void *a3, int *size, void *parts, void *rc, void *a7, void *a8,
                                 void *a9) {
    return nmesh_tile_common(x, z, a3, size, parts, rc, a7, a8, a9, 0);
}
static void *nmesh_tile_rebuild(int x, int z, void *a3, int *size, void *parts, void *rc, void *a7, void *a8,
                                void *a9) {
    return nmesh_tile_common(x, z, a3, size, parts, rc, a7, a8, a9, 1);
}
/* The ID's record in the published map (under its lock, as the rebuild finds it). */
static unsigned char *nmesh_map_find(unsigned char *cache, uint64_t id) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_MAP_LOCK);
    EnterCriticalSection(lock);
    unsigned char *head = cache + NMESH_MAP, *node = *(unsigned char **)(head + 8), *best = head,
                  *record = NULL;
    while (node) {
        if (*(uint64_t *)(node + 0x20) < id) {
            node = *(unsigned char **)(node + 0x10);
        } else {
            best = node;
            node = *(unsigned char **)(node + 8);
        }
    }
    if (best != head && *(uint64_t *)(best + 0x20) <= id) {
        record = *(unsigned char **)(best + X4_OFF_X4_TREE_NODE_VALUE);
    }
    LeaveCriticalSection(lock);
    return record;
}
/* At the release: the held tiles into the navmesh the map holds now, in X4's order and calls, under the
 * record's lock. */
static void nmesh_swap_held(void) {
    if (!nmesh_b.nheld) {
        return;
    }
    unsigned char *record = nmesh_b.cache ? nmesh_map_find(nmesh_b.cache, nmesh_b.id) : NULL;
    void *navmesh = record ? *(void **)record : NULL;
    if (navmesh) {
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(record + NMESH_RECORD_LOCK);
        EnterCriticalSection(lock);
        for (unsigned i = 0; i < nmesh_b.nheld; i++) {
            const nmesh_tile *t = &nmesh_b.tiles_held[i];
            nmesh_tile_remove_call(navmesh, nmesh_tile_ref_call(navmesh, t->x, t->z));
            if (nmesh_tile_add_call(navmesh, t->data, t->size) & X4_DETOUR_NAV_MESH_STATUS_FAILURE) {
                nmesh_free_call(t->data);
                ++nmesh_tiles_failed;
            } else {
                ++nmesh_tiles_swapped;
            }
        }
        LeaveCriticalSection(lock);
    } else {
        for (unsigned i = 0; i < nmesh_b.nheld; i++) {
            nmesh_free_call(nmesh_b.tiles_held[i].data);
        }
        nmesh_tiles_dropped += nmesh_b.nheld;
    }
    nmesh_b.nheld = 0;
}
/* The builder thread's TLS game time. */
static void nmesh_tls_time(double time) {
    unsigned char *tls = nmesh_tls ? nmesh_tls() : NULL;
    if (tls) {
        memcpy(tls + NMESH_TLS_TIME, &time, 8);
    }
}
/* The build's work is done: its time since the take. */
static void nmesh_mark_ready(void) {
    if (!nmesh_b.work_us && nmesh_b.t0.QuadPart) {
        nmesh_b.work_us = nmesh_us_since(nmesh_b.t0);
    }
}
/* Site 5: the generate's publish, at its release in 'async' (the record's time and the event's are the
 * release's). One that was left off goes to nobody: X4 frees the plan of an ID that nobody wants there, and tells no one. */
static uint64_t nmesh_publish(void *cache, uint64_t id, void *record) {
    if (!nmesh_lock_ready) {
        return nmesh_publish_call(cache, id, record);
    }
    nmesh_slow_down();
    EnterCriticalSection(&nmesh_lock);
    const int gate = nmesh_b.active && nmesh_b.async && nmesh_b.snapped && !nmesh_b.released;
    const int is_cut = nmesh_b.active && nmesh_b.is_cut;
    int in = 0;
    double time = 0;
    if (gate) {
        nmesh_mark_ready();
        in = nmesh_release_wait_locked(cache);
        time = nmesh_time;
    }
    LeaveCriticalSection(&nmesh_lock);
    if (in) {
        if (record) {
            memcpy((unsigned char *)record + NMESH_RECORD_TIME, &time, 8);
        }
        nmesh_tls_time(time);
    }
    uint64_t r = nmesh_publish_call(cache, is_cut ? 0 : id, record);
    if (gate) {
        EnterCriticalSection(&nmesh_lock);
        nmesh_b.released = 1;
        LeaveCriticalSection(&nmesh_lock);
    }
    return r;
}
/* Site 8: the rebuild's event, at its release in 'async': first the held tiles, then the event at the
 * release's time. */
static uint64_t nmesh_post(void *object, void *event, double time) {
    if (!nmesh_lock_ready) {
        return nmesh_post_call(object, event, time);
    }
    if (nmesh_b.kind == NMESH_K_REGENERATE) {
        nmesh_slow_down();
    }
    EnterCriticalSection(&nmesh_lock);
    const int gate = nmesh_b.active && nmesh_b.async && nmesh_b.snapped && !nmesh_b.released &&
                     nmesh_b.kind == NMESH_K_REGENERATE;
    int in = 0;
    double at = 0;
    if (gate) {
        nmesh_mark_ready();
        in = nmesh_release_wait_locked(nmesh_b.cache);
        at = nmesh_time;
    }
    LeaveCriticalSection(&nmesh_lock);
    if (gate) {
        nmesh_swap_held();
    }
    if (in) {
        time = at;
        nmesh_tls_time(at);
    }
    uint64_t r = nmesh_post_call(object, event, time);
    if (gate) {
        EnterCriticalSection(&nmesh_lock);
        nmesh_b.released = 1;
        LeaveCriticalSection(&nmesh_lock);
    }
    return r;
}
/* A plan the session had at the join and this joiner built again in its catch-up; never one of an object without a
 * portable key, since all of those share one term. */
static int nmesh_slots_known(uint64_t id) {
    if (!nmesh_nskip || nmesh_join_tick > nmesh_skip_until) {
        return 0;
    }
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t key = world_identity_key(id, &klass);
    if (klass == WORLD_KEY_NONE) {
        return 0;
    }
    const int64_t k = nmesh_term_find(
            nmesh_skip, nmesh_nskip,
            nmesh_fnv(nmesh_fnv(nmesh_fnv(0xcbf29ce484222325ull, key), klass), NMESH_K_GENERATE));
    return k >= 0 && nmesh_skip_used[k] == NMESH_SKIP_BUILT;
}
/* Sites 11 to 16: the interior tells the scripts that its floor plan is there, and X4's mission script puts people on it.
 * In the session that was long ago and nothing comes now, so a joiner's catch-up sends none either. Only scripts listen:
 * the interior's own update (0x6b8850) follows the posts as before.
 * Where a sector is everybody's and others play the event is kept back until every PC has the plan, and all let X4 post it in one
 * step (perf/sector_owner/rooms_ready.rs): the plans are not let out in one step where not every PC has the same ones waiting. */
static uint64_t nmesh_slots_post(void *object, void *event, double time, unsigned char at_once) {
    uint64_t id = 0;
    if (event && nmesh_nskip && !((unsigned char *)event)[NMESH_SLOTS_AGAIN]) {
        memcpy(&id, (unsigned char *)event + NMESH_SLOTS_OWNER, 8);
    }
    if (id && nmesh_slots_known(id)) {
        ++nmesh_slots_quiet;
        (**(void *(***)(void *, unsigned))event)(event, 1); /* its deleting destructor, as X4 frees one */
        return 0;
    }
    if (nmesh_slots_kept && object && event && nmesh_slots_kept((uintptr_t)object, (uintptr_t)event)) {
        return 0;
    }
    return nmesh_slots_post_call(object, event, time, at_once);
}
