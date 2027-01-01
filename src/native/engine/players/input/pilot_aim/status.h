/* Pilot aim, part: the status row and the gate.pilot_aim calls. */

/* ---- The status row ---- */

/* gate.pilot_aim_status's text: the arming, the counters, the last gate, cone and config values, the edges
 * and the per-slot counts. */
static int paim_status(char *out, size_t cap) {
    char installed[PAIM_ENTRIES + 1];
    for (unsigned i = 0; i < PAIM_ENTRIES; i++) {
        installed[i] = paim_entry_installed[i] ? '1' : '0';
    }
    installed[PAIM_ENTRIES] = 0;
    int n = snprintf(
            out, cap,
            "armed=%d why=%s installed=%s assist_on=%d aim=%lld/%lld/%lld/%lld/%lld manual=%lld/%lld target=%lld/%lld "
            "assist=%lld/%lld/%lld gate=%.0f/%.0f samples=%lld/%lld/%lld/%lld no_scope=%lld script=%d cone=%lld/%lld/%lld cos=%.4f cfg=%.4f/%.0f "
            "lock=%lld/%lld/%lld class=%lld turn=%lld/%lld track=%lld/%lld/%lld config_unread=%lld dot=%lld/%lld/%lld/%lld lead=%lld own=%u",
            paim_armed, paim_why, installed, paim_assist_on, (long long)paim_calls, (long long)paim_aimed,
            (long long)paim_rest, (long long)paim_other, (long long)paim_foreign,
            (long long)paim_manual_calls, (long long)paim_manual_answers, (long long)paim_target_calls,
            (long long)paim_target_answers, (long long)paim_assisted, (long long)paim_assist_missed,
            (long long)paim_out_of_range,
            (double)sqrtf(paim_last_distance2 > 0.0f ? paim_last_distance2 : 0.0f), (double)paim_last_reach,
            (long long)paim_samples, (long long)paim_manual_samples, (long long)paim_assist_samples,
            (long long)paim_sample_failures, (long long)paim_no_scope, paim_script_on + 8 * paim_script_fire,
            (long long)paim_cone_hits, (long long)paim_cone_misses, (long long)paim_cone_unread,
            (double)paim_last_cosine, (double)paim_last_cone, (double)paim_last_min_distance,
            (long long)paim_lock_refused, (long long)paim_lock_answers, (long long)paim_lock_calls,
            (long long)paim_class_refused, (long long)paim_via_answers, (long long)paim_via_calls,
            (long long)paim_tracked, (long long)paim_track_far, (long long)paim_track_fresh,
            (long long)paim_config_unread, (long long)paim_dot_asks, (long long)paim_dot_shown,
            (long long)paim_dot_distances, (long long)paim_dot_elsewhere, (long long)paim_hud_leads,
            paim_own_slot());
    n += snprintf(out + n, cap - (size_t)n, " source=%d/%u/%lld/%lld/%lld", pnat_fire.source,
                  (unsigned)pnat_fire.cursor, (long long)pnat_fire.straight, (long long)pnat_fire.at_cursor,
                  (long long)pnat_fire.differs);
    n += snprintf(out + n, cap - (size_t)n, " fold=%lld", (long long)paim_fold_total);
    if (n > 0 && (size_t)n < cap && paim_edge_count) {
        n += snprintf(out + n, cap - (size_t)n, " edges=");
        const unsigned first = paim_edge_count > PAIM_EDGES ? paim_edge_count - PAIM_EDGES : 0;
        for (unsigned i = first; n > 0 && (size_t)n < cap && i < paim_edge_count; i++) {
            const paim_edge_row *e = &paim_edges[i % PAIM_EDGES];
            n += snprintf(out + n, cap - (size_t)n, "%s%llu:%u.%u:%.6f:%.3f,%.3f,%.3f:%.3f,%.3f,%.3f",
                          i > first ? ";" : "", (unsigned long long)e->tick, e->slot, e->gun, (double)e->off,
                          (double)e->origin[0], (double)e->origin[1], (double)e->origin[2], (double)e->at[0],
                          (double)e->at[1], (double)e->at[2]);
        }
    }
    /* per slot with any aim: s<k>=manual points/cone hits/X4's aims on the target */
    for (unsigned s = 0; n > 0 && (size_t)n < cap && s < PILOT_SLOTS; s++) {
        if (paim_slot_points[s] || paim_slot_cones[s] || paim_slot_locks[s]) {
            n += snprintf(out + n, cap - (size_t)n, " s%u=%llu/%llu/%llu", s + 1,
                          (unsigned long long)paim_slot_points[s], (unsigned long long)paim_slot_cones[s],
                          (unsigned long long)paim_slot_locks[s]);
        }
    }
    return n;
}

/* ---- The gate.pilot_aim calls ---- */

/* gate.pilot_aim(1[,assist[,source]]): arm; assist 1 = the aim assist on the slot's target as well;
 * source 1 = the cursor aims only after this PC's mouse fire, as in X4 (native_gate_pilot_aim_source). */
static int lua_pilot_aim(lua_State *L) {
    const int ok = accept_ui() && p_lua_tonumber(L, 1) == 1.0 && paim_arm(p_lua_tonumber(L, 2) == 1.0);
    if (ok) {
        pnat_fire.source = p_lua_tonumber(L, 3) == 1.0;
    }
    p_lua_pushnumber(L, ok);
    p_lua_pushlstring(L, paim_why, strlen(paim_why));
    return 2;
}
/* gate.pilot_aim_script(on, x, y, z, fire): a scripted aim for runs without people; on 0 ends it. */
static int lua_pilot_aim_script(lua_State *L) {
    const double on = p_lua_tonumber(L, 1), x = p_lua_tonumber(L, 2), y = p_lua_tonumber(L, 3),
                 z = p_lua_tonumber(L, 4), fire = p_lua_tonumber(L, 5);
    const int ok = accept_ui() && paim_armed &&
                   (on == 0.0 ||
                    ((on == 1.0 || on == 2.0 || on == 3.0) && isfinite(x) && isfinite(y) && isfinite(z)));
    if (ok) { /* 1: a manual aim at the point (with the assist bit as X4's option gives it); 2: the aim assist alone; 3: manual only */
        paim_script_on = (int)on;
        paim_script_fire = paim_script_on && fire == 1.0;
        paim_script_point[0] = (float)x;
        paim_script_point[1] = (float)y;
        paim_script_point[2] = (float)z;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_aim_status(): the PILOT_AIM_STATUS row. */
static int lua_pilot_aim_status(lua_State *L) {
    char out[3072];
    out[0] = 0;
    int n = srow_done("pilot_aim_status", out, sizeof(out), paim_status(out, sizeof(out)));
    if (n > (int)sizeof(out) - 1) {
        n = (int)sizeof(out) - 1;
    }
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
