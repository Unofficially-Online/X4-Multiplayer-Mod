/* Tempzone order, kept C until a later part: the region record (native_gate_tempzone_record).
 * Included by the C module (determinism/navigation/tempzone_order.h) and by the Rust shell (rust.h). */

/* ---- The region record (native_gate_tempzone_record) ---- */

/* A create=1 request of code off the MoveWorker and the main thread (the region pass's cell generation) is
 * answered from the simulation, never from the published view. In the synced region pass: 1. the live zone at
 * the cell centre (FindZoneAt), 2. else the zone the region made for this cell that is not in its sector yet,
 * 3. else a new zone from X4's creator, recorded. A request outside the synced pass, or whose park was not
 * seen in time, takes the old way and is counted (rec_unsynced=, rec_timeout=) and rowed. A request without
 * a sector ID or position, a creator without a zone, or a full record fails closed (stage record_*). */
static int tz_record_synced(void) {
    return tz_record_synced_override ? tz_record_synced_override() : tz_record_platform_synced();
}
static void tz_record_enter(void) {
    while (InterlockedCompareExchange(&tz_record_lock, 1, 0)) {
    }
}
static void tz_record_leave(void) {
    InterlockedExchange(&tz_record_lock, 0);
}
static void tz_record_fail(const char *why) {
    tz_stage = why;
    InterlockedIncrement64(&tz_failures);
}
static unsigned tz_record_home(uint64_t sector, const uint32_t position[3]) {
    uint64_t h = lockstep_mix(sector ^ 0x58344c545a524543ULL); /* "X4LTZREC" */
    h = lockstep_mix(h ^ ((uint64_t)position[0] << 32 | position[1]));
    h = lockstep_mix(h ^ position[2]);
    return (unsigned)(h & (TZ_RECORD_CAP - 1u));
}
/* Under the lock: the slot of (sector, position), or the empty slot that ends its probe; UINT_MAX: full. */
static unsigned tz_record_slot(uint64_t sector, const uint32_t position[3], int *found) {
    unsigned i = tz_record_home(sector, position);
    *found = 0;
    for (unsigned n = 0; n < TZ_RECORD_CAP; n++, i = (i + 1u) & (TZ_RECORD_CAP - 1u)) {
        const tz_record_t *r = &tz_records[i];
        if (!r->zone) {
            return i;
        }
        if (r->sector == sector && !memcmp(r->position, position, 12)) {
            *found = 1;
            return i;
        }
    }
    return UINT_MAX;
}
/* Under the lock: the entry at i out, the ones after it shifted back (linear probing, no tombstones); its
 * zone (the record's reference) goes to *gone for a release outside the lock. */
static void tz_record_remove_at(unsigned i, int64_t *gone) {
    *gone = tz_records[i].zone;
    unsigned j = i;
    for (;;) {
        j = (j + 1u) & (TZ_RECORD_CAP - 1u);
        if (!tz_records[j].zone) {
            break;
        }
        const unsigned k = tz_record_home(tz_records[j].sector, tz_records[j].position);
        const int stays = i <= j ? (i < k && k <= j) : (i < k || k <= j);
        if (stays) {
            continue;
        }
        tz_records[i] = tz_records[j];
        i = j;
    }
    memset(&tz_records[i], 0, sizeof(tz_records[i]));
    if (tz_rec_held) {
        --tz_rec_held;
    }
}
/* The record's zone of (sector, position) with a reference for the caller, 0 when none. synced: an entry
 * whose zone is in its sector or destroyed leaves the record (the live index answers for it now). */
static int64_t tz_record_take(uint64_t sector, const uint32_t position[3], void *sector_object, int synced) {
    int64_t zone = 0, gone = 0;
    int found = 0;
    tz_record_enter();
    const unsigned i = tz_record_slot(sector, position, &found);
    if (found) {
        unsigned char *z = (unsigned char *)tz_records[i].zone;
        if (tz_destroyed(z) || (synced && tz_live_sector(z) == sector_object)) {
            if (!tz_destroyed(z)) {
                const int owned = tz_records[i].owned || tz_record_owned(sector, tz_records[i].zone);
                InterlockedIncrement64(owned ? &tz_rec_owned : &tz_rec_nameless);
            }
            tz_record_remove_at(i, &gone);
            InterlockedIncrement64(&tz_rec_dropped);
        } else {
            tz_addref(z);
            zone = (int64_t)z;
        }
    }
    tz_record_leave();
    if (gone) {
        tz_release_ref(&gone);
    }
    return zone;
}
/* A zone the region made, with a reference of the record's own; 0: no room (the caller fails closed). */
static int tz_record_add(uint64_t sector, const uint32_t position[3], int64_t zone) {
    int found = 0, ok = 1;
    int64_t gone = 0;
    tz_record_enter();
    unsigned i = tz_record_slot(sector, position, &found);
    if (found) {
        gone = tz_records[i].zone;
        tz_records[i].zone = 0;
    } /* a zone of a request outside the pass: the newest wins */
    if (i == UINT_MAX || (!found && tz_rec_held >= TZ_RECORD_LIMIT)) {
        ok = 0;
    } else {
        tz_addref((unsigned char *)zone);
        tz_records[i].sector = sector;
        memcpy(tz_records[i].position, position, 12);
        tz_records[i].owned = 0;
        tz_records[i].zone = zone;
        if (!found && ++tz_rec_held > tz_rec_max) {
            tz_rec_max = tz_rec_held;
        }
    }
    tz_record_leave();
    if (gone) {
        tz_release_ref(&gone);
    }
    return ok;
}
/* The zones of one sweep that joined their sector, given their created identities by sector and place: the region
 * thread made them, so their creation was noted off the MoveWorker and named nobody (world_created.h). Without a name
 * a join package can not say which zone a ship stands in. */
static int tz_record_order(const void *a, const void *b) {
    const tz_record_t *x = a, *y = b;
    if (x->sector != y->sector) {
        return x->sector < y->sector ? -1 : 1;
    }
    for (unsigned i = 0; i < 3; i++) {
        if (x->position[i] != y->position[i]) {
            return x->position[i] < y->position[i] ? -1 : 1;
        }
    }
    return 0;
}
static void tz_record_name(tz_record_t *joined, unsigned n) {
    qsort(joined, n, sizeof(*joined), tz_record_order);
    for (unsigned i = 0; i < n; i++) {
        InterlockedIncrement64(joined[i].owned                              ? &tz_rec_owned
                               : created_note_zone((void *)joined[i].zone) ? &tz_rec_named
                                                                            : &tz_rec_nameless);
    }
}
/* MoveWorker before every pathing pass (a fixed point of the step), and at the stop with all=1: the zones in
 * their sector (the live index answers for them, and it holds them) or destroyed leave the record with its
 * reference. */
/* A zone whose sector has an owner while it is in the record gets no name, on any PC. Its owner finds it in its sector
 * a step after its making, the others only when the sector no longer stands still: two steps would be two names.
 * But one the owner alone has made, near its player, has a name: else nobody is told of it, nor of who flies into it. */
static void tz_record_mark(void) {
    tz_record_enter();
    for (unsigned i = 0; i < TZ_RECORD_CAP; i++) {
        if (tz_records[i].zone && !tz_records[i].owned &&
            tz_record_owned(tz_records[i].sector, tz_records[i].zone)) {
            tz_records[i].owned = 1;
        }
    }
    tz_record_leave();
}
static void tz_record_sweep(int all) {
    static tz_record_t joined[TZ_RECORD_CAP];
    unsigned njoined = 0;
    int64_t gone[64];
    if (!tz_rec_held) {
        return;
    }
    InterlockedIncrement64(&tz_rec_sweeps);
    if (!all) {
        tz_record_mark();
    }
    for (;;) {
        unsigned n = 0;
        tz_record_enter();
        for (unsigned i = 0; i < TZ_RECORD_CAP && n < 64u;) {
            unsigned char *z = (unsigned char *)tz_records[i].zone;
            if (z && (all || tz_destroyed(z) || tz_live_sector(z))) {
                if (!all && !tz_destroyed(z) && njoined < TZ_RECORD_CAP) {
                    joined[njoined++] = tz_records[i];
                }
                tz_record_remove_at(i,
                                    &gone[n++]); /* the next entry may have moved into i: look at i again */
                if (!all) {
                    InterlockedIncrement64(&tz_rec_dropped);
                }
                continue;
            }
            ++i;
        }
        tz_record_leave();
        for (unsigned i = 0; i < n; i++) {
            tz_release_ref(&gone[i]);
        }
        if (n < 64u) {
            break;
        }
    }
    tz_record_name(joined, njoined);
}
static void tz_record_clear(void) {
    tz_record_sweep(1);
}
static void tz_record_reset(void) {
    tz_record = 0;
    tz_rec_held = tz_rec_max = 0;
    tz_rec_live = tz_rec_kinds = tz_rec_dropped = tz_rec_unsynced = tz_rec_sweeps = tz_rec_timeout = 0;
    tz_rec_named = tz_rec_nameless = tz_rec_owned = 0;
    tz_unsynced_depth = 0;
    tz_unsynced_tick = 0;
    tz_timeout_tick = 0;
    memset(tz_unsynced_stack, 0, sizeof(tz_unsynced_stack));
}
/* Step 1: the live zone at the position, of a kind the stock lookup takes, in this sector; no reference. */
static int64_t tz_record_live_zone(void *sector, const void *position) {
    tz_zone_at_fn zone_at = tz_zone_at();
    float at[4] __attribute__((aligned(16))); /* an aligned copy, as the native callers pass a vector */
    int64_t found = 0;
    if (!zone_at) {
        tz_record_fail("record_zone_at");
        return 0;
    }
    memcpy(at, position, sizeof(at));
    zone_at(sector, &found, at);
    if (!found) {
        return 0;
    }
    if (tz_live_sector((const unsigned char *)found) != sector || !tz_zone_kind_ok((unsigned char *)found)) {
        InterlockedIncrement64(&tz_rec_kinds);
        return 0;
    }
    return found;
}
#ifdef X4_RUST_BRIDGE
/* What X4 makes now on this thread, beside the step's, has numbers of this PC's own: 1 if the sector has an owner, then
 * the other one ends it (perf/sector_owner/local.rs). Else 0, and every PC makes the zone with the shared numbers. */
extern int32_t x4sown_zone_beside(uintptr_t sector);
extern void x4sown_zone_beside_ends(void);
#else
static int32_t x4sown_zone_beside(uintptr_t sector) {
    (void)sector;
    return 0;
}
static void x4sown_zone_beside_ends(void) {
}
#endif
static int32_t (*tz_beside_override)(uintptr_t sector); /* tests; 0: it ends */

/* The region thread is about to have a zone made in the sector; tz_beside_end with the answer follows. */
static int tz_beside_begin(void *sector) {
    return tz_beside_override ? tz_beside_override((uintptr_t)sector) : x4sown_zone_beside((uintptr_t)sector);
}
static void tz_beside_end(int began) {
    if (began && tz_beside_override) {
        tz_beside_override(0);
    } else if (began) {
        x4sown_zone_beside_ends();
    }
}
/* Step 3: FUN_140785db0's create: the position with the identity rotation; the creator's zone. */
static int64_t tz_record_make(void *sector, const void *position) {
    float transform[16] __attribute__((aligned(16))) = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    int64_t made = 0;
    tz_create_fn create = tz_create_override ? tz_create_override : tz_record_platform_create();
    memcpy(transform, position, 16);
    const int own = tz_beside_begin(sector);
    __try {
        create(sector, &made, transform);
    } __finally {
        tz_beside_end(own);
    }
    return made;
}
/* A create=1 request of other code with the record on ('order'); out is the caller's empty return slot. */
static int64_t *tz_record_run(tz_find_fn original, uintptr_t ret, void *sector, int64_t *out,
                              const void *position, unsigned thread) {
    uint64_t runtime = 0;
    uint32_t at[3];
    const uint32_t site = tz_site(ret);
    InterlockedIncrement64(&tz_other_creates);
    if (!out || !sector || !read_local((unsigned char *)sector + 8, &runtime, 8) || !runtime ||
        !read_local(position, at, 12)) {
        tz_record_fail("record_key");
        return original(sector, out, position, 1);
    }
    const int synced = tz_record_synced();
    if (synced != 1) {
        /* Outside the synced pass, or the park not seen in time: the old way, counted and rowed. */
        const uint8_t kind = synced == 2 ? TZ_ROW_TIMEOUT : TZ_ROW_UNSYNCED;
        if (synced == 2) {
            InterlockedIncrement64(&tz_rec_timeout);
            tz_timeout_tick = stats.issued;
        } else if (InterlockedIncrement64(&tz_rec_unsynced) == 1) {
            tz_unsynced_tick = stats.issued;
            tz_unsynced_depth = tz_record_platform_stack(tz_unsynced_stack, TZ_UNSYNCED_FRAMES);
        }
        int64_t held = tz_record_take(runtime, at, sector, 0);
        if (held) {
            *out = held;
            InterlockedIncrement64(&tz_other_same);
            tz_record_row(kind, sector, position, site, held, thread);
            return out;
        }
        int64_t *result = 0;
        const int own = tz_beside_begin(sector);
        __try {
            result = original(sector, out, position, 1);
        } __finally {
            tz_beside_end(own);
        }
        int64_t zone = 0;
        read_local(out, &zone, 8);
        if (zone && !tz_active_view((const unsigned char *)zone)) {
            InterlockedIncrement64(&tz_other_made);
            if (thread == PATH_THREAD_PASS) {
                InterlockedIncrement64(&tz_other_in_pass);
            }
            if (!tz_record_add(runtime, at, zone)) {
                tz_record_fail("record_full");
            }
        }
        tz_record_row(kind, sector, position, site, zone, thread);
        return result;
    }
    /* 1. the simulation's zone at the cell centre */
    int64_t live = tz_record_live_zone(sector, position);
    if (live) {
        tz_addref((unsigned char *)live); /* the reference the stock lookup gives (0x785d89..0x785d95) */
        *out = live;
        InterlockedIncrement64(&tz_rec_live);
        return out;
    }
    /* 2. the zone the region made for this cell, not in its sector yet */
    int64_t held = tz_record_take(runtime, at, sector, 1);
    if (held) {
        *out = held;
        InterlockedIncrement64(&tz_other_same);
        return out;
    }
    /* 3. a new zone, recorded */
    int64_t made = tz_record_make(sector, position);
    *out = made;
    if (!made) {
        tz_record_fail("record_create");
        return out;
    }
    InterlockedIncrement64(&tz_other_made);
    if (thread == PATH_THREAD_PASS) {
        InterlockedIncrement64(&tz_other_in_pass);
    }
    tz_record_row(TZ_ROW_OTHER, sector, position, site, made, thread);
    if (!tz_record_add(runtime, at, made)) {
        tz_record_fail("record_full");
    }
    return out;
}
/* native_gate_tempzone_record: right after tz_arm('order'), on the same thread, before the first admitted
 * frame. Needs FindZoneAt pinned and, at every request, the region pass synced. */
static int tz_record_arm(void) {
    if (tz_record) {
        return stats.active; /* identical rerun after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        tz_stage = "record_late";
        return 0;
    }
    if (!tz_installed || tz_mode != TZ_ORDER) {
        tz_stage = "record_needs_order";
        return 0;
    }
    if (!tz_record_platform_ready() || (!tz_create_override && !tz_record_platform_create())) {
        tz_stage = "record_pins";
        return 0;
    }
    tz_record_clear();
    tz_record_reset();
    tz_record = 1;
    return 1;
}
