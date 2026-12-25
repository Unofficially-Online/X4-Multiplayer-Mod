/* Join part: the joiner's ID map, the import observer and its refusals.
 * Included by session/join/join.h only. */

#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
/* ---- The joiner's ID map ---- */

static uint32_t join_idmap_slot(uint64_t runtime) {
    return (uint32_t)(lockstep_mix(runtime) & join_rx.idmap_mask);
}
static int join_idmap_build(void) {
    uint32_t size = 1u << JOIN_IDMAP_BITS;
    while (size < join_rx.t.nids * 2u && size < (1u << 26)) {
        size <<= 1;
    }
    join_rx.idmap =
            VirtualAlloc(NULL, (size_t)size * sizeof(join_id_rec), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!join_rx.idmap) {
        return 0;
    }
    join_rx.idmap_mask = size - 1u;
    for (uint32_t i = 0; i < join_rx.t.nids; i++) {
        const join_id_rec *r = &join_rx.t.ids[i];
        if (!r->runtime) {
            return 0;
        }
        for (uint32_t s = join_idmap_slot(r->runtime), n = 0;; s = (s + 1u) & join_rx.idmap_mask, n++) {
            if (n > join_rx.idmap_mask) {
                return 0;
            }
            if (!join_rx.idmap[s].runtime) {
                join_rx.idmap[s] = *r;
                break;
            }
            if (join_rx.idmap[s].runtime == r->runtime) {
                return 0;
            }
        }
    }
    return 1;
}
static const join_id_rec *join_idmap_find(uint64_t runtime) {
    if (!join_rx.idmap || !runtime) {
        return NULL;
    }
    for (uint32_t s = join_idmap_slot(runtime), n = 0; n <= join_rx.idmap_mask;
         s = (s + 1u) & join_rx.idmap_mask, n++) {
        if (!join_rx.idmap[s].runtime) {
            return NULL;
        }
        if (join_rx.idmap[s].runtime == runtime) {
            return &join_rx.idmap[s];
        }
    }
    return NULL;
}
static int join_import_active(void) {
    return join_rx.loaded && !join_rx.admitted;
}

/* ---- The import observer ---- */

/* The runtime IDs of imported objects without a portable ID in the package, an insert-only set. The
 * admission's created_extra tells which of the joiner's own created identities its load made from the
 * save. */
static uint32_t join_unmapped_slot(uint64_t runtime) {
    return (uint32_t)(lockstep_mix(runtime) & (JOIN_UNMAPPED_SET - 1u));
}
static void join_unmapped_note(uint64_t runtime) {
    if (!runtime) {
        return;
    }
    for (uint32_t s = join_unmapped_slot(runtime), n = 0; n < JOIN_UNMAPPED_SET / 2;
         s = (s + 1u) & (JOIN_UNMAPPED_SET - 1u), n++) {
        LONG64 prior = InterlockedCompareExchange64(&join_rx.unmapped_ids[s], (LONG64)runtime, 0);
        if (!prior || (uint64_t)prior == runtime) {
            return;
        }
    }
    InterlockedIncrement64(&join_rx.unmapped_set_full);
}
static int join_unmapped_has(uint64_t runtime) {
    for (uint32_t s = join_unmapped_slot(runtime), n = 0; runtime && n < JOIN_UNMAPPED_SET / 2;
         s = (s + 1u) & (JOIN_UNMAPPED_SET - 1u), n++) {
        uint64_t v = (uint64_t)join_rx.unmapped_ids[s];
        if (!v) {
            return 0;
        }
        if (v == runtime) {
            return 1;
        }
    }
    return 0;
}
/* An object without a portable ID (a shot, an impact effect) is named in the package by the session's runtime
 * ID, its ID in the join save. A shot keeps that ID where join_ids.h places it, an effect gets another. For
 * each imported source the package names so in an event due at T, both IDs are kept; the repost asks with the
 * session's (join_bootev_session_keep). */
static int join_evqt_runtime_named(uint64_t saved, double now);
static void join_named_note(uint64_t runtime, uint64_t saved) {
    double now;
    memcpy(&now, &join_rx.t.gate.game, 8);
    if (!runtime || !join_evqt_runtime_named(saved, now)) {
        return;
    }
    for (uint32_t s = join_unmapped_slot(runtime), n = 0; n < JOIN_UNMAPPED_SET / 2;
         s = (s + 1u) & (JOIN_UNMAPPED_SET - 1u), n++) {
        LONG64 prior = InterlockedCompareExchange64(&join_rx.named_ids[s], (LONG64)runtime, 0);
        if (!prior || (uint64_t)prior == runtime) {
            join_rx.named_saved[s] = saved;
            if (!prior) {
                InterlockedIncrement64(&join_rx.named_found);
            }
            return;
        }
    }
    InterlockedIncrement64(&join_rx.unmapped_set_full);
}
/* The session's runtime ID of a noted source, 0 for any other. */
static uint64_t join_named_saved(uint64_t runtime) {
    for (uint32_t s = join_unmapped_slot(runtime), n = 0; runtime && n < JOIN_UNMAPPED_SET / 2;
         s = (s + 1u) & (JOIN_UNMAPPED_SET - 1u), n++) {
        uint64_t v = (uint64_t)join_rx.named_ids[s];
        if (!v) {
            return 0;
        }
        if (v == runtime) {
            return join_rx.named_saved[s];
        }
    }
    return 0;
}
static void join_jobe_hold(void);
/* Every boot frame before the admission (main thread). Holding the job switch and the engine's running flag
 * off here would keep JobEngine::Init from running its job pass; that hold is off, jobs.h holds Init's spawns
 * instead. */
static int join_boot_job_hold; /* off: holding all of Init made the first pass spawn objects apart */
static void join_boot_frame(void) {
    if (join_boot_job_hold && join_rx.loaded && !join_rx.admitted && join_rx.t.version >= 13 &&
        join_rx.t.njobe) {
        join_jobe_hold();
    }
}

/* world_identity_observe during the joiner's load: the save's ID, a saver's runtime ID, to the session's
 * portable key. 0: record *portable as the saved ID; 1: a created identity, entered here; 2: unmapped. */

static int join_import(uint64_t saved, uint64_t runtime, uint64_t *portable) {
    InterlockedIncrement64(&join_rx.imported);
    if (join_boot_job_hold && join_rx.t.version >= 13 && join_rx.t.njobe) {
        join_jobe_hold(); /* off: see join_boot_frame */
    }
    const join_id_rec *r = join_idmap_find(saved);
    if (!r) {
        InterlockedIncrement64(&join_rx.unmapped);
        join_unmapped_note(runtime);
        join_named_note(runtime, saved);
        return 2;
    }
    if (r->klass == WORLD_KEY_SAVED) {
        *portable = r->portable;
        InterlockedIncrement64(&join_rx.mapped_saved);
        return 0;
    }
    int ok = 0;
    if (created_enabled() && created_live && created_by_runtime && created_by_id) {
        AcquireSRWLockExclusive(&created_lock);
        ok = created_live_add(runtime, r->portable, (uint32_t)((r->portable >> 40) & 0x7fffffu));
        ReleaseSRWLockExclusive(&created_lock);
        if (ok) {
            InterlockedIncrement64(&world_created_generation);
        }
    }
    if (ok) {
        InterlockedIncrement64(&join_rx.mapped_created);
    } else {
        InterlockedIncrement64(&join_rx.created_failures);
    }
    return 1;
}

/* ---- The joiner's refusals ---- */

/* Saved-ID keys of this client's own configuration against the package. The import keys every object of the
 * join save by the session's portable ID, so a saved ID this client is configured with names the session's
 * object. The fixture's twelve must be saved identities of the package, and the session must be past tick 4,
 * when every client has enrolled them. Boot binds that only the snapshot's tick 0 can satisfy refuse. 1 with
 * why set. */
static int join_config_refused(const join_tables *t, char *why, size_t cap) {
    /* native_gate_join_probe_roles: the package's AGCB probe order and this client agree */
    if (t->nagcb && !!(t->flags & JOIN_FLAG_PROBE_ROLES) != join_probe_roles_on) {
        snprintf(why, cap, "probe_roles");
        return 1;
    }
    /* native_gate_join_forced_ref: the package's ROUTE heads and this client agree */
    if (t->nroute && !!(t->route[0].flags & JOIN_ROUTE_FORCED) != join_forced_ref_on) {
        snprintf(why, cap, "forced_ref");
        return 1;
    }
    /* native_gate_join_storage_ticks: the package's ANIT storage payloads and this client agree; the switch
     * needs the join IDs and ANIT */
    if (!!(t->flags & JOIN_FLAG_STORAGE_TICKS) != join_storage_ticks_on ||
        (join_storage_ticks_on && (!join_ids_on || !join_anit_on))) {
        snprintf(why, cap, "storage_ticks");
        return 1;
    }
    /* native_gate_join_fence_ticks: the package's ANIT payloads and this client agree */
    if (!!(t->flags & JOIN_FLAG_FENCE_TICKS) != join_fence_ticks_on) {
        snprintf(why, cap, "fence_ticks");
        return 1;
    }
    if (!snapshot_configured) {
        return 0;
    }
    if (t->gate.tick < 4) {
        snprintf(why, cap, "fixture_early:%llu", (unsigned long long)t->gate.tick);
        return 1;
    }
    for (unsigned a = 0; a < 12; a++) {
        int found = 0;
        for (uint32_t i = 0; i < t->nids && !found; i++) {
            found = t->ids[i].klass == WORLD_KEY_SAVED && t->ids[i].portable == snapshot_actors[a].saved;
        }
        if (!found) {
            snprintf(why, cap, "fixture_unmapped:%016llx", (unsigned long long)snapshot_actors[a].saved);
            return 1;
        }
    }
    /* The session's view of each actor at T: the joiner binds what the session's gate saw
     * (session/snapshot_fixture.h). */
    if (!join_fixture_any(&t->gate)) {
        snprintf(why, cap, "fixture_view_missing");
        return 1;
    }
    for (unsigned a = 0; a < 12; a++) {
        unsigned v = t->gate.fixture[a];
        if (v != SNAPSHOT_VIEW_NAV && v != SNAPSHOT_VIEW_DRIFT && v != SNAPSHOT_VIEW_BARE) {
            snprintf(why, cap, "fixture_view:%u:%s", a + 1, snapshot_view_name(v));
            return 1;
        }
    }
    return 0;
}
/* gate.join_unpaired(i): the i-th unpaired sample row of the admission (1-based), NULL past the last. */
static const char *join_unpaired_row(unsigned i) {
    return i >= 1 && i <= join_rx.nrows ? join_rx.rows[i - 1] : NULL;
}
/* A version 1 package carries no HEALTH or POSE, a version 2 one no SHIELD, NAV, ATTN or KEYS: a strict
 * joiner refuses both, a report joiner admits them and counts nothing there. */
static int join_version_refused(const join_tables *t, int mode) {
    return t->version < JOIN_PACKAGE_VERSION && mode == JOIN_STRICT;
}
static const char *join_version_name(uint32_t version) {
    return version < 2    ? "package_v1"
           : version < 3  ? "package_v2"
           : version < 4  ? "package_v3"
           : version < 5  ? "package_v4"
           : version < 6  ? "package_v5"
           : version < 7  ? "package_v6"
           : version < 8  ? "package_v7"
           : version < 9  ? "package_v8"
           : version < 10 ? "package_v9"
           : version < 11 ? "package_v10"
           : version < 12 ? "package_v11"
                          : "package_v12";
}
#endif /* X4MP_RUST_JOIN */
