/* View scenes, part: the scenes' anchors, A's pin, the frame and the latch hooks. */

/* ---- Anchors ---- */

/* The native anchor call for one held scene, when its view point's zone is not the anchor any more. */
static void vsc_anchor(vsc_entry_t *e) {
    unsigned char *scene = e->scene, *zone = rc_ancestor(e->point, 0x6d);
    if (!scene || !zone) {
        return;
    }
    unsigned char *now = *(unsigned char *volatile *)(scene + 0x40);
    if (now == zone) {
        return;
    }
    const unsigned char rebase = now && rc_ancestor(now, 0xf) == rc_ancestor(zone, 0xf);
    /* As 0x97e4xx holds the zone across the call; the scene takes its own reference, so this one is never the
     * last. */
    volatile LONG *state = VSC_ZONE_STATE_WORD(zone), *count = VSC_ZONE_COUNT_WORD(zone);
    InterlockedCompareExchange(state, 2, 1);
    InterlockedIncrement(count);
    void *held = zone;
    (vsc_anchor_native ? vsc_anchor_native : (vsc_anchor_fn)(void *)(X4P(VSC_ANCHOR)))(scene, &held, rebase);
    if (!InterlockedDecrement(count)) {
        rc_fail("scene_anchor_ref");
    }
    ++vsc_moves;
    vsc_rebases += rebase;
}
/* A is about to go to the sector `next` (another sector than its anchor's): when another who holds a scene
 * is still in the anchor's sector, whose bodies are in A (the table does not hold that sector), A is pinned
 * to it instead (1). */
static int vsc_a_pin_from(void *scene, void *next) {
    unsigned char *const now = *(unsigned char *volatile *)((unsigned char *)scene + 0x40);
    void *const was = now ? rc_ancestor(now, 0x58) : NULL;
    int tabled = 0;
    for (unsigned k = 0; was && k < VSC_ENTRIES; k++) {
        tabled |= vsc_entries[k].sector == was;
    }
    void *points[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    const unsigned count = was && next && was != next && !tabled ? vsc_holders(points, ids) : 0;
    for (unsigned i = 1; i < count; i++) {
        if (!vsc_read_ok(points[i], ids[i]) || rc_ancestor(points[i], 0x58) != was) {
            continue;
        }
        vsc_a.point = points[i];
        vsc_a.view = i;
        vsc_a.released = 0;
        MemoryBarrier();
        vsc_a.sector = was;
        ++vsc_pins;
        return 1;
    }
    /* Nobody stays: while another PC works that sector out, what stands in A keeps it there, held by nobody, until it is
     * empty (perf/sector_owner/left_out.rs, home_rests). */
    if (was && next && was != next && !tabled && x4sown_scene_home_rests(was, vsc_empty(scene))) {
        vsc_a.point = NULL;
        vsc_a.view = 0;
        vsc_a.released = 0;
        MemoryBarrier();
        vsc_a.sector = was;
        ++vsc_pins;
        return 1;
    }
    return 0;
}
/* A super highway that is a place of its own lies in no sector: A stays with those who stay, and does not go along. */
static int vsc_a_pin(void *scene, void *zone) {
    void *const sector = zone ? rc_ancestor(zone, 0x58) : NULL;
    return vsc_a_pin_from(scene, zone && !sector ? x4sown_ride_place(zone) : sector);
}
/* The anchors of every held scene, pinned A's too; with 'latch' A at view point 1's zone while it is not
 * pinned (and pinned instead, by X4's camera call's rule, when view point 1 leaves a sector another view
 * point stays in). */
static void vsc_anchors(void) {
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].sector && vsc_entries[k].point) {
            vsc_anchor(&vsc_entries[k]);
        }
    }
    if (!vsc_a.sector && vsc_anchor_latch && vsc_a.scene && view_count &&
        vsc_read_ok(x4_component_pointer(view_points[0]), view_ids[0])) {
        unsigned char *const zone = rc_ancestor(x4_component_pointer(view_points[0]), 0x6d);
        if (zone && !vsc_a_pin(vsc_a.scene, zone)) {
            vsc_entry_t home;
            memset(&home, 0, sizeof(home));
            home.scene = vsc_a.scene;
            home.point = x4_component_pointer(view_points[0]);
            const uint64_t moves = vsc_moves;
            vsc_anchor(&home);
            vsc_anchor_home += vsc_moves - moves;
        }
    }
    if (vsc_a.sector && vsc_a.point) {
        vsc_anchor(&vsc_a);
    }
}
/* The super highways' scenes, for the view points just latched. Not once the world is going: the view points go with it,
 * so a highway with a scene seems left, and its ships would be walked while X4 frees them. */
static void vsc_ride_anchor(void *scene, void *point) {
    vsc_entry_t own;
    memset(&own, 0, sizeof(own));
    own.scene = scene;
    own.point = point;
    vsc_anchor(&own);
}
static void vsc_rides_latch(int joins) {
    void *points[VIEW_MAX];
    if (rc_world_gone()) {
        return;
    }
    memset(points, 0, sizeof(points));
    for (unsigned i = 0; i < view_count && i < VIEW_MAX; i++) {
        void *const point = x4_component_pointer(view_points[i]);
        points[i] = vsc_read_ok(point, view_ids[i]) ? point : NULL;
    }
    x4sown_rides_latch(points, VIEW_MAX, joins, vsc_ride_anchor);
}
/* rc_frame, after view point 1 is latched. */
static int vsc_frame(uint64_t tick) {
    if (!vsc_created) {
        if (!vsc_create()) {
            return 0;
        }
        InterlockedExchange(&vsc_active, 1);
        vsc_rides_latch(join_tick_base() != 0);
    }
    vsc_latch(tick);
    vsc_anchors();
    return 1;
}
/* The view points' latch holds its refresh while the zone slot is not ours (view_refresh_hold): the group
 * goes in at the gate's join point after the first admitted frame, and that frame's latch came first. A hot
 * joiner latches without a refresh and installs the group at its admission (session/join/join_passes.h). */
static int vsc_refresh_hold(void) {
    return vsc_armed && !vsc_installed && !join_tick_base();
}
/* The view points' latch, before its attention refresh: the table and the anchors for the view points it just
 * latched. Not before the scenes exist (the first frame's creation stays vsc_frame's) and not without view
 * point 1, whose sector is A's. */
static void vsc_before_refresh(uint64_t tick) {
    uint64_t id = 0;
    if (!vsc_armed || !vsc_created || !InterlockedCompareExchange(&vsc_active, 0, 0)) {
        return;
    }
    /* Before all else: who flies on a super highway is seen on every PC, whatever this PC's own player does. */
    vsc_rides_latch(0);
    if (!view_count || !x4_component_pointer(view_points[0]) ||
        !read_local((unsigned char *)x4_component_pointer(view_points[0]) + 8, &id, 8) || id != view_ids[0]) {
        return;
    }
    vsc_latch_home(tick, rc_ancestor(x4_component_pointer(view_points[0]), 0x58));
    vsc_anchors();
    ++vsc_pre;
}
/* Only a shared view point can move a managed scene in latch mode. Native mode retains A's pin. */
static void vsc_anchor_call(void *scene, void **zone, unsigned char rebase) {
    const vsc_anchor_fn native =
            vsc_anchor_native ? vsc_anchor_native : (vsc_anchor_fn)(void *)(X4P(VSC_ANCHOR));
    InterlockedIncrement64(&rc_stub_calls[RC_VIEW_ANCHOR_CALL]);
    if (InterlockedCompareExchange(&vsc_active, 0, 0) && scene && zone) {
        if (scene == vsc_a.scene && *zone) {
            if (vsc_a.sector) {
                ++vsc_anchor_skips;
                return;
            }
            if (vsc_anchor_latch) {
                ++vsc_anchor_camera;
                return;
            }
            if (vsc_a_pin(scene, *zone)) {
                ++vsc_anchor_skips;
                return;
            }
        } else if (vsc_anchor_latch) {
            /* Released scenes can still contain bodies during the grace period. */
            for (unsigned k = 0; k < VSC_ENTRIES; k++) {
                if (scene == vsc_entries[k].scene && *zone) {
                    ++vsc_table_camera;
                    vsc_table_camera_tick = stats.issued;
                    return;
                }
            }
        }
    }
    native(scene, zone, rebase);
}
