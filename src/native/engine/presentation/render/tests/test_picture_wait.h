/* Picture wait (presentation/render/picture_wait.h): the desktop of 25 December that gave its images back once a second, played
 * on a clock of the test's own, with X4's endless wait and with ours; what must not hold; a desktop slow to show; X4's table. */

/* One step after another for `seconds` on a desktop with `ms` between its gifts, `work` ms each: the steps made. */
static unsigned test_picture_play(picture_rule *r, picture_desk *d, int64_t *now, unsigned seconds,
                                  unsigned work, unsigned *pictures) {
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
    assert(ours.held && ours.holds == 1 && !ours.flows && ours.longest_ask_us == 200000 &&
           ours.first_step == 5);
    /* The window is seen again: pictures for every step at once, and X4 waits as before. */
    desk = (picture_desk){0};
    pictures = 0;
    const unsigned after = test_picture_play(&ours, &desk, &now, 2, 20, &pictures);
    assert(after == 100 && pictures == 100 && !ours.held && ours.flows == 1 &&
           picture_may_wait(&ours, now) == 200);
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
        assert(r.gap == gaps[i] && picture_may_wait(&r, r.quiet - 1) == -1 &&
               picture_may_wait(&r, r.quiet) == 200);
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

/* The desktop of 26 December: a new set of images takes four pictures, then it no longer fits (`answer`) for good;
 * while the window is hidden the images come back once a second and giving the old set up takes a second. */
typedef struct {
    int hidden, always; /* never fits; `always` also while it is seen */
    int32_t answer;
    unsigned asked, shown;
    int stale, anew;
    int64_t next;
    unsigned rebuilds;
} test_picture_set;
/* The steps made in `seconds`, `work` ms each. */
static unsigned test_picture_sets(picture_rule *r, test_picture_set *s, int64_t *now, unsigned seconds,
                                  unsigned work) {
    const int64_t end = *now + 1000 * (int64_t)seconds;
    unsigned steps = 0;
    while (*now < end) {
        *now += work;
        ++steps;
        if (s->anew) {
            const unsigned ms = s->hidden ? 1000 : 1;
            s->anew = s->stale = 0;
            s->asked = s->shown = 0;
            ++s->rebuilds;
            *now += ms;
            picture_rebuilt(r, *now, ms * 1000);
        }
        const int may = r->limit ? picture_may_wait(r, *now) : 1 << 30;
        if (may < 0) {
            picture_none(r, steps);
            continue;
        }
        if (*now >= s->next) {
            s->asked = 0;
            s->next = *now + 1000;
        }
        const int64_t began = *now, wait = s->hidden && s->asked >= 4 ? s->next - *now : 0;
        const int given = wait <= may;
        *now += given ? wait : may;
        s->asked = wait && given ? 1 : s->asked + 1;
        picture_answered(r, *now, (uint64_t)(*now - began) * 1000, given ? 0 : PICTURE_TIMEOUT, steps);
        if (!given) {
            continue;
        }
        picture_was_shown(r, *now, 300);
        s->stale |= ++s->shown >= 4 && (s->hidden || s->always);
        s->anew = picture_heard(r, *now, s->stale ? s->answer : 0) != 0;
    }
    return steps;
}
static void test_picture_unfit(void) {
    int64_t now = 7000000;
    /* X4's own way: a second of standing still every fourth step, as in the report. */
    picture_rule own = {.limit = 0};
    test_picture_set set = {.hidden = 1, .answer = PICTURE_SUBOPTIMAL};
    const unsigned red = test_picture_sets(&own, &set, &now, 20, 20);
    assert(red >= 70 && red <= 80 && set.rebuilds >= 17 && set.rebuilds <= 20 && !own.kept);
    /* Ours: X4 hears nothing of it while nobody sees the window. One wait of 200 ms, no building anew. */
    picture_rule ours = {.limit = 200};
    set = (test_picture_set){.hidden = 1, .answer = PICTURE_SUBOPTIMAL};
    const unsigned green = test_picture_sets(&ours, &set, &now, 20, 20);
    assert(green >= 985 && !set.rebuilds && ours.unfits == 1 && ours.kept >= 60 && !ours.told && ours.held);
    /* Seen again: pictures at once, and after two good seconds X4 hears it and builds anew, once and quickly. */
    set.hidden = 0;
    test_picture_sets(&ours, &set, &now, 2, 20);
    assert(!ours.held && !set.rebuilds);
    test_picture_sets(&ours, &set, &now, 3, 20);
    assert(set.rebuilds == 1 && ours.told == 1 && ours.rebuilds == 1 && !ours.slow_rebuilds && !ours.gap &&
           !ours.unfit);
    /* Hidden and seen again soon after: that was the hiding, X4 hears it once more. */
    set.hidden = 1;
    test_picture_sets(&ours, &set, &now, 5, 20);
    set.hidden = 0;
    test_picture_sets(&ours, &set, &now, 5, 20);
    assert(set.rebuilds == 2 && ours.told == 2 && ours.vains == 1 && !ours.vain && !ours.slow_rebuilds);
    /* A desktop nothing ever fits: X4 builds anew once; it did not help, so X4 hears it no more. */
    picture_rule never = {.limit = 200};
    set = (test_picture_set){.always = 1, .answer = PICTURE_SUBOPTIMAL};
    assert(test_picture_sets(&never, &set, &now, 100, 20) >= 4990 && set.rebuilds == 1 && never.vain);
    /* Until X4 builds anew for a reason of its own. */
    picture_rebuilt(&never, now, 1000);
    assert(!never.vain && !never.unfit && !never.let_at);
    /* "Out of date" X4 hears at once: a slow building anew, then no picture for 1, 2, 4, 8 s. */
    picture_rule late = {.limit = 200};
    set = (test_picture_set){.hidden = 1, .answer = PICTURE_OUT_OF_DATE};
    assert(test_picture_sets(&late, &set, &now, 20, 20) >= 740 && set.rebuilds >= 3 && set.rebuilds <= 5);
    assert(late.slow_rebuilds == set.rebuilds && late.out_of_date >= set.rebuilds &&
           late.longest_rebuild_us == 1000000);
    set.hidden = 0;
    test_picture_sets(&late, &set, &now, 10, 20);
    assert(!late.gap && picture_may_wait(&late, now) == 200);
}

/* ---- X4's calls through ours ---- */

static struct {
    uint64_t ns;
    unsigned asked, shown, let_go;
    int32_t answer;
} test_picture_driver;
static uint64_t test_picture_thing[4]; /* what stands for the driver's device, queue, picture and allocator */
static int32_t WINAPI test_picture_acquire(picture_handle device, uint64_t chain, uint64_t ns,
                                           uint64_t semaphore, uint64_t fence, uint32_t *at) {
    assert(device == &test_picture_thing[0] && chain == 2 && semaphore == 3 && !fence && at);
    test_picture_driver.ns = ns;
    ++test_picture_driver.asked;
    if (!test_picture_driver.answer) {
        *at = 7;
    }
    return test_picture_driver.answer;
}
static int32_t WINAPI test_picture_present(picture_handle queue, picture_info info) {
    assert(queue == &test_picture_thing[1] && info == &test_picture_thing[2]);
    ++test_picture_driver.shown;
    return PICTURE_SUBOPTIMAL;
}
static void WINAPI test_picture_destroy(picture_handle device, uint64_t chain, picture_info allocator) {
    assert(device == &test_picture_thing[0] && chain == 2 && allocator == &test_picture_thing[3]);
    ++test_picture_driver.let_go;
}
static const picture_calls test_picture_x4 = {
        .present = test_picture_present, .acquire = test_picture_acquire, .give_up = test_picture_destroy};
static int32_t test_picture_frame(const picture_place *table, uint32_t *at) {
    return picture_calls_at(table).acquire(&test_picture_thing[0], 2, UINT64_MAX, 3, 0, at);
}
static int32_t test_picture_shown(const picture_place *table) {
    return picture_calls_at(table).present(&test_picture_thing[1], &test_picture_thing[2]);
}
/* How many of the table's three calls are these. */
static int test_picture_holds(const picture_place *table, const picture_calls *calls) {
    const picture_calls held = picture_calls_at(table);
    return picture_calls_alike(&held, calls);
}
static void test_picture_calls(void) {
    static const picture_calls none = {0};
    picture_place places[6] = {0}, nothing[6] = {0};
    picture_place *const table = places - PICTURE_GIVE_UP, *const empty = nothing - PICTURE_GIVE_UP;
    picture_calls_swap(table, &none, &test_picture_x4);
    const uint64_t was = stats.completed;
    char row[1024];
    uint32_t at = 0;
    assert(!picture_configure(-1) && !picture_configure(5001) && !picture_configure(0.5) &&
           picture_configure(200));
    assert(!picture_take(0) && !picture_take(empty) && !picture_taken);
    assert(picture_take(table) && picture_taken == table && !picture_take(table));
    assert(test_picture_holds(table, &picture_ours) == 3 && !places[1] && !places[2] && !places[3]);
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
    assert(!test_picture_shown(table) && test_picture_driver.shown == 1 && picture.kept == 1);
    picture_calls_at(table).give_up(&test_picture_thing[0], 2, &test_picture_thing[3]);
    assert(test_picture_driver.let_go == 1 && picture.rebuilds == 1 && !picture.slow_rebuilds &&
           !picture.unfit);
    /* None in time: X4 is told so, and the next time it asks without waiting. */
    test_picture_driver.answer = PICTURE_TIMEOUT;
    assert(test_picture_frame(table, &at) == PICTURE_TIMEOUT && picture.held);
    assert(test_picture_frame(table, &at) == PICTURE_TIMEOUT && !test_picture_driver.ns &&
           picture.refused == 2);
    /* The showing is held: the driver is not even asked. */
    picture.gap = 1000;
    picture.quiet = (int64_t)(picture_us() / 1000) + 60000;
    assert(test_picture_frame(table, &at) == PICTURE_NOT_READY && test_picture_driver.asked == 3);
    picture.gap = 0;
    /* X4's table filled anew: taken again; a table that is half ours stays as it is. */
    picture_calls half = picture_ours;
    half.present = test_picture_present;
    picture_calls_swap(table, &picture_ours, &half);
    picture_look(table);
    assert(picture_takes == 1 && test_picture_holds(table, &half) == 3);
    half.acquire = test_picture_acquire;
    picture_calls_swap(table, &picture_ours, &half);
    picture_look(table);
    assert(picture_takes == 1 && test_picture_holds(table, &half) == 3);
    picture_calls_swap(table, &picture_ours, &test_picture_x4);
    picture_look(table);
    assert(picture_takes == 2 && test_picture_holds(table, &picture_ours) == 3);
    assert(picture_status(row, sizeof(row)) && strstr(row, "state=off") && strstr(row, "limit_ms=200") &&
           strstr(row, "holds=1") && strstr(row, "kept=1") && strstr(row, "rebuilds=1") &&
           strstr(row, "takes=2"));
    /* The end: X4's own again, and nothing is written into a table that is not the one we took. */
    picture_give_back(empty);
    assert(!picture_taken && test_picture_holds(table, &picture_ours) == 3 && !empty[0] && !empty[1]);
    picture_taken = table;
    picture_give_back(table);
    assert(!picture_taken && test_picture_holds(table, &test_picture_x4) == 3);
    /* The test's desktop: with the limit off X4 waits for it, as in the report; outside its steps it does nothing. */
    test_picture_driver.answer = 0;
    assert(picture_configure(0) && !picture_desk_configure(3, 60, 0, 9) &&
           !picture_desk_configure(1, 0, 0, 9) && !picture_desk_configure(1, 60, 9, 9) &&
           picture_desk_configure(1, 60, was, was + 1) && picture_take(table));
    for (unsigned i = 0; i < 9; i++) {
        assert(!test_picture_frame(table, &at) && test_picture_driver.ns == UINT64_MAX);
    }
    assert(test_picture_shown(table) == PICTURE_SUBOPTIMAL); /* limit off: X4's own way */
    assert(picture_desk_configure(1, 60, was, was + 1) && !picture_desk_configure(1, 61, was, was + 1) &&
           !picture_desk_configure(2, 60, was, was + 1));
    assert(picture_test_desk.waits == 2 && picture_test_desk.waited_ms >= 60 &&
           picture.longest_ask_us >= 40000);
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
    test_picture_unfit();
    test_picture_calls();
    printf("picture wait: a desktop of one gift a second (4 steps a second with X4's wait, every step in its time with ours), "
           "screens of 24 and 60 Hz, slow shows, images that no longer fit (a second every fourth step with X4's way, none "
           "with ours), X4's table taken, taken again and given back PASS (synthetic)\n");
}
/* X4's own bytes: the frame's end asks and shows by those two places, and sorts 'no image, no error' into its own branch. */
static void test_picture_native_image(void) {
    assert(picture_pins());
    for (unsigned i = 0; i < PICTURE_PINS; i++) {
        for (unsigned byte = 0; byte < picture_pin[i].size; byte++) {
            unsigned char *const at = X4P(picture_pin[i].at) + byte;
            *at ^= 1;
            assert(!picture_pins());
            *at ^= 1;
        }
    }
    assert(picture_pins());
    printf("picture wait: X4's own bytes round the three calls, each byte changed once PASS\n");
}
