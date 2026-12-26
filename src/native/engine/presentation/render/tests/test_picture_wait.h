/* Picture wait (presentation/render/picture_wait.h): the desktop of 25 December that gave its images back once a second, played
 * on a clock of the test's own, with X4's endless wait and with ours; what must not hold; a desktop slow to show; X4's table. */

/* One step after another for `seconds` on a desktop with `ms` between its gifts, `work` ms each: the steps made. */
static unsigned test_picture_play(picture_rule *r, picture_desk *d, int64_t *now, unsigned seconds, unsigned work,
                                  unsigned *pictures) {
    const int64_t end = *now + 1000 * (int64_t)seconds;
    unsigned steps = 0;
    while (*now < end) {
        const int may = r->limit ? picture_may_wait(r, *now) : 1 << 30;
        *now += work;
        ++steps;
        if (may < 0) {
            picture_none(r, steps);
            continue;
        }
        const int64_t began = *now;
        unsigned wait = d->ms ? picture_desk_image(d, *now) : 0;
        int given = !wait;
        if (wait && (int64_t)wait <= may) {
            *now += wait;
            given = !picture_desk_image(d, *now);
        } else if (wait) {
            *now += may;
        }
        picture_answered(r, *now, (uint64_t)(*now - began) * 1000, given ? 0 : PICTURE_TIMEOUT, steps);
        if (given) {
            picture_was_shown(r, *now, 300);
            ++*pictures;
        }
    }
    return steps;
}
static void test_picture_desktop(void) {
    unsigned pictures = 0;
    int64_t now = 5000000;
    /* X4's own wait: four steps a second, as measured. */
    picture_rule own = {.limit = 0};
    picture_desk desk = {.kind = PICTURE_DESK_IMAGES, .ms = 1000};
    const unsigned red = test_picture_play(&own, &desk, &now, 20, 20, &pictures);
    assert(red >= 78 && red <= 84 && pictures == red);
    /* Ours: one wait of 200 ms, then every step in its own time, and the few pictures that desktop allows. */
    picture_rule ours = {.limit = 200};
    desk = (picture_desk){.kind = PICTURE_DESK_IMAGES, .ms = 1000};
    pictures = 0;
    const unsigned green = test_picture_play(&ours, &desk, &now, 20, 20, &pictures);
    assert(green >= 985 && green <= 1000 && pictures >= 76 && pictures <= 84);
    assert(ours.held && ours.holds == 1 && !ours.flows && ours.longest_ask_us == 200000 && ours.first_step == 5);
    /* The window is seen again: pictures for every step at once, and X4 waits as before. */
    desk = (picture_desk){0};
    pictures = 0;
    const unsigned after = test_picture_play(&ours, &desk, &now, 2, 20, &pictures);
    assert(after == 100 && pictures == 100 && !ours.held && ours.flows == 1 && picture_may_wait(&ours, now) == 200);
    /* The same in a busy game of seven steps a second: a second that gave every frame its image ends it as well. */
    desk = (picture_desk){.kind = PICTURE_DESK_IMAGES, .ms = 1000};
    picture_rule busy = {.limit = 200};
    test_picture_play(&busy, &desk, &now, 10, 140, &pictures);
    assert(busy.held && busy.holds == 1 && !busy.flows);
    desk = (picture_desk){0};
    test_picture_play(&busy, &desk, &now, 3, 140, &pictures);
    assert(!busy.held && busy.holds == 1 && busy.flows == 1);
    /* A screen of 60 Hz and one of 24 Hz, X4 faster than both: never held, every step has its picture. */
    for (unsigned gap = 17; gap <= 42; gap += 25) {
        picture_rule screen = {.limit = 200};
        pictures = 0;
        for (unsigned i = 0; i < 600; i++) {
            now += gap;
            assert(picture_may_wait(&screen, now) == 200);
            picture_answered(&screen, now, gap * 1000, i % 2 ? 0 : PICTURE_SUBOPTIMAL, i);
        }
        assert(!screen.holds && !screen.refused && screen.asked == 600);
    }
    /* An error is X4's to answer: nothing is held. */
    picture_answered(&own, now, 5, -4, 1);
    assert(!own.held && !own.refused);
}
static void test_picture_slow_shows(void) {
    picture_rule r = {.limit = 200};
    int64_t now = 9000000;
    /* One slow show, and slow ones far apart (a load, a moment of the PC's): nothing. */
    for (unsigned i = 0; i < 6; i++, now += PICTURE_STRIKE_MS + 1000) {
        picture_was_shown(&r, now, 900000);
        assert(!r.gap && picture_may_wait(&r, now) == 200);
    }
    /* Three close ones: no picture for a second, then one try; slow again: twice as long, up to eight seconds. */
    const unsigned gaps[] = {1000, 2000, 4000, 8000, 8000};
    for (unsigned i = 0; i < 3; i++, now += 1000) {
        picture_was_shown(&r, now, 1000000);
    }
    assert(r.gap == 1000);
    for (unsigned i = 0; i < 5; i++) {
        assert(r.gap == gaps[i] && picture_may_wait(&r, r.quiet - 1) == -1 && picture_may_wait(&r, r.quiet) == 200);
        now = r.quiet + 1000;
        picture_was_shown(&r, now, 1000000);
    }
    assert(r.quiets == 6);
    /* Quick ones again: after so many it is as before, and the next slow one is a first one. */
    now = r.quiet;
    for (unsigned i = 0; i < PICTURE_FLOW; i++, now += 20) {
        assert(r.gap == 8000);
        picture_was_shown(&r, now, 199000);
    }
    assert(!r.gap && !r.strikes);
    now += 20;
    picture_was_shown(&r, now, 200000);
    assert(!r.gap && r.strikes == 1);
}

/* ---- X4's two calls through ours ---- */

static struct {
    uint64_t ns;
    unsigned asked, shown;
    int32_t answer;
} test_picture_driver;
static int32_t WINAPI test_picture_acquire(void *device, uint64_t chain, uint64_t ns, uint64_t semaphore, uint64_t fence,
                                           uint32_t *at) {
    assert(device == (void *)1 && chain == 2 && semaphore == 3 && !fence && at);
    test_picture_driver.ns = ns;
    ++test_picture_driver.asked;
    if (!test_picture_driver.answer) {
        *at = 7;
    }
    return test_picture_driver.answer;
}
static int32_t WINAPI test_picture_present(void *queue, const void *info) {
    assert(queue == (void *)4 && info == (void *)5);
    ++test_picture_driver.shown;
    return PICTURE_SUBOPTIMAL;
}
static int32_t test_picture_frame(void **table, uint32_t *at) {
    return ((picture_acquire_fn)table[1])((void *)1, 2, UINT64_MAX, 3, 0, at);
}
static void test_picture_calls(void) {
    void *table[2] = {(void *)test_picture_present, (void *)test_picture_acquire}, *empty[2] = {0, 0};
    const uint64_t was = stats.completed;
    char row[640];
    uint32_t at = 0;
    assert(!picture_configure(-1) && !picture_configure(5001) && !picture_configure(0.5) && picture_configure(200));
    assert(!picture_take(0) && !picture_take(empty) && !picture_taken);
    assert(picture_take(table) && picture_taken == table && !picture_take(table));
    assert(table[0] == (void *)picture_show && table[1] == (void *)picture_ask);
    /* X4's UI is loaded anew while the gate runs: the same number again is right and sets nothing back. */
    picture.holds = 5;
    assert(picture_configure(200) && picture.holds == 5 && !picture_configure(100) && picture.limit == 200);
    picture.holds = 0;
    /* Frame generation shows by other calls: the row says so once the steps go on and nobody asks. */
    stats.completed = PICTURE_OTHER_STEPS - 1;
    assert(picture_status(row, sizeof(row)) && strstr(row, "state=off"));
    stats.completed = PICTURE_OTHER_STEPS;
    assert(picture_status(row, sizeof(row)) && strstr(row, "state=other_road"));
    stats.completed = was;
    /* An image: X4's arguments, our limit instead of no end, the driver's answer and image. */
    assert(!test_picture_frame(table, &at) && at == 7 && test_picture_driver.ns == 200000000);
    assert(((picture_present_fn)table[0])((void *)4, (void *)5) == PICTURE_SUBOPTIMAL && test_picture_driver.shown == 1);
    /* None in time: X4 is told so, and the next time it asks without waiting. */
    test_picture_driver.answer = PICTURE_TIMEOUT;
    assert(test_picture_frame(table, &at) == PICTURE_TIMEOUT && picture.held);
    assert(test_picture_frame(table, &at) == PICTURE_TIMEOUT && !test_picture_driver.ns && picture.refused == 2);
    /* The showing is held: the driver is not even asked. */
    picture.gap = 1000;
    picture.quiet = (int64_t)(picture_us() / 1000) + 60000;
    assert(test_picture_frame(table, &at) == PICTURE_NOT_READY && test_picture_driver.asked == 3);
    picture.gap = 0;
    /* X4's table filled anew: taken again; a table that is half ours stays as it is. */
    table[0] = (void *)test_picture_present;
    picture_look(table);
    assert(picture_takes == 1 && table[0] == (void *)test_picture_present);
    table[1] = (void *)test_picture_acquire;
    picture_look(table);
    assert(picture_takes == 2 && table[1] == (void *)picture_ask);
    assert(picture_status(row, sizeof(row)) && strstr(row, "state=off") && strstr(row, "limit_ms=200") &&
           strstr(row, "holds=1") && strstr(row, "takes=2"));
    /* The end: X4's own again, and nothing is written into a table that is not the one we took. */
    picture_give_back(empty);
    assert(!picture_taken && table[0] == (void *)picture_show && !empty[0] && !empty[1]);
    picture_taken = table;
    picture_give_back(table);
    assert(!picture_taken && table[0] == (void *)test_picture_present && table[1] == (void *)test_picture_acquire);
    /* The test's desktop: with the limit off X4 waits for it, as in the report; outside its steps it does nothing. */
    test_picture_driver.answer = 0;
    assert(picture_configure(0) && !picture_desk_configure(3, 60, 0, 9) && !picture_desk_configure(1, 0, 0, 9) &&
           !picture_desk_configure(1, 60, 9, 9) && picture_desk_configure(1, 60, was, was + 1) && picture_take(table));
    for (unsigned i = 0; i < 9; i++) {
        assert(!test_picture_frame(table, &at) && test_picture_driver.ns == UINT64_MAX);
    }
    assert(picture_desk_configure(1, 60, was, was + 1) && !picture_desk_configure(1, 61, was, was + 1) &&
           !picture_desk_configure(2, 60, was, was + 1));
    assert(picture_test_desk.waits == 2 && picture_test_desk.waited_ms >= 60 && picture.longest_ask_us >= 40000);
    stats.completed = was + 1;
    for (unsigned i = 0; i < 9; i++) {
        assert(!test_picture_frame(table, &at));
    }
    assert(picture_test_desk.waits == 2);
    stats.completed = was;
    picture_give_back(table);
    picture = (picture_rule){.limit = 0};
    picture_test_desk = (picture_desk){0};
    picture_takes = 0;
    picture_why = "off";
}
static void test_picture_wait(void) {
    test_picture_desktop();
    test_picture_slow_shows();
    test_picture_calls();
    printf("picture wait: a desktop of one gift a second (4 steps a second with X4's wait, every step in its time with ours), "
           "screens of 24 and 60 Hz, slow shows, X4's table taken, taken again and given back PASS (synthetic)\n");
}
/* X4's own bytes: the frame's end asks and shows by those two places, and sorts 'no image, no error' into its own branch. */
static void test_picture_native_image(void) {
    const unsigned places[] = {0x100ca75u, 0x100cab4u, 0x100cab7u, 0x100cad3u, 0x100cb08u,
                               0x100cb93u, 0x100cba0u, 0x100dbc5u, 0x100dbc8u, 0x100dbd6u};
    assert(picture_pins());
    for (unsigned i = 0; i < sizeof(places) / sizeof(*places); i++) {
        *X4P(places[i]) ^= 1;
        assert(!picture_pins());
        *X4P(places[i]) ^= 1;
    }
    assert(picture_pins());
    printf("picture wait: X4's own bytes round the two calls, each place changed once PASS\n");
}
