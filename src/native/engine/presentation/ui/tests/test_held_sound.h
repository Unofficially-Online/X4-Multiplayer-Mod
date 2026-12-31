/* A world that stands is quiet (presentation/ui/held_sound.h): the rule on a made listener and a made sound manager, and the
 * pins and the thread on X4's own bytes (test_held_sound_native_image, called with the image writable). */
static float test_hsound_gain;
static unsigned test_hsound_sets;
static void test_hsound_get(int what, float *value) {
    assert(what == SOUND_GAIN);
    *value = test_hsound_gain;
}
static void test_hsound_set(int what, float value) {
    assert(what == SOUND_GAIN);
    test_hsound_gain = value;
    ++test_hsound_sets;
}
static unsigned char test_hsound_x4[0x100];
static float test_hsound_kept(void) {
    float kept;
    memcpy(&kept, test_hsound_x4 + SOUND_MANAGER_KEPT, 4);
    return kept;
}
/* As X4 does it when its window is left, and on the way back. */
static void test_hsound_leave(void) {
    memcpy(test_hsound_x4 + SOUND_MANAGER_KEPT, &test_hsound_gain, 4);
    test_hsound_gain = 0.0f;
    test_hsound_x4[SOUND_MANAGER_MUTED] = 1;
}
static void test_hsound_return(void) {
    test_hsound_gain = test_hsound_kept();
    test_hsound_x4[SOUND_MANAGER_MUTED] = 0;
}
static uint64_t test_hsound_now, test_hsound_step;
static sound_state test_hsound_seen(void) {
    return (sound_state){.muted = test_hsound_x4[SOUND_MANAGER_MUTED], .kept = test_hsound_kept()};
}
static void test_hsound_run(hsound_rule *r, unsigned ms, int steps) {
    for (unsigned i = 0; i < ms / 30u; i++) {
        test_hsound_now += 30;
        test_hsound_step += steps ? 1 : 0;
        const sound_state x4 = test_hsound_seen();
        hsound_look(r, test_hsound_x4, &x4, test_hsound_step, test_hsound_now);
    }
}
static hsound_rule test_hsound_new(float gain) {
    memset(test_hsound_x4, 0, sizeof(test_hsound_x4));
    test_hsound_x4[SOUND_MANAGER_ON] = 1;
    test_hsound_gain = gain;
    test_hsound_sets = 0;
    return (hsound_rule){.on = 1, .installed = 1, .get = test_hsound_get, .set = test_hsound_set, .level = 1.0f,
                         .step = test_hsound_step, .last = test_hsound_now};
}
static void test_hsound_rule(void) {
    test_hsound_now = 1000000;
    test_hsound_step = 5;
    hsound_rule r = test_hsound_new(0.8f);
    /* A session's start: the world stands until the first step, and is quiet a third of a second on. */
    test_hsound_run(&r, 330, 0);
    assert(test_hsound_gain == 0.0f && r.holds == 1 && !r.backs && r.ours && r.base == 0.8f);
    /* The first step: back to X4's own value within a second, and then X4's listener is left alone. */
    test_hsound_run(&r, 300, 1);
    assert(test_hsound_gain > 0.2f && test_hsound_gain < 0.4f && !r.backs);
    test_hsound_run(&r, 600, 1);
    assert(test_hsound_gain == 0.8f && r.backs == 1 && r.holds == 1);
    test_hsound_run(&r, 1500, 1);
    assert(!r.ours);
    test_hsound_sets = 0;
    test_hsound_run(&r, 3000, 1);
    assert(!test_hsound_sets && test_hsound_gain == 0.8f);
    /* The first steps behind a stand come late: no up and down, but a stand of three seconds is one. */
    test_hsound_run(&r, 2400, 0);
    test_hsound_run(&r, 60, 1);
    assert(!test_hsound_sets && r.holds == 1);
    test_hsound_run(&r, 6000, 1);
    /* A step that comes late is no stand; a value X4 changed since is the one that comes back. */
    test_hsound_run(&r, 600, 0);
    assert(!test_hsound_sets);
    test_hsound_run(&r, 60, 1);
    test_hsound_gain = 0.5f;
    test_hsound_run(&r, 1200, 0);
    assert(test_hsound_gain == 0.0f && r.holds == 2);
    test_hsound_run(&r, 2100, 1);
    assert(test_hsound_gain == 0.5f && !r.ours && r.backs == 2 && r.longest_ms >= 1200);
    test_hsound_run(&r, 1500, 0);
    assert(test_hsound_gain == 0.5f && r.holds == 2);
    test_hsound_run(&r, 1860, 0);
    assert(test_hsound_gain == 0.0f && r.holds == 3);
    test_hsound_run(&r, HSOUND_SETTLE_MS, 1);
    /* Steps again in the middle of the way down: up from there. */
    test_hsound_run(&r, 840, 0);
    assert(test_hsound_gain > 0.0f && test_hsound_gain < 0.5f);
    test_hsound_run(&r, 2100, 1);
    assert(test_hsound_gain == 0.5f && r.holds == 3 && !r.ours);
}
static void test_hsound_x4_mute(void) {
    hsound_rule r = test_hsound_new(0.6f);
    test_hsound_run(&r, 30, 1);
    test_hsound_run(&r, 1200, 0);
    assert(test_hsound_gain == 0.0f && r.ours);
    /* The window is left while the world stands: X4 would keep our 0; its own value stands there at the next look. */
    test_hsound_leave();
    assert(test_hsound_kept() == 0.0f);
    test_hsound_run(&r, 30, 0);
    assert(test_hsound_kept() == 0.6f && r.kept == 1 && test_hsound_gain == 0.0f);
    /* The world goes on behind it: X4's mute stays X4's. */
    test_hsound_run(&r, 3000, 1);
    assert(test_hsound_gain == 0.0f && !r.ours && r.backs == 1);
    test_hsound_return();
    test_hsound_run(&r, 300, 1);
    assert(test_hsound_gain == 0.6f);
    test_hsound_run(&r, HSOUND_SETTLE_MS, 1);
    /* Left before the stand, back in the middle of it: quiet goes on, then X4's value. */
    test_hsound_leave();
    test_hsound_run(&r, 1200, 0);
    assert(r.ours && r.base == 0.6f && test_hsound_gain == 0.0f && test_hsound_kept() == 0.6f);
    test_hsound_return();
    test_hsound_run(&r, 30, 0);
    assert(test_hsound_gain == 0.0f);
    test_hsound_run(&r, 2100, 1);
    assert(test_hsound_gain == 0.6f && !r.ours);
    test_hsound_run(&r, HSOUND_SETTLE_MS, 1);
    /* X4 muted it between our look and our write: our value goes out of the listener again. */
    test_hsound_run(&r, 840, 0);
    test_hsound_leave();
    test_hsound_gain = 0.3f;
    test_hsound_run(&r, 30, 0);
    assert(test_hsound_gain == 0.0f && test_hsound_kept() == 0.6f);
    test_hsound_return();
    test_hsound_run(&r, 2100, 1);
    assert(test_hsound_gain == 0.6f);
    /* X4 mutes it in the very look in which the watch ends: that look writes X4's 0 again and keeps the listener, the next
     * one lets go without a word. */
    test_hsound_run(&r, 1200, 0);
    while (r.level < 1.0f || test_hsound_now + 30 - r.full < HSOUND_WATCH_MS) {
        test_hsound_run(&r, 30, 1);
    }
    assert(r.ours && r.wrote);
    test_hsound_leave();
    test_hsound_run(&r, 30, 1);
    assert(r.ours && !r.wrote && test_hsound_gain == 0.0f && test_hsound_kept() == 0.6f);
    test_hsound_return();
    test_hsound_sets = 0;
    test_hsound_run(&r, 30, 1);
    assert(!r.ours && !test_hsound_sets && test_hsound_gain == 0.6f);
}
static void test_hsound_none(void) {
    /* No sound manager, no sound, no listener: nothing is written, and it is tried again. */
    hsound_rule r = test_hsound_new(0.7f);
    hsound_look(&r, 0, &(sound_state){0}, 1, test_hsound_now += 30);
    assert(!test_hsound_sets && !r.ours);
    r = test_hsound_new(-1.0f);
    test_hsound_run(&r, 900, 0);
    assert(!test_hsound_sets && !r.ours && r.strange == 30);
    test_hsound_gain = 0.7f;
    test_hsound_run(&r, 330, 0);
    assert(test_hsound_gain == 0.0f && r.ours && r.holds == 1);
}
static void test_held_sound(void) {
    const hsound_rule was = hsound;
    char row[512];
    test_hsound_rule();
    test_hsound_x4_mute();
    test_hsound_none();
    hsound = (hsound_rule){.level = 1.0f};
    assert(!hsound_configure(2) && !hsound_configure(-1) && hsound_configure(0) && !hsound.on);
    hsound_arm();
    assert(!hsound.installed && !hsound_thread);
    assert(hsound_configure(1) && hsound.on);
    assert(hsound_status(row, sizeof(row)) && strstr(row, "state=") && strstr(row, " percent=100") && strstr(row, " held=0") &&
           strstr(row, " back=0"));
    hsound.installed = 1;
    assert(hsound_configure(1) && !hsound_configure(0) && hsound.on);
    hsound.installed = 0;
    hsound_restore();
    hsound = was;
    printf("a world that stands is quiet: %u ms without a step, X4's own value back behind it\n", HSOUND_STILL_MS);
}
/* X4's own bytes: each pinned place changed once refuses; armed with a made listener in X4's import slots, quiet by its own
 * thread, given back at the end. */
static void test_held_sound_native_image(void) {
    unsigned char *mute = X4P(SOUND_MUTE), *manager = test_hsound_x4;
    const unsigned at[] = {6, 9, 15, 17, 43, 44, 48, 68, 72, 73, 81, 83};
    int32_t away[2];
    void *slots[2], *was[2], *before;
    sound_get_fn get;
    sound_set_fn set;
    memcpy(&away[0], mute + 50, 4);
    memcpy(&away[1], mute + 75, 4);
    slots[0] = mute + 54 + away[0];
    slots[1] = mute + 79 + away[1];
    DWORD old[2], back;
    for (int i = 0; i < 2; i++) {
        assert(VirtualProtect(slots[i], 8, PAGE_READWRITE, &old[i]));
        memcpy(&was[i], slots[i], 8);
    }
    *(sound_get_fn *)slots[0] = test_hsound_get;
    *(sound_set_fn *)slots[1] = test_hsound_set;
    assert(sound_pins(&get, &set) && get == test_hsound_get && set == test_hsound_set);
    for (unsigned i = 0; i < sizeof(at) / sizeof(*at); i++) {
        mute[at[i]] ^= 1;
        assert(!sound_pins(&get, &set));
        mute[at[i]] ^= 1;
    }
    *(void **)slots[0] = 0;
    assert(!sound_pins(&get, &set)); /* no such import in the running game */
    *(sound_get_fn *)slots[0] = test_hsound_get;

    const hsound_rule rule = hsound;
    memcpy(&before, X4P(SOUND_MANAGER), 8);
    (void)test_hsound_new(0.9f);
    *(void **)X4P(SOUND_MANAGER) = manager;
    hsound = (hsound_rule){.on = 1, .level = 1.0f};
    hsound_arm();
    assert(hsound.installed && hsound_thread);
    for (int i = 0; i < 200 && !hsound.holds; i++) {
        Sleep(10);
    }
    assert(hsound.holds == 1 && test_hsound_gain == 0.0f);
    hsound_restore();
    assert(!hsound.installed && !hsound_thread && test_hsound_gain == 0.9f && !strcmp(hsound_why, "ended"));
    assert(hsound.given == 1 && !hsound.ours);
    hsound = rule;
    *(void **)X4P(SOUND_MANAGER) = before;
    for (int i = 0; i < 2; i++) {
        memcpy(slots[i], &was[i], 8);
        VirtualProtect(slots[i], 8, old[i], &back);
    }
}
