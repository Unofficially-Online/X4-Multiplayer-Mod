/* Render display, part: the walking camera, the own-ship predictor's clearance test, and the
 * step's sample of the camera with the items' table (slot 10's entry in a step frame). */

/* ---- The walking camera (stage 2 on foot; armed by native_gate_render_foot) ---- */

/* A walking player's camera is its own pose, so the walk is the anchor's motion in its room: the step's
 * sample also takes entry 2 (the camera in the room) and its motion, and a frame at s moves entry 2 and
 * everything above it on by s. At a landing the fall is not drawn on, only the way along the floor. */
#include "presentation/render/render_display/c_shared_sample.h"
/* This client's own player walks (outside every scope: the gate's own state of the slot). */
static int rdisp_walk_own(void) {
    const unsigned own = pstk_capture_slot ? pstk_capture_slot : 1u;
    if (own >= 2) {
        return own <= PILOT_SLOTS && pfslot_armed && pfslots[own].walking;
    }
    return pfoot_armed && pfoot_state == PFOOT_WALKING;
}

/* ---- The step's sample (step frame, slot 10 entry) ---- */

static void rdisp_cam_reset(void) {
    rdisp_cam.valid = 0;
    rdisp_cam_last_valid = 0;
    rdisp_cam_motion = 0;
    rdisp_cam_last_motion = 0;
    rdisp_walk_motion = 0;
    rdisp_walk_last_valid = 0;
    rdisp_shaken = rdisp_walk_shaken = 0;
}
static void rdisp_items_reset(void) {
    rdisp_items_valid = 0;
    rdisp_item_count[0] = rdisp_item_count[1] = 0;
    rdisp_far_count = rdisp_far_items = 0;
}
/* The own-ship predictor's clearance test (presentation/render/own_predict.h, a lead at travel speed): 1 when
 * no station, build storage or L/XL ship among the camera zone's children of the last step sample lies within
 * its class's reach plus `lead` of `at` (zone coordinates), 0 when one does, -1 when the sample is not of
 * `zone`, partial or missing (the caller caps then). The reaches are generous bounds of the class's extent
 * around its origin, not shapes. Reads only. */
static double rdisp_reach_of(uint32_t vt) {
    return vt == 0x2b764d8u   ? RDISP_REACH_STATION
           : vt == 0x2aaca18u ? RDISP_REACH_STORAGE
           : vt == 0x2b99a88u ? RDISP_REACH_XL
           : vt == 0x2b9bff8u ? RDISP_REACH_L
                              : 0.0;
}
static int rdisp_clear_of(const unsigned char *zone, const void *self, const double at[3], double lead) {
    if (!rdisp_items_valid || rdisp_items_partial || !zone || zone != rdisp_zone || !image ||
        !isfinite(lead) || lead < 0) {
        return -1;
    }
    const rdisp_item *items = rdisp_items[rdisp_gen];
    for (unsigned i = 0; i < rdisp_item_count[rdisp_gen]; i++) {
        if (items[i].object == self || items[i].parent != zone) {
            continue; /* another zone's child (rdisp_sample_far): other coordinates */
        }
        uintptr_t vt = 0;
        if (!sample_read(items[i].object, &vt, 8) || vt < (uintptr_t)image ||
            vt >= (uintptr_t)X4P(0x6fa9000u)) {
            continue;
        }
        const double reach = rdisp_reach_of((uint32_t)(X4R(vt)));
        if (reach <= 0) {
            continue;
        }
        double d2 = 0;
        for (unsigned k = 0; k < 3; k++) {
            const double d = (double)items[i].pose[k] - at[k];
            d2 += d * d;
        }
        if (d2 < (reach + lead) * (reach + lead)) {
            return 0;
        }
    }
    return 1;
}
static int rdisp_sample_camera(unsigned bank) {
    rdisp_cam.valid = 0;
    unsigned char *camera, *table, *entries, *anchor;
    uint64_t count;
    if (!rdisp_table(bank, &camera, &table, &entries, &count, &anchor) ||
        !sample_read(entries, rdisp_cam.bytes, (size_t)count * RDISP_ENTRY)) {
        return 0;
    }
    if (rdisp_entry_key(rdisp_cam.bytes, 0) || rdisp_entry_key(rdisp_cam.bytes, 1) != anchor) {
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        float f[16];
        rdisp_entry_pose(rdisp_cam.bytes, i, f);
        if (!rdisp_finite(f)) {
            return 0;
        }
    }
    rdisp_cam.camera = camera;
    rdisp_cam.table = table;
    rdisp_cam.entries = entries;
    rdisp_cam.anchor = anchor;
    rdisp_cam.count = count;
    for (unsigned i = 1; i < count; i++) {
        unsigned char *key = rdisp_entry_key(rdisp_cam.bytes, i), *vc = key ? rdisp_vc(key, bank) : NULL;
        rdisp_cam.chain_ok[i] = vc && sample_read(vc, &rdisp_cam.chain_parent[i], 8) &&
                                sample_read(vc + RDISP_VC_BLOCK, &rdisp_cam.chain_block[i], 8) &&
                                rdisp_cam.chain_block[i] &&
                                sample_read(rdisp_cam.chain_block[i], rdisp_cam.chain_pose[i], 64);
    }
    float c[16];
    rdisp_entry_pose(rdisp_cam.bytes, 1, c);
    rdisp_xf_from(c, &rdisp_cam.anchor_pose);
    /* The camera's own motion between the last two steps (in the anchor's frame). */
    int had = rdisp_cam_motion;
    double dp[3], w[3];
    memcpy(dp, rdisp_cam_dp, sizeof(dp));
    memcpy(w, rdisp_cam_w, sizeof(w));
    rdisp_cam_motion = 0;
    if (rdisp_cam_last_valid && rdisp_cam_last_anchor == anchor) {
        if (had) {
            rdisp_error(&rdisp_cam_last, dp, w, &rdisp_cam.anchor_pose, &rdisp_cam_err_m, &rdisp_cam_err_rad);
        }
        rdisp_motion_of(&rdisp_cam_last, &rdisp_cam.anchor_pose, rdisp_cam_dp, rdisp_cam_w);
        if (rdisp_norm3(rdisp_cam_dp) > RDISP_SNAP_POSITION || rdisp_norm3(rdisp_cam_w) > RDISP_SNAP_ANGLE) {
            ++rdisp_cam_snaps;
        } else {
            rdisp_cam_motion = 1;
        }
    } else if (rdisp_cam_last_valid) {
        ++rdisp_cam_resets;
    }
    rdisp_cam_last = rdisp_cam.anchor_pose;
    rdisp_cam_last_anchor = anchor;
    rdisp_cam_last_valid = 1;
    rdisp_shaken = pwcam_shake_sampled();
    /* On foot: the camera's motion in the anchor's parent (entry 2, the room it walks in); the own walk's
     * prediction samples the same entry (players/on_foot/foot_predict.h). */
    rdisp_walk_motion = 0;
    const int walking = count >= 3 && (rdisp_walk_on || fpred_armed) && rdisp_walk_own();
    unsigned char *key = NULL;
    rdisp_xf m2;
    int landed = 0;
    rdisp_identity(&m2);
    rdisp_walk_shaken = walking && rdisp_shaken;
    if (walking) {
        key = rdisp_entry_key(rdisp_cam.bytes, 2);
        rdisp_entry_pose(rdisp_cam.bytes, 2, c);
        rdisp_xf_from(c, &m2);
        if (rdisp_walk_shaken) {
            pwcam_shake_off((unsigned char *)&m2);
        }
        rdisp_walk_rest = m2;
        landed = rfoot_own_landing();
        const double up = m2.r[7] > 1.0 ? 1.0 : m2.r[7] < -1.0 ? -1.0 : m2.r[7];
        pflook.sim_yaw = atan2(m2.r[6], m2.r[8]);
        pflook.sim_pitch = asin(up);
        pflook.sim_tick = stats.issued;
    }
    if (rdisp_walk_on && walking) {
        if (rdisp_walk_last_valid && rdisp_walk_last_anchor == anchor && rdisp_walk_last_key == key && key) {
            rdisp_motion_of(&rdisp_walk_last, &m2, rdisp_walk_dp, rdisp_walk_w);
            ++rdisp_walk_steps;
            if (rdisp_norm3(rdisp_walk_dp) > RDISP_WALK_SNAP_M ||
                rdisp_norm3(rdisp_walk_w) > RDISP_SNAP_ANGLE) {
                ++rdisp_walk_snaps;
            } else {
                rdisp_walk_motion = 1;
            }
        } else if (rdisp_walk_last_valid) {
            ++rdisp_walk_resets;
        }
        if (landed) {
            rdisp_walk_dp[1] = 0; /* a landing (above): along the floor only */
        }
        rdisp_walk_last = m2;
        rdisp_walk_last_key = key;
        rdisp_walk_last_anchor = anchor;
        rdisp_walk_last_valid = 1;
    } else {
        rdisp_walk_last_valid = 0;
    }
    if (fpred_armed) {
        fpred_sample(walking ? anchor : NULL, key, walking ? &m2 : NULL, landed,
                     walking ? rfoot_own_air() : -1);
    }
    rdisp_cam.valid = 1;
    return 1;
}
static uint32_t rdisp_slot_of(const void *p) {
    uint64_t x = ((uint64_t)(uintptr_t)p >> 4) * 0x9e3779b97f4a7c15ULL;
    return (uint32_t)(x >> (64 - RDISP_HASH_BITS));
}
static int rdisp_lookup(unsigned gen, const void *object) {
    uint32_t h = rdisp_slot_of(object);
    for (unsigned probe = 0; probe < RDISP_HASH; probe++, h = (h + 1) & (RDISP_HASH - 1)) {
        uint32_t v = rdisp_hash[gen][h];
        if (!v) {
            return -1;
        }
        if (rdisp_items[gen][v - 1].object == object) {
            return (int)(v - 1);
        }
    }
    return -1;
}
static void rdisp_insert(unsigned gen, unsigned index) {
    uint32_t h = rdisp_slot_of(rdisp_items[gen][index].object);
    while (rdisp_hash[gen][h]) {
        h = (h + 1) & (RDISP_HASH - 1);
    }
    rdisp_hash[gen][h] = index + 1;
}
