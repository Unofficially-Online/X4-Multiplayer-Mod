/* Nav meshes, part: a build. */

/* ---- A build ---- */

/* X4's own build. */
static uint64_t nmesh_original(unsigned kind, void *cache, uint64_t id, void *params, void *original) {
    return kind == NMESH_K_GENERATE ? ((nmesh_generate_fn)original)(cache, id)
                                    : ((nmesh_regenerate_fn)original)(cache, id, params);
}
/* A box of the rebuild list (half extents at +0, centre at +0x10; the rebuild reads x and z of both) as x, z
 * bounds. */
static int nmesh_box(const unsigned char *box, float lo[2], float hi[2]) {
    float e[4], c[4];
    memcpy(e, box, 16);
    memcpy(c, box + 16, 16);
    lo[0] = c[0] - e[0];
    hi[0] = c[0] + e[0];
    lo[1] = c[2] - e[2];
    hi[1] = c[2] + e[2];
    return isfinite(lo[0]) && isfinite(hi[0]) && isfinite(lo[1]) && isfinite(hi[1]) && lo[0] <= hi[0] &&
           lo[1] <= hi[1];
}
/* 'async', a rebuild taken inside its join: every later list entry of the same ID merges into this one. Its
 * box becomes the union, written into the loop's copy the rebuild reads. The entries are unlinked and freed
 * as X4's unregister does. */
static void nmesh_coalesce(unsigned char *cache, uint64_t id, unsigned char *params) {
    nmesh_b.members = 0;
    if (!params || !nmesh_box(params, nmesh_b.lo[0], nmesh_b.hi[0])) {
        return;
    }
    nmesh_b.members = 1;
    if (!nmesh_model.coalesce) {
        return;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    EnterCriticalSection(lock);
    unsigned char *head = *(unsigned char **)(cache + NMESH_LIST),
                  *front = head ? *(unsigned char **)head : NULL;
    float lo[2] = {nmesh_b.lo[0][0], nmesh_b.lo[0][1]}, hi[2] = {nmesh_b.hi[0][0], nmesh_b.hi[0][1]};
    unsigned merged = 0;
    if (front && front != head && *(uint64_t *)(front + 0x10) == id) {
        for (unsigned char *node = *(unsigned char **)front, *next; node && node != head; node = next) {
            next = *(unsigned char **)node;
            if (*(uint64_t *)(node + 0x10) != id || nmesh_b.members >= NMESH_MEMBERS) {
                continue;
            }
            float l[2], h[2];
            if (!nmesh_box(node + 0x20, l, h)) {
                continue;
            }
            const unsigned m = nmesh_b.members++;
            nmesh_b.lo[m][0] = l[0];
            nmesh_b.lo[m][1] = l[1];
            nmesh_b.hi[m][0] = h[0];
            nmesh_b.hi[m][1] = h[1];
            for (unsigned a = 0; a < 2; a++) {
                if (l[a] < lo[a]) {
                    lo[a] = l[a];
                }
                if (h[a] > hi[a]) {
                    hi[a] = h[a];
                }
            }
            unsigned char *prev = *(unsigned char **)(node + 8);
            *(unsigned char **)prev = next;
            *(unsigned char **)(next + 8) = prev;
            --*(uint64_t *)(cache + NMESH_LIST_SIZE);
            nmesh_delete_call(node, 0x50);
            ++merged;
        }
    }
    LeaveCriticalSection(lock);
    if (!merged) {
        return;
    }
    /* The union: a little wider than the boxes (the tiles near one of them are what is built, site 7). */
    float e[4], c[4];
    memcpy(e, params, 16);
    memcpy(c, params + 16, 16);
    const float m0 = (hi[0] - lo[0]) * 1e-6f + 1e-3f, m1 = (hi[1] - lo[1]) * 1e-6f + 1e-3f;
    c[0] = (lo[0] + hi[0]) * 0.5f;
    e[0] = (hi[0] - lo[0]) * 0.5f + m0;
    c[2] = (lo[1] + hi[1]) * 0.5f;
    e[2] = (hi[1] - lo[1]) * 0.5f + m1;
    memcpy(params, e, 16);
    memcpy(params + 16, c, 16);
    nmesh_b.merged = merged;
    nmesh_merged += merged;
    ++nmesh_merges;
}
/* Sites 0 and 1, a build: it waits for a join (a busy ID for a later one), runs with the join's game time as
 * its TLS time and, in 'async', returns at its release. A NAV_MESH_ROW at the end. */
static uint64_t nmesh_run(unsigned kind, void *cache, uint64_t id, void *params, void *original,
                          nmesh_busy_fn busy) {
    if (!nmesh_lock_ready) {
        return nmesh_original(kind, cache, id, params, original);
    }
    EnterCriticalSection(&nmesh_lock);
    if (nmesh_pre_gate_locked()) {
        ++nmesh_pre_gate;
        LeaveCriticalSection(&nmesh_lock);
        return nmesh_original(kind, cache, id, params, original);
    }
    nmesh_held = 1;
    nmesh_held_id = id;
    nmesh_held_kind = kind;
    nmesh_held_busy = busy;
    nmesh_deferred = 0;
    nmesh_tstate = NS_BUILD_WAIT;
    int waited = 0;
    for (;;) {
        nmesh_wait_closed_locked(cache, &nmesh_waited, &waited);
        /* A busy ID would sleep in X4's build until a frame update clears it: it waits for a later join. */
        if (!nmesh_gated_mode() || !busy || !nmesh_joining || !busy(cache, id)) {
            break;
        }
        uint64_t seq = nmesh_join_seq;
        nmesh_deferred = 1;
        nmesh_deferred_seq = seq;
        ++nmesh_deferrals;
        nmesh_tstate = NS_DEFERRED;
        /* Until this join closes or the next opens (that one tries again), or the builds open for good. */
        while (nmesh_gated_mode() && !nmesh_closed && nmesh_joining && nmesh_join_seq == seq) {
            LeaveCriticalSection(&nmesh_lock);
            Sleep(1);
            EnterCriticalSection(&nmesh_lock);
        }
        nmesh_deferred = 0;
        nmesh_tstate = NS_BUILD_WAIT;
    }
    int joined = nmesh_gated_mode() && nmesh_joining;
    double time = nmesh_time;
    uint64_t tick = joined ? nmesh_join_tick : *(volatile uint64_t *)&stats.issued;
    nmesh_busy_now = 1;
    free(nmesh_b.tiles_held);
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    nmesh_b.active = 1;
    nmesh_b.cache = cache;
    nmesh_b.id = id;
    nmesh_b.kind = kind;
    nmesh_b.take = nmesh_b.release = nmesh_b.from = tick;
    nmesh_b.async = nmesh_mode == NMESH_ASYNC && joined;
    QueryPerformanceCounter(&nmesh_b.t0);
    nmesh_tstate = nmesh_b.async ? NS_SNAPSHOT : NS_RUN;
    if (nmesh_b.async) {
        ++nmesh_async_builds;
    }
    LeaveCriticalSection(&nmesh_lock);
    /* Whose mesh this is, for the receipt, inside the take's join: the object has the same key on every client and is
     * there on all or on none. At the release it may have ended, and how soon a dead object leaves X4's map (and the
     * created identities) is each PC's own matter. */
    nmesh_b.klass = WORLD_KEY_NONE;
    nmesh_b.here = 1;
    if (joined) {
        nmesh_b.key = world_identity_key(id, &nmesh_b.klass);
        nmesh_b.here = !nmesh_exists || nmesh_exists(id);
    }
    /* The rebuild's boxes (and 'async': the merge), inside the take's join. */
    if (kind == NMESH_K_REGENERATE && params) {
        if (nmesh_b.async) {
            nmesh_coalesce(cache, id, params);
        } else if (nmesh_box(params, nmesh_b.lo[0], nmesh_b.hi[0])) {
            nmesh_b.members = 1;
        }
    }
    unsigned char *tls = nmesh_tls ? nmesh_tls() : NULL;
    double saved = 0, seen = 0;
    if (tls) {
        memcpy(&saved, tls + NMESH_TLS_TIME, 8);
    }
    if (joined && tls) {
        memcpy(tls + NMESH_TLS_TIME, &time, 8);
    }
    if (tls) {
        memcpy(&seen, tls + NMESH_TLS_TIME, 8);
    }
    uint64_t result = nmesh_original(kind, cache, id, params, original);
    EnterCriticalSection(&nmesh_lock);
    nmesh_mark_ready();
    /* 'async': past its snapshot with no publish or event (an error, a reset): it returns at its release. */
    if (nmesh_b.async && nmesh_b.snapped && !nmesh_b.released) {
        nmesh_release_wait_locked(cache);
        nmesh_b.released = 1;
    }
    /* Held tiles without an event are dropped: the build lock is free and a reset may clear the records. */
    if (nmesh_b.nheld) {
        for (unsigned i = 0; i < nmesh_b.nheld; i++) {
            nmesh_free_call(nmesh_b.tiles_held[i].data);
        }
        nmesh_tiles_dropped += nmesh_b.nheld;
        nmesh_b.nheld = 0;
    }
    /* The release's join (or its take's). */
    const int released_in = nmesh_b.async && nmesh_gated_mode() && nmesh_joining;
    if (nmesh_b.async) {
        if (released_in) {
            tick = nmesh_join_tick;
            memcpy(&seen, &nmesh_b.release_time, 8);
            if (!nmesh_b.snapped) {
                memcpy(&seen, &time, 8);
            }
        } else {
            joined = 0;
        }
    }
    if (nmesh_b.is_cut) {
        nmesh_cut_id = id;
        ++nmesh_cuts;
    }
    nmesh_busy_now = 0;
    nmesh_held = 0;
    nmesh_deferred = 0;
    if (kind == NMESH_K_GENERATE) {
        ++nmesh_generated;
    } else {
        ++nmesh_regenerated;
    }
    const uint64_t us = nmesh_b.work_us;
    nmesh_build_us += us;
    if (us > nmesh_max_build_us) {
        nmesh_max_build_us = us;
    }
    if (joined) {
        ++nmesh_join_builds;
        if (tls) {
            ++nmesh_tls_set;
        } else {
            ++nmesh_tls_missing;
        }
        /* A zero-tile, zero-geometry no-op build changes nothing in the navmesh: log its row but do not
         * fold it into the NMESH_A1 receipt. */
        if (nmesh_b.tiles || nmesh_b.geoms) {
            if (nmesh_join_count >= NMESH_JOIN_MAX) {
                nmesh_fail("join_full");
            } else {
                nmesh_join_ids[nmesh_join_count] = id;
                nmesh_join_owned[nmesh_join_count] = (uint8_t)nmesh_b.owned;
                nmesh_join_keys[nmesh_join_count] = nmesh_b.key;
                nmesh_join_classes[nmesh_join_count] = (uint8_t)nmesh_b.klass;
                nmesh_join_here[nmesh_join_count] = nmesh_b.here != 0;
                nmesh_join_kinds[nmesh_join_count++] = (uint8_t)kind;
            }
        }
    } else {
        ++nmesh_free_builds;
    }
    uint64_t bits;
    memcpy(&bits, &seen, 8);
    LONG64 at = InterlockedIncrement64(&nmesh_rows) - 1;
    nmesh_ring[(uint64_t)at % NMESH_RING] = (nmesh_row){tick,
                                                        id,
                                                        us,
                                                        tls ? bits : 0,
                                                        nmesh_b.take,
                                                        nmesh_b.gather_us,
                                                        nmesh_b.prep_us,
                                                        nmesh_b.wait_us,
                                                        nmesh_b.stall_us,
                                                        nmesh_b.tiles,
                                                        nmesh_b.kept,
                                                        nmesh_b.skipped,
                                                        nmesh_b.geoms,
                                                        nmesh_b.est_us,
                                                        nmesh_b.k,
                                                        nmesh_b.merged,
                                                        nmesh_b.snap,
                                                        (uint8_t)kind,
                                                        (uint8_t)joined,
                                                        (uint8_t)nmesh_b.async};
    nmesh_b.active = 0;
    nmesh_tstate = NS_RUN;
    LeaveCriticalSection(&nmesh_lock);
    if (tls) {
        memcpy(tls + NMESH_TLS_TIME, &saved, 8);
    }
    return result;
}
/* Sites 0 and 1: the loop's two builds. */
static uint64_t nmesh_generate(void *cache, uint64_t id) {
    return nmesh_run(NMESH_K_GENERATE, cache, id, NULL, (void *)(X4P(NMESH_GENERATE)),
                     (nmesh_busy_fn)(void *)(X4P(NMESH_BUSY)));
}
static uint64_t nmesh_regenerate(void *cache, uint64_t id, void *params) {
    return nmesh_run(NMESH_K_REGENERATE, cache, id, params, (void *)(X4P(NMESH_REGENERATE)),
                     (nmesh_busy_fn)(void *)(X4P(NMESH_BUSY)));
}
