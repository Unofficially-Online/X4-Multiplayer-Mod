/* Frame generation rests while the window is left (presentation/render/framegen_left.h): the rule and the byte, on a made
 * object. test_framegen_native_image reads the real X4.exe (either build): the pins, and the window as X4 sees it. */
static unsigned char *test_framegen_x4(int fresh) {
    static unsigned char *object[2];
    if (!object[fresh]) {
        object[fresh] = calloc(1, FRAMEGEN_OFF + 16);
        assert(object[fresh]);
    }
    memset(object[fresh], 0, FRAMEGEN_OFF + 16);
    object[fresh][FRAMEGEN_ON] = object[fresh][FRAMEGEN_HEARD] = 1;
    return object[fresh];
}
static void test_framegen_step(framegen_rule *r, unsigned char *object, int left, uint64_t step) {
    framegen_hold(r, object, framegen_wanted(r, left, step));
}
static void test_framegen_rule(void) {
    unsigned char *x4 = test_framegen_x4(0), *again = test_framegen_x4(1);
    framegen_rule r = {.on = 1, .installed = 1};
    /* The window in front: X4's object is as X4 left it. */
    test_framegen_step(&r, x4, 0, 10);
    assert(!x4[FRAMEGEN_OFF] && !r.holds && !r.frames && !r.lefts);
    /* Left: set in the very first frame, and once only. */
    test_framegen_step(&r, x4, 1, 11);
    assert(x4[FRAMEGEN_OFF] == 1 && r.held && r.lefts == 1 && r.first_step == 11 && r.unheard == 1);
    x4[FRAMEGEN_HEARD] = 0;
    test_framegen_step(&r, x4, 1, 12);
    assert(r.holds == 1 && r.frames == 2 && r.made == 2 && r.unheard == 1);
    /* Back: not in the first frames, X4 makes its images anew there. */
    for (unsigned i = 1; i < FRAMEGEN_BACK; i++) {
        test_framegen_step(&r, x4, 0, 12 + i);
        assert(x4[FRAMEGEN_OFF] == 1);
    }
    assert(r.last_step == 13 && !r.gives);
    test_framegen_step(&r, x4, 0, 80);
    assert(!x4[FRAMEGEN_OFF] && !r.held && r.gives == 1 && r.backs == r.lefts);
    /* Away, back for a moment, away again: held all the time, and the wait begins anew. */
    test_framegen_step(&r, x4, 1, 90);
    test_framegen_step(&r, x4, 0, 91);
    test_framegen_step(&r, x4, 1, 92);
    assert(r.holds == 2 && r.lefts == 3 && r.back == FRAMEGEN_BACK && x4[FRAMEGEN_OFF]);
    /* X4 made its object anew meanwhile, or has none for a while: the one there is gets the byte. */
    test_framegen_step(&r, 0, 1, 93);
    assert(!r.held && r.holds == 2);
    test_framegen_step(&r, again, 1, 94);
    assert(again[FRAMEGEN_OFF] == 1 && r.held && r.holds == 3);
    /* A byte the session before has left set, the window in front long since: brought right at once. */
    framegen_hold(&r, again, 0);
    assert(!again[FRAMEGEN_OFF] && r.gives == 2);
    /* Frame generation off: held as well (X4 may switch it on in the same frame), counted apart. */
    x4 = test_framegen_x4(0);
    x4[FRAMEGEN_ON] = 0;
    r = (framegen_rule){.on = 1, .installed = 1};
    test_framegen_step(&r, x4, 1, 1);
    assert(x4[FRAMEGEN_OFF] == 1 && r.frames == 1 && !r.made && !r.unheard);
}
static void test_framegen_left(void) {
    const framegen_rule was = framegen;
    char row[512];
    test_framegen_rule();
    framegen = (framegen_rule){0};
    assert(!framegen_configure(2) && !framegen_configure(-1) && framegen_configure(0) && !framegen.on);
    framegen_frame();
    assert(!framegen.frames && !framegen.lefts); /* not installed: nothing is read */
    assert(framegen_configure(1) && framegen.on);
    assert(framegen_status(row, sizeof(row)) && strstr(row, "state=") && strstr(row, " held=0") &&
           strstr(row, " lefts=0") && strstr(row, " width=0"));
    /* The same again while it runs is right, another word is not. */
    framegen.installed = 1;
    assert(framegen_configure(1) && !framegen_configure(0) && framegen.on);
    framegen.installed = 0;
    framegen_restore();
    framegen = was;
    printf("frame generation behind a left window: set in the first frame, given back %u frames after the return\n",
           FRAMEGEN_BACK);
}
/* On X4's own bytes: every pinned place changed once refuses; what the two ways to leave the window say; armed, held and
 * undone together with the window's part. Called with the image writable (test_minimize_native_image). */
static void test_framegen_native_image(void) {
    unsigned char *read = X4P(FRAMEGEN_READ), *active = X4P(FRAMEGEN_ACTIVE_SITE), *on = X4P(0xfae4eau);
    unsigned char *other[] = {read, read + 3, read + 27, read + 30, on, on + 2, active + 3, active + 9, active + 19, active + 21};
    unsigned char *hidden = X4P(MINIMIZE_HIDDEN), *front = X4P(FRAMEGEN_ACTIVE), *mode = X4P(LEAVE_SCREEN_MODE);
    unsigned char *place = X4P(FRAMEGEN_PLACE), *x4 = test_framegen_x4(0), *none = 0, kept[8], bytes[6];
    const framegen_rule was = framegen;
    const uint64_t step = stats.completed;
    assert(framegen_pins());
    for (unsigned i = 0; i < sizeof(other) / sizeof(*other); i++) {
        *other[i] ^= 1;
        assert(!framegen_pins());
        *other[i] ^= 1;
    }
    assert(framegen_pins());
    memcpy(kept, place, 8);
    memcpy(bytes, mode, 4);
    bytes[4] = *hidden;
    bytes[5] = *front;
    memcpy(mode, &(int32_t){2}, 4); /* full screen, the active window */
    *hidden = 0;
    *front = 1;
    assert(!framegen_window_left());
    *front = 0;
    assert(framegen_window_left()); /* left */
    memcpy(mode, &(int32_t){1}, 4);
    assert(!framegen_window_left()); /* a window without a frame behind another one is still seen */
    *hidden = 1;
    assert(framegen_window_left()); /* minimized */
    /* The whole way: armed, the first frame behind the loss, the end of a session while the window is away (the byte stays),
     * the next session: back meanwhile, the byte right after its frames; the end of that one with the window in front. */
    memcpy(place, &x4, 8);
    framegen = (framegen_rule){.on = 1};
    framegen_arm();
    assert(framegen.installed);
    framegen_frame();
    assert(x4[FRAMEGEN_OFF] == 1 && framegen.held && framegen.made == 1);
    framegen_restore();
    assert(x4[FRAMEGEN_OFF] == 1 && !framegen.installed && !framegen.back && !framegen.gives);
    framegen_frame();
    assert(framegen.frames == 1); /* no session: nothing is done */
    *hidden = 0;
    framegen = (framegen_rule){.on = 1};
    framegen_arm();
    assert(framegen.installed && framegen.back == FRAMEGEN_BACK);
    for (unsigned i = 1; i < FRAMEGEN_BACK; i++) {
        framegen_frame();
        assert(x4[FRAMEGEN_OFF] == 1);
    }
    framegen_frame();
    assert(!x4[FRAMEGEN_OFF] && framegen.gives == 1 && !framegen.lefts);
    *hidden = 1;
    framegen_frame();
    *hidden = 0;
    framegen_frame();
    assert(x4[FRAMEGEN_OFF] == 1);
    framegen_restore();
    assert(!x4[FRAMEGEN_OFF] && !framegen.installed && framegen.gives == 2);
    *hidden = 1;
    /* No object of X4's yet. */
    memcpy(place, &none, 8);
    framegen_arm();
    framegen_frame();
    assert(framegen.installed && framegen.lefts == 2 && !framegen.held);
    framegen_restore();
    read[0] ^= 1;
    framegen_arm();
    assert(!framegen.installed && !strcmp(framegen_why, "pins"));
    read[0] ^= 1;
    memcpy(place, kept, 8);
    memcpy(mode, bytes, 4);
    *hidden = bytes[4];
    *front = bytes[5];
    stats.completed = step;
    framegen = was;
    framegen_why = "off";
}
