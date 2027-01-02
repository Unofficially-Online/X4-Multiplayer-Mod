/* Pilot foot, part: the status part. */

/* ---- Status ---- */

/* pfoot_status's fields foot_why= to foot_restored= */
static void pfoot_status_foot_why(status_row *row) {
    status_text(row, "foot_why", pfoot_why);
    status_uint(row, "foot_state", pfoot_state);
    status_int(row, "foot_on", pfoot_on);
    status_int(row, "foot_local", pfoot_local_fp);
    status_key(row, "edges");
    status_append_i64(row, pfoot_edges_local);
    status_append_text(row, "/");
    status_append_i64(row, pfoot_edges_recorded);
    status_append_text(row, "/");
    status_append_i64(row, pfoot_edges_replayed);
    status_key(row, "mouselook");
    status_append_i64(row, pfoot_split_local);
    status_append_text(row, "/");
    status_append_i64(row, pfoot_split_recorded);
    status_append_text(row, "/");
    status_append_i64(row, pfoot_split_replayed);
    status_key(row, "getup");
    status_append_i64(row, pfoot_getups_claimed);
    status_append_text(row, "/");
    status_append_i64(row, pfoot_getups_replayed);
    status_i64(row, "walk", pfoot_walk_passes);
    status_i64(row, "adopted", pfoot_adopted);
    status_i64(row, "kept", pfoot_kept_seated);
    status_i64(row, "pick_refused", pfoot_refused_pick);
    status_i64(row, "aim_off_seat", pfoot_aim_off_seat);
    status_int(row, "foot_restored", pfoot_restored);
}
static void pfoot_status_stale(status_row *row) {
    if (status_fits(row)) {
        status_i64(row, "k1_stale", pfoot_stale_episodes);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_stale_passes);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_unstuck_calls);
        status_append_text(row, "/");
        status_append_int(row, pfoot_lua_menus);
        status_i64(row, "k1_kept", pfoot_stale_kept); /* passes of another player's talk */
        status_i64(row, "k1_chair", pfoot_seat_bare); /* passes beside a seat that X4's count does not hold */
    }
}

/* The entries, the K1 fixes and the looks, while the row fits. */
static void pfoot_status_counts(status_row *row) {
    if (status_fits(row)) { /* k1_fp: request byte, X4's count, passes without the seat */
        status_key(row, "foot_entries");
        status_append_uint(row, pfoot_entries);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_entries_late);
        status_key(row, "k1");
        status_append_i64(row, pfoot_k1_ignored);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_fixed);
        status_i64(row, "foot_clock", pfoot_clock_calls);
        status_key(row, "k1_fp");
        status_append_int(row, pnat_base ? (int)pfoot_request_byte() : -1);
        status_append_text(row, "/");
        status_append_uint(row, pnat_base ? *(volatile uint32_t *)(X4B(pnat_base, PFOOT_COUNTER)) : 0u);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_unseated);
    }
    pfoot_status_stale(row);
    if (status_fits(row)) {
        status_key(row, "look");
        status_append_int(row, pfoot_look_patched);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_look_held);
        status_key(row, "k1_ui");
        status_append_int(row, pfoot_fp_ui[0] && pfoot_fp_ui[1]);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_ui_fixed);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_ui_faults);
        status_key(row, "k1_en");
        status_append_i64(row, pfoot_k1_enabled);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_turned);
        status_append_text(row, "/");
        status_append_int(row, pfoot_k1_held);
        status_key(row, "k1_gu");
        status_append_i64(row, pfoot_k1_getup_asked);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_getup_withdrawn);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_getup_unreadable);
        status_key(row, "k1_mgr");
        status_append_i64(row, pfoot_k1_manager_fixed);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_manager_faults);
        status_i64(row, "k1_lock", pfoot_k1_unlocked);
        status_key(row, "k1_ud");
        status_append_i64(row, pfoot_k1_undock_changed);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_undock_faults);
        status_append_text(row, "/");
        status_append_i64(row, pfoot_k1_undock_stale);
    }
}
/* A part of the stock status row; tools parse its keys. */
static int pfoot_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_text(&row, "foot", pfoot_stage);
    pfoot_status_foot_why(&row);
    pfoot_status_counts(&row);
    if (status_fits(&row)) {
        status_key(&row, "posts");
        status_append_i64(&row, pfoot_posts);
        status_append_text(&row, "/");
        status_append_i64(&row, pfoot_post_leaves);
        status_append_text(&row, "/");
        status_append_i64(&row, pfoot_posts_other);
        status_i64(&row, "docked_starts", pfoot_docked_starts);
        status_i64(&row, "walking_starts", pfoot_walking_starts);
        status_i64(&row, "put_outs", pfoot_put_outs);
        status_i64(&row, "moved_outs", pfoot_moved_outs);
        status_i64(&row, "chair_leaves", pfoot_chair_leaves);
    }
    if (status_fits(&row) && pfoot_armed && (pfoot_state != PFOOT_SEATED || pfoot_on)) {
        const int d = pfoot_diag(status_at(&row), status_room(&row)); /* at the row's end */
        if (d > 0) {
            status_counted(&row, d);
        }
    }
    return status_end(&row);
}
