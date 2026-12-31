/* native_gate_tempzone_order: the FUN_140785db0 wrapper (request sites, thread classes, misses noted, found
 * zones and creates counted, other code's creates, last error), the parked slot around a joined pass
 * (RunPass's clear on the published view, park, unpark, a slot changed meanwhile, an unjoined park), the
 * grant (smallest request by sector key and position whatever the job order, the set digest, TLS game time 0
 * and a keyed word during the call and both restored, the slot store with its reference), a pending zone and
 * an overflowing or vanished request deferring the grant, a grant finding an active zone, 'observe' rows,
 * 'live' (test_tz_live: two clients' views apart, one grant), arming refusals, ownership, restore, finish,
 * status and row bounds, the thunk ABI, and the native pins and structure. */
typedef struct {
    unsigned char bytes[0x300];
} test_tz_zone_t;
static test_tz_zone_t test_tz_made, test_tz_existing;
static int64_t test_tz_result_create, test_tz_result_find;
static unsigned test_tz_calls, test_tz_releases, test_tz_draws;
static void *test_tz_sector_seen;
static uint32_t test_tz_position_seen[4];
static unsigned char test_tz_create_seen;
static unsigned char *test_tz_tls;
static double test_tz_time_seen;
static uint64_t test_tz_word_seen;
static uint64_t test_tz_step(uint64_t s) {
    s = s * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    return (s >> 30) | (s << 34);
}
static int64_t *test_tz_original(void *sector, int64_t *out, const void *position, unsigned char create) {
    ++test_tz_calls;
    test_tz_sector_seen = sector;
    memcpy(test_tz_position_seen, position, 16);
    test_tz_create_seen = create;
    if (test_tz_tls && create) { /* only the grant runs in the MoveWorker context */
        memcpy(&test_tz_time_seen, test_tz_tls + 0x300, 8);
        memcpy(&test_tz_word_seen, test_tz_tls + 0x318, 8);
        uint64_t w = test_tz_word_seen;
        for (unsigned i = 0; i < test_tz_draws; i++) {
            w = test_tz_step(w);
        }
        memcpy(test_tz_tls + 0x318, &w, 8);
    }
    *out = create ? test_tz_result_create : test_tz_result_find;
    if (*out) {
        InterlockedIncrement((volatile LONG *)((unsigned char *)*out + 0x40));
    }
    SetLastError(0x4d2);
    return out;
}
static void test_tz_release(int64_t *ref) {
    ++test_tz_releases;
    if (*ref) {
        InterlockedDecrement((volatile LONG *)((unsigned char *)*ref + 0x40));
    }
}
static LONG test_tz_count(const test_tz_zone_t *z) {
    return *(const LONG *)(z->bytes + 0x40);
}
static void test_tz_zone(test_tz_zone_t *z, uint64_t runtime, int active) {
    memset(z, 0, sizeof(*z));
    memcpy(z->bytes + 8, &runtime, 8);
    *(LONG *)(z->bytes + 0x44) = 1;
    for (unsigned i = 0; i < 4; i++) {
        *(uint32_t *)(z->bytes + 0x11c + i * 0x80) = active ? 0x10000 : 0;
    }
}
static void test_tz_reset(void) {
    tz_mode = TZ_OFF;
    tz_installed = tz_restored = tz_blocked = tz_open = 0;
    tz_active = 0;
    tz_original_word = tz_patched_word = tz_saved_zone = 0;
    tz_saved_flag = 0;
    tz_noted = tz_rows = tz_failures = tz_finds = tz_misses = tz_creates = tz_unblocked = tz_other_creates =
            tz_other_made = tz_other_in_pass = tz_outside = 0;
    tz_passes = tz_blocks = tz_opens = tz_cleared = tz_granted = tz_stored = tz_found = tz_waits =
            tz_overflow = tz_requests = tz_max = tz_drew = tz_unmapped = tz_gone = 0;
    memset(tz_candidates, 0, sizeof(tz_candidates));
    tz_last_ret = 0;
    tz_original_override = NULL;
    tz_release_override = NULL;
    tz_stage = "idle";
    memset(tz_pending, 0, sizeof(tz_pending));
    tz_pending_lock = 0;
    tz_other_same = 0;
    tz_pending_evicted = 0;
    tz_live_reset();
    tz_near = 0;
    tz_near_asks = 0;
    tz_zone_at_override = NULL;
}
static volatile LONG *test_tz_flag(void) {
    return (volatile LONG *)(X4P(TZ_FLAG));
}
static volatile int64_t *test_tz_slot(void) {
    return (volatile int64_t *)(X4P(TZ_ZONE));
}
/* One request call of a job (the thread classes come from ui_thread/main_thread/path_pass_open). */
static void test_tz_request(uint32_t site, void *sector, const float position[4], unsigned char create) {
    int64_t out = 0;
    assert(tz_find_run(test_tz_original, (uintptr_t)X4P(site), sector, &out, position, create) == &out);
}
static void test_tz_pass(unsigned char *sectors[3], const float positions[3][4], const unsigned order[3]) {
    assert(tz_before_release());
    for (unsigned i = 0; i < 3; i++) {
        test_tz_request(order[i] & 1 ? TZ_SWITCH_FIND : TZ_PATH_FIND, sectors[order[i]], positions[order[i]],
                        0);
    }
}
/* native_gate_tempzone_live: a stand-in IsClass (vtable slot 0x11e8) for the test objects and a stand-in FindZoneAt. */
#define TEST_TZ_IS_SECTOR 1u
#define TEST_TZ_IS_ZONE 2u
#define TEST_TZ_IS_SKIPPED 4u     /* the kind the stock lookup skips (0x33) */
#define TEST_TZ_CLASSED 48u
static void *test_tz_vtable[TZ_CLASS_SLOT / sizeof(void *) + 1];
static const void *test_tz_class_objects[TEST_TZ_CLASSED];
static unsigned test_tz_class_sets[TEST_TZ_CLASSED];
static unsigned char test_tz_is_class(void *component, unsigned klass) {
    for (unsigned i = 0; i < TEST_TZ_CLASSED; i++) {
        if (test_tz_class_objects[i] != component) {
            continue;
        }
        unsigned set = test_tz_class_sets[i];
        if (klass == TZ_CLASS_SECTOR) {
            return (set & TEST_TZ_IS_SECTOR) != 0;
        }
        if (klass == TZ_CLASS_ZONE) {
            return (set & TEST_TZ_IS_ZONE) != 0;
        }
        if (klass == TZ_CLASS_SKIPPED) {
            return (set & TEST_TZ_IS_SKIPPED) != 0;
        }
        return 0;
    }
    return 0;
}
/* Gives a test object the stand-in vtable and its classes (slot: its entry in the table). */
static void test_tz_classed(void *object, unsigned slot, unsigned set) {
    test_tz_vtable[TZ_CLASS_SLOT / sizeof(void *)] = (void *)test_tz_is_class;
    *(void **)object = test_tz_vtable;
    test_tz_class_objects[slot] = object;
    test_tz_class_sets[slot] = set;
}
static const float
        *test_tz_covered_at;   /* the stand-in FindZoneAt finds test_tz_cover at this position only */
static int64_t test_tz_cover;
static unsigned test_tz_zone_at_calls;
static unsigned test_tz_zone_at_timed;   /* calls that saw a TLS game time other than 0 */
static int64_t *test_tz_zone_at(void *sector, int64_t *out, const void *position) {
    (void)sector;
    ++test_tz_zone_at_calls;
    assert(((uintptr_t)position & 15u) == 0);   /* an aligned vector, as the native callers pass */
    if (test_tz_tls) {
        uint64_t time = 0;
        memcpy(&time, test_tz_tls + 0x300, 8);
        if (time) {
            ++test_tz_zone_at_timed;
        }
    }
    *out = 0;   /* FindZoneAt clears the slot first and adds no reference */
    if (test_tz_covered_at && !memcmp(position, test_tz_covered_at, 16)) {
        *out = test_tz_cover;
    }
    return out;
}
/* The last row from "tick=" on (rows of two clients compare without their index). */
static const char *test_tz_last_row(char *row, size_t capacity) {
    assert(tz_rows > 0 && tz_row((uint64_t)(tz_rows - 1), row, capacity) > 0);
    const char *from = strstr(row, "tick=");
    assert(from);
    return from;
}
/* Through an emitted 3024 slot: a native-like FUN_140785db0 entered by a stub whose call returns to code+521. */
static int64_t *test_tz_abi_target(void *sector, int64_t *out, const void *position, unsigned char create) {
    (void)sector;
    (void)position;
    *out = create ? 0x1234 : 0x5678;
    return out;
}
static void test_tz_abi(void) {
    unsigned char *code = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(code);
    const unsigned char prologue[5] = {0x48, 0x89, 0x5c, 0x24, 0x08};
    memcpy(code, prologue, 5);
    code[5] = 0x48;
    code[6] = 0xb8;
    void *target = (void *)test_tz_abi_target;
    memcpy(code + 7, &target, 8);
    code[15] = 0xff;
    code[16] = 0xe0;
    thunk_recipe recipe = *thunk_recipe_at(TZ_THUNK);
    assert(recipe.entry == TZ_FIND && !memcmp(recipe.prefix, prologue, 5));
    assert(thunk_emit_slot_at(code + 256, &recipe, code));
    void *dispatch;
    memcpy(&dispatch, code + 256 + 32 + 6, 8);
    assert(dispatch == (void *)tz_find);
    code[0] = 0xe9;
    int32_t rel = (int32_t)((code + 256 + 32) - (code + 5));
    memcpy(code + 1, &rel, 4);
    const unsigned char stub[] = {0x48, 0x83, 0xec, 0x28, 0xe8, 0, 0, 0, 0, 0x48, 0x83, 0xc4, 0x28, 0xc3};
    memcpy(code + 512, stub, sizeof(stub));
    rel = (int32_t)(code - (code + 521));
    memcpy(code + 512 + 5, &rel, 4);
    FlushInstructionCache(GetCurrentProcess(), code, 4096);
    tz_original_override = (tz_find_fn)(code + 256);
    tz_active = 1;
    int64_t out = 0;
    float position[4] = {1, 2, 3, 0};
    typedef int64_t *(*stub_fn)(void *, int64_t *, const void *, unsigned char);
    assert(((stub_fn)(code + 512))(NULL, &out, position, 1) == &out && out == 0x1234 &&
           tz_last_ret == (uintptr_t)(code + 521));
    assert(((stub_fn)(code + 512))(NULL, &out, position, 0) == &out && out == 0x5678);
    tz_original_override = NULL;
    tz_active = 0;
    VirtualFree(code, 0, MEM_RELEASE);
}
/* native_gate_tempzone_live, two clients in one: client 2's view lags, so its pass notes one request more (inside a
 * zone that is in its sector already); both grant the same zone and write the same row. Then: a pass with only such
 * requests (client 2's own covered row, nothing granted), the slot cleared and a grant's zone judged by the live parent
 * (a sector), destroyed zones and other parents, the kind the stock lookup skips kept, a zone of another sector kept, an
 * overflowing pass not asked, the TLS game time 0 during FindZoneAt and restored, no reference taken or dropped,
 * 'live' off not asking at all, the status fields and the arming refusals. */
static void test_tz_live(unsigned char *sectors[3], const float positions[3][4], unsigned char *tls) {
    test_tz_reset();
    tz_release_override = test_tz_release;
    tz_original_override = test_tz_original;
    tz_zone_at_override = test_tz_zone_at;
    tz_mode = TZ_ORDER;
    tz_installed = 1;
    tz_active = 1;
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
    *(uint32_t *)(X4P(TZ_VIEW)) = 1;
    ui_thread = GetCurrentThreadId() + 1;   /* the requests come from pass jobs */
    main_thread = GetCurrentThreadId() + 2;
    path_pass_open = 1;
    test_tz_tls = tls;
    test_tz_draws = 0;
    test_tz_result_find = 0;
    test_tz_zone_at_calls = 0;
    test_tz_zone_at_timed = 0;
    const double now = 2500.25;
    memcpy(tls + 0x300, &now, 8);
    for (unsigned i = 0; i < 3; i++) {
        test_tz_classed(sectors[i], i, TEST_TZ_IS_SECTOR);
    }
    /* The zone client 1's view shows already: in sector c (key 0x10, the smallest) at
     * positions[2], not in this view. */
    static test_tz_zone_t live_zone;
    test_tz_zone(&live_zone, 0x66001, 0);
    test_tz_classed(live_zone.bytes, 3, TEST_TZ_IS_ZONE);
    memcpy(live_zone.bytes + TZ_PARENT, &sectors[2], 8);
    test_tz_cover = (int64_t)&live_zone;
    test_tz_covered_at = positions[2];
    const LONG live_count = test_tz_count(&live_zone);
    /* 'live' off: FindZoneAt is not asked, and the smallest request (sector c) gets a zone as before. */
    test_tz_zone(&test_tz_made, 0x88101, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    test_tz_result_create = (int64_t)&test_tz_made;
    const unsigned job_order[3] = {2, 0, 1};
    stats.issued = 2500;
    test_tz_pass(sectors, positions, job_order);
    assert(tz_after_join_with(tls) && test_tz_sector_seen == sectors[2] && !test_tz_zone_at_calls &&
           tz_granted == 1);
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    /* Client 2 ('live', its view behind): three requests; the one inside the live zone
     * is left out, sector b granted. */
    tz_live = 1;
    test_tz_zone(&test_tz_made, 0x88102, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    stats.issued = 2501;
    test_tz_pass(sectors, positions, job_order);
    assert(tz_noted == 3);
    unsigned calls = test_tz_calls;
    assert(tz_after_join_with(tls));
    assert(test_tz_calls == calls + 1 && test_tz_create_seen == 1 && test_tz_sector_seen == sectors[1]);
    assert(!memcmp(test_tz_position_seen, positions[1], 16));
    assert(test_tz_zone_at_calls == 3 && !test_tz_zone_at_timed && tz_live_checks == 3 &&
           tz_live_covered == 1 && !tz_live_kinds);
    {
        double after = 0;
        memcpy(&after, tls + 0x300, 8);
        assert(after == now);   /* the MoveWorker's game time back */
    }
    assert(test_tz_count(&live_zone) == live_count); /* FindZoneAt adds no reference: none taken or dropped */
    assert(tz_granted == 2 && tz_stored == 2 && *test_tz_slot() == (int64_t)&test_tz_made &&
           *test_tz_flag() == 1);
    char client2[384];
    const char *client2_row = test_tz_last_row(client2, sizeof(client2));
    uint64_t set = 0;
    for (unsigned i = 0; i < 2; i++) {
        uint32_t bits[3];
        memcpy(bits, positions[i], 12);
        uint64_t key = 0x30 - 0x10 * i;
        uint32_t site = i & 1 ? TZ_SWITCH_FIND : TZ_PATH_FIND;
        set += lockstep_mix(
                lockstep_seed(TZ_DOMAIN, key, ((uint64_t)bits[0] << 32) | bits[1], bits[2], site, 0));
    }
    {
        char expect[256];
        snprintf(expect, sizeof(expect),
                 "tick=2501 kind=grant site=e89136 thread=moveworker sector=s:0000000000000020 "
                 "pos=c0a00000,40e00000,3f800000 zone=0000000000088102 active=0 n=2 set=%016llx draws=0",
                 (unsigned long long)set);
        assert(!strcmp(client2_row, expect));
    }
    /* Client 1, the same pass: its view showed the zone, so that job found it;
     * two requests, in another order. */
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    test_tz_zone(&test_tz_made, 0x88102, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    assert(tz_before_release());
    test_tz_request(TZ_SWITCH_FIND, sectors[1], positions[1], 0);
    test_tz_request(TZ_PATH_FIND, sectors[0], positions[0], 0);
    assert(tz_after_join_with(tls) && test_tz_sector_seen == sectors[1] && tz_live_covered == 1 &&
           test_tz_zone_at_calls == 5);
    char client1[384];
    assert(!strcmp(test_tz_last_row(client1, sizeof(client1)), client2_row));
    /* A pass whose only request lies inside the live zone: client 2's own covered row,
     * nothing granted, the slot kept. */
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    const uint64_t granted = tz_granted;
    const uint64_t waits = tz_waits;
    stats.issued = 2502;
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sectors[2], positions[2], 0);
    calls = test_tz_calls;
    assert(tz_after_join_with(tls) && test_tz_calls == calls && tz_granted == granted && tz_waits == waits);
    assert(!*test_tz_slot() && !*test_tz_flag() && tz_live_covered == 2);
    {
        char row[384];
        assert(!strcmp(
                test_tz_last_row(row, sizeof(row)),
                "tick=2502 kind=covered site=0 thread=moveworker sector=-:0000000000000000 "
                "pos=00000000,00000000,00000000 zone=0000000000000000 active=0 n=1 set=0000000000000000 draws=0"));
    }
    /* The slot's zone counts once it is in its sector (its live parent a sector),
     * whatever this client's view shows. */
    test_tz_zone(&test_tz_made, 0x88103, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    tz_addref(test_tz_made.bytes); /* the slot's reference */
    *test_tz_slot() = (int64_t)&test_tz_made;
    *test_tz_flag() = 1;
    const uint64_t cleared = tz_cleared;
    assert(tz_before_release() && !tz_open && tz_cleared == cleared); /* its event has not run: no parent */
    assert(tz_after_join_with(tls) && *test_tz_slot() == (int64_t)&test_tz_made && *test_tz_flag() == 1);
    memcpy(test_tz_made.bytes + TZ_PARENT, &sectors[1], 8); /* AddZone connected it */
    const unsigned releases = test_tz_releases;
    assert(tz_before_release() && tz_open && tz_cleared == cleared + 1 && tz_live_early == 1);
    assert(test_tz_releases == releases + 1 && !test_tz_count(&test_tz_made));
    assert(tz_after_join_with(tls) && !*test_tz_slot() && !*test_tz_flag());
    assert(tz_attached(test_tz_made.bytes));
    *(uint32_t *)(test_tz_made.bytes + TZ_COMPONENT_FLAGS) = TZ_DESTROYED;
    assert(!tz_attached(test_tz_made.bytes)); /* destroyed */
    *(uint32_t *)(test_tz_made.bytes + TZ_COMPONENT_FLAGS) = 0;
    unsigned char *zone_parent = live_zone.bytes;
    memcpy(test_tz_made.bytes + TZ_PARENT, &zone_parent, 8);
    assert(!tz_attached(test_tz_made.bytes)); /* a parent that is no sector */
    memset(test_tz_made.bytes + TZ_PARENT, 0, 8);
    assert(!tz_attached(test_tz_made.bytes) && !tz_attached(NULL));
    /* A grant that finds a zone in its sector but not in this view yet: found, nothing stored. */
    test_tz_zone(&test_tz_existing, 0x77101, 0);
    test_tz_classed(test_tz_existing.bytes, 5, TEST_TZ_IS_ZONE);
    memcpy(test_tz_existing.bytes + TZ_PARENT, &sectors[0], 8);
    test_tz_result_create = (int64_t)&test_tz_existing;
    const uint64_t found = tz_found;
    const uint64_t stored = tz_stored;
    stats.issued = 2503;
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sectors[0], positions[0], 0);
    assert(tz_after_join_with(tls) && tz_found == found + 1 && tz_stored == stored && !*test_tz_slot() &&
           !*test_tz_flag());
    assert(!test_tz_count(&test_tz_existing));
    {
        char row[384];
        assert(strstr(test_tz_last_row(row, sizeof(row)), " zone=0000000000077101 active=1 n=1 "));
    }
    /* FindZoneAt's zone of the kind the stock lookup skips, or a zone of
     * another sector: the request stays. */
    test_tz_result_create = (int64_t)&test_tz_made;
    test_tz_zone(&test_tz_made, 0x88104, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    test_tz_classed(live_zone.bytes, 3, TEST_TZ_IS_ZONE | TEST_TZ_IS_SKIPPED);
    const uint64_t covered = tz_live_covered;
    stats.issued = 2504;
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sectors[2], positions[2], 0);
    calls = test_tz_calls;
    assert(tz_after_join_with(tls) && test_tz_calls == calls + 1 && test_tz_create_seen == 1);
    assert(tz_live_kinds == 1 && tz_live_covered == covered);
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    test_tz_classed(live_zone.bytes, 3, TEST_TZ_IS_ZONE);
    memcpy(live_zone.bytes + TZ_PARENT, &sectors[0], 8);
    test_tz_zone(&test_tz_made, 0x88105, 0);
    test_tz_classed(test_tz_made.bytes, 4, TEST_TZ_IS_ZONE);
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sectors[2], positions[2], 0);
    calls = test_tz_calls;
    assert(tz_after_join_with(tls) && test_tz_calls == calls + 1 && tz_live_kinds == 1 &&
           tz_live_covered == covered);
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    memcpy(live_zone.bytes + TZ_PARENT, &sectors[2], 8);
    /* An overflowing pass waits without asking FindZoneAt. */
    const unsigned asked = test_tz_zone_at_calls;
    const uint64_t overflow = tz_overflow;
    stats.issued = 2505;
    assert(tz_before_release());
    for (unsigned i = 0; i < TZ_CANDIDATES + 1; i++) {
        test_tz_request(TZ_PATH_FIND, sectors[2], positions[2], 0);
    }
    assert(tz_after_join_with(tls) && test_tz_zone_at_calls == asked && tz_overflow == overflow + 1);
    {
        char row[384];
        const char *text = test_tz_last_row(row, sizeof(row));
        assert(strstr(text, " kind=wait ") && strstr(text, " n=257 "));
    }
    /* Without a TLS block (nothing to switch): asked all the same. */
    test_tz_tls = NULL;
    stats.issued = 2506;
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sectors[2], positions[2], 0);
    assert(tz_after_join_with(NULL) && tz_live_covered == covered + 1 && !test_tz_zone_at_timed);
    test_tz_tls = tls;
    /* Status: the live fields. */
    {
        char status[1152];
        char expect[160];
        assert(tz_status(status, sizeof(status)) > 0);
        snprintf(expect, sizeof(expect),
                 " live=1 live_checks=%llu live_covered=%llu live_kinds=1 live_early=1",
                 (unsigned long long)tz_live_checks, (unsigned long long)tz_live_covered);
        assert(strstr(status, expect));
    }
    /* Arming: 'order' installed, before the first admitted frame, on the arming thread, FindZoneAt pinned
     * (this test image has none); an identical rerun keeps it. */
    tz_live_reset();
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    tz_installed = 0;
    assert(!tz_live_arm() && !strcmp(tz_stage, "live_needs_order"));
    tz_installed = 1;
    tz_mode = TZ_OBSERVE;
    assert(!tz_live_arm() && !strcmp(tz_stage, "live_needs_order"));
    tz_mode = TZ_ORDER;
    assert(!tz_live_arm() && !strcmp(tz_stage, "live_pins") && !tz_live);
    stats.issued = 1;
    assert(!tz_live_arm() && !strcmp(tz_stage, "live_late"));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!tz_live_arm() && !strcmp(tz_stage, "live_late"));
    ui_thread = GetCurrentThreadId();
    tz_live = 1;
    assert(tz_live_arm() && tz_live);
    /* Back to the plain harness. */
    test_tz_reset();
    for (unsigned i = 0; i < 3; i++) {
        *(void **)sectors[i] = NULL;
    }
    memset(test_tz_class_objects, 0, sizeof(test_tz_class_objects));
    test_tz_covered_at = NULL;
    test_tz_cover = 0;
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
}
/* Sectors one PC works out for all (perf/sector_owner), two clients in one: sector c (the smallest key) is client 1's
 * own, b is another's. Client 1's pass has a request there and one of client 2's, both PCs have the one in a: both grant
 * a's and write the same row, and X4's one waiting place holds a's zone on both. Client 1's own zone is kept by the
 * pending table (by the record with the record on) until it is in its sector; b's is not made. */
static uintptr_t test_tz_owned_here, test_tz_owned_there;
static int32_t test_tz_whose(uintptr_t sector) {
    return sector == test_tz_owned_here ? 1 : sector == test_tz_owned_there ? 2 : 0;
}
static test_tz_zone_t test_tz_own;
static int64_t *test_tz_owners_original(void *sector, int64_t *out, const void *position, unsigned char create) {
    test_tz_result_create = (int64_t)((uintptr_t)sector == test_tz_owned_here ? &test_tz_own : &test_tz_made);
    return test_tz_original(sector, out, position, create);
}
/* A ship that comes through a gate asks outside the pass, and X4 puts what it gets into its waiting place. In a sector
 * with an owner the numbers are this PC's own while it is made, and before the next pass the place is free again, the
 * zone in the record (or the pending table). In everybody's sector all is as X4 has it: the pass finds the place taken, and
 * so it does when another ship's zone waits there. */
static unsigned test_tz_outside_now, test_tz_outside_seen;
static int32_t test_tz_outside_ask(uintptr_t sector) {
    test_tz_outside_now = sector && sector == test_tz_owned_here;
    return (int32_t)test_tz_outside_now;
}
static int64_t *test_tz_outside_original(void *sector, int64_t *out, const void *position, unsigned char create) {
    test_tz_outside_seen = test_tz_outside_now;
    return test_tz_original(sector, out, position, create);
}
static void test_tz_outside(unsigned char *sectors[3], const float positions[3][4]) {
    const LONG saved_pass = path_pass_open;
    test_tz_owned_here = (uintptr_t)sectors[2];
    for (unsigned at = 0; at < 4; at++) {
        const unsigned which = at & 1 ? 2 : 0;
        test_tz_reset();
        tz_record_clear();
        tz_record_reset();
        tz_release_override = test_tz_release;
        tz_outside_override = test_tz_outside_ask;
        tz_mode = TZ_ORDER;
        tz_installed = 1;
        tz_active = 1;
        tz_record = at >= 2;
        *test_tz_flag() = 0;
        *test_tz_slot() = 0;
        ui_thread = GetCurrentThreadId() + 1; /* a ship's own thread, no pass */
        main_thread = GetCurrentThreadId() + 2;
        path_pass_open = 0;
        test_tz_tls = NULL;
        test_tz_zone(&test_tz_made, 0x88301, 0);
        test_tz_result_create = (int64_t)&test_tz_made;
        int64_t out = 0;
        assert(tz_find_run(test_tz_outside_original, (uintptr_t)X4P(TZ_SWITCH_CREATE), sectors[which], &out,
                           positions[which], 1) == &out);
        assert(test_tz_outside_seen == (which == 2) && !test_tz_outside_now && tz_outside == 1);
        if (which == 2) { /* another ship's zone, in everybody's sector, waits: it stays, whatever else was asked */
            static test_tz_zone_t another;
            test_tz_zone(&another, 0x88302, 0);
            *test_tz_slot() = (int64_t)&another;
            *test_tz_flag() = 1;
            assert(tz_before_release() && !tz_open && tz_unpark());
            assert(*test_tz_slot() == (int64_t)&another && *test_tz_flag());
            *test_tz_flag() = 0;
            *test_tz_slot() = 0;
            test_tz_release(&out); /* what the first request had */
            assert(tz_find_run(test_tz_outside_original, (uintptr_t)X4P(TZ_SWITCH_CREATE), sectors[which], &out,
                               positions[which], 1) == &out);
        }
        *test_tz_slot() = out; /* X4 keeps its reference there */
        *test_tz_flag() = 1;
        assert(tz_before_release() && tz_open == (which == 2) && tz_unpark());
        assert(*test_tz_slot() == (which == 2 ? 0 : out) && *test_tz_flag() == (which != 2));
        assert(test_tz_count(&test_tz_made) == 1);
        if (which == 2) {
            tz_pending_clear();
            tz_record_clear();
            assert(!test_tz_count(&test_tz_made)); /* it was kept there, and nowhere else */
        }
    }
    tz_outside_override = NULL;
    test_tz_reset();
    tz_record_reset();
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
    path_pass_open = saved_pass;
}
static void test_tz_owners(unsigned char *sectors[3], const float positions[3][4], unsigned char *tls) {
    char client1[384], client2[384], one[384], two[384];
    test_tz_owned_here = (uintptr_t)sectors[2];
    test_tz_owned_there = (uintptr_t)sectors[1];
    for (int record = 0; record < 2; record++) {
        const unsigned order[3] = {2, 0, 1};
        test_tz_reset();
        tz_record_clear();
        tz_record_reset();
        tz_release_override = test_tz_release;
        tz_original_override = test_tz_owners_original;
        tz_whose_override = test_tz_whose;
        tz_mode = TZ_ORDER;
        tz_installed = 1;
        tz_active = 1;
        tz_record = record;
        *test_tz_flag() = 0;
        *test_tz_slot() = 0;
        ui_thread = GetCurrentThreadId() + 1; /* the requests come from pass jobs */
        main_thread = GetCurrentThreadId() + 2;
        path_pass_open = 1;
        test_tz_tls = NULL;
        test_tz_result_find = 0;
        stats.issued = 2600;
        /* client 1 */
        test_tz_zone(&test_tz_made, 0x88201, 0);
        test_tz_zone(&test_tz_own, 0x88202, 0);
        test_tz_pass(sectors, positions, order);
        unsigned calls = test_tz_calls;
        assert(tz_after_join_with(tls) && test_tz_calls == calls + 2 && tz_granted == 1 && !tz_waits);
        assert(*test_tz_slot() == (int64_t)&test_tz_made && *test_tz_flag() == 1);
        assert(test_tz_count(&test_tz_own) == 1 && test_tz_count(&test_tz_made) == 1);
        snprintf(client1, sizeof(client1), "%s", test_tz_last_row(one, sizeof(one)));
        assert(tz_rows == 1 && strstr(client1, " kind=grant ") && strstr(client1, " n=1 "));
        /* a pass with requests of owned sectors only: nothing for all, no row, the place stays as it is */
        *test_tz_slot() = 0;
        *test_tz_flag() = 0;
        assert(tz_before_release());
        test_tz_request(TZ_PATH_FIND, sectors[1], positions[1], 0);
        calls = test_tz_calls;
        assert(tz_after_join_with(tls) && test_tz_calls == calls && tz_rows == 1 && !tz_waits && tz_open);
        assert(!*test_tz_slot() && !*test_tz_flag());
        if (record) {
            tz_record_clear();
        } else {
            tz_pending_clear();
        }
        assert(!test_tz_count(&test_tz_own));
        /* client 2: the sectors stand still there, so the one request */
        test_tz_reset();
        tz_release_override = test_tz_release;
        tz_original_override = test_tz_owners_original;
        tz_mode = TZ_ORDER;
        tz_installed = 1;
        tz_active = 1;
        test_tz_zone(&test_tz_made, 0x88201, 0);
        assert(tz_before_release());
        test_tz_request(TZ_PATH_FIND, sectors[0], positions[0], 0);
        assert(tz_after_join_with(tls) && tz_granted == 1 && *test_tz_slot() == (int64_t)&test_tz_made);
        snprintf(client2, sizeof(client2), "%s", test_tz_last_row(two, sizeof(two)));
        assert(!strcmp(client1, client2));
    }
    tz_whose_override = NULL;
    test_tz_reset();
    tz_record_reset();
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
}
/* native_gate_tempzone_record, synthetic: two clients' region passes over the same steps, the only
 * difference the moment each client's main thread publishes the view banks (client A right after a zone
 * joins its sector, client B one step later). A world of one sector: zones with a centre and a radius
 * (TEST_TZR_RADIUS); FindZoneAt is the live walk (zones whose live parent is the sector, the nearest
 * centre), X4's own FUN_140785db0 the lookup on the published view words and the creator. Without the
 * record the clients part at the first cell inside a zone only A shows; with it they ask the same, make
 * the same and give the same zones, step after step. Then: a second generation of a cell before its
 * event, the sweep at the MoveWorker's fixed point, a destroyed zone, a zone of a skipped kind, a request
 * outside the synced pass (counted, its row, X4's answer), the failures (no sector ID, no zone made, no
 * room), the stop and the arming. */
#define TEST_TZR_ZONES 40u
#define TEST_TZR_RADIUS 5000.0f
typedef struct {
    test_tz_zone_t z;
    float centre[4];
    int used;
} test_tzr_zone_t;
static test_tzr_zone_t test_tzr_pool[TEST_TZR_ZONES];
static unsigned test_tzr_next, test_tzr_creates, test_tzr_natives, test_tzr_zone_ats, test_tzr_skip;
static unsigned char *test_tzr_sector;
static int test_tzr_synced, test_tzr_create_none;
static int test_tzr_synced_now(void) {
    return test_tzr_synced;
}
static uint64_t test_tz_record_owned; /* the sector that has an owner now, 0 none */
static uint64_t test_tz_record_asked; /* the zone that was asked about last */
static int32_t test_tz_record_whose(uint64_t sector, uint64_t zone) {
    test_tz_record_asked = zone;
    return sector == test_tz_record_owned;
}
static unsigned test_tzr_owner, test_tzr_beside, test_tzr_own; /* it has an owner; numbers are own now; zones with them */
static int32_t test_tzr_beside_ask(uintptr_t sector) {
    assert((sector ? 0u : 1u) == test_tzr_beside);
    test_tzr_beside = sector && test_tzr_owner;
    return (int32_t)test_tzr_beside;
}
static float test_tzr_d2(const float *a, const float *b) {
    float d = 0;
    for (unsigned i = 0; i < 3; i++) {
        d += (a[i] - b[i]) * (a[i] - b[i]);
    }
    return d;
}
/* The creator 0x7877d0: a new zone at the transform's position, not in its sector yet (its event to come). */
static int64_t *test_tzr_create(void *sector, int64_t *out, const void *transform) {
    const float *t = (const float *)transform;
    assert(sector && ((uintptr_t)transform & 15u) == 0);
    assert(t[4] == 1 && t[5] == 0 && t[9] == 1 && t[14] == 1 && t[15] == 0 &&
           t[7] == 0); /* the identity rotation */
    ++test_tzr_creates;
    test_tzr_own += test_tzr_beside;
    if (test_tzr_create_none) {
        *out = 0;
        return out;
    }
    assert(test_tzr_next < TEST_TZR_ZONES);
    test_tzr_zone_t *z = &test_tzr_pool[test_tzr_next++];
    test_tz_zone(&z->z, 0xa0000u + test_tzr_next, 0);
    test_tz_classed(z->z.bytes, 8u + (test_tzr_next - 1u),
                    TEST_TZ_IS_ZONE | (test_tzr_skip ? TEST_TZ_IS_SKIPPED : 0));
    memcpy(z->centre, t, 16);
    z->used = 1;
    InterlockedIncrement(
            (volatile LONG *)(z->z.bytes + 0x40)); /* the reference the factory gives the caller */
    *out = (int64_t)z->z.bytes;
    return out;
}
/* U::Sector::FindZoneAt: the zones in the sector in the simulation (their live parent),
 * the nearest centre; no reference. */
static int64_t *test_tzr_zone_at(void *sector, int64_t *out, const void *position) {
    const float *p = (const float *)position;
    float best = 0;
    ++test_tzr_zone_ats;
    assert(((uintptr_t)position & 15u) == 0);
    *out = 0;
    for (unsigned i = 0; i < test_tzr_next; i++) {
        test_tzr_zone_t *z = &test_tzr_pool[i];
        void *parent = NULL;
        memcpy(&parent, z->z.bytes + TZ_PARENT, 8);
        const float d = test_tzr_d2(p, z->centre);
        if (parent != sector || d > TEST_TZR_RADIUS * TEST_TZR_RADIUS) {
            continue;
        }
        if (!*out || d < best) {
            *out = (int64_t)z->z.bytes;
            best = d;
        }
    }
    return out;
}
/* X4's own FUN_140785db0: the lookup on the published view (bank TZ_VIEW,
 * not destroyed), else the creator. */
static int64_t *test_tzr_native(void *sector, int64_t *out, const void *position, unsigned char create) {
    float best = 0;
    ++test_tzr_natives;
    *out = 0;
    for (unsigned i = 0; i < test_tzr_next; i++) {
        test_tzr_zone_t *z = &test_tzr_pool[i];
        const float d = test_tzr_d2((const float *)position, z->centre);
        if (!tz_active_view(z->z.bytes) || d > TEST_TZR_RADIUS * TEST_TZR_RADIUS) {
            continue;
        }
        if (!*out || d < best) {
            *out = (int64_t)z->z.bytes;
            best = d;
        }
    }
    if (*out) {
        tz_addref((unsigned char *)*out);
        return out;
    }
    if (!create) {
        return out;
    }
    float transform[16] __attribute__((aligned(16))) = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    memcpy(transform, position, 16);
    return test_tzr_create(sector, out, transform);
}
/* The MoveWorker's step: every zone made so far joins its sector (its
 * AddTempZoneEvent); publish: the views show it. */
static void test_tzr_attach(int publish) {
    for (unsigned i = 0; i < test_tzr_next; i++) {
        test_tzr_zone_t *z = &test_tzr_pool[i];
        memcpy(z->z.bytes + TZ_PARENT, &test_tzr_sector, 8);
        if (publish) {
            for (unsigned b = 0; b < 4; b++) {
                *(uint32_t *)(z->z.bytes + 0x11c + b * 0x80) = 0x10000;
            }
        }
    }
}
/* One cell request of the region pass (0xee7c7a returns to 0xee7c7f); the answer's runtime ID (0: none) and the
 * caller's reference given back as the region does when it is done with the cell. */
static uint64_t test_tzr_ask(float x, float y, float z) {
    float at[4] __attribute__((aligned(16))) = {x, y, z, 0};
    int64_t out = 0;
    uint64_t id = 0;
    assert(tz_find_run(test_tzr_native, (uintptr_t)X4P(0xee7c7f), test_tzr_sector, &out, at, 1) == &out);
    if (out) {
        memcpy(&id, (unsigned char *)out + 8, 8);
        test_tz_release(&out);
    }
    return id;
}
static void test_tzr_client_reset(int record) {
    tz_record_clear();
    tz_record_reset(); /* the previous client's record (its references through the test's release) */
    test_tz_reset();
    for (unsigned i = 0; i < TEST_TZR_ZONES; i++) {
        memset(&test_tzr_pool[i], 0, sizeof(test_tzr_pool[i]));
    }
    test_tzr_next = test_tzr_creates = test_tzr_natives = test_tzr_zone_ats = test_tzr_skip = 0;
    test_tzr_create_none = 0;
    tz_release_override = test_tz_release;
    tz_original_override = test_tzr_native;
    tz_zone_at_override = test_tzr_zone_at;
    tz_create_override = test_tzr_create;
    tz_record_synced_override = test_tzr_synced_now;
    test_tzr_synced = 1;
    tz_mode = TZ_ORDER;
    tz_installed = 1;
    tz_active = 1;
    tz_record = record;
    *(uint32_t *)(X4P(TZ_VIEW)) = 1;
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
}
/* The scenario of one client: lag 0 publishes at the step a zone joins its sector, lag 1 a step later. ids: every answer. */
static unsigned test_tzr_client(int record, int lag, uint64_t ids[16]) {
    unsigned n = 0;
    test_tzr_client_reset(record);
    stats.issued = 14400;
    /* step 1, right after the sector change: two cells; the second's centre lies inside the first's zone (both new) */
    ids[n++] = test_tzr_ask(0, 0, 0);
    ids[n++] = test_tzr_ask(4000, 0, 0);
    /* the MoveWorker's step: both zones join the sector; only a client without lag has published since */
    ++stats.issued;
    assert(tz_before_release() && tz_unpark());
    test_tzr_attach(!lag);
    /* step 2: a new cell inside zone 1 (not its centre) and a repeated one */
    ids[n++] = test_tzr_ask(0, 3000, 0);
    ids[n++] = test_tzr_ask(4000, 0, 0);
    ++stats.issued;
    assert(tz_before_release() && tz_unpark());
    test_tzr_attach(1);
    /* step 3: every view shows both zones now */
    ids[n++] = test_tzr_ask(0, -3000, 0);
    ids[n++] = test_tzr_ask(20000, 0, 0); /* far away: a new zone on any client */
    return n;
}
static void test_tz_record(unsigned char *sector) {
    uint64_t a[16], b[16];
    test_tzr_sector = sector;
    ui_thread = GetCurrentThreadId() + 1;
    main_thread = GetCurrentThreadId() + 2;
    path_pass_open = 0; /* the region thread */
    /* Without the record (other_same only): the clients part at step 2 (B
     * makes a zone where A found zone 1). */
    test_tzr_client_reset(0);
    test_tz_classed(sector, 0, TEST_TZ_IS_SECTOR);
    unsigned n = test_tzr_client(0, 0, a);
    const unsigned made_a = test_tzr_next;
    tz_pending_clear();
    assert(test_tzr_client(0, 1, b) == n);
    assert(test_tzr_next == made_a + 1 && a[2] != b[2] && a[2] == 0xa0001);
    tz_pending_clear();
    /* With it: the same answers and the same zones made on both, whatever the publish lag. */
    n = test_tzr_client(1, 0, a);
    const unsigned made_record = test_tzr_next, natives = test_tzr_natives;
    assert(!natives && test_tzr_creates == 3 && tz_other_made == 3 && tz_other_creates == 6 &&
           tz_rec_live == 3 && !tz_other_same);
    assert(a[0] == 0xa0001 && a[1] == 0xa0002 && a[2] == 0xa0001 && a[3] == 0xa0002 && a[4] == 0xa0001 &&
           a[5] == 0xa0003);
    assert(tz_rec_dropped == 2 && tz_rec_held == 1 && tz_rec_max == 2 &&
           !tz_failures); /* the sweep dropped both once in the sector */
    assert(!tz_rec_named && tz_rec_nameless == 2); /* no created identities here: both stay without one */
    {
        char status[1536];
        assert(tz_status(status, sizeof(status)) > 0);
        assert(strstr(status, " record=1 rec_live=3 rec_kinds=0 rec_held=1 rec_max=2 rec_dropped=2 ") &&
               strstr(status, " rec_unsynced=0 unsynced_at=0:- rec_timeout=0 timeout_at=0 ") &&
               strstr(status, " other_made=3 "));
    }
    /* the callers gave theirs back (the region's cells keep them in the game):
     * zone 3 is held by the record alone */
    for (unsigned i = 0; i < test_tzr_next; i++) {
        assert(test_tz_count(&test_tzr_pool[i].z) == (i == 2 ? 1 : 0));
    }
    tz_record_clear();
    for (unsigned i = 0; i < test_tzr_next; i++) {
        assert(test_tz_count(&test_tzr_pool[i].z) == 0);
    }
    assert(test_tzr_client(1, 1, b) == n && test_tzr_next == made_record && !test_tzr_natives &&
           !memcmp(a, b, sizeof(a[0]) * n));
    tz_record_clear();
    /* A second generation of a cell before its zone's event: the record's zone,
     * nothing asked of X4, no zone made. */
    test_tzr_client_reset(1);
    const uint64_t first = test_tzr_ask(100, 200, 300);
    assert(test_tzr_ask(100, 200, 300) == first && test_tzr_creates == 1 && tz_other_same == 1 &&
           tz_rec_held == 1);
    assert(test_tz_count(&test_tzr_pool[0].z) == 1); /* the record's: the callers gave theirs back */
    /* A zone of the kind the stock lookup skips, in the sector: not taken (counted); a
     * cell inside it gets a new zone. */
    test_tzr_skip = 1;
    const uint64_t skipped = test_tzr_ask(-9000, 0, 0);
    test_tzr_skip = 0;
    test_tzr_attach(1);
    assert(skipped != first && test_tzr_ask(-9500, 0, 0) != skipped && tz_rec_kinds == 1 &&
           tz_other_made == 3);
    /* The skipped zone's own cell again: that zone is in its sector now, so the record lets it go (the live
     * index answers for it) and the cell gets a new zone. */
    assert(test_tzr_ask(-9000, 0, 0) != skipped && tz_rec_kinds == 2 && tz_rec_dropped == 1 &&
           tz_other_same == 1 && tz_other_made == 4);
    tz_record_clear();
    /* Zones that joined their sector are noted for their created identities by the MoveWorker's sweep, in the order
     * of their places whatever order the region made them in; one that is destroyed, or not in its sector yet, is
     * not. */
    {
        created_note_t *const saved_pending = created_pending;
        const unsigned saved_count = created_pending_count, saved_room = created_pending_room;
        const LONG saved_recording = created_recording;
        static created_note_t notes[CREATED_PENDING];
        uint64_t by_order[2][3];
        for (unsigned turn = 0; turn < 2; turn++) {
            static const float x[2][3] = {{90000, 0, 40000}, {0, 40000, 90000}};
            test_tzr_client_reset(1);
            created_pending = notes;
            created_pending_room = CREATED_PENDING;
            created_pending_count = 0;
            created_recording = 1;
            for (unsigned i = 0; i < 3; i++) {
                assert(test_tzr_ask(x[turn][i], 0, 0));
            }
            assert(tz_before_release() && tz_unpark() && !created_pending_count && tz_rec_held == 3);
            test_tzr_attach(0);
            assert(test_tzr_ask(-90000, 0, 0) && test_tzr_ask(-40000, 0, 0));
            *(uint32_t *)(test_tzr_pool[3].z.bytes + TZ_COMPONENT_FLAGS) |= TZ_DESTROYED;
            assert(tz_before_release() && tz_unpark() && created_pending_count == 3 && tz_rec_held == 1);
            assert(tz_rec_named == 3 && !tz_rec_nameless && tz_rec_dropped == 4);
            for (unsigned i = 0; i < 3; i++) {
                assert(notes[i].thread == CREATED_MOVEWORKER);
                for (unsigned z = 0; z < 3; z++) { /* the place of the i-th note's zone */
                    uint64_t runtime;
                    memcpy(&runtime, test_tzr_pool[z].z.bytes + 8, 8);
                    if (runtime == notes[i].runtime) {
                        by_order[turn][i] = (uint64_t)x[turn][z];
                    }
                }
            }
        }
        assert(by_order[0][0] == 0 && by_order[0][1] == 40000 && by_order[0][2] == 90000 &&
               !memcmp(by_order[0], by_order[1], sizeof(by_order[0])));
        /* A zone whose sector has an owner while it waits stays without a name on both PCs: on the owner's, where it
         * joins at once, and on the other, where it joins when the sector has none any more. */
        tz_owned_override = test_tz_record_whose;
        for (unsigned other = 0; other < 2; other++) {
            test_tzr_client_reset(1);
            created_pending_count = 0;
            memcpy(&test_tz_record_owned, test_tzr_sector + 8, 8);
            assert(test_tzr_ask(0, 0, 0));
            if (other) {
                assert(tz_before_release() && tz_unpark() && tz_rec_held == 1);
                test_tz_record_owned = 0;
            }
            test_tzr_attach(0);
            assert(tz_before_release() && tz_unpark() && !created_pending_count && !tz_rec_held);
            assert(tz_rec_owned == 1 && !tz_rec_named && !tz_rec_nameless);
            assert(!memcmp(&test_tz_record_asked, test_tzr_pool[0].z.bytes + 8, 8));
            /* the next one, made when the sector has no owner, is named */
            test_tz_record_owned = 0;
            assert(test_tzr_ask(90000, 0, 0));
            test_tzr_attach(0);
            assert(tz_before_release() && tz_unpark() && created_pending_count == 1 && tz_rec_named == 1);
        }
        /* A region's request takes the zone out before the sweep: counted by the same rule, with an owner and without. Only
         * a kind the lookup skips comes to that: any other the lookup itself finds, and the sweep takes it out. */
        for (unsigned owner = 0; owner < 2; owner++) {
            test_tzr_client_reset(1);
            test_tz_record_owned = 0;
            if (owner) {
                memcpy(&test_tz_record_owned, test_tzr_sector + 8, 8);
            }
            test_tzr_skip = 1;
            assert(test_tzr_ask(0, 0, 0));
            test_tzr_skip = 0;
            test_tzr_attach(0);
            (void)test_tzr_ask(0, 0, 0);
            assert(tz_rec_dropped == 1 && tz_rec_owned == (LONG64)owner && tz_rec_nameless == (LONG64)!owner);
        }
        test_tz_record_owned = 0;
        tz_owned_override = NULL;
        created_pending = saved_pending;
        created_pending_count = saved_count;
        created_pending_room = saved_room;
        created_recording = saved_recording;
        tz_record_clear();
    }
    /* In a sector with an owner a zone made here has numbers of this PC's own, in the region pass and outside it, and
     * nothing else has: a zone the record gives back is not made. In everybody's sector the numbers are the shared ones. */
    tz_beside_override = test_tzr_beside_ask;
    for (test_tzr_owner = 0; test_tzr_owner < 2; test_tzr_owner++) {
        test_tzr_client_reset(1);
        test_tzr_own = 0;
        assert(test_tzr_ask(0, 0, 0) && test_tzr_own == test_tzr_owner && !test_tzr_beside);
        assert(test_tzr_ask(0, 0, 0) && test_tzr_creates == 1 && !test_tzr_beside);
        test_tzr_synced = 0;
        assert(test_tzr_ask(30000, 0, 0) && test_tzr_natives == 1 && !test_tzr_beside);
        assert(test_tzr_creates == 2 && test_tzr_own == 2 * test_tzr_owner);
        tz_record_clear();
    }
    tz_beside_override = NULL;
    /* A destroyed zone leaves the record at the next request and the cell gets a new one. */
    test_tzr_client_reset(1);
    const uint64_t gone = test_tzr_ask(0, 0, 0);
    *(uint32_t *)(test_tzr_pool[0].z.bytes + TZ_COMPONENT_FLAGS) |= TZ_DESTROYED;
    assert(test_tzr_ask(0, 0, 0) != gone && tz_rec_dropped == 1 && tz_other_made == 2 && tz_rec_held == 1);
    assert(!test_tz_count(&test_tzr_pool[0].z)); /* the record's reference back */
    tz_record_clear();
    /* Outside the synced pass: the record's zone if it has the cell, else X4's own answer;
     * counted, a row each, the tick. */
    test_tzr_client_reset(1);
    stats.issued = 777;
    const uint64_t kept = test_tzr_ask(50, 0, 0);
    test_tzr_synced = 0;
    const LONG64 rows = tz_rows;
    assert(test_tzr_ask(50, 0, 0) == kept && !test_tzr_natives && tz_rec_unsynced == 1 &&
           tz_unsynced_tick == 777 && tz_other_same == 1);
    assert(test_tzr_ask(30000, 0, 0) != kept && test_tzr_natives == 1 && tz_rec_unsynced == 2 &&
           tz_other_made == 2 && tz_rec_held == 2);
    assert(tz_rows == rows + 2);
    {
        char row[384];
        assert(strstr(test_tz_last_row(row, sizeof(row)), "kind=unsynced site=ee7c7f thread=other "));
    }
    /* The region thread's park not seen in time: the same old way, counted apart
     * (rec_timeout=), a row of its own. */
    test_tzr_synced = 2;
    stats.issued = 778;
    assert(test_tzr_ask(50, 0, 0) == kept && tz_rec_unsynced == 2 && tz_rec_timeout == 1 &&
           tz_timeout_tick == 778 && tz_other_same == 2);
    {
        char row[384], status[1536];
        assert(strstr(test_tz_last_row(row, sizeof(row)), "kind=timeout site=ee7c7f thread=other "));
        assert(tz_status(status, sizeof(status)) > 0 && strstr(status, " rec_unsynced=2 unsynced_at=777:") &&
               strstr(status, " rec_timeout=1 timeout_at=778 rec_waits="));
    }
    test_tzr_synced = 1;
    tz_record_clear();
    /* Failures stop the gate: a sector without its ID, a creator that made nothing, no room. */
    test_tzr_client_reset(1);
    {
        static unsigned char nameless[0x40];
        float at[4] __attribute__((aligned(16))) = {1, 2, 3, 0};
        int64_t out = 0;
        memcpy(nameless, sector, 8);
        assert(tz_find_run(test_tzr_native, (uintptr_t)X4P(0xee7c7f), nameless, &out, at, 1) == &out &&
               test_tzr_natives == 1);
        assert(tz_failures == 1 && !strcmp(tz_stage, "record_key"));
        if (out) {
            test_tz_release(&out);
        }
    }
    test_tzr_client_reset(1);
    test_tzr_create_none = 1;
    assert(!test_tzr_ask(1, 1, 1) && tz_failures == 1 && !strcmp(tz_stage, "record_create") && !tz_rec_held);
    test_tzr_create_none = 0;
    test_tzr_client_reset(1);
    test_tz_zone(&test_tzr_pool[0].z, 0xa0100, 0);
    for (unsigned i = 0; i < TZ_RECORD_LIMIT; i++) {
        const uint32_t key[3] = {i, i + 1, i + 2};
        assert(tz_record_add(0x5c0001, key, (int64_t)test_tzr_pool[0].z.bytes));
    }
    {
        const uint32_t key[3] = {7, 7, 7};
        assert(!tz_record_add(0x5c0001, key, (int64_t)test_tzr_pool[0].z.bytes) &&
               tz_rec_held == TZ_RECORD_LIMIT);
        /* the table keeps finding every key after a removal (backward shift) */
        const uint32_t probe[3] = {5, 6, 7};
        int found = 0;
        int64_t dropped = 0;
        tz_record_enter();
        const unsigned at = tz_record_slot(0x5c0001, probe, &found);
        assert(found);
        tz_record_remove_at(at, &dropped);
        for (unsigned i = 0; i < TZ_RECORD_LIMIT; i++) {
            const uint32_t again[3] = {i, i + 1, i + 2};
            tz_record_slot(0x5c0001, again, &found);
            assert(found == (i != 5));
        }
        tz_record_leave();
        assert(dropped == (int64_t)test_tzr_pool[0].z.bytes && tz_rec_held == TZ_RECORD_LIMIT - 1);
        test_tz_release(&dropped);
    }
    tz_record_clear();
    assert(!tz_rec_held && test_tz_count(&test_tzr_pool[0].z) == 0);
    for (unsigned i = 0; i < TZ_RECORD_CAP; i++) {
        assert(!tz_records[i].zone);
    }
    /* A key's probe starts at its home (the sector mixed with the text X4LTZREC, then the position's words);
     * two keys of one home: the second moves back into the first's slot when the first leaves. */
    {
        const uint32_t key[3] = {1, 2, 3}, first[3] = {2, 0, 0}, second[3] = {33, 0, 0};
        const int64_t zone = (int64_t)test_tzr_pool[0].z.bytes;
        int found = 1;
        int64_t gone = 0;
        tz_record_enter();
        assert(tz_record_slot(6029313, key, &found) == 4043 && !found);
        tz_record_leave();
        assert(tz_record_add(6029313, first, zone) && tz_record_add(6029313, second, zone));
        tz_record_enter();
        assert(tz_record_slot(6029313, first, &found) == 1160 && found);
        assert(tz_record_slot(6029313, second, &found) == 1161 && found);
        tz_record_remove_at(1160, &gone);
        assert(tz_record_slot(6029313, second, &found) == 1160 && found);
        tz_record_leave();
        assert(gone == zone && tz_rec_held == 1);
        test_tz_release(&gone);
        const LONG64 before_stop = tz_rec_dropped;
        tz_record_clear(); /* the stop's sweep: every zone out, none counted as dropped */
        assert(!tz_rec_held && test_tz_count(&test_tzr_pool[0].z) == 0 && tz_rec_dropped == before_stop);
        /* The pass's sweep lets a destroyed zone go even outside its sector (counted, its reference back). */
        test_tz_zone(&test_tzr_pool[1].z, 655617, 0);
        const LONG64 dropped = tz_rec_dropped;
        assert(tz_record_add(6029313, key, (int64_t)test_tzr_pool[1].z.bytes) && tz_rec_held == 1);
        const uint32_t destroyed = TZ_DESTROYED;
        memcpy(test_tzr_pool[1].z.bytes + TZ_COMPONENT_FLAGS, &destroyed, sizeof(destroyed));
        tz_record_sweep(0);
        assert(!tz_rec_held && tz_rec_dropped == dropped + 1 && test_tz_count(&test_tzr_pool[1].z) == 0);
    }
    /* The stop: the record's references back, the record off. */
    test_tzr_client_reset(1);
    (void)test_tzr_ask(0, 0, 0);
    assert(tz_rec_held == 1 && test_tz_count(&test_tzr_pool[0].z) == 1);
    tz_installed = 0;
    tz_restore();
    assert(!tz_record && !tz_rec_held && !test_tz_count(&test_tzr_pool[0].z));
    /* Arming: after 'order', before the first admitted frame, on the MoveWorker, FindZoneAt
     * pinned (the zero image refuses). */
    test_tzr_client_reset(0);
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    tz_mode = TZ_OBSERVE;
    assert(!tz_record_arm() && !strcmp(tz_stage, "record_needs_order"));
    tz_mode = TZ_ORDER;
    stats.issued = 1;
    assert(!tz_record_arm() && !strcmp(tz_stage, "record_late"));
    stats.issued = 0;
    assert(!tz_record_arm() && !strcmp(tz_stage, "record_pins") && !tz_record);
    ui_thread = GetCurrentThreadId() + 1;
    assert(!tz_record_arm());
    tz_record = 1;
    assert(tz_record_arm() == (int)stats.active); /* a rerun after a loading-UI reload */
    tz_record_clear();
    tz_record_reset();
    test_tz_reset();
    tz_create_override = NULL;
    tz_record_synced_override = NULL;
    memset(test_tz_class_objects, 0, sizeof(test_tz_class_objects));
    printf("tempzone record (two clients' publish timing apart: same zones; repeat, sweep, destroyed, skipped kind, unsynced, timeout, failures, stop, arming) tests PASS\n");
}
static void test_tempzone_order(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread, saved_main = main_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase, saved_installed = world_identity_installed;
    LONG saved_open = path_pass_open;
    world_identity_entry *prior = world_identities;
    unsigned prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    /* Sector keys run opposite to their runtime IDs: the order is the portable one. */
    assert(world_identity_record(0x5c0001, 0x30) && world_identity_record(0x5c0002, 0x20) &&
           world_identity_record(0x5c0003, 0x10));
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(TZ_LOCK)));
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
    *(uint32_t *)(X4P(TZ_VIEW)) = 1;
    test_tz_reset();
    tz_release_override = test_tz_release;
    tz_original_override = test_tz_original;
    static unsigned char sector_a[0x40], sector_b[0x40], sector_c[0x40], stray[0x40], tls[0x320];
    *(uint64_t *)(sector_a + 8) = 0x5c0001;
    *(uint64_t *)(sector_b + 8) = 0x5c0002;
    *(uint64_t *)(sector_c + 8) = 0x5c0003;
    *(uint64_t *)(stray + 8) = 0x5c0999;
    unsigned char *sectors[3] = {sector_a, sector_b, sector_c};
    const float positions[3][4] = {{100, 0, 60000, 0}, {-5, 7, 1, 0}, {3, -90000, 2, 0}};
    float nearby[4] = {1, 1, 1, 0};
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 1989;
    /* Inactive: the original only. */
    ui_thread = GetCurrentThreadId() + 1;
    main_thread = GetCurrentThreadId() + 2;
    path_pass_open = 1;
    test_tz_result_find = 0;
    test_tz_request(TZ_PATH_FIND, sector_a, nearby, 0);
    assert(test_tz_calls == 1 && !tz_finds && !tz_noted && !tz_last_ret);
    /* Order: a job's create=0 miss is noted, a found zone is not; create=1 in a parked pass is counted. */
    tz_mode = TZ_ORDER;
    tz_installed = 1;
    tz_active = 1;
    SetLastError(77);
    test_tz_request(TZ_PATH_FIND, sector_a, nearby, 0);
    assert(GetLastError() == 0x4d2); /* the original's error, kept */
    assert(tz_finds == 1 && tz_misses == 1 && tz_noted == 1 && tz_candidates[0].sector == sector_a &&
           tz_candidates[0].runtime == 0x5c0001 && tz_candidates[0].site == TZ_PATH_FIND &&
           !memcmp(tz_candidates[0].position, nearby, 16) && tz_last_ret == (uintptr_t)X4P(TZ_PATH_FIND));
    test_tz_zone(&test_tz_existing, 0x77001, 1);
    test_tz_result_find = (int64_t)&test_tz_existing;
    test_tz_request(TZ_SWITCH_FIND, sector_b, nearby, 0);
    assert(tz_finds == 2 && tz_misses == 1 && tz_noted == 1);
    /* 'near' (native_gate_tempzone_near), off and on: a ship thrown out of its sector, or at a place that is no
     * number, asks over the middle at every request site; any other place, and other code's, stays as it is. */
    {
        const float far_at[5][4] = {{2e9f, 0, 0, 0}, {0, -3e25f, 0, 0}, {0, 0, INFINITY, 0}, {NAN, 0, 0, 0}, {0, NAN, 1, 0}};
        const float in_at[2][4] = {{TZ_NEAR_LIMIT, 0, -TZ_NEAR_LIMIT, 0}, {4e5f, -7, 0, 0}};
        const float over[4] = {0, TZ_NEAR_HEIGHT, 0, 0};
        const uint32_t sites[2] = {TZ_PATH_FIND, TZ_SWITCH_FIND};
        const LONG64 finds = tz_finds;
        test_tz_request(TZ_PATH_FIND, sector_a, far_at[0], 0);
        assert(!memcmp(test_tz_position_seen, far_at[0], 16) && !tz_near_asks);
        assert(!tz_near_arm()); /* not on the UI thread, not after the first frame, not without 'order' */
        const DWORD saved_ui_thread = ui_thread;
        ui_thread = GetCurrentThreadId();
        assert(!tz_near_arm());
        stats.issued = 0;
        tz_mode = TZ_OBSERVE;
        assert(!tz_near_arm());
        tz_mode = TZ_ORDER;
        assert(tz_near_arm() == 1 && tz_near_arm() == 1 && tz_near);
        ui_thread = saved_ui_thread;
        stats.issued = 1989;
        for (unsigned i = 0; i < 10; i++) {
            test_tz_request(sites[i % 2], sector_a, far_at[i / 2], 0);
            assert(!memcmp(test_tz_position_seen, over, 16) && tz_near_asks == (LONG64)i + 1);
        }
        for (unsigned i = 0; i < 4; i++) {
            test_tz_request(sites[i % 2], sector_a, in_at[i / 2], 0);
            assert(!memcmp(test_tz_position_seen, in_at[i / 2], 16) && tz_near_asks == 10);
        }
        test_tz_request(0xee7c7f, sector_a, far_at[0], 0);
        assert(!memcmp(test_tz_position_seen, far_at[0], 16) && tz_near_asks == 10 && tz_noted == 1);
        tz_near = 0;
        tz_near_asks = 0;
        tz_finds = finds;
        test_tz_zone(&test_tz_existing, 0x77001, 1);
    }
    test_tz_result_find = 0;
    test_tz_request(TZ_PATH_CREATE, sector_b, nearby, 1);
    assert(tz_creates == 1 && tz_unblocked == 1 && tz_noted == 1);
    test_tz_request(0xee7c7f, sector_b, nearby, 1);
    test_tz_request(0xee7c7f, sector_b, nearby, 0);
    assert(tz_other_creates == 1 && tz_finds == 2);
    /* The region cell (0xee7290) on its own thread: a found (active) zone is counted, a made one also logged; in a pass apart. */
    LONG saved_pass = path_pass_open;
    path_pass_open = 0;
    test_tz_zone(&test_tz_made, 0x99001, 0);
    test_tz_result_create = (int64_t)&test_tz_existing;
    LONG64 other_rows = tz_rows;
    test_tz_request(0xee7c7f, sector_c, nearby, 1);
    assert(tz_other_creates == 2 && !tz_other_made && !tz_other_in_pass && tz_rows == other_rows);
    test_tz_result_create = (int64_t)&test_tz_made;
    test_tz_request(0xee7c7f, sector_c, nearby, 1);
    assert(tz_other_creates == 3 && tz_other_made == 1 && !tz_other_in_pass && tz_rows == other_rows + 1);
    {
        char other[384];
        assert(tz_row((uint64_t)other_rows, other, sizeof(other)) > 0 &&
               !strcmp(strstr(other, "kind="),
                       "kind=other site=ee7c7f thread=other sector=s:0000000000000010 pos=3f800000,3f800000,3f800000 "
                       "zone=0000000000099001 active=0 n=0 set=0000000000000000 draws=0"));
    }
    /* The same cell asked again while its zone is not active (a second generation before the zone's event): that zone,
     * with a reference of the caller's own, and X4's function is not called. The table holds one reference too. */
    {
        const unsigned calls = test_tz_calls, releases = test_tz_releases;
        const LONG held = test_tz_count(&test_tz_made);
        assert(held == 2 && !tz_other_same); /* the first caller's and the table's */
        test_tz_request(0xee7c7f, sector_c, nearby, 1);
        assert(test_tz_calls == calls && tz_other_same == 1 && tz_other_creates == 4 && tz_other_made == 1 &&
               tz_rows == other_rows + 1);
        assert(test_tz_count(&test_tz_made) == held + 1 && tz_last_ret == (uintptr_t)X4P(0xee7c7f));
        /* Another cell of the sector, the same cell of another sector, a lookup without create: X4's function. */
        test_tz_result_create = 0;
        test_tz_request(0xee7c7f, sector_c, positions[0], 1);
        test_tz_request(0xee7c7f, sector_b, nearby, 1);
        test_tz_request(0xee7c7f, sector_c, nearby, 0);
        assert(test_tz_calls == calls + 3 && tz_other_same == 1 && tz_other_made == 1);
        /* The zone is active now: the entry goes with its reference, and the request is X4's lookup again. */
        for (unsigned i = 0; i < 4; i++) {
            *(uint32_t *)(test_tz_made.bytes + 0x11c + i * 0x80) = 0x10000;
        }
        test_tz_result_create = (int64_t)&test_tz_made;
        test_tz_request(0xee7c7f, sector_c, nearby, 1);
        assert(test_tz_calls == calls + 4 && tz_other_same == 1 && tz_other_made == 1 &&
               test_tz_releases == releases + 1 && test_tz_count(&test_tz_made) == held + 1);
        /* A made zone that never becomes active leaves the table after
         * TZ_PENDING_TICKS ticks; the stop empties it. */
        test_tz_zone(&test_tz_made, 0x99002, 0);
        test_tz_request(0xee7c7f, sector_c, positions[2], 1);
        assert(tz_other_made == 2 && test_tz_count(&test_tz_made) == 2);
        stats.issued += TZ_PENDING_TICKS + 1;
        test_tz_request(0xee7c7f, sector_c, positions[2], 1);
        assert(tz_other_same == 1 && tz_other_made == 3 &&
               test_tz_count(&test_tz_made) == 3); /* dropped, made again, kept again */
        stats.issued -= TZ_PENDING_TICKS + 1;
        tz_pending_clear();
        assert(test_tz_count(&test_tz_made) == 2);
        for (unsigned i = 0; i < TZ_PENDING; i++) {
            assert(!tz_pending[i].zone);
        }
        /* Not in 'observe': nothing is kept and nothing given again. */
        tz_mode = TZ_OBSERVE;
        test_tz_request(0xee7c7f, sector_c, positions[2], 1);
        test_tz_request(0xee7c7f, sector_c, positions[2], 1);
        assert(tz_other_same == 1 && tz_other_made == 5);
        tz_mode = TZ_ORDER;
        tz_other_same = 0;
        tz_other_creates = 3;
        tz_other_made = 1;
        tz_rows = other_rows + 1;
        test_tz_zone(&test_tz_made, 0x99001, 0);
    }
    /* The pending table's edges: an entry exactly TZ_PENDING_TICKS ticks old is still given, one tick more
     * and it goes with its reference; a full table evicts its oldest entry wherever it sits (counted, its
     * reference released) and keeps the newest. */
    {
        static test_tz_zone_t kept[TZ_PENDING + 1];
        const uint64_t issued_was = stats.issued;
        const LONG64 evicted_was = tz_pending_evicted;
        const unsigned oldest = TZ_PENDING / 2, newest = TZ_PENDING / 2 - 1;
        int64_t out = 0;
        tz_pending_clear();
        test_tz_zone(&kept[0], 4242, 0);
        stats.issued = 5000;
        tz_pending_add(sector_c, nearby, (int64_t)&kept[0]);
        assert(test_tz_count(&kept[0]) == 1);
        stats.issued = 5000 + TZ_PENDING_TICKS;
        assert(tz_pending_take(sector_c, nearby, &out) && out == (int64_t)&kept[0] &&
               test_tz_count(&kept[0]) == 2);
        out = 0;
        ++stats.issued;
        assert(!tz_pending_take(sector_c, nearby, &out) && !out && test_tz_count(&kept[0]) == 1 &&
               !tz_pending[0].zone);
        for (unsigned i = 0; i < TZ_PENDING; i++) {
            test_tz_zone(&kept[i], 4242 + i, 0);
            stats.issued = 6000 + (i + TZ_PENDING / 2) % TZ_PENDING;
            tz_pending_add(sector_c, nearby, (int64_t)&kept[i]);
        }
        assert(tz_pending_evicted == evicted_was && tz_pending[oldest].zone == (int64_t)&kept[oldest] &&
               test_tz_count(&kept[oldest]) == 1);
        test_tz_zone(&kept[TZ_PENDING], 4242 + TZ_PENDING, 0);
        stats.issued = 6000 + TZ_PENDING;
        tz_pending_add(sector_c, nearby, (int64_t)&kept[TZ_PENDING]);
        assert(tz_pending_evicted == evicted_was + 1 &&
               tz_pending[oldest].zone == (int64_t)&kept[TZ_PENDING] && !test_tz_count(&kept[oldest]) &&
               tz_pending[newest].zone == (int64_t)&kept[newest] && test_tz_count(&kept[newest]) == 1 &&
               test_tz_count(&kept[TZ_PENDING]) == 1);
        tz_pending_clear();
        assert(!test_tz_count(&kept[newest]) && !test_tz_count(&kept[TZ_PENDING]));
        tz_pending_evicted = evicted_was;
        stats.issued = issued_was;
    }
    /* A region pass of more cells than the old table held (take mine1: 55 cells at once, then a
     * second generation of the first ones before they were active): every one of them is given again,
     * none made twice, none dropped. */
    {
        static test_tz_zone_t cells[96];
        const LONG64 creates = tz_other_creates, made = tz_other_made, rows = tz_rows, same = tz_other_same;
        const int64_t result_was = test_tz_result_create;
        for (unsigned i = 0; i < 96; i++) {
            const float at[4] = {2000.0f * (float)(i + 1), -1000.0f, 500.0f, 0.0f};
            test_tz_zone(&cells[i], 0x9a000u + i, 0);
            test_tz_result_create = (int64_t)&cells[i];
            test_tz_request(0xee7c7f, sector_c, at, 1);
        }
        assert(tz_other_made == made + 96 && !tz_pending_evicted);
        const unsigned calls = test_tz_calls;
        test_tz_result_create = 0;
        for (unsigned i = 0; i < 96; i++) {
            const float at[4] = {2000.0f * (float)(i + 1), -1000.0f, 500.0f, 0.0f};
            test_tz_request(0xee7c7f, sector_c, at, 1);
        }
        assert(test_tz_calls == calls && tz_other_same == same + 96 && tz_other_made == made + 96 &&
               !tz_pending_evicted);
        for (unsigned i = 0; i < 96; i++) {
            assert(test_tz_count(&cells[i]) == 3); /* the first caller's, the table's, the second caller's */
        }
        tz_pending_clear();
        for (unsigned i = 0; i < 96; i++) {
            assert(test_tz_count(&cells[i]) == 2);
        }
        /* A full table still gives the oldest entry's place and says so. */
        static test_tz_zone_t flood[TZ_PENDING + 1];
        for (unsigned i = 0; i <= TZ_PENDING; i++) {
            const float at[4] = {-3000.0f * (float)(i + 1), 250.0f, 0.0f, 0.0f};
            test_tz_zone(&flood[i], 0x9c000u + i, 0);
            test_tz_result_create = (int64_t)&flood[i];
            test_tz_request(0xee7c7f, sector_c, at, 1);
        }
        assert(tz_pending_evicted == 1 && test_tz_count(&flood[0]) == 1);
        tz_pending_clear();
        tz_pending_evicted = 0;
        test_tz_result_create = 0;
        tz_other_creates = creates;
        tz_other_made = made;
        tz_rows = rows;
        tz_other_same = same;
        test_tz_result_create = result_was;
    }
    /* In a pass apart: another cell, so that it is made. */
    path_pass_open = saved_pass;
    test_tz_request(0xee7c7f, sector_c, positions[1], 1);
    assert(tz_other_made == 2 && tz_other_in_pass == 1 && tz_rows == other_rows + 2);
    tz_pending_clear();
    test_tz_result_create = 0;
    tz_rows = other_rows;
    tz_other_creates = 1;
    tz_other_made = tz_other_in_pass = 0;
    path_pass_open = 0;
    test_tz_request(TZ_PATH_FIND, sector_b, nearby, 0);
    assert(tz_outside == 1 && tz_noted == 1); /* a job outside a joined pass */
    path_pass_open = 1;
    ui_thread = GetCurrentThreadId();
    test_tz_request(TZ_PATH_FIND, sector_b, nearby, 0);
    assert(tz_outside == 2); /* the MoveWorker */
    test_tz_request(0xee7c7f, sector_b, nearby, 1);
    assert(tz_other_creates == 1);
    ui_thread = GetCurrentThreadId() + 1;
    /* A pass: free slot -> parked; three misses in some job order -> the grant of the
     * smallest (sector key 0x10 = sector_c). */
    test_tz_zone(&test_tz_made, 0x88001, 0);
    test_tz_result_create = (int64_t)&test_tz_made;
    test_tz_tls = tls;
    test_tz_draws = 3;
    double now = 1989.5;
    memcpy(tls + 0x300, &now, 8);
    uint64_t word = 0xabcdef;
    memcpy(tls + 0x318, &word, 8);
    const unsigned order1[3] = {0, 1, 2}, order2[3] = {2, 0, 1};
    test_tz_pass(sectors, positions, order1);
    assert(tz_blocked && tz_open && *test_tz_flag() == 1 && !*test_tz_slot() && tz_noted == 3 &&
           tz_passes == 1 && tz_blocks == 1 && tz_opens == 1);
    unsigned calls = test_tz_calls;
    assert(tz_after_join_with(tls) && !tz_blocked && test_tz_calls == calls + 1 && test_tz_create_seen == 1 &&
           test_tz_sector_seen == sector_c && !memcmp(test_tz_position_seen, positions[2], 16));
    uint64_t seed = lockstep_seed(TZ_DOMAIN, 1989, 0x10, ((uint64_t)0x40400000u << 32) | 0xc7afc800u,
                                  0x40000000u, WORLD_KEY_SAVED);
    assert(test_tz_time_seen == 0.0 && test_tz_word_seen == seed);
    {
        double t;
        uint64_t w;
        memcpy(&t, tls + 0x300, 8);
        memcpy(&w, tls + 0x318, 8);
        assert(t == 1989.5 && w == 0xabcdef);
    }
    assert(*test_tz_slot() == (int64_t)&test_tz_made && *test_tz_flag() == 1 &&
           test_tz_count(&test_tz_made) == 1 && *(LONG *)(test_tz_made.bytes + 0x44) == 2);
    assert(tz_granted == 1 && tz_stored == 1 && tz_drew == 1 && tz_rows == 1 && tz_requests == 3 &&
           tz_max == 3);
    char row[384];
    assert(tz_row(0, row, sizeof(row)) > 0);
    uint64_t set = 0;
    for (unsigned i = 0; i < 3; i++) {
        uint32_t bits[3];
        memcpy(bits, positions[i], 12);
        uint64_t key = 0x30 - 0x10 * i;
        set += lockstep_mix(lockstep_seed(TZ_DOMAIN, key, ((uint64_t)bits[0] << 32) | bits[1], bits[2],
                                          i & 1 ? TZ_SWITCH_FIND : TZ_PATH_FIND, 0));
    }
    {
        char expect[384];
        snprintf(expect, sizeof(expect),
                 "index=0 tick=1989 kind=grant site=e91241 thread=moveworker sector=s:0000000000000010 "
                 "pos=40400000,c7afc800,40000000 zone=0000000000088001 active=0 n=3 set=%016llx draws=3",
                 (unsigned long long)set);
        assert(!strcmp(row, expect));
    }
    /* Pending (not active): the next pass is parked and not open; its requests wait; the slot comes back. */
    stats.issued = 1990;
    test_tz_pass(sectors, positions, order2);
    assert(tz_blocked && !tz_open && *test_tz_flag() == 1 && !*test_tz_slot() &&
           tz_saved_zone == (uint64_t)&test_tz_made);
    calls = test_tz_calls;
    assert(tz_after_join_with(tls) && test_tz_calls == calls && *test_tz_slot() == (int64_t)&test_tz_made &&
           *test_tz_flag() == 1);
    assert(tz_waits == 1 && tz_row(1, row, sizeof(row)) > 0 &&
           strstr(row, " tick=1990 kind=wait site=e91241 thread=moveworker sector=s:0000000000000010 ") &&
           strstr(row, " zone=0000000000000000 active=0 n=3 set=") && strstr(row, "draws=0"));
    {
        char expect[32];
        snprintf(expect, sizeof(expect), " set=%016llx ", (unsigned long long)set);
        assert(strstr(row, expect));
    } /* the job order is not in it */
    /* Active in the published view: the next pass clears it as RunPass would (reference released), then it is open. */
    stats.issued = 1991;
    for (unsigned i = 0; i < 4; i++) {
        *(uint32_t *)(test_tz_made.bytes + 0x11c + i * 0x80) = i == 1 ? 0x10000 : 0;
    }
    unsigned releases = test_tz_releases;
    assert(tz_before_release() && tz_cleared == 1 && tz_open && test_tz_releases == releases + 1 &&
           !test_tz_count(&test_tz_made));
    assert(*test_tz_flag() == 1 && !*test_tz_slot() && !tz_saved_flag && !tz_saved_zone);
    /* Another view index: the zone is not active there. */
    assert(tz_after_join_with(tls) && !*test_tz_flag() && !*test_tz_slot());
    *(uint32_t *)(X4P(TZ_VIEW)) = 2;
    assert(!tz_active_view(test_tz_made.bytes));
    *(uint32_t *)(X4P(TZ_VIEW)) = 1;
    assert(tz_active_view(test_tz_made.bytes));
    *(uint32_t *)(test_tz_made.bytes + 0x1e4) = 0x20000;
    assert(!tz_active_view(test_tz_made.bytes));
    *(uint32_t *)(test_tz_made.bytes + 0x1e4) = 0;
    *(uint32_t *)(test_tz_made.bytes + 0x11c + 0x80) |= 0x40000;
    assert(!tz_active_view(test_tz_made.bytes));
    *(uint32_t *)(X4P(TZ_VIEW)) = 7;
    assert(!tz_active_view(test_tz_existing.bytes));
    *(uint32_t *)(X4P(TZ_VIEW)) = 1;
    /* A different job order gives the same grant and set. */
    test_tz_zone(&test_tz_made, 0x88002, 0);
    stats.issued = 1992;
    test_tz_pass(sectors, positions, order2);
    LONG64 rows = tz_rows;
    assert(tz_after_join_with(tls) && test_tz_sector_seen == sector_c && tz_rows == rows + 1 &&
           tz_row((uint64_t)rows, row, sizeof(row)) > 0);
    {
        char expect[64];
        snprintf(expect, sizeof(expect), " n=3 set=%016llx draws=3", (unsigned long long)set);
        assert(strstr(row, expect) && strstr(row, " kind=grant "));
    }
    /* The grant finds an active zone: counted, released, nothing stored. */
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    test_tz_zone(&test_tz_existing, 0x77002, 1);
    test_tz_result_create = (int64_t)&test_tz_existing;
    stats.issued = 1993;
    test_tz_pass(sectors, positions, order1);
    assert(tz_after_join_with(tls) && tz_found == 1 && !*test_tz_slot() && !*test_tz_flag());
    assert(!test_tz_count(&test_tz_existing) && tz_row((uint64_t)(tz_rows - 1), row, sizeof(row)) > 0 &&
           strstr(row, " zone=0000000000077002 active=1 "));
    /* No request: no row; a vanished sector (its ID changed) and an overflowing pass wait. */
    test_tz_result_create = (int64_t)&test_tz_made;
    rows = tz_rows;
    assert(tz_before_release() && tz_after_join_with(tls) && tz_rows == rows);
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, sector_a, nearby, 0);
    *(uint64_t *)(sector_a + 8) = 0x5c0042;
    calls = test_tz_calls;
    assert(tz_after_join_with(tls) && test_tz_calls == calls && tz_gone == 1);
    *(uint64_t *)(sector_a + 8) = 0x5c0001;
    assert(tz_before_release());
    for (unsigned i = 0; i < TZ_CANDIDATES + 1; i++) {
        test_tz_request(TZ_PATH_FIND, sector_b, nearby, 0);
    }
    calls = test_tz_calls;
    assert(tz_noted == TZ_CANDIDATES + 1 && tz_after_join_with(tls) && test_tz_calls == calls &&
           tz_overflow == 1 && !*test_tz_flag());
    assert(tz_row((uint64_t)(tz_rows - 1), row, sizeof(row)) > 0 && strstr(row, " kind=wait ") &&
           strstr(row, " n=257 "));
    /* An unmapped sector keys by its runtime ID (counted). */
    assert(tz_before_release());
    test_tz_request(TZ_PATH_FIND, stray, nearby, 0);
    unsigned long long unmapped = tz_unmapped;
    assert(tz_after_join_with(NULL) && tz_unmapped == unmapped + 1 && test_tz_sector_seen == stray &&
           *test_tz_slot() == (int64_t)&test_tz_made);
    assert(tz_row((uint64_t)(tz_rows - 1), row, sizeof(row)) > 0 &&
           strstr(row, " sector=-:00000000005c0999 ") && strstr(row, " draws=0"));
    *test_tz_slot() = 0;
    *test_tz_flag() = 0;
    test_tz_zone(&test_tz_made, 0x88003, 0);
    /* A slot changed during the parked pass: put back nothing, fail; an unjoined
     * park refuses the next release. */
    assert(tz_before_release());
    *test_tz_flag() = 0;
    assert(!tz_after_join_with(tls) && !strcmp(tz_stage, "slot_changed") && !tz_blocked && !*test_tz_flag());
    assert(tz_before_release() && !tz_before_release() && !strcmp(tz_stage, "unjoined"));
    tz_restore();
    assert(!tz_blocked && !*test_tz_flag() && !*test_tz_slot() && !tz_active);
    /* Observe: nothing parked; a job's create=1 request logs a row keyed when printed. */
    tz_mode = TZ_OBSERVE;
    tz_active = 1;
    tz_installed = 1;
    *test_tz_flag() = 0;
    assert(tz_before_release() && !tz_blocked && !*test_tz_flag());
    test_tz_result_create = (int64_t)&test_tz_made;
    rows = tz_rows;
    test_tz_request(TZ_SWITCH_CREATE, sector_b, positions[1], 1);
    test_tz_request(TZ_PATH_FIND, sector_b, nearby, 0);
    assert(tz_rows == rows + 1 && !tz_noted);
    assert(tz_row((uint64_t)rows, row, sizeof(row)) > 0 &&
           !strcmp(strstr(row, "kind="),
                   "kind=create site=e890a6 thread=pass sector=s:0000000000000020 "
                   "pos=c0a00000,40e00000,3f800000 zone=0000000000088003 active=0 n=0 set=0000000000000000 draws=0"));
    assert(tz_after_join_with(tls));
    /* Status and rows at the widest values, in the room the Lua reader gives them; eviction. */
    char status[1536];
    int n = tz_status(status, sizeof(status));
    assert(n > 0 && strstr(status, "mode=observe installed=1 "));
    assert(strstr(status, " other_creates=1 other_made=0 other_in_pass=0 outside=2 "));
    tz_mode = TZ_ORDER;
    tz_noted = tz_rows = tz_failures = tz_finds = tz_misses = tz_creates = tz_unblocked = tz_other_creates =
            tz_other_made = tz_other_in_pass = tz_outside = INT64_MAX;
    tz_passes = tz_blocks = tz_opens = tz_cleared = tz_granted = tz_stored = tz_found = tz_waits =
            tz_overflow = tz_requests = tz_max = tz_drew = tz_unmapped = tz_gone = UINT64_MAX;
    tz_live = 1;
    tz_live_checks = UINT64_MAX;
    tz_live_covered = UINT64_MAX;
    tz_live_kinds = UINT64_MAX;
    tz_live_early = UINT64_MAX;
    tz_restored = 1;
    tz_stage = "grant_exception";
    n = tz_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE TEMPZONE_ORDER_STOP \n") < sizeof(status));
    tz_live_reset();
    tz_rows = 1;
    tz_ring[0] = (tz_row_t){
            UINT64_MAX,        UINT64_MAX, UINT64_MAX, UINT64_MAX,    {UINT32_MAX, UINT32_MAX, UINT32_MAX},
            UINT32_MAX,        UINT32_MAX, UINT32_MAX, TZ_ROW_CREATE, PATH_THREAD_MOVEWORKER,
            WORLD_KEY_CREATED, 255};
    n = tz_row(0, row, sizeof(row));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE TEMPZONE_ROW \n") < 384);
    tz_rows = TZ_RING + 2;
    assert(tz_row(1, row, sizeof(row)) > 0 && !strcmp(row, "index=1 evicted=1") &&
           !tz_row(TZ_RING + 2, row, sizeof(row)));
    assert(tz_row(2, row, sizeof(row)) > 0 && !strstr(row, "evicted")); /* the oldest row still in the ring */
    /* The status keeps the grants and the stores apart; a noted request whose position cannot be read keeps
     * all ones there. */
    {
        const uint64_t granted_was = tz_granted, stored_was = tz_stored;
        const LONG64 noted_was = tz_noted;
        tz_granted = 7;
        tz_stored = 3;
        assert(tz_status(status, sizeof(status)) > 0 && strstr(status, " granted=7 stored=3 "));
        tz_granted = granted_was;
        tz_stored = stored_was;
        tz_noted = 0;
        tz_note(sector_c, NULL, 77);
        assert(tz_noted == 1 && tz_candidates[0].runtime == 6029315 && tz_candidates[0].site == 77);
        for (unsigned i = 0; i < 4; i++) {
            assert(tz_candidates[0].position[i] == UINT32_MAX);
        }
        memset(tz_candidates, 0, sizeof(tz_candidates));
        tz_noted = noted_was;
    }
    test_tz_live(sectors, positions, tls);
    test_tz_owners(sectors, positions, tls);
    test_tz_outside(sectors, positions);
    test_tz_record(sector_c);
    ui_thread = GetCurrentThreadId() + 1;
    main_thread = GetCurrentThreadId() + 2;
    /* Arming: a mode, before the first admitted frame, on the MoveWorker, the pathing join, the
     * identities; pins (zero image refuses). */
    test_tz_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    world_identity_installed = 1;
    assert(!tz_arm(TZ_OFF, 1) && !tz_arm(9, 1) && !tz_arm(TZ_ORDER, 2));
    stats.issued = 1;
    assert(!tz_arm(TZ_ORDER, 1));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!tz_arm(TZ_ORDER, 1));
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!tz_arm(TZ_ORDER, 1));
    boot_phase = 0;
    world_identity_installed = 0;
    assert(!tz_arm(TZ_ORDER, 1) && !strcmp(tz_stage, "needs"));
    world_identity_installed = 1;
    assert(!tz_arm(TZ_ORDER, 1) && !strcmp(tz_stage, "pins") && !tz_installed && !tz_active);
    /* Ownership and restore on a hand-set entry word; finish restores it and puts a parked slot back. */
    uint64_t saved_word;
    memcpy(&saved_word, X4P(TZ_FIND), 8);
    tz_original_word = 0x1111;
    tz_patched_word = 0x2222;
    *(uint64_t *)(X4P(TZ_FIND)) = 0x2222;
    tz_installed = 1;
    tz_mode = TZ_ORDER;
    tz_active = 1;
    assert(tz_owned() && tz_arm(TZ_ORDER, 1) && !tz_arm(TZ_OBSERVE, 1));
    *(uint64_t *)(X4P(TZ_FIND)) = 0x3333;
    assert(!tz_owned() && !tz_check() && !strcmp(tz_stage, "entry_changed"));
    tz_failures = 0;
    tz_restore();
    assert(tz_installed && !tz_restored && !tz_active && *(uint64_t *)(X4P(TZ_FIND)) == 0x3333);
    *(uint64_t *)(X4P(TZ_FIND)) = 0x2222;
    tz_active = 1;
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
    assert(tz_before_release() && tz_blocked);
    uint32_t saved_reason = stats.reason;
    stats.restored = 1;
    finish(TZ_STOP_REASON);
    assert(stats.reason == TZ_STOP_REASON && !tz_installed && tz_restored &&
           *(uint64_t *)(X4P(TZ_FIND)) == 0x1111 && !tz_blocked && !*test_tz_flag());
    memcpy(X4P(TZ_FIND), &saved_word, 8);
    test_tz_abi();
    test_tz_reset();
    test_tz_tls = NULL;
    memset(tz_ring, 0, sizeof(tz_ring));
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(TZ_LOCK)));
    memset(X4P(TZ_LOCK), 0, sizeof(CRITICAL_SECTION));
    *test_tz_flag() = 0;
    *test_tz_slot() = 0;
    *(uint32_t *)(X4P(TZ_VIEW)) = 0;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    world_identity_installed = saved_installed;
    path_pass_open = saved_open;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    main_thread = saved_main;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    stats.reason = saved_reason;
    stats.restored = 0;
    printf("tempzone order wrapper/park/grant/order-independence/pending/clear/overflow/observe/live/arming/ownership/finish/status/ABI tests PASS\n");
}
/* With the X4 9.00 executable: the request blocks and their four calls, the slot
 * globals, RunPass's clear, the published view index, the creator's post time,
 * tamper refusals and a full arm/restore through a sealed page on the copy. */
static void test_tempzone_order_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(tz_pins(1) && tz_pins(0) && !memcmp(X4P(TZ_FIND), "\x48\x89\x5c\x24\x08", 5));
    /* The four request calls: r9b 1 (create) then the call, returning to the recorded sites. */
    const unsigned calls[4] = {TZ_PATH_CREATE - 5, TZ_PATH_FIND - 5, TZ_SWITCH_CREATE - 5,
                               TZ_SWITCH_FIND - 5},
                   flags[4] = {0xe9108d, 0xe91229, 0xe89091, 0xe89121};
    for (unsigned i = 0; i < 4; i++) {
        assert(X4P(calls[i])[0] == 0xe8 && X4CALLED(calls[i]) == TZ_FIND);
        assert(!memcmp(X4P(flags[i]), i & 1 ? "\x45\x33\xc9" : "\x41\xb1\x01", 3));
    }
    /* Slot globals: the flag test, the lock, the store and the flag set in Agent_UpdatePathing; RunPass's clear. */
    const unsigned refs[][2] = {{0xe91054, TZ_FLAG}, {0xe91063, TZ_LOCK}, {0xe911c6, TZ_ZONE},
                                {0xe911d7, TZ_FLAG}, {0xe8905f, TZ_FLAG}, {0xe890ec, TZ_ZONE},
                                {0xeae860, TZ_FLAG}, {0xeae878, TZ_ZONE}, {0x69ed7c, TZ_VIEW},
                                {0x785bc1, TZ_VIEW}};
    for (unsigned i = 0; i < sizeof(refs) / sizeof(*refs); i++) {
        unsigned at = refs[i][0], length = X4P(at)[0] == 0x48 ? 7 : 6;
        assert(X4REL(at + length, *(int32_t *)(X4P(at) + length - 4)) == refs[i][1]);
    }
    assert(X4P(0xeae884)[0] == 0xe8 && X4REL(0xeae889, *(int32_t *)(X4P(0xeae885))) == TZ_ACTIVE);
    /* The lookup and the creator: create=1 calls 0x7877d0, which posts deferred with the TLS game time (TLS+0x300). */
    assert(X4P(0x785e2f)[0] == 0xe8 && X4REL(0x785e34, *(int32_t *)(X4P(0x785e30))) == TZ_CREATE &&
           X4P(0x785dde)[0] == 0xe8 && X4REL(0x785de3, *(int32_t *)(X4P(0x785ddf))) == TZ_LOOKUP);
    assert(!memcmp(X4P(0x78783e), "\xb8\x00\x03\x00\x00", 5) &&
           !memcmp(X4P(0x787843), "\xf2\x0f\x10\x34\x30", 5) && X4P(0x787881)[0] == 0xe8 &&
           X4REL(0x787886, *(int32_t *)(X4P(0x787882))) == 0x99a720);
    /* The one other caller: the region cell 0xee7290 (create=1 at 0xee7c7a), from 0xeea8a0, from RegionManager::Run. */
    assert(!memcmp(X4P(0xee7c66), "\x41\xb1\x01", 3) && X4P(0xee7c7a)[0] == 0xe8 &&
           X4REL(0xee7c7f, *(int32_t *)(X4P(0xee7c7b))) == TZ_FIND);
    assert(X4P(0xeeb350)[0] == 0xe8 && X4REL(0xeeb355, *(int32_t *)(X4P(0xeeb351))) == 0xee7290 &&
           X4P(0xef325e)[0] == 0xe8 && X4REL(0xef3263, *(int32_t *)(X4P(0xef325f))) == 0xeea8a0);
    /* 'live' (native_gate_tempzone_live): FindZoneAt pinned; it reads the sector's live index (+0xa8), tests containment
     * with the live 0x83b710 (Agent_UpdatePathing's own) and stamps the zone's use with 0x8439d0. A zone joins its
     * sector at its AddTempZoneEvent: Sector vfunc21 -> AddZone -> ConnectTo, which compares the live parent (+0x70) and
     * the connection (+0x78) before it reconnects; the creator only allocates (0x95f480), posts and stamps, and never
     * connects. The stock lookup asks IsClass (vtable 0x11e8) for 0x6d, then 0x33. */
    assert(tz_live_pins());
    assert(!memcmp(X4P(0x785900), "\x48\x8b\x91\xa8\x00\x00\x00", 7));
    {
        const unsigned live_calls[][2] = {{0x785923, 0x7c0080}, {0x7859c1, 0x83b710}, {0x785aba, 0x8439d0},
                                          {0x784ff5, 0x786ac0}, {0x786b3c, 0x3d6e50}, {0x787812, 0x95f480},
                                          {0x787889, 0x8439d0}};
        for (unsigned i = 0; i < sizeof(live_calls) / sizeof(*live_calls); i++) {
            unsigned at = live_calls[i][0];
            assert(X4P(at)[0] == 0xe8 && X4CALLED(at) == live_calls[i][1]);
        }
        for (unsigned at = TZ_CREATE; at < TZ_CREATE + TZ_CREATE_SIZE - 4; at++) {
            assert(X4P(at)[0] != 0xe8 || X4CALLED(at) != 0x3d6e50); /* no ConnectTo in the creator */
        }
        assert(!memcmp(X4P(0x3d6ee0), "\x48\x3b\x5f\x70", 4) &&
               !memcmp(X4P(0x3d6ee6), "\x4c\x39\x7f\x78", 4));
        assert(!memcmp(X4P(0x785c1f), "\xba\x6d\x00\x00\x00\xff\x90\xe8\x11\x00\x00", 11));
        assert(!memcmp(X4P(0x785c3d), "\xba\x33\x00\x00\x00\xff\x90\xe8\x11\x00\x00", 11));
        X4P(TZ_ZONE_AT + 0x40)[0] ^= 1;
        assert(!tz_live_pins());
        X4P(TZ_ZONE_AT + 0x40)[0] ^= 1;
    }
    X4P(TZ_FIND + 0x40)[0] ^= 1;
    assert(!tz_pins(0));
    X4P(TZ_FIND + 0x40)[0] ^= 1;
    X4P(TZ_PATH_BLOCK + 0x80)[0] ^= 1;
    assert(!tz_pins(0));
    X4P(TZ_PATH_BLOCK + 0x80)[0] ^= 1;
    X4P(TZ_CLEAR_BLOCK + 0x10)[0] ^= 1;
    assert(!tz_pins(0));
    X4P(TZ_CLEAR_BLOCK + 0x10)[0] ^= 1;
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_installed = world_identity_installed;
    unsigned char *prior_thunk = thunk;
    test_tz_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    world_identity_installed = 1;
    thunk = NULL;
    assert(!tz_arm(TZ_ORDER, 1) && !strcmp(tz_stage, "thunk"));
    thunk = make_thunk();
    assert(thunk && thunk_slot_ready(TZ_THUNK));
    unsigned char native[8];
    memcpy(native, X4P(TZ_FIND), 8);
    tz_live = 1; /* left from an earlier install */
    assert(!tz_arm(TZ_ORDER, 0) && tz_arm(TZ_ORDER, 1) && tz_installed && tz_owned() && tz_check() &&
           tz_arm(TZ_ORDER, 1) && !tz_arm(TZ_OBSERVE, 1));
    /* A new install starts without 'live'; armed after it, the tick check also watches FindZoneAt. */
    assert(!tz_live);
    assert(tz_live_arm() && tz_live && tz_check() && tz_live_arm());
    X4P(TZ_ZONE_AT + 0x40)[0] ^= 1;
    assert(!tz_check() && !strcmp(tz_stage, "live_changed"));
    X4P(TZ_ZONE_AT + 0x40)[0] ^= 1;
    tz_failures = 0;
    {
        int32_t jump;
        memcpy(&jump, X4P(TZ_FIND) + 1, 4);
        assert(X4P(TZ_FIND)[0] == 0xe9 && X4P(TZ_FIND) + 5 + jump == thunk + TZ_THUNK + 32 &&
               !memcmp(X4P(TZ_FIND) + 5, native + 5, 3));
        void *continuation, *dispatch;
        memcpy(&continuation, thunk + TZ_THUNK + 5 + 6, 8);
        memcpy(&dispatch, thunk + TZ_THUNK + 32 + 6, 8);
        assert(!memcmp(thunk + TZ_THUNK, native, 5) && continuation == X4P(TZ_FIND) + 5 &&
               dispatch == (void *)tz_find);
    }
    X4P(TZ_SWITCH_BLOCK + 0x20)[0] ^= 1;
    assert(!tz_check() && !strcmp(tz_stage, "block_changed"));
    X4P(TZ_SWITCH_BLOCK + 0x20)[0] ^= 1;
    tz_failures = 0;
    tz_restore();
    assert(tz_restored && !tz_installed && !memcmp(X4P(TZ_FIND), native, 8));
    /* A foreign entry word refuses arming and stays. */
    X4P(TZ_FIND)[0] = 0xcc;
    test_tz_reset();
    assert(!tz_arm(TZ_ORDER, 1) && !strcmp(tz_stage, "pins") && X4P(TZ_FIND)[0] == 0xcc);
    X4P(TZ_FIND)[0] = native[0];
    assert(VirtualFree(thunk, 0, MEM_RELEASE));
    thunk = prior_thunk;
    test_tz_reset();
    world_identity_installed = saved_installed;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("tempzone order native request calls, slot globals, RunPass clear, published view index, creator post time, pins, "
         "live lookup and connect path, tamper refusals and sealed-page arm/restore verified");
}
