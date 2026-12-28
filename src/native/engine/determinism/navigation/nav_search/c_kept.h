/* Nav search, kept C part (both builds; RESHAPE CORE-REQUESTS "nav_search"): our page and its code, the two
 * counter sites and the entry (their states, the switches under the freeze), the original-byte view, the
 * pins and the ownership check. */

static void navs_code(unsigned char out[NAVS_CODE]) {
    memset(out, 0xcc, NAVS_CODE);
    const void *start = (const void *)(navs_page + NAVS_STUB_START),
               *step = (const void *)(navs_page + NAVS_STUB_STEP);
    memcpy(out + NAVS_SLOT_START, &start, 8);
    memcpy(out + NAVS_SLOT_STEP, &step, 8);
    static const unsigned char rdx_rbp[3] = {0x48, 0x89, 0xea},
                               rdx_rbx[3] = {0x48, 0x89, 0xda}; /* mov rdx,rbp / mov rdx,rbx */
    memcpy(out + NAVS_STUB_START, rdx_rbp, 3);
    spo_jump_to(out + NAVS_STUB_START + 3, (const void *)navs_start);
    memcpy(out + NAVS_STUB_STEP, rdx_rbx, 3);
    spo_jump_to(out + NAVS_STUB_STEP + 3, (const void *)navs_step);
    spo_jump_to(out + NAVS_ENTRY_STUB, (const void *)navs_hook);
    memcpy(out + NAVS_TRAMP, navs_original, 7);
    spo_jump_to(out + NAVS_TRAMP + 7, (const void *)(X4P(NAVS_RESUME)));
}
static int navs_page_ok(void) {
    unsigned char want[NAVS_CODE];
    if (!navs_page) {
        return 0;
    }
    navs_code(want);
    return !memcmp(navs_page, want, NAVS_CODE);
}
/* A counter site's disp32: X4's (to the import slot) or ours (to our slot). */
static int navs_disp(unsigned site, int ours, int32_t *out) {
    const unsigned char *target =
            ours ? navs_page + (site == NAVS_START_SITE ? NAVS_SLOT_START : NAVS_SLOT_STEP)
                 : X4P(NAVS_QPC_SLOT);
    if (ours && !navs_page) {
        return 0;
    }
    const intptr_t d = (intptr_t)target - (intptr_t)(X4P(site) + 6);
    if (d < INT32_MIN || d > INT32_MAX) {
        return 0;
    }
    *out = (int32_t)d;
    return 1;
}
static int navs_site_state(unsigned site) { /* 0 X4's, 1 ours, -1 other */
    unsigned char now[6];
    memcpy(now, (const void *)(X4P(site)), 6);
    if (now[0] != 0xff || now[1] != 0x15) {
        return -1;
    }
    int32_t d, x;
    memcpy(&d, now + 2, 4);
    if (navs_disp(site, 0, &x) && d == x) {
        return 0;
    }
    if (navs_page && navs_disp(site, 1, &x) && d == x) {
        return 1;
    }
    return -1;
}
static int navs_entry_state(void) { /* 0 X4's, 1 ours, -1 other */
    unsigned char now[7];
    memcpy(now, (const void *)(X4P(NAVS_SEARCH)), 7);
    if (!memcmp(now, navs_original, 7)) {
        return 0;
    }
    if (navs_page) {
        const intptr_t d = (intptr_t)(navs_page + NAVS_ENTRY_STUB) - (intptr_t)(X4P(NAVS_SEARCH) + 5);
        unsigned char ours[7] = {0xe9, 0, 0, 0, 0, 0xcc, 0xcc};
        const int32_t r = (int32_t)d;
        memcpy(ours + 1, &r, 4);
        if (d > INT32_MIN && d < INT32_MAX && !memcmp(now, ours, 7)) {
            return 1;
        }
    }
    return -1;
}
static int navs_entry_bytes(unsigned char out[7]) {
    const intptr_t d = (intptr_t)(navs_page + NAVS_ENTRY_STUB) - (intptr_t)(X4P(NAVS_SEARCH) + 5);
    if (!navs_page || d <= INT32_MIN || d >= INT32_MAX) {
        return 0;
    }
    const int32_t r = (int32_t)d;
    out[0] = 0xe9;
    memcpy(out + 1, &r, 4);
    out[5] = out[6] = 0xcc;
    return 1;
}
static int navs_reach(const unsigned char *page) {
    const unsigned sites[3] = {NAVS_START_SITE, NAVS_STEP_SITE, NAVS_SEARCH};
    for (unsigned i = 0; i < 3; i++) {
        const intptr_t d = (intptr_t)page - (intptr_t)(X4P(sites[i]));
        if (d < INT32_MIN + 0x10000 || d > INT32_MAX - 0x10000) {
            return 0;
        }
    }
    return 1;
}
static unsigned char *navs_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(NAVS_PAGE_ANCHOR)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            const uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            if (navs_reach(p)) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int navs_write_page(void) {
    DWORD old, ignored;
    if (!VirtualProtect(navs_page, 0x1000, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(navs_page, 0xcc, 0x1000);
    navs_code(navs_page);
    if (!VirtualProtect(navs_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), navs_page, 0x1000);
    return 1;
}

/* ---- Original-byte view (core/gate.c fp_patch_view) ---- */

/* The view: X4's bytes at the sites while ours are in. */
static int navs_overlaps(const void *source, size_t bytes) {
    if (!*(volatile LONG *)&navs_any || !image || !source || !bytes) {
        return 0;
    }
    const uintptr_t a = (uintptr_t)source;
    const unsigned sites[2] = {NAVS_START_SITE, NAVS_STEP_SITE};
    for (unsigned k = 0; k < 2; k++) {
        const uintptr_t s = (uintptr_t)(X4P(sites[k]) + 2);
        if (a < s + 4 && a + bytes > s) {
            return 1;
        }
    }
    if (navs_wrapped) {
        const uintptr_t lo = (uintptr_t)(X4P(NAVS_SEARCH));
        if (a < lo + 7 && a + bytes > lo) {
            return 1;
        }
    }
    return 0;
}
static void navs_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!navs_overlaps(source, bytes)) {
        return;
    }
    const uintptr_t a = (uintptr_t)source;
    const unsigned sites[2] = {NAVS_START_SITE, NAVS_STEP_SITE};
    for (unsigned k = 0; k < 2; k++) {
        int32_t d;
        if (!navs_disp(sites[k], 0, &d)) {
            continue;
        }
        unsigned char o[4];
        memcpy(o, &d, 4);
        const uintptr_t s = (uintptr_t)(X4P(sites[k]) + 2);
        for (unsigned i = 0; i < 4; i++) {
            if (s + i >= a && s + i < a + bytes) {
                ((unsigned char *)copy)[s + i - a] = o[i];
            }
        }
    }
    if (navs_wrapped) {
        const uintptr_t lo = (uintptr_t)(X4P(NAVS_SEARCH));
        for (unsigned i = 0; i < 7; i++) {
            if (lo + i >= a && lo + i < a + bytes) {
                ((unsigned char *)copy)[lo + i - a] = navs_original[i];
            }
        }
    }
}

/* ---- Pins ---- */

/* The pins (through the view: hash_ok applies it). */
static int navs_call_pins(void) {
    for (unsigned i = 0; i < NAVS_CALLERS; i++) {
        unsigned char c[5];
        int32_t r;
        double limit = 0;
        if (!read_local(X4P(navs_calls[i].site), c, 5) || c[0] != 0xe8) {
            return 0;
        }
        memcpy(&r, c + 1, 4);
        if (X4REL(navs_calls[i].site + 5u, r) != NAVS_SEARCH) {
            return 0;
        }
        if (!read_local(X4P(navs_calls[i].limit), &limit, 8) || !(limit == 0.1 || limit == 0.01)) {
            return 0;
        }
    }
    return 1;
}
static int navs_pins(void) {
    unsigned char a[9], b[8];
    int32_t d;
    if (!hash_ok(X4P(NAVS_LOOP), NAVS_LOOP_SIZE, NAVS_LOOP_SHA) ||
        !hash_ok(X4P(NAVS_SEARCH), NAVS_SEARCH_SIZE, NAVS_SEARCH_SHA)) {
        return 0;
    }
    /* the limit's load, the seconds per tick and the result of a give-up (inside the hashed loop: read for the record) */
    if (!read_local(X4P(0x108f47c), a, 9) || memcmp(a, "\xf2\x44\x0f\x10\x8d\xc8\x01\x00\x00", 9)) {
        return 0;
    }
    if (!read_local(X4P(0x108f4d5), b, 8) || memcmp(b, "\xf2\x0f\x59\x05", 4)) {
        return 0;
    }
    memcpy(&d, b + 4, 4);
    if (X4REL(0x108f4ddu, d) != NAVS_TICK_SECONDS) {
        return 0;
    }
    return navs_call_pins();
}

/* ---- Install, check, restore ---- */

static int navs_switch_sites(int install) {
    const unsigned sites[2] = {NAVS_START_SITE, NAVS_STEP_SITE};
    for (unsigned attempt = 0; attempt < 200; attempt++) {
        if (!pmath_freeze()) {
            break;
        }
        unsigned done = 0;
        int ok = 1;
        for (unsigned k = 0; k < 2 && ok; k++) {
            int32_t from, to;
            if (!navs_disp(sites[k], !install, &from) || !navs_disp(sites[k], install, &to)) {
                ok = 0;
                break;
            }
            if (view_cas_bytes(sites[k] + 2, (const unsigned char *)&from, (const unsigned char *)&to, 4)) {
                done |= 1u << k;
            } else {
                ok = 0;
            }
        }
        if (!ok) {
            for (unsigned k = 0; k < 2; k++) {
                if (done & (1u << k)) {
                    int32_t from, to;
                    navs_disp(sites[k], !install, &from);
                    navs_disp(sites[k], install, &to);
                    view_cas_bytes(sites[k] + 2, (const unsigned char *)&to, (const unsigned char *)&from, 4);
                }
            }
        }
        pmath_thaw();
        return ok;
    }
    return 0;
}
static int navs_entry_window_clear(void) {
    for (unsigned i = 0; i < pmath_frozen_count; i++) {
        CONTEXT c;
        memset(&c, 0, sizeof(c));
        c.ContextFlags = CONTEXT_CONTROL;
        if (!GetThreadContext(pmath_frozen[i], &c)) {
            return 0;
        }
        const uintptr_t e = (uintptr_t)(X4P(NAVS_SEARCH));
        if (c.Rip > e && c.Rip < e + 7) {
            return 0;
        }
    }
    return 1;
}
static int navs_switch_entry(int install) {
    unsigned char ours[7];
    if (!navs_entry_bytes(ours)) {
        return 0;
    }
    for (unsigned attempt = 0; attempt < 200; attempt++) {
        if (!pmath_freeze()) {
            break;
        }
        if (!navs_entry_window_clear()) {
            pmath_thaw();
            Sleep(1);
            continue;
        }
        const int ok = view_cas_bytes(NAVS_SEARCH, install ? navs_original : ours,
                                      install ? ours : navs_original, 7);
        pmath_thaw();
        return ok;
    }
    return 0;
}
static int navs_owned(void) {
    if (!navs_installed) {
        return 1;
    }
    if (navs_site_state(NAVS_START_SITE) != 1 || navs_site_state(NAVS_STEP_SITE) != 1 || !navs_page_ok()) {
        return 0;
    }
    return !navs_wrapped || navs_entry_state() == 1;
}
