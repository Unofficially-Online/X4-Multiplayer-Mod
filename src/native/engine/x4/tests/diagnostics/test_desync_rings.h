/* Populate synthetic X4 rows with the same sizes and wrapping rules as the native histories. */
static unsigned test_drows_lines(const char *text, const char *prefix) {
    unsigned n = 0;
    const size_t k = strlen(prefix);
    for (const char *p = text; p && *p;) {
        if (!strncmp(p, prefix, k)) {
            ++n;
        }
        p = strchr(p, '\n');
        if (p) {
            ++p;
        }
    }
    return n;
}
static size_t test_drows_read(const char *path, char *text, size_t cap) {
    FILE *f = fopen(path, "rb");
    assert(f);
    const size_t got = fread(text, 1, cap - 1, f);
    fclose(f);
    text[got] = 0;
    return got;
}

static void test_drows_events(const char *path, char *text) {
    char out[256];
    /* the event ring wrapped (three rings' worth): the newest DROWS_EVENT_ROWS, oldest first */
    event_order_rows_armed = 1;
    const LONG64 events = 3 * (LONG64)EVENT_ORDER_ROWS + 17;
    for (LONG64 i = 0; i < events; i++) {
        event_order_row_t *r = &event_order_ring[(uint64_t)i % EVENT_ORDER_ROWS];
        memset(r, 0, sizeof(*r));
        r->id = 0x1000 + (uint64_t)i;
        r->tick = (uint32_t)(i / 50);
        r->klass = 0;
        r->source_type = 0x2b19700u;
        r->event_type = 0x2a00000u;
        r->due = (uint64_t)i;
    }
    event_order_row_cursor = events;
    stats.issued = 4242;
    assert(drows_dump("event", path, out, sizeof(out)) && strstr(out, "ok=1 "));
    size_t got = test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
    char head[160];
    snprintf(head, sizeof(head), "EVENT_RING_1 tick=4242 rows=%lld from=%lld\n", (long long)events,
             (long long)(events - DROWS_EVENT_ROWS));
    assert(!strncmp(text, head, strlen(head)) && got < DROWS_MAX_BYTES);
    assert(test_drows_lines(text, "ROW index=") == DROWS_EVENT_ROWS &&
           strstr(text, "\nEND rows=10000 evicted=0 cut=0\n"));
    char want[64];
    snprintf(want, sizeof(want), "\nROW index=%lld pass=", (long long)(events - DROWS_EVENT_ROWS));
    assert(strstr(text, want));
    snprintf(want, sizeof(want), "\nROW index=%lld pass=", (long long)(events - 1));
    assert(strstr(text, want));
    snprintf(want, sizeof(want), "\nROW index=%lld pass=", (long long)(events - DROWS_EVENT_ROWS - 1));
    assert(!strstr(text, want));
    snprintf(want, sizeof(want), " source=saved:%016llx ", (unsigned long long)(0x1000 + events - 1));
    assert(strstr(text, want));
    /* a short ring: every row from index 0 */
    event_order_row_cursor = 5;
    assert(drows_dump("event", path, out, sizeof(out)));
    test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
    assert(test_drows_lines(text, "ROW index=") == 5 &&
           strstr(text, "EVENT_RING_1 tick=4242 rows=5 from=0\n") && strstr(text, "\nEND rows=5 "));
}

static void test_drows_views(const char *path, char *text) {
    char out[256];
    size_t got;
    char want[64];
    /* the view ring wrapped: its whole ring, the evicted range skipped */
    view_rows_armed = 1;
    const LONG64 views = VIEW_ROW_RING + 300;
    for (LONG64 i = 0; i < views; i++) {
        view_row_t *r = &view_points_rows.ring[(uint64_t)i % VIEW_ROW_RING];
        memset(r, 0, sizeof(*r));
        r->tick = (uint64_t)i;
        r->key = 0x5e121;
        r->level = 7;
        r->trigger = 0x3d6fbd;
    }
    view_points_rows.count = views;
    assert(drows_dump("view", path, out, sizeof(out)));
    got = test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
    assert(got < DROWS_MAX_BYTES && test_drows_lines(text, "ROW index=") == VIEW_ROW_RING &&
           strstr(text, "key=000000000005e121"));
    snprintf(want, sizeof(want), "\nROW index=%lld tick=", (long long)(views - VIEW_ROW_RING));
    assert(strstr(text, want));
}

static void test_drows_scripts(const char *path, char *text) {
    char out[256];
    size_t got;
    /* Script draw rows reuse the existing ring. Keep the newest entries, even after a full wrap.
     * An explicit script census takes priority. A late arm cannot mix modes. */
    {
        const int armed = script_rng_armed, rows = script_rng_rows, ring = script_rng_draw_ring;
        const unsigned mask = script_rng_mask, options = script_rng_options, active = stats.active;
        const LONG64 cursor = script_rng_cursor;
        script_rng_draw_ring = 0;
        assert(!drows_dump("script-old", path, out, sizeof(out)) && strstr(out, "refused=not_armed"));
        script_rng_armed = 1;
        script_rng_mask = SCRIPT_RNG_AI;
        script_rng_options = 0;
        stats.active = 1;
        assert(!drows_dump("script", path, out, sizeof(out)) && strstr(out, "refused=not_armed"));
        script_rng_rows = 0;
        assert(!drows_script_arm());
        stats.issued = 0;
        script_rng_rows = 1;
        assert(!drows_script_arm());
        script_rng_rows = 0;
        script_rng_mask = SCRIPT_RNG_MD;
        assert(!drows_script_arm());
        script_rng_mask = SCRIPT_RNG_AI;
        assert(drows_script_arm() && drows_script_arm());
        stats.issued = 34010;
        const LONG64 count = SCRIPT_RNG_RING + 17;
        for (LONG64 i = count - DROWS_SCRIPT_ROWS; i < count; i++) {
            script_rng_row_t *r = &script_rng_ring[(uint64_t)i % SCRIPT_RNG_RING];
            memset(r, 0xff, sizeof(*r));
            memset(r->name, 's', sizeof(r->name));
            r->draws = UINT32_MAX - 1;
        }
        script_rng_row_t *last = &script_rng_ring[16];
        last->tick = 33974;
        last->owner = 0x7e6dc;
        last->detail = 0xd3;
        last->draws = 39;
        last->seed = 0x8e01ce207c9b172fULL;
        strcpy(last->name, "trade.find.free");
        script_rng_cursor = count;
        assert(drows_dump("script", path, out, sizeof(out)) && strstr(out, "ok=1 "));
        got = test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
        assert(got < DROWS_MAX_BYTES && test_drows_lines(text, "ROW index=") == DROWS_SCRIPT_ROWS &&
               strstr(text, "SCRIPT_RING_1 tick=34010 ") && strstr(text, " tick=33974 ") &&
               strstr(text, " owner=000000000007e6dc ") && strstr(text, " seed=8e01ce207c9b172f ") &&
               strstr(text, " draws=39 name=trade.find.free ") && strstr(text, " evicted=0 cut=0\n"));
        /* The turns before those 4,096: short rows up to the one before the first full row, and with
         * the longest of all rows the oldest are left out, not the newest. */
        const LONG64 end = count - DROWS_SCRIPT_ROWS;
        for (LONG64 i = count - SCRIPT_RNG_RING; i < end; i++) {
            script_rng_row_t *r = &script_rng_ring[(uint64_t)i % SCRIPT_RNG_RING];
            memset(r, 0, sizeof(*r));
            r->tick = 33000u + (unsigned)(i & 0xff);
            r->owner = 0x7e6dc;
            r->detail = 0x159;
            r->ordinal = 1;
            r->draws = 2;
            strcpy(r->name, "move.generic");
        }
        script_rng_row_t *before = &script_rng_ring[(uint64_t)(end - 1) % SCRIPT_RNG_RING];
        before->tick = 33973;
        before->draws = UINT32_MAX;
        assert(drows_dump("script-old", path, out, sizeof(out)) && strstr(out, "ok=1 "));
        got = test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
        assert(got < DROWS_MAX_BYTES && test_drows_lines(text, "ROW ") == DROWS_SCRIPT_OLD_ROWS &&
               strstr(text, "SCRIPT_OLD_RING_1 tick=34010 ") &&
               strstr(text, " 7e6dc 159 1 2 move.generic\n") &&
               strstr(text, "ROW 33973 7e6dc 159 1 -1 move.generic\nEND ") &&
               strstr(text, " evicted=0 cut=0\n"));
        for (LONG64 i = count - SCRIPT_RNG_RING; i < end; i++) {
            script_rng_row_t *r = &script_rng_ring[(uint64_t)i % SCRIPT_RNG_RING];
            memset(r, 0xff, sizeof(*r));
            memset(r->name, 's', sizeof(r->name));
            r->draws = UINT32_MAX - 1;
        }
        before->tick = 33973;
        assert(drows_dump("script-old", path, out, sizeof(out)) && strstr(out, "ok=1 "));
        got = test_drows_read(path, text, DROWS_MAX_BYTES + 4096);
        assert(got < DROWS_MAX_BYTES && test_drows_lines(text, "ROW ") > 0 &&
               test_drows_lines(text, "ROW ") < DROWS_SCRIPT_OLD_ROWS && strstr(text, "\nROW 33973 ") &&
               strstr(text, " evicted=0 cut=0\n"));
        /* fewer turns than the full rows take: nothing is older */
        script_rng_cursor = 10;
        assert(drows_dump("script-old", path, out, sizeof(out)) && strstr(out, "ok=1 rows=0 "));
        script_rng_cursor = cursor;
        script_rng_armed = armed;
        script_rng_rows = rows;
        script_rng_draw_ring = ring;
        script_rng_mask = mask;
        script_rng_options = options;
        stats.active = active;
    }
}

static void test_drows_arm(LONG kept_armed) {
    /* the event ring's arm: only before the first step on the frame thread with the order installed;
     * no tick limit */
    {
        const LONG a = event_order_armed;
        const int inst = event_order_installed;
        const uint32_t act = stats.active;
        const int bm = boot_mode;
        const unsigned bp = boot_phase;
        event_order_rows_armed = 0;
        event_order_armed = 1;
        event_order_installed = 1;
        stats.active = 1;
        boot_mode = 1;
        boot_phase = 0;
        stats.issued = 0;
        assert(event_order_rows_ring() && event_order_rows_armed && event_order_rows_ticks == 0xffffffffu &&
               event_order_rows_ring());
        assert(!event_order_rows_arm_from(3, 0)); /* a window arm after the ring: refused (not the same) */
        event_order_rows_armed = 0;
        stats.issued = 1;
        assert(!event_order_rows_ring());
        event_order_rows_armed = kept_armed;
        event_order_rows_ticks = 0;
        event_order_armed = a;
        event_order_installed = inst;
        stats.active = act;
        boot_mode = bm;
        boot_phase = bp;
    }
}

static void test_desync_rings(void) {
    const DWORD saved_ui = ui_thread;
    const uint64_t saved_issued = stats.issued;
    ui_thread = GetCurrentThreadId();
    char tmp[MAX_PATH];
    DWORD n = GetTempPathA(sizeof(tmp), tmp);
    assert(n > 0 && n < sizeof(tmp) - 48);
    char path[MAX_PATH];
    snprintf(path, sizeof(path), "%sx4lan-rings-test-%lu.txt", tmp, (unsigned long)GetCurrentProcessId());
    static char text[DROWS_MAX_BYTES + 4096];
    char out[256];
    /* not armed: refused, no file */
    const LONG kept_armed = event_order_rows_armed;
    const int kept_view = view_rows_armed;
    event_order_rows_armed = 0;
    view_rows_armed = 0;
    assert(!drows_dump("event", path, out, sizeof(out)) && strstr(out, "refused=not_armed"));
    assert(!drows_dump("view", path, out, sizeof(out)) && strstr(out, "refused=not_armed"));
    assert(!drows_dump("other", path, out, sizeof(out)) && strstr(out, "refused=kind"));
    test_drows_events(path, text);
    test_drows_views(path, text);
    test_drows_scripts(path, text);
    /* an empty ring: the header and END only (every dump stays under DROWS_MAX_BYTES: checked above
     * at full rings) */
    {
        char big[64];
        snprintf(big, sizeof(big), "%sx4lan-rings-big-%lu.txt", tmp, (unsigned long)GetCurrentProcessId());
        assert(drows_write("EVENT", event_order_row, (LONG64)0, 10, big, out, sizeof(out)) &&
               strstr(out, "rows=0 "));
        remove(big);
    }
    /* another thread: refused */
    ui_thread = saved_ui == GetCurrentThreadId() ? saved_ui + 1 : saved_ui;
    assert(!drows_dump("view", path, out, sizeof(out)) && strstr(out, "refused=thread"));
    ui_thread = GetCurrentThreadId();
    remove(path);
    memset(event_order_ring, 0, sizeof(event_order_ring));
    event_order_row_cursor = 0;
    memset(view_points_rows.ring, 0, sizeof(view_points_rows.ring));
    view_points_rows.count = 0;
    event_order_rows_armed = kept_armed;
    view_rows_armed = kept_view;
    drows.dumps = drows.failures = 0;
    test_drows_arm(kept_armed);
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    puts("desync rings: event, view and AI script rings, newest rows kept, wrap, bound, refusals, "
         "ring arm PASS");
}
