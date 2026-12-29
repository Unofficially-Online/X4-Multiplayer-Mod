/* The item keys (players/input/pilot_stock/c_kept_item_keys.h) on a stand-in for X4's handler: flares counted alike
 * where the ship is near the PC's player and where it is far, the deploy keys' pick of two items at one price, the
 * verdicts; the comm key and the last item again (presentation/ui/menus/ui_compslot/c_kept_comm.h, c_kept_repeat.h) and
 * the map's own keys. */
typedef struct {
    unsigned char *node[4]; /* a stock of up to four items, by the macros' addresses */
    uint64_t space[4][8];
    uint64_t object[0x700 / 8]; /* the ship */
    unsigned char *leaving[3]; /* the release list: first, end, room */
    uint64_t entries[2][3];
    int near_player; /* X4 plays the ship out in full here */
} test_pkey_ship;
static test_pkey_ship test_pkey_ships[2];
static unsigned char *test_pkey_ship_data(test_pkey_ship *ship) {
    return (unsigned char *)ship->object;
}
static uint64_t test_pkey_macros[4][16], test_pkey_data[4][0x200], test_pkey_wares[4][32],
        test_pkey_flare[0x100];
static unsigned test_pkey_kinds[4];
static double test_pkey_now;
static test_pkey_ship *test_pkey_flown;
static int test_pkey_picked;
static unsigned test_pkey_on_foot;
static uint64_t test_pkey_word_now = 5, test_pkey_word_seen;
static uint64_t *test_pkey_word(void) {
    return &test_pkey_word_now;
}
static int test_pkey_time(double *now) {
    *now = test_pkey_now;
    return 1;
}
static void **test_pkey_occupied(void *unused, void **out) {
    (void)unused;
    *out = test_pkey_flown ? test_pkey_flown->object : NULL;
    return out;
}
static unsigned char *test_pkey_flare_macro(void) {
    return (unsigned char *)test_pkey_macros[0];
}
static unsigned char *test_pkey_flare_data(void *macro) {
    assert(macro == test_pkey_macros[0]);
    return (unsigned char *)test_pkey_flare;
}
static unsigned test_pkey_index(const void *macro) {
    for (unsigned i = 0; i < 4; i++) {
        if (macro == test_pkey_macros[i]) {
            return i;
        }
    }
    assert(!"a macro of the test");
    return 0;
}
static unsigned char *test_pkey_macro_data(void *macro) {
    return (unsigned char *)test_pkey_data[test_pkey_index(macro)];
}
static unsigned test_pkey_kind(unsigned char *macro) {
    return test_pkey_kinds[test_pkey_index(macro)];
}
/* A right-leaning tree as X4's: header at +0x510, its first node at +0x530. */
static void test_pkey_stock(test_pkey_ship *s, const uint32_t count[4]) {
    unsigned char *const ship = (unsigned char *)s->object, *const header = ship + 0x510;
    unsigned char *parent = header;
    memset(s->object, 0, sizeof(s->object));
    memset(s->space, 0, sizeof(s->space));
    memcpy(ship + 0x530, &header, 8);
    for (unsigned i = 0; i < 4; i++) {
        unsigned char *n = (unsigned char *)s->space[i], *macro = (unsigned char *)test_pkey_macros[i];
        s->node[i] = n;
        memcpy(n, &parent, 8);
        memcpy(n + 0x20, &macro, 8);
        memcpy(n + 0x28, &count[i], 4);
        memcpy(parent + (i ? 0x10 : 8), &n, 8);
        if (!i) {
            memcpy(ship + 0x530, &n, 8);
        }
        parent = n;
    }
    const double ready = -1.0;
    memcpy(ship + PKEY_FLARES_READY, &ready, 8);
}
static uint32_t test_pkey_count(const test_pkey_ship *s, unsigned i) {
    return pkey_node_count((const pnat_node *)(const void *)s->node[i]);
}
static void test_pkey_take(test_pkey_ship *s, unsigned i) {
    const uint32_t left = test_pkey_count(s, i) - 1;
    memcpy(s->node[i] + 0x28, &left, 4);
}
/* X4's rules as read: flares refused while this macro is in the release list, one off the stock, an entry only where
 * the ship is near; a deploy key takes the dearest of its kind, the first by address of two at one price. */
static void test_pkey_x4(int id) {
    test_pkey_ship *s = test_pkey_flown;
    if (!s) {
        ++test_pkey_on_foot;
        return;
    }
    unsigned char *const ship = (unsigned char *)s->object;
    if (id == PKEY_FLARES) {
        unsigned char *macro = test_pkey_flare_macro(), **list = NULL, *at = NULL;
        if (pkey_leaving(ship, macro, &at) >= 0 || !test_pkey_count(s, 0)) {
            return;
        }
        test_pkey_take(s, 0);
        if (s->near_player) {
            memcpy(&list, ship + PKEY_RELEASES, 8);
            if (!list) {
                s->leaving[0] = s->leaving[1] = (unsigned char *)s->entries;
                list = s->leaving;
                memcpy(ship + PKEY_RELEASES, &list, 8);
            }
            memcpy(list[1], &macro, 8);
            list[1] += 0x18;
        }
        return;
    }
    int64_t top = -1;
    test_pkey_word_seen = test_pkey_word_now++; /* a draw */
    test_pkey_picked = -1;
    for (unsigned i = 0; i < 4; i++) {
        const int64_t price =
                pkey_price((const pnat_node *)(const void *)s->node[i], pkey_kinds[id - PKEY_DEPLOY_FIRST]);
        if (price > top) {
            top = price;
            test_pkey_picked = (int)i;
        }
    }
    if (test_pkey_picked >= 0) {
        test_pkey_take(s, (unsigned)test_pkey_picked);
    }
}
static void test_pkey_played_out(test_pkey_ship *s) {
    unsigned char *none = NULL;
    memcpy(test_pkey_ship_data(s) + PKEY_RELEASES, &none, 8);
}
static void test_pkey_macro(unsigned i, const char *name, unsigned kind, int64_t price) {
    unsigned char *macro = (unsigned char *)test_pkey_macros[i], *ware = (unsigned char *)test_pkey_wares[i];
    const uint64_t length = strlen(name), room = length > 15 ? 31 : 15;
    memset(macro, 0, sizeof(test_pkey_macros[i]));
    if (length > 15) {
        memcpy(macro + 0x20, &name, 8);
    } else {
        memcpy(macro + 0x20, name, length);
    }
    memcpy(macro + 0x30, &length, 8);
    memcpy(macro + 0x38, &room, 8);
    test_pkey_kinds[i] = kind;
    memcpy(ware + PKEY_WARE_PRICE, &price, 8);
    memcpy((unsigned char *)test_pkey_data[i] + PKEY_WARE, &ware, 8);
}
static uint64_t test_pkey_person[0x100];
static unsigned char test_pkey_may_answer;
static unsigned char test_pkey_may(void *action, void *target) {
    (void)action;
    return target ? test_pkey_may_answer : 0;
}
static void *test_pkey_partner(void **out, void *target) {
    (void)target;
    *out = test_pkey_may_answer == 2 ? NULL : test_pkey_person;
    return out;
}
/* The keys for the last item again, on a stand-in for the player: each names its own word's item to the launch; an item
 * that is not aboard, or none yet, runs X4's handler without an item. */
static unsigned test_pkey_sent_hook;
static uint64_t test_pkey_sent_ship;
static char test_pkey_sent_name[64];
static uint64_t test_pkey_launch(unsigned hook, uint64_t *args) {
    test_pkey_sent_hook = hook;
    test_pkey_sent_ship = args[0];
    snprintf(test_pkey_sent_name, sizeof(test_pkey_sent_name), "%s", (const char *)(uintptr_t)args[1]);
    return 1;
}
static void test_pkey_repeat_second(const unsigned char *x4, uint64_t ship_id, uint64_t *word,
                                    uint64_t *second) {
    /* Local presentation keeps the universe pointer on A. B has its own last beacon and ship. */
    unsigned char *const player_was = pslots[2].player, *const ship_was = pslots[2].ship;
    const LONG64 sent_was = uics_repeat_sent, none_was = uics_repeat_none;
    pstk_capture_slot = 2;
    pslots[2].player = (unsigned char *)second;
    pslots[2].ship = test_pkey_ship_data(test_pkey_flown);
    uint64_t *const own = &second[UICS_REPEAT_WORDS / 8];
    const uint64_t tower = word[2];
    assert(!own[2] && uics_repeat_key(x4, PSTK_REPEAT_FIRST + 2) && !test_pkey_sent_hook);
    assert(word[2] == tower && !own[2]); /* no fallback to A's tower, no overwrite of A */
    const uint64_t aid = word[1];
    test_pkey_macro(1, "nav_beacon", 8, 14770);
    own[1] = tower;
    assert(uics_repeat_key(x4, PSTK_REPEAT_FIRST + 1) && test_pkey_sent_hook == UIREP_H_LAUNCH_NAVBEACON);
    assert(test_pkey_sent_ship == ship_id && !strcmp(test_pkey_sent_name, "nav_beacon"));
    test_pkey_sent_hook = 0;
    pslots[2].ship = test_pkey_ship_data(&test_pkey_ships[0]);
    assert(uics_repeat_key(x4, PSTK_REPEAT_FIRST + 1) && !test_pkey_sent_hook);
    pslots[2].player = NULL;
    assert(uics_repeat_key(x4, PSTK_REPEAT_FIRST + 2) && !test_pkey_sent_hook);
    assert(word[1] == aid && word[2] == tower && own[1] == tower);
    assert(uics_repeat_sent - sent_was == 1 && uics_repeat_none - none_was == 3);
    own[1] = 0;
    test_pkey_macro(1, "a_long_name_of_a_tower_macro", 1, 14770);
    pslots[2].player = player_was;
    pslots[2].ship = ship_was;
    pstk_capture_slot = 1;
}

static void test_pkey_repeat_items(void) {
    static uint64_t universe[0x240 / 8], player[0x8a7e0 / 8];
    static uint64_t second[sizeof(player) / sizeof(*player)];
    static const uint32_t stock[4] = {5, 2, 0, 1};
    unsigned char *const base_was = pnat_base;
    unsigned char *region = VirtualAlloc(NULL, 0x7000000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    /* X4's handler: with an item in the word it would launch here; without one only its sound */
    static const unsigned char handler[] = {0xc3};
    DWORD old = 0;
    memcpy(X4B(region, UICS_REPEAT_HANDLER), handler, 1);
    assert(VirtualProtect(X4B(region, UICS_REPEAT_HANDLER), 1, PAGE_EXECUTE_READWRITE, &old));
    void *p = universe;
    memcpy(X4B(region, PNAT_UNIVERSE), &p, 8);
    p = player;
    memcpy((unsigned char *)universe + 0x230, &p, 8);
    assert(pnat_player() == (unsigned char *)player);
    const void *const x4 = X4B(region, UICS_REPEAT_HANDLER);
    const uint64_t ship_id = 0x5150;
    const LONG64 sent_was = uics_repeat_sent, none_was = uics_repeat_none;
    test_pkey_flown = &test_pkey_ships[1];
    test_pkey_stock(test_pkey_flown, stock);
    memcpy(test_pkey_ship_data(test_pkey_flown) + X4_OFF_COMPONENT_RUNTIME_ID, &ship_id, 8);
    uint64_t *const word = (uint64_t *)(void *)((unsigned char *)player + UICS_REPEAT_WORDS);
    word[0] = (uint64_t)(uintptr_t)test_pkey_macros[3]; /* the last of any kind: the mine */
    word[1] = (uint64_t)(uintptr_t)test_pkey_macros[2]; /* one that is not aboard any more */
    word[2] = (uint64_t)(uintptr_t)test_pkey_macros[1]; /* a tower with a long name */
    uirep_families = UIREP_FAMILY_FLIGHT;
    uics_repeat_test = test_pkey_launch;
    assert(!uics_repeat_key(x4, 0x15d) && !uics_repeat_key(region, 0x15e) && !test_pkey_sent_hook);
    assert(uics_repeat_key(x4, 0x15e) == 1 && test_pkey_sent_hook == UIREP_H_LAUNCH_MINE);
    assert(test_pkey_sent_ship == ship_id && !strcmp(test_pkey_sent_name, "mine"));
    assert(uics_repeat_key(x4, 0x160) == 1 && test_pkey_sent_hook == UIREP_H_LAUNCH_LASERTOWER);
    assert(!strcmp(test_pkey_sent_name, "a_long_name_of_a_tower_macro"));
    test_pkey_sent_hook = 0;
    assert(uics_repeat_key(x4, 0x15f) == 1 && !test_pkey_sent_hook);
    assert(word[1] == (uint64_t)(uintptr_t)test_pkey_macros[2]); /* X4's word is back */
    word[0] = 0;
    assert(uics_repeat_key(x4, 0x15e) == 1 && !test_pkey_sent_hook && !word[0]);
    assert(uics_repeat_sent - sent_was == 2 && uics_repeat_none - none_was == 2);
    test_pkey_repeat_second(x4, ship_id, word, second);
    uirep_families = 0;
    assert(!uics_repeat_key(x4, 0x15e));
    /* the wing keys wait for the Lua core, the last one pressed */
    const int uics_was = uics_armed;
    uics_armed = 1;
    assert(!uics_wing_key(x4, 0x157) && !uics_wing_take());
    uirep_families = UIREP_FAMILY_EVENTS;
    assert(!uics_wing_key(x4, 0x156) && !uics_wing_key(region, 0x157) && !uics_wing_take());
    assert(uics_wing_key(x4, 0x157) == 1 && uics_wing_take() == 1 && !uics_wing_take());
    assert(uics_wing_key(x4, 0x157) == 1 && uics_wing_key(x4, 0x158) == 1 && uics_wing_take() == 2);
    assert(uics_wing_asked == 3);
    uics_wing_asked = 0;
    uics_armed = uics_was;
    uics_repeat_test = NULL;
    uics_repeat_sent = uics_repeat_none = 0;
    pnat_base = base_was;
    VirtualFree(region, 0, MEM_RELEASE);
}
static void test_pkey_again(void) {
    const unsigned capture_was = pstk_capture_slot;
    pstk_capture_slot = 1;
    test_pkey_repeat_items();
    pstk_capture_slot = capture_was;
}
/* Keys the session closes: the presser's PC refuses exactly them, a replayed one still runs. */
static void test_pkey_closed(unsigned char *map, void *head, size_t head_bytes) {
    static const char *const bad[] = {"",      "15d", "0x",    "0x15d,", "0x15d 0x81",
                                      "0x200", "0x0", ",0x81", "laser"};
    const unsigned families_was = uirep_families, count_was = pstk_build.count;
    const int capturing_was = pstk_capturing, focus_was = pstk_focus_forced;
    const LONG live_was = InterlockedExchange(&pnat_live, 1);
    const LONG64 refused_was = pnat_refused;
    const unsigned head_was = pnat_refusal_head, tail_was = pnat_refusal_tail;
    static pnat_node key;
    uirep_families = UIREP_FAMILY_FLIGHT;
    pstk_capturing = 1;
    pstk_focus_forced = 1;
    memset(head, 0, head_bytes);
    memset(&key, 0, sizeof(key));
    ((pnat_node *)head)->left = &key;
    key.parent = (pnat_node *)head;
    key.key = 0x15d;
    key.handler = (void *)test_pkey_x4;
    assert(pstk_keys_close("0x15d,0x81,0x15d") && pstk_closed_count == 2);
    for (unsigned i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
        assert(!pstk_keys_close(bad[i]) && pstk_closed_count == 2); /* and the list stays */
    }
    assert(pstk_key_closed(PSTK_ACTION, 0x15d) && pstk_key_closed(PSTK_ACTION, 0x81));
    assert(!pstk_key_closed(PSTK_ACTION, 0x15c) && !pstk_key_closed(PSTK_STATE, 0x15d));
    assert(!pstk_key_closed(PSTK_ACTION, -1) && !pstk_key_closed(PSTK_ACTION, 0x15d + 512));
    memset(&pstk_build, 0, sizeof(pstk_build));
    pstk_dispatch(PSTK_ACTION, map, 0x15d, 0);
    assert(pstk_build.count == 0 && pnat_refused == refused_was + 1);
    assert(pstk_keys_close("none") && !pstk_closed_count);
    pstk_dispatch(PSTK_ACTION, map, 0x15d, 0);
    assert(pstk_build.count == 1 && pstk_build.events[0].id == 0x15d && pnat_refused == refused_was + 1);
    assert(pstk_keys_close("0x15d") && pstk_keys_close(NULL) && !pstk_closed_count);
    pnat_refused = refused_was;
    pnat_refusal_head = head_was;
    pnat_refusal_tail = tail_was;
    memset(&pstk_build, 0, sizeof(pstk_build));
    pstk_build.count = count_was;
    pstk_capturing = capturing_was;
    pstk_focus_forced = focus_was;
    InterlockedExchange(&pnat_live, live_was);
    uirep_families = families_was;
}
static void test_item_keys(void) {
    const pkey_fns fns_was = pkey_fn;
    const pnat_fns native_was = pnat_fn;
    const unsigned families_was = uirep_families;
    const int seta_was = seta_armed, foot_was = pfoot_armed, uics_was = uics_armed;
    const unsigned go_was = uics_teleport_index;
    static uint64_t head[8];
    static pnat_node key[2];
    unsigned char *const map = (unsigned char *)head;
    pkey_fn = (pkey_fns){test_pkey_occupied,   test_pkey_flare_macro, test_pkey_flare_data,
                         test_pkey_macro_data, test_pkey_kind,        test_pkey_word};
    pnat_fn.time = test_pkey_time;
    /* Verdicts: refused without the family, then every item key rides the record for every slot; pause, save and load
     * stay refused; the comm key is this PC's own only while the talk's start is captured. */
    static const int items[] = {0x133, 0x149, 0x159, 0x15a, 0x15b, 0x15c, 0x15d};
    static const int again[] = {0x15e, 0x15f, 0x160};
    static const int never[] = {0x75, 0x82, 0x83, 0xa0, 0xa1, 0x176};
    static const int maps[] = {0xd0, 0x142, 0x143, 0x107, 0x13f};
    static const unsigned captured[] = {UIREP_FAMILY_AUTOPILOT, UIREP_FAMILY_TRAVEL, UIREP_FAMILY_TRAVEL,
                                        UIREP_FAMILY_QUEUE, UIREP_FAMILY_AUTOPILOT};
    pfoot_armed = 0;
    for (unsigned slot = 1; slot <= PILOT_SLOTS; slot++) {
        for (unsigned i = 0; i < sizeof(items) / sizeof(*items); i++) {
            uirep_families = 0;
            assert(pstk_verdict_slot(PSTK_ACTION, items[i], slot) == PSTK_REFUSE);
            uirep_families = UIREP_FAMILY_FLIGHT;
            assert(pstk_verdict_slot(PSTK_ACTION, items[i], slot) == PSTK_REPLAY);
        }
        for (unsigned i = 0; i < 3; i++) {
            uirep_families = ~(unsigned)UIREP_FAMILY_FLIGHT;
            assert(pstk_verdict_slot(PSTK_ACTION, again[i], slot) == PSTK_REFUSE);
            uirep_families = UIREP_FAMILY_FLIGHT;
            assert(pstk_verdict_slot(PSTK_ACTION, again[i], slot) == PSTK_LOCAL);
        }
        uirep_families = ~0u;
        seta_armed = 1;
        for (unsigned i = 0; i < sizeof(never) / sizeof(*never); i++) {
            assert(pstk_verdict_slot(PSTK_ACTION, never[i], slot) == PSTK_REFUSE);
        }
        for (unsigned i = 0; i < 5; i++) {
            uirep_families = ~captured[i];
            assert(pstk_verdict_slot(PSTK_ACTION, maps[i], slot) == PSTK_REFUSE);
            uirep_families = captured[i];
            assert(pstk_verdict_slot(PSTK_ACTION, maps[i], slot) == PSTK_LOCAL);
        }
        seta_armed = 0;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x143, slot) == PSTK_REFUSE);
        uirep_families = UIREP_FAMILY_EVENTS;
        uics_armed = 1;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x157, slot) == PSTK_LOCAL &&
               pstk_verdict_slot(PSTK_ACTION, 0x158, slot) == PSTK_LOCAL);
        uics_armed = 0;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x157, slot) == PSTK_REFUSE &&
               pstk_verdict_slot(PSTK_ACTION, 0x158, slot) == PSTK_REFUSE);
        uirep_families = UIREP_FAMILY_CONVERSATION;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x81, slot) == PSTK_REFUSE);
        uics_armed = 1;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x157, slot) == PSTK_REFUSE);
        assert(pstk_verdict_slot(PSTK_ACTION, 0x81, slot) == PSTK_LOCAL);
        uirep_families = 0;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x81, slot) == PSTK_REFUSE);
        for (int id = 0x16c; id <= 0x16d; id++) { /* the teleport keys: with the claimed export alone */
            uics_teleport_index = UINT_MAX;
            assert(pstk_verdict_slot(PSTK_ACTION, id, slot) == PSTK_REFUSE);
            uics_teleport_index = 3;
            assert(pstk_verdict_slot(PSTK_ACTION, id, slot) == PSTK_LOCAL);
            uics_armed = 0;
            assert(pstk_verdict_slot(PSTK_ACTION, id, slot) == PSTK_REFUSE);
            uics_armed = 1;
        }
    }
    uics_armed = uics_was;
    test_pkey_closed(map, head, sizeof(head));
    /* Flares, the same presses on two PCs: the ship near this one's player, far from the other's. */
    static const uint32_t stock[4] = {5, 0, 0, 0};
    const double interval = 0.5;
    const uint32_t shots = 4;
    memcpy((unsigned char *)test_pkey_flare + PKEY_FLARE_INTERVAL, &interval, 8);
    memcpy((unsigned char *)test_pkey_flare + PKEY_FLARE_COUNT, &shots, 4);
    test_pkey_macro(0, "flares", 0, 100);
    test_pkey_macro(1, "a_long_name_of_a_tower_macro", 1, 9450);
    test_pkey_macro(2, "tower_2", 1, 14770);
    test_pkey_macro(3, "mine", 2, 90000);
    memset(head, 0, sizeof(head));
    memset(key, 0, sizeof(key));
    ((pnat_node *)(void *)head)->left = &key[0];
    key[0].parent = (pnat_node *)(void *)head;
    key[0].key = PKEY_FLARES;
    key[0].handler = (void *)test_pkey_x4;
    key[0].right = &key[1];
    key[1].parent = &key[0];
    key[1].key = 0x15d;
    key[1].handler = (void *)test_pkey_x4;
    const LONG64 out_was = pkey_flares_out, early_was = pkey_flares_early, aside_was = pkey_flares_aside;
    for (unsigned pc = 0; pc < 2; pc++) {
        test_pkey_stock(&test_pkey_ships[pc], stock);
        test_pkey_ships[pc].near_player = !pc;
    }
    static const struct {
        double at;
        uint32_t left;
        int out; /* the flares of the press before are all out by now */
        int away; /* the ship leaves the first PC's player: its list stays there */
    } presses[] = {{100.0, 4, 0, 0}, {100.5, 4, 0, 0}, {102.4, 4, 0, 0}, {102.6, 3, 1, 0}, {103.0, 3, 0, 1},
                   {110.0, 2, 0, 0}, {120.0, 1, 0, 0}, {130.0, 0, 0, 0}, {140.0, 0, 0, 0}};
    for (unsigned i = 0; i < sizeof(presses) / sizeof(*presses); i++) {
        test_pkey_now = presses[i].at;
        for (unsigned pc = 0; pc < 2; pc++) {
            test_pkey_flown = &test_pkey_ships[pc];
            if (presses[i].out) {
                test_pkey_played_out(test_pkey_flown);
            }
            if (presses[i].away) {
                test_pkey_flown->near_player = 0;
            }
            pstk_replay_walk(map, PSTK_ACTION, PKEY_FLARES, 0);
            assert(test_pkey_count(test_pkey_flown, 0) == presses[i].left);
        }
        assert(!memcmp((unsigned char *)test_pkey_ships[0].object + PKEY_FLARES_READY,
                       (unsigned char *)test_pkey_ships[1].object + PKEY_FLARES_READY, 8));
    }
    assert(pkey_flares_out - out_was == 10 && pkey_flares_early - early_was == 6);
    assert(pkey_flares_aside - aside_was == 4); /* the first PC's leftover, at its last four presses */
    {
        unsigned char *macro = NULL;
        memcpy(&macro, test_pkey_ships[0].entries[0], 8);
        assert(macro == test_pkey_flare_macro()); /* and it has its macro back */
    }
    /* The laser tower: X4's own pick without a tie; of two at one price the first name, whatever lies first. */
    static const uint32_t three[4] = {5, 3, 3, 3};
    const LONG64 ties_was = pkey_ties_named;
    test_pkey_flown = &test_pkey_ships[0];
    test_pkey_stock(test_pkey_flown, three);
    pstk_replay_walk(map, PSTK_ACTION, 0x15d, 0);
    assert(test_pkey_picked == 2 && test_pkey_count(test_pkey_flown, 2) == 2 && pkey_ties_named == ties_was);
    test_pkey_macro(1, "tower_2_of_a_mod_with_a_long_name", 1, 14770);
    pstk_replay_walk(map, PSTK_ACTION, 0x15d, 0);
    assert(test_pkey_picked == 2 &&
           pkey_ties_named == ties_was + 1); /* "tower_2" comes first, the other lies first */
    test_pkey_macro(1, "a_long_name_of_a_tower_macro", 1, 14770);
    pstk_replay_walk(map, PSTK_ACTION, 0x15d, 0);
    assert(test_pkey_picked == 1 && pkey_ties_named == ties_was + 2);
    assert(test_pkey_count(test_pkey_flown, 1) == 2 && test_pkey_count(test_pkey_flown, 2) == 1 &&
           test_pkey_count(test_pkey_flown, 3) == 3 && test_pkey_count(test_pkey_flown, 0) == 5);
    /* What the launch draws comes from a word of the step, the slot and the key, and the step's own word stays. */
    {
        const unsigned scope_was = pstk_scope_slot;
        const uint64_t issued_was = stats.issued;
        uint64_t seen[4];
        for (unsigned i = 0; i < 4; i++) {
            pstk_scope_slot = i == 1 ? 2 : 0;
            stats.issued = i == 2 ? 78 : 77;
            test_pkey_word_now = 5 + i; /* another word on another PC */
            pstk_replay_walk(map, PSTK_ACTION, 0x15d, 0);
            seen[i] = test_pkey_word_seen;
            assert(test_pkey_word_now == 5 + i);
        }
        assert(seen[0] == seen[3] && seen[0] != seen[1] && seen[0] != seen[2] && seen[1] != seen[2]);
        pstk_scope_slot = scope_was;
        stats.issued = issued_was;
    }
    test_pkey_again();
    test_pkey_flown = NULL; /* on foot: X4's handler does its own nothing, no word is changed */
    test_pkey_word_now = 9;
    pstk_replay_walk(map, PSTK_ACTION, 0x15d, 0);
    pstk_replay_walk(map, PSTK_ACTION, PKEY_FLARES, 0);
    assert(test_pkey_on_foot == 2 && test_pkey_word_now == 9);
    /* The comm key: X4's yes keeps the partner for the Lua core and X4's handler does not run; its no lets it run. */
    {
        static uint64_t action[2], target[2], vtable[4];
        unsigned char *const base_was = pnat_base;
        unsigned char *region = VirtualAlloc(NULL, 0x3a00000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        assert(region);
        pnat_base = region;
        const uint64_t talk_was = uics_talk;
        const LONG64 talks_was = uics_talks;
        const void *handler = X4B(region, UICS_COMM_HANDLER);
        void *p = vtable;
        memcpy(action, &p, 8);
        p = action;
        memcpy(X4B(region, UICS_COMM_OFFERED), &p, 8);
        p = target;
        memcpy(X4B(region, UICS_COMM_TARGET), &p, 8);
        const uint64_t person = 0x4711;
        memcpy((unsigned char *)test_pkey_person + X4_OFF_COMPONENT_RUNTIME_ID, &person, 8);
        uics_comm_may_test = test_pkey_may;
        uics_comm_partner_test = test_pkey_partner;
        uics_armed = 1;
        uirep_families = UIREP_FAMILY_CONVERSATION;
        uics_talk = 0;
        test_pkey_may_answer = 0;
        assert(!uics_comm_key(handler, 0x81) && !uics_talk);
        test_pkey_may_answer = 1;
        assert(!uics_comm_key(handler, 0x82) && !uics_comm_key(region, 0x81) && !uics_talk);
        assert(uics_comm_key(handler, 0x81) == 1 && uics_talk_take() == person && !uics_talk_take());
        test_pkey_may_answer = 2; /* X4 says yes, nobody found: nothing, never a talk on this PC alone */
        assert(uics_comm_key(handler, 0x81) == 1 && !uics_talk);
        uirep_families = 0;
        test_pkey_may_answer = 1;
        assert(!uics_comm_key(handler, 0x81) && !uics_talk);
        /* The teleport key: X4's yes keeps the place for the Lua core; its no, or no target, lets its handler
         * run. */
        handler = X4B(region, UICS_GO_HANDLER);
        const uint64_t place = 0x815;
        memcpy((unsigned char *)target + X4_OFF_COMPONENT_RUNTIME_ID, &place, 8);
        uics_go_may_test = test_pkey_may;
        uics_teleport_index = 3;
        uics_go = 0;
        assert(!uics_go_key(handler, 0x16d) && !uics_go_key(region, 0x16c) && !uics_go);
        assert(uics_go_key(handler, 0x16c) == 1 && uics_go_take() == place && !uics_go_take());
        {
            static uint64_t talk[0x80]; /* in a talk X4's handler runs, which does nothing then */
            const int suspended = 2;
            p = talk;
            memcpy(X4B(region, UIMIS_CONVERSATION_MANAGER), &p, 8);
            memcpy((unsigned char *)talk + UIMIS_CONV_STATE, &suspended, 4);
            assert(!uics_go_key(handler, 0x16c) && !uics_go && uics_go_asked == 1 && !uics_go_refused);
            memset(X4B(region, UIMIS_CONVERSATION_MANAGER), 0, 8);
        }
        test_pkey_may_answer = 0;
        assert(!uics_go_key(handler, 0x16c) && !uics_go);
        test_pkey_may_answer = 1;
        p = NULL;
        memcpy(X4B(region, UICS_COMM_TARGET), &p, 8);
        assert(!uics_go_key(handler, 0x16c) && !uics_go && uics_go_asked == 1 && uics_go_refused == 2);
        p = target;
        memcpy(X4B(region, UICS_COMM_TARGET), &p, 8);
        uics_teleport_index = UINT_MAX;
        assert(!uics_go_key(handler, 0x16c) && !uics_go);
        memset(target, 0, sizeof(target)); /* yes, but no ID: nobody fades on this PC alone */
        uics_teleport_index = 3;
        assert(uics_go_key(handler, 0x16c) == 1 && !uics_go);
        uics_go_may_test = NULL;
        uics_comm_may_test = NULL;
        uics_comm_partner_test = NULL;
        uics_talk = talk_was;
        uics_talks = talks_was;
        pnat_base = base_was;
        VirtualFree(region, 0, MEM_RELEASE);
    }
    uics_comm_asked = uics_comm_refused = uics_comm_lost = uics_go_asked = uics_go_refused = 0;
    uics_teleport_index = go_was;
    pkey_presses = pkey_flares_out = pkey_flares_early = pkey_flares_aside = pkey_ties_named = 0;
    uirep_families = families_was;
    seta_armed = seta_was;
    pfoot_armed = foot_was;
    uics_armed = uics_was;
    pnat_fn = native_was;
    pkey_fn = fns_was;
    puts("item keys: flares alike near and far, the deploy keys' ties by name, the comm key, the teleport keys and the map's own keys PASS");
}
