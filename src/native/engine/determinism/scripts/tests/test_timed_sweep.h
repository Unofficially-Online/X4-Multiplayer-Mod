/* determinism/scripts/timed_sweep.h: a due sweep in a client's own scope is skipped (on) or made and rowed (observe); the
 * simulation's sweeps go into an order-free hash; a sweep not due is X4's at once. */
static double test_tsw_now_value;
static int test_tsw_scope_value = -1;
static unsigned test_tsw_calls;
static double *test_tsw_now(void) {
    return &test_tsw_now_value;
}
static int test_tsw_scope(void) {
    return test_tsw_scope_value;
}
static void test_tsw_original(void *list) { /* X4's sweep as far as the hook sees it: due -> next = now + 5 */
    double next;
    memcpy(&next, (unsigned char *)list + TSW_NEXT, 8);
    ++test_tsw_calls;
    if (next <= test_tsw_now_value) {
        next = test_tsw_now_value + 5.0;
        memcpy((unsigned char *)list + TSW_NEXT, &next, 8);
    }
}
static void test_tsw_set(unsigned char *list, double next) {
    memcpy(list + TSW_NEXT, &next, 8);
}
static void test_timed_sweep(void) {
    double *(*saved_now)(void) = animc_now;
    const uint64_t saved_issued = stats.issued;
    if (!InterlockedCompareExchange(&tsw_lock_ready, 0, 0)) {
        InitializeCriticalSection(&tsw_lock);
        InterlockedExchange(&tsw_lock_ready, 1);
    }
    animc_now = test_tsw_now;
    tsw_original_test = test_tsw_original;
    tsw_scope_test = test_tsw_scope;
    tsw_sim = tsw_local = tsw_passed = tsw_rows = 0;
    tsw_hash = 0;
    memset((void *)tsw_by, 0, sizeof(tsw_by));
    unsigned char a[0x80], b[0x80];
    memset(a, 0, sizeof(a));
    memset(b, 0, sizeof(b));
    /* on: the simulation's due sweep is X4's and hashed; a sweep not due passes; the render's due sweep is skipped */
    tsw_mode = TSW_ON;
    stats.issued = 100;
    test_tsw_now_value = 10.0;
    test_tsw_set(a, 9.0);
    test_tsw_set(b, 30.0);
    tsw_dispatch(a);
    assert(test_tsw_calls == 1 && tsw_sim == 1 && tsw_hash != 0);
    double next;
    memcpy(&next, a + TSW_NEXT, 8);
    assert(next == 15.0);
    tsw_dispatch(b);
    assert(test_tsw_calls == 2 && tsw_passed == 1 && tsw_sim == 1);
    test_tsw_set(b, 10.0);
    test_tsw_scope_value = TSW_BY_RENDER;
    tsw_dispatch(b);
    assert(test_tsw_calls == 2 && tsw_local == 1 && tsw_by[TSW_BY_RENDER] == 1 && tsw_rows == 0);
    memcpy(&next, b + TSW_NEXT, 8);
    assert(next == 10.0); /* still due: the simulation's next read sweeps it */
    test_tsw_scope_value = -1;
    const uint64_t h1 = (uint64_t)tsw_hash;
    tsw_dispatch(b);
    assert(test_tsw_calls == 3 && tsw_sim == 2);
    /* the hash is the same whatever the order of one step's sweeps */
    const uint64_t both = (uint64_t)tsw_hash;
    tsw_hash = 0;
    test_tsw_set(a, 10.0);
    test_tsw_set(b, 10.0);
    tsw_dispatch(b);
    tsw_dispatch(a);
    assert((uint64_t)tsw_hash == both && h1 != both);
    /* observe: the render's due sweep is made and rowed */
    tsw_mode = TSW_OBSERVE;
    test_tsw_scope_value = TSW_BY_UI;
    test_tsw_now_value = 20.0;
    test_tsw_set(a, 20.0);
    tsw_dispatch(a);
    assert(test_tsw_calls == 6 && tsw_by[TSW_BY_UI] == 1 && tsw_rows == 1);
    char row[256];
    assert(tsw_row_text(0, row, sizeof(row)) && strstr(row, "scope=ui swept=1") &&
           strstr(row, "after=25.000000"));
    assert(tsw_status(row, sizeof(row)) && strstr(row, "mode=observe") && strstr(row, "by=1/0/1/0/0/0/0"));
    /* a helper of the save (x4/save_lanes): its read leaves a due sweep to the simulation */
    const DWORD saved_ui = ui_thread, saved_main = main_thread;
    ui_thread = main_thread = 0;
    tsw_scope_test = NULL;
    tsw_mode = TSW_ON;
    test_tsw_set(b, 20.0);
    const uint64_t before = (uint64_t)tsw_hash;
    tsw_saver = 1;
    tsw_dispatch(b);
    memcpy(&next, b + TSW_NEXT, 8);
    assert(test_tsw_calls == 6 && tsw_by[TSW_BY_MAIN] == 1 && (uint64_t)tsw_hash == before && next == 20.0);
    tsw_saver = 0;
    tsw_dispatch(b);
    assert(test_tsw_calls == 7 && tsw_by[TSW_BY_MAIN] == 1 && (uint64_t)tsw_hash != before);
    ui_thread = saved_ui;
    main_thread = saved_main;
    animc_now = saved_now;
    tsw_original_test = NULL;
    tsw_mode = TSW_OFF;
    stats.issued = saved_issued;
    printf("timed sweep: a due sweep in a client's own scope skipped (on) or made and rowed (observe), a save's helper's skipped too, the simulation's hashed order-free, one not due passed PASS\n");
}
static void test_timed_sweep_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    assert(tsw_pins() && X4P(TSW_ENTRY)[0x28] == 0xe8); /* the TLS init call between the two pinned parts */
    {
        int32_t rel = 0;
        const unsigned char *site = X4P(0xa20a6cu); /* 0xa20a50's first call: the sweep */
        assert(site[0] == 0xe8);
        memcpy(&rel, site + 1, 4);
        assert(X4REL(0xa20a6cu + 5u, rel) == TSW_ENTRY);
    }
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image timed sweep verified (the entry's head, its due compare, a reader's call of it)\n");
}
/* presentation/render/display_clock.h: the frame's display time, monotonic and bounded, given to a named draw for its call only. */
static double test_dclk_now, test_dclk_s;
static double *test_dclk_now_fn(void) {
    return &test_dclk_now;
}
static double test_dclk_offset(void) {
    return test_dclk_s;
}
static void test_dclk_frame(uint64_t tick, double t, double s) {
    stats.issued = tick;
    test_dclk_now = t;
    test_dclk_s = s;
    dclk_frame_enter();
}
static void test_display_clock(void) {
    double *(*saved_now)(void) = animc_now;
    const uint64_t saved_issued = stats.issued;
    const DWORD saved_ui = ui_thread;
    animc_now = test_dclk_now_fn;
    dclk_offset_test = test_dclk_offset;
    dclk_mode = 1;
    dclk_step_t = -1.0;
    dclk_last = -1.0;
    dclk_frames = dclk_moved = dclk_still = dclk_back = dclk_clamped = 0;
    memset(dclk_calls, 0, sizeof(dclk_calls));
    memset(dclk_given, 0, sizeof(dclk_given));
    const double dt = 1.0 / 30.0;
    test_dclk_frame(10, 100.0, 0);
    assert(dclk_frame_d == 100.0 && dclk_dt == 0); /* the first: no extrapolation */
    test_dclk_frame(11, 100.0 + dt, 0);
    assert(dclk_frame_d == 100.0 + dt && dclk_moved == 1); /* a step: dt measured */
    test_dclk_frame(11, 100.0 + dt, 0.5);
    assert(fabs(dclk_frame_d - (100.0 + 1.5 * dt)) < 1e-12 && dclk_moved == 2); /* a render-only frame */
    test_dclk_frame(11, 100.0 + dt, 0.4);
    assert(dclk_back == 1 && dclk_still == 1 &&
           fabs(dclk_frame_d - (100.0 + 1.5 * dt)) < 1e-12); /* never back */
    test_dclk_frame(11, 100.0 + dt, 1.0);
    assert(fabs(dclk_frame_d - (100.0 + 2 * dt)) < 1e-12 && dclk_moved == 3);
    test_dclk_frame(11, 100.0 + dt, 1.0);
    assert(dclk_still == 2); /* a stall rests at the next step's time */
    test_dclk_frame(12, 100.0 + 2 * dt, 0);
    assert(fabs(dclk_frame_d - (100.0 + 2 * dt)) < 1e-12 && dclk_back == 1); /* its step frame: no jump */
    test_dclk_frame(13, 100.0 + 2 * dt, 0.7);
    assert(dclk_dt == 0 && dclk_frame_d == 100.0 + 2 * dt); /* paused: the step moved no time */
    test_dclk_frame(14, 50.0, 0.5);
    assert(dclk_frame_d == 50.0 && dclk_dt == 0 && dclk_back == 1); /* a jump back (a load): again */
    /* a named draw's call: given the display time inside slot 10 on the drawing thread, put back after */
    test_dclk_frame(15, 50.0 + dt, 0);
    test_dclk_frame(15, 50.0 + dt, 0.5);
    ui_thread = GetCurrentThreadId();
    InterlockedExchange(&render_rng_in_slot, 1);
    double *slot = NULL, saved = 0;
    assert(dclk_enter_call(DCLK_GLOW, &slot, &saved) && fabs(test_dclk_now - (50.0 + 1.5 * dt)) < 1e-12 &&
           saved == 50.0 + dt);
    dclk_leave_call(slot, saved);
    assert(test_dclk_now == 50.0 + dt && dclk_given[DCLK_GLOW] == 1);
    InterlockedExchange(&render_rng_in_slot, 0);
    assert(!dclk_enter_call(DCLK_EFFECT, &slot, &saved) &&
           dclk_calls[DCLK_EFFECT] == 1); /* outside slot 10 */
    dclk_frame_leave();
    InterlockedExchange(&render_rng_in_slot, 1);
    assert(!dclk_enter_call(DCLK_EFFECT, &slot, &saved)); /* no frame */
    InterlockedExchange(&render_rng_in_slot, 0);
    /* 'interpolate' (the default motion): the world between the last two steps, offsets -1..0, still monotonic */
    {
        const uint64_t moved = dclk_moved, back = dclk_back;
        test_dclk_frame(20, 200.0, -1);
        assert(dclk_frame_d == 200.0);
        test_dclk_frame(21, 200.0 + dt, -1);
        assert(fabs(dclk_frame_d - 200.0) < 1e-12);
        test_dclk_frame(21, 200.0 + dt, -0.5);
        assert(fabs(dclk_frame_d - (200.0 + 0.5 * dt)) < 1e-12 && dclk_moved == moved + 1);
        test_dclk_frame(22, 200.0 + 2 * dt, -1);
        assert(fabs(dclk_frame_d - (200.0 + dt)) < 1e-12 && dclk_moved == moved + 2 && dclk_back == back);
    }
    /* never back: a lower offset, and a thread time a little behind the last step's, are held at the last frame's time */
    {
        test_dclk_frame(30, 300.0, -1);
        test_dclk_frame(31, 300.0 + dt, -0.2);
        const double held = dclk_frame_d, back = (double)dclk_back;
        test_dclk_frame(31, 300.0 + dt, -0.6);
        assert(dclk_frame_d == held && dclk_back == back + 1);
        test_dclk_frame(31, 300.0 + dt - 0.001, 0);
        assert(dclk_frame_d >= held && dclk_step_t == 300.0 + dt);
        test_dclk_frame(32, 300.0 + 2 * dt, -1);
        assert(dclk_frame_d >= held);
    }
    char row[512];
    assert(dclk_status(row, sizeof(row)) && strstr(row, "mode=on") && strstr(row, "glow=1/1"));
    animc_now = saved_now;
    dclk_offset_test = NULL;
    dclk_mode = 0;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    printf("display clock: the frame's display time monotonic and bounded (steps, render-only frames, a stall, a pause, a load), given to a named draw for its call only PASS\n");
}
/* presentation/render/display_clock.h stage 3: at BeginThreadedRenderFrame's sync the main thread's game time becomes the drawn
 * half's display time and the render delta its advance; dclk_main_restore puts X4's values back. */
static int test_dclk_main(void) {
    return 1;
}
static void test_dclk_sync(void) {
    test_dclk_now = 10.0;
} /* SyncThreadGameTime: the global time */
static void test_display_clock_main(void) {
    unsigned char *prior = image;
    unsigned char *region = VirtualAlloc(NULL, 0x6c00000, MEM_RESERVE, PAGE_NOACCESS);
    assert(region);
    assert(VirtualAlloc(region + (DCLK_RENDER_DELTA & ~0xfffu), 0x1000, MEM_COMMIT, PAGE_READWRITE));
    assert(VirtualAlloc(region + (DCLK_LIST_INDEX & ~0xfffu), 0x1000, MEM_COMMIT, PAGE_READWRITE));
    image = region;
    double *(*saved_now)(void) = animc_now;
    animc_now = test_dclk_now_fn;
    dclk_main_test = test_dclk_main;
    dclk_sync_test = test_dclk_sync;
    dclk_mode = 1;
    dclk_main_last = -1.0;
    dclk_half_frame[0] = dclk_half_frame[1] = 0;
    dclk_main_draws = dclk_main_given = dclk_main_x4_zero = dclk_main_our_zero = dclk_main_restored = 0;
    int idx = 0;
    float x4 = 0.0f, got;
    memcpy(X4P(DCLK_LIST_INDEX), &idx, 4);
    memcpy(X4P(DCLK_RENDER_DELTA), &x4, 4);
    dclk_begin_sync();
    assert(test_dclk_now == 10.0 && !dclk_main_set); /* no half yet */
    dclk_half_d[0] = 10.02;
    dclk_half_frame[0] = 1;
    dclk_begin_sync();
    assert(test_dclk_now == 10.02 && dclk_main_set);
    memcpy(&got, X4P(DCLK_RENDER_DELTA), 4);
    assert(got == 0.0f); /* the first: X4's delta */
    dclk_main_restore();
    assert(test_dclk_now == 10.0 && !dclk_main_set);
    dclk_half_d[0] = 10.035;
    dclk_half_frame[0] = 2;
    dclk_begin_sync();
    memcpy(&got, X4P(DCLK_RENDER_DELTA), 4);
    assert(test_dclk_now == 10.035 && fabsf(got - 0.015f) < 1e-6f); /* its advance */
    dclk_main_restore();
    memcpy(&got, X4P(DCLK_RENDER_DELTA), 4);
    assert(got == 0.0f && test_dclk_now == 10.0 && dclk_main_restored == 2);
    dclk_half_d[0] = 50.0;
    dclk_begin_sync();
    assert(test_dclk_now == 10.0 && !dclk_main_set); /* a half far from the time: left */
    dclk_main_restore();
    assert(dclk_main_restored == 2);
    dclk_mode = 0;
    dclk_main_test = NULL;
    dclk_sync_test = NULL;
    animc_now = saved_now;
    image = prior;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("display clock main thread: the drawn half's display time and its advance from BeginThreadedRenderFrame's sync to the restore PASS\n");
}
static void test_display_clock_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    {
        const unsigned char *at = X4P(DCLK_SYNC_SITE);
        int32_t rel = 0;
        assert(at[0] == 0xe8);
        memcpy(&rel, at + 1, 4);
        assert(X4REL(DCLK_SYNC_SITE + 5u, rel) == DCLK_SYNC_FN);
    }
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image display clock verified (BeginThreadedRenderFrame's call of SyncThreadGameTime)\n");
}
