/* Traffic rows, part: the traffic_pass= status value. */

/* ---- Status ---- */

/* tp_status's fields zones to quiet */
static void tp_status_zones(status_row *row) {
    status_append_text(row, tp_mode == TP_VIEW ? "view" : "observe");
    status_append_text(row, ",zones:");
    status_append_u64(row, tp_zones);
    status_append_text(row, ",calls:");
    status_append_u64(row, tp_calls);
    status_append_text(row, ",late:");
    status_append_u64(row, tp_late[1]);
    status_append_text(row, "/");
    status_append_u64(row, tp_late[0]);
    status_append_text(row, ",early:");
    status_append_u64(row, tp_early[1]);
    status_append_text(row, "/");
    status_append_u64(row, tp_early[0]);
    status_append_text(row, ",place:");
    status_append_u64(row, tp_place[1]);
    status_append_text(row, "/");
    status_append_u64(row, tp_place[0]);
    status_append_text(row, "/");
    status_append_u64(row, tp_place_skipped);
    status_append_text(row, ",turned:");
    status_append_i64(row, tp_turned_righted);
    status_append_text(row, "/");
    status_append_i64(row, tp_turned_kept);
    status_append_text(row, "/");
    status_append_i64(row, tp_turned_left);
    status_append_text(row, "/");
    status_append_i64(row, tp_turned_full);
    status_append_text(row, "/");
    status_append_i64(row, (LONG64)tp_turned_metres);
    status_append_text(row, "@");
    status_append_i64(row, tp_turned_step);
    status_append_text(row, ",filter:");
    status_append_u64(row, tp_filter[1]);
    status_append_text(row, "/");
    status_append_u64(row, tp_filter[0]);
    status_append_text(row, "/");
    status_append_u64(row, tp_filter_skipped);
    status_append_text(row, ",draw_skip:");
    status_append_u64(row, tp_draw_skipped);
    status_append_text(row, ",relative:");
    status_append_u64(row, tp_relative);
    status_append_text(row, ",grown:");
    status_append_u64(row, tp_grown);
    status_append_text(row, ",near:");
    status_append_u64(row, tp_near);
    status_append_text(row, "/");
    status_append_u64(row, tp_near_apart);
    status_append_text(row, ",rebuild:");
    status_append_i64(row, tp_rebuild_tick);
    status_append_text(row, "/");
    status_append_i64(row, tp_rebuilt);
    status_append_text(row, "/");
    status_append_i64(row, tp_rebuild_networks);
    status_append_text(row, ",render:");
    status_append_i64(row, tp_render_state.calls);
    status_append_text(row, "/");
    status_append_i64(row, tp_render_state.held);
    status_append_text(row, "/");
    status_append_i64(row, tp_render_state.full);
    status_append_text(row, ",still:");
    status_append_i64(row, tp_still);
    status_append_text(row, "/");
    status_append_i64(row, tp_render_state.kept);
    status_append_text(row, "/");
    status_append_i64(row, tp_render_state.met);
    status_append_text(row, ",own:");
    status_append_i64(row, tp_render_state.own);
    status_append_text(row, "/");
    status_append_i64(row, tp_render_state.refused);
    status_append_text(row, ",quiet:");
    status_append_u64(row, mt_quiet_from);
    status_append_text(row, "-");
}
/* tp_status's fields active */
static void tp_status_active(status_row *row) {
    status_append_u64(row, mt_quiet_to);
    status_append_text(row, "/");
    status_append_i64(row, tp_quiet_checks);
    status_append_text(row, "/");
    status_append_i64(row, tp_quiet_offs);
    status_append_text(row, "/");
    status_append_u64(row, mt_quiet_holds);
    status_append_text(row, ",active:");
    status_append_uint(row, tp_active_nnotes);
    status_append_text(row, "/");
    status_append_uint(row, tp_active_nrx);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_switched);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_extra);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_mismatch);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_built);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_unbuilt);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_tries);
    status_append_text(row, "/");
    status_append_i64(row, tp_active_wait_ms);
}
/* The traffic_pass= value: off, or the mode and counters, then the quiet:, active: and watch: parts. */
static void tp_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    if (tp_mode == TP_OFF) {
        status_append_text(&row, "off");
        return;
    }
    tp_status_zones(&row);
    tp_status_active(&row);
    if (tp_watch_network) {
        status_append_text(&row, ",watch:");
        status_append_i64(&row, tp_watch_checks);
        status_append_text(&row, "/");
        status_append_i64(&row, tp_watch_ready);
        status_append_text(&row, "/");
        status_append_i64(&row, tp_watch_passes);
        status_append_text(&row, "/");
        status_append_i64(&row, tp_watch_nopoint);
        status_append_text(&row, ":");
        for (unsigned i = 0; i < tp_watch_nobjects; i++) {
            unsigned char marked = 9, on = 9;
            read_local(tp_watch_objects[i] + 0x28c, &marked, 1);
            read_local(tp_watch_objects[i] + 0x1d0, &on, 1);
            if (i) {
                status_append_text(&row, ".");
            }
            status_append_uint(&row, marked);
            status_append_uint(&row, on);
        }
        const LONG ne = InterlockedCompareExchange(&tp_watch_nevents, 0, 0);
        for (LONG k = 0; k < ne && k < (LONG)TP_WATCH_EVENTS; k++) {
            const tp_watch_event *e = &tp_watch_events[k];
            status_append_text(&row, k ? ";" : ",ev=");
            status_append_u64(&row, e->tick);
            status_append_text(&row, ".");
            status_append_uint(&row, e->stage);
            status_append_text(&row, ".");
            status_append_uint(&row, e->on);
            status_append_text(&row, ".");
            status_append_uint(&row, e->marked);
            status_append_text(&row, ".");
            status_append_uint(&row, e->ready);
            status_append_text(&row, ".");
            status_append_uint(&row, e->thread % 1000u);
        }
    }
}
