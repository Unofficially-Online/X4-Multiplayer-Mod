static unsigned char *rwarm_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(RWARM_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), RWARM_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t d = (intptr_t)p - (intptr_t)(X4P(RWARM_SITE) + 5);
            if (d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The scan's vector in the running build: where the scan's load before the loop reads it. */
static void **rwarm_vector_at(void) {
    const unsigned char *const field = X4P(RWARM_VECTOR_LOAD);
    int32_t rel;
    memcpy(&rel, field, 4);
    return (void **)(field + 4 + rel);
}
/* The maker's code (its bucket layout) and the scan's code around the call, as they were read. */
static int rwarm_pinned(void) {
    return hash_ok(X4P(RWARM_MAKER), 555, RWARM_MAKER_SHA) &&
           hash_ok(X4P(GWIDE_SCAN), GWIDE_SITE - GWIDE_SCAN, GWIDE_HEAD_SHA);
}
static int rwarm_arm(void) {
    if (rwarm_installed) {
        if (!rwarm_failures) {
            InterlockedExchange(&rwarm_mode, 1);
        }
        return 1;
    }
    if (!stats.active || !image || GetCurrentThreadId() != ui_thread) {
        rwarm_stage = "state";
        return 0;
    }
    int32_t rel = (int32_t)((intptr_t)(X4P(RWARM_MAKER)) - (intptr_t)(X4P(RWARM_SITE) + 5));
    rwarm_original[0] = 0xe8;
    memcpy(rwarm_original + 1, &rel, 4);
    if (memcmp(X4P(RWARM_SITE), rwarm_original, 5) || !rwarm_pinned()) {
        pin_failed_rva = RWARM_SITE;
        rwarm_stage = "pins";
        return 0;
    }
    DWORD old;
    if (!rwarm_page && !(rwarm_page = rwarm_alloc_page())) {
        rwarm_stage = "page";
        return 0;
    }
    if (!VirtualProtect(rwarm_page, RWARM_PAGE, PAGE_READWRITE, &old)) {
        rwarm_stage = "page";
        return 0;
    }
    void *entry = (void *)rwarm_entry;
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};   /* jmp [rip]: no frame of its own */
    memset(rwarm_page, 0xcc, 0x40);
    memcpy(rwarm_page, jump, 6);
    memcpy(rwarm_page + 6, &entry, 8);
    if (!VirtualProtect(rwarm_page, RWARM_PAGE, PAGE_EXECUTE_READ, &old)) {
        rwarm_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), rwarm_page, 0x40);
    rel = (int32_t)((intptr_t)rwarm_page - (intptr_t)(X4P(RWARM_SITE) + 5));
    rwarm_patched[0] = 0xe8;
    memcpy(rwarm_patched + 1, &rel, 4);
    rwarm_failures = 0;
    rwarm_restored = 0;
    rwarm_next = rwarm_last = rwarm_to = 0;
    rwarm_cache_len = 0;
    rwarm_vector = rwarm_vector_at();
    InterlockedExchange(&rwarm_mode, 1);
    InterlockedExchange(&rwarm_any, 1);
    if (!view_cas_bytes(RWARM_SITE, rwarm_original, rwarm_patched, 5)) {
        InterlockedExchange(&rwarm_any, 0);
        rwarm_stage = "cas";
        return 0;
    }
    rwarm_installed = rwarm_intact = 1;
    rwarm_stage = "armed";
    return 1;
}
/* Every gate tick: a site that is no longer ours is counted once. */
static void rwarm_check(void) {
    if (!rwarm_installed || !rwarm_intact || !memcmp(X4P(RWARM_SITE), rwarm_patched, 5)) {
        return;
    }
    rwarm_intact = 0;
    rwarm_stage = "site_changed";
    ++rwarm_failures;
}
/* The stop: X4's call back; the page stays (the radar thread may be in the module). */
static void rwarm_restore(void) {
    if (!rwarm_installed) {
        return;
    }
    InterlockedExchange(&rwarm_mode, 0);
    if (memcmp(X4P(RWARM_SITE), rwarm_original, 5) &&
        !view_cas_bytes(RWARM_SITE, rwarm_patched, rwarm_original, 5)) {
        rwarm_stage = "restore_foreign";
        rwarm_intact = 0;
        return;
    }
    InterlockedExchange(&rwarm_any, 0);
    rwarm_installed = 0;
    rwarm_restored = 1;
    rwarm_stage = "restored";
}
