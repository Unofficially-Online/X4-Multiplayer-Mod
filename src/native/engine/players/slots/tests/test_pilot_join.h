/* players/slots/pilot_join.h, the joiner's side: the package's pilot_players text (live w1q, slot 2 built, slot 3 absent). */
static void test_pilot_join_players(void) {
    const char *w1q =
            "v2/m6|2:0-2,2-3,3-14;16467c:8001273562e1e15e:127,16467d:800127c8e4f05e6e:127,16469c:0:0|3:none";
    assert(pjoin_parse_players(w1q) && pjoin_rx_mask == 2 && pjoin_rx_slots == 6);
    const pjoin_slot_rx *r = &pjoin_rx[2];
    assert(r->n == 3 && r->listed && r->ids[0] == 0x16467cull && r->ids[1] == 0x16467dull &&
           r->ids[2] == 0x16469cull);
    assert(r->created[0] == 0x8001273562e1e15eull && r->created[1] == 0x800127c8e4f05e6eull &&
           !r->created[2] && r->tick[0] == 0x127 && !r->tick[2]);
    assert(r->range[PJOIN_CONNECT][0] == 3 && r->range[PJOIN_CONNECT][1] == 0x14 &&
           !pjoin_rx[3].listed);
    /* Numbers of a list with freed slots at its front: a generation in the top bits, and in no order. */
    assert(pjoin_parse_players("v2/m2|2:0-2,2-3,3-3;20000020:0:0,10:0:0,4000000f:0:0") &&
           pjoin_rx[2].ids[0] == 0x20000020ull && pjoin_rx[2].ids[1] == 0x10u &&
           pjoin_rx[2].ids[2] == 0x4000000full);
    /* Refusals, each named. */
    static const struct {
        const char *text, *why;
    } bad[] = {{"v1/m6|2:none", "players_head"},
               {"v2/m7", "players_head"},
               {"v2/m4|2:none", "players_slot"},
               {"v2/m6|5:none", "players_slot"},
               {"v2/m6|2:0-1,1-2", "players_range"},
               {"v2/m6|2:0-1,1-2,2-2;10:0:0", "players_count"},
               {"v2/m6|2:0-1,0-2,2-2;10:0:0,21:0:0", "players_count"},
               {"v2/m6|2:1-2,2-3,3-3;10:0:0,20:0:0,30:0:0", "players_count"},
               {"v2/m6|2:0-9,9-2,2-2;10:0:0,20:0:0", "players_range"},
               {"v2/m6|2:0-9,9-9,9-9;10:0:0,20:0:0", "players_count"},
               {"v2/m6|2:0-1,1-2,2-2;10:0:0,zz", "players_ids"},
               {"v2/m6|2:0-0,0-0,0-0", "players_count"}};
    for (unsigned i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
        pjoin_resume_why = "-";
        if (pjoin_parse_players(bad[i].text) || strcmp(pjoin_resume_why, bad[i].why)) {
            printf("pilot join players: %s gave %s, not %s\n", bad[i].text, pjoin_resume_why, bad[i].why);
            assert(0);
        }
    }
    pjoin_parse_players("v2/m0");
    memset(pjoin_rx, 0, sizeof(pjoin_rx));
    pjoin_rx_mask = 0;
    pjoin_rx_slots = 0;
    pjoin_resume_why = "-";
    printf("pilot join: the package's slot players parsed (w1q's slot 2: 3 IDs, 2 created), every malformed text refused by name PASS\n");
}
/* 'pilot_state': the tables a joiner needs at T+1 round-trip through the text; ring entries only after T; refusals named. */
static void test_pilot_join_tables(void) {
    static char text[1u << 17];
    const unsigned saved_mask = pslot_mask;
    unsigned char *saved_player = pslots[2].player;
    unsigned saved_length = pslots[2].length;
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(pilot_ring, 0, sizeof(pilot_ring));
    pstk_ring[1][41 % PSTK_RING] = (pstk_staged){41, 5, 1, {1, 2, 3, 4, 5}}; /* applied after T=40: travels */
    pstk_ring[1][40 % PSTK_RING] = (pstk_staged){40, 3, 1, {9, 9, 9}}; /* applied at T: does not */
    pilot_ring[42 % PILOT_RING].tick = 42;
    pilot_ring[42 % PILOT_RING].present = 1;
    pilot_ring[42 % PILOT_RING].bytes[1][0] = 7;
    pstk_slot_frames[1].tick = 40;
    pstk_slot_frames[1].hash = 0x1234;
    pstk_slot_frames[1].r.count = 1;
    pstk_slot_frames[1].r.events[0] = (pstk_event){1, 0xd, 1};
    pstk_held_states[1][0] = 1;
    pstk_fire_on[1] = 1;
    pstk_fire_tick[1] = 39;
    pview_target_replay[1] = 0x77;
    pstk_flight = 1;
    pstk_flight_known = 1;
    pstk_frame_tick = 40;
    /* A store of the real layout (pslot_store_init's regions), a pattern everywhere but the zone pointer (0: no zone). */
    unsigned layout = 0, zone = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *g = &vpl_regions[i];
        if (g->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> g->cls & 1u)) {
            continue;
        }
        if (g->pointer) {
            zone = layout;
        }
        layout += g->size;
    }
    assert(layout && layout <= VPL_BLOCK_MAX && zone + 8 <= layout);
    pslot_mask = 2;
    static unsigned char fake_player[0x6f00];
    pslots[2].player = fake_player;
    pslots[2].length = layout;
    memset(fake_player, 0, sizeof(fake_player));
    {
        const double t1 = 38.68, t2 = 36.49;
        const uint64_t flag = 0x100000000ull; /* P_k's fields the rebuild lacks */
        memcpy(fake_player + 0x6a08, &flag, 8);
        memcpy(fake_player + 0x6e48, &t1, 8);
        memcpy(fake_player + 0x6e50, &t2, 8);
    }
    for (unsigned i = 0; i < layout; i++) {
        pslots[2].store[i] = (unsigned char)(i * 7 + 1);
    }
    memset(pslots[2].store + zone, 0, 8);
    pslots[2].throttle = 0.5f;
    pslots[2].assist[0] = 1;
    pslots[2].authority = 1;
    /* native_gate_pilot_first_stores: the first store travels too (first2=), pointers as portable IDs like the store's */
    pslot_first_stores = 1;
    for (unsigned i = 0; i < layout; i++) {
        pslots[2].first[i] = (unsigned char)(i * 3 + 2);
    }
    memset(pslots[2].first + zone, 0, 8);
    pslots[2].first_length = layout;
    const int n = pjoin_tables_state(text, sizeof(text), 40);
    assert(n > 0 && !strncmp(text, "v1/t28|stock=", 13) && strstr(text, "|store2=01080f16") &&
           strstr(text, "|first2=0205080b"));
    /* Clear what the text carries, read it back, unpack. */
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(pstk_held_states, 0, sizeof(pstk_held_states));
    memset(pstk_fire_on, 0, sizeof(pstk_fire_on));
    memset(pstk_fire_tick, 0, sizeof(pstk_fire_tick));
    memset(pview_target_replay, 0, sizeof(pview_target_replay));
    pstk_flight = 0;
    pstk_flight_known = 0;
    pstk_frame_tick = 0;
    pslots[2].throttle = 0;
    pslots[2].assist[0] = 0;
    pslots[2].authority = 0;
    assert(pjoin_tables_parse(text) && pjoin_tables_t == 40);
    memset(fake_player + 0x6a00, 0, 0x500);
    pjoin_stock_unpack();
    {
        /* A friend's person is in the world for the scripts from the first step, when their ship is. */
        static unsigned char ship[PFBODY_PLACED + 1];
        const pfbody_mark_fn mark_was = pfbody_mark;
        unsigned char *ship_was = pslots[2].ship;
        const int seated_was = pslots[2].seated;
        pfbody_mark = test_pfbody_mark;
        pslots[2].ship = ship;
        pslots[2].seated = 1;
        ship[PFBODY_PLACED] = 0;
        fake_player[PFBODY_PLACED] = 0;
        pjoin_seat_unpack(2);
        assert(!fake_player[PFBODY_PLACED]);
        ship[PFBODY_PLACED] = 1;
        pjoin_seat_unpack(2);
        assert(fake_player[PFBODY_PLACED] == 1);
        pfbody_mark = mark_was;
        pslots[2].ship = ship_was;
        pslots[2].seated = seated_was;
        fake_player[PFBODY_PLACED] = 0;
    }
    pjoin_seat_unpack(2);
    pjoin_pk_unpack(2);
    {
        double t1 = 0, t2 = 0;
        uint64_t flag = 0;
        memcpy(&flag, fake_player + 0x6a08, 8);
        memcpy(&t1, fake_player + 0x6e48, 8);
        memcpy(&t2, fake_player + 0x6e50, 8);
        assert(flag == 0x100000000ull && t1 == 38.68 && t2 == 36.49);
    }
    assert(pstk_slot_frames[1].tick == 40 && pstk_slot_frames[1].hash == 0x1234 &&
           pstk_slot_frames[1].r.events[0].id == 0xd && pstk_held_states[1][0] == 1);
    assert(pstk_fire_on[1] == 1 && pstk_fire_tick[1] == 39 && pview_target_replay[1] == 0x77 &&
           pstk_flight == 1 && pstk_flight_known == 1 && pstk_frame_tick == 40);
    assert(pslots[2].throttle == 0.5f && pslots[2].assist[0] == 1 && pslots[2].authority == 1 &&
           pslots[2].length == layout);
    assert(pjoin_store_rx_len[2] == layout && !memcmp(pjoin_store_rx[2], pslots[2].store, layout));
    assert(pjoin_first_rx_len[2] == layout && !memcmp(pjoin_first_rx[2], pslots[2].first, layout));
    pslot_first_stores = 0;
    pslots[2].first_length = 0;
    {
        const int m = pjoin_tables_state(text, sizeof(text), 40);
        assert(m > 0 && !strstr(text, "|first2="));
    } /* off: not carried */
    assert(pjoin_tables_parse(text) && !pjoin_first_rx_len[2]);
    /* A zone pointer travels as a portable ID: one without a readable runtime ID refuses the state (never a raw address). */
    {
        static unsigned char bad_zone[16];
        uint64_t pointer = (uint64_t)(uintptr_t)bad_zone;
        memcpy(pslots[2].store + zone, &pointer, 8);
        assert(!pjoin_tables_state(text, sizeof(text), 40));
        memset(pslots[2].store + zone, 0, 8);
    }
    assert(pjoin_pstk_ring[1][41 % PSTK_RING].tick == 41 &&
           pjoin_pstk_ring[1][41 % PSTK_RING].bytes[4] == 5 && !pjoin_pstk_ring[1][40 % PSTK_RING].present);
    assert(pjoin_pilot_ring[42 % PILOT_RING].tick == 42 &&
           pjoin_pilot_ring[42 % PILOT_RING].bytes[1][0] == 7);
    /* Refusals: a wrong head, a blob of the wrong size, one missing, a stray name. */
    pjoin_resume_why = "-";
    assert(!pjoin_tables_parse("v2|stock=0") && !strcmp(pjoin_resume_why, "state_head"));
    assert(!pjoin_tables_parse("v1/t1|stock=00") && !strcmp(pjoin_resume_why, "state_blob"));
    assert(!pjoin_tables_parse("v1/t1|stock=0") && !strcmp(pjoin_resume_why, "state_missing"));
    assert(!pjoin_tables_parse("v1/t1|nonsense=0") && !strcmp(pjoin_resume_why, "state_store"));
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(pilot_ring, 0, sizeof(pilot_ring));
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(pstk_held_states, 0, sizeof(pstk_held_states));
    memset(pstk_fire_on, 0, sizeof(pstk_fire_on));
    memset(pstk_fire_tick, 0, sizeof(pstk_fire_tick));
    memset(pview_target_replay, 0, sizeof(pview_target_replay));
    pstk_flight = 0;
    pstk_flight_known = 0;
    pstk_frame_tick = 0;
    pslots[2].player = saved_player;
    pslots[2].length = saved_length;
    pslots[2].throttle = 0;
    pslots[2].assist[0] = 0;
    pslots[2].authority = 0;
    pslot_mask = saved_mask;
    pjoin_resume_why = "-";
    printf("pilot join: the pilot tables at T round-trip through 'pilot_state' (rings after T only, frames, held keys, fire, view, seats, stores), refusals named PASS\n");
}

/* R5 (players/slots/pilot_join_modules.h): the per-slot modules' state at T round-trips through 'pilot_state' (the UI replay's
 * staged sections and the hit claims after T only, the order aliases, the death records, the consumed keys); the checks
 * refuse by name, before anything changes, what is not carried yet. */
/* The joiner's object lookup: one ship at one runtime ID (the slot-ship carry). */
static unsigned char *test_pjoin_ship;
static uint64_t test_pjoin_ship_id;
static void *test_pjoin_find(void *map, uint64_t runtime, unsigned kind) {
    (void)map;
    (void)kind;
    return test_pjoin_ship && runtime == test_pjoin_ship_id ? test_pjoin_ship : NULL;
}

/* What player 1's hands hold (b1): X4's bank of the stick, the keys and the throttle, and the WHOLE controller, word for
 * word. A word the joiner does not get stands in pjoin_b1_left with its reason, or is an address. */
static uint64_t test_hands_words[2][PJOIN_B1_CONTROLLER / 8u];
static int test_hands_left(uint32_t at) {
    for (unsigned i = 0; i < PJOIN_B1_LEFT; i++) {
        if (at >= pjoin_b1_left[i].from && at < pjoin_b1_left[i].to) {
            assert(pjoin_b1_left[i].why && strlen(pjoin_b1_left[i].why) > 20);
            return 1;
        }
    }
    return 0;
}
static void test_hands_bank(int session) {
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        for (unsigned b = 0; r->base == VPL_BASE_IMAGE && b < r->size; b++) {
            X4B(pnat_base, r->offset)[b] = session ? (unsigned char)(1u + (r->offset + b) % 251u) : 0;
        }
    }
    memset(X4B(pnat_base, PFOOT_BANK), session ? 7 : 0, PFOOT_BANK_SIZE);
}
static void test_hands_fill(uint64_t *words, uint64_t top, unsigned char *ship) {
    for (uint32_t at = 0; at < PJOIN_B1_CONTROLLER; at += 8) {
        words[at / 8] = top | at; /* no address: at or above 2^47 */
    }
    memcpy(&words[0x28 / 8], &ship, 8);
}
/* tg: what each player has selected. The package holds player 1's (the caller's `rx`), slot 3's goes directly. */
static uint64_t test_target_word(const unsigned char *player, uint32_t at) {
    uint64_t w = 0;
    memcpy(&w, player + at, 8);
    return w;
}
static void test_target_set(unsigned char *player, uint64_t id, uint64_t link) {
    const uint64_t place = 0x400000003f800000ull;
    memset(player + 0x6dc0, 0, 0x90);
    memcpy(player + 0x6dc8, &link, 8);
    memcpy(player + PRES_TARGET, &id, 8);
    memcpy(player + 0x6e30, &place, 8);
    memset(player + 0x6e20, 0, 8);
    memcpy(player + 0x6e21, &link, 5); /* behind the flag, as the memory came: with it the word looks like an address */
    player[0x6e20] = id != 0;
    memset(player + 0x6e40, (int)(id & 0x7fu), 8); /* behind the holder: not carried */
}
static void test_pilot_join_slot_target(void) {
    static _Alignas(16) unsigned char session[0x7000], joiner[0x7000];
    unsigned char *const saved = pslots[3].player;
    const pjoin_tg rx = pjoin_tg_rx;
    const int seen = pjoin_tg_seen;
    test_target_set(session, 0x52d52u, 0x3d481490u); /* addresses below 4 GB, as under Wine */
    test_target_set(joiner, 0, 0x2c112208u);
    pslots[3].player = session;
    pjoin_tg_pack(40);
    assert(pjoin_tg_tx.tick == 40 && (pjoin_tg_tx.players & 6u) == 4u && !(pjoin_tg_tx.players >> 3));
    memcpy(&pjoin_tg_rx, &pjoin_tg_tx, sizeof(pjoin_tg_rx));
    pjoin_tg_seen = 1;
    pslots[3].player = joiner;
    pjoin_tg_apply();
    assert(test_target_word(joiner, PRES_TARGET) == 0x52d52u &&
           test_target_word(joiner, 0x6e20) == (0x2c112208ull << 8 | 1u) && /* the flag alone */
           test_target_word(joiner, 0x6dc8) == 0x2c112208u && !test_target_word(joiner, 0x6e40) &&
           test_target_word(joiner, 0x6e30) == test_target_word(session, 0x6e30));
    pslots[3].player = NULL; /* a slot the session has, not built here: nothing to write to */
    pjoin_tg_apply();
    pslots[3].player = saved;
    memcpy(&pjoin_tg_rx, &rx, sizeof(pjoin_tg_rx));
    pjoin_tg_seen = seen;
}
/* st: stand-ins of X4's rule managers, its lists of themes and wares (one set per side) and the slots' tables. */
#define TEST_ST_KEY(i) (0x1000000000ull * ((i) + 1u))
static _Alignas(16) unsigned char test_st_rules[2][UIFAC_KINDS][0x40], test_st_theme[2][4][0x100],
        test_st_ware[2][2][0x40], test_st_node[2][2][0x40], test_st_list[2][0x40], test_st_themes[2][0x40];
static void test_st_put(unsigned char *at, const void *v) {
    memcpy(at, &v, 8);
}
static void *test_st_paint(unsigned side, unsigned i) {
    return test_st_theme[side][i] + PJOIN_ST_NODE;
}
static void test_st_push_back(void *vector, void *const *ware) {
    uint64_t size = 0;
    memcpy(&size, (unsigned char *)vector + 0x28, 8);
    assert(size < 4);
    memcpy((unsigned char *)vector + 8 * size++, ware, 8);
    memcpy((unsigned char *)vector + 0x28, &size, 8);
}
/* X4's lists as side `side` has them: themes 0 < 1 < 2 with 1 on top and 3 under 2, two wares. */
static void test_st_side(unsigned char *base, unsigned side, unsigned char *player, const int32_t counter[3]) {
    static const char *const ids[2] = {"spaceweed", "spacefuel"};
    static const uint64_t keys[2] = {0x4a17f483d5f3a896ull, 0x26e826a72677d15ull}; /* X4's hash of them */
    const uint64_t length = 9, room = 15;
    assert(VirtualAlloc(X4B(base, X4_RVA_WARE_DB_DATABASE), 8, MEM_COMMIT, PAGE_READWRITE));
    for (unsigned kind = 1; kind < UIFAC_KINDS; kind++) {
        assert(VirtualAlloc(X4B(base, uifac_manager_rva[kind]), 8, MEM_COMMIT, PAGE_READWRITE));
        memcpy(test_st_rules[side][kind], &counter[kind - 1], 4);
        test_st_put(X4B(base, uifac_manager_rva[kind]), test_st_rules[side][kind]);
    }
    unsigned char(*t)[0x100] = test_st_theme[side], *end = test_st_themes[side];
    memset(t, 0, sizeof(test_st_theme[side]));
    for (unsigned i = 0; i < 4; i++) {
        const uint64_t key = TEST_ST_KEY(i);
        memcpy(t[i] + UIFAC_N_KEY, &key, 8);
    }
    test_st_put(end + UIFAC_N_LEFT, t[1]);
    test_st_put(t[1], end);
    test_st_put(t[1] + UIFAC_N_LEFT, t[0]);
    test_st_put(t[1] + UIFAC_N_RIGHT, t[2]);
    test_st_put(t[0], t[1]);
    test_st_put(t[2], t[1]);
    test_st_put(t[2] + UIFAC_N_RIGHT, t[3]);
    test_st_put(t[3], t[2]);
    test_st_put(player + pss_regions[PSS_R_THEMES].offset, test_st_paint(side, 0));
    const unsigned low = keys[0] < keys[1] ? 0 : 1;
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *ware = test_st_ware[side][i], *node = test_st_node[side][i];
        memcpy(ware + 0x10, ids[i], 10);
        memcpy(ware + 0x20, &length, 8);
        memcpy(ware + 0x28, &room, 8);
        memcpy(node + UIFAC_N_KEY, &keys[i], 8);
        test_st_put(node + UIFAC_N_VALUE, ware);
        test_st_put(node + UIFAC_N_RIGHT, i == low ? test_st_node[side][!low] : NULL);
    }
    test_st_put(test_st_list[side] + X4_OFF_WARE_DB_DATABASE_MAP + UIFAC_N_LEFT, test_st_node[side][low]);
    test_st_put(X4B(base, X4_RVA_WARE_DB_DATABASE), test_st_list[side]);
}
/* Slot k's table on side `side`: a paint theme, both waits or none, wares. */
static void test_st_table(unsigned k, unsigned side, unsigned paint, unsigned waits, unsigned wares) {
    const uint64_t four = 4;
    pss_slot_t *s = &pss_slots[k];
    memset(s->values, 0, sizeof(s->values));
    memcpy(s->values + PSS_AT_WARES + 0x20, &four, 8);
    test_st_put(s->values + PSS_AT_PAINT, test_st_paint(side, paint));
    test_st_put(s->values + PSS_AT_PAINT + 8, test_st_paint(side, paint));
    s->values[PSS_AT_LEVEL] = (unsigned char)(paint + 1);
    s->values[PSS_AT_WAITS] = s->values[PSS_AT_WAITS + 1] = s->values[PSS_AT_RESERVE] = (unsigned char)waits;
    for (unsigned i = 0; i < wares; i++) {
        void *ware = test_st_ware[side][i];
        test_st_push_back(s->values + PSS_AT_WARES, &ware);
    }
    s->filled = 1;
}
static void test_st_session(unsigned char *base, unsigned char *player) {
    static const int32_t counter[3] = {7, 1, 5};
    test_st_side(base, 0, player, counter);
    test_st_table(2, 0, 3, 1, 2);
    test_st_table(3, 0, 1, 0, 0);
    pss_slots[4].filled = 0;
}
static void test_st_joiner(unsigned char *base, unsigned char *player) {
    static const int32_t counter[3] = {2, 1, 2};
    test_st_side(base, 1, player, counter);
    test_st_table(2, 1, 0, 0, 0); /* filled from player 1's settings at T */
    pss_slots[3].filled = 0;      /* not filled yet */
    test_st_table(4, 1, 0, 0, 1); /* filled here, not in the session */
    pss_slots[4].used = 1;
}
static void test_st_check(void) {
    const unsigned char *two = pss_slots[2].values, *three = pss_slots[3].values;
    void *const three_on = test_st_paint(1, 3), *const one_on = test_st_paint(1, 1);
    void *const wares[2] = {test_st_ware[1][0], test_st_ware[1][1]};
    uint64_t size[2];
    memcpy(&size[0], two + PSS_AT_WARES + 0x28, 8);
    memcpy(&size[1], three + PSS_AT_WARES + 0x28, 8);
    for (unsigned kind = 1; kind < UIFAC_KINDS; kind++) {
        assert(!memcmp(test_st_rules[0][kind], test_st_rules[1][kind], 4));
    }
    assert(!memcmp(two + PSS_AT_PAINT, &three_on, 8) && !memcmp(two + PSS_AT_PAINT + 8, &three_on, 8) &&
           two[PSS_AT_LEVEL] == 4 && two[PSS_AT_WAITS] == 1 && two[PSS_AT_WAITS + 1] == 1 &&
           two[PSS_AT_RESERVE] == 1 && size[0] == 2 && !memcmp(two + PSS_AT_WARES, wares, 16));
    assert(pss_slots[3].filled && !memcmp(three + PSS_AT_PAINT, &one_on, 8) && three[PSS_AT_LEVEL] == 2 &&
           !three[PSS_AT_WAITS] && !size[1] && three[PSS_AT_WARES + 0x20] == 4);
    assert(!pss_slots[4].filled && !pss_slots[4].used); /* the next pass fills it, as in the session */
    /* what is not there: a theme and a ware this PC does not know, a package with a range beyond its list */
    assert(!pjoin_st_theme(test_st_paint(1, 0), TEST_ST_KEY(3) + 1) && !pjoin_st_theme(NULL, TEST_ST_KEY(1)) &&
           !pjoin_st_ware(1) && pjoin_st_sound(&pjoin_st_rx));
    pjoin_st bad = pjoin_st_rx;
    bad.slot[1].first = bad.wares;
    assert(!pjoin_st_sound(&bad));
}
/* The object in whose frame a ship is held: a component with its runtime ID, its count and its state. */
#define TEST_FRAME_ID 0x51f2au
static void test_frame_object(unsigned char *object, uint32_t state) {
    const uint64_t id = TEST_FRAME_ID;
    const uint32_t count[2] = {3, state};
    memset(object, 0, 0x80);
    memcpy(object + 8, &id, 8);
    memcpy(object + 0x40, count, 8);
}
static uint32_t test_frame_u32(const unsigned char *object, unsigned at) {
    uint32_t v;
    memcpy(&v, object + at, 4);
    return v;
}
/* Every player's ship, not the first one's only: slot 3's controller takes the object as X4 does, with its place and
 * motion; one the session holds in none gives the joiner's back; a joiner without the object refuses the join. */
static void test_pilot_join_slot_frame(void) {
    static _Alignas(16) unsigned char ship[0x40], other[0x40], held[0x80], stale[0x80];
    uint64_t *const session = test_hands_words[0], *const joiner = test_hands_words[1];
    unsigned char *const saved = pslots[3].controller, *const first = pnat_controller;
    unsigned char *at = held;
    const uint64_t ship_id = 0x92dc1u, other_id = 0x92dc2u;
    const pjoin_fr rx = pjoin_fr_rx;
    const int seen = pjoin_fr_seen;
    const pilot_find_fn find = pdeath_find;
    memcpy(ship + 8, &ship_id, 8);
    memcpy(other + 8, &other_id, 8);
    test_frame_object(held, 1);
    test_frame_object(stale, 2);
    test_hands_fill(session, 0x9000000000000000ull, ship);
    memcpy(&session[PJOIN_FR_OBJECT / 8], &at, 8);
    session[PJOIN_FR_FLAG / 8] = 0x1234567801ull;
    pnat_controller = NULL;
    pslots[3].controller = (unsigned char *)session;
    pjoin_fr_pack(40);
    assert(pjoin_fr_tx.tick == 40 && pjoin_fr_tx.slots[2].ship == ship_id &&
           pjoin_fr_tx.slots[2].object == TEST_FRAME_ID && pjoin_fr_tx.slots[2].flag == 1 &&
           !pjoin_fr_tx.slots[0].ship && !pjoin_fr_tx.slots[0].object);
    memcpy(&pjoin_fr_rx, &pjoin_fr_tx, sizeof(pjoin_fr_rx));
    pjoin_fr_seen = 1;
    pdeath_find = NULL;
    assert(!pjoin_fr_check());
    test_pjoin_ship = held;
    test_pjoin_ship_id = TEST_FRAME_ID;
    pdeath_find = test_pjoin_find;
    assert(pjoin_fr_check());
    pslots[3].controller = (unsigned char *)joiner;
    test_hands_fill(joiner, 0xa000000000000000ull, other); /* another ship: left alone */
    pjoin_fr_apply();
    assert(joiner[PJOIN_FR_OBJECT / 8] == (0xa000000000000000ull | PJOIN_FR_OBJECT) &&
           test_frame_u32(held, 0x40) == 3);
    test_hands_fill(joiner, 0xa000000000000000ull, ship);
    joiner[PJOIN_FR_OBJECT / 8] = 0;
    joiner[PJOIN_FR_FLAG / 8] = 0x5876543200ull;
    for (unsigned twice = 0; twice < 2; twice++) { /* the count is taken once */
        pjoin_fr_apply();
        assert(!memcmp(&joiner[PJOIN_FR_OBJECT / 8], &at, 8) && joiner[PJOIN_FR_FLAG / 8] == 0x5876543201ull &&
               !memcmp(&joiner[PJOIN_FR_FROM / 8], &session[PJOIN_FR_FROM / 8], PJOIN_FR_WORDS * 8u) &&
               test_frame_u32(held, 0x40) == 4 && test_frame_u32(held, 0x44) == 2);
    }
    pslots[3].controller = (unsigned char *)session; /* held in none at T */
    session[PJOIN_FR_OBJECT / 8] = 0;
    pjoin_fr_pack(41);
    memcpy(&pjoin_fr_rx, &pjoin_fr_tx, sizeof(pjoin_fr_rx));
    assert(pjoin_fr_check());
    pslots[3].controller = (unsigned char *)joiner;
    at = stale;
    memcpy(&joiner[PJOIN_FR_OBJECT / 8], &at, 8);
    pjoin_fr_apply();
    assert(!joiner[PJOIN_FR_OBJECT / 8] && joiner[PJOIN_FR_FLAG / 8] == 0x5876543200ull &&
           test_frame_u32(stale, 0x40) == 2);
    session[PJOIN_FR_OBJECT / 8] = 0x1234567890ull; /* an object the saver cannot read: no joiner has it */
    pslots[3].controller = (unsigned char *)session;
    pjoin_fr_pack(42);
    memcpy(&pjoin_fr_rx, &pjoin_fr_tx, sizeof(pjoin_fr_rx));
    assert(pjoin_fr_rx.slots[2].object == PJOIN_FR_NAMELESS && !pjoin_fr_check());
    pslots[3].controller = saved;
    pnat_controller = first;
    pdeath_find = find;
    test_pjoin_ship = NULL;
    memcpy(&pjoin_fr_rx, &rx, sizeof(pjoin_fr_rx));
    pjoin_fr_seen = seen;
}
/* A walking controller as a load leaves it (fill 0) or as the session has it: neither body nor floor. */
#define TEST_PLAYER_MOVES 512u /* the player's own controller, as pjoin_walk_of_player reads it */
static void test_walker(unsigned char *player, unsigned char *walker, size_t size, unsigned fill) {
    const uint64_t vtable = (uint64_t)(uintptr_t)X4B(pnat_base, PFOOT_FPC_VTABLE), none = 0;
    const uint64_t at = (uint64_t)(uintptr_t)walker;
    for (size_t i = 0; i < size; i++) {
        walker[i] = fill ? (unsigned char)(fill + i % 113u) : 0;
    }
    memcpy(walker, &vtable, 8);
    memcpy(walker + PJOIN_WALK_BODY, &none, 8);
    memcpy(walker + PJOIN_WALK_FLOOR, &none, 8);
    memcpy(player + TEST_PLAYER_MOVES, &at, 8);
}
/* At the admission (nobody walks by the module's word yet) player 1 stands where the session has him, to the
 * last bit, and what is this PC's own stays. No entry, another step, a seat: nothing is written. */
static void test_walker_early(const char *text, const unsigned char *session, unsigned char *joiner,
                              unsigned char *player, size_t size) {
    const char *const state = strstr(text, "v1/t");
    const size_t chars = strlen(state);
    const int walks = pfoot_state;
    const uint64_t none = 0;
    pfoot_state = PFOOT_SEATED;
    pjoin_walk_early(40, NULL, 0);
    pjoin_walk_early(40, state, (size_t)(strstr(state, "|b1=") - state));
    pjoin_walk_early(41, state, chars);
    for (size_t i = 8; i < size; i++) {
        assert(!joiner[i]);
    }
    memcpy(player + TEST_PLAYER_MOVES, &none, 8);
    pjoin_walk_early(40, state, chars);
    assert(!joiner[pjoin_walk_parts[0][0]]);
    test_walker(player, joiner, size, 0);
    pjoin_walk_early(40, state, chars);
    for (uint32_t i = 8; i < size; i++) {
        unsigned goes = 0;
        for (unsigned p = 0; p < PJOIN_WALK_PARTS; p++) {
            goes |= i >= pjoin_walk_parts[p][0] && i < pjoin_walk_parts[p][1];
        }
        assert(joiner[i] == (goes ? session[i] : 0));
    }
    pfoot_state = walks;
    assert(!pjoin_walk_apply(pjoin_walk_controller(&player), pjoin_b1_rx.foot)); /* the pass finds no more */
}
#include "x4/tests/input/walker_floor.h"
#include "x4/tests/input/walker_over.h"
#include "x4/tests/input/walker_anew.h"
static void test_pilot_join_hands(char *text, size_t capacity) {
    static _Alignas(16) unsigned char walker[2][PJOIN_WALK_END + 8u];
    static _Alignas(16) unsigned char ship[0x40], player[2][0x7000], universe[0x400], frame[0x80];
    const unsigned char *const held = frame;
    const pilot_find_fn find = pdeath_find;
    unsigned char *const saved_base = pnat_base, *const saved_controller = pnat_controller;
    const int foot_armed = pfoot_armed, foot_state = pfoot_state;
    const uint64_t ship_id = 0x92dabu, heap = 0x1234567890ull;
    const pss_fns saved_fns = pss_fn;
    const int settings_armed = pss_armed;
    pss_slot_t tables[PILOT_SLOTS + 1];
    memcpy(tables, pss_slots, sizeof(tables));
    uint64_t *const session = test_hands_words[0], *const joiner = test_hands_words[1];
    unsigned char *const base = VirtualAlloc(NULL, 0x6d00000u, MEM_RESERVE, PAGE_NOACCESS);
    unsigned char *at = universe;
    unsigned carried = 0, own = 0;
    assert(base);
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        assert(r->base != VPL_BASE_IMAGE ||
               VirtualAlloc(X4B(base, r->offset), r->size, MEM_COMMIT, PAGE_READWRITE));
    }
    assert(VirtualAlloc(X4B(base, VPL_UNIVERSE), 8, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(X4B(base, PFOOT_BANK), PFOOT_BANK_SIZE, MEM_COMMIT, PAGE_READWRITE));
    memcpy(X4B(base, VPL_UNIVERSE), &at, 8);
    memcpy(ship + 8, &ship_id, 8);
    pnat_base = base;
    pfoot_armed = 1;
    pfoot_state = PFOOT_WALKING;
    /* the two lists of the controller's parts: every byte in exactly one */
    for (uint32_t w = 0; w < PJOIN_B1_CONTROLLER; w += 8) {
        unsigned in = (unsigned)test_hands_left(w);
        for (unsigned p = 0; p < PJOIN_B1_PARTS; p++) {
            in += w >= pjoin_b1_parts[p][0] && w < pjoin_b1_parts[p][1];
        }
        assert(in == 1);
        carried += !test_hands_left(w);
    }
    assert(carried == PJOIN_B1_WORDS);
    /* the session at T */
    test_hands_bank(1);
    test_hands_fill(session, 0x9000000000000000ull, ship);
    test_frame_object(frame, 1); /* at a dock: the ship's numbers are relative to this object */
    memcpy(&session[0x19390 / 8], &held, 8);
    session[0x19400 / 8] |= 1u;
    test_pjoin_ship = frame;
    test_pjoin_ship_id = TEST_FRAME_ID;
    pdeath_find = test_pjoin_find;
    memset(player[0] + PJOIN_B1_ASSIST, 1, 16);
    test_target_set(player[0], 0x93624u, heap);
    at = player[0];
    memcpy(universe + VPS_SINGLETON, &at, 8);
    test_walker(player[0], walker[0], sizeof(walker[0]), 3);
    pnat_controller = (unsigned char *)session;
    pss_armed = 1;
    pss_fn.push_back = test_st_push_back;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pss_slots[k].filled = 0;
    }
    test_st_session(base, player[0]);
    pstk_scope_slot = 2; /* inside a slot's scope X4's globals are that slot's: nothing goes over */
    assert(pjoin_tables_state(text, capacity, 40) > 0 && strstr(text, "|b1=0|") &&
           strstr(text, "|tg=0|st=0|fr=0"));
    pstk_scope_slot = 0;
    assert(pjoin_tables_state(text, capacity, 40) > 0 && strstr(text, "|b1=2800000000000000ab2d09"));
    test_walker_floor(player[0], walker[0], sizeof(walker[0]));
    test_walker_over(walker[0], sizeof(walker[0]));
    test_walker_anew(player[0], walker[0], sizeof(walker[0]));
    /* the joiner: the load left every one of them otherwise */
    for (unsigned other = 0; other < 2; other++) {
        const uint64_t id = ship_id + other;
        test_hands_bank(0);
        test_hands_fill(joiner, 0xa000000000000000ull, ship);
        joiner[0x19400 / 8] = heap;
        memset(player[1], 0, sizeof(player[1]));
        test_target_set(player[1], 0, heap + 0x100);
        test_st_joiner(base, player[1]);
        at = player[1];
        memcpy(universe + VPS_SINGLETON, &at, 8);
        test_walker(player[1], walker[1], sizeof(walker[1]), 0);
        test_walker_early(text, walker[0], walker[1], player[1], sizeof(walker[1]));
        memcpy(ship + 8, &id, 8);
        pnat_controller = (unsigned char *)joiner;
        pjoin_resume_why = "-";
        assert(pjoin_tables_parse(text) && pjoin_fr_check());
#ifndef X4MP_RUST_JOIN_WORLD /* the solver, as PCSV carries it */
        uint64_t listed[JOIN_SOLVER_BLOCKS] = {0};
        join_solver_listed(listed);
        join_solver_curved(listed, join_solver_scratch.kind);
        assert(join_solver_fill(&join_solver_scratch, (const unsigned char *)session + JOIN_PCSV_AT));
        join_solver_absolute(&join_solver_scratch, (unsigned char *)joiner + JOIN_PCSV_AT, JOIN_PACKAGE_VERSION);
        memcpy((unsigned char *)joiner + JOIN_PCSV_AT, join_solver_buffer, JOIN_SOLVER_BYTES);
#endif
        pjoin_m5_apply();
        for (uint32_t w = 0; w < PJOIN_B1_CONTROLLER; w += 8) {
            const uint64_t was = w == 0x28                ? (uint64_t)(uintptr_t)ship
                                 : w == 0x19400           ? (other ? heap : (heap & ~0xffull) | 1u)
                                 : w == 0x19390 && !other ? (uint64_t)(uintptr_t)frame
                                                          : 0xa000000000000000ull | w;
            if (w >= JOIN_PCSV_AT && w < JOIN_PCSV_AT + JOIN_SOLVER_BYTES) {
#ifndef X4MP_RUST_JOIN_WORLD
                /* an axis list, and what it keeps of a curve, are each PC's own */
                const uint32_t word = (w - JOIN_PCSV_AT) / 8u;
                assert(joiner[w / 8] == (listed[word / 64u] >> (word % 64u) & 1u ? was : session[w / 8]));
#endif
            } else if (test_hands_left(w) || w == 0x19390 || w == 0x19400 || other) {
                assert(joiner[w / 8] == was); /* named, an address on one of the sides, or another ship */
                own++;
            } else {
                assert(joiner[w / 8] == session[w / 8]);
            }
        }
        for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
            const vpl_region *r = &vpl_regions[i];
            for (unsigned b = 0; r->base == VPL_BASE_IMAGE && b < r->size; b++) {
                const int goes = (r->cls == VPL_SIM || r->cls == VPL_DEVICE) && !r->pointer &&
                                 strcmp(r->name, "steering_saved");
                assert(X4B(base, r->offset)[b] == (goes ? (unsigned char)(1u + (r->offset + b) % 251u) : 0));
            }
        }
        for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
            assert(X4B(base, PFOOT_BANK)[i] == (pjoin_b1_walk_byte(i) ? 7 : 0));
        }
        assert(player[1][PJOIN_B1_ASSIST] == 1 && player[1][PJOIN_B1_ASSIST + 7] == 1 &&
               !player[1][PJOIN_B1_ASSIST + 8] && !player[1][PJOIN_B1_ASSIST - 1]);
        assert(test_target_word(player[1], PRES_TARGET) == 0x93624u && player[1][0x6e20] == 1 &&
               test_target_word(player[1], 0x6dc8) == heap + 0x100 && !test_target_word(player[1], 0x6e40) &&
               test_target_word(player[1], 0x6e30) == test_target_word(player[0], 0x6e30));
        test_st_check();
        assert(test_frame_u32(frame, 0x40) == 4 && test_frame_u32(frame, 0x44) == 2); /* taken once, by one ship */
    }
    pdeath_find = find;
    test_pjoin_ship = NULL;
    memcpy(pss_slots, tables, sizeof(tables));
    pss_fn = saved_fns;
    pss_armed = settings_armed;
    test_pilot_join_slot_target();
    test_pilot_join_slot_frame();
    assert(own > 0);
    /* the stick itself: yaw and pitch held between two inputs are what a load loses */
    assert(X4B(base, 0x2f4b720u)[0] && X4B(base, 0x2f4b720u)[4]);
    assert(pjoin_b1_rx.tick == 40 && !pjoin_tables_parse("v1/t28|b1=0"));
    pnat_controller = saved_controller;
    pnat_base = saved_base;
    pfoot_armed = foot_armed;
    pfoot_state = foot_state;
    pjoin_resume_why = "-";
    VirtualFree(base, 0, MEM_RELEASE);
}

static void test_pilot_join_modules(void) {
    static char text[1u << 18];
    static pfire_missile_slot missiles[PILOT_SLOTS];
    const int saved_death = pdeath_armed, saved_ui = uirep_armed, saved_foot_slots = pfslot_armed;
    const unsigned saved_mask = pslot_mask, saved_dead = pdeath_dead, saved_foot = pfoot_state,
                   saved_consumed = hit_consumed_count;
    memcpy(missiles, pfire_missiles, sizeof(missiles));
    memset(pfire_missiles, 0, sizeof(pfire_missiles));
    pslot_mask = 0;
    pdeath_armed = 1;
    uirep_armed = 1;
    pfslot_armed = 0;
    pdeath_dead = 0;
    pfoot_state = PFOOT_SEATED; /* no seats: test_pilot_join_tables */
    memset(uirep_ring, 0, sizeof(uirep_ring));
    memset(hit_stage_tick, 0, sizeof(hit_stage_tick));
    memset(hit_stage_count, 0, sizeof(hit_stage_count));
    memset(pdeath_slots, 0, sizeof(pdeath_slots));
    memset(pdeath_held, 0, sizeof(pdeath_held));
    memset(pfire_slots, 0, sizeof(pfire_slots));
    uirep_staged *ui = &uirep_ring[1][45 % UIREP_RING];
    ui->tick = 45;
    ui->present = 1;
    ui->length = 3;
    ui->bytes[2] = 9;
    uirep_ring[1][40 % UIREP_RING].tick = 40;
    uirep_ring[1][40 % UIREP_RING].present = 1; /* applied at T: does not travel */
    uirep_q_alias_count = 1;
    uirep_q_aliases[0] = (uirep_q_alias){2, 0x99, 3, 4, 1, 71};
    uirep_q_applied[1] = 1;
    pdeath_slots[1].deaths = 2;
    pdeath_slots[1].respawns = 2;
    pdeath_held[0][5] = 1;
    pdeath_released = 1;
    pveh_allow_until = 1840; /* player 1 asked for their spacesuit just before T */
    pveh_aboard_until = 77;
    pveh_in_suit = 1;
    const unsigned saved_dropped = pilot_dropped;
    uint64_t saved_drop_from[PILOT_SLOTS];
    memcpy(saved_drop_from, pilot_drop_from, sizeof(saved_drop_from));
    pilot_dropped = 4u; /* player 3 fell out in step 12 */
    pilot_drop_from[2] = 12;
    hit_stage_tick[44 % HIT_RING] = 44;
    hit_stage_count[44 % HIT_RING] = 1;
    hit_stage_ring[44 % HIT_RING][0].slot = 2;
    hit_stage_ring[44 % HIT_RING][0].apply = 44;
    hit_stage_tick[39 % HIT_RING] = 39;
    hit_stage_count[39 % HIT_RING] = 1; /* applied before T: does not travel */
    hit_consumed[0] = 0x1111;
    hit_consumed[1] = 0x2222;
    hit_consumed_count = 2;
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && strstr(text, "|m5=") && strstr(text, "|dh=") &&
           strstr(text, "|ur1_45=") && !strstr(text, "|ur1_40="));
    assert(strstr(text, "|hr44=") && !strstr(text, "|hr39=") && strstr(text, "|hc=11110000000000002222"));
    /* The joiner: nothing of it yet, but its own catch-up staged a claim for 44 already (the carried one goes first). */
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_q_alias_count = 0;
    memset(uirep_q_aliases, 0, sizeof(uirep_q_aliases));
    memset(uirep_q_applied, 0, sizeof(uirep_q_applied));
    memset(pdeath_slots, 0, sizeof(pdeath_slots));
    memset(pdeath_held, 0, sizeof(pdeath_held));
    pdeath_released = 0;
    pveh_allow_until = pveh_aboard_until = 0;
    pveh_in_suit = 0;
    pilot_dropped = 0; /* the first permit names player 3, and player 5 who falls out with it */
    pilot_drop_note(4u | 16u, 41 - pilot_delay);
    memset(hit_stage_tick, 0, sizeof(hit_stage_tick));
    memset(hit_stage_count, 0, sizeof(hit_stage_count));
    hit_consumed_count = 0;
    hit_stage_tick[44 % HIT_RING] = 44;
    hit_stage_count[44 % HIT_RING] = 1;
    hit_stage_ring[44 % HIT_RING][0].slot = 3;
    pjoin_resume_why = "-";
    assert(pjoin_tables_parse(text) && pjoin_m5_check());
    pjoin_m5_apply();
    assert(uirep_ring[1][45 % UIREP_RING].tick == 45 && uirep_ring[1][45 % UIREP_RING].length == 3 &&
           uirep_ring[1][45 % UIREP_RING].bytes[2] == 9 && !uirep_ring[1][40 % UIREP_RING].present);
    assert(uirep_q_alias_count == 1 && uirep_q_aliases[0].ctl == 0x99 && uirep_q_aliases[0].real == 4 &&
           uirep_q_aliases[0].seq == 1 && uirep_q_aliases[0].name == 71 &&
           uirep_q_applied[1] == 1);
    assert(pdeath_slots[1].deaths == 2 && pdeath_slots[1].respawns == 2 && pdeath_held[0][5] == 1 &&
           pdeath_released == 1 && pveh_allow_until == 1840 && pveh_aboard_until == 77 && pveh_in_suit == 1);
    assert(pilot_dropped == (4u | 16u) && pilot_drop_from[2] == 12 && pilot_drop_from[4] == 41 - pilot_delay);
    assert(!pstk_release_due(3, 41) && pstk_release_due(5, 41));
    pveh_allow_until = pveh_aboard_until = 0;
    pveh_in_suit = 0;
    assert(hit_stage_count[44 % HIT_RING] == 2 && hit_stage_ring[44 % HIT_RING][0].slot == 2 &&
           hit_stage_ring[44 % HIT_RING][1].slot == 3 && !hit_stage_count[39 % HIT_RING]);
    assert(hit_consumed_count == 2 && hit_consumed[0] == 0x1111 && hit_consumed[1] == 0x2222);
    /* The names forgotten at T on every client (session/join/join/hits.h): the carried hits and used-up names stay out,
     * the joiner's own claim of 44 stays. */
    {
        const int hold = join_shape_hold_on, armed = hitn_armed;
        memset(hit_stage_count, 0, sizeof(hit_stage_count));
        hit_consumed_count = 0;
        hit_stage_count[44 % HIT_RING] = 1;
        hit_stage_ring[44 % HIT_RING][0].slot = 3;
        join_shape_hold_on = hitn_armed = 1;
        pjoin_resume_why = "-";
        assert(strstr(text, "|hr44=") && strstr(text, "|hc=") && pjoin_tables_parse(text));
        pjoin_m5_apply();
        assert(hit_stage_count[44 % HIT_RING] == 1 && hit_stage_ring[44 % HIT_RING][0].slot == 3 &&
               !hit_consumed_count);
        join_shape_hold_on = hold;
        hitn_armed = armed;
    }
    pilot_dropped = saved_dropped;
    memcpy(pilot_drop_from, saved_drop_from, sizeof(saved_drop_from));
    /* A slot whose ship on the session is not the one this client resolved (a respawn before T): the joiner takes the
     * session's runtime ID when a live object has it, and refuses when none has. */
    {
        static _Alignas(16) unsigned char ship[0x400];
        const uint64_t new_id = 0x2220000123ull;
        const unsigned count = pilot_slot_count;
        pilot_slot saved_slots[2] = {pilot_slots[0], pilot_slots[1]};
        const pilot_find_fn find = pdeath_find;
        void *map = pdeath_map;
        const unsigned before = pjoin_ships_adopted;
        memset(ship, 0, sizeof(ship));
        memcpy(ship + 8, &new_id, 8);
        pilot_slot_count = 2;
        memset(pilot_slots, 0, 2 * sizeof(*pilot_slots));
        pilot_slots[0].runtime = 0x111;
        pilot_slots[1].runtime = new_id; /* the session: slot 2 in the new ship */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text));
        pilot_slots[1].runtime = 0x333;
        pilot_slots[1].saved = 0x16e8e5; /* the joiner: its config's ship */
        test_pjoin_ship = ship;
        test_pjoin_ship_id = new_id;
        pdeath_find = test_pjoin_find;
        pdeath_map = ship;
        pjoin_resume_why = "-";
        assert(pjoin_m5_check() && pjoin_ship_adopt == 2u &&
               pilot_slots[1].runtime == 0x333); /* the check changes nothing */
        assert(pjoin_m5_adopt_ships() && pilot_slots[1].runtime == new_id && pilot_slots[1].renewed &&
               pilot_slots[1].reversed && pilot_slots[1].resolved && pilot_slots[1].object == ship &&
               pilot_slots[1].saved == 0x16e8e5 && !pjoin_ship_adopt);
        assert(pjoin_ships_adopted == before + 1 && pilot_slots[0].runtime == 0x111 &&
               !pilot_slots[0].renewed);
        pilot_slots[1].runtime = 0x333;
        pilot_slots[1].renewed = 0;
        test_pjoin_ship = NULL; /* no live object has the ID */
        assert(!pjoin_m5_check() && !strcmp(pjoin_resume_why, "slot_ship_missing") &&
               pilot_slots[1].runtime == 0x333);
        {
            char status[256];
            assert(pjoin_status_text(status, sizeof(status)) > 0 && strstr(status, "adopted_ships="));
        }
        pdeath_find = find;
        pdeath_map = map;
        pilot_slot_count = count;
        pilot_slots[0] = saved_slots[0];
        pilot_slots[1] = saved_slots[1];
        pjoin_ship_adopt = 0;
        pjoin_resume_why = "-";
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
    }
    /* Refused before anything changes: a slot dead at T, a module armed on one side only, missiles shooting at T. */
    pdeath_slots[1].state = PDEATH_DEAD;
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) && !pjoin_m5_check() &&
           !strcmp(pjoin_resume_why, "death_at_T"));
    pdeath_slots[1].state = PDEATH_ALIVE;
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
    uirep_armed = 0;
    assert(pjoin_tables_parse(text) && !pjoin_m5_check() && !strcmp(pjoin_resume_why, "modules_armed"));
    uirep_armed = 1;
    pfire_missiles[2].shooting = 1;
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) && !pjoin_m5_check() &&
           !strcmp(pjoin_resume_why, "missiles_at_T"));
    pfire_missiles[2].shooting = 0;
    /* Secondary control posts (version 2): slot 1 at a post at T and a slot k at one travel, a walking one still refuses. m5
     * holds each slot's post by name: a seated slot's own (at_post), an unseated slot's pending first seat (pslot_start_post);
     * the joiner's check takes them all as its pending first seats, over its config's; a name this client's table does not
     * have, or a malformed one, refuses. */
    {
        static pslot_slot saved_slots[PILOT_SLOTS + 1];
        static char saved_start[PILOT_SLOTS + 1][PSLOT_POST_NAME_MAX + 1];
        static unsigned char table[0x60], names[3][32];
        memcpy(saved_slots, pslots, sizeof(pslots));
        memcpy(saved_start, pslot_start_post, sizeof(saved_start));
        const int saved_foot_armed = pfoot_armed;
        pfoot_armed = 1;
        unsigned char *const saved_base = pnat_base, *const base = VirtualAlloc(NULL, 0x6d00000u, MEM_RESERVE,
                                                                                PAGE_NOACCESS);
        assert(base && VirtualAlloc(base + (PSLOT_POST_NAMES & ~0xfffu), 0x1000, MEM_COMMIT, PAGE_READWRITE));
        pnat_base = base;
        memset(names, 0, sizeof(names));
        memcpy(names[1], "aipilot", 7);
        *(uint64_t *)(names[1] + 0x10) = 7;
        *(uint64_t *)(names[1] + 0x18) = 15;
        memcpy(names[2], "gunnercontrol", 13);
        *(uint64_t *)(names[2] + 0x10) = 13;
        *(uint64_t *)(names[2] + 0x18) = 15;
        {
            void *begin = names, *end = names + 3, *at = table;
            memcpy(table + 0x40, &begin, 8);
            memcpy(table + 0x48, &end, 8);
            memcpy(base + PSLOT_POST_NAMES, &at, 8);
        }
        memset(pslots, 0, sizeof(pslots));
        memset(pslot_start_post, 0, sizeof(pslot_start_post));
        pslots[2].seated = 1; /* at its pilot's seat */
        pslots[3].seated = 1;
        pslots[3].docked = 1;
        pslots[3].at_post = 2; /* at the gunner's post */
        memcpy(pslot_start_post[4], "aipilot", 8); /* absent, its first seat at a post pending */
        pstart[4] = (pstart_slot){
                PSTART_FOOT,
                0x3eaa7u,
                {1.5f, 0.25f, -2.0f, 1.0f, 0.0f},
                "gunnercontrol"}; /* ...and slot 5's start on foot and in its suit (version 3) */
        pstart[5] = (pstart_slot){PSTART_SUIT, 0x3ce11u, {0}, {0}};
        pfoot_state = PFOOT_POST; /* slot 1 at a post */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
        memset(pslot_start_post, 0, sizeof(pslot_start_post));
        memcpy(pslot_start_post[2], "gunnercontrol", 14); /* the joiner's config */
        memset(pstart, 0, sizeof(pstart));
        pstart[2].kind = PSTART_SUIT;
        pjoin_resume_why = "-";
        assert(pjoin_tables_parse(text) && pjoin_m5_check() && pjoin_m5_foot_state() == PFOOT_POST);
        assert(!pslot_start_post[2][0] && !strcmp(pslot_start_post[3], "gunnercontrol") &&
               !strcmp(pslot_start_post[4], "aipilot"));
        assert(!pstart[2].kind && pstart[4].kind == PSTART_FOOT && pstart[4].id == 0x3eaa7u &&
               pstart[4].place[0] == 1.5f && pstart[4].place[3] == 1.0f &&
               !strcmp(pstart[4].post, "gunnercontrol") && pstart[5].kind == PSTART_SUIT &&
               pstart[5].id == 0x3ce11u);
        pjoin_m5_rx.start[4].kind = PSTART_TRAVEL + 1;
        assert(!pjoin_m5_check() && !strcmp(pjoin_resume_why, "start_kind"));
        memset(pstart, 0, sizeof(pstart));
        pfoot_state = PFOOT_WALKING; /* slot 1 on foot at T: carried (7 Dec), the joiner starts it walking */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) &&
               pjoin_m5_check() && pjoin_m5_foot_state() == PFOOT_WALKING);
        memset(pstart, 0, sizeof(pstart));
        pfoot_state = PFOOT_DOCKED; /* ...in the pilot's seat of a docked ship: carried (25 Dec) */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) &&
               pjoin_m5_check() && pjoin_m5_foot_state() == PFOOT_DOCKED);
        memset(pstart, 0, sizeof(pstart));
        pfoot_state = PFOOT_LEAVING; /* ...its get-up still under way: not carried */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) &&
               !pjoin_m5_check() && !strcmp(pjoin_resume_why, "foot_at_T"));
        pfoot_state = PFOOT_SEATED;
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
        *(uint64_t *)(names[2] + 0x10) = 6; /* this client's table: no gunnercontrol */
        assert(pjoin_tables_parse(text) && !pjoin_m5_check() && !strcmp(pjoin_resume_why, "post_unknown"));
        *(uint64_t *)(names[2] + 0x10) = 13;
        pjoin_m5_rx.post[2][0] = 'G';
        assert(!pjoin_m5_check() && !strcmp(pjoin_resume_why, "post_name"));
        memset(pjoin_m5_rx.post[2], 'a', sizeof(pjoin_m5_rx.post[2]));
        assert(!pjoin_m5_check() && !strcmp(pjoin_resume_why, "post_name")); /* unended */
        memcpy(pslots, saved_slots, sizeof(pslots));
        memcpy(pslot_start_post, saved_start, sizeof(saved_start));
        pnat_base = saved_base;
        VirtualFree(base, 0, MEM_RELEASE);
        pfoot_state = PFOOT_SEATED;
        pfoot_armed = saved_foot_armed;
        pjoin_resume_why = "-";
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
    }
    /* Malformed R5 entries refuse the parse by name. */
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
    {
        const size_t n = strlen(text);
        strcat(text, "|ur9_0=0");
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_ui"));
        text[n] = 0;
    }
    {
        const size_t n = strlen(text);
        strcat(text, "|hr3=00");
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_hit"));
        text[n] = 0;
    }
    {
        char *m5 = strstr(text, "|m5=");
        m5[1] = 'x';
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_store"));
        m5[1] = 'm';
    }
    /* The pilots' ledger runs from the session's first step: a joiner goes on from the session's at T, so both have the
     * same hash at every later step. Begun anew, as before 24 Dec, it differs at T+1 and the first record checked ends
     * the join (early_ledger). */
    {
        static pearly_row rows[PEARLY_ROWS];
        const int early = pilot_early;
        const uint64_t state = pearly_state;
        uint32_t session_at_t = 0, session_after = 0, mine = 0;
        memcpy(rows, pearly_rows, sizeof(rows));
        pilot_early = 1;
        memset(pearly_rows, 0, sizeof(pearly_rows));
        pearly_state = 0;
        for (uint64_t tick = 1; tick <= 40; tick++) {
            pearly_note(tick);
        }
        assert(pearly_ledger_at(40, &session_at_t));
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && strstr(text, "|pe=2800000000000000"));
        pearly_note(41);
        assert(pearly_ledger_at(41, &session_after));
        assert(pjoin_tables_state(text + (1u << 17), 1u << 17, 42) <= 0); /* not T's: no package */
        /* begun anew */
        memset(pearly_rows, 0, sizeof(pearly_rows));
        pearly_state = 0;
        pearly_note(41);
        assert(pearly_ledger_at(41, &mine) && mine != session_after);
        /* gone on from T */
        memset(pearly_rows, 0, sizeof(pearly_rows));
        pearly_state = 0;
        pjoin_resume_why = "-";
        assert(pjoin_tables_parse(text));
        pjoin_m5_apply();
        assert(pearly_ledger_at(40, &mine) && mine == session_at_t);
        pearly_note(41);
        assert(pearly_ledger_at(41, &mine) && mine == session_after);
        /* a joiner without pilot early refuses the entry, and one with it a package without */
        pilot_early = 0;
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_ledger"));
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !strstr(text, "|pe="));
        pilot_early = 1;
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_ledger"));
        pilot_early = early;
        pearly_state = state;
        memcpy(pearly_rows, rows, sizeof(rows));
    }
    /* The number of the last call started (an answer names a call by it) and a long-range scan being charged. */
    {
        const unsigned calls = mdv_seq;
        scl_slot_t scan[PILOT_SLOTS];
        memcpy(scan, scl_slots, sizeof(scan));
        memset(scl_slots, 0, sizeof(scan));
        mdv_seq = 7;
        scl_slots[1].charging = scl_slots[1].held = 1;
        scl_slots[1].start = 12.5;
        scl_slots[1].duration = 1.5f;
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && strstr(text, "|cs=07000000"));
        mdv_seq = 0;
        memset(scl_slots, 0, sizeof(scan));
        pjoin_resume_why = "-";
        assert(pjoin_tables_parse(text));
        pjoin_m5_apply();
        assert(mdv_seq == 7 && scl_slots[1].charging && scl_slots[1].held && scl_slots[1].start == 12.5 &&
               scl_slots[1].duration == 1.5f && !scl_slots[0].charging);
        mdv_seq = calls;
        memcpy(scl_slots, scan, sizeof(scan));
    }
    /* The ships that left a dock in T keep its speed limit through T+1 on the joiner too. */
    {
        assert(bpose_departing(0x51, 40, 1) && bpose_departing(0x52, 40, 1));
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 &&
               strstr(text, "|bd=280000000000000051000000000000005200000000000000"));
        assert(pjoin_tables_state(text, sizeof(text), 38) <= 0 || !strstr(text, "|bd="));
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
        assert(bpose_departing(0x99, 42, 1) && !bpose_departing(0x51, 41, 0)); /* the lists have moved on */
        assert(pjoin_tables_parse(text) && pjoin_bd_count == 2);
        pjoin_m5_apply();
        assert(bpose_departing(0x51, 41, 0) && bpose_departing(0x52, 41, 0) &&
               !bpose_departing(0x53, 41, 0) && !bpose_departing(0x51, 42, 0));
        (void)bpose_departing(0x99, 42, 1); /* nothing of step 40 is left for what follows */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !strstr(text, "|bd="));
    }
    /* The faction records run since the first step: the receipt compares their hash at every step, and a later record may
     * name a rule by the token its create answered. */
    {
        static uifac_mapping map[UIFAC_TOKENS];
        const int armed = uifac_armed;
        const uint64_t hash = uifac_hash;
        const unsigned count = uifac_map_count, next = uifac_map_next;
        memcpy(map, uifac_map, sizeof(map));
        uifac_armed = 1;
        uifac_hash = 0x1122334455667788ull;
        memset(uifac_map, 0, sizeof(map));
        uifac_map[0].token = 0x7f000001u;
        uifac_map[0].id = 12;
        uifac_map[0].kind = 1;
        uifac_map_count = uifac_map_next = 1;
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && strstr(text, "|uf=8877665544332211"));
        uifac_hash = 0;
        memset(uifac_map, 0, sizeof(map));
        uifac_map_count = uifac_map_next = 0;
        pjoin_resume_why = "-";
        assert(pjoin_tables_parse(text));
        pjoin_m5_apply();
        assert(uifac_hash == 0x1122334455667788ull && uifac_map_count == 1 && uifac_map_next == 1 &&
               uifac_map[0].token == 0x7f000001u && uifac_map[0].id == 12 && uifac_map[0].kind == 1);
        /* a slot played before: its new player's tokens go on behind the old ones, another slot's do not count */
        {
            const uint32_t number = uifac_token_seq;
            const unsigned slot = stats.slot;
            stats.slot = 2;
            uifac_map[0].token = UIFAC_TOKEN | 2u << 16 | 5u;
            uifac_map[1].token = UIFAC_TOKEN | 3u << 16 | 9u;
            uifac_map[1].kind = 1;
            uifac_map_count = uifac_map_next = 2;
            assert(pjoin_tables_state(text, sizeof(text), 40) > 0);
            uifac_token_seq = 0;
            assert(pjoin_tables_parse(text));
            pjoin_m5_apply();
            assert(uifac_token_seq == 5);
            stats.slot = 4;
            uifac_token_seq = 0;
            pjoin_m5_apply();
            assert(uifac_token_seq == 0);
            stats.slot = slot;
            uifac_token_seq = number;
        }
        /* a record of three parts, two of them in by T: the third makes it whole on the joiner too */
        {
            static uifac_rx kept[PILOT_SLOTS];
            memcpy(kept, uifac_rx_slot, sizeof(kept));
            memset(uifac_rx_slot, 0, sizeof(kept));
            uifac_rx_slot[1].state = UIFAC_RX_PARTS;
            uifac_rx_slot[1].seq = 200;
            uifac_rx_slot[1].count = 3;
            uifac_rx_slot[1].next = 2;
            uifac_rx_slot[1].length = 2 * UIFAC_PART_DATA;
            memset(uifac_rx_slot[1].buf, 0xa5, 2 * UIFAC_PART_DATA);
            assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && strstr(text, "|ux1=c8000000") &&
                   !strstr(text, "|ux0=") && !strstr(text, "|ux2="));
            memset(uifac_rx_slot, 0, sizeof(kept));
            assert(pjoin_tables_parse(text));
            pjoin_m5_apply();
            assert(uifac_rx_slot[1].state == UIFAC_RX_PARTS && uifac_rx_slot[1].seq == 200 &&
                   uifac_rx_slot[1].count == 3 && uifac_rx_slot[1].next == 2 &&
                   uifac_rx_slot[1].length == 2 * UIFAC_PART_DATA && uifac_rx_slot[1].buf[0] == 0xa5 &&
                   uifac_rx_slot[1].buf[2 * UIFAC_PART_DATA - 1] == 0xa5 &&
                   uifac_rx_slot[0].state == UIFAC_RX_IDLE);
            uifac_rx_slot[1].next = 3; /* no part is left to come: never a record of a finished step */
            assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !pjoin_tables_parse(text) &&
                   !strcmp(pjoin_resume_why, "state_faction"));
            uifac_rx_slot[1].state = UIFAC_RX_READY;
            assert(pjoin_tables_state(text, sizeof(text), 40) <= 0);
            memset(uifac_rx_slot, 0, sizeof(kept));
            assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !strstr(text, "|ux"));
            pjoin_resume_why = "-";
            assert(pjoin_tables_parse(text));
            memcpy(uifac_rx_slot, kept, sizeof(kept));
        }
        uifac_armed = 0;
        assert(!pjoin_tables_parse(text) && !strcmp(pjoin_resume_why, "state_faction"));
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !strstr(text, "|uf="));
        uifac_armed = armed;
        uifac_hash = hash;
        uifac_map_count = count;
        uifac_map_next = next;
        memcpy(uifac_map, map, sizeof(map));
    }
    test_pilot_join_hands(text, sizeof(text));
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_q_alias_count = 0;
    memset(uirep_q_aliases, 0, sizeof(uirep_q_aliases));
    memset(uirep_q_applied, 0, sizeof(uirep_q_applied));
    memset(pdeath_slots, 0, sizeof(pdeath_slots));
    memset(pdeath_held, 0, sizeof(pdeath_held));
    pdeath_released = 0;
    memset(hit_stage_tick, 0, sizeof(hit_stage_tick));
    memset(hit_stage_count, 0, sizeof(hit_stage_count));
    memset(hit_stage_ring, 0, sizeof(hit_stage_ring));
    hit_consumed_count = saved_consumed;
    memcpy(pfire_missiles, missiles, sizeof(missiles));
    pslot_mask = saved_mask;
    pdeath_armed = saved_death;
    uirep_armed = saved_ui;
    pfslot_armed = saved_foot_slots;
    pdeath_dead = saved_dead;
    pfoot_state = saved_foot;
    pjoin_resume_why = "-";
    printf("pilot join: R5, the modules' state at T round-trips (UI sections and hit claims after T, order aliases, deaths, consumed keys, the pilots' ledger, the faction records, calls and scans), refusals named PASS\n");
}

/* Three rebuilt objects, two with a session key and one whose key initially has no ATTN row. */
static _Alignas(16) unsigned char test_pkat_objects[3][0x300];
static void *test_pkat_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    for (unsigned i = 0; i < 3; i++) {
        if (*(uint64_t *)(test_pkat_objects[i] + 8) == runtime) {
            return test_pkat_objects[i];
        }
    }
    return NULL;
}
static void test_pkat_levels(void) {
    assert(pjoin_parse_players("v2/m2|2:0-3,3-4,4-4;"
                               "10:8000010000000001:1,11:8000010000000002:1,"
                               "12:8000010000000004:1,20:0:0"));
    memset(pjoin_pk_attn_count, 0, sizeof(pjoin_pk_attn_count));
    pjoin_pk_attn_on = 0;
    pjoin_attn_rebuilt(2);
    assert(*(uint32_t *)(test_pkat_objects[0] + JOIN_ATTENTION) == 1);
    assert(!pjoin_pk_attn_count[0] && !pjoin_pk_attn_count[2]);
    pjoin_pk_attn_on = 1;
    pjoin_attn_rebuilt(2);
    assert(*(uint32_t *)(test_pkat_objects[0] + JOIN_ATTENTION) == 11);
    assert(*(uint32_t *)(test_pkat_objects[1] + JOIN_ATTENTION) == 11);
    assert(*(uint32_t *)(test_pkat_objects[0] + JOIN_ATTN_VIEW) == 11);
    assert(*(uint32_t *)(test_pkat_objects[0] + JOIN_ATTN_VIEW + JOIN_ATTN_VIEW_STRIDE) == 11);
    assert(*(uint32_t *)(test_pkat_objects[2] + JOIN_ATTENTION) == 1);
    assert(pjoin_pk_attn_count[0] == 2 && !pjoin_pk_attn_count[1] && pjoin_pk_attn_count[2] == 1);
    pjoin_attn_rebuilt(2);
    assert(pjoin_pk_attn_count[0] == 2 && pjoin_pk_attn_count[1] == 2);
    assert(pjoin_parse_players("v2/m2|2:0-1,1-1,1-1;"
                               "12:8000010000000003:1"));
    pjoin_attn_rebuilt(2);
    assert(*(uint32_t *)(test_pkat_objects[2] + JOIN_ATTENTION) == 9);
    assert(*(uint64_t *)(test_pkat_objects[2] + JOIN_ATTENTION_DUE) == 77);
    char text[240];
    assert(pjoin_status_text(text, sizeof(text)) > 0 && strstr(text, " pkat=1:3:2:2"));
    *(uint64_t *)(test_pkat_objects[2] + JOIN_ATTENTION_DUE) = 0;
    pjoin_attn_rebuilt(2);
    assert(*(uint64_t *)(test_pkat_objects[2] + JOIN_ATTENTION_DUE) == 77 && pjoin_pk_attn_count[1] == 3);
    join_rx.based = 0;
    memset(pjoin_pk_attn_count, 0, sizeof(pjoin_pk_attn_count));
    pjoin_attn_rebuilt(2);
    assert(!pjoin_pk_attn_count[0] && !pjoin_pk_attn_count[1] && !pjoin_pk_attn_count[2]);
}
static void test_pilot_join_attn(void) {
    const join_find_fn saved_find = join_world_find;
    void *saved_map = join_world_map;
    const int saved_based = join_rx.based;
    join_attn_rec *saved_attn = join_rx.t.attn;
    const uint32_t saved_nattn = join_rx.t.nattn;
    const uint64_t tick = CREATED_BIT | (UINT64_C(1) << CREATED_TICK_SHIFT);
    join_attn_rec session[] = {{tick | 1, 0, 11, 0}, {tick | 2, 0, 11, 0}, {tick | 3, 77, 9, JOIN_ATTN_DUE}};
    const int saved_on = pjoin_pk_attn_on;
    const unsigned saved_mask = pjoin_rx_mask, saved_slots = pjoin_rx_slots;
    const char *saved_why = pjoin_resume_why;
    static pjoin_slot_rx saved_rx[PILOT_SLOTS + 1];
    uint64_t counts[3];
    memcpy(saved_rx, pjoin_rx, sizeof(saved_rx));
    memcpy(counts, pjoin_pk_attn_count, sizeof(counts));
    memset(test_pkat_objects, 0, sizeof(test_pkat_objects));
    for (unsigned i = 0; i < 3; i++) {
        *(uint64_t *)(test_pkat_objects[i] + 8) = 0x10u + i;
        *(uint32_t *)(test_pkat_objects[i] + JOIN_ATTENTION) = 1;
    }
    join_world_find = test_pkat_find;
    join_world_map = test_pkat_objects;
    join_rx.based = 1;
    join_rx.t.attn = session;
    join_rx.t.nattn = 3;
    test_pkat_levels();
    join_world_find = saved_find;
    join_world_map = saved_map;
    join_rx.based = saved_based;
    join_rx.t.attn = saved_attn;
    join_rx.t.nattn = saved_nattn;
    memcpy(pjoin_rx, saved_rx, sizeof(saved_rx));
    pjoin_rx_mask = saved_mask;
    pjoin_rx_slots = saved_slots;
    pjoin_resume_why = saved_why;
    pjoin_pk_attn_on = saved_on;
    memcpy(pjoin_pk_attn_count, counts, sizeof(counts));
    printf("pilot join: rebuilt objects inherit session attention and due times (PKAT) PASS\n");
}
/* Issue #35: guest offer discovery memory (P_k + OFD_MEMORY RB-tree) round-trips through pilot_state
 * |ofd<k>=<hex> and restores via memory->vtable[+0x08] (without firing PlayerDiscoveredMissionOfferEvent)
 * with exact IEEE-754 expiry timestamps written back into the RB-tree nodes; malformed entries refuse as state_ofd. */
typedef struct {
    unsigned char raw[0x30];
} test_pjoin_ofd_node;
static unsigned char test_pjoin_ofd_player[PJOIN_OFD_MEMORY + 0x200] __attribute__((aligned(16)));
static test_pjoin_ofd_node test_pjoin_ofd_nodes[8] __attribute__((aligned(16)));
static unsigned test_pjoin_ofd_pool_used;
static unsigned test_pjoin_ofd_add_calls;
static double test_pjoin_ofd_last_duration;
static void *test_pjoin_ofd_vtable[4];
static unsigned char test_pjoin_ofd_add(void *memory, uint64_t id, double duration) {
    unsigned char *tree = (unsigned char *)memory + PJOIN_OFD_TREE;
    test_pjoin_ofd_add_calls++;
    test_pjoin_ofd_last_duration = duration;
    assert(test_pjoin_ofd_pool_used < 8);
    unsigned char *node = test_pjoin_ofd_nodes[test_pjoin_ofd_pool_used++].raw;
    memset(node, 0, 0x30);
    const double placeholder_expiry = 1000.0 + duration;
    memcpy(node + PJOIN_OFD_NODE_ID, &id, 8);
    memcpy(node + PJOIN_OFD_NODE_EXPIRY, &placeholder_expiry, 8);
    uintptr_t root = 0;
    uint64_t count = 0;
    memcpy(&root, tree + PJOIN_OFD_TREE_ROOT, 8);
    memcpy(&count, tree + PJOIN_OFD_TREE_COUNT, 8);
    if (!root) {
        uintptr_t p = (uintptr_t)tree, n = (uintptr_t)node;
        memcpy(node + PJOIN_OFD_NODE_PARENT, &p, 8);
        memcpy(tree + PJOIN_OFD_TREE_ROOT, &n, 8);
        memcpy(tree + PJOIN_OFD_TREE_LEFTMOST, &n, 8);
    } else {
        uintptr_t cur = root, parent = (uintptr_t)tree;
        int go_left = 0;
        while (cur) {
            uint64_t key = 0;
            memcpy(&key, (unsigned char *)cur + PJOIN_OFD_NODE_ID, 8);
            parent = cur;
            if (id < key) {
                go_left = 1;
                memcpy(&cur, (unsigned char *)cur + PJOIN_OFD_NODE_LEFT, 8);
            } else {
                go_left = 0;
                memcpy(&cur, (unsigned char *)cur + PJOIN_OFD_NODE_RIGHT, 8);
            }
        }
        uintptr_t n = (uintptr_t)node;
        memcpy(node + PJOIN_OFD_NODE_PARENT, &parent, 8);
        memcpy((unsigned char *)parent + (go_left ? PJOIN_OFD_NODE_LEFT : PJOIN_OFD_NODE_RIGHT), &n, 8);
        uintptr_t lm = 0;
        memcpy(&lm, tree + PJOIN_OFD_TREE_LEFTMOST, 8);
        uint64_t lm_key = 0;
        memcpy(&lm_key, (unsigned char *)lm + PJOIN_OFD_NODE_ID, 8);
        if (id < lm_key) {
            memcpy(tree + PJOIN_OFD_TREE_LEFTMOST, &n, 8);
        }
    }
    count++;
    memcpy(tree + PJOIN_OFD_TREE_COUNT, &count, 8);
    return 1;
}
static void test_pilot_join_ofd_memory(void) {
    static char text[1u << 17];
    const unsigned saved_mask = pslot_mask;
    unsigned char *saved_player = pslots[2].player;
    const unsigned saved_length = pslots[2].length;
    const char *saved_why = pjoin_resume_why;
    unsigned layout = 0, zone = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *g = &vpl_regions[i];
        if (g->base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> g->cls & 1u)) {
            if (g->pointer) {
                zone = layout;
            }
            layout += g->size;
        }
    }
    memset(test_pjoin_ofd_player, 0, sizeof(test_pjoin_ofd_player));
    memset(test_pjoin_ofd_nodes, 0, sizeof(test_pjoin_ofd_nodes));
    test_pjoin_ofd_pool_used = 0;
    test_pjoin_ofd_add_calls = 0;
    unsigned char *mem = test_pjoin_ofd_player + PJOIN_OFD_MEMORY;
    unsigned char *tree = mem + PJOIN_OFD_TREE;
    void *vt = test_pjoin_ofd_vtable;
    test_pjoin_ofd_vtable[PJOIN_OFD_MEMORY_ADD / 8] = (void *)test_pjoin_ofd_add;
    memcpy(mem, &vt, 8);
    uintptr_t self = (uintptr_t)tree;
    memcpy(tree, &self, 8);
    memcpy(tree + PJOIN_OFD_TREE_LEFTMOST, &self, 8);

    /* Populate 4-node balanced BST: root=0x200, left=0x100, right=0x300, right-left=0x250. */
    const double exp100 = 123.45, exp200 = 234.56, exp250 = 345.67, exp300 = 456.78;
    const uint64_t ids_in[4] = {0x200, 0x100, 0x300, 0x250};
    const double exps_in[4] = {exp200, exp100, exp300, exp250};
    for (unsigned i = 0; i < 4; i++) {
        assert(test_pjoin_ofd_add(mem, ids_in[i], 60.0) == 1);
        memcpy(test_pjoin_ofd_nodes[i].raw + PJOIN_OFD_NODE_EXPIRY, &exps_in[i], 8);
    }

    pslot_mask = 2;
    pslots[2].player = test_pjoin_ofd_player;
    pslots[2].length = layout;
    memset(pslots[2].store, 0x55, layout);
    memset(pslots[2].store + zone, 0, 8);
    const int n = pjoin_tables_state(text, sizeof(text), 40);
    assert(n > 0 && strstr(text, "|ofd2=") != NULL);

    /* Joiner: reset OFD_MEMORY to empty (as vps_make leaves a newly rebuilt guest player), parse and unpack. */
    memset(test_pjoin_ofd_nodes, 0, sizeof(test_pjoin_ofd_nodes));
    test_pjoin_ofd_pool_used = 0;
    test_pjoin_ofd_add_calls = 0;
    memset(tree, 0, 0x48);
    memcpy(tree, &self, 8);
    memcpy(tree + PJOIN_OFD_TREE_LEFTMOST, &self, 8);
    assert(pjoin_tables_parse(text) && pjoin_ofd_rx_count[2] == 4);
    assert(pjoin_ofd_rx[2][0].id == 0x100 && pjoin_ofd_rx[2][1].id == 0x200 &&
           pjoin_ofd_rx[2][2].id == 0x250 && pjoin_ofd_rx[2][3].id == 0x300);

    pjoin_ofd_unpack(2);
    assert(test_pjoin_ofd_add_calls == 4 && test_pjoin_ofd_last_duration == 60.0);
    uint64_t restored_count = 0;
    memcpy(&restored_count, tree + PJOIN_OFD_TREE_COUNT, 8);
    assert(restored_count == 4);
    /* Verify exact expiry timestamps (NOT 1060.0 placeholder from Add) were written back to every node. */
    const uint64_t want_ids[4] = {0x100, 0x200, 0x250, 0x300};
    const double want_exps[4] = {exp100, exp200, exp250, exp300};
    for (unsigned i = 0; i < 4; i++) {
        uint64_t got_id = 0;
        double got_exp = 0.0;
        memcpy(&got_id, test_pjoin_ofd_nodes[i].raw + PJOIN_OFD_NODE_ID, 8);
        memcpy(&got_exp, test_pjoin_ofd_nodes[i].raw + PJOIN_OFD_NODE_EXPIRY, 8);
        assert(got_id == want_ids[i] && got_exp == want_exps[i]);
    }

    /* Empty OFD_MEMORY omits |ofd2= cleanly. */
    memset(tree, 0, 0x48);
    memcpy(tree, &self, 8);
    memcpy(tree + PJOIN_OFD_TREE_LEFTMOST, &self, 8);
    assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && !strstr(text, "|ofd2="));
    assert(pjoin_tables_parse(text) && pjoin_ofd_rx_count[2] == 0);

    /* Malformed |ofd entries refuse with state_ofd. */
    static const char *const bad_ofd[] = {
            "v1/t1|ofd=0",
            "v1/t1|ofd1=00000000000000010000000000000000",
            "v1/t1|ofd9=00000000000000010000000000000000",
            "v1/t1|ofd2x=00000000000000010000000000000000",
            "v1/t1|ofd2=00",
            "v1/t1|ofd2=",
            "v1/t1|ofd2=00000000000000010000000000000000|ofd2=00000000000000020000000000000000",
    };
    for (unsigned i = 0; i < sizeof(bad_ofd) / sizeof(*bad_ofd); i++) {
        pjoin_resume_why = "-";
        assert(!pjoin_tables_parse(bad_ofd[i]) && !strcmp(pjoin_resume_why, "state_ofd"));
    }

    pslot_mask = saved_mask;
    pslots[2].player = saved_player;
    pslots[2].length = saved_length;
    pjoin_resume_why = saved_why;
    printf("pilot join: guest OFD_MEMORY RB-tree round-trips via |ofd<k>= and restores exact expiries without MD events PASS\n");
    /* Regression: decoding a joiner's store environment_zone must AddRef the resolved U::Zone
     * (and refuse state 3 so a dying zone is never resurrected); releasing the store drops the owned ref cleanly. */
    {
        static _Alignas(16) unsigned char live_zone[0x80];
        const uint64_t zid = 0x2220000777ull, zsaved = 0x77777ull;
        const pilot_find_fn saved_find = pdeath_find;
        void *saved_map = pdeath_map;
        unsigned char *saved_ship = test_pjoin_ship;
        const uint64_t saved_id = test_pjoin_ship_id;
        world_identity_entry *saved_ids = world_identities;
        const LONG64 saved_count = world_identity_count;
        const LONG saved_sealed = world_identity_sealed;
        world_identities = (world_identity_entry *)VirtualAlloc(
                NULL, WORLD_IDENTITY_CAPACITY * sizeof(*world_identities), MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE);
        assert(world_identities);
        world_identity_count = 0;
        world_identity_sealed = 0;
        assert(world_identity_record(zid, zsaved));
        memset(live_zone, 0, sizeof(live_zone));
        memcpy(live_zone + 8, &zid, 8);
        test_pjoin_ship = live_zone;
        test_pjoin_ship_id = zid;
        pdeath_find = test_pjoin_find;
        pdeath_map = live_zone;
        unsigned char buf[VPL_BLOCK_MAX];
        memset(buf, 0, layout);
        /* 1. Encode live_zone -> zsaved leaves refcount untouched. */
        {
            LONG refs = 0, st = 1;
            uint64_t p = (uint64_t)(uintptr_t)live_zone, out = 0;
            memcpy(live_zone + 0x40, &refs, 4);
            memcpy(live_zone + 0x44, &st, 4);
            memcpy(buf + zone, &p, 8);
            assert(pjoin_store_pointers(buf, layout, 1));
            memcpy(&out, buf + zone, 8);
            memcpy(&refs, live_zone + 0x40, 4);
            memcpy(&st, live_zone + 0x44, 4);
            assert(out == zsaved && refs == 0 && st == 1);
        }
        /* 2. Decode zsaved -> live_zone promotes state 1 -> 2 and increments refs 0 -> 1. */
        {
            LONG refs = 0, st = 0;
            uint64_t out = 0;
            assert(pjoin_store_pointers(buf, layout, 0));
            memcpy(&out, buf + zone, 8);
            memcpy(&refs, live_zone + 0x40, 4);
            memcpy(&st, live_zone + 0x44, 4);
            assert(out == (uint64_t)(uintptr_t)live_zone && refs == 1 && st == 2);
        }
        /* 3. Second decode on state=2 increments refs 1 -> 2; release brings it back 2 -> 1 and zeroes slot. */
        {
            LONG refs = 0, st = 0;
            uint64_t out = 0;
            memcpy(buf + zone, &zsaved, 8);
            assert(pjoin_store_pointers(buf, layout, 0));
            memcpy(&refs, live_zone + 0x40, 4);
            assert(refs == 2);
            pslot_store_release_pointers(buf, layout);
            memcpy(&out, buf + zone, 8);
            memcpy(&refs, live_zone + 0x40, 4);
            memcpy(&st, live_zone + 0x44, 4);
            assert(out == 0 && refs == 1 && st == 2);
        }
        /* 4. State 3 (already queued on ReleaseList): decode refuses and never resurrects. */
        {
            LONG refs = 0, st = 3;
            memcpy(live_zone + 0x40, &refs, 4);
            memcpy(live_zone + 0x44, &st, 4);
            memcpy(buf + zone, &zsaved, 8);
            assert(!pjoin_store_pointers(buf, layout, 0));
            memcpy(&refs, live_zone + 0x40, 4);
            memcpy(&st, live_zone + 0x44, 4);
            assert(refs == 0 && st == 3);
        }
        VirtualFree(world_identities, 0, MEM_RELEASE);
        world_identities = saved_ids;
        world_identity_count = saved_count;
        world_identity_sealed = saved_sealed;
        pdeath_find = saved_find;
        pdeath_map = saved_map;
        test_pjoin_ship = saved_ship;
        test_pjoin_ship_id = saved_id;
        printf("pilot join: store_pointers AddRefs live environment_zone and refuses state 3 PASS\n");
    }
}
