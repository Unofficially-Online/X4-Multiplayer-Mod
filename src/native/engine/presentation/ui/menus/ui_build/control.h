/* UI build, part: the UIBUILD_1 receipt, the refusals and the UI_BUILD_STATUS row; arming. */

/* ---- Rows ---- */

/* The receipt UIBUILD_1:tick:batches:hash, with :C<the construction ID counter> while it is kept. */
static int uibuild_frame_text(uint64_t tick, char *out, size_t capacity) {
    int n = snprintf(out, capacity, "UIBUILD_1:%llu:%u:%016llx", (unsigned long long)tick,
                     uibuild_frame_tick == tick ? uibuild_frame_batches : 0u,
                     (unsigned long long)(uibuild_frame_tick == tick ? uibuild_frame_hash : 0));
    if (n > 0 && (size_t)n < capacity && uicons_cid_on) {
        n += snprintf(out + n, capacity - (size_t)n, ":C%llx", (unsigned long long)*uicons_cid_counter());
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* The refusals since the last call: "tick:what:why,...". */
static int uibuild_refusals_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    while (uibuild_ring_tail != uibuild_ring_head) {
        const uibuild_refusal *r = &uibuild_ring[uibuild_ring_tail % UIBUILD_RING];
        int more = snprintf(out + n, capacity - (size_t)n, "%s%llu:%s:%s", n ? "," : "",
                            (unsigned long long)r->tick, r->what, r->why);
        if (more < 0 || (size_t)more >= capacity - (size_t)n) {
            break;
        }
        n += more;
        ++uibuild_ring_tail;
    }
    return n;
}
/* The UI_BUILD_STATUS row. */
static int uibuild_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "ui_build", uibuild_armed ? "armed" : "off");
    status_hex(&row, "families", uirep_families & UIBUILD_FAMILIES);
    status_int(&row, "factions", uibuild_factions);
    status_uint(&row, "claims", UIBUILD_CLAIMS);
    status_i64(&row, "captured", uibuild_captured);
    status_i64(&row, "checks", uibuild_checks);
    status_i64(&row, "refused", uibuild_refused);
    status_key(&row, "out");
    status_append_i64(&row, uibuild_batches_out);
    status_append_text(&row, "/");
    status_append_i64(&row, uibuild_parts_out);
    status_i64(&row, "dropped", uibuild_dropped);
    status_uint(&row, "open", uibuild_open_records);
    status_key(&row, "in");
    status_append_i64(&row, uibuild_batches_in);
    status_append_text(&row, "/");
    status_append_i64(&row, uibuild_parts_in);
    status_i64(&row, "torn", uibuild_torn);
    status_i64(&row, "ran", uibuild_records_ran);
    status_i64(&row, "skipped", uibuild_records_skipped);
    status_i64(&row, "lua", uibuild_lua_records);
    status_key(&row, "plan");
    status_append_i64(&row, uicons_captured);
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_refused);
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_ran);
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_valid);
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_skipped);
    status_text(&row, "why", uicons_last_why);
    status_key(&row, "cid");
    status_append_text(&row, uicons_cid_on ? "kept" : "off");
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_cid_rewinds);
    status_append_text(&row, "/");
    status_append_i64(&row, uicons_cid_rewound);
    status_key(&row, "long");
    status_append_i64(&row, uibuild_stream.enabled);
    status_append_text(&row, "/");
    status_append_i64(&row, uibuild_stream.dropped);
    status_append_text(&row, "/");
    status_append_i64(&row, uibuild_stream.pairs);
    status_counted(&row, x4plot_text(status_at(&row), (unsigned)status_room(&row)));
    return status_end(&row);
}

/* ---- Arming: Lua, after gate.ui_replay and gate.ui_guard, before the first tick ---- */

/* The reason arming refused. */
static int uibuild_refuse(const char *why) {
    uibuild_arm_why = why;
    return 0;
}
/* 1 when the plot functions are the pinned ones. */
static int uibuild_pins(void) {
    for (unsigned i = 0; i < UIBUILD_PINS; i++) {
        if (!hash_ok(X4P(uibuild_pin_table[i].rva), uibuild_pin_table[i].size, uibuild_pin_table[i].sha)) {
            pin_failed_rva = uibuild_pin_table[i].rva;
            return 0;
        }
    }
    return uibuild_plot_pins();
}
static void uibuild_reset_batches(void) {
    uibuild_reset_open();
    x4plot_forget();
    uibuild_seq = 0;
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    uibuild_ring_head = uibuild_ring_tail = 0;
    uibuild_frame_tick = 0;
    uibuild_sales()->count = 0;
    uibuild_frame_batches = 0;
    uibuild_frame_hash = 0;
    uibuild_captured = uibuild_refused = uibuild_batches_out = uibuild_parts_out = uibuild_dropped =
            uibuild_parts_in = uibuild_torn = 0;
    uibuild_batches_in = uibuild_records_ran = uibuild_records_skipped = uibuild_lua_records =
            uibuild_checks = 0;
    uibuild_stream.dropped = 0;
    uibuild_stream.sent_parts = uibuild_stream.sent_seq = 0;
    uibuild_stream.sent_new = uibuild_stream.sent_bytes = 0;
    uibuild_stream.part_tick = 0;
}
/* The claims found in the guard's table and claimed, the counters reset. */
static int uibuild_arm_using(int factions) {
    if (uibuild_armed) {
        return uibuild_factions == (factions != 0) ? 1 : uibuild_refuse("rerun");
    }
    if (!uirep_armed || !(uirep_families & UIBUILD_FAMILIES)) {
        return uibuild_refuse("needs_family");
    }
    if (!uiguard_armed) {
        return uibuild_refuse("needs_ui_guard");
    }
    if (uiguard_installed) {
        return uibuild_refuse("after_install");
    }
    static char missing[64];
    for (unsigned c = 0; c < UIBUILD_CLAIMS; c++) {
        unsigned found = UIGUARD_MAX;
        for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
            if (uiguard_tab[i].kind == UIGUARD_FFI && !strcmp(uiguard_tab[i].name, uibuild_claims[c].name)) {
                found = i;
            }
        }
        if (found == UIGUARD_MAX) {
            snprintf(missing, sizeof(missing), "claim:%s", uibuild_claims[c].name);
            return uibuild_refuse(missing);
        }
        uibuild_guard_of[c] = (unsigned short)found;
    }
    memset(uibuild_claim_at, 0, sizeof(uibuild_claim_at));
    uiguard_unclaim(uibuild_claim_decide);
    for (unsigned c = 0; c < UIBUILD_CLAIMS; c++) {
        if (uirep_families & uibuild_claims[c].family) {
            /* Another family's entry: the arming fails, nothing claimed. */
            if (!uiguard_claim(uibuild_guard_of[c], uibuild_claim_decide)) {
                uiguard_unclaim(uibuild_claim_decide);
                memset(uibuild_claim_at, 0, sizeof(uibuild_claim_at));
                snprintf(missing, sizeof(missing), "%s:%s", uiguard_claim_why, uibuild_claims[c].name);
                return uibuild_refuse(missing);
            }
            uibuild_claim_at[uibuild_guard_of[c]] = &uibuild_claims[c];
        }
    }
    uibuild_factions = factions != 0;
    uibuild_reset_batches();
    uicons_reset();
    uicons_cid_on = (uirep_families & UIREP_FAMILY_BUILD) && uicons_ready;
    uibuild_arm_why = "-";
    uibuild_armed = 1;
    return 1;
}
/* Slot k's faction ID, "id1,id2,..." in slot order (letters, digits, '_'): 1, or 0 when malformed (nothing
 * kept). */
static int uibuild_faction_ids(const char *csv) {
    memset(uibuild_faction_id, 0, sizeof(uibuild_faction_id));
    for (unsigned slot = 0; csv && *csv && slot < PILOT_SLOTS; slot++) {
        const char *end = strchr(csv, ',');
        size_t n = end ? (size_t)(end - csv) : strlen(csv);
        if (n > UIBUILD_FACTION_ID) {
            memset(uibuild_faction_id, 0, sizeof(uibuild_faction_id));
            return 0;
        }
        for (size_t i = 0; i < n; i++) {
            char ch = csv[i];
            if (!((ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= '0' && ch <= '9') ||
                  ch == '_')) {
                memset(uibuild_faction_id, 0, sizeof(uibuild_faction_id));
                return 0;
            }
        }
        memcpy(uibuild_faction_id[slot], csv, n);
        uibuild_faction_id[slot][n] = 0;
        if (!end) {
            break;
        }
        csv = end + 1;
    }
    return 1;
}
/* gate.ui_build(factions): the pins checked and X4's functions bound, then the arming above. */
static int uibuild_arm(int factions) {
    if (uibuild_armed) {
        int ok = uibuild_arm_using(factions);
        if (ok && (uirep_families & UIREP_FAMILY_BUILD) && !uibuild_plot_install()) {
            return uibuild_refuse("plot_hook");
        }
        return ok;
    }
    if (stats.issued) {
        return uibuild_refuse("after_first_tick");
    }
    if (GetCurrentThreadId() != ui_thread) {
        return uibuild_refuse("thread");
    }
    if ((uirep_families & UIREP_FAMILY_BUILD) && !uibuild_pins()) {
        static char pin_why[32];
        snprintf(pin_why, sizeof(pin_why), "pins_ui_build:%x", pin_failed_rva);
        return uibuild_refuse(pin_why);
    }
    /* the station plan commit: every function it calls or mirrors, the layouts it reads
     * (presentation/ui/menus/ui_construct.h) */
    if ((uirep_families & UIREP_FAMILY_BUILD) && !uicons_pins()) {
        static char pin_why[40];
        snprintf(pin_why, sizeof(pin_why), "pins_ui_construct:%x", pin_failed_rva);
        return uibuild_refuse(pin_why);
    }
    uibuild_fn.entry = NULL;
    uibuild_fn.plot_size = (uibuild_coord_fn)(void *)(X4P(UIBUILD_PLOT_SIZE));
    uibuild_fn.plot_center = (uibuild_coord_fn)(void *)(X4P(UIBUILD_PLOT_CENTER));
    if (uirep_families & UIREP_FAMILY_BUILD) {
        uicons_bind_image();
        uicons_ready = 1;
    }
    int ok = uibuild_arm_using(factions);
    if (ok && (uirep_families & UIREP_FAMILY_BUILD) && !uibuild_plot_install()) {
        uibuild_armed = 0;
        return uibuild_refuse("plot_hook");
    }
    return ok;
}
