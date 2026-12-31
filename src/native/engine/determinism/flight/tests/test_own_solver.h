/* determinism/flight/tests/test_own_solver.h: determinism/flight/own_solver.h on synthetic memory, and with
 * an X4.exe its call site and X4's own solver (constructed and stepped in a private copy of the image; no
 * game runs here). */
/* A solver of our own: the block points into itself at word 100, substeps as X4's loop, the velocities go a
 * quarter of the way to the wanted ones per substep, the pose moves along. */
static unsigned test_osolv_runs;
static uint64_t test_osolv_fake(void *block, void *acceleration, void *local, void *pose, void *velocity) {
    unsigned char *b = block;
    double step, time, done;
    float *p = pose, *v = velocity;
    uint64_t self;
    memcpy(&self, b + 800, 8);
    assert(self == (uint64_t)(uintptr_t)(b + 0x1234));
    memcpy(&step, b, 8);
    memcpy(&time, b + 0x40, 8);
    memcpy(&done, b + 0x218, 8);
    (void)acceleration;
    (void)local;
    while (done < time) {
        for (unsigned i = 0; i < 3; i++) {
            double want;
            memcpy(&want, b + OSOLV_LINEAR + OSOLV_WANT + 8 * i, 8);
            v[i] += 0.25f * ((float)want - v[i]);
            p[i] += v[i] * (float)step;
        }
        done += step;
    }
    memcpy(b + 0x218, &done, 8);
    ++test_osolv_runs;
    return 1;
}
static void test_osolv_fake_request(void *sub, double value, int axis, double epsilon) {
    (void)epsilon;
    unsigned char *s = sub;
    memcpy(s + OSOLV_WANT + 8 * axis, &value, 8);
    memcpy(s + OSOLV_WANT_PLAIN + 8 * axis, &value, 8);
}
static __declspec(align(16)) unsigned char test_osolv_controller[0x19600];
static void test_osolv_block(unsigned char *b) {
    const double step = 0.02, dt = 1.0 / 35.0, one = 1.0;
    const uint64_t self = (uint64_t)(uintptr_t)(b + 0x1234);
    memset(b, 0, OSOLV_BYTES);
    memcpy(b, &step, 8);
    memcpy(b + 0x10, &dt, 8);
    memcpy(b + 800, &self, 8);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(b + OSOLV_LINEAR + OSOLV_WANT_GAIN + 8 * i, &one, 8);
        memcpy(b + OSOLV_ANGULAR + OSOLV_WANT_GAIN + 8 * i, &one, 8);
    }
}
/* X4's part of a step: the clock, a wanted velocity (and one word the module does not know),
 * then the call through the hook. */
static void test_osolv_x4_step(uint64_t tick, double want_z, float extra) {
    unsigned char *c = test_osolv_controller, *b = c + OSOLV_AT;
    double step, left, dt, time;
    stats.issued = tick;
    memcpy(&step, b, 8);
    memcpy(&left, b + 8, 8);
    memcpy(&dt, b + 16, 8);
    memcpy(&time, b + 0x40, 8);
    const double x = dt + left, n = floor(x / step);
    const int32_t sub = (int32_t)n;
    left = x - n * step;
    time += dt;
    memcpy(b + 8, &left, 8);
    memcpy(b + 0x18, &sub, 4);
    memcpy(b + 0x40, &time, 8);
    test_osolv_fake_request(b + OSOLV_LINEAR, want_z, 2, 0);
    memcpy(b + 0x5000, &extra, 4);
    assert(osolv_hook(b, c + 0x1a0, c + 0x1c0, c + 0x100, c + 0x160) == 1);
}
static void test_own_solver(void) {
    const uint32_t active = stats.active;
    const uint64_t issued = stats.issued, last = opred_last_tick;
    const unsigned slot = stats.slot, horizon = opred_horizon;
    const DWORD ui = ui_thread;
    unsigned char *const held = pnat_controller;
    static opred_slot saved;
    saved = opred_slots[0];
    unsigned (*const throttle)(unsigned, uint64_t, unsigned, double *) = opred_throttle_path;
    opred_throttle_path = NULL;
    /* Classes, the clock. */
    assert(osolv_class(0) == OSOLV_OTHER && osolv_class(1) == OSOLV_CLOCK && osolv_class(8) == OSOLV_CLOCK &&
           osolv_class(9) == OSOLV_OTHER);
    assert(osolv_class((OSOLV_LINEAR + OSOLV_WANT) / 8) == OSOLV_WANTED &&
           osolv_class((OSOLV_ANGULAR + OSOLV_WANT_PLAIN) / 8 + 2) == OSOLV_WANTED &&
           osolv_class((OSOLV_ANGULAR + OSOLV_WANT_FLAG) / 8) == OSOLV_WANTED &&
           osolv_class((OSOLV_LINEAR + OSOLV_WANT) / 8 + 6) == OSOLV_OTHER);
    assert(osolv_memory() && !((uintptr_t)osolv_work & 15u) && !((uintptr_t)osolv_posts & 15u));
    memset(osolv_notes, 0, sizeof(osolv_notes));
    memset(osolv_held, 0, sizeof(osolv_held));
    memset(osolv_deltas, 0, OSOLV_RING * sizeof(osolv_delta));
    memset(osolv_stats, 0, sizeof(osolv_stats));
    test_osolv_block((unsigned char *)osolv_work->words);
    assert(osolv_clock(osolv_work));
    {
        double left, time;
        int32_t sub;
        memcpy(&left, osolv_work->words + 1, 8);
        memcpy(&sub, (unsigned char *)osolv_work->words + 0x18, 4);
        memcpy(&time, osolv_work->words + 8, 8);
        assert(sub == 1 && fabs(left - (1.0 / 35.0 - 0.02)) < 1e-15 && fabs(time - 1.0 / 35.0) < 1e-15);
    }
    osolv_work->words[0] = 0;
    assert(!osolv_clock(osolv_work) && !osolv_step()); /* no substep: X4's loop would never end */
    /* Flying: the own controller's calls through the hook, the replays against them. */
    memset(test_osolv_controller, 0, sizeof(test_osolv_controller));
    test_osolv_block(test_osolv_controller + OSOLV_AT);
    {
        float axes[3] = {1, 1, 1};
        for (unsigned i = 0; i < 3; i++) {
            memcpy(test_osolv_controller + 0x110 + 20 * i, &axes[i], 4);
        }
        const float limits[6] = {60, 60, 200, 60, 60, 200};
        memcpy(test_osolv_controller + OSOLV_AT + OSOLV_LIMITS, limits, sizeof(limits));
    }
    stats.active = 1;
    stats.slot = 1;
    ui_thread = GetCurrentThreadId();
    pnat_controller = test_osolv_controller;
    osolv_test_fn = test_osolv_fake;
    osolv_test_request = test_osolv_fake_request;
    osolv_armed = 1;
    osolv_failed = 0;
    osolv_checks = 1;
    osolv_draws = 0;
    opred_horizon = 10;
    memset(&opred_slots[0], 0, sizeof(opred_slots[0]));
    opred_slots[0].own = 1;
    const uint64_t own0 = osolv_own, exact0 = osolv_one_exact, one0 = osolv_one;
    char row[2048];
    double want = 0;
    for (uint64_t t = 1; t <= 60; t++) {
        want = t < 15 ? 0.0 : t < 40 ? 100.0 : -30.0;
        test_osolv_x4_step(t, want, (float)(t / 7));
        opred_last_tick = t;
        opred_entry *e = &opred_slots[0].ring[t % OPRED_RING];
        memset(e, 0, sizeof(*e));
        e->tick = t;
        e->u_valid = 1;
        e->u[3] = want / 200.0;
        assert(osolv_frame(t, row, sizeof(row)) > 0);
    }
    assert(osolv_own == own0 + 60 && osolv_one == one0 + 59 && osolv_one_exact == exact0 + 59 &&
           !osolv_failed); /* every step reproduced, word for word */
    assert(osolv_stats[OSOLV_REAL].n == 50 && osolv_stats[OSOLV_REAL].exact == 50);
    assert(osolv_stats[OSOLV_WANT_REAL].n == 50 &&
           osolv_stats[OSOLV_WANT_REAL].max_p <
                   1e-5); /* the unknown word held: our solver does not read it */
    assert(osolv_stats[OSOLV_CHAN].n == 50 &&
           osolv_stats[OSOLV_CHAN].max_p < 1e-3); /* the throttle times its limit is the wish here */
    assert(osolv_stats[OSOLV_PEND].n == 50 &&
           osolv_stats[OSOLV_PEND].max_p > 1.0); /* no records here: the last wish held */
    assert(strstr(row, "tick=60 h=10 call=1 ") && strstr(row, " exact=1 real=0/") &&
           strstr(row, " wish=0,0,-30,0,0,0") && strstr(row, " limits=60,60,200,60,60,200,0,0,0"));
    /* Predicted from channels: the throttle goes from -0.15 to 0.5, the wanted speed by its
     * limit of 200; the fake reaches it. */
    {
        double now[OPRED_CHANNELS] = {0, 0, 0, -0.15, 0, 0, 0}, u[10][OPRED_CHANNELS];
        predict_pose path[OSOLV_RING];
        for (unsigned k = 0; k < 10; k++) {
            memcpy(u[k], now, sizeof(now));
            u[k][3] = 0.5;
        }
        assert(osolv_predict(60, 10, now, (const double (*)[OPRED_CHANNELS])u, path));
        float z;
        memcpy(&z, test_osolv_controller + 0x108, 4);
        assert(fabs(osolv_wanted(osolv_work, 2) - 100.0) < 1e-9 && path[9].p[2] > path[8].p[2] &&
               path[9].p[2] > z);
    }
    /* X4's own block is never written by a replay. */
    {
        static unsigned char keep[sizeof(test_osolv_controller)];
        memcpy(keep, test_osolv_controller, sizeof(keep));
        assert(osolv_replay(50, 60, OSOLV_REAL) && osolv_replay(50, 60, OSOLV_WANT_REAL) &&
               !memcmp(keep, test_osolv_controller, sizeof(keep)));
    }
    /* A contact: X4 finds another velocity; the step itself is still
     * reproduced, the ten-step replay is off. */
    {
        float v = 50.0f;
        memcpy(test_osolv_controller + 0x160, &v, 4);
        test_osolv_x4_step(61, want, 8.0f);
        opred_last_tick = 61;
        opred_slots[0].ring[61 % OPRED_RING].tick = 0;
        assert(osolv_frame(61, row, sizeof(row)) > 0 && strstr(row, " foreign=2/0/50/0 exact=0 real=") &&
               osolv_one_exact == exact0 + 60);
    }
    /* What X4 put in, the state in parts. */
    {
        static char text[OSOLV_DELTAS * 24u + 256u], part[OSOLV_PART * 2u + 256u];
        assert(osolv_delta_text(61, text, sizeof(text)) > 0 && strstr(text, "tick=61 n=") &&
               strstr(text, " foreign=2 put=1:") && !osolv_delta_text(40, text, sizeof(text)));
        assert(osolv_dump_text(0, part, sizeof(part)) > 0 && osolv_dump_text(49, part, sizeof(part)) > 0 &&
               strstr(part, "tick=61 part=49 ") && !osolv_dump_text(50, part, sizeof(part)));
    }
    /* What the predictor asks for: this step's path at the ship's own pose only; the step before's,
     * continued; not when switched off. */
    {
        double now[OPRED_CHANNELS] = {0}, u[11][OPRED_CHANNELS];
        memset(u, 0, sizeof(u));
        predict_pose here, off, path[OPRED_HORIZON_MAX + 2];
        double rates[OPRED_AXES] = {0};
        const double (*uu)[OPRED_CHANNELS] = (const double (*)[OPRED_CHANNELS])u;
        assert(predict_pose_from_bank(osolv_post(61)->pose, &here) &&
               !osolv_path(61, 10, now, uu, &here, rates, 0, path)); /* observe only */
        osolv_draws = 1;
        const uint64_t drawn = osolv_drawn, laid = osolv_laid, continued = osolv_continued,
                       apart = osolv_apart;
        assert(osolv_path(61, 10, now, uu, &here, rates, 0, path) && osolv_drawn == drawn + 1 &&
               osolv_laid == laid);
        const predict_pose plain = path[9];
        assert(!osolv_path(60, 10, now, uu, &here, rates, 0, path));
        predict_pose prior;
        assert(predict_pose_from_bank(osolv_post(60)->pose, &prior) &&
               osolv_path(60, 11, now, uu, &prior, rates, 1, path) && osolv_continued == continued + 1 &&
               !osolv_path(61, 11, now, uu, &here, rates, 1, path));
        /* In another object's space (turned and elsewhere, at rest): the same moves from the drawn pose. With
         * the object moving: its motion too. Too fast to be one: not answered. */
        off = here;
        predict_exp((const double[3]){0, 0.7, 0}, off.r);
        off.p[1] += 500.0;
        predict_rates(&prior, &here, PREDICT_DT, rates);
        assert(osolv_path(61, 10, now, uu, &off, rates, 0, path) && osolv_laid == laid + 1);
        {
            double a[3], b2[3];
            for (unsigned i = 0; i < 3; i++) {
                a[i] = plain.p[i] - here.p[i];
                b2[i] = path[9].p[i] - off.p[i];
            }
            assert(fabs(sqrt(predict_dot3(a, a)) - sqrt(predict_dot3(b2, b2))) < 1e-6 &&
                   fabs(predict_angle(path[9].r, off.r) - predict_angle(plain.r, here.r)) < 1e-6);
        }
        const double z = path[9].p[0] * path[9].p[0] + path[9].p[2] * path[9].p[2];
        rates[0] += 100.0;
        assert(osolv_path(61, 10, now, uu, &off, rates, 0, path) &&
               fabs(path[9].p[0] * path[9].p[0] + path[9].p[2] * path[9].p[2] - z) > 1.0);
        rates[0] += 1e4;
        assert(!osolv_path(61, 10, now, uu, &off, rates, 0, path) && osolv_apart == apart + 1);
        osolv_off = 1;
        assert(!osolv_path(61, 10, now, uu, &here, rates, 0, path));
        osolv_off = 0;
        /* Pushed three steps running: not answered. */
        const uint64_t pushed = osolv_pushes;
        osolv_delta *d = osolv_deltas;
        for (uint64_t t = 59; t <= 61; t++) {
            d[t % OSOLV_RING].foreign_v = 1.0;
        }
        assert(!osolv_path(61, 10, now, uu, &here, rates, 0, path) && osolv_pushes == pushed + 1);
        d[60 % OSOLV_RING].foreign_v = 0;
        assert(osolv_path(61, 10, now, uu, &here, rates, 0, path));
        osolv_draws = 0;
    }
    /* Without assist: a ship of our own that keeps its way, turns as X4's does (a step late, at most 2.67
     * rad/s^2) and thrusts from step 30 on: ten steps ahead exactly, from its poses and the commands alone; a
     * step on the thrust's own start is not known. */
    {
        unsigned char *b = test_osolv_controller + OSOLV_AT;
        static float kept[12];
        memcpy(kept, b + OSOLV_TURNS, sizeof(kept));
        const float turns[12] = {0.5f, 0.6f, 1, 0.78f, 0.8f, 1.03f, 2.67f, 2.67f, 3, 2.67f, 2.67f, 3};
        memcpy(b + OSOLV_TURNS, turns, sizeof(turns));
        static predict_pose truth[80];
        double uu[80][OPRED_CHANNELS];
        memset(uu, 0, sizeof(uu));
        double W[3] = {30, 5, 240}, w[3] = {0};
        predict_pose pose;
        memset(&pose, 0, sizeof(pose));
        pose.r[0] = pose.r[4] = pose.r[8] = 1;
        truth[0] = pose;
        for (unsigned t = 0; t < 80; t++) {
            uu[t][0] = t / 8 % 2 ? 0.9 : -0.3;
            uu[t][1] = 0.6 * sin(t * 0.3);
            uu[t][2] = t > 50 ? -0.4 : 0;
        }
        for (unsigned t = 1; t < 80; t++) {
            for (unsigned i = 0; i < 3; i++) {
                pose.p[i] += W[i] * PREDICT_DT;
            }
            const unsigned ch[3] = {1, 0, 2};
            double step[3], e[9];
            for (unsigned i = 0; i < 3; i++) {
                const double c = uu[t - 1][ch[i]], want = c * (double)turns[(c < 0 ? 0u : 3u) + i],
                             most = (double)turns[9 + i] * PREDICT_DT;
                w[i] = want > w[i] + most ? w[i] + most : want < w[i] - most ? w[i] - most : want;
                step[i] = w[i] * PREDICT_DT;
            }
            if (t >= 29) {
                for (unsigned i = 0; i < 3; i++) {
                    W[i] += 2.0 * pose.r[3 + i]; /* upwards, of the turn this step began with */
                }
            }
            predict_exp(step, e);
            predict_mul(e, pose.r, pose.r);
            truth[t] = pose;
        }
        memset(osolv_free, 0, sizeof(osolv_free));
        double before_thrust = 0, after = 0;
        for (unsigned t = 2; t < 69; t++) {
            double rates[OPRED_AXES];
            predict_pose path[OPRED_HORIZON_MAX + 2];
            predict_rates(&truth[t - 1], &truth[t], PREDICT_DT, rates);
            assert(osolv_free_path(test_osolv_controller, t, 10, uu[t],
                                   (const double (*)[OPRED_CHANNELS])uu + t + 1, &truth[t], rates, 0, path));
            assert(predict_angle(path[9].r, truth[t + 10].r) < 1e-6);
            const double d = predict_distance(&path[9], &truth[t + 10]);
            if (t < 20 && d > before_thrust) {
                before_thrust = d;
            }
            if (t > 34 && d > after) {
                after = d;
            }
        }
        assert(before_thrust < 1e-6 && after < 0.6 && osolv_free[68 % OSOLV_RING].tick == 68);
        const float none = 0;
        memcpy(b + OSOLV_TURNS, &none, 4);
        predict_pose path[1];
        double rates[OPRED_AXES] = {0};
        assert(!osolv_free_path(test_osolv_controller, 1, 1, uu[0], (const double (*)[OPRED_CHANNELS])uu,
                                &truth[0], rates, 0, path));
        memcpy(b + OSOLV_TURNS, kept, sizeof(kept));
        memset(osolv_free, 0, sizeof(osolv_free));
    }
    /* Autoroll: off in the options stays off; a banked ship rolls upright while nobody
     * rolls and its nose is not far up. */
    {
        osolv_state *w = osolv_work;
        int32_t mode = 0;
        memset(w->pose, 0, sizeof(w->pose));
        w->pose[4] = w->pose[9] = w->pose[14] = 1.0f;
        memcpy((unsigned char *)w->words + OSOLV_AUTOROLL, &mode, 4);
        osolv_autoroll(w, 0);
        memcpy(&mode, (unsigned char *)w->words + OSOLV_AUTOROLL, 4);
        assert(mode == 0);
        static const struct {
            float bank, nose;
            double roll;
            int32_t from, to;
        } plan[] = {{0, 0, 0, 2, 1},
                    {0.1f, 0, 0, 1, 2},
                    {0.1f, 0, 0.5, 2, 1},
                    {0.1f, 0.95f, 0, 2, 1},
                    {0.1f, -0.9f, 0, 1, 2}};
        for (unsigned i = 0; i < sizeof(plan) / sizeof(*plan); i++) {
            mode = plan[i].from;
            memcpy((unsigned char *)w->words + OSOLV_AUTOROLL, &mode, 4);
            w->pose[5] = plan[i].bank;
            w->pose[13] = plan[i].nose;
            osolv_autoroll(w, plan[i].roll);
            memcpy(&mode, (unsigned char *)w->words + OSOLV_AUTOROLL, 4);
            assert(mode == plan[i].to);
        }
    }
    /* The mouse: the channel follows it exactly, beside a held key, cut at 1; the model's answer stays when a
     * turning key or the stick changed, and for yaw and roll in a roll. */
    {
        opred_held now, then;
        memset(&now, 0, sizeof(now));
        then = now;
        double un[OPRED_CHANNELS] = {0.2, -0.4, 0, 1, 0, 0, 0}, u2[OPRED_CHANNELS] = {9, 9, 9, 9, 9, 9, 9};
        now.cursor[0] = 0.2f;
        now.cursor[1] = -0.1f;
        then.cursor[0] = 0.5f;
        then.cursor[1] = -0.9f; /* a key holds pitch at -0.3 beside the mouse */
        opred_mouse(&now, un, &then, 0, u2);
        assert(fabs(u2[0] - 0.5) < 1e-6 && u2[1] == -1.0 && u2[2] == 0 && u2[3] == 9);
        const double marked[OPRED_CHANNELS] = {9, 9, 9, 9, 9, 9, 9};
        memcpy(u2, marked, sizeof(u2));
        then.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 0xd)] = 1;
        opred_mouse(&now, un, &then, 0, u2);
        assert(fabs(u2[0] - 0.5) < 1e-6); /* the throttle key */
        memcpy(u2, marked, sizeof(u2));
        then.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 2)] = 1;
        opred_mouse(&now, un, &then, 0, u2);
        assert(u2[0] == 9 && u2[1] == 9);
        then.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 2)] = 0;
        then.range[(unsigned)opred_index(pstk_replay_ranges, OPRED_RANGES, 1)] = 0.5f;
        opred_mouse(&now, un, &then, 0, u2);
        assert(u2[0] == 9);
        then.range[(unsigned)opred_index(pstk_replay_ranges, OPRED_RANGES, 1)] = 0;
        {
            opred_held a, b;
            memset(&a, 0, sizeof(a));
            b = a;
            unsigned differ = 0;
            double uu[OPRED_CHANNELS] = {0.2, -0.1, 0, 1, 0, 0, 0}; /* the stick: added to the mouse */
            a.cursor[0] = 0.2f;
            a.cursor[1] = -0.1f;
            assert(opred_sums(&a, uu, &differ) == 3 && !differ);
            b.cursor[0] = 0.3f;
            b.range[0] = 0.5f;
            b.range[2] = -0.4f;
            opred_mouse(&a, uu, &b, 1, uu);
            assert(fabs(uu[0] - 0.8) < 1e-6 && uu[1] == 0 && fabs(uu[2] + 0.4) < 1e-6 && uu[3] == 1);
            uu[2] = -0.2;
            assert(opred_sums(&b, uu, &differ) == 2 && differ == 1);
            uu[0] = 0.2;
            uu[1] = -0.1;
            uu[2] = 0;
            assert(opred_sums(&a, uu, &differ) == 2); /* a curve: until the stick says otherwise */
            uu[0] = 0.8;
            uu[1] = 0;
            uu[2] = -0.4;
            assert(opred_sums(&b, uu, &differ) == 3 && !differ);
            /* keys: a roll, a diagonal turn beside the mouse, strafing;
             * another key down is told from these */
            opred_held c;
            memset(&c, 0, sizeof(c));
            c.cursor[0] = 0.3f;
            c.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 0x12)] = 1;
            c.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 0x70)] = 1;
            c.state[(unsigned)opred_index(pstk_replay_states, OPRED_STATES, 9)] = 1;
            opred_mouse(&a, uu, &c, 3, uu);
            assert(fabs(uu[0] + 0.7) < 1e-6 && uu[1] == -1 && uu[2] == 1 && uu[4] == -1 && uu[5] == 0);
            assert(opred_sums(&c, uu, &differ) == 3);
            uu[4] = 0;
            assert(opred_sums(&c, uu, &differ) == 1 && differ == 2);
            uu[4] = -1;
            assert(opred_sums(&c, uu, &differ) == 3 && !differ);
        }
        un[2] = 0.3;
        opred_mouse(&now, un, &then, 0, u2);
        assert(u2[0] == 9 && u2[1] == -1.0 && u2[2] == 9);
    }
    /* Not ours: another controller, another thread, not armed; twice in a step is no step. */
    {
        const uint64_t own = osolv_own;
        static unsigned char other[OSOLV_BYTES];
        test_osolv_block(other);
        static float a[8], l[8], p[16], v[8];
        stats.issued = 62;
        assert(osolv_hook(other, a, l, p, v) == 1 && osolv_own == own);
        ui_thread = GetCurrentThreadId() + 1;
        test_osolv_x4_step(62, want, 8.0f);
        ui_thread = GetCurrentThreadId();
        assert(osolv_own == own);
        osolv_armed = 0;
        test_osolv_x4_step(62, want, 8.0f);
        assert(osolv_own == own && !osolv_frame(62, row, sizeof(row)));
        osolv_armed = 1;
        test_osolv_x4_step(63, want, 8.0f);
        assert(osolv_own == own + 1 && osolv_post(63));
        test_osolv_x4_step(63, want, 8.0f);
        assert(osolv_again && !osolv_post(63));
        opred_last_tick = 63;
        assert(osolv_frame(63, row, sizeof(row)) > 0 && strstr(row, " call=0 ") &&
               strstr(row, " real=- want=- chan=- pend=- now=- shown=-"));
    }
    /* Slots 2, 3 and 8: each client follows its own slot's controller, seated. */
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = i == 0 ? 2u : i == 1 ? 3u : 8u;
        unsigned char *was = pslots[k].controller;
        const int seated = pslots[k].seated;
        stats.slot = k;
        pnat_controller = NULL;
        pslots[k].controller = test_osolv_controller;
        pslots[k].seated = 0;
        assert(!osolv_controller());
        pslots[k].seated = 1;
        assert(osolv_controller() == test_osolv_controller);
        const uint64_t own = osolv_own;
        test_osolv_x4_step(70 + i, want, 8.0f);
        assert(osolv_own == own + 1);
        pslots[k].controller = was;
        pslots[k].seated = seated;
    }
    char status[4096];
    assert(osolv_status(status, sizeof(status)) > 0 && strstr(status, " real=51/50/"));
    osolv_armed = osolv_checks = 0;
    osolv_test_fn = NULL;
    osolv_test_request = NULL;
    osolv_stage = "off";
    osolv_failed = 0;
    osolv_parent = NULL;
    memset(osolv_notes, 0, sizeof(osolv_notes));
    memset(osolv_held, 0, sizeof(osolv_held));
    memset(osolv_stats, 0, sizeof(osolv_stats));
    stats.active = active;
    stats.issued = issued;
    stats.slot = slot;
    ui_thread = ui;
    pnat_controller = held;
    opred_slots[0] = saved;
    opred_throttle_path = throttle;
    opred_last_tick = last;
    opred_horizon = horizon;
    puts("own solver: the wrapped call, what X4 puts in, replays word for word, the pending inputs, contacts, slots 1/2/3/8 PASS");
}
/* The ships X4 flies, measured (determinism/flight/near_solver.h): the first two that call get a copy a step;
 * flown ahead by the held wishes they arrive where the fake flies them; place 0 is the own ship's; a third
 * ship, a ship called twice and one that stops calling are no trouble. */
static void test_near_solver(void) {
    const uint32_t active = stats.active;
    const uint64_t issued = stats.issued;
    const DWORD ui = ui_thread;
    static __declspec(align(16)) unsigned char blocks[3][OSOLV_BYTES];
    static float args[3][40];
    char row[4096];
    assert(nsolv_memory(3));
    const uint64_t flown = nsolv_flown;
    nsolv_test_fn = test_osolv_fake;
    nsolv_armed = 1;
    nsolv_failed = 0;
    stats.active = 1;
    ui_thread = GetCurrentThreadId();
    memset(args, 0, sizeof(args));
    for (unsigned s = 0; s < 3; s++) {
        test_osolv_block(blocks[s]);
        const double want = 100.0 * (s + 1);
        memcpy(blocks[s] + OSOLV_LINEAR + OSOLV_WANT + 16, &want, 8);
        args[s][8 + 8 + 4] = args[s][8 + 8 + 9] = args[s][8 + 8 + 14] =
                1; /* acceleration 8, local 8, pose 16, velocity 8 */
    }
    for (uint64_t t = 1; t <= 60; t++) {
        stats.issued = t;
        for (unsigned s = 0; s < 3; s++) {
            if (s == 1 && t > 50) {
                continue;
            }
            osolv_state *w = osolv_work;
            memcpy(w->words, blocks[s], OSOLV_BYTES);
            assert(osolv_clock(w));
            memcpy(blocks[s] + 8, w->words + 1, 8);
            memcpy(blocks[s] + 0x18, (unsigned char *)w->words + 0x18, 4);
            memcpy(blocks[s] + 0x40, w->words + 8, 8);
            assert(nsolv_hook(blocks[s], args[s], args[s] + 8, args[s] + 16, args[s] + 32) == 1);
        }
        assert(nsolv_find(blocks[0]) == &nsolv_ships[1] && (t > 50 || nsolv_find(blocks[2]) == NULL));
        const int n = nsolv_frame(t, row, sizeof(row));
        assert(n > 0 && (int)strlen(row) == n);
        nsolv_look(t);
        if (t >= 30 && t <= 50) { /* both ships: the last pair of every horizon is the solver's, near 0 */
            assert(strstr(row, " near=2:"));
            unsigned pairs = 0;
            const char *p = row;
            while ((p = strchr(p, '/')) != NULL) {
                ++pairs;
                ++p;
            }
            assert(pairs == 2 * 3 * 4);
            const char *last = strrchr(row, '/');
            assert(atof(last + 1) < 1e-3);
        }
        if (t == 51) {
            assert(strstr(row, " near=2:") &&
                   nsolv_ships[2].block == NULL); /* the third takes the place at the next step */
        }
        if (t == 55) {
            assert(nsolv_ships[2].block == blocks[2] && !nsolv_ships[0].block);
        }
    }
    assert(nsolv_flown > flown + 100 && !nsolv_failed);
    stats.issued = 61;
    const LONG64 twice = nsolv_twice;
    nsolv_hook(blocks[0], args[0], args[0] + 8, args[0] + 16, args[0] + 32);
    nsolv_hook(blocks[0], args[0], args[0] + 8, args[0] + 16, args[0] + 32);
    assert(nsolv_twice == twice + 1 && nsolv_ships[1].tick[1] != 61);
    nsolv_own = blocks[1];
    assert(nsolv_find(blocks[1]) == &nsolv_ships[0]);
    nsolv_own = NULL;
    nsolv_armed = 0;
    nsolv_hook(blocks[0], args[0], args[0] + 8, args[0] + 16, args[0] + 32);
    assert(!nsolv_frame(61, row, sizeof(row)));
    for (unsigned i = 0; i < NSOLV_SHIPS; i++) {
        nsolv_free(&nsolv_ships[i]);
    }
    nsolv_test_fn = NULL;
    nsolv_count = 0;
    stats.active = active;
    stats.issued = issued;
    ui_thread = ui;
    puts("near solver: X4's ships copied at the call, flown ahead, scored; places, double calls PASS");
}
/* Drawn by a solver that knows the test ship's own flight (the truth run ahead on a copy, with the pending
 * records), through the predictor: its predictions come true, nothing is left to correct; a change to the
 * models and back, in turns and for single steps, never moves the drawn ship at once. */
static struct {
    uint64_t tick;
    topr_controls k;
    double u[OPRED_CHANNELS], v[6];
    predict_pose pose;
} test_osolv_truth[4];
static int test_osolv_truth_path(uint64_t tick, unsigned steps, const double u_now[OPRED_CHANNELS],
                                 const double (*u)[OPRED_CHANNELS], const predict_pose *at,
                                 const double rates[OPRED_AXES], int again, predict_pose *path) {
    (void)u_now;
    (void)u;
    (void)at;
    (void)rates;
    if (!again) {
        test_osolv_truth[tick % 4].tick = tick;
        test_osolv_truth[tick % 4].k = topr.k[0];
        memcpy(test_osolv_truth[tick % 4].u, topr.u[0], sizeof(topr.u[0]));
        memcpy(test_osolv_truth[tick % 4].v, topr.v[0], sizeof(topr.v[0]));
        test_osolv_truth[tick % 4].pose = topr.pose[0];
    } else if (test_osolv_truth[tick % 4].tick != tick) {
        return 0;
    }
    const topr_controls k = topr.k[0];
    double tu[OPRED_CHANNELS], tv[6];
    const predict_pose pose = topr.pose[0];
    memcpy(tu, topr.u[0], sizeof(tu));
    memcpy(tv, topr.v[0], sizeof(tv));
    topr.k[0] = test_osolv_truth[tick % 4].k;
    memcpy(topr.u[0], test_osolv_truth[tick % 4].u, sizeof(tu));
    memcpy(topr.v[0], test_osolv_truth[tick % 4].v, sizeof(tv));
    topr.pose[0] = test_osolv_truth[tick % 4].pose;
    for (unsigned i = 0; i < steps; i++) {
        pstk_record r;
        const uint64_t t = tick + 1u + i;
        if (t <= stats.issued ? opred_record_applied(1, t, &r) : opred_record_pending(1, 1, t, &r)) {
            topr_apply(&topr.k[0], &r);
        }
        topr_commands(0);
        topr_respond(0);
        path[i] = topr.pose[0];
    }
    topr.k[0] = k;
    memcpy(topr.u[0], tu, sizeof(tu));
    memcpy(topr.v[0], tv, sizeof(tv));
    topr.pose[0] = pose;
    return 1;
}
static void test_own_solver_drawn(void) {
    unsigned saved_view = *(unsigned *)(X4P(PREDICT_VIEW_INDEX)), saved_slot = stats.slot;
    uint64_t saved_issued = stats.issued;
    int saved_active = stats.active;
    unsigned char saved_bank[0xe0];
    memcpy(saved_bank, X4P(0x2f4b750), sizeof(saved_bank));
    unsigned char *saved_pnat = pnat_base;
    topr_setup(OPRED_OBSERVE, 1);
    const opred_slot *own = &opred_slots[0];
    const uint64_t switches = opred_solver_switches;
    static predict_pose shown[1200], truth[1200];
    double worst = 0, worst_p = 0, off = 0;
    for (uint64_t T = 1; T < 1100; T++) {
        /* on from 150; off 400..459 and 600..659 (turning), and for single steps at 700, 703, 710 */
        const int on = T >= 150 && !(T >= 400 && T < 460) && !(T >= 600 && T < 660) && T != 700 && T != 703 &&
                       T != 710;
        opred_solver_path = on ? test_osolv_truth_path : NULL;
        const uint64_t drawn = opred_solver_drawn;
        topr_tick(T);
        assert(opred_solver_drawn == drawn + (on ? 1u : 0u));
        shown[T] = own->display;
        truth[T] = topr.pose[0];
        if (T >= 200 && T < 400 && own->checked_now) {
            assert(own->last_pos < 1e-3 && own->last_ang < 1e-4); /* every prediction comes true */
        }
        if (T >= 300 && T < 400) {
            const double c = sqrt(predict_dot3(own->correction.r, own->correction.r));
            if (c > off) {
                off = c;
            }
        }
    }
    assert(off < 1e-3 && opred_solver_switches >= switches + 11);
    /* How far the drawn ship is from where its owner's controls put it (the truth h steps
     * on): that may drift, never jump. */
    double last[3] = {0}, last_p[3] = {0};
    int have = 0;
    for (uint64_t T = 200; T < 1090; T++) {
        double e[9], w[3], d[3];
        predict_mul_transposed(shown[T].r, truth[T + TOPR_DELAY].r, e);
        predict_log(e, w);
        for (unsigned i = 0; i < 3; i++) {
            d[i] = shown[T].p[i] - truth[T + TOPR_DELAY].p[i];
        }
        if (have) {
            double s = 0, sp = 0;
            for (unsigned i = 0; i < 3; i++) {
                s += (w[i] - last[i]) * (w[i] - last[i]);
                sp += (d[i] - last_p[i]) * (d[i] - last_p[i]);
            }
            if (sqrt(s) > worst) {
                worst = sqrt(s);
            }
            if (sqrt(sp) > worst_p) {
                worst_p = sqrt(sp);
            }
        }
        memcpy(last, w, sizeof(w));
        memcpy(last_p, d, sizeof(d));
        have = 1;
    }
    printf("own solver drawn: the drawn ship's largest change against its owner's controls in one step %.3g mrad, %.3g m\n",
           1e3 * worst, worst_p);
    fflush(stdout);
    assert(worst < 4e-3 && worst_p < 0.25);
    opred_solver_path = NULL;
    topr_teardown();
    memcpy(X4P(0x2f4b750), saved_bank, sizeof(saved_bank));
    pnat_base = saved_pnat;
    *(unsigned *)(X4P(PREDICT_VIEW_INDEX)) = saved_view;

    stats.slot = saved_slot;
    stats.issued = saved_issued;
    stats.active = saved_active;
    puts("own solver drawn: predictions come true, the predictor changed in turns without a jump PASS");
}
static unsigned char *
test_pmath_map(const char *path); /* determinism/float/tests/test_portable_math.h: the sections, relocated */
static void test_own_solver_native_image(const char *path) {
    unsigned char *prior = image;
    const DWORD ui = ui_thread;
    const uint32_t active = stats.active;
    const unsigned slot = stats.slot;
    const int armed = opred_armed;
    image = test_pmath_map(path);
    assert(osolv_pins() && osolv_site() == 0 && ((uintptr_t)(X4P(OSOLV_SITE) + 1) & 15u) <= 12u);
    /* The site: mov r9,r13; lea rdx,[r15+0x1a0]; call; its result decides whether the acceleration is taken. */
    {
        static const unsigned char before[10] = {0x4d, 0x8b, 0xcd, 0x49, 0x8d, 0x97, 0xa0, 0x01, 0x00, 0x00};
        int32_t rel;
        assert(!memcmp(X4P(OSOLV_SITE) - 10, before, sizeof(before)) && X4P(OSOLV_SITE)[0] == 0xe8);
        memcpy(&rel, X4P(OSOLV_SITE) + 1, 4);
        assert(X4REL(OSOLV_SITE + 5, rel) == OSOLV_TARGET);
    }
    unsigned char update[OSOLV_UPDATE_SIZE];
    memcpy(update, X4P(OSOLV_UPDATE), sizeof(update));
    stats.active = 1;
    stats.slot = 2;
    ui_thread = GetCurrentThreadId();
    opred_armed = 0;
    assert(!osolv_arm(0, 1) && !strcmp(osolv_stage, "state"));
    opred_armed = 1;
    assert(!osolv_arm(0, 0) && !strcmp(osolv_stage, "mode"));
    X4P(OSOLV_TARGET + 0x40)[0] ^= 1;
    assert(!osolv_arm(0, 1) && !strcmp(osolv_stage, "pins"));
    X4P(OSOLV_TARGET + 0x40)[0] ^= 1;
    X4P(OSOLV_SITE + 1)[0] ^= 1;
    assert(!osolv_arm(0, 1) && !strcmp(osolv_stage, "site"));
    X4P(OSOLV_SITE + 1)[0] ^= 1;
    assert(osolv_arm(1, 1) && osolv_arm(1, 1) && !osolv_arm(0, 1) && opred_solver_path == osolv_path &&
           osolv_site() == 1 && osolv_pins()); /* other modules' pins see X4's bytes */
    {
        static unsigned char view[OSOLV_UPDATE_SIZE];
        assert(memcmp(X4P(OSOLV_UPDATE), update, sizeof(update)) &&
               read_local(X4P(OSOLV_UPDATE), view, sizeof(view)) && !memcmp(view, update, sizeof(view)));
    }
    /* The AI ships' call: armed beside it, seen as X4's by the pins, restored. */
    assert(hash_ok(X4P(NSOLV_STEER), NSOLV_STEER_SIZE, NSOLV_STEER_SHA) && !nsolv_arm(0) && nsolv_arm(4) &&
           nsolv_arm(4) && !nsolv_arm(5) && nsolv_thread);
    {
        int32_t rel;
        memcpy(&rel, X4P(NSOLV_SITE) + 1, 4);
        assert(X4P(NSOLV_SITE) + 5 + rel == nsolv_page &&
               hash_ok(X4P(NSOLV_STEER), NSOLV_STEER_SIZE, NSOLV_STEER_SHA));
    }
    nsolv_restore();
    assert(!nsolv_installed && !nsolv_thread && !strcmp(nsolv_stage, "restored"));
    VirtualFree(nsolv_page, 0, MEM_RELEASE);
    nsolv_page = NULL;
    nsolv_stage = "off";
    nsolv_count = 0;
    osolv_restore();
    assert(!osolv_installed && !osolv_armed && !opred_solver_path && osolv_site() == 0 &&
           !memcmp(X4P(OSOLV_UPDATE), update, sizeof(update)));
    /* X4's own solver: constructed (0xd47ac0), given wanted velocities, stepped through the hook as the own ship's, replayed. */
    memset(test_osolv_controller, 0, sizeof(test_osolv_controller));
    unsigned char *c = test_osolv_controller, *b = c + OSOLV_AT;
    ((void *(*)(void *))(void *)(X4P(0xd47ac0u)))(b);
    {
        const double dt = 1.0 / 35.0;
        memcpy(b + 0x10, &dt, 8);
        const float one = 1.0f;
        for (unsigned i = 0; i < 3; i++) {
            memcpy(c + 0x110 + 20 * i, &one, 4);
        }
    }
    pnat_controller = c;
    stats.slot = 1;
    osolv_armed = 1;
    osolv_checks = 1;
    osolv_draws = 0;
    osolv_failed = 0;
    memset(osolv_notes, 0, sizeof(osolv_notes));
    memset(osolv_deltas, 0, OSOLV_RING * sizeof(osolv_delta));
    const uint64_t exact = osolv_one_exact;
    for (uint64_t t = 1; t <= 40; t++) {
        stats.issued = t;
        osolv_state *w = osolv_work;
        memcpy(w->words, b, OSOLV_BYTES);
        assert(osolv_clock(w));
        memcpy(b + 8, w->words + 1, 8);
        memcpy(b + 0x18, (unsigned char *)w->words + 0x18, 4);
        memcpy(b + 0x40, w->words + 8, 8);
        for (int i = 0; i < 3; i++) {
            ((osolv_request_fn)(void *)(X4P(OSOLV_REQUEST)))(b + OSOLV_ANGULAR,
                                                             t > 10 && t < 30 ? 0.1 * (i + 1) : 0.0, i, 0.0);
        }
        ((osolv_request_fn)(void *)(X4P(OSOLV_REQUEST)))(b + OSOLV_LINEAR, 100.0, 2, 0.0);
        (void)osolv_hook(b, c + 0x1a0, c + 0x1c0, c + 0x100, c + 0x160);
    }
    assert(!osolv_failed && osolv_one_exact == exact + 39 && osolv_chain(30, 40) &&
           osolv_replay(30, 40, OSOLV_REAL) && osolv_bits_equal(osolv_work->pose, osolv_post(40)->pose));
#ifndef X4MP_RUST_JOIN_WORLD
    { /* X4's own solver has no address where the join takes every word for a number (join_solver_numbers) */
        const uint64_t *const numbers = join_solver_numbers();
        unsigned addresses = 0, moved = 0;
        for (unsigned at = 0; at < JOIN_SOLVER_BYTES; at += 8u) {
            const int is_one = (int)(numbers[at / 512u] >> (at / 8u % 64u) & 1u);
            uint64_t q;
            memcpy(&q, b + at, 8);
            const int in_x4 = q >= (uintptr_t)image && q < (uintptr_t)X4P(JOIN_FLIGHT_IMAGE);
            const int is_ours = JOIN_HEAPISH(q) && !join_solver_number(q) && join_mapped_os(q);
            const int is_address = q - (uintptr_t)b < JOIN_SOLVER_BYTES || in_x4 || is_ours;
            assert(!(is_address && is_one));
            addresses += is_address != 0;
            moved += is_one && q;
        }
        assert(addresses > 30u && moved > 200u);
        printf("  X4's solver after 40 steps: %u addresses, %u numbers above 0, none in the other's place\n", addresses, moved);
    }
#endif
    { /* the dynamic step rate: from a known switch's step on the path takes the new step (35 -> 25 Hz at step 43), before it the old */
        const unsigned hz = gate_tick_hz, pending = trate_pending;
        const uint64_t epoch = trate_epoch, switches = trate_switches;
        const trate_entry was = trate_ring[1];
        const double none[OPRED_CHANNELS] = {0}, later[6][OPRED_CHANNELS] = {{0}};
        predict_pose now[6], then[6];
        gate_tick_hz = 35;
        trate_pending = 0;
        trate_switches = 0;
        double from, old_end, new_end;
        memcpy(&from, osolv_post(40)->words + 8, 8); /* the block's own clock: the seconds flown */
        assert(osolv_predict(40, 6, none, later, now));
        memcpy(&old_end, osolv_work->words + 8, 8);
        trate_pending = 1;
        trate_epoch = 1;
        trate_ring[1] = (trate_entry){1, 43, 25};
        assert(osolv_predict(40, 6, none, later, then) && !memcmp(&now[1], &then[1], sizeof(now[1])));
        memcpy(&new_end, osolv_work->words + 8, 8);
        assert(fabs(old_end - from - 6.0 / 35.0) < 1e-9 &&
               fabs(new_end - from - 2.0 / 35.0 - 4.0 / 25.0) < 1e-9);
        gate_tick_hz = hz;
        trate_pending = (int)pending;
        trate_epoch = epoch;
        trate_switches = switches;
        trate_ring[1] = was;
    }
    osolv_armed = osolv_checks = 0;
    pnat_controller = NULL;
    memset(osolv_notes, 0, sizeof(osolv_notes));
    osolv_stage = "off";
    if (osolv_page) {
        VirtualFree(osolv_page, 0, MEM_RELEASE);
        osolv_page = NULL;
    }
    stats.active = active;
    stats.slot = slot;
    ui_thread = ui;
    opred_armed = armed;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("own solver on X4.exe: pins, the swap, view, restore; X4's own solver replayed from copies, word for word PASS");
}
