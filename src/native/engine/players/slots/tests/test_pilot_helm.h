/* The ship's NPC pilot at the seats of slots 2..N (players/slots/pilot_helm.h): X4's side faked (the seat's occupant, the
 * aipilot post, the teleport's and the click's tests, the parameter table, the value, the signal event, SMem::Allocate,
 * PostEvent), every slot from 2 to 8 in its own scope. Covered: arming and its refusals; a seat at the controls sends the
 * NPC in the seat away, else an aipilot at work, else nobody (kept); a joiner's rebuild and the board post nothing; a
 * sit-down on an occupied seat keeps the slot on foot and sends the NPC away (or is refused by a critical order or the
 * other post, nothing posted), a sit-down beside an aipilot at work sits and sends it away; a stand-up from the pilot
 * position sends the aipilot back, from anywhere else or without one nothing; every signal posted only at the flush,
 * outside every scope, immediate, at the game time, with X4's own parameter names; an NPC gone before the flush; the
 * digest the same for the same steps; stop 225 for each why; the status text. The image test checks the pins on the
 * relocated image and the facts the module reads in X4's code. */
static __attribute__((aligned(16))) unsigned char test_phelm_ships[PILOT_SLOTS + 1][0x600],
        test_phelm_npcs[4][0x100], test_phelm_players[PILOT_SLOTS + 1][0x7000],
        test_phelm_region[0x6d00000 / 0x1000], test_phelm_pool[8][0x40], test_phelm_orders[2][0x200];
static unsigned char
        *test_phelm_base; /* a fake image region: the configuration pointer, the pilot position */
static void *test_phelm_ship_vt[0x1200 / 8], *test_phelm_npc_vt[0x1200 / 8];
static unsigned char *test_phelm_seated, *test_phelm_aipilot; /* what 456160 and 44f380 answer */
static unsigned char *test_phelm_bridge_seated; /* what 771600 answers for a slot's bridge */
static __attribute__((aligned(16))) unsigned char test_phelm_bridges[PILOT_SLOTS + 1][0x100];
static void *test_phelm_bridge_vt[0x1200 / 8];
static unsigned test_phelm_room_asks;
static unsigned char test_phelm_working, test_phelm_other; /* what 44f2d0 and 44f710 answer */
static int test_phelm_no_param, test_phelm_no_memory;
static unsigned test_phelm_allocs;
static const char test_phelm_leave_value[] = "v:npc__leave_post",
                  test_phelm_return_value[] = "v:npc__return_to_post";
static const void *test_phelm_value_at[2] = {test_phelm_leave_value, test_phelm_return_value};
typedef struct {
    void *target;
    const char *value;
    double time;
    unsigned char immediate;
    unsigned scope;
} test_phelm_row;
static test_phelm_row test_phelm_rows[16];
static unsigned test_phelm_count;
static unsigned char test_phelm_ship_is(void *self, int cls) {
    (void)self;
    return cls == PHELM_SHIP_CLASS || cls == 0x70;
}
static unsigned char test_phelm_npc_is(void *self, int cls) {
    (void)self;
    return cls == PHELM_NPC_CLASS || cls == 0x2c;
}
static unsigned char test_phelm_bridge_is(void *self, int cls) {
    (void)self;
    return cls == PHELM_ROOM_CLASS || cls == 0x19;
}
static unsigned test_phelm_slot_of(void *ship) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (ship == test_phelm_ships[k]) {
            return k;
        }
    }
    assert(0);
    return 0;
}
static int test_phelm_asking; /* phelm_ask: a click is recorded outside every scope, and nothing but read */
static int test_phelm_scope_ok(void *ship) {
    return test_phelm_asking ? !pstk_scope_slot : pstk_scope_slot == test_phelm_slot_of(ship);
}
static void **test_phelm_occupant(void *ship, void **out, int type) {
    assert(type == PHELM_PILOT_TYPE && test_phelm_scope_ok(ship));
    *out = test_phelm_seated;
    return out;
}
static void **test_phelm_room_occupant(void *room, void **out, int type) {
    unsigned k = 0;
    for (unsigned j = 2; j <= PILOT_SLOTS; j++) {
        if (room == test_phelm_bridges[j]) {
            k = j;
        }
    }
    assert(k && type == PHELM_PILOT_TYPE && pstk_scope_slot == k);
    ++test_phelm_room_asks;
    *out = test_phelm_bridge_seated;
    return out;
}
static void **test_phelm_aipilot_of(void *ship, void **out) {
    assert(test_phelm_scope_ok(ship));
    *out = test_phelm_aipilot;
    return out;
}
static unsigned char test_phelm_at_work(void *ship) {
    assert(test_phelm_scope_ok(ship));
    return test_phelm_working;
}
static unsigned char test_phelm_other_post(void *ship) {
    assert(test_phelm_scope_ok(ship));
    return test_phelm_other;
}
/* 622980: the category in its own buffer (15 characters), the name a text elsewhere (capacity 0x1f), as X4 builds both. */
static void **test_phelm_param(void *table, const void *category, const void *name) {
    unsigned char *config = NULL;
    memcpy(&config, test_phelm_base + PHELM_CONFIG, 8);
    assert(table == config + PHELM_PARAMS);
    const unsigned char *c = category, *n = name;
    uint64_t size = 0, capacity = 0;
    const char *text = NULL;
    memcpy(&size, c + 0x10, 8);
    memcpy(&capacity, c + 0x18, 8);
    assert(size == 15 && capacity == 15 && !memcmp(c, "npcstatemachine", 15));
    memcpy(&text, n, 8);
    memcpy(&size, n + 0x10, 8);
    memcpy(&capacity, n + 0x18, 8);
    assert(capacity == 0x1f && size == strlen(text));
    if (test_phelm_no_param) {
        return NULL;
    }
    if (!strcmp(text, "signal_leavechair")) {
        return (void **)&test_phelm_value_at[0];
    }
    if (!strcmp(text, "signal_pilotreturntochair")) {
        return (void **)&test_phelm_value_at[1];
    }
    return NULL;
}
static void **test_phelm_value(void **out, const void *value) {
    *out = (void *)value;
    return out;
}
static void *test_phelm_signal(void *event, void **param, void **second, void **third) {
    assert(!*second && !*third);
    memcpy(event, param, 8);
    *param = NULL;
    return event;
}
static void *test_phelm_allocate(size_t size, uintptr_t a, uintptr_t b, uintptr_t c, unsigned alignment) {
    (void)a;
    (void)b;
    (void)c;
    assert(size == PHELM_EVENT_SIZE && alignment == 0x10);
    if (test_phelm_no_memory) {
        return NULL;
    }
    void *at = test_phelm_pool[test_phelm_allocs++ % 8];
    memset(at, 0, 0x40);
    return at;
}
static void test_phelm_post(void *target, void *event, double time, unsigned char immediate) {
    assert(test_phelm_count < 16);
    test_phelm_row *r = &test_phelm_rows[test_phelm_count++];
    r->target = target;
    memcpy(&r->value, event, 8);
    r->time = time;
    r->immediate = immediate;
    r->scope = pstk_scope_slot;
}
static int test_phelm_time(double *out) {
    *out = 250.0;
    return 1;
}
static const phelm_fns test_phelm_fns = {test_phelm_occupant, test_phelm_room_occupant, test_phelm_aipilot_of,
                                         test_phelm_at_work,  test_phelm_other_post,    test_phelm_param,
                                         test_phelm_value,    test_phelm_signal,        test_phelm_allocate,
                                         test_phelm_post};
static void test_phelm_reset_failure(void) {
    phelm_failed = 0;
    phelm_why = "-";
    phelm_stage = "live";
    pnat_failed = 0;
    pnat_fail_stage = NULL;
}
/* The slot's seat in its scope, then its flush outside (as pslot_seat_ship and pslot_replay order them). */
static int test_phelm_scoped(unsigned k, int what) {
    int answer = 1;
    pstk_scope_slot = k;
    if (what == 0) {
        phelm_seat(k);
    } else if (what == 1) {
        answer = phelm_sit(k, 0);
    } else {
        phelm_stand(k);
    }
    pstk_scope_slot = 0;
    return answer;
}
/* ---- Two PCs, two worlds (sector loading on) ---- */

static void test_phelm_world(int world) {
    test_phelm_seated = world == PHELM_FREE ? NULL : test_phelm_npcs[0];
    test_phelm_other = world == PHELM_REFUSES;
    test_phelm_aipilot = NULL;
    test_phelm_working = 0;
}
static int test_phelm_asked(unsigned char *ship) {
    test_phelm_asking = 1;
    const int seat = phelm_ask(ship, ship);
    test_phelm_asking = 0;
    return seat;
}
/* X4's click as far as the seat goes: its check through the action's vtable, the occupant by the action's type. */
static struct {
    int world, seated, left;
    unsigned char *container;
} test_phelm_click;
static unsigned char test_phelm_click_perform(void *container, unsigned index) {
    unsigned char **actions = NULL, *action = NULL;
    void **vtable = NULL;
    int type = 0;
    assert(index == 3);
    memcpy(&actions, (unsigned char *)container + 0x10, 8);
    action = actions[index];
    memcpy(&vtable, action, 8);
    if (!((unsigned char (*)(void *, void *))vtable[1])(action, NULL)) {
        return 0;
    }
    memcpy(&type, action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, 4);
    if (type == PHELM_PILOT_TYPE && test_phelm_click.world != PHELM_FREE) {
        test_phelm_click.left += test_phelm_click.world == PHELM_TAKEN;
        return test_phelm_click.world == PHELM_TAKEN;
    }
    ++test_phelm_click.seated;
    return 1;
}
static unsigned char test_phelm_click_export(const uics_slot_arg *slot, uint32_t index) {
    (void)slot;
    return uics_perform_multi(test_phelm_click.container, index);
}
/* The ship's NPC pilot is in its seat on one PC and on its way on the other: every PC carries out what the PC of the
 * player who clicked had, for slots 2..N (GET_UP's value) and for player 1 (the click's event). */
static void test_phelm_two_worlds(void) {
    unsigned char *const ship = test_phelm_ships[4];
    const LONG64 told_was = phelm_told, apart_was = phelm_apart;
    const unsigned slot_was = pstk_capture_slot;
    const int talk_was = cvo_talk_local_test, pilot_was = uics_pilot_position_test,
              seen_was = uics_seen_position;
    char text[1024];
    int pilot = 0;
    memcpy(&pilot, test_phelm_base + PSLOT_PILOT_POSITION, 4);
    assert(phelm_status(text, sizeof(text)) > 0 && !strstr(text, " helm_told=") && !told_was && !apart_was);
    /* What a PC finds. */
    for (int world = PHELM_FREE; world <= PHELM_REFUSES; world++) {
        test_phelm_world(world);
        assert(test_phelm_asked(ship) == world);
    }
    assert(!phelm_ask(NULL, NULL));
    phelm_armed = 0;
    assert(!phelm_ask(ship, ship));
    phelm_armed = 1;
    /* Told: the player sits, or stays on foot at a refusal, whatever this PC's world is. The NPC here is told to leave. */
    for (int world = PHELM_FREE; world <= PHELM_REFUSES; world++) {
        for (int told = PHELM_FREE; told <= PHELM_REFUSES; told++) {
            const LONG64 apart = phelm_apart, first = phelms[4].first, refused = phelms[4].refused;
            test_phelm_world(world);
            test_phelm_count = 0;
            pstk_scope_slot = 4;
            assert(phelm_sit(4, told) == (told != PHELM_REFUSES));
            pstk_scope_slot = 0;
            assert(phelm_flush(4) &&
                   test_phelm_count == (unsigned)(world != PHELM_FREE && told != PHELM_REFUSES));
            assert(phelm_apart == apart + (told != world) &&
                   phelms[4].first == first + (told == PHELM_TAKEN) &&
                   phelms[4].refused == refused + (told == PHELM_REFUSES));
        }
    }
    assert(phelm_told == 9 && phelm_apart == 6 && phelm_status(text, sizeof(text)) > 0 &&
           strstr(text, " helm_told=9/6"));
    /* The value of slot 4's click: sector loading off, or another seat, the position as ever. */
    pstk_capture_slot = 4;
    uics_pilot_position_test = 0;
    test_phelm_asking = 1;
    test_phelm_world(PHELM_TAKEN);
    cvo_talk_local_test = 0;
    assert(!uics_seat_word(0, 0) && uics_seat_word(pilot, 0) == (uint32_t)pilot + 1u);
    cvo_talk_local_test = 1;
    assert(uics_seat_word(0, 0) == PFOOT_SEAT_TOLD + PHELM_TAKEN &&
           uics_seat_word(pilot, 0) == PFOOT_SEAT_TOLD + PHELM_TAKEN &&
           uics_seat_word(pilot + 7, 0) == (uint32_t)pilot + 8u);
    test_phelm_world(PHELM_FREE);
    assert(uics_seat_word(pilot, 0) == PFOOT_SEAT_TOLD + PHELM_FREE);
    test_phelm_asking = 0;
    /* ...and out of the value again: on foot as told, although the seat is free here. */
    {
        const pfslot_slot was = pfslots[4];
        const LONG64 refused = phelms[4].refused, posts = pfslot_post_sits, clicks = pfslot_seat_clicks;
        pfslots[4].walking = 1;
        pstk_scope_slot = 4;
        assert(pfslot_get_up(4, 1.0, PFOOT_SEAT_CLICK | (PFOOT_SEAT_TOLD + PHELM_REFUSES) << 8) &&
               phelms[4].refused == refused + 1 && pfslots[4].walking);
        pstk_scope_slot = 0;
        assert(phelm_flush(4) && pfslot_post_sits == posts);
        pfslots[4] = was;
        pfslot_seat_clicks = clicks;
    }
    /* Player 1: the event's action byte, then X4's click in each world. Told 0 is also sector loading off. */
    {
        static _Alignas(16) unsigned char container[0x40], action[0x20];
        unsigned char *actions[4] = {NULL, NULL, NULL, action};
        void *at = actions, *end = actions + 4;
        void **const vtable = (void **)(void *)(test_phelm_base + UICS_CLASS_CONTROL);
        const uics_export_fn export_was = uics_export_test;
        const uics_perform_fn perform_was = uics_perform_test[1];
        const int pinned = uics_seat_pinned;
        const LONG64 forced = uics_seat_forced, plain = uics_seat_plain;
        int type = PHELM_PILOT_TYPE;
        uics_seen_position = pilot;
        test_phelm_asking = 1;
        test_phelm_world(PHELM_TAKEN);
        assert(uics_seat_tell(UICS_CLASS_CONTROL, 3, ship) == (3u | (unsigned)PHELM_TAKEN << 6) &&
               uics_seat_tell(UICS_CLASS_CONTROL, UICS_SEAT_ACTIONS, ship) == 256u &&
               uics_seat_tell(UICS_CLASS_AIRLOCK, 200, ship) == 200u);
        uics_seen_position = pilot + 7;
        assert(uics_seat_tell(UICS_CLASS_CONTROL, 3, ship) == 3u); /* another seat */
        cvo_talk_local_test = 0;
        assert(uics_seat_tell(UICS_CLASS_CONTROL, 200, ship) == 200u &&
               uics_seat_heard(UICS_CLASS_CONTROL, 200, ship) == 200u && uics_seat_way() == UICS_SEAT_CLICK);
        cvo_talk_local_test = 1;
        memcpy(action, &vtable, 8);
        memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, &type, 4);
        memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION, &pilot, 4);
        memcpy(container + 0x10, &at, 8);
        memcpy(container + 0x18, &end, 8);
        vtable[1] = test_phelm_base + UICS_CONTROL_POSSIBLE;
        vtable[2] = test_phelm_base + UICS_CONTROL_EXECUTE;
        uics_seat_pinned = 1;
        uics_export_test = test_phelm_click_export;
        uics_perform_test[1] = test_phelm_click_perform;
        uics_seat_sat_test = -1;
        test_phelm_click.container = container;
        for (int world = PHELM_FREE; world <= PHELM_REFUSES; world++) {
            for (int told = 0; told <= PHELM_REFUSES; told++) {
                void *now = NULL;
                int position = 0;
                test_phelm_world(world);
                test_phelm_click.world = world;
                test_phelm_click.seated = test_phelm_click.left = 0;
                const LONG64 first = phelms[1].first;
                const int seat = told ? told : world;
                const unsigned index = uics_seat_heard(UICS_CLASS_CONTROL, 3u | (unsigned)told << 6, ship);
                assert(index == 3 && uics_call(UICS_APPLY, 1, "con", index, UICS_CLASS_CONTROL) && uics_ran);
                assert(test_phelm_click.seated == (seat != PHELM_REFUSES));
                assert(test_phelm_click.left == (world == PHELM_TAKEN && seat != PHELM_REFUSES));
                assert(phelms[1].first == first + (seat == PHELM_TAKEN));
                memcpy(&now, action, 8);
                memcpy(&type, action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, 4);
                memcpy(&position, action + X4_OFF_CONTROL_POSITION_ACTION_POSITION, 4);
                assert(now == (void *)vtable && type == PHELM_PILOT_TYPE && position == pilot);
                assert(uics_seat_way() == UICS_SEAT_CLICK); /* what was told is for one click */
            }
        }
        /* Sector loading off, nothing told: the first click on the seat its pilot holds sends the pilot away and
         * seats the player. Another control position in the same ship is X4's click alone. */
        cvo_talk_local_test = 0;
        for (int world = PHELM_FREE; world <= PHELM_REFUSES; world++) {
            const LONG64 first = phelms[1].first;
            test_phelm_world(world);
            test_phelm_click.world = world;
            test_phelm_click.seated = test_phelm_click.left = 0;
            assert(uics_seat_heard(UICS_CLASS_CONTROL, 3, ship) == 3 &&
                   uics_call(UICS_APPLY, 1, "con", 3, UICS_CLASS_CONTROL) &&
                   test_phelm_click.seated == (world != PHELM_REFUSES) &&
                   test_phelm_click.left == (world == PHELM_TAKEN) &&
                   phelms[1].first == first + (world == PHELM_TAKEN));
        }
        {
            const LONG64 first = phelms[1].first;
            const int other = pilot + 7;
            test_phelm_world(PHELM_TAKEN);
            test_phelm_click.world = PHELM_TAKEN;
            test_phelm_click.seated = test_phelm_click.left = 0;
            memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION, &other, 4);
            assert(uics_seat_heard(UICS_CLASS_CONTROL, 3, ship) == 3 &&
                   uics_call(UICS_APPLY, 1, "con", 3, UICS_CLASS_CONTROL) && !test_phelm_click.seated &&
                   test_phelm_click.left == 1 && phelms[1].first == first);
            memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION, &pilot, 4);
            /* The second of two quick clicks, the player in the seat and the pilot still in it: nobody sits twice. */
            uics_seat_sat_test = 1;
            test_phelm_click.left = 0;
            assert(uics_seat_heard(UICS_CLASS_CONTROL, 3, ship) == 3 &&
                   uics_call(UICS_APPLY, 1, "con", 3, UICS_CLASS_CONTROL) && !test_phelm_click.seated &&
                   test_phelm_click.left == 1 && phelms[1].first == first);
            uics_seat_sat_test = -1;
        }
        assert(phelm_status(text, sizeof(text)) > 0 && strstr(text, " helm_first="));
        phelms[1].first = 0;
        cvo_talk_local_test = 1;
        /* A fault inside the call: the type comes back, once. */
        assert(uics_seat_hide(action));
        memcpy(&type, action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, 4);
        assert(type != PHELM_PILOT_TYPE);
        uics_seat_unhide();
        memcpy(&type, action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, 4);
        assert(type == PHELM_PILOT_TYPE && !uics_seat_hide(NULL));
        uics_seat_unhide();
        test_phelm_asking = 0;
        uics_seat_sat_test = 0;
        uics_seat_pinned = pinned;
        uics_export_test = export_was;
        uics_perform_test[1] = perform_was;
        InterlockedExchange64(&uics_seat_forced, forced);
        InterlockedExchange64(&uics_seat_plain, plain);
    }
    test_phelm_world(PHELM_FREE);
    test_phelm_count = 0;
    pstk_capture_slot = slot_was;
    cvo_talk_local_test = talk_was;
    uics_pilot_position_test = pilot_was;
    uics_seen_position = seen_was;
    InterlockedExchange64(&phelm_told, 0);
    InterlockedExchange64(&phelm_apart, 0);
}
static void test_pilot_helm(void) {
    unsigned char *saved_base = pnat_base;
    int (*saved_time)(double *) = pnat_fn.time;
    const unsigned saved_mask = pslot_mask;
    const int saved_foot = pfslot_armed;
    const unsigned saved_mode = pnat_mode;
    const uint64_t saved_issued = stats.issued;
    pslot_slot saved_slots[PILOT_SLOTS + 1];
    memcpy(saved_slots, pslots, sizeof(pslots));
    /* a fake region: the configuration pointer at its place, the pilot position */
    test_phelm_base = VirtualAlloc(NULL, 0x6d00000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(test_phelm_base);
    {
        unsigned char *config = test_phelm_region;
        memcpy(test_phelm_base + PHELM_CONFIG, &config, 8);
        int pilot = 0x77;
        memcpy(test_phelm_base + PSLOT_PILOT_POSITION, &pilot, 4);
    }
    pnat_base = test_phelm_base;
    pnat_fn.time = test_phelm_time;
    pnat_mode = PNAT_MODE_STOCK;
    for (unsigned i = 0; i < 0x1200 / 8; i++) {
        test_phelm_ship_vt[i] = NULL;
        test_phelm_npc_vt[i] = NULL;
    }
    test_phelm_ship_vt[0x11e8 / 8] = (void *)test_phelm_ship_is;
    test_phelm_npc_vt[0x11e8 / 8] = (void *)test_phelm_npc_is;
    for (unsigned i = 0; i < 0x1200 / 8; i++) {
        test_phelm_bridge_vt[i] = NULL;
    }
    test_phelm_bridge_vt[0x11e8 / 8] = (void *)test_phelm_bridge_is;
    memset(pslots, 0, sizeof(pslots));
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        void *vt = test_phelm_ship_vt;
        uint64_t id = 0x5000 + k;
        memset(test_phelm_ships[k], 0, sizeof(test_phelm_ships[k]));
        memcpy(test_phelm_ships[k], &vt, 8);
        memcpy(test_phelm_ships[k] + 8, &id, 8);
        memset(test_phelm_players[k], 0, sizeof(test_phelm_players[k]));
        int pilot = 0x77;
        memcpy(test_phelm_players[k] + PFSLOT_POSITION, &pilot, 4);
        pslots[k].ship = test_phelm_ships[k];
        pslots[k].player = test_phelm_players[k];
        pslots[k].room = test_phelm_ships
                [k]; /* a small ship: P_k's parent is the ship (or its cockpit), no room lookup */
    }
    for (unsigned i = 0; i < 4; i++) {
        void *vt = test_phelm_npc_vt;
        uint64_t id = 0x9000 + i;
        memset(test_phelm_npcs[i], 0, sizeof(test_phelm_npcs[i]));
        memcpy(test_phelm_npcs[i], &vt, 8);
        memcpy(test_phelm_npcs[i] + 8, &id, 8);
    }
    pslot_mask = 0xfeu; /* slots 2..8 */
    /* Arming: the foot slots first, then all nine functions. */
    phelm_armed = 0;
    phelm_fn = test_phelm_fns;
    pfslot_armed = 0;
    assert(!phelm_arm_using() && !strcmp(pstk_arm_why, "helm_without_foot_slots"));
    pfslot_armed = 1;
    phelm_fn.param = NULL;
    assert(!phelm_arm_using() && !strcmp(pstk_arm_why, "helm_functions"));
    phelm_fn.param = test_phelm_param;
    phelm_fn.room_occupant = NULL;
    assert(!phelm_arm_using() && !strcmp(pstk_arm_why, "helm_functions"));
    phelm_fn.room_occupant = test_phelm_room_occupant;
    assert(phelm_arm_using() && phelm_armed && !strcmp(phelm_stage, "live") && phelm_arm_using() &&
           phelm_digest == PHELM_DOMAIN);
    /* (a) a seat at the controls, every slot 2..8: the NPC in the seat leaves; nothing is posted before the flush, which
     * posts outside every scope, immediate, at the game time, X4's own leave parameter. */
    stats.issued = 500;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        test_phelm_count = 0;
        test_phelm_seated = test_phelm_npcs[0];
        test_phelm_aipilot = test_phelm_npcs[0];
        test_phelm_working = 1;
        assert(test_phelm_scoped(k, 0) == 1 && !test_phelm_count && phelms[k].dues == 1);
        assert(phelm_flush(k) && test_phelm_count == 1 && !phelms[k].dues);
        assert(test_phelm_rows[0].target == test_phelm_npcs[0] &&
               test_phelm_rows[0].value == test_phelm_leave_value && test_phelm_rows[0].immediate == 1 &&
               test_phelm_rows[0].time == 250.0 && test_phelm_rows[0].scope == 0 && phelms[k].left == 1);
        assert(phelm_flush(k) && test_phelm_count == 1); /* nothing due: nothing more */
    }
    /* ...the seat empty and an aipilot at work elsewhere (MD's 'invisible' pilot): that one leaves */
    test_phelm_count = 0;
    test_phelm_seated = NULL;
    test_phelm_aipilot = test_phelm_npcs[1];
    test_phelm_working = 1;
    test_phelm_scoped(3, 0);
    assert(phelm_flush(3) && test_phelm_count == 1 && test_phelm_rows[0].target == test_phelm_npcs[1] &&
           phelms[3].left == 2);
    /* ...nobody: kept; a busy pilot (not at work, out of the seat) stays where it is */
    test_phelm_count = 0;
    test_phelm_working = 0;
    test_phelm_scoped(3, 0);
    assert(phelm_flush(3) && !test_phelm_count && phelms[3].kept == 1);
    /* ...a joiner's rebuild (its save holds the NPC's state) and the board's stand-up seat: nothing */
    test_phelm_seated = test_phelm_npcs[0];
    phelm_hold = 1;
    test_phelm_scoped(4, 0);
    phelm_hold = 0;
    phelm_board = 1;
    test_phelm_scoped(4, 0);
    phelm_board = 0;
    assert(phelm_flush(4) && !test_phelm_count && phelms[4].held == 1 && phelms[4].left == 1);
    /* (b) a sit-down on the seat its NPC holds: the NPC is told to leave and the slot sits, at the first click */
    test_phelm_count = 0;
    test_phelm_seated = test_phelm_npcs[2];
    test_phelm_aipilot = test_phelm_npcs[2];
    test_phelm_working = 1;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const unsigned before = test_phelm_count;
        assert(test_phelm_scoped(k, 1) == 1 && phelms[k].first == 1 && phelm_flush(k) &&
               test_phelm_count == before + 1 && test_phelm_rows[before].target == test_phelm_npcs[2] &&
               test_phelm_rows[before].value == test_phelm_leave_value);
    }
    /* ...refused by the click's tests: a critical order the player may not cancel, or the other post; nothing posted */
    test_phelm_count = 0;
    {
        unsigned char *order = test_phelm_orders[0], *definition = test_phelm_orders[1],
                      *begin = (unsigned char *)&test_phelm_pool[7];
        memset(order, 0, 0x200);
        memset(definition, 0, 0x200);
        int state = PHELM_ORDER_CRITICAL;
        memcpy(order + 0x20, &state, 4);
        memcpy(order + 0x10, &definition, 8);
        memcpy(begin, &order, 8);
        unsigned char *end = begin + 8;
        uint64_t now = 0;
        memcpy(test_phelm_ships[8] + PHELM_ORDERS, &begin, 8);
        memcpy(test_phelm_ships[8] + PHELM_ORDERS + 8, &end, 8);
        memcpy(test_phelm_ships[8] + PHELM_ORDER_NOW, &now, 8);
        assert(test_phelm_scoped(8, 1) == 0 && phelms[8].refused == 1 && phelm_flush(8) && !test_phelm_count);
        definition[0x115] = 1; /* the player may cancel it: the NPC leaves, the player sits */
        assert(test_phelm_scoped(8, 1) == 1 && phelms[8].first == 2 && phelm_flush(8) &&
               test_phelm_count == 1);
        definition[0x115] = 0;
        state = 1;
        memcpy(order + 0x20, &state, 4); /* not critical */
        test_phelm_other = 1;
        assert(test_phelm_scoped(8, 1) == 0 && phelms[8].refused == 2 && phelm_flush(8) &&
               test_phelm_count == 1);
        test_phelm_other = 0;
        memset(test_phelm_ships[8] + PHELM_ORDERS, 0, 16);
        memset(test_phelm_ships[8] + PHELM_ORDER_NOW, 0, 8);
    }
    /* ...the seat free, an aipilot at work elsewhere: the slot sits and it leaves; nobody: it sits, nothing posted */
    test_phelm_count = 0;
    test_phelm_seated = NULL;
    test_phelm_aipilot = test_phelm_npcs[3];
    test_phelm_working = 1;
    assert(test_phelm_scoped(5, 1) == 1 && phelm_flush(5) && test_phelm_count == 1 &&
           test_phelm_rows[0].target == test_phelm_npcs[3]);
    test_phelm_working = 0;
    assert(test_phelm_scoped(5, 1) == 1 && phelm_flush(5) && test_phelm_count == 1);
    /* (b) a stand-up from the pilot position: 716e20's signal to the aipilot entity, busy or not; another position or no
     * aipilot: nothing */
    test_phelm_count = 0;
    test_phelm_aipilot = test_phelm_npcs[2];
    test_phelm_working = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const unsigned before = test_phelm_count;
        test_phelm_scoped(k, 2);
        assert(phelm_flush(k) && test_phelm_count == before + 1 &&
               test_phelm_rows[before].target == test_phelm_npcs[2] &&
               test_phelm_rows[before].value == test_phelm_return_value &&
               test_phelm_rows[before].immediate == 1 && !test_phelm_rows[before].scope &&
               phelms[k].returned == 1);
    }
    {
        int other = 0x78;
        memcpy(test_phelm_players[6] + PFSLOT_POSITION, &other, 4);
    }
    test_phelm_count = 0;
    test_phelm_scoped(6, 2);
    assert(phelm_flush(6) && !test_phelm_count);
    {
        int pilot = 0x77;
        memcpy(test_phelm_players[6] + PFSLOT_POSITION, &pilot, 4);
    }
    test_phelm_aipilot = NULL;
    test_phelm_scoped(6, 2);
    assert(phelm_flush(6) && !test_phelm_count && phelms[6].returned == 1);
    /* An L ship's bridge (a class 0x54 room P_k is seated in): the ship's own seat lookup finds nobody, the room's does
     * (X4's click on the Argon destroyer's commander terminal, 27 Nov). The seat sends that NPC away, and so does a
     * sit-down, which seats the player in the same step; the room is asked only when the ship's lookup finds none and the room is not the ship. */
    {
        void *vt = test_phelm_bridge_vt;
        memset(test_phelm_bridges[6], 0, sizeof(test_phelm_bridges[6]));
        memcpy(test_phelm_bridges[6], &vt, 8);
        pslots[6].room = test_phelm_bridges[6];
        test_phelm_seated = NULL;
        test_phelm_bridge_seated = test_phelm_npcs[3];
        test_phelm_working = 0;
        test_phelm_count = 0;
        test_phelm_room_asks = 0;
        const LONG64 left6 = phelms[6].left, first6 = phelms[6].first;
        test_phelm_scoped(6, 0);
        assert(phelm_flush(6) && test_phelm_count == 1 && test_phelm_rows[0].target == test_phelm_npcs[3] &&
               phelms[6].left == left6 + 1);
        assert(test_phelm_scoped(6, 1) == 1 && phelms[6].first == first6 + 1 && phelm_flush(6) &&
               test_phelm_count == 2 && test_phelm_rows[1].target == test_phelm_npcs[3]);
        assert(test_phelm_room_asks == 2);
        test_phelm_seated = test_phelm_npcs[0];
        test_phelm_scoped(6, 0);
        assert(phelm_flush(6) && test_phelm_rows[2].target == test_phelm_npcs[0] &&
               test_phelm_room_asks == 2);
        test_phelm_seated = NULL;
        test_phelm_bridge_seated = NULL;
        assert(test_phelm_scoped(6, 1) == 1 && test_phelm_room_asks == 3 && phelm_flush(6) &&
               test_phelm_count == 3);
        pslots[6].room = test_phelm_ships[6];
        test_phelm_scoped(6, 0);
        assert(phelm_flush(6) && test_phelm_room_asks == 3);
    }
    /* An NPC gone before the flush (its ID changed): nothing, counted kept. */
    test_phelm_count = 0;
    test_phelm_seated = test_phelm_npcs[1];
    test_phelm_scoped(7, 0);
    {
        uint64_t gone = 0x1234;
        memcpy(test_phelm_npcs[1] + 8, &gone, 8);
    }
    const long long kept7 = phelms[7].kept;
    assert(phelm_flush(7) && !test_phelm_count && phelms[7].kept == kept7 + 1);
    {
        uint64_t id = 0x9001;
        memcpy(test_phelm_npcs[1] + 8, &id, 8);
    }
    test_phelm_two_worlds();
    /* The digest: the same steps give the same digest (no address in it); another tick another one. */
    {
        uint64_t first = 0, second = 0;
        for (int pass = 0; pass < 2; pass++) {
            phelm_digest = PHELM_DOMAIN;
            stats.issued = 900;
            test_phelm_seated = test_phelm_npcs[0];
            test_phelm_aipilot = test_phelm_npcs[2];
            test_phelm_working = 1;
            test_phelm_scoped(2, 0);
            assert(phelm_flush(2));
            test_phelm_scoped(3, 2);
            assert(phelm_flush(3));
            if (pass) {
                second = phelm_digest;
            } else {
                first = phelm_digest;
            }
        }
        assert(first == second && first != PHELM_DOMAIN);
        phelm_digest = PHELM_DOMAIN;
        stats.issued = 901;
        test_phelm_scoped(2, 0);
        assert(phelm_flush(2) && phelm_digest != first);
    }
    /* Fail closed (stop 225): a decision outside the slot's scope, a flush inside one, no parameter, no memory, too many dues. */
    test_phelm_count = 0;
    phelm_seat(2);
    assert(phelm_failed && !strcmp(phelm_why, "helm_scope") && pnat_failed &&
           pilot_stop_reason() == PHELM_STOP_REASON);
    test_phelm_reset_failure();
    assert(!phelm_sit(2, 0) && !strcmp(phelm_why, "helm_scope"));
    test_phelm_reset_failure();
    test_phelm_scoped(2, 0);
    pstk_scope_slot = 2;
    assert(!phelm_flush(2) && !strcmp(phelm_why, "helm_flush_scope"));
    pstk_scope_slot = 0;
    test_phelm_reset_failure();
    test_phelm_no_param = 1;
    test_phelm_scoped(2, 0);
    assert(!phelm_flush(2) && !strcmp(phelm_why, "helm_parameter") && !test_phelm_count);
    test_phelm_no_param = 0;
    test_phelm_reset_failure();
    test_phelm_no_memory = 1;
    test_phelm_scoped(2, 0);
    assert(!phelm_flush(2) && !strcmp(phelm_why, "helm_allocate") && !strcmp(phelm_stage, "failed") &&
           !test_phelm_count);
    test_phelm_no_memory = 0;
    test_phelm_reset_failure();
    test_phelm_scoped(2, 0);
    test_phelm_scoped(2, 0);
    test_phelm_scoped(2, 0);
    assert(phelm_failed && !strcmp(phelm_why, "helm_queue"));
    phelms[2].dues = 0;
    test_phelm_reset_failure();
    {
        unsigned char *none = NULL;
        memcpy(test_phelm_base + PHELM_CONFIG, &none, 8);
        test_phelm_scoped(2, 0);
        assert(!phelm_flush(2) && !strcmp(phelm_why, "helm_config"));
        test_phelm_reset_failure();
        unsigned char *config = test_phelm_region;
        memcpy(test_phelm_base + PHELM_CONFIG, &config, 8);
    }
    /* The status: the totals, the digest, every slot of the mask. */
    {
        char text[1024];
        const int n = phelm_status(text, sizeof(text));
        assert(n > 0 && !strncmp(text, " helm=live/", 11) && strstr(text, " helm_why=") &&
               strstr(text, " helm2=") && strstr(text, " helm8=") && !strstr(text, " helm9="));
        assert(!phelm_status(text, 20));
    }
    phelm_armed = 0;
    phelm_digest = PHELM_DOMAIN;
    memset(phelms, 0, sizeof(phelms));
    memcpy(pslots, saved_slots, sizeof(pslots));
    pslot_mask = saved_mask;
    pfslot_armed = saved_foot;
    pnat_base = saved_base;
    pnat_fn.time = saved_time;
    pnat_mode = saved_mode;
    stats.issued = saved_issued;
    VirtualFree(test_phelm_base, 0, MEM_RELEASE);
    test_phelm_base = NULL;
    printf("pilot helm (the ship's NPC pilot at seats, sit-downs and stand-ups of slots 2..8, its signals at the flush outside every scope, "
           "the click's refusals, the joiner's and the board's seats, an NPC gone, the digest, stop 225) PASS\n");
}
/* The image: the pins on the relocated image, X4's parameter names, and what the module reads in X4's code. */
static void test_pilot_helm_image(const char *path) {
    unsigned char *const mapped = test_pmath_map(path), *const saved = image;
    image = mapped;
    phelm_pins_checked = 0;
    assert(phelm_pins());
#define THELM_CALL(at) \
    (X4B(mapped, at)[0] == 0xe8 ? (unsigned)X4REL((at) + 5u, *(const int32_t *)(X4B(mapped, at) + 1)) : 0u)
#define THELM_RIP(at, len) ((unsigned)X4REL((at) + (len), *(const int32_t *)(X4B(mapped, (at) + (len) - 4))))
    /* the click: the occupant of the type the action holds (+0x18), the pilot's refusal tests, the NPC class, the post */
    assert(THELM_CALL(0x35b92d) == PHELM_OCCUPANT && THELM_CALL(0x35b9c4) == PHELM_ROOM_OCCUPANT &&
           !memcmp(X4B(mapped, 0x35b9d5), "\x41\x83\x7d\x18\x07", 5) &&
           THELM_CALL(0x35ba26) == PHELM_OTHER_POST);
    assert(!memcmp(X4B(mapped, 0x77166d), "\x41\xb8\x02\x00\x00\x00", 6) &&
           THELM_CALL(0x771679) == 0x4935a0u); /* 771600: the room's slots, kind 2 */
    assert(!memcmp(X4B(mapped, 0x35b9e0), "\x48\x8b\x8e\xb0\x04\x00\x00", 7) &&
           !memcmp(X4B(mapped, 0x35b9f5), "\x48\x8b\x96\xe0\x04\x00\x00", 7) &&
           !memcmp(X4B(mapped, 0x35ba0a), "\x83\x78\x20\x06", 4) &&
           !memcmp(X4B(mapped, 0x35ba14), "\x44\x38\xa0\x15\x01\x00\x00", 7));
    assert(!memcmp(X4B(mapped, 0x35ba9d), "\xba\x48\x00\x00\x00", 5) &&
           THELM_RIP(0x35bc6a, 7) == PHELM_CONFIG &&
           !memcmp(X4B(mapped, 0x35bcee), "\x48\x8d\x8b\x00\x53\x00\x00", 7) &&
           THELM_CALL(0x35bcf5) == PHELM_PARAM && THELM_RIP(0x35bc8e, 7) == 0x2ac2468u &&
           THELM_RIP(0x35bcb7, 8) == 0x2ac2480u);
    assert(!memcmp(X4B(mapped, 0x35bd25), "\xb9\x30\x00\x00\x00", 5) &&
           THELM_CALL(0x35bd2a) == PHELM_ALLOCATE && THELM_CALL(0x35bd5a) == PHELM_VALUE &&
           THELM_CALL(0x35bd6f) == PHELM_SIGNAL && !memcmp(X4B(mapped, 0x35bd98), "\x41\xb1\x01", 3) &&
           THELM_CALL(0x35bda6) == PHELM_POST);
    /* 456160 asks the ship's slots of kind 7; 8d3f60 answers 7 for the pilot position */
    assert(!memcmp(X4B(mapped, 0x4561cd), "\x41\xb8\x07\x00\x00\x00", 6) &&
           THELM_CALL(0x4561d9) == 0x4935a0u);
    assert(THELM_RIP(0x8d3fd7, 6) == PSLOT_PILOT_POSITION &&
           !memcmp(X4B(mapped, 0x8d3fdf), "\xb8\x07\x00\x00\x00", 5));
    /* the stand-up: the pilot position, the aipilot lookup, the configuration, the return name, the value, the event, immediate */
    assert(THELM_RIP(0x717159, 6) == PSLOT_PILOT_POSITION && THELM_CALL(0x71717c) == PHELM_AIPILOT &&
           THELM_RIP(0x71718e, 7) == PHELM_CONFIG && THELM_RIP(0x7171b6, 7) == 0x2b4a778u &&
           THELM_CALL(0x71722a) == PHELM_PARAM && THELM_CALL(0x71728d) == PHELM_VALUE &&
           THELM_CALL(0x7172a3) == PHELM_SIGNAL && !memcmp(X4B(mapped, 0x7172c1), "\x41\xb1\x01", 3) &&
           THELM_CALL(0x7172d5) == PHELM_POST);
    /* the teleport's refusal test and its seat */
    assert(THELM_CALL(0x7055e1) == PHELM_AT_WORK && THELM_CALL(0x7055ff) == 0x716670u);
#undef THELM_CALL
#undef THELM_RIP
    phelm_pins_checked = 0;
    image = saved;
    VirtualFree(mapped, 0, MEM_RELEASE);
    printf("pinned native image pilot helm verified (the click 0x35b8a0: occupant, refusals, class 0x48, signal_leavechair posted immediate; "
           "the stand-up 0x716e20: signal_pilotreturntochair; 456160 kind 7; 8d3f60 pilot = 7; the teleport's test 44f2d0) PASS\n");
}
/* The FPC's base pose at a stand-up (players/on_foot/pilot_foot_slots.h pfslot_seed): the seat's UI anchor of X4's seat target in
 * P_k's room, for its control position; an L ship's seat on its bridge (771430's target); nothing without the function,
 * a target or an anchor. Fakes: a ship, its bridge (P_k's parent, class 0x54 and 0x19), X4's lookups. */
static __attribute__((aligned(16))) unsigned char test_pseed_ship[0x100], test_pseed_room[0x100],
        test_pseed_player[0x7000], test_pseed_fpc[0x400];
static void *test_pseed_ship_vt[0x1200 / 8], *test_pseed_room_vt[0x1200 / 8];
static int test_pseed_found = 1;
static unsigned test_pseed_calls;
static unsigned char test_pseed_ship_is(void *self, int cls) {
    (void)self;
    return cls == 0x70 || cls == 0x75;
}
static unsigned char test_pseed_room_is(void *self, int cls) {
    (void)self;
    return cls == 0x54 || cls == 0x19;
}
static int test_pseed_conn_type(int position) {
    assert(position == 0x77);
    return 7;
}
static unsigned char test_pseed_ship_conn(void *ship, void *out, int type) {
    assert(ship == test_pseed_ship && type == 7);
    (void)out;
    return 0;
}
static unsigned char test_pseed_dock_conn(void *dock, void *out, int type) {
    assert(dock == test_pseed_room && type == 7);
    void *pair[2] = {test_pseed_room, (void *)2};
    memcpy(out, pair, 16);
    return 1;
}
static unsigned char test_pseed_no_conn(void *dock, void *out, int type) {
    (void)dock;
    (void)out;
    (void)type;
    return 0;
}
static void *test_pseed_dock_record(void *dock, int type) {
    assert(dock == test_pseed_room && type == 7);
    return NULL;
}
static unsigned char test_pseed_seat_pose(void *component, float *out, void *relative, const int *position) {
    assert(component == test_pseed_room && relative == test_pseed_room && *position == 0x77);
    ++test_pseed_calls;
    if (!test_pseed_found) {
        return 0;
    }
    for (unsigned i = 0; i < 16; i++) {
        out[i] = 0.0f;
    }
    out[0] = -0.0119f;
    out[1] = 2.4603f;
    out[2] = 2.0247f;
    out[4] = out[9] = out[14] = 1.0f; /* bridge_arg_l_01's con_UI */
    return 1;
}
/* pfslot_settle (STOPGAP): a seated FPC's own pose is identity at a placing stand-up, as X4's seated update leaves it. */
static __attribute__((aligned(16))) unsigned char test_psettle_fpc[0x3c0];
static void test_pilot_stand_settle(void) {
    const LONG64 settled = pfslot_settled;
    float own[16];
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    /* what slot 3's FPC held at its second stand-up on the destroyer's bridge (27 Nov) */
    const float kept[16] = {-0.012f, 0.451f, 4.398f, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    memset(test_psettle_fpc, 0x5a, sizeof(test_psettle_fpc));
    memcpy(test_psettle_fpc + PFSLOT_FPC_OWN, kept, sizeof(kept));
    /* native_gate_pfslot_settle: off (absent or false) leaves a seated FPC as it is; the arm refuses late, off the UI
     * thread or without the foot slots, and is idempotent once on */
    const int on_was = pfslot_settle_on, armed_was = pfslot_armed;
    const uint64_t issued_was = stats.issued;
    const DWORD ui_was = ui_thread;
    pfslot_settle_on = 0;
    test_psettle_fpc[PFSLOT_FPC_SEAT] = 1;
    pfslot_settle(test_psettle_fpc);
    memcpy(own, test_psettle_fpc + PFSLOT_FPC_OWN, sizeof(own));
    assert(!memcmp(own, kept, sizeof(own)) && pfslot_settled == settled);
    ui_thread = GetCurrentThreadId();
    stats.issued = 0;
    pfslot_armed = 0;
    assert(!pfslot_settle_arm() && !strcmp(pstk_arm_why, "foot_slots") && !pfslot_settle_on);
    pfslot_armed = 1;
    stats.issued = 5;
    assert(!pfslot_settle_arm() && !strcmp(pstk_arm_why, "late_or_thread"));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!pfslot_settle_arm() && !pfslot_settle_on);
    ui_thread = GetCurrentThreadId();
    assert(pfslot_settle_arm() && pfslot_settle_on);
    stats.issued = 9;
    assert(pfslot_settle_arm()); /* the UI's reload: the same answer */
    {
        char text[1024];
        pfslot_seeded = 1;
        pfslot_unseeded = 2;
        const LONG64 was = pfslot_settled;
        pfslot_settled = 3;
        assert(pfslot_status(text, sizeof(text)) > 0 && strstr(text, " stand_seed=1/2/3/1/"));
        pfslot_seeded = pfslot_unseeded = 0;
        pfslot_settled = was;
    }
    stats.issued = issued_was;
    ui_thread = ui_was;
    pfslot_armed = armed_was;
    /* walking (seat flag clear): untouched */
    test_psettle_fpc[PFSLOT_FPC_SEAT] = 0;
    pfslot_settle(test_psettle_fpc);
    memcpy(own, test_psettle_fpc + PFSLOT_FPC_OWN, sizeof(own));
    assert(!memcmp(own, kept, sizeof(own)) && pfslot_settled == settled);
    /* seated: identity, nothing else touched, counted */
    test_psettle_fpc[PFSLOT_FPC_SEAT] = 1;
    pfslot_settle(test_psettle_fpc);
    memcpy(own, test_psettle_fpc + PFSLOT_FPC_OWN, sizeof(own));
    assert(!memcmp(own, identity, sizeof(own)) && pfslot_settled == settled + 1);
    assert(test_psettle_fpc[PFSLOT_FPC_OWN - 1] == 0x5a && test_psettle_fpc[PFSLOT_FPC_OWN + 64] == 0x5a &&
           test_psettle_fpc[PFSLOT_FPC_BASE] == 0x5a);
    /* already identity (a new FPC): not counted again; no FPC: nothing */
    pfslot_settle(test_psettle_fpc);
    pfslot_settle(NULL);
    assert(pfslot_settled == settled + 1);
    pfslot_settled = settled;
    pfslot_settle_on = on_was;
    printf("pilot stand settle (STOPGAP, native_gate_pfslot_settle: a seated slot FPC's own pose is identity at a placing stand-up, as X4's seated update leaves it; off leaves it) PASS\n");
}
static void test_pilot_stand_seed(void) {
    const pfslot_fns saved = pfslot_fn;
    const LONG64 seeded = pfslot_seeded, unseeded = pfslot_unseeded;
    for (unsigned i = 0; i < 0x1200 / 8; i++) {
        test_pseed_ship_vt[i] = NULL;
        test_pseed_room_vt[i] = NULL;
    }
    test_pseed_ship_vt[0x11e8 / 8] = (void *)test_pseed_ship_is;
    test_pseed_room_vt[0x11e8 / 8] = (void *)test_pseed_room_is;
    {
        void *vt = test_pseed_ship_vt;
        memcpy(test_pseed_ship, &vt, 8);
        vt = test_pseed_room_vt;
        memcpy(test_pseed_room, &vt, 8);
    }
    {
        unsigned char *p = test_pseed_ship;
        memcpy(test_pseed_room + 0x70, &p, 8);
        p = test_pseed_room;
        memcpy(test_pseed_player + 0x70, &p, 8);
        p = NULL;
        memcpy(test_pseed_ship + 0x70, &p, 8);
        int pilot = 0x77;
        memcpy(test_pseed_player + PFSLOT_POSITION, &pilot, 4);
    }
    static pslot_slot s;
    memset(&s, 0, sizeof(s));
    s.player = test_pseed_player;
    s.ship = test_pseed_ship;
    s.room = test_pseed_room;
    memset(&pfslot_fn, 0, sizeof(pfslot_fn));
    /* native_gate_pfslot_seed off: nothing written, nothing counted; the arm as the settle's */
    const int seed_was = pfslot_seed_on, armed_was = pfslot_armed;
    const uint64_t issued_was = stats.issued;
    const DWORD ui_was = ui_thread;
    pfslot_seed_on = 0;
    pfslot_fn.seat_pose = test_pseed_seat_pose;
    memset(test_pseed_fpc, 0x5a, sizeof(test_pseed_fpc));
    pfslot_seed(&s, test_pseed_fpc);
    assert(pfslot_seeded == seeded && pfslot_unseeded == unseeded &&
           test_pseed_fpc[PFSLOT_FPC_BASE] == 0x5a && !test_pseed_calls);
    pfslot_fn.seat_pose = NULL;
    ui_thread = GetCurrentThreadId();
    stats.issued = 0;
    pfslot_armed = 0;
    assert(!pfslot_seed_arm() && !strcmp(pstk_arm_why, "foot_slots") && !pfslot_seed_on);
    pfslot_armed = 1;
    stats.issued = 3;
    assert(!pfslot_seed_arm() && !strcmp(pstk_arm_why, "late_or_thread"));
    stats.issued = 0;
    assert(pfslot_seed_arm() && pfslot_seed_on);
    stats.issued = 7;
    assert(pfslot_seed_arm());
    stats.issued = issued_was;
    ui_thread = ui_was;
    pfslot_armed = armed_was;
    pfslot_fn.conn_type = test_pseed_conn_type;
    pfslot_fn.ship_conn = test_pseed_ship_conn;
    pfslot_fn.dock_conn = test_pseed_dock_conn;
    pfslot_fn.dock_record = test_pseed_dock_record;
    /* no function: nothing, counted */
    memset(test_pseed_fpc, 0x5a, sizeof(test_pseed_fpc));
    pfslot_seed(&s, test_pseed_fpc);
    assert(pfslot_unseeded == unseeded + 1 && test_pseed_fpc[PFSLOT_FPC_BASE] == 0x5a);
    /* the bridge's seat: its UI anchor in the room becomes the base pose, 64 bytes, nothing else touched */
    pfslot_fn.seat_pose = test_pseed_seat_pose;
    pfslot_seed(&s, test_pseed_fpc);
    {
        float base[16];
        memcpy(base, test_pseed_fpc + PFSLOT_FPC_BASE, 64);
        assert(pfslot_seeded == seeded + 1 && test_pseed_calls == 1 && base[1] == 2.4603f &&
               base[2] == 2.0247f && base[4] == 1.0f && base[14] == 1.0f);
        assert(test_pseed_fpc[PFSLOT_FPC_BASE - 1] == 0x5a && test_pseed_fpc[PFSLOT_FPC_BASE + 64] == 0x5a);
    }
    /* no anchor: the pose stays as it was */
    memset(test_pseed_fpc, 0x5a, sizeof(test_pseed_fpc));
    test_pseed_found = 0;
    pfslot_seed(&s, test_pseed_fpc);
    assert(pfslot_unseeded == unseeded + 2 && test_pseed_fpc[PFSLOT_FPC_BASE] == 0x5a);
    test_pseed_found = 1;
    /* no seat connection on the ship nor the room: the anchor is not asked */
    pfslot_fn.dock_conn = test_pseed_no_conn;
    pfslot_seed(&s, test_pseed_fpc);
    assert(pfslot_unseeded == unseeded + 3 && test_pseed_calls == 2 &&
           test_pseed_fpc[PFSLOT_FPC_BASE] == 0x5a);
    pfslot_fn = saved;
    pfslot_seeded = seeded;
    pfslot_unseeded = unseeded;
    pfslot_seed_on = seed_was;
    printf("pilot stand seed (native_gate_pfslot_seed; off writes nothing; a slot's FPC base pose at a stand-up: its seat's UI anchor of X4's seat target, a bridge's included) PASS\n");
}
