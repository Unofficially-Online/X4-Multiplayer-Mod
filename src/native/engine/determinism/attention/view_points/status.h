/* View points, part: the status row (gate.view_points_status, the probe's VIEW_POINTS row).
 * Tools parse it by its keys (census_cadence.py and others): keep the text as it is. The fields of this step
 * are 0 when no evaluation ran in it. */

static int view_status(char *out, size_t capacity) {
    int fresh = view_tick == stats.issued;
    char ids[VIEW_MAX * 18 + 2] = "-";
    int k = 0;
    char callers[640];
    view_callers_text(callers, sizeof(callers));
    for (unsigned i = 0; i < view_count && i < VIEW_MAX; i++) {
        k += snprintf(ids + k, sizeof(ids) - (size_t)k, "%s%llx", i ? "," : "",
                      (unsigned long long)view_ids[i]);
    }
    char levels[VIEW_LEVELS * 21 + 1];
    int m = 0;
    for (unsigned i = 1; i < VIEW_LEVELS; i++) {
        m += snprintf(levels + m, sizeof(levels) - (size_t)m, "%s%llu", i > 1 ? "/" : "",
                      (unsigned long long)(fresh ? view_points_counts.frame_levels[i] : 0));
    }
    int n = snprintf(
            out, capacity,
            "mode=%s armed=%ld installed=%d frame=%llu source=%s viewpoints=%u ids=%s calls=%llu evaluations=%llu "
            "levels=%s differ=%llu total_calls=%llu total_evaluations=%llu total_differ=%llu first_differ=%llu refreshes=%llu latches=%llu "
            "unreadable=%llu foreign=%lld restored=%d stage=%s failures=%lld triggers=%s:%llu/%llu/%llu/%llu/%llu blocked=%llu "
            "source_mode=%s ship_misses=%llu cutscene=%llu/%llu/%llu/%llu callers=%s callers_other=%llu ui=%s:%llu/%llu/%llu/%llu/%llu/%llu ui_blocked=%llu ui_local=%llu mask=%x masked=%llu sector_moves=%llu phantoms=%u/%u moves=%llu gone=%llu point_floor=%llu connect=%d/%lld/%lld suits=%u present=%d nobody=%x/%llu",
            view_mode == VIEW_PLAYERS   ? "players"
            : view_mode == VIEW_OBSERVE ? "observe"
                                        : "off",
            view_active, view_installed, (unsigned long long)(view_tick == UINT64_MAX ? 0 : view_tick),
            view_points_latched.source == 1   ? "slots"
            : view_points_latched.source == 2 ? "player"
            : view_points_latched.source == 3 ? "ship"
                                              : "none",
            view_count, view_count ? ids : "-",
            (unsigned long long)(fresh ? view_points_counts.frame_calls : 0),
            (unsigned long long)(fresh ? view_points_counts.frame_evaluations : 0), levels,
            (unsigned long long)(fresh ? view_points_counts.frame_differ : 0),
            (unsigned long long)view_points_counts.calls, (unsigned long long)view_points_counts.evaluations,
            (unsigned long long)view_points_counts.differ,
            (unsigned long long)view_points_counts.first_differ,
            (unsigned long long)view_points_counts.refreshes, (unsigned long long)view_points_counts.latches,
            (unsigned long long)view_points_counts.unreadable, (long long)view_points_arming.foreign,
            view_points_arming.restored, view_points_arming.stage, (long long)view_failures,
            view_trigger_mode == VIEW_TRIGGER_BLOCK     ? "block"
            : view_trigger_mode == VIEW_TRIGGER_OBSERVE ? "observe"
                                                        : "off",
            (unsigned long long)view_points_filter_counts.trigger_counts[0],
            (unsigned long long)view_points_filter_counts.trigger_counts[1],
            (unsigned long long)view_points_filter_counts.trigger_counts[2],
            (unsigned long long)view_points_filter_counts.trigger_counts[3],
            (unsigned long long)view_points_filter_counts.trigger_counts[4],
            (unsigned long long)view_trigger_blocked,
            view_points_source.mode == VIEW_SOURCE_SHIP ? "ship" : "player",
            (unsigned long long)view_points_source.ship_misses,
            (unsigned long long)view_points_filter_counts.trigger_counts[5],
            (unsigned long long)view_points_filter_counts.trigger_counts[6],
            (unsigned long long)view_points_filter_counts.trigger_counts[7],
            (unsigned long long)view_points_filter_counts.trigger_counts[8], view_rows_armed ? callers : "-",
            (unsigned long long)view_points_rows.caller_other,
            view_ui_mode == VIEW_UI_BLOCK     ? "block"
            : view_ui_mode == VIEW_UI_OBSERVE ? "observe"
                                              : "off",
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_PRESENT],
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_VIEW],
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_DISPATCH],
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_RENDER],
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_SLOT6],
            (unsigned long long)view_points_filter_counts.ui_counts[VIEW_UI_CAMERA],
            (unsigned long long)view_points_filter_counts.ui_blocked,
            (unsigned long long)view_points_filter_counts.ui_local, view_points_source.slot_mask,
            (unsigned long long)view_points_source.masked,
            (unsigned long long)view_points_refresh.sector_moves, view_points_phantom_set.count,
            view_points_phantoms.players, (unsigned long long)view_points_phantoms.moves,
            (unsigned long long)view_points_phantoms.gone, (unsigned long long)view_point_floors,
            view_connect_call.installed, (long long)view_points_sites.connect_raises,
            (long long)view_points_sites.connect_calls, view_points_latched.suits, pilot_view_present,
            view_points_source.nobody_mask, (unsigned long long)view_points_source.nobody);
    if (n > 0 && (size_t)n < capacity) {
        unsigned inside = 0;
        uint64_t zone_id = 0;
        int level = -1;
        const x4_component parent = stats.slot >= 1 ? view_slot_parent(stats.slot) : x4_component_none();
        const x4_component zone = view_zone_of(parent);
        if (!x4_is_null(zone)) {
            const x4_u64 id = x4_component_runtime_id(zone);
            const x4_i32 attention = x4_component_attention(zone);
            zone_id = id.ok ? id.value : 0;
            level = attention.ok ? attention.value : -1;
            for (unsigned i = 0; i < view_count && i < VIEW_MAX; ++i) {
                const x4_u64 live = x4_component_runtime_id(view_points[i]);
                if (live.ok && live.value == view_ids[i] && x4_same(view_zone_of(view_points[i]), zone)) {
                    ++inside;
                }
            }
        }
        const int more =
                snprintf(out + n, capacity - (size_t)n, " follow=%u/%llu here=%u:%llx:%d:%u",
                         view_points_latched.followed, (unsigned long long)view_points_latched.follow_latches,
                         (unsigned)stats.slot, (unsigned long long)zone_id, level, inside);
        if (more > 0 && (size_t)(n + more) < capacity) {
            n += more;
        } else {
            out[n] = 0;
        }
        /* The Rust writer's last field; its counter lives in Rust only (perf_engine's split attention). */
        const int split = snprintf(out + n, capacity - (size_t)n, " satt_would_split=%llu satt_deep=%llu/%llu",
                                   0ull, 0ull, 0ull);
        if (split > 0 && (size_t)(n + split) < capacity) {
            n += split;
        } else {
            out[n] = 0;
        }
        n = view_owed_text(out, capacity, view_kept_text(out, capacity, n));
        n = view_neighbours_text(out, capacity, n);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
