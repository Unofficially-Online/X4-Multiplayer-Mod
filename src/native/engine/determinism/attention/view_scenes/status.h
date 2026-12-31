/* View scenes, part: the scenes= status value. */

/* ---- Status ---- */

/* The scenes= value; slots: and anchors: show the first three entries only (B, C, D). */
static void vsc_status(char *out, size_t capacity) {
    uint64_t anchors[VSC_ENTRIES];
    unsigned made = 0; /* scenes in the table, B with them */
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        void *zone = NULL;
        anchors[k] = 0;
        made += vsc_entries[k].scene != NULL;
        if (vsc_entries[k].scene && read_local((unsigned char *)vsc_entries[k].scene + 0x40, &zone, 8) &&
            zone) {
            read_local((unsigned char *)zone + 8, &anchors[k], 8);
        }
    }
    snprintf(
            out, capacity,
            "%d,slots:%u/%u/%u,anchors:%llx/%llx/%llx,steps:%llu,moves:%llu,rebases:%llu,assigns:%llu,releases:%llu,early:%llu,blocked:%llu/%u,follows:%llu,pre:%llu/%llu,a:%u/%llu/%llu/%llu/%llu/%llu,anchor:%s/%llu/%llu,pin:%llu/%llu/%llu,fpc:%lld/%lld/%lld,lazyb:%llu/%llu,scoped:%llu/%llu,table_camera:%llu/%llu,arrival:%llu/%llu,akeep:%d/%llu,made:%u/%llu/%llu/%llu",
            (int)vsc_active, vsc_entries[0].sector ? vsc_entries[0].view + 1u : 0u,
            vsc_entries[1].sector ? vsc_entries[1].view + 1u : 0u,
            vsc_entries[2].sector ? vsc_entries[2].view + 1u : 0u, (unsigned long long)anchors[0],
            (unsigned long long)anchors[1], (unsigned long long)anchors[2], (unsigned long long)vsc_steps,
            (unsigned long long)vsc_moves, (unsigned long long)vsc_rebases, (unsigned long long)vsc_assigns,
            (unsigned long long)vsc_releases, (unsigned long long)vsc_early,
            (unsigned long long)vsc_blocked_ticks, vsc_blocked_now, (unsigned long long)vsc_follows,
            (unsigned long long)vsc_pre, (unsigned long long)view_refresh_holds,
            vsc_a.sector ? vsc_a.view + 1u : 0u, (unsigned long long)vsc_pins, (unsigned long long)vsc_unpins,
            (unsigned long long)vsc_lazy, (unsigned long long)vsc_keeps, (unsigned long long)vsc_anchor_skips,
            vsc_anchor_latch ? "latch" : "native", (unsigned long long)vsc_anchor_camera,
            (unsigned long long)vsc_anchor_home, (unsigned long long)vsc_pins_latch,
            (unsigned long long)vsc_pins_ask, (unsigned long long)vsc_anchor_ask, (long long)vsc_fpc_moved,
            (long long)vsc_fpc_inner, (long long)vsc_fpc_none, (unsigned long long)vsc_lazy_b,
            (unsigned long long)vsc_lazy_none, (unsigned long long)vsc_scoped_home,
            (unsigned long long)vsc_scoped_other, (unsigned long long)vsc_table_camera,
            (unsigned long long)vsc_table_camera_tick, (unsigned long long)vsc_arrivals,
            (unsigned long long)vsc_arrival_made, vsc_a_keep_on, (unsigned long long)vsc_a_keeps, made,
            (unsigned long long)vsc_grown, (unsigned long long)vsc_returns, (unsigned long long)vsc_synced);
}
