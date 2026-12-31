/* A video call opens as X4 opens it (presentation/ui/call_open.h), on X4's own bytes: the pins, the four places and their
 * way back, X4's own test run through our pages on a made shot, scene and caller, and the event that waits for its yes
 * (called from test_parked.h, the image writable). */
static int test_copen_loaded; /* the made caller's "loaded" */
static unsigned test_copen_asked, test_copen_heard;
static void *test_copen_last;
static int test_copen_last_id;
static unsigned char test_copen_is_loaded(void *self, int level, void *with) {
    assert(self && level == 6 && with);
    ++test_copen_asked;
    return (unsigned char)test_copen_loaded;
}
static void test_copen_hear(void *listener, void *source, uint32_t kind, const void *key, int id, uint64_t extra) {
    assert(source == (void *)0x51 && kind == 7u && extra == 0x99u && (!key || key == (void *)0x77));
    ++test_copen_heard;
    test_copen_last = listener;
    test_copen_last_id = id;
}
typedef struct {
    unsigned char shot[0x100], scene[0x500], caller[0x100];
    void *table[0x1368 / 8], *listener[8];
} test_copen_made;
static void test_copen_make(test_copen_made *made, int id, double clock) {
    memset(made, 0, sizeof(*made));
    made->table[0x1360 / 8] = (void *)test_copen_is_loaded;
    void *const table = made->table;
    memcpy(made->caller, &table, 8);
    memcpy(made->scene + CR_ID, &id, 4);
    made->scene[CR_FLAG] = 1; /* the scripts have their event */
    made->shot[COPEN_SHOT_WAITS] = 1;
    memcpy(made->shot + COPEN_SHOT_CLOCK, &clock, 8);
    made->listener[0] = X4P(COPEN_SLOT) - COPEN_SLOT_IN_TABLE;
    made->listener[1] = (void *)(uintptr_t)(1000 + id);
}
static void test_copen_ask(test_copen_made *made) { /* as X4's camera update does, through the call it makes */
    unsigned char before[sizeof(made->shot)];
    memcpy(before, made->shot, sizeof(before));
    copen_test_fn x4 = NULL;
    unsigned char *const to = copen_called(made->scene[CR_ID] & 1 ? COPEN_CALL_SHOT : COPEN_CALL_ANIMATED);
    memcpy(&x4, &to, 8);
    x4(made->shot, made->scene, made->caller);
    assert(!memcmp(before, made->shot, sizeof(before)) && made->scene[CR_FLAG] == 1); /* nothing of the world is changed */
}
static void test_copen_tell(test_copen_made *made, int id) { /* as X4's event does, through the listener's table */
    copen_hear_fn x4 = NULL;
    memcpy(&x4, X4P(COPEN_SLOT), 8);
    x4(made->listener, (void *)0x51, 7u, (void *)0x77, id, 0x99u);
}
static void test_call_open_native_image(void) {
    static test_copen_made a, b;
    const copen_state was = copen;
    const char *const why = copen_why;
    const int armed = cr_armed;
    unsigned char *const page = copen_page;
    static const struct {
        uint32_t at;
        unsigned length;
    } places[4] = {{COPEN_CALL_SHOT, 5}, {COPEN_CALL_ANIMATED, 5}, {COPEN_YES, 12}, {COPEN_SLOT, 8}};
    unsigned char before[4][16];
    char row[512];
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], X4P(places[i].at), places[i].length);
    }
    assert(copen_pins());
    static const uint32_t pinned[] = {COPEN_CALL_SHOT, COPEN_CALL_ANIMATED, COPEN_YES, COPEN_YES_NEXT, COPEN_TEST,
                                      COPEN_TEST_END, COPEN_TEST_REST, COPEN_LEAVE, COPEN_SLOT, COPEN_HEAR};
    for (unsigned i = 0; i < sizeof(pinned) / sizeof(pinned[0]); i++) {
        if (pinned[i] != COPEN_SLOT) { /* its bytes are an address, read by the pin itself */
            X4P(pinned[i])[0] ^= 1;
            assert(!copen_pins());
            X4P(pinned[i])[0] ^= 1;
        }
    }
    assert(copen_pins());

    copen = (copen_state){0};
    assert(!copen_configure(2) && copen_configure(0));
    copen_arm();
    assert(!copen.installed);
    assert(copen_configure(1));
    cr_armed = 0;
    copen_arm();
    assert(!copen.installed && !strcmp(copen_why, "x4"));
    cr_armed = 1;
    copen_arm();
    assert(copen.installed && !strcmp(copen_why, "on") && copen_configure(1) && !copen_configure(0));
    for (unsigned i = 0; i < 4; i++) {
        assert(x4_patch_owned(&copen_sites[i]) && memcmp(X4P(places[i].at), before[i], places[i].length));
    }
    copen.hear = test_copen_hear;

    /* the event first, the caller loaded later: the screen hears it then, once */
    test_copen_make(&a, 11, 1.0);
    test_copen_loaded = 0;
    test_copen_ask(&a);
    test_copen_tell(&a, 11);
    assert(!test_copen_heard && copen.held == 1 && test_copen_asked == 1);
    const double late = 1.9; /* within X4's own two seconds */
    memcpy(a.shot + COPEN_SHOT_CLOCK, &late, 8);
    test_copen_ask(&a);
    assert(!test_copen_heard && !copen.opened);
    assert(copen_status(row, sizeof(row)) && strstr(row, "state=on ") && strstr(row, " waiting=1 "));
    test_copen_loaded = 1;
    test_copen_ask(&a);
    assert(test_copen_heard == 1 && test_copen_last == a.listener && test_copen_last_id == 11);
    assert(copen.opened == 1 && copen.given == 1 && !copen.by_time);
    const unsigned asked = test_copen_asked;
    test_copen_ask(&a);
    assert(test_copen_asked == asked && test_copen_heard == 1); /* X4's test ends with its yes */

    /* the caller loaded first: the event goes on at once */
    test_copen_make(&b, 12, 0.5);
    test_copen_ask(&b);
    assert(copen.opened == 2 && test_copen_heard == 1);
    test_copen_tell(&b, 12);
    assert(test_copen_heard == 2 && test_copen_last_id == 12 && copen.held == 1);

    /* a caller who is never loaded: X4's two seconds, and no more */
    test_copen_make(&a, 13, COPEN_X4_LIMIT);
    test_copen_loaded = 0;
    test_copen_tell(&a, 13);
    test_copen_ask(&a);
    assert(test_copen_heard == 2 && copen.held == 2);
    const double over = COPEN_X4_LIMIT + 0.02;
    memcpy(a.shot + COPEN_SHOT_CLOCK, &over, 8);
    test_copen_ask(&a);
    assert(test_copen_heard == 3 && copen.by_time == 1);

    /* a screen that is gone by then hears nothing */
    test_copen_make(&a, 14, 1.0);
    test_copen_tell(&a, 14);
    a.listener[1] = (void *)1;
    test_copen_loaded = 1;
    test_copen_ask(&a);
    assert(test_copen_heard == 3 && copen.lost == 1);

    /* more scenes than places: the oldest goes, nothing is written beyond */
    for (int id = 20; id < 60; id++) {
        test_copen_make(&b, id, 1.0);
        test_copen_ask(&b);
        test_copen_tell(&b, id);
    }
    assert(test_copen_heard == 43 && !copen.strange);

    /* another thread than the one that draws: the event goes straight on, the table stays */
    const uint64_t order = copen.order;
    const unsigned long thread = copen.thread;
    copen.thread = thread + 4;
    test_copen_make(&b, 60, 1.0);
    test_copen_tell(&b, 60);
    assert(test_copen_heard == 44 && copen.strange == 1 && copen.order == order);
    copen.thread = thread;

    copen_restore();
    assert(!copen.installed && !strcmp(copen_why, "ended"));
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(X4P(places[i].at), before[i], places[i].length));
    }
    copen_arm(); /* the next session of this X4 */
    assert(copen.installed && !copen.opened && !copen.held);
    X4P(COPEN_CALL_SHOT)[1] ^= 1; /* somebody else's bytes stay */
    copen_restore();
    assert(!copen.installed && !strcmp(copen_why, "foreign"));
    X4P(COPEN_CALL_SHOT)[1] ^= 1;
    assert(copen_take_back());
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(X4P(places[i].at), before[i], places[i].length));
    }
    cr_armed = armed;
    copen = was;
    copen_why = why;
    copen_page = page ? page : copen_page;
    printf("a video call opens when its caller is there: X4's own test through our pages, 44 scenes\n");
}
