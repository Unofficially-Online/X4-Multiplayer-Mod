/* World created, part: the CREATED status row and rows. */

/* ---- Status row and rows ---- */

static int created_status(char *out, size_t capacity) {
    LONG64 cursor = InterlockedCompareExchange64(&created_row_cursor, 0, 0);
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", created_armed);
    status_int(&row, "installed", created_installed);
    status_int(&row, "recording", created_recording);
    status_int(&row, "restored", created_restored);
    status_u64(&row, "resolved_tick", created_last_tick);
    status_u64(&row, "frames", created_frames);
    status_i64(&row, "calls", created_calls);
    status_i64(&row, "noted", created_noted);
    status_u64(&row, "assigned", created_assigned);
    status_uint(&row, "last", created_last_assigned);
    status_uint(&row, "live", created_live_count);
    status_uint(&row, "peak", created_peak);
    status_u64(&row, "retired", created_retired);
    status_u64(&row, "transient", created_transient);
    status_u64(&row, "other", created_other);
    status_u64(&row, "excluded", created_excluded);
    status_u64(&row, "foreign_main", created_foreign_main);
    status_u64(&row, "foreign_other", created_foreign_other);
    status_u64(&row, "orphans", created_orphans);
    status_u64(&row, "macro_unknown", created_macro_unknown);
    status_u64(&row, "connected", created_connected);
    status_u64(&row, "rehash", created_rehash);
    status_u64(&row, "imported", created_imported);
    status_u64(&row, "duplicate", created_duplicate);
    status_i64(&row, "unreadable", created_unreadable);
    status_i64(&row, "overflow", created_pending_overflow);
    status_uint(&row, "most", created_most);
    status_u64(&row, "most_tick", created_most_tick);
    status_uint(&row, "grown", created_grown);
    status_hex64(&row, "digest", created_digest);
    status_int(&row, "rows_armed", created_rows_armed);
    status_i64(&row, "rows", cursor);
    status_i64(&row, "row_overwritten", cursor > (LONG64)CREATED_LOG ? cursor - (LONG64)CREATED_LOG : 0);
    status_text(&row, "stage", created_stage);
    status_i64(&row, "failures", created_failures);
    status_int(&row, "portable", world_portable_created);
    status_i64(&row, "generation", world_created_generation);
    status_int(&row, "load", created_load_armed);
    status_i64(&row, "load_noted", created_load_noted);
    status_i64(&row, "load_overflow", created_load_overflow);
    status_u64(&row, "load_candidates", created_load_candidates);
    status_uint(&row, "load_threads", created_load_threads);
    status_u64(&row, "load_foreign", created_load_foreign);
    status_u64(&row, "load_assigned", created_load_assigned);
    status_int(&row, "load_skipped", created_load_skipped);
    status_u64(&row, "load_unkeyed", created_load_unkeyed);
    char by[96] = "-";
    for (unsigned i = 0, at = 0; i < 4u && created_load_unkeyed_by[i][1]; i++) {
        at += (unsigned)snprintf(by + at, sizeof(by) - at, "%s%x:%u", i ? "," : "",
                                 created_load_unkeyed_by[i][0], created_load_unkeyed_by[i][1]);
    }
    status_text(&row, "load_unkeyed_by", by);
    return status_end(&row);
}
/* One row per call; the probe walks absolute indices until nil. */
static int created_row_text(uint64_t index, char *out, size_t capacity) {
    static const char *const threads[3] = {"moveworker", "main", "other"};
    LONG64 cursor = InterlockedCompareExchange64(&created_row_cursor, 0, 0);
    if (!created_ring || (LONG64)index >= cursor) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    if (cursor > (LONG64)CREATED_LOG && index < (uint64_t)(cursor - (LONG64)CREATED_LOG)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
    } else {
        const created_row_t *r = &created_ring[index % CREATED_LOG];
        if (r->kind == CREATED_ROW_ASSIGN) {
            status_u64(&row, "index", index);
            status_text(&row, "kind", "assign");
            status_uint(&row, "tick", r->tick);
            status_hex64(&row, "id", r->id);
            status_hex64(&row, "parent", r->parent);
            status_hex(&row, "type", r->type);
            status_uint(&row, "ordinal", r->ordinal);
            status_text(&row, "macro", r->macro[0] ? r->macro : "-");
            status_hex64(&row, "number", r->number);
        } else if (r->kind == CREATED_ROW_RETIRE) {
            status_u64(&row, "index", index);
            status_text(&row, "kind", "retire");
            status_uint(&row, "tick", r->tick);
            status_hex64(&row, "id", r->id);
        } else {
            status_u64(&row, "index", index);
            status_text(&row, "kind", "foreign");
            status_uint(&row, "tick", r->tick);
            status_text(&row, "thread", threads[r->thread < 3 ? r->thread : 2]);
            status_hex(&row, "type", r->type);
            status_text(&row, "macro", r->macro[0] ? r->macro : "-");
        }
    }
    return status_end(&row);
}
