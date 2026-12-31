/* Render display, part: slot 10's entry (the display offset, the step's sample, the
 * override hook) and stage 3's swaps of private pose blocks. */

/* ---- Slot 10's entry: the display offset, the step's sample, the override hook ---- */

__attribute__((unused)) static double rdisp_display_offset(void) { /* the hook interface */
    return rdisp_s_world;
}
/* Slot 10 entry (MoveWorker, before predict_present_enter): the offset, and in a step frame the step's
 * sample. */
static void rdisp_sample(void) {
    rdisp_window = 0;
    rdisp_override_count = 0;
    rdisp_s_time = rdisp_s_world = rdisp_s_camera = 0;
    fpred_shift = 0;
    if (!stats.active || !rf_fps) {
        return;
    }
    rdisp_render_frame = InterlockedCompareExchange(&rf_frame_open, 0, 0) != 0;
    {
        const int64_t present = rdisp_present_at(),
                      step = gate_tick_hz ? rf_freq() / (int64_t)gate_tick_hz : 0;
        const int kind = InterlockedCompareExchange(&rmid_open, 0, 0) ? RPACE_KIND_MID
                         : rdisp_render_frame                         ? RPACE_KIND_RENDER
                                                                      : RPACE_KIND_STEP;
        int64_t estimate = present;
        double alt[2];
        int have_alt = 0;
        if (rdisp_clock_mode == RDISP_CLOCK_STEADY) {
            rdisp_s_time = rdisp_steady(present, stats.issued, step);
        } else if (rdisp_clock_mode == RDISP_CLOCK_BEST) {
            const double gap = !rdisp_render_frame      ? 0.0
                               : kind == RPACE_KIND_MID ? rmid_s
                                                        : rdisp_time_offset();
            estimate = rdisp_present_smooth();
            rdisp_s_time = rdisp_best(estimate + rpace_late_of(kind), stats.issued, step, gap, alt);
            have_alt = 1;
        } else if (
                rdisp_clock_mode ==
                RDISP_CLOCK_SMOOTH) { /* at the presentation the kind's real presents come at (RENDER_PACE) */
            estimate = rdisp_present_smooth();
            rdisp_s_time = rdisp_smooth(estimate + rpace_late_of(kind), stats.issued, step,
                                        InterlockedCompareExchange64(&rmid_period, 0, 0));
        } else if (rdisp_clock_mode == RDISP_CLOCK_AUTO) {
            estimate = rdisp_present_smooth();
            ++rdisp_auto_frames;
            if (rdisp_auto_is_behind((uint64_t)InterlockedCompareExchange64(&rmid_window_mean_us, 0, 0),
                                     gate_tick_hz)) {
                rdisp_s_time = rdisp_smooth(estimate + rpace_late_of(kind), stats.issued, step,
                                            InterlockedCompareExchange64(&rmid_period, 0, 0));
                ++rdisp_auto_smooth_frames;
            } else {
                rdisp_s_time = !rdisp_render_frame      ? 0.0
                               : kind == RPACE_KIND_MID ? rmid_s
                                                        : rdisp_time_offset();
                rdisp_smooth_follow(estimate + rpace_late_of(kind), stats.issued, rdisp_s_time);
            }
        } else if (rdisp_render_frame) {
            rdisp_s_time = kind == RPACE_KIND_MID ? rmid_s : rdisp_time_offset();
        }
        if (wsm_armed) {
            const int estimated = rdisp_clock_mode == RDISP_CLOCK_SMOOTH ||
                                  rdisp_clock_mode == RDISP_CLOCK_AUTO ||
                                  rdisp_clock_mode == RDISP_CLOCK_BEST;
            const int64_t at = (estimated ? estimate : rdisp_present_smooth()) + rpace_late_of(kind);
            wsm_clock(stats.issued, rdisp_s_time, at, rdisp_unit(step));
            fpred_shift = wsm_shift();
        }
        rdisp_judder_note(present, stats.issued, rdisp_s_time, step);
        rpace_drawn_alt((double)stats.issued + rdisp_s_time, kind, estimate, have_alt ? alt : NULL);
    }
    rdisp_s_world = rdisp_motion_mode == RDISP_INTERPOLATE ? rdisp_s_time - 1.0 : rdisp_s_time;
    rdisp_s_camera = rdisp_camera_mode == RDISP_INTERPOLATE ? rdisp_s_time - 1.0 : rdisp_s_time;
    rdisp_window = 1;
    if (!rdisp_render_frame) {
    }
    if (!rdisp_armed || !InterlockedCompareExchange(&rdisp_active, 0, 0) || rdisp_render_frame) {
        return;
    }
    unsigned bank = 2;
    if (!InterlockedCompareExchange(&rf_ready_flag, 0, 0) || !sample_read(X4P(RDISP_VIEW_INDEX), &bank, 4) ||
        bank > 1) {
        rdisp_cam_reset();
        rdisp_items_reset();
        return;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    rdisp_bank = bank;
    ++rdisp_samples;
    if (!rdisp_sample_camera(bank)) {
        ++rdisp_sample_fail;
        rdisp_cam_reset();
        rdisp_items_reset();
    } else if (rdisp_motion_mode) {
        rdisp_sample_items(bank);
        rdisp_glide_step();
        if (rdisp_items_valid) {
            rahead_step();
        }
    }
    QueryPerformanceCounter(&t1);
    rdisp_sample_us = rf_us(t1.QuadPart - t0.QuadPart);
    rdisp_sample_us_sum += rdisp_sample_us;
    if (rdisp_sample_us > rdisp_sample_us_max) {
        rdisp_sample_us_max = rdisp_sample_us;
    }
    rdisp_last_tick = stats.issued;
}
/* The hook interface: a pose drawn instead for one component in this slot 10 call (render_display.h). */
__attribute__((unused)) static int rdisp_override(void *object,
                                                  const float pose[12]) { /* the hook interface */
    if (!rdisp_armed || !InterlockedCompareExchange(&rdisp_active, 0, 0) || !rdisp_window || !object ||
        !pose || rdisp_override_count >= RDISP_OVERRIDES) {
        ++rdisp_override_refused;
        return 0;
    }
    for (unsigned i = 0; i < 12; i++) {
        if (!isfinite(pose[i])) {
            ++rdisp_override_refused;
            return 0;
        }
    }
    for (unsigned i = 0; i < rdisp_override_count; i++) {
        if (rdisp_overrides[i].object == object) {
            memcpy(rdisp_overrides[i].pose, pose, sizeof(rdisp_overrides[i].pose));
            return 1;
        }
    }
    rdisp_overrides[rdisp_override_count].object = object;
    memcpy(rdisp_overrides[rdisp_override_count].pose, pose, sizeof(rdisp_overrides[0].pose));
    ++rdisp_override_count;
    return 1;
}

/* ---- Slot 10: the swaps ---- */

static int rdisp_is_overridden(const void *object) {
    for (unsigned i = 0; i < rdisp_override_count; i++) {
        if (rdisp_overrides[i].object == object) {
            return 1;
        }
    }
    return 0;
}
/* A private copy of the engine's block with this pose, swapped into the view cache's +0x28. */
static int rdisp_swap_in(unsigned char *vc, unsigned char *engine, const float pose[16]) {
    if (rdisp_swap_count >= sizeof(rdisp_swaps) / sizeof(*rdisp_swaps)) {
        return 0;
    }
    unsigned char *mine = rdisp_blocks[rdisp_swap_count];
    if (!sample_read(engine, mine, RDISP_BLOCK_BYTES)) {
        return 0;
    }
    for (unsigned i = 0; i < 4; i++) {
        memcpy(mine + 16 * i, pose + 4 * i, 12);
    }
    /* before the word: a helper of an early pathing pass finds X4's block by it (perf/pipe_path/drawn.rs) */
    rdisp_swaps[rdisp_swap_count].slot = vc + RDISP_VC_BLOCK;
    rdisp_swaps[rdisp_swap_count].engine = engine;
    rdisp_swaps[rdisp_swap_count].mine = mine;
    if (x4ppath_place_change(vc + RDISP_VC_BLOCK, engine, mine) != engine) {
        return 0;
    }
    ++rdisp_swap_count;
    return 1;
}
static void rdisp_apply_items(double s, unsigned *moved, unsigned *swapped, unsigned *stale, double *disp) {
    const rdisp_item *items = rdisp_items[rdisp_gen];
    unsigned count = rdisp_item_count[rdisp_gen];
    /* A step's own frame, in which nothing but what glides is drawn elsewhere than it is. */
    const int glides_alone = s == 0.0 && !rahead_count;
    for (unsigned i = 0; i < count; i++) {
        const rdisp_item *it = &items[i];
        const rdisp_glide *glide = rdisp_glide_at(i);
        if (!glide && (glides_alone || (!it->moved && !it->ahead))) {
            continue;
        }
        ++*moved;
        if (rdisp_is_overridden(it->object) || (rdisp_owns && rdisp_owns(it->object))) {
            ++rdisp_owned;
            continue;
        }
        if (rdisp_claimed && rdisp_claimed(it->id)) {
            ++rdisp_claimed_n;
            continue;
        } /* the foot layer draws its figures itself */
        unsigned char *vc = rdisp_vc(it->object, rdisp_bank), *block = NULL;
        float now[16];
        if (!sample_read(vc + RDISP_VC_BLOCK, &block, 8) || block != it->block ||
            !sample_read(block, now, 64) || memcmp(now, it->pose, 64)) {
            ++*stale;
            ++rdisp_stale;
            continue;
        }
        rdisp_xf b, d;
        float shown[16];
        rdisp_xf_from(it->pose, &b);
        if (!it->ahead || !rahead_shown(it->ahead, s, &d)) {
            if (!it->moved && !glide) {
                continue;
            }
            d = b;
            if (it->moved) {
                rdisp_advance(&b, it->dp, it->w, s, &d);
            }
            if (glide) {
                rdisp_glide_show(glide, s, &d);
            }
        }
        memcpy(shown, it->pose, 64);
        rdisp_xf_to(&d, shown);
        double moved_m = fabs(s) * rdisp_norm3(it->dp), moved_rad = fabs(s) * rdisp_norm3(it->w);
        if (moved_m > *disp) {
            *disp = moved_m;
        }
        if (moved_m > rdisp_disp_m) {
            rdisp_disp_m = moved_m;
        }
        if (moved_rad > rdisp_disp_rad) {
            rdisp_disp_rad = moved_rad;
        }
        if (rdisp_swap_in(vc, block, shown)) {
            ++*swapped;
            ++rdisp_swapped;
        } else {
            ++*stale;
            ++rdisp_stale;
        }
    }
}
static void rdisp_apply_overrides(unsigned *swapped) {
    for (unsigned i = 0; i < rdisp_override_count; i++) {
        unsigned char *vc = rdisp_vc(rdisp_overrides[i].object, rdisp_bank), *block = NULL;
        float shown[16];
        if (!sample_read(vc + RDISP_VC_BLOCK, &block, 8) || !block || ((uintptr_t)block & 15) ||
            !sample_read(block, shown, 64)) {
            ++rdisp_override_refused;
            continue;
        }
        for (unsigned r = 0; r < 4; r++) {
            memcpy(shown + 4 * r, rdisp_overrides[i].pose + 3 * r, 12);
        }
        if (rdisp_swap_in(vc, block, shown)) {
            ++*swapped;
            ++rdisp_overridden;
        } else {
            ++rdisp_override_refused;
        }
    }
}
