/* Only arm after checking every call and the entry bytes. The overlap and restore
 * paths share the original bytes even when an external change disables recording. */
static int dring_site_native(unsigned i) {   /* e8 + rel32 reaching ApplyDamage in the running image */
    const unsigned char *at = X4P(dring_sites[i].site);
    int32_t d;
    if (at[0] != 0xe8) {
        return 0;
    }
    memcpy(&d, at + 1, 4);
    return at + 5 + d == X4P(DRING_NATIVE);
}
static unsigned char *dring_alloc(void) {
    const uintptr_t base = (uintptr_t)(X4P(dring_sites[0].site)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? base - distance : base + distance),
                                            DRING_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reachable = 1;
            for (unsigned i = 0; i < DRING_POINTS; i++) {
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(dring_point(i)) + 5);
                if (d <= INT32_MIN + 0x10000 || d >= INT32_MAX - 0x10000) {
                    reachable = 0;
                }
            }
            if (reachable) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}

static int dring_sites_clear(void) {
    int clear = 1;
    for (unsigned t = 0; t < pmath_frozen_count && clear; t++) {
        CONTEXT c;
        memset(&c, 0, sizeof(c));
        c.ContextFlags = CONTEXT_CONTROL;
        if (!GetThreadContext(pmath_frozen[t], &c)) {
            clear = 0;
            break;
        }
        for (unsigned i = 0; i < DRING_POINTS; i++) {
            const uintptr_t at = (uintptr_t)X4P(dring_point(i));
            if (c.Rip > at && c.Rip < at + 5) {
                clear = 0;
            }
        }
    }
    return clear;
}

/* Switch all sites together after checking the original and replacement bytes. */
static int dring_switch(unsigned char from[][5], unsigned char to[][5]) {
    for (unsigned attempt = 0; attempt < 200; attempt++) {
        if (!pmath_freeze()) {
            return 0;
        }
        if (!dring_sites_clear()) {
            pmath_thaw();
            ++dring_busy;
            Sleep(1);
            continue;
        }
        int ok = 1;
        unsigned char moved[DRING_POINTS] = {0};
        for (unsigned i = 0; i < DRING_POINTS; i++) {
            if (memcmp(X4P(dring_point(i)), from[i], 5) && memcmp(X4P(dring_point(i)), to[i], 5)) {
                ok = 0;
            }
        }
        for (unsigned i = 0; ok && i < DRING_POINTS; i++) {
            unsigned char *at = X4P(dring_point(i));
            DWORD old, ignored;
            if (memcmp(at, from[i], 5)) {
                continue;
            }
            moved[i] = 1;
            if (!VirtualProtect(at, 5, PAGE_EXECUTE_READWRITE, &old)) {
                ok = 0;
                break;
            }
            memcpy(at, to[i], 5);
            VirtualProtect(at, 5, old, &ignored);
            FlushInstructionCache(GetCurrentProcess(), at, 5);
        }
        if (!ok) {
            for (unsigned i = 0; i < DRING_POINTS; i++) {
                if (moved[i] && !memcmp(X4P(dring_point(i)), to[i], 5)) {   /* back: all or none */
                    unsigned char *at = X4P(dring_point(i));
                    DWORD old, ignored;
                    if (VirtualProtect(at, 5, PAGE_EXECUTE_READWRITE, &old)) {
                        memcpy(at, from[i], 5);
                        VirtualProtect(at, 5, old, &ignored);
                        FlushInstructionCache(GetCurrentProcess(), at, 5);
                    }
                }
            }
        }
        pmath_thaw();
        return ok;
    }
    return 0;
}

static int dring_prepare_page(void) {
    if (!dring_page && !(dring_page = dring_alloc())) {
        dring_stage = "page";
        return 0;
    }
    DWORD old;
    if (!VirtualProtect(dring_page, DRING_PAGE, PAGE_READWRITE, &old)) {
        dring_stage = "page";
        return 0;
    }
    memset(dring_page, 0xcc, 0x40);
    dring_page[0] = 0xff;
    dring_page[1] = 0x25;
    memset(dring_page + 2, 0, 4);   /* jmp [rip+0] -> the word behind it */
    {
        void *target = (void *)dring_call_entry;
        memcpy(dring_page + 6, &target, 8);
    }
    memset(dring_page + KRING_STUB, 0xcc, 0x40);
    dring_page[KRING_STUB] = 0xff;
    dring_page[KRING_STUB + 1] = 0x25;
    memset(dring_page + KRING_STUB + 2, 0, 4);   /* jmp [rip+0] -> dring_kill_hook */
    {
        void *target = (void *)dring_kill_hook;
        memcpy(dring_page + KRING_STUB + 6, &target, 8);
    }
    {
        unsigned char *t = dring_page + KRING_TRAMPOLINE;
        const void *back = X4P(KRING_NATIVE) + KRING_HEAD;   /* X4's first instruction, back */
        memcpy(t, kring_head, KRING_HEAD);
        t += KRING_HEAD;
        t[0] = 0xff;
        t[1] = 0x25;
        memset(t + 2, 0, 4);
        memcpy(t + 6, &back, 8);
    }
    if (!VirtualProtect(dring_page, DRING_PAGE, PAGE_EXECUTE_READ, &old)) {
        dring_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), dring_page, DRING_PAGE);
    return 1;
}

static void dring_prepare_sites(void) {
    if (!dring_native) {
        dring_native = (dring_fn)(void *)(X4P(DRING_NATIVE));
    }
    for (unsigned i = 0; i < DRING_SITES; i++) {
        unsigned char *at = X4P(dring_sites[i].site);
        const int32_t d = (int32_t)(dring_page - (at + 5));
        memcpy(dring_original[i], at, 5);
        dring_patched[i][0] = 0xe8;
        memcpy(dring_patched[i] + 1, &d, 4);
        dring_return[i] = at + 5;
    }
    {
        unsigned char *at = X4P(KRING_NATIVE);
        const int32_t d = (int32_t)(dring_page + KRING_STUB - (at + 5));
        memcpy(dring_original[DRING_SITES], at, 5);
        dring_patched[DRING_SITES][0] = 0xe9;
        memcpy(dring_patched[DRING_SITES] + 1, &d, 4);
    }
}

static int dring_validate_sites(void) {
    for (unsigned i = 0; i < DRING_SITES; i++) {
        if (!dring_site_native(i)) {
            pin_failed_rva = dring_sites[i].site;
            dring_stage = "pins";
            return 0;
        }
    }
    if (memcmp(X4P(KRING_NATIVE), kring_head, KRING_HEAD)) {
        pin_failed_rva = KRING_NATIVE;
        dring_stage = "pins";
        return 0;
    }
    return 1;
}

/* gate.damage_ring(path): UI thread, a session running; path = the dump file (UTF-8). */
static int dring_arm(const char *path) {
    if (dring_installed) {
        return 1;
    }
    if (!stats.active || !image || GetCurrentThreadId() != ui_thread) {
        dring_stage = "state";
        return 0;
    }
    if (!path || !*path ||
        MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, dring_path, MAX_PATH) <= 1) {
        dring_path[0] = 0;
        dring_stage = "path";
        return 0;
    }
    DeleteFileW(dring_path);   /* an earlier game's dump in this profile: never sent as this game's */
    {   /* and its siblings, the desync rings' dumps (lockstep_desync_rings.h) */
        static const WCHAR *const siblings[] = {L"x4lan-event-ring.txt", L"x4lan-view-ring.txt",
                                                L"x4lan-script-ring.txt", L"x4lan-script-old-ring.txt",
                                                L"x4lan-timer-ring.txt"};
        WCHAR other[MAX_PATH];
        const WCHAR *slash = wcsrchr(dring_path, L'/'), *back = wcsrchr(dring_path, L'\\');
        if (back > slash) {
            slash = back;
        }
        const size_t dir = slash ? (size_t)(slash - dring_path) + 1 : 0;
        for (unsigned i = 0; i < sizeof(siblings) / sizeof(*siblings); i++) {
            if (dir + wcslen(siblings[i]) < MAX_PATH) {
                memcpy(other, dring_path, dir * sizeof(WCHAR));
                wcscpy(other + dir, siblings[i]);
                DeleteFileW(other);
            }
        }
    }
    if (!dring_validate_sites()) {
        return 0;
    }
    if (!dring_prepare_page()) {
        return 0;
    }
    dring_prepare_sites();
    dring_failures = 0;
    dring_restored = 0;
    InterlockedExchange(&dring_live, 1);
    InterlockedExchange(&dring_any, 1);
    if (!dring_switch(dring_original, dring_patched)) {
        InterlockedExchange(&dring_any, 0);
        dring_stage = "busy";
        return 0;
    }
    dring_installed = dring_intact = 1;
    dring_stage = "armed";
    return 1;
}
/* Every gate tick: a site that is no longer ours is counted once; its calls are whoever's they are. */
static void dring_check(void) {
    if (!dring_installed || !dring_intact) {
        return;
    }
    for (unsigned i = 0; i < DRING_POINTS; i++) {
        if (memcmp(X4P(dring_point(i)), dring_patched[i], 5)) {
            dring_intact = 0;
            dring_stage = "site_changed";
            ++dring_failures;
            return;
        }
    }
}
/* The stop: X4's calls back. The page stays: a thread may stand in the stub or in the hook. */
static void dring_restore(void) {
    if (!dring_installed) {
        return;
    }
    InterlockedExchange(&dring_live, 0);
    for (unsigned i = 0; i < DRING_POINTS; i++) {
        if (memcmp(X4P(dring_point(i)), dring_patched[i], 5) &&
            memcmp(X4P(dring_point(i)), dring_original[i], 5)) {
            dring_intact = 0;
            dring_stage = "restore_foreign";
            return;
        }
    }
    if (!dring_switch(dring_patched, dring_original)) {
        dring_stage = "restore_busy";
        return;
    }
    InterlockedExchange(&dring_any, 0);
    dring_installed = 0;
    dring_restored = 1;
    dring_stage = "restored";
}
