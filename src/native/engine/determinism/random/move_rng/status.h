/* Move RNG, part: rows text, restore and status. */

/* ---- Rows and status ---- */

static int bclk_row_text(uint64_t index, char *out, size_t capacity) {
    static const char *const names[5] = {"active", "remaining", "elapsed", "play_remaining", "play_elapsed"};
    const LONG64 cursor = InterlockedCompareExchange64(&bclk_cursor, 0, 0);
    if (!bclk_ring || (LONG64)index >= cursor) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    if (cursor > (LONG64)BCLK_ROWS && index < (uint64_t)(cursor - (LONG64)BCLK_ROWS)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
    } else {
        const bclk_row_t *r = &bclk_ring[index % BCLK_ROWS];
        double value;
        memcpy(&value, &r->value, 8);
        if (r->which == 0) {
            status_u64(&row, "index", index);
            status_u64(&row, "tick", r->tick);
            status_hex64(&row, "id", r->id);
            status_text(&row, "ask", "active");
            status_hex_digits(&row, "motion", r->motion, 8);
            status_u64(&row, "value", r->value);
        } else {
            status_u64(&row, "index", index);
            status_u64(&row, "tick", r->tick);
            status_hex64(&row, "id", r->id);
            status_text(&row, "ask", names[r->which < 5 ? r->which : 0]);
            status_hex_digits(&row, "motion", r->motion, 8);
            status_fixed(&row, "value", value, 4);
            status_hex64(&row, "bits", r->value);
        }
    }
    return status_end(&row);
}

static void mrng_restore(void) {
    bclk_restore();
    InterlockedExchange(&mrng_rows_on, 0);
    InterlockedExchange(&mrng_active, 0);
    if (!mrng_installed) {
        return;
    }
    if (!mrng_unswap()) {
        return; /* a foreign value stays */
    }
    mrng_installed = 0;
    mrng_restored = 1;
}

static void bclk_load_status(status_row *row) {
    status_key(row, "load");
    status_append_int(row, bclk_load_mode);
    status_append_text(row, "/");
    status_append_i64(row, bclk_load_notes);
    status_append_text(row, "/");
    status_append_i64(row, bclk_load_applied);
    status_append_text(row, "/");
    status_append_i64(row, bclk_load_boot);
    status_append_text(row, "/");
    status_append_hex64(row, bclk_load_digest);
    status_append_text(row, "/");
    status_append_hex64(row, bclk_load_x4_digest);
    status_key(row, "length");
    status_append_int(row, bclk_length_x4 != NULL);
    status_append_text(row, "/");
    status_append_i64(row, bclk_length_taken);
    status_i64(row, "moved_before", bclk_length_moved);
}

static int mrng_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", mrng_installed);
    status_key(&row, "npc");
    status_append_i64(&row, mrng_calls[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_drew[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_draws[0]);
    status_key(&row, "leak");
    status_append_i64(&row, mrng_calls[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_drew[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_draws[1]);
    status_key(&row, "player");
    status_append_i64(&row, mrng_calls[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_drew[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, mrng_draws[2]);
    status_i64(&row, "unkeyed", mrng_unkeyed);
    status_i64(&row, "foreign", mrng_foreign);
    status_i64(&row, "unknown", mrng_unknown);
    status_int(&row, "restored", mrng_restored);
    status_text(&row, "stage", mrng_stage);
    status_i64(&row, "failures", mrng_failures);
    status_key(&row, "clock");
    status_append_int(&row, bclk_installed && bclk_clock_on);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_plays);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_noted);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_answers);
    status_key(&row, "outside");
    status_append_i64(&row, bclk_outside);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_ambiguous);
    status_key(&row, "observed");
    status_append_int(&row, bclk_observe_on);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_observed);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_refined);
    status_key(&row, "runtime");
    status_append_i64(&row, bclk_runtime_plays);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_rekeyed);
    status_key(&row, "pending");
    status_append_i64(&row, bclk_pending_taken);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_pending_expired);
    status_key(&row, "carried");
    status_append_int(&row, bclk_carried_left);
    status_append_text(&row, "/");
    status_append_i64(&row, bclk_carried_taken);
    bclk_load_status(&row);
    return status_end(&row);
}
