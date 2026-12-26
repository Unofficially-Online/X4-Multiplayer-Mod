/* Character play, part: the CHARACTER_PLAY row and the CHARACTER_PLAY_ROW rows. */

/* ---- Status and rows ---- */

static const char *cplay_mode_name(void) {
    return cplay_mode == CPLAY_SYNC ? "sync" : cplay_mode == CPLAY_OBSERVE ? "observe" : "off";
}
/* Row `index` as a CHARACTER_PLAY_ROW; 0 when not there yet. */
static int cplay_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&cplay_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)CPLAY_RING && index < (uint64_t)(count - (LONG64)CPLAY_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const cplay_row *r = &cplay_ring[index % CPLAY_RING];
    static const char state[3] = {'a', 'r', 'i'}, load[3] = {'-', 'l', 'u'};
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "mode", r->mode == CPLAY_SYNC ? "sync" : "observe");
    status_uint(&row, "ordinal", r->ordinal);
    status_uint(&row, "pair", r->pair);
    status_hex64(&row, "character", r->character);
    status_hex64(&row, "motion", r->motion);
    status_key(&row, "before");
    status_append_char(&row, state[r->before[0] % 3]);
    status_append_char(&row, state[r->before[1] % 3]);
    status_key(&row, "loaded");
    status_append_char(&row, load[r->loaded[0] % 3]);
    status_append_char(&row, load[r->loaded[1] % 3]);
    status_uint(&row, "load_us", r->load_us);
    status_uint(&row, "result", r->result);
    status_hex64(&row, "caller", r->caller);
    status_hex64(&row, "seed", r->seed);
    status_hex64(&row, "exit", r->exit);
    status_i64(&row, "draws", r->draws == UINT32_MAX ? -1LL : (long long)r->draws);
    status_int(&row, "level", r->level);
    status_uint(&row, "scope", r->scope);
    status_key(&row, "from");
    status_append_hex(&row, r->from[0]);
    status_append_text(&row, ",");
    status_append_hex(&row, r->from[1]);
    status_append_text(&row, ",");
    status_append_hex(&row, r->from[2]);
    status_append_text(&row, ",");
    status_append_hex(&row, r->from[3]);
    status_append_text(&row, ",");
    status_append_hex(&row, r->from[4]);
    status_append_text(&row, ",");
    status_append_hex(&row, r->from[5]);
    status_hex64(&row, "npc", r->npc);
    return status_end(&row);
}
/* The 13 per-level counters, comma separated. */
static void cplay_levels_text(const uint64_t *v, char *out, size_t cap) {
    size_t at = 0;
    out[0] = 0;
    for (unsigned i = 0; i < 13 && at < cap; i++) {
        int n = snprintf(out + at, cap - at, i ? ",%llu" : "%llu", (unsigned long long)v[i]);
        if (n < 0) {
            break;
        }
        at += (size_t)n;
    }
}
/* cplay_status's fields invalid= to near= */
static void cplay_status_invalid(status_row *row) {
    status_u64(row, "invalid", cplay_invalid);
    status_u64(row, "loads", cplay_loads);
    status_u64(row, "unloaded", cplay_unloaded);
    status_u64(row, "load_us", cplay_load_us);
    status_u64(row, "max_load_us", cplay_load_max_us);
    status_u64(row, "keyed", cplay_keyed);
    status_u64(row, "declined", cplay_declined);
    status_u64(row, "draws", cplay_draws);
    status_u64(row, "uncounted", cplay_uncounted);
    status_u64(row, "overflow", cplay_overflow);
    status_i64(row, "rows", cplay_rows);
    status_int(row, "restored", cplay_restored);
    status_text(row, "stage", cplay_stage);
    status_i64(row, "failures", cplay_failures);
    status_key(row, "lookup");
    status_append_int(row, cplay_lookup_installed);
    status_append_text(row, "/");
    status_append_i64(row, cplay_lookup_absent);
    status_append_text(row, "/");
    status_append_i64(row, cplay_lookup_loaded);
    status_u64(row, "late", cplay_lookup_late);
    status_key(row, "keep");
    status_append_int(row, cplay_keep_on);
    status_append_text(row, ":");
    status_append_uint(row, cplay_keep_count);
    status_append_text(row, ":");
    status_append_u64(row, cplay_keep_touches);
    status_append_text(row, ":");
    status_append_u64(row, cplay_keep_dropped);
    status_key(row, "noload");
    status_append_uint(row, cplay_noload_count);
    status_append_text(row, ":");
    status_append_uint(row, cplay_noload_resident);
    status_key(row, "near");
    status_append_int(row, cplay_near);
    status_append_text(row, ":");
    status_append_u64(row, cplay_near_masked_lookups);
    status_append_text(row, ":");
    status_append_u64(row, cplay_near_masked_plays);
}
/* The CHARACTER_PLAY row. */
static int cplay_status(char *out, size_t cap) {
    char absent[280], resident[280];
    cplay_levels_text(cplay_level_absent, absent, sizeof(absent));
    cplay_levels_text(cplay_level_resident, resident, sizeof(resident));
    status_row row = status_begin(out, cap);
    status_text(&row, "mode", cplay_mode_name());
    status_int(&row, "installed", cplay_installed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "calls", cplay_calls);
    status_u64(&row, "frame_calls", cplay_tick == stats.issued ? cplay_frame_calls : 0);
    status_u64(&row, "native", cplay_native);
    status_i64(&row, "foreign", cplay_foreign);
    status_u64(&row, "resident", cplay_resident);
    status_u64(&row, "absent", cplay_absent);
    cplay_status_invalid(&row);
    status_key(&row, "activate");
    status_append_int(&row, cplay_activate_installed);
    status_append_text(&row, ":");
    status_append_u64(&row, cplay_activations);
    status_append_text(&row, ":");
    status_append_int(&row, cplay_near_activation);
    status_text(&row, "absent", absent);
    status_text(&row, "resident", resident);
    status_key(&row, "absent_scope");
    status_append_u64(&row, cplay_scope_absent[0]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[1]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[2]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[3]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[4]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[5]);
    status_append_text(&row, ",");
    status_append_u64(&row, cplay_scope_absent[6]);
    status_key(&row, "view");
    status_append_int(&row, cplay_view_pass);
    status_append_text(&row, ":");
    status_append_u64(&row, cplay_view_passed);
    status_key(&row, "apart");
    status_append_int(&row, cplay_apart);
    status_append_text(&row, ":");
    status_append_u64(&row, cplay_overlay_calls);
    status_append_text(&row, "/");
    status_append_u64(&row, cplay_overlay_drew);
    status_append_text(&row, ":");
    status_append_u64(&row, cplay_idle_calls);
    return status_end(&row);
}
