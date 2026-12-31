/* UI replay, part: the refusal rows and the status row. */

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay/ui_replay */
/* ---- Status ---- */

/* The refusals since the last call: "tick:what:why[:detail],..." for the probe's log. */
static int uirep_refusals_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    while (uirep_refusal_tail != uirep_refusal_head) {
        const uirep_refusal *r = &uirep_refusals[uirep_refusal_tail % UIREP_REFUSALS];
        int more = snprintf(out + n, capacity - (size_t)n, "%s%llu:%s:%s%s%s", n ? "," : "",
                            (unsigned long long)r->tick, r->what, r->why, r->detail[0] ? ":" : "", r->detail);
        if (more < 0 || (size_t)more >= capacity - (size_t)n) {
            break;
        }
        n += more;
        ++uirep_refusal_tail;
    }
    return n;
}
/* The stage and the replay's counts: captured, applied, refused, scopes, cinematics. */
static void uirep_status_counts(status_row *row) {
    status_text(row, "ui_replay", uirep_stage_name);
    status_text(row, "why", uirep_why);
    status_hex(row, "families", uirep_families);
    status_int(row, "installed", uirep_installed);
    status_int(row, "restored", uirep_restored);
    status_i64(row, "captured", uirep_captured);
    status_i64(row, "refused", uirep_refused);
    status_i64(row, "guard", uirep_guard_refused);
    status_i64(row, "taken", uirep_taken);
    status_i64(row, "waits", uirep_waits);
    status_uint(row, "queued", uirep_queue_count);
    status_i64(row, "staged", uirep_staged_count);
    status_i64(row, "native", uirep_applied_native);
    status_i64(row, "calls", uirep_calls_applied);
    status_i64(row, "lua", uirep_applied_lua);
    status_i64(row, "lua_errors", uirep_lua_errors);
    status_i64(row, "stale", uirep_stale);
    status_i64(row, "line_full", uirep_line_full); /* sections that had to wait and found no room (wait.h) */
    status_i64(row, "ended", uirep_ended_refs); /* of them: X4 had ended the object, this PC still had it */
    if (uirep_elsewhere) { /* the IDs of two PCs have parted, or sector loading is on; each PC's own number */
        status_i64(row, "elsewhere", uirep_elsewhere);
    }
    if (uirep_strangers) { /* the IDs of two PCs have parted and the object has ended since */
        status_i64(row, "strangers", uirep_strangers);
    }
    status_i64(row, "passed", uirep_passed);
    status_i64(row, "target_passed", uirep_target_passed);
    status_key(row, "scope");
    status_append_i64(row, uirep_scope_start);
    status_append_text(row, "/");
    status_append_i64(row, uirep_scope_stop);
    status_append_text(row, "/");
    status_append_i64(row, uirep_scope_refused);
    status_i64(row, "nested", uirep_scope_nested);
    status_i64(row, "unavailable", uirep_unavailable);
    status_i64(row, "travel_left", uirep_travel_left);
    status_key(row, "cine");
    status_append_i64(row, uirep_cine_calls[0]);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_calls[1]);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_calls[2]);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_calls[3]);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_calls[4]);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_repeats);
    status_key(row, "cine_view"); /* hooks.h: signals not raised, and those of them inside a replay */
    status_append_i64(row, uirep_cine_view_dropped);
    status_append_text(row, "/");
    status_append_i64(row, uirep_cine_view_replayed);
    status_key(row, "other_ship");
    status_append_i64(row, uirep_other_ship_refused);
    status_append_text(row, "/");
    status_append_i64(row, uirep_other_ship_skipped);
}
static int uirep_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    uirep_status_counts(&row);
    if (status_fits(&row) && (uirep_families & UIREP_FAMILY_QUEUE)) {
        status_key(&row, "queue");
        status_append_i64(&row, uirep_q_captured);
        status_append_text(&row, "/");
        status_append_i64(&row, uirep_q_calls);
        status_append_text(&row, "/");
        status_append_i64(&row, uirep_q_skipped);
        status_i64(&row, "creates", uirep_q_creates);
        status_i64(&row, "mapped", uirep_q_mapped);
        status_i64(&row, "moved", uirep_q_moved);
        status_i64(&row, "over", uirep_q_over);
    }
    if (status_fits(&row) && (uirep_families & UIREP_FAMILY_TARGET)) {
        /* the soft target outside the local phases: the UI's own, MD's, the last UI route (image RVAs) */
        char route[UIREP_ROUTE_SHOWN * 9 + 2] = "-";
        int k = 0;
        for (unsigned i = 0; i < uirep_route_last_count && i < UIREP_ROUTE_SHOWN; i++) {
            k += snprintf(route + k, sizeof(route) - (size_t)k, "%s%x", i ? "," : "", uirep_route_last[i]);
        }
        status_key(&row, "target_ui");
        status_append_i64(&row, uirep_target_ui);
        status_append_text(&row, "/");
        status_append_i64(&row, uirep_target_ui_refused);
        status_i64(&row, "target_md", uirep_target_md);
        status_text(&row, "target_route", route);
        status_i64(&row, "route_faults", uirep_route_faults);
    }
    if (status_fits(&row)) {
        status_key(&row, "ap_place");
        status_append_i64(&row, uirep_ap_placed);
        status_append_text(&row, "/");
        status_append_i64(&row, uirep_ap_rotated);
        status_append_text(&row, "/");
        status_append_i64(&row, uirep_ap_unnamed);
        status_text(&row, "last_ap", uirep_ap_last);
    }
    if (status_fits(&row)) { /* presentation/ui/menus/ui_compslot.h, at the row's end */
        status_counted(&row, uics_status(status_at(&row), status_room(&row)));
    }
    if (status_fits(&row) && uirh_armed) { /* players/ui_reload_hold.h, at the row's end */
        status_counted(&row, uirh_status(status_at(&row), status_room(&row)));
    }
    if (status_fits(&row)) {
        status_counted(&row, uipev_status(status_at(&row), status_room(&row)));
    }
    if (status_fits(&row) && x4step_count(0)) { /* the step driver and the UI cap, while asked for */
        static const char *const names[] = {"driver_mode", "driver_checks", "driver_mismatch", "driver_runs",
                                            "driver_fallback", "ui_cap_hz", "ui_cap_due", "ui_cap_skipped"};
        for (int i = 0; i < 8; i++) {
            status_i64(&row, names[i], (int64_t)x4step_count(i));
        }
    }
    if (status_fits(&row)) { /* the last activity starts/stops' callers (diagnostics), when they fit */
        char act[UIREP_ACT_ROWS * (48 + 9 * UIREP_ACT_FRAMES)];
        const int more = uirep_act_text(act, sizeof(act));
        if (more > 0 && status_has_room(&row, (size_t)more)) {
            status_append_text(&row, act);
        }
    }
    return status_end(&row);
}
#endif /* X4MP_RUST_UI_REPLAY */
