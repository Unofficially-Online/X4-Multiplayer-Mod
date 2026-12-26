static void test_lstr_pin_refusals(void) {
    assert(lstr_pins());
    assert((LSTR_ENTRY & ~15u) == ((LSTR_ENTRY + 4u) & ~15u)); /* one aligned 16-byte block: one exchange */
    {
        const unsigned at[] = {LSTR_ENTRY + 2u, LSTR_ENTRY + 0x1du, lstr_callers[0], lstr_callers[1] + 2u,
                               lstr_callers[2] + 4u};
        for (unsigned i = 0; i < sizeof(at) / sizeof(*at); i++) {
            X4P(at[i])[0] ^= 1;
            assert(!lstr_pins());
            X4P(at[i])[0] ^= 1;
        }
    }
    /* the case 0xf constructor: DogfightBehaviour2's vtable stored, the TLS word +0x318 stepped,
     * the side to +0x80 */
    {
        const unsigned char draw[] = {0xb9, 0x18, 0x03, 0x00, 0x00, 0x65, 0x48,
                                      0x8b, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00};
        int found = 0;
        for (unsigned o = 0; o < 0x1964u - sizeof(draw) && !found; o++) {
            found = !memcmp(X4P(LSTR_ENTRY + o), draw, sizeof(draw));
        }
        assert(found);
    }
}
static void test_lstr_mapped_factory(void) {
    assert(!memcmp(lstr_page + LSTR_TRAMPOLINE, lstr_pin, LSTR_HEAD));
    {
        void *back = NULL;
        memcpy(&back, lstr_page + LSTR_TRAMPOLINE + LSTR_HEAD + 2, 8);
        assert(back == (void *)(X4P(LSTR_ENTRY) + LSTR_HEAD));
    }
    { /* X4's call of the factory (vfunc9's) lands in the hook: keyed while loading, the thread's word back */
        static unsigned char model[0x3a0], agent[0xf00], ship[0x20];
        void *p = agent;
        memcpy(model + 0x10, &p, 8);
        p = ship;
        memcpy(agent + 0xef0, &p, 8);
        *(uint64_t *)(ship + 8) = 0x9001;
        stats.active = 1;
        boot_mode = 1;
        boot_phase = 2;
        lstr_original_test = test_lstr_factory;
        lstr_word_test = &test_lstr_word;
        test_lstr_vtable = X4P(LSTR_DOGFIGHT2);
        test_lstr_word = 0x1111;
        assert(((lstr_fn)(void *)X4P(LSTR_ENTRY))(model, 0xf, NULL, NULL) == test_lstr_behaviour);
        assert(test_lstr_seen == lockstep_seed(LSTR_DOMAIN, 0, 0x20003, 0xf, 0, 0) &&
               test_lstr_word == 0x1111 && lstr_counts.keyed == 1 && lstr_counts.nrows == 1);
        assert(lstr_counts.rows[0].vtable == LSTR_DOGFIGHT2 && lstr_counts.rows[0].side == test_lstr_side() &&
               lstr_counts.rows[0].fields && lstr_counts.rows[0].raw_n == 86);
        {
            char text[512];
            assert(lstr_row_text(0, text, sizeof(text)) > 0 && strstr(text, " side=") &&
                   strlen(strstr(text, "raw=")) == 4 + 2 * 86);
        }
        lstr_original_test = NULL;
        lstr_word_test = NULL;
        test_lstr_vtable = NULL;
    }
}
static void test_lstr_creation_time(void) {
    /* Replace stale pass times, including the Chase offset, only when the constructor value matches. */
    {
        static unsigned char manager[0x208];
        const double stale = 4711.5, save = 5198.2295;
        void *m = manager;
        memcpy(manager + 0x200, &stale, 8);
        memcpy(X4P(PATH_DET_MANAGER), &m, 8);
        memcpy(X4P(LSTR_GAME_TIME), &save, 8);
        static unsigned char model[0x3a0], agent[0xf00], ship[0x20];
        void *p = agent;
        memcpy(model + 0x10, &p, 8);
        p = ship;
        memcpy(agent + 0xef0, &p, 8);
        *(uint64_t *)(ship + 8) = 0x9001;
        lstr_original_test = test_lstr_factory;
        lstr_word_test = &test_lstr_word;
        test_lstr_vtable = X4P(LSTR_DOGFIGHT2);
        test_lstr_reset();
        assert(((lstr_fn)(void *)X4P(LSTR_ENTRY))(model, 0xf, NULL, NULL) == test_lstr_behaviour);
        double t;
        memcpy(&t, test_lstr_behaviour + 0x88, 8);
        assert(t == save && lstr_counts.timed == 1 && !lstr_counts.untimed && lstr_counts.nrows == 1);
        static unsigned char chase[0xa0];
        void *cv = X4P(0x2c4e840u);
        memcpy(chase, &cv, 8);
        uint64_t sb, gb;
        memcpy(&sb, &stale, 8);
        memcpy(&gb, &save, 8);
        double c = stale + 45.0;
        memcpy(chase + 0x90, &c, 8);
        assert(lstr_retime(chase, sb, gb));
        memcpy(&t, chase + 0x90, 8);
        assert(t == save + 45.0 && lstr_counts.timed == 2);
        c = 1.0;
        memcpy(chase + 0x90, &c, 8);
        assert(!lstr_retime(chase, sb, gb));
        memcpy(&t, chase + 0x90, 8);
        assert(t == 1.0 && lstr_counts.untimed == 1);
        const double zero = 0;
        memcpy(X4P(LSTR_GAME_TIME), &zero, 8);
        memset(X4P(PATH_DET_MANAGER), 0, 8);
        lstr_original_test = NULL;
        lstr_word_test = NULL;
        test_lstr_vtable = NULL;
        test_lstr_reset();
    }
}
/* CrazyIvan's two later times: made here of two PCs' own pass times (0 and 34.28 s, a real load's
 * numbers), the same on both after it; anything else in them stays. */
static void test_lstr_crazy_times(void) {
    const uint64_t start = 0x398ba1506f8e2943ULL, game = 0x40b2ae010624dd2fULL;
    const uint64_t pm[2] = {0, 0x404123fbb517a45aULL};
    const uint64_t made[2][2] = {{0x40095e4ee0000000ULL, 0x402417f5d4000000ULL},
                                 {0x4042b9e0a317a45aULL, 0x404629f92a17a45aULL}};
    static unsigned char ivan[2][0x50] __attribute__((aligned(16)));
    void *vtable = X4P(LSTR_CRAZY_IVAN);
    double save, times[2];
    memcpy(&save, &game, 8);
    test_lstr_reset();
    for (unsigned pc = 0; pc < 2; pc++) {
        memcpy(ivan[pc], &vtable, 8);
        memcpy(ivan[pc] + LSTR_CRAZY_TIMES, made[pc], 16);
        assert(lstr_retime_crazy(ivan[pc], pm[pc], game, start));
    }
    memcpy(times, ivan[0] + LSTR_CRAZY_TIMES, 16);
    assert(!memcmp(ivan[0], ivan[1], sizeof(ivan[0])) && times[0] > save + 3.0 && times[0] < save + 6.0 &&
           times[1] > times[0] + 5.0 && times[1] < times[0] + 8.0);
    assert(lstr_counts.timed == 2 && !lstr_counts.untimed);
    assert(!lstr_retime_crazy(ivan[0], pm[0], game, start) && lstr_counts.untimed == 1);
    assert(!memcmp(times, ivan[0] + LSTR_CRAZY_TIMES, 16));
    vtable = X4P(LSTR_DOGFIGHT2);
    memcpy(ivan[0], &vtable, 8);
    assert(!lstr_retime_crazy(ivan[0], pm[0], game, start) && lstr_counts.untimed == 1);
    test_lstr_reset();
}
static void test_lstr_clock_sites(void) {
    {
        const unsigned at[] = {0xec5b74u + 3u, 0xec6572u + 4u, 0xed23efu + 3u, 0xec6d68u + 3u};
        for (unsigned i = 0; i < sizeof(at) / sizeof(*at); i++) {
            X4P(at[i])[0] ^= 1;
            assert(!lstr_clock_pinned());
            X4P(at[i])[0] ^= 1;
        }
        assert(lstr_clock_pinned());
    }
}
/* The real image (9.00 and the hotfix): the pins (each one's change refused), the entry patched by
 * the arming's own code on the mapped image, a call of the entry through the stub (keyed) and the
 * trampoline's bytes; the class map; restored. */
static void test_load_steer_native_image(const char *path) {
    unsigned char *const prior = image;
    image = test_pmath_map(path);
    test_lstr_pin_refusals();
    const uint32_t active_was = stats.active;
    const int boot_was = boot_mode, phase_was = boot_phase;
    world_identity_entry *prior_ids = world_identities;
    const LONG64 prior_count = world_identity_count;
    const LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(world_identity_entry) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x9001, 0x20003));
    lstr_installed = 0;
    lstr_page = NULL;
    assert(lstr_arm(LSTR_ON) == 1 && lstr_installed && lstr_intact() && X4P(LSTR_ENTRY)[0] == 0xe9 &&
           lstr_mode == LSTR_ON && lstr_arm(LSTR_ON) == 1);
    test_lstr_mapped_factory();
    test_lstr_creation_time();
    test_lstr_crazy_times();
    test_lstr_clock_sites();
    X4P(LSTR_ENTRY + 1)[0] ^= 1;
    assert(!lstr_intact() && !lstr_check());
    X4P(LSTR_ENTRY + 1)[0] ^= 1;
    assert(lstr_intact() && lstr_check());
    lstr_restore();
    assert(!lstr_installed && !memcmp(X4P(LSTR_ENTRY), lstr_pin, LSTR_PIN) && lstr_pins() &&
           lstr_mode == LSTR_OFF);
    test_lstr_reset();
    lstr_why = "off";
    assert(VirtualFree(lstr_page, 0, MEM_RELEASE));
    lstr_page = NULL;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior_ids;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    stats.active = active_was;
    boot_mode = boot_was;
    boot_phase = phase_was;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image load steer verified (entry, its three callers, the constructors' "
           "TLS draw; armed on the image, "
           "X4's call keyed through the stub, the trampoline, DogfightBehaviour2's class; restored)\n");
}
