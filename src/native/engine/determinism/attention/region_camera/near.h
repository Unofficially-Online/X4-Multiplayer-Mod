/* Region camera, part: the jump thunks' bytes, XS ship detail (xs_detail) and the camera probe. */

#ifndef X4MP_RUST_REGION_CAMERA
static unsigned vsc_fpc_frame_stub_bytes(unsigned char *p,
                                         const void *resume); /* determinism/attention/view_scenes.h */
static unsigned rc_jump_stub_bytes(unsigned i, unsigned char *p, const void *resume) {
    if (rc_jumps[i].group == RC_VIEW_SCENES) {
        return vsc_fpc_frame_stub_bytes(p, resume);
    }
    if (rc_jumps[i].rva == TQ_EARLY_SITE) {
        return tq_early_stub_bytes(p);
    }
    if (rc_jumps[i].rva == TP_HOOK_SITE) {
        return tp_hook_stub_bytes(p);
    }
    if (rc_jumps[i].rva == TP_START_SITE) {
        return tp_start_stub_bytes(p);
    }
    if (rc_jumps[i].rva == TP_END_SITE) {
        return tp_end_stub_bytes(p);
    }
    if (rc_jumps[i].rva == 0xeb0a2cu) {
        return rc_hw_speed_stub_bytes(p, resume);
    }
    if (rc_jumps[i].rva == 0xeb0f19u) {
        return rc_hw_wobble_stub_bytes(p, resume);
    }
    if (rc_jumps[i].rva == 0xeb1092u) {
        return rc_hw_bump_stub_bytes(p, resume);
    }
    if (rc_jumps[i].rva == RCF_ZONE_SECTOR_SITE) {
        return rc_rsim_zone_stub_bytes(p, rc_jump_stub(i));
    }
    if (rc_jumps[i].rva == RCF_ZONE_REMOVED_SITE) {
        return rc_rsim_kept_stub_bytes(p, rc_jump_stub(i));
    }
    static const unsigned char head[] = {0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xf9, 0x4c,
                                         0x89, 0xea, 0x49, 0x89, 0xf0, 0x48, 0xb8};
    static const unsigned char tail[] = {0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20, 0x0f, 0xb6, 0xd8, 0x41, 0xbc,
                                         0x02, 0,    0,    0,    0x41, 0xbe, 0x17, 0,    0,    0,    0x44,
                                         0x89, 0xb5, 0xe8, 0x01, 0,    0,    0x48, 0xc7, 0x44, 0x24, 0x60,
                                         0,    0,    0,    0,    0xff, 0x25, 0,    0,    0,    0};
    unsigned n = 0;
    void *fn = (void *)rc_mining_near;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    memcpy(p + n, &fn, 8);
    n += 8;
    memcpy(p + n, tail, sizeof(tail));
    n += sizeof(tail);
    memcpy(p + n, &resume, 8);
    n += 8;
    return n;
}
/* xs_detail: ShipExtraSmall::vfunc876's soft target, external view and camera distance. */
typedef char (*rc_xs_external_fn)(void);
typedef float (*rc_xs_distance_fn)(void *);
typedef void **(*rc_xs_target_fn)(void *, void **);
typedef float (*rc_xs_player_fn)(void *, void *, void *, uint32_t);
/* camera_probe's call types (highway.h's GetOffset stand-in has the offset type). */
typedef float (*rc_probe_distance_fn)(void *, void *);
typedef void **(*rc_probe_walk_fn)(void *, void **);
typedef void *(*rc_probe_vector_fn)(void *, float *, void *);
typedef void *(*rc_probe_offset_fn)(void *, float *, double, void *);
static rc_xs_external_fn rc_xs_external_native; /* tests only: replaces 0x9fc0e0 */
static rc_xs_distance_fn rc_xs_distance_native; /* tests only: replaces 0x3e40a0 */
static rc_xs_target_fn rc_xs_target_native; /* tests only: replaces 0x9fcd70 */
static rc_xs_player_fn rc_xs_player_native; /* tests only: replaces 0x3e1d00 */
static volatile LONG64 rc_xs_near, rc_xs_far, rc_xs_targets, rc_xs_players;
/* The virtual players' per-slot view (players/input/pilot_stock_view.h), through pointers tests can stand in
 * for. */
static void *rc_vpl_ship_native(unsigned k) {
    return k >= 1 && k <= pilot_slot_count && pilot_slots[k - 1].resolved ? pilot_slots[k - 1].object : NULL;
}
static unsigned (*rc_vpl_count)(void) = vpl_slot_count;
static uint64_t (*rc_vpl_target)(unsigned) = vpl_soft_target;
static int (*rc_vpl_external)(unsigned) = vpl_external_view;
static void *(*rc_vpl_ship)(unsigned) = rc_vpl_ship_native;
/* 0x7e5346: in a stock session the ship when it is some slot's soft target (else NULL), as the getter writes
 * it. */
static void **rc_xs_target(void *ship, void **out) {
    InterlockedIncrement64(&rc_stub_calls[RC_XS_TARGET_CALL]);
    const unsigned slots = rc_vpl_count();
    if (!slots || InterlockedCompareExchange(&rc_shape_count, 0, 0) < 0) {
        return (rc_xs_target_native
                        ? rc_xs_target_native
                        : (rc_xs_target_fn)(void *)(X4P(rc_calls[RC_XS_TARGET_CALL].target)))(ship, out);
    }
    *out = NULL;
    const uint64_t runtime = ship ? *(volatile uint64_t *)((unsigned char *)ship + 8) : 0,
                   portable = runtime ? world_identity_portable(runtime) : 0;
    for (unsigned k = 1; portable && k <= slots; k++) {
        const uint64_t t = rc_vpl_target(k);
        if (t > 1 && t == portable) {
            *out = ship;
            InterlockedIncrement64(&rc_xs_targets);
            break;
        }
    }
    return out;
}
static char rc_xs_external(void) {
    InterlockedIncrement64(&rc_stub_calls[RC_XS_EXTERNAL_CALL]);
    if (InterlockedCompareExchange(&rc_shape_count, 0, 0) < 0) {
        return (rc_xs_external_native
                        ? rc_xs_external_native
                        : (rc_xs_external_fn)(void *)(X4P(rc_calls[RC_XS_EXTERNAL_CALL].target)))();
    }
    const unsigned slots = rc_vpl_count();
    if (!slots) {
        return 1;
    }
    for (unsigned k = 1; k <= slots; k++) {
        if (rc_vpl_external(k)) {
            return 1;
        }
    }
    return 0;
}
static float rc_xs_distance(void *ship) {
    InterlockedIncrement64(&rc_stub_calls[RC_XS_DISTANCE_CALL]);
    const LONG count = InterlockedCompareExchange(&rc_shape_count, 0, 0);
    if (count < 0) {
        return (rc_xs_distance_native
                        ? rc_xs_distance_native
                        : (rc_xs_distance_fn)(void *)(X4P(rc_calls[RC_XS_DISTANCE_CALL].target)))(ship);
    }
    void *sector = ship ? rc_shape_sector(*(unsigned char *volatile *)((unsigned char *)ship + 0x70)) : NULL;
    const double now = rc_thread_time();
    float best = -1.0f;
    const unsigned slots = rc_vpl_count();
    /* A stock session: the ships of the slots in external view; else the latched view points. */
    const unsigned candidates = slots ? slots : (unsigned)(count > 0 ? count : 0);
    for (unsigned i = 0; sector && i < candidates && i < (slots ? slots : VIEW_MAX); i++) {
        void *point;
        if (slots) {
            if (!rc_vpl_external(i + 1) || !(point = rc_vpl_ship(i + 1))) {
                continue;
            }
            if (rc_shape_sector(*(unsigned char *volatile *)((unsigned char *)point + 0x70)) != sector) {
                continue;
            }
        } else {
            point = rc_shape_points[i];
            if (!point || rc_shape_sectors[i] != sector) {
                continue;
            }
        }
        __declspec(align(16)) float a[16], b[16];
        rc_gtr(point, a, now, sector);
        rc_gtr(ship, b, now, sector);
        const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2], d = dx * dx + dy * dy + dz * dz;
        if (best < 0 || d < best) {
            best = d;
        }
    }
    if (best < 0) {
        best = 3.0e38f;
    }
    InterlockedIncrement64(best < 4.0e6f ? &rc_xs_near : &rc_xs_far);
    if (rc_pick_rows_ticks && ship) {
        const float row[3] = {best, 0, 0};
        rc_pick_note_pos(0x10au, ship, RC_OBJ_R12, best < 4.0e6f, row);
    }
    return best;
}
/* 0x7e5391 and 0x7e5404: how far an XS ship is from X4's player, and from the ship he steers from elsewhere. X4 measures
 * in the picture's copies of the places, and each PC's own camera writes those: with player 1 in the outside view his PC
 * answered "far" for the drones beside his ship and made their bodies anew, and the other PC kept them (24 Dec 2026).
 * The answer is the squared distance to the nearest latched view point in the ship's sector, where the simulation has
 * both; 3.0e38 without one. So XS ships beside any player keep their bodies, on every PC. */
static float rc_xs_player(unsigned call, void *from, void *ship, void *space, uint32_t flag) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    const LONG count = InterlockedCompareExchange(&rc_shape_count, 0, 0);
    if (count < 0) {
        return (rc_xs_player_native ? rc_xs_player_native : (rc_xs_player_fn)(void *)(X4P(rc_calls[call].target)))(
                from, ship, space, flag);
    }
    void *sector = ship ? rc_shape_sector(*(unsigned char *volatile *)((unsigned char *)ship + 0x70)) : NULL;
    const double now = rc_thread_time();
    float best = -1.0f;
    for (LONG i = 0; sector && i < count && i < (LONG)VIEW_MAX; i++) {
        void *point = rc_shape_points[i];
        if (!point || rc_shape_sectors[i] != sector) {
            continue;
        }
        __declspec(align(16)) float a[16], b[16];
        rc_gtr(point, a, now, sector);
        rc_gtr(ship, b, now, sector);
        const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2], d = dx * dx + dy * dy + dz * dz;
        if (best < 0 || d < best) {
            best = d;
        }
    }
    if (best < 0) {
        best = 3.0e38f;
    }
    if (best < 4.0e6f) {
        InterlockedIncrement64(&rc_xs_players);
    }
    return best;
}
static float rc_xs_player_place(void *from, void *ship, void *space, uint32_t flag) {
    return rc_xs_player(RC_XS_PLAYER_CALL, from, ship, space, flag);
}
static float rc_xs_player_ship(void *from, void *ship, void *space, uint32_t flag) {
    return rc_xs_player(RC_XS_PLAYER_CALL + 1u, from, ship, space, flag);
}
/* camera_probe: pass-through counters by thread class. */
static volatile LONG64 rc_probe_counts[RC_PROBE_SITES][3];
static volatile LONG64 rc_probe_crystal_far;
static rc_probe_distance_fn rc_probe_distance_native; /* tests only */
static rc_probe_walk_fn rc_probe_walk_native;
static rc_probe_vector_fn rc_probe_vector_native;
static rc_probe_offset_fn rc_probe_offset_native;
static void rc_probe_note(unsigned k) {
    InterlockedIncrement64(&rc_stub_calls[RC_PROBE_CALL + k]);
    InterlockedIncrement64(&rc_probe_counts[k][rc_thread_class()]);
}
/* mining: the Crystal pass's camera distance (0x73f6a3) from the view points latched in the object's sector.
 * */
static float rc_probe_crystal(void *object, void *camera) {
    rc_probe_note(0);
    const LONG count = InterlockedCompareExchange(&rc_shape_count, 0, 0);
    float d;
    if (count < 0) {
        d = (rc_probe_distance_native
                     ? rc_probe_distance_native
                     : (rc_probe_distance_fn)(void *)(X4P(rc_calls[RC_PROBE_CALL].target)))(object, camera);
    } else {
        void *sector =
                object ? rc_shape_sector(*(unsigned char *volatile *)((unsigned char *)object + 0x70)) : NULL;
        const double now = rc_thread_time();
        float best = -1.0f;
        for (LONG i = 0; sector && i < count && i < (LONG)VIEW_MAX; i++) {
            void *point = rc_shape_points[i];
            if (!point || rc_shape_sectors[i] != sector) {
                continue;
            }
            __declspec(align(16)) float a[16], b[16];
            rc_gtr(point, a, now, sector);
            rc_gtr(object, b, now, sector);
            const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2], e = dx * dx + dy * dy + dz * dz;
            if (best < 0 || e < best) {
                best = e;
            }
        }
        d = best < 0 ? 3.0e38f : best;
    }
    if (d > 9.0e6f) {
        InterlockedIncrement64(&rc_probe_crystal_far);
    }
    return d;
}
static void **rc_probe_walk(unsigned k, void *unused, void **out) {
    rc_probe_note(k);
    return (rc_probe_walk_native
                    ? rc_probe_walk_native
                    : (rc_probe_walk_fn)(void *)(X4P(rc_calls[RC_PROBE_CALL + k].target)))(unused, out);
}
#define RC_PROBE_WALK(k)                                       \
    static void **rc_probe_walk##k(void *unused, void **out) { \
        return rc_probe_walk(k, unused, out);                  \
    }
RC_PROBE_WALK(1)
RC_PROBE_WALK(2)
RC_PROBE_WALK(3)
RC_PROBE_WALK(4)
RC_PROBE_WALK(5)
RC_PROBE_WALK(6)
RC_PROBE_WALK(7)
RC_PROBE_WALK(8)
RC_PROBE_WALK(9)
#undef RC_PROBE_WALK
static void *rc_probe_vector(unsigned k, void *a, float *out, void *camera) {
    rc_probe_note(k);
    return (rc_probe_vector_native
                    ? rc_probe_vector_native
                    : (rc_probe_vector_fn)(void *)(X4P(rc_calls[RC_PROBE_CALL + k].target)))(a, out, camera);
}
static void *rc_probe_booster_a(void *a, float *out, void *camera) {
    return rc_probe_vector(10, a, out, camera);
}
static void *rc_probe_booster_b(void *a, float *out, void *camera) {
    return rc_probe_vector(11, a, out, camera);
}
static void *rc_probe_zone921(void *camera, float *out, double time, void *frame) {
    rc_probe_note(12);
    return (rc_probe_offset_native ? rc_probe_offset_native
                                   : (rc_probe_offset_fn)(void *)(X4P(rc_calls[RC_PROBE_CALL + 12].target)))(
            camera, out, time, frame);
}
#endif
