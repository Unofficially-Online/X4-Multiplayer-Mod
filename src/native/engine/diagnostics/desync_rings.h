/* Keep the event, attention and outer script draw histories in the existing rings.
 * At the first desync, write the newest entries in order within the report size limit.
 * An explicit script census takes priority over the draw history. */
#define DROWS_MAX_BYTES (2u << 20)     /* report.DESYNC_FILE_MAX */
#define DROWS_EVENT_ROWS 10000u      /* ~170 bytes a row */
#define DROWS_VIEW_ROWS VIEW_ROW_RING
#define DROWS_SCRIPT_ROWS 4096u     /* under 512 bytes per row without SCRIPT_RNG_OPT_TRACE */
/* The script turns before those, in short rows in a file of their own: some 700 steps of a busy game. */
#define DROWS_SCRIPT_OLD_ROWS (SCRIPT_RNG_RING - DROWS_SCRIPT_ROWS)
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
/* One script turn in short: step, owner, entry instruction, turn in the step, words drawn, script. */
static int drows_script_old_row(uint64_t index, char *out, size_t cap) {
    const LONG64 cursor = InterlockedCompareExchange64(&script_rng_cursor, 0, 0);
    if ((LONG64)index >= cursor) {
        return 0;
    }
    if (cursor > (LONG64)SCRIPT_RNG_RING && index < (uint64_t)(cursor - (LONG64)SCRIPT_RNG_RING)) {
        return snprintf(out, cap, "%llu evicted=1", (unsigned long long)index);
    }
    const script_rng_row_t *r = &script_rng_ring[index % SCRIPT_RNG_RING];
    char name[sizeof(r->name)];
    memcpy(name, r->name, sizeof(name));
    name[sizeof(name) - 1] = 0;
    for (size_t i = 0; name[i]; i++) {
        if ((unsigned char)name[i] <= 32 || (unsigned char)name[i] > 126) {
            name[i] = '_';
        }
    }
    return snprintf(out, cap, "%llu %llx %llx %llu %lld %s", (unsigned long long)r->tick,
                    (unsigned long long)r->owner, (unsigned long long)r->detail,
                    (unsigned long long)r->ordinal, r->draws == UINT32_MAX ? -1LL : (long long)r->draws,
                    name[0] ? name : "-");
}
/* How many rows before `end` fit into one file: the oldest are left out, never the newest. */
static unsigned drows_script_old_fit(LONG64 end) {
    char line[256];
    size_t total = 512; /* the first and the last line */
    unsigned rows = 0;
    while (rows < DROWS_SCRIPT_OLD_ROWS && end - (LONG64)rows > 0) {
        const int m = drows_script_old_row((uint64_t)(end - 1 - (LONG64)rows), line, sizeof(line));
        if (m <= 0 || total + (size_t)m + 5 > DROWS_MAX_BYTES - 256u) {
            break;
        }
        total += (size_t)m + 5;
        ++rows;
    }
    return rows;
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
/* gate.rows_dump(kind, path): kind 'event' | 'view' | 'script' | 'script-old' | 'timer'. UI thread. */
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
    if (kind && !strcmp(kind, "script-old")) {
        if (!script_rng_draw_ring) {
            snprintf(out, cap, "refused=not_armed");
            return 0;
        }
        const LONG64 count = InterlockedCompareExchange64(&script_rng_cursor, 0, 0);
        const LONG64 end = count > (LONG64)DROWS_SCRIPT_ROWS ? count - (LONG64)DROWS_SCRIPT_ROWS : 0;
        return drows_write("SCRIPT_OLD", drows_script_old_row, end, drows_script_old_fit(end), path, out,
                           cap);
    }
    if (kind && !strcmp(kind, "timer")) {
        return drows_timers(path, out, cap);
    }
    snprintf(out, cap, "refused=kind");
    return 0;
}
