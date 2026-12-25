/* Runtime IDs, part: the status rows. */

/* ---- Status rows ---- */

static void rid_local_status(status_row *row) {
    status_key(row, "local");
    status_append_int(row, rid_local_on);
    status_append_text(row, ",ui:");
    status_append_u64(row, rid_local_now[RID_ROUTE_UI].allocs);
    status_append_text(row, "/");
    status_append_u64(row, rid_local_now[RID_ROUTE_UI].frees);
    status_append_text(row, "/");
    status_append_uint(row, rid_local_now[RID_ROUTE_UI].free);
    status_append_text(row, ",view:");
    status_append_u64(row, rid_local_now[RID_ROUTE_VIEW].allocs);
    status_append_text(row, "/");
    status_append_u64(row, rid_local_now[RID_ROUTE_VIEW].frees);
    status_append_text(row, "/");
    status_append_uint(row, rid_local_now[RID_ROUTE_VIEW].free);
}
static void rid_again_status(status_row *row) {
    status_key(row, "again");
    status_append_int(row, rid_again_on);
    status_append_text(row, "/low:");
    status_append_uint(row, rid_low_given);
    status_append_text(row, "/used:");
    status_append_uint(row, rid_again_used);
    status_append_text(row, "/kept:");
    status_append_uint(row, rid_again_blocks);
    status_append_text(row, "/evicted:");
    status_append_uint(row, rid_again_evicted);
    status_append_text(row, "/back:");
    status_append_uint(row, rid_spare_back);
    if (rid_again_foreign) { /* path 1 head, 2 floor (0: not looked yet); the list head before -> after */
        status_append_text(row, "/foreign:");
        status_append_int(row, rid_again_foreign - 1);
        status_append_text(row, ":");
        status_append_uint(row, (uint32_t)(rid_floor_heads >> 32));
        status_append_text(row, "->");
        status_append_uint(row, (uint32_t)rid_floor_heads);
    }
    status_append_text(row, "/room:");
    status_append_uint(row, rid_low_room);
}

static void rid_usage_status(status_row *row) {
    status_uint(row, "limit", rid_mode == RID_SET ? rid_limit : 0u);
    status_u64(row, "frees", rid_free_total);
    status_key(row, "fepoch");
    status_append_u64(row, rid_free_epoch);
    status_append_text(row, ":");
    status_append_uint(row, rid_free_last);
    status_hex64(row, "fdigest", rid_free_digest);
    status_uint(row, "high", rid_mode == RID_SET ? rid_high : 0u);
    status_key(row, "recycle");
    if (!rrc->on) {
        status_append_text(row, "off");
    } else {
        status_append_uint(row, rrc->round);
        status_append_text(row, rrc->phase == RRC_SENDING   ? ":s:"
                                : rrc->phase == RRC_DECIDED ? ":d:"
                                                            : ":i:");
        status_append_u64(row, rrc->released);
        status_append_text(row, ":");
        status_append_uint(row, rrc->pool_n);
        status_append_text(row, ":");
        status_append_u64(row, rrc->kept);
        status_append_text(row, ":");
        status_append_u64(row, rrc->groups_failed);
    }
}
static int rid_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", rid_mode == RID_SET ? "set" : rid_mode == RID_OBSERVE ? "observe" : "off");
    status_uint(&row, "base", rid_base);
    status_int(&row, "installed", rid_installed);
    status_int(&row, "restored", rid_restored);
    status_text(&row, "stage", rid_stage);
    status_i64(&row, "failures", rid_failures);
    status_u64(&row, "frame", rid_frames_done);
    status_uint(&row, "head_before", rid_head_before);
    status_uint(&row, "cut", rid_cut);
    status_uint(&row, "skipped", rid_skipped);
    status_hex64(&row, "next", rid_next_id);
    status_u64(&row, "allocs",
               rid_mode ? rid_now.inserts - rid_before.inserts - rid_local_now[RID_ROUTE_UI].allocs -
                                  rid_local_now[RID_ROUTE_VIEW].allocs - RID_JOIN_ALLOCS
                        : 0);
    status_uint(&row, "head", rid_now.head);
    status_uint(&row, "tail", rid_now.tail);
    status_uint(&row, "free", rid_now.free);
    status_uint(&row, "live", rid_now.live);
    status_u64(&row, "inserts", rid_now.inserts);
    status_uint(&row, "generation", rid_now.generation);
    status_i64(&row, "dropped", rid_dropped);
    status_hex64(&row, "digest", rid_digest);
    status_key(&row, "map");
    status_append_uint(&row, rid_map_count);
    status_append_text(&row, ",");
    status_append_hex64(&row, rid_map_sum);
    status_append_text(&row, ",");
    status_append_hex_u64(&row, rid_map_count ? rid_map_min : 0);
    status_append_text(&row, ",");
    status_append_hex_u64(&row, rid_map_max);
    status_append_text(&row, ",gen:");
    status_append_uint(&row, rid_map_generations);
    status_key(&row, "load");
    status_append_uint(&row, rid_load_count);
    status_append_text(&row, ",");
    status_append_hex64(&row, rid_load_sum);
    status_uint(&row, "below_base", rid_below_base);
    status_uint(&row, "callers", rid_caller_count);
    status_i64(&row, "caller_overflow", rid_caller_overflow);
    rid_local_status(&row);
    rid_usage_status(&row);
    rid_again_status(&row);
#ifndef RID_OWN_PLATFORM
    status_key(&row, "caller_late");
    status_append_uint(&row, rid_caller_late_count);
    status_append_text(&row, "/");
    status_append_u64(&row, rid_caller_late_replaced);
#endif
    return status_end(&row);
}
static int rid_map_row(char *out, size_t capacity) {
    if (!rid_sealed) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    status_uint(&row, "count", rid_map_count);
    status_hex64(&row, "sum", rid_map_sum);
    status_key(&row, "buckets");
    for (unsigned i = 0; status_fits(&row) && i < RID_BUCKETS; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_hex_digits(&row, rid_buckets[i], 8);
    }
    return status_end(&row);
}
/* The index-th used entry, in table order; 0 past the last. */
/* The table as the probe lists it, rows 0, 1, 2, ... in one pass (every 300 ticks): row 0 copies the used
 * entries under one shared lock, and the pass's later rows come from the copy, so the allocating threads are
 * not held off once per row. Any other order of calls reads the live table. */
static struct {
    rid_caller_t rows[RID_CALLERS + RID_CALLERS_LATE];
    unsigned count, late, next;
} rid_snapshot = {.next = UINT32_MAX};

/* A caller's fields: its phase, thread, route and count, its frames, its cue and key. */
static void rid_caller_fields(status_row *row, const rid_caller_t *found) {
    static const char *const threads[3] = {"moveworker", "main", "other"},
                             *const phases[2] = {"load", "play"},
                             *const routes[RID_ROUTES] = {"shared", "ui", "view"};
    status_text(row, "phase", phases[found->phase & 1u]);
    status_text(row, "thread", found->thread < 3u ? threads[found->thread] : "?");
    status_text(row, "route", found->route < RID_ROUTES ? routes[found->route] : "?");
    status_u64(row, "count", found->count);
    status_key(row, "frames");
    for (unsigned i = 0; status_fits(row) && i < RID_FRAMES; i++) {
        if (i) {
            status_append_text(row, ",");
        }
        status_append_hex(row, found->frames[i]);
    }
    if (status_fits(row) && found->cue[0]) {
        status_text(row, "cue", found->cue);
    }
    if (status_fits(row) && rid_rows_on) {
        status_hex_digits(row, "key", (uint32_t)found->hash, 8);
    }
}

static void rid_caller_snapshot(void) {
    AcquireSRWLockShared(&rid_callers_lock);
    unsigned n = 0;
    for (unsigned i = 0; i < RID_CALLERS; i++) {
        if (rid_callers[i].count) {
            rid_snapshot.rows[n++] = rid_callers[i];
        }
    }
    rid_snapshot.late = n;
    for (unsigned i = 0; i < RID_CALLERS_LATE; i++) {
        if (rid_callers_late[i].count) {
            rid_snapshot.rows[n++] = rid_callers_late[i];
        }
    }
    ReleaseSRWLockShared(&rid_callers_lock);
    rid_snapshot.count = n;
    rid_snapshot.next = 0;
}
static int rid_caller_row(unsigned index, char *out, size_t capacity) {
    const rid_caller_t *found = NULL;
    rid_caller_t copy;
    int late = 0;
    if (index == 0) {
        rid_caller_snapshot();
    }
    if (index == rid_snapshot.next) {
        if (index < rid_snapshot.count) {
            copy = rid_snapshot.rows[index];
            late = index >= rid_snapshot.late;
            found = &copy;
            rid_snapshot.next = index + 1;
        } else {
            rid_snapshot.next = UINT32_MAX;
        }
    } else {
        rid_snapshot.next = UINT32_MAX;
        unsigned seen = 0;
        AcquireSRWLockShared(&rid_callers_lock);
        for (unsigned i = 0; i < RID_CALLERS; i++) {
            if (rid_callers[i].count && seen++ == index) {
                copy = rid_callers[i];
                found = &copy;
                break;
            }
        }
        for (unsigned i = 0; !found && i < RID_CALLERS_LATE; i++) {
            if (rid_callers_late[i].count && seen++ == index) {
                copy = rid_callers_late[i];
                found = &copy;
                late = 1;
            }
        }
        ReleaseSRWLockShared(&rid_callers_lock);
    }
    if (!found) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    rid_caller_fields(&row, found);
    if (late) {
        status_int(&row, "late", 1);
    }
    return status_end(&row);
}
