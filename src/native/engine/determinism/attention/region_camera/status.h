/* Region camera, part: the status row. Rust in region_camera/status/ when selected. */
#ifndef X4MP_RUST_REGION_CAMERA
/* rc_status's fields frame= to failures= */
static void rc_status_frame(status_row *row) {
    status_u64(row, "frame", rc_tick == UINT64_MAX ? 0 : rc_tick);
    status_hex_u64(row, "viewpoint", rc_viewpoint_id);
    status_hex64(row, "key", rc_viewpoint_key);
    status_u64(row, "updates", rc_updates);
    status_u64(row, "native_frames", rc_native_frames);
    status_int(row, "restored", rc_restored);
    status_text(row, "stage", rc_stage);
    status_i64(row, "failures", rc_failures);
}
/* rc_status's fields stub_calls= to effects= */
static void rc_status_stub_calls(status_row *row) {
    status_key(row, "stub_calls");
    status_append_u64(row, rc_stub_calls[0]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[1]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[2]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[3]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[4]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[5]);
    status_u64(row, "install_tick", rc_install_tick);
    status_u64(row, "install_waits", rc_install_waits);
    status_key(row, "join_install");
    status_append_u64(row, rc_join_installs);
    status_append_text(row, "/");
    status_append_u64(row, rc_join_not_parked);
    status_append_text(row, "/");
    status_append_u64(row, rc_join_busy);
    status_key(row, "effects");
}
/* rc_status's fields picks= to pick_rows= */
static void rc_status_picks(status_row *row) {
    status_key(row, "picks");
    status_append_u64(row, rc_picks);
    status_append_text(row, "/");
    status_append_u64(row, rc_picks_two);
    status_key(row, "highway_others");
    status_append_u64(row, rc_hw_others_set);
    status_append_text(row, "/");
    status_append_u64(row, rc_hw_others_asked);
    status_i64(row, "pick_rows", rc_pick_rows);
}
/* rc_status's fields shape_refresh= to probe= */
static void rc_status_shape_refresh(status_row *row) {
    status_key(row, "shape_refresh");
    status_append_u64(row, rc_stub_calls[RC_SHAPE_UPDATE_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_SHAPE_INTERVAL_CALL]);
    status_u64(row, "aligned", rc_shape_aligned);
    status_u64(row, "unmapped", rc_shape_unmapped);
    status_u64(row, "near", rc_shape_near);
    status_u64(row, "far", rc_shape_far);
    status_u64(row, "shape_native", rc_shape_native);
    status_key(row, "mining");
    status_append_u64(row, rc_mining_calls);
    status_append_text(row, "/");
    status_append_u64(row, rc_mining_near_count);
    status_append_text(row, "/");
    status_append_u64(row, rc_mining_foreign);
    status_key(row, "crystal");
    status_append_u64(row, rc_probe_counts[0][0]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[0][1]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[0][2]);
    status_append_text(row, ",far:");
    status_append_u64(row, rc_probe_crystal_far);
    status_key(row, "xs");
    status_append_u64(row, rc_stub_calls[RC_XS_EXTERNAL_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_XS_DISTANCE_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_xs_near);
    status_append_text(row, "/");
    status_append_u64(row, rc_xs_far);
    status_key(row, "xs_target");
    status_append_u64(row, rc_stub_calls[RC_XS_TARGET_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_xs_targets);
    status_key(row, "xs_player");
    status_append_u64(row, rc_stub_calls[RC_XS_PLAYER_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_XS_PLAYER_CALL + 1u]);
    status_append_text(row, "/");
    status_append_u64(row, rc_xs_players);
    /* Parts to be mended: asked, X4's place elsewhere, the sums over X4's answers and over ours. */
    status_key(row, "repair_box");
    status_append_u64(row, rc_repair_boxes);
    status_append_text(row, "/");
    status_append_u64(row, rc_repair_apart);
    status_append_text(row, ",x4:");
    status_append_hex64(row, (uint64_t)rc_repair_x4);
    status_append_text(row, ",ours:");
    status_append_hex64(row, (uint64_t)rc_repair_ours);
    /* Places scripts asked about: free, reserved, line of sight, surface, flight orders, dock and park, the rest, a drop's
     * neighbours: asked / X4's elsewhere for each; the sums over X4's answers and over ours; X4's own answer given for want
     * of a shared parent, and to another thread than the steps'. */
    status_key(row, "script_place");
    for (unsigned i = 0; i < RC_PLACE_KINDS; i++) {
        status_append_text(row, i ? "," : "");
        status_append_u64(row, rc_place_asked[i]);
        status_append_text(row, "/");
        status_append_u64(row, rc_place_apart[i]);
    }
    status_append_text(row, ",x4:");
    status_append_hex64(row, (uint64_t)rc_place_x4);
    status_append_text(row, ",ours:");
    status_append_hex64(row, (uint64_t)rc_place_ours);
    status_append_text(row, ",none:");
    status_append_u64(row, rc_place_none);
    status_append_text(row, ",helper:");
    status_append_u64(row, rc_place_helper);
    status_append_text(row, rc_place_on ? ",on" : ",off");
    /* Docked ships' places for a trade's traffic: asked, X4's elsewhere, the sums over X4's answers and over ours. */
    status_key(row, "trade_place");
    status_append_u64(row, rc_trade_bays);
    status_append_text(row, "/");
    status_append_u64(row, rc_trade_apart);
    status_append_text(row, ",x4:");
    status_append_hex64(row, (uint64_t)rc_trade_x4);
    status_append_text(row, ",rest:");
    status_append_hex64(row, (uint64_t)rc_trade_rest);
    status_key(row, "probe");
    status_append_text(row, "walk:");
}
/* rc_status's fields highway_rows= to shape_unkeyed= */
static void rc_status_highway_rows(status_row *row) {
    status_append_text(row, ",booster:");
    status_append_u64(row, rc_probe_counts[10][0] + rc_probe_counts[11][0]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[10][1] + rc_probe_counts[11][1]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[10][2] + rc_probe_counts[11][2]);
    status_append_text(row, ",zone921:");
    status_append_u64(row, rc_probe_counts[12][0]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[12][1]);
    status_append_text(row, "/");
    status_append_u64(row, rc_probe_counts[12][2]);
    status_key(row, "highway_rows");
    status_append_u64(row, rc_stub_calls[RC_HWROW_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_HWROW_CALL + 1]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_HWROW_CALL + 2]);
    status_append_text(row, ",rows:");
    status_append_i64(row, rc_hw_rows);
    status_key(row, "highway_speed");
    status_append_u64(row, rc_hw_speed_keyed);
    status_append_text(row, "/");
    status_append_u64(row, rc_hw_speed_unmapped);
    status_key(row, "sound");
    status_append_u64(row, rc_stub_calls[RC_SOUND_CALL]);
    status_append_text(row, "/");
    status_append_u64(row, rc_stub_calls[RC_SOUND_CALL + 1u]);
    status_key(row, "standins");
    {
        unsigned active_standins = 0;
        if (rc_two_sectors()) {
            active_standins = 2u + (unsigned)rc_more;
        } else if (rc_page && *rc_manager_camera()) {
            active_standins = 1u;
            if (rc_policy) {
                void *const cam0 = *rc_manager_camera();
                void *const cam1 = rc_standin(rc_manager2_camera());
                if (cam1 && rc_vp2_sector) {
                    void *vp0 = NULL, *vp1 = NULL;
                    memcpy(&vp0, (unsigned char *)cam0 + 0x770, 8);
                    memcpy(&vp1, (unsigned char *)cam1 + 0x770, 8);
                    if (rc_more > 0 || (vp0 && vp1 && vp0 != vp1)) {
                        active_standins = 2u + (unsigned)rc_more;
                    }
                }
            }
        }
        status_append_uint(row, active_standins);
    }
    status_append_text(row, "/");
    status_append_uint(row, rc_standins_max);
    status_key(row, "uncovered");
    status_append_u64(row, rc_uncovered_ticks);
    status_append_text(row, "/");
    status_append_uint(row, rc_uncovered_now);
    status_u64(row, "shape_unkeyed", rc_shape_unkeyed);
}
/* Region camera, part: the REGION_CAMERA status row. */

static int rc_status(char *out, size_t capacity) {
    char groups[288] = "-", installed[288] = "-", site_picks[240] = "-", scenes[420] = "0", fill[160] = "off",
         rows[120] = "off", pass[512];
    tp_status(pass, sizeof(pass));
    int a = 0, b = 0, c = 0;
    uint32_t attempts = 0, culls = 0;
    if (vsc_armed) {
        vsc_status(scenes, sizeof(scenes));
    }
    if (rc_armed_groups & (1u << RC_TRAFFIC_ROWS)) {
        snprintf(rows, sizeof(rows), "early:%llu,late:%llu,sim:%llu,outside:%llu",
                 (unsigned long long)tq_early_count, (unsigned long long)tq_late_count,
                 (unsigned long long)tq_sim_count, (unsigned long long)tq_outside_count);
    }
    if (rc_armed_groups & (1u << RC_FIELD_FILL)) {
        snprintf(fill, sizeof(fill), "%s,frames:%llu,cells:%llu,nodes:%llu,spawned:%llu,far_bad:%llu",
                 rc_fill_view ? "view" : "block", (unsigned long long)rc_fill_frames,
                 (unsigned long long)rc_fill_cells, (unsigned long long)rc_fill_nodes,
                 (unsigned long long)rc_fill_spawned, (unsigned long long)rc_fill_far_bad);
    }
    uint64_t walk[3] = {0, 0, 0};
    for (unsigned k = 1; k <= 9; k++) {
        for (unsigned t = 0; t < 3; t++) {
            walk[t] += (uint64_t)rc_probe_counts[k][t];
        }
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object) {
            c += snprintf(site_picks + c, sizeof(site_picks) - (size_t)c, "%s%llu", c ? "/" : "",
                          (unsigned long long)rc_site_picks[i]);
        }
    }
    read_local(X4P(RC_EFFECT_ATTEMPTS), &attempts, 4);
    read_local(X4P(RC_EFFECT_CULLS), &culls, 4);
    for (unsigned g = 0; g < RC_GROUPS; g++) {
        if (rc_armed_groups & (1u << g)) {
            a += snprintf(groups + a, sizeof(groups) - (size_t)a, "%s%s", a ? "," : "", rc_group_names[g]);
        }
        if (rc_installed_groups & (1u << g)) {
            b += snprintf(installed + b, sizeof(installed) - (size_t)b, "%s%s", b ? "," : "",
                          rc_group_names[g]);
        }
    }
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", rc_mode == RC_VIEW ? "view" : "off");
    status_int(&row, "installed", rc_installed);
    rc_status_frame(&row);
    {
        const LONG fk = InterlockedCompareExchange(&rc_pin_fail_kind, 0, 0);
        if (fk) {
            status_key(&row, "pin_fail");
            status_append_uint(&row, rc_pin_fail_idx);
            status_append_text(&row, ":");
            status_append_hex(&row, rc_pin_fail_rva);
            status_append_text(&row, ":");
            status_append_uint(&row, rc_pin_fail_group);
            status_append_text(&row, ":");
            status_append_uint(&row, rc_pin_fail_size);
            status_append_text(&row, ":");
            status_append_uint(&row, (unsigned)fk);
            status_append_text(&row, ":");
            status_append_hex64(&row, rc_pin_fail_head);
        }
    }
    status_text(&row, "groups", groups);
    status_text(&row, "patched", installed);
    rc_status_stub_calls(&row);
    status_append_uint(&row, attempts);
    status_append_text(&row, "/");
    status_append_uint(&row, culls);
    status_u64(&row, "effect_rows", rc_effect_rows);
    status_hex64(&row, "key2", rc_vp2_key);
    status_u64(&row, "scene_calls",
               rc_stub_calls[6] + rc_stub_calls[7] + rc_stub_calls[8] + rc_stub_calls[9] + rc_stub_calls[10]);
    status_u64(&row, "context_calls", rc_stub_calls[RC_CONTEXT_CALL]);
    status_u64(&row, "context_skipped", rc_context_skipped);
    status_text(&row, "policy", rc_policy ? "sector" : "off");
    rc_status_picks(&row);
    status_text(&row, "site_picks", site_picks);
    rc_status_shape_refresh(&row);
    status_append_u64(&row, walk[0]);
    status_append_text(&row, "/");
    status_append_u64(&row, walk[1]);
    status_append_text(&row, "/");
    status_append_u64(&row, walk[2]);
    rc_status_highway_rows(&row);
    status_text(&row, "view_scenes", scenes);
    status_text(&row, "field_fill", fill);
    status_text(&row, "traffic_rows", rows);
    status_text(&row, "traffic_pass", pass);
    status_uint(&row, "stop", rc_stop);
    if (status_fits(&row)) {
        char early[24] = "-";
        if (rc_early_tick != UINT64_MAX) {
            snprintf(early, sizeof(early), "%llu", (unsigned long long)rc_early_tick);
        }
        const int held = rc_effect_held;
        const float own_distance = held ? rc_effect_own : rc_own_effect_distance();
        status_key(&row, "effect_policy");
        status_append_u64(&row, rc_stub_calls[RC_EFFECT_CAMERA_CALL]);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_effect_policy_own);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_effect_policy_standin);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_effect_policy_near);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_effect_policy_first);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_effect_policy_gone);
        status_key(&row, "sound_early");
        status_append_text(&row, early);
        status_append_text(&row, "/");
        status_append_u64(&row, rc_early_waits);
        status_key(&row, "effect_distance");
        status_append_fixed(
                &row, held || (rc_installed_groups & (1u << RC_EFFECTS)) ? RC_EFFECT_DISTANCE : own_distance,
                2);
        status_append_text(&row, "/");
        status_append_fixed(&row, own_distance, 2);
    }
    if (status_fits(&row)) { /* X4MP_LOAD_TRAFFIC_ONCE (site_states.h) */
        status_counted(&row, rc_lt_text(status_at(&row), status_room(&row)));
    }
    if (status_fits(&row)) {
        /* region 'sim' (the pass's calls, where the caches' answer differed) and field_fill 'views' (view
         * points of the last fill, objects kept for another view point, Field::vfunc10 calls while view point
         * 1 rode a highway, off-thread calls) */
        char rsim[128] = "off", views[96] = "off";
        if (rc_armed_groups & (1u << RC_REGION)) {
            snprintf(
                    rsim, sizeof(rsim),
                    "%s,calls:%llu,parents:%llu,moved:%llu,max:%.1f,effects:%llu,zones:%llu/%llu,effect_views:%d/%llu/%llu",
                    rc_rsim ? "sim" : "view", (unsigned long long)rc_stub_calls[RC_RSIM_POSITION_CALL],
                    (unsigned long long)rc_rsim_parents, (unsigned long long)rc_rsim_moved,
                    (double)rc_rsim_max, (unsigned long long)rc_rsim_effects,
                    (unsigned long long)rc_rsim_zones, (unsigned long long)rc_rsim_zone_calls,
                    rc_effect_views, (unsigned long long)rc_ev_calls, (unsigned long long)rc_ev_moved);
        }
        if (rc_fill_views) {
            snprintf(views, sizeof(views), "points:%u,keeps:%llu,highway:%llu,foreign:%llu", rc_fill_points,
                     (unsigned long long)rc_fv_keeps, (unsigned long long)rc_fv_highways,
                     (unsigned long long)rc_fv_foreign);
        }
        char stores[200] = "off";
        if (rc_field_stores) {
            unsigned held = 0;
            for (unsigned i = 1; i < VIEW_MAX; i++) {
                held += rc_fs_owner[i] != NULL;
            }
            int at = snprintf(
                    stores, sizeof(stores),
                    "stores:%u/%llu,passes:%llu,skips:%llu,returns:%llu,unloads:%llu,failed:%llu,relisted:%llu",
                    held, (unsigned long long)rc_fs_made, (unsigned long long)rc_fs_passes,
                    (unsigned long long)rc_fs_skips, (unsigned long long)rc_fs_returns,
                    (unsigned long long)rc_fs_unloads, (unsigned long long)rc_fs_failed,
                    (unsigned long long)rc_fs_relisted);
            if (rc_fs_reader && at > 0 && (size_t)at < sizeof(stores)) {
                at += snprintf(stores + at, sizeof(stores) - (size_t)at, ",reader:%llu/%llu",
                               (unsigned long long)rc_fs_reader_passes,
                               (unsigned long long)rc_fs_reader_yields);
            }
            if (rc_fs_abandoned && at > 0 && (size_t)at < sizeof(stores)) {
                snprintf(stores + at, sizeof(stores) - (size_t)at, ",abandoned:%llu",
                         (unsigned long long)rc_fs_abandoned);
            }
        }
        /* gone: the world went (stand-ins off); stub reads X4 answered since */
        status_text(&row, "region_sim", rsim);
        status_text(&row, "field_views", views);
        status_text(&row, "field_stores", stores);
        status_key(&row, "gone");
        status_append_i64(&row, rc_gone_offs);
        status_append_text(&row, "/");
        status_append_i64(&row, rc_gone_asks);
    }
    if (rso_installed || rso_restored) { /* x4/scripts/region_spawn.h */
        char spawn[200];
        rso_status(spawn, sizeof(spawn));
        status_text(&row, "spawn_order", spawn);
    }
#ifndef X4MP_RUST_TRAFFIC_ROWS
    if (status_fits(&row) && tp_mode != TP_OFF) {
        tp_members_status(&row);
        tp_lanes_status(&row);
    }
#endif
    return status_end(&row);
}
#endif
