/* Gravidar shadow, part: install, restore, ownership and the status tail. */

/* gravidar_overlap_arm('shadow'): before the first admitted frame, on the frame thread, with the Gravidar
 * hooks in. */
static int gshadow_install(void) {
    if (gshadow_installed) {
        return 1;
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        gshadow_stage = "late_or_thread";
        return 0;
    }
    if (!gravidar_unit_installed) {
        gshadow_stage = "needs_gravidar";
        return 0;
    }
    if (gshadow_sites_state() != 0) {
        gshadow_stage = "site";
        return 0;
    }
    if (!gshadow_pinned() || !gshadow_vtable_ok()) {
        gshadow_stage = "pins";
        return 0;
    }
    if (!gshadow_table) {
        gshadow_table = VirtualAlloc(NULL, GSHADOW_BUCKETS * sizeof(gshadow_bucket), MEM_RESERVE | MEM_COMMIT,
                                     PAGE_READWRITE);
    }
    if (!gshadow_page) {
        gshadow_page = gshadow_alloc_near();
    }
    if (!gshadow_table || !gshadow_page) {
        gshadow_stage = "memory";
        return 0;
    }
    if (!gshadow_write_page() || !gshadow_unwind()) {
        gshadow_stage = "stub";
        return 0;
    }
    gshadow_original = gshadow_entry_next = (gshadow_lookup_fn)(void *)(gshadow_page + GSHADOW_TRAMPOLINE);
    gshadow_active_vt = X4P(GSHADOW_ACTIVE_VT);
    gshadow_read_at = X4P(GSHADOW_READ_SITE);
    gshadow_create_at = X4P(GSHADOW_CREATE_SITE);
    gshadow_entry_at = X4P(GSHADOW_LOOKUP);
    /* NULL: the Gravidar thread's own lookups count as foreign (gthread=0). */
    if (!gshadow_gthread) {
        gshadow_gthread = gravidar_thread_slot ? gravidar_thread_slot : gravidar_find_slot();
    }
    InterlockedExchange(&gshadow_patched, 1);
    if (!gshadow_patch(1)) {
        InterlockedExchange(&gshadow_patched, 0);
        gshadow_stage = "cas";
        return 0;
    }
    gshadow_installed = 1;
    gshadow_restored = 0;
    {
        char env[2] = {0, 0};
        const DWORD n = GetEnvironmentVariableA("X4MP_GRAVIDAR_SHADOW_VERIFY", env, sizeof(env));
        InterlockedExchange(&gshadow_verify_on, (n == 1 && env[0] == '1') ? 1 : 0);
    }
    gshadow_stage = "armed";
    return 1;
}
static void gshadow_restore(void) {
    if (!gshadow_installed) {
        return;
    }
    gshadow_window_close();
    if (gshadow_sites_state() == 1 && gshadow_patch(0)) {
        gshadow_installed = 0;
        gshadow_restored = 1;
        InterlockedExchange(&gshadow_verify_on, 1);
        InterlockedExchange(&gshadow_patched, 0);
        gshadow_stage = "restored";
    }
}
static int gshadow_owned(void) {
    return !gshadow_installed || (gshadow_sites_state() == 1 && gshadow_page_ok());
}
static int gshadow_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_int(&row, "shadow", gshadow_installed);
    status_u64(&row, "windows", gshadow_windows);
    status_i64(&row, "lookups", gshadow_lookups);
    status_i64(&row, "shadowed", gshadow_shadowed);
    status_i64(&row, "cors", gshadow_cors);
    status_i64(&row, "cows", gshadow_cows);
    status_i64(&row, "replaced", gshadow_replaced);
    status_i64(&row, "pins", gshadow_pins);
    status_u64(&row, "max_entries", gshadow_max_entries);
    status_u64(&row, "max_ids", gshadow_max_ids);
    status_u64(&row, "chunks", gshadow_chunk_count);
    status_i64(&row, "shadow_failures", gshadow_failures);
    status_text(&row, "stage", gshadow_stage);
    status_i64(&row, "entry_calls", gshadow_entry_calls);
    status_i64(&row, "own", gshadow_own);
    status_int(&row, "gthread", gshadow_gthread != NULL);
    status_i64(&row, "foreign", gshadow_foreign);
    status_i64(&row, "foreign_active", gshadow_foreign_active);
    status_i64(&row, "census_full", gshadow_census_full);
    status_u64(&row, "verifies", gshadow_verifies);
    status_u64(&row, "verified", gshadow_verified);
    status_u64(&row, "gone", gshadow_verify_gone);
    status_u64(&row, "missed", gshadow_missed);
    status_hex_u64(&row, "missed_id", gshadow_missed_id);
    status_u64(&row, "verify_us", gshadow_verify_us);
    status_key(&row, "callers");
    if (!status_fits(&row)) {
        return 0;
    }
    /* the census: caller (9.00 RVA):thread class:calls:active, up to the room left */
    unsigned shown = 0;
    for (unsigned i = 0; i < GSHADOW_CENSUS; i++) {
        const LONG64 key = InterlockedCompareExchange64(&gshadow_census[i].key, 0, 0);
        if (!key) {
            continue;
        }
        const uint64_t k = (uint64_t)key - 1;
        const status_mark before = status_mark_here(&row);
        status_append_text(&row, shown ? "," : "");
        status_append_hex_u64(&row, k >> 3);
        status_append_text(&row, ":");
        status_append_text(&row, path_thread_name((unsigned)(k & 7)));
        status_append_text(&row, ":");
        status_append_i64(&row, gshadow_census[i].calls);
        status_append_text(&row, ":");
        status_append_i64(&row, gshadow_census[i].active);
        /* an entry goes in whole, with a byte to spare, or the list ends */
        if (!status_keep_whole(&row, before, 1)) {
            break;
        }
        ++shown;
    }
    if (!shown && status_has_room(&row, 1)) {
        status_append_text(&row, "-");
    }
    return status_length(&row);
}
