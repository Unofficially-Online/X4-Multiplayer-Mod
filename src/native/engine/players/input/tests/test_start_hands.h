/* players/input/start_hands.h: at the first steps of a start player 1's hands are the save's on every PC, whatever the
 * PC's own stick told X4 before our pass took the controls; not on a late joiner, not in play, not another player's. */
static float test_shands_save; /* the throttle in the save */
static void *test_shands_make(void *controller, void *owner, void *save, void *unused) {
    (void)owner;
    (void)save;
    (void)unused;
    shands_defaults(X4P(SHANDS_BANK));
    memcpy(X4P(CTLS_SETPOINT), &test_shands_save, 4);
    return controller;
}
static float test_shands_throttle(void) {
    float now = 0;
    memcpy(&now, X4P(CTLS_SETPOINT), 4);
    return now;
}
/* What a stick that stands at `place` leaves in the bank: X4's 0xd87f70, axes 4 and 3, and a key held. */
static void test_shands_stick(float place) {
    unsigned char *const bank = X4P(SHANDS_BANK);
    memcpy(bank + SHANDS_THROTTLE, &place, 4);
    memcpy(bank + 0x50, &place, 4);
    memcpy(bank + 0x08, &place, 4);
    bank[0xda] = 1;
    X4P(SHANDS_TRIGGERS)[0] = 1;
}
static void test_shands_load(float save) {
    int one = 0;
    test_shands_save = save;
    stats.issued = 0;
    assert(shands_made(&one, NULL, NULL, NULL) == &one && shands.loaded == save);
}

/* Every byte put back is one that a late joiner gets from the host, and no held key or axis of the bank is forgotten. */
static void test_shands_lists(void) {
    unsigned char mine[0x278] = {0};
    for (unsigned i = 0; i < SHANDS_PARTS; i++) {
        assert(shands_parts[i].at + shands_parts[i].size <= SHANDS_COVERED);
        for (unsigned b = 0; b < shands_parts[i].size; b++) {
            assert(!mine[shands_parts[i].at + b]);
            mine[shands_parts[i].at + b] = 1;
        }
    }
    memset(mine + SHANDS_THROTTLE, 1, 4);
    for (unsigned r = 0; r < VPL_REGION_COUNT; r++) {
        const vpl_region *v = &vpl_regions[r];
        if (v->base != VPL_BASE_IMAGE || v->offset < SHANDS_BANK || v->offset >= SHANDS_BANK + sizeof(mine)) {
            continue;
        }
        for (unsigned b = 0; b < v->size; b++) {
            unsigned char *m = &mine[v->offset - SHANDS_BANK + b];
            if (*m) {
#ifndef X4MP_RUST_PILOT_JOIN_MODULES
                assert(pjoin_b1_region(v)); /* a joiner gets it too */
#endif
                *m = 2;
            } else {
                assert(v->cls != VPL_DEVICE ||
                       v->offset == 0x2f4b787u); /* the steering mode: the ship's update */
            }
        }
    }
    for (unsigned b = 0; b < sizeof(mine); b++) {
        assert(mine[b] != 1);
    }
}

/* Two PCs load one save with the throttle at 0.9; the second one has a stick that stands at 0.2246. */
static void test_shands_start(void) {
    unsigned char first[0x278], limits[8];
    for (unsigned pc = 1; pc <= 2; pc++) {
        test_shands_load(0.9f);
        memset(X4P(SHANDS_BANK) + 0x48, 0x5a, 8); /* the limits are the ship's: left alone */
        memcpy(limits, X4P(SHANDS_BANK) + 0x48, 8);
        for (uint64_t step = 1; step <= 40; step++) {
            stats.issued = step;
            if (pc == 2 && step <= 2) {
                test_shands_stick(0.2246f);
            }
            shands_frame(1);
            assert(test_shands_throttle() == 0.9f && !memcmp(limits, X4P(SHANDS_BANK) + 0x48, 8));
            if (step == 1) {
                assert(shands.row == 1 && (pc == 2) == (shands.seen == 0.2246f) &&
                       (pc == 2) == !!shands.differed);
                if (pc == 1) {
                    memcpy(first, X4P(SHANDS_BANK), sizeof(first));
                } else {
                    assert(!memcmp(first, X4P(SHANDS_BANK), sizeof(first)) && !X4P(SHANDS_TRIGGERS)[0]);
                }
            }
            if (step == 37) {
                assert(shands.row == 37 && shands.made && !shands.later == (pc == 1));
            }
        }
        assert(!shands.made); /* the start is over */
    }
    /* the controls are taken: what the records replay stays */
    test_shands_stick(0.4f);
    shands_frame(1);
    assert(test_shands_throttle() == 0.4f && X4P(SHANDS_BANK)[0xda] == 1);
}
/* 'observe' is the game before: the two ships fly with two throttles. It only counts. */
static void test_shands_observe(void) {
    test_shands_load(0.9f);
    stats.issued = 1;
    test_shands_stick(0.2246f);
    shands_frame(0);
    assert(test_shands_throttle() == 0.2246f && shands.differed && shands.seen == 0.2246f && shands.row == 1);
}
static void test_shands_not(void) {
    test_shands_load(0.9f);
    /* another player's hands are in the bank */
    stats.issued = 1;
    test_shands_stick(0.3f);
    pstk_scope_slot = 2;
    shands_frame(1);
    pstk_scope_slot = 0;
    assert(test_shands_throttle() == 0.3f && shands.made && !shands.row);
    /* a late joiner: its hands come from the host with the package */
    const __typeof__(join_rx.based) based = join_rx.based;
    const __typeof__(join_rx.t.gate.tick) tick = join_rx.t.gate.tick;
    join_rx.based = 1;
    join_rx.t.gate.tick = 9000;
    stats.issued = 9001;
    shands_frame(1);
    assert(test_shands_throttle() == 0.3f && !shands.made);
    test_shands_load(0.9f);
    stats.issued = 1;
    test_shands_stick(0.3f);
    shands_frame(1);
    assert(test_shands_throttle() == 0.3f && !shands.made);
    /* one whose save is of the start's first steps goes through it with everyone */
    join_rx.t.gate.tick = 20;
    test_shands_load(0.9f);
    stats.issued = 21;
    test_shands_stick(0.3f);
    shands_frame(1);
    assert(test_shands_throttle() == 0.9f);
    join_rx.based = based;
    join_rx.t.gate.tick = tick;
    /* a seat taken in play makes a controller too, and single player has no session: neither is a start */
    int seat = 0;
    shands.made = 0;
    stats.issued = 500;
    test_shands_save = 0.0f;
    assert(shands_made(&seat, NULL, NULL, NULL) == &seat && !shands.made);
    stats.active = 0;
    stats.issued = 0;
    assert(shands_made(&seat, NULL, NULL, NULL) == &seat && !shands.made);
    stats.active = 1;
    test_shands_stick(0.3f);
    shands_frame(1);
    assert(test_shands_throttle() == 0.3f);
    /* a start on foot makes none in the load: nothing is written, and the row says made=0 once */
    shands.row = 37;
    shands_frame(1);
    assert(!shands.row);
    stats.issued = 1;
    pstk_scope_slot = 2; /* another player's hands are not this row's */
    shands_frame(1);
    assert(!shands.row);
    pstk_scope_slot = 0;
    shands_frame(1);
    assert(shands.row == 1 && test_shands_throttle() == 0.3f);
    /* a resync within the start: the X4 that goes on has the old round's note, a fresh one has none. The arming before the
     * load drops it, so a load on foot leaves both alone. */
    test_shands_load(0.9f);
    stats.issued = 10;
    shands_frame(1);
    assert(shands.made && test_shands_throttle() == 0.9f);
    shands.installed = 1;
    assert(shands_arm());
    shands.installed = 0;
    stats.issued = 0;
    test_shands_stick(0.3f);
    shands_frame(1);
    stats.issued = 1;
    shands_frame(1);
    assert(!shands.made && shands.row == 1 && test_shands_throttle() == 0.3f);
}
/* X4's share count, its requests and flight control. 0xd9cc30 asks and withdraws; the flight keys follow among the keys of
 * a frame (0x1250170), which come behind the ship's move and before the UI. */
#define TEST_SHANDS_COUNT ((uint32_t *)X4P(0x2f4b7e4))
#define TEST_SHANDS_ASKED (X4P(0x2f4b829)[0])
#define TEST_SHANDS_FLIGHT (X4P(0x2f4b828)[0])
static unsigned char test_shands_input[0x1400]; /* X4's input object; the contexts' active bytes from +0x10 + 0x650 */
#define TEST_SHANDS_KEYS(context) test_shands_input[0x10u + 0x650u + (context) * 0xd0u]
static char test_shands_way[64]; /* every switch that gives player 1's ship a new way, in order, with the ship's moves */
static unsigned test_shands_stopped;
static void test_shands_note(char what) {
    const size_t length = strlen(test_shands_way);
    assert(length + 1 < sizeof(test_shands_way));
    test_shands_way[length] = what;
    test_shands_way[length + 1] = 0;
}
static void test_shands_refresh(char present) {
    TEST_SHANDS_ASKED = present && !*TEST_SHANDS_COUNT;
}
static void test_shands_menu(int open) {
    *TEST_SHANDS_COUNT += open ? 1 : -1;
    test_shands_refresh(1);
}
/* X4's switch: with 'stop ship in menus' on it stops the ship as the keys go off, throttle and travel mode. */
static void test_shands_switch(int context, char active) {
    if (context != 8) {
        return;
    }
    test_shands_note(active ? '+' : '-');
    TEST_SHANDS_FLIGHT = active;
    if (!active && X4P(X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS)[0]) {
        memset(X4P(CTLS_SETPOINT), 0, 4);
        ++test_shands_stopped;
    }
    test_shands_refresh(1);
}
static void test_shands_context(void *mapping, int context) {
    assert(mapping == test_shands_input + 0x10);
    if (!TEST_SHANDS_KEYS(context)) {
        test_shands_switch(context, 1);
        TEST_SHANDS_KEYS(context) = 1;
    }
}
static unsigned char *test_shands_controller(void) {
    return test_shands_input;
}
static void test_shands_keys(void) {
    static const int three[] = {8, 0xf, 0x10};
    const int asked = TEST_SHANDS_ASKED;
    for (unsigned i = 0; i < 3; i++) {
        if (asked) {
            test_shands_context(test_shands_input + 0x10, three[i]);
        } else if (TEST_SHANDS_KEYS(three[i])) {
            test_shands_switch(three[i], 0);
            TEST_SHANDS_KEYS(three[i]) = 0;
        }
    }
}
/* The load's own frame up to its UI: X4 asks for the flight keys only where no menu is open. */
enum {
    TEST_SHANDS_NONE,
    TEST_SHANDS_IN_LOAD, /* a menu opened while X4 loaded */
    TEST_SHANDS_BEHIND,  /* opened by the UI of the load's frame, before the probe's look */
    TEST_SHANDS_CLOSED,  /* open in the load, closed there */
    TEST_SHANDS_CASES
};
static int test_shands_probe = 1; /* 0: a probe that does not look */
static void test_shands_loaded(int menu) {
    test_shands_load(0.9f);
    memset(test_shands_input, 0, sizeof(test_shands_input));
    test_shands_way[0] = 0;
    test_shands_stopped = 0;
    pilot_controls_owned = 0;
    TEST_SHANDS_FLIGHT = 0;
    X4P(SHANDS_BANK)[SHANDS_ENABLED] = 1;
    *TEST_SHANDS_COUNT = menu == TEST_SHANDS_IN_LOAD || menu == TEST_SHANDS_CLOSED;
    test_shands_refresh(1);
    test_shands_note('m');
    test_shands_keys();
    if (menu == TEST_SHANDS_BEHIND || menu == TEST_SHANDS_CLOSED) {
        test_shands_menu(menu == TEST_SHANDS_BEHIND);
    }
}
/* The start up to step 2: what player 1's ship went through. X4 calls no controller update before step 1 (MEASURED 26 Dec:
 * 3 calls at the arming, the 4th in step 1), and the probe's look runs once there. */
static const char *test_shands_steps(int menu) {
    test_shands_loaded(menu);
    if (test_shands_probe) {
        shands_stand();
    }
    for (uint64_t step = 1; step <= 2; step++) {
        stats.issued = step;
        shands_frame(1);
        test_shands_note('m');
        test_shands_keys();
    }
    return test_shands_way;
}
static void test_shands_parked(void) {
    const int armed = pnat_armed, owned = pilot_controls_owned;
    const unsigned mode = pnat_mode, mask = pstk_slot_mask, suppress = pilot_suppress;
    unsigned char *const base = pnat_base, *const stop = X4P(X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS);
    unsigned char *const input = test_shands_input;
    const int options = pstk_own_options;
    char first[sizeof(test_shands_way)];
    shands.refresh_test = test_shands_refresh;
    shands.off_test = test_shands_switch;
    shands.on_test = test_shands_context;
    shands.controller_test = test_shands_controller;
    memcpy(X4P(CTLS_INPUT), &input, 8);
    pnat_base = image;
    pnat_mode = PNAT_MODE_STOCK;
    pstk_slot_mask = 3;
    pilot_suppress = 1;
    pstk_own_options = 0;
    pnat_armed = 1;
    /* no menu, as in every game before: on behind the load's move, off before that of step 1, once more behind it */
    strcpy(first, test_shands_steps(TEST_SHANDS_NONE));
    assert(!strcmp(first, "m+-m-m") && shands.stand == 1 && !shands.on && shands.off == 1);
    pilot_controls_release(test_shands_refresh, TEST_SHANDS_COUNT, 1);
    /* without the look the ship of the PC with a menu gets none of them: esc-02941f-start-p1 and -start-p2 */
    test_shands_probe = 0;
    assert(!strcmp(test_shands_steps(TEST_SHANDS_IN_LOAD), "mmm") && !shands.stand && !shands.off);
    pilot_controls_release(test_shands_refresh, TEST_SHANDS_COUNT, 1);
    test_shands_probe = 1;
    /* with it the same ones at the same places, wherever the menu was opened or closed */
    for (int menu = 0; menu < TEST_SHANDS_CASES; menu++) {
        assert(!strcmp(test_shands_steps(menu), first) && test_shands_throttle() == 0.9f);
        assert(shands.stand == 1 && !shands.shut && !shands.again && shands.off == 1);
        assert(shands.on == (unsigned)(menu == TEST_SHANDS_IN_LOAD || menu == TEST_SHANDS_CLOSED));
        const unsigned open = menu == TEST_SHANDS_IN_LOAD || menu == TEST_SHANDS_BEHIND;
        assert(pilot_controls_owned && *TEST_SHANDS_COUNT == 1u + open && !TEST_SHANDS_FLIGHT);
        /* what the pass of step 1 finds is in order */
        assert(pilot_controls_check(test_shands_refresh, TEST_SHANDS_COUNT, &TEST_SHANDS_ASKED,
                                    &TEST_SHANDS_FLIGHT, NULL, NULL, 1));
        if (open) { /* the menu closes: our share still holds the controls */
            test_shands_menu(0);
            assert(!TEST_SHANDS_ASKED);
        }
        pilot_controls_release(test_shands_refresh, TEST_SHANDS_COUNT, 1);
        assert(!pilot_controls_owned && !*TEST_SHANDS_COUNT && TEST_SHANDS_ASKED);
    }
    /* X4 sets its count back behind our share: taken again */
    test_shands_loaded(TEST_SHANDS_NONE);
    assert(shands_stand() == 1);
    pilot_controls_owned = 1;
    stats.issued = 1;
    shands_frame(1);
    assert(!TEST_SHANDS_FLIGHT && shands.again == 1 && shands.off == 1 && *TEST_SHANDS_COUNT == 1);
    pilot_controls_release(test_shands_refresh, TEST_SHANDS_COUNT, 1);
    /* 'stop ship in menus' is on for this PC's player: player 1's ship does not stop, the choice is kept */
    for (int menu = 0; menu < TEST_SHANDS_CASES; menu++) {
        pstk_own_options = 1;
        pstk_fly_start();
        X4P(X4_RVA_OPTIONS_OPTION_AUTOROLL)[0] = X4P(X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST)[0] = 1;
        X4P(X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST)[0] = 0;
        *stop = 1;
        assert(!strcmp(test_shands_steps(menu), first) && !test_shands_stopped);
        assert(test_shands_throttle() == 0.9f && !*stop && pstk_fly_own == PSTK_FLY_MENU_STOPS);
        pilot_controls_release(test_shands_refresh, TEST_SHANDS_COUNT, 1);
        pstk_fly_start();
        assert(*stop == 1);
    }
    /* the look leaves the options alone: a menu open there shows this PC's own */
    test_shands_loaded(TEST_SHANDS_IN_LOAD);
    pstk_fly_show();
    assert(shands_stand() == 1 && *stop == 1);
    pstk_fly_shown();
    pstk_fly_start();
    *stop = 0;
    pstk_own_options = options;
    /* a save in which the player may not steer, and a start without a controller in hand: X4 asks on no PC */
    test_shands_loaded(TEST_SHANDS_IN_LOAD);
    X4P(SHANDS_BANK)[SHANDS_ENABLED] = 0;
    assert(!shands_stand() && shands.stand == 1 && !shands.on && !strcmp(test_shands_way, "m"));
    /* one player alone, 'observe' */
    pstk_slot_mask = 1;
    assert(!strcmp(test_shands_steps(TEST_SHANDS_IN_LOAD), "mmm") && !shands.stand && !pilot_controls_owned);
    pstk_slot_mask = 3;
    test_shands_loaded(TEST_SHANDS_NONE);
    stats.issued = 1;
    shands_frame(0);
    assert(!pilot_controls_owned && !*TEST_SHANDS_COUNT && TEST_SHANDS_FLIGHT);
    /* the probe's look in step 1, before a controller is made, a late joiner's, with another player's hands: nothing */
    test_shands_loaded(TEST_SHANDS_IN_LOAD);
    stats.issued = 1;
    assert(!shands_stand());
    stats.issued = 0;
    shands.made = 0;
    assert(!shands_stand());
    shands.made = 1;
    const __typeof__(join_rx.based) based = join_rx.based;
    const __typeof__(join_rx.loaded) loaded = join_rx.loaded;
    const __typeof__(join_rx.admitted) admitted = join_rx.admitted;
    const __typeof__(join_rx.t.gate.tick) tick = join_rx.t.gate.tick;
    join_rx.t.gate.tick = 9000;
    for (int then = 0; then <= 1; then++) { /* in its load, and admitted */
        join_rx.loaded = 1;
        join_rx.based = join_rx.admitted = then;
        assert(!shands_stand());
    }
    join_rx.based = based;
    join_rx.loaded = loaded;
    join_rx.admitted = admitted;
    join_rx.t.gate.tick = tick;
    assert(!shands.stand);
    pstk_scope_slot = 2;
    assert(!shands_stand() && shands.stand == 1 && shands.shut == 1 && !shands.on && !TEST_SHANDS_FLIGHT);
    pstk_scope_slot = 0;
    pnat_armed = armed;
    pnat_mode = mode;
    pstk_slot_mask = mask;
    pilot_suppress = suppress;
    pilot_controls_owned = owned;
    pnat_base = base;
    memset(X4P(CTLS_INPUT), 0, 8);
    shands.refresh_test = NULL;
    shands.off_test = NULL;
    shands.on_test = NULL;
    shands.controller_test = NULL;
}
static void test_start_hands(void) {
    enum {
        SPAN = 0x6d00000 /* X4's pointers behind the pages below stay unreadable */
    };
    unsigned char *const prior = image, *const base = VirtualAlloc(NULL, SPAN, MEM_RESERVE, PAGE_READWRITE);
    const uint32_t active = stats.active, slot = stats.slot;
    const uint64_t issued = stats.issued, start = pilot_start;
    const int armed = pilot_armed;
    assert(base && VirtualAlloc(base + 0x2f4b000, 0x1000, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(base + 0x31c1000, 0x1000, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(base + 0x38f0000, 0x6000, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(base + (CTLS_INPUT & ~0xfffu), 0x1000, MEM_COMMIT, PAGE_READWRITE));
    image = base;
    const double none = -1.0;
    memcpy(X4P(SHANDS_HOLD), &none, 8); /* as X4's file has it: no constructor writes it */
    memset(&shands, 0, sizeof(shands));
    shands.original_test = test_shands_make;
    stats.active = 1;
    stats.slot = 2;
    pilot_armed = 1;
    pilot_start = 40;
    test_shands_lists();
    test_shands_start();
    test_shands_observe();
    test_shands_not();
    test_shands_parked();
    memset(&shands, 0, sizeof(shands));
    image = prior;
    stats.active = active;
    stats.slot = slot;
    stats.issued = issued;
    pilot_armed = armed;
    pilot_start = start;
    VirtualFree(base, 0, MEM_RELEASE);
    printf("start hands: two PCs, one with a stick, begin with the save's throttle and nothing held, the same bytes; "
           "observe keeps the stick's; a late joiner, play, another player's scope untouched; a menu open behind the "
           "load changes nothing at step 1 PASS\n");
}

/* The real image: each pin's change refused; X4's own defaults (0xd85100) are ours; the entry leads to the stub and back. */
static void test_start_hands_native_image(const char *path) {
    unsigned char *const prior = image;
    image = test_pmath_map(path);
    assert(cmade_pins());
    const unsigned at[] = {CMADE_ENTRY + 4u, CMADE_ENTRY + 0x1fu, CMADE_READ + 4u, CMADE_STORE + 1u,
                           CMADE_STORE + 5u};
    for (unsigned i = 0; i < sizeof(at) / sizeof(*at); i++) {
        X4P(at[i])[0] ^= 1;
        assert(!cmade_pins());
        X4P(at[i])[0] ^= 1;
    }
    unsigned char x4s[0x278] = {0}, ours[SHANDS_COVERED];
    ((void *(*)(void *))(void *)X4P(0xd85100u))(x4s);
    shands_defaults(ours);
    for (unsigned i = 0; i < SHANDS_PARTS; i++) {
        assert(!memcmp(x4s + shands_parts[i].at, ours + shands_parts[i].at, shands_parts[i].size));
    }
    assert(!memcmp(x4s + SHANDS_SMOOTHED, ours + SHANDS_SMOOTHED, 8));
    assert(shands_arm() && shands.installed && X4P(CMADE_ENTRY)[0] == 0xe9 &&
           !memcmp(shands.page + CTLS_TRAMPOLINE, cmade_pin, CMADE_HEAD));
    assert(shands_restore() && cmade_pins());
    VirtualFree(shands.page, 0, MEM_RELEASE);
    shands.page = NULL;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image start hands verified (entry, the save's word, its store, X4's defaults; restored)\n");
}
