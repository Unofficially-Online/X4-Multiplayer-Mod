/* Tests of presentation/render/character_play.h: the wharf patrol's class race on a mock of the manager's play
 * slot that draws from the thread word only when its character is resident. 'observe' shows two clients parting
 * on residency alone; 'sync' loads first and plays keyed, so both end with the same word and the same draws.
 * Also: pair ordinals, pass-through, the fail-closed cases, rejected keys, the entry swap, rows and status, and on
 * the native image the pins, the entry, the manager's initializer, the call arguments and the draw sites.
 * History: docs/native/history/character_play.md */
#define TEST_CP_CHARACTER 0x0000000500000123ULL
#define TEST_CP_MOTION 0x0000000600000456ULL
static __attribute__((aligned(16))) unsigned char test_cp_entries[2][SORDER_ENTRY_SIZE], test_cp_self[16];
static unsigned char *test_cp_manager;
static uint64_t test_cp_limits[16];
static CRITICAL_SECTION test_cp_lock;
static HANDLE test_cp_done, test_cp_thread;
static unsigned test_cp_queue_calls, test_cp_delay, test_cp_fill = 1, test_cp_calls, test_cp_throw;
static uint64_t test_cp_queued, *test_cp_word; /* the word the mock draws from (TLS+0x318 natively) */
static const cplay_args test_cp_args = {{0x44, 0x101, 0x7f00, 0x1, 0xff01, 0xab, 0xdeadbeef3f800000ULL,
                                         0x4059000000000000ULL, 0xc000000000000000ULL}};
static DWORD WINAPI test_cp_loader(LPVOID unused) {
    (void)unused;
    Sleep(test_cp_delay);
    if (test_cp_fill) {
        void *asset = (void *)(uintptr_t)0x5a5a0;
        memcpy(test_cp_entries[test_cp_queued == TEST_CP_MOTION ? 1 : 0], &asset, 8);
    }
    ReleaseSemaphore(test_cp_done, 1, NULL);
    return 0;
}
static uint8_t test_cp_queue(void *manager, const uint64_t *key, uint32_t flags) {
    assert(manager == test_cp_manager && flags == SORDER_SYNC_FLAGS);
    assert((DWORD)(uintptr_t)test_cp_lock.OwningThread ==
           GetCurrentThreadId()); /* queued under the engine's lock */
    ++test_cp_queue_calls;
    test_cp_queued = *key;
    if (test_cp_delay == UINT32_MAX) {
        return 1; /* never finishes */
    }
    test_cp_thread = CreateThread(NULL, 0, test_cp_loader, NULL, 0, NULL);
    assert(test_cp_thread);
    return 1;
}
static void test_cp_join(void) {
    if (test_cp_thread) {
        WaitForSingleObject(test_cp_thread, 1000);
        CloseHandle(test_cp_thread);
        test_cp_thread = NULL;
    }
}
/* Slot 17 as X4 runs it: slot 15 gets the character instance (NULL while the loader has not finished it: no play, no
 * draw); the play draws its start offset from the thread word (a missing motion is queued with a draw of its own). */
static uint64_t test_cp_original(void *self, uint64_t character, uint64_t motion, uint64_t a4, uint64_t a5,
                                 uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10,
                                 uint64_t a11, uint64_t a12) {
    const uint64_t got[9] = {a4, a5, a6, a7, a8, a9, a10, a11, a12};
    assert(self == test_cp_self && !memcmp(got, test_cp_args.a, sizeof(got)));
    (void)character;
    (void)motion;
    ++test_cp_calls;
    void *instance = NULL;
    memcpy(&instance, test_cp_entries[0], 8);
    if (!instance) {
        return 0;
    }
    *test_cp_word = render_rng_step(*test_cp_word);
    if (test_cp_throw) {
        RaiseException(0xe0435031, 0, 0, NULL);
    }
    return 1;
}
static uint64_t test_cp_call(const sorder_loader *loader, uint64_t *word, uint64_t character, uint64_t motion,
                             unsigned timeout_ms) {
    test_cp_word = word;
    uint64_t result = cplay_execute(test_cp_original, loader, word, test_cp_self, character, motion,
                                    &test_cp_args, timeout_ms);
    test_cp_join();
    return result;
}
static int test_cp_call_throwing(const sorder_loader *loader, uint64_t *word) {
    int caught = 0;
    test_cp_word = word;
    __try {
        cplay_execute(test_cp_original, loader, word, test_cp_self, TEST_CP_CHARACTER, TEST_CP_MOTION,
                      &test_cp_args, 1000);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        caught = 1;
    }
    return caught;
}
static uint64_t *test_cp_keep_asked;
static unsigned *test_cp_keep_n;
static uint64_t test_cp_keep_get(void *manager, uint64_t key, uint32_t flag, uint32_t arg) {
    assert(manager == test_cp_manager && !flag && arg == 1);
    if (*test_cp_keep_n < 8) {
        test_cp_keep_asked[(*test_cp_keep_n)++] = key;
    }
    return 0;
}
/* U::NPC slot 619 as the near rule's wrapper calls it: the body build asks slot 15 for the character. */
static void *test_cp_act_self;
static uint64_t test_cp_act_calls;
static uint64_t test_cp_activate_original(void *self, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5,
                                          uint64_t a6, uint64_t a7, uint64_t a8) {
    assert(self == test_cp_act_self && a2 == 2 && a3 == 3 && a4 == 4 && a5 == 5 && a6 == 6 && a7 == 7 &&
           a8 == 8 && cplay_activating == self);
    ++test_cp_act_calls;
    void *out = (void *)(uintptr_t)1;
    assert(cplay_lookup(test_cp_self, &out, TEST_CP_CHARACTER, 0, 0, 1) == (void *)&out &&
           !out); /* far: none, X4 not asked */
    return 0x77;
}
/* Slot 15 as X4 answers it: the character's instance when resident, else none (the file queued on its loader). */
static unsigned test_cp_lookups;
static int test_cp_late; /* the loader thread finishes the queued file right behind the answer */
static void *test_cp_lookup_original(void *self, void **out, uint64_t key, uint64_t a4, uint64_t a5,
                                     uint64_t a6) {
    assert(self == test_cp_self && key == TEST_CP_CHARACTER && !a4 && !a5 && a6 == 1);
    ++test_cp_lookups;
    void *instance = NULL;
    memcpy(&instance, test_cp_entries[0], 8);
    *out = instance;
    if (test_cp_late && !instance) {
        void *done = (void *)(uintptr_t)0x1000;
        memcpy(test_cp_entries[0], &done, 8);
    }
    return (void *)out;
}
static unsigned test_cp_scope_render(void) {
    return VIEW_UI_RENDER;
}
static unsigned test_cp_scope_none(void) {
    return VIEW_UI_NONE;
}
static unsigned test_cp_no_stack(uint32_t *frames, unsigned capacity) {
    (void)frames;
    (void)capacity;
    return 0;
}
static void test_cp_resident(int character, int motion) {
    void *a = character ? (void *)(uintptr_t)0x1000 : NULL, *b = motion ? (void *)(uintptr_t)0x2000 : NULL;
    memcpy(test_cp_entries[0], &a, 8);
    memcpy(test_cp_entries[1], &b, 8);
}
static void test_cp_reset(int mode) {
    cplay_installed = 1;
    cplay_mode = mode;
    cplay_failures = cplay_rows = cplay_foreign = 0;
    cplay_stage = "armed";
    cplay_calls = cplay_frame_calls = cplay_native = cplay_resident = cplay_absent = cplay_invalid =
            cplay_loads = cplay_unloaded = 0;
    cplay_load_us = cplay_load_max_us = cplay_keyed = cplay_declined = cplay_draws = cplay_uncounted =
            cplay_overflow = 0;
    cplay_tick = UINT64_MAX;
    cplay_pair_count = 0;
    cplay_caller_count = 0;
    test_cp_calls = test_cp_queue_calls = 0;
}
static void test_character_play(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    stats.issued = 22;
    InitializeCriticalSection(&test_cp_lock);
    test_cp_done = CreateSemaphoreW(NULL, 0, 1, NULL);
    assert(test_cp_done);
    test_cp_manager =
            VirtualAlloc(NULL, (SORDER_ENTRY_TABLE + 16u) * 24u, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(test_cp_manager);
    memset(test_cp_limits, 0, sizeof(test_cp_limits));
    test_cp_limits[5] = test_cp_limits[6] = 0x100000;
    uintptr_t table5 = (uintptr_t)test_cp_entries[0] - 0x123u * SORDER_ENTRY_SIZE,
              table6 = (uintptr_t)test_cp_entries[1] - 0x456u * SORDER_ENTRY_SIZE;
    memcpy(test_cp_manager + (SORDER_ENTRY_TABLE + 5u) * 24u, &table5, 8);
    memcpy(test_cp_manager + (SORDER_ENTRY_TABLE + 6u) * 24u, &table6, 8);
    const sorder_loader loader = {test_cp_queue,
                                  test_cp_manager,
                                  &test_cp_lock,
                                  test_cp_done,
                                  (const unsigned char *)test_cp_limits,
                                  NULL};
    const uint64_t frame = 0x2e818130e22bee84ULL; /* frame 22's word before the play (any value) */
    char text[1024];

    /* 'observe': the race as the census saw it. Client A finds the character resident and draws; client C's loader is
     * not done: slot 17 returns 0, no draw. The two frame words part by one draw (classes A and B, or B and C). */
    test_cp_reset(CPLAY_OBSERVE);
    uint64_t word_a = frame, word_c = frame;
    test_cp_resident(1, 1);
    assert(test_cp_call(&loader, &word_a, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    test_cp_resident(0, 1);
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 0);
    assert(word_a == render_rng_step(frame) && word_c == frame && word_a != word_c);
    assert(!test_cp_queue_calls && cplay_calls == 2 && cplay_resident == 3 && cplay_absent == 1 &&
           !cplay_keyed && cplay_declined == 1 && cplay_draws == 1);
    assert(cplay_row_text(0, text, sizeof(text)) &&
           strstr(text,
                  "tick=22 mode=observe ordinal=0 pair=0 character=0000000500000123 "
                  "motion=0000000600000456 before=rr loaded=-- load_us=0 result=1 caller=2e818130e22bee84 seed=0000000000000000 ") &&
           strstr(text, " draws=1"));
    assert(cplay_row_text(1, text, sizeof(text)) && strstr(text, " ordinal=1 pair=1 ") &&
           strstr(text, " before=ar ") && strstr(text, " result=0 ") && strstr(text, " draws=0"));

    /* 'sync': C's character is loaded first, both plays run keyed; the frame words stay equal and the plays draw alike. */
    test_cp_reset(CPLAY_SYNC);
    stats.issued = 22;
    word_a = word_c = frame;
    test_cp_resident(1, 1);
    assert(test_cp_call(&loader, &word_a, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    char row_a[400];
    assert(cplay_row_text(0, row_a, sizeof(row_a)));
    cplay_tick = UINT64_MAX; /* C is another process: its own first call of the tick */
    test_cp_resident(0, 1);
    test_cp_delay = 5;
    test_cp_fill = 1;
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    assert(word_a == frame && word_c == frame && test_cp_queue_calls == 1 &&
           test_cp_queued == TEST_CP_CHARACTER && cplay_loads == 1 && test_cp_calls == 2);
    const uint64_t seed =
            lockstep_seed(CPLAY_DOMAIN, 22, frame, 0, 0,
                          0); /* the caller's word and its ordinal, not this process's asset keys */
    assert(cplay_ring[0].seed == seed && cplay_ring[1].seed == seed &&
           cplay_ring[0].exit == render_rng_step(seed) && cplay_ring[1].exit == cplay_ring[0].exit);
    assert(cplay_ring[0].before[0] == CPLAY_RESIDENT && cplay_ring[1].before[0] == CPLAY_ABSENT &&
           cplay_ring[1].loaded[0] == 1 && !cplay_ring[1].loaded[1]);
    assert(cplay_keyed == 2 && cplay_draws == 2 && !cplay_declined && !cplay_failures);
    assert(cplay_row_text(1, text, sizeof(text)) && strstr(text, "tick=22 mode=sync ordinal=0 pair=0 ") &&
           strstr(text, " before=ar loaded=l- ") && strstr(text, " result=1 caller=2e818130e22bee84 ") &&
           strstr(text, " draws=1"));
    assert(!strcmp(strstr(row_a, " result="), strstr(text, " result="))); /* the same play on both clients */
    /* A missing motion is loaded too (its queue would have drawn natively). */
    test_cp_resident(1, 0);
    stats.issued = 23;
    word_c = frame;
    test_cp_delay = 1;
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    assert(word_c == frame && test_cp_queue_calls == 2 && test_cp_queued == TEST_CP_MOTION &&
           cplay_loads == 2);
    /* The pair's ordinal: a second call with the same keys in the tick is another key; another motion counts on its own;
     * the next tick starts again. */
    test_cp_resident(1, 1);
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1 &&
           cplay_ring[3].pair == 1 && cplay_ring[3].ordinal == 1);
    assert(cplay_ring[3].seed == lockstep_seed(CPLAY_DOMAIN, 23, frame, 0, 1, 0) &&
           cplay_ring[3].seed != cplay_ring[2].seed);
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, 0x0000000600200000ULL, 1000) == 1 &&
           cplay_ring[4].pair == 0 && cplay_ring[4].before[1] == CPLAY_INVALID);
    stats.issued = 24;
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1 &&
           !cplay_ring[5].pair && !cplay_ring[5].ordinal);
    assert(word_c == frame && test_cp_queue_calls == 2);
    /* A load that ends without the asset: counted, the original as X4 runs it (no play), no failure. */
    test_cp_resident(0, 1);
    test_cp_fill = 0;
    test_cp_delay = 1;
    assert(test_cp_call(&loader, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 0);
    assert(cplay_unloaded == 1 && test_cp_queue_calls == 3 && cplay_ring[6].loaded[0] == 2 &&
           !cplay_failures && word_c == frame);
    assert(cplay_row_text(6, text, sizeof(text)) && strstr(text, " before=ar loaded=u- ") &&
           strstr(text, " draws=0"));
    test_cp_fill = 1;
    /* Keys the manager rejects (type 0, beyond the table) and no manager: not queued, the original asks as usual. */
    test_cp_resident(1, 1);
    unsigned queued = test_cp_queue_calls;
    test_cp_call(&loader, &word_c, 0x0000000000000123ULL, TEST_CP_MOTION, 1000);
    test_cp_call(&loader, &word_c, 0x0000000500200000ULL, TEST_CP_MOTION, 1000);
    sorder_loader unmanaged = loader;
    unmanaged.manager = NULL;
    test_cp_call(&unmanaged, &word_c, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000);
    assert(test_cp_queue_calls == queued && cplay_invalid == 5 && !cplay_failures && word_c == frame);
    /* Pass-through: another thread, a boot frame, not installed: the original on the caller's word, no row. */
    LONG64 rows = cplay_rows;
    uint64_t word = frame;
    ui_thread = GetCurrentThreadId() + 1;
    assert(test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    ui_thread = GetCurrentThreadId();
    boot_phase = 2;
    assert(test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    boot_phase = 3;
    cplay_installed = 0;
    assert(test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1);
    cplay_installed = 1;
    assert(cplay_rows == rows && cplay_foreign == 1 && cplay_native == 2 &&
           word == render_rng_step(render_rng_step(render_rng_step(frame))));
    /* Fail closed: a load that never ends (the original then runs natively once, the tick check stops the gate). */
    test_cp_resident(0, 1);
    test_cp_delay = UINT32_MAX;
    word = frame;
    rows = cplay_rows;
    assert(test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 20) == 0);
    assert(cplay_failures == 1 && !strcmp(cplay_stage, "sync_timeout") && !cplay_check());
    /* The load that stops the game is on record: who asked, for which file, how long. */
    assert(cplay_rows == rows + 1 && cplay_ring[rows].character == TEST_CP_CHARACTER &&
           cplay_ring[rows].motion == TEST_CP_MOTION && cplay_ring[rows].loaded[0] == 2 &&
           !cplay_ring[rows].loaded[1] && cplay_ring[rows].result == 3 && cplay_ring[rows].load_us >= 10000);
    assert(cplay_row_text((unsigned)rows, text, sizeof(text)) && strstr(text, " before=a") &&
           strstr(text, " loaded=u- ") && strstr(text, " result=3 "));
    test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION,
                 20); /* failed: passes through, nothing queued */
    assert(test_cp_queue_calls == queued + 1 && cplay_native == 3);
    /* An exception through the keyed call: the caller's word comes back, the module fails. */
    test_cp_reset(CPLAY_SYNC);
    test_cp_resident(1, 1);
    test_cp_throw = 1;
    word = frame;
    assert(test_cp_call_throwing(&loader, &word) && word == frame && cplay_failures == 1 &&
           !strcmp(cplay_stage, "exception"));
    test_cp_throw = 0;
    /* No thread word, an unreadable asset entry: fail closed, the original still runs. */
    uint64_t spare = frame;
    test_cp_reset(CPLAY_SYNC);
    test_cp_resident(1, 1);
    test_cp_word = &spare;
    assert(cplay_execute(test_cp_original, &loader, NULL, test_cp_self, TEST_CP_CHARACTER, TEST_CP_MOTION,
                         &test_cp_args, 1000) == 1);
    assert(cplay_failures == 1 && !strcmp(cplay_stage, "word") && test_cp_calls == 1 && !cplay_rows &&
           spare == render_rng_step(frame));
    test_cp_reset(CPLAY_SYNC);
    uintptr_t bad = (uintptr_t)0x10 - 0x123u * SORDER_ENTRY_SIZE;
    memcpy(test_cp_manager + (SORDER_ENTRY_TABLE + 5u) * 24u, &bad, 8);
    word = frame;
    assert(test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 1 &&
           cplay_failures == 1 && !strcmp(cplay_stage, "asset_entry") && test_cp_calls == 1);
    memcpy(test_cp_manager + (SORDER_ENTRY_TABLE + 5u) * 24u, &table5, 8);
    /* Status. */
    test_cp_reset(CPLAY_SYNC);
    stats.issued = 30;
    word = frame;
    test_cp_resident(1, 1);
    test_cp_call(&loader, &word, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000);
    char status[1024];
    assert(cplay_status(status, sizeof(status)) &&
           strstr(status, "mode=sync installed=1 frame=30 calls=1 frame_calls=1 ") &&
           strstr(status, " keyed=1 declined=0 draws=1 ") && strstr(status, " stage=armed failures=0"));
    cplay_calls = cplay_native = cplay_resident = cplay_absent = cplay_invalid = cplay_loads =
            cplay_unloaded = UINT64_MAX;
    cplay_load_us = cplay_load_max_us = cplay_keyed = cplay_declined = cplay_draws = cplay_uncounted =
            cplay_overflow = UINT64_MAX;
    cplay_foreign = cplay_rows = cplay_failures = INT64_MAX;
    cplay_stage = "asset_entry";
    int n = cplay_status(status, sizeof(status));
    assert(n > 0 && n < (int)sizeof(status));
    test_cp_reset(CPLAY_SYNC);
    /* Keep-alive (native_gate_character_keep): a sync load keeps its key; every CPLAY_KEEP_TICKS a resident key is asked for
     * again (the engine's GetAssetIntern(manager, key, 0, 1)), an absent one dropped; at most CPLAY_KEEP keys, no doubles. */
    {
        static uint64_t asked[8];
        static unsigned nasked;
        cplay_get_fn saved_get = cplay_keep_get;
        assert(cplay_keep(1) && cplay_keep_on && !cplay_keep_count);
        cplay_keep_get = test_cp_keep_get;
        test_cp_keep_asked = asked;
        test_cp_keep_n = &nasked;
        nasked = 0;
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
        test_cp_delay = 1;
        test_cp_fill = 1;
        uint64_t w = frame;
        stats.issued = 40;
        test_cp_call(&loader, &w, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000);
        assert(cplay_loads == 2 && cplay_keep_count == 2 && cplay_keep_keys[0] == TEST_CP_CHARACTER &&
               cplay_keep_keys[1] == TEST_CP_MOTION);
        cplay_keep_add(TEST_CP_MOTION);
        assert(cplay_keep_count == 2);
        cplay_keep_last = UINT64_MAX;
        cplay_keep_frame_with(&loader, 41);
        assert(nasked == 2 && asked[0] == TEST_CP_CHARACTER && asked[1] == TEST_CP_MOTION &&
               cplay_keep_touches == 2);
        cplay_keep_frame_with(&loader, 41 + CPLAY_KEEP_TICKS - 1);
        assert(nasked == 2); /* not before 30 ticks */
        test_cp_resident(1, 0);
        cplay_keep_frame_with(&loader, 41 + CPLAY_KEEP_TICKS); /* the motion expired: dropped */
        assert(nasked == 3 && asked[2] == TEST_CP_CHARACTER && cplay_keep_count == 1 &&
               cplay_keep_dropped == 1);
        for (uint64_t k = 1; k <= CPLAY_KEEP + 3; k++) {
            cplay_keep_add(0x0000000700000000ULL + k);
        }
        assert(cplay_keep_count == CPLAY_KEEP);
        assert(cplay_status(text, sizeof(text)) && strstr(text, " keep=1:128:3:1"));
        boot_phase = 2;
        nasked = 0;
        cplay_keep_last = UINT64_MAX;
        cplay_keep_frame_with(&loader, 500);
        assert(!nasked);
        boot_phase = 3; /* boot frames: nothing */
        assert(cplay_keep(0) && !cplay_keep_on && !cplay_keep_count);
        cplay_keep_get = saved_get;
        cplay_keep_touches = cplay_keep_dropped = 0;
        cplay_keep_last = UINT64_MAX;
    }
    /* native_gate_character_play_noload (measurement): absent keys stay absent and nothing is queued; the play is still keyed. */
    {
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
        cplay_noload = 1;
        uint64_t w1 = frame;
        stats.issued = 60;
        test_cp_call(&loader, &w1, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000);
        assert(!cplay_loads && cplay_absent == 2 && cplay_keyed == 1 && !test_cp_queue_calls &&
               test_cp_calls == 1);
        cplay_noload = 0;
        test_cp_reset(CPLAY_SYNC);
    }
    /* native_gate_character_near: the asking body's level is the first own level (+0xd1, +0x1ec) of its +0x70 chain, a
     * player's body counts as near; at the rule's level or above a play loads and runs as before, below it is declined
     * without running (also when this client holds the character) and the lookup answers none without asking X4. */
    {
        static __attribute__((aligned(16))) unsigned char npc[0x200], room[0x200], zone[0x200];
        memset(npc, 0, sizeof(npc));
        memset(room, 0, sizeof(room));
        memset(zone, 0, sizeof(zone));
        unsigned char *up = room;
        memcpy(npc + 0x70, &up, 8);
        up = zone;
        memcpy(room + 0x70, &up, 8);
        int lv = 7;
        zone[0xd1] = 1;
        memcpy(zone + 0x1ec, &lv, 4);
        bclk_inside = 0;
        bclk_self = NULL;
        assert(cplay_asker_level() == CPLAY_LEVEL_NONE);
        bclk_inside = 1;
        bclk_self = npc;
        bclk_site = 0;
        assert(cplay_asker_level() == 7);
        lv = 10;
        npc[0xd1] = 1;
        memcpy(npc + 0x1ec, &lv, 4);
        assert(cplay_asker_level() == 10);
        bclk_site = MRNG_PLAYER;
        assert(cplay_asker_level() == CPLAY_LEVEL_PLAYER);
        bclk_site = 0;
        unsigned char *entry = X4P(CPLAY_NPC_VTABLE) + CPLAY_ACTIVATE_SLOT;
        void *act = X4P(CPLAY_ACTIVATE);
        memcpy(entry, &act, 8);
        void *played = (void *)cplay_play;
        memcpy(X4P(CPLAY_SLOT), &played, 8); /* slot 17 ours, so ownership is the entry's alone */
        assert(!cplay_near_set(12.0) && !cplay_near_set(-1.0) && cplay_near_set(9.0) && cplay_near == 9);
        assert(cplay_activate_installed && *(void **)entry == (void *)cplay_activate && cplay_owned());
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
        test_cp_delay = 1;
        test_cp_fill = 1;
        uint64_t w2 = frame;
        stats.issued = 70;
        test_cp_call(&loader, &w2, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000);
        assert(cplay_loads == 2 && test_cp_calls == 1 && cplay_keyed == 1 && !cplay_near_masked_plays);
        npc[0xd1] = 0;
        assert(cplay_asker_level() == 7);
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(1, 1);
        w2 = frame;
        stats.issued = 71;
        assert(test_cp_call(&loader, &w2, TEST_CP_CHARACTER, TEST_CP_MOTION, 1000) == 0);
        assert(!test_cp_calls && !test_cp_queue_calls && !cplay_keyed && cplay_near_masked_plays == 1 &&
               cplay_declined == 1 && w2 == frame);
        assert(cplay_row_text((uint64_t)cplay_rows - 1, text, sizeof(text)) && strstr(text, " result=4 ") &&
               strstr(text, " level=7"));
        void *out = (void *)(uintptr_t)1;
        assert(cplay_lookup(test_cp_self, &out, TEST_CP_CHARACTER, 0, 0, 1) == (void *)&out && !out &&
               cplay_near_masked_lookups == 1);
        assert(cplay_status(status, sizeof(status)) &&
               strstr(status, " near=9:1:1 activate=1:0:0 absent=0,0,0,0,0,0,0,0,0,0,0,0,0 "));
        /* An NPC's activation (slot 619, outside any Move): the wrapper notes it as the asking body for the call, passes
         * every argument on and its result back, and puts the outer note back; its level (7) is below the rule's. */
        bclk_inside = 0;
        bclk_self = NULL;
        test_cp_act_self = npc;
        cplay_activate_override = test_cp_activate_original;
        assert(cplay_activate(npc, 2, 3, 4, 5, 6, 7, 8) == 0x77 && test_cp_act_calls == 1 &&
               !cplay_activating && cplay_activations == 1 && cplay_near_masked_lookups == 2);
        cplay_activate_override = NULL;
        test_cp_act_self = NULL;
        /* the activation's own level (10: an interior holding a player) while Moves keep the rule's 9 */
        assert(!cplay_near_activation_set(12.0) && cplay_near_activation_set(10.0) && !cplay_level_far(9));
        cplay_activating = npc;
        assert(cplay_level_far(9) && !cplay_level_far(10));
        cplay_activating = NULL;
        assert(cplay_near_activation_set(0.0) && !cplay_near_activation);
        *(void **)entry = X4P(0x10);
        assert(!cplay_owned());
        *(void **)entry = (void *)cplay_activate; /* someone else's value: not owned */
        assert(cplay_near_set(0.0) && !cplay_near && !cplay_activate_installed && *(void **)entry == act);
        memset(entry, 0, 8);
        memset(X4P(CPLAY_SLOT), 0, 8);
        cplay_activations = 0;
        cplay_near_masked_plays = cplay_near_masked_lookups = 0;
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
    }
    /* Client-local lookups (render, UI: native_gate_character_view_loads unset) pass with X4's answer and load nothing; the
     * simulation's own lookups (scope none) still load and ask again; the A/B switch restores the render's loads. */
    {
        void *out = (void *)(uintptr_t)1;
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
        test_cp_delay = 1;
        test_cp_fill = 1;
        cplay_near = 0;
        cplay_activating = NULL;
        bclk_inside = 0;
        bclk_self = NULL;
        cplay_lookup_missed_tick = UINT64_MAX;
        stats.issued = 80;
        const LONG64 absent0 = cplay_lookup_absent, loaded0 = cplay_lookup_loaded;
        cplay_view_scope_override = test_cp_scope_render;
        cplay_view_passed = 0;
        view_ui_stack_override = test_cp_no_stack;
        assert(cplay_lookup_with(test_cp_lookup_original, &loader, test_cp_self, &out, TEST_CP_CHARACTER, 0,
                                 0, 1) == (void *)&out &&
               !out);
        assert(test_cp_lookups == 1 && !test_cp_queue_calls && cplay_view_passed == 1 &&
               cplay_lookup_absent == absent0);
        cplay_view_scope_override = test_cp_scope_none;
        assert(cplay_lookup_with(test_cp_lookup_original, &loader, test_cp_self, &out, TEST_CP_CHARACTER, 0,
                                 0, 1) == (void *)&out &&
               out);
        test_cp_join();
        assert(test_cp_lookups == 3 && test_cp_queue_calls == 1 && cplay_view_passed == 1 &&
               cplay_lookup_loaded == loaded0 + 1);
        test_cp_resident(0, 0);
        test_cp_reset(CPLAY_SYNC);
        stats.issued = 81;
        cplay_view_pass = 0;
        cplay_view_scope_override = test_cp_scope_render;
        out = (void *)(uintptr_t)1;
        assert(cplay_lookup_with(test_cp_lookup_original, &loader, test_cp_self, &out, TEST_CP_CHARACTER, 0,
                                 0, 1) == (void *)&out &&
               out);
        test_cp_join();
        assert(test_cp_queue_calls == 1 && cplay_view_passed == 1);
        assert(cplay_status(text, sizeof(text)) && strstr(text, " view=0:1"));
        cplay_view_pass = 1;
        /* X4's loader finishes the file between its answer and our look: asked again, nothing loaded here, and the
         * body gets its instance in the same step as on a client that had to load it. */
        test_cp_resident(0, 0);
        test_cp_reset(CPLAY_SYNC);
        stats.issued = 82;
        cplay_view_scope_override = test_cp_scope_none;
        cplay_lookup_missed_tick = UINT64_MAX;
        test_cp_lookups = 0;
        test_cp_late = 1;
        cplay_lookup_late = 0;
        const LONG64 absent1 = cplay_lookup_absent;
        out = NULL;
        assert(cplay_lookup_with(test_cp_lookup_original, &loader, test_cp_self, &out, TEST_CP_CHARACTER, 0,
                                 0, 1) == (void *)&out &&
               out);
        assert(test_cp_lookups == 2 && !test_cp_queue_calls && cplay_lookup_absent == absent1 &&
               cplay_lookup_late == 1);
        assert(cplay_status(text, sizeof(text)) && strstr(text, " late=1 "));
        test_cp_late = 0;
        cplay_lookup_late = 0;
        cplay_view_scope_override = NULL;
        view_ui_stack_override = NULL;
        test_cp_lookups = 0;
        test_cp_reset(CPLAY_SYNC);
        test_cp_resident(0, 0);
    }
    /* Rows evicted from the ring. */
    cplay_rows = CPLAY_RING + 3;
    assert(cplay_row_text(1, text, sizeof(text)) && !strcmp(text, "index=1 evicted=1") &&
           !cplay_row_text(CPLAY_RING + 3, text, sizeof(text)));
    cplay_rows = 0;
    CloseHandle(test_cp_done);
    DeleteCriticalSection(&test_cp_lock);
    VirtualFree(test_cp_manager, 0, MEM_RELEASE);
    test_cp_manager = NULL;

    /* The entry on the zero image: arming refusals, the swap, ownership, the tick check, restore (a foreign value stays). */
    cplay_installed = 0;
    cplay_mode = CPLAY_OFF;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    void *native = X4P(CPLAY_PLAY);
    memcpy(X4P(CPLAY_SLOT), &native, 8);
    void *vtable = X4P(CPLAY_VTABLE);
    memcpy(X4P(CPLAY_OBJECT), &vtable, 8);
    assert(!cplay_arm(CPLAY_OFF) && !strcmp(cplay_stage, "guard") && !cplay_arm(CPLAY_SYNC + 1));
    stats.issued = 1;
    assert(!cplay_arm(CPLAY_SYNC) && !strcmp(cplay_stage, "guard"));
    stats.issued = 0;
    boot_phase = 2;
    assert(!cplay_arm(CPLAY_SYNC));
    boot_phase = 0;
    boot_mode = 0;
    assert(!cplay_arm(CPLAY_SYNC));
    boot_mode = 1;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!cplay_arm(CPLAY_SYNC));
    ui_thread = GetCurrentThreadId();
    assert(!cplay_arm(CPLAY_SYNC) && !strcmp(cplay_stage, "pins") && !cplay_installed); /* not the X4 image */
    assert(cplay_object_ok() && cplay_swap(X4P(CPLAY_PLAY), (void *)cplay_play));
    cplay_installed = 1;
    cplay_failures = 0;
    cplay_mode = CPLAY_SYNC;
    /* A loading-UI reload reruns the arming: the same mode is accepted, another refused. */
    assert(cplay_owned() && cplay_arm(CPLAY_SYNC) == 1 && cplay_arm(CPLAY_OBSERVE) == 0 &&
           *(void **)(X4P(CPLAY_SLOT)) == (void *)cplay_play);
    assert(!cplay_check() && !strcmp(cplay_stage, "block_changed"));
    cplay_failures = 0; /* the zero image has no pinned bytes */
    memset(X4P(CPLAY_OBJECT), 0, 8);
    assert(!cplay_object_ok());
    memcpy(X4P(CPLAY_OBJECT), &vtable, 8);
    void *other = X4P(0x10);
    memcpy(X4P(CPLAY_SLOT), &other, 8);
    assert(!cplay_owned() && !cplay_check() && !strcmp(cplay_stage, "slot_changed"));
    cplay_restore();
    assert(cplay_installed && *(void **)(X4P(CPLAY_SLOT)) == other); /* a foreign value stays */
    void *ours = (void *)cplay_play;
    memcpy(X4P(CPLAY_SLOT), &ours, 8);
    cplay_restore();
    assert(!cplay_installed && cplay_restored && *(void **)(X4P(CPLAY_SLOT)) == (void *)(X4P(CPLAY_PLAY)) &&
           cplay_owned());
    memset(X4P(CPLAY_SLOT), 0, 8);
    memset(X4P(CPLAY_OBJECT), 0, 8);
    cplay_restored = 0;
    cplay_failures = 0;
    cplay_stage = "idle";
    cplay_mode = CPLAY_OFF;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("character play: observe/sync race, loads, keys, pass-through, fail-closed, entry swap and keep-alive tests PASS\n");
}
/* A body's looks (slot 18, the idle animation's time): the caller's word is the same afterwards whether the call drew or not, so the
 * next draw of the simulation (a greeting test's time) is too; arguments passed on; pass-through and unwinding. */
static uint64_t *test_cpa_word, test_cpa_seen;
static unsigned test_cpa_draws, test_cpa_throw;
static uint64_t test_cpa_overlay(void *self, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5,
                                 uint64_t a6, uint64_t a7, uint64_t a8) {
    assert(self == test_cp_self && a1 == 11 && a2 == 12 && a3 == 13 && a4 == 14 && a5 == 15 && a6 == 16 &&
           a7 == 0x4059000000000000ULL && a8 == 0xc000000000000000ULL);
    test_cpa_seen = *test_cpa_word;
    for (unsigned i = 0; i < test_cpa_draws; i++) {
        *test_cpa_word = render_rng_step(*test_cpa_word);
    }
    if (test_cpa_throw) {
        RaiseException(0xe0435032, 0, 0, NULL);
    }
    return 0x77;
}
static double test_cpa_idle(double mean) {
    test_cpa_seen = *test_cpa_word;
    *test_cpa_word = render_rng_step(*test_cpa_word);
    return mean * 2.0;
}
static void test_character_play_apart(void) {
    const uint64_t saved_issued = stats.issued;
    const DWORD saved_ui = ui_thread;
    const uint32_t saved_active = stats.active;
    const int saved_phase = boot_phase, saved_mode = cplay_mode, saved_installed = cplay_installed;
    const uint64_t a[8] = {11, 12, 13, 14, 15, 16, 0x4059000000000000ULL, 0xc000000000000000ULL};
    uint64_t word = 0x1234, after[3];
    test_cpa_word = &word;
    stats.issued = 4291;
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    cplay_installed = 1;
    cplay_failures = 0;
    cplay_mode = CPLAY_SYNC;
    cplay_overlay_calls = cplay_overlay_drew = cplay_idle_calls = 0;
    /* Three clients in one Move: the block not run at all; run with its motion loaded; run with it missing (four draws more). */
    for (unsigned k = 0; k < 3; k++) {
        word = 0x1234;
        if (k) {
            test_cpa_draws = k == 2 ? 3 : 0;
            assert(cplay_overlay_with(test_cpa_overlay, &word, test_cp_self, a) == 0x77 &&
                   cplay_idle_with(test_cpa_idle, &word, 5.0) == 10.0);
        }
        after[k] = render_rng_step(word); /* the greeting test's time */
    }
    assert(after[0] == after[1] && after[1] == after[2] && cplay_overlay_calls == 2 &&
           cplay_overlay_drew == 1 && cplay_idle_calls == 2);
    /* The call's own word: from the caller's and the tick, another for each of the two. */
    word = 0x1234;
    cplay_overlay_with(test_cpa_overlay, &word, test_cp_self, a);
    assert(test_cpa_seen == cplay_apart_seed(0x1234, 0) && test_cpa_seen != 0x1234);
    cplay_idle_with(test_cpa_idle, &word, 1.0);
    assert(test_cpa_seen == cplay_apart_seed(0x1234, 1) && test_cpa_seen != cplay_apart_seed(0x1234, 0));
    stats.issued = 4292;
    assert(cplay_apart_seed(0x1234, 0) != test_cpa_seen);
    /* An exception through the call: the word goes back all the same. */
    {
        int caught = 0;
        test_cpa_throw = 1;
        test_cpa_draws = 2;
        __try {
            cplay_overlay_with(test_cpa_overlay, &word, test_cp_self, a);
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            caught = 1;
        }
        test_cpa_throw = 0;
        assert(caught && word == 0x1234);
    }
    /* X4's own word: 'observe', another thread, a boot frame, not installed, no word. */
    const uint64_t calls = cplay_overlay_calls;
    test_cpa_draws = 1;
#define TEST_CPA_NATIVE(set, undo)                                    \
    do {                                                              \
        set;                                                          \
        word = 0x1234;                                                \
        cplay_overlay_with(test_cpa_overlay, &word, test_cp_self, a); \
        assert(test_cpa_seen == 0x1234 && word != 0x1234);            \
        word = 0x1234;                                                \
        cplay_idle_with(test_cpa_idle, &word, 1.0);                   \
        assert(test_cpa_seen == 0x1234 && word != 0x1234);            \
        undo;                                                         \
    } while (0)
    TEST_CPA_NATIVE(cplay_mode = CPLAY_OBSERVE, cplay_mode = CPLAY_SYNC);
    TEST_CPA_NATIVE(++ui_thread, --ui_thread);
    TEST_CPA_NATIVE(boot_phase = 2, boot_phase = 3);
    TEST_CPA_NATIVE(cplay_installed = 0, cplay_installed = 1);
#undef TEST_CPA_NATIVE
    assert(cplay_overlay_calls == calls);
    unsigned char stub[14];
    cplay_idle_stub(stub);
    assert(stub[0] == 0xff && stub[1] == 0x25 && !stub[2] && !stub[5] &&
           *(void **)(stub + 6) == (void *)cplay_idle);
    assert(!cplay_apart && cplay_apart_owned() && cplay_apart_restore());
    cplay_overlay_calls = cplay_overlay_drew = cplay_idle_calls = 0;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_phase = saved_phase;
    cplay_mode = saved_mode;
    cplay_installed = saved_installed;
    printf("character play: a body's looks draw apart from the simulation's word PASS\n");
}
static void test_character_play_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    assert(nt.OptionalHeader.ImageBase == 0x140000000ULL);
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(cplay_pins_ok());
    /* A body's looks: slot 18 in the vtable; the last block of BodyClass::Move asks the drawing's float against 8.0 and draws at the call. */
    {
        void *entry = X4P(CPLAY_OVERLAY);
        assert(*(uint64_t *)(X4P(CPLAY_OVERLAY_SLOT)) == 0x140000000ULL + x4_rva(CPLAY_OVERLAY));
        memcpy(X4P(CPLAY_OVERLAY_SLOT), &entry, 8);
        assert(cplay_idle_state() == 0 && cplay_apart_pins());
        assert(!memcmp(X4P(0x382562), "\x48\x8b\x88\x30\x02\x00\x00", 7) &&
               !memcmp(X4P(0x38257a), "\x0f\x2f\x41\x60", 4)); /* [data+0x230]; comiss 8.0,[+0x60] */
        assert(!memcmp(X4P(0x382733), "\xf2\x0f\x11\x80\x60\x01\x00\x00",
                       8)); /* the next time, [state+0x160] */
        assert(X4P(0x14de025)[0] == 0xe8 &&
               X4REL(0x14de02au, *(int32_t *)(X4P(0x14de026))) == 0x14ddc90u); /* the draw's FloatRange */
        assert(X4P(0x6bc604)[0] == 0xe8 &&
               X4REL(0x6bc609u, *(int32_t *)(X4P(0x6bc605))) == 0x380dd0u); /* NPC::Move: the body first... */
        assert(X4P(0x6bc6d7)[0] == 0xe8 && X4REL(0x6bc6dcu, *(int32_t *)(X4P(0x6bc6d8))) ==
                                                   0x14ddc90u); /* ...then the greeting test's time */
        assert(cplay_apart_install() && cplay_apart && cplay_idle_state() == 1 && cplay_apart_owned() &&
               cplay_apart_pins() && cplay_apart_install());
        assert(*(void **)(X4P(CPLAY_OVERLAY_SLOT)) == (void *)cplay_overlay);
        X4P(CPLAY_IDLE_BLOCK)[0] ^= 1;
        assert(!cplay_apart_pins());
        X4P(CPLAY_IDLE_BLOCK)[0] ^= 1;
        X4P(CPLAY_IDLE_SITE)[2] ^= 1;
        assert(cplay_idle_state() == -1 && !cplay_apart_owned() && !cplay_apart_pins());
        X4P(CPLAY_IDLE_SITE)[2] ^= 1;
        assert(cplay_apart_restore() && !cplay_apart && cplay_idle_state() == 0 &&
               *(void **)(X4P(CPLAY_OVERLAY_SLOT)) == entry && cplay_apart_pins());
        const uint64_t file = 0x140000000ULL + x4_rva(CPLAY_OVERLAY);
        memcpy(X4P(CPLAY_OVERLAY_SLOT), &file, 8);
    }
    /* The vtable: slot 15 gets the asset, slot 17 plays (preferred-base pointers in the file); the static initializer
     * 0x8f090 gives the manager object 0x31bf8d0 this vtable. */
    assert(*(uint64_t *)(X4P(CPLAY_VTABLE) + 15u * 8u) == 0x140000000ULL + x4_rva(CPLAY_LOOKUP) &&
           *(uint64_t *)(X4P(CPLAY_SLOT)) == 0x140000000ULL + x4_rva(CPLAY_PLAY));
    assert(!memcmp(X4P(0x8f090), "\x48\x8d\x05", 3) &&
           X4REL(0x8f097u, *(int32_t *)(X4P(0x8f093))) == CPLAY_VTABLE);
    assert(!memcmp(X4P(0x8f09d), "\x48\x89\x05", 3) &&
           X4REL(0x8f0a4u, *(int32_t *)(X4P(0x8f0a0))) == CPLAY_OBJECT);
    /* Slot 17: motion (r8) kept in rbx; slot 15 (vtable +0x78) asked for the character (rdx) with r8b=0 and flags 1;
     * the play 0x12a4ab0 then gets the instance and the motion. */
    assert(!memcmp(X4P(0x129fc8e), "\x49\x8b\xd8", 3));
    assert(!memcmp(
            X4P(0x129fc94),
            "\xc7\x44\x24\x28\x01\x00\x00\x00\xc6\x44\x24\x20\x00\x45\x33\xc9\x4c\x8b\xc2\x48\x8d\x54\x24\x70\xff\x50\x78",
            27));
    assert(!memcmp(X4P(0x129fd29), "\x48\x8b\xd3\x48\x8b\xc8\xe8", 7) &&
           X4REL(0x129fd34u, *(int32_t *)(X4P(0x129fd30))) == CPLAY_START);
    /* Slot 15: GetAssetIntern(*0x391bd78, r8, r9b, flags). */
    assert(!memcmp(X4P(0xe68976), "\x48\x8b\x0d", 3) &&
           X4REL(0xe6897du, *(int32_t *)(X4P(0xe68979))) == SORDER_ASSET_MANAGER);
    assert(!memcmp(X4P(0xe68986), "\x49\x8b\xc0", 3) && !memcmp(X4P(0xe68990), "\x48\x8b\xd0\xe8", 4) &&
           X4REL(0xe68998u, *(int32_t *)(X4P(0xe68994))) == SORDER_ASSET);
    /* The play: GetAssetIntern(*0x391bd78, motion, 0, 1); a resident motion's start offset is FloatState on TLS+0x318
     * (0x12a4caf); a missing one goes to the queue 0x12a4d20, which draws FloatState on TLS+0x318 too (0x12a4e76). */
    assert(!memcmp(X4P(0x12a4acc), "\x48\x8b\xda", 3) &&
           !memcmp(X4P(0x12a4b7e), "\x41\xbe\x01\x00\x00\x00", 6));
    assert(!memcmp(X4P(0x12a4c1a), "\x45\x8b\xce\x45\x33\xc0\x48\x8b\xd3\x48\x8b\x0d", 12) &&
           X4REL(0x12a4c2au, *(int32_t *)(X4P(0x12a4c26))) == SORDER_ASSET_MANAGER);
    assert(X4P(0x12a4c2a)[0] == 0xe8 && X4REL(0x12a4c2fu, *(int32_t *)(X4P(0x12a4c2b))) == SORDER_ASSET);
    assert(!memcmp(X4P(0x12a4c96), "\xb9\x18\x03\x00\x00\x65\x48\x8b\x14\x25\x58\x00\x00\x00\x48\x03\x0a",
                   17));
    assert(X4P(0x12a4caf)[0] == 0xe8 && X4REL(0x12a4cb4u, *(int32_t *)(X4P(0x12a4cb0))) == 0x14ddc90u);
    assert(X4P(0x12a4ce0)[0] == 0xe8 && X4REL(0x12a4ce5u, *(int32_t *)(X4P(0x12a4ce1))) == CPLAY_QUEUED);
    assert(!memcmp(X4P(0x12a4e62),
                   "\x65\x48\x8b\x04\x25\x58\x00\x00\x00\xb9\x18\x03\x00\x00\x48\x8b\x38\x48\x03\xcf\xe8",
                   21) &&
           X4REL(0x12a4e7bu, *(int32_t *)(X4P(0x12a4e77))) == 0x14ddc90u);
    /* GetAssetIntern during play: r8b=0 with the loading flag clear queues (|0x40) and returns NULL. */
    assert(!memcmp(X4P(0x14bad02), "\x80\xbd\x60\x46\x10\x00\x00", 7) &&
           !memcmp(X4P(0x14bad10), "\x83\xcf\x40", 3));
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    /* BodyClass's calls of slot 17 on the manager object: 0x37b6b0 (twice, mov r10,[vtable+0x88]) and StartSequenceAuto. */
    assert(!memcmp(X4P(0x37bc69),"\x48\x8b\x05",3) && X4REL(0x37bc70u,*(int32_t*)(X4P(0x37bc6c)))==CPLAY_OBJECT && !memcmp(X4P(0x37bc70),"\x4c\x8b\x90\x88\x00\x00\x00",7));
    assert(!memcmp(X4P(0x37bcce),"\x48\x8d\x0d",3) && X4REL(0x37bcd5u,*(int32_t*)(X4P(0x37bcd1)))==CPLAY_OBJECT && !memcmp(X4P(0x37bcd5),"\x41\xff\xd2",3));
    assert(!memcmp(X4P(0x37bf59),"\x48\x8b\x05",3) && X4REL(0x37bf60u,*(int32_t*)(X4P(0x37bf5c)))==CPLAY_OBJECT && !memcmp(X4P(0x37bf60),"\x4c\x8b\x90\x88\x00\x00\x00",7));
    assert(!memcmp(X4P(0x37e924),"\x48\x8d\x0d",3) && X4REL(0x37e92bu,*(int32_t*)(X4P(0x37e927)))==CPLAY_OBJECT && !memcmp(X4P(0x37e92b),"\xff\x90\x88\x00\x00\x00",6));
    assert(!memcmp(X4P(0x37ef21),"\x48\x8d\x0d",3) && X4REL(0x37ef28u,*(int32_t*)(X4P(0x37ef24)))==CPLAY_OBJECT && !memcmp(X4P(0x37ef28),"\xff\x90\x88\x00\x00\x00",6));
    /* The near rule's activation entry: U::NPC's slot 619 (+0x1358) is 0x6bf470, Positional's slot 701 calls slot 619 at
     * 0x753981, and 0x6bf470 builds the body at +0x4e0 (0x383cd0), which asks slot 15 through 0x37af70 (0x37b01c). */
    // clang-format on
    assert(*(uint64_t *)(X4P(CPLAY_NPC_VTABLE) + CPLAY_ACTIVATE_SLOT) ==
           0x140000000ULL + x4_rva(CPLAY_ACTIVATE));
    assert(!memcmp(X4P(0x75397c), "\x33\xd2\x48\x8b\xcf\xff\x90\x58\x13\x00\x00", 11));
    assert(!memcmp(X4P(0x6bf4b7), "\x48\x8d\x8b\xe0\x04\x00\x00", 7) && X4P(0x6bf4cb)[0] == 0xe8 &&
           X4REL(0x6bf4d0u, *(int32_t *)(X4P(0x6bf4cc))) == 0x383cd0u);
    assert(!memcmp(X4P(0x37b01c), "\xff\x50\x78", 3));
    for (unsigned i = 0; i < sizeof(cplay_pins) / sizeof(*cplay_pins); i++) {
        unsigned at = cplay_pins[i].rva + cplay_pins[i].size / 2;
        X4P(at)[0] ^= 1;
        assert(!cplay_pins_ok());
        X4P(at)[0] ^= 1;
    }
    assert(cplay_pins_ok());
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("character play native pins, vtable entry, manager object, asset lookups, draws and BodyClass call sites verified");
}
