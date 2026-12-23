/* players/slots/pilot_join.h, the joiner's side: the package's pilot_players text (live w1q, slot 2 built, slot 3 absent). */
static void test_pilot_join_players(void) {
    const char *w1q =
            "v1/m6|2:16467c-16467e,16469c-16469d,16469d-1646ae;16467c:8001273562e1e15e:127,16467d:800127c8e4f05e6e:127,16469c:0:0|3:none";
    assert(pjoin_parse_players(w1q) && pjoin_rx_mask == 2 && pjoin_rx_slots == 6);
    const pjoin_slot_rx *r = &pjoin_rx[2];
    assert(r->n == 3 && r->listed && r->ids[0] == 0x16467cull && r->ids[1] == 0x16467dull &&
           r->ids[2] == 0x16469cull);
    assert(r->created[0] == 0x8001273562e1e15eull && r->created[1] == 0x800127c8e4f05e6eull &&
           !r->created[2] && r->tick[0] == 0x127 && !r->tick[2]);
    assert(r->range[PJOIN_CONNECT][0] == 0x16469d && r->range[PJOIN_CONNECT][1] == 0x1646ae &&
           !pjoin_rx[3].listed);
    /* A generation in the ID's top bits: the slot part must still follow the ranges. */
    assert(pjoin_parse_players("v1/m2|2:10-11,20-21,0-0;20000010:0:0,20000020:0:0") &&
           pjoin_rx[2].ids[0] == 0x20000010ull);
    /* Refusals, each named. */
    static const struct {
        const char *text, *why;
    } bad[] = {{"v2/m6|2:none", "players_head"},
               {"v1/m7", "players_head"},
               {"v1/m4|2:none", "players_slot"},
               {"v1/m6|5:none", "players_slot"},
               {"v1/m6|2:10-11,20-21", "players_range"},
               {"v1/m6|2:10-11,20-21,0-0;10:0:0", "players_order"},
               {"v1/m6|2:10-11,20-21,0-0;10:0:0,21:0:0", "players_order"},
               {"v1/m6|2:10-11,20-21,0-0;10:0:0,20:0:0,30:0:0", "players_count"},
               {"v1/m6|2:10-11,20-21,0-0;10:0:0,zz", "players_ids"},
               {"v1/m6|2:0-0,0-0,0-0", "players_count"}};
    for (unsigned i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
        pjoin_resume_why = "-";
        if (pjoin_parse_players(bad[i].text) || strcmp(pjoin_resume_why, bad[i].why)) {
            printf("pilot join players: %s gave %s, not %s\n", bad[i].text, pjoin_resume_why, bad[i].why);
            assert(0);
        }
    }
    pjoin_parse_players("v1/m0");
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
    uirep_q_aliases[0] = (uirep_q_alias){2, 0x99, 3, 4, 1};
    uirep_q_applied[1] = 1;
    pdeath_slots[1].deaths = 2;
    pdeath_slots[1].respawns = 2;
    pdeath_held[0][5] = 1;
    pdeath_released = 1;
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
           uirep_q_aliases[0].seq == 1 && uirep_q_applied[1] == 1);
    assert(pdeath_slots[1].deaths == 2 && pdeath_slots[1].respawns == 2 && pdeath_held[0][5] == 1 &&
           pdeath_released == 1);
    assert(hit_stage_count[44 % HIT_RING] == 2 && hit_stage_ring[44 % HIT_RING][0].slot == 2 &&
           hit_stage_ring[44 % HIT_RING][1].slot == 3 && !hit_stage_count[39 % HIT_RING]);
    assert(hit_consumed_count == 2 && hit_consumed[0] == 0x1111 && hit_consumed[1] == 0x2222);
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
        pjoin_m5_rx.start[4].kind = PSTART_SUIT + 1;
        assert(!pjoin_m5_check() && !strcmp(pjoin_resume_why, "start_kind"));
        memset(pstart, 0, sizeof(pstart));
        pfoot_state = PFOOT_WALKING; /* slot 1 on foot at T: carried (7 Dec), the joiner starts it walking */
        assert(pjoin_tables_state(text, sizeof(text), 40) > 0 && pjoin_tables_parse(text) &&
               pjoin_m5_check() && pjoin_m5_foot_state() == PFOOT_WALKING);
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
    printf("pilot join: R5, the modules' state at T round-trips (UI sections and hit claims after T, order aliases, deaths, consumed keys), refusals named PASS\n");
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
    assert(pjoin_parse_players("v1/m2|2:10-13,20-21,21-21;"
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
    assert(pjoin_parse_players("v1/m2|2:12-13,20-20,20-20;"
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
    /* R-932E / R-FMJ9 regression: decoding a joiner's store environment_zone must AddRef the resolved U::Zone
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
