/* Render radar, part: arming, the gate's checks, the stop and the RENDER_RADAR row. */

/* ---- Arming, the gate's checks, status ---- */

static int rradar_mode_of(const char *text, size_t length) {
    if (!text) {
        return RRADAR_OFF;
    }
    if (length == 6 && !memcmp(text, "rotate", 6)) {
        return RRADAR_ROTATE;
    }
    if (length == 7 && !memcmp(text, "observe", 7)) {
        return RRADAR_OBSERVE;
    }
    if (length == 10 && !memcmp(text, "rotate_sim", 10)) {
        return RRADAR_ROTATE_SIM;
    }
    return RRADAR_OFF;
}
static const char *rradar_mode_name(int mode) {
    return mode == RRADAR_ROTATE    ? (rradar_lag_on ? "rotate" : "rotate_sim")
           : mode == RRADAR_OBSERVE ? "observe"
                                    : "off";
}
/* gate.render_radar(mode): before the start; afterwards the same value only. Reads no engine memory: the
 * gate's first tick checks the pins and activates it (rradar_check). */
static int rradar_arm(int mode, int started) {
    if (mode != RRADAR_ROTATE && mode != RRADAR_OBSERVE && mode != RRADAR_ROTATE_SIM) {
        return 0;
    }
    const int lag = mode != RRADAR_ROTATE_SIM;
    if (mode == RRADAR_ROTATE_SIM) {
        mode = RRADAR_ROTATE;
    }
    if (started) {
        return rradar_armed && rradar_mode == mode && rradar_lag_on == lag;
    }
    if (rradar_pins_checked < 0) {
        rradar_stage = "refused";
        return 0;
    }
    rradar_mode = mode;
    rradar_lag_on = lag;
    rradar_armed = 1;
    rradar_pending = 1;
    rradar_restored = 1;
    rradar_stage = "pending";
    rradar_why = "-";
    rradar_failures = 0;
    InterlockedExchange(&rradar_active, 0);
    return 1;
}
static int rradar_check(void) {
    if (!rradar_armed) {
        return 1;
    }
    if (rradar_pending) {
        rradar_pending = 0;
        if (!image || !rdisp_pins() || !rradar_pins()) {
            return rradar_fail("pins");
        }
        rradar_stage = "armed";
        InterlockedExchange(&rradar_active, 1);
    }
    rrbars_check(); /* A changed site stops the bars alone. */
    return !InterlockedCompareExchange64(&rradar_failures, 0, 0);
}
/* finish(): nothing new from here; a slot 10 call in flight puts its banks back in its own __finally. */
static void rradar_restore(void) {
    InterlockedExchange(&rradar_active, 0);
    rradar_pending = 0;
    rrbars_restore();
    if (!rradar_armed) {
        return;
    }
    for (unsigned i = 0; i < 200 && rradar_open && GetCurrentThreadId() != rradar_open_thread; i++) {
        Sleep(1);
    }
    rradar_restored = !rradar_open && !rradar_camera_count;
    if (strcmp(rradar_stage, "failed")) {
        rradar_stage = "stopped";
    }
}
/* rradar_status's fields mode= to failures= */
static void rradar_status_mode(status_row *row) {
    status_text(row, "mode", rradar_mode_name(rradar_mode));
    status_int(row, "armed", rradar_armed);
    status_int(row, "active", rradar_active);
    status_text(row, "stage", rradar_stage);
    status_text(row, "why", rradar_why);
    status_u64(row, "calls", rradar_calls);
    status_u64(row, "idle", rradar_idle);
    status_u64(row, "found", rradar_found);
    status_u64(row, "no_focus", rradar_no_focus);
    status_u64(row, "table", rradar_table);
    status_u64(row, "frame_miss", rradar_frame_miss);
    status_u64(row, "level", rradar_level);
    status_key(row, "model");
    status_append_u64(row, rradar_yaw);
    status_append_text(row, "/");
    status_append_u64(row, rradar_full_model);
    status_append_text(row, "/");
    status_append_u64(row, rradar_miss);
    status_key(row, "residual");
    status_append_general(row, rradar_residual_last < 1e29 ? rradar_residual_last : -1.0, 3);
    status_append_text(row, "/");
    status_append_general(row, rradar_residual_max, 3);
    status_general(row, "centre_err", rradar_centre_err_max, 3);
    status_u64(row, "identity", rradar_identity);
    status_u64(row, "rehung", rradar_rehung);
    status_u64(row, "written", rradar_written);
    status_u64(row, "restores", rradar_restores);
    status_u64(row, "eye", rradar_eye);
    status_u64(row, "foreign", rradar_foreign);
    status_u64(row, "cached", rradar_cached);
    status_u64(row, "full", rradar_full);
    status_u64(row, "nested", rradar_nested);
    status_key(row, "d_mrad");
    status_append_fixed(row, rradar_d_last * 1000.0, 3);
    status_append_text(row, "/");
    status_append_fixed(row, rdisp_mean(&rradar_d) * 1000.0, 3);
    status_append_text(row, "/");
    status_append_fixed(row, rradar_d_max * 1000.0, 3);
    status_u64(row, "d_n", rradar_d.n);
    status_i64(row, "failures", rradar_failures);
}
static int rradar_status(char *out, size_t capacity) {
    char chain[RRADAR_CHAIN_SHOWN * 10 + 2];
    size_t at = 0;
    chain[0] = 0;
    for (unsigned i = 0; i < rradar_seen.chain_n && at + 10 < sizeof(chain); i++) {
        at += (size_t)snprintf(chain + at, sizeof(chain) - at, "%s%x", i ? "," : "", rradar_seen.chain_vt[i]);
    }
    if (!at) {
        chain[0] = '-';
        chain[1] = 0;
    }
    status_row row = status_begin(out, capacity);
    rradar_status_mode(&row);
    status_int(&row, "restored", rradar_restored);
    status_key(&row, "camera");
    status_append_uint(&row, rradar_seen.index);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, (unsigned long long)(uintptr_t)rradar_seen.camera);
    status_key(&row, "anchor");
    status_append_hex_u64(&row, (unsigned long long)(uintptr_t)rradar_seen.anchor);
    status_append_text(&row, ":");
    status_append_hex(&row, rradar_seen.anchor_vt);
    status_hex_u64(&row, "holomap", (unsigned long long)(uintptr_t)rradar_seen.holomap);
    status_hex_u64(&row, "focus", rradar_seen.focus);
    status_hex_u64(&row, "ship", (unsigned long long)(uintptr_t)rradar_seen.ship);
    status_key(&row, "zone");
    status_append_hex_u64(&row, (unsigned long long)(uintptr_t)rradar_seen.zone);
    status_append_text(&row, "@");
    status_append_uint(&row, rradar_seen.zone_at);
    status_uint(&row, "count", rradar_seen.count);
    status_text(&row, "chain", chain);
    status_key(&row, "ids");
    for (unsigned i = 0; i < rradar_seen.chain_n; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_hex_u64(&row, rradar_seen.chain_id[i]);
    }
    status_append_text(&row, rradar_seen.chain_n ? "" : "-");
    status_text(&row, "model_last",
                rradar_seen.model == RRADAR_MODEL_YAW    ? "yaw"
                : rradar_seen.model == RRADAR_MODEL_FULL ? "full"
                : rradar_seen.model == RRADAR_MODEL_HUNG ? "hung"
                                                         : "none");
    status_key(&row, "lag");
    status_append_u64(&row, rradar_lag);
    status_append_text(&row, "/");
    status_append_general(&row, rradar_lag_max, 3);
    status_u64(&row, "refill", rradar_refill);
    status_key(&row, "other");
    status_append_u64(&row, rradar_other);
    status_append_text(&row, "/");
    status_append_general(&row, rradar_other_max, 3);
    status_key(&row, "big");
    status_append_u64(&row, rradar_big);
    status_append_text(&row, "/");
    status_append_general(&row, rradar_big_max, 3);
    status_key(&row, "hung");
    status_append_u64(&row, rradar_hung);
    status_append_text(&row, "/");
    status_append_u64(&row, rradar_hung_whole);
    status_u64(&row, "map_turned", rradar_map_turned);
    return status_end(&row);
}
