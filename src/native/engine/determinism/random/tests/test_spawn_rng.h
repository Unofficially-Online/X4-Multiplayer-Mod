/* native_gate_spawn_rng: the production Generate forwarder over synthetic
 * originals (keyed, observed, null/unreadable state, nesting, unwinding),
 * rows/status bounds, arm refusals and the entry-word CAS in owned memory;
 * with the X4 image, the pinned bodies and the static facts the option
 * relies on. No X4 code runs. */
static uint64_t test_spawn_tls, test_spawn_seen[4], test_spawn_states[2];
static unsigned test_spawn_mode;
static uint64_t *test_spawn_word(void) {
    return &test_spawn_tls;
}
static uint64_t test_spawn_step(uint64_t s) {
    s = s * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    return (s >> 30) | (s << 34);
}
static uintptr_t test_spawn_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, unsigned char e,
                                     uintptr_t f, uintptr_t g, unsigned h, unsigned char i, unsigned char j) {
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    (void)h;
    (void)i;
    (void)j;
    test_spawn_seen[0] = test_spawn_tls;
    for (unsigned n = 0; n < 3; n++) {
        test_spawn_tls = test_spawn_step(test_spawn_tls);
    }
    if (test_spawn_mode == 1) { /* a nested generation (e.g. a subordinate) with its own state */
        test_spawn_mode = 0;
        creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0,
                                  (uintptr_t)&test_spawn_states[1], 0, 0, 0);
        test_spawn_seen[1] = test_spawn_tls;
    }
    if (test_spawn_mode == 2) {
        RaiseException(0xe04d5053, 0, 0, NULL);
    }
    return g;
}
static uintptr_t test_spawn_station_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e,
                                             uintptr_t f, uintptr_t g, uintptr_t h, uintptr_t i, unsigned j) {
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    (void)g;
    (void)i;
    (void)j;
    test_spawn_seen[0] = test_spawn_tls;
    test_spawn_tls = test_spawn_step(test_spawn_tls);
    return h;
}
static uintptr_t test_spawn_station_loadout(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e) {
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    test_spawn_seen[1] = test_spawn_tls;
    test_spawn_tls = test_spawn_step(test_spawn_tls);
    return e;
}
static uintptr_t test_spawn_resarea_orig(uintptr_t area, uintptr_t yield_def, uintptr_t sector,
                                         unsigned char randomize_yield, uintptr_t transform) {
    (void)yield_def;
    (void)sector;
    (void)transform;
    test_spawn_seen[0] = test_spawn_tls;
    if (randomize_yield) {
        test_spawn_tls = test_spawn_step(test_spawn_tls);
    }
    if (test_spawn_mode == 2) {
        RaiseException(0xe04d5053, 0, 0, NULL);
    }
    return area;
}
static uintptr_t test_spawn_mt_orig(uintptr_t network, uintptr_t out_ship, uintptr_t member) {
    (void)network;
    (void)member;
    test_spawn_seen[0] = test_spawn_tls;
    /* Simulate 3 draws (kind + look + name in make_real -> FindNPCGenerator/CreateNPC). */
    for (unsigned n = 0; n < 3; n++) {
        test_spawn_tls = test_spawn_step(test_spawn_tls);
    }
    if (test_spawn_mode == 2) {
        RaiseException(0xe04d5053, 0, 0, NULL);
    }
    return out_ship;
}
static void test_spawn_reset(void) {
    memset(spawn_rng_ring, 0, sizeof(spawn_rng_ring));
    spawn_rng_calls = spawn_rng_keyed = spawn_rng_null = spawn_rng_unreadable = spawn_rng_failures =
            spawn_rng_cursor = spawn_rng_boot_calls = spawn_rng_resarea_calls = spawn_rng_mt_calls = 0;
    spawn_rng_mt_ord_reset();
}
static void test_spawn_rng(void) {
    uint64_t *(*prior)(void) = spawn_rng_word;
    spawn_rng_word = test_spawn_word;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 21;
    ui_thread = GetCurrentThreadId();
    test_spawn_reset();
    spawn_rng_mode = SPAWN_RNG_KEY;
    InterlockedExchange(&spawn_rng_active, 1);
    /* Keyed: the generation runs on lockstep_seed(domain, *state); the caller's word comes back. */
    test_spawn_states[0] = 0x1122334455667788ULL;
    test_spawn_states[1] = 0x99;
    test_spawn_tls = 0xabcdef;
    test_spawn_mode = 0;
    uint64_t key = lockstep_seed(SPAWN_RNG_DOMAIN, test_spawn_states[0], 0, 0, 0, 0);
    assert(creation_generate_execute(test_spawn_generate, 0x1234, 1, 2, 3, 4, 5, 6,
                                     (uintptr_t)&test_spawn_states[0], 8, 9,
                                     10) == (uintptr_t)&test_spawn_states[0]);
    assert(test_spawn_seen[0] == key && test_spawn_tls == 0xabcdef && spawn_rng_calls == 1 &&
           spawn_rng_keyed == 1 && spawn_rng_cursor == 1);
    spawn_rng_row_t *r = &spawn_rng_ring[0];
    assert(r->tick == 21 && r->phase == 3 && r->ui == 1 && r->normal == 1 && r->mode == SPAWN_RNG_KEY &&
           r->state == test_spawn_states[0] && r->key == key && r->caller == 0xabcdef && r->entry == key &&
           r->exit == test_spawn_step(test_spawn_step(test_spawn_step(key))) && r->draws == 3);
    /* Another caller word gives the same generation: the word is not an input. */
    test_spawn_tls = 0x5555;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, (uintptr_t)&test_spawn_states[0],
                              0, 0, 0);
    assert(test_spawn_seen[0] == key && test_spawn_tls == 0x5555 && spawn_rng_ring[1].exit == r->exit);
    /* StationGenerator::Generate (arg 8 = h) and StationGenerator::ApplyLoadout (arg 5 = e) key identically. */
    test_spawn_tls = 0x7777;
    assert(creation_station_generate_execute(test_spawn_station_generate, 0x1234, 1, 2, 3, 4, 5, 6, 7,
                                             (uintptr_t)&test_spawn_states[0], 9,
                                             10) == (uintptr_t)&test_spawn_states[0]);
    assert(test_spawn_seen[0] == key && test_spawn_tls == 0x7777);
    test_spawn_tls = 0x8888;
    assert(creation_station_loadout_execute(test_spawn_station_loadout, 0x1234, 1, 2, 3, 4,
                                            (uintptr_t)&test_spawn_states[0]) ==
           (uintptr_t)&test_spawn_states[0]);
    assert(test_spawn_seen[1] == key && test_spawn_tls == 0x8888);
    /* God{Production,Station}Entry::Spawn key from *(this + 0x170) + 8 (null/unreadable -> native word). */
    struct {
        uint64_t pad, word;
    } fake_god = {0, test_spawn_states[0]};
    unsigned char fake_entry[0x180];
    memset(fake_entry, 0, sizeof(fake_entry));
    *(uintptr_t *)(fake_entry + 0x170) = (uintptr_t)&fake_god;
    test_spawn_tls = 0x9999;
    assert(creation_god_spawn_execute(test_spawn_station_loadout, 0x1234, (uintptr_t)fake_entry, 2, 3, 4,
                                      5) == 5);
    assert(test_spawn_seen[1] == key && test_spawn_tls == 0x9999);
    test_spawn_tls = 0xaaaa;
    assert(creation_god_spawn_execute(test_spawn_station_loadout, 0x1234, 0, 2, 3, 4, 5) == 5);
    assert(test_spawn_seen[1] == 0xaaaa && test_spawn_tls == test_spawn_step(0xaaaa));
    test_spawn_reset();
    spawn_rng_cursor = 2;
    /* Null and unreadable state pointers keep the native word, counted. */
    test_spawn_tls = 0x77;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    uint64_t natural = test_spawn_step(test_spawn_step(test_spawn_step(0x77)));
    assert(test_spawn_seen[0] == 0x77 && test_spawn_tls == natural && spawn_rng_null == 1 &&
           spawn_rng_cursor == 2);
    test_spawn_tls = 0x77;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, (uintptr_t)8, 0, 0, 0);
    assert(test_spawn_seen[0] == 0x77 && spawn_rng_unreadable == 1 && spawn_rng_cursor == 2);
    /* Nesting: the inner state keys the inner generation; the outer stream resumes after it. */
    test_spawn_tls = 0x42;
    test_spawn_mode = 1;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, (uintptr_t)&test_spawn_states[0],
                              0, 0, 0);
    uint64_t outer = test_spawn_step(test_spawn_step(test_spawn_step(key)));
    assert(test_spawn_seen[0] == lockstep_seed(SPAWN_RNG_DOMAIN, 0x99, 0, 0, 0, 0) &&
           test_spawn_seen[1] == outer && test_spawn_tls == 0x42);
    assert(spawn_rng_cursor == 4 && spawn_rng_ring[2].state == 0x99 &&
           spawn_rng_ring[3].state == test_spawn_states[0] && spawn_rng_ring[3].exit == outer);
    /* Unwinding: the caller's word is restored and the scope counts as a failure. */
    test_spawn_tls = 0x31;
    test_spawn_mode = 2;
    int caught = 0;
    __try {
        creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0,
                                  (uintptr_t)&test_spawn_states[0], 0, 0, 0);
    } __except (GetExceptionCode() == 0xe04d5053 ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH) {
        caught = 1;
    }
    assert(caught && test_spawn_tls == 0x31 && spawn_rng_failures == 1 && !spawn_rng_ring[4].normal);
    test_spawn_mode = 0;
    spawn_rng_failures = 0;
    /* Observe: the same key in the row, no write; boot-phase calls are counted. */
    test_spawn_reset();
    spawn_rng_mode = SPAWN_RNG_OBSERVE;
    boot_phase = 2;
    stats.issued = 0;
    test_spawn_tls = 0x99aa;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, (uintptr_t)&test_spawn_states[0],
                              0, 0, 0);
    assert(test_spawn_seen[0] == 0x99aa &&
           test_spawn_tls == test_spawn_step(test_spawn_step(test_spawn_step(0x99aa))) && !spawn_rng_keyed);
    assert(spawn_rng_ring[0].key == key && spawn_rng_ring[0].entry == 0x99aa &&
           spawn_rng_ring[0].phase == 2 && spawn_rng_boot_calls == 1);
    /* Inactive: untouched, uncounted. */
    InterlockedExchange(&spawn_rng_active, 0);
    test_spawn_tls = 0x10;
    creation_generate_execute(test_spawn_generate, 0x1234, 0, 0, 0, 0, 0, 0, (uintptr_t)&test_spawn_states[0],
                              0, 0, 0);
    assert(test_spawn_seen[0] == 0x10 && spawn_rng_calls == 1);
    /* Rows and status stay bounded; evicted rows say so. */
    char row[512], status[512];
    assert(spawn_rng_row(0, row, sizeof(row)) > 0 &&
           strstr(row, "index=0 tick=0 phase=2 ui=1 mode=0 normal=1 state=1122334455667788") &&
           strstr(row, " draws=3") && !spawn_rng_row(1, row, sizeof(row)));
    memset(&spawn_rng_ring[0], 0xff, sizeof(spawn_rng_ring[0]));
    spawn_rng_ring[0].draws = UINT32_MAX - 1;
    int n = spawn_rng_row(0, row, sizeof(row));
    assert(n > 0 && (unsigned)n + 64 < sizeof(row));
    printf("NATIVE_GATE SPAWN_RNG_ROW %s\n", row);
    spawn_rng_calls = spawn_rng_keyed = spawn_rng_null = spawn_rng_unreadable = spawn_rng_failures =
            spawn_rng_boot_calls = spawn_rng_resarea_calls = spawn_rng_mt_calls = INT64_MAX;
    spawn_rng_cursor = INT64_MAX;
    n = spawn_rng_status(status, sizeof(status));
    assert(n > 0 && (unsigned)n + 48 < sizeof(status) && strstr(status, " resarea=") && strstr(status, " mt="));
    assert(spawn_rng_row(0, row, sizeof(row)) > 0 && strstr(row, "evicted=1"));
    test_spawn_reset();
    /* Arming refusals precede any write: phase, tick, thread, the creation
     * trace owning the entry, the pins on the placeholder image. */
    unsigned char *prior_thunk = thunk;
    boot_phase = 0;
    stats.issued = 0;
    boot_phase = 1;
    assert(!spawn_rng_arm(SPAWN_RNG_KEY));
    boot_phase = 0;
    stats.issued = 1;
    assert(!spawn_rng_arm(SPAWN_RNG_KEY));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!spawn_rng_arm(SPAWN_RNG_KEY));
    ui_thread = GetCurrentThreadId();
    thunk = NULL;
    assert(!spawn_rng_arm(SPAWN_RNG_KEY));
    thunk = prior_thunk;
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    if(!spawn_rng_pins()) assert(!spawn_rng_arm(SPAWN_RNG_KEY));
    assert(!spawn_rng_armed && !spawn_rng_installed);
    /* Entry-word CAS, ownership and restoration in owned memory. */
    static const unsigned char entry[8]={0x48,0x89,0x5c,0x24,0x08,0x48,0x89,0x74};uint64_t original;
    unsigned char saved[8];memcpy(saved,X4P(SPAWN_RNG_ENTRY),8);memcpy(X4P(SPAWN_RNG_ENTRY),entry,8);memcpy(&original,entry,8);
    // clang-format on
    spawn_rng_original_word = original;
    spawn_rng_patched_word = original;
    ((unsigned char *)&spawn_rng_patched_word)[0] = 0xe9;
    assert(spawn_rng_swap(original, spawn_rng_patched_word) &&
           !spawn_rng_swap(original, spawn_rng_patched_word));
    spawn_rng_installed = 1;
    spawn_rng_armed = 1;
    assert(spawn_rng_owned());
    X4P(SPAWN_RNG_ENTRY + 7)[0] ^= 1;
    assert(!spawn_rng_owned());
    spawn_rng_restore();
    assert(!spawn_rng_restored && spawn_rng_installed);
    X4P(SPAWN_RNG_ENTRY + 7)[0] ^= 1;
    spawn_rng_restore();
    assert(spawn_rng_restored && !spawn_rng_installed && !memcmp(X4P(SPAWN_RNG_ENTRY), entry, 8) &&
           spawn_rng_owned() && !spawn_rng_active);
    memcpy(X4P(SPAWN_RNG_ENTRY), saved, 8);
    spawn_rng_armed = spawn_rng_restored = 0;
    spawn_rng_original_word = spawn_rng_patched_word = 0;
    /* U::ResourceArea::ResourceArea yield RNG scope: keyed, world_identity fallback, area_idx,
     * randomize_yield == 0 bypass, observe mode, null/unreadable guards, unwind restore, and entry CAS. */
    {
        unsigned char yield_def[0x40];
        unsigned char sector[0x420];
        void *areas_vec[4] = {(void *)0x1000, (void *)0x2000, (void *)0x3000, (void *)0x4000};
        memset(yield_def, 0, sizeof(yield_def));
        memset(sector, 0, sizeof(sector));
        uint64_t max_yield = 1707454ULL;
        uint64_t sector_rid = 0x55443322ULL;
        memcpy(yield_def + 0x30, &max_yield, 8);
        memcpy(sector + 8, &sector_rid, 8);
        uintptr_t vbegin = (uintptr_t)areas_vec;
        uintptr_t vend = (uintptr_t)(areas_vec + 3); /* area_idx = 3 */
        memcpy(sector + X4_OFF_SECTOR_RESOURCE_AREAS, &vbegin, 8);
        memcpy(sector + X4_OFF_SECTOR_RESOURCE_AREAS + 8, &vend, 8);
        test_spawn_reset();
        spawn_rng_mode = SPAWN_RNG_KEY;
        InterlockedExchange(&spawn_rng_active, 1);
        test_spawn_mode = 0;
        /* Fallback to sector_rid when world_identity has no saved mapping. */
        uint64_t ra_key = lockstep_seed(SPAWN_RNG_RESAREA_DOMAIN, sector_rid, 3u, max_yield, 0, 0);
        test_spawn_tls = 0x11111111ULL;
        assert(spawn_rng_resarea_execute(test_spawn_resarea_orig, 0xfeedULL, (uintptr_t)yield_def,
                                         (uintptr_t)sector, 1, 0) == 0xfeedULL);
        assert(test_spawn_seen[0] == ra_key && test_spawn_tls == 0x11111111ULL && spawn_rng_calls == 1 &&
               spawn_rng_keyed == 1 && spawn_rng_cursor == 1);
        /* Different initial TLS word produces the exact same yield draw and restores caller word. */
        uint64_t exit_a = spawn_rng_ring[0].exit;
        test_spawn_tls = 0x99999999ULL;
        assert(spawn_rng_resarea_execute(test_spawn_resarea_orig, 0xfeedULL, (uintptr_t)yield_def,
                                         (uintptr_t)sector, 1, 0) == 0xfeedULL);
        assert(test_spawn_seen[0] == ra_key && test_spawn_tls == 0x99999999ULL &&
               spawn_rng_ring[1].exit == exit_a && spawn_rng_ring[1].draws == 1);
        /* Next area_idx (4) produces a different deterministic seed. */
        vend = (uintptr_t)(areas_vec + 4);
        memcpy(sector + X4_OFF_SECTOR_RESOURCE_AREAS + 8, &vend, 8);
        uint64_t ra_key4 = lockstep_seed(SPAWN_RNG_RESAREA_DOMAIN, sector_rid, 4u, max_yield, 0, 0);
        assert(ra_key4 != ra_key);
        test_spawn_tls = 0x2222ULL;
        assert(spawn_rng_resarea_execute(test_spawn_resarea_orig, 0xbeefULL, (uintptr_t)yield_def,
                                         (uintptr_t)sector, 1, 0) == 0xbeefULL);
        assert(test_spawn_seen[0] == ra_key4 && test_spawn_tls == 0x2222ULL);
        /* randomize_yield == 0 does not touch TLS word or counters. */
        LONG64 calls_before = spawn_rng_calls;
        test_spawn_tls = 0x7777ULL;
        assert(spawn_rng_resarea_execute(test_spawn_resarea_orig, 0x1234ULL, (uintptr_t)yield_def,
                                         (uintptr_t)sector, 0, 0) == 0x1234ULL);
        assert(test_spawn_seen[0] == 0x7777ULL && test_spawn_tls == 0x7777ULL &&
               spawn_rng_calls == calls_before);
        /* Null and unreadable pointers keep native TLS word, counted. */
        test_spawn_tls = 0x3333ULL;
        spawn_rng_resarea_execute(test_spawn_resarea_orig, 0, 0, (uintptr_t)sector, 1, 0);
        assert(test_spawn_seen[0] == 0x3333ULL && spawn_rng_null == 1);
        test_spawn_tls = 0x4444ULL;
        spawn_rng_resarea_execute(test_spawn_resarea_orig, 0, (uintptr_t)8, (uintptr_t)sector, 1, 0);
        assert(test_spawn_seen[0] == 0x4444ULL && spawn_rng_unreadable == 1);
        /* Observe mode records deterministic key without mutating TLS word. */
        spawn_rng_mode = SPAWN_RNG_OBSERVE;
        test_spawn_tls = 0x8888ULL;
        spawn_rng_resarea_execute(test_spawn_resarea_orig, 0, (uintptr_t)yield_def, (uintptr_t)sector, 1, 0);
        assert(test_spawn_seen[0] == 0x8888ULL && test_spawn_tls == test_spawn_step(0x8888ULL));
        /* Unwinding restores caller TLS word and counts a failure. */
        spawn_rng_mode = SPAWN_RNG_KEY;
        test_spawn_mode = 2;
        test_spawn_tls = 0x5151ULL;
        int ra_caught = 0;
        __try {
            spawn_rng_resarea_execute(test_spawn_resarea_orig, 0, (uintptr_t)yield_def, (uintptr_t)sector, 1,
                                      0);
        } __except (GetExceptionCode() == 0xe04d5053 ? EXCEPTION_EXECUTE_HANDLER
                                                     : EXCEPTION_CONTINUE_SEARCH) {
            ra_caught = 1;
        }
        assert(ra_caught && test_spawn_tls == 0x5151ULL && spawn_rng_failures == 1);
        test_spawn_mode = 0;
        InterlockedExchange(&spawn_rng_active, 0);
        test_spawn_reset();
        /* Entry-word CAS, ownership, and restore for U::ResourceArea::ResourceArea. */
        static const unsigned char ra_entry[16] = {0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c,
                                                   0x24, 0x18, 0x48, 0x89, 0x4c, 0x24, 0x08, 0x56};
        unsigned char ra_saved[16];
        memcpy(ra_saved, X4P(SPAWN_RNG_RESAREA_ENTRY), 16);
        memcpy(X4P(SPAWN_RNG_RESAREA_ENTRY), ra_entry, 16);
        assert(spawn_rng_resarea_pins());
        uint64_t ra_orig = 0, ra_patch = 0;
        memcpy(&ra_orig, ra_entry, 8);
        ra_patch = ra_orig;
        ((unsigned char *)&ra_patch)[0] = 0xe9;
        spawn_rng_resarea_original_word = ra_orig;
        spawn_rng_resarea_patched_word = ra_patch;
        assert(spawn_rng_swap_at(SPAWN_RNG_RESAREA_ENTRY, ra_orig, ra_patch));
        spawn_rng_resarea_installed = 1;
        spawn_rng_armed = 1;
        assert(spawn_rng_owned());
        X4P(SPAWN_RNG_RESAREA_ENTRY + 7)[0] ^= 1;
        assert(!spawn_rng_owned());
        X4P(SPAWN_RNG_RESAREA_ENTRY + 7)[0] ^= 1;
        spawn_rng_restore();
        assert(spawn_rng_restored && !spawn_rng_resarea_installed &&
               !memcmp(X4P(SPAWN_RNG_RESAREA_ENTRY), ra_entry, 16));
        memcpy(X4P(SPAWN_RNG_RESAREA_ENTRY), ra_saved, 16);
        spawn_rng_armed = spawn_rng_restored = 0;
        spawn_rng_resarea_original_word = spawn_rng_resarea_patched_word = 0;
    }
    /* U::MassTraffic::MakeRealShip per-(step, zone, ordinal) RNG scope:
     * 1) Two consecutive calls in the same zone with an extra unrelated TLS draw between them still yield
     *    identical pilots on both peers and restore the caller word.
     * 2) Interleaved / reversed zone order on the same tick produces identical per-zone keys (helper-thread safe).
     * 3) Null/unreadable guards, observe mode, unwind restore, and dual call-site CAS/ownership/restore. */
    {
        unsigned char zone_a[0x20], zone_b[0x20];
        unsigned char net_a[0x120], net_b[0x120];
        memset(zone_a, 0, sizeof(zone_a));
        memset(zone_b, 0, sizeof(zone_b));
        memset(net_a, 0, sizeof(net_a));
        memset(net_b, 0, sizeof(net_b));
        uint64_t zid_a = 0x0003eeb3ULL, zid_b = 0x00021628ULL;
        memcpy(zone_a + 8, &zid_a, 8);
        memcpy(zone_b + 8, &zid_b, 8);
        uintptr_t pza = (uintptr_t)zone_a, pzb = (uintptr_t)zone_b;
        memcpy(net_a + X4_OFF_MASS_TRAFFIC_NETWORK_ZONE, &pza, 8);
        memcpy(net_b + X4_OFF_MASS_TRAFFIC_NETWORK_ZONE, &pzb, 8);

        /* Peer 1: two calls in zone_a on tick 60554 with no extra draw between them. */
        stats.issued = 60554;
        test_spawn_reset();
        spawn_rng_mode = SPAWN_RNG_KEY;
        InterlockedExchange(&spawn_rng_active, 1);
        test_spawn_mode = 0;
        test_spawn_tls = 0x11112222ULL;
        assert(spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0xa1, 0) == 0xa1);
        uint64_t p1_call0_entry = test_spawn_seen[0];
        uint64_t p1_call0_exit = spawn_rng_ring[0].exit;
        assert(test_spawn_tls == 0x11112222ULL && spawn_rng_mt_calls == 1 && spawn_rng_keyed == 1);
        assert(spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0xa2, 0) == 0xa2);
        uint64_t p1_call1_entry = test_spawn_seen[0];
        uint64_t p1_call1_exit = spawn_rng_ring[1].exit;
        assert(test_spawn_tls == 0x11112222ULL && p1_call0_entry != p1_call1_entry);

        /* Peer 2: different initial TLS word AND an extra unrelated draw between call 0 and call 1 -> identical pilots. */
        test_spawn_reset();
        test_spawn_tls = 0xdeadbeefULL;
        assert(spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0xa1, 0) == 0xa1);
        assert(test_spawn_seen[0] == p1_call0_entry && spawn_rng_ring[0].exit == p1_call0_exit &&
               test_spawn_tls == 0xdeadbeefULL);
        test_spawn_tls = test_spawn_step(test_spawn_step(test_spawn_tls)); /* extra single-PC draws between calls */
        uint64_t drifted = test_spawn_tls;
        assert(spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0xa2, 0) == 0xa2);
        assert(test_spawn_seen[0] == p1_call1_entry && spawn_rng_ring[1].exit == p1_call1_exit &&
               test_spawn_tls == drifted);

        /* Thread-order invariance: calling (zone_b, zone_a) on same tick yields same keys as (zone_a, zone_b). */
        test_spawn_reset();
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0, 0);
        uint64_t ab_a0 = test_spawn_seen[0];
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_DIRECT, (uintptr_t)net_b, 0, 0);
        uint64_t ab_b0 = test_spawn_seen[0];
        assert(ab_a0 != ab_b0);
        test_spawn_reset();
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_DIRECT, (uintptr_t)net_b, 0, 0);
        uint64_t ba_b0 = test_spawn_seen[0];
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0, 0);
        uint64_t ba_a0 = test_spawn_seen[0];
        assert(ba_a0 == ab_a0 && ba_b0 == ab_b0);

        /* Next tick resets per-zone ordinals cleanly and changes the key. */
        stats.issued = 60555;
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0, 0);
        assert(test_spawn_seen[0] == lockstep_seed(SPAWN_RNG_MT_DOMAIN, 60555u, zid_a, 0u, 0, 0) &&
               test_spawn_seen[0] != ab_a0);

        /* Null/unreadable guards keep native word, counted. */
        test_spawn_tls = 0x3333ULL;
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, 0, 0, 0);
        assert(test_spawn_seen[0] == 0x3333ULL && spawn_rng_null == 1);
        test_spawn_tls = 0x4444ULL;
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)8, 0, 0);
        assert(test_spawn_seen[0] == 0x4444ULL && spawn_rng_unreadable == 1);

        /* Observe mode does not overwrite TLS word. */
        spawn_rng_mode = SPAWN_RNG_OBSERVE;
        test_spawn_tls = 0x6666ULL;
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0, 0);
        assert(test_spawn_seen[0] == 0x6666ULL &&
               test_spawn_tls == test_spawn_step(test_spawn_step(test_spawn_step(0x6666ULL))));

#ifndef X4_RUST_BRIDGE
        /* A sector that was handed over and is not open yet: Zone::Move gets no ship and X4 is not asked; a script gets
         * its ship. */
        uintptr_t no_ship = 1;
        const LONG64 mt_calls = spawn_rng_mt_calls;
        spawn_rng_test_none = 1;
        test_spawn_seen[0] = 0;
        assert(spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE + 5, (uintptr_t)net_a,
                                    (uintptr_t)&no_ship, 0) == (uintptr_t)&no_ship);
        assert(!no_ship && !test_spawn_seen[0] && spawn_rng_mt_calls == mt_calls);
        spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_DIRECT + 5, (uintptr_t)net_a,
                             (uintptr_t)&no_ship, 0);
        assert(test_spawn_seen[0]);
        spawn_rng_test_none = 0;
#endif

        /* Unwinding restores caller TLS word and counts a failure. */
        spawn_rng_mode = SPAWN_RNG_KEY;
        test_spawn_mode = 2;
        test_spawn_tls = 0x7171ULL;
        int mt_caught = 0;
        __try {
            spawn_rng_mt_execute(test_spawn_mt_orig, SPAWN_RNG_MT_CALL_MOVE, (uintptr_t)net_a, 0, 0);
        } __except (GetExceptionCode() == 0xe04d5053 ? EXCEPTION_EXECUTE_HANDLER
                                                     : EXCEPTION_CONTINUE_SEARCH) {
            mt_caught = 1;
        }
        assert(mt_caught && test_spawn_tls == 0x7171ULL && spawn_rng_failures == 1);
        test_spawn_mode = 0;
        InterlockedExchange(&spawn_rng_active, 0);
        test_spawn_reset();

        /* Dual call-site pin, CAS, ownership, and restore in synthetic image memory. */
        unsigned char m_saved[8], d_saved[8];
        memcpy(m_saved, X4P(SPAWN_RNG_MT_CALL_MOVE), 8);
        memcpy(d_saved, X4P(SPAWN_RNG_MT_CALL_DIRECT), 8);
        int32_t rel_m = (int32_t)((intptr_t)X4P(SPAWN_RNG_MT_TARGET) - (intptr_t)(X4P(SPAWN_RNG_MT_CALL_MOVE) + 5));
        int32_t rel_d = (int32_t)((intptr_t)X4P(SPAWN_RNG_MT_TARGET) - (intptr_t)(X4P(SPAWN_RNG_MT_CALL_DIRECT) + 5));
        unsigned char m_orig_b[8] = {0xe8, 0, 0, 0, 0, 0x90, 0x48, 0x8b};
        unsigned char d_orig_b[8] = {0xe8, 0, 0, 0, 0, 0x90, 0x48, 0x8d};
        memcpy(m_orig_b + 1, &rel_m, 4);
        memcpy(d_orig_b + 1, &rel_d, 4);
        memcpy(X4P(SPAWN_RNG_MT_CALL_MOVE), m_orig_b, 8);
        memcpy(X4P(SPAWN_RNG_MT_CALL_DIRECT), d_orig_b, 8);
        assert(spawn_rng_mt_pins());
        uint64_t m_orig = 0, m_patch = 0, d_orig = 0, d_patch = 0;
        memcpy(&m_orig, m_orig_b, 8);
        memcpy(&d_orig, d_orig_b, 8);
        m_patch = m_orig ^ 0x0000001200000000ULL;
        d_patch = d_orig ^ 0x0000003400000000ULL;
        spawn_rng_mt_move_original_word = m_orig;
        spawn_rng_mt_move_patched_word = m_patch;
        spawn_rng_mt_direct_original_word = d_orig;
        spawn_rng_mt_direct_patched_word = d_patch;
        assert(spawn_rng_swap_at(SPAWN_RNG_MT_CALL_MOVE, m_orig, m_patch));
        assert(spawn_rng_swap_at(SPAWN_RNG_MT_CALL_DIRECT, d_orig, d_patch));
        spawn_rng_mt_installed = 1;
        spawn_rng_armed = 1;
        assert(spawn_rng_owned());
        X4P(SPAWN_RNG_MT_CALL_DIRECT + 2)[0] ^= 1;
        assert(!spawn_rng_owned());
        X4P(SPAWN_RNG_MT_CALL_DIRECT + 2)[0] ^= 1;
        spawn_rng_restore();
        assert(spawn_rng_restored && !spawn_rng_mt_installed &&
               !memcmp(X4P(SPAWN_RNG_MT_CALL_MOVE), m_orig_b, 8) &&
               !memcmp(X4P(SPAWN_RNG_MT_CALL_DIRECT), d_orig_b, 8));
        memcpy(X4P(SPAWN_RNG_MT_CALL_MOVE), m_saved, 8);
        memcpy(X4P(SPAWN_RNG_MT_CALL_DIRECT), d_saved, 8);
        spawn_rng_armed = spawn_rng_restored = 0;
        spawn_rng_mt_move_original_word = spawn_rng_mt_move_patched_word = 0;
        spawn_rng_mt_direct_original_word = spawn_rng_mt_direct_patched_word = 0;
    }
    spawn_rng_word = prior;
    stats.active = 0;
    boot_mode = 0;
    boot_phase = 0;
    stats.issued = 0;
    puts("spawn RNG: keyed/observed generator state, caller word restored (nesting, unwinding), null/unreadable kept, rows/status bounds, arm refusals and entry CAS PASS");
}
/* The exact image: pinned bodies and the static facts the option uses. */
static void test_spawn_rng_native_image(const char *path) {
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
    assert(spawn_rng_pins());
    assert(spawn_rng_station_pins());
    assert(spawn_rng_resarea_pins());
    assert(spawn_rng_mt_pins());
    int32_t rel;
    /* U::ResourceArea::ResourceArea calls random.u64 (0x14dde20) at 0x77eb56; 0x78a097 calls it with r9b=1. */
    assert(X4P(0x77eb56)[0] == 0xe8);
    memcpy(&rel, X4P(0x77eb57), 4);
    assert(X4REL(0x77eb5b, rel) == 0x14dde20);
    assert(!memcmp(X4P(0x78a08b), "\x41\xb1\x01", 3) && X4P(0x78a097)[0] == 0xe8);
    memcpy(&rel, X4P(0x78a098), 4);
    assert(X4REL(0x78a09c, rel) == SPAWN_RNG_RESAREA_ENTRY);
    /* Generate keeps its 7th argument (the explicit state) in r15 and passes it to InitializeShip. */
    assert(!memcmp(X4P(0xc841ea), "\x4c\x8b\xbd\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0xc84502), "\x4c\x89\x7c\x24\x30", 5));
    assert(X4P(0xc8452c)[0] == 0xe8);
    memcpy(&rel, X4P(0xc8452d), 4);
    assert(X4REL(0xc84531, rel) == 0xc82060);
    /* InitializeShip generates the loadout with 0x50e4a0 (state not passed) ... */
    assert(X4P(0xc82420)[0] == 0xe8);
    memcpy(&rel, X4P(0xc82421), 4);
    assert(X4REL(0xc82425, rel) == 0x50e4a0);
    assert(X4P(0xc82467)[0] == 0xe8);
    memcpy(&rel, X4P(0xc82468), 4);
    assert(X4REL(0xc8246c, rel) == 0x50e4a0);
    /* ... which draws from the calling thread's TLS word slot+0x318. */
    assert(!memcmp(X4P(0x50e531), "\x41\xbc\x18\x03\x00\x00", 6) &&
           !memcmp(X4P(0x50e537), "\x65\x48\x8b\x04\x25\x58\x00\x00\x00", 9) &&
           !memcmp(X4P(0x50e543), "\x4d\x03\xe6", 3));
    /* The job spawn passes job+0x528 (the per-job state) and steps it itself. */
    assert(!memcmp(X4P(0xf06701), "\x49\x8b\x85\x28\x05\x00\x00", 7) &&
           !memcmp(X4P(0xf06708), "\x48\x89\x44\x24\x30", 5));
    assert(X4P(0xf06735)[0] == 0xe8);
    memcpy(&rel, X4P(0xf06736), 4);
    assert(X4REL(0xf0673a, rel) == 0xc841b0);
    /* JobDB seeds that state: FNV-1a of the job ID xor the seed argument. */
    assert(!memcmp(X4P(0xef8fe7), "\x48\x33\x85\x90\x00\x00\x00\x48\x89\x02", 10) &&
           !memcmp(X4P(0xef90ed), "\x49\x89\x94\x24\x28\x05\x00\x00", 8));
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    puts("spawn RNG native image: Generate/InitializeShip/loadout pins, explicit state into InitializeShip, TLS-word loadout, job state per job PASS");
}
