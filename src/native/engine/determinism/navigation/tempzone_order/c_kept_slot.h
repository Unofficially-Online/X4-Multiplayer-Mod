/* Tempzone order, kept C until a later part: parking the slot before the pass, granting after the join.
 * Included by the C module (determinism/navigation/tempzone_order.h) and by the Rust shell (rust.h). */

/* ---- Parking and granting ---- */

/* The zones that requests outside the pass got in sectors with an owner since the last pass (tz_ask_apart, below): one of
 * them may stand in X4's one waiting place, and only it leaves that. */
#define TZ_APART_MOST 16
typedef struct {
    tz_candidate_t asked;
    int64_t zone;
} tz_apart_t;
static tz_apart_t tz_apart[TZ_APART_MOST];
static volatile LONG tz_apart_count;
static int tz_apart_leaves(volatile int64_t *zone);

/* MoveWorker, the pathing thread idle, right before the pass is released. */
static int tz_before_release(void) {
    if (!tz_installed || !InterlockedCompareExchange(&tz_active, 0, 0)) {
        return 1;
    }
    InterlockedExchange64(&tz_noted, 0);
    ++tz_passes;
    if (tz_record) {
        tz_record_sweep(
                0); /* a fixed point of every step: zones now in their sector or destroyed leave the record */
    }
    if (tz_mode != TZ_ORDER) {
        return 1;
    }
    if (tz_blocked) {
        tz_stage = "unjoined";
        return 0;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(TZ_LOCK));
    volatile LONG *flag = (volatile LONG *)(X4P(TZ_FLAG));
    volatile int64_t *zone = (volatile int64_t *)(X4P(TZ_ZONE));
    EnterCriticalSection(lock);
    LONG pending = *flag;
    /* RunPass's clear, here so that RunPass finds the slot parked; with tz_live once the zone is live. */
    if (pending && *zone && tz_is_active((const unsigned char *)*zone)) {
        if (tz_live && !tz_active_view((const unsigned char *)*zone)) {
            ++tz_live_early;
        }
        int64_t held = *zone;
        *zone = 0;
        tz_release_ref(&held);
        InterlockedExchange(flag, 0);
        pending = 0;
        ++tz_cleared;
    }
    if (tz_apart_leaves(pending ? zone : 0)) {
        InterlockedExchange(flag, 0);
        pending = 0;
    }
    tz_open = !pending;
    if (tz_open) {
        ++tz_opens;
    }
    /* park: the flag set and the slot empty, so every request of the pass takes the create=0 lookup */
    tz_saved_flag = pending;
    tz_saved_zone = (uint64_t)*zone;
    *zone = 0;
    InterlockedExchange(flag, 1);
    tz_blocked = 1;
    ++tz_blocks;
    LeaveCriticalSection(lock);
    return 1;
}
/* Puts a parked slot back (after the join, or at a stop); 0 when a job or other code changed it meanwhile. */
static int tz_unpark(void) {
    if (!tz_blocked) {
        return 1;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(TZ_LOCK));
    volatile LONG *flag = (volatile LONG *)(X4P(TZ_FLAG));
    volatile int64_t *zone = (volatile int64_t *)(X4P(TZ_ZONE));
    EnterCriticalSection(lock);
    int intact = *flag == 1 && !*zone;
    if (intact) {
        *zone = (int64_t)tz_saved_zone;
        InterlockedExchange(flag, tz_saved_flag);
    }
    tz_blocked = 0;
    LeaveCriticalSection(lock);
    return intact;
}
static uint64_t tz_candidate_key(const tz_candidate_t *c, unsigned *klass) {
    uint64_t key = c->runtime ? world_identity_key(c->runtime, klass) : 0;
    if (!key) {
        *klass = WORLD_KEY_NONE;
        ++tz_unmapped;
        key = c->runtime;
    } /* sectors come from the save: the runtime ID is the same */
    return key;
}
static int tz_before(uint64_t ka, const tz_candidate_t *a, uint64_t kb, const tz_candidate_t *b) {
    if (ka != kb) {
        return ka < kb;
    }
    for (unsigned i = 0; i < 3; i++) {
        if (a->position[i] != b->position[i]) {
            return a->position[i] < b->position[i];
        }
    }
    return a->site < b->site;
}
/* The winning job's create=1 request, on the MoveWorker under the slot lock (0xe9108a..0xe911d7);
 * tls is the MoveWorker's TLS block (game time +0x300, word +0x318). */
static void tz_grant(unsigned char *tls, const tz_candidate_t *c, uint64_t key, unsigned klass, tz_row_t *r) {
    tz_context_t context;
    int64_t made = 0;
    uint64_t position_bits = ((uint64_t)c->position[0] << 32) | c->position[1];
    tz_context_enter(&context, tls,
                     lockstep_seed(TZ_DOMAIN, stats.issued, key, position_bits, c->position[2], klass));
    __try {
        tz_original()(c->sector, &made, c->position, 1);
    } __finally {
        tz_context_leave(&context);
    }
    r->draws = actor_all_steps(context.seed, context.exit);
    if (r->draws) {
        ++tz_drew;
    }
    ++tz_granted;
    if (!made) {
        return;
    }
    read_local((unsigned char *)made + 8, &r->zone, 8);
    r->active = (uint8_t)tz_is_active(
            (unsigned char *)made); /* with tz_live: in its sector already (a zone found) */
    if (!r->active) {
        /* a new zone: pending in the slot (with a reference of its own) until it is active */
        volatile int64_t *zone = (volatile int64_t *)(X4P(TZ_ZONE));
        int64_t old = *zone;
        tz_addref((unsigned char *)made);
        *zone = made;
        InterlockedExchange((volatile LONG *)(X4P(TZ_FLAG)), 1);
        ++tz_stored;
        if (old) {
            tz_release_ref(&old);
        }
    } else {
        ++tz_found;
    }
    tz_release_ref(&made);
}
/* tz_live: a noted request asked again against its sector's live zones, in the jobs' context (TLS game
 * time 0, as the stock job lookups stamp a found zone's use). tls: the MoveWorker's TLS block (NULL: no TLS
 * change). FindZoneAt adds no reference. 1: inside a live zone of this sector of a kind the stock lookup
 * takes, so a client whose view already showed that zone found it and made no request. */
static int tz_live_covered_by(unsigned char *tls, const tz_candidate_t *c) {
    tz_zone_at_fn zone_at = tz_zone_at();
    float position[4] __attribute__((aligned(16))); /* an aligned copy, as the native callers pass a vector */
    int64_t found = 0;
    uint64_t saved_time = 0;
    const uint64_t zero_time = 0;
    if (!zone_at || !c->sector) {
        return 0;
    }
    memcpy(position, c->position, sizeof(position));
    if (tls) {
        memcpy(&saved_time, tls + X4_OFF_THREAD_STATE_GAME_TIME, 8);
        memcpy(tls + X4_OFF_THREAD_STATE_GAME_TIME, &zero_time, 8);
    }
    __try {
        zone_at(c->sector, &found, position);
    } __finally {
        if (tls) {
            memcpy(tls + X4_OFF_THREAD_STATE_GAME_TIME, &saved_time, 8);
        }
    }
    ++tz_live_checks;
    if (!found || tz_live_sector((const unsigned char *)found) != c->sector) {
        return 0;
    }
    if (!tz_zone_kind_ok((unsigned char *)found)) {
        ++tz_live_kinds;
        return 0;
    }
    ++tz_live_covered;
    return 1;
}
/* The request a pass grants: the smallest noted one by (sector key, position bits, site), and the digest of
 * the set it was chosen from. With tz_live (and no overflow) the requests inside a live zone are left out. */
typedef struct {
    unsigned index; /* into tz_candidates; UINT_MAX: none left */
    unsigned klass;
    uint64_t key;
    uint64_t set;
    unsigned kept;
} tz_choice_t;
static void tz_choose(unsigned char *tls, LONG64 noted, tz_choice_t *choice) {
    const int filter = tz_live && noted <= (LONG64)TZ_CANDIDATES;
    unsigned count = TZ_CANDIDATES;
    if (noted < (LONG64)TZ_CANDIDATES) {
        count = (unsigned)noted;
    }
    memset(choice, 0, sizeof(*choice));
    choice->index = UINT_MAX;
    choice->klass = WORLD_KEY_NONE;
    for (unsigned i = 0; i < count; i++) {
        const tz_candidate_t *candidate = &tz_candidates[i];
        unsigned klass = WORLD_KEY_NONE;
        uint64_t key = tz_candidate_key(candidate, &klass);
        /* tz_live: a request inside a live zone came from this client's older view: left out everywhere. */
        if (filter && tz_live_covered_by(tls, candidate)) {
            continue;
        }
        ++choice->kept;
        uint64_t position_bits = ((uint64_t)candidate->position[0] << 32) | candidate->position[1];
        choice->set += lockstep_mix(
                lockstep_seed(TZ_DOMAIN, key, position_bits, candidate->position[2], candidate->site, 0));
        if (choice->index == UINT_MAX ||
            tz_before(key, candidate, choice->key, &tz_candidates[choice->index])) {
            choice->index = i;
            choice->key = key;
            choice->klass = klass;
        }
    }
}
/* tz_live, every request of the pass inside a live zone: nothing to grant. Only a client whose view lagged
 * notes such requests, so this row is its own (n: its requests); grant and wait rows are alike everywhere. */
static void tz_append_covered(LONG64 noted) {
    tz_row_t row;
    memset(&row, 0, sizeof(row));
    row.tick = stats.issued;
    row.kind = TZ_ROW_COVERED;
    row.thread = PATH_THREAD_MOVEWORKER;
    row.klass = WORLD_KEY_NONE;
    row.n = (uint32_t)(noted > UINT32_MAX ? UINT32_MAX : noted);
    tz_append(&row);
}
/* ---- Sectors one PC works out for all (perf/sector_owner) ---- */

#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_zone_whose(uintptr_t sector); /* 0: every PC's, 1: this PC's alone, 2: another's */
extern void x4sown_zone_making(int32_t on);         /* what X4 makes now has numbers of this PC's own */
extern int32_t x4sown_zone_unnamed(uint64_t sector, uint64_t zone); /* by their runtime IDs: such a zone gets no name */
/* What X4 makes now, outside the pass, has numbers of this PC's own: not 0 if the sector has an owner, and then the
 * second ends it. The third: such a zone has left X4's waiting place. */
extern int32_t x4sown_zone_outside(uintptr_t sector);
extern void x4sown_zone_outside_ends(int32_t way);
extern void x4sown_zone_outside_left(void);
#else
static int32_t x4sown_zone_whose(uintptr_t sector) {
    (void)sector;
    return 0;
}
static void x4sown_zone_making(int32_t on) {
    (void)on;
}
static int32_t x4sown_zone_unnamed(uint64_t sector, uint64_t zone) {
    (void)sector;
    (void)zone;
    return 0;
}
static int32_t x4sown_zone_outside(uintptr_t sector) {
    (void)sector;
    return 0;
}
static void x4sown_zone_outside_ends(int32_t way) {
    (void)way;
}
static void x4sown_zone_outside_left(void) {
}
#endif
static int32_t (*tz_whose_override)(uintptr_t sector); /* tests */
static int32_t (*tz_owned_override)(uint64_t sector, uint64_t zone); /* tests */
static int32_t (*tz_outside_override)(uintptr_t sector); /* tests; 0: it ends */

/* The record's question about a zone in the sector with this runtime ID: it gets no name, for that has an owner. */
static int tz_record_owned(uint64_t sector, int64_t zone) {
    uint64_t runtime = 0;
    read_local((unsigned char *)zone + 8, &runtime, 8);
    return tz_owned_override ? tz_owned_override(sector, runtime) : x4sown_zone_unnamed(sector, runtime);
}

/* A request that may make a zone (create=1) from no job of the pass: a ship that comes through a gate begins its flight
 * anew there, in its own Move, and X4's waiting place is free then. In a sector with an owner each PC has the zones it
 * was told of: one finds a zone at that place and the other makes one. MEASURED (row 405, ten-0571-10-gate-away): both
 * asked in 12,678, one PC made a zone, with a number all PCs share, and the game parted for good. So its numbers are
 * this PC's own, as those of the region's (tz_record_make) and of the pass's (tz_make_own). */
static int64_t *tz_ask_apart(tz_find_fn original, void *sector, int64_t *out, const void *position) {
    int64_t *result = 0;
    const int32_t way = tz_outside_override ? tz_outside_override((uintptr_t)sector)
                                            : x4sown_zone_outside((uintptr_t)sector);
    if (!way) {
        return original(sector, out, position, 1);
    }
    DWORD error = 0;
    __try {
        result = original(sector, out, position, 1);
        error = GetLastError();
    } __finally {
        if (tz_outside_override) {
            tz_outside_override(0);
        } else {
            x4sown_zone_outside_ends(way);
        }
    }
    tz_apart_t own = {0};
    own.asked.sector = sector;
    if (read_local((unsigned char *)sector + 8, &own.asked.runtime, 8) &&
        read_local(position, own.asked.position, sizeof(own.asked.position)) &&
        read_local(out, &own.zone, sizeof(own.zone)) && own.zone) {
        const LONG at = InterlockedIncrement(&tz_apart_count) - 1;
        if (at >= 0 && at < TZ_APART_MOST) {
            tz_apart[at] = own;
        }
    }
    SetLastError(error);
    return result;
}
/* If the zone that waits in X4's place (0: none) is one of those, it leaves it before the next pass, as in tz_make_own: a
 * request all PCs have would wait for it on this PC alone. Another ship's, in everybody's sector, stays: it waits there on
 * every PC. The record or the pending table keeps it; with no room there our reference stays with it. 1: it left. Under
 * X4's lock of that place, the pass idle; the notes end here. */
static int tz_apart_leaves(volatile int64_t *zone) {
    LONG count = InterlockedExchange(&tz_apart_count, 0);
    count = count > TZ_APART_MOST ? TZ_APART_MOST : count;
    for (LONG at = 0; zone && *zone && at < count; at++) {
        if (tz_apart[at].zone != *zone) {
            continue;
        }
        const tz_candidate_t *const asked = &tz_apart[at].asked;
        int64_t held = *zone;
        int is_kept = 1;
        *zone = 0;
        if (tz_record) {
            is_kept = tz_record_add(asked->runtime, asked->position, held);
        } else {
            tz_pending_add(asked->sector, asked->position, held);
        }
        if (is_kept) {
            tz_release_ref(&held);
        }
        x4sown_zone_outside_left();
        return 1;
    }
    return 0;
}

/* As tz_grant for a request only this PC has: X4's one waiting place is left to the others, so the record or the
 * pending table keeps the zone until it is in its sector. */
static void tz_make_own(unsigned char *tls, const tz_candidate_t *c, uint64_t key, unsigned klass) {
    tz_context_t context;
    int64_t made = 0;
    uint64_t position_bits = ((uint64_t)c->position[0] << 32) | c->position[1];
    tz_context_enter(&context, tls,
                     lockstep_seed(TZ_DOMAIN, stats.issued, key, position_bits, c->position[2], klass));
    x4sown_zone_making(1);
    __try {
        tz_original()(c->sector, &made, c->position, 1);
    } __finally {
        x4sown_zone_making(0);
        tz_context_leave(&context);
    }
    if (!made) {
        return;
    }
    if (!tz_is_active((unsigned char *)made)) {
        if (!tz_record) {
            tz_pending_add(c->sector, c->position, made);
        } else if (!tz_record_add(c->runtime, c->position, made)) {
            return; /* no room: our reference stays with the zone */
        }
    }
    tz_release_ref(&made);
}
/* The requests of sectors that have an owner leave the pass's list: no other PC has them, so they may neither be
 * chosen for all nor fill X4's one waiting place. The owner makes the smallest of its own, one a pass as X4 does.
 * How many requests that every PC has are left. */
static LONG64 tz_owners_apart(unsigned char *tls, LONG64 noted) {
    if (noted > (LONG64)TZ_CANDIDATES) {
        return noted; /* some are not known: the pass waits */
    }
    unsigned left = 0;
    int some = 0;
    tz_candidate_t own;
    uint64_t own_key = 0;
    unsigned own_klass = WORLD_KEY_NONE;
    memset(&own, 0, sizeof(own));
    for (unsigned i = 0; i < (unsigned)noted; i++) {
        const tz_candidate_t candidate = tz_candidates[i];
        const uintptr_t sector = (uintptr_t)candidate.sector;
        const int32_t whose = tz_whose_override ? tz_whose_override(sector) : x4sown_zone_whose(sector);
        if (whose == 0) {
            tz_candidates[left++] = candidate;
            continue;
        }
        if (whose != 1) {
            continue; /* its zones come from its owner */
        }
        unsigned klass = WORLD_KEY_NONE;
        const uint64_t key = tz_candidate_key(&candidate, &klass);
        if (!some || tz_before(key, &candidate, own_key, &own)) {
            some = 1;
            own = candidate;
            own_key = key;
            own_klass = klass;
        }
    }
    if (some) {
        tz_make_own(tls, &own, own_key, own_klass);
    }
    return (LONG64)left;
}
/* MoveWorker after the join and the drained late splices: the slot back, then at most one grant. */
static int tz_after_join_with(unsigned char *tls) {
    if (!tz_blocked) {
        return 1;
    }
    if (!tz_unpark()) {
        tz_stage = "slot_changed";
        return 0;
    }
    LONG64 noted = InterlockedCompareExchange64(&tz_noted, 0, 0);
    if (noted > 0) {
        noted = tz_owners_apart(tls, noted);
    }
    if (noted <= 0) {
        return 1;
    }
    const int overflow = noted > (LONG64)TZ_CANDIDATES;
    tz_choice_t choice;
    tz_choose(tls, noted, &choice);
    tz_requests += (uint64_t)noted;
    if ((uint64_t)noted > tz_max) {
        tz_max = (uint64_t)noted;
    }
    if (choice.index == UINT_MAX) {
        tz_append_covered(noted);
        return 1;
    }
    const tz_candidate_t *candidate = &tz_candidates[choice.index];
    /* The row's count: the requests the grant chose from (the same everywhere with tz_live), else all. */
    LONG64 counted = noted;
    if (tz_live && !overflow) {
        counted = (LONG64)choice.kept;
    }
    tz_row_t row;
    memset(&row, 0, sizeof(row));
    row.tick = stats.issued;
    row.sector = choice.key;
    row.klass = (uint8_t)choice.klass;
    row.site = candidate->site;
    row.thread = PATH_THREAD_MOVEWORKER;
    row.n = (uint32_t)(counted > UINT32_MAX ? UINT32_MAX : counted);
    row.set = choice.set;
    memcpy(row.position, candidate->position, 12);
    int waits = !tz_open || overflow;
    if (!waits) {
        /* the sector still the one noted (its runtime ID unchanged) */
        uint64_t runtime = 0;
        waits = !candidate->sector || !read_local((unsigned char *)candidate->sector + 8, &runtime, 8) ||
                runtime != candidate->runtime;
    }
    if (waits) {
        if (overflow) {
            ++tz_overflow;
        } else if (tz_open) {
            ++tz_gone;
        }
        ++tz_waits;
        row.kind = TZ_ROW_WAIT;
        tz_append(&row);
        return 1;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(X4P(TZ_LOCK));
    int done = 0;
    EnterCriticalSection(lock);
    __try {
        int slot_free = !*(volatile LONG *)(X4P(TZ_FLAG)) && !*(volatile int64_t *)(X4P(TZ_ZONE));
        if (slot_free) {
            tz_grant(tls, candidate, choice.key, choice.klass, &row);
            row.kind = TZ_ROW_GRANT;
        } else {
            ++tz_waits;
            row.kind = TZ_ROW_WAIT;
        }
        done = 1;
    } __finally {
        LeaveCriticalSection(lock);
        if (!done) {
            tz_stage = "grant_exception";
            InterlockedIncrement64(&tz_failures);
        }
    }
    tz_append(&row);
    return 1;
}
