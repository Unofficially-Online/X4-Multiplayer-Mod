/* The radar's bars (render_radar/bars.h) on the same fake engine: GetOffset's camera against
 * the radar camera's bank entry keyed by its holomap; 'observe' counts and leaves X4's
 * answer, 'drawn' answers with the bank's entry; another holomap's camera (no radar
 * behaviour) and a camera without that entry keep X4's answer; the site's arming, its check
 * and its restore on the fake image; the status row. */
static rdisp_xf test_bars_asked;
static unsigned test_bars_offset_calls;
static void test_bars_offset(void *camera, float *out, double time, void *holomap) {
    (void)camera;
    (void)holomap;
    assert(time == 123.5);
    ++test_bars_offset_calls;
    test_rd_floats(&test_bars_asked, out);
}
static void test_bars_counters(void) {
    rrbars.calls = rrbars.radar = rrbars.matched = rrbars.replaced = rrbars.unfinite = 0;
    memset(&rrbars.rot, 0, sizeof(rrbars.rot));
    memset(&rrbars.view_turned, 0, sizeof(rrbars.view_turned));
    memset(&rrbars.view_still, 0, sizeof(rrbars.view_still));
    memset(&rrbars.dt, 0, sizeof(rrbars.dt));
    rrbars.rot_max = rrbars.view_max = rrbars.dt_max = rrbars.view_last = rrbars.turn_last = 0;
}
static void test_bars_draw(void) {
    stats.active = 1;
    test_rd_engine();
    test_rd_world(2);
    test_rd_xf(&test_rad_o, 0, -0.6, 0, 800, -1200);
    test_rad_centre[0] = test_rad_centre[1] = test_rad_centre[2] = 0;
    test_rad_radar(0x1000 + TRD_SHIP);
    /* The radar camera's bank: root, its holomap (the drawn camera B, turned 0.05 rad about the
     * vertical from X4's M), zone. */
    rdisp_xf b, m;
    double yb[9], ym[9];
    double wb[3] = {0, 0.05, 0}, wm[3] = {0};
    predict_exp(wb, yb);
    predict_exp(wm, ym);
    test_rad_model(yb, &b);
    test_rad_model(ym, &m);
    test_bars_asked = m;
    unsigned char *table = test_rad_table();
    float f[16];
    unsigned char *keys[3] = {NULL, test_rad_holomap, test_rd_objects[TRD_ZONE]};
    memset(table, 0, RDISP_TABLE_STRIDE);
    *(unsigned char **)table = test_rad_holomap;
    *(uint64_t *)(table + RDISP_TABLE_CAPACITY) = RDISP_TABLE_INLINE;
    *(uint64_t *)(table + RDISP_TABLE_COUNT) = 3;
    test_rad_count = 3;
    for (unsigned i = 0; i < 3; i++) {
        memcpy(table + RDISP_TABLE_ENTRIES + i * RDISP_ENTRY, &keys[i], 8);
        test_rd_floats(&b, f);
        memcpy(test_rad_entry(i), f, 64);
    }
    rrbars.offset_test = test_bars_offset;
    test_bars_counters();
    /* observe: counted, X4's answer stays */
    rrbars.mode = RRBARS_OBSERVE;
    float out[16];
    test_bars_offset_calls = 0;
    rrbars_entry(test_rad_camera, out, 123.5, test_rad_holomap);
    assert(test_bars_offset_calls == 1 && rrbars.calls == 1 && rrbars.radar == 1 && rrbars.matched == 1 &&
           !rrbars.replaced && test_rd_near(out, &m, 1e-5));
    assert(fabs(rdisp_mean(&rrbars.rot) - 0.05) < 1e-4 && rrbars.view_still.n == 1 && !rrbars.view_turned.n &&
           rrbars.dt_max > 1.0);
    /* drawn: the bank's entry */
    rrbars.mode = RRBARS_DRAWN;
    rrbars_entry(test_rad_camera, out, 123.5, test_rad_holomap);
    assert(rrbars.replaced == 1 && test_rd_near(out, &b, 1e-5) && !memcmp(out, test_rad_entry(1), 64));
    /* another holomap (the map menu's: no radar behaviour), a holomap the bank has no entry for,
     * off: X4's answer */
    *(unsigned char **)test_rad_behavior = NULL;
    rrbars_entry(test_rad_camera, out, 123.5, test_rad_holomap);
    assert(rrbars.radar == 2 && rrbars.replaced == 1 && test_rd_near(out, &m, 1e-5));
    *(unsigned char **)test_rad_behavior = X4P(RRADAR_BEHAVIOR_VT);
    memset(table + RDISP_TABLE_ENTRIES + RDISP_ENTRY, 0, 8);
    rrbars_entry(test_rad_camera, out, 123.5, test_rad_holomap);
    assert(rrbars.radar == 3 && rrbars.matched == 2 && rrbars.replaced == 1 && test_rd_near(out, &m, 1e-5));
    memcpy(table + RDISP_TABLE_ENTRIES + RDISP_ENTRY, &keys[1], 8);
    rrbars.mode = RRBARS_OFF;
    rrbars_entry(test_rad_camera, out, 123.5, test_rad_holomap);
    assert(rrbars.calls == 4 && test_rd_near(out, &m, 1e-5));
}

/* The synthetic test supplies its own call. Also check the original call on each
 * mapped image with the same relocation that the installer will see. */
static void test_bars_get_offset_call(void) {
    unsigned char call[5] = {0xe8};
    int32_t rel = X4D(RRBARS_OFFSET, RRBARS_SITE + 5);
    memcpy(call + 1, &rel, sizeof(rel));
    assert(!memcmp(X4P(RRBARS_SITE), call, sizeof(call)));
}

static void test_render_radar_bars(void) {
    const int prior_active = stats.active;
    test_bars_draw();
    /* arming, the site at the first tick, a foreign site, the restore */
    assert(rrbars_mode_of("drawn", 5) == RRBARS_DRAWN && rrbars_mode_of("true", 4) == RRBARS_DRAWN &&
           rrbars_mode_of("observe", 7) == RRBARS_OBSERVE && !rrbars_mode_of("x", 1));
    assert(!rrbars_arm(RRBARS_OBSERVE, 1) && !rrbars_arm(RRBARS_OFF, 0) &&
           rrbars_arm(RRBARS_OBSERVE, 0) && rrbars.armed && rrbars.pending == RRBARS_OBSERVE &&
           !strcmp(rrbars.stage, "pending"));
    /* A UI reload after gate start but before the first gate tick still sees mode=OFF, pending=OBSERVE:
     * accept the same requested mode and refuse any other (matches rradar_arm). */
    assert(rrbars.mode == RRBARS_OFF && rrbars_arm(RRBARS_OBSERVE, 1) && !rrbars_arm(RRBARS_DRAWN, 1));
    unsigned char call[5] = {0xe8};
    int32_t rel = X4D(RRBARS_OFFSET, RRBARS_SITE + 5);
    memcpy(call + 1, &rel, 4);
    memcpy(X4P(RRBARS_SITE), call, 5);
    const int saved_pins = rradar_pins_checked;
    rradar_pins_checked = 1;
    assert(rrbars_check() && rrbars.installed && rrbars.intact && rrbars.mode == RRBARS_OBSERVE &&
           !strcmp(rrbars.stage, "live"));
    assert(X4P(RRBARS_SITE)[0] == 0xe8 && memcmp(X4P(RRBARS_SITE), call, 5) && rrbars.page &&
           rrbars.page[0] == 0xff && rrbars.page[1] == 0x25);
    assert(rrbars_arm(RRBARS_OBSERVE, 1) && !rrbars_arm(RRBARS_DRAWN, 1) && rrbars_check());
    char text[1024];
    assert(rrbars_status(text, sizeof(text)) &&
           strstr(text, "mode=observe armed=1 installed=1 intact=1 stage=live "
                        "calls=4 radar=3 matched=2 replaced=1"));
    rrbars_restore();
    assert(!rrbars.installed && rrbars.restored && !memcmp(X4P(RRBARS_SITE), call, 5) &&
           rrbars.mode == RRBARS_OFF);
    /* After restore (used still 1), a repeat request for the same mode still succeeds while a different mode fails. */
    assert(rrbars_arm(RRBARS_OBSERVE, 1) && !rrbars_arm(RRBARS_DRAWN, 1));
    rrbars.armed = 0;
    assert(rrbars_arm(RRBARS_DRAWN, 0) && rrbars_check() && rrbars.installed && rrbars.mode == RRBARS_DRAWN);
    X4P(RRBARS_SITE)[1] ^= 1;
    assert(!rrbars_check() && !rrbars.intact && rrbars.mode == RRBARS_OFF &&
           !strcmp(rrbars.stage, "site_changed") && rrbars.failures == 1);
    X4P(RRBARS_SITE)[1] ^= 1;
    rrbars_restore();
    assert(!memcmp(X4P(RRBARS_SITE), call, 5));
    /* a site that is not the call: refused, nothing written */
    rrbars.armed = 0;
    rrbars.failures = 0;
    memset(X4P(RRBARS_SITE), 0x90, 5);
    assert(rrbars_arm(RRBARS_OBSERVE, 0) && !rrbars_check() && !rrbars.installed &&
           !strcmp(rrbars.stage, "pins"));
    rradar_pins_checked = saved_pins;
    rrbars.armed = 0;
    rrbars.failures = 0;
    rrbars.stage = "off";
    rrbars.offset_test = NULL;
    rrbars.mode = RRBARS_OFF;
    test_bars_counters();
    memset(X4P(RRBARS_SITE), 0, 5);
    stats.active = prior_active;
    puts("render radar bars: X4's GetOffset camera of a radar holomap against its "
         "bank entry (observe counts, drawn answers the bank's), other holomaps untouched, "
         "the site armed, checked and restored tests PASS");
}
