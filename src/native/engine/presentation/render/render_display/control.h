/* Render display, part: arming, the gate's checks, the stop, the RENDER_DISPLAY and
 * RENDER_DISPLAY_ROW rows, and the join with the own-ship prediction at its arm. */

/* ---- Arming, the gate's checks, status ---- */

static int rdisp_mode_of(const char *text, size_t length) {
    if (!text) {
        return RDISP_OFF;
    }
    if (length == 11 && !memcmp(text, "extrapolate", 11)) {
        return RDISP_EXTRAPOLATE;
    }
    if (length == 11 && !memcmp(text, "interpolate", 11)) {
        return RDISP_INTERPOLATE;
    }
    return RDISP_OFF;
}
/* gate.render_camera(mode) / gate.render_motion(mode): after gate.render_frames, before the start; afterwards
 * the same value only. Reads no engine memory: the probe arms these in its arming pass, before gate.boot,
 * when the gate has not verified X4.exe yet and image is still NULL (reading the pins here faulted,
 * 0xC0000005, live runs R3/R4 2026-11-01). The arm is recorded as pending; the gate's first tick checks the
 * pins and activates it (rdisp_check). Until then nothing is sampled or swapped. */
static int rdisp_arm(int camera, int mode, int started) {
    int *slot = camera ? &rdisp_camera_mode : &rdisp_motion_mode;
    if (mode != RDISP_EXTRAPOLATE && mode != RDISP_INTERPOLATE) {
        return 0;
    }
    if (started) {
        return *slot == mode;
    }
    if (!rf_fps || rdisp_pins_checked < 0) {
        rdisp_stage = "refused";
        return 0;
    }
    *slot = mode;
    rdisp_armed = 1;
    rdisp_pending = 1;
    rdisp_restored = 1;
    rdisp_stage = "pending";
    rdisp_why = "-";
    rdisp_failures = 0;
    rdisp_cam_reset();
    rdisp_items_reset();
    InterlockedExchange(&rdisp_active, 0);
    return 1;
}
/* Main-thread gate tick (the gate started: X4.exe verified, image set). The first one activates a pending arm
 * when the pins hold (else why=pins); a failure stops the gate (183). */
static int rdisp_check(void) {
    if (!rdisp_armed) {
        return 1;
    }
    if (rdisp_pending) {
        rdisp_pending = 0;
        if (!image || !rdisp_pins()) {
            return rdisp_fail("pins");
        }
        rdisp_stage = "armed";
        InterlockedExchange(&rdisp_active, 1);
    }
    return !InterlockedCompareExchange64(&rdisp_failures, 0, 0);
}
/* finish(): nothing new from here; a slot 10 call in flight puts its own swaps back in its __finally. */
static void rdisp_restore(void) {
    InterlockedExchange(&rdisp_active, 0);
    rdisp_pending = 0;
    if (!rdisp_armed) {
        return;
    }
    for (unsigned i = 0; i < 200 && rdisp_open && GetCurrentThreadId() != rdisp_open_thread; i++) {
        Sleep(1);
    }
    rdisp_restored = !rdisp_open && !rdisp_swap_count && !rdisp_cam_open_count;
    if (strcmp(rdisp_stage, "failed")) {
        rdisp_stage = "stopped";
    }
}
static const char *rdisp_mode_name(int mode) {
    return mode == RDISP_EXTRAPOLATE ? "extrapolate" : mode == RDISP_INTERPOLATE ? "interpolate" : "off";
}
static double rdisp_mean(const rdisp_stat *s) {
    return s->n ? s->sum / (double)s->n : 0.0;
}
/* rdisp_status's fields camera= to reparented= */
static void rdisp_status_camera(status_row *row) {
    status_text(row, "camera", rdisp_mode_name(rdisp_camera_mode));
    status_text(row, "motion", rdisp_mode_name(rdisp_motion_mode));
    status_int(row, "armed", rdisp_armed);
    status_int(row, "active", rdisp_active);
    status_text(row, "stage", rdisp_stage);
    status_text(row, "why", rdisp_why);
    status_u64(row, "tick", rdisp_last_tick);
    status_fixed(row, "s_last", rdisp_s_last, 3);
    status_fixed(row, "s_max", rdisp_s_max, 3);
    status_u64(row, "samples", rdisp_samples);
    status_u64(row, "sample_fail", rdisp_sample_fail);
    status_key(row, "sample_us");
    status_append_u64(row, rdisp_sample_us);
    status_append_text(row, "/");
    status_append_u64(row, rdisp_samples ? rdisp_sample_us_sum / rdisp_samples : 0);
    status_append_text(row, "/");
    status_append_u64(row, rdisp_sample_us_max);
    status_u64(row, "frames", rdisp_frames);
    status_u64(row, "step_frames", rdisp_step_frames);
    status_u64(row, "render_frames", rdisp_render_frames);
    status_key(row, "apply_us");
    status_append_u64(row, rdisp_apply_us);
    status_append_text(row, "/");
    status_append_u64(row, rdisp_frames ? rdisp_apply_us_sum / rdisp_frames : 0);
    status_append_text(row, "/");
    status_append_u64(row, rdisp_apply_us_max);
    status_int(row, "zone", rdisp_zone != NULL);
    status_uint(row, "items", rdisp_item_count[rdisp_gen]);
    status_u64(row, "items_max", rdisp_items_max);
    status_u64(row, "capped", rdisp_capped);
    status_u64(row, "zone_missing", rdisp_zone_missing);
    status_u64(row, "moved", rdisp_moved_last);
    status_u64(row, "swapped", rdisp_swapped);
    status_u64(row, "restores", rdisp_restores);
    status_u64(row, "owned", rdisp_owned);
    status_u64(row, "overrides", rdisp_overridden);
    status_u64(row, "override_refused", rdisp_override_refused);
    status_u64(row, "stale", rdisp_stale);
    status_u64(row, "snaps", rdisp_snaps);
    status_u64(row, "reparented", rdisp_reparented);
    status_uint(row, "glides", rdisp_glide_count);
    status_u64(row, "glided", rdisp_glided);
    status_u64(row, "glide_full", rdisp_glide_full);
    status_general(row, "glide_m", rdisp_glide_m, 4);
}
/* rdisp_status's fields disp_m= to cam_m= */
static void rdisp_status_disp_m(status_row *row) {
    status_general(row, "disp_m", rdisp_disp_m, 4);
    status_general(row, "disp_rad", rdisp_disp_rad, 4);
    status_key(row, "err_m");
    status_append_general(row, rdisp_mean(&rdisp_err_m), 4);
    status_append_text(row, "/");
    status_append_general(row, rdisp_err_m.max, 4);
    status_key(row, "err_rad");
    status_append_general(row, rdisp_mean(&rdisp_err_rad), 4);
    status_append_text(row, "/");
    status_append_general(row, rdisp_err_rad.max, 4);
    status_u64(row, "err_n", rdisp_err_m.n);
    status_key(row, "err_hist");
    status_append_u64(row, rdisp_err_m.bucket[0]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[1]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[2]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[3]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[4]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[5]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[6]);
    status_append_text(row, ",");
    status_append_u64(row, rdisp_err_m.bucket[7]);
    status_u64(row, "cam_written", rdisp_cam_written_n);
    status_u64(row, "cam_restored", rdisp_cam_restored);
    status_u64(row, "eye_restored", rdisp_eye_restored);
    status_u64(row, "cam_identity", rdisp_cam_identity);
    status_u64(row, "cam_stale", rdisp_cam_stale);
    status_u64(row, "cam_snaps", rdisp_cam_snaps);
    status_u64(row, "cam_resets", rdisp_cam_resets);
    status_u64(row, "cam_cached", rdisp_cam_cached);
    status_u64(row, "chain", rdisp_chain);
    status_u64(row, "chain_parent", rdisp_chain_parent);
    status_general(row, "cam_rad", rdisp_cam_rad_max, 4);
    status_general(row, "cam_m", rdisp_cam_m_max, 4);
}
static int rdisp_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    rdisp_status_camera(&row);
    rdisp_status_disp_m(&row);
    status_key(&row, "cam_err_m");
    status_append_general(&row, rdisp_mean(&rdisp_cam_err_m), 4);
    status_append_text(&row, "/");
    status_append_general(&row, rdisp_cam_err_m.max, 4);
    status_key(&row, "cam_err_rad");
    status_append_general(&row, rdisp_mean(&rdisp_cam_err_rad), 4);
    status_append_text(&row, "/");
    status_append_general(&row, rdisp_cam_err_rad.max, 4);
    status_u64(&row, "cam_err_n", rdisp_cam_err_m.n);
    status_u64(&row, "foreign", rdisp_foreign);
    status_u64(&row, "nested", rdisp_nested);
    status_i64(&row, "failures", rdisp_failures);
    status_int(&row, "restored", rdisp_restored);
    status_key(&row, "others");
    status_append_u64(&row, rdisp_oth_cameras);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_written);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_restored);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_eye);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_foreign);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_table);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_parent);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_oth_full);
    status_text(&row, "clock", rdisp_clock_names[rdisp_clock_mode]);
    status_u64(&row, "clock_resets", rdisp_clock_resets);
    status_key(&row, "judder_x1000");
    status_append_fixed(&row,
                        rdisp_judder_n ? 1000.0 * sqrt(rdisp_judder_sum2 / (double)rdisp_judder_n) : 0.0, 0);
    status_append_text(&row, "/");
    status_append_fixed(&row, 1000.0 * rdisp_judder_max, 0);
    status_u64(&row, "judder_n", rdisp_judder_n);
    status_u64(&row, "stalls", rdisp_judder_stalls);
    status_u64(&row, "skips", rdisp_judder_skips);
    status_key(&row, "walk");
    status_append_int(&row, rdisp_walk_on);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_walk_steps);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_walk_frames);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_walk_resets);
    status_append_text(&row, "/");
    status_append_u64(&row, rdisp_walk_snaps);
    status_append_text(&row, "/");
    status_append_general(&row, rdisp_walk_m_max, 3);
    status_u64(&row, "chain_carried", rdisp_chain_carried);
    return status_end(&row);
}
/* Row seq (or the oldest still kept); *next = the cursor after it; 0 when there is none yet. */
static int rdisp_row_text(uint64_t seq, char *out, size_t capacity, uint64_t *next) {
    if (seq >= rdisp_row_seq) {
        return 0;
    }
    if (rdisp_row_seq - seq > RDISP_ROWS) {
        seq = rdisp_row_seq - RDISP_ROWS;
    }
    const rdisp_row *r = &rdisp_rows[seq % RDISP_ROWS];
    status_row row = status_begin(out, capacity);
    status_u64(&row, "seq", r->seq);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "kind", r->kind ? "render" : "step");
    status_u64(&row, "wall_ms", r->wall_ms);
    status_fixed(&row, "s", r->s, 4);
    status_fixed(&row, "cam_mrad", r->cam_rad * 1000.0, 3);
    status_fixed(&row, "cam_mm", r->cam_m * 1000.0, 1);
    status_uint(&row, "moved", r->moved);
    status_uint(&row, "swapped", r->swapped);
    status_uint(&row, "stale", r->stale);
    status_uint(&row, "table", r->table);
    status_fixed(&row, "disp_mm", r->disp_m * 1000.0, 1);
    *next = seq + 1;
    return status_end(&row);
}

/* The join with the own-ship prediction, at its arm. Without it each draws the own ship on its own: the
 * prediction at offset 0 while the camera and the world are drawn at s (one step is 8 m at 240 m/s), stage 3
 * counting its swap as stale= (live p2e: owned=0 stale=2068; with the join p2f: owned=2162 stale=0, census
 * 0). */
static int opred_arm_joined(int mode, int others, unsigned tau_ms, unsigned cap, const char **why) {
    if (!opred_arm(mode, others, tau_ms, cap, why)) {
        return 0;
    }
    opred_display_offset = rdisp_display_offset;
    rdisp_owns = opred_owns;
    return 1;
}
