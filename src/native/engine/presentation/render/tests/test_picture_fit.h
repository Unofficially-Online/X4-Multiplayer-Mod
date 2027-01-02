/* Picture fit (presentation/render/picture_fit.h, picture_make.h): a card that says "no longer fits" from the moment the window
 * is left, and a table of X4's calls of our own. */
static struct {
    int away;
    int32_t ask, show, make;
    unsigned makes;
    uint32_t surface[2];
    picture_order heard;
} test_fit;
static int test_fit_away(void) {
    return test_fit.away;
}
static void test_fit_see(picture_seen *out) {
    out->mode = 2;
    out->wanted[0] = 2560;
    out->wanted[1] = 1440;
    memcpy(out->surface, test_fit.surface, sizeof(out->surface));
}
static int32_t WINAPI test_fit_make(picture_handle device, const picture_order *order, picture_info allocator,
                                    uint64_t *out) {
    assert(device == &test_picture_thing[0] && !allocator);
    test_fit.heard = *order;
    ++test_fit.makes;
    if (!test_fit.make) {
        *out = 100 + test_fit.makes;
    }
    return test_fit.make;
}
/* One picture `ms` after the last: the answers to its asking and its showing, as picture_ask and picture_show hand them on. */
static void test_fit_picture(int64_t *now, int64_t ms) {
    *now += ms;
    ++stats.completed;
    picture_fit_look(*now);
    picture_fit_asked(test_fit.ask, *now);
    if (test_fit.ask >= 0) {
        picture_fit_shown(test_fit.show, *now);
    }
}
/* The rows that wait, and how many. */
static unsigned test_fit_rows(char *out, size_t capacity) {
    unsigned rows = 0;
    out[0] = 0;
    picture_fit_take(out, capacity);
    for (const char *c = out; *c; c++) {
        rows += *c == '\n';
    }
    return rows;
}
static void test_fit_left_window(void) {
    char rows[PICTURE_FIT_KEPT * PICTURE_FIT_ROW];
    int64_t now = 1000;
    picture_fit = (picture_fitting){.on = 1, .see = test_fit_see, .away = test_fit_away};
    memset(&test_fit, 0, sizeof(test_fit));
    stats.completed = 0;
    for (unsigned i = 0; i < 1000; i++) {
        test_fit_picture(&now, 20);
    }
    assert(test_fit_rows(rows, sizeof(rows)) == 1 && strstr(rows, "at=start step=1 wanted=2560x1440 ") &&
           strstr(rows, " answer=fits ") && strstr(rows, " pictures=0 ") && strstr(rows, " full=1 "));
    /* The window is left: from then on the showing says "no longer fits" in every picture, also after the way back. */
    test_fit.away = 1;
    test_fit.show = PICTURE_SUBOPTIMAL;
    test_fit_picture(&now, 20);
    test_fit_picture(&now, 20);
    assert(test_fit_rows(rows, sizeof(rows)) == 2 && strstr(rows, "at=left step=1001 ") &&
           strstr(rows, "at=answer step=1001 ") &&
           strstr(rows, " answer=no_longer_fits code=0 since=1001 pictures=1 "));
    test_fit.away = 0;
    for (unsigned i = 0; i < 3100; i++) { /* 62 s */
        test_fit_picture(&now, 20);
    }
    assert(test_fit_rows(rows, sizeof(rows)) == 2 && strstr(rows, "at=back step=1003 ") &&
           strstr(rows, "at=minute step=") && strstr(rows, " since=1001 pictures=300"));
    /* Images made anew, and it still does not fit: the same stretch. */
    test_fit.ask = PICTURE_SUBOPTIMAL;
    test_fit.show = 0;
    test_fit_picture(&now, 20);
    assert(picture_fit.state == PICTURE_FIT_NO && picture_fit.since == 1001 && picture_fit.pictures == 3103);
    /* It fits again: the row still names the stretch. */
    test_fit.ask = 0;
    test_fit_picture(&now, 20);
    assert(test_fit_rows(rows, sizeof(rows)) == 1 && strstr(rows, "at=answer ") &&
           strstr(rows, " answer=fits code=0 since=1001 pictures=3103 "));
    /* Out of date: refused, no picture shown; a driver that turns in every picture gives one row in ten seconds. */
    for (unsigned i = 0; i < 1000; i++) { /* 20 s */
        test_fit.ask = (i & 1) ? 0 : PICTURE_OUT_OF_DATE;
        test_fit_picture(&now, 20);
    }
    const unsigned turns = test_fit_rows(rows, sizeof(rows));
    assert(turns >= 1 && turns <= 3 && strstr(rows, " code=-1000001004 "));
    /* It fits, and turns again a second later for good: the row comes when the ten seconds are over, not a minute later. */
    test_fit.ask = PICTURE_SUBOPTIMAL;
    picture_fit.turned = now;
    picture_fit.state = picture_fit.said = PICTURE_FIT_YES;
    test_fit_picture(&now, 1000);
    assert(!test_fit_rows(rows, sizeof(rows)) && picture_fit.state == PICTURE_FIT_NO);
    test_fit_picture(&now, PICTURE_FIT_TURN_MS);
    test_fit_picture(&now, 20);
    assert(test_fit_rows(rows, sizeof(rows)) == 1 && strstr(rows, "at=answer ") && strstr(rows, " answer=no_longer_fits "));
    test_fit.ask = 0;
    /* Nobody reads: the newest eight stay, the others are counted. */
    for (unsigned i = 0; i < 20; i++) {
        picture_fit_before(now);
    }
    assert(test_fit_rows(rows, sizeof(rows)) == PICTURE_FIT_KEPT && strstr(rows, " lost=12\n"));
    /* Images made anew in every picture: two rows in ten seconds are enough. */
    const picture_order order = {.size = {3, 4}};
    picture_fit.makes = PICTURE_FIT_MAKES;
    for (unsigned i = 0; i < 100; i++) {
        picture_fit_before(now + 1 + i);
        picture_fit_after(&order, 0);
    }
    assert(!test_fit_rows(rows, sizeof(rows)) && picture_fit.makes == PICTURE_FIT_MAKES + 100);
    picture_fit_before(now + PICTURE_FIT_TURN_MS);
    picture_fit_after(&order, 0);
    assert(test_fit_rows(rows, sizeof(rows)) == 2 && strstr(rows, "at=after ") && strstr(rows, " images=3x4 "));
    /* No picture by this road (frame generation): a first row all the same, without an answer. */
    picture_fit = (picture_fitting){.on = 1, .see = test_fit_see, .away = test_fit_away};
    stats.completed = PICTURE_FIT_START;
    picture_fit_look(now);
    picture_fit_look(now);
    assert(test_fit_rows(rows, sizeof(rows)) == 1 && strstr(rows, "at=start step=300 ") &&
           strstr(rows, " answer=unknown "));
}
/* X4's call that makes the images, through ours: the same order, the same answer, a row on each side. */
static void test_fit_making(void) {
    char rows[PICTURE_FIT_KEPT * PICTURE_FIT_ROW];
    picture_place places[8] = {0};
    picture_place *const table = places - PICTURE_MAKE;
    table[PICTURE_MAKE] = (picture_place)test_fit_make;
    picture_order order = {.size = {2560, 1440}, .present = 2, .old = 41};
    uint64_t made = 0;
    memset(&test_fit, 0, sizeof(test_fit));
    picture_fit = (picture_fitting){.on = 1};
    assert(!picture_make_take(0) && picture_make_take(table) && !picture_make_take(table) &&
           table[PICTURE_MAKE] == (picture_place)picture_make);
    for (unsigned i = 0; i < 2; i++) { /* twice in a row */
        assert(!((picture_make_fn)table[PICTURE_MAKE])(&test_picture_thing[0], &order, 0, &made) &&
               made == 101 + i && test_fit.heard.old == 41 && test_fit.heard.size[1] == 1440);
    }
    assert(test_fit_rows(rows, sizeof(rows)) == 4 && strstr(rows, "at=before ") && strstr(rows, "at=after ") &&
           strstr(rows, " images=2560x1440 ") && strstr(rows, " makes=2 failed=0 "));
    /* A making that fails: X4 hears it, the last size stays. */
    test_fit.make = -3;
    order.size[0] = 7;
    assert(((picture_make_fn)table[PICTURE_MAKE])(&test_picture_thing[0], &order, 0, &made) == -3);
    assert(test_fit_rows(rows, sizeof(rows)) == 2 && strstr(rows, "at=failed ") && strstr(rows, " code=-3 ") &&
           strstr(rows, " images=2560x1440 ") && strstr(rows, " makes=3 failed=1 "));
    picture_make_rest(table);
    assert(table[PICTURE_MAKE] == (picture_place)test_fit_make && !picture_make_taken && !picture_fit.on);
}

/* ---- The old images first ---- */

/* A driver as MoltenVK 1.4.1: new images made with old ones handed over leave the surface at 1 x 1. It gives a number out
 * again as soon as it is free, and nothing may be given up twice. */
#define TEST_FIT_CHAIN 41u
static struct {
    int alive[3]; /* TEST_FIT_CHAIN and the two behind it */
    uint32_t surface[2], images[2];
    unsigned gone, fails;
} test_mac;
static void WINAPI test_mac_give_up(picture_handle device, uint64_t chain, picture_info allocator) {
    assert(device == &test_picture_thing[0] && !allocator && chain >= TEST_FIT_CHAIN &&
           test_mac.alive[chain - TEST_FIT_CHAIN]);
    test_mac.alive[chain - TEST_FIT_CHAIN] = 0;
    ++test_mac.gone;
}
static int32_t WINAPI test_mac_make(picture_handle device, const picture_order *order, picture_info allocator,
                                    uint64_t *out) {
    assert(device == &test_picture_thing[0] && !allocator &&
           (!order->old || test_mac.alive[order->old - TEST_FIT_CHAIN]));
    if (test_mac.fails) {
        --test_mac.fails;
        return -3;
    }
    unsigned i = 0;
    while (test_mac.alive[i]) {
        ++i;
        assert(i < 3);
    }
    test_mac.alive[i] = 1;
    *out = TEST_FIT_CHAIN + i;
    memcpy(test_mac.images, order->size, sizeof(test_mac.images));
    memcpy(test_mac.surface, order->size, sizeof(test_mac.surface));
    if (order->old) {
        test_mac.surface[0] = test_mac.surface[1] = 1;
    }
    return 0;
}
static int32_t test_mac_answer(void) {
    return memcmp(test_mac.surface, test_mac.images, sizeof(test_mac.images)) ? PICTURE_SUBOPTIMAL : 0;
}
static int32_t WINAPI test_mac_ask(picture_handle device, uint64_t chain, uint64_t ns, uint64_t semaphore,
                                   uint64_t fence, uint32_t *at) {
    (void)ns;
    assert(device == &test_picture_thing[0] && chain >= TEST_FIT_CHAIN &&
           test_mac.alive[chain - TEST_FIT_CHAIN] && semaphore == 3 && !fence);
    *at = 0;
    return test_mac_answer();
}
static int32_t WINAPI test_mac_show(picture_handle queue, picture_info info) {
    (void)queue;
    (void)info;
    return test_mac_answer();
}
/* X4's building anew with the old images handed over: its own is 0 before the order, and the old ones are given up behind a
 * making that worked. */
static int32_t test_mac_anew(const picture_place *table, uint64_t *held) {
    picture_order order = {.size = {2560, 1440}, .present = 2, .old = *held};
    const uint64_t old = *held;
    *held = 0;
    const int32_t answer =
            ((picture_make_fn)table[PICTURE_MAKE])(&test_picture_thing[0], &order, 0, held);
    if (!answer && old) {
        ((picture_give_up_fn)table[PICTURE_GIVE_UP])(&test_picture_thing[0], old, 0);
    }
    assert(order.old == old); /* X4's own order is not written to */
    return answer;
}
static unsigned test_mac_alive(void) {
    return (unsigned)(test_mac.alive[0] + test_mac.alive[1] + test_mac.alive[2]);
}
static void test_fit_old_first(void) {
    picture_place places[8] = {0};
    picture_place *const table = places - PICTURE_MAKE;
    const picture_calls x4 = {
            .present = test_mac_show, .acquire = test_mac_ask, .give_up = test_mac_give_up}, none = {0};
    uint64_t held = 0;
    uint32_t at;
    assert(picture_old_wanted("", PICTURE_MAKER_APPLE) && !picture_old_wanted("", 0x10de) &&
           !picture_old_wanted("", 0) && picture_old_wanted("1", 0x10de) &&
           !picture_old_wanted("0", PICTURE_MAKER_APPLE) && picture_old_wanted("10", PICTURE_MAKER_APPLE) &&
           !picture_old_wanted("x", 0x1002));
    memset(&test_mac, 0, sizeof(test_mac));
    picture_calls_swap(table, &none, &x4);
    table[PICTURE_MAKE] = (picture_place)test_mac_make;
    /* Without the cure: X4's order as it is, and there the fault. */
    picture_make_take(table);
    assert(!test_mac_anew(table, &held) && !test_mac_answer());
    assert(!test_mac_anew(table, &held) && test_mac.surface[0] == 1 && test_mac.gone == 1 &&
           test_mac_alive() == 1 && !picture_old.firsts);
    picture_make_give_back(table);
    assert(table[PICTURE_MAKE] == (picture_place)test_mac_make);
    /* Before the session's start: the two places alone. Anew twice in a row, and the number comes again. */
    assert(picture_old_take(table) && picture_old.on && !picture_old_take(table));
    assert(table[0] == (picture_place)test_mac_show && table[1] == (picture_place)test_mac_ask);
    for (unsigned i = 1; i <= 2; i++) {
        assert(!test_mac_anew(table, &held) && held == TEST_FIT_CHAIN && !test_mac_answer() && test_mac_alive() == 1);
        assert(test_mac.gone == 1 + i && picture_old.firsts == i && picture_old.swallowed == i &&
               !picture_old.gone);
    }
    /* The session's start takes the rest, and X4's own giving up is still the driver's. */
    picture = (picture_rule){.limit = 200};
    assert(picture_take(table) && picture_own.give_up == test_mac_give_up &&
           test_picture_holds(table, &picture_ours) == 3);
    picture_fit = (picture_fitting){.on = 1};
    picture_make_take(table);
    assert(picture_make_own == test_mac_make);
    /* The window was left and the surface changed behind it: no longer fits; anew, and it fits. */
    test_mac.surface[0] = 7;
    for (unsigned i = 0; i < 3; i++) {
        ++stats.completed;
        picture_calls_at(table).acquire(&test_picture_thing[0], held, UINT64_MAX, 3, 0, &at);
        picture_calls_at(table).present(0, 0);
    }
    assert(picture_fit.state == PICTURE_FIT_NO && picture_fit.pictures == 3);
    assert(!test_mac_anew(table, &held) && test_mac_alive() == 1 && picture.rebuilds == 1);
    picture_calls_at(table).acquire(&test_picture_thing[0], held, UINT64_MAX, 3, 0, &at);
    picture_calls_at(table).present(0, 0);
    assert(picture_fit.state == PICTURE_FIT_YES && picture_fit.pictures == 3);
    /* X4's other road: it gives up first itself, and nothing of that is swallowed. */
    unsigned gone = test_mac.gone;
    const uint64_t swallowed = picture_old.swallowed;
    ((picture_give_up_fn)table[PICTURE_GIVE_UP])(&test_picture_thing[0], held, 0);
    held = 0;
    assert(!test_mac_anew(table, &held) && test_mac.gone == gone + 1 && test_mac_alive() == 1 &&
           picture_old.swallowed == swallowed);
    /* A making that fails: X4 has no images, hears "out of date" and makes them anew; nothing is swallowed later. */
    gone = test_mac.gone;
    test_mac.fails = 2;
    assert(test_mac_anew(table, &held) == -3 && !held && !test_mac_alive() && test_mac.gone == gone + 1 &&
           !picture_old.gone);
    assert(picture_calls_at(table).acquire(&test_picture_thing[0], 0, UINT64_MAX, 3, 0, &at) ==
           PICTURE_OUT_OF_DATE);
    assert(test_mac_anew(table, &held) == -3 && !held);
    assert(!test_mac_anew(table, &held) && held && !test_mac_answer() && test_mac_alive() == 1);
    /* The session ends: the two places stay ours, and X4 makes images between two sessions. */
    picture_make_rest(table);
    picture_give_back(table);
    assert(table[0] == (picture_place)test_mac_show && table[1] == (picture_place)test_mac_ask &&
           table[PICTURE_MAKE] == (picture_place)picture_make &&
           table[PICTURE_GIVE_UP] == (picture_place)picture_let_go);
    assert(!test_mac_anew(table, &held) && !test_mac_answer() && test_mac_alive() == 1);
    /* Taken once more by the same copy; and X4's table filled anew while it runs. */
    assert(picture_take(table) && picture_own.give_up == test_mac_give_up);
    picture_calls_swap(table, &picture_ours, &x4);
    table[PICTURE_MAKE] = (picture_place)test_mac_make;
    picture_look(table);
    assert(test_picture_holds(table, &picture_ours) == 3 && picture_make_own == test_mac_make &&
           table[PICTURE_MAKE] == (picture_place)picture_make);
    assert(!test_mac_anew(table, &held) && !test_mac_answer() && test_mac_alive() == 1);
    picture_old.on = 0;
    picture_make_rest(table);
    picture_give_back(table);
    assert(test_picture_holds(table, &x4) == 3 && table[PICTURE_MAKE] == (picture_place)test_mac_make);
    memset(&picture_old, 0, sizeof(picture_old));
    picture = (picture_rule){.limit = 0};
    picture_takes = 0;
    picture_why = "off";
}
/* A card that is not Apple's: no place of X4's table but the picture wait's three is written, X4's own making runs without us,
 * the driver's answers give no row, and the one row comes at the start. */
static void test_fit_other_card(void) {
    char rows[PICTURE_FIT_KEPT * PICTURE_FIT_ROW];
    picture_place places[8] = {0}, before[8];
    picture_place *const table = places - PICTURE_MAKE;
    const picture_calls x4 = {
            .present = test_mac_show, .acquire = test_mac_ask, .give_up = test_mac_give_up}, none = {0};
    uint64_t held = 0;
    uint32_t at;
    assert(picture_make_wanted("", PICTURE_MAKER_APPLE) && picture_make_wanted("0", PICTURE_MAKER_APPLE) &&
           picture_make_wanted("1", 0x10de) && !picture_make_wanted("", 0x10de) && !picture_make_wanted("0", 0x1002) &&
           !picture_make_wanted("x", 0x8086) && !picture_make_wanted("", 0));
    assert(!strcmp(picture_driver(PICTURE_MAKER_APPLE, 10401), "MoltenVK") &&
           !strcmp(picture_driver(PICTURE_MAKER_APPLE, 26u << 22), "KosmicKrisp") &&
           !strcmp(picture_driver(0x10de, 10401), "NVIDIA"));
    memset(&test_mac, 0, sizeof(test_mac));
    picture_calls_swap(table, &none, &x4);
    table[PICTURE_MAKE] = (picture_place)test_mac_make;
    memcpy(before, places, sizeof(before));
    picture = (picture_rule){.limit = 200};
    picture_make_here = 0;
    picture_card = (picture_card_said){.driver = 7, .maker = 0x10de, .name = "Card (TM) 4"};
    stats.completed = 0;
    assert(picture_take(table));
    picture_make_begin(table, test_fit_see, test_fit_away);
    assert(table[PICTURE_MAKE] == (picture_place)test_mac_make && !picture_make_taken && !picture_fit.on &&
           !strcmp(picture_make_why, "x4"));
    assert(test_fit_rows(rows, sizeof(rows)) == 1 && strstr(rows, "at=card step=0 ") && strstr(rows, " answer=unknown ") &&
           strstr(rows, " maker=10de driver=NVIDIA number=7 card=Card__TM__4 "));
    /* The window is left, the images do not fit, X4 makes them anew with the old ones handed over: all as X4 and its driver do it. */
    test_fit.away = 1;
    assert(!test_mac_anew(table, &held) && !test_mac_anew(table, &held) && test_mac.surface[0] == 1 && test_mac.gone == 1);
    for (unsigned i = 0; i < 400; i++) {
        ++stats.completed;
        picture_calls_at(table).acquire(&test_picture_thing[0], held, UINT64_MAX, 3, 0, &at);
        picture_calls_at(table).present(0, 0);
        picture_look(table);
        picture_fit_look((int64_t)i * 1000);
    }
    assert(!test_fit_rows(rows, sizeof(rows)) && picture_fit.state == PICTURE_FIT_UNKNOWN && !picture_old.firsts &&
           !picture_old.swallowed && table[PICTURE_MAKE] == (picture_place)test_mac_make);
    picture_make_rest(table);
    picture_give_back(table);
    assert(!memcmp(before, places, sizeof(before)));
    picture_card = (picture_card_said){0};
    picture = (picture_rule){.limit = 0};
    picture_takes = 0;
    picture_why = "off";
}
static void test_picture_fit(void) {
    const uint64_t was = stats.completed;
    test_fit_left_window();
    test_fit_making();
    test_fit_old_first();
    test_fit_other_card();
    picture_fit = (picture_fitting){0};
    picture_make_why = "off";
    picture_make_own = 0;
    stats.completed = was;
    printf("picture fit: a card that says 'no longer fits' from the left window on, images made anew twice, a making that fails: "
           "the rows name the step and the pictures; a driver whose surface shrinks to one point when old images are handed over: "
           "right with the old ones first, each given up once, also between two sessions; on another card X4's making is never ours PASS (synthetic)\n");
}
/* X4's own bytes: it asks the surface's size and makes the images by those two places. */
static void test_picture_make_image(void) {
    static const struct {
        unsigned at, size;
    } read[] = {{PICTURE_MAKE_ROOM + 3, 4},  {PICTURE_MAKE_ROOM + 14, 3}, {PICTURE_MAKE_ROOM + 24, 4},
                {PICTURE_MAKE_CALL + 3, 4}, {PICTURE_MAKE_CALL + 20, 3}};
    assert(picture_make_pins());
    for (unsigned i = 0; i < sizeof(read) / sizeof(*read); i++) {
        for (unsigned byte = 0; byte < read[i].size; byte++) {
            unsigned char *const at = X4P(read[i].at) + byte;
            *at ^= 1;
            assert(!picture_make_pins());
            *at ^= 1;
        }
    }
    assert(picture_make_pins());
    printf("picture fit: X4's own bytes where it makes its images, each byte changed once PASS\n");
}
