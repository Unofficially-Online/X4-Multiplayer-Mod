/* Keep the event, attention and outer script draw histories in the existing rings.
 * At the first desync, write the newest entries in order within the report size limit.
 * An explicit script census takes priority over the draw history. */
#define DROWS_MAX_BYTES (2u << 20)     /* report.DESYNC_FILE_MAX */
#define DROWS_EVENT_ROWS 10000u      /* ~170 bytes a row */
#define DROWS_VIEW_ROWS VIEW_ROW_RING
#define DROWS_SCRIPT_ROWS 4096u     /* under 512 bytes per row without SCRIPT_RNG_OPT_TRACE */
typedef int (*drows_row_fn)(uint64_t, char *, size_t);
static struct {
    uint64_t dumps, failures;
} drows;
/* rows [count-max, count) of a ring through its row function into path (UTF-8); summary into out. */
typedef struct {
    HANDLE file;
    char buffer[65536];
    size_t used, total;
    int ok;
} drows_out;
static void drows_put(drows_out *o, const char *text, size_t n) {
    DWORD done;
    if (!o->ok) {
        return;
    }
    if (o->used + n > sizeof(o->buffer)) {
        o->ok = WriteFile(o->file, o->buffer, (DWORD)o->used, &done, NULL) && done == (DWORD)o->used;
        o->used = 0;
    }
    if (n <= sizeof(o->buffer)) {
        memcpy(o->buffer + o->used, text, n);
        o->used += n;
        o->total += n;
    }
}
static int drows_write(const char *name, drows_row_fn row, LONG64 count, unsigned max, const char *path,
                       char *out, size_t cap) {
    WCHAR wide[MAX_PATH];
    if (!path || MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide, MAX_PATH) <= 1) {
        snprintf(out, cap, "refused=path");
        return 0;
    }
    static drows_out buffer;
    drows_out *o = &buffer;
    o->file = CreateFileW(wide, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, NULL, CREATE_ALWAYS,
                          FILE_ATTRIBUTE_NORMAL, NULL);
    if (o->file == INVALID_HANDLE_VALUE) {
        ++drows.failures;
        snprintf(out, cap, "refused=file");
        return 0;
    }
    o->used = o->total = 0;
    o->ok = 1;
    static char line[4096];
    unsigned rows = 0, evicted = 0, cut = 0;
    const uint64_t from = count > (LONG64)max ? (uint64_t)count - max : 0;
    int n = snprintf(line, sizeof(line), "%s_RING_1 tick=%llu rows=%lld from=%llu\n", name,
                     (unsigned long long)stats.issued, (long long)count, (unsigned long long)from);
    drows_put(o, line, (size_t)n);
    for (uint64_t i = from; i < (uint64_t)count; i++) {
        const int m = row(i, line + 4, sizeof(line) - 6);
        if (m <= 0) {
            break;   /* not written yet: the ring's end */
        }
        if (strstr(line + 4, " evicted=1")) {
            ++evicted;
            continue;
        }
        if (o->total + (size_t)m + 5 > DROWS_MAX_BYTES - 256u) {
            ++cut;
            continue;
        }   /* bounded: the END row always fits */
        memcpy(line, "ROW ", 4);
        line[4 + m] = '\n';
        drows_put(o, line, (size_t)m + 5);
        ++rows;
    }
    n = snprintf(line, sizeof(line), "END rows=%u evicted=%u cut=%u\n", rows, evicted, cut);
    drows_put(o, line, (size_t)n);
    DWORD done;
    if (o->ok && o->used) {
        o->ok = WriteFile(o->file, o->buffer, (DWORD)o->used, &done, NULL) && done == (DWORD)o->used;
    }
    CloseHandle(o->file);
    ++drows.dumps;
    if (!o->ok) {
        ++drows.failures;
    }
    snprintf(out, cap, "ok=%d rows=%u evicted=%u cut=%u bytes=%llu", o->ok, rows, evicted, cut,
             (unsigned long long)o->total);
    return o->ok;
}
static int drows_script_arm(void) {
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread || !script_rng_armed ||
        !(script_rng_mask & SCRIPT_RNG_AI) || script_rng_rows) {
        return 0;
    }
    script_rng_draw_ring = 1;
    return 1;
}
static int drows_timers(const char *path, char *out, size_t cap); /* desync_timers.h */
/* gate.rows_dump(kind, path): kind 'event' | 'view' | 'script' | 'timer'. UI thread. */
static int drows_dump(const char *kind, const char *path, char *out, size_t cap) {
    if (GetCurrentThreadId() != ui_thread) {
        snprintf(out, cap, "refused=thread");
        return 0;
    }
    if (kind && !strcmp(kind, "event")) {
        if (!event_order_rows_armed) {
            snprintf(out, cap, "refused=not_armed");
            return 0;
        }
        return drows_write("EVENT", event_order_row,
                           InterlockedCompareExchange64(&event_order_row_cursor, 0, 0), DROWS_EVENT_ROWS,
                           path, out, cap);
    }
    if (kind && !strcmp(kind, "view")) {
        if (!view_rows_armed) {
            snprintf(out, cap, "refused=not_armed");
            return 0;
        }
        return drows_write("VIEW", view_row, InterlockedCompareExchange64(&view_points_rows.count, 0, 0),
                           DROWS_VIEW_ROWS, path, out, cap);
    }
    if (kind && !strcmp(kind, "script")) {
        if (!script_rng_draw_ring) {
            snprintf(out, cap, "refused=not_armed");
            return 0;
        }
        return drows_write("SCRIPT", script_rng_row, InterlockedCompareExchange64(&script_rng_cursor, 0, 0),
                           DROWS_SCRIPT_ROWS, path, out, cap);
    }
    if (kind && !strcmp(kind, "timer")) {
        return drows_timers(path, out, cap);
    }
    snprintf(out, cap, "refused=kind");
    return 0;
}
