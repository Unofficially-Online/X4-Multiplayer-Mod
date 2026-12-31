/* Display transforms between two steps (presentation/render/render_display.h): pose arithmetic, the display offset,
 * arming, the step's sample and the slot 10 swaps on fake engine memory through the real render RNG split
 * wrapper (extrapolate and interpolate, the camera bank following the camera and a displaced own ship, a
 * predictor's own swap and the override, stale, snapped and re-identified objects, foreign writes failing
 * closed, an exception unwinding, nesting), status and rows; with X4.exe the pins and the layouts they hold. */
enum {
    TRD_SHIP,
    TRD_ZONE,
    TRD_SECTOR,
    TRD_OTHER,
    TRD_STATION,
    TRD_ELSEWHERE,
    TRD_COUNT
};
#define TRD_BANK 1u
static __declspec(align(16)) unsigned char test_rd_universe[0x400], test_rd_camera[0x900],
        test_rd_objects[TRD_COUNT][0x200];
static __declspec(align(16)) unsigned char test_rd_blocks[TRD_COUNT][RDISP_BLOCK_BYTES],
        test_rd_predicted[RDISP_BLOCK_BYTES];
static unsigned char *test_rd_children[8];
static rdisp_xf test_rd_c, test_rd_s, test_rd_z, test_rd_q, test_rd_o;
/* What the fake slot 10 saw. */
static unsigned char *test_rd_seen_block[TRD_COUNT];
static float test_rd_seen_pose[TRD_COUNT][16], test_rd_seen_entries[4][16];
static int test_rd_foreign_block, test_rd_foreign_entry, test_rd_throw,
        test_rd_switch; /* test_rd_switch: X4 rebuilds the player camera's bank in slot 10 */
static void test_rd_switch_view(void);
static unsigned test_rd_calls;
static unsigned char *test_rd_vc(unsigned which) {
    return test_rd_objects[which] + RDISP_VC + TRD_BANK * RDISP_VC_STRIDE;
}
static int test_rd_is_a(void *object, int cls) {
    return cls == RDISP_ZONE_CLASS && object == test_rd_objects[TRD_ZONE];
}
static void test_rd_rot(int axis, double angle, double r[9]) {
    double w[3] = {0, 0, 0};
    w[axis] = angle;
    predict_exp(w, r);
}
static void test_rd_xf(rdisp_xf *x, int axis, double angle, double tx, double ty, double tz) {
    test_rd_rot(axis, angle, x->r);
    x->t[0] = tx;
    x->t[1] = ty;
    x->t[2] = tz;
}
static void test_rd_floats(const rdisp_xf *x, float f[16]) {
    for (unsigned i = 0; i < 4; i++) {
        f[4 * i + 3] = 7.0f + (float)i;
    }
    rdisp_xf_to(x, f);
}
static int test_rd_near(const float *f, const rdisp_xf *x, double tolerance) {
    float g[16];
    test_rd_floats(x, g);
    for (unsigned i = 0; i < 16; i++) {
        if (fabs((double)f[i] - (double)g[i]) > tolerance * (1.0 + fabs((double)g[i]))) {
            return 0;
        }
    }
    return 1;
}
static float *test_rd_entry(unsigned i) {
    return (float *)(test_rd_camera + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE + RDISP_TABLE_ENTRIES +
                     i * RDISP_ENTRY + RDISP_ENTRY_POSE);
}
/* The world at step n: the own ship (the camera's anchor) and another ship move, a station stands, the camera turns in the ship. */
static void test_rd_poses(double n, rdisp_xf *c, rdisp_xf *s, rdisp_xf *o) {
    test_rd_xf(c, 1, 0.02 * n, 0, 1.5, 3);
    test_rd_xf(s, 2, 0.01 * n, 100 + 30 * n, 0, 50);
    test_rd_xf(o, 1, 0.05 * n, 500 + 20 * n, 10 * n, 0);
}
static void test_rd_world(double n) {
    test_rd_poses(n, &test_rd_c, &test_rd_s, &test_rd_o);
    test_rd_xf(&test_rd_z, 0, 0.3, 1000, 2000, 3000);
    test_rd_xf(&test_rd_q, 2, 0, 1e5, 0, 0);
    float f[16];
    test_rd_floats(&test_rd_s, f);
    memcpy(test_rd_blocks[TRD_SHIP], f, 64);
    test_rd_floats(&test_rd_o, f);
    memcpy(test_rd_blocks[TRD_OTHER], f, 64);
    test_rd_floats(&test_rd_z, f);
    memcpy(test_rd_blocks[TRD_ZONE], f, 64);
    /* The view bank as the refill writes it: root, anchor, its parents. */
    unsigned char *table = test_rd_camera + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE;
    rdisp_xf m[4];
    m[1] = test_rd_c;
    rdisp_compose(&m[1], &test_rd_s, &m[2]);
    rdisp_compose(&m[2], &test_rd_z, &m[3]);
    rdisp_compose(&m[3], &test_rd_q, &m[0]);
    unsigned char *keys[4] = {NULL, test_rd_objects[TRD_SHIP], test_rd_objects[TRD_ZONE],
                              test_rd_objects[TRD_SECTOR]};
    for (unsigned i = 0; i < 4; i++) {
        memcpy(table + RDISP_TABLE_ENTRIES + i * RDISP_ENTRY, &keys[i], 8);
        test_rd_floats(&m[i], f);
        memcpy(test_rd_entry(i), f, 64);
    }
}
static void test_rd_engine(void) {
    memset(test_rd_universe, 0, sizeof(test_rd_universe));
    memset(test_rd_camera, 0, sizeof(test_rd_camera));
    memset(test_rd_objects, 0, sizeof(test_rd_objects));
    memset(test_rd_blocks, 0, sizeof(test_rd_blocks));
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = test_rd_universe;
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = test_rd_camera;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = TRD_BANK;
    unsigned char *table = test_rd_camera + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE;
    *(unsigned char **)table = test_rd_objects[TRD_SHIP];
    *(uint64_t *)(table + RDISP_TABLE_CAPACITY) = RDISP_TABLE_INLINE;
    *(uint64_t *)(table + RDISP_TABLE_COUNT) = 4;
    unsigned char *parents[TRD_COUNT] = {
            test_rd_objects[TRD_ZONE], test_rd_objects[TRD_SECTOR], NULL,
            test_rd_objects[TRD_ZONE], test_rd_objects[TRD_ZONE],   test_rd_objects[TRD_SECTOR]};
    for (unsigned i = 0; i < TRD_COUNT; i++) {
        *(uint64_t *)(test_rd_objects[i] + RDISP_ID) = 0x1000 + i;
        *(unsigned char **)test_rd_vc(i) = parents[i];
        *(unsigned char **)(test_rd_vc(i) + RDISP_VC_BLOCK) = test_rd_blocks[i];
    }
    float f[16];
    rdisp_xf station;
    test_rd_xf(&station, 0, 0.7, -400, 0, 90);
    test_rd_floats(&station, f);
    memcpy(test_rd_blocks[TRD_STATION], f, 64);
    memcpy(test_rd_blocks[TRD_ELSEWHERE], f, 64);
    memcpy(test_rd_blocks[TRD_SECTOR], f, 64);
    for (unsigned i = 0; i < TRD_COUNT; i++) {
        memset(test_rd_blocks[i] + 0x40, 0x5a,
               RDISP_BLOCK_BYTES - 0x40); /* scale and velocity: copied as they are */
    }
    unsigned order[4] = {TRD_SHIP, TRD_OTHER, TRD_STATION, TRD_ELSEWHERE};
    for (unsigned i = 0; i < 4; i++) {
        test_rd_children[i] = test_rd_objects[order[i]];
    }
    unsigned char **children = (unsigned char **)(test_rd_vc(TRD_ZONE) + RDISP_VC_CHILDREN);
    children[0] = (unsigned char *)test_rd_children;
    children[1] = (unsigned char *)(test_rd_children + 4);
    memset(test_rd_camera + RDISP_EYE, 0x33, RDISP_EYE_BYTES);
}
/* Stage 3 beyond the camera's zone (rdisp_sample_far): the sector's children are the camera's zone, a thing of its own
 * that is no zone, a zone 5 km from the camera (a ship that moves near its origin, one 40 km out) and a zone 400 km off
 * (a ship that moves). */
enum {
    TRF_ZONE,
    TRF_SHIP,
    TRF_BEYOND,
    TRF_ZONE_AWAY,
    TRF_AWAY_SHIP,
    TRF_TURRET,
    TRF_COUNT
}; /* TRF_TURRET: a part of the own ship (the camera's anchor) */
static __declspec(align(16)) unsigned char test_rw_objects[TRF_COUNT][0x200],
        test_rw_blocks[TRF_COUNT][RDISP_BLOCK_BYTES];
static unsigned char *test_rw_sector_children[4], *test_rw_zone_children[2], *test_rw_away_children[1],
        *test_rw_ship_children[2], *test_rw_seen[TRF_COUNT];
static int test_rw_claims(uint64_t id) {
    return id == 0x2000 + TRF_TURRET;
}
static float test_rw_seen_pose[TRF_COUNT][16];
static int test_rw_on;
static unsigned char *test_rw_vc(unsigned which) {
    return test_rw_objects[which] + RDISP_VC + TRD_BANK * RDISP_VC_STRIDE;
}
static int test_rw_is_a(void *object, int cls) {
    return cls == RDISP_ZONE_CLASS &&
           (object == test_rd_objects[TRD_ZONE] || object == test_rw_objects[TRF_ZONE] ||
            object == test_rw_objects[TRF_ZONE_AWAY]);
}
static void test_rw_pose(unsigned which, double n, rdisp_xf *x) {
    if (which == TRF_ZONE) {
        test_rd_xf(x, 1, 0.4, 6000, 2000, 3000);
    } else if (which == TRF_ZONE_AWAY) {
        test_rd_xf(x, 1, 0, 400000, 0, 0);
    } else if (which == TRF_SHIP) {
        test_rd_xf(x, 2, 0.03 * n, 100 + 25 * n, -5 * n, 40);
    } else if (which == TRF_BEYOND) {
        test_rd_xf(x, 0, 0.02 * n, 40000 + 25 * n, 0, 0);
    } else if (which == TRF_TURRET) {
        test_rd_xf(x, 1, 0.1 * n, 2, 3, 4);
    } else {
        test_rd_xf(x, 0, 0.02 * n, 10 * n, 0, 0);
    }
}
static void test_rw_world(double n) {
    for (unsigned i = 0; i < TRF_COUNT; i++) {
        rdisp_xf x;
        float f[16];
        test_rw_pose(i, n, &x);
        test_rd_floats(&x, f);
        memcpy(test_rw_blocks[i], f, 64);
    }
}
static void test_rw_vector(unsigned char *vc, unsigned char **begin, unsigned count) {
    unsigned char **children = (unsigned char **)(vc + RDISP_VC_CHILDREN);
    children[0] = (unsigned char *)begin;
    children[1] = (unsigned char *)(begin + count);
}
/* After test_rd_engine. */
static void test_rw_engine(void) {
    memset(test_rw_objects, 0, sizeof(test_rw_objects));
    memset(test_rw_blocks, 0, sizeof(test_rw_blocks));
    unsigned char *parents[TRF_COUNT] = {test_rd_objects[TRD_SECTOR],    test_rw_objects[TRF_ZONE],
                                         test_rw_objects[TRF_ZONE],      test_rd_objects[TRD_SECTOR],
                                         test_rw_objects[TRF_ZONE_AWAY], test_rd_objects[TRD_SHIP]};
    for (unsigned i = 0; i < TRF_COUNT; i++) {
        *(uint64_t *)(test_rw_objects[i] + RDISP_ID) = 0x2000 + i;
        *(unsigned char **)test_rw_vc(i) = parents[i];
        *(unsigned char **)(test_rw_vc(i) + RDISP_VC_BLOCK) = test_rw_blocks[i];
        memset(test_rw_blocks[i] + 0x40, 0x5a, RDISP_BLOCK_BYTES - 0x40);
    }
    test_rw_sector_children[0] = test_rd_objects[TRD_ZONE];
    test_rw_sector_children[1] = test_rd_objects[TRD_ELSEWHERE];
    test_rw_sector_children[2] = test_rw_objects[TRF_ZONE];
    test_rw_sector_children[3] = test_rw_objects[TRF_ZONE_AWAY];
    test_rw_vector(test_rd_vc(TRD_SECTOR), test_rw_sector_children, 4);
    test_rw_zone_children[0] = test_rw_objects[TRF_SHIP];
    test_rw_zone_children[1] = test_rw_objects[TRF_BEYOND];
    test_rw_vector(test_rw_vc(TRF_ZONE), test_rw_zone_children, 2);
    test_rw_away_children[0] = test_rw_objects[TRF_AWAY_SHIP];
    test_rw_vector(test_rw_vc(TRF_ZONE_AWAY), test_rw_away_children, 1);
    /* The own ship's children: its turret, and (never a child in X4; the walk must skip a chain member) the zone. */
    test_rw_ship_children[0] = test_rw_objects[TRF_TURRET];
    test_rw_ship_children[1] = test_rd_objects[TRD_ZONE];
    test_rw_vector(test_rd_vc(TRD_SHIP), test_rw_ship_children, 2);
}
static int test_rw_engine_blocks(void) {
    for (unsigned i = 0; i < TRF_COUNT; i++) {
        if (*(unsigned char **)(test_rw_vc(i) + RDISP_VC_BLOCK) != test_rw_blocks[i]) {
            return 0;
        }
    }
    return 1;
}
/* A second camera of the universe's list (a cutscene's: the comm monitor's camera in a caller's cockpit), anchored in
 * test_rd_cut_anchor: its bank as the refill writes it, what the fake slot 10 saw of it, a foreign write into it. */
static __declspec(align(16)) unsigned char test_rd_cut[0x900];
static unsigned char *test_rd_cut_anchor;
static rdisp_xf test_rd_cut_k;
static float test_rd_cut_seen[4][16];
static int test_rd_cut_on, test_rd_cut_foreign;
static float *test_rd_cut_entry(unsigned i) {
    return (float *)(test_rd_cut + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE + RDISP_TABLE_ENTRIES +
                     i * RDISP_ENTRY + RDISP_ENTRY_POSE);
}
static void test_rd_original(void *self) {
    (void)self;
    ++test_rd_calls;
    if (test_rd_cut_on) {
        for (unsigned i = 0; i < 4; i++) {
            memcpy(test_rd_cut_seen[i], test_rd_cut_entry(i), 64);
        }
        memset(test_rd_cut + RDISP_EYE, 0xcd, RDISP_EYE_BYTES);
        if (test_rd_cut_foreign) {
            test_rd_cut_entry(2)[0] += 1.0f;
        }
    }
    for (unsigned i = 0; i < TRD_COUNT; i++) {
        test_rd_seen_block[i] = *(unsigned char **)(test_rd_vc(i) + RDISP_VC_BLOCK);
        assert(!((uintptr_t)test_rd_seen_block[i] & 15));
        memcpy(test_rd_seen_pose[i], test_rd_seen_block[i], 64);
        assert(!memcmp(test_rd_seen_block[i] + 0x40, test_rd_blocks[i] + 0x40, RDISP_BLOCK_BYTES - 0x40));
    }
    for (unsigned i = 0; i < 4; i++) {
        memcpy(test_rd_seen_entries[i], test_rd_entry(i), 64);
    }
    if (test_rw_on) {
        for (unsigned i = 0; i < TRF_COUNT; i++) {
            test_rw_seen[i] = *(unsigned char **)(test_rw_vc(i) + RDISP_VC_BLOCK);
            assert(!((uintptr_t)test_rw_seen[i] & 15));
            memcpy(test_rw_seen_pose[i], test_rw_seen[i], 64);
            assert(!memcmp(test_rw_seen[i] + 0x40, test_rw_blocks[i] + 0x40, RDISP_BLOCK_BYTES - 0x40));
        }
    }
    memset(test_rd_camera + RDISP_EYE, 0xab, RDISP_EYE_BYTES); /* the render's eye, from the bank */
    if (test_rd_foreign_block) {
        *(unsigned char **)(test_rd_vc(TRD_OTHER) + RDISP_VC_BLOCK) = test_rd_predicted;
    }
    if (test_rd_foreign_entry) {
        test_rd_entry(2)[0] += 1.0f;
    }
    if (test_rd_switch) {
        test_rd_switch_view();
    }
    if (test_rd_throw) {
        RaiseException(0xe0525232, 0, 0, NULL);
    }
}
/* Slot 10 that touches no fake object (the native-image boot point). */
static void test_rd_slot10_only(void *self) {
    (void)self;
    ++test_rd_calls;
}
static void test_rd_slot10(int render) {
    volatile uint64_t word = 1;
    InterlockedExchange(&rf_frame_open, render);
    render_rng_execute(test_rd_original, NULL, &word, NULL);
    InterlockedExchange(&rf_frame_open, 0);
}
static int test_rd_slot10_throwing(void) {
    int caught = 0;
    volatile uint64_t word = 1;
    InterlockedExchange(&rf_frame_open, 1);
    __try {
        render_rng_execute(test_rd_original, NULL, &word, NULL);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        caught = 1;
    }
    InterlockedExchange(&rf_frame_open, 0);
    return caught;
}
static void test_rd_step(uint64_t tick, double n) {
    stats.issued = tick;
    test_rd_world(n);
    test_rd_slot10(0);
}
/* A render-only frame at display offset s (time since the step's presentation, in steps). */
static void test_rd_timing(double s) {
    int64_t step = rf_freq() / 30;
    rf_interval = step / 2;
    rf_estimate = step / 4;
    rf_gap_first = 1000000;
    rf_frame_start = rf_gap_first + (int64_t)(s * (double)step) - rf_interval;
}
static void test_rd_render(double s) {
    test_rd_timing(s);
    test_rd_slot10(1);
}
static int test_rd_engine_blocks(void) {
    for (unsigned i = 0; i < TRD_COUNT; i++) {
        if (*(unsigned char **)(test_rd_vc(i) + RDISP_VC_BLOCK) != test_rd_blocks[i]) {
            return 0;
        }
    }
    return 1;
}
static void test_rd_reset(int camera, int motion) {
    rdisp_camera_mode = camera;
    rdisp_motion_mode = motion;
    rdisp_armed = 1;
    rdisp_pending = 0;
    rdisp_active = 1;
    rdisp_failures = 0;
    rdisp_stage = "armed";
    rdisp_why = "-";
    rdisp_open = 0;
    rdisp_window = 0;
    rdisp_swap_count = 0;
    rdisp_cam_open_count = 0;
    rdisp_override_count = 0;
    rdisp_owns = NULL;
    rdisp_restored = 1;
    rdisp_cam_reset();
    rdisp_items_reset();
    rdisp_gen = 0;
    rdisp_samples = rdisp_swapped = rdisp_restores = rdisp_owned = rdisp_overridden = rdisp_override_refused =
            rdisp_stale = rdisp_snaps = rdisp_reparented = 0;
    rdisp_cam_written_n = rdisp_cam_restored = rdisp_cam_identity = rdisp_cam_stale = rdisp_chain =
            rdisp_eye_restored = rdisp_foreign = rdisp_nested = 0;
    rdisp_frames = rdisp_step_frames = rdisp_render_frames = 0;
    rdisp_row_seq = 0;
    memset(&rdisp_err_m, 0, sizeof(rdisp_err_m));
    memset(&rdisp_err_rad, 0, sizeof(rdisp_err_rad));
    test_rd_foreign_block = test_rd_foreign_entry = test_rd_throw = 0;
    test_rd_calls = 0;
}
static void test_rd_math(void) {
    rdisp_xf a, b, c, inv, id, back;
    test_rd_xf(&a, 2, 0.4, 1, 2, 3);
    test_rd_xf(&b, 0, -0.7, -5, 6, 0.5);
    assert(rdisp_inverse(&a, &inv));
    rdisp_compose(&a, &inv, &id);
    assert(rdisp_is_identity(&id));
    rdisp_compose(&a, &b, &c);
    rdisp_inverse(&b, &inv);
    rdisp_compose(&c, &inv, &back);
    for (unsigned i = 0; i < 9; i++) {
        assert(fabs(back.r[i] - a.r[i]) < 1e-12);
    }
    for (unsigned i = 0; i < 3; i++) {
        assert(fabs(back.t[i] - a.t[i]) < 1e-12);
    }
    rdisp_xf singular;
    memset(&singular, 0, sizeof(singular));
    assert(!rdisp_inverse(&singular, &inv));
    /* Constant motion: a -> b -> c, the motion of (a, b) reproduces a at -1, b at 0 and c at 1. */
    rdisp_xf p0, p1, p2, out;
    double dp[3], w[3];
    test_rd_xf(&p0, 1, 0.10, 10, 0, 0);
    test_rd_xf(&p1, 1, 0.15, 12, 1, 0);
    test_rd_xf(&p2, 1, 0.20, 14, 2, 0);
    rdisp_motion_of(&p0, &p1, dp, w);
    assert(fabs(w[1] - 0.05) < 1e-12 && fabs(dp[0] - 2) < 1e-12);
    rdisp_advance(&p1, dp, w, -1, &out);
    for (unsigned i = 0; i < 9; i++) {
        assert(fabs(out.r[i] - p0.r[i]) < 1e-12);
    }
    assert(fabs(out.t[0] - 10) < 1e-12);
    rdisp_advance(&p1, dp, w, 1, &out);
    for (unsigned i = 0; i < 9; i++) {
        assert(fabs(out.r[i] - p2.r[i]) < 1e-12);
    }
    assert(fabs(out.t[1] - 2) < 1e-12);
    rdisp_stat st, sr;
    memset(&st, 0, sizeof(st));
    memset(&sr, 0, sizeof(sr));
    rdisp_error(&p0, dp, w, &p2, &st, &sr);
    assert(st.n == 1 && fabs(st.max - sqrt(4.0 + 1.0)) < 1e-9 && sr.n == 1 &&
           fabs(sr.max - 0.05) < 1e-9); /* p2 is two steps on, not one */
    memset(&sr, 0, sizeof(sr));
    memset(&st, 0, sizeof(st));
    rdisp_error(&p1, dp, w, &p2, &st, &sr);
    assert(st.max < 1e-9 && sr.max < 1e-6 && st.bucket[0] == 1);
    float f[16] = {0};
    f[7] = NAN;
    assert(rdisp_finite(f)); /* a w lane */
    f[1] = INFINITY;
    assert(!rdisp_finite(f));
    assert(rdisp_mode_of("extrapolate", 11) == RDISP_EXTRAPOLATE &&
           rdisp_mode_of("interpolate", 11) == RDISP_INTERPOLATE);
    assert(!rdisp_mode_of("interpolat", 10) && !rdisp_mode_of(NULL, 0) && !rdisp_mode_of("true", 4));
}
static void test_rd_offset(void) {
    unsigned saved_hz = gate_tick_hz;
    gate_tick_hz = 30;
    int64_t step = rf_freq() / 30;
    rf_gap_first = 5000;
    rf_interval = step / 2;
    rf_estimate = step / 4;
    rf_frame_start = rf_gap_first;
    assert(fabs(rdisp_time_offset() - 0.5) < 1e-5); /* presented one interval after the step */
    rf_estimate = step * 3 / 4;
    assert(fabs(rdisp_time_offset() - 0.75) < 1e-5); /* slower frames: the measured period */
    rf_frame_start = rf_gap_first + step;
    assert(rdisp_time_offset() == 1.0); /* late: held at the next step */
    rf_frame_start = rf_gap_first - 2 * step;
    assert(rdisp_time_offset() == 0.0);
    gate_tick_hz = 0;
    assert(rdisp_time_offset() == 0.0);
    gate_tick_hz = saved_hz;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
}
static void test_rd_arm(void) {
    unsigned saved_fps = rf_fps;
    int saved_pins = rdisp_pins_checked;
    rdisp_armed = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rf_fps = 0;
    rdisp_pins_checked = 1;
    assert(!rdisp_arm(1, RDISP_EXTRAPOLATE, 0) && !rdisp_armed && !strcmp(rdisp_stage, "refused"));
    rf_fps = 60;
    rdisp_pins_checked = -1;
    assert(!rdisp_arm(1, RDISP_EXTRAPOLATE, 0) && !rdisp_armed); /* known not to hold */
    rdisp_pins_checked = 1;
    assert(!rdisp_arm(1, RDISP_OFF, 0) && !rdisp_arm(0, 7, 0) && !rdisp_armed);
    /* Armed pending: active only from the gate's first tick (rdisp_check, the pins). */
    assert(rdisp_arm(1, RDISP_EXTRAPOLATE, 0) && rdisp_armed && rdisp_camera_mode == RDISP_EXTRAPOLATE &&
           !rdisp_motion_mode);
    assert(rdisp_pending && !rdisp_active && !strcmp(rdisp_stage, "pending"));
    assert(rdisp_arm(0, RDISP_INTERPOLATE, 0) && rdisp_motion_mode == RDISP_INTERPOLATE && rdisp_pending &&
           !rdisp_active);
    assert(rdisp_check() && !rdisp_pending && rdisp_active && !strcmp(rdisp_stage, "armed") && rdisp_check());
    /* After the start only the same value. */
    assert(rdisp_arm(0, RDISP_INTERPOLATE, 1) && !rdisp_arm(0, RDISP_EXTRAPOLATE, 1) &&
           rdisp_motion_mode == RDISP_INTERPOLATE && rdisp_active);
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rf_fps = saved_fps;
    rdisp_pins_checked = saved_pins;
}
/* The live crash of R3/R4 (2026-11-01, 0xC0000005 right after RENDER_FRAMES_ARMED): the probe arms gate.render_camera and
 * gate.render_motion in its arming pass, after gate.render_frames and before gate.boot, so X4.exe is not verified and image is
 * NULL; the arm hashed its pins at image+0x979ef0.. there. Through the Lua binding with that state (it must not read engine
 * memory), then the boot point after the start: the first tick (pins), loading frames and a first step without a camera,
 * a camera with an empty bank, until the camera and the bank exist. */
static const char *test_rd_lua_mode;
static double test_rd_lua_result;
static const char *test_rd_lua_string(lua_State *L, int index, size_t *length) {
    (void)L;
    assert(index == 1 && length);
    *length = test_rd_lua_mode ? strlen(test_rd_lua_mode) : 0;
    return test_rd_lua_mode;
}
static void test_rd_lua_push(lua_State *L, double value) {
    (void)L;
    test_rd_lua_result = value;
}
static int test_rd_lua_arm(int camera, const char *mode) {
    int faulted = 0;
    test_rd_lua_mode = mode;
    test_rd_lua_result = -1;
    __try {
        if (camera) {
            lua_render_camera(NULL);
        } else {
            lua_render_motion(NULL);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        faulted = 1;
    }
    assert(!faulted);
    return (int)test_rd_lua_result;
}
static void test_rd_boot_point(void) {
    unsigned char *verified = image;
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_pins = rdisp_pins_checked, saved_used = used, saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    uint32_t saved_active = stats.active;
    const char *(*old_string)(lua_State *, int, size_t *) = p_lua_tolstring;
    void (*old_push)(lua_State *, double) = p_lua_pushnumber;
    p_lua_tolstring = test_rd_lua_string;
    p_lua_pushnumber = test_rd_lua_push;
    test_rd_reset(RDISP_OFF, RDISP_OFF);
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_stage = "off";
    rdisp_sample_fail = 0;
    /* The arming pass: render frames armed, the gate not started, X4.exe not verified. */
    image = NULL;
    used = 0;
    stats.active = 0;
    stats.issued = 0;
    gate_tick_hz = 30;
    rf_fps = 60;
    rdisp_pins_checked = 0;
    assert(test_rd_lua_arm(1, "extrapolate") == 1 && test_rd_lua_arm(0, "extrapolate") == 1);
    assert(rdisp_armed && rdisp_pending && !rdisp_active && !rdisp_pins_checked &&
           !strcmp(rdisp_stage, "pending"));
    assert(test_rd_lua_arm(1, "sideways") == 0 && test_rd_lua_arm(0, NULL) == 0 &&
           rdisp_camera_mode == RDISP_EXTRAPOLATE);
    /* The start verified X4.exe. Its first tick checks the pins: bytes that are not X4.exe 9.00's stop the gate (183, why=pins). */
    image = verified;
    used = 1;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rdisp_is_a_override = test_rd_is_a;
    assert(!rdisp_check() && !rdisp_active && !rdisp_pending && !strcmp(rdisp_why, "pins") &&
           !strcmp(rdisp_stage, "failed"));
    assert(rdisp_pins_checked == -1 &&
           test_rd_lua_arm(1, "extrapolate") == 1); /* after the start: the same value only */
    used = 0;
    assert(test_rd_lua_arm(1, "extrapolate") == 0 && !strcmp(rdisp_stage, "refused"));
    used = 1;
    /* With the pinned bytes (the native-image test hashes the real ones): active from the first tick. */
    rdisp_failures = 0;
    rdisp_why = "-";
    rdisp_pins_checked = 1;
    used = 0;
    assert(test_rd_lua_arm(1, "extrapolate") == 1 && test_rd_lua_arm(0, "extrapolate") == 1 && !rdisp_active);
    used = 1;
    test_rd_engine();
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL; /* no universe camera yet */
    assert(rdisp_check() && rdisp_active && !strcmp(rdisp_stage, "armed"));
    /* Loading frames before tick 0: slot 10 runs, the boundary's preconditions do not hold yet. */
    rf_ready_flag = 0;
    test_rd_calls = 0;
    test_rd_slot10(0);
    test_rd_render(0.5);
    assert(test_rd_calls == 2 && !rdisp_samples && !rdisp_frames && !rdisp_cam.valid &&
           test_rd_engine_blocks() && rdisp_check());
    /* A first step without a camera, then a camera with an empty bank: nothing sampled, nothing written, no failure. */
    rf_ready_flag = 1;
    stats.issued = 1;
    test_rd_slot10(0);
    test_rd_render(0.5);
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = test_rd_universe;
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = NULL;
    stats.issued = 2;
    test_rd_slot10(0);
    test_rd_render(0.5);
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = test_rd_camera;
    unsigned char *table = test_rd_camera + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE;
    unsigned char saved_table[RDISP_TABLE_STRIDE];
    memcpy(saved_table, table, sizeof(saved_table));
    memset(table, 0, RDISP_TABLE_STRIDE);
    *(uint64_t *)(table + RDISP_TABLE_CAPACITY) = RDISP_TABLE_INLINE;
    stats.issued = 3;
    test_rd_slot10(0);
    test_rd_render(0.5);
    assert(rdisp_samples == 3 && rdisp_sample_fail == 3 && !rdisp_cam.valid && !rdisp_items_valid &&
           !rdisp_frames && !rdisp_cam_written_n);
    assert(test_rd_engine_blocks() && rdisp_check() && !rdisp_open && test_rd_calls == 8);
    /* The camera and its bank exist: two steps, then a render-only frame draws the camera and the objects moved on. */
    memcpy(table, saved_table, sizeof(saved_table));
    test_rd_step(4, 1);
    test_rd_step(5, 2);
    test_rd_render(0.5);
    assert(rdisp_samples == 5 && rdisp_render_frames == 1 && rdisp_cam_written_n == 1 &&
           rdisp_cam_restored == 1 && test_rd_engine_blocks() && rdisp_check());
    rdisp_restore();
    assert(!rdisp_active && rdisp_restored);
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_why = "-";
    rdisp_failures = 0;
    rdisp_is_a_override = NULL;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    rdisp_sample_fail = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    p_lua_tolstring = old_string;
    p_lua_pushnumber = old_push;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    rdisp_pins_checked = saved_pins;
    used = saved_used;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = saved_active;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
}
static int test_rd_owns(const void *object) {
    return object == test_rd_objects[TRD_SHIP];
}
static void test_rd_flow(void) {
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    gate_tick_hz = 30;
    rf_fps = 60;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rd_is_a;
    test_rd_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_EXTRAPOLATE);
    /* Two steps: the first is history only, the second has the motion; extrapolate leaves step frames as simulated. */
    test_rd_step(10, 1);
    assert(rdisp_samples == 1 && rdisp_item_count[rdisp_gen] == 3 &&
           rdisp_zone == test_rd_objects[TRD_ZONE] && !rdisp_frames);
    test_rd_step(11, 2);
    assert(rdisp_samples == 2 && !rdisp_frames && test_rd_engine_blocks() && test_rd_calls == 2);
    assert(test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER] && rdisp_items[rdisp_gen][1].moved &&
           !rdisp_items[rdisp_gen][2].moved);
    /* A render-only frame half a step on: the other ship and the own ship drawn advanced, the station as it is;
     * the camera turned on in the ship, the bank above the ship following its drawn pose. */
    unsigned char before[4][64];
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_entry(i), 64);
    }
    unsigned char eye[RDISP_EYE_BYTES];
    memcpy(eye, test_rd_camera + RDISP_EYE, sizeof(eye));
    test_rd_render(0.5);
    assert(test_rd_calls == 3 && rdisp_frames == 1 && rdisp_render_frames == 1 &&
           fabs(rdisp_s_last - 0.5) < 1e-5);
    assert(test_rd_seen_block[TRD_OTHER] != test_rd_blocks[TRD_OTHER] &&
           test_rd_seen_block[TRD_SHIP] != test_rd_blocks[TRD_SHIP]);
    assert(test_rd_seen_block[TRD_STATION] == test_rd_blocks[TRD_STATION] &&
           test_rd_seen_block[TRD_ELSEWHERE] == test_rd_blocks[TRD_ELSEWHERE]);
    rdisp_xf o, s, c, m2, m3, m0;
    test_rd_poses(2.5, &c, &s, &o);
    assert(test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5) &&
           test_rd_near(test_rd_seen_pose[TRD_SHIP], &s, 1e-5));
    rdisp_compose(&c, &s, &m2);
    rdisp_compose(&m2, &test_rd_z, &m3);
    rdisp_compose(&m3, &test_rd_q, &m0);
    assert(test_rd_near(test_rd_seen_entries[1], &c, 1e-5) &&
           test_rd_near(test_rd_seen_entries[2], &m2, 1e-5));
    assert(test_rd_near(test_rd_seen_entries[3], &m3, 1e-5) &&
           test_rd_near(test_rd_seen_entries[0], &m0, 1e-5));
    /* Everything back: the engine's pointers, the bank bit for bit, the eye slot 10 recomputed. */
    assert(test_rd_engine_blocks() && rdisp_swapped == 2 && rdisp_restores == 2 && rdisp_cam_written_n == 1 &&
           rdisp_cam_restored == 1 && rdisp_chain == 1);
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_entry(i), before[i], 64));
    }
    assert(!memcmp(test_rd_camera + RDISP_EYE, eye, sizeof(eye)) && rdisp_eye_restored == 1 &&
           rdisp_check() && !rdisp_open && !rdisp_swap_count);
    /* The next step: the extrapolation error of the constant-motion world is measured (zero here, rows exact). */
    test_rd_step(12, 3);
    assert(rdisp_err_m.n == 2 && rdisp_err_m.max < 1e-3 && rdisp_cam_err_m.n == 1 &&
           rdisp_cam_err_rad.max < 1e-5);
    /* Rows and status. */
    char text[2048];
    uint64_t next = 0;
    rdisp_rows_on = 1;
    test_rd_render(0.25);
    assert(rdisp_row_text(0, text, sizeof(text), &next) && next == 1 &&
           strstr(text, "seq=0 tick=12 kind=render") && strstr(text, " s=0.2500 ") &&
           strstr(text, " moved=2 swapped=2 stale=0 table=1"));
    assert(!rdisp_row_text(1, text, sizeof(text), &next));
    assert(rdisp_status(text, sizeof(text)) &&
           strstr(text, "camera=extrapolate motion=extrapolate armed=1") &&
           strstr(text, " failures=0 restored=1") && strstr(text, " swapped=4 restores=4 ") &&
           strstr(text, " zone=1 items=3 ") && strlen(text) < 1900);
    assert(!rdisp_status(text, 64));
    /* A predictor's own swap of the own ship (inside predict_present_enter): stage 3 leaves it, the bank follows it. */
    uint64_t owned = rdisp_owned;
    stats.issued = 12;
    test_rd_timing(0.5);
    InterlockedExchange(&rf_frame_open, 1);
    rdisp_s_time = 0;
    rdisp_sample();
    assert(rdisp_window && fabs(rdisp_display_offset() - 0.5) < 1e-5);
    rdisp_xf predicted;
    test_rd_xf(&predicted, 2, 0.05, 250, 4, 50);
    float pf[16];
    memcpy(test_rd_predicted, test_rd_blocks[TRD_SHIP], RDISP_BLOCK_BYTES);
    test_rd_floats(&predicted, pf);
    memcpy(test_rd_predicted, pf, 64);
    *(unsigned char **)(test_rd_vc(TRD_SHIP) + RDISP_VC_BLOCK) = test_rd_predicted;
    rdisp_owns = test_rd_owns;
    int entered = rdisp_enter();
    assert(entered && rdisp_owned == owned + 1 &&
           *(unsigned char **)(test_rd_vc(TRD_SHIP) + RDISP_VC_BLOCK) == test_rd_predicted);
    test_rd_poses(3.5, &c, &s, &o);
    rdisp_compose(&c, &predicted, &m2);
    assert(test_rd_near(test_rd_entry(1), &c, 1e-5) && test_rd_near(test_rd_entry(2), &m2, 1e-5));
    rdisp_leave(entered);
    InterlockedExchange(&rf_frame_open, 0);
    *(unsigned char **)(test_rd_vc(TRD_SHIP) + RDISP_VC_BLOCK) = test_rd_blocks[TRD_SHIP];
    rdisp_owns = NULL;
    assert(test_rd_engine_blocks() && rdisp_check());
    /* The override: the layer swaps a given pose in; refused outside the window. */
    float packed[12];
    for (unsigned i = 0; i < 4; i++) {
        memcpy(packed + 3 * i, pf + 4 * i, 12); /* translation, x, y, z: 3 floats each */
    }
    assert(!rdisp_override(test_rd_objects[TRD_STATION], packed));
    InterlockedExchange(&rf_frame_open, 1);
    rdisp_sample();
    assert(rdisp_override(test_rd_objects[TRD_STATION], packed) &&
           rdisp_override(test_rd_objects[TRD_STATION], packed) && rdisp_override_count == 1);
    float bad[12] = {0};
    bad[4] = NAN;
    assert(!rdisp_override(test_rd_objects[TRD_OTHER], bad));
    entered = rdisp_enter();
    unsigned char *shown = *(unsigned char **)(test_rd_vc(TRD_STATION) + RDISP_VC_BLOCK);
    assert(entered && shown != test_rd_blocks[TRD_STATION] &&
           test_rd_near((float *)shown, &predicted, 1e-6) && rdisp_overridden == 1);
    rdisp_leave(entered);
    InterlockedExchange(&rf_frame_open, 0);
    assert(test_rd_engine_blocks() && rdisp_check());
    /* A block written after the sample is left alone (stale). */
    test_rd_blocks[TRD_OTHER][0] ^= 1;
    uint64_t stale = rdisp_stale;
    test_rd_render(0.5);
    assert(rdisp_stale == stale + 1 && test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER]);
    test_rd_blocks[TRD_OTHER][0] ^= 1;
    /* An exception in slot 10: the wrapper's __finally puts everything back. */
    test_rd_throw = 1;
    assert(test_rd_slot10_throwing() && test_rd_engine_blocks() && !rdisp_open && rdisp_check());
    test_rd_throw = 0;
    render_rng_failures = 0;
    render_rng_stage = "idle";
    /* A teleport (beyond 1000 m a step) and a re-identified object are drawn as simulated. */
    test_rd_step(13, 4);
    stats.issued = 14;
    test_rd_world(5);
    float tf[16];
    memcpy(tf, test_rd_blocks[TRD_OTHER], 64);
    tf[0] += 5000.0f;
    memcpy(test_rd_blocks[TRD_OTHER], tf, 64);
    *(uint64_t *)(test_rd_objects[TRD_STATION] + RDISP_ID) = 0x9999;
    uint64_t snaps = rdisp_snaps, reid = rdisp_reparented;
    test_rd_slot10(0);
    assert(rdisp_snaps == snaps + 1 && rdisp_reparented == reid + 1);
    test_rd_render(0.5);
    assert(test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER] &&
           test_rd_seen_block[TRD_SHIP] != test_rd_blocks[TRD_SHIP]);
    *(uint64_t *)(test_rd_objects[TRD_STATION] + RDISP_ID) = 0x1000 + TRD_STATION;
    /* Fail closed: a foreign pointer where ours was, a foreign write into the bank; the foreign value stays. */
    test_rd_step(15, 6);
    test_rd_step(16, 7);
    test_rd_foreign_block = 1;
    test_rd_render(0.5);
    test_rd_foreign_block = 0;
    assert(!rdisp_check() && !strcmp(rdisp_why, "block_foreign") && rdisp_foreign == 1 &&
           *(unsigned char **)(test_rd_vc(TRD_OTHER) + RDISP_VC_BLOCK) == test_rd_predicted);
    *(unsigned char **)(test_rd_vc(TRD_OTHER) + RDISP_VC_BLOCK) = test_rd_blocks[TRD_OTHER];
    rdisp_failures = 0;
    rdisp_why = "-";
    rdisp_stage = "live";
    test_rd_foreign_entry = 1;
    memcpy(before[2], test_rd_entry(2), 64);
    test_rd_render(0.5);
    test_rd_foreign_entry = 0;
    /* ...the bank: X4's own (a view change), counted, the whole bank left, the session goes on. */
    assert(rdisp_check() && !strcmp(rdisp_why, "-") && rdisp_foreign == 2 &&
           memcmp(test_rd_entry(2), before[2], 64) && test_rd_engine_blocks());
    assert(!rdisp_cam_open_count && !rdisp_eye_open);
    /* Nested entry. */
    rdisp_window = 1;
    rdisp_open = 1;
    assert(!rdisp_enter() && rdisp_nested == 1 && !rdisp_check());
    rdisp_open = 0;
    rdisp_failures = 0;
    rdisp_why = "-";
    /* Interpolate: the step frame draws the previous step, render-only frames half way; the camera likewise. */
    test_rd_engine();
    test_rd_reset(RDISP_INTERPOLATE, RDISP_INTERPOLATE);
    test_rd_step(20, 1);
    test_rd_step(21, 2);
    test_rd_poses(1, &c, &s, &o);
    assert(rdisp_step_frames == 1 && test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5) &&
           test_rd_near(test_rd_seen_pose[TRD_SHIP], &s, 1e-5));
    assert(test_rd_near(test_rd_seen_entries[1], &c, 1e-5) && test_rd_engine_blocks());
    test_rd_render(0.5);
    test_rd_poses(1.5, &c, &s, &o);
    assert(fabs(rdisp_s_last + 0.5) < 1e-5 && test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5) &&
           test_rd_near(test_rd_seen_entries[1], &c, 1e-5));
    assert(test_rd_engine_blocks() && rdisp_check());
    /* Camera only: no object is swapped, the bank turns with the camera alone. */
    test_rd_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_OFF);
    test_rd_step(30, 1);
    test_rd_step(31, 2);
    test_rd_render(0.5);
    assert(test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER] &&
           test_rd_seen_block[TRD_SHIP] == test_rd_blocks[TRD_SHIP] && !rdisp_swapped);
    test_rd_poses(2.5, &c, &s, &o);
    rdisp_compose(&c, &test_rd_s, &m2);
    assert(test_rd_near(test_rd_seen_entries[1], &c, 1e-5) &&
           test_rd_near(test_rd_seen_entries[2], &m2, 1e-5) && !rdisp_chain);
    /* Not ready (the last boundary's preconditions), off, or stopped: nothing at all. */
    rf_ready_flag = 0;
    test_rd_step(32, 3);
    assert(!rdisp_cam.valid);
    rf_ready_flag = 1;
    uint64_t frames = rdisp_frames;
    test_rd_render(0.5);
    assert(rdisp_frames == frames);
    rdisp_restore();
    assert(!rdisp_active && rdisp_restored && !strcmp(rdisp_stage, "stopped"));
    test_rd_step(33, 4);
    test_rd_step(34, 5);
    test_rd_render(0.5);
    assert(rdisp_frames == frames && test_rd_engine_blocks());
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_rows_on = 0;
    rdisp_is_a_override = NULL;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
}
/* Stage 3 beyond the camera's zone: the near zone's ship is an item of its own zone and is drawn moving, the ship 40 km
 * out, the zone 400 km off and its ship are left alone; off (native_gate_render_wide=false): the camera's zone only; a
 * change of zone is one step without motion; the arming. */
static unsigned test_rw_failed;
static void test_rw_fail(int line, const char *what) {
    ++test_rw_failed;
    printf("render wide FAILED line %d: %s\n  items=%u far=%u/%u near=%u walked=%llu beyond=%llu capped=%llu no_sector=%llu swapped=%llu restores=%llu claimed=%llu reparented=%llu\n",
           line, what, rdisp_item_count[rdisp_gen], rdisp_far_count, rdisp_far_items, rdisp_near_items,
           (unsigned long long)rdisp_far_walked, (unsigned long long)rdisp_far_beyond,
           (unsigned long long)rdisp_far_capped, (unsigned long long)rdisp_far_no_sector,
           (unsigned long long)rdisp_swapped, (unsigned long long)rdisp_restores,
           (unsigned long long)rdisp_claimed_n, (unsigned long long)rdisp_reparented);
    for (unsigned i = 0; i < rdisp_item_count[rdisp_gen]; i++) {
        const rdisp_item *it = &rdisp_items[rdisp_gen][i];
        printf("  item %u id=%llx motion=%d moved=%d snap=%d\n", i, (unsigned long long)it->id, it->motion,
               it->moved, it->snap);
    }
    fflush(stdout);
}
#define TRW_CHECK(c)                    \
    do {                                \
        if (!(c))                       \
            test_rw_fail(__LINE__, #c); \
    } while (0)
/* What a record moved a ship by (render_display/glide.h): the picture goes on from where it had the ship and comes to its
 * place in about a second; nothing else is drawn elsewhere in a step's own frame. */
static rdisp_xf test_rg_jump; /* the other ship is so much further: from step test_rg_from on */
static double test_rg_from;
static uint64_t test_rg_told[3];
static uint32_t test_rg_tell(uint64_t *out, uint32_t room) {
    const uint32_t n = room && test_rg_told[0] ? 1u : 0u;
    if (n) {
        memcpy(out, test_rg_told, sizeof(test_rg_told));
    }
    test_rg_told[0] = 0;
    return n;
}
/* Step `tick` at world step n, the ship told in it when `is_told`. */
static void test_rg_step(uint64_t tick, double n, int is_told) {
    rdisp_xf c, s, o;
    float f[16];
    if (is_told) {
        test_rg_told[0] = (uint64_t)(uintptr_t)test_rd_objects[TRD_OTHER];
        test_rg_told[1] = 0x1000 + TRD_OTHER;
        test_rg_told[2] = tick;
    }
    stats.issued = tick;
    test_rd_world(n);
    if (n >= test_rg_from) {
        test_rd_poses(n, &c, &s, &o);
        rdisp_advance(&o, test_rg_jump.t, test_rg_jump.r, 1.0, &o);
        test_rd_floats(&o, f);
        memcpy(test_rd_blocks[TRD_OTHER], f, 64);
    }
    test_rd_slot10(0);
}
/* Drawn is the ship as it flew at step n, `left` of the jump behind that. */
static int test_rg_is(double n, double left) {
    rdisp_xf c, s, o;
    double dp[3], w[3];
    test_rd_poses(n, &c, &s, &o);
    for (unsigned i = 0; i < 3; i++) {
        dp[i] = (1.0 - left) * test_rg_jump.t[i];
        w[i] = (1.0 - left) * test_rg_jump.r[i];
    }
    rdisp_advance(&o, dp, w, 1.0, &o);
    return test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-4);
}
static void test_rg_world(int mode, double from, double x, double turn) {
    test_rd_engine();
    test_rd_reset(mode, mode);
    rdisp_glide_count = 0;
    rdisp_glided = rdisp_glide_full = 0;
    rdisp_glide_m = 0;
    memset(&test_rg_jump, 0, sizeof(test_rg_jump));
    test_rg_jump.t[0] = x;
    test_rg_jump.r[1] = turn; /* a rotation vector here */
    test_rg_from = from;
}
static void test_rd_glide(void) {
    const unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    const int saved_mode = render_rng_mode, saved_far = rdisp_wide_on, saved_used = used;
    const uint64_t saved_issued = stats.issued;
    int (*saved_claimed)(uint64_t) = rdisp_claimed;
    uint32_t (*saved_told)(uint64_t *, uint32_t) = rdisp_glide_told;
    rdisp_claimed = NULL;
    rdisp_glide_told = test_rg_tell;
    rdisp_wide_on = 0;
    gate_tick_hz = 30;
    rf_fps = 60;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rd_is_a;
    /* Its record's step moves it by 30 m and turns it: the step's own frame draws it as it flew on, and nothing else
     * elsewhere; between the steps it comes nearer. */
    test_rg_world(RDISP_EXTRAPOLATE, 3, 30, 0.2);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    TRW_CHECK(!rdisp_glide_count && test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER]);
    const uint64_t swapped = rdisp_swapped;
    test_rg_step(12, 3, 1);
    TRW_CHECK(rdisp_glide_count == 1 && test_rg_is(3, 1.0) && rdisp_swapped == swapped + 1 &&
              test_rd_seen_block[TRD_STATION] == test_rd_blocks[TRD_STATION] && test_rd_engine_blocks());
    TRW_CHECK(rdisp_glide_m > 29.9 && rdisp_glide_m < 30.1 && !rdisp_snaps);
    test_rd_render(0.5);
    TRW_CHECK(test_rg_is(3.5, rdisp_glide_left(0.5)) && test_rd_engine_blocks() && rdisp_check());
    /* The next step begins where the frames before it ended. */
    test_rg_step(13, 4, 0);
    TRW_CHECK(test_rg_is(4, rdisp_glide_left(1.0)));
    for (unsigned i = 0; i < 6; i++) {
        test_rg_step(14 + i, 5 + i, 0);
    }
    TRW_CHECK(rdisp_glide_count == 1 && test_rg_is(10, rdisp_glide_left(7.0)));
    /* In the end it is where it is, and the picture leaves it alone. */
    for (unsigned i = 0; i < 60; i++) {
        test_rg_step(20 + i, 11 + i, 0);
    }
    TRW_CHECK(!rdisp_glide_count && rdisp_glided == 1 &&
              test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER]);
    /* The view may show it a step later than its record was done. */
    test_rg_world(RDISP_EXTRAPOLATE, 4, 30, 0.2);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    test_rg_step(12, 3, 1);
    TRW_CHECK(test_rg_is(3, 1.0));
    test_rg_step(13, 4, 0);
    TRW_CHECK(rdisp_glide_count == 1 && test_rg_is(4, 1.0));
    /* Nobody told it: it jumps, as ever. */
    test_rg_world(RDISP_EXTRAPOLATE, 3, 30, 0.2);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    test_rg_step(12, 3, 0);
    TRW_CHECK(!rdisp_glide_count && test_rd_seen_block[TRD_OTHER] == test_rd_blocks[TRD_OTHER]);
    /* Told and not moved: the same picture. Moved by kilometres: at once. */
    test_rg_world(RDISP_EXTRAPOLATE, 3, 0, 0);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    test_rg_step(12, 3, 1);
    TRW_CHECK(test_rg_is(3, 1.0) && rdisp_glide_m < 0.01);
    test_rg_world(RDISP_EXTRAPOLATE, 3, 5000, 0);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    test_rg_step(12, 3, 1);
    TRW_CHECK(test_rg_is(3, 0.0) && rdisp_snaps == 1);
    /* A step behind: the record's step draws it where the step before had it. */
    test_rg_world(RDISP_INTERPOLATE, 3, 30, 0.2);
    test_rg_step(10, 1, 0);
    test_rg_step(11, 2, 0);
    test_rg_step(12, 3, 1);
    TRW_CHECK(test_rg_is(2, 1.0));
    test_rg_step(13, 4, 0);
    TRW_CHECK(test_rg_is(3, 1.0));
    test_rd_render(0.5);
    TRW_CHECK(test_rg_is(3.5, 0.5 + 0.5 * rdisp_glide_left(1.0)) && test_rd_engine_blocks());
    /* More than there is room for, and one that is gone. */
    test_rg_world(RDISP_EXTRAPOLATE, 1e9, 0, 0);
    stats.issued = 100;
    for (unsigned i = 0; i <= RDISP_GLIDES; i++) {
        rdisp_glide_add(test_rd_camera + i, 7, 100);
    }
    TRW_CHECK(rdisp_glide_count == RDISP_GLIDES && rdisp_glide_full == 1);
    test_rg_step(101, 1, 0);
    TRW_CHECK(!rdisp_glide_count && !rdisp_glided);
    rdisp_glide_told = saved_told;
    rdisp_claimed = saved_claimed;
    rdisp_wide_on = saved_far;
    used = saved_used;
    rdisp_glide_full = 0;
    rdisp_glide_m = 0;
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_is_a_override = NULL;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
    render_rng_failures = 0;
    render_rng_stage = "idle";
    assert(!test_rw_failed);
}
static void test_rd_far_step(uint64_t tick, double n) {
    test_rw_world(n);
    test_rd_step(tick, n);
}
static void test_rd_far(void) {
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_mode = render_rng_mode, saved_far = rdisp_wide_on, saved_used = used;
    uint64_t saved_issued = stats.issued;
    int (*saved_claimed)(uint64_t) = rdisp_claimed;
    rdisp_claimed = NULL;
    rdisp_claimed_n = 0;
    rdisp_near_items_max = rdisp_near_capped = 0;
    gate_tick_hz = 30;
    rf_fps = 60;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rw_is_a;
    /* The arming: before the start either way, after it only what it is. */
    TRW_CHECK(rdisp_wide_on == 2 && rdisp_wide_arm(1, 0) &&
              rdisp_wide_on == 1 && /* the gate's own: 'far' (9 Dec) */
              rdisp_wide_arm(0, 0) && !rdisp_wide_on && rdisp_wide_arm(0, 1) && !rdisp_wide_arm(1, 1) &&
              !rdisp_wide_arm(3, 0) && !rdisp_wide_arm(-1, 0) && rdisp_wide_arm(2, 0) && rdisp_wide_on == 2 &&
              rdisp_wide_arm(2, 1) && !rdisp_wide_arm(1, 1) && rdisp_wide_arm(1, 0) && rdisp_wide_on == 1);
    test_rd_engine();
    test_rw_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_EXTRAPOLATE);
    test_rw_on = 1;
    rdisp_far_samples = rdisp_far_zones_max = rdisp_far_items_max = rdisp_far_walked = rdisp_far_capped =
            rdisp_far_beyond = rdisp_far_no_sector = rdisp_far_shots = 0;
    test_rd_far_step(10, 1);
    TRW_CHECK(rdisp_item_count[rdisp_gen] == 5 && rdisp_far_count == 1 && rdisp_far_items == 1 &&
              rdisp_far_samples == 1 && rdisp_far_walked == 1 && rdisp_far_beyond == 1);
    TRW_CHECK(rdisp_near_items == 1 && !rdisp_near_capped);
    TRW_CHECK(rdisp_far_list[0].zone == test_rw_objects[TRF_ZONE] &&
              rdisp_far_zone(test_rw_objects[TRF_ZONE]) && !rdisp_far_zone(test_rd_objects[TRD_ZONE]) &&
              !rdisp_far_zone(test_rw_objects[TRF_ZONE_AWAY]) && !rdisp_far_capped && !rdisp_far_no_sector &&
              !rdisp_items_partial);
    test_rd_far_step(11, 2);
    int k = rdisp_lookup(rdisp_gen, test_rw_objects[TRF_SHIP]),
        t = rdisp_lookup(rdisp_gen, test_rw_objects[TRF_TURRET]);
    TRW_CHECK(k == 4 && rdisp_items[rdisp_gen][k].moved &&
              rdisp_items[rdisp_gen][k].parent == test_rw_objects[TRF_ZONE] &&
              rdisp_items[rdisp_gen][1].moved);
    TRW_CHECK(t == 3 && rdisp_items[rdisp_gen][t].moved &&
              rdisp_items[rdisp_gen][t].parent == test_rd_objects[TRD_SHIP] &&
              rdisp_lookup(rdisp_gen, test_rd_objects[TRD_ZONE]) < 0);
    TRW_CHECK(rdisp_lookup(rdisp_gen, test_rw_objects[TRF_BEYOND]) < 0 &&
              rdisp_lookup(rdisp_gen, test_rw_objects[TRF_AWAY_SHIP]) < 0 &&
              rdisp_lookup(rdisp_gen, test_rw_objects[TRF_ZONE]) < 0 &&
              rdisp_lookup(rdisp_gen, test_rd_objects[TRD_ELSEWHERE]) < 0);
    TRW_CHECK(test_rw_seen[TRF_SHIP] == test_rw_blocks[TRF_SHIP] &&
              test_rw_seen[TRF_TURRET] ==
                      test_rw_blocks[TRF_TURRET]); /* extrapolate: the step frame as simulated */
    /* A render-only frame half a step on: the near zone's ship drawn advanced in its own zone, everything else of the far world as it is. */
    test_rd_render(0.5);
    rdisp_xf x, o, s, c;
    test_rw_pose(TRF_SHIP, 2.5, &x);
    test_rd_poses(2.5, &c, &s, &o);
    TRW_CHECK(test_rw_seen[TRF_SHIP] != test_rw_blocks[TRF_SHIP] &&
              test_rd_near(test_rw_seen_pose[TRF_SHIP], &x, 1e-5));
    test_rw_pose(TRF_TURRET, 2.5, &x); /* the own ship's turret: turned on in the ship */
    TRW_CHECK(test_rw_seen[TRF_TURRET] != test_rw_blocks[TRF_TURRET] &&
              test_rd_near(test_rw_seen_pose[TRF_TURRET], &x, 1e-5));
    TRW_CHECK(test_rw_seen[TRF_BEYOND] == test_rw_blocks[TRF_BEYOND] &&
              test_rw_seen[TRF_ZONE] == test_rw_blocks[TRF_ZONE] &&
              test_rw_seen[TRF_ZONE_AWAY] == test_rw_blocks[TRF_ZONE_AWAY] &&
              test_rw_seen[TRF_AWAY_SHIP] == test_rw_blocks[TRF_AWAY_SHIP]);
    TRW_CHECK(test_rd_seen_block[TRD_OTHER] != test_rd_blocks[TRD_OTHER] &&
              test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5));
    TRW_CHECK(test_rd_engine_blocks() && test_rw_engine_blocks() && rdisp_swapped == 4 &&
              rdisp_restores == 4 && rdisp_check() && !rdisp_open && !rdisp_swap_count);
    /* Another display layer's component (the foot layer's figures): left to it. */
    rdisp_claimed = test_rw_claims;
    test_rd_render(0.5);
    rdisp_claimed = NULL;
    TRW_CHECK(rdisp_claimed_n == 1 && test_rw_seen[TRF_TURRET] == test_rw_blocks[TRF_TURRET] &&
              test_rw_seen[TRF_SHIP] != test_rw_blocks[TRF_SHIP] && rdisp_swapped == 7 &&
              test_rw_engine_blocks() && rdisp_check());
    char text[512];
    TRW_CHECK(
            rdisp_wide_status(text, sizeof(text)) &&
            strstr(text,
                   "on=1 zones=1 zones_max=1 items=1 items_max=1 samples=2 walked=2 beyond=2 capped=0 no_sector=0 ") &&
            strstr(text, " near=1 near_max=1 near_capped=0 claimed=1") && !rdisp_wide_status(text, 16));
    /* A change of zone (the ship now a child of the camera's zone): one step without motion, then its motion there. */
    uint64_t reparented = rdisp_reparented;
    *(unsigned char **)test_rw_vc(TRF_SHIP) = test_rd_objects[TRD_ZONE];
    test_rd_children[4] = test_rw_objects[TRF_SHIP];
    test_rw_vector(test_rd_vc(TRD_ZONE), test_rd_children, 5);
    test_rw_vector(test_rw_vc(TRF_ZONE), test_rw_zone_children + 1, 1);
    test_rd_far_step(12, 3);
    k = rdisp_lookup(rdisp_gen, test_rw_objects[TRF_SHIP]);
    TRW_CHECK(rdisp_reparented == reparented + 1 && k >= 0 && !rdisp_items[rdisp_gen][k].moved &&
              !rdisp_items[rdisp_gen][k].motion &&
              rdisp_items[rdisp_gen][k].parent == test_rd_objects[TRD_ZONE] && rdisp_far_items == 0 &&
              rdisp_far_count == 1);
    test_rd_render(0.5);
    TRW_CHECK(test_rw_seen[TRF_SHIP] == test_rw_blocks[TRF_SHIP] &&
              test_rd_seen_block[TRD_OTHER] != test_rd_blocks[TRD_OTHER]);
    test_rd_far_step(13, 4);
    k = rdisp_lookup(rdisp_gen, test_rw_objects[TRF_SHIP]);
    TRW_CHECK(k >= 0 && rdisp_items[rdisp_gen][k].moved);
    /* Interpolate: the step frame draws the far ship one step back, a render-only frame half way. */
    test_rd_engine();
    test_rw_engine();
    test_rd_reset(RDISP_INTERPOLATE, RDISP_INTERPOLATE);
    test_rd_far_step(20, 1);
    test_rd_far_step(21, 2);
    test_rw_pose(TRF_SHIP, 1, &x);
    TRW_CHECK(test_rw_seen[TRF_SHIP] != test_rw_blocks[TRF_SHIP] &&
              test_rd_near(test_rw_seen_pose[TRF_SHIP], &x, 1e-5) && test_rw_engine_blocks());
    test_rd_render(0.5);
    test_rw_pose(TRF_SHIP, 1.5, &x);
    TRW_CHECK(test_rd_near(test_rw_seen_pose[TRF_SHIP], &x, 1e-5) && test_rd_engine_blocks() &&
              test_rw_engine_blocks() && rdisp_check());
    /* Off: the camera's zone only, as before. */
    rdisp_wide_on = 0;
    test_rd_engine();
    test_rw_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_EXTRAPOLATE);
    test_rd_far_step(30, 1);
    test_rd_far_step(31, 2);
    test_rd_render(0.5);
    TRW_CHECK(!rdisp_near_items && test_rw_seen[TRF_TURRET] == test_rw_blocks[TRF_TURRET]);
    TRW_CHECK(rdisp_item_count[rdisp_gen] == 3 && !rdisp_far_count && !rdisp_far_items &&
              test_rw_seen[TRF_SHIP] == test_rw_blocks[TRF_SHIP] &&
              test_rd_seen_block[TRD_OTHER] != test_rd_blocks[TRD_OTHER] && rdisp_swapped == 2 &&
              test_rw_engine_blocks() && rdisp_check());
    TRW_CHECK(rdisp_wide_status(text, sizeof(text)) && strstr(text, "on=0 zones=0 "));
    /* Far draws the other zone's ship and leaves the camera chain's turret at its simulation pose. */
    rdisp_wide_on = 2;
    test_rd_engine();
    test_rw_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_EXTRAPOLATE);
    test_rd_far_step(40, 1);
    test_rd_far_step(41, 2);
    TRW_CHECK(rdisp_item_count[rdisp_gen] == 4 && rdisp_far_count == 1 && rdisp_far_items == 1 &&
              !rdisp_near_items && rdisp_lookup(rdisp_gen, test_rw_objects[TRF_TURRET]) < 0 &&
              rdisp_lookup(rdisp_gen, test_rw_objects[TRF_SHIP]) >= 0);
    test_rd_render(0.5);
    test_rw_pose(TRF_SHIP, 2.5, &x);
    TRW_CHECK(test_rw_seen[TRF_SHIP] != test_rw_blocks[TRF_SHIP] &&
              test_rd_near(test_rw_seen_pose[TRF_SHIP], &x, 1e-5));
    TRW_CHECK(test_rw_seen[TRF_TURRET] == test_rw_blocks[TRF_TURRET] &&
              test_rw_seen[TRF_BEYOND] == test_rw_blocks[TRF_BEYOND] &&
              test_rw_seen[TRF_AWAY_SHIP] == test_rw_blocks[TRF_AWAY_SHIP] &&
              test_rd_seen_block[TRD_OTHER] != test_rd_blocks[TRD_OTHER]);
    TRW_CHECK(test_rd_engine_blocks() && test_rw_engine_blocks() && rdisp_check() && !rdisp_open &&
              !rdisp_swap_count);
    TRW_CHECK(rdisp_wide_status(text, sizeof(text)) && strstr(text, "on=2 zones=1 ") &&
              strstr(text, " near=0 "));
    rdisp_wide_on = saved_far;
    test_rw_on = 0;
    used = saved_used;
    rdisp_claimed = saved_claimed;
    rdisp_claimed_n = 0;
    rdisp_near_items = 0;
    rdisp_near_items_max = rdisp_near_capped = 0;
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_rows_on = 0;
    rdisp_is_a_override = NULL;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    rdisp_far_samples = rdisp_far_zones_max = rdisp_far_items_max = rdisp_far_walked = rdisp_far_capped =
            rdisp_far_beyond = rdisp_far_no_sector = rdisp_far_shots = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
    render_rng_failures = 0;
    render_rng_stage = "idle";
    assert(!test_rw_failed);
}
/* The camera follows the presented own ship (rdisp_follow_enter), here with render-only frames off as the session defaults
 * run: the predictor's swap left as opred_present_enter leaves it, slot 10 through the real wrapper. */
static void test_rd_follow_swap(const rdisp_xf *predicted) {
    float pf[16];
    test_rd_floats(predicted, pf);
    memcpy(opred_blocks[0], test_rd_blocks[TRD_SHIP], RDISP_BLOCK_BYTES);
    memcpy(opred_blocks[0], pf, 64);
    unsigned char *volatile *at = (unsigned char *volatile *)(test_rd_vc(TRD_SHIP) + RDISP_VC_BLOCK);
    *at = (unsigned char *)opred_blocks[0];
    opred_open = 1;
    opred_open_at[0] = at;
    opred_open_saved[0] = test_rd_blocks[TRD_SHIP];
    opred_open_object[0] = test_rd_objects[TRD_SHIP];
}
static void test_rd_follow_unswap(void) {
    *(unsigned char **)(test_rd_vc(TRD_SHIP) + RDISP_VC_BLOCK) = test_rd_blocks[TRD_SHIP];
    opred_open = 0;
    memset(opred_open_at, 0, sizeof(opred_open_at));
    memset(opred_open_object, 0, sizeof(opred_open_object));
}
static void test_rd_follow_counters(void) {
    opred_follow_written = opred_follow_restored = opred_follow_eye = opred_follow_rdisp =
            opred_follow_outside = 0;
    opred_follow_parent = opred_follow_table = opred_follow_cached = opred_follow_replaced = 0;
    opred_failures = 0;
    opred_stage = "live";
}
/* X4 rebuilds the player camera's bank inside slot 10 (a view change): 1 the poses, 2 the table moved to the heap, 3 fewer
 * entries, 4 another anchor and key, 5 another camera, 6 one entry the gate did not write. */
static __declspec(align(16)) unsigned char test_rd_heap[16 * RDISP_ENTRY], test_rd_camera2[0x900];
static unsigned char *test_rd_bank(void) {
    return test_rd_camera + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE;
}
static void test_rd_switch_view(void) {
    unsigned char *table = test_rd_bank();
    if (test_rd_switch == 1) {
        for (unsigned i = 0; i < 4; i++) {
            test_rd_entry(i)[0] += 7.0f;
        }
    } else if (test_rd_switch == 2) {
        memcpy(test_rd_heap, table + RDISP_TABLE_ENTRIES, 4 * RDISP_ENTRY);
        *(uint64_t *)(table + RDISP_TABLE_CAPACITY) = 16;
        *(unsigned char **)(table + RDISP_TABLE_ENTRIES) = test_rd_heap;
    } else if (test_rd_switch == 3) {
        *(uint64_t *)(table + RDISP_TABLE_COUNT) = 3;
    } else if (test_rd_switch == 4) {
        *(unsigned char **)table = test_rd_objects[TRD_OTHER];
        *(unsigned char **)(table + RDISP_TABLE_ENTRIES + RDISP_ENTRY) = test_rd_objects[TRD_OTHER];
    } else if (test_rd_switch == 5) {
        *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = test_rd_camera2;
    } else if (test_rd_switch == 6) {
        test_rd_entry(1)[1] += 3.0f;
    }
}
/* The hand test of 6 Dec: client 2 presses the external view while its own ship (slot 2) is presented. */
static void test_rd_follow_view_change(const rdisp_xf *predicted) {
    static unsigned char bank[sizeof(test_rd_camera)], after[sizeof(test_rd_camera)];
    uint64_t cameras = *(uint64_t *)(test_rd_universe + RDISP_CAMERA_LIST_COUNT);
    *(uint64_t *)(test_rd_universe + RDISP_CAMERA_LIST_COUNT) = 0;
    memcpy(bank, test_rd_camera, sizeof(bank));
    for (int render = 0; render < 2; render++) {
        for (int kind = 1; kind <= 6; kind++) {
            test_rd_follow_counters();
            test_rd_follow_unswap();
            test_rd_follow_swap(predicted);
            memcpy(opred_blocks[1], opred_blocks[0], sizeof(opred_blocks[1]));
            *opred_open_at[0] = (unsigned char *)opred_blocks[1];
            opred_open_at[1] = opred_open_at[0];
            opred_open_object[1] = opred_open_object[0];
            opred_open_at[0] = NULL;
            opred_open_object[0] = NULL;
            if (render) {
                test_rd_timing(0.5);
            }
            test_rd_switch = kind;
            test_rd_slot10(render);
            test_rd_switch = 0;
            assert(opred_follow_written == 1 && !opred_follow_restored && opred_follow_replaced == 1 &&
                   !opred_follow_eye && !rfol_open && !rfol_eye_open);
            assert(!opred_failures &&
                   !strcmp(opred_stage, "live")); /* the session goes on (opred_check_live) */
            /* X4's bank and eye exactly as slot 10 left them: nothing of the old view written into them, or through the old pointers. */
            memcpy(after, bank, sizeof(after));
            memcpy(after + RDISP_TABLE, test_rd_camera + RDISP_TABLE, 2 * RDISP_TABLE_STRIDE);
            memset(after + RDISP_EYE, 0xab, RDISP_EYE_BYTES);
            assert(!memcmp(after, test_rd_camera, sizeof(after)));
            if (kind != 2) {
                for (unsigned i = 0; i < 4; i++) {
                    float want[16];
                    memcpy(want, test_rd_seen_entries[i], 64);
                    if (kind == 1) {
                        want[0] += 7.0f;
                    }
                    if (kind == 6 && i == 1) {
                        want[1] += 3.0f;
                    }
                    assert(!memcmp(test_rd_entry(i), want, 64));
                }
            } else {
                for (unsigned i = 0; i < 4; i++) {
                    assert(!memcmp(test_rd_heap + i * RDISP_ENTRY + RDISP_ENTRY_POSE, test_rd_seen_entries[i],
                                   64));
                }
            }
            /* The next call, the bank refilled by X4: predicted and put back as ever. */
            memcpy(test_rd_camera, bank, sizeof(bank));
            *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = test_rd_camera;
            test_rd_slot10(0);
            assert(opred_follow_written == 2 && opred_follow_restored == 1 && opred_follow_replaced == 1 &&
                   !opred_failures);
            assert(memcmp(test_rd_seen_entries[2],
                          bank + (test_rd_bank() - test_rd_camera) + RDISP_TABLE_ENTRIES + 2 * RDISP_ENTRY +
                                  RDISP_ENTRY_POSE,
                          64));
            assert(!memcmp(test_rd_bank(), bank + (test_rd_bank() - test_rd_camera), RDISP_TABLE_STRIDE));
            memcpy(test_rd_camera, bank, sizeof(bank));
        }
    }
    *(uint64_t *)(test_rd_universe + RDISP_CAMERA_LIST_COUNT) = cameras;
    test_rd_follow_unswap();
    test_rd_follow_counters();
}
static void test_rd_follow(void) {
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    gate_tick_hz = 30;
    rf_fps = 0;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rd_is_a;
    test_rd_engine();
    test_rd_reset(RDISP_OFF, RDISP_OFF);
    rdisp_armed = 0;
    rdisp_active = 0;
    test_rd_follow_counters();
    stats.issued = 40;
    test_rd_world(2);
    unsigned char before[4][64];
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_entry(i), 64);
    }
    /* A step frame: the own ship (the camera's chain, key 1, its parent the zone, key 2) drawn at the predicted pose; the
     * entries inside it stay, the zone, the sector and the root follow it: the camera hangs under the drawn ship. */
    rdisp_xf predicted;
    test_rd_xf(&predicted, 2, 0.05, 250, 4, 50);
    test_rd_follow_swap(&predicted);
    test_rd_slot10(0);
    rdisp_xf m2, m3, m0;
    rdisp_compose(&test_rd_c, &predicted, &m2);
    rdisp_compose(&m2, &test_rd_z, &m3);
    rdisp_compose(&m3, &test_rd_q, &m0);
    assert(test_rd_calls == 1 && test_rd_seen_block[TRD_SHIP] == (unsigned char *)opred_blocks[0]);
    assert(!memcmp(test_rd_seen_entries[1], before[1], 64) &&
           test_rd_near(test_rd_seen_entries[2], &m2, 1e-6));
    assert(test_rd_near(test_rd_seen_entries[3], &m3, 1e-6) &&
           test_rd_near(test_rd_seen_entries[0], &m0, 1e-6));
    /* Everything back bit for bit; the eye of a step frame stays what slot 10 computed (the drawn camera's). */
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_entry(i), before[i], 64));
    }
    unsigned char eye[RDISP_EYE_BYTES];
    memset(eye, 0xab, sizeof(eye));
    assert(!memcmp(test_rd_camera + RDISP_EYE, eye, sizeof(eye)));
    assert(opred_follow_written == 1 && opred_follow_restored == 1 && !opred_follow_eye && !opred_failures &&
           !rfol_open);
    /* The simulated pose drawn ('swap'): the bank written with what it holds, up to the float rounding. */
    rdisp_xf simulated = test_rd_s;
    test_rd_follow_swap(&simulated);
    test_rd_slot10(0);
    for (unsigned i = 0; i < 4; i++) {
        rdisp_xf m;
        float f[16];
        memcpy(f, before[i], 64);
        rdisp_xf_from(f, &m);
        assert(test_rd_near(test_rd_seen_entries[i], &m, 1e-6));
    }
    assert(opred_follow_written == 2 && opred_follow_restored == 2);
    /* The ship's parent drawn displaced too (a capital ship the own ship rides in, interpolated by stage 3; here the zone
     * as the predictor's second ship): the entries above it follow the drawn parent, not its simulated entry (1 Dec). */
    {
        rdisp_xf zd;
        test_rd_xf(&zd, 1, -0.02, 40, -7, 12);
        float zf[16];
        test_rd_floats(&zd, zf);
        unsigned char *zone_parent = NULL;
        memcpy(&zone_parent, test_rd_vc(TRD_ZONE), 8);
        *(unsigned char **)test_rd_vc(TRD_ZONE) = test_rd_objects[TRD_SECTOR];
        test_rd_follow_swap(&predicted);
        memcpy(opred_blocks[1], zf, 64);
        opred_open_at[1] = (unsigned char *volatile *)(test_rd_vc(TRD_ZONE) + RDISP_VC_BLOCK);
        opred_open_object[1] = test_rd_objects[TRD_ZONE];
        const uint64_t carried = rdisp_chain_carried;
        assert(rdisp_follow_enter(0));
        rdisp_xf n2, n3, n0;
        rdisp_compose(&test_rd_c, &predicted, &n2);
        rdisp_compose(&n2, &zd, &n3);
        rdisp_compose(&n3, &test_rd_q, &n0);
        assert(test_rd_near((const float *)test_rd_entry(2), &n2, 1e-6) &&
               test_rd_near((const float *)test_rd_entry(3), &n3, 1e-6) &&
               test_rd_near((const float *)test_rd_entry(0), &n0, 1e-6));
        assert(!memcmp(test_rd_entry(1), before[1], 64) && rdisp_chain_carried == carried + 1);
        rdisp_follow_leave(1);
        for (unsigned i = 0; i < 4; i++) {
            assert(!memcmp(test_rd_entry(i), before[i], 64));
        }
        opred_open_at[1] = NULL;
        opred_open_object[1] = NULL;
        memcpy(test_rd_vc(TRD_ZONE), &zone_parent, 8);
        test_rd_follow_counters();
        opred_follow_written = 2;
        opred_follow_restored = 2;
    }
    /* A render-only frame: the eye slot 10 recomputed goes back as well. */
    test_rd_follow_swap(&predicted);
    memset(test_rd_camera + RDISP_EYE, 0x33, RDISP_EYE_BYTES);
    memset(eye, 0x33, sizeof(eye));
    test_rd_timing(0.5);
    test_rd_slot10(1);
    assert(test_rd_near(test_rd_seen_entries[2], &m2, 1e-6) &&
           !memcmp(test_rd_camera + RDISP_EYE, eye, sizeof(eye)) && opred_follow_eye == 1);
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_entry(i), before[i], 64));
    }
    /* Stage 2/3 wrote the bank in this call: it already follows the swap, nothing written twice. */
    rdisp_cam_open_count = 4;
    assert(!rdisp_follow_enter(1) && opred_follow_rdisp == 1);
    rdisp_cam_open_count = 0;
    assert(rdisp_follow_enter(0));
    rdisp_follow_leave(1); /* without stage 2/3's write: followed */
    /* Nothing to follow: no swap, a swapped ship outside the camera's chain, a parent that is not the next key, no bank. */
    uint64_t written = opred_follow_written;
    test_rd_follow_unswap();
    test_rd_slot10(0);
    assert(opred_follow_written == written);
    test_rd_follow_swap(&predicted);
    opred_open_object[0] = test_rd_objects[TRD_OTHER];
    test_rd_slot10(0);
    assert(opred_follow_outside == 1 && opred_follow_written == written);
    opred_open_object[0] = test_rd_objects[TRD_SHIP];
    *(unsigned char **)test_rd_vc(TRD_SHIP) = test_rd_objects[TRD_SECTOR];
    test_rd_slot10(0);
    assert(opred_follow_parent == 1 && opred_follow_written == written);
    *(unsigned char **)test_rd_vc(TRD_SHIP) = test_rd_objects[TRD_ZONE];
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = NULL;
    test_rd_slot10(0);
    assert(opred_follow_table == 1 && opred_follow_written == written);
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA) = test_rd_camera;
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_entry(i), before[i], 64));
    }
    assert(!opred_failures && test_rd_calls == 7);
    /* X4 rewrites a followed entry in slot 10: the bank stays X4's, counted, no failure (stop 184 until 6 Dec). */
    test_rd_foreign_entry = 1;
    test_rd_slot10(0);
    test_rd_foreign_entry = 0;
    assert(!opred_failures && opred_follow_replaced == 1 && memcmp(test_rd_entry(2), before[2], 64) &&
           !rfol_open);
    for (unsigned i = 0; i < 4; i++) {
        memcpy(test_rd_entry(i), before[i], 64);
    }
    test_rd_follow_view_change(&predicted);
    test_rd_follow_swap(&predicted);
    /* An exception in slot 10: the wrapper's __finally puts the bank back. */
    test_rd_throw = 1;
    assert(test_rd_slot10_throwing());
    test_rd_throw = 0;
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_entry(i), before[i], 64));
    }
    assert(opred_follow_restored == 1 && !opred_failures && !rfol_open);
    render_rng_failures = 0;
    render_rng_stage = "idle";
    /* Nested: a follow already open fails closed. */
    rfol_open = 1;
    assert(!rdisp_follow_enter(0) && opred_failures == 1 && !strcmp(opred_stage, "follow_nested"));
    rfol_open = 0;
    test_rd_follow_unswap();
    test_rd_follow_counters();
    opred_stage = "off";
    rdisp_is_a_override = NULL;
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
}
/* The other cameras follow what they hang from (rdisp_others_enter): the universe's list holds the player camera and a
 * cutscene camera mounted in a moving ship (the caller's cockpit). */
static void test_rd_cut_bank(const rdisp_xf *anchor_pose) {
    unsigned char *table = test_rd_cut + RDISP_TABLE + TRD_BANK * RDISP_TABLE_STRIDE;
    float f[16];
    rdisp_xf m[4];
    m[1] = test_rd_cut_k;
    rdisp_compose(&m[1], anchor_pose, &m[2]);
    rdisp_compose(&m[2], &test_rd_z, &m[3]);
    rdisp_compose(&m[3], &test_rd_q, &m[0]);
    unsigned char *keys[4] = {NULL, test_rd_cut_anchor, test_rd_objects[TRD_ZONE],
                              test_rd_objects[TRD_SECTOR]};
    *(unsigned char **)table = test_rd_cut_anchor;
    *(uint64_t *)(table + RDISP_TABLE_CAPACITY) = RDISP_TABLE_INLINE;
    *(uint64_t *)(table + RDISP_TABLE_COUNT) = 4;
    for (unsigned i = 0; i < 4; i++) {
        memcpy(table + RDISP_TABLE_ENTRIES + i * RDISP_ENTRY, &keys[i], 8);
        test_rd_floats(&m[i], f);
        memcpy(test_rd_cut_entry(i), f, 64);
    }
}
static void test_rd_cut_counters(void) {
    rdisp_oth_cameras = rdisp_oth_written = rdisp_oth_restored = rdisp_oth_eye = rdisp_oth_foreign =
            rdisp_oth_table = rdisp_oth_parent = rdisp_oth_full = 0;
}
static void test_rd_others(void) {
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    gate_tick_hz = 30;
    rf_fps = 60;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rd_is_a;
    test_rd_engine();
    test_rd_reset(RDISP_EXTRAPOLATE, RDISP_EXTRAPOLATE);
    test_rd_cut_counters();
    memset(test_rd_cut, 0, sizeof(test_rd_cut));
    memset(test_rd_cut + RDISP_EYE, 0x44, RDISP_EYE_BYTES);
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA_LIST) = test_rd_camera;
    *(unsigned char **)(test_rd_universe + RDISP_CAMERA_LIST + 8) = test_rd_cut;
    *(uint64_t *)(test_rd_universe + RDISP_CAMERA_LIST_COUNT) = 2;
    test_rd_xf(&test_rd_cut_k, 0, 0.1, 0.4, 1.2, 2.0);
    test_rd_cut_anchor = test_rd_objects[TRD_OTHER];
    test_rd_cut_on = 1;
    /* Two steps (extrapolate: step frames drawn as simulated, nothing displaced, nothing written). */
    stats.issued = 10;
    test_rd_world(1);
    test_rd_cut_bank(&test_rd_o);
    test_rd_slot10(0);
    stats.issued = 11;
    test_rd_world(2);
    test_rd_cut_bank(&test_rd_o);
    test_rd_slot10(0);
    assert(!rdisp_oth_written && !rdisp_oth_cameras);
    unsigned char before[4][64], eye[RDISP_EYE_BYTES];
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_cut_entry(i), 64);
    }
    memcpy(eye, test_rd_cut + RDISP_EYE, sizeof(eye));
    /* A render-only frame half a step on: the caller's ship drawn advanced by stage 3; the cutscene camera's entry inside it
     * stays, its zone, sector and root follow the drawn ship (the player camera is not one of the others). */
    test_rd_render(0.5);
    rdisp_xf o, s, c, m2, m3, m0;
    test_rd_poses(2.5, &c, &s, &o);
    assert(test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5) && rdisp_oth_cameras == 1 &&
           rdisp_oth_written == 1);
    rdisp_compose(&test_rd_cut_k, &o, &m2);
    rdisp_compose(&m2, &test_rd_z, &m3);
    rdisp_compose(&m3, &test_rd_q, &m0);
    assert(!memcmp(test_rd_cut_seen[1], before[1], 64) && test_rd_near(test_rd_cut_seen[2], &m2, 1e-5));
    assert(test_rd_near(test_rd_cut_seen[3], &m3, 1e-5) && test_rd_near(test_rd_cut_seen[0], &m0, 1e-5));
    /* Everything back bit for bit, the eye slot 10 recomputed too (a render-only frame). */
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_cut_entry(i), before[i], 64));
    }
    assert(!memcmp(test_rd_cut + RDISP_EYE, eye, sizeof(eye)) && rdisp_oth_restored == 1 &&
           rdisp_oth_eye == 1 && !rdisp_other_open);
    assert(rdisp_check() && !rdisp_failures && test_rd_engine_blocks());
    /* Status: the others' counters at the end. */
    char text[2048];
    assert(rdisp_status(text, sizeof(text)) &&
           strstr(text, " failures=0 restored=1 others=1/1/1/1/0/0/0/0") && strlen(text) < 1900);
    /* A camera in a ship drawn as simulated (the station: it does not move): nothing written. */
    test_rd_cut_anchor = test_rd_objects[TRD_STATION];
    test_rd_cut_bank(&test_rd_o);
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_cut_entry(i), 64);
    }
    test_rd_render(0.5);
    assert(rdisp_oth_written == 1 && !memcmp(test_rd_cut_seen[2], before[2], 64));
    /* A displaced member whose cached parent is not the next key: counted, nothing written. */
    test_rd_cut_anchor = test_rd_objects[TRD_OTHER];
    test_rd_cut_bank(&test_rd_o);
    *(unsigned char **)test_rd_vc(TRD_OTHER) = test_rd_objects[TRD_SECTOR];
    test_rd_render(0.5);
    assert(rdisp_oth_parent == 1 && rdisp_oth_written == 1);
    *(unsigned char **)test_rd_vc(TRD_OTHER) = test_rd_objects[TRD_ZONE];
    /* A foreign write into a followed entry: it stays, counted, the gate goes on (X4's own bank). */
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_cut_entry(i), 64);
    }
    test_rd_cut_foreign = 1;
    test_rd_render(0.5);
    test_rd_cut_foreign = 0;
    assert(rdisp_oth_foreign == 1 && rdisp_oth_written == 2 && memcmp(test_rd_cut_entry(2), before[2], 64) &&
           !memcmp(test_rd_cut_entry(3), test_rd_cut_seen[3], 64));
    assert(!rdisp_failures && rdisp_check());
    test_rd_cut_bank(&test_rd_o);
    /* An exception in slot 10: the wrapper's __finally puts the bank back. */
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_cut_entry(i), 64);
    }
    test_rd_throw = 1;
    assert(test_rd_slot10_throwing());
    test_rd_throw = 0;
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_cut_entry(i), before[i], 64));
    }
    assert(rdisp_oth_restored == 2 && !rdisp_other_open);
    render_rng_failures = 0;
    render_rng_stage = "idle";
    /* The own-ship predictor's swap, render-only frames and stage 3 off (the session defaults' other mode): a camera in the
     * own ship follows the presented pose. */
    test_rd_reset(RDISP_OFF, RDISP_OFF);
    rdisp_armed = 0;
    rdisp_active = 0;
    rf_fps = 0;
    test_rd_follow_counters();
    test_rd_cut_counters();
    test_rd_cut_anchor = test_rd_objects[TRD_SHIP];
    test_rd_cut_bank(&test_rd_s);
    for (unsigned i = 0; i < 4; i++) {
        memcpy(before[i], test_rd_cut_entry(i), 64);
    }
    rdisp_xf predicted;
    test_rd_xf(&predicted, 2, 0.05, 250, 4, 50);
    test_rd_follow_swap(&predicted);
    test_rd_slot10(0);
    rdisp_compose(&test_rd_cut_k, &predicted, &m2);
    assert(rdisp_oth_written == 1 && rdisp_oth_restored == 1 && !rdisp_oth_eye &&
           test_rd_near(test_rd_cut_seen[2], &m2, 1e-6));
    for (unsigned i = 0; i < 4; i++) {
        assert(!memcmp(test_rd_cut_entry(i), before[i], 64));
    }
    /* No list (count above the list's room): nothing read. */
    *(uint64_t *)(test_rd_universe + RDISP_CAMERA_LIST_COUNT) = RDISP_CAMERA_LIST_MAX + 1;
    test_rd_slot10(0);
    assert(rdisp_oth_table == 1 && rdisp_oth_written == 1);
    test_rd_follow_unswap();
    test_rd_follow_counters();
    opred_stage = "off";
    test_rd_cut_counters();
    test_rd_cut_on = 0;
    memset(test_rd_universe, 0, sizeof(test_rd_universe));
    rdisp_is_a_override = NULL;
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
}
/* The display clock (native_gate_render_clock) and the judder counters: the steady clock on synthetic presentation times
 * (reset, a steady 2-frame cadence at 0.25/0.75, a late permit clamped and slewed back, a jump resets), the judder of both
 * schemes, arming; through the render wrapper a step frame of 'steady' drawn at the clock's offset. */
static void test_rd_clock(void) {
    const int64_t step = 1000000;
    rdisp_clock_mode = RDISP_CLOCK_STEADY;
    rdisp_clock_valid = 0;
    rdisp_clock_resets = 0;
    assert(rdisp_steady(0, 5, 0) == 0.0);
    double s = rdisp_steady(10 * step, 5, step);
    assert(s == RDISP_CLOCK_TARGET && rdisp_clock_resets == 1);
    /* A steady cadence: two frames a step, half a step apart; the clock settles at 0.25 and 0.75, the advance exactly 0.5. */
    int64_t p = 10 * step;
    uint64_t n = 5;
    for (unsigned k = 1; k <= 400; k++) {
        p += step / 2;
        if (!(k & 1)) {
            ++n;
        }
        s = rdisp_steady(p, n, step);
    }
    assert(fabs(s - 0.25) < 0.01 && rdisp_clock_resets == 1);
    p += step / 2;
    s = rdisp_steady(p, n, step);
    assert(fabs(s - 0.75) < 0.01);
    /* A late permit: a third frame with the same N clamps at 1; the next step comes late too and the clock slews back. */
    p += step / 2;
    s = rdisp_steady(p, n, step);
    assert(s == 1.0);
    p += step / 2;
    ++n;
    s = rdisp_steady(p, n, step);
    assert(s > 0.5 && s < 1.0 && rdisp_clock_resets == 1);
    /* N jumped (a stall, a join): reset at the target. */
    p += step / 2;
    n += 10;
    s = rdisp_steady(p, n, step);
    assert(s == RDISP_CLOCK_TARGET && rdisp_clock_resets == 2);
    /* The judder: the drawn time's advance against the presentation's. */
    const int64_t unit = 1000;
    rdisp_judder_valid = 0;
    rdisp_judder_n = rdisp_judder_stalls = rdisp_judder_skips = 0;
    rdisp_judder_sum2 = rdisp_judder_max = 0;
    rdisp_judder_note(1000, 7, 0.0, unit);
    rdisp_judder_note(1500, 7, 0.5, unit);
    rdisp_judder_note(2000, 8, 0.0, unit);
    assert(rdisp_judder_n == 2 && rdisp_judder_sum2 < 1e-12 && !rdisp_judder_stalls && !rdisp_judder_skips);
    rdisp_judder_note(2500, 9, 0.0, unit); /* a whole step in half a step: 0.5 too far */
    rdisp_judder_note(3000, 9, 0.0, unit); /* none in half a step: 0.5 short */
    assert(rdisp_judder_n == 4 && rdisp_judder_skips == 1 && rdisp_judder_stalls == 1 &&
           fabs(rdisp_judder_max - 0.5) < 1e-12);
    rdisp_judder_note(2900, 9, 0.5, unit);
    assert(rdisp_judder_n == 4); /* not after the previous presentation: not counted */
    rdisp_judder_note(4000, 20, 0.0, unit);
    assert(rdisp_judder_n == 4); /* N jumped */
    /* Arming: 'gap' or 'steady' before the start, the same after. */
    assert(rdisp_clock_of("gap", 3) == RDISP_CLOCK_GAP && rdisp_clock_of("steady", 6) == RDISP_CLOCK_STEADY &&
           rdisp_clock_of("jitter", 6) < 0 && rdisp_clock_of(NULL, 0) < 0);
    assert(rdisp_clock_arm(RDISP_CLOCK_GAP, 0) && rdisp_clock_mode == RDISP_CLOCK_GAP &&
           !rdisp_clock_arm(-1, 0));
    assert(rdisp_clock_arm(RDISP_CLOCK_STEADY, 0) && rdisp_clock_arm(RDISP_CLOCK_STEADY, 1) &&
           !rdisp_clock_arm(RDISP_CLOCK_GAP, 1));
    /* Through the render wrapper: in 'steady' a step frame is drawn at the clock's offset too (a reset puts it at 0.5). */
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    gate_tick_hz = 30;
    rf_fps = 60;
    stats.active = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    rdisp_is_a_override = test_rd_is_a;
    test_rd_engine();
    test_rd_reset(RDISP_OFF, RDISP_EXTRAPOLATE);
    test_rd_step(70, 1);
    rdisp_clock_valid = 0;
    test_rd_step(71, 2);
    rdisp_xf o, sh, c;
    test_rd_poses(2.5, &c, &sh, &o);
    assert(rdisp_step_frames == 1 && fabs(rdisp_s_last - 0.5) < 1e-9 &&
           test_rd_near(test_rd_seen_pose[TRD_OTHER], &o, 1e-5) && test_rd_engine_blocks());
    char text[2048];
    assert(rdisp_status(text, sizeof(text)) && strstr(text, " clock=steady clock_resets=") &&
           strstr(text, " judder_x1000=") && strlen(text) < 1990);
    rdisp_clock_mode = RDISP_CLOCK_GAP;
    rdisp_clock_valid = 0;
    rdisp_judder_valid = 0;
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_is_a_override = NULL;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    *(unsigned char **)(X4P(RDISP_UNIVERSE)) = NULL;
    *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
}
/* RENDER_PACE: drawn times paired with the presents that show them (a midstep's with a midstep present, any other with a
 * FrameTick's), the advance and the drawn speed per shown frame; a cancelled midstep dropped, a present without a frame
 * unpaired, a long gap and a jump started anew, a full queue, the window reset by the status. */
static void test_rd_pace_reset(void) {
    memset(&rpace_all, 0, sizeof(rpace_all));
    memset(&rpace_win, 0, sizeof(rpace_win));
    rpace_head = rpace_count = 0;
    rpace_have_last = 0;
    rpace_dropped = rpace_unpaired = rpace_gaps = rpace_overflow = 0;
    for (unsigned k = 0; k < RPACE_KINDS; k++) {
        rpace_late[k] = 0;
        rpace_late_n[k] = 0;
    }
}
static void test_rd_pace(void) {
    unsigned saved_hz = gate_tick_hz;
    gate_tick_hz = 30;
    const int64_t step = rf_freq() / 30;
    test_rd_pace_reset();
    rpace_present(0, 1000);
    assert(rpace_unpaired == 1 && !rpace_have_last); /* nothing drawn yet */
    /* Step frame N at 0 and the midstep at 0.5, shown half a step apart: every advance 0.5, the speed 1. */
    int64_t p = 1000 * step;
    for (unsigned k = 0; k < 40; k++) {
        rpace_drawn(100.0 + k, RPACE_KIND_STEP, 0);
        rpace_present(0, p);
        p += step / 2;
        rpace_drawn(100.5 + k, RPACE_KIND_MID, 0);
        rpace_present(1, p);
        p += step / 2;
    }
    assert(rpace_all.n == 79 && rpace_win.n == 79 && !rpace_dropped && rpace_unpaired == 1 &&
           !rpace_all.stalls && !rpace_gaps);
    assert(rpace_pct(rpace_all.hist_a, rpace_all.n, 100) == 515 &&
           rpace_pct(rpace_all.hist_a, rpace_all.n, 900) == 515);
    assert(rpace_pct(rpace_all.hist_r, rpace_all.n, 100) == 1015 &&
           rpace_pct(rpace_all.hist_r, rpace_all.n, 900) == 1015);
    assert(fabs(rpace_all.sum_j2) < 1e-6);
    /* A cancelled midstep: its frame waits until the next FrameTick present drops it; that present shows a whole step. */
    rpace_drawn(140.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    p += step / 2;
    rpace_drawn(140.5, RPACE_KIND_MID, 0);
    rpace_drawn(141.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    p += step / 2;
    assert(rpace_dropped == 1 && rpace_all.n == 81 && fabs(rpace_last_d - 141.0) < 1e-12);
    /* The same drawn time twice (a stall): advance 0. */
    rpace_drawn(141.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    p += step / 2;
    assert(rpace_all.n == 82 && rpace_all.stalls == 1);
    /* A present over RPACE_GAP_MS later (a save) and a jump of the drawn time: no sample, started anew. */
    p += rf_freq();
    rpace_drawn(142.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    assert(rpace_gaps == 1 && rpace_all.n == 82);
    p += step / 2;
    rpace_drawn(160.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    assert(rpace_gaps == 2 && rpace_all.n == 82);
    p += step / 2;
    rpace_drawn(160.5, RPACE_KIND_MID, 0);
    rpace_present(1, p);
    assert(rpace_all.n == 83);
    /* A full queue drops its oldest frame. */
    for (unsigned k = 0; k < RPACE_QUEUE + 1; k++) {
        rpace_drawn(170.0 + k, RPACE_KIND_STEP, 0);
    }
    assert(rpace_overflow == 1 && rpace_count == RPACE_QUEUE);
    char text[1024];
    assert(rpace_status(text, sizeof(text)) &&
           strstr(text,
                  "clock=gap dropped=1 unpaired=1 gaps=2 overflow=1 auto=0/0/0/0 late_us=0/0/0 n=83 ") &&
           strstr(text, " w_n=83 ") && strstr(text, " adv_x1000=515/515/515 ") && strlen(text) < 700);
    assert(rpace_status(text, sizeof(text)) && strstr(text, " n=83 ") &&
           strstr(text, " w_n=0 ")); /* the window starts anew */
    /* The calibration: each kind's real presents against its estimates, a moving mean (the first sets it), a late one over a
     * tenth of a second ignored, frames without an estimate not counted. */
    test_rd_pace_reset();
    const int64_t ms = rf_freq() / 1000;
    p = 5000 * step;
    rpace_drawn(10.0, RPACE_KIND_STEP, p - 2 * ms);
    rpace_present(0, p);
    assert(rpace_late_of(RPACE_KIND_STEP) == 2 * ms);
    p += step / 2;
    rpace_drawn(10.5, RPACE_KIND_MID, p - 3 * ms);
    rpace_present(1, p);
    assert(rpace_late_of(RPACE_KIND_MID) == 3 * ms);
    p += step / 2;
    rpace_drawn(11.0, RPACE_KIND_STEP, p - 10 * ms);
    rpace_present(0, p);
    assert(rpace_late_of(RPACE_KIND_STEP) == 2 * ms + (8 * ms) / 8);
    p += step / 2;
    rpace_drawn(11.5, RPACE_KIND_RENDER, p - ms);
    rpace_present(0, p);
    assert(rpace_late_of(RPACE_KIND_RENDER) == ms);
    p += step / 2;
    rpace_drawn(12.0, RPACE_KIND_STEP, p - 200 * ms);
    rpace_present(0, p);
    assert(rpace_late_of(RPACE_KIND_STEP) == 3 * ms);
    p += step / 2;
    rpace_drawn(12.5, RPACE_KIND_MID, 0);
    rpace_present(1, p);
    assert(rpace_late_of(RPACE_KIND_MID) == 3 * ms && rpace_late_n[RPACE_KIND_MID] == 1);
    assert(rpace_late_of(-1) == 0 && rpace_late_of(RPACE_KINDS) == 0);
    assert(rpace_status(text, sizeof(text)) && strstr(text, " late_us=3000/1000/3000 "));
    test_rd_pace_reset();
    gate_tick_hz = saved_hz;
}
/* The smooth clock (native_gate_render_clock 'smooth'): it runs at the measured step period, not the tick: steps 1.2 ticks
 * apart (a game behind real time) with two frames a step settle at an advance of half a step a frame (within 3%), where
 * 'steady' would pin at the clamp; a late step clamps at 1 and the clock comes back; N jumping resets; arming. */
static void test_rd_smooth(void) {
    const int64_t step = 1000000, period = 6 * step / 5;
    rdisp_clock_valid = 0;
    rdisp_clock_resets = 0;
    assert(rdisp_smooth(0, 5, 0, 0) == 0.0);
    double s = rdisp_smooth(10 * step, 5, step, period);
    assert(s == RDISP_CLOCK_TARGET && rdisp_clock_resets == 1);
    int64_t p = 10 * step;
    uint64_t n = 5;
    double prev = -1, low = 9, high = -9;
    for (unsigned k = 1; k <= 400; k++) {
        p += period / 2;
        if (!(k & 1)) {
            ++n;
        }
        s = rdisp_smooth(p, n, step, period);
        if (k > 300) {
            const double d = (double)n + s - prev;
            if (d < low) {
                low = d;
            }
            if (d > high) {
                high = d;
            }
        }
        prev = (double)n + s;
    }
    assert(low > 0.485 && high < 0.515 && rdisp_clock_resets == 1 && s > 0.2 && s < 0.3);
    /* the same cadence with the tick as the unit (no period yet, or an implausible one) runs at the tick */
    assert(rdisp_smooth(p + period / 2, n, step, 0) > s);
    /* a late step: the same N for three frames reaches the clamp, the step's arrival comes back inside */
    p += period;
    for (unsigned k = 0; k < 3; k++) {
        p += period / 2;
        s = rdisp_smooth(p, n, step, period);
    }
    assert(s == 1.0);
    p += period / 2;
    ++n;
    s = rdisp_smooth(p, n, step, period);
    assert(s > 0.4 && s < 0.6 && rdisp_clock_resets == 1);
    /* N jumped (a stall, a join): anew at the target */
    p += period / 2;
    n += 10;
    s = rdisp_smooth(p, n, step, period);
    assert(s == RDISP_CLOCK_TARGET && rdisp_clock_resets == 2);
    /* arming and the status name */
    assert(rdisp_clock_of("smooth", 6) == RDISP_CLOCK_SMOOTH && rdisp_clock_arm(RDISP_CLOCK_SMOOTH, 0) &&
           rdisp_clock_mode == RDISP_CLOCK_SMOOTH);
    assert(rdisp_clock_arm(RDISP_CLOCK_SMOOTH, 1) && !rdisp_clock_arm(RDISP_CLOCK_GAP, 1) &&
           !strcmp(rdisp_clock_names[rdisp_clock_mode], "smooth"));
    rdisp_clock_mode = RDISP_CLOCK_GAP;
    rdisp_clock_valid = 0;
    rdisp_clock_resets = 0;
    /* Its presentations: a step's picture at the next step's pace deadline when no render-only frame fits before it, else the
     * next frame's start; without a deadline the next frame's start; a render-only frame and a midstep as rdisp_present_at. */
    unsigned saved_hz = gate_tick_hz;
    const gate_pace_state saved_pace = gate_pace;
    const int64_t saved_last = rf_last_start, saved_interval = rf_interval, saved_estimate = rf_estimate,
                  saved_start = rf_frame_start;
    const int saved_render = rdisp_render_frame;
    const LONG saved_mid = rmid_open;
    const int64_t saved_present = rmid_present;
    gate_tick_hz = 30;
    const int64_t f = rf_freq(), tick = f / 30, ms = f / 1000, now = rf_qpc();
    rdisp_render_frame = 0;
    rmid_open = 0;
    rf_interval = f / 60;
    rf_estimate = 2 * ms;
    gate_pace.origin = now;
    gate_pace.count = 0; /* the next step's deadline: now + a tick */
    rf_last_start = now - ms; /* a render-only frame (2 ms) fits before it: the next start */
    assert(rdisp_present_smooth() == rf_last_start + rf_interval);
    rf_last_start =
            now + tick - rf_interval + ms; /* the next start a ms after the deadline: the step's FrameTick */
    assert(rdisp_present_smooth() == now + tick);
    gate_pace.origin = 0; /* no deadline (behind): the next start */
    assert(rdisp_present_smooth() == now + tick + ms);
    rdisp_render_frame = 1;
    rf_frame_start = now;
    assert(rdisp_present_smooth() == now + rf_interval);
    rmid_open = 1;
    rmid_present = now + 5 * ms;
    assert(rdisp_present_smooth() == now + 5 * ms);
    gate_tick_hz = saved_hz;
    gate_pace = saved_pace;
    rf_last_start = saved_last;
    rf_interval = saved_interval;
    rf_estimate = saved_estimate;
    rf_frame_start = saved_start;
    rdisp_render_frame = saved_render;
    rmid_open = saved_mid;
    rmid_present = saved_present;
    /* 'auto': behind over 105% of the tick, on time again under 102% (hysteresis), no data or no tick: on time; following. */
    rdisp_auto_behind = 0;
    rdisp_auto_switches = 0;
    assert(!rdisp_auto_is_behind(34000, 30) && !rdisp_auto_is_behind(34900, 30) &&
           rdisp_auto_is_behind(35100, 30) && rdisp_auto_switches == 1);
    assert(rdisp_auto_is_behind(34100, 30) && !rdisp_auto_is_behind(33900, 30) && rdisp_auto_switches == 2);
    assert(rdisp_auto_is_behind(40000, 30) && !rdisp_auto_is_behind(0, 30) && rdisp_auto_switches == 4 &&
           !rdisp_auto_is_behind(40000, 0));
    rdisp_clock_valid = 0;
    rdisp_smooth_p = 0;
    rdisp_smooth_follow(1000, 7, 0.5);
    assert(rdisp_clock_valid && rdisp_clock_n == 7 && rdisp_smooth_d == 7.5 && rdisp_smooth_p == 1000);
    rdisp_smooth_follow(900, 8, 0.0);
    assert(rdisp_smooth_d == 8.0 && rdisp_smooth_p == 1000); /* an earlier estimate keeps the later one */
    {
        const double s2 = rdisp_smooth(1000 + 500000, 8, 1000000, 1000000);
        assert(fabs(s2 - 0.5) < 1e-9);
    } /* continues: +0.5, error 0 */
    assert(rdisp_clock_of("auto", 4) == RDISP_CLOCK_AUTO && rdisp_clock_arm(RDISP_CLOCK_AUTO, 0) &&
           rdisp_clock_mode == RDISP_CLOCK_AUTO);
    rdisp_clock_mode = RDISP_CLOCK_GAP;
    rdisp_clock_valid = 0;
    rdisp_clock_resets = 0;
    rdisp_auto_behind = 0;
    rdisp_auto_switches = 0;
    rdisp_smooth_p = 0;
}
/* Give gap the lower error after switching to steady, then check a pause and an unscored frame. */
static void test_rd_best_return(int64_t step, int64_t p, double dg, double ds) {
    /* Reversed (steady's estimates go wrong): back to gap after RBEST_DWELL more, without a rebase. */
    for (unsigned k = 0; k < 4 * RBEST_DWELL; k++) {
        dg += 0.5;
        ds += (k & 1) ? 0.8 : 0.2;
        p += step / 2;
        const double a[2] = {dg, ds};
        rpace_drawn_alt(ds, RPACE_KIND_STEP, 0, a);
        rpace_present(0, p);
        if (!rdisp_best_pick) {
            break;
        }
    }
    assert(!rdisp_best_pick && !rdisp_best_rebase && rbest_switches == 2);
    /* A present over RPACE_GAP_MS later: no sample (the scores stay), started anew. */
    const uint64_t scored = rbest_n;
    const double ms0 = rbest_ms[0];
    p += rf_freq();
    {
        const double a[2] = {dg + 0.5, ds + 0.5};
        rpace_drawn_alt(dg + 0.5, RPACE_KIND_STEP, 0, a);
        rpace_present(0, p);
    }
    assert(rbest_n == scored && rbest_ms[0] == ms0 && rbest_have);
    /* A frame without the two offsets (another clock) is not scored. */
    p += step / 2;
    rpace_drawn(dg + 1.0, RPACE_KIND_STEP, 0);
    rpace_present(0, p);
    assert(rbest_n == scored);
    char text[1024];
    assert(rpace_status(text, sizeof(text)) && strstr(text, "clock=best ") && strstr(text, " best=0/2/") &&
           strlen(text) < 760);
}
static void test_rd_best_switch(int64_t step) {
    /* Slot 10: gap drawn, both offsets handed on; the steady clock starts at its target. */
    double alt[2];
    int64_t p = 1000 * step;
    uint64_t n = 40;
    rdisp_clock_valid = 0;
    double s = rdisp_best(p, n, step, 0.3, alt);
    assert(s == 0.3 && fabs(alt[0] - 40.3) < 1e-9 && alt[1] == 40.0 + RDISP_CLOCK_TARGET &&
           rdisp_best_frames[0] == 1 && !rdisp_best_frames[1]);
    /* Compare evenly spaced presentations with alternating gap advances of 0.3 and 0.7 steps. */
    double dg = 100.0, ds = 100.0;
    for (unsigned k = 0; k < RBEST_DWELL + 10; k++) {
        dg += (k & 1) ? 0.7 : 0.3;
        ds += 0.5;
        p += step / 2;
        const double a[2] = {dg, ds};
        rpace_drawn_alt(dg, RPACE_KIND_STEP, 0, a);
        rpace_present(0, p);
        if (k + 1 < RBEST_DWELL) {
            assert(!rdisp_best_pick);
        }
    }
    assert(rdisp_best_pick == 1 && rdisp_best_rebase == 1 && rbest_switches == 1 && rbest_ms[1] < 1e-9 &&
           rbest_ms[0] > 0.03 && rbest_ms[0] < 0.04);
    /* The next picture continues from gap's offset (no jump), then the steady clock runs on. */
    n = 60;
    p += step / 2;
    s = rdisp_best(p, n, step, 0.42, alt);
    assert(fabs(s - 0.42) < 1e-5 && !rdisp_best_rebase && fabs(alt[0] - 60.42) < 1e-9 &&
           fabs(alt[1] - 60.42) < 1e-5 && rdisp_best_frames[1] == 1);
    p += step / 4;
    s = rdisp_best(p, n, step, 0.9, alt);
    assert(fabs(s - 0.67) < 0.01 && fabs(alt[0] - 60.9) < 1e-9);
    test_rd_best_return(step, p, dg, ds);
}
/* The step frame includes both samples even without the display layers. */
static void test_rd_best_queue(void) {
    const uint64_t saved_issued = stats.issued;
    const unsigned saved_fps = rf_fps;
    const int saved_active = stats.active;
    const gate_pace_state saved_pace = gate_pace;
    test_rd_pace_reset();
    rbest_reset();
    rdisp_clock_valid = 0;
    stats.active = 1;
    rf_fps = 60;
    stats.issued = 77;
    rf_frame_open = 0;
    rmid_open = 0;
    gate_pace.origin = 0;
    rf_interval = rf_freq() / 60;
    rf_last_start = rf_qpc();
    rdisp_sample();
    assert(rpace_count == 1 && rpace_queue[rpace_head].has_alt && rpace_queue[rpace_head].alt[0] == 77.0 &&
           rpace_queue[rpace_head].alt[1] == 77.0 + RDISP_CLOCK_TARGET && rpace_queue[rpace_head].d == 77.0 &&
           rdisp_s_time == 0.0);
    stats.issued = saved_issued;
    rf_fps = saved_fps;
    stats.active = saved_active;
    gate_pace = saved_pace;
    rf_interval = rf_last_start = 0;
    rdisp_window = 0;
    rdisp_s_time = rdisp_s_world = rdisp_s_camera = 0;
}
static void test_rd_best_slot(unsigned slot) {
    unsigned saved_hz = gate_tick_hz;
    const unsigned saved_slot = stats.slot;
    stats.slot = slot;
    gate_tick_hz = 20;
    const int64_t step = rf_freq() / 20;
    test_rd_pace_reset();
    assert(rdisp_clock_of("best", 4) == RDISP_CLOCK_BEST && rdisp_clock_arm(RDISP_CLOCK_BEST, 0) &&
           rdisp_clock_mode == RDISP_CLOCK_BEST);
    assert(rdisp_clock_arm(RDISP_CLOCK_BEST, 1) && !rdisp_clock_arm(RDISP_CLOCK_GAP, 1) &&
           !strcmp(rdisp_clock_names[rdisp_clock_mode], "best"));
    assert(!rdisp_best_pick && !rdisp_best_rebase && !rbest_switches && !rbest_have);
    test_rd_best_switch(step);
    test_rd_best_queue();
    /* Arming anew resets the pick and the scores. */
    rdisp_best_pick = 1;
    rbest_switches = 3;
    assert(rdisp_clock_arm(RDISP_CLOCK_BEST, 0) && !rdisp_best_pick && !rbest_switches);
    rdisp_clock_mode = RDISP_CLOCK_GAP;
    rdisp_clock_valid = 0;
    rdisp_clock_resets = 0;
    rbest_reset();
    test_rd_pace_reset();
    gate_tick_hz = saved_hz;
    stats.slot = saved_slot;
}
static void test_rd_best(void) {
    static const unsigned slots[] = {1, 2, 3, 8};
    for (unsigned i = 0; i < sizeof(slots) / sizeof(*slots); i++) {
        test_rd_best_slot(slots[i]);
    }
}
static void test_render_display(void) {
    test_rd_math();
    test_rd_offset();
    test_rd_arm();
    test_rd_boot_point();
    test_rd_flow();
    test_rd_glide();
    test_rd_far();
    test_rd_follow();
    test_rd_others();
    test_rd_clock();
    test_rd_smooth();
    test_rd_pace();
    test_rd_best();
    puts("render display: pose arithmetic, display offset, arming (through the Lua binding before the start, image NULL: no engine "
         "read; pins on the first tick), the boot point (no camera, empty bank), extrapolate and interpolate on fake engine memory "
         "through the render wrapper (objects swapped and restored, the camera bank following camera and own ship, predictor swap and "
         "override, stale, snap, re-identified, foreign writes fail closed, exception unwind, nesting), the bank following a "
         "predictor's swap in every frame without render frames (step and render-only, eye, skip after stage 2/3, outside the "
         "chain, parent, no bank, foreign, unwind, nesting), stage 3 beyond the camera's zone (a near zone's ship drawn moving in "
         "its own zone, 40 km out and a zone 400 km off left alone, a change of zone, interpolate, off, arming) and below it (the "
         "own ship's turret turned on in the ship, a chain member skipped, another layer's component left to it) PASS");
}
static void test_render_display_native_image(const char *path) {
    unsigned char *prior = image;
    int saved = rdisp_pins_checked;
    image = test_pmath_map(path);
    rdisp_pins_checked = 0;
    assert(rdisp_pins());
    int32_t d;
    /* The bank reader: the MoveWorker's index, entries at +0x40 of camera+bank*0x2b0, capacity and count, 0x50 a step, rows from +0x10. */
    memcpy(&d, X4P(0x979f1c), 4);
    assert(X4REL(0x979f20u, d) == RDISP_VIEW_INDEX);
    assert(!memcmp(X4P(0x979f20), "\x48\x69\xd8\xb0\x02\x00\x00", 7) &&
           !memcmp(X4P(0x979f2a), "\x4c\x8d\x4b\x40", 4));
    assert(*(uint32_t *)(X4P(0x979f31)) == RDISP_TABLE_CAPACITY - RDISP_TABLE_ENTRIES &&
           X4P(0x979f35)[0] == RDISP_TABLE_INLINE);
    assert(*(uint32_t *)(X4P(0x979f4f)) == RDISP_TABLE_COUNT - RDISP_TABLE_ENTRIES &&
           X4P(0x979f6b)[0] == RDISP_ENTRY && X4P(0x979f74)[0] == RDISP_TABLE);
    /* The refill: the table base camera+0x30+index*0x2b0, the anchor from camera+0x770 stored at the table's start. */
    assert(!memcmp(X4P(0x979d0e), "\x48\x69\xd0\xb0\x02\x00\x00\x48\x83\xc2\x30", 11) &&
           *(uint32_t *)(X4P(0x979a9d)) == 0x770);
    /* The eye: camera+0x890..0x8cf. */
    assert(*(uint32_t *)(X4P(0x983640)) == RDISP_EYE && *(uint32_t *)(X4P(0x983674)) == RDISP_EYE + 0x30);
    /* PropagateCacheFlags: the children vector at vc+0x10, the 0x70-byte, 16-aligned pose block at vc+0x28. */
    assert(!memcmp(X4P(0x3d4794), "\x48\x8d\x53\x10", 4) && !memcmp(X4P(0x3d4842), "\x8d\x4e\x70", 3) &&
           *(uint32_t *)(X4P(0x3d483e)) == 0x10);
    /* The render walk: the block from vc+0x28, aligned mulps from it. */
    assert(!memcmp(X4P(0x3de8af), "\x48\x8b\x46\x28", 4) && !memcmp(X4P(0x3de8cd), "\x0f\x59\x40\x20", 4));
    X4P(0x9799f5)[0] ^= 1;
    rdisp_pins_checked = 0;
    assert(!rdisp_pins());
    X4P(0x9799f5)[0] ^= 1;
    /* The arm path against these bytes: armed pending before the start (no read), the first tick hashes the pins and
     * activates; then the boot point as the file holds it (g_Universe and the bank index zero: no camera yet) through the
     * render wrapper, a step frame and a render-only frame: sample_fail, nothing written. A tampered pin stops (why=pins). */
    unsigned saved_hz = gate_tick_hz, saved_fps = rf_fps;
    int saved_used = used, saved_mode = render_rng_mode;
    uint64_t saved_issued = stats.issued;
    gate_tick_hz = 30;
    rf_fps = 60;
    used = 0;
    rdisp_pins_checked = 0;
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_failures = 0;
    rdisp_why = "-";
    assert(rdisp_arm(1, RDISP_EXTRAPOLATE, 0) && rdisp_arm(0, RDISP_EXTRAPOLATE, 0) && rdisp_pending &&
           !rdisp_active && !rdisp_pins_checked);
    used = 1;
    stats.active = 1;
    stats.issued = 1;
    render_rng_mode = RENDER_RNG_SPLIT;
    rf_ready_flag = 1;
    assert(rdisp_check() && rdisp_pins_checked == 1 && rdisp_active && !strcmp(rdisp_stage, "armed"));
    assert(*(uint64_t *)(X4P(RDISP_UNIVERSE)) == 0 && *(uint32_t *)(X4P(RDISP_VIEW_INDEX)) == 0);
    uint64_t samples = rdisp_samples, fails = rdisp_sample_fail, frames = rdisp_frames;
    unsigned calls = test_rd_calls;
    {
        volatile uint64_t word = 1;
        render_rng_execute(test_rd_slot10_only, NULL, &word, NULL);
    }
    test_rd_timing(0.5);
    {
        volatile uint64_t word = 1;
        InterlockedExchange(&rf_frame_open, 1);
        render_rng_execute(test_rd_slot10_only, NULL, &word, NULL);
        InterlockedExchange(&rf_frame_open, 0);
    }
    assert(test_rd_calls == calls + 2 && rdisp_samples == samples + 1 && rdisp_sample_fail == fails + 1 &&
           rdisp_frames == frames && !rdisp_cam.valid && !rdisp_open && rdisp_check());
    rdisp_restore();
    used = 0;
    rdisp_pins_checked = 0;
    X4P(0x9835a5)[0] ^= 1;
    assert(rdisp_arm(1, RDISP_EXTRAPOLATE, 0));
    used = 1;
    assert(!rdisp_check() && !rdisp_active && !strcmp(rdisp_why, "pins") && rdisp_pins_checked == -1);
    X4P(0x9835a5)[0] ^= 1;
    rdisp_restore();
    rdisp_armed = 0;
    rdisp_active = 0;
    rdisp_camera_mode = rdisp_motion_mode = RDISP_OFF;
    rdisp_stage = "off";
    rdisp_why = "-";
    rdisp_failures = 0;
    rdisp_cam_reset();
    rdisp_items_reset();
    rf_ready_flag = 0;
    rf_gap_first = rf_interval = rf_estimate = rf_frame_start = 0;
    gate_tick_hz = saved_hz;
    rf_fps = saved_fps;
    used = saved_used;
    render_rng_mode = saved_mode;
    stats.issued = saved_issued;
    stats.active = 0;
    render_rng_calls = render_rng_steps = render_rng_unknown = render_rng_ids = 0;
    render_rng_frame = UINT64_MAX;
    rf_slot10_r_us = rf_slot10_step_us = rf_slot10_r_calls = 0;
    render_rng_frame_calls = render_rng_frame_steps = render_rng_frame_ids = render_rng_entry =
            render_rng_exit = 0;
    render_rng_stage = "idle";
    rdisp_samples = rdisp_sample_fail = rdisp_sample_us = rdisp_sample_us_sum = rdisp_sample_us_max = 0;
    test_rd_calls = 0;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    rdisp_pins_checked = saved;
    puts("render display on X4.exe: the view-bank reader and refill, the eye, PropagateCacheFlags and the render walk pinned with their layouts; "
         "armed pending before the start, pins and activation on the first tick, the boot point without a camera");
}
