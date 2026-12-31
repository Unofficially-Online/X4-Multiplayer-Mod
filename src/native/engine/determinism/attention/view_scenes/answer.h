/* View scenes, part: slot 943's answer: the table, pinned A, lazy scenes. */

/* ---- Slot 943's answer ---- */

/* A is pinned elsewhere and X4 answers A for this sector (the universe player's): a table scene now, if a
 * latched view point is in the sector and a scene is free. Not in a client's own presentation scope: what a
 * client asks for its own display must not change the table. No latched view point there: a teleport's
 * arrival in the sector (walk.h vsc_arrival_note) takes its place until the next latch. */
static void *vsc_lazy_scene(void *sector) {
    if (InterlockedCompareExchange(&pres_open, 0, 0)) {
        return NULL;
    }
    void *point = NULL;
    unsigned view = 0;
    void *points[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    const unsigned count = vsc_holders(points, ids);
    for (unsigned i = 0; !point && i < count; i++) {
        if (vsc_read_ok(points[i], ids[i]) && rc_ancestor(points[i], 0x58) == sector) {
            point = points[i];
            view = i;
        }
    }
    const int arrival = !point && vsc_arrival_room && rc_ancestor(vsc_arrival_room, 0x58) == sector;
    if (arrival) {
        point = vsc_arrival_room;
        view = vsc_arrival_view;
    }
    if (!point) {
        return NULL;
    }
    int free = 0;
    unsigned k = vsc_first_free(sector, stats.issued, &free);
    if (k == VSC_ENTRIES && (k = vsc_last_free(stats.issued, &free)) == VSC_ENTRIES) {
        return NULL;
    }
    vsc_entry_t *const e = &vsc_entries[k];
    e->point = point;
    e->view = view;
    e->released = 0;
    MemoryBarrier();
    e->sector = sector;
    ++vsc_lazy;
    ++vsc_assigns;
    vsc_returns += free == 3;
    vsc_arrival_made += arrival;
    vsc_anchor(e);
    return e->scene;
}
/* 'latch', A not pinned, X4 answers A for `sector`: when that is view point 1's sector now and A's anchor is
 * still in the sector it came from, where another view point stays, A is pinned there (the question of view
 * point 1's ship at its re-parent, before the latch). Not in a client's own presentation scope. */
static int vsc_a_pin_ask(void *sector) {
    if (!vsc_anchor_latch || vsc_a.sector || !vsc_a.scene || !sector ||
        InterlockedCompareExchange(&pres_open, 0, 0) || !view_count ||
        !vsc_read_ok(x4_component_pointer(view_points[0]), view_ids[0]) ||
        rc_ancestor(x4_component_pointer(view_points[0]), 0x58) != sector) {
        return 0;
    }
    if (vsc_a_pin_from(vsc_a.scene, sector)) {
        ++vsc_pins_ask;
        return 1;
    }
    /* Nobody stays where A is anchored: A goes to view point 1's new zone now, before the body this question
     * is for is made, as X4's camera call did in 'native'. At the latch that body would be in the old
     * anchor's frame, which a move into another cluster does not rebase. */
    unsigned char *const now = *(unsigned char *volatile *)((unsigned char *)vsc_a.scene + 0x40);
    if (now && rc_ancestor(now, 0x58) != sector) {
        vsc_entry_t home;
        memset(&home, 0, sizeof(home));
        home.scene = vsc_a.scene;
        home.point = x4_component_pointer(view_points[0]);
        const uint64_t moves = vsc_moves;
        vsc_anchor(&home);
        vsc_anchor_ask += vsc_moves - moves;
    }
    return 0;
}
/* X4's answer for a zone of `sector` as it would be outside the slot scope it was asked in; outside one: as
 * it is. */
static void *vsc_unscoped(void *zone, void *sector, void *scene) {
    if (pstk_scope_slot < 2 || !sector || !vsc_a.scene || !view_count ||
        !vsc_read_ok(x4_component_pointer(view_points[0]), view_ids[0])) {
        return scene;
    }
    if (vsc_home_sector(rc_ancestor(x4_component_pointer(view_points[0]), 0x58)) == sector) {
        if (scene != vsc_a.scene) {
            ++vsc_scoped_home;
            vsc_ask_note(zone, sector, scene, 1);
        }
        return vsc_a.scene;
    }
    if (scene == vsc_a.scene) {
        ++vsc_scoped_other;
        vsc_ask_note(zone, sector, scene, 0);
        return NULL;
    }
    return scene;
}
/* A's own sector keeps A (X4LS_SCENE_A_KEEP, on by default; =0 off; release 667be88be, 15 Dec). Player 1 teleported
 * away from a station where player 2 stood, both view points following the station. Inside that tick, before the
 * latch, X4 stopped answering A for the station's sector (its player had moved) and gave the camera's B; the table
 * made the sector a lazy scene because view point 2 was there. At the latch the sector was tabled and A was never
 * pinned: A went with player 1, the station's bodies stayed in A, and player 2 fell through the station's floor.
 * Now, while A is not pinned, a question for A's own anchor sector with a latched view point still in it is
 * answered with A; the latch then pins A there when view point 1 has left. The inputs are the latched view points
 * and A's anchor, the same on every client. Not in a presentation scope. Status akeep:<on>/<answers>. */
static int vsc_a_keeps_sector(void *sector) {
    if (!vsc_a_keep_on || !sector || !vsc_a.scene || vsc_a.sector ||
        InterlockedCompareExchange(&pres_open, 0, 0)) {
        return 0;
    }
    unsigned char *const now = *(unsigned char *volatile *)((unsigned char *)vsc_a.scene + 0x40);
    if (!now || rc_ancestor(now, 0x58) != sector) {
        return 0;
    }
    void *points[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    const unsigned count = vsc_holders(points, ids);
    for (unsigned i = 0; i < count; i++) {
        if (vsc_read_ok(points[i], ids[i]) && rc_ancestor(points[i], 0x58) == sector) {
            return 1;
        }
    }
    return 0;
}
/* Slot 943: the table, pinned A, then the native answer; a native B the table does not hold is no scene, and
 * a native A while A is pinned to another sector is a table scene made now, or none. */
static void *vsc_answer(void *zone, vsc_zone_fn native) {
    if (!InterlockedCompareExchange(&vsc_active, 0, 0)) {
        return native(zone);
    }
    void *sector = rc_ancestor(zone, 0x58);
    for (unsigned k = 0; sector && k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].sector == sector) {
            return vsc_entries[k].scene;
        }
    }
    void *const pinned = vsc_a.sector;
    if (sector && pinned == sector) {
        return vsc_a.scene;
    }
    void *scene = vsc_unscoped(zone, sector, native(zone));
    /* No scene from X4, or its B, for a sector the table does not hold yet: a table scene now when a view
     * point is in it (a view point's re-parent raises its new zone's chain before the latch), else none. */
    if (!scene || scene == vsc_entries[0].scene) {
        if (vsc_a_keeps_sector(sector)) { /* X4LS_SCENE_A_KEEP (above) */
            ++vsc_a_keeps;
            return vsc_a.scene;
        }
        void *const made = sector ? vsc_lazy_scene(sector) : NULL;
        if (made) {
            if (scene) {
                ++vsc_lazy_b;
            } else {
                ++vsc_lazy_none;
            }
        }
        return made;
    }
    if (scene && !pinned && scene == vsc_a.scene && vsc_a_pin_ask(sector)) {
        return vsc_lazy_scene(sector);
    }
    if (scene && pinned && scene == vsc_a.scene) {
        return sector ? vsc_lazy_scene(sector) : NULL;
    }
    return scene;
}
/* The scene slot 943 answers for a zone, without changing the table (no pin, no lazy scene): the table,
 * pinned A, X4's own A or nothing (vsc_fpc_rescene). */
static void *vsc_scene_of(void *zone) {
    void *const sector = zone ? rc_ancestor(zone, 0x58) : NULL;
    if (!sector) {
        return x4sown_ride_scene(zone);
    }
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        if (vsc_entries[k].sector == sector) {
            return vsc_entries[k].scene;
        }
    }
    if (vsc_a.sector) {
        return vsc_a.sector == sector ? vsc_a.scene : NULL;
    }
    void *const scene = vsc_unscoped(
            zone, sector, (vsc_zone_native ? vsc_zone_native : (vsc_zone_fn)(void *)(X4P(VSC_ZONE)))(zone));
    if (scene && scene == vsc_a.scene) {
        return scene;
    }
    return vsc_a_keeps_sector(sector) ? vsc_a.scene
                                      : NULL; /* X4LS_SCENE_A_KEEP: what slot 943 answers there now */
}
/* The two slot-943 entries X4 calls. */
static void *vsc_zone_scene(void *zone) {
    return vsc_answer(zone, vsc_zone_native ? vsc_zone_native : (vsc_zone_fn)(void *)(X4P(VSC_ZONE)));
}
static void *vsc_highway_scene(void *zone) {
    const vsc_zone_fn native = vsc_highway_native ? vsc_highway_native : (vsc_zone_fn)(void *)(X4P(VSC_HIGHWAY));
    void *scene = NULL;
    if (InterlockedCompareExchange(&vsc_active, 0, 0) && x4sown_ride_answer(zone, native, &scene)) {
        return scene;
    }
    return vsc_answer(zone, native);
}
