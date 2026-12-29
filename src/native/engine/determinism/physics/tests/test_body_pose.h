/* native_gate_body_pose (determinism/physics/body_pose.h). Unit: the call decision with stand-ins for 0x3dde10 and 0x3db8a0 over
 * the path transforms tests' fake components (arming, admitted frame, MoveWorker or another thread, flag, a == b, the
 * TLS time and its init byte, a faulting composition, the comparison with the native result, 'observe', rows and their
 * cap, the tick check, status). Native image: the real arm on the relocated X4.exe (state, pins and site refusals, the swap, the view for
 * other modules' pins), the stub entered on the MoveWorker running the real GetTransformRelativeTo over fake components
 * at the TLS time, another thread native, then tamper, restore. Included by core/tests/test_gate.c after
 * determinism/navigation/tests/test_path_transforms.h (its fixtures). */
static void test_bpose_counts_reset(void) {
    bpose_calls = bpose_outside = bpose_trivial = bpose_other = bpose_diverted = bpose_differs =
            bpose_failures = bpose_rows = bpose_dropped = bpose_tick_rows = 0;
    bpose_active_differs = 0;
    bpose_undocks = bpose_undock_changes = 0;
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        bpose_site_diverted[i] = bpose_site_differs[i] = 0;
    }
}
static void test_body_pose(void) {
    int saved_active = stats.active, saved_phase = boot_phase, owned_identities = !world_identities;
    uint64_t saved_issued = stats.issued;
    if (owned_identities) {
        world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                        MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    assert(world_identities && world_identity_record(0x5002, 0x176ad5) &&
           world_identity_record(0x5001, 0x13e75f));
    test_ptf_world();
    test_bpose_counts_reset();
    test_ptf_native_calls = test_ptf_gtr_calls = test_ptf_gtr_fault = 0;
    static bpose_row_t ring[BPOSE_RING];
    bpose_row_t *saved_ring = bpose_ring;
    bpose_ring = ring;
    memset(ring, 0, sizeof(ring));
    static unsigned char tls[0x400];
    memset(tls, 0, sizeof(tls));
    const double now = 90.25;
    tls[BPOSE_TLS_INIT] = 1;
    memcpy(tls + BPOSE_TLS_TIME, &now, 8);
    unsigned char *wreck = (unsigned char *)&test_ptf_parts[2], *zone = (unsigned char *)&test_ptf_parts[1],
                  *part = (unsigned char *)&test_ptf_parts[4];
    float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
#define BPOSE_CALL(a, b, flag, mw, t) \
    bpose_call_using(BPOSE_SITE_CREATE, a, m, b, flag, mw, t, test_ptf_native, test_ptf_gtr)
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 2492;
    bpose_mode = BPOSE_SIM;
    /* Not armed: native. */
    InterlockedExchange(&bpose_active, 0);
    test_ptf_native_value = 5.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && m[0] == 5.0f && bpose_outside == 1 &&
           !test_ptf_gtr_calls);
    InterlockedExchange(&bpose_active, 1);
    /* The MoveWorker in an admitted frame: the composition at its TLS game time; the native one into a copy, a row
     * because they differ (the stale published pose). */
    m[0] = 1.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == m && m[0] == 101.0f && test_ptf_gtr_calls == 1 &&
           test_ptf_native_calls == 2);
    assert(test_ptf_gtr_a == wreck && test_ptf_gtr_b == zone && test_ptf_gtr_time == now &&
           bpose_diverted == 1 && bpose_differs == 1 && bpose_rows == 1 && bpose_last_time == now);
    char out[1024];
    assert(bpose_row_text(0, out, sizeof(out)) > 0 &&
           strstr(out,
                  "index=0 tick=2492 kind=sim a=0000000000176ad5/0/0 b=000000000013e75f/0/0 ctrl=02c3f5f0 time=4056900000000000 sim=0000ca42") &&
           strstr(out, " native=0000a040"));
    assert(!bpose_row_text(1, out, sizeof(out)));
    /* Equal results: diverted, no row. A part of the wreck: the same composition. */
    test_ptf_native_value = 101.0f;
    m[0] = 1.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == m && m[0] == 101.0f && bpose_diverted == 2 &&
           bpose_differs == 1 && bpose_rows == 1);
    test_ptf_native_value = 5.0f;
    m[0] = 1.0f;
    assert(BPOSE_CALL(part, zone, 0, 1, tls) == m && test_ptf_gtr_calls == 3 && bpose_diverted == 3 &&
           bpose_differs == 2);
    assert(bpose_row_text(1, out, sizeof(out)) > 0 && strstr(out, "kind=sim a=0000000000176ad5/0/1 ") &&
           strstr(out, " ctrl=00000000 "));
    /* Another thread in an admitted frame: native, counted and rowed. */
    test_ptf_native_value = 7.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 0, tls) == (void *)0x77 && m[0] == 7.0f && bpose_other == 1 &&
           test_ptf_gtr_calls == 3);
    assert(bpose_row_text(2, out, sizeof(out)) > 0 &&
           strstr(out,
                  "kind=other a=0000000000176ad5/0/0 b=000000000013e75f/0/0 ctrl=02c3f5f0 time=0000000000000000 sim=- native=0000e040"));
    /* Outside an admitted frame or the gate: native. */
    boot_phase = 2;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77);
    boot_phase = 3;
    stats.active = 0;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77);
    stats.active = 1;
    assert(bpose_outside == 3 && test_ptf_gtr_calls == 3);
    /* A flag, a == b: native. */
    assert(BPOSE_CALL(wreck, zone, 1, 1, tls) == (void *)0x77 &&
           BPOSE_CALL(zone, zone, 0, 1, tls) == (void *)0x77 && bpose_trivial == 2);
    /* No TLS, its init byte clear, a non-finite time, a faulting composition: native, failures, the matrix the native one. */
    assert(BPOSE_CALL(wreck, zone, 0, 1, NULL) == (void *)0x77 && bpose_failures == 1 &&
           !strcmp(bpose_stage, "tls_time"));
    tls[BPOSE_TLS_INIT] = 0;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && bpose_failures == 2);
    tls[BPOSE_TLS_INIT] = 1;
    const double nan = NAN;
    memcpy(tls + BPOSE_TLS_TIME, &nan, 8);
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && bpose_failures == 3);
    memcpy(tls + BPOSE_TLS_TIME, &now, 8);
    test_ptf_gtr_fault = 1;
    m[0] = 9.0f;
    test_ptf_native_value = 6.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && m[0] == 6.0f && bpose_failures == 4 &&
           !strcmp(bpose_stage, "compose"));
    test_ptf_gtr_fault = 0;
    assert(bpose_diverted == 3 && bpose_rows == 3);
    /* 'observe': both computed, the native result kept, differences counted and rowed. */
    bpose_mode = BPOSE_OBSERVE;
    test_ptf_native_value = 1.0f;
    m[0] = 1.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && m[0] == 1.0f && bpose_differs == 3 &&
           bpose_rows == 4);
    assert(bpose_row_text(3, out, sizeof(out)) > 0 && strstr(out, "kind=observe ") &&
           strstr(out, " sim=0000ca42") && strstr(out, " native=0000803f"));
    test_ptf_native_value = 101.0f;
    m[0] = 1.0f;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == (void *)0x77 && m[0] == 101.0f && bpose_differs == 3 &&
           bpose_rows == 4); /* equal: no row */
    assert(bpose_diverted == 3);
    bpose_mode = BPOSE_SIM;
    /* The per-tick cap, reset by the tick check; failures fail it. */
    test_ptf_native_value = 5.0f;
    bpose_tick_rows = BPOSE_ROWS_PER_TICK;
    LONG64 rows = bpose_rows;
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == m && bpose_rows == rows && bpose_dropped == 1);
    bpose_installed = 0;
    assert(!bpose_check() && !bpose_tick_rows);
    bpose_failures = 0;
    assert(bpose_check());
    assert(BPOSE_CALL(wreck, zone, 0, 1, tls) == m && bpose_rows == rows + 1);
    /* Rows evicted from the ring say so. */
    bpose_rows = BPOSE_RING + 5;
    assert(bpose_row_text(2, out, sizeof(out)) > 0 && !strcmp(out, "index=2 evicted=1"));
    bpose_rows = rows + 1;
    assert(bpose_status(out, sizeof(out)) > 0 &&
           strstr(out, "mode=sim installed=0 restored=0 stage=compose calls=") &&
           strstr(out, " other=1 diverted=5 differs=5 rows=5 dropped=1 failures=0 time=4056900000000000"));
    assert(!bpose_status(out, 40));
    /* The greeting site (an NPC's test of the player in its frame, 0x6c579d): whichever player object X4's test holds
     * (slot 3's and slot 8's here, parts 3 and 5 standing in; the NPC part 2) is composed at the MoveWorker's game time,
     * not from the published view (the native result, 5, as client 1's render left it): every client the same answer. */
    {
        unsigned char *npc = wreck, *slot3 = (unsigned char *)&test_ptf_parts[3],
                      *slot8 = (unsigned char *)&test_ptf_parts[5];
        const LONG64 rows0 = bpose_rows, diverted0 = bpose_site_diverted[BPOSE_SITE_CREATE];
        test_ptf_native_value = 5.0f;
        unsigned gtr0 = test_ptf_gtr_calls;
        float g[16] = {1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        assert(bpose_call_using(BPOSE_SITE_GREET, slot3, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 101.0f);
        assert(test_ptf_gtr_a == slot3 && test_ptf_gtr_b == npc && test_ptf_gtr_time == now &&
               test_ptf_gtr_calls == gtr0 + 1);
        g[0] = 1.0f;
        assert(bpose_call_using(BPOSE_SITE_GREET, slot8, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 101.0f && test_ptf_gtr_a == slot8);
        assert(bpose_site_diverted[BPOSE_SITE_GREET] == 2 && bpose_site_differs[BPOSE_SITE_GREET] == 2 &&
               bpose_site_diverted[BPOSE_SITE_CREATE] == diverted0 && bpose_rows == rows0 + 2);
        assert(bpose_row_text((uint64_t)rows0, out, sizeof(out)) > 0 &&
               strstr(out, "kind=sim a=000000000013e75f/0/1 b=0000000000176ad5/0/0 ") &&
               strstr(out, " site=greet"));
        /* the same answer on a client whose view holds the player elsewhere (native 9): the diverted pose does not move */
        test_ptf_native_value = 9.0f;
        g[0] = 1.0f;
        assert(bpose_call_using(BPOSE_SITE_GREET, slot3, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 101.0f);
        /* another thread: native, rowed as the greeting's */
        g[0] = 1.0f;
        assert(bpose_call_using(BPOSE_SITE_GREET, slot8, g, npc, 0, 0, tls, test_ptf_native, test_ptf_gtr) ==
                       (void *)0x77 &&
               g[0] == 9.0f);
        assert(bpose_row_text((uint64_t)bpose_rows - 1, out, sizeof(out)) > 0 && strstr(out, "kind=other ") &&
               strstr(out, " site=greet"));
        assert(bpose_status(out, sizeof(out)) > 0 && strstr(out, " sites=create:5/5,greet:3/3,npc:0/0"));
        /* the NPC-to-NPC branch's call (0x6c5c90): another NPC of the room in this NPC's frame, the same composition */
        unsigned char *other = (unsigned char *)&test_ptf_parts[3];
        test_ptf_native_value = 9.0f;
        g[0] = 1.0f;
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 101.0f && test_ptf_gtr_a == other);
        assert(bpose_site_diverted[BPOSE_SITE_NPC] == 1 && bpose_site_differs[BPOSE_SITE_NPC] == 1);
        assert(bpose_row_text((uint64_t)bpose_rows - 1, out, sizeof(out)) > 0 && strstr(out, "kind=sim ") &&
               strstr(out, " site=npc"));
        /* a greeting site's call within BPOSE_NEAR whose two answers agree: a row all the same (kind=near, both matrices,
         * for the comparison between clients); a far one that agrees: none; the create site: none */
        const LONG64 r1 = bpose_rows;
        test_ptf_native_value = 5.0f;
        g[0] = -95.0f;
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 5.0f && bpose_rows == r1 + 1);
        assert(bpose_row_text((uint64_t)r1, out, sizeof(out)) > 0 && strstr(out, "kind=near ") &&
               strstr(out, " sim=0000a040") && strstr(out, " native=0000a040") && strstr(out, " site=npc"));
        test_ptf_native_value = 105.0f;
        g[0] = 5.0f;
        assert(bpose_call_using(BPOSE_SITE_GREET, slot3, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 105.0f && bpose_rows == r1 + 1);
        test_ptf_native_value = 5.0f;
        g[0] = -95.0f;
        assert(bpose_call_using(BPOSE_SITE_CREATE, slot3, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               g[0] == 5.0f && bpose_rows == r1 + 1);
        assert(bpose_status(out, sizeof(out)) > 0 && strstr(out, " sites=create:6/5,greet:4/3,npc:2/1"));
        /* The two clients published different poses for the same asteroid. Both surface
         * queries must use the same transform at the frame's time. A matching pose near
         * the origin is not a greeting and should not consume a row. */
        {
            const LONG64 before = bpose_rows;
            float mine[16] = {0}, first[16];
            test_ptf_native_value = 8.0f;
            assert(bpose_call_using(BPOSE_SITE_MINING, other, mine, zone, 0, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == mine);
            assert(mine[0] == 100.0f && test_ptf_gtr_time == now && test_ptf_gtr_b == zone);
            memcpy(first, mine, sizeof(first));
            memset(mine, 0, sizeof(mine));
            test_ptf_native_value = 7.0f;
            assert(bpose_call_using(BPOSE_SITE_MINING, other, mine, zone, 0, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == mine);
            assert(!memcmp(first, mine, sizeof(first)) && bpose_rows == before + 2);
            assert(bpose_row_text((uint64_t)before, out, sizeof(out)) > 0 && strstr(out, " site=mining"));
            mine[0] = -93.0f;
            assert(bpose_call_using(BPOSE_SITE_MINING, other, mine, zone, 0, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == mine);
            assert(mine[0] == 7.0f && bpose_rows == before + 2 && bpose_status(out, sizeof(out)) > 0 &&
                   strstr(out, ",mining:3/2,nav_ship:0/0,nav_hit:0/0 "));
            test_ptf_native_value = 5.0f;
        }
        /* NavigationController::vfunc33 sites: nav_ship (r9b=1) MUST divert via live chain (not trivial!),
         * while flag=2 on nav_ship and flag=1 on nav_hit remain trivial; nav_hit with flag=0 diverts. */
        {
            const LONG64 r0 = bpose_rows, triv0 = bpose_trivial;
            float nav_m[16] = {1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
            test_ptf_native_value = 9.0f;
            assert(bpose_call_using(BPOSE_SITE_NAV_SHIP, other, nav_m, zone, 1, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == nav_m &&
                   nav_m[0] == 101.0f && bpose_site_diverted[BPOSE_SITE_NAV_SHIP] == 1 &&
                   bpose_site_differs[BPOSE_SITE_NAV_SHIP] == 1);
            assert(bpose_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, " site=nav_ship"));
            assert(bpose_call_using(BPOSE_SITE_NAV_SHIP, other, nav_m, zone, 2, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == (void *)0x77 &&
                   bpose_trivial == triv0 + 1);
            nav_m[0] = 2.0f;
            assert(bpose_call_using(BPOSE_SITE_NAV_HIT, other, nav_m, zone, 0, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == nav_m &&
                   nav_m[0] == 102.0f && bpose_site_diverted[BPOSE_SITE_NAV_HIT] == 1);
            assert(bpose_row_text((uint64_t)r0 + 1, out, sizeof(out)) > 0 && strstr(out, " site=nav_hit"));
            assert(bpose_call_using(BPOSE_SITE_NAV_HIT, other, nav_m, zone, 1, 1, tls, test_ptf_native,
                                    test_ptf_gtr) == (void *)0x77 &&
                   bpose_trivial == triv0 + 2);
            test_ptf_native_value = 5.0f;
        }
        /* the npc site compares the other's published active bit (in the bank TLS+0x314 picks: 0x38f4ee0's on the MoveWorker,
         * else 0x38f4eb4's) with its live byte +0xd1; the player's site compares nothing */
        uint32_t banks[2], word = 0x10000u, view = 1, one = 1, none = 0;
        unsigned char live = other[BPOSE_LIVE_ACTIVE];
        uint32_t words[2];
        memcpy(&banks[0], X4P(BPOSE_VIEW_MOVEWORKER), 4);
        memcpy(&banks[1], X4P(BPOSE_VIEW_FRAME), 4);
        memcpy(&words[0], other + BPOSE_VIEW_WORD, 4);
        memcpy(&words[1], other + BPOSE_VIEW_WORD + 0x80, 4);
        memcpy(X4P(BPOSE_VIEW_MOVEWORKER), &one, 4);
        memcpy(X4P(BPOSE_VIEW_FRAME), &none, 4);
        memcpy(tls + PTF_TLS_VIEW, &view, 4);
        memcpy(other + BPOSE_VIEW_WORD + 0x80, &word, 4);
        memcpy(other + BPOSE_VIEW_WORD, &none, 4);
        other[BPOSE_LIVE_ACTIVE] = 1;
        bpose_active_differs = 0;
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               !bpose_active_differs); /* bank 1's bit and the byte set */
        other[BPOSE_LIVE_ACTIVE] = 0;
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               bpose_active_differs == 1);
        view = 0;
        memcpy(tls + PTF_TLS_VIEW, &view, 4); /* bank 0: its bit and the byte clear */
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               bpose_active_differs == 1);
        other[BPOSE_LIVE_ACTIVE] = 1;
        assert(bpose_call_using(BPOSE_SITE_NPC, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               bpose_active_differs == 2);
        assert(bpose_call_using(BPOSE_SITE_GREET, other, g, npc, 0, 1, tls, test_ptf_native, test_ptf_gtr) ==
                       g &&
               bpose_active_differs == 2);
        assert(bpose_status(out, sizeof(out)) > 0 && strstr(out, " active=0 active_differs=2"));
        other[BPOSE_LIVE_ACTIVE] = live;
        memcpy(other + BPOSE_VIEW_WORD, &words[0], 4);
        memcpy(other + BPOSE_VIEW_WORD + 0x80, &words[1], 4);
        memcpy(X4P(BPOSE_VIEW_MOVEWORKER), &banks[0], 4);
        memcpy(X4P(BPOSE_VIEW_FRAME), &banks[1], 4);
    }
#undef BPOSE_CALL
    InterlockedExchange(&bpose_active, 0);
    bpose_mode = BPOSE_OFF;
    bpose_ring = saved_ring;
    bpose_stage = "idle";
    test_bpose_counts_reset();
    bpose_last_time = 0;
    stats.active = saved_active;
    boot_phase = saved_phase;
    stats.issued = saved_issued;
    if (owned_identities) {
        VirtualFree(world_identities, 0, MEM_RELEASE);
        world_identities = NULL;
        world_identity_count = 0;
    }
    puts("body pose: the MoveWorker composes at its game time, rows where the published pose differs; other threads, outside frames, flags native; failures, observe, cap, check, status PASS");
}
/* Each changed byte must reject the install at its expected stage, before any writes. */
static void test_bpose_reject(uint32_t site, int offset, const char *stage) {
    unsigned char *byte = X4P(site) + offset;
    *byte ^= 1;
    assert(!bpose_arm(BPOSE_SIM) && !strcmp(bpose_stage, stage));
    *byte ^= 1;
}

/* Even while a site is patched, readers of the original view must see exactly the saved bytes. */
static void test_bpose_read(uint32_t site, const unsigned char *saved, size_t size) {
    unsigned char view[BPOSE_CREATE_SIZE];
    assert(size <= sizeof(view));
    assert(read_local(X4P(site), view, size) && !memcmp(view, saved, size));
}

/* Place a pointer in a synthetic controller, model or ship without type-punning the byte array. */
static void test_bpose_pointer(unsigned char *object, size_t field, const void *value) {
    memcpy(object + field, &value, sizeof(value));
}

/* The stack of a question for a ship's dock limit: from X4's refresh of the flight limits, or from somebody else. */
static unsigned test_bpose_views;
static USHORT test_bpose_refresh_asks(void **frames, unsigned capacity) {
    assert(capacity >= 2);
    frames[0] = X4P(BPOSE_DOCK_TEST) + 8;
    frames[1] = X4P(BPOSE_DOCK_REFRESH) + 0xaf; /* the return address of its first call */
    return 2;
}
static USHORT test_bpose_view_asks(void **frames, unsigned capacity) {
    assert(capacity >= 3);
    frames[0] = X4P(BPOSE_DOCK_TEST) + 8;
    frames[1] = X4P(BPOSE_DOCK_REFRESH); /* the entry itself is nobody's return address */
    frames[2] = X4P(BPOSE_CREATE) + 0x10 + test_bpose_views;
    return 3;
}

/* body_pose/dodge_check.rs: 0 both tests are X4's, 1 ours, 2 somebody else's change is seen */
extern int32_t x4dodge_dead_check(int32_t how);

static void test_body_pose_native_image(const char *path) {
    unsigned char *prior = image;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    uint64_t saved_issued = stats.issued;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    image = test_pmath_map(path);
    assert(bpose_pinned() && bpose_site_state() == 0);
    unsigned char create[BPOSE_CREATE_SIZE];
    memcpy(create, X4P(BPOSE_CREATE), sizeof(create));
    /* The site is CreateBody's view-cache branch: xor r9d,r9d; mov r8,rdi; lea rdx,[rsp+0x90]; mov rcx,r12; call 0x3dde10. */
    {
        static const unsigned char setup[16] = {0x45, 0x33, 0xc9, 0x4c, 0x8b, 0xc7, 0x48, 0x8d,
                                                0x94, 0x24, 0x90, 0,    0,    0,    0x49, 0x8b};
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
     assert(!memcmp(X4P(BPOSE_SITE)-0x11,setup,sizeof(setup)) && X4P(BPOSE_SITE)[0]==0xe8);}
    /* The greeting site: xor r9d,r9d; mov r8,r15 (the NPC); lea rdx,[rbp]; call 0x3dde10 (rcx: X4's player); the test is
     * NPC::Move's call at 0x6bc6f9 and posts at once at 0x6c5985 (PostEvent 0x99a3f0). */
    {static const unsigned char setup[10]={0x45,0x33,0xc9,0x4d,0x8b,0xc7,0x48,0x8d,0x55,0x00};int32_t rel;
     assert(!memcmp(X4P(BPOSE_GREET_SITE)-10,setup,sizeof(setup)) && X4P(BPOSE_GREET_SITE)[0]==0xe8 && BPOSE_GREET_CALL==BPOSE_GREET_SITE-10);
        // clang-format on
        memcpy(&rel, X4P(BPOSE_GREET_SITE) + 1, 4);
        assert(X4REL(BPOSE_GREET_SITE + 5, rel) == PTF_HIER);
        memcpy(&rel, X4P(0x6bc6f9u) + 1, 4);
        assert(X4P(0x6bc6f9u)[0] == 0xe8 && X4REL(0x6bc6feu, rel) == BPOSE_GREET);
        memcpy(&rel, X4P(0x6c5985u) + 1, 4);
        assert(X4P(0x6c5985u)[0] == 0xe8 && X4REL(0x6c598au, rel) == 0x99a3f0u);
    }
    /* The NPC-to-NPC site: the other NPC's published flags (test [rax+rdi+0x11c],0x10000) and +0x4fa first, then xor r9d,r9d;
     * mov r8,r15 (this NPC); lea rdx,[rbp-0x70]; mov rcx,rdi (the other); call 0x3dde10; its post at 0x6c5ea8. */
    {
        static const unsigned char setup[13] = {0x45, 0x33, 0xc9, 0x4d, 0x8b, 0xc7, 0x48,
                                                0x8d, 0x55, 0x90, 0x48, 0x8b, 0xcf};
        int32_t rel;
        static const unsigned char flags[11] = {0xf7, 0x84, 0x38, 0x1c, 0x01, 0x00,
                                                0x00, 0x00, 0x00, 0x01, 0x00};
        assert(!memcmp(X4P(BPOSE_NPC_SITE) - 13, setup, sizeof(setup)) && X4P(BPOSE_NPC_SITE)[0] == 0xe8 &&
               BPOSE_NPC_CALL == BPOSE_NPC_SITE - 13);
        assert(!memcmp(X4P(0x6c5c3fu), flags, sizeof(flags)) && bpose_active_state() == 0);
        /* the ten bytes after the opcode lie in one 16-byte block, the je follows */
        assert(X4P(BPOSE_ACTIVE)[-1] == 0xf7 && X4P(BPOSE_ACTIVE)[BPOSE_ACTIVE_SIZE] == 0x0f &&
               X4P(BPOSE_ACTIVE)[BPOSE_ACTIVE_SIZE + 1] == 0x84);
        assert(((uintptr_t)X4P(BPOSE_ACTIVE) & ~(uintptr_t)15) ==
               ((uintptr_t)(X4P(BPOSE_ACTIVE) + BPOSE_ACTIVE_SIZE - 1) & ~(uintptr_t)15));
        memcpy(&rel, X4P(BPOSE_NPC_SITE) + 1, 4);
        assert(X4REL(BPOSE_NPC_SITE + 5, rel) == PTF_HIER);
        memcpy(&rel, X4P(0x6c5ea8u) + 1, 4);
        assert(X4P(0x6c5ea8u)[0] == 0xe8 && X4REL(0x6c5eadu, rel) == 0x99a3f0u);
    }
    unsigned char npc_call[BPOSE_NPC_CALL_SIZE];
    memcpy(npc_call, X4P(BPOSE_NPC_CALL), sizeof(npc_call));
    unsigned char mining_call[BPOSE_MINING_CALL_SIZE];
    memcpy(mining_call, X4P(BPOSE_MINING_CALL), sizeof(mining_call));
    unsigned char greet[BPOSE_GREET_HEAD_SIZE + 0x110];
    memcpy(greet, X4P(BPOSE_GREET), sizeof(greet));
    /* Refused: not the UI thread before the first admitted frame, a mode. */
    stats.active = 1;
    stats.issued = 0;
    boot_mode = 1;
    boot_phase = 1;
    ui_thread = GetCurrentThreadId();
    assert(!bpose_arm(BPOSE_SIM) && !strcmp(bpose_stage, "state"));
    boot_phase = 0;
    stats.issued = 1;
    assert(!bpose_arm(BPOSE_SIM));
    stats.issued = 0;
    assert(!bpose_arm(BPOSE_OFF) && !bpose_arm(7));
    ui_thread = GetCurrentThreadId() + 1;
    assert(!bpose_arm(BPOSE_SIM));
    ui_thread = GetCurrentThreadId();
    /* A changed pin and a foreign site refuse before anything is written. */
    test_bpose_reject(BPOSE_CREATE + 0x100, 0, "pins");
    test_bpose_reject(PTF_GTR + 0x40, 0, "pins");
    test_bpose_reject(BPOSE_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_GREET + 0x40, 0, "pins");
    test_bpose_reject(BPOSE_GREET_CALL + 0x18, 0, "pins");
    test_bpose_reject(BPOSE_GREET_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_NPC_CALL + 0x18, 0, "pins");
    test_bpose_reject(BPOSE_NPC_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_ACTIVE, 3, "site");
    assert(!bpose_installed && !bpose_done && bpose_site_state() == 0);
    test_bpose_reject(BPOSE_MINING_PICK, 0, "pins");
    test_bpose_reject(BPOSE_MINING_CALL, 0, "pins");
    test_bpose_reject(BPOSE_MINING_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_DOCK_TEST, -2, "pins");
    test_bpose_reject(BPOSE_DOCK_TEST, 3, "site");
    assert(bpose_nav_state() == 0);
    test_bpose_reject(BPOSE_NAV_SHIP_CALL, 0, "pins");
    test_bpose_reject(BPOSE_NAV_SHIP_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_NAV_HIT_CALL, 0, "pins");
    test_bpose_reject(BPOSE_NAV_HIT_SITE + 1, 0, "site");
    test_bpose_reject(BPOSE_NAV_WALK1, 0, "site");
    test_bpose_reject(BPOSE_NAV_WALK1, 14, "pins");
    test_bpose_reject(BPOSE_NAV_WALK2, 0, "site");
    test_bpose_reject(BPOSE_NAV_LAYER, 0, "site");
    test_bpose_reject(BPOSE_NAV_LAYER, 10, "pins");
    unsigned char nav_walk1_orig[BPOSE_NAV_WALK_SIZE], nav_walk2_orig[BPOSE_NAV_WALK_SIZE],
            nav_layer_orig[BPOSE_NAV_LAYER_SIZE];
    memcpy(nav_walk1_orig, X4P(BPOSE_NAV_WALK1), sizeof(nav_walk1_orig));
    memcpy(nav_walk2_orig, X4P(BPOSE_NAV_WALK2), sizeof(nav_walk2_orig));
    memcpy(nav_layer_orig, X4P(BPOSE_NAV_LAYER), sizeof(nav_layer_orig));
    /* Armed: the call goes to the stub, other readers see the file's bytes. */
    assert(bpose_arm(BPOSE_SIM) && bpose_installed && bpose_done && bpose_nav_done && bpose_nav_state() == 1 &&
           bpose_owned() && bpose_check() && !strcmp(bpose_stage, "armed"));
    assert(bpose_arm(BPOSE_SIM) && !bpose_arm(BPOSE_OBSERVE)); /* a reloaded UI state: only the same mode */
    {
        int32_t d;
        memcpy(&d, X4P(BPOSE_SITE) + 1, 4);
        assert(bpose_site_state() == 1 && X4P(BPOSE_SITE) + 5 + d == bpose_page);
        memcpy(&d, X4P(BPOSE_GREET_SITE) + 1, 4);
        assert(X4P(BPOSE_GREET_SITE) + 5 + d == bpose_page + 0x10 &&
               bpose_site_state_at(BPOSE_SITE_GREET) == 1);
        memcpy(&d, X4P(BPOSE_NPC_SITE) + 1, 4);
        assert(X4P(BPOSE_NPC_SITE) + 5 + d == bpose_page + 0x20 && bpose_site_state_at(BPOSE_SITE_NPC) == 1);
        memcpy(&d, X4P(BPOSE_MINING_SITE) + 1, 4);
        assert(X4P(BPOSE_MINING_SITE) + 5 + d == (bpose_page + 0x30) &&
               bpose_site_state_at(BPOSE_SITE_MINING) == 1);
        memcpy(&d, X4P(BPOSE_NAV_SHIP_SITE) + 1, 4);
        assert(X4P(BPOSE_NAV_SHIP_SITE) + 5 + d == (bpose_page + 0x40) &&
               bpose_site_state_at(BPOSE_SITE_NAV_SHIP) == 1);
        memcpy(&d, X4P(BPOSE_NAV_HIT_SITE) + 1, 4);
        assert(X4P(BPOSE_NAV_HIT_SITE) + 5 + d == (bpose_page + 0x50) &&
               bpose_site_state_at(BPOSE_SITE_NAV_HIT) == 1);
    }
    /* NavCtrl::slot33 inline fixes: raw memory holds live-parent walk + layer 0x1f; view returns X4's bytes. */
    assert(memcmp(X4P(BPOSE_NAV_WALK1), nav_walk1_orig, sizeof(nav_walk1_orig)));
    assert(memcmp(X4P(BPOSE_NAV_WALK2), nav_walk2_orig, sizeof(nav_walk2_orig)));
    assert(memcmp(X4P(BPOSE_NAV_LAYER), nav_layer_orig, sizeof(nav_layer_orig)));
    test_bpose_read(BPOSE_NAV_WALK1, nav_walk1_orig, sizeof(nav_walk1_orig));
    test_bpose_read(BPOSE_NAV_WALK2, nav_walk2_orig, sizeof(nav_walk2_orig));
    test_bpose_read(BPOSE_NAV_LAYER, nav_layer_orig, sizeof(nav_layer_orig));
    /* The view word test reads the live byte. Other readers see the original bytes. */
    assert(bpose_active_done && bpose_active_state() == 1 &&
           !memcmp(X4P(BPOSE_ACTIVE), bpose_active_patched, BPOSE_ACTIVE_SIZE));
    test_bpose_read(BPOSE_ACTIVE, bpose_active_original, BPOSE_ACTIVE_SIZE);
    assert(memcmp(X4P(BPOSE_NPC_CALL), npc_call, sizeof(npc_call)));
    test_bpose_read(BPOSE_NPC_CALL, npc_call, sizeof(npc_call));
    assert(memcmp(X4P(BPOSE_MINING_CALL), mining_call, sizeof(mining_call)));
    test_bpose_read(BPOSE_MINING_CALL, mining_call, sizeof(mining_call));
    assert(memcmp(X4P(BPOSE_CREATE), create, sizeof(create)) &&
           hash_ok(X4P(BPOSE_CREATE), BPOSE_CREATE_SIZE, BPOSE_CREATE_SHA) && bpose_pinned());
    test_bpose_read(BPOSE_CREATE, create, sizeof(create));
    assert(memcmp(X4P(BPOSE_GREET), greet, sizeof(greet)) &&
           hash_ok(X4P(BPOSE_GREET_CALL), BPOSE_GREET_CALL_SIZE, BPOSE_GREET_CALL_SHA));
    test_bpose_read(BPOSE_GREET, greet, sizeof(greet));
    /* The stub, entered on the MoveWorker in an admitted frame, runs the real GetTransformRelativeTo over the fake
     * components at the thread's game time: the zone's child (one link) and the wreck's part (two links). */
    test_ptf_world();
    test_bpose_counts_reset();
    static unsigned char tls[0x400];
    memset(tls, 0, sizeof(tls));
    const double now = 90.25;
    tls[BPOSE_TLS_INIT] = 1;
    memcpy(tls + BPOSE_TLS_TIME, &now, 8);
    bpose_test_tls = tls;
    bpose_hier_native = test_ptf_native;
    bpose_gtr_native = NULL;
    test_ptf_native_value = 0.0f;
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 2492;
    /* The real limit getter's entry and early exit, and both clients' observed contact states.
     * The positive path after the predicate needs a running X4 (its TLS, engine and configuration). */
    {
        __declspec(align(16)) unsigned char ship[0xbc0] = {0}, controller[0xd0] = {0};
        int (*contact)(const unsigned char *) = (void *)(bpose_page + 0x10u * BPOSE_DOCK_STUB);
        float (*limit)(const unsigned char *) = (void *)(X4P(BPOSE_DOCK_TEST) - 6);
        unsigned n = pilot_slot_count;
        unsigned char *prior_ship = pilot_slots[0].object;
        bpose_dock_capture_test = test_bpose_refresh_asks;
        test_bpose_pointer(ship, 0, X4P(0x2b82440u));
        *(uint64_t *)(ship + 8) = 11;
        *(int *)(ship + 0x1ec) = 7;
        test_bpose_pointer(ship, 0x200, controller);
        test_bpose_pointer(controller, 0x70, ship);
        assert(bpose_dock_state() == 1);
        test_bpose_read(BPOSE_DOCK_TEST, bpose_dock_original, BPOSE_DOCK_SIZE);
        assert(!contact(ship) && limit(ship) == -1.0f);
        test_bpose_pointer(controller, 0, X4P(UNDOCK_CONTROLLER_VTABLE));
        assert(contact(ship) && !*(uint64_t *)(ship + 0xbb8));
        *(uint64_t *)(ship + 0xbb8) = 1;
        assert(contact(ship) && bpose_undocks == 2 && bpose_undock_changes == 1);
        *(uint64_t *)(ship + 0xbb8) = 0;
        pilot_slot_count = 1;
        pilot_slots[0].object = ship;
        assert(!contact(ship));
        pilot_slots[0].object = prior_ship;
        pilot_slot_count = n;
        ui_thread = GetCurrentThreadId() + 1;
        assert(!contact(ship));
        ui_thread = GetCurrentThreadId();
        boot_phase = 1;
        assert(!contact(ship));
        boot_phase = 3;
        *(int *)(ship + 0x1ec) = 9;
        assert(!contact(ship));
        *(int *)(ship + 0x1ec) = 7;
        test_bpose_pointer(controller, 0x70, NULL);
        assert(!contact(ship));
        test_bpose_pointer(controller, 0x70, ship);
        /* XS, S, L, and XL ships share ApplyDockSpeedLimit / GetDockSpeedLimit and must also bridge undock contact. */
        {
            const uint32_t other_ships[4] = {0x2b7d738u, 0x2b7feb8u, 0x2b9bff8u, 0x2b99a88u};
            for (unsigned si = 0; si < 4; si++) {
                test_bpose_pointer(ship, 0, X4P(other_ships[si]));
                assert(contact(ship));
            }
        }
        test_bpose_pointer(ship, 0, NULL);
        assert(!contact(ship));
        *(uint64_t *)(ship + 0xbb8) = 1;
        assert(contact(ship));
        assert(bpose_undocks == 6 && bpose_undock_changes == 5);
        /* The refresh on the step after attachment must make the same decision, even with an
         * empty local contact list. Another ship and the next ordinary refresh stay native. */
        test_bpose_pointer(ship, 0, X4P(0x2b82440u));
        *(uint64_t *)(ship + 0xbb8) = 0;
        test_bpose_pointer(controller, 0, X4P(0x2c51158u));
        test_bpose_pointer(controller, 0x28, ship);
        assert(contact(ship));
        stats.issued++;
        assert(bpose_departing(12, stats.issued, 1) && contact(ship));
        *(uint64_t *)(ship + 8) = 13;
        assert(!contact(ship));
        *(uint64_t *)(ship + 8) = 11;
        stats.issued++;
        assert(!contact(ship));
        assert(bpose_undocks == 8 && bpose_undock_changes == 7);
        /* This PC's own HUD asks about an undocking ship: the same answer, but it neither counts nor reaches the list, so
         * the simulation's question one step after the handoff is answered as on a PC whose HUD never asked. */
        test_bpose_pointer(controller, 0, X4P(UNDOCK_CONTROLLER_VTABLE));
        uirep_ui_depth = 1;
        assert(contact(ship) && bpose_undocks == 8);
        uirep_ui_depth = 0;
        test_bpose_pointer(controller, 0, X4P(0x2c51158u));
        stats.issued++;
        assert(!contact(ship));
        /* The simulation asked: both see the bridge one step later, the HUD without a count. */
        test_bpose_pointer(controller, 0, X4P(UNDOCK_CONTROLLER_VTABLE));
        assert(contact(ship) && bpose_undocks == 9);
        test_bpose_pointer(controller, 0, X4P(0x2c51158u));
        stats.issued++;
        uirep_ui_depth = 1;
        assert(contact(ship) && bpose_undocks == 9);
        uirep_ui_depth = 0;
        assert(contact(ship) && bpose_undocks == 10);
        stats.issued++;
        assert(!contact(ship));
        /* The camera or an engine's glow asks outside every marked phase: the same answer, no count, no entry, and each
         * such asker is named once. With the real stack of this test it is not the refresh either. */
        assert(!bpose_dock_asker_count);
        test_bpose_pointer(controller, 0, X4P(UNDOCK_CONTROLLER_VTABLE));
        bpose_dock_capture_test = test_bpose_view_asks;
        assert(contact(ship) && contact(ship) && bpose_undocks == 10 && bpose_dock_asker_count == 1);
        for (test_bpose_views = 1; test_bpose_views < BPOSE_DOCK_ASKERS + 3; test_bpose_views++) {
            assert(contact(ship));
        }
        assert(bpose_undocks == 10 && bpose_dock_asker_count == BPOSE_DOCK_ASKERS);
        bpose_dock_capture_test = NULL;
        assert(contact(ship) && bpose_undocks == 10);
        test_bpose_pointer(controller, 0, X4P(0x2c51158u));
        stats.issued++;
        assert(!contact(ship)); /* the step after: nobody entered it */
        bpose_dock_capture_test = test_bpose_refresh_asks;
        assert(!contact(ship));
        /* A second refresh at 88 is still on the undock path, long after the controller
         * handoff. The default behaviour alone or another ship's agent is insufficient. */
        __declspec(align(16)) unsigned char agent[0xf20] = {0}, model[0x80] = {0};
        unsigned char *beh = X4P(pdock_classes[0]);
        stats.issued += 56;
        test_bpose_pointer(controller, 0x40, agent);
        test_bpose_pointer(agent, PDOCK_MODEL, model);
        test_bpose_pointer(model, 0, X4P(PDOCK_STEER));
        test_bpose_pointer(model, PDOCK_ACTIVE, &beh);
        assert(!contact(ship));
        test_bpose_pointer(agent, 0xef0, ship);
        assert(contact(ship) && bpose_undocks == 11 && bpose_undock_changes == 10);
        beh = X4P(pdock_classes[1]);
        assert(!contact(ship));
        beh = X4P(pdock_classes[0]);
        test_bpose_pointer(model, PDOCK_DEFAULT, &beh);
        test_bpose_pointer(model, PDOCK_ACTIVE, NULL);
        assert(!contact(ship));
        { /* Ships' movement on several cores asks which ships need the frame thread for this: the same ones, on any
           * thread, and the question neither counts nor enters the list. */
            const LONG64 asked = bpose_undocks;
            const uint64_t issued = stats.issued;
            assert(!bpose_dock_leaving(ship));
            ui_thread = GetCurrentThreadId() + 1;
            test_bpose_pointer(model, PDOCK_ACTIVE, &beh);
            assert(bpose_dock_leaving(ship)); /* still on the undock path */
            test_bpose_pointer(agent, 0xef0, NULL);
            assert(!bpose_dock_leaving(ship));
            test_bpose_pointer(controller, 0, X4P(UNDOCK_CONTROLLER_VTABLE));
            assert(bpose_dock_leaving(ship)); /* undocking */
            test_bpose_pointer(controller, 0, X4P(0x2c51158u));
            stats.issued++;
            assert(!bpose_dock_leaving(ship));
            ui_thread = GetCurrentThreadId();
            assert(bpose_departing(*(uint64_t *)(ship + 8), stats.issued, 1) && bpose_dock_leaving(ship));
            stats.issued++;
            assert(bpose_dock_leaving(ship)); /* the step after the handoff */
            stats.issued++;
            assert(!bpose_dock_leaving(ship) && bpose_undocks == asked);
            test_bpose_pointer(ship, 0x200, NULL);
            assert(!bpose_dock_leaving(ship));
            test_bpose_pointer(ship, 0x200, controller);
            stats.issued = issued;
        }
        stats.issued -= 59;
        bpose_dock_capture_test = NULL;
    }
    unsigned char *wreck = (unsigned char *)&test_ptf_parts[2], *zone = (unsigned char *)&test_ptf_parts[1],
                  *part = (unsigned char *)&test_ptf_parts[4];
    ptf_hier_fn stub = (ptf_hier_fn)(void *)bpose_page;
    {
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        test_ptf_seen_time = 0;
        assert(stub(wreck, m, zone, 0) == m && test_ptf_locals == 1 && test_ptf_seen_time == now);
        assert(m[0] == 31.0f && m[1] == 62.0f && m[2] == 93.0f && m[4] == 1.0f && m[9] == 1.0f &&
               m[14] == 1.0f);
    }
    {
        __declspec(align(16)) float n[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        assert(stub(part, n, zone, 0) == n && test_ptf_locals == 2 && n[0] == 80.0f && n[1] == 160.0f &&
               n[2] == 240.0f);
    }
    assert(bpose_diverted == 2 && bpose_calls == 2 && bpose_differs == 2 && bpose_rows == 2 &&
           !bpose_failures && bpose_last_time == now);
    {
        char row[1024];
        assert(bpose_row_text(0, row, sizeof(row)) > 0 && strstr(row, "kind=sim ") &&
               strstr(row, " sim=0000f841") && strstr(row, " native=00000000"));
    }
    /* The greeting's stub: the same composition, counted as the greeting's. */
    {
        ptf_hier_fn greet_stub = (ptf_hier_fn)(void *)(bpose_page + 0x10);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        test_ptf_seen_time = 0;
        assert(greet_stub(wreck, m, zone, 0) == m && test_ptf_locals == 1 && test_ptf_seen_time == now &&
               m[0] == 31.0f);
        assert(bpose_site_diverted[BPOSE_SITE_GREET] == 1 && bpose_site_diverted[BPOSE_SITE_CREATE] == 2 &&
               bpose_diverted == 3);
        char row[1024];
        assert(bpose_row_text(2, row, sizeof(row)) > 0 && strstr(row, " site=greet"));
    }
    /* ...and the NPC-to-NPC branch's stub, counted as its own. */
    {
        ptf_hier_fn npc_stub = (ptf_hier_fn)(void *)(bpose_page + 0x20);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        assert(npc_stub(wreck, m, zone, 0) == m && test_ptf_locals == 1 && m[0] == 31.0f &&
               bpose_site_diverted[BPOSE_SITE_NPC] == 1 && bpose_diverted == 4);
        char row[1024];
        assert(bpose_row_text(3, row, sizeof(row)) > 0 && strstr(row, " site=npc"));
    }
    {
        ptf_hier_fn mining_stub = (ptf_hier_fn)(void *)(bpose_page + 0x30);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        assert(mining_stub(wreck, m, zone, 0) == m && test_ptf_locals == 1 && test_ptf_seen_time == now &&
               m[0] == 31.0f);
        assert(bpose_site_diverted[BPOSE_SITE_MINING] == 1 && bpose_diverted == 5);
        char row[1024];
        assert(bpose_row_text(4, row, sizeof(row)) > 0 && strstr(row, " site=mining"));
    }
    /* NavCtrl::slot33 stubs: nav_ship diverts even with r9b=1; nav_hit diverts with r9b=0. */
    {
        ptf_hier_fn nav_ship_stub = (ptf_hier_fn)(void *)(bpose_page + 0x40);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        test_ptf_seen_time = 0;
        assert(nav_ship_stub(wreck, m, zone, 1) == m && test_ptf_locals == 1 && test_ptf_seen_time == now &&
               m[0] == 31.0f);
        assert(bpose_site_diverted[BPOSE_SITE_NAV_SHIP] == 1 && bpose_diverted == 6);
        char row[1024];
        assert(bpose_row_text(5, row, sizeof(row)) > 0 && strstr(row, " site=nav_ship"));
    }
    {
        ptf_hier_fn nav_hit_stub = (ptf_hier_fn)(void *)(bpose_page + 0x50);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        assert(nav_hit_stub(part, m, zone, 0) == m && test_ptf_locals == 2 && m[0] == 81.0f);
        assert(bpose_site_diverted[BPOSE_SITE_NAV_HIT] == 1 && bpose_diverted == 7);
        char row[1024];
        assert(bpose_row_text(6, row, sizeof(row)) > 0 && strstr(row, " site=nav_hit"));
    }
    /* Another thread gets the native call. */
    ui_thread = GetCurrentThreadId() + 1;
    {
        float m[16] = {0};
        test_ptf_native_value = 4.0f;
        assert(stub(wreck, m, zone, 0) == (void *)0x77 && m[0] == 4.0f && bpose_other == 1);
    }
    ui_thread = GetCurrentThreadId();
    bpose_test_tls = NULL;
    bpose_hier_native = NULL;
    /* Tamper: the tick check stops the gate; a foreign site is not restored over. */
    stats.issued = 0;
    boot_phase = 0;
    unsigned char keep[4];
    memcpy(keep, X4P(BPOSE_SITE) + 1, 4);
    X4P(BPOSE_SITE + 1)[0] ^= 1;
    assert(!bpose_owned() && !bpose_check() && !strcmp(bpose_stage, "site_changed"));
    bpose_restore();
    assert(bpose_installed && bpose_done && !strcmp(bpose_stage, "restore_foreign"));
    memcpy(X4P(BPOSE_SITE) + 1, keep, 4);
    bpose_restore();
    bpose_failures = 0;
    assert(!bpose_installed && bpose_restored && !bpose_done &&
           !memcmp(X4P(BPOSE_CREATE), create, sizeof(create)) && !bpose_on() && bpose_site_state() == 0);
    assert(!memcmp(X4P(BPOSE_GREET), greet, sizeof(greet)));
    assert(!memcmp(X4P(BPOSE_MINING_CALL), mining_call, sizeof(mining_call)));
    /* Armed again, a changed greeting site alone: not owned, the tick check stops; restore leaves that site, the other
     * goes back; once the site is ours again, restored. */
    stats.issued = 0;
    boot_phase = 0;
    bpose_restored = 0;
    assert(bpose_arm(BPOSE_SIM) && bpose_owned());
    memcpy(keep, X4P(BPOSE_GREET_SITE) + 1, 4);
    X4P(BPOSE_GREET_SITE + 1)[0] ^= 1;
    assert(!bpose_owned() && !bpose_check() && !strcmp(bpose_stage, "site_changed"));
    bpose_restore();
    assert(bpose_installed && !strcmp(bpose_stage, "restore_foreign") &&
           bpose_site_state_at(BPOSE_SITE_CREATE) == 0);
    memcpy(X4P(BPOSE_GREET_SITE) + 1, keep, 4);
    bpose_restore();
    bpose_failures = 0;
    assert(!bpose_installed && bpose_restored && bpose_site_state() == 0 &&
           !memcmp(X4P(BPOSE_GREET), greet, sizeof(greet)) &&
           !memcmp(X4P(BPOSE_NPC_CALL), npc_call, sizeof(npc_call)));
    char out[1024];
    assert(bpose_status(out, sizeof(out)) > 0 &&
           strstr(out, "mode=sim installed=0 restored=1 stage=restored") && strstr(out, " active=0 "));
    /* The view word test: 'observe' leaves it alone; 'sim' owns it, a change of it stops the gate, restore puts X4's back. */
    assert(!bpose_active_done && bpose_active_state() == 0);
    assert(bpose_dock_state() == 0 && !bpose_dock_done);
    bpose_restored = 0;
    assert(bpose_arm(BPOSE_OBSERVE) && bpose_site_state() == 1 && bpose_active_state() == 0 &&
           !bpose_active_done && bpose_nav_state() == 0 && !bpose_nav_done && bpose_owned());
    bpose_restore();
    assert(!bpose_installed && bpose_site_state() == 0);
    bpose_restored = 0;
    assert(bpose_arm(BPOSE_SIM) && bpose_active_state() == 1 && bpose_nav_state() == 1 && bpose_owned());
    X4P(BPOSE_ACTIVE)[3] ^= 1;
    assert(!bpose_owned() && !bpose_check());
    X4P(BPOSE_ACTIVE)[3] ^= 1;
    bpose_failures = 0;
    assert(bpose_owned());
    X4P(BPOSE_DOCK_TEST)[4] ^= 1;
    assert(!bpose_owned() && !bpose_check());
    X4P(BPOSE_DOCK_TEST)[4] ^= 1;
    bpose_failures = 0;
    assert(bpose_owned());
    X4P(BPOSE_NAV_WALK1)[2] ^= 1;
    assert(!bpose_owned() && !bpose_check());
    X4P(BPOSE_NAV_WALK1)[2] ^= 1;
    bpose_failures = 0;
    assert(bpose_owned());
    X4P(BPOSE_NAV_LAYER)[1] ^= 1;
    assert(!bpose_owned() && !bpose_check());
    X4P(BPOSE_NAV_LAYER)[1] ^= 1;
    bpose_failures = 0;
    assert(bpose_owned());
    bpose_restore();
    assert(!bpose_installed && bpose_site_state() == 0 && bpose_active_state() == 0 && !bpose_active_done &&
           bpose_nav_state() == 0 && !bpose_nav_done);
    assert(bpose_dock_state() == 0 && !bpose_dock_done);
    /* native_gate_body_pose_refs: pathing's two view word tests (the reference setter, the target check) in
     * X4's bytes, each change inside one aligned 16-byte block; off by default; with it 'sim' swaps both,
     * readers see X4's, a change stops the gate, restore leaves a changed one and takes it back once it is
     * ours again; 'observe' leaves them. */
    {
        static const unsigned char test11[11] = {0xf7, 0x84, 0x01, 0x1c, 0x01, 0x00,
                                                 0x00, 0x00, 0x00, 0x01, 0x00};
        const uint32_t refs_at[BPOSE_REFS] = {BPOSE_REFS_SET, BPOSE_REFS_CHECK};
        assert(BPOSE_REFS_SET == 0xe943a7u && BPOSE_REFS_CHECK == 0xe8d92fu && BPOSE_REFS_SIZE == 10u);
        for (unsigned i = 0; i < BPOSE_REFS; i++) {
            assert(!memcmp(X4P(refs_at[i]) - 1, test11, sizeof(test11)));
            unsigned first = BPOSE_REFS_SIZE, last = 0;
            for (unsigned k = 0; k < BPOSE_REFS_SIZE; k++) {
                if (bpose_refs_original[k] != bpose_refs_patched[k]) {
                    if (k < first) {
                        first = k;
                    }
                    last = k;
                }
            }
            assert(((refs_at[i] + first) & ~15u) == ((refs_at[i] + last) & ~15u));
        }
        /* the jumps after the tests: jne (the setter), je rel32 (the target check) */
        assert(X4P(BPOSE_REFS_SET + 10)[0] == 0x75 && X4P(BPOSE_REFS_CHECK + 10)[0] == 0x0f &&
               X4P(BPOSE_REFS_CHECK + 11)[0] == 0x84);
        assert(!bpose_refs && bpose_refs_state() == 0 && !bpose_refs_done);
        assert(x4dodge_dead_check(0));
        bpose_refs = 1;
        bpose_restored = 0;
        assert(bpose_arm(BPOSE_OBSERVE) && bpose_refs_state() == 0 && !bpose_refs_done);
        bpose_restore();
        assert(!bpose_installed && bpose_refs_state() == 0);
        X4P(BPOSE_REFS_CHECK)[2] ^= 1;
        bpose_restored = 0;
        assert(!bpose_arm(BPOSE_SIM) && !strcmp(bpose_stage, "site") && !bpose_installed);
        X4P(BPOSE_REFS_CHECK)[2] ^= 1;
        bpose_restored = 0;
        assert(bpose_arm(BPOSE_SIM) && bpose_refs_done && bpose_refs_state() == 1 && bpose_owned());
        unsigned char view[BPOSE_REFS_SIZE];
        for (unsigned i = 0; i < BPOSE_REFS; i++) {
            assert(!memcmp(X4P(refs_at[i]), bpose_refs_patched, BPOSE_REFS_SIZE) &&
                   read_local(X4P(refs_at[i]), view, sizeof(view)) &&
                   !memcmp(view, bpose_refs_original, sizeof(view)));
        }
        assert(bpose_status(out, sizeof(out)) > 0 && strstr(out, " refs=1") && strstr(out, " dodge_dead=1"));
        /* X4's two copies of a ship's contacts ask the live byte too (body_pose/dodge.rs) */
        assert(x4dodge_dead_check(1) && x4dodge_dead_check(2) && bpose_owned());
        X4P(BPOSE_REFS_SET)[1] ^= 1;
        assert(!bpose_owned() && !bpose_check());
        bpose_restore();
        assert(bpose_installed && !strcmp(bpose_stage, "restore_foreign") && bpose_site_state() == 0 &&
               bpose_refs_done);
        X4P(BPOSE_REFS_SET)[1] ^= 1;
        bpose_failures = 0;
        assert(bpose_refs_state() == 1); /* ours again: the next restore takes it back */
        bpose_restore();
        assert(!bpose_installed && bpose_refs_state() == 0 && !bpose_refs_done && bpose_site_state() == 0 &&
               bpose_active_state() == 0);
        assert(x4dodge_dead_check(0));
        assert(bpose_status(out, sizeof(out)) > 0 && strstr(out, " dodge_dead=0"));
        /* the red half of a comparison: X4's two tests stay, pathing's are ours all the same */
        SetEnvironmentVariableA("X4MP_DODGE_DEAD", "0");
        bpose_restored = 0;
        assert(bpose_arm(BPOSE_SIM) && bpose_refs_done && bpose_owned());
        assert(x4dodge_dead_check(0));
        bpose_restore();
        assert(!bpose_installed && !bpose_refs_done);
        SetEnvironmentVariableA("X4MP_DODGE_DEAD", NULL);
        bpose_refs = 0;
    }
    test_bpose_counts_reset();
    bpose_mode = BPOSE_OFF;
    bpose_restored = 0;
    bpose_stage = "idle";
    bpose_last_time = 0;
    if (bpose_page) {
        VirtualFree(bpose_page, 0, MEM_RELEASE);
        bpose_page = NULL;
    }
    stats.active = saved_active;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("body pose on X4.exe: pins, the swap, view, the stub runs GetTransformRelativeTo at the MoveWorker's game time; other threads native; tamper, restore; pathing refs tests PASS");
}
