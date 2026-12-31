/* Synthetic action containers and stand-ins exercise preview and replay. The real UI runs in the game. */
static struct {
    unsigned originals[2], last_index;
    unsigned char *container;
    int multi;
    unsigned exports;
    uint64_t component;
    char connection[UICS_NAME_MAX + 1];
    unsigned char *home, *around_ship;
    unsigned seat_asked;
    unsigned char seat_answer;
    int seated_answer;
} uics_test;
static unsigned char test_uics_original_single(void *container, unsigned index) {
    (void)container;
    ++uics_test.originals[0];
    uics_test.last_index = index;
    return 1;
}
static unsigned char test_uics_original_multi(void *container, unsigned index) {
    (void)container;
    ++uics_test.originals[1];
    uics_test.last_index = index;
    return 1;
}
static void *test_uics_find_home(void *map, uint64_t id, unsigned kind) {
    (void)kind;
    return map == uics_test.home && id == 0x4321 ? uics_test.home : NULL;
}
static unsigned char *test_uics_around(const unsigned char *player) {
    (void)player;
    return uics_test.around_ship;
}
/* X4's export as far as this module sees it: the container's perform for the index, its answer back. */
static unsigned char test_uics_export(const uics_slot_arg *slot, uint32_t index) {
    ++uics_test.exports;
    uics_test.component = slot->component;
    snprintf(uics_test.connection, sizeof(uics_test.connection), "%s", slot->connection);
    return uics_test.multi ? uics_perform_multi(uics_test.container, index)
                           : uics_perform_single(uics_test.container, index);
}
/* A seat first checks its own vtable, then reports the result. */
/* a station's control panel (header, hack): "con_hack*" panels are hacks, "con_access*" are not */
static int test_uics_ishack(uint64_t component, const char *connection) {
    return component == 0x55 && !strncmp(connection, "con_hack", 8);
}
static unsigned char test_uics_possible_no(void *action, void *component) {
    (void)action;
    (void)component;
    return 0;
}
static unsigned char test_uics_original_seat(void *container, unsigned index) {
    unsigned char *action = NULL;
    void **vtable = NULL;
    (void)index;
    memcpy(&action, (unsigned char *)container + 0x10, 8);
    memcpy(&vtable, action, 8);
    ++uics_test.seat_asked;
    uics_test.seat_answer = ((unsigned char (*)(void *, void *))vtable[1])(action, NULL);
    return uics_test.seat_answer;
}
/* The census's find (session/world_hash.h): a mapped object that is dead is not there. */
static unsigned char test_census_object[0x100];
static void *test_census_find(void *map, uint64_t id, unsigned mode) {
    (void)map;
    (void)mode;
    return id == 7 ? test_census_object : NULL;
}
/* "Go to Ship" (header, go to): X4's export as far as this module sees it (the ship, the three flags, the scope it ran in). */
static struct {
    unsigned calls, scope;
    uint64_t ship;
    unsigned char flags[3];
} teleport_test;
/* In place of x4sown_arrives, and of the scope of a slot whose teleport waits. */
static int32_t test_uics_arrival;
static int32_t test_uics_arrives(uint32_t slot, uint64_t ship) {
    assert(slot && ship);
    return test_uics_arrival;
}
static int test_uics_arrival_enter(unsigned slot) {
    pstk_scope_slot = slot;
    return 1;
}
static int test_uics_arrival_leave(unsigned slot) {
    assert(pstk_scope_slot == slot);
    pstk_scope_slot = 0;
    return 1;
}
static unsigned char test_uics_teleport(uint64_t ship, unsigned char allow, unsigned char instant,
                                        unsigned char force) {
    ++teleport_test.calls;
    teleport_test.ship = ship;
    teleport_test.scope = pstk_scope_slot;
    teleport_test.flags[0] = allow;
    teleport_test.flags[1] = instant;
    teleport_test.flags[2] = force;
    return 1;
}
static int test_uics_seated(void) {
    return uics_test.seated_answer;
}
static void test_ui_compslot_goto(void) {
    static unsigned char p1[0x10], fpc[2][0x10];
    unsigned char *const was_p1 = pslot_p1;
    const int armed = uics_armed, farmed = pfslot_armed, capturing = pstk_capturing, tarmed = ptele_armed,
              tinstalled = ptele_installed, tfailed = ptele_failed;
    const unsigned slot = pstk_capture_slot, scope = pstk_scope_slot, was_index = uics_teleport_index;
    const int walking3 = pfslots[3].walking, walking8 = pfslots[8].walking;
    unsigned char *const fpc3 = pfslots[3].fpc, *const fpc8 = pfslots[8].fpc;
    const LONG64 stale = uics_stale, applied = uics_applied, refused = uics_refused;
    pslot_p1 = p1;
    pfslot_armed = 1;
    pstk_capturing = 1;
    ptele_armed = 1;
    ptele_installed = 1;
    ptele_failed = 0;
    pfslots[3].fpc = fpc[0];
    pfslots[8].fpc = fpc[1];
    uics_canon_seated_test = test_uics_seated;
    uics_teleport_test = test_uics_teleport;
    uics_goto_captured = uics_goto_refused = uics_goto_applied = uics_goto_stale = 0;
    /* Every slot uses the same event layout and ship reference. */
    assert(uics_verdict(1, UICS_CLASS_TELEPORT) && uics_verdict(3, UICS_CLASS_TELEPORT) &&
           uics_verdict(8, UICS_CLASS_TELEPORT));
    {
        unsigned char data[UIREP_REF + 6 + 4];
        const char *why = "-";
        unsigned n = 0;
        uirep_put_ref(data, 0x77);
        n = UIREP_REF;
        data[n++] = 1;
        for (unsigned i = 0; i < 4; i++) {
            data[n++] = (unsigned char)(UICS_CLASS_TELEPORT >> (8 * i));
        }
        data[n++] = 4;
        memcpy(data + n, UICS_TELEPORT_NAME, 4);
        n += 4;
        assert(n == sizeof(data));
        uics_armed = 1;
        assert(uics_event_ok(1, UICS_OP, data, n, &why) && uics_event_ok(3, UICS_OP, data, n, &why) &&
               uics_event_ok(8, UICS_OP, data, n, &why));
        why = "-";
        assert(!uics_event_ok(3, UICS_OP, data, n + 1, &why) && !strcmp(why, "ui_compslot"));
    }
    /* Check the walking and teleport requirements for each slot. */
    uics_test.seated_answer = 0;
    assert(uics_goto_may(1, 1) && uics_goto_may(1, 0));
    uics_test.seated_answer = 1;
    assert(!uics_goto_may(1, 1) && !uics_goto_may(1, 0));
    uics_test.seated_answer = 0;
    pslot_p1 = NULL;
    assert(!uics_goto_may(1, 0));
    pslot_p1 = p1;
    for (unsigned k = 3; k <= 8; k += 5) {
        pfslots[k].walking = 1;
        pstk_capture_slot = k;
        assert(uics_goto_may(k, 1) && uics_goto_may(k, 0));
        pstk_capture_slot = k == 3 ? 8 : 3;
        assert(!uics_goto_may(k, 1) && uics_goto_may(k, 0)); /* the capture asks this client's own slot */
        pstk_capture_slot = k;
        ptele_installed = 0;
        assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0));
        ptele_installed = 1;
        ptele_failed = 1;
        assert(!uics_goto_may(k, 0));
        ptele_failed = 0;
        ptele_armed = 0;
        assert(!uics_goto_may(k, 0));
        ptele_armed = 1;
        pfslots[k].walking = 0;
        assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* seated: "Undock", not "Go to Ship" */
    }
    assert(!uics_goto_may(0, 0) && !uics_goto_may(PILOT_SLOTS + 1, 0));
    /* The spacesuit (the map's Teleport from a suit, release ec5a20107): walking / seated / suited / a board
     * due / dead, slots 1, 3 and 8. */
    {
        const int darmed = pdeath_armed, in_suit = pveh_in_suit, barmed = pfbody_armed,
                  dead1 = pilot_slots[0].dead;
        const unsigned count = pilot_slot_count;
        const pfbody_room_fn room_was = ptele_room_handler;
        const LONG64 suits0 = uics_goto_suits, applied0 = uics_goto_applied, stale0 = uics_goto_stale;
        pdeath_armed = 1;
        pfbody_armed = 1;
        pilot_slot_count = PILOT_SLOTS;
        ptele_room_handler = (pfbody_room_fn)(uintptr_t)0x10;
        /* slot 1: X4's player in its own suit (a control position) */
        pveh_in_suit = 0;
        uics_test.seated_answer = 0;
        assert(uics_goto_may(1, 1) && uics_goto_may(1, 0) && !uics_goto_suited(1)); /* on foot */
        uics_test.seated_answer = 1;
        assert(!uics_goto_may(1, 1) && !uics_goto_may(1, 0)); /* seated */
        pveh_in_suit = 1;
        assert(uics_goto_suited(1) && uics_goto_may(1, 1) && uics_goto_may(1, 0)); /* suited */
        pilot_slots[0].dead = 1;
        assert(!uics_goto_suited(1) && !uics_goto_may(1, 1) && !uics_goto_may(1, 0)); /* dead */
        pilot_slots[0].dead = 0;
        uics_goto_suit_on = 0;
        assert(!uics_goto_suited(1) && !uics_goto_may(1, 1) && !uics_goto_may(1, 0)); /* switch off */
        uics_goto_suit_on = 1;
        pdeath_armed = 0;
        assert(!uics_goto_may(1, 0)); /* no death module: no suit state */
        pdeath_armed = 1;
        pslot_p1 = NULL;
        assert(!uics_goto_may(1, 0));
        pslot_p1 = p1;
        pveh_in_suit = 0;
        uics_test.seated_answer = 0;
        for (unsigned k = 3; k <= 8; k += 5) {
            pdeath_slot *const d = &pdeath_slots[k - 1];
            const pdeath_slot dwas = *d;
            const int deadk = pilot_slots[k - 1].dead, board = ptele_slots[k].board;
            pfslots[k].walking = 0;
            pstk_capture_slot = k;
            d->out = 2;
            d->home = 0x2005;
            pilot_slots[k - 1].dead = 0;
            ptele_slots[k].board = 0;
            assert(uics_goto_suited(k) && uics_goto_may(k, 1) && uics_goto_may(k, 0)); /* suited */
            pstk_capture_slot = k == 3 ? 8 : 3;
            assert(!uics_goto_may(k, 1) && uics_goto_may(k, 0)); /* another client's capture */
            pstk_capture_slot = k;
            pstk_capturing = 0;
            assert(!uics_goto_may(k, 1) && uics_goto_may(k, 0)); /* outside a capture */
            pstk_capturing = 1;
            d->out = 1;
            assert(!uics_goto_suited(k) && !uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* still leaving */
            d->out = 2;
            ptele_slots[k].board = 1;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* docked: a board due */
            ptele_slots[k].board = 0;
            d->home = 0;
            assert(uics_goto_suited(k) && uics_goto_may(k, 1) &&
                   uics_goto_may(k, 0)); /* no home ship still allowed */
            d->home = 0x2005;
            pilot_slots[k - 1].dead = 1;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* dead */
            pilot_slots[k - 1].dead = 0;
            pfbody_armed = 0;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* no board way */
            pfbody_armed = 1;
            uics_goto_suit_on = 0;
            assert(!uics_goto_suited(k) && !uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* switch off */
            uics_goto_suit_on = 1;
            ptele_failed = 1;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0));
            ptele_failed = 0;
            pdeath_armed = 0;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0));
            pdeath_armed = 1;
            pilot_slot_count = k - 1;
            assert(!uics_goto_may(k, 0)); /* not in the session */
            pilot_slot_count = PILOT_SLOTS;
            pfslots[k].walking = 1;
            d->out = 0;
            assert(uics_goto_may(k, 1) && uics_goto_may(k, 0) && !uics_goto_suited(k)); /* walking */
            pfslots[k].walking = 0;
            assert(!uics_goto_may(k, 1) && !uics_goto_may(k, 0)); /* seated */
            /* the apply from the suit: X4's export in the slot's scope, counted as a suit's (with and without home) */
            d->out = 2;
            {
                const unsigned before = teleport_test.calls;
                const LONG64 su = uics_goto_suits;
                const char *why = "-";
                pstk_scope_slot = k;
                assert(uics_goto_run(k, 0x99, 0, &why) && teleport_test.calls == before + 1 &&
                       teleport_test.scope == k && teleport_test.ship == 0x99 && uics_goto_suits == su + 1);
                d->home = 0;
                assert(uics_goto_run(k, 0x9a, 1, &why) && teleport_test.calls == before + 2 &&
                       teleport_test.scope == k && teleport_test.ship == 0x9a && !teleport_test.flags[0] &&
                       teleport_test.flags[1] == 1 && teleport_test.flags[2] == 1 &&
                       uics_goto_suits == su + 2);
                d->home = 0x2005;
                pstk_scope_slot = 0;
                assert(uics_goto_run(k, 0x99, 0, &why) && teleport_test.calls == before + 2 &&
                       uics_goto_suits == su + 2); /* outside its scope: stale */
            }
            *d = dwas;
            pilot_slots[k - 1].dead = deadk;
            ptele_slots[k].board = board;
        }
        /* slot 1's apply from its suit: counted; on foot: not */
        {
            const unsigned before = teleport_test.calls;
            const LONG64 su = uics_goto_suits;
            const char *why = "-";
            pstk_scope_slot = 0;
            uics_test.seated_answer = 1;
            pveh_in_suit = 1;
            assert(uics_goto_run(1, 0x77, 0, &why) && teleport_test.calls == before + 1 &&
                   uics_goto_suits == su + 1);
            uics_test.seated_answer = 0;
            pveh_in_suit = 0;
            assert(uics_goto_run(1, 0x77, 0, &why) && teleport_test.calls == before + 2 &&
                   uics_goto_suits == su + 1);
        }
        /* the second /unstuck of player 1: aboard the ship they flew last by the same way, told to go in any
         * case; who sits, is in the suit or dead, has no ship, or whose ship another player flies: why not */
        {
            static unsigned char home[0x40];
            const pilot_slot was = pilot_slots[0];
            const int lost_was = pdeath_slots[0].lost, seated_was = pslots[3].seated,
                      walks_was = pslots[3].walking;
            unsigned char *const ship_was = pslots[3].ship;
            const uint64_t id = 0x7755;
            const unsigned before = teleport_test.calls;
            memcpy(home + 8, &id, 8);
            pilot_slots[0].object = home;
            pilot_slots[0].runtime = id;
            pilot_slots[0].dead = 0;
            pdeath_slots[0].lost = 0;
            assert(!pstart_home(1) && teleport_test.calls == before + 1 && teleport_test.ship == id &&
                   !teleport_test.scope && !teleport_test.flags[0] && teleport_test.flags[1] == 1 &&
                   teleport_test.flags[2] == 1);
            uics_test.seated_answer = 1;
            assert(!strcmp(pstart_home(1), "seated"));
            uics_test.seated_answer = 0;
            pveh_in_suit = 1;
            assert(!strcmp(pstart_home(1), "suit"));
            pveh_in_suit = 0;
            pilot_slots[0].dead = 1;
            assert(!strcmp(pstart_home(1), "dead"));
            pilot_slots[0].dead = 0;
            pilot_slots[0].runtime = id + 1; /* the object is another ship's by now */
            assert(!strcmp(pstart_home(1), "no_ship"));
            pilot_slots[0].runtime = id;
            pslots[3].seated = 1;
            pslots[3].walking = 0;
            pslots[3].ship = home;
            assert(!strcmp(pstart_home(1), "taken") && teleport_test.calls == before + 1);
            pslots[3].seated = seated_was;
            pslots[3].walking = walks_was;
            pslots[3].ship = ship_was;
            pdeath_slots[0].lost = lost_was;
            pilot_slots[0] = was;
        }
        pdeath_armed = darmed;
        pveh_in_suit = in_suit;
        pfbody_armed = barmed;
        pilot_slots[0].dead = dead1;
        pilot_slot_count = count;
        ptele_room_handler = room_was;
        pstk_capture_slot = slot;
        pstk_scope_slot = scope;
        uics_goto_suits = suits0;
        uics_goto_applied = applied0;
        uics_goto_stale = stale0;
        teleport_test.calls = 0;
    }
    /* the claim: not armed or another entry is not this module's; outside a capture refused */
    {
        uint64_t frame[12] = {0}, ret = 7;
        frame[4] = 0x77;
        frame[3] = 0;
        frame[2] = 1;
        frame[1] = 1; /* rcx ship, dl allowcontrolling, r8b instant, r9b force */
        uics_armed = 0;
        uics_teleport_index = 12;
        assert(!uics_teleport_decide(12, frame, &ret) && !ret);
        uics_armed = 1;
        assert(!uics_teleport_decide(11, frame, &ret));
        pstk_capturing = 0;
        pstk_capture_slot = 1;
        ret = 7;
        (void)uics_teleport_decide(12, frame, &ret);
        assert(!ret && !uics_goto_captured && uics_goto_refused == 1 && uics_last == UICS_CLASS_TELEPORT);
        pstk_capturing = 1;
        /* the open map's teleport key (not instant): kept for the Lua core, no event; outside the player's own
         * UI not */
        {
            const LONG replaying = uirep_replaying;
            const DWORD thread = ui_thread;
            const LONG64 asked = uics_go_asked, refused = uics_goto_refused;
            const int depth = uirep_ui_depth;
            frame[1] = frame[2] = 0;
            uics_go = 0;
            uirep_replaying = 1;
            (void)uics_teleport_decide(12, frame, &ret);
            assert(!ret && !uics_go && uics_goto_refused == refused + 1);
            uirep_replaying = 0;
            ui_thread = GetCurrentThreadId();
            uirep_ui_depth = 1;
            assert(uics_teleport_decide(12, frame, &ret) == 1 && ret == 1 && uics_go == 0x77 &&
                   uics_go_take() == 0x77 && uics_goto_refused == refused + 1 && !uics_goto_captured);
            uirep_ui_depth = depth;
            ui_thread = thread;
            uirep_replaying = replaying;
            uics_go_asked = asked;
            uics_goto_refused = refused;
        }
    }
    /* Slot one keeps force and sets instant without taking control. */
    teleport_test.calls = 0;
    pstk_scope_slot = 0;
    const char *why = "-";
    assert(uics_goto_run(1, 0x77, 1, &why) && teleport_test.calls == 1 && teleport_test.ship == 0x77 &&
           !teleport_test.scope && !teleport_test.flags[0] && teleport_test.flags[1] == 1 &&
           teleport_test.flags[2] == 1 && uics_goto_applied == 1);
    uics_test.seated_answer = 1;
    assert(uics_goto_run(1, 0x77, 0, &why) && teleport_test.calls == 1 &&
           uics_goto_stale == 1); /* sits by then */
    uics_test.seated_answer = 0;
    /* Guests can apply only while walking in their own scope. */
    for (unsigned k = 3; k <= 8; k += 5) {
        const unsigned before = teleport_test.calls;
        const LONG64 st = uics_goto_stale, ap = uics_goto_applied;
        pfslots[k].walking = 1;
        pstk_scope_slot = 0;
        assert(uics_goto_run(k, 0x88, 0, &why) && teleport_test.calls == before && uics_goto_stale == st + 1);
        pstk_scope_slot = k == 3 ? 8 : 3;
        assert(uics_goto_run(k, 0x88, 0, &why) && teleport_test.calls == before && uics_goto_stale == st + 2);
        pstk_scope_slot = k;
        assert(uics_goto_run(k, 0x88, 0, &why) && teleport_test.calls == before + 1 &&
               teleport_test.scope == k && teleport_test.ship == 0x88 && !teleport_test.flags[0] &&
               teleport_test.flags[1] == 1 && !teleport_test.flags[2] && uics_goto_applied == ap + 1);
        pfslots[k].walking = 0;
        assert(uics_goto_run(k, 0x88, 0, &why) && teleport_test.calls == before + 1 &&
               uics_goto_stale == st + 3);
    }
    /* A sector one PC works out for all: the teleport waits, is done once in the step it opens, and is over after a minute,
     * with a ship that is gone, or for a player who sits by then. Slot 3 in its scope, slot 1 as X4's player. */
    {
        const uirep_fns fns_was = uirep_fn;
        const uint64_t issued = stats.issued;
        const int armed_was = pdeath_armed;
        pdeath_armed = 0;
        uirep_fn.enter = test_uics_arrival_enter;
        uirep_fn.leave = test_uics_arrival_leave;
        uics_arrival_test = test_uics_arrives;
        pfslots[3].walking = 1;
        for (unsigned k = 1; k <= 3; k += 2) {
            const unsigned before = teleport_test.calls;
            const LONG64 st = uics_goto_stale, ap = uics_goto_applied;
            stats.issued = 500;
            test_uics_arrival = 0;
            pstk_scope_slot = k == 1 ? 0 : k;
            assert(uics_goto_run(k, 0x88, 1, &why) && teleport_test.calls == before);
            pstk_scope_slot = 0;
            stats.issued++;
            assert(uics_arrivals_go(&why) && teleport_test.calls == before && uics_goto_stale == st);
            test_uics_arrival = 1;
            stats.issued++;
            assert(uics_arrivals_go(&why) && teleport_test.calls == before + 1 && teleport_test.ship == 0x88 &&
                   teleport_test.scope == (k == 1 ? 0 : k) && teleport_test.flags[2] == 1 &&
                   uics_goto_applied == ap + 1 && !pstk_scope_slot);
            assert(uics_arrivals_go(&why) && teleport_test.calls == before + 1); /* once */
            for (unsigned end = 0; end < 3; end++) {
                test_uics_arrival = 0;
                pstk_scope_slot = k == 1 ? 0 : k;
                assert(uics_goto_run(k, 0x88, 0, &why) && uics_arrivals[k].ship == 0x88);
                pstk_scope_slot = 0;
                stats.issued += end == 0 ? UICS_ARRIVAL_STEPS : 1;
                test_uics_arrival = end == 1 ? -1 : 0;
                uics_test.seated_answer = end == 2;
                pfslots[3].walking = end != 2;
                assert(uics_arrivals_go(&why) && teleport_test.calls == before + 1 && !uics_arrivals[k].ship &&
                       uics_goto_stale == st + 1 + end);
                uics_test.seated_answer = 0;
                pfslots[3].walking = 1;
            }
        }
        pfslots[3].walking = 0;
        uics_arrival_test = NULL;
        uirep_fn = fns_was;
        stats.issued = issued;
        pdeath_armed = armed_was;
    }
    /* no export (the entry not claimed): stale */
    uics_teleport_test = NULL;
    uics_teleport_index = UINT_MAX;
    pstk_scope_slot = 0;
    {
        const LONG64 st = uics_goto_stale;
        assert(uics_goto_run(1, 0x77, 0, &why) && uics_goto_stale == st + 1);
    }
    {
        char out[1024];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " goto=0:0:1:"));
    }
    uics_canon_seated_test = NULL;
    pslot_p1 = was_p1;
    uics_armed = armed;
    pfslot_armed = farmed;
    pstk_capturing = capturing;
    ptele_armed = tarmed;
    ptele_installed = tinstalled;
    ptele_failed = tfailed;
    pstk_capture_slot = slot;
    pstk_scope_slot = scope;
    uics_teleport_index = was_index;
    pfslots[3].walking = walking3;
    pfslots[8].walking = walking8;
    pfslots[3].fpc = fpc3;
    pfslots[8].fpc = fpc8;
    uics_goto_captured = uics_goto_refused = uics_goto_applied = uics_goto_stale = 0;
    InterlockedExchange64(&uics_stale, stale);
    InterlockedExchange64(&uics_applied, applied);
    InterlockedExchange64(&uics_refused, refused);
    puts("ui compslot: Go to Ship (TeleportPlayerTo) for slots 1, 3 and 8: who may, the claim's refusals, the event's shape, the apply in the slot's scope PASS");
}
/* The interact menu's Scan of a ship (header, scan): the claim peeks U::BasicScanAction and runs X4's own perform on this
 * client for slots 1, 2 and 8 (its StartScan is the UI replay's generic call), no event of this module; a class without a
 * verdict is still refused. Before 7 Dec the scan had no row and every player's menu Scan was refused. */
static void test_ui_compslot_scan(void) {
    static _Alignas(16) unsigned char cont[0x40], act[0x20], other[0x20];
    static void *vt[4], *vto[4];
    unsigned char *const saved_base = pnat_base;
    const DWORD thread = ui_thread;
    const LONG depth = uirep_ui_depth, replaying = uirep_replaying;
    const int stopped = uirep_stopped, armed = uics_armed, capturing = pstk_capturing;
    const unsigned slot = pstk_capture_slot, index = uics_index;
    const LONG64 captured = uics_captured, refused = uics_refused, scans = uics_scans;
    void *q;
    uics_slot_arg arg = {0x4242, "con_scan"};
    uint64_t frame[12] = {0}, ret = 7;
    memset(cont, 0, sizeof(cont));
    memset(act, 0, sizeof(act));
    memset(other, 0, sizeof(other));
    pnat_base = (unsigned char *)&vt[0] - UICS_CLASS_SCAN; /* the action's vtable at the class's RVA */
    q = &vt[0];
    memcpy(act, &q, 8);
    q = act;
    memcpy(cont + 0x10, &q, 8);
    assert(uics_class(cont, 0, 0) == UICS_CLASS_SCAN && !uics_verdict(1, UICS_CLASS_SCAN) &&
           !uics_verdict(2, UICS_CLASS_SCAN)); /* never an event */
    assert(uics_local_scan(1, UICS_CLASS_SCAN) && uics_local_scan(2, UICS_CLASS_SCAN) &&
           uics_local_scan(PILOT_SLOTS, UICS_CLASS_SCAN));
    assert(!uics_local_scan(0, UICS_CLASS_SCAN) && !uics_local_scan(PILOT_SLOTS + 1, UICS_CLASS_SCAN) &&
           !uics_local_scan(1, UICS_CLASS_HACK) && !uics_local_scan(2, UICS_CLASS_CONTROL));
    uics_perform_test[0] = test_uics_original_single;
    uics_perform_test[1] = test_uics_original_multi;
    uics_export_test = test_uics_export;
    uics_test.container = cont;
    uics_test.multi = 0;
    ui_thread = GetCurrentThreadId();
    uirep_ui_depth = 1;
    uirep_replaying = 0;
    uirep_stopped = 0;
    pstk_capturing = 1;
    uics_armed = 1;
    uics_index = 9;
    q = &arg;
    memcpy(&frame[4], &q, 8);
    frame[3] = 0; /* rcx the slot, edx the action's index */
    for (unsigned k = 1; k <= PILOT_SLOTS; k += (k == 2 ? PILOT_SLOTS - 2 : 1)) { /* slots 1, 2 and N */
        const unsigned before = uics_test.originals[0], exports = uics_test.exports;
        pstk_capture_slot = k;
        ret = 7;
        assert(uics_claim_decide(9, frame, &ret) == 1 && ret == 1);
        assert(uics_test.exports == exports + 2 && uics_test.originals[0] == before + 1 &&
               uics_test.component == 0x4242 && !strcmp(uics_test.connection, "con_scan"));
        assert(uics_captured == captured && uics_refused == refused && uics_last == UICS_CLASS_SCAN &&
               uics_mode == UICS_PASS);
    }
    assert(uics_scans == scans + 3);
    /* another class with no verdict: refused, nothing performed */
    q = &vto[0];
    memcpy(other, &q, 8);
    q = other;
    memcpy(cont + 0x10, &q, 8);
    {
        const unsigned before = uics_test.originals[0];
        pstk_capture_slot = 2;
        ret = 7;
        (void)uics_claim_decide(9, frame, &ret);
        assert(!ret && uics_test.originals[0] == before && uics_refused == refused + 1 &&
               uics_scans == scans + 3);
    }
    {
        char out[1024];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " scans=3"));
    }
    uics_perform_test[0] = uics_perform_test[1] = NULL;
    uics_export_test = NULL;
    pnat_base = saved_base;
    ui_thread = thread;
    uirep_ui_depth = depth;
    uirep_replaying = replaying;
    uirep_stopped = stopped;
    uics_armed = armed;
    pstk_capturing = capturing;
    pstk_capture_slot = slot;
    uics_index = index;
    InterlockedExchange64(&uics_captured, captured);
    InterlockedExchange64(&uics_refused, refused);
    InterlockedExchange64(&uics_scans, scans);
    puts("ui compslot: the interact menu's Scan (U::BasicScanAction) runs X4's own perform for slots 1, 2 and N, no event; another class refused PASS");
}
/* Synthetic lift entries for players one, three and eight. */

static struct {
    unsigned char players[PILOT_SLOTS + 1][16], entries[PILOT_SLOTS + 1][UICS_ENTRY_TIMES + 16];
    int has_entry[PILOT_SLOTS + 1], docked_answer;
    unsigned toggles, toggle_scope;
    unsigned char *toggled_by;
    unsigned char record[16];
} part_test = {.docked_answer = 1};
static unsigned char *test_uics_part_player(unsigned k) {
    return k >= 1 && k <= PILOT_SLOTS && (k == 1 || k == 3 || k == PILOT_SLOTS) ? part_test.players[k] : NULL;
}
static unsigned char *test_uics_part_entry(uics_part_object player, uics_part_object component,
                                           uics_part_object record) {
    (void)component;
    (void)record;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        if (player == part_test.players[k]) {
            return part_test.has_entry[k] ? part_test.entries[k] : NULL;
        }
    }
    return NULL;
}
static void test_uics_part_toggle(uics_part_object player, uics_part_object component,
                                  uics_part_object record) {
    unsigned char *entry = test_uics_part_entry(player, component, record);
    int state = 0;
    (void)component;
    (void)record;
    ++part_test.toggles;
    part_test.toggled_by = player;
    if (!entry) {
        return;
    }
    memcpy(&state, entry + UICS_ENTRY_STATE, 4);
    state = state == 2 ? 3 : state == 4 ? 1 : state;
    memcpy(entry + UICS_ENTRY_STATE, &state, 4);
}
static int test_uics_docked(unsigned char *component, unsigned char *record) {
    (void)component;
    (void)record;
    return part_test.docked_answer;
}
static unsigned char *test_uics_part_record(unsigned char *component, const char *name) {
    (void)component;
    return name && !strcmp(name, "conn_lift") ? part_test.record : NULL;
}
static void test_uics_part_toggle_scoped(uics_part_object player, uics_part_object component,
                                         uics_part_object record) {
    part_test.toggle_scope = pstk_scope_slot;
    test_uics_part_toggle(player, component, record);
}
static int test_uics_state(unsigned k) {
    int s = 0;
    memcpy(&s, part_test.entries[k] + UICS_ENTRY_STATE, 4);
    return s;
}
static void test_uics_states(int p1, int p3, int p8) {
    uics_entry_rest(part_test.entries[1], p1);
    uics_entry_rest(part_test.entries[3], p3);
    uics_entry_rest(part_test.entries[PILOT_SLOTS], p8);
}
static void test_uics_part_verdicts(void) {
    uics_parts_on = 0;
    assert(!uics_verdict(1, UICS_CLASS_TRIGGER) && !uics_verdict(3, UICS_CLASS_DOOR) &&
           !uics_verdict(PILOT_SLOTS, UICS_CLASS_TRIGGER));
    uics_parts_on = 1;
    for (unsigned k = 1; k <= PILOT_SLOTS; k += k == 1 ? 2 : PILOT_SLOTS - 3) {
        assert(uics_verdict(k, UICS_CLASS_TRIGGER) && uics_verdict(k, UICS_CLASS_DOOR));
    }
    assert(uics_is_part(UICS_CLASS_TRIGGER) && uics_is_part(UICS_CLASS_DOOR) &&
           !uics_is_part(UICS_CLASS_AIRLOCK) && !uics_is_bomb(UICS_CLASS_TRIGGER));
    {
        unsigned char data[UIREP_REF + 6 + 8];
        const char *why = "-";
        const int armed = uics_armed;
        memset(data, 0, sizeof(data));
        for (unsigned i = 0; i < 4; i++) {
            data[UIREP_REF + 1 + i] = (unsigned char)(UICS_CLASS_TRIGGER >> (8 * i));
        }
        data[UIREP_REF + 5] = 8;
        memcpy(data + UIREP_REF + 6, "conn_lift", 8);
        uics_armed = 1;
        assert(uics_event_ok(1, UICS_OP, data, sizeof(data), &why) &&
               uics_event_ok(3, UICS_OP, data, sizeof(data), &why) &&
               uics_event_ok(PILOT_SLOTS, UICS_OP, data, sizeof(data), &why));
        uics_parts_on = 0;
        why = "-";
        assert(!uics_event_ok(3, UICS_OP, data, sizeof(data), &why) && !strcmp(why, "ui_compslot_class"));
        uics_parts_on = 1;
        uics_armed = armed;
    }
}

/* 0.26.5.9: only the completed, unlocked and idle booth of the travelling slot rests. */
static void test_uics_own_booth(unsigned char *p3, unsigned char *component, unsigned char *record) {
    test_uics_states(1, 1, 1);
    uics_transporter_rest(p3, component, record);
    assert(test_uics_state(3) == 4 && test_uics_state(1) == 1 && test_uics_state(PILOT_SLOTS) == 1);
    test_uics_states(1, 3, 1);
    part_test.entries[3][UICS_ENTRY_LOCKED] = 1;
    uics_transporter_rest(p3, component, record);
    assert(test_uics_state(3) == 3);
    part_test.entries[3][UICS_ENTRY_LOCKED] = 0;
    uics_entry_set(part_test.entries[3], UICS_ENTRY_COUNT, 1);
    uics_transporter_rest(p3, component, record);
    assert(test_uics_state(3) == 3);
    uics_entry_set(part_test.entries[3], UICS_ENTRY_COUNT, 0);
    uics_entry_set(part_test.entries[3], UICS_ENTRY_QUEUED, 4);
    uics_transporter_rest(p3, component, record);
    assert(test_uics_state(3) == 3);
    uics_entry_set(part_test.entries[3], UICS_ENTRY_QUEUED, 0x23);
    uics_transporter_rest(p3, component, record);
    assert(test_uics_state(3) == 4 && !uics_entry_int(part_test.entries[3], UICS_ENTRY_QUEUED));
}

static void test_uics_part_motion(unsigned char *p1, unsigned char *p3, unsigned char *p8) {
    unsigned char component[16], record[16];
    test_uics_own_booth(p3, component, record);
    test_uics_states(2, 4, 4);
    part_test.toggles = 0;
    assert(!uics_part_press(p3, p1, component, record, NULL) && part_test.toggles == 1 &&
           part_test.toggled_by == p3);
    assert(test_uics_state(1) == 3 && test_uics_state(3) == 4 && test_uics_state(PILOT_SLOTS) == 4);
    assert(!strcmp(uics_part_press(p8, p1, component, record, NULL), "moving") && part_test.toggles == 1);
    uics_entry_set(part_test.entries[1], UICS_ENTRY_STATE, 4);
    assert(!uics_part_press(p8, p1, component, record, NULL) && part_test.toggled_by == p8 &&
           part_test.toggles == 2);
    assert(test_uics_state(1) == 1 && test_uics_state(PILOT_SLOTS) == 2 && test_uics_state(3) == 2);
    uics_entry_set(part_test.entries[1], UICS_ENTRY_STATE, 2);

    assert(!uics_part_press(p1, p1, component, record, NULL) && part_test.toggled_by == p1 &&
           test_uics_state(1) == 3 && test_uics_state(3) == 4 && test_uics_state(PILOT_SLOTS) == 4);

    part_test.has_entry[1] = 0;
    test_uics_states(0, 2, 2);
    assert(!uics_part_press(p3, p1, component, record, NULL) && part_test.toggled_by == p3 &&
           test_uics_state(3) == 4 && test_uics_state(PILOT_SLOTS) == 4);
    assert(!uics_part_press(p8, p1, component, record, NULL) && part_test.toggled_by == p8 &&
           test_uics_state(PILOT_SLOTS) == 2 && test_uics_state(3) == 2);

    part_test.has_entry[1] = 1;
    part_test.has_entry[3] = 0;
    test_uics_states(4, 0, 4);
    {
        const LONG64 p1s = uics_part_p1;
        assert(!uics_part_press(p3, p1, component, record, NULL) && part_test.toggled_by == p1 &&
               uics_part_p1 == p1s + 1 && test_uics_state(1) == 1);
    }

    part_test.has_entry[1] = part_test.has_entry[3] = 0;
    part_test.toggles = 0;
    assert(!strcmp(uics_part_press(p3, p1, component, record, NULL), "no_entry") && !part_test.toggles);
    part_test.has_entry[1] = part_test.has_entry[3] = 1;
    test_uics_states(2, 2, 2);
    part_test.docked_answer = 0;
    assert(!strcmp(uics_part_press(PILOT_SLOTS == 8 ? p8 : p3, p1, component, record, NULL), "undocked") &&
           !part_test.toggles && test_uics_state(1) == 2);
    part_test.docked_answer = 1;
}

static void test_uics_part_scope(unsigned char *p1, unsigned char *p3, unsigned char *p8) {
    unsigned char component[16];
    {
        const unsigned scope = pstk_scope_slot;
        const int farmed = pfslot_armed;
        unsigned char fpc[PILOT_SLOTS + 1][16];
        const int walking3 = pfslots[3].walking, walking8 = pfslots[PILOT_SLOTS].walking;
        unsigned char *const fpc3 = pfslots[3].fpc, *const fpc8 = pfslots[PILOT_SLOTS].fpc;
        uics_part_record_test = test_uics_part_record;
        uics_toggle_test = test_uics_part_toggle_scoped;
        pfslot_armed = 1;
        part_test.has_entry[1] = part_test.has_entry[3] = part_test.has_entry[PILOT_SLOTS] = 1;
        for (unsigned k = 3; k <= PILOT_SLOTS; k += PILOT_SLOTS - 3) {
            unsigned char *const pk = k == 3 ? p3 : p8;
            test_uics_states(4, 4, 4);
            part_test.toggles = 0;
            pfslots[k].walking = 1;
            pfslots[k].fpc = fpc[k];
            pstk_scope_slot = 0;
            assert(!strcmp(uics_part_run(k, component, "conn_lift"), "scope") && !part_test.toggles);
            pstk_scope_slot = k == 3 ? PILOT_SLOTS : 3;
            assert(!strcmp(uics_part_run(k, component, "conn_lift"), "scope") && !part_test.toggles);
            pstk_scope_slot = k;
            pfslots[k].walking = 0;
            assert(!strcmp(uics_part_run(k, component, "conn_lift"), "scope") && !part_test.toggles);
            pfslots[k].walking = 1;
            part_test.toggles = 0;
            test_uics_states(4, 4, 4);
            assert(!uics_part_run(k, component, "conn_lift") && part_test.toggles == 1 &&
                   part_test.toggled_by == pk && part_test.toggle_scope == k);
            assert(!strcmp(uics_part_run(k, component, "other"), "record"));
            uics_entry_set(part_test.entries[1], UICS_ENTRY_STATE, 2);
        }
        pstk_scope_slot = 0;
        test_uics_states(4, 4, 4);
        part_test.toggles = 0;
        assert(!uics_part_run(1, component, "conn_lift") && part_test.toggled_by == p1 &&
               part_test.toggle_scope == 0);
        pfslots[3].walking = walking3;
        pfslots[PILOT_SLOTS].walking = walking8;
        pfslots[3].fpc = fpc3;
        pfslots[PILOT_SLOTS].fpc = fpc8;
        pfslot_armed = farmed;
        pstk_scope_slot = scope;
        uics_part_record_test = NULL;
        uics_toggle_test = test_uics_part_toggle;
    }
}

static void test_uics_part_template(void) {
    {
        static unsigned char records[3 * UICS_RECORD_SIZE], template_[UICS_TEMPLATE_RECORDS + 16],
                ship[UICS_TEMPLATE + 8];
        const char *names[3] = {"Connection07", "con_seat", "Connection01"};
        uint64_t hashes[3];
        for (unsigned i = 0; i < 3; i++) {
            uint64_t h = 0x811c9dc5u;
            for (const char *c = names[i]; *c; c++) {
                h = h * 0x1000193u ^ (uint64_t)(unsigned char)*c;
            }
            hashes[i] = h;
        }
        for (unsigned i = 0; i < 3; i++) {
            for (unsigned j = i + 1; j < 3; j++) {
                if (hashes[j] < hashes[i]) {
                    uint64_t h = hashes[i];
                    hashes[i] = hashes[j];
                    hashes[j] = h;
                    const char *s = names[i];
                    names[i] = names[j];
                    names[j] = s;
                }
            }
        }
        for (unsigned i = 0; i < 3; i++) {
            memcpy(records + i * UICS_RECORD_SIZE + UICS_RECORD_HASH, &hashes[i], 8);
        }
        unsigned char *begin = records, *end = records + sizeof(records), *tp = template_;
        memcpy(template_ + UICS_TEMPLATE_RECORDS, &begin, 8);
        memcpy(template_ + UICS_TEMPLATE_RECORDS + 8, &end, 8);
        memcpy(ship + UICS_TEMPLATE, &tp, 8);
        for (unsigned i = 0; i < 3; i++) {
            assert(uics_part_record(ship, names[i]) == records + i * UICS_RECORD_SIZE);
        }
        assert(!uics_part_record(ship, "Connection08") && !uics_part_record(ship, "") &&
               !uics_part_record(NULL, "Connection07"));
    }
}

/* A rider can leave a moving platform or start a second trip from a new position. */
static void test_ui_compslot_lift(void) {
    static unsigned char ship[16], ship_room[16], station_room[16];
    const uint64_t ship_id = 16962;
    pflift_reset();
    /* Slot 2 presses. Slot 3 stood here recently, 4 walked off and 5 is on another object. */
    pflift_ground_ship[3] = ship_id;
    pflift_ground_at[3] = 99.6;
    pflift_ground_ship[4] = ship_id;
    pflift_ground_at[4] = 97.0;
    pflift_ground_ship[5] = 119;
    pflift_ground_at[5] = 100.0;
    assert(pflift_rider(2, ship_id, 100.0, 2) && pflift_rider(3, ship_id, 100.0, 2) &&
           !pflift_rider(4, ship_id, 100.0, 2) && !pflift_rider(5, ship_id, 100.0, 2));
    assert(!pflift_rider(3, ship_id, 99.0, 2) &&
           !pflift_rider(2, ship_id, 100.0, 0)); /* a later floor never counts; player 1 pressed */
    assert(pflift_rider(3, ship_id, 100.0, 0)); /* player 1's press: slot 3 still rides */
    pflift_start(2, ship, ship_id, ship_room, 103.5);
    pflift_start(3, ship, ship_id, ship_room, 103.5);
    assert(pflift_windows == 2 && pflift[2].move && pflift[2].room == ship_room && !pflift[4].room);
    /* Hold the ship room despite a brief switch to the station floor. */
    assert(pflift_decide(2, ship_room, station_room, 100.1, 1, -2.2f, -0.2f) && pflift[2].anchored);
    assert(pflift_decide(2, ship_room, station_room, 102.0, 1, -2.1f, -0.1f) && pflift_held == 2);
    assert(!pflift_decide(2, ship_room, ship_room, 102.0, 1, -2.1f,
                          -0.1f)); /* into its own room: nothing to hold */
    assert(!pflift_decide(2, station_room, ship_room, 102.0, 1, -2.1f,
                          -0.1f)); /* from another room: not the window's */
    assert(pflift_decide(2, ship_room, station_room, 102.1, 0, 0.0f,
                         0.0f)); /* no place read: held inside the window */
    /* The second rider steps off. Further changes pass. */
    assert(pflift_decide(3, ship_room, station_room, 100.2, 1, -2.0f, 0.0f));
    assert(!pflift_decide(3, ship_room, station_room, 100.8, 1, -0.6f, 0.0f) && pflift_ended == 1 &&
           !pflift[3].room);
    assert(!pflift_decide(3, ship_room, station_room, 100.9, 1, -2.0f, 0.0f));
    /* the ride is over: the window ends, X4's floor step decides again */
    assert(!pflift_decide(2, ship_room, station_room, 103.6, 1, -2.1f, -0.1f) && !pflift[2].room);
    /* down, then up: a press while riding gives the new ride's window with a fresh anchor */
    pflift_start(2, ship, ship_id, ship_room, 105.0);
    assert(pflift_decide(2, ship_room, station_room, 104.0, 1, -2.2f, -0.2f));
    pflift_start(2, ship, ship_id, ship_room, 108.0);
    assert(pflift[2].move && !pflift[2].anchored && pflift[2].until == 108.0 && pflift_windows == 4);
    assert(pflift_decide(2, ship_room, station_room, 107.9, 1, -1.5f, -0.2f) && pflift[2].x == -1.5f);
    assert(!pflift_room_hold(1, ship_room, station_room) &&
           !pflift_room_hold(PILOT_SLOTS + 1, ship_room, station_room));
    pflift_reset();
    assert(!pflift[2].room && !pflift_windows && !pflift_held && !pflift_ground_ship[3]);
}

/* A two-list lift in both players' memories. The platform and button share a group.
 * A door with a box and an unrelated hatch have no group. */
#define TEST_UICSG_NONE 81
typedef struct {
    unsigned char player[UICS_MEMORY + 16], head[64], node[64];
    unsigned char vectors[2][24], rows[2][32], entries[2][2 * UICS_MEMORY_STRIDE];
} test_uicsg_memory;
typedef struct {
    unsigned char records[4 * UICS_RECORD_SIZE], ship[UICS_TEMPLATE + 8];
    unsigned char template_[UICS_TEMPLATE_RECORDS + 16];
    unsigned char box[16];
    test_uicsg_memory memory[2];
} test_uicsg_fixture;

static test_uicsg_fixture *test_uicsg_get(void) {
    static test_uicsg_fixture fixture;
    return &fixture;
}

static unsigned char *test_uicsg_rec(unsigned i) {
    return test_uicsg_get()->records + i * UICS_RECORD_SIZE;
}

static unsigned test_uicsg_list(const unsigned char *record) {
    uint64_t flags;
    memcpy(&flags, record + UICS_RECORD_FLAGS, 8);
    return (flags & UICS_RECORD_ABOVE) ? 1u : 0u;
}

static unsigned char *test_uicsg_entry(unsigned k, unsigned i) {
    const unsigned list = test_uicsg_list(test_uicsg_rec(i));
    unsigned at = 0;
    for (unsigned j = 0; j < i; j++) {
        at += test_uicsg_list(test_uicsg_rec(j)) == list;
    }
    return test_uicsg_get()->memory[k - 1].entries[list] + at * UICS_MEMORY_STRIDE;
}

static unsigned char *test_uicsg_player(unsigned k) {
    return k == 1 || k == 2 ? test_uicsg_get()->memory[k - 1].player : NULL;
}

static unsigned char *test_uicsg_lookup(uics_part_object player, uics_part_object component,
                                        uics_part_object record) {
    unsigned char *const link = record;
    const int g = uics_entry_int(link, UICS_RECORD_GROUP);
    for (unsigned k = 1; k <= 2; k++) {
        if (player != test_uicsg_player(k) || component != test_uicsg_get()->ship) {
            continue;
        }
        for (unsigned i = 0; i < 4; i++) {
            const int h = uics_entry_int(test_uicsg_rec(i), UICS_RECORD_GROUP);
            if (test_uicsg_list(test_uicsg_rec(i)) == test_uicsg_list(link) &&
                (test_uicsg_rec(i) == link || (g != TEST_UICSG_NONE && h == g))) {
                return test_uicsg_entry(k, i);
            }
        }
    }
    return NULL;
}

static void test_uicsg_toggle(uics_part_object player, uics_part_object component, uics_part_object record) {
    unsigned char *const entry = test_uicsg_lookup(player, component, record);
    assert(entry);
    const int state = uics_entry_int(entry, UICS_ENTRY_STATE), g = uics_entry_int(record, UICS_RECORD_GROUP);
    const int to = state == 2 ? 3 : state == 4 ? 1 : state;
    const unsigned k = player == test_uicsg_player(1) ? 1 : 2;
    for (unsigned i = 0; i < 4; i++) {
        if (g != TEST_UICSG_NONE && uics_entry_int(test_uicsg_rec(i), UICS_RECORD_GROUP) == g) {
            uics_entry_set(test_uicsg_entry(k, i), UICS_ENTRY_STATE, to);
        }
    }
    uics_entry_set(entry, UICS_ENTRY_STATE, to);
}

static int test_uicsg_state(unsigned k, unsigned i) {
    return uics_entry_int(test_uicsg_entry(k, i), UICS_ENTRY_STATE);
}

static void test_uicsg_pointer(unsigned char *where, unsigned char *what) {
    memcpy(where, &what, 8);
}

static void test_uicsg_setup(void) {
    test_uicsg_fixture *const f = test_uicsg_get();
    memset(f, 0, sizeof(*f));
    const uint64_t flags[4] = {0, UICS_RECORD_ABOVE, UICS_RECORD_ABOVE, 0};
    for (unsigned i = 0; i < 4; i++) {
        const uint64_t hash = 4096u + i;
        memcpy(test_uicsg_rec(i) + UICS_RECORD_HASH, &hash, 8);
        uics_entry_set(test_uicsg_rec(i), UICS_RECORD_GROUP, i < 2 ? 7 : TEST_UICSG_NONE);
        memcpy(test_uicsg_rec(i) + UICS_RECORD_FLAGS, &flags[i], 8);
    }
    test_uicsg_pointer(f->template_ + UICS_TEMPLATE_RECORDS, f->records);
    test_uicsg_pointer(f->template_ + UICS_TEMPLATE_RECORDS + 8, f->records + sizeof(f->records));
    test_uicsg_pointer(f->ship + UICS_TEMPLATE, f->template_);
    for (unsigned k = 1; k <= 2; k++) {
        test_uicsg_memory *const m = &f->memory[k - 1];
        test_uicsg_pointer(m->player + UICS_MEMORY, m->head);
        test_uicsg_pointer(m->head, m->node);
        test_uicsg_pointer(m->node, m->head);
        test_uicsg_pointer(m->node + 16, f->ship);
        for (unsigned list = 0; list < 2; list++) {
            test_uicsg_pointer(m->node + UICS_MEMORY_LISTS + 8 * list, m->vectors[list]);
            test_uicsg_pointer(m->vectors[list], m->rows[list]);
            test_uicsg_pointer(m->vectors[list] + 8, m->rows[list] + 32);
            test_uicsg_pointer(m->rows[list], f->ship);
            test_uicsg_pointer(m->rows[list] + 8, m->entries[list]);
            test_uicsg_pointer(m->rows[list] + 16, m->entries[list] + 2 * UICS_MEMORY_STRIDE);
        }
        for (unsigned i = 0; i < 4; i++) {
            test_uicsg_pointer(test_uicsg_entry(k, i), test_uicsg_rec(i));
            uics_entry_rest(test_uicsg_entry(k, i), 2);
        }
        test_uicsg_pointer(test_uicsg_entry(k, 2) + 8, f->box);
    }
    uics_parts_on = uics_group_after_on = uics_group_update_on = 1;
    uics_group_none_tested = 1;
    uics_group_none_test = TEST_UICSG_NONE;
    uics_entry_test = test_uicsg_lookup;
    uics_toggle_test = test_uicsg_toggle;
    uics_docked_test = test_uics_docked;
    uics_slot_player_test = test_uicsg_player;
}

static void test_uicsg_ride(unsigned char *ship, unsigned char *platform, unsigned char *button) {
    unsigned char *const p1 = test_uicsg_player(1), *const p2 = test_uicsg_player(2);
    const LONG64 calls = uics_group_calls;
    assert(!uics_part_press(p2, p1, ship, platform, NULL));
    assert(test_uicsg_state(1, 0) == 3 && test_uicsg_state(2, 0) == 4);
    assert(test_uicsg_state(2, 1) == 4 && uics_group_calls == calls + 1);
    assert(test_uicsg_state(2, 2) == 2 && test_uicsg_state(2, 3) == 2);
    uics_entry_rest(test_uicsg_entry(1, 0), 4);
    uics_entry_rest(test_uicsg_entry(1, 1), 4);
    assert(!uics_part_press(p2, p1, ship, button, NULL));
    assert(test_uicsg_state(2, 1) == 2 && test_uicsg_state(2, 0) == 2);
    uics_entry_rest(test_uicsg_entry(1, 0), 2);
    uics_entry_rest(test_uicsg_entry(1, 1), 2);

    /* The control run leaves the call button moving. Only an update can now end it. */
    uics_group_after_on = uics_group_update_on = 0;
    assert(!uics_part_press(p2, p1, ship, platform, NULL) && test_uicsg_state(2, 1) == 3);
    assert(!uics_memory_rest(p2) && test_uicsg_state(2, 1) == 3);
    uics_group_update_on = 1;
    uics_entry_set(test_uicsg_entry(2, 2), UICS_ENTRY_STATE, 1);
    uics_entry_set(test_uicsg_entry(2, 3), UICS_ENTRY_STATE, 1);
    assert(uics_memory_rest(p2) == 2 && test_uicsg_state(2, 1) == 4);
    assert(test_uicsg_state(2, 3) == 2 && test_uicsg_state(2, 2) == 1);
    assert(!uics_memory_rest(p1) && test_uicsg_state(1, 0) == 3);
    /* X4LS_DOOR_REST (default off): a boxed trigger with the nearby flag finishes the direction it took when nothing
     * is counted, queued or locked; never player 1's. */
    {
        unsigned char *const door = test_uicsg_entry(2, 2), *const first = test_uicsg_entry(1, 2);
        uint64_t old_flags = 0;
        memcpy(&old_flags, test_uicsg_rec(2) + UICS_RECORD_FLAGS, 8);
        const uint64_t nearby = old_flags | UICS_RECORD_NEARBY;
        const int old_rest = uics_door_rest_on;
        const LONG64 opened = uics_door_opened, closed = uics_door_closed, busy = uics_door_busy;
        char out[4096];
        uics_door_rest_on = 1;
        assert(!uics_memory_rest(p2) && test_uicsg_state(2, 2) == 1); /* a box without the nearby flag */
        memcpy(test_uicsg_rec(2) + UICS_RECORD_FLAGS, &nearby, 8);
        uics_door_rest_on = 0;
        assert(!uics_memory_rest(p2) && test_uicsg_state(2, 2) == 1);
        uics_door_rest_on = 1;
        uics_entry_rest(first, 1);
        assert(!uics_memory_rest(p1) && test_uicsg_state(1, 2) == 1);
        assert(!uics_memory_rest(p2) && test_uicsg_state(2, 2) == 2); /* opening on arrival */
        uics_entry_rest(door, 3);
        assert(!uics_memory_rest(p2) && test_uicsg_state(2, 2) == 4); /* closed before returning */
        for (unsigned c = 0; c < 3; c++) {
            uics_entry_rest(door, 1);
            const unsigned field = c == 0 ? UICS_ENTRY_COUNT : c == 1 ? UICS_ENTRY_QUEUED : UICS_ENTRY_LOCKED;
            uics_entry_set(door, field, 1);
            assert(!uics_memory_rest(p2) && test_uicsg_state(2, 2) == 1 && uics_entry_int(door, field) == 1);
            uics_entry_set(door, field, 0);
        }
        assert(uics_door_opened == opened + 1 && uics_door_closed == closed + 1 &&
               uics_door_busy == busy + 3);
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " door_rest="));
        memcpy(test_uicsg_rec(2) + UICS_RECORD_FLAGS, &old_flags, 8);
        uics_entry_rest(first, 2);
        uics_door_rest_on = old_rest;
        uics_door_opened = opened;
        uics_door_closed = closed;
        uics_door_busy = busy;
        /* The switch, read with X4LS_LIFT_RIDE at arming: on unless X4LS_DOOR_REST=0 (release bcda4535a). */
        const int module_on = pflift_module_on; /* the read below sets every lift switch */
        char saved[8];
        const DWORD had = GetEnvironmentVariableA("X4LS_DOOR_REST", saved, sizeof(saved));
        SetEnvironmentVariableA("X4LS_DOOR_REST", NULL);
        pflift_switch_read();
        assert(uics_door_rest_on);
        SetEnvironmentVariableA("X4LS_DOOR_REST", "0");
        pflift_switch_read();
        assert(!uics_door_rest_on);
        SetEnvironmentVariableA("X4LS_DOOR_REST", "1");
        pflift_switch_read();
        assert(uics_door_rest_on);
        SetEnvironmentVariableA("X4LS_DOOR_REST", had && had < sizeof(saved) ? saved : NULL);
        pflift_switch_read();
        uics_door_rest_on = old_rest;
        pflift_module_on = module_on;
    }
    uics_entry_rest(test_uicsg_entry(2, 2), 2);
    uics_group_after_on = 1;
}

/* The lift of a large ship (pflift_hull, release ec5a20107): the pressed component is the ship itself (a small ship's
 * cockpit lift), or a part under the ship's cockpit room (a carrier's hangar-bay lift: the ship above, the cockpit room
 * held), not a part elsewhere in the ship (why=room), nothing without a ship above (why=ship); X4LS_LIFT_HULL=0: only
 * the ship itself. */
static int test_pfh_isa(x4_component self, int cls) {
    const unsigned char kind = ((unsigned char *)self.raw)[0x80];
    return (cls == X4_COMPONENT_CLASS_OCCUPIABLE_SHIP && kind == 1) || (cls == X4_CLASS_ID_ROOM && kind == 2);
}
static uics_part_object test_pfh_cockpit_room;
static uics_part_object *test_pfh_cockpit(uics_part_object ship, uics_part_object *out) {
    (void)ship;
    *out = test_pfh_cockpit_room;
    return out;
}
static void test_pfh_component(unsigned char *c, void **vtable, uint64_t id, void *parent,
                               unsigned char ship) {
    memset(c, 0, 0x90);
    memcpy(c, &vtable, 8);
    memcpy(c + 8, &id, 8);
    memcpy(c + 0x70, &parent, 8);
    c[0x80] = ship;
}
/* X4LS_LIFT_FLOOR (pflift_ride_room): a rider on a fighter docked on a carrier's deck is held in the deck's room
 * when the fighter's own lift is pressed; a different hull, an explicit part, a station floor or no floor keep the
 * cockpit room. */
static void test_ui_compslot_lift_floor(void) {
    static void *vt[X4_SLOT_COMPONENT_IS_CLASS + 1];
    static _Alignas(16) unsigned char carrier[0x90], deck[0x90], fighter[0x90], cockpit[0x90], platform[0x90];
    static _Alignas(16) unsigned char station[0x90], fpc[X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR + 8];
    const int saved = pflift_floor_on;
    const LONG64 used = pflift_floor_used, changed = pflift_floor_changed;
    vt[X4_SLOT_COMPONENT_IS_CLASS] = (void *)test_pfh_isa;
    test_pfh_component(carrier, vt, 1, NULL, 1);
    test_pfh_component(deck, vt, 2, carrier, 2);
    test_pfh_component(fighter, vt, 3, deck, 1);
    test_pfh_component(cockpit, vt, 4, fighter, 2);
    test_pfh_component(platform, vt, 5, deck, 0);
    test_pfh_component(station, vt, 6, NULL, 2);
    unsigned char *ground = fighter;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &ground, 8);
    pflift_floor_on = 0;
    assert(pflift_ride_room(fighter, fighter, cockpit, fpc) == cockpit);
    pflift_floor_on = 1;
    assert(pflift_ride_room(fighter, fighter, cockpit, fpc) == deck);
    assert(pflift_floor_used == used + 1 && pflift_floor_changed == changed + 1);
    assert(pflift_ride_room(carrier, carrier, cockpit, fpc) == cockpit); /* rider on a different hull */
    ground = platform;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &ground, 8);
    assert(pflift_ride_room(carrier, carrier, cockpit, fpc) == deck);
    assert(pflift_ride_room(platform, carrier, cockpit, fpc) == cockpit); /* explicit part owner */
    test_pfh_component(fighter, vt, 3, station, 1);
    ground = fighter;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &ground, 8);
    assert(pflift_ride_room(fighter, fighter, cockpit, fpc) == cockpit); /* station dock */
    memset(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, 0, 8);
    assert(pflift_ride_room(fighter, fighter, cockpit, fpc) == cockpit);
    assert(pflift_ride_room(fighter, fighter, cockpit, NULL) == cockpit);
    {
        char out[8192];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " lift_floor=1:"));
    }
    pflift_floor_on = saved;
    pflift_floor_used = used;
    pflift_floor_changed = changed;
}
static int test_pfh_time(double *now) {
    *now = 100.0;
    return 1;
}
/* X4LS_LIFT_MODULE (pflift_module_control / pflift_module_room, release 24bc93c50): a carrier's hangar platform is
 * its own walkable module in a docking bay; only the platform's controls with the switch on, only the presser on the
 * module's floor in a bay right under it with a ship above the module; the module itself is latched for the ride.
 * A press with a platform control's name that fails the presser, floor or room check keeps the hull path (release
 * 0a16fceb8): other riders' lift rides are kept, a walking presser off the module counts as missed. */
static void test_ui_compslot_lift_module(void) {
    { /* the switch: on unless X4LS_LIFT_MODULE=0 (release 00bf1cdf4) */
        const int ride = pflift_on, hull = pflift_hull_on, floor_on = pflift_floor_on,
                  module_on = pflift_module_on, rest = uics_door_rest_on;
        char saved[8];
        const DWORD had = GetEnvironmentVariableA("X4LS_LIFT_MODULE", saved, sizeof(saved));
        SetEnvironmentVariableA("X4LS_LIFT_MODULE", NULL);
        pflift_switch_read();
        assert(pflift_module_on);
        SetEnvironmentVariableA("X4LS_LIFT_MODULE", "0");
        pflift_switch_read();
        assert(!pflift_module_on);
        SetEnvironmentVariableA("X4LS_LIFT_MODULE", "1");
        pflift_switch_read();
        assert(pflift_module_on);
        SetEnvironmentVariableA("X4LS_LIFT_MODULE", had && had < sizeof(saved) ? saved : NULL);
        char rest_saved[8];
        const DWORD rest_had = GetEnvironmentVariableA("X4LS_DOOR_REST", rest_saved, sizeof(rest_saved));
        SetEnvironmentVariableA("X4LS_DOOR_REST", NULL);
        pflift_switch_read();
        assert(uics_door_rest_on);
        SetEnvironmentVariableA("X4LS_DOOR_REST", "0");
        pflift_switch_read();
        assert(!uics_door_rest_on);
        SetEnvironmentVariableA("X4LS_DOOR_REST",
                                rest_had && rest_had < sizeof(rest_saved) ? rest_saved : NULL);
        pflift_on = ride;
        pflift_hull_on = hull;
        pflift_floor_on = floor_on;
        pflift_module_on = module_on;
        uics_door_rest_on = rest;
    }
    static void *vt[X4_SLOT_COMPONENT_IS_CLASS + 1];
    static _Alignas(16) unsigned char ship[0x90], module[0x90], bay[0x90], bridge[0x90], player[0x90];
    static _Alignas(16) unsigned char fpc[X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR + 8];
    const int enabled = pflift_module_on, on = pflift_on, walking = pslots[2].walking;
    unsigned char *const old_player = pslots[2].player;
    const pflift_window old_window = pflift[2];
    const LONG64 windows = pflift_windows, held = pflift_held;
    const unsigned old_count = pflift_shape_count;
    unsigned char old_shapes[sizeof(pflift_shapes)];
    memcpy(old_shapes, pflift_shapes, sizeof(old_shapes));
    vt[X4_SLOT_COMPONENT_IS_CLASS] = (void *)test_pfh_isa;
    test_pfh_component(ship, vt, 1, NULL, 1);
    test_pfh_component(module, vt, 2, ship, 0);
    test_pfh_component(bay, vt, 3, module, 2);
    test_pfh_component(bridge, vt, 4, ship, 2);
    test_pfh_component(player, vt, 5, bay, 0);
    unsigned char *floor_object = module;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &floor_object, 8);
    pflift_module_on = 0;
    assert(!pflift_module_control("connectionforanim_elevator_01_platformbutton"));
    pflift_module_on = 1;
    assert(pflift_module_control("connectionforanim_elevator_01_platformbutton"));
    assert(pflift_module_control("connectionforanim_elevator_01_swithbottom"));
    assert(!pflift_module_control(NULL) && !pflift_module_control("connectionforanim_elevator_01_exit_01l"));
    unsigned char *owner = NULL;
    assert(!pflift_up(module, X4_CLASS_ID_ROOM) && pflift_module_room(module, player, fpc, &owner) == bay &&
           owner == ship);
    owner = NULL;
    assert(!pflift_module_room(ship, player, fpc, &owner) &&
           !pflift_module_room(module, player, NULL, &owner));
    test_pfh_component(player, vt, 5, bridge, 0);
    assert(!pflift_module_room(module, player, fpc, &owner));
    test_pfh_component(player, vt, 5, bay, 0);
    test_pfh_component(module, vt, 2, NULL, 0);
    assert(!pflift_module_room(module, player, fpc, &owner) && !owner); /* no ship above the module */
    test_pfh_component(module, vt, 2, ship, 0);
    {
        char out[8192];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " lift_module="));
    }
    pflift_on = 1;
    pslots[2].player = player;
    pslots[2].walking = 1;
    int (*const time_before)(double *) = pnat_fn.time;
    const int foot = pfslot_armed, armed = pflift_armed, floor_on = pflift_floor_on, hull = pflift_hull_on;
    const pfslot_slot foot_slot = pfslots[2];
    const pflift_cockpit_fn cockpit = pflift_cockpit;
    const uics_part_object old_cockpit = test_pfh_cockpit_room;
    const char *const why = pflift_why;
    const LONG64 timed = pflift_timed, rides = pflift_module_rides, missed = pflift_module_missed;
    pnat_fn.time = test_pfh_time;
    pfslot_armed = pflift_armed = 1;
    pfslots[2].walking = 1;
    pfslots[2].fpc = fpc;
    pflift_floor_on = pflift_hull_on = 0;
    pflift_cockpit = test_pfh_cockpit;
    test_pfh_cockpit_room = bridge;
    unsigned char entry[UICS_ENTRY_TIMES + 16] = {0};
    const double times[2] = {100.0, 4.5};
    memcpy(entry + UICS_ENTRY_TIMES, times, sizeof(times));
    /* A hull action with the same name must still reach the cockpit, including for a native presser. */
    const char *const button = "connectionforanim_elevator_01_platformbutton";
    unsigned char first_player[16] = {0};
    const uint64_t recent = pflift_ground_ship[2];
    const double at = pflift_ground_at[2];
    pflift_ground_ship[2] = 1;
    pflift_ground_at[2] = 99.5;
    pflift_press(first_player, ship, entry, button);
    assert(pflift[2].ship == ship && pflift[2].room == bridge && pflift_windows == windows + 1);
    assert(pflift_module_missed == missed);
    pflift_ground_ship[2] = recent;
    pflift_ground_at[2] = at;
    pflift_press(player, ship, entry, button);
    assert(pflift[2].ship == ship && pflift[2].room == bridge && pflift_module_missed == missed + 1);
    assert(pflift_module_rides == rides && pflift_windows == windows + 2);
    pflift_module_on = 0;
    pflift_press(player, module, entry, button);
    assert(pflift_windows == windows + 2 && pflift[2].room == bridge && !strcmp(pflift_why, "ship"));
    pflift_module_on = 1;
    test_pfh_component(ship, vt, 0, NULL, 1);
    pflift_press(player, module, entry, button);
    assert(pflift_windows == windows + 2 && !strcmp(pflift_why, "module")); /* no stable carrier ID */
    test_pfh_component(ship, vt, 1, NULL, 1);
    pflift_press(player, module, entry, button);
    assert(pflift[2].room == bay && pflift[2].until == 105.0 && pflift[2].move);
    assert(pflift[2].ship == ship && pflift[2].ship_id == 1);
    assert(pflift_module_rides == rides + 1 && pflift_windows == windows + 3 && pflift_timed == timed + 3);
    pflift_shape_latch(100.0);
    assert(pflift_shape_match(ship, 1) && !pflift_shape_match(module, 2) && !pflift_shape_match(ship, 2));
    assert(!pflift_shape_match(bay, 3) && !pflift_shape_match(module, 1));
    assert(pflift_decide(2, bay, bridge, 101.0, 1, 0, 25));
    pflift_shape_latch(106.0);
    assert(!pflift_shape_match(ship, 1) && !pflift_decide(2, bay, bridge, 106.0, 1, 0, 25));
    pflift_module_on = 0;
    {
        char out[8192];
        assert(uics_status(out, sizeof(out)) > 0 && !strstr(out, " lift_module="));
    }
    pflift[2] = old_window;
    pflift_windows = windows;
    pflift_held = held;
    pflift_module_on = enabled;
    pflift_on = on;
    pslots[2].player = old_player;
    pslots[2].walking = walking;
    pnat_fn.time = time_before;
    pfslot_armed = foot;
    pfslots[2] = foot_slot;
    pflift_armed = armed;
    pflift_floor_on = floor_on;
    pflift_hull_on = hull;
    pflift_cockpit = cockpit;
    test_pfh_cockpit_room = old_cockpit;
    pflift_why = why;
    pflift_timed = timed;
    pflift_module_rides = rides;
    pflift_module_missed = missed;
    memcpy(pflift_shapes, old_shapes, sizeof(old_shapes));
    pflift_shape_count = old_count;
    puts("ui compslot lift: a matching module holds the bay and refreshes the carrier body PASS");
}
static void test_ui_compslot_lift_hull(void) {
    static void *vt[X4_SLOT_COMPONENT_IS_CLASS + 1];
    static _Alignas(16) unsigned char sector[0x90], ship[0x90], cockpit[0x90], lift[0x90], deck[0x90],
            locker[0x90], loose[0x90];
    vt[X4_SLOT_COMPONENT_IS_CLASS] = (void *)test_pfh_isa;
    test_pfh_component(sector, vt, 0x10, NULL, 0);
    test_pfh_component(ship, vt, 0x4067c, sector, 1);
    test_pfh_component(cockpit, vt, 0x4067e, ship, 0);
    test_pfh_component(lift, vt, 0x40699, cockpit, 0);
    test_pfh_component(deck, vt, 0x40687, ship, 0);
    test_pfh_component(locker, vt, 0x406a0, deck, 0);
    test_pfh_component(loose, vt, 0x500, sector, 0);
    const pflift_cockpit_fn saved = pflift_cockpit;
    const int saved_hull = pflift_hull_on, saved_on = pflift_on;
    const LONG64 t0 = pflift_timed, u0 = pflift_untimed;
    pflift_cockpit = test_pfh_cockpit;
    test_pfh_cockpit_room = cockpit;
    pflift_hull_on = 1;
    unsigned char *s = NULL, *room = NULL;
    uint64_t id = 0;
    assert(!pflift_hull(ship, &s, &id, &room) && s == ship && id == 0x4067c &&
           room == cockpit); /* own part */
    assert(!pflift_hull(lift, &s, &id, &room) && s == ship && id == 0x4067c && room == cockpit); /* under */
    assert(!pflift_hull(cockpit, &s, &id, &room) && s == ship && room == cockpit);
    assert(!strcmp(pflift_hull(locker, &s, &id, &room), "room") && !room); /* a deck's part: no window */
    assert(!strcmp(pflift_hull(loose, &s, &id, &room), "ship") && !s); /* no ship above */
    test_pfh_cockpit_room = NULL;
    assert(!strcmp(pflift_hull(lift, &s, &id, &room), "cockpit") && !room);
    test_pfh_cockpit_room = cockpit;
    pflift_hull_on = 0; /* off: only the ship itself */
    assert(!strcmp(pflift_hull(lift, &s, &id, &room), "ship") && !pflift_hull(ship, &s, &id, &room) &&
           room == cockpit);
    pflift_timed = 2;
    pflift_untimed = 5;
    {
        char out[8192];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " lift_hull=0") &&
               strstr(out, " lift_times=2/5"));
    }
    pflift_cockpit = saved;
    pflift_timed = t0;
    pflift_untimed = u0;
    /* The switch, read with X4LS_LIFT_RIDE at arming: on unless X4LS_LIFT_HULL=0. */
    const int saved_module = pflift_module_on,
              saved_rest = uics_door_rest_on; /* the read sets every switch */
    char text[8];
    const DWORD had = GetEnvironmentVariableA("X4LS_LIFT_HULL", text, sizeof(text));
    SetEnvironmentVariableA("X4LS_LIFT_HULL", "0");
    pflift_switch_read();
    assert(!pflift_hull_on);
    SetEnvironmentVariableA("X4LS_LIFT_HULL", NULL);
    pflift_switch_read();
    assert(pflift_hull_on);
    SetEnvironmentVariableA("X4LS_LIFT_HULL", had && had < sizeof(text) ? text : NULL);
    pflift_hull_on = saved_hull;
    pflift_module_on = saved_module;
    uics_door_rest_on = saved_rest;
    pflift_on = saved_on;
}

/* The booth= diagnostic (release 7c2bf1c34): each player's entries of both booths at a snapshot,
 * state.queued(hex).count, -1 where none; the press reads the booth under the presser's controller; the row is
 * appended to the bodies' row. */
static unsigned char test_booth_player[2][8], test_booth[2][X4_OFF_POSITIONAL_ANIMATIONS + 8],
        test_booth_record[2][8], test_booth_entry[2][2][0x68];
static unsigned char *test_booth_player_of(unsigned k) {
    return k >= 1 && k <= 2 ? test_booth_player[k - 1] : NULL;
}
static unsigned char *test_booth_entry_of(uics_part_object player, uics_part_object component,
                                          uics_part_object record) {
    for (unsigned p = 0; p < 2; p++) {
        for (unsigned b = 0; b < 2; b++) {
            if (player == test_booth_player[p] && component == test_booth[b] &&
                record == test_booth_record[b]) {
                return test_booth_entry[p][b];
            }
        }
    }
    return NULL;
}
static void test_booth_set(unsigned p, unsigned b, int state, int queued, int count) {
    memcpy(test_booth_entry[p][b] + UICS_ENTRY_STATE, &state, 4);
    memcpy(test_booth_entry[p][b] + UICS_ENTRY_QUEUED, &queued, 4);
    memcpy(test_booth_entry[p][b] + UICS_ENTRY_COUNT, &count, 4);
}
static unsigned char test_booth_fpc[0x400], test_booth_part[0x200];
static unsigned char *test_booth_fpc_of(unsigned char *player) {
    return player == test_booth_player[1] ? test_booth_fpc : NULL;
}
/* The floor under the controller is an ID (release 7abdff868): the replay's lookup finds booth 0 by it. */
#define TEST_BOOTH_FLOOR 0x7101u
static unsigned char *test_booth_map;
static void *test_booth_find(void *map, uint64_t id, unsigned flags) {
    assert(flags == 4 && map == (void *)&test_booth_map);
    return id == TEST_BOOTH_FLOOR ? test_booth[0] : NULL;
}
static void test_ui_compslot_booth_snaps(void) {
    const uics_entry_fn entry_was = uics_entry_test;
    unsigned char *(*const player_was)(unsigned) = uics_slot_player_test;
    const LONG64 snaps = pftr_snap_count;
    char row[4096];
    uics_entry_test = test_booth_entry_of;
    uics_slot_player_test = test_booth_player_of;
    test_booth_set(0, 0, 4, 0, 0);
    test_booth_set(0, 1, 2, 0, 0);
    test_booth_set(1, 0, 1, 0x23, 1);
    test_booth_set(1, 1, 3, 4, 0);
    pftr_snap(PFTR_SNAP_CARRY, 2, test_booth[0], test_booth_record[0], test_booth[1], test_booth_record[1]);
    assert(pftr_snap_count == snaps + 1 && pftr_snaps[PFTR_SNAP_CARRY].slot == 2);
    assert(pftr_snaps[PFTR_SNAP_CARRY].e[1][0][0] == 1 && pftr_snaps[PFTR_SNAP_CARRY].e[1][0][1] == 0x23 &&
           pftr_snaps[PFTR_SNAP_CARRY].e[1][0][2] == 1);
    pftr_snap(PFTR_SNAP_PRESS, 1, test_booth[1], test_booth_record[1], NULL, NULL);
    assert(pftr_snaps[PFTR_SNAP_PRESS].e[0][0][0] == 2 && pftr_snaps[PFTR_SNAP_PRESS].e[0][1][0] == -1 &&
           pftr_snaps[PFTR_SNAP_PRESS].e[1][0][0] == 3);
    assert(pfbody_status(row, sizeof(row)) > 0 && strstr(row, " booth=") &&
           strstr(row, "@2:4.0.0,2.0.0,1.23.1,3.4.0/"));
    /* the press: the booth under player 2's controller (floor ID +0x390, part +0x398, connection +0x170) */
    {
        unsigned char *const part = test_booth_part, *const connection = test_booth_record[0];
        unsigned char *const base_was = pnat_base;
        void *(*const find_was)(void *, uint64_t, unsigned) = uirep_fn.find;
        const uint64_t floor = TEST_BOOTH_FLOOR;
        test_booth_map = (unsigned char *)&test_booth_map;
        pnat_base = (unsigned char *)&test_booth_map - UIREP_MAP;
        uirep_fn.find = test_booth_find;
        memcpy(test_booth_fpc + 0x390, &floor, 8);
        memcpy(test_booth_fpc + 0x398, &part, 8);
        memcpy(test_booth_part + 0x170, &connection, 8);
        pftr_fpc_test = test_booth_fpc_of;
        const pftr_press two = pftr_before(2, NULL, "");
        pftr_after(2, &two, NULL);
        assert(pftr_snaps[PFTR_SNAP_PRESSED].slot == 2 && pftr_snaps[PFTR_SNAP_PRESSED].e[0][0][0] == 4 &&
               pftr_snaps[PFTR_SNAP_PRESSED].e[1][0][1] == 0x23 &&
               pftr_snaps[PFTR_SNAP_PRESSED].e[1][1][0] == -1);
        const pftr_press one = pftr_before(1, NULL, ""); /* no controller: no booth */
        pftr_after(1, &one, NULL);
        assert(pftr_snaps[PFTR_SNAP_PRESSED].slot == 1 && pftr_snaps[PFTR_SNAP_PRESSED].e[0][0][0] == -1);
        pftr_fpc_test = NULL;
        uirep_fn.find = find_was;
        pnat_base = base_was;
    }
    memset(pftr_snaps, 0, sizeof(pftr_snaps));
    pftr_snap_count = snaps;
    uics_entry_test = entry_was;
    uics_slot_player_test = player_was;
}
/* Booth doors held during a carry (release 7abdff868): a rider, a bystander and a different door in the same
 * room. The two players' memories hold different entries for a given trigger (its first pointer: the record).
 * X4 closes it only when all presence checks say no. */
static uint64_t test_booth_at_door(void *unused, void *entity, void *component, void *trigger) {
    (void)unused;
    (void)entity;
    (void)component;
    (void)trigger;
    return 0x1201u;
}
static unsigned char *test_booth_distant_entry(uics_part_object player, uics_part_object component,
                                               uics_part_object record) {
    return player == test_booth_player[0] ? NULL : test_booth_entry_of(player, component, record);
}
/* Only the rider remembers this dock (release 005f15811). The locked pass needs an open source to close. */
static void test_booth_distant_door(const pftr_press *press) {
    unsigned char *const source = test_booth_entry[1][0], *const dest = test_booth_entry[1][1];
    unsigned char *const component = press->component[0], *const record = press->record[0];
    unsigned char *const rider = test_booth_player_of(2);
    pftr_wait wait = {.slot = 2, .tick = stats.issued};
    memcpy(source + 8, &component, 8);
    memcpy(dest + 8, &component, 8);
    source[UICS_ENTRY_LOCKED] = dest[UICS_ENTRY_LOCKED] = 1;
    test_booth_set(1, 0, 1, 0, 0);
    test_booth_set(1, 1, 1, 0, 0);
    pftr_after(2, press, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 1); /* a shared source stays with its own animation */
    uics_entry_test = test_booth_distant_entry;
    pftr_doors_on = 0;
    pftr_after(2, press, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 1);
    pftr_doors_on = 1;
    pftr_press old = *press;
    old.unlocked[0] = 0;
    pftr_after(2, &old, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 1);
    test_booth_set(1, 0, 1, 0, 1);
    pftr_after(2, press, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 1 && uics_entry_int(source, UICS_ENTRY_COUNT) == 1);
    test_booth_set(1, 0, 1, 0x23, 0);
    pftr_after(2, press, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 1 &&
           uics_entry_int(source, UICS_ENTRY_QUEUED) == 0x23);
    test_booth_set(1, 0, 1, 0, 0);
    pftr_after(2, press, &wait);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 2 && source[UICS_ENTRY_LOCKED] &&
           uics_entry_int(dest, UICS_ENTRY_STATE) == 1);
    test_booth_set(1, 0, 3, 0, 0);
    uics_departure_rest(rider, component, record);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 3); /* still locked */
    source[UICS_ENTRY_LOCKED] = 0;
    test_booth_set(1, 0, 3, 0, 1);
    uics_departure_rest(rider, component, record);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 3);
    test_booth_set(1, 0, 3, 0, 0);
    uics_departure_rest(rider, component, record);
    assert(uics_entry_int(source, UICS_ENTRY_STATE) == 4 && !source[UICS_ENTRY_LOCKED]);
    uics_entry_test = test_booth_entry_of;
}
static void test_ui_compslot_booth_doors(void) {
    const uics_entry_fn entry_was = uics_entry_test;
    unsigned char *(*const player_was)(unsigned) = uics_slot_player_test;
    const int installed = pftr_installed, doors = pfdoor_installed, on = pftr_doors_on;
    const uint64_t tick = stats.issued, until = pftr_door_until;
    const LONG64 notes = pftr_notes, hits = pftr_door_hits, closing = pftr_door_closing, asks = pfdoor_asks;
    const LONG64 snaps = pftr_snap_count;
    const pfdoor_present_fn native = pfdoor_native;
    pftr_wait saved[PFTR_WAITS];
    memcpy(saved, pftr_waits, sizeof(saved));
    memset(pftr_waits, 0, sizeof(saved));
    uics_entry_test = test_booth_entry_of;
    uics_slot_player_test = test_booth_player_of;
    pftr_installed = pfdoor_installed = 1;
    pfdoor_native = test_booth_at_door;
    stats.issued = 70;
    /* Start from clean entries: test_ui_compslot_booth_snaps leaves its states in the shared fixture. */
    memset(test_booth_entry, 0, sizeof(test_booth_entry));
    pftr_press press = {0};
    unsigned char *a = test_booth_entry[0][0], *b = test_booth_entry[0][1];
    static uintptr_t test_booth_parts[2] = {0x1000u, 0x1040u};
    uintptr_t *parts_p = test_booth_parts;
    for (unsigned i = 0; i < 2; i++) {
        memcpy(test_booth[i] + X4_OFF_POSITIONAL_ANIMATIONS, &parts_p, sizeof(parts_p));
        press.component[i] = test_booth[i];
        press.record[i] = test_booth_record[i];
        press.unlocked[i] = 1;
        for (unsigned p = 0; p < 2; p++) {
            memcpy(test_booth_entry[p][i], &press.record[i], 8);
            test_booth_entry[p][i][UICS_ENTRY_LOCKED] = p == 1;
        }
    }
    pftr_wait *wait = pftr_note(2, 100);
    pftr_doors_on = 0;
    pftr_after(2, &press, wait);
    assert(pfdoor_present(NULL, a, press.component[0], a) == 0x1201u);
    pftr_doors_on = 1;
    assert(!pftr_door_held(press.component[0], a));
    pftr_after(2, &press, wait);
    /* The regular refresh has already copied the first player's unlocked bit. */
    test_booth_entry[1][0][UICS_ENTRY_LOCKED] = 0;
    test_booth_set(0, 0, 3, 0, 1);
    assert(pfdoor_present(NULL, a, press.component[0], a) == 0x1200u);
    assert(pftr_door_hits == hits + 1 && pftr_door_closing == closing + 1);
    assert(pftr_door_held(press.component[0], test_booth_entry[1][0]));
    assert(pftr_door_held(press.component[1], b) && !pftr_door_held(press.component[0], b));
    assert(!pftr_door_held(NULL, a) && !pftr_door_held(press.component[0], NULL));
    assert(pftr_take(100) == 2 && pfdoor_present(NULL, a, press.component[0], a) == 0x1201u);
    /* Neither an existing lock, an export that did nothing, nor a first player's note qualifies. */
    press.unlocked[1] = 0;
    pftr_after(2, &press, pftr_note(2, 101));
    assert(!pftr_door_held(press.component[0], a) && !pftr_door_held(press.component[1], b));
    press.unlocked[1] = 1;
    pftr_after(1, &press, pftr_note(1, 102));
    assert(!pftr_door_held(press.component[1], b));
    pftr_after(2, &press, pftr_note(2, 103));
    assert(pftr_door_held(press.component[1], b));
    stats.issued += PFTR_DOOR_TICKS + 1;
    assert(!pftr_door_held(press.component[1], b));
    /* The nearby entries in the bodies' row, after booth= (state.locked.count): the last press's, player 1's
     * closing door and player 2's lock on the other booth. */
    {
        char row[4096];
        assert(pfbody_status(row, sizeof(row)) > 0 && strstr(row, " booth_door=1:") &&
               strstr(row, "/3.0.1,0.0.0,0.0.0,0.1.0"));
    }
    test_booth_distant_door(&press);
    memset(test_booth_entry, 0, sizeof(test_booth_entry));
    memset(pftr_snaps, 0, sizeof(pftr_snaps));
    memcpy(pftr_waits, saved, sizeof(saved));
    pftr_snap_count = snaps;
    pftr_installed = installed;
    pfdoor_installed = doors;
    pftr_doors_on = on;
    stats.issued = tick;
    pftr_door_until = until;
    pftr_notes = notes;
    pftr_door_hits = hits;
    pftr_door_closing = closing;
    pfdoor_native = native;
    pfdoor_asks = asks;
    uics_entry_test = entry_was;
    uics_slot_player_test = player_was;
}
/* The same two booths may be used by different riders on consecutive trips (0.26.5.9: both booths rest after
 * every carry; players 1..2 = fixture rows 0..1). */
static int test_booth_state(unsigned p, unsigned b) {
    return uics_entry_int(test_booth_entry[p][b], UICS_ENTRY_STATE);
}
static int test_booths_idle(void) {
    for (unsigned p = 0; p < 2; p++) {
        for (unsigned b = 0; b < 2; b++) {
            const int state = test_booth_state(p, b);
            if (state != 2 && state != 4 && !uics_entry_int(test_booth_entry[p][b], UICS_ENTRY_COUNT)) {
                return 0;
            }
        }
    }
    return 1;
}
static unsigned test_booth_carry(unsigned from) {
    const LONG64 carries = pftr_rest_carries;
    pftr_rest_after(test_booth[from], test_booth_record[from], test_booth[1 - from],
                    test_booth_record[1 - from]);
    assert(pftr_rest_carries == carries + 1);
    return (unsigned)pftr_rest_last;
}
static void test_ui_compslot_booth_rest(void) {
    const uics_entry_fn entry_was = uics_entry_test;
    unsigned char *(*const player_was)(unsigned) = uics_slot_player_test;
    const LONG64 carries = pftr_rest_carries, rested = pftr_rested, last = pftr_rest_last;
    char row[4096];
    uics_entry_test = test_booth_entry_of;
    uics_slot_player_test = test_booth_player_of;
    memset(test_booth_entry, 0, sizeof(test_booth_entry));
    for (unsigned p = 0; p < 2; p++) {
        for (unsigned b = 0; b < 2; b++) {
            test_booth_set(p, b, 4, 0, 0);
        }
    }
    /* The guest arrives, then the first player follows with an animation still running. */
    test_booth_set(1, 0, 3, 0, 0);
    test_booth_set(1, 1, 1, 0, 0);
    assert(test_booth_carry(0) == 2 && test_booths_idle());
    assert(test_booth_state(1, 0) == 4 && test_booth_state(1, 1) == 4);
    test_booth_set(0, 0, 3, 0, 1);
    test_booth_set(0, 1, 1, 0, 0);
    assert(test_booth_carry(0) == 1 && test_booth_state(0, 1) == 4);
    assert(test_booth_state(0, 0) == 3 && test_booths_idle());
    assert(uics_entry_int(test_booth_entry[0][0], UICS_ENTRY_COUNT) == 1);
    test_booth_set(0, 0, 4, 0, 0);
    /* The return clears a pending close, leaves a lock alone, then sees the unlocked booth. */
    test_booth_set(1, 1, 3, 35, 0);
    test_booth_set(1, 0, 1, 0, 0);
    test_booth_entry[0][1][UICS_ENTRY_LOCKED] = 1;
    test_booth_set(0, 1, 1, 0, 0);
    assert(test_booth_carry(1) == 2 && test_booth_state(0, 1) == 1);
    assert(test_booth_state(1, 0) == 4 && test_booth_state(1, 1) == 4);
    test_booth_entry[0][1][UICS_ENTRY_LOCKED] = 0;
    assert(test_booth_carry(0) == 1 && test_booths_idle());
    test_booth_set(0, 1, 3, 4, 0);
    test_booth_set(0, 0, 1, 0, 0);
    assert(test_booth_carry(1) == 1 && test_booth_state(0, 1) == 3 && test_booth_state(0, 0) == 4);
    test_booth_set(0, 1, 4, 0, 0);
    assert(test_booth_carry(0) == 0 && test_booths_idle() && pftr_rested == rested + 7);
    test_booth_set(1, 0, 1, 0, 0);
    assert(uics_transporter_rest_all(test_booth[0], test_booth_record[0], test_booth[0],
                                     test_booth_record[0]) == 1);
    assert(test_booths_idle() && uics_transporter_rest_all(NULL, NULL, NULL, NULL) == 0);
    assert(pfbody_status(row, sizeof(row)) > 0 && strstr(row, " travel_rest="));
    memset(test_booth_entry, 0, sizeof(test_booth_entry));
    uics_entry_test = entry_was;
    uics_slot_player_test = player_was;
    pftr_rest_carries = carries;
    pftr_rested = rested;
    pftr_rest_last = last;
}

static void test_ui_compslot_group(void) {
    const int was_on = uics_parts_on;
    unsigned char *const ship = test_uicsg_get()->ship, *const platform = test_uicsg_rec(0);
    unsigned char *const button = test_uicsg_rec(1);
    char text[1024];
    test_uicsg_setup();
    assert(uics_group_member(platform, button, TEST_UICSG_NONE));
    assert(!uics_group_member(platform, test_uicsg_rec(2), TEST_UICSG_NONE));
    assert(uics_group_member(test_uicsg_rec(2), test_uicsg_rec(2), TEST_UICSG_NONE));
    assert(uics_group_text(ship, platform, text, sizeof(text)) > 0);
    assert(strstr(text, "g=7 none=0 recs=00001000:0:0,00001001:1:0 "));
    assert(strstr(text, " p1:A00001000=2/0/0/0a,B00001001=2/0/0/0"));
    assert(strstr(text, " s2:A00001000=2/0/0/0a,B00001001=2/0/0/0"));
    assert(!strstr(text, "00001002") && !strstr(text, "00001003"));
    test_uicsg_ride(ship, platform, button);
    const unsigned holds[] = {UICS_ENTRY_COUNT, UICS_ENTRY_QUEUED, UICS_ENTRY_LOCKED};
    for (unsigned i = 0; i < 3; i++) {
        unsigned char *const entry = test_uicsg_entry(2, 1);
        uics_entry_rest(entry, 3);
        uics_entry_set(entry, holds[i], 1);
        assert(!uics_group_rest_all(ship, platform) && !uics_memory_rest(test_uicsg_player(2)));
        assert(test_uicsg_state(2, 1) == 3);
        uics_entry_rest(entry, 3);
        entry[UICS_ENTRY_LOCKED] = 0;
        assert(uics_group_rest_all(ship, button) == 1 && test_uicsg_state(2, 1) == 4);
    }
    assert(uics_status(text, sizeof(text)) > 0 && strstr(text, " group_rest=1:1:"));
    /* Once P1's group reaches rest, leaked guest count > 0 (OnAnimEnd only runs on P1) and
     * UndockCloseInteractables drift (P1 == 4 closed while guest stayed at 2) reconcile to P1's
     * canonical resting state on non-boxed entries, without touching locked or boxed entries. */
    {
        unsigned char *const p2 = test_uicsg_player(2);
        unsigned char *const p2_plat = test_uicsg_entry(2, 0);
        unsigned char *const p2_btn = test_uicsg_entry(2, 1);
        unsigned char *const p2_door = test_uicsg_entry(2, 2);
        unsigned char *const p2_hatch = test_uicsg_entry(2, 3);
        const LONG64 rested_before = uics_update_rested;
        uics_entry_rest(test_uicsg_entry(1, 0),
                        4); /* P1 elevator closed/up (e.g. UndockCloseInteractables) */
        uics_entry_rest(test_uicsg_entry(1, 1), 4); /* P1 call button closed/up */
        uics_entry_rest(test_uicsg_entry(1, 3), 2); /* P1 hatch open */
        /* Guest platform stale at state=2 (post-undock drift), button stuck at state=3 with leaked count=2 */
        uics_entry_rest(p2_plat, 2);
        uics_entry_rest(p2_btn, 3);
        uics_entry_set(p2_btn, UICS_ENTRY_COUNT, 2);
        /* Boxed door disagrees with P1 (state=1 vs P1=2): must stay untouched by P1-sync */
        uics_entry_rest(test_uicsg_entry(1, 2), 2);
        uics_entry_rest(p2_door, 1);
        /* Locked hatch disagrees with P1 (state=4 vs P1=2, locked=1): must stay untouched */
        uics_entry_rest(p2_hatch, 4);
        p2_hatch[UICS_ENTRY_LOCKED] = 1;
        assert(uics_memory_rest(p2) == 2);
        assert(test_uicsg_state(2, 0) == 4 && uics_entry_int(p2_plat, UICS_ENTRY_COUNT) == 0);
        assert(test_uicsg_state(2, 1) == 4 && uics_entry_int(p2_btn, UICS_ENTRY_COUNT) == 0);
        assert(test_uicsg_state(2, 2) == 1); /* boxed untouched */
        assert(test_uicsg_state(2, 3) == 4 && p2_hatch[UICS_ENTRY_LOCKED] == 1); /* locked untouched */
        assert(uics_update_rested == rested_before + 2);
        p2_hatch[UICS_ENTRY_LOCKED] = 0;
        uics_entry_rest(p2_door, 2);
        uics_entry_rest(p2_hatch, 2);
    }
    uics_entry_test = NULL;
    uics_toggle_test = NULL;
    uics_docked_test = NULL;
    uics_slot_player_test = NULL;
    uics_parts_on = was_on;
    uics_group_none_tested = 0;
    puts("ui compslot group: both lift directions, update recovery and held entries PASS");
}

static void test_ui_compslot_parts(void) {
    unsigned char *const p1 = part_test.players[1], *const p3 = part_test.players[3],
                         *const p8 = part_test.players[PILOT_SLOTS];
    const int was_on = uics_parts_on;

    uics_group_after_on = 0; /* These players have individual entries only. */
    test_uics_part_verdicts();
    uics_entry_test = test_uics_part_entry;
    uics_toggle_test = test_uics_part_toggle;
    uics_docked_test = test_uics_docked;
    uics_slot_player_test = test_uics_part_player;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        part_test.has_entry[k] = k == 1 || k == 3 || k == PILOT_SLOTS;
    }
    assert(uics_slot_player(1) == p1 && uics_slot_player(3) == p3 && uics_slot_player(PILOT_SLOTS) == p8 &&
           !uics_slot_player(2));

    test_uics_part_motion(p1, p3, p8);
    test_uics_part_scope(p1, p3, p8);
    {
        char out[1024];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " parts=1:"));
    }

    test_uics_part_template();
    uics_group_after_on = 1;
    uics_entry_test = NULL;
    uics_toggle_test = NULL;
    uics_docked_test = NULL;
    uics_slot_player_test = NULL;
    uics_parts_on = was_on;
    puts("ui compslot parts: lift motion, docking, press scope and connection records PASS");
}

/* A device's on and off, and match speed (header, switches), as the game does it: the press in the ring menu, its event
 * out of the queue, the apply; X4's own perform runs there alone, slot k's in its scope with its company as the
 * player's. In front of an image that holds the kinds' own addresses, the ID table and the player's faction. */
#define TEST_UICS_THING 17475u
static unsigned char *test_uics_image, test_uics_thing[0x200];
static char test_uics_companies[PILOT_SLOTS + 1];
static void *test_uics_faction_seen, *test_uics_owner;
static void *test_uics_find_thing(void *map, uint64_t id, unsigned flags) {
    (void)flags;
    return map == (void *)test_uics_thing && id == TEST_UICS_THING ? test_uics_thing : NULL;
}
/* The thing's lasting identity: with sector loading on nothing without one is found again. */
static uint64_t test_uics_portable(uint64_t id) {
    return id + 0x1000;
}
static void *test_uics_faction_of(unsigned k) {
    return &test_uics_companies[k];
}
static unsigned char test_uics_switch_perform(void *container, unsigned index) {
    memcpy(&test_uics_faction_seen, test_uics_image + UITRADE_PLAYER_FACTION, 8);
    (void)test_uics_original_single(container, index);
    return test_uics_faction_seen == test_uics_owner; /* X4 switches what the player's faction owns, or says no */
}
static void test_uics_switch_press(uint32_t klass, unsigned k, uint64_t *frame) {
    const unsigned count = uirep_queue_count, performed = uics_test.originals[0];
    const LONG64 applied = uics_switch_applied, stale = uics_switch_stale, refused = uics_refused;
    const LONG64 noes = uics_switch_refused;
    const char *why = "-";
    void *player = &test_uics_companies[1], *after = NULL;
    uint64_t ret = 7;
    pstk_capture_slot = k;
    pstk_scope_slot = 0;
    assert(uics_claim_decide(9, frame, &ret) == 1 && ret == 1 && uics_refused == refused &&
           uics_test.originals[0] == performed && uirep_queue_count == count + 1);
    assert(uics_seen == klass && uics_last == klass); /* the kind the action's own first word names */
    const uirep_event event = uirep_queue[(uirep_queue_head + count) % UIREP_QUEUE];
    uirep_queue_count = count;
    assert(event.op == UICS_OP && uics_event_ok(k, UICS_OP, event.data, event.length, &why));
    if (k >= 2) { /* outside its scope: nothing on any client */
        assert(uics_run(k, event.data, &why) && uics_test.originals[0] == performed &&
               uics_switch_stale == stale + 1);
        pstk_scope_slot = k;
    }
    test_uics_faction_seen = NULL;
    test_uics_owner = &test_uics_companies[k];
    assert(uics_run(k, event.data, &why) && uics_test.originals[0] == performed + 1 &&
           uics_switch_applied == applied + 1 && uics_switch_refused == noes && !strcmp(why, "-"));
    memcpy(&after, test_uics_image + UITRADE_PLAYER_FACTION, 8);
    assert(test_uics_faction_seen == &test_uics_companies[k] && after == player); /* and X4's own again behind it */
    test_uics_owner = &test_uics_companies[0]; /* somebody else's thing: X4 says no, and that is what is counted */
    assert(uics_run(k, event.data, &why) && uics_switch_applied == applied + 1 &&
           uics_switch_refused == noes + 1 && uics_switch_stale == stale + (k >= 2));
    pstk_scope_slot = 0;
}
static void test_uics_switches(unsigned char *cont, uint64_t *frame) {
    static _Alignas(16) unsigned char act[32];
    const uint32_t kinds[6] = {UICS_CLASS_LASER_TOWER, UICS_CLASS_NAV_BEACON,  UICS_CLASS_RESOURCE_PROBE,
                               UICS_CLASS_SATELLITE,   UICS_CLASS_SWITCHABLE, UICS_CLASS_MATCH_SPEED};
    void *(*const of)(unsigned) = mpp_faction_of;
    const uirep_fns fns = uirep_fn;
    const uics_perform_fn perform = uics_perform_test[0];
    const unsigned scope = pstk_scope_slot;
    const int uiarmed = uirep_armed;
    const uint64_t issued = stats.issued, stop = pilot_stop, start = pstk_capture_start;
    const LONG64 captured = uics_captured, applied = uics_applied, stale = uics_stale, bombs = uics_bomb_applied;
    unsigned char *const base = pnat_base;
    void *map = test_uics_thing, *player = &test_uics_companies[1], *q = act;
    test_uics_image = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(test_uics_image);
    pnat_base = test_uics_image;
    memcpy(test_uics_image + UIREP_MAP, &map, 8);
    memcpy(test_uics_image + UITRADE_PLAYER_FACTION, &player, 8);
    memcpy(cont + X4_OFF_SINGLE_ACTION_CONTAINER_ACTION, &q, 8);
    uirep_fn.find = test_uics_find_thing;
    uirep_fn.portable = test_uics_portable;
    mpp_faction_of = test_uics_faction_of;
    uics_perform_test[0] = test_uics_switch_perform;
    uirep_armed = 1;
    pstk_capture_start = 10;
    stats.issued = 100;
    pilot_stop = 1000;
    for (unsigned i = 0; i < 6; i++) {
        q = test_uics_image + kinds[i]; /* the action's vtable at the kind's address */
        memcpy(act, &q, 8);
        assert(uics_class(cont, 0, 0) == kinds[i] && uics_is_switch(kinds[i]) && !uics_is_bomb(kinds[i]) &&
               !uics_is_part(kinds[i]) && !uics_menu_row_of(kinds[i]));
        for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
            const int walking = pfslots[k].walking;
            pfslots[k].walking = 0; /* in its pilot's seat, and on foot at a map */
            test_uics_switch_press(kinds[i], k, frame);
            pfslots[k].walking = 1;
            test_uics_switch_press(kinds[i], k, frame);
            pfslots[k].walking = walking;
        }
    }
    assert(!uics_is_switch(UICS_CLASS_LOCKBOX) && !uics_is_switch(UICS_CLASS_BOMB_TRIGGER) && !uics_is_switch(0));
    assert(uics_bomb_applied == bombs && uics_switch_applied >= 12 * (LONG64)PILOT_SLOTS);
    {
        char out[1280];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " switches=96:84:96 "));
    }
    pstk_scope_slot = scope;
    pnat_base = base;
    uirep_fn = fns;
    mpp_faction_of = of;
    uics_perform_test[0] = perform;
    uirep_armed = uiarmed;
    pstk_capture_start = start;
    stats.issued = issued;
    pilot_stop = stop;
    InterlockedExchange64(&uics_captured, captured);
    InterlockedExchange64(&uics_applied, applied);
    InterlockedExchange64(&uics_stale, stale);
    InterlockedExchange64(&uics_switch_applied, 0);
    InterlockedExchange64(&uics_switch_stale, 0);
    InterlockedExchange64(&uics_switch_refused, 0);
    VirtualFree(test_uics_image, 0, MEM_RELEASE);
    memset(cont, 0, 64);
}
static void test_uics_menu_rows(void) {
    assert(UICS_LOCAL_MENUS == 9 && uics_local_menus[0].klass == UICS_CLASS_WORKBENCH &&
           !strcmp(uics_local_menus[0].menu, "CraftingMenu"));
    for (unsigned i = 0; i < UICS_LOCAL_MENUS; i++) {
        const uint32_t klass = uics_local_menus[i].klass;
        assert(uics_menu_row_of(klass) == &uics_local_menus[i] && uics_local_menus[i].name &&
               uics_local_menus[i].menu);
        assert(!uics_verdict(1, klass) && !uics_verdict(2, klass) &&
               uics_local_counter(klass) == &uics_consoles);
        assert(klass != UICS_CLASS_SCAN && klass != UICS_CLASS_HACK && klass != UICS_CLASS_TRANSPORTER &&
               klass != UICS_CLASS_PERSON && !uics_is_bomb(klass) && !uics_is_part(klass));
        assert(uics_local_menus[i].on_foot ==
               (klass != UICS_CLASS_INFO && klass != UICS_CLASS_CONTAINER_TRADE));
    }
    assert(!uics_menu_row_of(UICS_CLASS_SCAN) && !uics_menu_row_of(UICS_CLASS_CONTROL) &&
           !uics_menu_row_of(0));
    assert(uics_local_counter(UICS_CLASS_SCAN) == &uics_scans &&
           uics_local_counter(UICS_CLASS_TRANSPORTER) == &uics_menus);
}

static void test_uics_menu_clicks(unsigned char *cont, uint64_t *frame, uintptr_t *vt, LONG64 captured,
                                  LONG64 refused, LONG64 consoles) {
    static _Alignas(16) unsigned char act[32];
    void *q;
    uint64_t ret;
    LONG64 opened = 0, refusals = 0;
    memset(act, 0, sizeof(act));
    for (unsigned i = 0; i < UICS_LOCAL_MENUS; i++) {
        const uint32_t klass = uics_local_menus[i].klass;
        pnat_base = (unsigned char *)&vt[0] - klass; /* the action's vtable at the class's RVA */
        q = &vt[0];
        memcpy(act, &q, 8);
        q = act;
        memcpy(cont + X4_OFF_SINGLE_ACTION_CONTAINER_ACTION, &q, 8);
        assert(uics_class(cont, 0, 0) == klass);
        for (unsigned k = 1; k <= PILOT_SLOTS;
             k += (k == 2 ? PILOT_SLOTS - 2 : 1)) { /* slots 1, 2 and N, walking */
            const unsigned before = uics_test.originals[0], exports = uics_test.exports;
            pstk_capture_slot = k;
            ret = 7;
            assert(uics_local_workbench(k, klass));
            assert(uics_claim_decide(9, frame, &ret) == 1 && ret == 1);
            opened++;
            assert(uics_test.exports == exports + 2 && uics_test.originals[0] == before + 1 &&
                   uics_test.component == 17475 && !strcmp(uics_test.connection, "con_workbench"));
            assert(uics_captured == captured && uics_refused == refused + refusals && uics_last == klass &&
                   uics_mode == UICS_PASS);
        }
        /* Seated players can still open Info and Trade. */
        {
            const unsigned before = uics_test.originals[0];
            pstk_capture_slot = 2;
            pfslots[2].walking = 0;
            ret = 7;
            assert(uics_local_workbench(2, klass) == !uics_local_menus[i].on_foot);
            (void)uics_claim_decide(9, frame, &ret);
            if (uics_local_menus[i].on_foot) {
                refusals++;
                assert(!ret && uics_test.originals[0] == before);
            } else {
                opened++;
                assert(ret == 1 && uics_test.originals[0] == before + 1);
            }
            assert(uics_refused == refused + refusals);
            pfslots[2].walking = 1;
        }
        assert(uics_consoles == consoles + opened);
    }
    assert(opened == 3 * 9 + 2 && refusals == 7);
}

static void test_uics_menu_refusal(unsigned char *cont, uint64_t *frame, uintptr_t *vt, LONG64 refused,
                                   LONG64 consoles) {
    static _Alignas(16) unsigned char other[32];
    static uintptr_t vto[4];
    void *q;
    uint64_t ret;
    memset(other, 0, sizeof(other));
    /* another class with no verdict: refused, nothing performed */
    pnat_base = (unsigned char *)&vt[0] - UICS_CLASS_WORKBENCH;
    q = &vto[0];
    memcpy(other, &q, 8);
    q = other;
    memcpy(cont + X4_OFF_SINGLE_ACTION_CONTAINER_ACTION, &q, 8);
    {
        const unsigned before = uics_test.originals[0];
        pstk_capture_slot = 1;
        ret = 7;
        (void)uics_claim_decide(9, frame, &ret);
        assert(!ret && uics_test.originals[0] == before && uics_refused == refused + 1 &&
               uics_consoles == consoles);
    }
    {
        char out[1280], want[32];
        snprintf(want, sizeof(want), " consoles=%lld", (long long)(consoles));
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, want));
    }
}

static void test_uics_workbenches(LONG64 captured, LONG64 refused, LONG64 consoles) {
    static _Alignas(16) unsigned char cont[64];
    static uintptr_t vt[4];
    void *q;
    uics_slot_arg arg = {17475, "con_workbench"};
    uint64_t frame[12] = {0};
    test_uics_menu_rows();
    pfslot_armed = 1;
    pstk_capturing = 1;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pfslots[k].walking = 1;
    }
    pstk_capture_slot = 1;
    assert(uics_local_workbench(1, UICS_CLASS_WORKBENCH) && !uics_local_workbench(1, UICS_CLASS_SCAN) &&
           !uics_local_workbench(1, UICS_CLASS_TRANSPORTER));
    assert(!uics_local_workbench(0, UICS_CLASS_WORKBENCH) &&
           !uics_local_workbench(PILOT_SLOTS + 1, UICS_CLASS_WORKBENCH) &&
           !uics_local_workbench(PILOT_SLOTS + 1, UICS_CLASS_INFO));
    uics_perform_test[0] = test_uics_original_single;
    uics_perform_test[1] = test_uics_original_multi;
    uics_export_test = test_uics_export;
    uics_test.container = cont;
    uics_test.multi = 0;
    ui_thread = GetCurrentThreadId();
    uirep_ui_depth = 1;
    uirep_replaying = 0;
    uirep_stopped = 0;
    uics_armed = 1;
    uics_index = 9;
    q = &arg;
    memcpy(&frame[4], &q, 8);
    frame[3] = 0; /* rcx the slot, edx the action's index */
    memset(cont, 0, sizeof(cont));
    test_uics_switches(cont, frame);
    test_uics_menu_clicks(cont, frame, vt, captured, refused, consoles);
    test_uics_menu_refusal(cont, frame, vt, uics_refused, uics_consoles);
}

static void test_ui_compslot_workbench(void) {
    unsigned char *const saved_base = pnat_base;
    const DWORD thread = ui_thread;
    const LONG depth = uirep_ui_depth, replaying = uirep_replaying;
    const int stopped = uirep_stopped, armed = uics_armed, capturing = pstk_capturing, farmed = pfslot_armed;
    const unsigned slot = pstk_capture_slot, index = uics_index;
    int walking[PILOT_SLOTS + 1];
    const LONG64 captured = uics_captured, refused = uics_refused, consoles = uics_consoles;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        walking[k] = pfslots[k].walking;
    }
    test_uics_workbenches(captured, refused, consoles);
    uics_perform_test[0] = uics_perform_test[1] = NULL;
    uics_export_test = NULL;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        pfslots[k].walking = walking[k];
    }
    pnat_base = saved_base;
    ui_thread = thread;
    uirep_ui_depth = depth;
    uirep_replaying = replaying;
    uirep_stopped = stopped;
    uics_armed = armed;
    pstk_capturing = capturing;
    pfslot_armed = farmed;
    pstk_capture_slot = slot;
    uics_index = index;
    InterlockedExchange64(&uics_captured, captured);
    InterlockedExchange64(&uics_refused, refused);
    InterlockedExchange64(&uics_consoles, consoles);
    puts("ui compslot: local crafting, console and map menus for walking and seated slots PASS");
}

/* The active player receives each payout once, while lockboxes use the normal perform. */
static struct {
    unsigned char *opened, *player;
    unsigned opens;
} uics_crate_test;
static void test_uics_crate_open(unsigned char *crate, unsigned char *player) {
    uics_crate_test.opened = crate;
    uics_crate_test.player = player;
    uics_crate_test.opens++;
    memset(crate + UICS_CRATE_WARES, 0, 16);
    memcpy(crate + UICS_CRATE_DATA + 8, crate + UICS_CRATE_DATA, 8); /* X4 empties it: wares, money, data */
}
static void test_uics_crate_events(void) {
    assert(uics_verdict(1, UICS_CLASS_CRATE) && uics_verdict(2, UICS_CLASS_CRATE) &&
           uics_verdict(1, UICS_CLASS_LOCKBOX) && uics_verdict(2, UICS_CLASS_LOCKBOX));
    assert(uics_slot_performs(UICS_CLASS_LOCKBOX) && uics_slot_performs(UICS_CLASS_BOMB_TRIGGER) &&
           !uics_slot_performs(UICS_CLASS_CRATE) && !uics_slot_performs(UICS_CLASS_CONTROL) &&
           !uics_menu_row_of(UICS_CLASS_CRATE) && !uics_menu_row_of(UICS_CLASS_LOCKBOX));
    {
        unsigned char data[UIREP_REF + 6 + 9];
        const char *why = "-";
        const int armed = uics_armed;
        memset(data, 0, sizeof(data));
        for (unsigned i = 0; i < 4; i++) {
            data[UIREP_REF + 1 + i] = (unsigned char)(UICS_CLASS_CRATE >> (8 * i));
        }
        data[UIREP_REF + 5] = 9;
        memcpy(data + UIREP_REF + 6, "con_crate", 9);
        uics_armed = 1;
        assert(uics_event_ok(1, UICS_OP, data, sizeof(data), &why) &&
               uics_event_ok(PILOT_SLOTS, UICS_OP, data, sizeof(data), &why));
        for (unsigned i = 0; i < 4; i++) {
            data[UIREP_REF + 1 + i] = (unsigned char)(UICS_CLASS_LOCKBOX >> (8 * i));
        }
        assert(uics_event_ok(2, UICS_OP, data, sizeof(data), &why));
        uics_armed = armed;
    }
}

static void test_uics_crate_payouts(unsigned char *crate, unsigned char *region, unsigned char **vt) {
    assert(!strcmp(uics_crate_run(0, crate), "scope") &&
           !strcmp(uics_crate_run(PILOT_SLOTS + 1, crate), "scope"));
    pstk_scope_slot = 0;
    assert(!uics_crate_run(1, crate) && uics_crate_test.opens == 1 && uics_crate_test.opened == crate &&
           uics_crate_test.player == part_test.players[1]);
    assert(!strcmp(uics_crate_run(1, crate), "empty") &&
           uics_crate_test.opens == 1); /* opened before: nothing */
    {
        unsigned char *b = crate + 16;
        memcpy(crate + UICS_CRATE_DATA, &b, 8);
        b += 8;
        memcpy(crate + UICS_CRATE_DATA + 8, &b, 8);
    } /* data only */
    pfslots[3].walking = 1;
    pfslots[3].fpc = crate;
    assert(!strcmp(uics_crate_run(3, crate), "scope") &&
           uics_crate_test.opens == 1); /* outside slot 3's scope */
    pstk_scope_slot = PILOT_SLOTS;
    assert(!strcmp(uics_crate_run(3, crate), "scope")); /* another slot's scope */
    pstk_scope_slot = 3;
    pfslots[3].walking = 0;
    assert(!strcmp(uics_crate_run(3, crate), "scope")); /* seated */
    pfslots[3].walking = 1;
    assert(!uics_crate_run(3, crate) && uics_crate_test.opens == 2 &&
           uics_crate_test.player == part_test.players[3]);
    {
        uint64_t m = 500;
        memcpy(crate + UICS_CRATE_MONEY, &m, 8);
    } /* money only */
    pstk_scope_slot = 0;
    vt[UICS_CRATE_OPEN_SLOT] = X4B(region, UICS_CRATE_OPEN) + 16;
    assert(!strcmp(uics_crate_run(1, crate), "crate")); /* no crate now */
    vt[UICS_CRATE_OPEN_SLOT] = X4B(region, UICS_CRATE_OPEN);
    assert(!strcmp(uics_crate_run(1, NULL), "crate")); /* gone */
    pstk_scope_slot = 2;
    pfslots[2].walking = 1;
    pfslots[2].fpc = crate;
    assert(!strcmp(uics_crate_run(2, crate), "player") && uics_crate_test.opens == 2); /* no player 2 */
    pstk_scope_slot = 0;
    assert(!uics_crate_run(1, crate) && uics_crate_test.opens == 3);
}

static void test_ui_compslot_crate(void) {
    static _Alignas(16) unsigned char crate[UICS_CRATE_DATA + 40], region[16];
    static unsigned char *vt[UICS_CRATE_OPEN_SLOT + 1];
    unsigned char *const saved_base = pnat_base;
    const int farmed = pfslot_armed, capturing = pstk_capturing;
    const unsigned slot = pstk_capture_slot, scope = pstk_scope_slot;
    int walking[PILOT_SLOTS + 1];
    unsigned char *fpc[PILOT_SLOTS + 1];
    const LONG64 applied = uics_applied, stale = uics_stale, capplied = uics_crate_applied,
                 cstale = uics_crate_stale;
    void *q;
    uint64_t wares = 4660;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        walking[k] = pfslots[k].walking;
        fpc[k] = pfslots[k].fpc;
    }
    test_uics_crate_events();
    /* the crate: X4's open in slot 905 of its vtable, something in it */
    pnat_base = region;
    memset(crate, 0, sizeof(crate));
    memset(vt, 0, sizeof(vt));
    vt[UICS_CRATE_OPEN_SLOT] = X4B(region, UICS_CRATE_OPEN);
    q = vt;
    memcpy(crate, &q, 8);
    memcpy(crate + UICS_CRATE_WARES, &wares, 8);
    uics_crate_open_test = test_uics_crate_open;
    uics_slot_player_test = test_uics_part_player;
    uics_crate_test.opens = 0;
    pfslot_armed = 1;
    pstk_capturing = 1;
    test_uics_crate_payouts(crate, region, vt);
    assert(uics_crate_applied == capplied + 3 && uics_crate_stale == cstale + 9 &&
           uics_applied == applied + 3 && uics_stale == stale + 9);
    {
        char out[1280];
        assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " crates="));
    }
    uics_crate_open_test = NULL;
    uics_slot_player_test = NULL;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        pfslots[k].walking = walking[k];
        pfslots[k].fpc = fpc[k];
    }
    pnat_base = saved_base;
    pfslot_armed = farmed;
    pstk_capturing = capturing;
    pstk_capture_slot = slot;
    pstk_scope_slot = scope;
    InterlockedExchange64(&uics_applied, applied);
    InterlockedExchange64(&uics_stale, stale);
    InterlockedExchange64(&uics_crate_applied, capplied);
    InterlockedExchange64(&uics_crate_stale, cstale);
    puts("ui compslot: crate scope, single payout, stale reads and lockbox events PASS");
}
static void test_ui_compslot(void) {
    {
        const world_hash_find_fn raw = world_hash_find_raw;
        const uint64_t skipped = world_hash_dead_skipped;
        memset(test_census_object, 0, sizeof(test_census_object));
        world_hash_find_raw = test_census_find;
        assert(world_hash_find_live(NULL, 7, 4) == (void *)test_census_object &&
               !world_hash_find_live(NULL, 8, 4)); /* alive; not mapped */
        test_census_object[0xd3] = 1;
        assert(world_hash_find_live(NULL, 7, 4) == (void *)test_census_object); /* dying: still there */
        test_census_object[0xd3] = 2;
        assert(!world_hash_find_live(NULL, 7, 4) && world_hash_dead_skipped == skipped + 1); /* dead: gone */
        world_hash_find_raw = raw;
        world_hash_dead_skipped = skipped;
    }
    static _Alignas(16) unsigned char region[0x100], single[0x40], multi[0x40], action[3][0x20];
    static unsigned char *vector[2];
    unsigned char *saved_base = pnat_base;
    /* slot 1 at a post of another player's ship (header, post aboard): a secondary post's control position while X4's player
     * stands; the pilot's seat, no position, or seated already: not */
    {
        const int pilot = 313, seen = uics_seen_position;
        uics_pilot_position_test = pilot;
        uics_post_seated_test = test_uics_seated;
        uics_test.seated_answer = 0;
        uics_seen_position = 249;
        assert(uics_post_aboard_ok());
        uics_test.seated_answer = 1;
        assert(!uics_post_aboard_ok());
        uics_test.seated_answer = 0;
        uics_seen_position = pilot;
        assert(!uics_post_aboard_ok());
        uics_seen_position = 0;
        assert(!uics_post_aboard_ok());
        uics_post_seated_test = NULL;
        uics_pilot_position_test = 0;
        uics_seen_position = seen;
    }
    memset(single, 0, sizeof(single));
    memset(multi, 0, sizeof(multi));
    memset(action, 0, sizeof(action));
    pnat_base = region;
    void *vt;
    unsigned char *p;
    vt = region + 0x10;
    memcpy(action[0], &vt, 8);
    vt = region + 0x20;
    memcpy(action[1], &vt, 8);
    vt = region + 0x30;
    memcpy(action[2], &vt, 8);
    p = action[0];
    memcpy(single + 0x10, &p, 8);
    vector[0] = action[1];
    vector[1] = action[2];
    p = (unsigned char *)&vector[0];
    memcpy(multi + 0x10, &p, 8);
    p = (unsigned char *)&vector[2];
    memcpy(multi + 0x18, &p, 8);
    assert(uics_class(single, 0, 0) == 0x10 && !uics_class(single, 1, 0) && !uics_class(NULL, 0, 0));
    assert(uics_class(multi, 0, 1) == 0x20 && uics_class(multi, 1, 1) == 0x30 && !uics_class(multi, 2, 1));
    /* the table: the airlock and the control position, every slot; nothing else */
    assert(!uics_verdict(1, 0x10) && !uics_verdict(2, 0x10) && !uics_verdict(1, 0));
    assert(uics_verdict(1, UICS_CLASS_AIRLOCK) && uics_verdict(1, UICS_CLASS_CONTROL) &&
           uics_verdict(2, UICS_CLASS_AIRLOCK) && uics_verdict(8, UICS_CLASS_CONTROL));
    /* slot 1's vehicle (players/slots/pilot_death.h): another ship is expected with no ship of its own, or inside the window of an
     * applied action; never without the death module */
    {
        const int armed = pdeath_armed;
        const uint64_t until = pveh_allow_until;
        unsigned char ship[8] = {0};
        pdeath_armed = 0;
        pveh_allow_until = 0;
        assert(!pveh_adopt_ok(10, NULL));
        pdeath_armed = 1;
        assert(pveh_adopt_ok(10, NULL) && !pveh_adopt_ok(10, ship));
        pveh_allow(100);
        assert(pveh_adopt_ok(100 + PVEH_WINDOW, ship) && !pveh_adopt_ok(101 + PVEH_WINDOW, ship));
        pdeath_armed = armed;
        pveh_allow_until = until;
    }
    /* slot 1 out of its suit: X4 took its player off the suit's controls (no PlayerController) while it lives, the suit
     * whole or gone: the slot walks without a ship, no death; still at the controls of a whole suit: nothing; not in a
     * suit, or the player dying with it: not this */
    {
        static _Alignas(16) unsigned char player[0x200], seat[8];
        pilot_slot s;
        pdeath_slot d;
        const void *const was = pdeath_player;
        pdeath_player =
                NULL; /* as live: the controller's object, none without a controller; the life asked is the player's */
        const int in = pveh_in_suit, foot = pfoot_armed, fire = pfire_armed;
        const unsigned state = (unsigned)pfoot_state;
        const uint64_t lefts = pveh_lefts, ptick = pfoot_transition_tick;
        unsigned char *const ship = pnat_ship, *const ctl = pnat_controller;
        memset(player, 0, sizeof(player));
        memset(&s, 0, sizeof(s));
        memset(&d, 0, sizeof(d));
        pveh_player_test = player;
        pfoot_armed = 1;
        pfire_armed = 0;
        pveh_in_suit = 0;
        assert(!pveh_left(&s, &d, 7, NULL)); /* not in a suit */
        pveh_in_suit = 1;
        assert(!pveh_left(&s, &d, 7, seat) && pveh_in_suit &&
               !d.lost); /* flying it: nothing (the suit not seen dying) */
        player[PDEATH_LIFECYCLE] = 1;
        assert(!pveh_left(&s, &d, 7, NULL) && pveh_in_suit); /* the player goes too: a death, not this */
        player[PDEATH_LIFECYCLE] = 0;
        pfoot_state = PFOOT_SEATED;
        assert(pveh_left(&s, &d, 7, NULL) && !pveh_in_suit && d.lost && !pnat_ship && !pnat_controller &&
               pfoot_state == PFOOT_WALKING && pveh_lefts == lefts + 1);
        {
            const char *e = pdeath_take_events();
            assert(e && strstr(e, "left1:1"));
        }
        assert(!pveh_left(&s, &d, 8, NULL)); /* once */
        /* ...and stands in a ship by then: that ship is the slot's, no controller (as after a stand-up in it); a suit
         * around it, a ship that is going, no ship: still none */
        {
            static _Alignas(16) unsigned char home[0x200];
            const pilot_find_fn find = pdeath_find;
            void *const map = pdeath_map;
            const uint64_t aboards = pveh_aboards;
            uint64_t id = 0x4321;
            memset(home, 0, sizeof(home));
            memcpy(home + 8, &id, 8);
            pdeath_find = test_uics_find_home;
            pdeath_map = home;
            uics_test.home = home;
            pveh_around_test = test_uics_around;
            uics_test.around_ship = NULL;
            assert(!pveh_aboard(&s, &d) && d.lost); /* in no ship */
            uics_test.around_ship = home;
            home[PDEATH_LIFECYCLE] = 1;
            assert(!pveh_aboard(&s, &d) && d.lost); /* a ship that is going */
            home[PDEATH_LIFECYCLE] = 0;
            assert(pveh_aboard(&s, &d) && !d.lost && s.runtime == id && s.object == home &&
                   pnat_ship == home && !pnat_controller && pveh_aboards == aboards + 1);
            {
                const char *e = pdeath_take_events();
                assert(e && strstr(e, "aboard1:1"));
            }
            assert(!pveh_aboard(&s, &d)); /* once */
            pdeath_find = find;
            pdeath_map = map;
            pveh_around_test = NULL;
            pveh_aboards = aboards;
            pveh_aboard_until = 0;
        }
        pdeath_player = was;
        pveh_player_test = NULL;
        pveh_in_suit = in;
        pfoot_armed = foot;
        pfire_armed = fire;
        pfoot_state = state;
        pveh_lefts = lefts;
        pfoot_transition_tick = ptick;
        pnat_ship = ship;
        pnat_controller = ctl;
    }
    /* the on-foot click: refused until this module is armed, then this client's own */
    {
        const int foot = pfoot_armed, on = uics_on;
        pfoot_armed = 1;
        uics_on = 0;
        assert(pfoot_id(1u, 0x78) == PFOOT_REFUSE_ID && pstk_verdict(PSTK_STATE, 0x78) == PSTK_REFUSE);
        uics_on = 1;
        assert(pfoot_id(1u, 0x78) == PFOOT_NONE && pstk_verdict(PSTK_STATE, 0x78) == PSTK_LOCAL &&
               pstk_verdict_slot(PSTK_STATE, 0x78, 2) == PSTK_LOCAL);
        assert(pfoot_id(1u, 0x1a) == PFOOT_WALK_ID);
        pfoot_armed = foot;
        uics_on = on;
    }
    /* slots 2..N: the seat of the own ship while walking is the sit-down; another ship's, another class, seated: not */
    {
        static _Alignas(16) unsigned char ship[0x80], room[0x80], seat[0x80], other[0x80];
        unsigned char *q;
        memset(ship, 0, sizeof(ship));
        memset(other, 0, sizeof(other));
        q = ship;
        memcpy(room + 0x70, &q, 8);
        q = room;
        memcpy(seat + 0x70, &q, 8);
        assert(uics_under(seat, ship) && uics_under(room, ship) && uics_under(ship, ship) &&
               !uics_under(other, ship) && !uics_under(seat, other) && !uics_under(NULL, ship) &&
               !uics_under(seat, NULL));
        unsigned char *const was_ship = pslots[2].ship;
        const int armed = pfslot_armed, capturing = pstk_capturing;
        const unsigned slot = pstk_capture_slot;
        const unsigned char walking = (unsigned char)pfslots[2].walking;
        pslots[2].ship = ship;
        pfslot_armed = 1;
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        pfslots[2].walking = 1;
        assert(uics_slot_seat(2, UICS_CLASS_CONTROL, seat) && !uics_slot_seat(2, UICS_CLASS_AIRLOCK, seat) &&
               !uics_slot_seat(2, UICS_CLASS_CONTROL, other) && !uics_slot_seat(1, UICS_CLASS_CONTROL, seat));
        assert(!uics_seat_term(2, UICS_CLASS_CONTROL, seat) &&
               !strcmp(uics_seat_term(2, UICS_CLASS_AIRLOCK, seat), "class") &&
               !strcmp(uics_seat_term(1, UICS_CLASS_CONTROL, seat), "class"));
        pfslots[2].walking = 0;
        assert(!uics_slot_seat(2, UICS_CLASS_CONTROL, seat) &&
               !strcmp(uics_seat_term(2, UICS_CLASS_CONTROL, seat), "not_walking"));
        /* a refused seat click's row names the term (UI_GUARD_REFUSED args=), without the row's separators */
        uics_seat_note("not_walking", 2, seat);
        assert(!strncmp(uiguard_detail, "seat/not_walking/pos", 20) && !strpbrk(uiguard_detail, ",:"));
        uiguard_detail[0] = 0;
        /* the seat's click in the slot's record: GET_UP marked PFOOT_SEAT_CLICK (the key itself does nothing on foot) */
        {
            const LONG live = pnat_live;
            const pstk_record build = pstk_build;
            const int talk_was = cvo_talk_local_test;
            cvo_talk_local_test = 0; /* sector loading off: the click says nothing of the seat */
            memset(&pstk_build, 0, sizeof(pstk_build));
            pnat_live = 0;
            assert(!uics_seat_record(0) && !pstk_build.count);
            pnat_live = 1;
            assert(uics_seat_record(0) && pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_ACTION &&
                   pstk_build.events[0].id == PFOOT_GET_UP && pstk_build.events[0].value == PFOOT_SEAT_CLICK);
            cvo_talk_local_test = talk_was;
            pnat_live = live;
            pstk_build = build;
        }
        /* the airlock of the own ship: only while the slot may leave (alive, walking, the death module with its suit) */
        {
            const int darmed = pdeath_armed, dsuit = pdeath_suit, seated = pslots[2].seated,
                      pwalking = pslots[2].walking;
            const unsigned count = pilot_slot_count, dead = pilot_slots[1].dead;
            const pdeath_slot was = pdeath_slots[1];
            memset(&pdeath_slots[1], 0, sizeof(pdeath_slots[1]));
            pilot_slot_count = 2;
            pilot_slots[1].dead = 0;
            pslots[2].seated = 1;
            pslots[2].walking = 1;
            pdeath_armed = 1;
            pdeath_suit = 0;
            assert(!pvehk_may(2) && !uics_slot_airlock(2, UICS_CLASS_AIRLOCK, seat));
            pdeath_suit = 1;
            assert(pvehk_may(2) && uics_slot_airlock(2, UICS_CLASS_AIRLOCK, seat) &&
                   !uics_slot_airlock(2, UICS_CLASS_AIRLOCK, other) &&
                   !uics_slot_airlock(2, UICS_CLASS_CONTROL, seat) && !pvehk_may(1));
            pslots[2].walking = 0;
            assert(!pvehk_may(2));
            pslots[2].walking = 1;
            pdeath_slots[1].out = 2;
            assert(!pvehk_may(2) && !pvehk_ask(2, 50));
            pdeath_slots[1] = was;
            pdeath_armed = darmed;
            pdeath_suit = dsuit;
            pslots[2].seated = seated;
            pslots[2].walking = pwalking;
            pilot_slot_count = count;
            pilot_slots[1].dead = dead;
        }
        pslots[2].ship = was_ship;
        pfslot_armed = armed;
        pstk_capturing = capturing;
        pstk_capture_slot = slot;
        pfslots[2].walking = walking;
    }
    /* slot 1's seat at the apply: the action's check (this client's crosshair) is answered yes for the call through a
     * copy of the action's vtable, and the action has its own again after; not pinned, or a vtable whose two slots are
     * not the pinned functions: X4's perform as it is (the check says no here: nothing) */
    {
        static _Alignas(16) unsigned char cont[0x40], act[0x20];
        static void *vt[1 + UICS_SHADOW_SLOTS + 1];
        void *q;
        const int pinned = uics_seat_pinned;
        const LONG64 forced = uics_seat_forced, plain = uics_seat_plain;
        void *now = NULL;
        memset(cont, 0, sizeof(cont));
        memset(act, 0, sizeof(act));
        memset(vt, 0, sizeof(vt));
        vt[1 + 1] = region + UICS_CONTROL_POSSIBLE;
        vt[1 + 2] = region + UICS_CONTROL_EXECUTE; /* compared, never called */
        vt[1 + 18] = region; /* X4's class has 19: the last gives a text */
        q = &vt[1];
        memcpy(act, &q, 8);
        q = act;
        memcpy(cont + 0x10, &q, 8);
        uics_test.seat_asked = 0;
        uics_seat_pinned = 1;
        assert(uics_perform_seat(test_uics_original_seat, cont, 0, 0) == 1 && uics_test.seat_asked == 1 &&
               uics_test.seat_answer == 1);
        assert(UICS_SHADOW_SLOTS == 19u && ((uint64_t *)uics_shadow)[1 + 18] == (uint64_t)(uintptr_t)region);
        memcpy(&now, act, 8);
        assert(now == (void *)&vt[1] && !uics_shadow_action && uics_seat_forced == forced + 1 &&
               uics_seat_plain == plain);
        assert(vt[1 + 1] == (void *)(region + UICS_CONTROL_POSSIBLE)); /* the class's own vtable untouched */
        /* a fault inside the call: uics_call's restore finds the copy and puts the action's own back */
        uics_shadow_vtable = (uint64_t *)&vt[1];
        uics_shadow_action = act;
        q = uics_shadow + 1;
        memcpy(act, &q, 8);
        uics_shadow_restore();
        memcpy(&now, act, 8);
        assert(now == (void *)&vt[1] && !uics_shadow_action);
        uics_shadow_restore();
        memcpy(&now, act, 8);
        assert(now == (void *)&vt[1]); /* again: nothing */
        /* another function in the slot: left to X4 */
        vt[1 + 1] = (void *)test_uics_possible_no;
        assert(uics_perform_seat(test_uics_original_seat, cont, 0, 0) == 0 && uics_test.seat_asked == 2 &&
               uics_seat_plain == plain + 1 && uics_seat_forced == forced + 1);
        vt[1 + 1] = region + UICS_CONTROL_POSSIBLE;
        uics_seat_pinned = 0;
        memcpy(&now, act, 8);
        assert(now == (void *)&vt[1]);
        uics_seat_pinned = pinned;
        InterlockedExchange64(&uics_seat_forced, forced);
        InterlockedExchange64(&uics_seat_plain, plain);
        {
            char out[1024];
            assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " seat=") && strstr(out, " instant="));
        }
    }
    uics_perform_test[0] = test_uics_original_single;
    uics_perform_test[1] = test_uics_original_multi;
    uics_export_test = test_uics_export;
    uics_test.originals[0] = uics_test.originals[1] = 0;
    uics_test.exports = 0;
    const LONG64 passed = uics_passed;
    /* X4's own call: straight through */
    InterlockedExchange(&uics_mode, UICS_PASS);
    assert(uics_perform_single(single, 0) == 1 && uics_test.originals[0] == 1 && uics_passed == passed + 1);
    /* a peek: the class noted, nothing performed */
    uics_test.container = single;
    uics_test.multi = 0;
    assert(uics_call(UICS_PEEK, 0x1234, "con_airlock", 0, 0) && uics_test.exports == 1 && uics_seen == 0x10 &&
           !uics_ran && uics_test.originals[0] == 1);
    assert(uics_test.component == 0x1234 && !strcmp(uics_test.connection, "con_airlock") &&
           uics_mode == UICS_PASS);
    uics_test.container = multi;
    uics_test.multi = 1;
    assert(uics_call(UICS_PEEK, 0x1234, "con_x", 1, 0) && uics_seen == 0x30 && !uics_test.originals[1]);
    /* an apply: the named class performs, another class or a missing action does not */
    assert(uics_call(UICS_APPLY, 0x1234, "con_x", 1, 0x30) && uics_ran && uics_test.originals[1] == 1 &&
           uics_test.last_index == 1);
    assert(uics_call(UICS_APPLY, 0x1234, "con_x", 0, 0x30) && !uics_ran && uics_seen == 0x20 &&
           uics_test.originals[1] == 1);
    assert(uics_call(UICS_APPLY, 0x1234, "con_x", 5, 0x30) && !uics_ran && !uics_seen &&
           uics_test.originals[1] == 1);
    /* a placed bomb's actions (header, the bomb classes): every slot may use them; slot k's apply performs in its scope only */
    {
        const uint32_t bombs[4] = {UICS_CLASS_BOMB_TRIGGER, UICS_CLASS_BOMB_TRIGGER_ALL,
                                   UICS_CLASS_BOMB_DEFUSE, UICS_CLASS_BOMB_DETACH};
        for (unsigned i = 0; i < 4; i++) {
            assert(uics_is_bomb(bombs[i]) && uics_verdict(1, bombs[i]) && uics_verdict(3, bombs[i]) &&
                   uics_verdict(8, bombs[i]));
        }
        assert(!uics_is_bomb(UICS_CLASS_HACK) &&
               !uics_is_bomb(0x2abc340u)); /* the second DetachBombAction (no execute) stays out */
        const unsigned scope = pstk_scope_slot;
        const LONG64 applied = uics_bomb_applied, stale = uics_bomb_stale;
        const char *why = "-";
        const unsigned performed = uics_test.originals[1];
        pstk_scope_slot = 0;
        assert(uics_bomb_run(3, 0x1234, "con_x", 1, 0x30, &why) && uics_test.originals[1] == performed &&
               uics_bomb_stale == stale + 1);
        pstk_scope_slot = 3;
        assert(uics_bomb_run(3, 0x1234, "con_x", 1, 0x30, &why) && uics_test.originals[1] == performed + 1 &&
               uics_bomb_applied == applied + 1);
        pstk_scope_slot = 8;
        assert(uics_bomb_run(3, 0x1234, "con_x", 1, 0x30, &why) &&
               uics_test.originals[1] == performed + 1); /* another slot's scope */
        assert(uics_bomb_run(8, 0x1234, "con_x", 0, 0x30, &why) && uics_test.originals[1] == performed + 1 &&
               uics_bomb_stale == stale + 3); /* gone: stale */
        pstk_scope_slot = scope;
        InterlockedExchange64(&uics_bomb_applied, applied);
        InterlockedExchange64(&uics_bomb_stale, stale);
        uics_test.originals[1] = performed;
    }
    /* another thread's call during a peek passes: the mode is this thread's */
    {
        const DWORD mine = uics_thread;
        InterlockedExchange(&uics_mode, UICS_PEEK);
        uics_thread = mine + 1;
        assert(uics_perform_single(single, 0) == 1 && uics_test.originals[0] == 2);
        InterlockedExchange(&uics_mode, UICS_PASS);
        uics_thread = mine;
    }
    /* the event's shape: reference, index, class, name; not armed and a class nobody may use are refused */
    {
        unsigned char data[UIREP_REF + 6 + 4];
        const char *why = "-";
        const int armed = uics_armed;
        memset(data, 0, sizeof(data));
        data[UIREP_REF] = 0;
        data[UIREP_REF + 1] = 0x10;
        data[UIREP_REF + 5] = 4;
        memcpy(data + UIREP_REF + 6, "con1", 4);
        uics_armed = 0;
        assert(!uics_event_ok(1, UICS_OP, data, sizeof(data), &why) && !strcmp(why, "ui_compslot"));
        uics_armed = 1;
        why = "-";
        assert(!uics_event_ok(1, UICS_OP, data, sizeof(data), &why) && !strcmp(why, "ui_compslot_class"));
        why = "-";
        assert(!uics_event_ok(1, UICS_OP, data, sizeof(data) - 1, &why) && !strcmp(why, "ui_compslot"));
        data[UIREP_REF + 5] = 0;
        why = "-";
        assert(!uics_event_ok(1, UICS_OP, data, UIREP_REF + 7, &why) && !strcmp(why, "ui_compslot"));
        uics_armed = armed;
    }
    /* the target system's instant action: the container's kind by its own perform, the connection's name, the claim's
     * early answers (not armed: not this module's; armed outside a capture: refused) */
    {
        static _Alignas(16) unsigned char cs[0x20], cm[0x20], cx[0x20];
        static void *vs[0x13], *vm[0x13], *vx[0x13];
        void *q;
        char name[UICS_NAME_MAX + 1];
        static char longname[UICS_NAME_MAX + 8];
        uint64_t frame[12] = {0}, ret = 7;
        const int armed = uics_armed;
        const unsigned was = uics_action_index;
        vs[UICS_CONTAINER_PERFORM / 8] = region + UICS_SINGLE_PERFORM;
        vm[UICS_CONTAINER_PERFORM / 8] = region + UICS_MULTI_PERFORM;
        vx[UICS_CONTAINER_PERFORM / 8] = region + 1;
        q = vs;
        memcpy(cs, &q, 8);
        q = vm;
        memcpy(cm, &q, 8);
        q = vx;
        memcpy(cx, &q, 8);
        assert(uics_container_kind(cs) == 0 && uics_container_kind(cm) == 1 &&
               uics_container_kind(cx) == -1 && uics_container_kind(NULL) == -1);
        assert(uics_name("con_pilot", name) == 9 && !strcmp(name, "con_pilot") && !uics_name("", name) &&
               !uics_name(NULL, name));
        memset(longname, 'a', sizeof(longname) - 1);
        assert(!uics_name(longname, name));
        uics_armed = 0;
        uics_action_index = 5;
        assert(!uics_action_decide(5, frame, &ret) && !ret);
        uics_armed = 1;
        assert(!uics_action_decide(6, frame, &ret)); /* another entry's call */
        {
            const LONG64 refused = uics_refused, instant = uics_instant;
            ret = 7;
            (void)uics_action_decide(5, frame, &ret); /* no lua_State, no capture: refused */
            assert(!ret && uics_refused == refused + 1 && uics_instant == instant + 1);
            InterlockedExchange64(&uics_refused, refused);
            InterlockedExchange64(&uics_instant, instant);
        }
        uics_armed = armed;
        uics_action_index = was;
    }
    /* a person on foot (talk): the first person action around a comm action, slot 1 or any walking slot; taken once */
    {
        static _Alignas(16) unsigned char person[0x20], comm[0x20], other[0x20];
        void *q;
        q = region + UICS_CLASS_PERSON;
        memcpy(person, &q, 8);
        q = comm;
        memcpy(person + 8, &q, 8);
        q = region + UICS_CLASS_COMM;
        memcpy(comm, &q, 8);
        q = region + UICS_CLASS_HACK;
        memcpy(other, &q, 8);
        uics_talk = 0;
        uics_talks = uics_talks_taken = 0;
        assert(!uics_talk_take());
        for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
            assert(uics_talk_click(k, k >= 2, UICS_CLASS_PERSON, person, 0x1000u + k) &&
                   uics_talk_take() == 0x1000u + k && !uics_talk_take());
            if (k >= 2) {
                assert(!uics_talk_click(k, 0, UICS_CLASS_PERSON, person, 0x1000u + k)); /* seated */
            }
        }
        assert(uics_talks == (LONG64)PILOT_SLOTS && uics_talks_taken == (LONG64)PILOT_SLOTS);
        assert(!uics_talk_click(0, 1, UICS_CLASS_PERSON, person, 5) &&
               !uics_talk_click(PILOT_SLOTS + 1, 1, UICS_CLASS_PERSON, person, 5));
        assert(!uics_talk_click(2, 1, UICS_CLASS_HACK, person, 5) &&
               !uics_talk_click(2, 1, UICS_CLASS_PERSON, NULL, 5) &&
               !uics_talk_click(2, 1, UICS_CLASS_PERSON, person, 0));
        q = other;
        memcpy(person + 8, &q, 8);
        assert(!uics_talk_click(2, 1, UICS_CLASS_PERSON, person, 5)); /* around another action: refused */
        q = NULL;
        memcpy(person + 8, &q, 8);
        assert(!uics_talk_click(2, 1, UICS_CLASS_PERSON, person, 5) && !uics_talk_take());
        uics_talks = uics_talks_taken = 0;
    }
    /* the transporter room's terminal: a walking slot 2..N at any transporter (its own ship's, a station's); the
     * menu's spacesuit target (a zone) is refused outside a capture and for another entry is not this module's */
    {
        static unsigned char ship[0x80], room[0x80], other[0x80];
        unsigned char *p;
        uint64_t frame[12] = {0}, ret = 7;
        const int armed = uics_armed, farmed = pfslot_armed, fwalking = pfslots[2].walking,
                  capturing = pstk_capturing;
        const unsigned slot = pstk_capture_slot, was = uics_transport_index;
        unsigned char *const sship = pslots[2].ship;
        memset(ship, 0, sizeof(ship));
        memset(room, 0, sizeof(room));
        memset(other, 0, sizeof(other));
        p = ship;
        memcpy(room + 0x70, &p, 8);
        pslots[2].ship = ship;
        pfslot_armed = 1;
        pfslots[2].walking = 1;
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        assert(uics_slot_terminal(2, UICS_CLASS_TRANSPORTER, room) &&
               uics_slot_terminal(2, UICS_CLASS_TRANSPORTER, ship) &&
               uics_slot_terminal(2, UICS_CLASS_TRANSPORTER, other) &&
               !uics_slot_terminal(2, UICS_CLASS_TRANSPORTER, NULL) &&
               !uics_slot_terminal(2, UICS_CLASS_CONTROL, room) &&
               uics_slot_terminal(1, UICS_CLASS_TRANSPORTER, room) &&
               uics_slot_terminal(1, UICS_CLASS_TRANSPORTER, other) && /* slot 1: X4's own tests */
               !uics_slot_terminal(1, UICS_CLASS_CONTROL, room));
        /* slot 1's command is its own class: slot 1 only, never the action's class as an event */
        assert(uics_verdict(1, UICS_CLASS_TRANSPORT) && uics_verdict(2, UICS_CLASS_TRANSPORT) &&
               !uics_verdict(1, UICS_CLASS_TRANSPORTER) && !uics_verdict(2, UICS_CLASS_TRANSPORTER));
        pfslots[2].walking = 0;
        assert(!uics_slot_terminal(2, UICS_CLASS_TRANSPORTER, room));
        pslots[2].ship = sship;
        pfslot_armed = farmed;
        pfslots[2].walking = fwalking;
        pstk_capturing = capturing;
        pstk_capture_slot = slot;
        uics_armed = 0;
        uics_transport_index = 9;
        assert(!uics_transport_decide(9, frame, &ret) && !ret);
        uics_armed = 1;
        assert(!uics_transport_decide(8, frame, &ret)); /* another entry's call */
        {
            const LONG64 refused = uics_refused;
            ret = 7;
            (void)uics_transport_decide(9, frame, &ret); /* no target, no capture: refused */
            assert(!ret && uics_refused == refused + 1 && !uics_transports);
            InterlockedExchange64(&uics_refused, refused);
        }
        assert(!uics_is_zone(NULL));
        uics_armed = armed;
        uics_transport_index = was;
    }
    /* a station's control panel (header, hack): the question for slot 1 and a walking slot 2..N at a hack type only;
     * the Yes is one event (reference, 0, the class, the connection's name, the type's id); its shape is checked */
    {
        const int farmed = pfslot_armed, fwalking = pfslots[2].walking, fwalking3 = pfslots[3].walking,
                  capturing = pstk_capturing, armed = uics_armed;
        const unsigned slot = pstk_capture_slot, was = uics_hack_index;
        const LONG64 refused = uics_hack_refused;
        uint64_t frame[12] = {0}, ret = 7;
        uics_ishack_test = test_uics_ishack;
        pfslot_armed = 1;
        pstk_capturing = 1;
        assert(uics_verdict(1, UICS_CLASS_HACK) && uics_verdict(2, UICS_CLASS_HACK));
        pstk_capture_slot = 1;
        assert(uics_hack_question(0x55, "con_hack_01") && !uics_hack_question(0x55, "con_access_01") &&
               !uics_hack_question(0x56, "con_hack_01"));
        pstk_capture_slot = 2;
        pfslots[2].walking = 0;
        assert(!uics_hack_question(0x55, "con_hack_01")); /* seated: no panel */
        pfslots[2].walking = 1;
        assert(uics_hack_question(0x55, "con_hack_01") && !uics_hack_question(0x55, "con_access_01"));
        assert(!uics_hack_question(0x55, NULL) && uics_hack_refused == refused + 5);
        pstk_capture_slot = 3;
        pfslots[3].walking = 0;
        assert(!uics_hack_question(0x55, "con_hack_01"));
        {
            unsigned char data[UIREP_REF + 6 + 9 + 1 + 12];
            const char *why = "-";
            unsigned n = 0;
            uirep_put_ref(data, 0x55);
            n = UIREP_REF;
            data[n++] = 0;
            for (unsigned i = 0; i < 4; i++) {
                data[n++] = (unsigned char)(UICS_CLASS_HACK >> (8 * i));
            }
            data[n++] = 9;
            memcpy(data + n, "con_hack1", 9);
            n += 9;
            data[n++] = 12;
            memcpy(data + n, "hack_storage", 12);
            n += 12;
            assert(n == sizeof(data));
            uics_armed = 1;
            assert(uics_event_ok(2, UICS_OP, data, n, &why) && uics_event_ok(1, UICS_OP, data, n, &why));
            why = "-";
            assert(!uics_event_ok(2, UICS_OP, data, n - 1, &why) &&
                   !strcmp(why, "ui_compslot")); /* the type cut short */
            why = "-";
            assert(!uics_event_ok(2, UICS_OP, data, UIREP_REF + 6 + 9, &why) &&
                   !strcmp(why, "ui_compslot")); /* no type: not a hack's shape */
            data[UIREP_REF + 6 + 9] = 0;
            why = "-";
            assert(!uics_event_ok(2, UICS_OP, data, UIREP_REF + 6 + 9 + 1, &why) &&
                   !strcmp(why, "ui_compslot"));
            data[UIREP_REF + 6 + 9] = UICS_TYPE_MAX + 1;
            why = "-";
            assert(!uics_event_ok(2, UICS_OP, data, n, &why) && !strcmp(why, "ui_compslot"));
        }
        /* the export's claim: not armed or another entry is not this module's; outside a capture refused */
        uics_armed = 0;
        uics_hack_index = 11;
        assert(!uics_hack_decide(11, frame, &ret) && !ret);
        uics_armed = 1;
        assert(!uics_hack_decide(10, frame, &ret));
        pstk_capturing = 0;
        ret = 7;
        (void)uics_hack_decide(11, frame, &ret);
        assert(!ret && !uics_hack_captured);
        InterlockedExchange64(&uics_hack_refused, refused);
        uics_ishack_test = NULL;
        pfslot_armed = farmed;
        pfslots[2].walking = fwalking;
        pfslots[3].walking = fwalking3;
        pstk_capturing = capturing;
        pstk_capture_slot = slot;
        uics_armed = armed;
        uics_hack_index = was;
    }
    test_ui_compslot_goto();
    test_ui_compslot_scan();
    test_ui_compslot_workbench();
    test_ui_compslot_crate();
    test_ui_compslot_parts();
    test_ui_compslot_group();
    test_ui_compslot_lift_hull();
    test_ui_compslot_lift_floor();
    test_ui_compslot_lift_module();
    test_ui_compslot_booth_snaps();
    test_ui_compslot_booth_doors();
    test_ui_compslot_booth_rest();
    test_ui_compslot_lift();
    {
        char out[1024];
        assert(uics_status(out, sizeof(out)) && strstr(out, " goto=") && strstr(out, " compslot=") &&
               strstr(out, " last=") && strstr(out, " seat=") && strstr(out, " instant=") &&
               strstr(out, " terminal=") && strstr(out, " hack=") && strstr(out, " bombs=") &&
               strstr(out, " switches="));
    }
    uics_perform_test[0] = uics_perform_test[1] = NULL;
    uics_export_test = NULL;
    uics_seen = uics_expected = 0;
    uics_ran = 0;
    InterlockedExchange64(&uics_passed, passed);
    pnat_base = saved_base;
    puts("ui compslot: the action's class from a single and a multi container, peek and apply through the perform hooks, the event's shape, the click and the own seat of slots 2..N, a control panel's question and hack event PASS");
}
