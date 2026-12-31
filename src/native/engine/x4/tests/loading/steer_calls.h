/* determinism/random/load_steer.h: a behaviour the load builds draws from a word keyed by the
 * ship's saved ID and the type, whatever the loading thread's word; the word comes back; observe
 * keeps X4's; outside the load X4's; unmapped by order; failures; rows and the order-free set; the
 * pinned build: entry, callers, the patch armed on the mapped image and run through. */
static uint64_t test_lstr_word, test_lstr_seen;
static unsigned test_lstr_calls;
static unsigned char test_lstr_behaviour[0x90] __attribute__((aligned(16)));
static void *test_lstr_vtable; /* the behaviour's vtable pointer (NULL: none known) */
/* What a drawing constructor does (DogfightBehaviour2, case 0xf): one PCG step of the thread's
 * word, side +-1 at +0x80. */
static void *test_lstr_factory(void *model, int type, void *r8, void *r9) {
    (void)model;
    (void)r8;
    (void)r9;
    ++test_lstr_calls;
    uint64_t *w = lstr_word();
    test_lstr_seen = *w;
    if (type == 0x1b) {
        return test_lstr_behaviour; /* a constructor that draws nothing */
    }
    uint64_t x = *w * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    const uint64_t hi = x >> 30;
    *w = hi | (x << 34);
    const int32_t side = (int32_t)((~(uint32_t)hi & 1u) * 2u) - 1;
    memcpy(test_lstr_behaviour, &test_lstr_vtable, 8);
    memcpy(test_lstr_behaviour + LSTR_SIDE, &side, 4);
    uint64_t pm = 0, tls_time = 0, game = 0;
    lstr_clocks(&pm, &tls_time, &game);
    memcpy(test_lstr_behaviour + 0x88, &pm, 8); /* its creation time */
    return test_lstr_behaviour;
}
static void *test_lstr_throw(void *model, int type, void *r8, void *r9) {
    (void)model;
    (void)type;
    (void)r8;
    (void)r9;
    *lstr_word() ^= 0x55;
    RaiseException(0xe04c5354, 0, 0, NULL);
    return NULL;
}
static int32_t test_lstr_side(void) {
    int32_t s;
    memcpy(&s, test_lstr_behaviour + LSTR_SIDE, 4);
    return s;
}
static void test_lstr_reset(void) {
    lstr_counts.calls = lstr_counts.keyed = lstr_counts.unmapped = lstr_counts.drew = lstr_counts.passed =
            lstr_counts.failures = lstr_counts.dropped = lstr_counts.timed = lstr_counts.untimed = 0;
    lstr_counts.set = 0;
    lstr_counts.nrows = 0;
    lstr_why = "-";
}
static void test_lstr_draws(unsigned char *model, unsigned char *other_model) {
    const uint64_t key = lockstep_seed(LSTR_DOMAIN, 0, 0x20003, 0xf, 0, 0);
    /* Two PCs whose loading words differ: the same draw from the same key, each word back. */
    int32_t sides[2] = {0, 0};
    uint64_t sets[2] = {0, 0};
    for (unsigned pc = 0; pc < 2; pc++) {
        test_lstr_reset();
        test_lstr_word = pc ? 0x2222 : 0x1111;
        assert(lstr_dispatch(model, 0xf, NULL, NULL) == test_lstr_behaviour);
        assert(test_lstr_seen == key && test_lstr_word == (pc ? 0x2222u : 0x1111u) &&
               lstr_counts.keyed == 1 && lstr_counts.drew == 1 && lstr_counts.nrows == 1);
        sides[pc] = test_lstr_side();
        sets[pc] = lstr_counts.set;
    }
    assert(sides[0] == sides[1] && (sides[0] == 1 || sides[0] == -1) && sets[0] == sets[1] && sets[0]);
    { /* which side: what X4's constructor makes of the key's first step */
        const uint64_t x = key * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        assert(sides[0] == (int32_t)((~(uint32_t)(x >> 30) & 1u) * 2u) - 1);
        char text[512];
        assert(lstr_row_text(0, text, sizeof(text)) > 0 &&
               strstr(text, "key=0000000000020003 type=15 ordinal=0 class=0 ") && strstr(text, " pm=") &&
               strstr(text, " tls=0000000000000000 gt=") && strstr(text, " raw=-"));
        assert(!lstr_row_text(1, text, sizeof(text)));
    }
    /* Another ship, another type: other keys. A constructor that draws nothing: keyed, no row. */
    lstr_dispatch(other_model, 0xf, NULL, NULL);
    assert(test_lstr_seen == lockstep_seed(LSTR_DOMAIN, 0, 0x20002, 0xf, 0, 0));
    lstr_dispatch(model, 0x10, NULL, NULL);
    assert(test_lstr_seen == lockstep_seed(LSTR_DOMAIN, 0, 0x20003, 0x10, 0, 0));
    {
        const LONG64 drew = lstr_counts.drew;
        const unsigned rows = lstr_counts.nrows;
        lstr_dispatch(model, 0x1b, NULL, NULL);
        assert(test_lstr_seen == lockstep_seed(LSTR_DOMAIN, 0, 0x20003, 0x1b, 0, 0) &&
               lstr_counts.drew == drew && lstr_counts.nrows == rows);
    }
}
static void test_lstr_passthrough(unsigned char *model) {
    void *p;
    /* No saved ship (an unknown runtime ID, no Agent): keyed by the n-th such call, so two PCs
     * reading the save in one order agree. */
    static unsigned char bare[0x3a0], stray_agent[0xf00], stray_ship[0x20];
    p = stray_agent;
    memcpy(bare + 0x10, &p, 8);
    p = stray_ship;
    memcpy(stray_agent + 0xef0, &p, 8);
    *(uint64_t *)(stray_ship + 8) = 0x9999;
    test_lstr_reset();
    lstr_dispatch(bare, 0xf, NULL, NULL);
    const uint64_t u1 = test_lstr_seen;
    static unsigned char nothing[0x3a0];
    lstr_dispatch(nothing, 0xf, NULL, NULL);
    const uint64_t u2 = test_lstr_seen;
    assert(lstr_counts.unmapped == 2 && u1 == lockstep_seed(LSTR_DOMAIN, 0, LSTR_UNMAPPED, 0xf, 1, 0) &&
           u2 == lockstep_seed(LSTR_DOMAIN, 0, LSTR_UNMAPPED, 0xf, 2, 0));
    /* observe: X4's word and draws, rowed: the two PCs' sides follow their own words. */
    lstr_mode = LSTR_OBSERVE;
    test_lstr_reset();
    test_lstr_word = 0x1111;
    lstr_dispatch(model, 0xf, NULL, NULL);
    assert(test_lstr_seen == 0x1111 && test_lstr_word != 0x1111 && !lstr_counts.keyed &&
           lstr_counts.drew == 1 && lstr_counts.nrows == 1 && lstr_counts.rows[0].word == 0x1111);
    /* Outside the load (tick 1 admitted: boot phase 3), no session, or off: X4's word, untouched. */
    lstr_mode = LSTR_ON;
    test_lstr_reset();
    boot_phase = 3;
    test_lstr_word = 0x4444;
    lstr_dispatch(model, 0xf, NULL, NULL);
    assert(test_lstr_seen == 0x4444 && !lstr_counts.calls && lstr_counts.passed == 1);
    assert(test_lstr_word != 0x4444);
    /* Where sectors have owners: THE FAULT, docks406-0582, step 4,982: one PC made one more, and the step's word was one throw on. */
    lstr_own_test = 0x5a5a00000000ULL;
    test_lstr_word = 0x4444;
    lstr_dispatch(bare, 0xf, NULL, NULL);
    assert(test_lstr_seen == (0x5a5a00000000ULL ^ 0x9999u ^ 0xfu) && test_lstr_word == 0x4444);
    lstr_dispatch(nothing, 0x10, NULL, NULL);
    assert(test_lstr_seen == (0x5a5a00000000ULL ^ 0x10u) && test_lstr_word == 0x4444);
    lstr_own_test = 0;
    boot_phase = 2;
    stats.active = 0;
    test_lstr_word = 0x4444;
    lstr_dispatch(model, 0xf, NULL, NULL);
    assert(test_lstr_seen == 0x4444 && !lstr_counts.calls);
    stats.active = 1;
    boot_mode = 0;
    test_lstr_word = 0x4444;
    lstr_dispatch(model, 0xf, NULL, NULL);
    assert(test_lstr_seen == 0x4444 && !lstr_counts.calls);
    boot_mode = 1;
    lstr_mode = LSTR_OFF;
    test_lstr_word = 0x4444;
    lstr_dispatch(model, 0xf, NULL, NULL);
    assert(test_lstr_seen == 0x4444 && !lstr_counts.calls);
}
static void test_lstr_exits(unsigned char *model) {
    /* Fail closed: an exception through the scope (the word comes back, the gate stops). */
    lstr_mode = LSTR_ON;
    test_lstr_reset();
    lstr_original_test = test_lstr_throw;
    test_lstr_word = 0x3333;
    int caught = 0;
    __try {
        lstr_dispatch(model, 0xf, NULL, NULL);
    } __except (GetExceptionCode() == 0xe04c5354 ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH) {
        caught = 1;
    }
    assert(caught && test_lstr_word == 0x3333 && lstr_counts.failures == 1 && !strcmp(lstr_why, "unwound") &&
           !lstr_check());
    lstr_original_test = test_lstr_factory;
    test_lstr_reset();
    /* Rows past LSTR_ROWS are counted, the set keeps every one. */
    for (unsigned i = 0; i < LSTR_ROWS + 3; i++) {
        lstr_dispatch(model, 0xf, NULL, NULL);
    }
    assert(lstr_counts.nrows == LSTR_ROWS && lstr_counts.dropped == 3 &&
           lstr_counts.drew == (LONG64)(LSTR_ROWS + 3));
    {
        char out[384];
        assert(lstr_status(out, sizeof(out)) > 0 && strstr(out, "mode=on installed=0 intact=1 ") &&
               strstr(out, " dropped=3 ") && strstr(out, " failures=0"));
    }
}
static void test_load_steer(void) {
    const uint64_t saved_issued = stats.issued;
    const uint32_t saved_active = stats.active;
    const int saved_boot = boot_mode, saved_phase = boot_phase;
    world_identity_entry *prior = world_identities;
    const LONG64 prior_count = world_identity_count;
    const LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(world_identity_entry) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    stats.active = 1;
    stats.issued = 0;
    boot_mode = 1;
    boot_phase = 2;
    lstr_original_test = test_lstr_factory;
    lstr_word_test = &test_lstr_word;
    lstr_mode = LSTR_ON;
    test_lstr_reset();
    test_lstr_vtable = NULL;
    /* Bind each synthetic model to its agent and ship. */
    static unsigned char model[0x3a0], agent[0xf00], ship[0x20], other_model[0x3a0], other_agent[0xf00],
            other_ship[0x20];
    void *p = agent;
    memcpy(model + 0x10, &p, 8);
    p = ship;
    memcpy(agent + 0xef0, &p, 8);
    *(uint64_t *)(ship + 8) = 0x9001;
    p = other_agent;
    memcpy(other_model + 0x10, &p, 8);
    p = other_ship;
    memcpy(other_agent + 0xef0, &p, 8);
    *(uint64_t *)(other_ship + 8) = 0x9002;
    assert(world_identity_record(0x9001, 0x20003) && world_identity_record(0x9002, 0x20002));
    test_lstr_draws(model, other_model);
    test_lstr_passthrough(model);
    test_lstr_exits(model);
    /* Arming refusals on the zero image. */
    lstr_installed = 0;
    assert(!lstr_arm(LSTR_ON) && !strcmp(lstr_why, "pins") && !lstr_installed && lstr_mode == LSTR_OFF);
    assert(lstr_arm(LSTR_OFF) && lstr_mode == LSTR_OFF);
    lstr_original_test = NULL;
    lstr_word_test = NULL;
    test_lstr_reset();
    lstr_why = "off";
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    stats.issued = saved_issued;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("load steer: a loaded dogfighter's side from the saved ID and type on two PCs' words, "
           "the word back, other ships and "
           "types, unmapped by order, observe, outside the load X4's, unwound, rows and set PASS\n");
}
