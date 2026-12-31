/* Mission offers discovered in lockstep (players/missions/offer_discovery.h): outside the gate's pass the routine answers what X4
 * would list without changing the player's offer memory (an empty entry, a place of class 0x5f without its flag, no space
 * of the offer holding the player: not listed; in the memory: listed; else listed when seen); inside the pass X4's own
 * routine runs for every offer the list exports ask about (an entry with +0x2e0 set is skipped) that is the slot's own or
 * nobody's, for slot 1 outside every scope and for each slot k inside its scope (here slots 3 and 8: X4's player is P_k
 * there, so each player's memory and event are its own), at the pass's phase only, never inside a scope, a presentation
 * or an a1 frame, and only on the pass's own thread. The case of 4 Dec: a client's menu listed an offer and so changed
 * its player's memory and raised the event there alone; now the listing changes nothing and the pass changes the same
 * memories on every client. */
#define TOFD_PLAYERS 3u /* P_1, P_3, P_8 */
static const unsigned tofd_slot_of[TOFD_PLAYERS] = {1, 3, 8};
static unsigned char tofd_player[TOFD_PLAYERS][OFD_MEMORY + 0x40] __attribute__((aligned(16)));
static uint64_t tofd_known[TOFD_PLAYERS][8];
static unsigned tofd_known_n[TOFD_PLAYERS]; /* each player's offer memory */
static LONG64 tofd_events[TOFD_PLAYERS];
static void *tofd_memory_vtable[OFD_MEMORY_HAS / 8 + 1];
static void *tofd_place_vtable[OFD_IS_CLASS / 8 + 1];
static unsigned char tofd_class_answer, tofd_ancestor_answer = 1, tofd_seen_answer = 1;
static LONG64 tofd_original_calls;
static unsigned tofd_owner_of_a1; /* the slot that owns offer 0xa1 (0 nobody) */
static unsigned tofd_scope; /* the slot whose scope the stand-in opened, 0 none */
static unsigned tofd_index(const unsigned char *player) {
    for (unsigned i = 0; i < TOFD_PLAYERS; i++) {
        if (player == tofd_player[i]) {
            return i;
        }
    }
    assert(!"a player of the test");
    return 0;
}
static unsigned tofd_index_of_slot(unsigned k) {
    for (unsigned i = 0; i < TOFD_PLAYERS; i++) {
        if (tofd_slot_of[i] == k) {
            return i;
        }
    }
    return TOFD_PLAYERS;
}
static unsigned char tofd_has(void *memory, uint64_t id) {
    const unsigned i = tofd_index((unsigned char *)memory - OFD_MEMORY);
    for (unsigned j = 0; j < tofd_known_n[i]; j++) {
        if (tofd_known[i][j] == id) {
            return 1;
        }
    }
    return 0;
}
static unsigned char tofd_is_class(void *component, unsigned klass) {
    (void)component;
    assert(klass == OFD_PLACE_CLASS);
    return tofd_class_answer;
}
static unsigned char tofd_ancestor(void *entry) {
    (void)entry;
    return tofd_ancestor_answer;
}
static unsigned char tofd_seen(void *entry) {
    (void)entry;
    return tofd_seen_answer;
}
static unsigned tofd_owner(uint64_t id) {
    return id == 0xa1u ? tofd_owner_of_a1 : 0u;
}
/* the universe's player: X4's player of now (pslot_enter swaps it; the stand-in below does the same) */
static unsigned char **tofd_universe_player;
static int tofd_scope_open(unsigned k, int enter) {
    const unsigned i = tofd_index_of_slot(k);
    if (enter) {
        assert(!tofd_scope && i < TOFD_PLAYERS);
        tofd_scope = k;
        *tofd_universe_player = tofd_player[i];
        pstk_scope_slot = k;
    } else {
        assert(tofd_scope == k);
        tofd_scope = 0;
        *tofd_universe_player = tofd_player[0];
        pstk_scope_slot = 0;
    }
    return 1;
}
/* X4's routine as the trace reads it, on X4's player of now: its checks, then the memory's add and the event when the
 * offer is new and seen. */
static unsigned char tofd_original(void *entry) {
    uint64_t valid = 0, id = 0;
    ++tofd_original_calls;
    memcpy(&valid, (unsigned char *)entry + OFD_ENTRY_VALID, 8);
    memcpy(&id, entry, 8);
    if (!valid || !tofd_ancestor_answer) {
        return 0;
    }
    unsigned char *const player = ofd_player();
    const unsigned i = tofd_index(player);
    if (tofd_has(player + OFD_MEMORY, id)) {
        return 1;
    }
    if (!tofd_seen_answer) {
        return 0;
    }
    assert(tofd_known_n[i] < 8);
    tofd_known[i][tofd_known_n[i]++] = id;
    ++tofd_events[i];
    return 1;
}
/* Sectors shared out: the offers this PC tells all of, and X4's own add into a player's memory. */
static uint64_t tofd_told[8];
static unsigned tofd_told_n, tofd_told_k;
static void tofd_tell(unsigned k, const uint64_t *ids, unsigned n) {
    for (unsigned i = 0; i < n; i++) {
        assert(tofd_told_n < 8);
        tofd_told[tofd_told_n++] = ids[i];
        tofd_told_k = k;
    }
}
static unsigned char tofd_add(void *player, const void *offer, unsigned char says) {
    const unsigned i = tofd_index(player);
    uint64_t id = 0;
    memcpy(&id, offer, 8);
    assert(says == 1);
    if (tofd_has((unsigned char *)player + OFD_MEMORY, id)) {
        return 0;
    }
    assert(tofd_known_n[i] < 8);
    tofd_known[i][tofd_known_n[i]++] = id;
    ++tofd_events[i];
    return 1;
}
static void tofd_forget(void) {
    memset(tofd_known_n, 0, sizeof(tofd_known_n));
    memset(tofd_events, 0, sizeof(tofd_events));
}
static void test_offer_discovery(void) {
    static _Alignas(16) unsigned char manager[0x400], list[UIMIS_OFFER_SIZE * 3], place[0x400],
            universe[0x400];
    unsigned char *const base = pnat_base;
    uint64_t kept_manager = 0, kept_universe = 0, v;
    void *m = manager, *u = universe;
    memset(manager, 0, sizeof(manager));
    memset(list, 0, sizeof(list));
    memset(place, 0, sizeof(place));
    memset(universe, 0, sizeof(universe));
    memset(tofd_player, 0, sizeof(tofd_player));
    tofd_forget();
    tofd_original_calls = 0;
    tofd_scope = 0;
    pnat_base = image;
    memcpy(&kept_manager, X4P(UIMIS_MISSION_MANAGER), 8);
    memcpy(X4P(UIMIS_MISSION_MANAGER), &m, 8);
    memcpy(&kept_universe, X4P(OFD_UNIVERSE), 8);
    memcpy(X4P(OFD_UNIVERSE), &u, 8);
    tofd_universe_player = (unsigned char **)(universe + OFD_PLAYER);
    *tofd_universe_player = tofd_player[0];
    tofd_memory_vtable[OFD_MEMORY_HAS / 8] = (void *)tofd_has;
    for (unsigned i = 0; i < TOFD_PLAYERS; i++) {
        void *vt = tofd_memory_vtable;
        memcpy(tofd_player[i] + OFD_MEMORY, &vt, 8);
    }
    {
        void *vt = tofd_place_vtable;
        tofd_place_vtable[OFD_IS_CLASS / 8] = (void *)tofd_is_class;
        memcpy(place, &vt, 8);
    }
    /* three offers: 0xa1 (listed), 0xa2 (its +0x2e0 set: the exports do not ask), 0xa3 (an empty entry) */
    for (unsigned i = 0; i < 3; i++) {
        v = 0xa1u + i;
        memcpy(list + i * UIMIS_OFFER_SIZE, &v, 8);
        v = i == 2 ? 0 : 1;
        memcpy(list + i * UIMIS_OFFER_SIZE + OFD_ENTRY_VALID, &v, 8);
    }
    list[UIMIS_OFFER_SIZE + OFD_FLAG] = 1;
    {
        uintptr_t range[2] = {(uintptr_t)list, (uintptr_t)list + sizeof(list)};
        memcpy(manager + UIMIS_OFFERS, range, 16);
    }
    unsigned char *const a1 = list, *const a3 = list + 2 * UIMIS_OFFER_SIZE;
    ofd_original_test = tofd_original;
    ofd_ancestor_test = tofd_ancestor;
    ofd_seen_test = tofd_seen;
    ofd_owner_test = tofd_owner;
    ofd_scope_test = tofd_scope_open;
    ofd_frame_test = 1;
    const int armed_was = mpp_armed, installed_was = ofd_installed;
    mpp_armed = 1;
    ofd_installed = 1;
    unsigned char patched_was[5], map_patched_was[OFD_MAP_PATCH];
    memcpy(patched_was, ofd_patched, 5);
    memcpy(map_patched_was, ofd_map_patched, OFD_MAP_PATCH);
    memcpy(ofd_patched, X4P(OFD_FN), 5); /* the entry is "ours" */
    memcpy(ofd_map_patched, X4P(OFD_MAP_SITE), OFD_MAP_PATCH);
    ofd_asked = ofd_own = ofd_passes = ofd_listed_count = ofd_refused = 0;
    ofd_depth = 0;
    unsigned char *players_was[PILOT_SLOTS + 1];
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        players_was[k] = pslots[k].player;
        pslots[k].player = NULL;
    }
    const uint32_t saved_slot = stats.slot;
    const unsigned saved_pres_slot = pres_slot;
    const LONG saved_probe = InterlockedCompareExchange(&rid_probe_frame, 0, 0);
    stats.slot = 0;
    pres_slot = 0;
    InterlockedExchange(&rid_probe_frame, 0);
    pstk_scope_slot = 0;
    mpp_active_open = 0;
    pres_open = 0;
    mpp_a1_open = 0;
    /* a client's menu lists the offers: what X4 would list, and nothing changes (4 Dec: the memory and the event changed) */
    assert(ofd_entry(a1) == 1 && !tofd_original_calls && !tofd_known_n[0] && !tofd_events[0] &&
           ofd_asked == 1); /* new and seen */
    tofd_seen_answer = 0;
    assert(ofd_entry(a1) == 0); /* new, not seen */
    tofd_known[0][tofd_known_n[0]++] = 0xa1;
    assert(ofd_entry(a1) == 1);
    tofd_known_n[0] = 0; /* in the memory */
    tofd_seen_answer = 1;
    assert(ofd_entry(a3) == 0); /* an empty entry */
    tofd_ancestor_answer = 0;
    assert(ofd_entry(a1) == 0);
    tofd_ancestor_answer = 1; /* not in its spaces */
    {
        void *pl = place;
        memcpy(a1 + OFD_ENTRY_PLACE, &pl, 8);
        tofd_class_answer = 1;
        assert(ofd_entry(a1) == 0); /* a place of class 0x5f without its flag */
        place[OFD_FLAG] = 1;
        assert(ofd_entry(a1) == 1);
        place[OFD_FLAG] = 0;
        tofd_class_answer = 0;
        assert(ofd_entry(a1) == 1); /* another class: the flag is not asked */
        memset(a1 + OFD_ENTRY_PLACE, 0, 8);
    }
    assert(!tofd_original_calls && !tofd_known_n[0] && ofd_asked == 8);
    /* the pass, at its phase only, slot 1 alone: X4's routine for 0xa1 and 0xa3, not 0xa2 (+0x2e0); the memory takes 0xa1 once */
    ofd_pass(OFD_PHASE + 1);
    assert(!tofd_original_calls && !ofd_passes);
    ofd_pass(OFD_PHASE);
    assert(tofd_original_calls == 2 && tofd_known_n[0] == 1 && tofd_known[0][0] == 0xa1 &&
           tofd_events[0] == 1 && ofd_passes == 1 && ofd_own == 2 && ofd_listed_count == 1 && !ofd_depth);
    ofd_pass(OFD_PERIOD + OFD_PHASE);
    assert(tofd_original_calls == 4 && tofd_events[0] == 1 &&
           ofd_listed_count == 2); /* known: no second event */
    /* the menu's answer now comes from the memory, seen or not */
    tofd_seen_answer = 0;
    assert(ofd_entry(a1) == 1 && tofd_original_calls == 4);
    tofd_seen_answer = 1;
    /* slots 3 and 8 seated: each discovers in its own scope, into its own memory, with its own event */
    tofd_forget();
    pslots[3].player = tofd_player[1];
    pslots[8].player = tofd_player[2];
    tofd_original_calls = 0;
    ofd_pass(2 * OFD_PERIOD + OFD_PHASE);
    assert(tofd_original_calls == 6 && ofd_passes == 5 && !tofd_scope &&
           *tofd_universe_player == tofd_player[0] && !pstk_scope_slot);
    for (unsigned i = 0; i < TOFD_PLAYERS; i++) {
        assert(tofd_known_n[i] == 1 && tofd_known[i][0] == 0xa1 && tofd_events[i] == 1);
    }
    /* 0xa1 is slot 3's: slot 3 discovers it, slots 1 and 8 do not (their clients' lists do not show it); 0xa3 for all */
    tofd_forget();
    tofd_owner_of_a1 = 3;
    tofd_original_calls = 0;
    ofd_pass(3 * OFD_PERIOD + OFD_PHASE);
    assert(tofd_original_calls == 4 && tofd_events[1] == 1 && tofd_known[1][0] == 0xa1 && !tofd_known_n[0] &&
           !tofd_known_n[2]);
    /* Local presentation on client 3 reads P_3's offer memory (not P_1's) and hides foreign offers on both map and menu;
     * client 1 hides slot 3's offer; canonical probe frames stay unfiltered across clients. */
    tofd_seen_answer = 0;
    pres_slot = 3;
    InterlockedExchange(&pres_open, 1);
    assert(ofd_entry(a1) == 1); /* remembered in P_3 even when not seen right now */
    tofd_owner_of_a1 = 1;
    tofd_known[0][tofd_known_n[0]++] = 0xa1;
    assert(ofd_entry(a1) == 0); /* slot 1's offer hidden from client 3 even though P_1 remembers it */
    InterlockedExchange(&pres_open, 0);
    pres_slot = 0;
    stats.slot = 1;
    assert(ofd_entry(a1) == 1); /* client 1 sees its own remembered offer */
    tofd_owner_of_a1 = 3;
    tofd_seen_answer = 1;
    assert(ofd_entry(a1) == 0); /* client 1 hides slot 3's offer even within seen radius */
    InterlockedExchange(&rid_probe_frame, 1);
    assert(ofd_entry(a1) == 1); /* canonical probe frame sees all offers identically */
    InterlockedExchange(&rid_probe_frame, 0);
    /* Accepted-mission HoloMap filter (ofd_map_mission, issue #36): hides foreign accepted missions during
     * local presentation (both host and guest) while leaving own, unowned, sim-scoped, and probe frames untouched. */
    assert(ofd_map_mission(NULL) == NULL);
    stats.slot = 1;
    tofd_owner_of_a1 = 3;
    assert(ofd_map_mission(a1) == NULL); /* host hides slot 3's accepted mission */
    tofd_owner_of_a1 = 1;
    assert(ofd_map_mission(a1) == a1); /* host sees own accepted mission */
    tofd_owner_of_a1 = 0;
    assert(ofd_map_mission(a1) == a1); /* host sees unowned accepted mission */
    pres_slot = 3;
    InterlockedExchange(&pres_open, 1);
    tofd_owner_of_a1 = 1;
    assert(ofd_map_mission(a1) == NULL); /* guest 3 hides slot 1's accepted mission */
    tofd_owner_of_a1 = 3;
    assert(ofd_map_mission(a1) == a1); /* guest 3 sees own accepted mission */
    tofd_owner_of_a1 = 1;
    pstk_scope_slot = 3;
    assert(ofd_map_mission(a1) == a1); /* simulation scope stays unfiltered */
    pstk_scope_slot = 0;
    InterlockedExchange(&rid_probe_frame, 1);
    assert(ofd_map_mission(a1) == a1); /* canonical probe frame stays unfiltered */
    InterlockedExchange(&rid_probe_frame, 0);
    InterlockedExchange(&pres_open, 0);
    pres_slot = 0;
    stats.slot = 0;
    tofd_forget();
    tofd_owner_of_a1 = 8;
    tofd_original_calls = 0;
    ofd_pass(4 * OFD_PERIOD + OFD_PHASE);
    assert(tofd_original_calls == 4 && tofd_events[2] == 1 && !tofd_known_n[0] && !tofd_known_n[1]);
    tofd_owner_of_a1 = 0;
    pslots[3].player = pslots[8].player = NULL;
    tofd_forget();
    tofd_original_calls = 0;
    /* sectors shared out: the PC that looks for slot 3's player tells of what is new and changes nothing ... */
    pslots[3].player = tofd_player[1];
    ofd_add_test = tofd_add;
    ofd_tell_test = tofd_tell;
    ofd_teller_test = 1;
    tofd_owner_of_a1 = 3;
    ofd_pass(4 * OFD_PERIOD + OFD_PHASE);
    assert(tofd_told_n == 1 && tofd_told[0] == 0xa1 && tofd_told_k == 3 && !tofd_known_n[1] &&
           !tofd_events[1]);
    /* ... another PC does not look, though the player would have come near the offer there ... */
    tofd_original_calls = tofd_told_n = 0;
    ofd_teller_test = 2;
    ofd_pass(4 * OFD_PERIOD + OFD_PHASE);
    assert(!tofd_original_calls && !tofd_told_n && !tofd_known_n[1] && !tofd_events[1]);
    /* ... every PC finds it in the step of the word, in the slot's scope, and once ... */
    assert(ofd_find_out(3, 0xa1) == 1 && tofd_known[1][0] == 0xa1 && tofd_events[1] == 1 &&
           !tofd_events[0]);
    assert(ofd_find_out(3, 0xa1) == 0 && tofd_events[1] == 1 && !tofd_scope);
    assert(ofd_find_out(2, 0xa1) == -1 && ofd_find_out(0, 0xa1) == -1 && ofd_find_out(9, 0xa1) == -1);
    /* ... and the PC that looks lets X4 renew what is known, and tells nothing of it. */
    ofd_teller_test = 1;
    tofd_original_calls = 0;
    ofd_pass(4 * OFD_PERIOD + OFD_PHASE);
    assert(tofd_original_calls >= 1 && !tofd_told_n && tofd_events[1] == 1);
    ofd_teller_test = -1;
    ofd_add_test = NULL;
    ofd_tell_test = NULL;
    tofd_owner_of_a1 = 0;
    pslots[3].player = NULL;
    tofd_forget();
    tofd_original_calls = 0;
    /* not inside a scope, a presentation or an a1 frame, not off the frame thread, not unarmed or uninstalled */
    const LONG64 passes = ofd_passes;
    pstk_scope_slot = 2;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    pstk_scope_slot = 0;
    pres_open = 1;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    pres_open = 0;
    mpp_a1_open = 1;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    mpp_a1_open = 0;
    mpp_active_open = 2;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    mpp_active_open = 0;
    ofd_frame_test = 0;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    ofd_frame_test = 1;
    mpp_armed = 0;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    mpp_armed = 1;
    ofd_installed = 0;
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    ofd_installed = 1;
    assert(!tofd_original_calls && ofd_passes == passes);
    /* the entry rewritten by somebody else: no pass, "lost" */
    ofd_patched[0] ^= 1;
    assert(!ofd_intact());
    ofd_pass(5 * OFD_PERIOD + OFD_PHASE);
    assert(!tofd_original_calls && ofd_passes == passes && !strcmp(ofd_why, "lost"));
    ofd_patched[0] ^= 1;
    assert(ofd_intact());
    /* a call from another thread while the pass runs: the menu's answer, not X4's routine */
    ofd_depth = 1;
    ofd_thread = GetCurrentThreadId() + 1;
    assert(ofd_entry(a1) == 1 && !tofd_original_calls && !tofd_known_n[0]);
    ofd_thread = GetCurrentThreadId();
    assert(ofd_entry(a1) == 1 && tofd_original_calls == 1 && tofd_events[0] == 1);
    ofd_depth = 0;
    {
        char text[160];
        assert(ofd_status(text, sizeof(text)) > 0 && strstr(text, " discovery=1/"));
    }
    /* the synthetic image: no pins, nothing installed, the status says so */
    ofd_installed = 0;
    ofd_why = "off";
    assert(!ofd_install() && !strcmp(ofd_why, "pins") && ofd_intact());
    memcpy(ofd_patched, patched_was, 5);
    memcpy(ofd_map_patched, map_patched_was, OFD_MAP_PATCH);
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslots[k].player = players_was[k];
    }
    ofd_original_test = ofd_ancestor_test = ofd_seen_test = NULL;
    ofd_owner_test = NULL;
    ofd_scope_test = NULL;
    ofd_frame_test = -1;
    ofd_asked = ofd_own = ofd_passes = ofd_listed_count = ofd_refused = 0;
    ofd_why = "off";
    mpp_armed = armed_was;
    ofd_installed = installed_was;
    stats.slot = saved_slot;
    pres_slot = saved_pres_slot;
    InterlockedExchange(&rid_probe_frame, saved_probe);
    memcpy(X4P(OFD_UNIVERSE), &kept_universe, 8);
    memcpy(X4P(UIMIS_MISSION_MANAGER), &kept_manager, 8);
    pnat_base = base;
    printf("offer discovery: a menu's listing changes nothing; the pass runs X4's routine for slot 1 and, in their scopes, "
           "slots 3 and 8 (each its own memory and event, its own offers and nobody's) PASS\n");
}
/* The real image: the routine, its two predicates and the add are pinned; installed, the entry runs our rule (an empty
 * entry: not listed, no X4 code) and, inside the pass, X4's routine through the trampoline (an empty entry: X4 answers 0
 * at once); then restored. */
static void test_offer_discovery_native_image(const char *path) {
    unsigned char *const prior = image;
    image = test_pmath_map(path);
    assert(ofd_pins());
    X4P(OFD_FN)[0] ^= 1;
    assert(!ofd_pins());
    X4P(OFD_FN)[0] ^= 1;
    X4P(OFD_ADD + 0x10)[0] ^= 1;
    assert(!ofd_pins());
    X4P(OFD_ADD + 0x10)[0] ^= 1;
    X4P(OFD_MAP_LOOP + 0x10)[0] ^= 1;
    assert(!ofd_pins());
    X4P(OFD_MAP_LOOP + 0x10)[0] ^= 1;
    ofd_why = "off";
    assert(ofd_install() && ofd_installed && ofd_intact() && X4P(OFD_FN)[0] == 0xe9 &&
           X4P(OFD_MAP_SITE)[0] == 0xe8 && X4P(OFD_MAP_SITE)[5] == 0x66 && X4P(OFD_MAP_SITE)[6] == 0x90);
    {
        static _Alignas(16) unsigned char entry[UIMIS_OFFER_SIZE];
        memset(entry, 0, sizeof(entry));
        ofd_asked = ofd_own = 0;
        assert(((ofd_fn)(void *)X4P(OFD_FN))(entry) == 0 && ofd_asked == 1 && !ofd_own); /* stub, our rule */
        ofd_thread = GetCurrentThreadId();
        ofd_depth = 1;
        assert(((ofd_fn)(void *)X4P(OFD_FN))(entry) == 0 && ofd_own == 1); /* trampoline, X4's routine */
        ofd_depth = 0;
    }
    X4P(OFD_FN + 1)[0] ^= 1;
    assert(!ofd_intact());
    X4P(OFD_FN + 1)[0] ^= 1;
    X4P(OFD_MAP_SITE + 1)[0] ^= 1;
    assert(!ofd_intact());
    X4P(OFD_MAP_SITE + 1)[0] ^= 1;
    ofd_restore();
    assert(!ofd_installed && !memcmp(X4P(OFD_FN), ofd_head, OFD_HEAD) &&
           !memcmp(X4P(OFD_MAP_SITE), ofd_map_head, OFD_MAP_PATCH) && ofd_pins());
    ofd_asked = ofd_own = 0;
    ofd_why = "off";
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image offer discovery verified (the routine, its predicates and the add; hooked, both paths run, restored)\n");
}
