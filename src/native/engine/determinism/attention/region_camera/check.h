/* Region camera, part: which bytes are ours, the check, every stand-in off, restore. */
#ifndef X4MP_RUST_REGION_CAMERA

/* rc_owned's terms that are state, not code: our page's pointers and whose camera each manager holds. */
static int rc_state_owned(void) {
    if (!rc_patched) {
        return 1;
    }
    void *camera = *rc_manager_camera(), *camera2 = *rc_manager2_camera();
    for (unsigned k = 2; k < VIEW_MAX; k++) {
        void *ck = *rc_k_manager_camera(k);
        if (ck && ck != rc_page + rc_k_cameras[k] && ck != rc_page + rc_k_cameras[k] + RC_CAMERA_SIZE) {
            return 0;
        }
    }
    return rc_page_slots_ok() &&
           (!camera || camera == rc_page + RC_CAMERAS || camera == rc_page + RC_CAMERAS + RC_CAMERA_SIZE) &&
           (!camera2 || camera2 == rc_page + RC_CAMERAS2 ||
            camera2 == rc_page + RC_CAMERAS2 + RC_CAMERA_SIZE);
}
static int rc_owned(void) {
    if (!rc_patched) {
        return 1;
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_site_done[i] && rc_site_state(i) != rc_site_ours(i)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        if (rc_call_done[i] && rc_call_state(i) != 1) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jump_done[i] && rc_jump_state(i) != 1) {
            return 0;
        }
    }
    if (!rc_page_slots_ok() || !rc_stubs_owned() || !vsc_owned() || !rso_owned()) {
        return 0;
    }
    void *camera = *rc_manager_camera(), *camera2 = *rc_manager2_camera();
    for (unsigned k = 2; k < VIEW_MAX; k++) {
        void *ck = *rc_k_manager_camera(k);
        if (ck && ck != rc_page + rc_k_cameras[k] && ck != rc_page + rc_k_cameras[k] + RC_CAMERA_SIZE) {
            return 0;
        }
    }
    return (!camera || camera == rc_page + RC_CAMERAS || camera == rc_page + RC_CAMERAS + RC_CAMERA_SIZE) &&
           (!camera2 || camera2 == rc_page + RC_CAMERAS2 ||
            camera2 == rc_page + RC_CAMERAS2 + RC_CAMERA_SIZE);
}
/* A group's own calls and jumps still in the state written. */
static int rc_group_owned(unsigned g) {
    for (unsigned i = 0; i < RC_CALLS; i++) {
        if (rc_calls[i].group == g && rc_call_done[i] && rc_call_state(i) != 1) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jumps[i].group == g && rc_jump_done[i] && rc_jump_state(i) != 1) {
            return 0;
        }
    }
    return 1;
}
static unsigned rc_group_stop(unsigned g) {
    return g == RC_MINING         ? RC_MINING_STOP
           : g == RC_XS           ? RC_XS_STOP
           : g == RC_PROBE        ? RC_PROBE_STOP
           : g == RC_HIGHWAY_ROWS ? RC_HIGHWAY_ROWS_STOP
                                  : RC_STOP_REASON;
}
/* The stop reason for the gate after a failed check or join: a group's own (166..169) or 165. */
static unsigned rc_stop_reason(void) {
    return rc_stop;
}
/* Main-thread tick check; a failure stops the gate with the failing group's reason (mining 166, xs_detail
 * 167, camera_probe 168, highway_rows 169), else 165. */
static int rc_check(void) {
    if (InterlockedCompareExchange64(&rc_failures, 0, 0)) {
        return 0;
    }
    static const unsigned own[4] = {RC_MINING, RC_XS, RC_PROBE, RC_HIGHWAY_ROWS};
    for (unsigned k = 0; k < 4; k++) {
        if (rc_armed_groups & (1u << own[k])) {
            const char *why = !rc_group_owned(own[k])     ? "site_changed"
                              : !rc_pins_ok(1u << own[k]) ? "block_changed"
                                                          : NULL;
            if (why) {
                rc_stop = rc_group_stop(own[k]);
                return rc_fail(why);
            }
        }
    }
    const char *why = !rc_owned() ? "site_changed" : !rc_pins_ok(rc_armed_groups) ? "block_changed" : NULL;
    if (why) {
        rc_stop = RC_STOP_REASON;
    }
    return why ? rc_fail(why) : 1;
}
/* Every stand-in off: no stand-in camera, the shadow universes with X4's own player and camera (the stop, and
 * a world teardown's first sight in rc_world_gone). Once the world goes, no camera: X4 deletes its own before the
 * galaxy and clears its own pointer, never this copy, which every ship taken from its parent asks (0x6ce5cc). */
static void rc_withdraw(void *player, void *camera);
static void rc_standins_off(void) {
    InterlockedExchange(&rc_pose_side,
                        -1); /* every pose ask to X4 (the copy's view points went with the world) */
    if (!rc_page) {
        return;
    }
    unsigned char *universe = *(unsigned char *volatile *)(X4P(RC_UNIVERSE));
    void *player = NULL, *camera = NULL;
    if (universe) {
        read_local(universe + 0x230, &player, 8);
        if (!InterlockedCompareExchange(&rc_gone, 0, 0)) {
            read_local(universe + 0x3d0, &camera, 8);
        }
    }
    rc_withdraw(player, camera);
}
/* No manager holds a camera, every shadow holds these two. */
static void rc_withdraw(void *player, void *camera) {
    InterlockedExchangePointer(rc_manager_camera(), NULL);
    InterlockedExchangePointer(rc_manager2_camera(), NULL);
    InterlockedExchangePointer(rc_shadow_player(), player);
    InterlockedExchangePointer(rc_shadow_camera(), camera);
    InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x230), player);
    InterlockedExchangePointer((void *volatile *)(rc_page + RC_SHADOW2 + 0x3d0), camera);
    InterlockedExchange(&rc_more, 0);
    for (unsigned k = 2; k < VIEW_MAX; k++) {
        InterlockedExchangePointer(rc_k_manager_camera(k), NULL);
        InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x230), player);
        InterlockedExchangePointer((void *volatile *)(rc_page + rc_k_shadow[k] + 0x3d0), camera);
    }
}
/* Both passes rest, now or soon: the mass traffic's stop has just given them back to X4, so one may be running;
 * X4 itself waits for both there when it takes a world down. */
static int rc_passes_end(void) {
    if (rc_passes_idle()) {
        return 1;
    }
    const ULONGLONG start = GetTickCount64();
    int ended = 0;
    while (!ended && GetTickCount64() - start < 500u) {
        Sleep(1);
        ended = rc_passes_idle();
    }
    char line[96];
    const int n =
            snprintf(line, sizeof(line), "[X4LAN] NATIVE_GATE CAMERA_STOP out=%d waited_us=%llu\r\n", ended,
                     (unsigned long long)(GetTickCount64() - start) * 1000u);
    if (n > 0 && (size_t)n < sizeof(line)) {
        crash_note_write(line, n); /* X4's pass ran at the stop; out=0: our code stays in X4's */
    }
    return ended;
}
static void rc_restore(void) {
    if (!rc_installed) {
        return;
    }
    rc_pose_reset(); /* every ask to X4 again */
    rc_effect_give_back(); /* a session that ends before the install */
    InterlockedExchange(&vsc_active, 0); /* no more steps of C and D, whatever the patches do next */
    InterlockedExchange(&rc_shape_count, -1);
    rc_standins_off();
    if (rc_patched) {
        if (!rc_passes_end()) {
            rc_withdraw(NULL, NULL); /* nobody renews the copies behind the stop */
            rc_stage = "restore_busy";
            return;
        }
        if (rc_field_stores) {
            rc_fs_stop();
        }
        if (!rc_remove_patches()) {
            rc_withdraw(NULL, NULL);
            return;
        }
        rc_patched = 0;
    }
    rc_restored = 1;
    rc_installed = 0;
    rc_armed_groups = 0;
    vsc_armed = 0;
    view_before_refresh = NULL;
    view_refresh_hold = NULL;
}
#endif
