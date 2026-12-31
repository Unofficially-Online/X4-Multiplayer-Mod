/* Synthetic pathing batches: order, link admission, TLS bracketing, stamp
 * accounting and the budget word's owner checks. No native code is executed. */
#define TEST_PD_AGENTS 6
static unsigned char *test_pd_tls;
static double test_pd_now;
static uint32_t test_pd_bank;
static uint64_t test_pd_order[16];
static unsigned test_pd_calls;
static void test_pd_sync(void) {
    memcpy(test_pd_tls + 0x328, test_pd_tls + 0x300, 8);
    memcpy(test_pd_tls + 0x300, &test_pd_now, 8);
}
/* Mirrors only the observable stamp rule of 0xea2a20. */
static void test_pd_refresh(void *controller) {
    unsigned char *c = controller, *object = *(unsigned char **)(c + 0x28);
    double now, last;
    memcpy(&now, test_pd_tls + 0x300, 8);
    memcpy(&last, c + 0xc0, 8);
    assert(test_pd_calls < 16);
    test_pd_order[test_pd_calls++] = *(uint64_t *)(object + 8);
    if (now > last && *(uint32_t *)(c + 0xc8) != test_pd_bank) {
        memcpy(c + 0xc0, &now, 8);
        *(uint32_t *)(c + 0xc8) = test_pd_bank;
    }
}
typedef struct {
    unsigned char node[0x18], agent[0xf90], object[0x210], controller[0xd8];
} test_pd_ship; /* native Agent is 0xf90 bytes */
static void test_pd_agent(test_pd_ship *s, unsigned char *agent) {
    *(unsigned char **)(s->controller + 0x40) = agent;
}
static void test_pd_link(test_pd_ship *s, uint64_t id, unsigned char *sentinel_prev, unsigned char *next) {
    memset(s, 0, sizeof(*s));
    *(unsigned char **)(s->node) = sentinel_prev;
    *(unsigned char **)(s->node + 8) = next;
    *(unsigned char **)(s->node + 0x10) = s->agent;
    *(unsigned char **)(s->agent + 0xef0) = s->object;
    *(uint64_t *)(s->object + 8) = id;
    *(unsigned char **)(s->object + 0x200) = s->controller;
    *(unsigned char **)(s->controller) = X4P(PATH_DET_NAV_VTABLE);
    *(unsigned char **)(s->controller + 0x28) = s->object;
    *(unsigned char **)(s->controller + 0x30) = s->agent + 0xad0;
    test_pd_agent(s, s->agent);
    double loaded = 1.0;
    memcpy(s->controller + 0xc0, &loaded, 8);
    *(uint32_t *)(s->controller + 0xc8) = 0;
}
/* The radix sort against qsort with path_det_item_order: random keys of the three classes, shared high bytes (passes
 * skipped), small and large counts. */
static void test_path_det_sort(void) {
    static path_det_item a[5000], b[5000];
    uint64_t x = 0x9e3779b97f4a7c15ULL;
    static const unsigned sizes[] = {0, 1, 2, 3, 17, 256, 4999};
    for (unsigned r = 0; r < sizeof(sizes) / sizeof(*sizes); r++) {
        for (unsigned shape = 0; shape < 3; shape++) {
            unsigned n = sizes[r];
            for (unsigned i = 0; i < n; i++) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                uint64_t id = shape == 0   ? x
                              : shape == 1 ? (0x7000000000000000ULL | (x & 0xffffffULL))
                                           : (x & 0xffffULL) * 977u + i;   /* unique per class */
                if (shape == 1) {
                    id += (uint64_t)i << 24;
                }
                a[i].id = id;
                a[i].klass = (uint32_t)(x >> 61) % 3u;
                a[i].controller = (unsigned char *)(uintptr_t)(i + 1);
            }
            memcpy(b, a, sizeof(a[0]) * n);
            path_det_sort_items(a, n);
            qsort(b, n, sizeof(b[0]), path_det_item_order);
            for (unsigned i = 0; i < n; i++) {
                assert(a[i].id == b[i].id && a[i].klass == b[i].klass && a[i].controller == b[i].controller);
            }
        }
    }
    printf("path determinism radix order equals qsort's PASS\n");
}
#ifdef X4MP_RUST_PATH_DETERMINISM
/* Compare complete output streams, including invalidations, cursor changes and failed walks. */
static void test_pd_collect(unsigned char *manager, test_pd_ship *ships, unsigned char *batch,
                            unsigned char *nav) {
    typedef struct {
        int ok;
        unsigned count;
        uint64_t skipped, hash;
        path_det_item items[TEST_PD_AGENTS];
    } result;
    static result reference[256];
    char status[3200];
    const unsigned modes[] = {0, 2, 1};
    for (unsigned run = 0; run < 3; ++run) {
        const unsigned mode = modes[run];
        assert(SetEnvironmentVariableA("X4MP_PATH_COLLECT", mode == 1 ? "1" : mode == 2 ? "2" : "0"));
        path_det_seq_valid = path_det_items_valid = 0;
        uint32_t random = 21;
        for (unsigned i = 0; i < 256; ++i) {
            random = 1664525u * random + 1013904223u;
            uint64_t runtime = i < 2 ? 20 : (random & 15) == 0 ? 10 : 100 + random % 17;
            memcpy(ships[5].object + 8, &runtime, sizeof(runtime));
            test_pd_agent(&ships[4], (random & 16) ? ships[4].agent : NULL);
            unsigned char *cursor = ships[(random >> 6) & 1].node;
            uint64_t members = i == 128 ? 1 : 2;
            memcpy(batch + 3 * sizeof(cursor), &cursor, sizeof(cursor));
            memcpy(batch + 8, &members, sizeof(members));
            result got = {0};
            got.ok = path_det_collect(manager, nav, &got.count, &got.skipped);
            got.hash = path_det_walk_hash;
            assert(got.count <= TEST_PD_AGENTS);
            memcpy(got.items, path_det_items, got.count * sizeof(path_det_item));
            if (mode == 0) {
                reference[i] = got;
            } else {
                assert(!memcmp(&got, &reference[i], sizeof(got)));
            }
        }
        assert(path_det_status(status, sizeof(status)));
        if (mode) {
            assert(strstr(status, "collect_mismatch=0") && !strstr(status, "retain=0"));
            assert((strstr(status, "seq_bytes_saved=0") != NULL) == (mode == 2));
        }
    }
    assert(SetEnvironmentVariableA("X4MP_PATH_COLLECT", "0"));
    unsigned char *none = NULL;
    const uint64_t runtime = 20;
    memcpy(batch + 3 * sizeof(none), &none, sizeof(none));
    memcpy(ships[5].object + 8, &runtime, sizeof(runtime));
    test_pd_agent(&ships[4], ships[4].agent);
    path_det_seq_valid = path_det_items_valid = 0;
    printf("path collect cached sequence, cursor and changed links PASS\n");
}
/* A ship that rides as a highway's traffic: X4 has a HighwayShipController in front of the ship's own (+0x80). On one
 * client the ride began with the ship refreshed behind the swap, on the other in its Move, before it. Without the walk
 * X4's rule keeps each where it is, one pass apart, for the whole ride; walked, both take the same pass. */
static void test_pd_riders(unsigned char *tls) {
    static test_pd_ship ship;
    static unsigned char manager[0x220], batch[0x20], sentinel[0x18], front[0x90];
    static world_identity_entry identities[WORLD_IDENTITY_CAPACITY];
    world_identity_entry *prior = world_identities;
    const LONG64 prior_count = world_identity_count;
    uint64_t hash[2][2];
    world_identities = identities;
    world_identity_count = 0;
    assert(world_identity_record(10, 990));
    *(uint64_t *)(batch + 8) = 1;
    *(unsigned char **)(batch + 0x10) = sentinel;
    *(unsigned char **)(sentinel + 8) = ship.node;
    *(unsigned char **)(manager + 0x180) = batch;
    *(unsigned char **)(manager + 0x188) = batch + 0x20;
    *(unsigned char **)front = X4P(X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090);
    *(unsigned char **)(front + 0x80) = ship.controller;
    test_pd_tls = tls;
    for (unsigned walked = 0; walked < 2; walked++) {
        for (unsigned client = 0; client < 2; client++) {
            test_pd_link(&ship, 10, sentinel, sentinel);
            *(unsigned char **)(ship.object + 0x200) = front;
            *(uint32_t *)(ship.controller + 0xc8) = client; /* the second one's stamp is old: the ship slept */
            path_det_seq_valid = path_det_items_valid = 0;
            path_det_skipped = 0;
            uint32_t behind = 0; /* the bank the ship has behind the swap, by step */
            for (unsigned step = 0; step < 6; step++) {
                double t = 10.0 + step;
                memcpy(tls + 0x300, &t, 8);
                test_pd_bank = step & 1u;
                test_pd_calls = 0;
                test_pd_refresh(ship.controller); /* its Move */
                test_pd_bank ^= 1u; /* the swap */
                if (walked) {
                    test_pd_now = t + 1.0;
                    assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls,
                                                  X4P(PATH_DET_NAV_VTABLE), &test_pd_bank));
                }
                test_pd_refresh(ship.controller); /* whoever draws it */
                behind |= (uint32_t)(*(uint32_t *)(ship.controller + 0xc8) == test_pd_bank) << step;
            }
            hash[walked][client] = walked ? path_det_stamp_hash : 0;
            assert(behind == (walked || !client ? 0x3fu : 0u));
            assert(!path_det_skipped);
        }
    }
    assert(hash[1][0] == hash[1][1]);
    char status[3200];
    assert(path_det_status(status, sizeof(status)) && strstr(status, " riders=1/"));
    /* The ride is over: the ship's own controller is the ship's again, and the list is as it was. */
    *(unsigned char **)(ship.object + 0x200) = ship.controller;
    unsigned count = 0;
    uint64_t skipped = 1;
    assert(path_det_collect(manager, X4P(PATH_DET_NAV_VTABLE), &count, &skipped) && count == 1 && !skipped);
    /* Nothing behind it: left out, as every ship without a path. */
    *(unsigned char **)(ship.object + 0x200) = front;
    *(unsigned char **)(front + 0x80) = NULL;
    assert(path_det_collect(manager, X4P(PATH_DET_NAV_VTABLE), &count, &skipped) && !count && skipped == 1);
    world_identities = prior;
    world_identity_count = prior_count;
    path_det_seq_valid = path_det_items_valid = 0;
    printf("path determinism: a highway's riding ship is walked, one pass on every client PASS\n");
}
#endif

static void test_path_determinism(void) {
    test_path_det_sort();
    static test_pd_ship ships[TEST_PD_AGENTS];
    static unsigned char manager[0x220], batches[3][0x20], sentinels[3][0x18], tls[0x400];
    /* Batch 0 (vector +0x180): ids 50,10; batch 1 (+0x180): 40 and a
     * PlayerController-like owner; batch 2 (+0x198): 30,20. */
    const uint64_t ids[TEST_PD_AGENTS] = {50, 10, 40, 99, 30, 20};
    const unsigned members[3] = {2, 2, 2};
    unsigned k = 0;
    memset(manager, 0, sizeof(manager));
    for (unsigned b = 0; b < 3; b++) {
        unsigned char *sentinel = sentinels[b];
        memset(batches[b], 0, 0x20);
        *(uint64_t *)(batches[b] + 8) = members[b];
        *(unsigned char **)(batches[b] + 0x10) = sentinel;
        *(unsigned char **)(sentinel + 8) = ships[k].node;
        for (unsigned i = 0; i < members[b]; i++, k++) {
            test_pd_link(&ships[k], ids[k], sentinel, i + 1 < members[b] ? ships[k + 1].node : sentinel);
        }
    }
    *(unsigned char **)(ships[3].controller) = X4P(0x2c39500); /* not an exact NavigationController */
    *(unsigned char **)(manager + 0x180) = batches[0];
    *(unsigned char **)(manager + 0x188) = batches[0] + 0x40;
    *(unsigned char **)(manager + 0x198) = batches[2];
    *(unsigned char **)(manager + 0x1a0) = batches[2] + 0x20;
    *(uint32_t *)(ships[2].controller + 0xc8) = 1; /* already current for bank 1 */
    test_pd_tls = tls;
    memset(tls, 0, sizeof(tls));
    double before = 5.0, previous = 4.5;
    memcpy(tls + 0x300, &before, 8);
    memcpy(tls + 0x328, &previous, 8);
    test_pd_now = 6.0;
    test_pd_bank = 1;
    test_pd_calls = 0;
    path_det_frames = path_det_stamped = path_det_current = path_det_stale = path_det_skipped =
            path_det_unmapped = 0;
    /* Saved IDs reverse the runtime order; runtime 20 is absent from the save. */
    static world_identity_entry identities[WORLD_IDENTITY_CAPACITY];
    world_identity_entry *prior = world_identities;
    LONG64 prior_count = world_identity_count;
    memset(identities, 0, sizeof(identities));
    world_identities = identities;
    const uint64_t mapped[4] = {10, 30, 40, 50};
    for (unsigned i = 0; i < 4; i++) {
        assert(world_identity_record(mapped[i], 1000 - mapped[i]));
    }
    unsigned char *nav = X4P(PATH_DET_NAV_VTABLE);
    assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, nav, &test_pd_bank));
    const uint64_t sorted[5] = {50, 40, 30, 10, 20};
    assert(test_pd_calls == 5 && !memcmp(test_pd_order, sorted, sizeof(sorted)) && path_det_unmapped == 1);
    assert(!memcmp(tls + 0x300, &before, 8) && !memcmp(tls + 0x328, &previous, 8)); /* TLS bracket restored */
    assert(path_det_frames == 1 && path_det_last_count == 5 && path_det_stamped == 4 &&
           path_det_current == 1 && !path_det_stale && path_det_skipped == 1 &&
           !strcmp(path_det_stage, "done"));
    double t;
    memcpy(&t, ships[0].controller + 0xc0, 8);
    assert(t == 6.0 && *(uint32_t *)(ships[0].controller + 0xc8) == 1);
    memcpy(&t, ships[2].controller + 0xc0, 8);
    assert(t == 1.0); /* observer-current stamps are left alone */
    uint64_t order = path_det_order_hash, stamps = path_det_stamp_hash;
    /* Next frame: bank flips, every admitted controller is stamped in the same order. */
    double later = 5.5;
    memcpy(tls + 0x300, &later, 8);
    test_pd_now = 6.5;
    test_pd_bank = 0;
    test_pd_calls = 0;
    assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                  &test_pd_bank));
    assert(path_det_order_hash == order && path_det_stamp_hash != stamps && path_det_stamped == 9 &&
           path_det_current == 1);
    /* The stamp hash is relative to the live bank: a client whose physical
     * bank phase is flipped, with consistently imported cursors, hashes equal. */
    uint64_t phase_hash[2];
    for (unsigned run = 0; run < 2; run++) {
        for (unsigned i = 0; i < TEST_PD_AGENTS; i++) {
            double loaded = 1.0;
            memcpy(ships[i].controller + 0xc0, &loaded, 8);
            *(uint32_t *)(ships[i].controller + 0xc8) = run;
        }
        *(uint32_t *)(ships[2].controller + 0xc8) = !run; /* current in both phases */
        double start = 5.5;
        memcpy(tls + 0x300, &start, 8);
        test_pd_now = 6.5;
        test_pd_bank = !run;
        test_pd_calls = 0;
        assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                      &test_pd_bank));
        assert(path_det_last_bank == !run);
        phase_hash[run] = path_det_stamp_hash;
    }
    assert(phase_hash[0] == phase_hash[1] && path_det_order_hash == order);
    /* Time that does not advance refuses before any refresh; TLS still restored. */
    test_pd_now = 5.5;
    test_pd_calls = 0;
    assert(!path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                   &test_pd_bank));
    assert(!test_pd_calls && !strcmp(path_det_stage, "time") && !memcmp(tls + 0x300, &later, 8));
    /* A member count that does not close the ring, or a duplicate ID, refuses. */
    *(uint64_t *)(batches[2] + 8) = 3;
    test_pd_now = 7.0;
    assert(!path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                   &test_pd_bank) &&
           !test_pd_calls);
    *(uint64_t *)(batches[2] + 8) = 2;
    *(uint64_t *)(ships[5].object + 8) = 10; /* same saved ID as ship 1 */
    assert(!path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                   &test_pd_bank) &&
           !strcmp(path_det_stage, "duplicate") && !test_pd_calls);
    *(uint64_t *)(ships[5].object + 8) = 20;
#ifdef X4MP_RUST_PATH_DETERMINISM
    test_pd_collect(manager, ships, batches[0], nav);
    test_pd_riders(tls);
#endif
    world_identities = prior;
    world_identity_count = prior_count;
    /* Budget word: native value only, one tracked manager, restore only while published. */
    static unsigned char other[0x220];
    uint64_t native = PATH_DET_BUDGET_NATIVE, lifted = PATH_DET_BUDGET_LIFTED;
    path_det_budget_manager = NULL;
    path_det_budget_applied = path_det_budget_restored = 0;
    path_det_budget_frames = 0;
    *(uint64_t *)(manager + 0x218) = native + 1;
    assert(!path_det_budget_frame(manager) && !path_det_budget_applied);
    *(uint64_t *)(manager + 0x218) = native;
    assert(path_det_budget_frame(manager) && *(uint64_t *)(manager + 0x218) == lifted);
    assert(path_det_budget_frame(manager) && path_det_budget_frames == 2);
    memcpy(other + 0x218, &native, 8);
    assert(!path_det_budget_frame(other) && *(uint64_t *)(other + 0x218) == native);
    *(unsigned char **)(X4P(PATH_DET_MANAGER)) = other;
    path_det_restore();
    assert(path_det_budget_applied && !path_det_budget_restored && *(uint64_t *)(manager + 0x218) == lifted);
    *(unsigned char **)(X4P(PATH_DET_MANAGER)) = manager;
    path_det_restore();
    assert(!path_det_budget_applied && path_det_budget_restored && *(uint64_t *)(manager + 0x218) == native);
    *(unsigned char **)(X4P(PATH_DET_MANAGER)) = NULL;
    path_det_budget_manager = NULL;
    path_det_budget_restored = 0;
    /* Arming needs an active boot gate with the serial pathing join. */
    assert(!path_det_arm(1) && !path_det_armed);
    char status[512];
    assert(path_det_status(status, sizeof(status)) && strstr(status, "armed=0 mask=0 "));
    /* Players' controllers (rel16 satellite: the stand-up's NavigationController took a PlayerController's lazy stamp): a
     * U::PlayerController and a slot's private copy of its vtable are walked and stamped in saved-ID order with the
     * NavigationControllers; another controller class is still skipped. */
    {
        static test_pd_ship players[4];
        static unsigned char pbatch[0x20], psentinel[0x18], pmanager[0x220];
        const uint64_t pids[4] = {10, 30, 40, 50};
        memset(pmanager, 0, sizeof(pmanager));
        memset(pbatch, 0, sizeof(pbatch));
        memset(psentinel, 0, sizeof(psentinel));
        *(uint64_t *)(pbatch + 8) = 4;
        *(unsigned char **)(pbatch + 0x10) = psentinel;
        *(unsigned char **)(psentinel + 8) = players[0].node;
        for (unsigned i = 0; i < 4; i++) {
            test_pd_link(&players[i], pids[i], psentinel, i + 1 < 4 ? players[i + 1].node : psentinel);
        }
        *(unsigned char **)(players[1].controller) =
                X4P(PATH_DET_PLAYER_VTABLE); /* slot 1's PlayerController */
        *(unsigned char **)(players[2].controller) =
                (unsigned char *)&pslots[2].vt.slots[0]; /* slot 2's, under its vtable copy */
        *(unsigned char **)(players[3].controller) = X4P(0x2c39500); /* another class: not walked */
        assert(path_det_admits(X4P(PATH_DET_PLAYER_VTABLE), X4P(PATH_DET_NAV_VTABLE)) &&
               path_det_admits((const unsigned char *)&pslots[3].vt.slots[0], X4P(PATH_DET_NAV_VTABLE)) &&
               !path_det_admits(X4P(0x2c39500), X4P(PATH_DET_NAV_VTABLE)) &&
               !path_det_admits(NULL, X4P(PATH_DET_NAV_VTABLE)));
        *(unsigned char **)(pmanager + 0x180) = pbatch;
        *(unsigned char **)(pmanager + 0x188) = pbatch + 0x20;
        *(unsigned char **)(pmanager + 0x198) = pbatch + 0x20;
        *(unsigned char **)(pmanager + 0x1a0) = pbatch + 0x20;
        static world_identity_entry pidentities[WORLD_IDENTITY_CAPACITY];
        world_identity_entry *pprior = world_identities;
        LONG64 pprior_count = world_identity_count;
        memset(pidentities, 0, sizeof(pidentities));
        world_identities = pidentities;
        world_identity_count = 0;
        for (unsigned i = 0; i < 4; i++) {
            assert(world_identity_record(pids[i], 1000 - pids[i]));
        }
        path_det_seq_valid = path_det_items_valid = 0;
        /* Two stale player stamps, as two clients' readers left them (229.44 and 231.04 in
         * rel16): both end as the step's. */
        double stale = 229.44;
        memcpy(players[1].controller + 0xc0, &stale, 8);
        *(uint32_t *)(players[1].controller + 0xc8) = 0;
        stale = 231.04;
        memcpy(players[2].controller + 0xc0, &stale, 8);
        *(uint32_t *)(players[2].controller + 0xc8) = 0;
        double start = 231.4;
        memcpy(tls + 0x300, &start, 8);
        test_pd_now = 231.4447;
        test_pd_bank = 1;
        test_pd_calls = 0;
        path_det_frames = path_det_stamped = path_det_current = path_det_stale = path_det_skipped =
                path_det_unmapped = 0;
        assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, pmanager, tls, X4P(PATH_DET_NAV_VTABLE),
                                      &test_pd_bank));
        const uint64_t porder[3] = {40, 30, 10}; /* saved 960, 970, 990 */
        assert(test_pd_calls == 3 && !memcmp(test_pd_order, porder, sizeof(porder)) &&
               path_det_skipped == 1 && path_det_last_count == 3);
        for (unsigned i = 0; i < 3; i++) {
            double t;
            memcpy(&t, players[i].controller + 0xc0, 8);
            assert(t == 231.4447 && *(uint32_t *)(players[i].controller + 0xc8) == 1);
        }
        world_identities = pprior;
        world_identity_count = pprior_count;
        path_det_seq_valid = path_det_items_valid = 0;
    }
    printf("path determinism order/admission/players/TLS bracket/stamp/budget owner tests PASS\n");
}
/* native_gate_nav_walk_stamp (path_det_restamp): the 12600 split on synthetic controllers. Three batched
 * ships; on one client a reader refreshes ship 20 between the bank flip and the walk, at its own time (5.75:
 * the walk's is 6.0), with the same bank. Off: that client's walk finds ship 20 current and leaves the
 * reader's stamp, the stamps hash parts.
 * On: the walk writes its own stamp there too, both clients equal; the current
 * count still tells the early read. */
static unsigned test_pd_slot;
static unsigned test_pd_early_slot(void) {
    return test_pd_slot;
}
static uint64_t test_pd_restamp_client(test_pd_ship *ships, unsigned char *manager, unsigned char *tls,
                                       int early, double *stamp20) {
    for (unsigned i = 0; i < 3; i++) {
        double loaded = 1.0;
        memcpy(ships[i].controller + 0xc0, &loaded, 8);
        *(uint32_t *)(ships[i].controller + 0xc8) = 0;
    }
    path_det_seq_valid = 0;
    path_det_items_valid = 0;
    test_pd_tls = tls;
    double before = 5.0;
    memcpy(tls + 0x300, &before, 8);
    test_pd_bank = 1;
    if (early) {
        double at = 5.75;
        memcpy(tls + 0x300, &at, 8);
        test_pd_refresh(ships[1].controller);
        memcpy(tls + 0x300, &before, 8);
    }
    test_pd_now = 6.0;
    test_pd_calls = 0;
    path_det_current = path_det_restamped = 0;
    assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                  &test_pd_bank));
    memcpy(stamp20, ships[1].controller + 0xc0, 8);
    assert(*(uint32_t *)(ships[1].controller + 0xc8) == 1);
    return path_det_stamp_hash;
}
static void test_path_det_restamp(void) {
    static test_pd_ship ships[3];
    static unsigned char manager[0x220], batch[0x20], sentinel[0x18], tls[0x400];
    memset(manager, 0, sizeof(manager));
    memset(batch, 0, sizeof(batch));
    memset(sentinel, 0, sizeof(sentinel));
    memset(tls, 0, sizeof(tls));
    *(uint64_t *)(batch + 8) = 3;
    *(unsigned char **)(batch + 0x10) = sentinel;
    *(unsigned char **)(sentinel + 8) = ships[0].node;
    const uint64_t ids[3] = {10, 20, 30};
    for (unsigned i = 0; i < 3; i++) {
        test_pd_link(&ships[i], ids[i], sentinel, i + 1 < 3 ? ships[i + 1].node : sentinel);
    }
    *(unsigned char **)(manager + 0x180) = batch;
    *(unsigned char **)(manager + 0x188) = batch + 0x20;
    world_identity_entry *identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*identities));
    assert(identities);
    world_identity_entry *prior = world_identities;
    LONG64 prior_count = world_identity_count;
    world_identities = identities;
    world_identity_count = 0;
    for (unsigned i = 0; i < 3; i++) {
        assert(world_identity_record(ids[i], 1000 - ids[i]));
    }
    const LONG saved = path_det_restamp;
    double s;
    path_det_restamp = 0;
    const uint64_t plain = test_pd_restamp_client(ships, manager, tls, 0, &s);
    assert(s == 6.0 && path_det_current == 0);
    const uint64_t early = test_pd_restamp_client(ships, manager, tls, 1, &s);
    assert(s == 5.75 && path_det_current == 1 && !path_det_restamped &&
           early != plain); /* the reader's stamp stays: parted */
    path_det_restamp = 1;
    const uint64_t a = test_pd_restamp_client(ships, manager, tls, 0, &s);
    assert(s == 6.0 && !path_det_restamped && a == plain);
    const uint64_t b = test_pd_restamp_client(ships, manager, tls, 1, &s);
    assert(s == 6.0 && path_det_current == 1 && path_det_restamped == 1 &&
           b == plain); /* the walk's stamp: equal */
    {
        char status[800];
        assert(path_det_status(status, sizeof(status)) &&
               strstr(status, " restamp=1 restamped=1 early=0:0 "));
    }
    /* The test switch: client 1 (slot 1) refreshes the first controller before the walk
     * every tick; client 2 does not. */
    path_det_early_slot_test = test_pd_early_slot;
    path_det_early_every = 1;
    path_det_early_count = 1;
    const uint64_t issued_before = stats.issued;
    stats.issued = 7;
    for (unsigned on = 0; on < 2; on++) {
        path_det_restamp = on;
        uint64_t h[2];
        double st[2];
        for (unsigned slot = 1; slot <= 2; slot++) {
            test_pd_slot = slot;
            path_det_early_calls = path_det_early_refreshed = 0;
            for (unsigned i = 0; i < 3; i++) {
                double loaded = 1.0;
                memcpy(ships[i].controller + 0xc0, &loaded, 8);
                *(uint32_t *)(ships[i].controller + 0xc8) = 0;
            }
            path_det_seq_valid = 0;
            path_det_items_valid = 0;
            double before = 5.0;
            memcpy(tls + 0x300, &before, 8);
            test_pd_bank = 1;
            test_pd_now = 6.0;
            test_pd_calls = 0;
            path_det_current = path_det_restamped = 0;
            assert(path_det_refresh_frame(test_pd_refresh, test_pd_sync, manager, tls,
                                          X4P(PATH_DET_NAV_VTABLE), &test_pd_bank));
            memcpy(&st[slot - 1], path_det_items[0].controller + 0xc0, 8);
            h[slot - 1] = path_det_stamp_hash; /* the walk's first: the early one */
            assert(slot == 1 ? path_det_early_calls == 1 && path_det_early_refreshed == 1 &&
                                       path_det_current == 1
                             : !path_det_early_calls && !path_det_current);
            assert(!memcmp(tls + 0x300, &before, 8));
        }
        if (!on) {
            assert(st[0] == nextafter(5.0, INFINITY) && st[1] == 6.0 && h[0] != h[1]); /* parted */
        } else {
            assert(st[0] == 6.0 && st[1] == 6.0 && h[0] == h[1]); /* the walk's stamp: equal */
        }
    }
    path_det_early_slot_test = NULL;
    path_det_early_every = path_det_early_count = 0;
    stats.issued = issued_before;
    /* Arming: after the walk is armed (bit 1), before the first admitted frame, on the UI thread. */
    path_det_restamp = 0;
    const LONG armed = path_det_armed;
    const unsigned mask = path_det_mask;
    path_det_armed = 0;
    assert(!path_det_restamp_arm() && !path_det_restamp);
    path_det_armed = 1;
    path_det_mask = PATH_DET_BUDGET_BIT;
    assert(!path_det_restamp_arm());
    path_det_mask = PATH_DET_REFRESH_BIT;
    const DWORD ui_saved = ui_thread;
    const int active = stats.active;
    const uint64_t issued = stats.issued;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 1;
    assert(!path_det_restamp_arm());
    stats.issued = 0;
    assert(path_det_restamp_arm() && path_det_restamp && path_det_restamp_arm());
    ui_thread = ui_saved;
    stats.active = active;
    stats.issued = issued;
    path_det_armed = armed;
    path_det_mask = mask;
    path_det_restamp = saved;
    world_identities = prior;
    world_identity_count = prior_count;
    free(identities);
    path_det_seq_valid = 0;
    path_det_items_valid = 0;
    printf("path determinism restamp: a controller refreshed before the walk by a reader at its own time gets the walk's "
           "stamp (off: the stamps hash parts, on: equal, counted restamped, the early read still counted current) PASS\n");
}
/* The hotfix's players (determinism/navigation/path_determinism.h top): a player's controller under its two
 * lazy reader orders, on every build the gate accepts. One step: [client A only: its own view's zone update,
 * before the walk, at the step's time or at another thread's] -> the walk (the pre-swap bank, the step's
 * time) -> the swap (the bank of the step's pass becomes the read bank) -> the player's update (after the
 * swap, the step's time). Client B has no reader before the walk. Each refresh of the player's controller is
 * logged as (time, pass of the bank it took): what its waypoint events are posted with. The clients start
 * from the same state in opposite physical bank phases. */
#define TEST_PDP_STEPS 12u
typedef struct {
    double t;
    int pass;
} test_pdp_take;
static test_pdp_take test_pdp_log[2][TEST_PDP_STEPS * 2u];
static unsigned test_pdp_taken[2], test_pdp_client_index;
static int test_pdp_pass[2]; /* the pass whose data each physical bank holds */
static unsigned char *test_pdp_player; /* the player's controller: only its refreshes are logged */
static void test_pdp_refresh(void *controller) { /* 0xea2a20's stamp rule, as test_pd_refresh */
    unsigned char *c = controller;
    double now, last;
    memcpy(&now, test_pd_tls + 0x300, 8);
    memcpy(&last, c + 0xc0, 8);
    if (!(now > last) || *(uint32_t *)(c + 0xc8) == test_pd_bank) {
        return;
    }
    memcpy(c + 0xc0, &now, 8);
    *(uint32_t *)(c + 0xc8) = test_pd_bank;
    unsigned *n = &test_pdp_taken[test_pdp_client_index];
    if (c == test_pdp_player) {
        assert(*n < TEST_PDP_STEPS * 2u);
        test_pdp_log[test_pdp_client_index][*n].t = now;
        test_pdp_log[test_pdp_client_index][*n].pass = test_pdp_pass[test_pd_bank];
        ++*n;
    }
}
static void test_pdp_read(unsigned char *c, double at) {
    double held;
    memcpy(&held, test_pd_tls + 0x300, 8);
    memcpy(test_pd_tls + 0x300, &at, 8);
    test_pdp_refresh(c);
    memcpy(test_pd_tls + 0x300, &held, 8);
}
/* early: 0 none (client B), 1 at the step's time (client 1's zone update in apend3), 2 at another thread's (half a step
 * earlier). Returns the last walk's stamps hash; *stale the walk's stale count. */
static uint64_t test_pdp_client(test_pd_ship *ships, unsigned char *manager, unsigned char *tls,
                                const unsigned char *vtable, unsigned client, int early, uint32_t phase,
                                uint64_t *stale) {
    for (unsigned i = 0; i < 2; i++) {
        double loaded = 10.0;
        memcpy(ships[i].controller + 0xc0, &loaded, 8);
        *(uint32_t *)(ships[i].controller + 0xc8) = phase ^ 1u;
    }
    *(const unsigned char **)(ships[0].controller) = X4P(PATH_DET_NAV_VTABLE);
    *(const unsigned char **)(ships[1].controller) = vtable;
    test_pd_tls = tls;
    test_pd_bank = phase;
    test_pdp_pass[phase] = 0;
    test_pdp_pass[phase ^ 1u] = -1;
    test_pdp_client_index = client;
    test_pdp_taken[client] = 0;
    test_pdp_player = ships[1].controller;
    path_det_seq_valid = path_det_items_valid = 0;
    path_det_stale = path_det_current = path_det_restamped = 0;
    for (unsigned f = 1; f <= TEST_PDP_STEPS; f++) {
        const double t = 10.0 + 0.25 * f, previous = t - 0.25;
        memcpy(tls + 0x300, &previous, 8); /* the walk's thread: the last step's time */
        if (early) {
            test_pdp_read(ships[1].controller,
                          early == 1 ? t : t - 0.125); /* the zone update of the player's own view */
        }
        test_pd_now = t;
        assert(path_det_refresh_frame(test_pdp_refresh, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                      &test_pd_bank));
        assert(!memcmp(tls + 0x300, &previous, 8));
        test_pd_bank ^= 1u;
        test_pdp_pass[test_pd_bank] = (int)f; /* the swap: pass f's bank is read */
        test_pdp_read(ships[1].controller, t); /* the player's update (0x9fe2d7) */
    }
    *stale = path_det_stale;
    return path_det_stamp_hash;
}
static void test_path_det_player_orders(void) {
    static test_pd_ship ships[2];
    static unsigned char manager[0x220], batch[0x20], sentinel[0x18], tls[0x400];
    memset(manager, 0, sizeof(manager));
    memset(batch, 0, sizeof(batch));
    memset(sentinel, 0, sizeof(sentinel));
    memset(tls, 0, sizeof(tls));
    *(uint64_t *)(batch + 8) = 2;
    *(unsigned char **)(batch + 0x10) = sentinel;
    *(unsigned char **)(sentinel + 8) = ships[0].node;
    const uint64_t ids[2] = {10, 20}; /* an NPC's NavigationController, then the player's */
    for (unsigned i = 0; i < 2; i++) {
        test_pd_link(&ships[i], ids[i], sentinel, i + 1 < 2 ? ships[i + 1].node : sentinel);
    }
    *(unsigned char **)(manager + 0x180) = batch;
    *(unsigned char **)(manager + 0x188) = batch + 0x20;
    world_identity_entry *identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*identities));
    assert(identities);
    world_identity_entry *prior = world_identities;
    LONG64 prior_count = world_identity_count;
    world_identities = identities;
    world_identity_count = 0;
    for (unsigned i = 0; i < 2; i++) {
        assert(world_identity_record(ids[i], 1000 - ids[i]));
    }
    const unsigned saved_build = x4_build;
    const LONG saved_restamp = path_det_restamp;
    const LONG saved_unmapped = x4_unmapped;
    int hotfix_seen = 0;
    for (unsigned b = 0; b < X4_BUILDS; b++) {
        x4_build = b;
        /* The rule until 4 Dec (nav_vtable plus the 9.00 distance) is the PlayerController's vtable on 9.00 only. */
        const uintptr_t old_rule =
                (uintptr_t)X4P(PATH_DET_NAV_VTABLE) - PATH_DET_NAV_VTABLE + PATH_DET_PLAYER_VTABLE;
        if (!b) {
            assert(old_rule == (uintptr_t)X4P(PATH_DET_PLAYER_VTABLE));
        }
        if (x4_builds[b].steam == 27093066u) { /* the hotfix as Steam has it */
            assert(old_rule == (uintptr_t)X4P(PATH_DET_PLAYER_VTABLE) + 4064u);
            hotfix_seen = 1;
        }
        assert(old_rule == (uintptr_t)X4P(PATH_DET_PLAYER_VTABLE) ||
               !path_det_admits((const unsigned char *)old_rule, X4P(PATH_DET_NAV_VTABLE)));
        const unsigned char *player = X4P(PATH_DET_PLAYER_VTABLE),
                            *copy = (const unsigned char *)&pslots[2].vt.slots[0], *other = X4P(0x2c39500);
        assert(path_det_admits(player, X4P(PATH_DET_NAV_VTABLE)) &&
               path_det_admits(copy, X4P(PATH_DET_NAV_VTABLE)) &&
               !path_det_admits(other, X4P(PATH_DET_NAV_VTABLE)));
        for (unsigned restamp = 0; restamp < 2; restamp++) {
            path_det_restamp = (LONG)restamp;
            /* Walked (slot 1's PlayerController, a slot's copy): both clients take pass f-1's bank at step f (client A's
             * order), the stamps hash is equal, nothing is stale; client A's zone-update read is counted current. */
            const unsigned char *walked[2] = {player, copy};
            for (unsigned w = 0; w < 2; w++) {
                uint64_t stale_a, stale_b;
                const uint64_t ha = test_pdp_client(ships, manager, tls, walked[w], 0, 1, 0, &stale_a);
                const uint64_t current_a = path_det_current;
                assert(path_det_players_last == 1);
                const uint64_t hb = test_pdp_client(ships, manager, tls, walked[w], 1, 0, 1, &stale_b);
                assert(ha == hb && !stale_a && !stale_b && current_a == TEST_PDP_STEPS && !path_det_current);
                assert(test_pdp_taken[0] == TEST_PDP_STEPS && test_pdp_taken[1] == TEST_PDP_STEPS);
                for (unsigned i = 0; i < TEST_PDP_STEPS; i++) {
                    const double t = 10.0 + 0.25 * (i + 1);
                    assert(test_pdp_log[0][i].t == t && test_pdp_log[0][i].pass == (int)i &&
                           test_pdp_log[1][i].t == t && test_pdp_log[1][i].pass == (int)i);
                }
            }
            /* Skipped (every player's controller on the hotfix until 4 Dec): A's zone update takes pass f-1
             * at step f; B's update after the swap takes pass f at step f, a step earlier (its first step
             * finds the one-bit cursor naming the new read bank: pass 1 is lost, as in X4). The stamps hash
             * does not see it: the player is not in it. */
            {
                uint64_t stale_a, stale_b;
                const uint64_t ha = test_pdp_client(ships, manager, tls, other, 0, 1, 0, &stale_a);
                assert(path_det_players_last == 0);
                const uint64_t hb = test_pdp_client(ships, manager, tls, other, 1, 0, 1, &stale_b);
                assert(ha == hb && !stale_a && !stale_b && test_pdp_taken[0] == TEST_PDP_STEPS &&
                       test_pdp_taken[1] == TEST_PDP_STEPS - 1);
                for (unsigned i = 0; i < TEST_PDP_STEPS; i++) {
                    assert(test_pdp_log[0][i].t == 10.0 + 0.25 * (i + 1) &&
                           test_pdp_log[0][i].pass == (int)i);
                }
                for (unsigned i = 0; i + 1 < TEST_PDP_STEPS; i++) {
                    assert(test_pdp_log[1][i].t == 10.0 + 0.25 * (i + 2) &&
                           test_pdp_log[1][i].pass == (int)i + 2);
                }
            }
            /* With the restamp (native_gate_nav_walk_stamp): A's zone update at another
             * thread's time, half a step early.
             * On: the walk's stamp blocks the update after the swap, both take the same passes, equal hashes
             * (the take keeps the reader's time: the restamp covers the stamp only). Off: the reader's older
             * stamp lets A's update after the swap take the next pass too, and from then on A takes each pass
             * a step earlier, B's skipped order; parted. */
            {
                uint64_t stale_a, stale_b;
                const uint64_t ha = test_pdp_client(ships, manager, tls, player, 0, 2, 0, &stale_a);
                const uint64_t restamped = path_det_restamped, current_a = path_det_current;
                const uint64_t hb = test_pdp_client(ships, manager, tls, player, 1, 0, 1, &stale_b);
                assert(!stale_a && !stale_b && current_a == TEST_PDP_STEPS &&
                       test_pdp_taken[1] == TEST_PDP_STEPS);
                for (unsigned i = 0; i < TEST_PDP_STEPS; i++) {
                    assert(test_pdp_log[1][i].t == 10.0 + 0.25 * (i + 1) &&
                           test_pdp_log[1][i].pass == (int)i);
                }
                if (restamp) {
                    assert(ha == hb && restamped == TEST_PDP_STEPS && test_pdp_taken[0] == TEST_PDP_STEPS);
                    for (unsigned i = 0; i < TEST_PDP_STEPS; i++) {
                        assert(test_pdp_log[0][i].t == 10.0 + 0.25 * (i + 1) - 0.125 &&
                               test_pdp_log[0][i].pass == (int)i);
                    }
                } else {
                    assert(ha != hb && !restamped && test_pdp_taken[0] == TEST_PDP_STEPS + 1);
                    assert(test_pdp_log[0][0].t == 10.125 && !test_pdp_log[0][0].pass);
                    for (unsigned i = 1; i <= TEST_PDP_STEPS; i++) {
                        assert(test_pdp_log[0][i].t == 10.0 + 0.25 * i && test_pdp_log[0][i].pass == (int)i);
                    }
                }
            }
        }
    }
    assert(hotfix_seen && x4_unmapped == saved_unmapped); /* every RVA asked for is in each build's table */
    x4_build = saved_build;
    path_det_restamp = saved_restamp;
    world_identities = prior;
    world_identity_count = prior_count;
    free(identities);
    path_det_seq_valid = path_det_items_valid = 0;
    char status[1024], players[64];
    snprintf(players, sizeof(players), " players=%u/%llu", path_det_players_last,
             (unsigned long long)path_det_players_total);
    assert(path_det_players_last == 1 && path_det_players_total && path_det_status(status, sizeof(status)) &&
           strstr(status, players));
    printf("path determinism players: a player's controller is walked on every build (hotfix: the 9.00 distance was 4064 "
           "bytes off); walked, a reader before the walk and one after the swap take the same passes at the same steps; "
           "skipped, the client without the early reader takes each pass a step earlier; the restamp keeps the stamps equal PASS\n");
}
/* nav_local_hold's hook (synthetic): X4's refresh entered as through the stub, its original a test function
 * behind a trampoline on a page of ours (the hook hands the test's state over as the second argument); the
 * selector word aimed at by moving `image`; the calling thread's X4 block (its initialised flag and game
 * time) stands in, through the TEB's slot array, for each call alone. */
struct tnhk {
    unsigned char block[1024], nav[256], owner[16], arg[8], *slots[1], *args[3];
    union {
        uint32_t word;
        unsigned char bytes[4];
    } selector;
    unsigned calls;
    int wins;
};
static uint64_t tnhk_x4(unsigned char *nav, struct tnhk *st, unsigned char *a3, unsigned char *a4) {
    st->calls++;
    st->args[0] = nav;
    st->args[1] = a3;
    st->args[2] = a4;
    if (st->wins) {
        memcpy(nav + NRW_CURSOR, &st->selector.word, 4);
    }
    return 777;
}
static uint64_t tnhk_call(struct tnhk *st) {
    const uint64_t saved = __readgsqword(X4_WINDOWS_TLS_SLOTS_TEB_OFFSET);
    __writegsqword(X4_WINDOWS_TLS_SLOTS_TEB_OFFSET, (uint64_t)(uintptr_t)st->slots);
    const uint64_t result = nrw_hook(st->nav, st, st->arg + 3, st->arg + 4);
    __writegsqword(X4_WINDOWS_TLS_SLOTS_TEB_OFFSET, saved);
    return result;
}
static void tnhk_set(struct tnhk *st, double stamp, uint32_t cursor) {
    memcpy(st->nav + NRW_STAMP, &stamp, 8);
    memcpy(st->nav + NRW_CURSOR, &cursor, 4);
}
static void test_nav_local_hold_hook(void) {
    static struct tnhk st;
    unsigned char *const page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(page);
    uint64_t (*const original)(unsigned char *, struct tnhk *, unsigned char *, unsigned char *) = tnhk_x4;
    memcpy(page + NRW_TRAMP, "\xff\x25\x00\x00\x00\x00", 6);
    memcpy(page + NRW_TRAMP + 6, &original, 8);
    FlushInstructionCache(GetCurrentProcess(), page, 4096);
    unsigned char *const prior_image = image, *const prior_page = nrw_page;
    volatile uint32_t *const prior_selector = nrw_selector;
    const DWORD prior_ui = ui_thread, prior_walk_thread = path_det_walk_thread, me = GetCurrentThreadId();
    const uint64_t prior_issued = stats.issued;
    const LONG prior_pres = pres_open, prior_walking = path_det_walking;
    image = st.selector.bytes - x4_rva(NRW_SELECTOR);
    nrw_page = page;
    nrw_selector = &st.selector.word;
    ui_thread = me;
    stats.issued = 1050;
    nlh_on = pres_open = path_det_walking = 0;
    path_det_walk_thread = 0;
    const uint64_t owner_id = 4242;
    unsigned char *const owner = st.owner;
    memcpy(st.owner + 8, &owner_id, 8);
    memcpy(st.nav + NRW_OWNER, &owner, 8);
    const double now = 5.0;
    st.slots[0] = st.block;
    st.block[X4_OFF_THREAD_STATE_INITIALIZED] = 1;
    memcpy(st.block + X4_OFF_THREAD_STATE_GAME_TIME, &now, 8);
    st.selector.word = 1;
    tnhk_set(&st, 1.0, 0);
    st.calls = 0;
    st.wins = 0;
    /* nothing on: X4's original through the trampoline with the caller's arguments; its answer returned */
    assert(tnhk_call(&st) == 777 && st.calls == 1 && st.args[0] == st.nav && st.args[1] == st.arg + 3 &&
           st.args[2] == st.arg + 4);
    /* the hold: a refresh in a presentation's scope is held (0, X4's original not run); one the original
     * would not refresh, one outside the phases and one on another thread run */
    nlh_on = 1;
    pres_open = 1;
    const uint64_t held = nlh_held;
    unsigned calls = st.calls;
    assert(tnhk_call(&st) == 0 && st.calls == calls && nlh_held == held + 1);
    tnhk_set(&st, 5.0, 0);
    assert(tnhk_call(&st) == 777 && st.calls == calls + 1 && nlh_held == held + 1);
    tnhk_set(&st, 1.0, 0);
    pres_open = 0;
    assert(tnhk_call(&st) == 777 && st.calls == calls + 2);
    pres_open = 1;
    ui_thread = me + 1;
    assert(tnhk_call(&st) == 777 && st.calls == calls + 3 && nlh_held == held + 1);
    ui_thread = me;
    nlh_on = 0;
    pres_open = 0;
    /* the install's own refusal after the first admitted frame, before its pins */
    const uint32_t prior_active = stats.active;
    const int prior_boot = boot_mode;
    const char *const prior_stage = nrw_stage;
    stats.active = 1;
    stats.issued = 4;
    boot_mode = 0;
    assert(!nrw_installed && !nrw_install() && !strcmp(nrw_stage, "state") && !nrw_installed);
    stats.active = prior_active;
    boot_mode = prior_boot;
    nrw_stage = prior_stage;
    image = prior_image;
    nrw_page = prior_page;
    nrw_selector = prior_selector;
    ui_thread = prior_ui;
    path_det_walk_thread = prior_walk_thread;
    path_det_walking = prior_walking;
    stats.issued = prior_issued;
    pres_open = prior_pres;
    nlh_held = nlh_ticks = nlh_tick_last = nlh_first_tick = nlh_first_owner = nlh_last_owner = 0;
    nlh_pairs = 0;
    memset(nlh_scopes, 0, sizeof(nlh_scopes));
    nlh_text_used = 0;
    VirtualFree(page, 0, MEM_RELEASE);
    printf("nav local hold hook: X4's original through the trampoline with the caller's arguments; the "
           "install's own state check PASS\n");
}
/* native_gate_path_det_fast (synthetic): a member the sealed saved table did not know is asked only for
 * its created key in a new generation; check mode compares that answer with the full lookup (and takes
 * the full one on a mismatch); the walk's refreshes go straight to X4's original only when the hold's
 * hook would run them unchanged. */
static void test_path_det_fast(void) {
    static world_identity_entry identities[WORLD_IDENTITY_CAPACITY];
    world_identity_entry *prior = world_identities;
    const LONG64 prior_count = world_identity_count;
    const LONG prior_sealed = world_identity_sealed;
    const LONG prior_fast = path_det_fast;
    /* Runtime IDs of their own (the sealed lookups cache per thread: no other test asks these).
     * 7021 is in the table, 7020 not. */
    memset(identities, 0, sizeof(identities));
    world_identities = identities;
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(7021, 979));
    world_identity_sealed = 1;
    static unsigned char agent[16], object[16];
    path_det_member e;
    memset(&e, 0, sizeof(e));
    unsigned klass = 9;
    uint64_t lookups = 0, hits = 0;
    uint8_t miss = 7;
    path_det_created_only = path_det_check_keys = path_det_key_mismatches = 0;
    /* First ask (fast on): runtime 7020 is not in the sealed table: a miss known after the seal. */
    path_det_fast = 1;
    assert(path_det_saved(&e, 1, agent, object, 7020, &klass, &lookups, &hits, &miss) == 0 &&
           klass == WORLD_KEY_NONE && miss == 1 && lookups == 1 && !hits);
    e.agent = agent;
    e.object = object;
    e.runtime = 7020;
    e.saved = 0;
    e.klass = WORLD_KEY_NONE;
    e.gen = 1;
    e.sealed_miss = miss;
    /* Same generation: reused as before. */
    assert(path_det_saved(&e, 1, agent, object, 7020, &klass, &lookups, &hits, &miss) == 0 && hits == 1 &&
           lookups == 1 && miss == 1);
    /* A new generation: the created table alone (portable keys off here: none), no saved-table probe. */
    assert(path_det_saved(&e, 2, agent, object, 7020, &klass, &lookups, &hits, &miss) == 0 &&
           klass == WORLD_KEY_NONE && miss == 1);
    assert(lookups == 2 && path_det_created_only == 1 && !path_det_check_keys);
    /* Check mode: the full lookup beside it; equal here. */
    path_det_fast = 2;
    assert(path_det_saved(&e, 3, agent, object, 7020, &klass, &lookups, &hits, &miss) == 0 &&
           path_det_check_keys == 1 && !path_det_key_mismatches);
    /* A mismatch (impossible in a game: a sealed miss stays a miss; forced here by marking 7021, which the
     * table holds) takes the full answer and is counted. */
    e.runtime = 7021;
    e.sealed_miss = 1;
    e.gen = 3;
    assert(path_det_saved(&e, 4, agent, object, 7021, &klass, &lookups, &hits, &miss) == 979 &&
           klass == WORLD_KEY_SAVED && !miss);
    assert(path_det_key_mismatches == 1 && path_det_check_keys == 2);
    /* Off: the full lookup as before (no created-only ask). */
    path_det_fast = 0;
    const uint64_t before = path_det_created_only;
    e.runtime = 7020;
    e.sealed_miss = 1;
    e.gen = 4;
    assert(path_det_saved(&e, 5, agent, object, 7020, &klass, &lookups, &hits, &miss) == 0 &&
           path_det_created_only == before && miss == 1);
    /* Another member (other object) is never taken as a sealed miss. */
    path_det_fast = 1;
    static unsigned char object2[16];
    assert(path_det_saved(&e, 6, agent, object2, 7020, &klass, &lookups, &hits, &miss) == 0 &&
           path_det_created_only == before && miss == 1);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    /* The walk's refresh: X4's original through the trampoline only with the hook installed, no watch window
     * and none of the hold's phases open on the walk's thread. */
    static unsigned char page[NRW_CODE];
    unsigned char *const prior_page = nrw_page;
    const int prior_installed = nrw_installed;
    const LONG prior_nlh = nlh_on;
    const DWORD prior_ui = ui_thread;
    const LONG prior_pres = pres_open;
    nrw_page = page;
    nrw_installed = 1;
    nlh_on = 1;
    ui_thread = GetCurrentThreadId();
    pres_open = 0;
    assert(nrw_walk_refresh() == page + NRW_TRAMP);
    pres_open = 1;
    assert(!nrw_walk_refresh());
    pres_open = 0; /* a presentation scope open: the hook decides */
    nrw_installed = 0;
    assert(!nrw_walk_refresh());
    nrw_installed = 1; /* no hook: the entry is X4's own */
    nlh_on = 0;
    pres_open = 1;
    assert(nrw_walk_refresh() == page + NRW_TRAMP); /* the hold off: no phase test */
    nrw_page = prior_page;
    nrw_installed = prior_installed;
    nlh_on = prior_nlh;
    ui_thread = prior_ui;
    pres_open = prior_pres;
    path_det_fast = prior_fast;
    /* The word hash: the same fields, its own values (hash_v=2); order-sensitive. */
    assert(path_det_mix(path_det_mix(1, 2), 3) != path_det_mix(path_det_mix(1, 3), 2));
    char status[1400];
    assert(path_det_status(status, sizeof(status)) && strstr(status, " hash_v=2 fast="));
    printf("path determinism fast: a sealed miss asks the created table alone, check mode compares with the full lookup and "
           "takes it on a mismatch; the walk's refresh goes to X4's original only when the hold's hook would run it unchanged; "
           "the word hash is order-sensitive and versioned PASS\n");
    test_nav_local_hold_hook();
}
