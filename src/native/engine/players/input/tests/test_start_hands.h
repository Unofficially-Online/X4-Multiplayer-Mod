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
static void test_start_hands(void) {
    enum {
        SPAN = 0x3900000
    };
    unsigned char *const prior = image, *const base = VirtualAlloc(NULL, SPAN, MEM_RESERVE, PAGE_READWRITE);
    const uint32_t active = stats.active, slot = stats.slot;
    const uint64_t issued = stats.issued, start = pilot_start;
    const int armed = pilot_armed;
    assert(base && VirtualAlloc(base + 0x2f4b000, 0x1000, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(base + 0x31c1000, 0x1000, MEM_COMMIT, PAGE_READWRITE) &&
           VirtualAlloc(base + 0x38f0000, 0x1000, MEM_COMMIT, PAGE_READWRITE));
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
    memset(&shands, 0, sizeof(shands));
    image = prior;
    stats.active = active;
    stats.slot = slot;
    stats.issued = issued;
    pilot_armed = armed;
    pilot_start = start;
    VirtualFree(base, 0, MEM_RELEASE);
    printf("start hands: two PCs, one with a stick, begin with the save's throttle and nothing held, the same bytes; "
           "observe keeps the stick's; a late joiner, play, another player's scope untouched PASS\n");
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
