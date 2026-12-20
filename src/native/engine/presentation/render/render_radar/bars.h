/* The direction from a camera to the holomap's origin, in the camera's own axes (unit; 0 when
 * the camera sits on it). */
static int rrbars_view_dir(const rdisp_xf *c, double out[3]) {
    double n = 0;
    for (unsigned j = 0; j < 3; j++) {
        out[j] = -(c->t[0] * c->r[3 * j] + c->t[1] * c->r[3 * j + 1] + c->t[2] * c->r[3 * j + 2]);
        n += out[j] * out[j];
    }
    if (!(n > 1e-12)) {
        return 0;
    }
    n = sqrt(n);
    for (unsigned j = 0; j < 3; j++) {
        out[j] /= n;
    }
    return 1;
}
/* The bank entry keyed by `holomap` in the radar camera's table of the read index: its 64
 * bytes. */
static int rrbars_bank_entry(unsigned char *camera, unsigned char *holomap, float out[16]) {
    unsigned bank = 2;
    unsigned char *entries = NULL, *anchor = NULL;
    uint64_t count = 0;
    unsigned char bytes[RDISP_CHAIN_MAX * RDISP_ENTRY];
    if (!rrbars_published(&bank) || bank > 1 || !rdisp_table_of(camera, bank, &entries, &count, &anchor) ||
        !sample_read(entries, bytes, (size_t)count * RDISP_ENTRY)) {
        return 0;
    }
    for (unsigned i = 1; i < count; i++) {
        if (rdisp_entry_key(bytes, i) == holomap) {
            rdisp_entry_pose(bytes, i, out);
            return 1;
        }
    }
    return 0;
}
/* The turn render_radar wrote into this camera's bank in this slot 10 call (rad; 0 when it
 * wrote none). */
static double rrbars_turn_now(const unsigned char *camera) {
    for (unsigned n = 0; rradar_open && n < rradar_camera_count; n++) {
        if (rradar_cameras[n].camera == camera) {
            return rradar_d_last;
        }
    }
    return 0.0;
}

/* Record the discrepancy and optionally answer with the camera used for this draw. */
static void rrbars_adjust(unsigned char *camera, float *out, unsigned char *holomap, LONG mode) {
    ++rrbars.calls;
    unsigned char *controller = NULL, *map = NULL, *behavior = NULL;
    if (!sample_read(camera + RRADAR_CONTROLLER, &controller, 8) ||
        rradar_vt(controller) != RRADAR_CONTROLLER_VT || !sample_read(controller + RRADAR_HOLOMAP, &map, 8) ||
        map != holomap || !sample_read(map + RRADAR_BEHAVIOR, &behavior, 8) ||
        rradar_vt(behavior) != RRADAR_BEHAVIOR_VT) {
        return;
    }
    ++rrbars.radar;
    float entry[16], asked[16];
    if (!rrbars_bank_entry(camera, holomap, entry)) {
        return;
    }
    ++rrbars.matched;
    memcpy(asked, out, 64);
    if (!rdisp_finite(entry) || !rdisp_finite(asked)) {
        ++rrbars.unfinite;
        return;
    }
    rdisp_xf m, b;
    rdisp_xf_from(asked, &m);
    rdisp_xf_from(entry, &b);
    const double rot = rradar_angle(m.r, b.r);
    double vm[3], vb[3], view = 0.0, d[3];
    if (rrbars_view_dir(&m, vm) && rrbars_view_dir(&b, vb)) {
        double dot = vm[0] * vb[0] + vm[1] * vb[1] + vm[2] * vb[2];
        if (dot > 1.0) {
            dot = 1.0;
        }
        if (dot < -1.0) {
            dot = -1.0;
        }
        view = acos(dot);
    }
    for (unsigned j = 0; j < 3; j++) {
        d[j] = m.t[j] - b.t[j];
    }
    const double dt = rdisp_norm3(d), turn = rrbars_turn_now(camera);

    rrbars_record(rot, view, dt, turn);
    if (mode == RRBARS_DRAWN) {
        memcpy(out, entry, 64);
        ++rrbars.replaced;
    }
}
static int rrbars_mode_of(const char *text, size_t length) {
    if (!text) {
        return RRBARS_OFF;
    }
    if ((length == 5 && !memcmp(text, "drawn", 5)) || (length == 4 && !memcmp(text, "true", 4))) {
        return RRBARS_DRAWN;
    }
    if (length == 7 && !memcmp(text, "observe", 7)) {
        return RRBARS_OBSERVE;
    }
    return RRBARS_OFF;
}
static LONG rrbars_armed_mode;
/* gate.render_radar_bars(mode): before the start (the site goes in at the gate's first tick,
 * after render_radar's pins); afterwards the same value only. */
static int rrbars_arm(int mode, int started) {
    if (mode != RRBARS_OBSERVE && mode != RRBARS_DRAWN) {
        return 0;
    }
    if (started) {
        if (!rrbars.armed) {
            return 0;
        }
        const LONG live = rrbars.mode;
        return live == mode || (live == RRBARS_OFF && rrbars_armed_mode == mode);
    }
    rrbars_armed_mode = mode;
    rrbars.armed = 1;
    InterlockedExchange(&rrbars.pending, mode);
    rrbars.stage = "pending";
    return 1;
}
/* Every gate tick (from rradar_check): the first one puts the site in; later a site no longer
 * ours ends the module. */
static int rrbars_check(void) {
    if (!rrbars.armed) {
        return 1;
    }
    const LONG pending = InterlockedExchange(&rrbars.pending, 0);
    if (pending && !rrbars.installed) {
        return rrbars_install(pending);
    }
    if (rrbars.installed && rrbars.intact && rrbars_site_changed()) {
        rrbars.intact = 0;
        InterlockedExchange(&rrbars.mode, RRBARS_OFF);
        return rrbars_fail("site_changed");
    }
    return 1;
}
/* The stop: X4's call back; the page stays (a render may be in it). */
static void rrbars_restore(void) {
    InterlockedExchange(&rrbars.pending, 0);
    if (!rrbars.installed) {
        return;
    }
    InterlockedExchange(&rrbars.mode, RRBARS_OFF);
    if (!rrbars_remove()) {
        rrbars.stage = "restore_foreign";
        rrbars.intact = 0;
        return;
    }
    rrbars.installed = 0;
    rrbars.restored = 1;
    rrbars.stage = "restored";
}
