/* A stand-in site and flag exercise an ordinary stop. Track a request on each pass,
 * preserve the pending reload, and refuse an unexpected branch. The on-foot image test
 * checks the pins. Only a live game can demonstrate a reload. */
static void test_ui_reload_hold(void) {
    static unsigned char site[16];
    static volatile unsigned char flag;
    uint64_t v = UIRH_ORIGINAL, now = 0;
    char row[128];
    const int armed = uirh_armed, patched = uirh_patched, held = uirh_held;
    unsigned char *const site_was = uirh_site;
    const volatile unsigned char *const flag_was = uirh_flag;
    const uint64_t first = uirh_first_tick, passes = uirh_passes;
    const char *const why = uirh_why;
    memcpy(site + 1, &v, 8);
    flag = 0;
    uirh_site = site + 1;
    uirh_flag = &flag;
    uirh_patched = 0;
    uirh_held = 0;
    uirh_first_tick = 0;
    uirh_passes = 0;
    uirh_why = "-";
    /* not armed: a pass is nothing */
    uirh_armed = 0;
    assert(uirh_pass(40) && !uirh_patched);
    memcpy(&now, site + 1, 8);
    assert(now == UIRH_ORIGINAL);
    /* armed: the first pass puts the jump in; nothing asked for yet */
    uirh_armed = 1;
    assert(uirh_pass(41) && uirh_patched && !uirh_held);
    memcpy(&now, site + 1, 8);
    assert(now == UIRH_PATCHED && site[1] == 0xeb && site[2] == 0x0e);
    assert(uirh_pass(42) && !uirh_held && !uirh_passes);
    /* a reload asked for at 50: noted, the flag stays X4's */
    flag = 1;
    assert(uirh_pass(50) && uirh_held && uirh_first_tick == 50 && uirh_pass(51) && uirh_passes == 2 &&
           uirh_first_tick == 50 && flag == 1);
    assert(uirh_status(row, sizeof(row)) && !strcmp(row, " reload_hold=1:1:1:50:2"));
    /* the site changed under the hold: the pass fails, the restore refuses and keeps the mark */
    site[3] ^= 1;
    assert(!uirh_pass(52) && !strcmp(uirh_why, "reload_hold_lost") && !uirh_uninstall() && uirh_patched);
    site[3] ^= 1;
    /* the stop: X4's bytes again, its flag still set for its own next frame */
    assert(uirh_uninstall() && !uirh_patched && uirh_uninstall());
    memcpy(&now, site + 1, 8);
    assert(now == UIRH_ORIGINAL && flag == 1);
    /* other bytes at the site: no hold, the pass fails */
    site[1] ^= 1;
    uirh_why = "-";
    assert(!uirh_pass(60) && !uirh_patched && !strcmp(uirh_why, "reload_hold_install"));
    site[1] ^= 1;
    uirh_armed = armed;
    uirh_patched = patched;
    uirh_held = held;
    uirh_site = site_was;
    uirh_flag = flag_was;
    uirh_first_tick = first;
    uirh_passes = passes;
    uirh_why = why;
    puts("ui reload hold: the jump in at the first pass and out at the stop, a held reload noted "
         "and X4's flag kept, a changed site refused PASS");
}

/* A late leave can cancel one held request. A subsequent reload belongs to the game. */
static void test_ui_reload_late_leave(volatile unsigned char *pending) {
    char row[160];
    /* asked after the restore (the bytes back, X4's next frame not yet run): dropped at once */
    uirh_leave = 0;
    uirh_dropped = 0;
    uirh_dropped_since = 0;
    uirh_held = 0;
    uirh_first_tick = 0;
    uirh_passes = 0;
    assert(uirh_pass(7000) && uirh_patched);
    *pending = 1;
    assert(uirh_pass(7001));
    assert(uirh_uninstall() && !uirh_patched && *pending == 1 && !uirh_dropped);
    assert(uirh_leave_now(row, sizeof(row)) && *pending == 0 && uirh_dropped &&
           !strcmp(row, "leave=1 held=1 dropped=1 held_since=7001 passes=1"));
    /* nothing held: the leave touches nothing (a reload asked after the restore is X4's) */
    uirh_leave = 0;
    uirh_dropped = 0;
    uirh_held = 0;
    uirh_first_tick = 0;
    uirh_passes = 0;
    assert(uirh_pass(8000) && uirh_patched);
    assert(uirh_leave_now(row, sizeof(row)) &&
           !strcmp(row, "leave=1 held=0 dropped=0 held_since=0 passes=0"));
    assert(uirh_uninstall() && !uirh_patched);
    *pending = 1;
    assert(uirh_leave_now(row, sizeof(row)) && *pending == 1 && !uirh_dropped);
}

/* A resync requests the drop before the stop, then reads the result after the restore. */
static void test_ui_reload_leave(void) {
    static unsigned char site[16];
    static volatile unsigned char flag;
    uint64_t v = UIRH_ORIGINAL, now = 0;
    char row[160];
    const int armed = uirh_armed, patched = uirh_patched, held = uirh_held, leave = uirh_leave,
              dropped = uirh_dropped;
    unsigned char *const site_was = uirh_site;
    const volatile unsigned char *const flag_was = uirh_flag;
    const uint64_t first = uirh_first_tick, passes = uirh_passes, since = uirh_dropped_since;
    const char *const why = uirh_why;
    memcpy(site + 1, &v, 8);
    flag = 0;
    uirh_site = site + 1;
    uirh_flag = &flag;
    uirh_patched = 0;
    uirh_held = 0;
    uirh_first_tick = 0;
    uirh_passes = 0;
    uirh_why = "-";
    uirh_leave = 0;
    uirh_dropped = 0;
    uirh_dropped_since = 0;
    uirh_armed = 1;
    /* asked before the stop: held since 5002, dropped at the restore */
    assert(uirh_pass(5001) && uirh_patched);
    flag = 1;
    assert(uirh_pass(5002) && uirh_pass(5003) && uirh_first_tick == 5002);
    assert(uirh_leave_now(row, sizeof(row)) &&
           !strcmp(row, "leave=1 held=1 dropped=0 held_since=5002 passes=2") && flag == 1);
    assert(uirh_uninstall() && !uirh_patched && flag == 0 && uirh_dropped && uirh_dropped_since == 5002);
    memcpy(&now, site + 1, 8);
    assert(now == UIRH_ORIGINAL);
    assert(uirh_leave_now(row, sizeof(row)) &&
           !strcmp(row, "leave=1 held=1 dropped=1 held_since=5002 passes=2"));
    test_ui_reload_late_leave(&flag);
    uirh_armed = armed;
    uirh_patched = patched;
    uirh_held = held;
    uirh_site = site_was;
    uirh_flag = flag_was;
    uirh_first_tick = first;
    uirh_passes = passes;
    uirh_why = why;
    uirh_leave = leave;
    uirh_dropped = dropped;
    uirh_dropped_since = since;
    puts("ui reload leave: drop before or after restore, retain held tick, preserve later reload PASS");
}

/* The probe's scripts start again behind a step (X4 loaded its menus anew): the calls that arm once
 * answer yes when they are armed, keep what they have noted, and refuse as before when they are not. */
static double test_ui_reload_number(lua_State *state, int index) {
    (void)state;
    (void)index;
    return option_input; /* core/tests/test_options.h */
}
static int test_ui_reload_call(int (*method)(lua_State *), double input) {
    option_input = input;
    option_result = -1;
    return method(NULL) == 1 && option_result == input;
}
static void test_ui_reload_starts_again(void) {
    double (*const number_was)(lua_State *, int) = p_lua_tonumber;
    void (*const push_was)(lua_State *, double) = p_lua_pushnumber;
    const DWORD thread = ui_thread;
    const uint64_t issued = stats.issued, dispatches = (uint64_t)cvo_ended_dispatches;
    const unsigned mask = pjoin_slotk_mask;
    const int missions = mpp_armed, waypoint = amw_installed, discovery = ofd_installed;
    const int owner = cvo_armed, ends = cvo_ends_on, ended = cvo_ended;
    p_lua_tonumber = test_ui_reload_number;
    p_lua_pushnumber = option_push;
    ui_thread = GetCurrentThreadId();
    stats.issued = 2;
    mpp_armed = cvo_armed = 1;
    amw_installed = ofd_installed = cvo_ends_on = 0;
    pjoin_slotk_mask = 0;
    assert(!test_ui_reload_call(lua_mpp_waypoint, 1) && !test_ui_reload_call(lua_mpp_discovery, 1) &&
           !test_ui_reload_call(lua_pilot_join_slotk_words, 5) && !cvo_ends_arm() && !cvo_ends_on);
    amw_installed = ofd_installed = cvo_ends_on = 1;
    pjoin_slotk_mask = 5;
    cvo_ended = 3;
    assert(test_ui_reload_call(lua_mpp_waypoint, 1) && test_ui_reload_call(lua_mpp_discovery, 1) &&
           test_ui_reload_call(lua_pilot_join_slotk_words, 5) &&
           !test_ui_reload_call(lua_pilot_join_slotk_words, 6) && pjoin_slotk_mask == 5 && cvo_ends_arm() &&
           cvo_ended == 3 && (uint64_t)cvo_ended_dispatches == dispatches);
    mpp_armed = missions;
    amw_installed = waypoint;
    ofd_installed = discovery;
    pjoin_slotk_mask = mask;
    cvo_armed = owner;
    cvo_ends_on = ends;
    cvo_ended = ended;
    stats.issued = issued;
    ui_thread = thread;
    p_lua_tonumber = number_was;
    p_lua_pushnumber = push_was;
    puts("ui reload behind a step: calls armed already say yes and keep their notes, others refuse PASS");
}

/* The scripts' second start, in the load: the hold goes in then, so a reload asked for in the common wait
 * is held before the first pass. In the start menu, and at another site, nothing goes in. */
static void test_ui_reload_wait(void) {
    static unsigned char site[16];
    static volatile unsigned char flag;
    const uint64_t v = UIRH_ORIGINAL, first = uirh_first_tick, passes = uirh_passes, test = uirh_test_tick;
    const int armed = uirh_armed, patched = uirh_patched, held = uirh_held;
    const int mode = boot_mode, phase = boot_phase, active = stats.active;
    unsigned char *const site_was = uirh_site;
    const volatile unsigned char *const flag_was = uirh_flag;
    const char *const why = uirh_why;
    uint64_t now = 0;
    memcpy(site + 1, &v, 8);
    flag = 0;
    uirh_site = site + 1;
    uirh_flag = &flag;
    uirh_armed = boot_mode = 1;
    uirh_patched = uirh_held = boot_phase = 0;
    uirh_passes = uirh_test_tick = 0;
    stats.active = 1;
    assert(uirh_arm() && !uirh_patched); /* the start menu */
    boot_phase = 1;
    stats.active = 0;
    assert(uirh_arm() && !uirh_patched); /* no session: the last one's phase counts for nothing */
    stats.active = 1;
    site[1] ^= 1;
    assert(!uirh_arm() && !uirh_patched && !strcmp(uirh_why, "reload_hold_install"));
    site[1] ^= 1;
    uirh_test_tick = 1; /* the test's own reload in the wait */
    assert(uirh_arm() && uirh_patched && flag == 1 && uirh_arm());
    memcpy(&now, site + 1, 8);
    assert(now == UIRH_PATCHED);
    assert(uirh_pass(1) && uirh_held && uirh_first_tick == 1 && flag == 1);
    assert(uirh_uninstall() && !uirh_patched);
    boot_mode = mode;
    boot_phase = phase;
    stats.active = active;
    uirh_armed = armed;
    uirh_patched = patched;
    uirh_held = held;
    uirh_site = site_was;
    uirh_flag = flag_was;
    uirh_first_tick = first;
    uirh_passes = passes;
    uirh_test_tick = test;
    uirh_why = why;
    puts("ui reload wait: held from the scripts' start in the load on, not in the start menu PASS");
}
