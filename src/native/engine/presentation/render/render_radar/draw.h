/* Render radar, part: the draw in slot 10. The radar camera's bank is turned with the drawn
 * ship before X4's render and put back after it. */

/* ---- The draw: the radar camera turned with the drawn ship ---- */

/* The ship drawn displaced in this call whose runtime ID is id: its object, its drawn pose and the engine's
 * (the simulated) pose block; NULL when no such ship is displaced (the predictor's swaps of any slot, then
 * stage 3's and the overrides). */
static unsigned char *rradar_displaced(uint64_t id, unsigned bank, float drawn[16], float sim[16]) {
    for (unsigned j = 0; opred_open && j < PILOT_SLOTS; j++) {
        unsigned char *object = opred_open_object[j], *block = NULL;
        uint64_t got = 0;
        if (!opred_open_at[j] || !object || !sample_read(object + RDISP_ID, &got, 8) || got != id) {
            continue;
        }
        if (!sample_read((const void *)opred_open_at[j], &block, 8) ||
            block != (unsigned char *)opred_blocks[j] || !sample_read(opred_open_saved[j], sim, 64)) {
            return NULL;
        }
        memcpy(drawn, opred_blocks[j], 64);
        return rdisp_finite(drawn) && rdisp_finite(sim) ? object : NULL;
    }
    for (unsigned i = 0; rdisp_open && bank == rdisp_bank && i < rdisp_swap_count; i++) {
        unsigned char *object = rdisp_swaps[i].slot - RDISP_VC_BLOCK - RDISP_VC - bank * RDISP_VC_STRIDE,
                      *block = NULL;
        uint64_t got = 0;
        if (!sample_read(object + RDISP_ID, &got, 8) || got != id) {
            continue;
        }
        if (!sample_read(rdisp_swaps[i].slot, &block, 8) || block != rdisp_swaps[i].mine ||
            !sample_read(rdisp_swaps[i].engine, sim, 64)) {
            return NULL;
        }
        memcpy(drawn, rdisp_swaps[i].mine, 64);
        return rdisp_finite(drawn) && rdisp_finite(sim) ? object : NULL;
    }
    return NULL;
}
/* Slot 10, after rdisp_others_enter, before the original: 1 when a radar camera's bank is written. */
static int rradar_enter(void) {
    rradar_camera_count = 0;
    if (!rradar_armed || !InterlockedCompareExchange(&rradar_active, 0, 0) || !stats.active || !image) {
        return 0;
    }
    if (rradar_open) {
        ++rradar_nested;
        rradar_fail("nested");
        return 0;
    }
    ++rradar_calls;
    const int displaced = (rdisp_open && rdisp_swap_count) || opred_open;
    if (!displaced) {
        ++rradar_idle; /* nothing is drawn displaced in this call: the camera is only named */
    }
    unsigned bank = 2;
    unsigned char *universe = NULL, *player = NULL;
    uint64_t cameras = 0;
    if (!sample_read(X4P(RDISP_VIEW_INDEX), &bank, 4) || bank > 1 ||
        !sample_read(X4P(RDISP_UNIVERSE), &universe, 8) || !universe ||
        !sample_read(universe + RDISP_CAMERA, &player, 8) ||
        !sample_read(universe + RDISP_CAMERA_LIST_COUNT, &cameras, 8) || cameras > RDISP_CAMERA_LIST_MAX) {
        ++rradar_table;
        return 0;
    }
    const int render = InterlockedCompareExchange(&rf_frame_open, 0, 0) != 0;
    for (uint64_t c = 0; c < cameras; c++) {
        unsigned char *camera = NULL, *controller = NULL, *holomap = NULL, *behavior = NULL;
        uint64_t focus = 0;
        if (!sample_read(universe + RDISP_CAMERA_LIST + 8 * c, &camera, 8) || !camera || camera == player) {
            continue;
        }
        if (!sample_read(camera + RRADAR_CONTROLLER, &controller, 8) ||
            rradar_vt(controller) != RRADAR_CONTROLLER_VT ||
            !sample_read(controller + RRADAR_HOLOMAP, &holomap, 8) ||
            rradar_vt(holomap) != RRADAR_HOLOMAP_VT ||
            !sample_read(holomap + RRADAR_BEHAVIOR, &behavior, 8) ||
            rradar_vt(behavior) != RRADAR_BEHAVIOR_VT || !sample_read(holomap + RRADAR_FOCUS, &focus, 8) ||
            !focus) {
            continue;
        }
        ++rradar_found;
        rradar_seen.index = (unsigned)c;
        rradar_seen.camera = camera;
        rradar_seen.holomap = holomap;
        rradar_seen.focus = focus;
        unsigned char *zone = NULL, *entries = NULL, *anchor = NULL;
        uint64_t count = 0;
        unsigned char bytes[RDISP_CHAIN_MAX * RDISP_ENTRY], orig[RDISP_CHAIN_MAX * RDISP_ENTRY];
        if (!rdisp_table_of(camera, bank, &entries, &count, &anchor) ||
            !sample_read(entries, bytes, (size_t)count * RDISP_ENTRY) || rdisp_entry_key(bytes, 0) ||
            rdisp_entry_key(bytes, 1) != anchor) {
            ++rradar_table;
            continue;
        }
        rradar_seen.anchor = anchor;
        rradar_seen.anchor_vt = rradar_vt(anchor);
        rradar_seen.count = (unsigned)count;
        rradar_seen.chain_n = 0;
        for (unsigned i = 1; i < count && rradar_seen.chain_n < RRADAR_CHAIN_SHOWN; i++) {
            const unsigned char *key = rdisp_entry_key(bytes, i);
            uint64_t id = 0;
            if (i > 1 && !sample_read(key + RDISP_ID, &id, 8)) { /* 1 is the map itself */
                id = 0;
            }
            rradar_seen.chain_id[rradar_seen.chain_n] = id;
            rradar_seen.chain_vt[rradar_seen.chain_n++] = rradar_vt(key);
        }
        if (!displaced) {
            continue;
        }
        float drawn_f[16], sim_f[16], f[16];
        unsigned char *ship = rradar_displaced(focus, bank, drawn_f, sim_f);
        rradar_seen.ship = ship;
        if (!ship) {
            ++rradar_no_focus;
            continue;
        } /* its ship is drawn as simulated in this call */
        if (!sample_read(rdisp_vc(ship, bank), &zone, 8) || !zone) {
            ++rradar_table;
            continue;
        }
        rradar_seen.zone = zone;
        /* The bank as the refill left it: where rdisp_others re-hung this camera in this call, its saved
         * entries. */
        memcpy(orig, bytes, (size_t)count * RDISP_ENTRY);
        for (unsigned n = 0; n < rdisp_other_open; n++) {
            if (rdisp_others[n].camera == camera && rdisp_others[n].entries == entries) {
                const rdisp_other *o = &rdisp_others[n];
                ++rradar_rehung;
                for (unsigned i = 0; i < o->count && i < count; i++) {
                    if (!i || i > o->first) {
                        memcpy(orig + i * RDISP_ENTRY + RDISP_ENTRY_POSE, o->saved[i], 64);
                    }
                }
            }
        }
        unsigned z = 0;
        int finite = 1;
        for (unsigned i = 1; i < count && !z; i++) {
            if (rdisp_entry_key(orig, i) == zone) {
                z = i;
            }
        }
        rradar_seen.zone_at = z;
        if (!z) {
            ++rradar_frame_miss;
            continue;
        } /* the ship's zone is not in the camera's chain: no frame to turn in */
        for (unsigned i = 0; i < count && finite; i++) {
            rdisp_entry_pose(bytes, i, f);
            finite = rdisp_finite(f);
            rdisp_entry_pose(orig, i, f);
            finite = finite && rdisp_finite(f);
        }
        float of[16];
        if (!finite || !sample_read(controller + RRADAR_OFFSET, of, 64) || !rdisp_finite(of)) {
            ++rradar_table;
            continue;
        }
        rdisp_xf o, mz, s, d;
        rdisp_xf_from(of, &o);
        rdisp_entry_pose(orig, z, f);
        rdisp_xf_from(f, &mz);
        rdisp_xf_from(sim_f, &s);
        rdisp_xf_from(drawn_f, &d);
        /* The pose the refill made the entry from: S_R = M_ship^-1 M_Z when the ship's entry sits right below
         * the zone's; otherwise, and in rotate_sim, the published block S. */
        rdisp_xf base = s, ms = mz;
        int refill = 0;
        if (rradar_lag_on && z >= 2 && rdisp_entry_key(orig, z - 1) == ship) {
            rdisp_xf ms_inv;
            rdisp_entry_pose(orig, z - 1, f);
            rdisp_xf_from(f, &ms);
            if (rdisp_inverse(&ms, &ms_inv)) {
                rdisp_compose(&ms_inv, &mz, &base);
                refill = 1;
                ++rradar_refill;
            }
        }
        /* The model: which frame X4 made this entry with from that pose (yaw first, as X4's default branch).
         */
        double yb[9], yd[9], pred[9], fs[9], fd[9], residual = 1e30;
        int model = RRADAR_MODEL_NONE;
        const int headings = rradar_heading(&base, yb) && rradar_heading(&d, yd);
        unsigned at = z;
        rdisp_xf mx = mz; /* the entry the model is about, and its pose as the refill left it */
        int whole = 0;
        /* Hung in the ship: the camera in the ship is X4's, by the rotation or the heading. That holds while the
         * map hangs unturned in its cockpit. One hung there with the turn of the ship before it (26 Dec: a
         * respawn out of a suit) turns the camera with it, and only the camera in the map, entry 1, is X4's. */
        for (unsigned e = refill ? z - 1 : 0; e && !model; e = e > 1 ? 1 : 0) {
            double by_whole, by_yaw = 1e30;
            if (e != z - 1) {
                rdisp_entry_pose(orig, e, f);
                rdisp_xf_from(f, &ms);
            }
            predict_mul(o.r, base.r, pred);
            by_whole = rradar_diff(pred, ms.r);
            if (headings) {
                predict_mul(o.r, yb, pred);
                by_yaw = rradar_diff(pred, ms.r);
            }
            residual = fmin(residual, fmin(by_whole, by_yaw));
            const int w = by_whole <= RRADAR_MODEL_TOL, y = by_yaw <= RRADAR_MODEL_TOL;
            if (w || y) {
                if (w != y) {
                    rradar_whole = w;
                }
                model = RRADAR_MODEL_HUNG;
                at = e;
                mx = ms;
                whole = w && (!y || rradar_whole);
                memcpy(fs, whole ? base.r : yb, sizeof(fs));
                memcpy(fd, whole ? d.r : yd, sizeof(fd));
                rradar_map_turned += e != z - 1;
            }
        }
        if (headings && !model) {
            double yaw;
            predict_mul(o.r, yb, pred);
            yaw = rradar_diff(pred, mz.r);
            if (yaw < residual) {
                residual = yaw;
            }
            if (yaw <= RRADAR_MODEL_TOL) {
                model = RRADAR_MODEL_YAW;
                memcpy(fs, yb, sizeof(fs));
                memcpy(fd, yd, sizeof(fd));
            }
        }
        if (!headings) {
            ++rradar_level;
        }
        if (!model) {
            double full;
            predict_mul(o.r, base.r, pred);
            full = rradar_diff(pred, mz.r);
            if (full < residual) {
                residual = full;
            }
            if (full <= RRADAR_MODEL_TOL) {
                model = RRADAR_MODEL_FULL;
                memcpy(fs, base.r, sizeof(fs));
                memcpy(fd, d.r, sizeof(fd));
            }
        }
        rradar_seen.model = model;
        rradar_residual_last = residual;
        if (residual < 1e29 && residual > rradar_residual_max) {
            rradar_residual_max = residual;
        }
        if (!model) {
            /* An entry whose own frame is a turn about the vertical but no model of the ship (players 2..N):
             * counted with the angle an earlier version turned it by, never written. */
            rdisp_xf oinv;
            double fr[9], yr[9];
            if (headings && rdisp_inverse(&o, &oinv)) {
                predict_mul(oinv.r, mz.r, fr);
                if (rradar_yaw_frame(fr, yr)) {
                    const double a = rradar_angle(yr, yd);
                    ++rradar_other;
                    if (a > rradar_other_max) {
                        rradar_other_max = a;
                    }
                }
            }
            ++rradar_miss;
            continue;
        }
        if (model == RRADAR_MODEL_HUNG) {
            ++rradar_hung;
            rradar_hung_whole += (unsigned)whole;
        } else if (model == RRADAR_MODEL_YAW) {
            ++rradar_yaw;
        } else {
            ++rradar_full_model;
        }
        if (refill) { /* the refill's moment against the published block's */
            double ys[9], lag = -1.0;
            if (model == RRADAR_MODEL_FULL || whole) {
                lag = rradar_angle(base.r, s.r);
            } else if (rradar_heading(&s, ys)) {
                lag = rradar_angle(fs, ys);
            }
            if (lag > 1e-6) {
                ++rradar_lag;
                if (lag > rradar_lag_max) {
                    rradar_lag_max = lag;
                }
            }
        }
        /* The centre the entry was made with, against X4's (diagnostic). */
        double centre[3], dr[9], e;
        float xc[4];
        for (unsigned j = 0; j < 3; j++) {
            centre[j] = mx.t[j] - (o.t[0] * fs[j] + o.t[1] * fs[3 + j] + o.t[2] * fs[6 + j]);
        }
        if (model != RRADAR_MODEL_HUNG && sample_read(holomap + RRADAR_CENTRE, xc, 16) && isfinite(xc[0]) &&
            isfinite(xc[1]) && isfinite(xc[2])) {
            double v[3] = {centre[0] - xc[0], centre[1] - xc[1], centre[2] - xc[2]};
            e = rdisp_norm3(v);
            if (e > rradar_centre_err_max) {
                rradar_centre_err_max = e;
            }
        }
        rradar_tmul(fs, fd, dr);
        const double turn = rradar_angle(fs, fd);
        if (turn > RRADAR_TURN_MAX) {
            ++rradar_big;
            if (turn > rradar_big_max) {
                rradar_big_max = turn;
            }
            continue;
        } /* never a flip */
        rdisp_stat_add(&rradar_d, turn, NULL);
        rradar_d_last = turn;
        if (turn > rradar_d_max) {
            rradar_d_max = turn;
        }
        if (!(turn > 1e-9)) {
            ++rradar_identity;
            continue;
        }
        if (rradar_mode != RRADAR_ROTATE) {
            continue; /* observe: measured, nothing written */
        }
        /* M_Z' from the refill's entry; the change from the entry as it is now, which rdisp_others may have
         * re-hung: the zone's entry ends at M_Z' all the same. */
        rdisp_xf mz_new, mz_now, mz_inv, change;
        predict_mul(mx.r, dr, mz_new.r);
        for (unsigned j = 0; j < 3; j++) {
            mz_new.t[j] = (mx.t[0] - centre[0]) * dr[j] + (mx.t[1] - centre[1]) * dr[3 + j] +
                          (mx.t[2] - centre[2]) * dr[6 + j] + centre[j];
        }
        rdisp_entry_pose(bytes, at, f);
        rdisp_xf_from(f, &mz_now);
        if (!rdisp_inverse(&mz_now, &mz_inv)) {
            ++rradar_table;
            continue;
        }
        rdisp_compose(&mz_new, &mz_inv, &change);
        if (rradar_camera_count >= RRADAR_CAMERAS) {
            ++rradar_full;
            break;
        }
        rradar_camera *w = &rradar_cameras[rradar_camera_count];
        w->camera = camera;
        w->entries = entries;
        w->count = (unsigned)count;
        for (unsigned i = 0; i < count; i++) {
            rdisp_xf m, out;
            rdisp_entry_pose(bytes, i, f);
            rdisp_xf_from(f, &m);
            rdisp_compose(&change, &m, &out);
            memcpy(w->saved[i], f, 64);
            rdisp_xf_to(&out, f);
            memcpy(w->written[i], f, 64);
        }
        if (!render) {
            uint64_t blocks = 0;
            if (sample_read(camera + RDISP_CAMERA_BLOCKS, &blocks, 8) && blocks) {
                ++rradar_cached;
            }
        }
        w->eye = render && sample_read(camera + RDISP_EYE, w->eye_bytes, RDISP_EYE_BYTES);
        rdisp_mark_set(&w->mark, camera, entries, anchor, bank, w->count, bytes);
        for (unsigned i = 0; i < count; i++) {
            rdisp_mark_pose(&w->mark, i, w->written[i]);
        }
        for (unsigned i = 0; i < count; i++) {
            memcpy(entries + i * RDISP_ENTRY + RDISP_ENTRY_POSE, w->written[i], 64);
        }
        ++rradar_camera_count;
        ++rradar_written;
    }
    if (!rradar_camera_count) {
        return 0;
    }
    rradar_open_thread = GetCurrentThreadId();
    rradar_open = 1;
    rradar_stage = "live";
    return 1;
}
/* After the original (also on unwind; the first of the leaves): the banks back, in a render-only frame the
 * eyes too. */
static void rradar_leave(int entered) {
    if (!entered) {
        return;
    }
    for (unsigned n = rradar_camera_count; n-- > 0;) {
        rradar_camera *w = &rradar_cameras[n];
        if (!rdisp_mark_kept(&w->mark)) {
            ++rradar_foreign;
            continue;
        } /* X4 replaced it in this call: X4's, whole */
        for (unsigned i = 0; i < w->count; i++) {
            memcpy(w->entries + i * RDISP_ENTRY + RDISP_ENTRY_POSE, w->saved[i], 64);
        }
        ++rradar_restores;
        if (w->eye) {
            memcpy(w->camera + RDISP_EYE, w->eye_bytes, RDISP_EYE_BYTES);
            ++rradar_eye;
        }
    }
    rradar_camera_count = 0;
    rradar_open = 0;
}
