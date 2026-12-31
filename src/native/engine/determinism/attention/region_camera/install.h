/* Region camera, part: writing and removing the patches, the stubs and their unwind entries. */

#ifndef X4MP_RUST_REGION_CAMERA
static int rc_install_group(unsigned g) {
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].group == g) {
            if (rc_site_ours(i) == 2) {
                unsigned char original[7], code[7];
                rc_site_original(i, original);
                if (!rc_site_thunk_form(i, code) || !view_cas_bytes(rc_sites[i].rva, original, code, 7)) {
                    return 0;
                }
            } else if (!rc_cas4(rc_sites[i].rva + 3, rc_disp_to(rc_sites[i].rva, X4P(rc_site_target(i))),
                                rc_disp_to(rc_sites[i].rva, rc_slot(i)))) {
                return 0;
            }
            rc_site_done[i] = 1;
        }
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        if (rc_calls[i].group == g) {
            if (!rc_cas4(rc_calls[i].rva + 1, rc_rel_to(rc_calls[i].rva, X4P(rc_calls[i].target)),
                         rc_rel_to(rc_calls[i].rva, rc_stub(i)))) {
                return 0;
            }
            rc_call_done[i] = 1;
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jumps[i].group == g) {
            unsigned char code[7];
            if (!rc_jump_form(i, code) || !view_cas_bytes(rc_jumps[i].rva, RC_JUMP_ORIGINAL(i), code, 7)) {
                return 0;
            }
            rc_jump_done[i] = 1;
        }
    }
    if (g == RC_VIEW_SCENES && !vsc_install()) {
        return 0;
    }
    if (g == RC_MINING && !rso_install()) { /* x4/scripts/region_spawn.h */
        return 0;
    }
    if (g == RC_EFFECTS) {
        rc_effect_give_back(); /* the site reads the stand-in from here on */
    }
    rc_installed_groups |= 1u << g;
    rc_patched = 1;
    return 1;
}
/* Restore every site and call still ours; 1 when none is left patched. */
static int rc_remove_patches(void) {
    int all = 1;
    if (!rc_lt_finish()) {
        all = 0;
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_site_done[i]) {
            int state = rc_site_state(i);
            unsigned char original[7], code[7];
            if (state == 1 && rc_cas4(rc_sites[i].rva + 3, rc_disp_to(rc_sites[i].rva, rc_slot(i)),
                                      rc_disp_to(rc_sites[i].rva, X4P(rc_site_target(i))))) {
                rc_site_done[i] = 0;
            } else if (state == 2 && (rc_site_original(i, original), rc_site_thunk_form(i, code)) &&
                       view_cas_bytes(rc_sites[i].rva, code, original, 7)) {
                rc_site_done[i] = 0;
            } else if (state == 0) {
                rc_site_done[i] = 0;
            } else {
                all = 0;
            }
        }
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        if (rc_call_done[i]) {
            int state = rc_call_state(i);
            if (state == 1 && rc_cas4(rc_calls[i].rva + 1, rc_rel_to(rc_calls[i].rva, rc_stub(i)),
                                      rc_rel_to(rc_calls[i].rva, X4P(rc_calls[i].target)))) {
                rc_call_done[i] = 0;
            } else if (state == 0) {
                rc_call_done[i] = 0;
            } else {
                all = 0;
            }
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jump_done[i]) {
            int state = rc_jump_state(i);
            unsigned char code[7];
            if (state == 1 && rc_jump_form(i, code) &&
                view_cas_bytes(rc_jumps[i].rva, code, RC_JUMP_ORIGINAL(i), 7)) {
                rc_jump_done[i] = 0;
            } else if (state == 0) {
                rc_jump_done[i] = 0;
            } else {
                all = 0;
            }
        }
    }
    if (!vsc_remove()) {
        all = 0;
    }
    if (!rso_remove()) {
        all = 0;
    }
    if (all) {
        rc_installed_groups = 0;
    }
    return all;
}
/* Allocate the data page RW and the stub page RX within reach of every site. */
static unsigned char *rc_alloc_near(unsigned size, DWORD protect) {
    uintptr_t at = (uintptr_t)(X4P(rc_sites[0].rva)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p = VirtualAlloc((void *)candidate, size, MEM_RESERVE | MEM_COMMIT, protect);
            if (!p) {
                continue;
            }
            int fits = 1;
            for (unsigned i = 0; fits && i < RC_SITES; i++) {
                fits = rc_reach((intptr_t)p - (intptr_t)(X4P(rc_sites[i].rva) + 7)) &&
                       rc_reach((intptr_t)(p + size) - (intptr_t)(X4P(rc_sites[i].rva) + 7));
            }
            for (unsigned i = 0; fits && i < RC_CALLS; i++) {
                fits = rc_reach((intptr_t)p - (intptr_t)(X4P(rc_calls[i].rva) + 5)) &&
                       rc_reach((intptr_t)(p + size) - (intptr_t)(X4P(rc_calls[i].rva) + 5));
            }
            for (unsigned i = 0; fits && i < RC_JUMPS; i++) {
                fits = rc_reach((intptr_t)p - (intptr_t)(X4P(rc_jumps[i].rva) + 5)) &&
                       rc_reach((intptr_t)(p + size) - (intptr_t)(X4P(rc_jumps[i].rva) + 5));
            }
            if (fits) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The replacement behind stub i (call i of rc_calls). */
static void *rc_stub_target(unsigned i) {
    void *const targets[RC_CALLS] = {(void *)rc_camera_zone,
                                     (void *)rc_camera_sector,
                                     (void *)rc_active_camera,
                                     (void *)rc_effect_creator,
                                     (void *)rc_controllable_a,
                                     (void *)rc_controllable_b,
                                     (void *)rc_scene_sector6,
                                     (void *)rc_scene_zone7,
                                     (void *)rc_active8_entry,
                                     (void *)rc_scene_sector9,
                                     (void *)rc_scene_sector10,
                                     (void *)rc_context_events,
                                     (void *)rc_zone_test,
                                     (void *)rc_lane_camera,
                                     (void *)rc_activate_pass,
                                     (void *)rc_activate_update_a,
                                     (void *)rc_activate_update_b,
                                     (void *)rc_collect,
                                     (void *)rc_shape_update,
                                     (void *)rc_shape_interval,
                                     (void *)rc_xs_external,
                                     (void *)rc_xs_distance,
                                     (void *)rc_probe_crystal,
                                     (void *)rc_probe_walk1,
                                     (void *)rc_probe_walk2,
                                     (void *)rc_probe_walk3,
                                     (void *)rc_probe_walk4,
                                     (void *)rc_probe_walk5,
                                     (void *)rc_probe_walk6,
                                     (void *)rc_probe_walk7,
                                     (void *)rc_probe_walk8,
                                     (void *)rc_probe_walk9,
                                     (void *)rc_probe_booster_a,
                                     (void *)rc_probe_booster_b,
                                     (void *)rc_probe_zone921,
                                     (void *)rc_xs_target,
                                     (void *)rc_hw_offset,
                                     (void *)rc_hw_set_move,
                                     (void *)rc_hw_set_frame,
                                     (void *)rc_sound_float,
                                     (void *)rc_sound_choice,
                                     (void *)vsc_step,
                                     (void *)rc_fill_area,
                                     (void *)rc_fill_render_refresh,
                                     (void *)tq_sim,
                                     (void *)tq_check,
                                     (void *)tq_late,
                                     (void *)tp_relative_a,
                                     (void *)tp_relative_b,
                                     (void *)tp_relative_c,
                                     (void *)tp_place_a,
                                     (void *)tp_place_b,
                                     (void *)tp_filter_call,
                                     (void *)tp_draw,
                                     (void *)vsc_anchor_call,
                                     (void *)tq_arrive,
                                     (void *)rc_effect_camera,
                                     (void *)rc_rsim_sector,
                                     (void *)rc_rsim_cluster,
                                     (void *)rc_rsim_position,
                                     (void *)rc_fv_offset,
                                     (void *)rc_fv_gtr,
                                     (void *)rc_fs_pass,
                                     (void *)rc_fs_removed,
                                     (void *)rc_fs_generate,
                                     (void *)rc_fs_exclude,
                                     (void *)rc_fs_return,
                                     (void *)rc_ev_entry,
                                     (void *)fsc_density,
                                     (void *)tk_distance,
                                     (void *)tp_render,
                                     (void *)rc_fill_yield_float,
                                     (void *)rc_area_activate,
                                     (void *)rc_area_rec_prob,
                                     (void *)rc_area_obj_prob,
                                     (void *)rc_traffic_rel0,
                                     (void *)rc_traffic_rel1,
                                     (void *)rc_traffic_rel2,
                                     (void *)rc_traffic_rel3,
                                     (void *)rc_traffic_rel4,
                                     (void *)rc_traffic_rel5,
                                     (void *)rc_traffic_rel6,
                                     (void *)rc_traffic_rel7,
                                     (void *)rc_traffic_rel8,
                                     (void *)rc_traffic_rel9,
                                     (void *)rc_traffic_rel10,
                                     (void *)rc_traffic_rel11,
                                     (void *)rc_traffic_rel12,
                                     (void *)rc_traffic_rel13,
                                     (void *)rc_traffic_rel14,
                                     (void *)rc_traffic_rel15,
                                     (void *)rc_mt_wp_filter0,
                                     (void *)rc_mt_wp_filter1,
                                     (void *)rc_mt_wp_filter2,
                                     (void *)rc_mt_wp_filter3,
                                     (void *)rc_mt_wp_filter4,
                                     (void *)rc_mt_wp_emplace0,
                                     (void *)rc_mt_wp_emplace1,
                                     (void *)rc_mt_wp_emplace2,
                                     (void *)rc_xs_player_place,
                                     (void *)rc_xs_player_ship,
                                     (void *)tp_near_view,
                                     (void *)tp_near_task,
                                     (void *)rc_repair_box,
                                     (void *)rc_trade_place0,
                                     (void *)rc_trade_place1,
                                     (void *)rc_trade_place2,
                                     (void *)rc_place0,
                                     (void *)rc_place1,
                                     (void *)rc_place2,
                                     (void *)rc_place3,
                                     (void *)rc_place4,
                                     (void *)rc_place5,
                                     (void *)rc_place6,
                                     (void *)rc_place7,
                                     (void *)rc_place8,
                                     (void *)rc_place9,
                                     (void *)rc_place10,
                                     (void *)rc_place11,
                                     (void *)rc_place12,
                                     (void *)rc_place13,
                                     (void *)rc_place14,
                                     (void *)rc_place15,
                                     (void *)rc_place16,
                                     (void *)rc_place17,
                                     (void *)rc_place18,
                                     (void *)rc_place19,
                                     (void *)rc_place20,
                                     (void *)rc_place21,
                                     (void *)rc_place22,
                                     (void *)rc_place23,
                                     (void *)rc_place24,
                                     (void *)rc_place25,
                                     (void *)rc_place26,
                                     (void *)rc_place27,
                                     (void *)rc_place28,
                                     (void *)rc_place29,
                                     (void *)rc_place30,
                                     (void *)rc_place31,
                                     (void *)rc_place32};
    return i < RC_CALLS ? targets[i] : NULL;
}
/* Bytes before the stub's jump: the call's move, if any. */
static unsigned rc_stub_move(unsigned i) {
    return i < RC_CALLS && rc_calls[i].move[0] ? rc_calls[i].move[3] ? 6u : 3u : 0u;
}
/* A refused policy thunk restores the previous protection without flushing. */
static int rc_write_stubs(void) {
    DWORD old;
    if (!VirtualProtect(rc_stubs, RC_STUB_SIZE, PAGE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        unsigned at = rc_stub_move(i);
        void *target = rc_stub_target(i);
        memcpy(rc_stub(i), rc_calls[i].move, at);
        memcpy(rc_stub(i) + at, jump, 6);
        memcpy(rc_stub(i) + at + 6, &target, 8);
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object) {
            unsigned char *code = rc_thunk(i);
            memset(code, 0xcc, RC_THUNK_SIZE);
            if (!rc_thunk_bytes(i, code)) {
                VirtualProtect(rc_stubs, RC_STUB_SIZE, old, &old);
                return 0;
            }
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        memset(rc_jump_stub(i), 0xcc, 0x80);
        rc_jump_stub_bytes(i, rc_jump_stub(i), X4P(rc_jumps[i].resume));
    }
    DWORD ignored;
    int ok = VirtualProtect(rc_stubs, RC_STUB_SIZE, PAGE_EXECUTE_READ, &ignored) != 0;
    FlushInstructionCache(GetCurrentProcess(), rc_stubs, RC_STUB_SIZE);
    return ok;
}
/* The unwind entries of the stubs that call (x4/unwind.h): the policy thunks (called by the site: rax..r11
 * and the flags pushed, 0x88 below), the jump thunks (in their function's frame: sub rsp,0x20 or 0x30 first;
 * the traffic rows' early one moves nothing; the traffic pass hook and the view scenes' FPC frame stubs only
 * jump). */
static int rc_unwind(void) {
    static const unwind_op_t policy_ops[9] = {
            UNWIND_PUSH(1, UW_RAX),  UNWIND_PUSH(2, UW_RCX), UNWIND_PUSH(3, UW_RDX),
            UNWIND_PUSH(5, UW_R8),   UNWIND_PUSH(7, UW_R9),  UNWIND_PUSH(9, UW_R10),
            UNWIND_PUSH(11, UW_R11), UNWIND_ALLOC(12, 8),    UNWIND_ALLOC(19, 0x88)};
    static const unwind_op_t low20[1] = {UNWIND_ALLOC(4, 0x20)}, low30[1] = {UNWIND_ALLOC(4, 0x30)},
                             low40[1] = {UNWIND_ALLOC(4, 0x40)};
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object &&
            !unwind_stub_add("region_camera thunk", rc_thunk(i), RC_THUNK_SIZE, 0, policy_ops, 9)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        const unsigned rva = rc_jumps[i].rva;
        if (rva == TP_HOOK_SITE || rva == TP_START_SITE || rva == TP_END_SITE ||
            rc_jumps[i].group == RC_VIEW_SCENES) {
            continue; /* only jumps: no call returns into them */
        }
        const int highway = rva == 0xeb0a2cu || rva == 0xeb0f19u || rva == 0xeb1092u;
        if (!unwind_stub_add(rva == TQ_EARLY_SITE ? "traffic_rows early" : "region_camera jump",
                             rc_jump_stub(i), 0x80, rva,
                             rva == TQ_EARLY_SITE                      ? NULL
                             : highway || rva == RCF_ZONE_REMOVED_SITE ? low30
                             : rva == RCF_ZONE_SECTOR_SITE             ? low40
                                                                       : low20,
                             rva == TQ_EARLY_SITE ? 0u : 1u)) {
            return 0;
        }
    }
    return 1;
}
static int rc_stubs_owned(void) {
    for (unsigned i = 0; i < RC_CALLS; i++) {
        unsigned at = rc_stub_move(i);
        void *t = NULL;
        if (memcmp(rc_stub(i), rc_calls[i].move, at) || !read_local(rc_stub(i) + at + 6, &t, 8) ||
            t != rc_stub_target(i) || rc_stub(i)[at] != 0xff || rc_stub(i)[at + 1] != 0x25) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object) {
            unsigned char expected[RC_THUNK_SIZE];
            unsigned n = rc_thunk_bytes(i, expected);
            if (!n || memcmp(rc_thunk(i), expected, n)) {
                return 0;
            }
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        unsigned char expected[0x80];
        unsigned n = rc_jump_stub_bytes(i, expected, X4P(rc_jumps[i].resume));
        if (memcmp(rc_jump_stub(i), expected, n)) {
            return 0;
        }
    }
    return 1;
}
#endif
