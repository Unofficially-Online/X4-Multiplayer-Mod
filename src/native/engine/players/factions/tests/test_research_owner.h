/* players/factions/research_owner.h: which library stands where in each scope, whose player a production module's calls get,
 * the receipt (synthetic: the players are byte blocks with the two vectors at the pinned offsets, the factions, the
 * scope, the add, the post and the question are stand-ins; nothing here shows what X4's research code does with a list). */
static unsigned char test_rsch_players[4][RSCH_AGENTS_AT + RSCH_AGENTS_SIZE];
static unsigned char test_rsch_wares[3][0x100];
static void *test_rsch_factions[4];
static void *test_rsch_now;
static unsigned test_rsch_adds, test_rsch_scope_ok, test_rsch_scope_in, test_rsch_scopes, test_rsch_added_in;
static void *test_rsch_posted, *test_rsch_questioned;
static unsigned char *test_rsch_player(unsigned k) {
    return k >= 1 && k <= 3 ? test_rsch_players[k] : NULL;
}
static void *test_rsch_faction(unsigned k) {
    return k >= 1 && k <= 3 ? test_rsch_factions[k] : NULL;
}
static void *test_rsch_canonical(void) {
    return test_rsch_now;
}
static int test_rsch_scope_enter(unsigned k) {
    if (!test_rsch_scope_ok) {
        return 0;
    }
    test_rsch_scope_in = k;
    ++test_rsch_scopes;
    return 1;
}
static void test_rsch_scope_leave(unsigned k) {
    assert(test_rsch_scope_in == k);
    test_rsch_scope_in = 0;
}
static void test_rsch_ware(unsigned i, const char *id) {
    memset(test_rsch_wares[i], 0, sizeof(test_rsch_wares[i]));
    const uint64_t size = strlen(id), capacity = 15;
    assert(size <= capacity);
    memcpy(test_rsch_wares[i], id, size);
    memcpy(test_rsch_wares[i] + 0x10, &size, 8);
    memcpy(test_rsch_wares[i] + 0x18, &capacity, 8);
}
/* What X4's add does to the list of the player it is given: one more entry. */
static unsigned char test_rsch_entries[4][8 * RSCH_ENTRY];
static void test_rsch_add(void *player, void *ware, double a, double b, double c) {
    (void)a;
    (void)b;
    (void)c;
    unsigned char *p = player, *vector[3];
    memcpy(vector, p + RSCH_LIST, sizeof(vector));
    if (!vector[0]) { /* the first entry of this list: storage of its own */
        static unsigned next;
        vector[0] = vector[1] = test_rsch_entries[next++ % 4];
        vector[2] = vector[0] + 8 * RSCH_ENTRY;
    }
    assert(vector[1] + RSCH_ENTRY <= vector[2]);
    memset(vector[1], 0, RSCH_ENTRY);
    memcpy(vector[1], &ware, 8);
    vector[1] += RSCH_ENTRY;
    memcpy(p + RSCH_LIST, vector, sizeof(vector));
    ++test_rsch_adds;
    test_rsch_added_in = test_rsch_scope_in;
}
static uint64_t test_rsch_post(void *source, void *event, double time, unsigned char immediate) {
    (void)event;
    (void)time;
    test_rsch_posted = source;
    return immediate;
}
static uint64_t test_rsch_knows(void *player, void *key) {
    (void)key;
    test_rsch_questioned = player;
    return 1;
}
static unsigned test_rsch_count(unsigned k) {
    unsigned n = 0;
    uint64_t h = 0;
    assert(rsch_read(k, &n, &h, NULL, 0));
    return n;
}
static unsigned test_rsch_blueprints(unsigned k) {
    unsigned n = 0;
    uint64_t h = 0;
    assert(rsch_read_blueprints(k, &n, &h, NULL, 0));
    return n;
}
/* gate.research_list's Lua side: the two numbers asked, what was pushed. */
static double test_rsch_asked[3];
static char test_rsch_text[2][32];
static double test_rsch_pushed;
static unsigned test_rsch_texts;
static double test_rsch_number(lua_State *L, int index) {
    (void)L;
    return test_rsch_asked[index];
}
static void test_rsch_push_text(lua_State *L, const char *text, size_t n) {
    (void)L;
    assert(test_rsch_texts < 2 && n < sizeof(test_rsch_text[0]));
    memcpy(test_rsch_text[test_rsch_texts], text, n);
    test_rsch_text[test_rsch_texts++][n] = 0;
}
static void test_rsch_push_number(lua_State *L, double value) {
    (void)L;
    test_rsch_pushed = value;
}
/* Slot 2 has no research and one blueprint: (2) says the research and how many blueprints, (2, 1) names them. */
static void test_rsch_list(void) {
    double (*const number)(lua_State *, int) = p_lua_tonumber;
    void (*const push_number)(lua_State *, double) = p_lua_pushnumber;
    void (*const push_text)(lua_State *, const char *, size_t) = p_lua_pushlstring;
    p_lua_tonumber = test_rsch_number;
    p_lua_pushnumber = test_rsch_push_number;
    p_lua_pushlstring = test_rsch_push_text;
    test_rsch_asked[1] = 2;
    test_rsch_asked[2] = 0;
    test_rsch_texts = 0;
    assert(lua_research_list(NULL) == 2 && test_rsch_texts == 1 && !test_rsch_text[0][0] && test_rsch_pushed == 1);
    test_rsch_asked[2] = 1;
    test_rsch_texts = 0;
    assert(lua_research_list(NULL) == 3 && test_rsch_texts == 2 && test_rsch_pushed == 1 &&
           !strcmp(test_rsch_text[0], "research_b") && !strcmp(test_rsch_text[1], "blueprints"));
    p_lua_tonumber = number;
    p_lua_pushnumber = push_number;
    p_lua_pushlstring = push_text;
}

static void test_research_owner(void) {
    unsigned char *(*const player)(unsigned) = rsch_player;
    void *(*const faction)(unsigned) = rsch_faction;
    void *(*const canonical)(void) = rsch_canonical;
    int (*const scope_enter)(unsigned) = rsch_scope_enter;
    void (*const scope_leave)(unsigned) = rsch_scope_leave;
    const DWORD thread = ui_thread;
    const int armed = rsch_armed;
    static int f_player, f_two;
    char out[256], names[128];
    unsigned n = 0;
    uint64_t h = 0;
    static unsigned char blueprints[2 * RSCH_BLUEPRINT_ENTRY];
    memset(test_rsch_players, 0, sizeof(test_rsch_players));
    memset(test_rsch_entries, 0, sizeof(test_rsch_entries));
    rsch_player = test_rsch_player;
    rsch_faction = test_rsch_faction;
    rsch_canonical = test_rsch_canonical;
    ui_thread = GetCurrentThreadId();
    rsch_scope_enter = test_rsch_scope_enter;
    rsch_scope_leave = test_rsch_scope_leave;
    test_rsch_now = &f_player;
    test_rsch_factions[1] = &f_player;
    test_rsch_factions[2] = &f_two;
    test_rsch_factions[3] = &f_player;
    test_rsch_ware(0, "research_a");
    test_rsch_ware(1, "research_b");
    test_rsch_ware(2, "research_c");
    rsch_open = 0;
    rsch_pending = 0;
    memset(rsch_kind, 0, sizeof(rsch_kind));
    rsch_exchanges = rsch_nested = rsch_finishes = rsch_credited = rsch_told = rsch_asked = rsch_unscoped =
            rsch_lost = rsch_offthread = 0;
    test_rsch_adds = 0;
    test_rsch_scope_ok = 1;
    test_rsch_scope_in = 0;
    test_rsch_scopes = 0;

    /* not armed: no scope exchanges anything, an owner question passes through, no receipt */
    rsch_armed = 0;
    rsch_view_enter(2);
    rsch_slot_enter(3);
    assert(!rsch_open && !rsch_exchanges);
    assert(rsch_finish_owner(&f_two, &f_player) == &f_two && !rsch_pending);
    assert(!rsch_receipt(out, sizeof(out)));

    rsch_armed = 1;
    /* X4's own player researched a (no scope: its own list, the player X4 gave) */
    rsch_finish_add(test_rsch_add, test_rsch_players[1], test_rsch_wares[0], 1, 1, 1);
    assert(test_rsch_count(1) == 1 && test_rsch_count(2) == 0 && test_rsch_count(3) == 0 && !rsch_credited &&
           !test_rsch_scopes);
    assert(!rsch_receipt(out, sizeof(out))); /* no slot from 2 on has anything: no part */

    /* slot 2 has its own faction: its menus (X4's player stands for it) show its own library, blueprints and research;
     * its own scope needs nothing */
    {
        unsigned char *vector[3] = {blueprints, blueprints + RSCH_BLUEPRINT_ENTRY,
                                    blueprints + sizeof(blueprints)};
        void *ware = test_rsch_wares[1];
        memcpy(blueprints, &ware, 8);
        memcpy(test_rsch_players[2] + RSCH_BLUEPRINTS, vector, sizeof(vector));
    }
    assert(test_rsch_blueprints(2) == 1 && test_rsch_blueprints(1) == 0);
    test_rsch_list();
    rsch_view_enter(2);
    assert(rsch_open == 2 && rsch_kind[2] == RSCH_OWN);
    assert(!memcmp(test_rsch_players[1] + RSCH_LIST, "\0\0\0\0\0\0\0\0",
                   8)); /* P_1 shows the empty research list */
    {
        unsigned char *begin = NULL;
        memcpy(&begin, test_rsch_players[1] + RSCH_BLUEPRINTS, 8);
        assert(begin == blueprints);
    } /* and its blueprints */
    rsch_view_enter(3);
    assert(rsch_open == 2); /* slot 3 shares: nothing to open, nothing nested */
    rsch_view_leave(3);
    assert(rsch_open == 2); /* another slot's close leaves it */
    rsch_view_leave(2);
    assert(!rsch_open && test_rsch_count(1) == 1 && test_rsch_count(2) == 0 && test_rsch_blueprints(2) == 1 &&
           test_rsch_blueprints(1) == 0);
    rsch_slot_enter(2);
    assert(!rsch_open);
    rsch_slot_leave(2);

    /* slot 3 is of X4's player faction: in its own scope P_3 shows the shared library, and what is added there is the group's */
    rsch_slot_enter(3);
    assert(rsch_open == 3 && rsch_kind[3] == RSCH_SHARED);
    rsch_finish_add(test_rsch_add, test_rsch_players[3], test_rsch_wares[1], 1, 1,
                    1); /* MD's add_research in slot 3's scope */
    rsch_view_enter(2);
    assert(rsch_open == 3 && rsch_nested == 1); /* a second exchange is refused and counted */
    rsch_slot_leave(3);
    assert(!rsch_open && test_rsch_count(1) == 2 && test_rsch_count(3) == 0);

    /* a module of slot 2's faction: X4 is told "the player's", and each call that follows gets slot 2's player */
    assert(rsch_finish_owner(&f_two, &f_player) == &f_player && rsch_pending == 2);
    assert(rsch_use_post(test_rsch_post, test_rsch_players[1], NULL, 1.0, 0) == 0 &&
           test_rsch_posted == test_rsch_players[2] && !rsch_pending && rsch_told == 1);
    assert(rsch_finish_owner(&f_two, &f_player) == &f_player);
    assert(rsch_use_knows(test_rsch_knows, test_rsch_players[1], NULL) == 1 &&
           test_rsch_questioned == test_rsch_players[2] && rsch_asked == 1);
    assert(rsch_finish_owner(&f_two, &f_player) == &f_player && rsch_pending == 2);
    rsch_finish_add(test_rsch_add, test_rsch_players[1], test_rsch_wares[2], 1, 1,
                    1); /* the add: on P_2, inside slot 2's scope */
    assert(!rsch_pending && !rsch_open && rsch_credited == 1 && rsch_last_slot == 2 &&
           !strcmp(rsch_last_ware, "research_c"));
    assert(test_rsch_count(1) == 2 && test_rsch_count(2) == 1 && test_rsch_scopes == 1 &&
           test_rsch_added_in == 2 && !test_rsch_scope_in && !rsch_unscoped);
    assert(rsch_read(2, &n, &h, names, sizeof(names)) && !strcmp(names, "research_c"));
    assert(rsch_read(1, &n, &h, names, sizeof(names)) && !strcmp(names, "research_a,research_b"));
    /* whatever player the universe has at that moment (another slot's scope): still slot 2's; no scope to open: added all the same */
    test_rsch_scope_ok = 0;
    assert(rsch_finish_owner(&f_two, &f_player) == &f_player);
    rsch_finish_add(test_rsch_add, test_rsch_players[3], test_rsch_wares[0], 1, 1, 1);
    assert(test_rsch_count(2) == 2 && test_rsch_count(3) == 0 && test_rsch_count(1) == 2 &&
           rsch_unscoped == 1 && rsch_credited == 2);
    test_rsch_scope_ok = 1;
    /* inside slot 2's own replayed call (X4's player stands for it, g_PlayerFaction is its faction, P_1 shows its
     * library): the question reads P_1, the event is P_2's, and the add puts the library back for its length */
    rsch_view_enter(2);
    test_rsch_now = &f_player;
    assert(rsch_open == 2);
    assert(rsch_finish_owner(&f_two, &f_two) == &f_two && rsch_pending == 2);
    assert(rsch_use_knows(test_rsch_knows, test_rsch_players[1], NULL) == 1 &&
           test_rsch_questioned == test_rsch_players[1]);
    assert(rsch_finish_owner(&f_two, &f_two) == &f_two);
    (void)rsch_use_post(test_rsch_post, test_rsch_players[1], NULL, 1.0, 1);
    assert(test_rsch_posted == test_rsch_players[2]);
    assert(rsch_finish_owner(&f_two, &f_two) == &f_two);
    {
        const unsigned scopes = test_rsch_scopes;
        rsch_finish_add(test_rsch_add, test_rsch_players[1], test_rsch_wares[1], 1, 1, 1);
        assert(rsch_open == 2 && test_rsch_scopes == scopes && rsch_credited == 3 && !rsch_lost);
    } /* no scope inside a call's scope */
    rsch_view_leave(2);
    assert(!rsch_open && test_rsch_count(2) == 3 && test_rsch_count(1) == 2);
    /* X4's player's own module (coop: slot 3's too), and a faction that is no slot's: as X4 has it */
    assert(rsch_finish_owner(&f_player, &f_player) == &f_player && !rsch_pending);
    (void)rsch_use_post(test_rsch_post, test_rsch_players[1], NULL, 1.0, 0);
    assert(test_rsch_posted == test_rsch_players[1]);
    {
        static int f_other;
        assert(rsch_finish_owner(&f_other, &f_player) == &f_other && !rsch_pending);
    }
    /* the notices about a library of a slot's own faction stay with that slot; a shared library's and other events do not */
    {
        const int ok = rsch_notices_ok;
        const LONG64 before = rsch_private;
        rsch_notices_ok = 1;
        assert(rsch_event_private(2, 0x164u) && rsch_event_private(2, 0x175u) &&
               rsch_event_private(2, 0x172u) && rsch_event_private(2, 0x171u) &&
               rsch_event_private(2, 0x151u) && rsch_private == before + 5);
        assert(!rsch_event_private(3, 0x164u) && !rsch_event_private(2, 0x163u) &&
               !rsch_event_private(1, 0x164u) && rsch_private == before + 5);
        rsch_notices_ok = 0;
        assert(!rsch_event_private(2, 0x164u));
        { /* the getters as X4 has them, then one that reads otherwise */
            static unsigned char *page;
            if (!page) {
                page = calloc(1, 0x9745d8u);
            }
            assert(page);
            for (unsigned i = 0; i < RSCH_NOTICES; i++) {
                const unsigned t = rsch_notices[i].type;
                unsigned char *at = page + rsch_notices[i].getter;
                at[0] = 0xb8;
                at[1] = (unsigned char)t;
                at[2] = (unsigned char)(t >> 8);
                at[3] = at[4] = 0;
                at[5] = 0xc3;
            }
            assert(rsch_notices_check(page) && !rsch_notices_check(NULL));
            page[0x974030u + 1] ^= 1;
            assert(!rsch_notices_check(page));
            page[0x974030u + 1] ^= 1;
        }
        rsch_notices_ok = ok;
        rsch_private = before;
    }
    /* off the frame thread the owner is answered as X4 has it */
    ui_thread = GetCurrentThreadId() + 1;
    assert(rsch_finish_owner(&f_two, &f_player) == &f_two && !rsch_pending && rsch_offthread == 1);
    ui_thread = GetCurrentThreadId();

    /* the receipt: every player's counts and hashes once a slot from 2 on has anything; the same lists give the same text */
    {
        char again[256];
        const size_t a = rsch_receipt(out, sizeof(out)), b = rsch_receipt(again, sizeof(again));
        assert(a && a == b && !strcmp(out, again) && !strncmp(out, "RSCH_2:1=2.", 11) &&
               strstr(out, ";2=3.") && strstr(out, ";3=0."));
        const char *two = strstr(out, ";2=3.");
        assert(two && strstr(two, "/1.") && strstr(out, "/0."));
    }
    rsch_view_enter(2);
    assert(!rsch_receipt(out, sizeof(out)) || strstr(out, "unreadable"));
    rsch_view_leave(2); /* never read while exchanged */
    assert(rsch_status(out, sizeof(out)) && strstr(out, "research=armed") && strstr(out, "kinds=os") &&
           strstr(out, "credited=3") && strstr(out, " private=") && strstr(out, "told=2") &&
           strstr(out, "asked=2") && strstr(out, "last=2:research_b"));

    /* Synthetic event type and scope snapshot, including wraparound of the four most recent cancels. */
    {
        char wide[1024];
        const uintptr_t vt[2] = {0, X4B((uintptr_t)image, RSCH_CANCEL_GETTER)};
        const uintptr_t other[2] = {0, 0};
        const uintptr_t cancel_event = (uintptr_t)vt, other_event = (uintptr_t)other;
        const LONG64 saved = rsch_cancels;
        const uint64_t issued = stats.issued;
        rsch_cancel_rec kept[RSCH_CANCEL_KEEP];
        memcpy(kept, rsch_cancel_recs, sizeof(kept));
        assert(rsch_event_cancelled(&cancel_event) && !rsch_event_cancelled(&other_event));
        assert(!rsch_event_cancelled(NULL));
        rsch_cancels = 0;
        rsch_pending = 2;
        for (unsigned i = 0; i <= RSCH_CANCEL_KEEP; i++) {
            stats.issued = 6614 + i;
            rsch_cancel_note();
        }
        const rsch_cancel_rec *r = &rsch_cancel_recs[0];
        assert(rsch_cancels == 5 && r->tick == 6618 && r->scope == pstk_scope_slot);
        assert(!r->open && r->pending == 2 && r->thread == 'u');
        assert(rsch_status(wide, sizeof(wide)) && strstr(wide, " cancels=5 [6615/s"));
        assert(strstr(wide, ";6618/s") && strstr(wide, "/o0/p2/u/") && !strstr(wide, "6614/s"));
        rsch_cancels = saved;
        memcpy(rsch_cancel_recs, kept, sizeof(kept));
        stats.issued = issued;
    }

    /* the researchables list (native_gate_research_known): off, the exchange leaves it; on, it goes with the library in
     * the same scopes (coop: slot 3's scope shows X4's player's list, so slot 3's unhide is the company's; factions:
     * client 2's menus show slot 2's own); arming needs the library armed and no scope open */
    {
        unsigned char *k1 = test_rsch_players[1] + RSCH_KNOWN_AT, *k2 = test_rsch_players[2] + RSCH_KNOWN_AT,
                      *k3 = test_rsch_players[3] + RSCH_KNOWN_AT;
        char row[1024];
        const int was = rsch_known;
        assert(RSCH_KNOWN_AT == 0x7170u && RSCH_KNOWN_AT + RSCH_KNOWN_VECTOR <= RSCH_LIBRARY); /* the lists end there */
        memset(k1, 0x11, RSCH_KNOWN_VECTOR);
        memset(k2, 0x22, RSCH_KNOWN_VECTOR);
        memset(k3, 0x33, RSCH_KNOWN_VECTOR);
        rsch_known = 0;
        rsch_slot_enter(3);
        assert(rsch_open == 3 && k3[0] == 0x33 && k1[0] == 0x11);
        rsch_slot_leave(3);
        rsch_known = 1;
        rsch_slot_enter(3);
        assert(rsch_open == 3 && k3[0] == 0x11 && k3[RSCH_KNOWN_VECTOR - 1] == 0x11 && k1[0] == 0x33 && k2[0] == 0x22);
        memset(k3, 0x44, RSCH_KNOWN_VECTOR); /* an add in slot 3's scope (a new vector header) */
        rsch_slot_leave(3);
        assert(!rsch_open && k1[0] == 0x44 && k3[0] == 0x33); /* the add is the company's; P_3's own list as it was */
        rsch_view_enter(2);
        assert(rsch_open == 2 && k1[0] == 0x22 && k2[0] == 0x44);
        rsch_view_leave(2);
        assert(!rsch_open && k1[0] == 0x44 && k2[0] == 0x22);
        rsch_slot_enter(2); /* an own faction's own scope: nothing */
        assert(!rsch_open && k2[0] == 0x22);
        rsch_slot_leave(2);
        rsch_known = 0;
        {
            const int a = rsch_armed;
            rsch_armed = 0;
            assert(!rsch_known_arm() && !strcmp(rsch_known_why, "library_off"));
            rsch_armed = a;
        }
        rsch_open = 3;
        assert(!rsch_known_arm() && !strcmp(rsch_known_why, "open"));
        rsch_open = 0;
        assert(rsch_status(row, sizeof(row)) && strstr(row, " known=open "));
        rsch_known = was;
        rsch_known_why = "off";
        memset(k1, 0, RSCH_KNOWN_VECTOR);
        memset(k2, 0, RSCH_KNOWN_VECTOR);
        memset(k3, 0, RSCH_KNOWN_VECTOR);
    }

    /* influence and diplomacy agents (native_gate_diplomacy_company), the same way: an agent hired and influence earned in
     * slot 3's scope (coop) are the company's, client 2's menus show slot 2's own; the known gifts between them, a tree
     * whose nodes point into the player's object, stay */
    {
        unsigned char *p1 = test_rsch_players[1], *p2 = test_rsch_players[2], *p3 = test_rsch_players[3];
        char row[1024];
        const int was = rsch_diplomacy, fifty = 50;
        int influence;
        assert(RSCH_INFLUENCE_AT + RSCH_INFLUENCE_SIZE <= 0x8a490u && RSCH_AGENTS_AT >= 0x8a490u + 0x40u);
        for (unsigned k = 1; k <= 3; k++) {
            memset(test_rsch_players[k] + RSCH_INFLUENCE_AT, (int)(k * 0x11), RSCH_AGENTS_AT + RSCH_AGENTS_SIZE - RSCH_INFLUENCE_AT);
        }
        rsch_diplomacy = 0;
        rsch_slot_enter(3);
        assert(rsch_open == 3 && p3[RSCH_INFLUENCE_AT] == 0x33 && p3[RSCH_AGENTS_AT] == 0x33);
        rsch_slot_leave(3);
        rsch_diplomacy = 1;
        rsch_slot_enter(3);
        assert(rsch_open == 3 && p3[RSCH_INFLUENCE_AT] == 0x11 && p3[RSCH_AGENTS_AT + RSCH_AGENTS_SIZE - 1] == 0x11 &&
               p1[RSCH_AGENTS_AT] == 0x33 && p3[0x8a490] == 0x33 && p1[0x8a490 + 0x3f] == 0x11 && p2[RSCH_AGENTS_AT] == 0x22);
        memcpy(p3 + RSCH_INFLUENCE_AT, &fifty, sizeof(fifty));
        memset(p3 + RSCH_AGENTS_AT, 0x44, RSCH_AGENTS_SIZE); /* one more agent: a new vector header */
        rsch_slot_leave(3);
        memcpy(&influence, p1 + RSCH_INFLUENCE_AT, sizeof(influence));
        assert(!rsch_open && influence == 50 && p1[RSCH_AGENTS_AT] == 0x44 && p3[RSCH_AGENTS_AT] == 0x33);
        rsch_view_enter(2);
        assert(rsch_open == 2 && p1[RSCH_INFLUENCE_AT] == 0x22 && p1[RSCH_AGENTS_AT] == 0x22 && p2[RSCH_AGENTS_AT] == 0x44);
        rsch_view_leave(2);
        assert(!rsch_open && p1[RSCH_AGENTS_AT] == 0x44 && p2[RSCH_AGENTS_AT] == 0x22);
        rsch_diplomacy = 0;
        {
            const int a = rsch_armed;
            rsch_armed = 0;
            assert(!rsch_diplomacy_arm() && !strcmp(rsch_diplomacy_why, "library_off"));
            rsch_armed = a;
        }
        rsch_open = 3;
        assert(!rsch_diplomacy_arm() && !strcmp(rsch_diplomacy_why, "open"));
        rsch_open = 0;
        assert(rsch_status(row, sizeof(row)) && strstr(row, " diplomacy=open "));
        rsch_diplomacy = was;
        rsch_diplomacy_why = "off";
        for (unsigned k = 1; k <= 3; k++) {
            memset(test_rsch_players[k] + RSCH_INFLUENCE_AT, 0, RSCH_AGENTS_AT + RSCH_AGENTS_SIZE - RSCH_INFLUENCE_AT);
        }
    }

    rsch_armed = armed;
    rsch_open = 0;
    rsch_pending = 0;
    memset(rsch_kind, 0, sizeof(rsch_kind));
    rsch_player = player;
    rsch_faction = faction;
    rsch_canonical = canonical;
    ui_thread = thread;
    rsch_scope_enter = scope_enter;
    rsch_scope_leave = scope_leave;
}
