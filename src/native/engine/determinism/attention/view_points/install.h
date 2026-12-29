/* View points, part: arming, the per-tick check, and the restore.
 * Arming checks every pin and every site, takes the page, then writes the sites. The gate checks them every
 * tick and stops with reason 97 when one changed. The stop puts X4's bytes back by compare-and-swap; a site
 * that someone else changed is left alone and the module stays installed. */

/* gate.view_points(mode): during the boot, before the first step, on the frame thread. */
static int view_arm(int mode) {
    if (view_installed) {
        return stats.active && mode == view_mode; /* Identical rerun after a loading-UI reload. */
    }
    if ((mode != VIEW_PLAYERS && mode != VIEW_OBSERVE) || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (GetModuleHandleW(L"x4lan_fixedtick_64.dll")) {
        view_points_arming.stage = "foreign_module";
        return 0;
    }
    if (!view_pins()) {
        view_points_arming.stage = "pins";
        return 0;
    }
    if (view_call_state() != 0 || view_active_call_state() != 0) {
        view_points_arming.stage = "site";
        return 0;
    }
    if (mode == VIEW_PLAYERS && view_points_sites.connect_on && view_connect_state() != 0) {
        view_points_arming.stage = "site";
        return 0;
    }
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        if (view_site_state(i) != 0) {
            view_points_arming.stage = "site";
            return 0;
        }
    }
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    if (!view_page) {
        view_page = view_page_near();
    }
    if (!view_page) {
        view_points_arming.stage = "page";
        return 0;
    }
    memset(view_page, 0, VIEW_PAGE_SHADOW + VIEW_SHADOW_SIZE);
    void *entry = (void *)view_attention;
    memcpy(view_page + VIEW_PAGE_CALL, &entry, 8);
    entry = (void *)view_active_answer;
    memcpy(view_page + VIEW_PAGE_ACTIVE, &entry, 8);
    *view_universe_slot() = x4_universe_get();
    view_tick = UINT64_MAX;
    view_points_counts.calls = 0;
    view_points_counts.evaluations = 0;
    view_points_counts.differ = 0;
    view_points_counts.first_differ = 0;
    view_points_counts.refreshes = 0;
    view_points_counts.latches = 0;
    view_points_counts.unreadable = 0;
    view_latched = view_count = view_points_latched.previous_count = view_points_latched.source = 0;
    view_points_latched.suits = 0;
    view_points_arming.restored = 0;
    view_points_arming.foreign = 0;
    view_depth = 0;
    memset(view_points, 0, sizeof(view_points));
    memset(view_points_latched.previous, 0, sizeof(view_points_latched.previous));
    memset(view_points_latched.previous_zone, 0, sizeof(view_points_latched.previous_zone));
    memset(view_points_latched.previous_zone_id, 0, sizeof(view_points_latched.previous_zone_id));
    view_points_refresh.sector_moves = 0;
    view_point_floors = 0;
    view_points_sites.connect_calls = view_points_sites.connect_raises = 0;
    view_points_refresh.owed = 0;
    view_refresh_holds = 0;
    memset(&view_kept_ends, 0, sizeof(view_kept_ends));
    memset(&view_neighbours, 0, sizeof(view_neighbours));
    view_mode = mode;
    InterlockedExchange(&view_active, 1);
    if (!view_install_patches()) {
        InterlockedExchange(&view_active, 0);
        view_remove_patches();
        view_points_arming.stage = "cas";
        return 0;
    }
    view_points_arming.patched = 1;
    view_installed = 1;
    view_points_arming.stage = "armed";
    return 1;
}

/* Every site holds our bytes and the page still points at our two answers. */
static int view_owned(void) {
    if (!view_points_arming.patched) {
        return 1;
    }
    if (view_call_state() != 1 || view_active_call_state() != 1) {
        return 0;
    }
    if (view_connect_call.installed && view_connect_state() != 1) {
        return 0;
    }
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        if (view_site_state(i) != 1) {
            return 0;
        }
    }
    void *entry = NULL, *active = NULL;
    memcpy(&entry, view_page + VIEW_PAGE_CALL, 8);
    memcpy(&active, view_page + VIEW_PAGE_ACTIVE, 8);
    return entry == (void *)view_attention && active == (void *)view_active_answer;
}
/* The gate's tick check, main thread. Any failure stops the gate with reason 97. */
static int view_check(void) {
    if (InterlockedCompareExchange64(&view_failures, 0, 0)) {
        return 0;
    }
    const char *why = GetModuleHandleW(L"x4lan_fixedtick_64.dll") ? "foreign_module"
                      : !view_owned()                             ? "site_changed"
                      : !view_pins()                              ? "block_changed"
                                                                  : NULL;
    if (why) {
        view_points_arming.stage = why;
        InterlockedIncrement64(&view_failures);
        return 0;
    }
    return 1;
}
/* At the stop. */
static void view_restore(void) {
    InterlockedExchange(&view_active, 0);
    vcam_stop();
    if (!view_installed) {
        return;
    }
    if (view_points_arming.patched) {
        if (!view_remove_patches()) {
            return;
        }
        view_points_arming.patched = 0;
    }
    view_points_arming.restored = 1;
    view_installed = 0;
}
