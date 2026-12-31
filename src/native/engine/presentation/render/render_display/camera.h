/* Render display, part: slot 10 writes the camera's view bank (stage 2, a displaced chain
 * member) and puts everything back: rdisp_enter and rdisp_leave. */

/* ---- Slot 10: the camera's view bank ---- */

/* The camera's chain above its first displaced member k: every member above k drawn displaced in this call
 * carries the chain on by its drawn pose (M'_(i+1) = M'_i D_i); one drawn as simulated keeps its place
 * relative to the one below. out[i] for i > k and the root. Returns the members it carried displaced (0:
 * none), -1 when a matrix does not invert. */
static int rdisp_drawn_pose(unsigned char *object, unsigned bank, float out[16]);
#include "presentation/render/render_display/c_shared_camera.h"
static int rdisp_chain_above(const unsigned char *bytes, unsigned count, unsigned k, const rdisp_xf *next,
                             unsigned bank, rdisp_xf out[RDISP_CHAIN_MAX]) {
    int carried = 0;
    rdisp_xf cur = *next;
    float f[16];
    for (unsigned i = k + 1; i < count; i++) {
        out[i] = cur;
        if (i + 1 >= count) {
            break;
        }
        rdisp_xf mi, mi_inv, g, mn;
        rdisp_entry_pose(bytes, i, f);
        rdisp_xf_from(f, &mi);
        unsigned char *key = rdisp_entry_key(bytes, i), *parent = NULL;
        float drawn[16];
        if (key && rdisp_drawn_pose(key, bank, drawn) && sample_read(rdisp_vc(key, bank), &parent, 8) &&
            parent == rdisp_entry_key(bytes, i + 1)) {
            rdisp_xf d;
            rdisp_xf_from(drawn, &d);
            rdisp_compose(&cur, &d, &cur);
            ++carried;
            continue;
        }
        if (!rdisp_inverse(&mi, &mi_inv)) {
            return -1;
        }
        rdisp_compose(&cur, &mi_inv, &g);
        rdisp_entry_pose(bytes, i + 1, f);
        rdisp_xf_from(f, &mn);
        rdisp_compose(&g, &mn, &cur);
    }
    rdisp_xf top, top_inv, g, m0;
    rdisp_entry_pose(bytes, count - 1, f);
    rdisp_xf_from(f, &top);
    if (!rdisp_inverse(&top, &top_inv)) {
        return -1;
    }
    rdisp_compose(&out[count - 1], &top_inv, &g);
    rdisp_entry_pose(bytes, 0, f);
    rdisp_xf_from(f, &m0);
    rdisp_compose(&g, &m0, &out[0]);
    if (carried) {
        ++rdisp_chain_carried;
    }
    return carried;
}
static int rdisp_cam_apply(double s, int camera_moves, double *cam_rad, double *cam_m) {
    if (!rdisp_cam.valid) {
        return 0;
    }
    unsigned char *camera, *table, *entries, *anchor;
    uint64_t count;
    unsigned char now[RDISP_CHAIN_MAX * RDISP_ENTRY];
    if (!rdisp_table(rdisp_bank, &camera, &table, &entries, &count, &anchor) || camera != rdisp_cam.camera ||
        table != rdisp_cam.table || entries != rdisp_cam.entries || anchor != rdisp_cam.anchor ||
        count != rdisp_cam.count || !sample_read(entries, now, (size_t)count * RDISP_ENTRY) ||
        memcmp(now, rdisp_cam.bytes, (size_t)count * RDISP_ENTRY)) {
        ++rdisp_cam_stale;
        return 0;
    }
    /* D: the camera's own change in its frame. */
    rdisp_xf d, c1, inverse;
    rdisp_identity(&d);
    const int shaken = camera_moves && rdisp_shaken; /* the shake of this frame's own moment, never drawn on */
    if (camera_moves && (rdisp_cam_motion || shaken) && s != 0) {
        if (shaken) {
            c1 = rdisp_cam.anchor_pose;
            pwcam_shake_row((unsigned char *)&c1, s);
        } else {
            rdisp_advance(&rdisp_cam.anchor_pose, rdisp_cam_dp, rdisp_cam_w, s, &c1);
        }
        pwcam_shake_drawn((unsigned char *)&c1);
        if (!rdisp_inverse(&rdisp_cam.anchor_pose, &inverse)) {
            ++rdisp_cam_stale;
            return 0;
        }
        rdisp_compose(&c1, &inverse, &d);
        *cam_rad = fabs(s) * rdisp_norm3(rdisp_cam_w);
        *cam_m = fabs(s) * rdisp_norm3(rdisp_cam_dp);
        if (shaken) {
            double dp[3], w[3];
            rdisp_motion_of(&rdisp_cam.anchor_pose, &c1, dp, w);
            *cam_rad = rdisp_norm3(w);
            *cam_m = rdisp_norm3(dp);
        }
        if (*cam_rad > rdisp_cam_rad_max) {
            rdisp_cam_rad_max = *cam_rad;
        }
        if (*cam_m > rdisp_cam_m_max) {
            rdisp_cam_m_max = *cam_m;
        }
    }
    /* On foot (sample.h): entries from 2 up take the walk's G, entry 1 keeps D. M_2' is the own walk's
     * prediction when it leads (players/on_foot/foot_predict.h: the step frame too), else M_2 advanced by s
     * along the last step. */
    rdisp_xf d2 = d, predicted;
    int walk = 0;
    const int foot = camera_moves && count >= 3 && fpred_pose(&predicted);
    const int walk_shaken = shaken && rdisp_walk_shaken;
    if (foot || (camera_moves && (rdisp_walk_motion || walk_shaken) && s != 0 && count >= 3)) {
        rdisp_xf m2, m2s, m2_inv;
        float f[16];
        double dp[3], w[3];
        rdisp_entry_pose(rdisp_cam.bytes, 2, f);
        rdisp_xf_from(f, &m2);
        if (!rdisp_inverse(&m2, &m2_inv)) {
            ++rdisp_cam_stale;
            return 0;
        }
        if (foot || walk_shaken) {
            if (foot) {
                m2s = predicted;
            } else if (rdisp_walk_motion) {
                rdisp_advance(&rdisp_walk_rest, rdisp_walk_dp, rdisp_walk_w, s, &m2s);
            } else {
                m2s = rdisp_walk_rest;
            }
            if (walk_shaken) {
                pwcam_shake_on((unsigned char *)&m2s, s);
            }
            rdisp_motion_of(&m2, &m2s, dp, w);
        } else {
            rdisp_advance(&m2, rdisp_walk_dp, rdisp_walk_w, s, &m2s);
            for (unsigned i = 0; i < 3; i++) {
                dp[i] = s * rdisp_walk_dp[i];
                w[i] = s * rdisp_walk_w[i];
            }
        }
        rdisp_compose(&m2s, &m2_inv, &d2);
        walk = 1;
        const double m = rdisp_norm3(dp), rad = rdisp_norm3(w);
        if (m > rdisp_walk_m_max) {
            rdisp_walk_m_max = m;
        }
        if (*cam_m < m) {
            *cam_m = m;
        }
        if (*cam_rad < rad) {
            *cam_rad = rad;
        }
    }
    /* The first chain member drawn displaced (stage 3, an override, a predictor's swap): the entries above
     * follow it. */
    rdisp_xf g = d2;
    unsigned k = 0;
    for (unsigned i = 1; i + 1 < count && !k; i++) {
        if (!rdisp_cam.chain_ok[i]) {
            continue;
        }
        unsigned char *key = rdisp_entry_key(rdisp_cam.bytes, i), *block = NULL;
        float pose[16];
        if (!sample_read(rdisp_vc(key, rdisp_bank) + RDISP_VC_BLOCK, &block, 8) || !block ||
            !sample_read(block, pose, 64)) {
            continue;
        }
        if (block == rdisp_cam.chain_block[i] && !memcmp(pose, rdisp_cam.chain_pose[i], 64)) {
            continue;
        }
        if (rdisp_cam.chain_parent[i] != rdisp_entry_key(rdisp_cam.bytes, i + 1) || !rdisp_finite(pose)) {
            ++rdisp_chain_parent;
            continue;
        }
        rdisp_xf mk, mp, shown, mp_new, mp_inv;
        float f[16];
        rdisp_entry_pose(rdisp_cam.bytes, i, f);
        rdisp_xf_from(f, &mk);
        rdisp_entry_pose(rdisp_cam.bytes, i + 1, f);
        rdisp_xf_from(f, &mp);
        rdisp_xf_from(pose, &shown);
        if (!rdisp_inverse(&mp, &mp_inv)) {
            ++rdisp_chain_parent;
            continue;
        }
        rdisp_compose(i >= 2 ? &d2 : &d, &mk, &mp_new);
        rdisp_compose(&mp_new, &shown, &mp_new);
        rdisp_compose(&mp_new, &mp_inv, &g);
        k = i;
        ++rdisp_chain;
    }
    if (!k && rdisp_is_identity(&d) && rdisp_is_identity(&d2)) {
        ++rdisp_cam_identity;
        return 0;
    }
    if (walk) {
        ++rdisp_walk_frames;
    }
    /* The step frame of interpolate mode: X4 may have built view blocks from the bank before slot 10. */
    if (!rdisp_render_frame) {
        uint64_t blocks = 0;
        if (sample_read(camera + RDISP_CAMERA_BLOCKS, &blocks, 8) && blocks) {
            ++rdisp_cam_cached;
        }
    }
    rdisp_cam_open_count = 0;
    rdisp_eye_open = 0;
    if (rdisp_render_frame && sample_read(camera + RDISP_EYE, rdisp_eye_saved, RDISP_EYE_BYTES)) {
        rdisp_eye_open = 1;
    }
    rdisp_xf above[RDISP_CHAIN_MAX];
    int carried = 0;
    if (k) { /* the members above k that are drawn displaced too (a capital the own ship rides in) */
        rdisp_xf mk1;
        float f[16];
        rdisp_entry_pose(rdisp_cam.bytes, k + 1, f);
        rdisp_xf_from(f, &mk1);
        rdisp_compose(&g, &mk1, &above[k + 1]);
        carried = rdisp_chain_above(rdisp_cam.bytes, (unsigned)count, k, &above[k + 1], rdisp_bank, above);
        if (carried < 0) {
            ++rdisp_chain_parent;
            carried = 0;
        }
    }
    for (unsigned i = 0; i < count; i++) {
        rdisp_xf m, shown;
        float f[16];
        rdisp_entry_pose(rdisp_cam.bytes, i, f);
        rdisp_xf_from(f, &m);
        /* entry 1 the camera's own D (in the anchor's frame); up to the displaced member D2 (the walk's G,
         * else D); the rest G */
        const rdisp_xf *x = i == 1 && (k >= 1 || walk) ? &d : i >= 2 && i <= k ? &d2 : &g;
        if (carried && (i == 0 || i > k)) {
            shown = above[i];
        } else {
            rdisp_compose(x, &m, &shown);
        }
        memcpy(rdisp_cam_saved[i], f, 64);
        rdisp_xf_to(&shown, f);
        memcpy(rdisp_cam_written[i], f, 64);
    }
    rdisp_mark_set(&rdisp_cam_mark, camera, entries, anchor, rdisp_bank, (unsigned)count, rdisp_cam.bytes);
    for (unsigned i = 0; i < count; i++) {
        rdisp_mark_pose(&rdisp_cam_mark, i, rdisp_cam_written[i]);
    }
    for (unsigned i = 0; i < count; i++) {
        memcpy(entries + i * RDISP_ENTRY + RDISP_ENTRY_POSE, rdisp_cam_written[i], 64);
    }
    rdisp_cam_open_count = (unsigned)count;
    ++rdisp_cam_written_n;
    return 1;
}
static void rdisp_cam_leave(void) {
    if (!rdisp_cam_open_count) {
        return;
    }
    if (!rdisp_mark_kept(&rdisp_cam_mark)) {
        ++rdisp_foreign;
        rdisp_cam_open_count = 0;
        rdisp_eye_open = 0;
        return;
    } /* X4 replaced it: X4's, whole */
    for (unsigned i = 0; i < rdisp_cam_open_count; i++) {
        memcpy(rdisp_cam.entries + i * RDISP_ENTRY + RDISP_ENTRY_POSE, rdisp_cam_saved[i], 64);
    }
    ++rdisp_cam_restored;
    /* The eye slot 10 computed from the written bank: back to the step's (outside slot 10 nothing differs
     * from stage 1). */
    if (rdisp_eye_open) {
        memcpy(rdisp_cam.camera + RDISP_EYE, rdisp_eye_saved, RDISP_EYE_BYTES);
        ++rdisp_eye_restored;
    }
    rdisp_cam_open_count = 0;
    rdisp_eye_open = 0;
}
static void rdisp_swaps_leave(void) {
    for (unsigned i = rdisp_swap_count; i-- > 0;) {
        rdisp_swap *w = &rdisp_swaps[i];
        if (x4ppath_place_change(w->slot, w->mine, w->engine) != w->mine) {
            ++rdisp_foreign;
            rdisp_fail("block_foreign");
        } else {
            ++rdisp_restores;
        }
    }
    rdisp_swap_count = 0;
}
static void rdisp_row_add(unsigned moved, unsigned swapped, unsigned stale, unsigned table, double s,
                          double cam_rad, double cam_m, double disp) {
    if (!rdisp_rows_on) {
        return;
    }
    rdisp_row *r = &rdisp_rows[rdisp_row_seq % RDISP_ROWS];
    FILETIME ft;
    GetSystemTimePreciseAsFileTime(&ft);
    uint64_t t = ((uint64_t)ft.dwHighDateTime << 32 | ft.dwLowDateTime) / 10000u;
    r->seq = rdisp_row_seq;
    r->tick = stats.issued;
    r->wall_ms = t > 11644473600000ull ? t - 11644473600000ull : 0;
    r->kind = rdisp_render_frame;
    r->s = s;
    r->cam_rad = cam_rad;
    r->cam_m = cam_m;
    r->disp_m = disp;
    r->moved = moved;
    r->swapped = swapped;
    r->stale = stale;
    r->table = table;
    ++rdisp_row_seq;
}
/* Slot 10 (MoveWorker, after predict_present_enter, before the original): returns 1 when anything is in
 * place. */
static int rdisp_enter(void) {
    int window = rdisp_window;
    rdisp_window = 0;
    if (!window || !rdisp_armed || !InterlockedCompareExchange(&rdisp_active, 0, 0) || !stats.active) {
        return 0;
    }
    if (rdisp_open) {
        ++rdisp_nested;
        rdisp_fail("nested");
        return 0;
    }
    /* What this call draws: extrapolate leaves the step frame as simulated; interpolate draws it one step
     * back. The own walk's prediction draws the step frame too while it leads
     * (players/on_foot/foot_predict.h). */
    if (fpred_armed) {
        fpred_frame(rdisp_s_camera + fpred_shift, rdisp_s_time + fpred_shift);
        wsm_item_pose();
    }
    int items = rdisp_motion_mode && rdisp_items_valid &&
                (rdisp_s_world != 0 || rahead_count || rdisp_glide_count);
    int camera = rdisp_camera_mode && (rdisp_s_camera != 0 || fpred_leads());
    if (!items && !camera && !rdisp_override_count) {
        return 0;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    unsigned moved = 0, swapped = 0, stale = 0, table = 0;
    double disp = 0, cam_rad = 0, cam_m = 0;
    rdisp_swap_count = 0;
    rdisp_cam_open_count = 0;
    rdisp_eye_open = 0;
    rdisp_open_thread = GetCurrentThreadId();
    rdisp_open = 1;
    if (items) {
        rdisp_apply_items(rdisp_s_world, &moved, &swapped, &stale, &disp);
    }
    rdisp_apply_overrides(&swapped);
    rdisp_moved_last = moved;
    /* The bank follows the camera (stage 2) and a displaced chain member (stage 3, an override or a
     * predictor's own swap). */
    if (camera || items || rdisp_override_count) {
        table = (unsigned)rdisp_cam_apply(rdisp_s_camera, camera, &cam_rad, &cam_m);
    }
    if (!rdisp_swap_count && !rdisp_cam_open_count) {
        rdisp_open = 0;
        return 0;
    } /* nothing moved: nothing to undo */
    ++rdisp_frames;
    if (rdisp_render_frame) {
        ++rdisp_render_frames;
    } else {
        ++rdisp_step_frames;
    }
    double s = items ? rdisp_s_world : rdisp_s_camera;
    rdisp_s_last = s;
    if (fabs(s) > rdisp_s_max) {
        rdisp_s_max = fabs(s);
    }
    rdisp_row_add(moved, swapped, stale, table, s, cam_rad, cam_m, disp);
    QueryPerformanceCounter(&t1);
    rdisp_apply_us = rf_us(t1.QuadPart - t0.QuadPart);
    rdisp_stage = "live";
    return 1;
}
/* After the original (also on unwind; before predict_present_leave): everything back. */
static void rdisp_leave(int entered) {
    rdisp_s_world = 0.0;
    if (!entered) {
        return;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    rdisp_cam_leave();
    rdisp_swaps_leave();
    rdisp_open = 0;
    QueryPerformanceCounter(&t1);
    rdisp_apply_us += rf_us(t1.QuadPart - t0.QuadPart);
    rdisp_apply_us_sum += rdisp_apply_us;
    if (rdisp_apply_us > rdisp_apply_us_max) {
        rdisp_apply_us_max = rdisp_apply_us;
    }
}
