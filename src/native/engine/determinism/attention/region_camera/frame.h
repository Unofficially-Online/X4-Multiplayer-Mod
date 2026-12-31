/* Region camera, part: arm, the stand-ins of each frame, the join point and a joiner's install. */

#ifndef X4MP_RUST_REGION_CAMERA
/* Before the first admitted frame, on the MoveWorker: check one group and its
 * prerequisites, allocate the pages; the sites follow at the first rc_frame. */
static int rc_arm(int group) {
    if (group < 0 || group >= RC_GROUPS) {
        return 0;
    }
    if (rc_armed_groups & (1u << group)) {
        return stats.active != 0; /* Identical rerun after a loading-UI reload. */
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!view_installed || !mt_installed || (group == RC_REGION && mt_region.mode != MT_SYNC) ||
        (group == RC_TRAFFIC && mt_traffic.mode != MT_SYNC) ||
        (group == RC_POLICY && !(rc_armed_groups & ((1u << RC_TRAFFIC) | (1u << RC_HIGHWAY)))) ||
        (group == RC_VIEW_SCENES && !(rc_armed_groups & (1u << RC_SCENES))) ||
        (group == RC_FIELD_FILL && !(rc_armed_groups & (1u << RC_FIELDS))) ||
        (group == RC_FIELD_STORES && (!(rc_armed_groups & (1u << RC_REGION)) || !rc_rsim ||
                                      !(rc_armed_groups & (1u << RC_FIELD_FILL)) || !rc_fill_views)) ||
        (group == RC_REGION_SIM && (!(rc_armed_groups & (1u << RC_REGION)) || !rc_rsim)) ||
        (group == RC_EFFECT_VIEWS && (!(rc_armed_groups & (1u << RC_REGION)) || !rc_rsim)) ||
        (group == RC_TRAFFIC_PASS && !(rc_armed_groups & (1u << RC_TRAFFIC_ROWS)))) {
        rc_stage = "needs";
        return 0;
    }
    if (GetModuleHandleW(L"x4lan_fixedtick_64.dll")) {
        rc_stage = "foreign_module";
        return 0;
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].group == group && rc_site_state(i) != 0) {
            rc_stage = "site";
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        if (rc_calls[i].group == group && rc_call_state(i) != 0) {
            rc_stage = "site";
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jumps[i].group == group && rc_jump_state(i) != 0) {
            rc_stage = "site";
            return 0;
        }
    }
    if (!rc_pins_ok(1u << group)) {
        rc_stage = "pins";
        return 0;
    }
    if (group == RC_VIEW_SCENES && !vsc_slots_native()) {
        rc_stage = "site";
        return 0;
    }
    if (!rc_page) {
        rc_page = rc_alloc_near(RC_PAGE_SIZE, PAGE_READWRITE);
    }
    if (!rc_stubs) {
        rc_stubs = rc_alloc_near(RC_STUB_SIZE, PAGE_EXECUTE_READ);
    }
    if (!rc_page || !rc_stubs) {
        rc_stage = "page";
        return 0;
    }
    if (!rc_armed_groups) {
        memset(rc_page, 0, RC_PAGE_SIZE);
        rc_policy = 0;
        rc_page_slots();
        if (!rc_write_stubs()) {
            rc_stage = "stubs";
            return 0;
        }
        if (!rc_unwind()) {
            rc_stage = "unwind";
            return 0;
        }
        rc_next = 0;
        rc_updates = rc_native_frames = rc_viewpoint_id = rc_viewpoint_key = rc_install_tick =
                rc_install_waits = 0;
        rc_tick = UINT64_MAX;
        rc_failures = 0;
        rc_restored = 0;
        rc_view_zone = rc_view_sector = NULL;
        for (unsigned i = 0; i < RC_CALLS; i++) {
            rc_stub_calls[i] = 0;
        }
        rc_installed_groups = 0;
        rc_effect_rows = 0;
        rc_next2 = 0;
        rc_vp2_zone = rc_vp2_sector = NULL;
        rc_vp2_id = rc_vp2_key = rc_vp2_updates = 0;
        rc_context_skipped = 0;
        rc_view_sector58 = rc_vp2_cluster = NULL;
        rc_picks = rc_picks_two = rc_hw_others_set = rc_hw_others_asked = 0;
        rc_pick_rows = 0;
        rc_pick_rows_ticks = 0;
        rc_pick_rows_from = 0;
        for (unsigned i = 0; i < RC_SITES; i++) {
            rc_site_picks[i] = 0;
        }
        InterlockedExchange(&rc_shape_count, -1);
        rc_shape_aligned = rc_shape_unmapped = rc_shape_near = rc_shape_far = rc_shape_native = 0;
        rc_mining_calls = rc_mining_near_count = rc_mining_foreign = rc_xs_near = rc_xs_far = rc_xs_targets =
                rc_xs_players = rc_probe_crystal_far = 0;
        rc_repair_boxes = rc_repair_apart = rc_repair_x4 = rc_repair_ours = 0;
        for (unsigned i = 0; i < RC_PLACE_KINDS; i++) {
            rc_place_asked[i] = rc_place_apart[i] = 0;
        }
        rc_place_x4 = rc_place_ours = rc_place_none = rc_place_helper = 0;
        rc_trade_bays = rc_trade_apart = rc_trade_x4 = rc_trade_rest = 0;
        rc_stop = RC_STOP_REASON;
        memset((void *)rc_probe_counts, 0, sizeof(rc_probe_counts));
        memset(rc_jump_done, 0, sizeof(rc_jump_done));
        rc_hw_rows = 0;
        rc_hw_from = rc_hw_to = 0;
        rc_hw_speed_keyed = rc_hw_speed_unmapped = 0;
        rc_uncovered_ticks = 0;
        rc_uncovered_now = 0;
        rc_shape_unkeyed = 0;
        rc_sound_seeds = 0;
        rc_fill_view = 0;
        rc_fill_frames = rc_fill_cells = rc_fill_nodes = rc_fill_spawned = 0;
        tq_reset();
        tp_reset();
        tk_reset();
        rc_rsim = 0;
        rc_rsim_view = NULL;
        rc_rsim_object = NULL;
        rc_rsim_parents = rc_rsim_moved = rc_rsim_effects = 0;
        rc_rsim_max = 0;
        rc_rsim_zone_calls = rc_rsim_zones = 0;
        rc_effect_views = 0;
        rc_ev_calls = rc_ev_moved = 0;
        rc_fill_views = 0;
        rc_fill_points = 0;
        rc_fv_keeps = rc_fv_highways = rc_fv_foreign = 0;
        rc_fv_highway = 0;
        rc_fv_thread = 0;
        fsc_reset();
        qc_reset();
        rc_field_stores = 0;
        rc_fs_reader = 0;
        rc_fs_reader_held = 0;
        rc_fs_reader_passes = rc_fs_reader_yields = 0;
        rc_fs_current = 0;
        rc_fs_cluster_id = 0;
        rc_fs_made = rc_fs_passes = rc_fs_skips = rc_fs_returns = rc_fs_unloads = rc_fs_failed =
                rc_fs_relisted = 0;
        rc_standins_max = 2u;
        rc_standins_armed = 0;
        rc_more = 0;
        memset(rc_k_next, 0, sizeof(rc_k_next));
        for (unsigned i = 0; i < VIEW_MAX; i++) {
            rc_vp_sector[i] = NULL;
        }
    }
    if (group == RC_SHAPE_REFRESH) {
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
    }
    if (group == RC_POLICY) {
        rc_policy = 1;
        rc_lt_prepare();
        rc_place_prepare();
    }
    if (group == RC_FIELD_STORES) {
        rc_field_stores = 1;
    }
    if (group == RC_EFFECT_VIEWS) {
        rc_effect_views = 1;
    }
    if (group == RC_VIEW_SCENES) {
        vsc_armed = 1;
        view_before_refresh = vsc_before_refresh;
        view_refresh_hold = vsc_refresh_hold;
    }
    if (!rc_installed) {
        InterlockedExchange(&rc_gone, 0);
        rc_universe = NULL;
    } /* a new session's world */
    if (group == RC_EFFECTS && !rc_effect_hold()) {
        rc_stage = "settings";
        return 0;
    } /* before the session's load */
    rc_armed_groups |= 1u << group;
    rc_mode = RC_VIEW;
    rc_installed = 1;
    rc_stage = "armed";
    return 1;
}
/* native_gate_viewpoint_standins: how many view points the policy answers for (2..VIEW_MAX), before the first
 * frame. */
static int rc_standins_arm(unsigned n) {
    if (rc_standins_armed) {
        return rc_standins_max == n; /* identical re-arm after the post-load UI reload */
    }
    if (n < 2u || n > VIEW_MAX || !rc_policy || !rc_installed || stats.issued ||
        GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    rc_standins_max = n;
    rc_standins_armed = 1;
    return 1;
}
/* Slot 6 of every admitted frame, after the view points latch: the stand-in
 * for the next region and traffic passes and the next frame's simulation. */
static int rc_join_install(uint64_t tick);
static int rc_frame_body(uint64_t tick, int full);
static int rc_frame(uint64_t tick) {
    if (!rc_installed || !stats.active || GetCurrentThreadId() != ui_thread || tick != stats.issued) {
        return rc_fail("frame_guard");
    }
    return rc_frame_body(tick, 1);
}
/* The stand-ins of this tick from the latched view points. full 0 (session/join/join_passes.h: a joiner's
 * admission, the main thread with the MoveWorker parked): the cameras, their sectors and the uncovered count
 * only, without the view scenes, the shape latch and the field fill, which belong to a frame. */
static int rc_frame_body(uint64_t tick, int full) {
    void *viewpoint = NULL;
    uint64_t id = 0;
    if (view_latched && view_count) {
        viewpoint = x4_component_pointer(view_points[0]);
        if (!read_local((unsigned char *)viewpoint + 8, &id, 8) || id != view_ids[0]) {
            viewpoint = NULL;
            id = 0;
        }
    }
    if (viewpoint && rc_world_gone()) {
        viewpoint = NULL;
        id = 0;
    } /* the world went: no stand-in latched */
    if (viewpoint && !rc_universe) {
        rc_universe = *(void *volatile *)(X4P(RC_UNIVERSE)); /* the world the stand-ins are of */
    }
    if (!viewpoint) {
        unsigned char *universe = *(unsigned char *volatile *)(X4P(RC_UNIVERSE));
        void *player = NULL, *camera = NULL;
        if (universe) {
            read_local(universe + 0x230, &player, 8);
            if (!InterlockedCompareExchange(&rc_gone, 0, 0)) { /* rc_standins_off */
                read_local(universe + 0x3d0, &camera, 8);
            }
        }
        InterlockedExchangePointer(rc_manager_camera(), NULL);
        InterlockedExchangePointer(rc_shadow_player(), player);
        InterlockedExchangePointer(rc_shadow_camera(), camera);
        ++rc_native_frames;
    } else {
        unsigned char *camera = rc_page + RC_CAMERAS + rc_next * RC_CAMERA_SIZE;
        rc_view_zone = rc_ancestor(viewpoint, 0x6d);
        rc_view_sector = rc_ancestor(viewpoint, 0xf);
        rc_view_sector58 = rc_ancestor(viewpoint, 0x58);
        rc_write_camera(camera, viewpoint);
        MemoryBarrier();
        InterlockedExchangePointer(rc_shadow_player(), viewpoint);
        InterlockedExchangePointer(rc_shadow_camera(), camera);
        InterlockedExchangePointer(rc_manager_camera(), camera);
        rc_next ^= 1;
    }
    if (full && vsc_armed && viewpoint && !vsc_frame(tick)) {
        return rc_fail("view_scenes");
    }
    /* Viewpoint 2 for the scene choice: the first view point in slot order in another sector, else the
     * second. */
    void *viewpoint2 = NULL;
    uint64_t id2 = 0;
    if (viewpoint && view_count >= 2) {
        unsigned chosen = 1;
        for (unsigned i = 1; i < view_count && i < VIEW_MAX; i++) {
            void *p = x4_component_pointer(view_points[i]);
            uint64_t pid = 0;
            if (!p || !read_local((unsigned char *)p + 8, &pid, 8) || pid != view_ids[i]) {
                continue;
            }
            void *sector = rc_ancestor(p, 0x58);
            if (sector && sector != rc_view_sector58) {
                chosen = i;
                break;
            }
        }
        viewpoint2 = x4_component_pointer(view_points[chosen]);
        if (!viewpoint2 || !read_local((unsigned char *)viewpoint2 + 8, &id2, 8) || id2 != view_ids[chosen]) {
            viewpoint2 = NULL;
            id2 = 0;
        }
    }
    if (!viewpoint2) {
        InterlockedExchangePointer(rc_manager2_camera(), NULL);
        rc_vp2_zone = rc_vp2_sector = rc_vp2_cluster = NULL;
        InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x230), *rc_shadow_player());
        InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x3d0), *rc_shadow_camera());
    } else {
        unsigned char *camera2 = rc_page + RC_CAMERAS2 + rc_next2 * RC_CAMERA_SIZE;
        rc_vp2_zone = rc_ancestor(viewpoint2, 0x6d);
        rc_vp2_sector = rc_ancestor(viewpoint2, 0x58);
        rc_vp2_cluster = rc_ancestor(viewpoint2, 0xf);
        rc_write_camera(camera2, viewpoint2);
        MemoryBarrier();
        InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x230), viewpoint2);
        InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x3d0), camera2);
        InterlockedExchangePointer(rc_manager2_camera(), camera2);
        rc_next2 ^= 1;
        ++rc_vp2_updates;
    }
    unsigned klass2;
    rc_vp2_key = id2 ? world_identity_key(id2, &klass2) : 0;
    rc_vp2_id = id2;
    /* Stand-ins 2..7: first the first view point of each further sector (preserving sector coverage
     * priority), then any remaining distinct view points in already-covered sectors so multiple players in
     * the same sector each hold a stand-in camera for nearest-player traffic/policy resolution. */
    void *held[VIEW_MAX];
    held[0] = viewpoint;
    held[1] = viewpoint2;
    unsigned more = 0;
    if (rc_standins_max > 2u && viewpoint && viewpoint2 && rc_vp2_sector &&
        rc_vp2_sector != rc_view_sector58) {
        for (unsigned i = 1; i < view_count && i < VIEW_MAX && 2u + more < rc_standins_max; i++) {
            void *p = x4_component_pointer(view_points[i]);
            uint64_t pid = 0;
            if (!p || !read_local((unsigned char *)p + 8, &pid, 8) || pid != view_ids[i]) {
                continue;
            }
            void *sector = rc_ancestor(p, 0x58);
            int seen = !sector || sector == rc_view_sector58 || sector == rc_vp2_sector;
            for (unsigned k = 2; !seen && k < 2u + more; k++) {
                seen = rc_k_sector[k] == sector;
            }
            if (seen) {
                continue;
            }
            const unsigned k = 2u + more;
            unsigned char *camera = rc_page + rc_k_cameras[k] + rc_k_next[k] * RC_CAMERA_SIZE;
            rc_k_zone[k] = rc_ancestor(p, 0x6d);
            rc_k_sector[k] = sector;
            rc_k_cluster[k] = rc_ancestor(p, 0xf);
            rc_write_camera(camera, p);
            MemoryBarrier();
            InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x230), p);
            InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x3d0), camera);
            InterlockedExchangePointer(rc_k_manager_camera(k), camera);
            rc_k_next[k] ^= 1;
            held[k] = p;
            ++more;
        }
    }
    if (rc_standins_max > 2u && viewpoint && viewpoint2) {
        for (unsigned i = 1; i < view_count && i < VIEW_MAX && 2u + more < rc_standins_max; i++) {
            void *p = x4_component_pointer(view_points[i]);
            uint64_t pid = 0;
            if (!p || !read_local((unsigned char *)p + 8, &pid, 8) || pid != view_ids[i]) {
                continue;
            }
            int dup = 0;
            for (unsigned k = 0; !dup && k < 2u + more; k++) {
                dup = held[k] == p;
            }
            if (dup) {
                continue;
            }
            void *sector = rc_ancestor(p, 0x58);
            if (!sector) {
                continue;
            }
            const unsigned k = 2u + more;
            unsigned char *camera = rc_page + rc_k_cameras[k] + rc_k_next[k] * RC_CAMERA_SIZE;
            rc_k_zone[k] = rc_ancestor(p, 0x6d);
            rc_k_sector[k] = sector;
            rc_k_cluster[k] = rc_ancestor(p, 0xf);
            rc_write_camera(camera, p);
            MemoryBarrier();
            InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x230), p);
            InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x3d0), camera);
            InterlockedExchangePointer(rc_k_manager_camera(k), camera);
            rc_k_next[k] ^= 1;
            held[k] = p;
            ++more;
        }
    }
    InterlockedExchange(&rc_more, (LONG)more);
    for (unsigned k = 2u + more; k < VIEW_MAX; k++) { /* unused: no camera, the shadow as view point 1's */
        InterlockedExchangePointer(rc_k_manager_camera(k), NULL);
        rc_k_sector[k] = rc_k_cluster[k] = rc_k_zone[k] = NULL;
        InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x230), *rc_shadow_player());
        InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x3d0), *rc_shadow_camera());
    }
    /* Every latched view point's sector, for the effect camera's nearest view point (rc_effect_nearest). */
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        void *p = viewpoint && i < view_count ? x4_component_pointer(view_points[i]) : NULL;
        uint64_t pid = 0;
        rc_vp_sector[i] = p && read_local((unsigned char *)p + 8, &pid, 8) && pid == view_ids[i]
                                  ? rc_ancestor(p, 0x58)
                                  : NULL;
    }
    /* View points neither stand-in answers for: no scene, no traffic, no highway parameter near them. */
    rc_uncovered_now = 0;
    for (unsigned i = 1; viewpoint && i < view_count && i < VIEW_MAX; i++) {
        void *p = x4_component_pointer(view_points[i]);
        uint64_t pid = 0;
        if (!p || !read_local((unsigned char *)p + 8, &pid, 8) || pid != view_ids[i]) {
            continue;
        }
        void *sector = rc_ancestor(p, 0x58);
        int covered = !sector || sector == rc_view_sector58 || sector == rc_vp2_sector;
        for (unsigned k = 2; !covered && k < 2u + (unsigned)rc_more; k++) {
            covered = rc_k_sector[k] == sector;
        }
        if (!covered) {
            ++rc_uncovered_now;
        }
    }
    if (rc_uncovered_now) {
        ++rc_uncovered_ticks;
    }
    if (full) {
        rc_shape_latch();
    }
    if (full && rc_fill_view && viewpoint && (rc_installed_groups & (1u << RC_FIELD_FILL)) &&
        !rc_fill_frame(viewpoint, tick)) {
        return rc_fail("field_fill_entries");
    }
    unsigned klass;
    rc_viewpoint_key = id ? world_identity_key(id, &klass) : 0;
    rc_viewpoint_id = id;
    rc_tick = tick;
    ++rc_updates;
    return 1;
}
/* Groups whose sites read no stand-in and run in no pass (sound_rng's two calls): written at the first join
 * point that finds the MoveWorker parked, also before any stand-in, i.e. the gate tick before the first
 * admitted frame. */
#define RC_EARLY_GROUPS (1u << RC_SOUND)
static uint64_t rc_early_tick = UINT64_MAX, rc_early_waits;
/* Gate tick, main thread, right after mt_join: the sites of every armed group,
 * once an admitted frame has set the stand-in, while the MoveWorker is parked
 * and no armed group's pass runs; otherwise again at the next gate tick. The
 * early groups go in at the first such tick with the MoveWorker parked. */
static int rc_join_point(uint64_t tick) {
    if (!rc_lt_finish()) {
        return 0;
    }
    unsigned pending = rc_armed_groups & ~rc_installed_groups;
    if (!rc_installed || !pending) {
        return 1;
    }
    if (pending & RC_EARLY_GROUPS) {
        if (!mt_worker_parked()) {
            ++rc_early_waits;
        } else {
            for (unsigned g = 0; g < RC_GROUPS; g++) {
                if ((pending & RC_EARLY_GROUPS & (1u << g)) && !rc_install_group(g)) {
                    rc_remove_patches();
                    return rc_fail("cas");
                }
            }
            rc_early_tick = tick;
            pending &= ~RC_EARLY_GROUPS;
            if (!pending) {
                rc_install_tick = tick;
                rc_stage = "installed";
            }
        }
    }
    if (!pending || !rc_updates) {
        return 1;
    }
    if (!mt_worker_parked() || !rc_passes_idle()) {
        if (++rc_install_waits >= RC_INSTALL_WAITS) {
            return rc_fail("busy");
        }
        return 1;
    }
    for (unsigned g = 0; g < RC_GROUPS; g++) {
        if ((pending & (1u << g)) && !rc_install_group(g)) {
            rc_remove_patches();
            return rc_fail("cas");
        }
    }
    rc_install_tick = tick;
    rc_stage = "installed";
    return 1;
}
/* A hot joiner (session/join/join.h) admits its first frame T+1 straight after its load, with its passes not
 * joined yet, so the join point would install only after T+2 and two steps would run with the local camera.
 * So session/join/join_passes.h calls this at the admission on the main thread (the MoveWorker parked, the
 * loading frame's passes waited out), after the stand-ins of T. Never waits; which condition stood in the way
 * is counted (not parked / busy). */
static uint64_t rc_join_installs, rc_join_not_parked, rc_join_busy;
static int rc_join_install(uint64_t tick) {
    if (!rc_lt_finish()) {
        return 0;
    }
    const unsigned pending = rc_armed_groups & ~rc_installed_groups;
    if (!pending) {
        return 1;
    }
    if (!mt_worker_parked()) {
        ++rc_join_not_parked;
        return 1;
    }
    if (!rc_passes_idle()) {
        ++rc_join_busy;
        return 1;
    }
    for (unsigned g = 0; g < RC_GROUPS; g++) {
        if ((pending & (1u << g)) && !rc_install_group(g)) {
            rc_remove_patches();
            return rc_fail("cas");
        }
    }
    rc_install_tick = tick;
    rc_stage = "installed";
    ++rc_join_installs;
    return 1;
}
#endif
