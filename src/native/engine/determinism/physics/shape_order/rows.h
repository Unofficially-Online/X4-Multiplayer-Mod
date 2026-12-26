/* Shape order, part: SHAPE_ORDER_ROW (one row per moved child) and the SHAPE_ORDER status row. */

static const char *sorder_mode_name(void) {
    return sorder_mode == SORDER_SYNC    ? "sync"
           : sorder_mode == SORDER_WAIT  ? "wait"
           : sorder_mode == SORDER_PLACE ? "place"
                                         : "off";
}
static int sorder_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&sorder_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)SORDER_RING && index < (uint64_t)(count - (LONG64)SORDER_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const sorder_row *r = &sorder_ring[index % SORDER_RING];
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_uint(&row, "from", r->from);
    status_uint(&row, "to", r->to);
    status_uint(&row, "children", r->count);
    return status_end(&row);
}
/* " name=type:index", a file's key as the hang text writes it; "-" for none. */
static void sorder_file_text(status_row *row, const char *name, uint64_t key) {
    status_key(row, name);
    if (!key) {
        status_append_text(row, "-");
        return;
    }
    status_append_uint(row, (unsigned)((key >> 32) & 0xffu));
    status_append_text(row, ":");
    status_append_hex_digits(row, (unsigned)(key & 0xffffffu), 6);
}
static int sorder_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_text(&row, "mode", sorder_mode_name());
    status_int(&row, "installed", sorder_installed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "last_tick", sorder_tick == UINT64_MAX ? 0 : sorder_tick);
    status_u64(&row, "moves", sorder_frame_moves);
    status_u64(&row, "total_moves", sorder_moves);
    status_u64(&row, "removals", sorder_removals);
    status_u64(&row, "appends", sorder_appends);
    status_u64(&row, "native", sorder_native);
    status_i64(&row, "rows", sorder_rows);
    status_u64(&row, "waits", sorder_waits);
    status_u64(&row, "wait_passes", sorder_wait_passes);
    status_u64(&row, "wait_us", sorder_wait_us);
    status_u64(&row, "max_wait_us", sorder_wait_max_us);
    status_u64(&row, "last_pending", sorder_last_pending);
    status_u64(&row, "requests", sorder_requests);
    status_u64(&row, "cached", sorder_cached_hits);
    status_u64(&row, "loads", sorder_loads);
    status_u64(&row, "load_us", sorder_load_us);
    status_u64(&row, "max_load_us", sorder_load_max_us);
    status_u64(&row, "passed", sorder_passed);
    status_u64(&row, "alt_keys", sorder_alt_keys);
    status_u64(&row, "resident", sorder_resident);
    status_u64(&row, "invalid", sorder_invalid);
    status_u64(&row, "unloaded", sorder_unloaded);
    status_u64(&row, "mass_forced", sorder_mass_forced);
    status_u64(&row, "boot_moves", sorder_boot_moves);
    status_u64(&row, "boot_forced", sorder_boot_forced);
    status_int(&row, "restored", sorder_restored);
    status_text(&row, "stage", sorder_stage);
    status_i64(&row, "failures", sorder_failures);
    status_u64(&row, "boot_loads", sorder_boot_loads);
    status_u64(&row, "boot_native", sorder_boot_native);
    status_u64(&row, "scene_syncs", sorder_scene_syncs);
    status_int(&row, "keep", sorder_keep_on);
    status_u64(&row, "files", sorder_files);
    status_u64(&row, "first_loads", sorder_first_loads);
    status_u64(&row, "repeat_loads", sorder_repeat_loads);
    status_u64(&row, "held", sorder_held);
    status_u64(&row, "held_full", sorder_held_full);
    status_u64(&row, "direct", sorder_direct);
    status_u64(&row, "given_up", sorder_given_up);
    sorder_file_text(&row, "given_up_file", sorder_given_up_file);
    status_u64(&row, "late", sorder_late);
    sorder_file_text(&row, "late_file", sorder_late_file);
    return status_end(&row);
}
