/* X4's HUD events for a player 2..N (presentation/ui/hud_events.h) on the mapped X4.exe: the pins (a changed byte refuses), the
 * controller's class and slot, X4's own raise and queue run with a controller of the test's (slots 2, 3 and 8: the name in
 * the queue with its named flag set), MD's way of the same call (no flag), and the refusals: client 1, a kind out of range,
 * another thread, no controller, another class, a UI that takes no events. The queue's lock is the image's import: it is
 * pointed at the test's own for the run. Not shown here: that the scripts take the event (a live run). */
static int thudev_own = 2;
static unsigned char *thudev_controller_at;
static int thudev_own_slot(void) {
    return thudev_own;
}
static void *thudev_get(void) {
    return thudev_controller_at;
}
static unsigned thudev_locks;
static void thudev_lock(void *at) {
    (void)at;
    ++thudev_locks;
}
/* std::string::assign(this, text, length) as the queue calls it (0x975a0), for names over 15 characters too. */
static void *thudev_assign(unsigned char *string, const char *text, size_t length) {
    static char kept[8][64];
    static unsigned next;
    char *to = kept[next++ % 8];
    assert(length < 64);
    memcpy(to, text, length);
    to[length] = 0;
    memcpy(string, &to, 8);
    memcpy(string + 0x10, &length, 8);
    {
        size_t capacity = 63;
        memcpy(string + 0x18, &capacity, 8);
    }
    return string;
}
/* the active mission: X4's functions, the manager and the scope as the test's */
static unsigned char thudev_manager[0x100], thudev_event[HUDEV_HINT_SIZE];
static unsigned thudev_infos, thudev_posts, thudev_scopes, thudev_open;
static int thudev_can_enter = 1, thudev_heap = 1;
static uint64_t thudev_k_mission; /* slot k's active mission, in its scope */
static void thudev_info(void *m, unsigned char a, unsigned char b) {
    assert(m == thudev_manager && !a && !b);
    ++thudev_infos;
}
static void *thudev_allocate(size_t n, uintptr_t a, uintptr_t b, uintptr_t c, unsigned align) {
    (void)a;
    (void)b;
    (void)c;
    assert(n == HUDEV_HINT_SIZE && align == 16);
    memset(thudev_event, 0xaa, sizeof(thudev_event));
    return thudev_heap ? thudev_event : NULL;
}
static void thudev_post(void *source, void *event, double time, unsigned char immediate) {
    uint64_t id;
    void *vtable = X4P(HUDEV_HINT);
    assert(source == thudev_manager && event == thudev_event && time == 12.5 && immediate == 1);
    memcpy(&id, thudev_event + HUDEV_HINT_MISSION, 8);
    assert(!memcmp(thudev_event, &vtable, 8) &&
           !memcmp(thudev_event + 8, "\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", 16));
    assert(id == (thudev_open ? thudev_k_mission : 0x51u) && thudev_open == (unsigned)(thudev_own >= 2));
    ++thudev_posts;
}
static int thudev_now(double *now) {
    *now = 12.5;
    return 1;
}
static unsigned char *thudev_mission_manager(void) {
    return thudev_manager;
}
static int thudev_enter(void) {
    if (!thudev_can_enter) {
        return 0;
    }
    memcpy(thudev_manager + MPP_MGR_ACTIVE, &thudev_k_mission, 8);
    thudev_open = 1;
    ++thudev_scopes;
    return 1;
}
static void thudev_leave(void) {
    const uint64_t one = 0x51;
    assert(thudev_open);
    thudev_open = 0;
    memcpy(thudev_manager + MPP_MGR_ACTIVE, &one, 8);
}
static void test_hud_mission(void) {
    static const hudev_mission_fns fns = {thudev_info, thudev_allocate,        thudev_post,
                                          thudev_now,  thudev_mission_manager, thudev_enter,
                                          thudev_leave};
    const uint64_t one = 0x51;
    void *type = X4P(HUDEV_HINT_TYPE);
    const unsigned scope = pstk_scope_slot;
    memcpy(thudev_manager + MPP_MGR_ACTIVE, &one, 8);
    memcpy(X4P(HUDEV_HINT) + 8, &type, 8);
    for (unsigned i = 0; i < HUDEV_MISSION_PIN_COUNT; i++) {
        X4P(hudev_mission_pins_list[i].rva)[hudev_mission_pins_list[i].size - 1u] ^= 1;
        hudev_mission_checked = 0;
        assert(!hudev_mission_pins());
        X4P(hudev_mission_pins_list[i].rva)[hudev_mission_pins_list[i].size - 1u] ^= 1;
    }
    memset(X4P(HUDEV_HINT) + 8, 0, 8);
    hudev_mission_checked = 0;
    assert(!hudev_mission_pins());
    memcpy(X4P(HUDEV_HINT) + 8, &type, 8);
    hudev_mission_checked = 0;
    assert(hudev_mission_pins());
    hudev_mission_test = &fns;
    pstk_scope_slot = 0;
    /* client 1: X4's own mission, no scope; slots 2, 3 and 8: their own in their scope, or none */
    const int slots[4] = {1, 2, 3, 8};
    for (unsigned i = 0; i < 4; i++) {
        thudev_own = slots[i];
        thudev_k_mission = i == 2 ? 0 : 0x60u + i;
        assert(hudev_mission() && hudev_missions == i + 1 && thudev_infos == i + 1 && thudev_posts == i + 1 &&
               thudev_scopes == i && !thudev_open);
        assert(hudev_mission_shown == (i ? thudev_k_mission : 0x51u) &&
               !memcmp(thudev_manager + MPP_MGR_ACTIVE, &one, 8));
    }
    /* refused: no scope of its own now, inside a scope, another thread, no memory (its scope closes) */
    thudev_can_enter = 0;
    assert(!hudev_mission() && !strcmp(hudev_why, "present") && thudev_infos == 4);
    thudev_can_enter = 1;
    pstk_scope_slot = 2;
    assert(!hudev_mission() && !strcmp(hudev_why, "scope"));
    pstk_scope_slot = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!hudev_mission() && !strcmp(hudev_why, "thread"));
    ui_thread = GetCurrentThreadId();
    thudev_heap = 0;
    assert(!hudev_mission() && !strcmp(hudev_why, "allocate") && !thudev_open);
    thudev_heap = 1;
    assert(hudev_missions == 4 && thudev_posts == 4);
    pstk_scope_slot = scope;
    hudev_mission_test = NULL;
    hudev_mission_checked = hudev_mission_ok = 0;
    hudev_missions = hudev_mission_shown = 0;
    thudev_own = 2;
}
/* The radar, off and on: X4's own function of the controller's slot 77, stood in for here; no event goes into the queue. */
/* Another player's new objective (hud_events/c_kept_news.h): X4's two Dispatch functions as patched, called as
 * X4's event source calls them, with a listener of the test's, its stack arguments included. */
static unsigned thudev_news_taken;
static unsigned char thudev_news_entries[2][UIMIS_MISSION_SIZE];
static void thudev_news_listener(void *listener, void *source, double time, uint64_t fourth, int fifth,
                                 int sixth) {
    (void)fourth;
    assert(listener && source == thudev_manager && time == 12.5 && fifth == 5 && sixth == 6);
    ++thudev_news_taken;
}
typedef void (*thudev_dispatch)(void *event, void *listener, void *source, double time, int fifth, int sixth);
static unsigned thudev_news_slot(void) {
    return (unsigned)thudev_own;
}
/* One event to the listener; 1 it got it. `active`: the mission that stands in X4's manager. */
static int thudev_news(unsigned rva, unsigned scope, uint64_t active) {
    static void *table[0x760 / 8];
    void *listener[1] = {table};
    const unsigned before = thudev_news_taken;
    table[0x750 / 8] = table[0x758 / 8] = NULL;
    table[(rva == HUDEV_NEWS_INFO ? 0x758 : 0x750) / 8] = (void *)thudev_news_listener;
    memcpy(thudev_manager + MPP_MGR_ACTIVE, &active, 8);
    pstk_scope_slot = scope;
    ((thudev_dispatch)(void *)X4P(rva))(thudev_event, listener, thudev_manager, 12.5, 5, 6);
    pstk_scope_slot = 0;
    return (int)(thudev_news_taken - before);
}
static void test_hud_news(void) {
    const uint64_t first = 0x51, mine = 0x62;
    unsigned char *const entries = thudev_news_entries[0], *const end = entries + sizeof(thudev_news_entries);
    unsigned char *const objective = thudev_news_entries[1] + 0x20;
    unsigned char before[2][8];
    const int armed = mpp_armed, own = thudev_own, a1 = mpp_a1_known;
    const unsigned scope = pstk_scope_slot;
    const uint64_t active1 = mpp_active[1], active2 = mpp_active[2];
    char row[1024];
    memset(thudev_news_entries, 0, sizeof(thudev_news_entries));
    memcpy(entries, &first, 8);
    memcpy(entries + UIMIS_MISSION_SIZE, &mine, 8);
    memcpy(thudev_manager + UIMIS_MISSIONS, &entries, 8);
    memcpy(thudev_manager + UIMIS_MISSIONS + 8, &end, 8);
    memcpy(before[0], X4P(HUDEV_NEWS_INFO), 8);
    memcpy(before[1], X4P(HUDEV_NEWS_BAR), 8);
    hudev_news.manager_test = thudev_manager;
    mpp_local_slot_test = thudev_news_slot;
    mpp_armed = 1;
    mpp_a1_known = 1;
    mpp_active[1] = first;
    mpp_active[2] = mine;
    thudev_own = 2;
    assert(hudev_news_install() && X4P(HUDEV_NEWS_INFO)[0] == 0xe9 && X4P(HUDEV_NEWS_BAR)[0] == 0xe9);
    /* the very first of a session is player 1's */
    assert(!thudev_news(HUDEV_NEWS_INFO, 0, first) && hudev_news.held == 1);
    pres_open = 1; /* the gate's own post at the window's start */
    assert(thudev_news(HUDEV_NEWS_INFO, 0, mine));
    pres_open = 0;
    /* player 1's, then player 3's */
    assert(!thudev_news(HUDEV_NEWS_INFO, 0, first) && !thudev_news(HUDEV_NEWS_BAR, 0, first));
    assert(!thudev_news(HUDEV_NEWS_INFO, 3, 0x73) && hudev_news.held == 4);
    *objective = 7; /* player 2's own mission changed and nobody said so: another player's event brings it */
    assert(thudev_news(HUDEV_NEWS_INFO, 3, 0x73) && !thudev_news(HUDEV_NEWS_INFO, 3, 0x73));
    assert(hudev_news.changed == 1);
    *objective = 8; /* the own objective, in the own scripts */
    assert(thudev_news(HUDEV_NEWS_INFO, 2, mine) && thudev_news(HUDEV_NEWS_BAR, 2, mine));
    assert(thudev_news(HUDEV_NEWS_INFO, 2, mine)); /* the own one again: as X4 has it */
    assert(!thudev_news(HUDEV_NEWS_BAR, 0, first) && hudev_news.held == 6 && hudev_news.passed == 4);
    mpp_a1_open = mpp_a1_guidance = 1; /* the own plotted course */
    assert(thudev_news(HUDEV_NEWS_INFO, 0, mine));
    mpp_a1_open = mpp_a1_guidance = 0;
    assert(hudev_news_status(row, sizeof(row)) > 0 && strstr(row, " waypoint="));
    assert(strstr(row, " news=1/5/6/1/-"));
    thudev_own = 1; /* player 1's client: the same the other way round */
    assert(thudev_news(HUDEV_NEWS_INFO, 0, first) && !thudev_news(HUDEV_NEWS_INFO, 2, mine));
    mpp_armed = 0; /* missions not per player: X4's own rule */
    assert(thudev_news(HUDEV_NEWS_INFO, 2, mine) && hudev_news.passed == 6 && hudev_news.held == 7);
    mpp_armed = 1;
    hudev_news_restore();
    assert(!memcmp(before[0], X4P(HUDEV_NEWS_INFO), 8) && !memcmp(before[1], X4P(HUDEV_NEWS_BAR), 8));
    assert(thudev_news(HUDEV_NEWS_INFO, 2, mine) && hudev_news.passed == 6 && !strcmp(hudev_news.why, "off"));
    mpp_armed = armed;
    mpp_a1_known = a1;
    mpp_active[1] = active1;
    mpp_active[2] = active2;
    mpp_local_slot_test = NULL;
    hudev_news.manager_test = NULL;
    pstk_scope_slot = scope;
    thudev_own = own;
    printf("HUD events: another player's new objective is not announced, the own one is; tests PASS\n");
}

static unsigned thudev_radar_calls;
static unsigned char thudev_radar_on[2];
static void thudev_radar(void *controller, unsigned char on) {
    assert(controller == thudev_controller_at && thudev_radar_calls < 2);
    thudev_radar_on[thudev_radar_calls++] = on;
}
static void test_hud_radar(void) {
    static const unsigned char jmp[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *tell = X4P(HUDEV_RADAR_TELL), *stand_in = (void *)thudev_radar, *other = X4P(HUDEV_RAISE);
    const unsigned locks = thudev_locks;
    memcpy(tell, jmp, 6);
    memcpy((unsigned char *)tell + 6, &stand_in, 8);
    memcpy(X4P(HUDEV_VTABLE) + HUDEV_RADAR_SLOT, &tell, 8);
    const int slots[4] = {1, 2, 3, 8};
    for (unsigned i = 0; i < 4; i++) {
        thudev_own = slots[i];
        thudev_radar_calls = 0;
        assert(hudev_raise(HUDEV_RADAR) && thudev_radar_calls == 2 && !thudev_radar_on[0] && thudev_radar_on[1] == 1);
    }
    assert(hudev_raised[HUDEV_RADAR] == 4 && thudev_locks == locks);
    /* refused: no slot, another function in the slot */
    thudev_own = 0;
    assert(!hudev_raise(HUDEV_RADAR) && !strcmp(hudev_why, "slot"));
    thudev_own = 2;
    memcpy(X4P(HUDEV_VTABLE) + HUDEV_RADAR_SLOT, &other, 8);
    assert(!hudev_raise(HUDEV_RADAR) && !strcmp(hudev_why, "radar") && thudev_radar_calls == 2);
    memcpy(X4P(HUDEV_VTABLE) + HUDEV_RADAR_SLOT, &tell, 8);
}
static void test_hud_events_native_image(const char *path) {
    unsigned char *const prior = image, *const prior_base = pnat_base;
    const DWORD prior_ui = ui_thread;
    static unsigned char controller[0x40], manager[0x400], queue[16][0x50];
    char status[128];
    image = test_pmath_map(path);
    pnat_base = image;
    ui_thread = GetCurrentThreadId();
    hudev_checked = 0;
    hudev_ok = 0;
    hudev_refused = 0;
    memset(hudev_raised, 0, sizeof(hudev_raised));
    hudev_own_slot_test = thudev_own_slot;
    assert(hudev_pins());
    for (unsigned i = 0; i < HUDEV_PIN_COUNT; i++) {
        X4P(hudev_pins_list[i].rva)[hudev_pins_list[i].size - 1u] ^= 1;
        hudev_checked = 0;
        assert(!hudev_pins());
        X4P(hudev_pins_list[i].rva)[hudev_pins_list[i].size - 1u] ^= 1;
    }
    hudev_checked = 0;
    assert(hudev_pins());
    {
        int32_t rel;
        memcpy(&rel, X4P(0xb41b06u), 4);
        assert(X4P(0xb41b05u)[0] == 0xe8 && X4REL(0xb41b0au, rel) == 0xb39a50u);
        memcpy(&rel, X4P(0xb384e5u), 4);
        assert(X4P(0xb384e4u)[0] == 0xe8 && X4REL(0xb384e9u, rel) == 0xb39970u);
    }
    /* the queue's imports (Enter/LeaveCriticalSection) and std::string::assign, for this run */
    {
        void *lock = (void *)thudev_lock;
        const unsigned calls[2] = {0xb39aadu, 0xb39b35u};
        for (unsigned i = 0; i < 2; i++) {
            int32_t rel;
            memcpy(&rel, X4P(calls[i] + 2u), 4);
            unsigned char *cell = X4P(calls[i]) + 6 + rel;
            assert(X4P(calls[i])[0] == 0xff && X4P(calls[i])[1] == 0x15);
            memcpy(cell, &lock, 8);
        }
        static const unsigned char jmp[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *assign = (void *)thudev_assign;
        memcpy(X4P(0x975a0u), jmp, 6);
        memcpy(X4P(0x975a0u) + 6, &assign, 8);
    }
    hudev_controller_test = thudev_get;
    thudev_controller_at = controller;
    {
        void *vtable = X4P(HUDEV_VTABLE), *raise = X4P(HUDEV_RAISE), *m = manager;
        unsigned char *b = queue[0], *e = queue[0] + sizeof(queue);
        memcpy(controller, &vtable, 8);
        memcpy(controller + 0x18, &m, 8);
        memcpy(X4P(HUDEV_VTABLE) + HUDEV_RAISE_SLOT, &raise, 8);
        manager[0x3f0] = 1;
        memcpy(manager + 0x378, &b, 8);
        memcpy(manager + 0x380, &b, 8);
        memcpy(manager + 0x388, &e, 8);
    }
    const int slots[3] = {2, 3, 8};
    unsigned at = 0;
    for (unsigned i = 0; i < 3; i++) {
        thudev_own = slots[i];
        for (int kind = HUDEV_WEAPONS; kind <= HUDEV_SHIP; kind++, at++) {
            assert(hudev_raise(kind));
            const char *text;
            size_t length;
            unsigned char *end;
            memcpy(&text, queue[at], 8);
            memcpy(&length, queue[at] + 0x10, 8);
            memcpy(&end, manager + 0x380, 8);
            assert(end == queue[at + 1] && length == strlen(hudev_names[kind]) &&
                   !memcmp(text, hudev_names[kind], length + 1));
            assert(queue[at][0x20] == 1 && queue[at][0x21] == 0); /* by its own name, no argument */
        }
    }
    assert(hudev_raised[HUDEV_WEAPONS] == 3 && hudev_raised[HUDEV_SHIP] == 3 && thudev_locks == 12);
    /* Flight control HUD fallback events: flightControlStarted / flightControlStopped with named=1. */
    thudev_own = 2;
    for (int kind = HUDEV_FLIGHT_STARTED; kind <= HUDEV_FLIGHT_STOPPED; kind++, at++) {
        assert(hudev_raise(kind));
        const char *text;
        size_t length;
        unsigned char *end;
        memcpy(&text, queue[at], 8);
        memcpy(&length, queue[at] + 0x10, 8);
        memcpy(&end, manager + 0x380, 8);
        assert(end == queue[at + 1] && length == strlen(hudev_names[kind]) &&
               !memcmp(text, hudev_names[kind], length + 1));
        assert(queue[at][0x20] == 1 && queue[at][0x21] == 0);
    }
    assert(hudev_raised[HUDEV_FLIGHT_STARTED] == 1 && hudev_raised[HUDEV_FLIGHT_STOPPED] == 1 &&
           thudev_locks == 16);
    /* MD's raise_lua_event: the same queue without the flag, the menus' genericEvent */
    {
        const hudev_view name = {"teleportSucceeded", 17};
        assert(((hudev_raise_fn)(void *)X4P(HUDEV_RAISE))(controller, &name, 0) == 1 && queue[at][0x20] == 0);
        ++at;
    }
    test_hud_radar();
    uint64_t refused = 2;
    thudev_own = 1;
    assert(!hudev_raise(HUDEV_SHIP) && !strcmp(hudev_why, "slot") && hudev_refused == ++refused);
    thudev_own = (int)PILOT_SLOTS + 1;
    assert(!hudev_raise(HUDEV_SHIP) && hudev_refused == ++refused);
    thudev_own = 2;
    assert(!hudev_raise(0) && !hudev_raise(HUDEV_KINDS) && !hudev_raise(-1) && !strcmp(hudev_why, "kind"));
    refused += 3;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!hudev_raise(HUDEV_SHIP) && !strcmp(hudev_why, "thread"));
    ui_thread = GetCurrentThreadId();
    ++refused;
    thudev_controller_at = NULL;
    assert(!hudev_raise(HUDEV_SHIP) && !strcmp(hudev_why, "controller"));
    thudev_controller_at = controller;
    ++refused;
    {
        void *vtable = X4P(HUDEV_VTABLE) + 8;
        memcpy(controller, &vtable, 8);
        assert(!hudev_raise(HUDEV_SHIP) && !strcmp(hudev_why, "controller"));
        vtable = X4P(HUDEV_VTABLE);
        memcpy(controller, &vtable, 8);
        ++refused;
    }
    manager[0x3f0] = 0;
    assert(!hudev_raise(HUDEV_SHIP) && !strcmp(hudev_why, "ui"));
    manager[0x3f0] = 1;
    ++refused;
    assert(hudev_refused == refused && hudev_status(status, sizeof(status)) > 0 &&
           strstr(status, "weapons=3 ship=3 radar=4 mission=0:0 refused=11 why=ui"));
    test_hud_mission();
    test_hud_news();
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    ui_thread = prior_ui;
    hudev_checked = 0;
    hudev_ok = 0;
    hudev_why = "-";
    hudev_refused = 0;
    memset(hudev_raised, 0, sizeof(hudev_raised));
    hudev_own_slot_test = NULL;
    hudev_controller_test = NULL;
    thudev_locks = 0;
    printf("HUD events: X4's own queue with the named flag for slots 2, 3 and 8, the pins, the refusals; tests PASS\n");
}
