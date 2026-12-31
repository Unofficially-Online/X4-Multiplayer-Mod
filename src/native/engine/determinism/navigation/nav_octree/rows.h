/* Nav octrees, part: rows and status. */

/* ---- Rows and status ---- */

static const char *noct_mode_name(void) {
    return noct_mode == NOCT_AGREED     ? "agreed"
           : noct_mode == NOCT_DEADLINE ? "deadline"
           : noct_mode == NOCT_SYNC     ? "sync"
           : noct_mode == NOCT_OBSERVE  ? "observe"
                                        : "off";
}
/* On the MoveWorker: the object's portable key is resolved here. */
static int noct_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&noct_rows, 0, 0);
    if ((LONG64)index >= count) {
        return 0;
    }
    status_row row = status_begin(out, cap);
    if (count > (LONG64)NOCT_RING && index < (uint64_t)(count - (LONG64)NOCT_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    noct_row r;
    if (noct_lock_ready) {
        EnterCriticalSection(&noct_lock);
    }
    r = noct_ring[index % NOCT_RING];
    if (noct_lock_ready) {
        LeaveCriticalSection(&noct_lock);
    }
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = world_identity_key(r.id, &klass);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r.tick);
    status_hex64(&row, "key", key);
    status_uint(&row, "klass", klass);
    status_uint(&row, "flag", r.flag);
    status_uint(&row, "joined", r.joined);
    status_u64(&row, "us", r.us);
    if (status_fits(&row) && noct_snapshot) {
        status_uint(&row, "snapshot", r.snapshot);
    }
    if (status_fits(&row) &&
        noct_mode >=
                NOCT_DEADLINE) { /* content of the octree shown (0: none built here, e.g. a no-op build) */
        status_hex64(&row, "content", r.content);
        status_u64(&row, "cells", r.cells);
    }
    if (status_fits(&row) && noct_mode == NOCT_DEADLINE) {
        status_u64(&row, "due", r.due);
    } else if (status_fits(&row) && noct_mode == NOCT_AGREED) { /* due holds the assignment tick */
        status_u64(&row, "index", r.index);
        status_u64(&row, "assigned", r.due);
    }
    return status_end(&row);
}
/* On the MoveWorker: the object's portable key is resolved here. */
static int noct_look_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&noct_looks, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)NOCT_LOOK_RING && index < (uint64_t)(count - (LONG64)NOCT_LOOK_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    noct_look l;
    if (noct_lock_ready) {
        EnterCriticalSection(&noct_lock);
    }
    l = noct_look_ring[index % NOCT_LOOK_RING];
    if (noct_lock_ready) {
        LeaveCriticalSection(&noct_lock);
    }
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = world_identity_key(l.id, &klass);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", l.tick);
    status_text(&row, "site", noct_look_sites[l.site < 10 ? l.site : 9]);
    status_hex64(&row, "key", key);
    status_uint(&row, "klass", klass);
    status_uint(&row, "flag", l.flag);
    status_uint(&row, "ask", l.ask);
    status_text(&row, "result", noct_look_results[l.result < 4 ? l.result : 0]);
    status_uint(&row, "count", l.count);
    return status_end(&row);
}
/* The mode and frame, the builds and joins with their times. */
static void noct_status_builds(status_row *row) {
    status_text(row, "mode", noct_mode_name());
    status_int(row, "installed", noct_installed);
    status_u64(row, "frame", stats.issued);
    status_uint(row, "delay", noct_mode == NOCT_DEADLINE ? noct_delay : 0u);
    status_u64(row, "pops", noct_pops);
    status_u64(row, "builds", noct_builds);
    status_u64(row, "join_builds", noct_join_builds);
    status_u64(row, "free_builds", noct_free_builds);
    status_u64(row, "deferrals", noct_deferrals);
    status_u64(row, "waited", noct_waited);
    status_u64(row, "build_us", noct_build_us);
    status_u64(row, "max_build_us", noct_max_build_us);
    status_u64(row, "joins", noct_joins);
    status_u64(row, "join_passes", noct_join_passes);
    status_u64(row, "join_us", noct_join_us);
    status_u64(row, "max_join_us", noct_max_join_us);
    status_u64(row, "last_pending", noct_last_pending);
    status_u64(row, "max_pending", noct_max_pending);
    status_u64(row, "held_deferred", noct_held_deferred);
    status_u64(row, "asks_held", noct_asks_held);
}
/* The records and hides, the inline builds, the assigned and agreed indexes, the looks. */
static void noct_status_records(status_row *row) {
    status_int(row, "held", noct_held);
    status_int(row, "closed", noct_closed);
    status_u64(row, "requested", noct_requested);
    status_u64(row, "published", noct_published);
    status_uint(row, "records", noct_record_count);
    status_uint(row, "live", noct_live);
    status_u64(row, "max_records", noct_max_records);
    status_uint(row, "hidden", noct_hidden_count);
    status_u64(row, "max_hidden", noct_max_hidden);
    status_u64(row, "hides", noct_hides);
    status_u64(row, "rerequests", noct_rerequests);
    status_u64(row, "invalidations", noct_invalidations);
    status_u64(row, "stale", noct_stale);
    status_u64(row, "unrecorded", noct_unrecorded);
    status_u64(row, "inline", noct_inline);
    status_u64(row, "inline_us", noct_inline_us);
    status_u64(row, "max_inline_us", noct_max_inline_us);
    status_u64(row, "postponed", noct_postponed);
    status_u64(row, "drain_us", noct_drain_us);
    status_u64(row, "assigned", noct_next_index);
    status_u64(row, "shown", noct_shown_index);
    status_u64(row, "agreed", noct_agreed_total);
    status_u64(row, "waiting", noct_next_index - noct_shown_index);
    status_u64(row, "local", noct_local_records);
    status_u64(row, "reports", noct_reports);
    status_u64(row, "max_wait", noct_max_wait);
    status_hex(row, "silent", noct_silent);
    status_u64(row, "unheard", noct_unheard);
    status_i64(row, "looks", noct_looks);
    status_u64(row, "look_overflow", noct_look_overflow);
}
/* The snapshots, the builder and main views, the rows and failures. */
static void noct_status_snapshots(status_row *row) {
    status_int(row, "snapshot", noct_snapshot);
    status_uint(row, "snaps", noct_snap_count);
    status_u64(row, "snap_captured", noct_snap_captured);
    status_u64(row, "snap_gone", noct_snap_gone);
    status_u64(row, "snap_used", noct_snap_used);
    status_u64(row, "snap_live", noct_snap_live);
    status_u64(row, "snap_unwanted", noct_snap_unwanted);
    status_u64(row, "snap_waits", noct_snap_waits);
    status_u64(row, "snap_dropped", noct_snap_dropped);
    status_u64(row, "snap_parts", noct_snap_max_parts);
    status_u64(row, "snap_us", noct_snap_us);
    status_u64(row, "max_snap_us", noct_snap_max_us);
    status_int(row, "builder_view", InterlockedCompareExchange(&noct_builder_view, 0, 0));
    status_int(row, "main_view", noct_main_view);
    status_i64(row, "rows", noct_rows);
    status_int(row, "restored", noct_restored);
    status_text(row, "stage", noct_stage);
    status_i64(row, "failures", noct_failures);
}
static int noct_status(char *out, size_t cap) {
    if (noct_lock_ready) {
        EnterCriticalSection(&noct_lock);
    }
    status_row row = status_begin(out, cap);
    noct_status_builds(&row);
    noct_status_records(&row);
    noct_status_snapshots(&row);
    if (status_fits(&row)) { /* the part only when it fits whole */
        const status_mark mark = status_mark_here(&row);
        status_key(&row, "join_native");
        status_append_u64(&row, noct_join_native_records);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_join_waited_ms);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_join_wait_left);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_join_shown_added);
        status_keep_whole(&row, mark, 0);
    }
    if (status_fits(&row)) {
        const status_mark mark = status_mark_here(&row);
        status_int(&row, "view_ask", noct_view_ask_done);
        status_u64(&row, "display_asks", noct_view_asks);
        status_keep_whole(&row, mark, 0);
    }
    noct_models_status(&row);
    if ((noct_own_opened || noct_own_stays) && status_fits(&row)) {
        /* this PC's own: opened, looks that showed one, given up, thrown away; objects that kept theirs without physics;
         * looks in a sector that flies: for its own one, and for one it lacks; builds that went on when the object's other
         * octree was given up; looks of everybody's for its own one of parts everybody has */
        const status_mark mark = status_mark_here(&row);
        status_key(&row, "own");
        status_append_u64(&row, noct_own_opened);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_looks);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_given);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_thrown);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_stays);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_unseen);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_lacked);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_spared);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_own_shared_met);
        status_keep_whole(&row, mark, 0);
    }
    if (noct_told_all && status_fits(&row)) { /* told by an owner: all, kept here, not here, first object not here, otherwise, late */
        const status_mark mark = status_mark_here(&row);
        status_key(&row, "told");
        status_append_u64(&row, noct_told_all);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_told_kept);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_told_absent);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_told_missing);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_told_unlike);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_told_after);
        status_keep_whole(&row, mark, 0);
    }
    noct_shapes_status(&row);
    if (noct_apart && status_fits(&row)) { /* the players apart: the probe asks for it at a hot join */
        const status_mark mark = status_mark_here(&row);
        status_int(&row, "apart", 1);
        status_keep_whole(&row, mark, 0);
    }
    if (adapt_replay && status_fits(&row)) { /* journal replay only; the part only when it fits whole */
        const status_mark mark = status_mark_here(&row);
        status_key(&row, "replay_inline");
        status_append_u64(&row, noct_replay_inline);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_replay_unbuilt);
        status_append_text(&row, ":");
        status_append_u64(&row, noct_replay_inline_us);
        status_keep_whole(&row, mark, 0);
    }
    if (noct_lock_ready) {
        LeaveCriticalSection(&noct_lock);
    }
    return status_end(&row);
}
