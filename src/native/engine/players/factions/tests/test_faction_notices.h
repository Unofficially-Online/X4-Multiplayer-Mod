/* Faction notices for every player (players/factions/faction_notices.h) on fake objects, slots 3 and 8: whose notice a post is
 * (slot k's ship -> P_k, slot k's company in factions mode -> P_k, anything else X4's), the scripts nobody owns first for
 * a post at once (in slot k's scope), X4's post on P_k, a due post without the forward, the latest question that said
 * yes, the records cleared by their post, the paid plot's question that never answers, player 1's ship inside another
 * scope, another thread. Native image: every question and post site, the pins, installed and taken back on a copy. */
static unsigned char tfn_players[PILOT_SLOTS + 1][0x40], tfn_ships[PILOT_SLOTS + 1][0x40],
        tfn_stations[2][0x40], tfn_npc[0x40], tfn_event[0x40];
static unsigned char tfn_player_faction[0x10], tfn_company8[0x10], tfn_npc_faction[0x10];
static void *volatile tfn_cell;
static int tfn_factions; /* slot 8's ship and station belong to its own company */
static void *volatile *tfn_cell_fn(void) {
    return &tfn_cell;
}
static void *tfn_npc_owner(void *object) {
    (void)object;
    return tfn_npc_faction;
}
static void *tfn_owner(void *object) {
    if (object == tfn_npc) {
        return tfn_npc_faction;
    }
    if (tfn_factions && (object == tfn_ships[8] || object == tfn_stations[1])) {
        return tfn_company8;
    }
    return tfn_player_faction;
}
typedef struct {
    unsigned what, slot;
    void *target, *event;
    unsigned char immediate;
} tfn_call; /* what: 1 forward, 2 post */
static tfn_call tfn_calls[16];
static unsigned tfn_n;
static void tfn_post(unsigned char *target, unsigned char *event, double time, unsigned char immediate) {
    (void)time;
    assert(tfn_n < 16);
    tfn_calls[tfn_n++] = (tfn_call){2, 0, target, event, immediate};
}
static void tfn_told(unsigned k, unsigned char *event, double time) {
    (void)time;
    assert(tfn_n < 16);
    tfn_calls[tfn_n++] = (tfn_call){1, k, NULL, event, 0};
}
static void tfn_expect_post(unsigned i, void *target, unsigned char immediate) {
    assert(i < tfn_n && tfn_calls[i].what == 2 && tfn_calls[i].target == target &&
           tfn_calls[i].event == tfn_event && tfn_calls[i].immediate == immediate);
}
static void test_faction_notices(void) {
    pslot_slot kept[PILOT_SLOTS + 1];
    memcpy(kept, pslots, sizeof(kept));
    pilot_slot kept_pilot[PILOT_SLOTS];
    memcpy(kept_pilot, pilot_slots, sizeof(kept_pilot));
    unsigned char *const first = pslot_p1;
    const unsigned scope_was = pstk_scope_slot, count_was = pilot_slot_count;
    const DWORD ui_was = ui_thread;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        memset(&pslots[k], 0, sizeof(pslots[k]));
    }
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        pilot_slots[k].object = NULL;
    }
    pslot_p1 = tfn_players[1];
    pslots[3].player = tfn_players[3];
    pslots[8].player = tfn_players[8];
    pilot_slot_count = 8;
    pilot_slots[0].object = tfn_ships[1];
    pilot_slots[2].object = tfn_ships[3];
    pslots[8].ship = tfn_ships[8];
    pilot_slots[7].object = tfn_ships[8];
    tfn_cell = tfn_player_faction;
    tfn_factions = 0;
    ui_thread = GetCurrentThreadId();
    pstk_scope_slot = 0;
    fnot_owner_test = tfn_owner;
    fnot_cell_test = tfn_cell_fn;
    fnot_post_test = tfn_post;
    fnot_told_test = tfn_told;
    fnot_asked = fnot_posted = fnot_moved = fnot_forwarded = fnot_unscoped = fnot_company_answers =
            fnot_crossed = fnot_away = 0;
    memset(fnot_records, 0, sizeof(fnot_records));
    unsigned char *const p1 = tfn_players[1], *const ev = tfn_event;
    /* coop: slot 3's ship killed something -> the scripts nobody owns in slot 3's scope, then X4's post on P_3 */
    tfn_n = 0;
    assert(fnot_q7(tfn_ships[3]) == tfn_player_faction);
    fnot_p5(p1, ev, 1.0, 1);
    assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 3 && tfn_calls[0].event == ev);
    tfn_expect_post(1, tfn_players[3], 1);
    assert(fnot_moved == 1 && fnot_forwarded == 1);
    /* a company station (nobody's ship) destroyed: X4's, on player 1 */
    tfn_n = 0;
    assert(fnot_q8(tfn_stations[0]) == tfn_player_faction);
    fnot_p6(p1, ev, 1.0, 1);
    assert(tfn_n == 1);
    tfn_expect_post(0, p1, 1);
    /* player 1's own ship: X4's */
    tfn_n = 0;
    (void)fnot_q7(tfn_ships[1]);
    fnot_p5(p1, ev, 1.0, 1);
    assert(tfn_n == 1 && fnot_moved == 1);
    tfn_expect_post(0, p1, 1);
    /* a trade: the party that said yes names the player (slot 8's ship, the other party an NPC's) */
    tfn_n = 0;
    assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_ships[8]) == tfn_player_faction);
    fnot_p3(p1, ev, 1.0, 1);
    assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8);
    tfn_expect_post(1, tfn_players[8], 1);
    /* the latest yes wins: a stale yes of the other party's question from before, then the first party (a station) */
    tfn_n = 0;
    (void)fnot_q5(tfn_ships[8]);
    (void)fnot_q4(tfn_stations[0]);
    fnot_p3(p1, ev, 1.0, 1);
    assert(tfn_n == 1);
    tfn_expect_post(0, p1, 1);
    /* a post clears its questions' records: the next one without a question is X4's */
    tfn_n = 0;
    (void)fnot_q5(tfn_ships[8]);
    fnot_p3(p1, ev, 1.0, 1);
    assert(tfn_n == 2);
    tfn_n = 0;
    fnot_p3(p1, ev, 1.0, 1);
    assert(tfn_n == 1);
    tfn_expect_post(0, p1, 1);
    /* another post's question does not count */
    tfn_n = 0;
    (void)fnot_q13(tfn_ships[3]);
    fnot_p3(p1, ev, 1.0, 1);
    assert(tfn_n == 1);
    tfn_expect_post(0, p1, 1);
    fnot_records[13].yes = 0;
    assert(!fnot_company_answers);
    /* factions mode: slot 8's own company. Its station's build: X4's player faction answered, the due post on P_8 */
    tfn_factions = 1;
    tfn_n = 0;
    assert(fnot_q2(tfn_stations[1]) == tfn_player_faction && fnot_company_answers == 1);
    fnot_p1(p1, ev, 2.0, 0);
    assert(tfn_n == 1);
    tfn_expect_post(0, tfn_players[8], 0);
    /* the bomb (a due post) of slot 8's company, through the call form of the question */
    tfn_n = 0;
    assert(fnot_q0(tfn_stations[1]) == 1 && fnot_q1(tfn_npc) == 0 && fnot_company_answers == 2);
    fnot_p0(p1, ev, 2.0, 0);
    assert(tfn_n == 1);
    tfn_expect_post(0, tfn_players[8], 0);
    /* slot 8's own ship killed something: its ship, at once: forward and post */
    tfn_n = 0;
    assert(fnot_q7(tfn_ships[8]) == tfn_player_faction);
    fnot_p5(p1, ev, 2.0, 1);
    assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8);
    tfn_expect_post(1, tfn_players[8], 1);
    /* split-company trade while slot 8 has no pilot_slots entry (e.g. walking/spacesuit; seated ship only):
     * slot 8's company freighter/station still resolves to company 8 and routes TradeCompletedEvent to P_8,
     * while slot 1's own faction object stays on P_1. */
    {
        unsigned char *const pilot8_was = pilot_slots[7].object;
        pilot_slots[7].object = NULL;
        tfn_n = 0;
        assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_stations[1]) == tfn_player_faction);
        fnot_p3(p1, ev, 2.0, 1);
        assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8);
        tfn_expect_post(1, tfn_players[8], 1);
        tfn_n = 0;
        assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_stations[0]) == tfn_player_faction);
        fnot_p3(p1, ev, 2.0, 1);
        assert(tfn_n == 1);
        tfn_expect_post(0, p1, 1);
        /* slot 8 seated: X4's queue tells those scripts a second later, so not now as well; one due now is told now, and
         * so is a later one while the deliveries are not ours: the queue would tell nobody */
        const int more_was = pvehk_events_more;
        pslots[8].seated = 1;
        pvehk_events_more = 0;
        tfn_n = 0;
        assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_stations[1]) == tfn_player_faction);
        fnot_p3(p1, ev, 2.0, 1);
        assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8);
        pvehk_events_more = 1;
        tfn_n = 0;
        assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_stations[1]) == tfn_player_faction);
        fnot_p3(p1, ev, 2.0, 1);
        assert(tfn_n == 1);
        tfn_expect_post(0, tfn_players[8], 1);
        tfn_n = 0;
        assert(fnot_q4(tfn_npc) == tfn_npc_faction && fnot_q5(tfn_stations[1]) == tfn_player_faction);
        fnot_p3(p1, ev, 0.0, 1);
        assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8);
        pvehk_events_more = more_was;
        pslots[8].seated = 0;
        pilot_slots[7].object = pilot8_was;
    }
    /* the paid plot's question never answers (a help hint of this client follows that post): X4's owner, no record */
    tfn_n = 0;
    assert(fnot_q11(tfn_stations[1]) == tfn_company8 && !fnot_records[11].yes);
    fnot_p9(p1, ev, 2.0, 1);
    assert(tfn_n == 1);
    tfn_expect_post(0, p1, 1);
    /* an attacked object of slot 8's company: P_8 is told, its scripts first; with the switch off, on another thread or
     * for the shared company's object (slot 3's own ship as well) X4's */
    {
        const LONG64 moved_was = fnot_moved, forwarded_was = fnot_forwarded;
        fnot_attacked_on = 0;
        assert(fnot_q19(tfn_stations[1]) == tfn_company8 && !fnot_records[19].yes);
        fnot_attacked_on = 1;
        ui_thread = GetCurrentThreadId() + 1;
        assert(!fnot_aside && fnot_q19(tfn_stations[1]) == tfn_company8 && !fnot_records[19].yes && fnot_aside == 1);
        ui_thread = GetCurrentThreadId();
        fnot_aside = 0;
        /* nobody plays slot 8: player 1 is not told of that company's object, on no thread */
        unsigned char *const player8 = pslots[8].player;
        pslots[8].player = NULL;
        assert(fnot_q19(tfn_stations[1]) == tfn_company8 && !fnot_records[19].yes && !fnot_aside);
        pslots[8].player = player8;
        tfn_n = 0;
        assert(fnot_q19(tfn_stations[1]) == tfn_player_faction);
        fnot_p17(p1, ev, 2.0, 1);
        assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 8 && fnot_attacked == 1);
        tfn_expect_post(1, tfn_players[8], 1);
        assert(fnot_moved == moved_was + 1 && fnot_forwarded == forwarded_was + 1);
        unsigned char *const shared[2] = {tfn_stations[0], tfn_ships[3]};
        for (unsigned i = 0; i < 2; i++) {
            tfn_n = 0;
            assert(fnot_q19(shared[i]) == tfn_player_faction);
            fnot_p17(p1, ev, 2.0, 1);
            assert(tfn_n == 1 && fnot_attacked == 1);
            tfn_expect_post(0, p1, 1);
        }
        assert(fnot_q19(tfn_npc) == tfn_npc_faction && !fnot_records[19].yes);
        fnot_attacked_on = 0;
        fnot_attacked = 0;
        fnot_moved = moved_was;
        fnot_forwarded = forwarded_was;
    }
    /* an NPC's object: X4's no */
    assert(fnot_q12(tfn_npc) == tfn_npc_faction && !fnot_records[12].yes);
    tfn_factions = 0;
    /* inside slot 3's scope (X4's universe player is P_3): a company notice there is slot 3's deed: forwarded, on P_3 */
    pstk_scope_slot = 3;
    tfn_n = 0;
    (void)fnot_q13(tfn_stations[0]);
    fnot_p11(tfn_players[3], ev, 3.0, 1);
    assert(tfn_n == 2 && tfn_calls[0].what == 1 && tfn_calls[0].slot == 3);
    tfn_expect_post(1, tfn_players[3], 1);
    /* player 1's ship inside slot 3's scope: X4's, no forward (crossed) */
    tfn_n = 0;
    (void)fnot_q7(tfn_ships[1]);
    fnot_p5(tfn_players[3], ev, 3.0, 1);
    assert(tfn_n == 1 && fnot_crossed == 1);
    tfn_expect_post(0, tfn_players[3], 1);
    pstk_scope_slot = 0;
    /* another thread: X4's (away) */
    ui_thread = GetCurrentThreadId() + 1;
    tfn_n = 0;
    (void)fnot_q7(tfn_ships[3]);
    fnot_p5(p1, ev, 4.0, 1);
    assert(tfn_n == 1 && fnot_away == 1);
    tfn_expect_post(0, p1, 1);
    ui_thread = GetCurrentThreadId();
    {
        char text[256];
        assert(fnot_status(text, sizeof(text)) > 0 && strstr(text, " notices=0/"));
        char want[64];
        snprintf(want, sizeof(want), "/%lld/%lld/", (long long)fnot_moved, (long long)fnot_forwarded);
        assert(strstr(text, want));
    }
    /* Regression for a live report (0xC0000005 in fnot_q4 -> fnot_company -> uitrade_owner+0xf):
     * a stale unseated pslots[2].ship with a zeroed vtable (left after ship loss/death) must never crash
     * in live mode, and must not misattribute an NPC trade party to slot 2. */
    {
        static void *tfn_npc_vt[UITRADE_OWNER_SLOT + 1];
        void *tfn_dead_ship[2] = {NULL, NULL};
        void *tfn_live_npc[2] = {tfn_npc_vt, NULL};
        void *(*saved_uitrade_owner)(void *) = uitrade_owner_fn;
        unsigned char *const s2_ship_was = pslots[2].ship;
        const int s2_seated_was = pslots[2].seated;
        const uint64_t s2_rt_was = pslots[2].runtime;
        tfn_npc_vt[UITRADE_OWNER_SLOT] = (void *)tfn_npc_owner;
        fnot_owner_test = NULL;
        uitrade_owner_fn = NULL;
        pslots[2].ship = (unsigned char *)tfn_dead_ship;
        pslots[2].seated = 0;
        pslots[2].runtime = 0;
        assert(fnot_q4(tfn_live_npc) == tfn_npc_faction);
        /* Even if seated=1 before pdeath_pass runs, guarded uitrade_owner still returns NULL safely. */
        pslots[2].seated = 1;
        assert(fnot_q4(tfn_live_npc) == tfn_npc_faction);
        pslots[2].ship = s2_ship_was;
        pslots[2].seated = s2_seated_was;
        pslots[2].runtime = s2_rt_was;
        uitrade_owner_fn = saved_uitrade_owner;
        fnot_owner_test = tfn_owner;
    }
    assert(fnot_moved == 10 && fnot_forwarded == 8 && !fnot_unscoped);
    fnot_owner_test = NULL;
    fnot_cell_test = NULL;
    fnot_post_test = NULL;
    fnot_told_test = NULL;
    fnot_asked = fnot_posted = fnot_moved = fnot_forwarded = fnot_unscoped = fnot_company_answers =
            fnot_crossed = fnot_away = 0;
    memset(fnot_records, 0, sizeof(fnot_records));
    memcpy(pslots, kept, sizeof(kept));
    memcpy(pilot_slots, kept_pilot, sizeof(kept_pilot));
    pslot_p1 = first;
    pstk_scope_slot = scope_was;
    pilot_slot_count = count_was;
    ui_thread = ui_was;
    printf("faction notices: slot 3's and slot 8's ships and slot 8's company (factions) make their notices theirs, the "
           "scripts nobody owns first for a post at once; company objects, player 1's ship, the paid plot, another thread: X4's; tests PASS\n");
}
/* The pinned image: every question (the inline owner call and its compare with g_PlayerFaction, or the call of 0xf08b0
 * and its test of al) and every post (a call of PostEvent) inside its pin; installed and taken back on a copy. */
static void test_faction_notices_native_image(const char *path) {
    unsigned char *const prior = image, *const base = pnat_base;
    const int on = pvehk_forward_on;
    image = test_pmath_map(path);
    pnat_base = image;
    fnot_pins_checked = 0;
    assert(fnot_pins());
    assert(!memcmp(X4P(FNOT_IS_PLAYERS), "\x48\x83\xec\x28\x48\x8b\x01\xff\x90\x20\x16\x00\x00\x48\x3b\x05",
                   16));
    {
        int32_t rel;
        memcpy(&rel, X4P(FNOT_IS_PLAYERS + 16u), 4);
        assert(X4REL(FNOT_IS_PLAYERS + 20u, rel) == 0x38f4bd0u &&
               !memcmp(X4P(FNOT_IS_PLAYERS + 20u), "\x0f\x94\xc0", 3));
    }
    for (unsigned i = 0; i < FNOT_QUESTIONS; i++) {
        const unsigned r = fnot_questions[i].rva;
        int32_t rel;
        if (fnot_questions[i].call) {
            memcpy(&rel, X4P(r) + 1, 4);
            assert(X4P(r)[0] == 0xe8 && X4REL(r + 5u, rel) == FNOT_IS_PLAYERS &&
                   !memcmp(X4P(r + 5u), "\x84\xc0", 2));
        } else {
            assert(!memcmp(X4P(r), fnot_inline_original, 6) && !memcmp(X4P(r + 6u), "\x48\x3b\x05", 3));
            memcpy(&rel, X4P(r + 9u), 4);
            assert(X4REL(r + 13u, rel) == 0x38f4bd0u);
        }
    }
    for (unsigned i = 0; i < FNOT_POSTS; i++) {
        const fnot_post_site *const s = &fnot_posts[i];
        int32_t rel;
        memcpy(&rel, X4P(s->rva) + 1, 4);
        assert(X4P(s->rva)[0] == 0xe8 && X4REL(s->rva + 5u, rel) == FNOT_POST_EVENT &&
               s->rva + 5u <= s->pin + s->pin_size);
        for (unsigned q = s->first; q < (unsigned)s->first + s->count; q++) {
            assert(fnot_questions[q].rva >= s->pin && fnot_questions[q].rva < s->rva);
        }
    }
    unsigned char before[FNOT_SITES][6];
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        memcpy(before[i], X4P(fnot_site_rva(i)), fnot_site_size(i));
    }
    pvehk_forward_on = 1;
    fnot_installed = 0;
    fnot_page = NULL;
    assert(fnot_state() == 0 && fnot_arm(1) && fnot_attacked_on && fnot_installed && fnot_state() == 1 && fnot_stubs_intact());
    /* another module's pin over a site reads X4's bytes while the sites are ours */
    for (unsigned i = 0; i < FNOT_POSTS; i++) {
        assert(hash_ok(X4P(fnot_posts[i].pin), fnot_posts[i].pin_size, fnot_posts[i].sha));
    }
    assert(fnot_overlaps(X4P(fnot_questions[0].rva), 1) && !fnot_overlaps(X4P(0x1000u), 16));
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        const unsigned r = fnot_site_rva(i);
        int32_t rel;
        memcpy(&rel, X4P(r) + 1, 4);
        assert(X4P(r)[0] == 0xe8 && X4P(r) + 5 + rel == fnot_page + FNOT_STUB * i &&
               (fnot_site_size(i) == 5u || X4P(r)[5] == 0x90));
        void *to = NULL;
        memcpy(&to, fnot_page + FNOT_STUB * i + 6, 8);
        assert(to == fnot_targets[i]);
    }
    fnot_restore();
    assert(!fnot_installed && fnot_state() == 0);
    for (unsigned i = 0; i < FNOT_SITES; i++) {
        assert(!memcmp(before[i], X4P(fnot_site_rva(i)), fnot_site_size(i)));
    }
    X4P(fnot_posts[3].pin + 0x10u)[0] ^= 1;
    fnot_pins_checked = 0;
    assert(!fnot_arm(0) && !strcmp(fnot_stage, "pins") && !fnot_installed); /* another build */
    X4P(fnot_posts[3].pin + 0x10u)[0] ^= 1;
    fnot_pins_checked = 0;
    VirtualFree(fnot_page, 0, MEM_RELEASE);
    fnot_page = NULL;
    fnot_stage = "off";
    pvehk_forward_on = on;
    pnat_base = base;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    printf("pinned native image faction notices verified (%u questions, %u posts, their pins; installed and back)\n",
           (unsigned)FNOT_QUESTIONS, (unsigned)FNOT_POSTS);
}
