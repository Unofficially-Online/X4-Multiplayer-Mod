/* Pilot present, part: the status rows: the sound parts' fields, and the present part of the pilot
 * status row. */

/* ---- The sound parts' fields ---- */

static int pres_sound_status(char *out, size_t capacity) {
    const int n = snprintf(out, capacity, " sound=%d/%d/%lld/%lld/%lld/%lld", pres_sound,
                           pres_sound_installed, (long long)pres_sound_scopes, (long long)pres_sound_plain,
                           (long long)pres_sound_listener, (long long)pres_sound_faults);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int pres_source_status(char *out, size_t capacity) {
    const int n = snprintf(
            out, capacity, " source=%d/%d/%lld/%lld/%lld/%lld stop=%d/%lld/%lld/%lld warn=%d/%llu",
            pres_source, pres_source_installed, (long long)pres_source_starts, (long long)pres_source_moved,
            (long long)pres_source_kept, (long long)pres_source_parked, pres_stop_installed,
            (long long)pres_stop_calls, (long long)pres_stop_moved, (long long)pres_stop_parked,
            pres_warn_refused ? -1 : pres_warn_installed, (unsigned long long)pres_warn_dropped());
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int pres_play_status(char *out, size_t capacity) {
    const int n = snprintf(out, capacity, " play=%d/%d/%lld/%lld", pres_play, pres_play_installed,
                           (long long)pres_play_starts, (long long)pres_play_deferred);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int psctx_status(char *out, size_t capacity) {
    const int n = snprintf(out, capacity, " context=%d/%d/%lld/%lld/%lld/%llx", psctx, psctx_installed,
                           (long long)psctx_starts, (long long)psctx_stops, (long long)psctx_faults,
                           (unsigned long long)psctx_ship_id);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ---- The present part of the row ---- */

static int pres_status_camera_mode(void) {
    int mode = -1;
    unsigned char *universe = NULL, *camera = NULL;
    if (read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) && universe &&
        read_local(universe + PRES_CAMERA, &camera, 8) && camera) {
        read_local(camera + PRES_MODE, &mode, 4);
    }
    return mode;
}

static int pres_status(char *out, size_t capacity) {
    const int mode = pres_status_camera_mode();
    int n = snprintf(
            out, capacity,
            " present=%s present_why=%s present_slot=%u scopes=%lld ui=%lld render=%lld local=%lld refills=%lld picks=%lld skipped=%lld "
            "refused=%lld/%lld/%s targets=%lld/%llx faults=%lld camera_mode=%d asks=%llx/%llx/%llx hud=%d/%lld rng_moved=%lld walk_hud=%d/%lld covers=%lld plan=%d/%lld/%lld/%lld/%lld clicks=%lld menu_clicks=%lld foot=%lld/%lld",
            pres_stage, pres_why, pres_slot, (long long)pres_scopes, (long long)pres_ui,
            (long long)pres_render, (long long)pres_local, (long long)pres_refills, (long long)pres_picks,
            (long long)pres_skipped, (long long)pres_refused, (long long)pres_refused_player,
            pres_refused_region, (long long)pres_targets, (unsigned long long)pres_local_target,
            (long long)pres_faults, mode, (unsigned long long)pres_asked_ship,
            (unsigned long long)pres_asked_controlled, (unsigned long long)pres_asked_zone, pres_hud,
            (long long)pres_anchor_moves, (long long)pres_rng_moved, pres_walk_hud,
            (long long)pres_walk_scopes, (long long)pres_covers, pres_plan_state, (long long)pres_plan_changes,
            (long long)pres_plan_faults, (long long)pres_plan_unreadable, (long long)pres_plan_kicks,
            (long long)pres_clicks, (long long)pres_menu_clicks, (long long)pres_foot_scopes,
            (long long)pres_foot_moved);
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    const int sound = pres_sound_status(out + n, capacity - (size_t)n);
    if (!sound) {
        return 0;
    }
    n += sound;
    const int source = pres_source_status(out + n, capacity - (size_t)n);
    if (!source) {
        return 0;
    }
    n += source;
    const int hud_zone = phz_status(out + n, capacity - (size_t)n);
    if (!hud_zone) {
        return 0;
    }
    n += hud_zone;
    const int rooms = phr_status(out + n, capacity - (size_t)n);
    if (!rooms) {
        return 0;
    }
    n += rooms;
    const int transit = ptran_row(out + n, capacity - (size_t)n);
    if (!transit) {
        return 0;
    }
    n += transit;
    int eye = peye_status(out + n, capacity - (size_t)n);
    if (!eye) {
        return 0;
    }
    n += eye;
    const int walk_cam = pwcam_status(out + n, capacity - (size_t)n);
    if (!walk_cam) {
        return 0;
    }
    n += walk_cam;
    int more = snprintf(out + n, capacity - (size_t)n, " present_restored=%d%s%s", pres_restored,
                        pres_fault_detail[0] ? " present_fault=" : "", pres_fault_detail);
    if (more <= 0 || (size_t)(n + more) >= capacity) {
        return 0;
    }
    n += more;
    return n + pcen_text(out + n, capacity - (size_t)n); /* census.h: nothing when off, never fails the row */
}
