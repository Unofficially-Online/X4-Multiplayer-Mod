/* Path transforms, part: the stubs' page, original bytes, arm, check. */

/* ---- The stubs' page and the sites ---- */

/* Stub i at page+0x10*i: jmp [rip] -> its hook (the caller's return address stays the X4 site's). */
static void ptf_write_code(unsigned char *p) {
    memset(p, 0xcc, 0x10u * PTF_SITES);
    for (unsigned i = 0; i < PTF_SITES; i++) {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *hook = ptf_hook(i);
        memcpy(p + 0x10u * i, jump, 6);
        memcpy(p + 0x10u * i + 6, &hook, 8);
    }
}
static const void *ptf_site_target(unsigned i) {
    switch (ptf_sites[i].kind) {
    case PTF_KIND_FRAME:
        return X4P(PTF_FRAME_TRANSFORM);
    case PTF_KIND_SPACE_BOX:
        return X4P(PTF_SPACE_BOX);
    case PTF_KIND_PART_POSE:
        return X4P(PTF_PART_POSE);
    case PTF_KIND_WALK_OBJ:
        return X4P(PTF_WALK_OBJ);
    case PTF_KIND_COMMON_ANCESTOR:
        return X4P(PTF_COMMON_ANCESTOR);
    default:
        return X4P(PTF_HIER);
    }
}
static int32_t ptf_rel(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(ptf_sites[i].site) + 5));
}
/* 0 original, 1 ours, -1 anything else. Read raw: read_local would show the view. */
static int ptf_site_state(unsigned i) {
    unsigned char now[5];
    int32_t d;
    memcpy(now, (const void *)(X4P(ptf_sites[i].site)), 5);
    if (now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == ptf_rel(i, ptf_site_target(i))) {
        return 0;
    }
    if (ptf_page && d == ptf_rel(i, ptf_page + 0x10u * i)) {
        return 1;
    }
    return -1;
}
static unsigned char *ptf_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(PTF_WALK)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < PTF_SITES; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(ptf_sites[i].site) + 5);
                if (d <= INT32_MIN + 0x10000 || d >= INT32_MAX - 0x10000) {
                    reach = 0;
                }
            }
            if (reach) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int ptf_site_cas(unsigned i, const void *expected, const void *value) {
    const int32_t e = ptf_rel(i, expected), v = ptf_rel(i, value);
    unsigned char eb[4], vb[4];
    memcpy(eb, &e, 4);
    memcpy(vb, &v, 4);
    return view_cas_bytes(ptf_sites[i].site + 1, eb, vb, 4);
}
/* Inline live-parent walk hop i: 0 original, 1 ours, -1 anything else (raw). */
static int ptf_avoid_walk_state(unsigned i) {
    const void *p = X4P(ptf_avoid_walks[i].rva);
    const size_t n = ptf_avoid_walks[i].size;
    if (!memcmp(p, ptf_avoid_walks[i].original, n)) {
        return 0;
    }
    if (!memcmp(p, ptf_avoid_walks[i].patched, n)) {
        return 1;
    }
    return -1;
}
static int ptf_avoid_walk_cas(unsigned i, int on) {
    return view_cas_bytes(ptf_avoid_walks[i].rva,
                          on ? ptf_avoid_walks[i].original : ptf_avoid_walks[i].patched,
                          on ? ptf_avoid_walks[i].patched : ptf_avoid_walks[i].original,
                          ptf_avoid_walks[i].size);
}

/* ---- Original-byte view (core/gate.c fp_patch_view) ---- */

static int ptf_overlaps(const void *source, size_t bytes) {
    const unsigned done = *(volatile unsigned *)&ptf_done;
    const unsigned walks = *(volatile unsigned *)&ptf_avoid_walks_done;
    if ((!done && !walks) || !image || !source) {
        return 0;
    }
    const uintptr_t a = (uintptr_t)source, b = a + bytes;
    for (unsigned i = 0; i < PTF_SITES; i++) {
        const uintptr_t s = (uintptr_t)(X4P(ptf_sites[i].site) + 1);
        if ((done >> i) & 1u && s < b && s + 4 > a) {
            return 1;
        }
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        const uintptr_t s = (uintptr_t)X4P(ptf_avoid_walks[i].rva);
        if ((walks >> i) & 1u && s < b && s + ptf_avoid_walks[i].size > a) {
            return 1;
        }
    }
    return 0;
}
static void ptf_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!ptf_overlaps(source, bytes)) {
        return;
    }
    const uintptr_t a = (uintptr_t)source;
    const unsigned done = *(volatile unsigned *)&ptf_done;
    const unsigned walks = *(volatile unsigned *)&ptf_avoid_walks_done;
    for (unsigned i = 0; i < PTF_SITES; i++) {
        if (!((done >> i) & 1u)) {
            continue;
        }
        const int32_t d = ptf_rel(i, ptf_site_target(i));
        unsigned char rel[4];
        memcpy(rel, &d, 4);
        const uintptr_t s = (uintptr_t)(X4P(ptf_sites[i].site) + 1);
        for (unsigned k = 0; k < 4; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = rel[k];
            }
        }
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        if (!((walks >> i) & 1u)) {
            continue;
        }
        const uintptr_t s = (uintptr_t)X4P(ptf_avoid_walks[i].rva);
        for (unsigned k = 0; k < ptf_avoid_walks[i].size; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = ptf_avoid_walks[i].original[k];
            }
        }
    }
}

/* ---- Arm, check, restore ---- */

static int ptf_pinned(void) {
    if (!hash_ok(X4P(PTF_HIER), PTF_HIER_SIZE, PTF_HIER_SHA) ||
        !hash_ok(X4P(PTF_GTR), PTF_GTR_SIZE, PTF_GTR_SHA) ||
        !hash_ok(X4P(PTF_LIVE_MOTION), PTF_LIVE_MOTION_SIZE, PTF_LIVE_MOTION_SHA) ||
        !hash_ok(X4P(PTF_WALK), PTF_WALK_SIZE, PTF_WALK_SHA)) {
        return 0;
    }
    /* The route calculator's job and AvoidanceCacheRefresh, pinned whole: all calls, walks and arguments. */
    const x4_function *const whole[] = {&x4_fn_spline_calculator_run, &x4_pin_avoidance_cache_refresh_whole};
    unsigned char copy[12288];
    if (!x4_require(whole, 2, copy, sizeof(copy))) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(ptf_pins) / sizeof(*ptf_pins); i++) {
        if (!hash_ok(X4P(ptf_pins[i].rva), ptf_pins[i].size, ptf_pins[i].sha)) {
            return 0;
        }
    }
    return 1;
}
/* The row window's options: set before arming; after it, an identical rerun is accepted. */
static int ptf_window_all_arm(void) {
    if (ptf_installed) {
        return ptf_window_all;
    }
    ptf_window_all = 1;
    return 1;
}
static int ptf_window(uint64_t from, uint64_t to) {
    if (ptf_installed) {
        return from == ptf_window_from && to == ptf_window_to;
    }
    if (to && (from < 1 || to < from || to - from > 600)) {
        return 0;
    }
    ptf_window_from = from;
    ptf_window_to = to;
    return 1;
}
static void ptf_restore(void) {
    if (!ptf_installed) {
        return;
    }
    InterlockedExchange(&ptf_active, 0);
    for (unsigned i = 0; i < PTF_SITES; i++) {
        if ((ptf_done >> i) & 1u && ptf_site_state(i) == 1 &&
            ptf_site_cas(i, ptf_page + 0x10u * i, ptf_site_target(i))) {
            ptf_done &= ~(1u << i);
        }
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        if ((ptf_avoid_walks_done >> i) & 1u &&
            (ptf_avoid_walk_state(i) == 0 ||
             (ptf_avoid_walk_state(i) == 1 && ptf_avoid_walk_cas(i, 0)))) {
            ptf_avoid_walks_done &= ~(1u << i);
        }
    }
    if (!ptf_done && !ptf_avoid_walks_done) {
        ptf_installed = 0;
        ptf_restored = 1;
        ptf_stage = "restored";
    } else {
        ptf_stage = "restore_foreign";
    }
}
/* gate.path_transforms(mode): UI thread, before the first admitted frame, with the serial pathing join. */
static int ptf_arm(int mode) {
    if (ptf_installed) {
        return stats.active && mode == ptf_mode; /* an identical rerun after a loading-UI reload */
    }
    if ((mode < PTF_SIM || mode > PTF_ALL_OUTSIDE) || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread || !path_installed || !(path_options & 1)) {
        ptf_stage = "state";
        return 0;
    }
    for (unsigned i = 0; i < PTF_SITES; i++) {
        if (ptf_site_state(i) != 0) {
            ptf_stage = "sites";
            return 0;
        }
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        if (ptf_avoid_walk_state(i) != 0) {
            ptf_stage = "sites";
            return 0;
        }
    }
    if (!ptf_pinned()) {
        ptf_stage = "pins";
        return 0;
    }
    if (!ptf_ring) {
        ptf_ring = VirtualAlloc(NULL, sizeof(ptf_row_t) * PTF_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    if (!ptf_ring) {
        ptf_stage = "ring";
        return 0;
    }
    if (!ptf_page) {
        ptf_page = ptf_alloc_page();
    }
    if (!ptf_page) {
        ptf_stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ptf_page, 0x1000, PAGE_READWRITE, &old)) {
        ptf_stage = "page";
        return 0;
    }
    ptf_write_code(ptf_page);
    if (!VirtualProtect(ptf_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        ptf_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ptf_page, 0x1000);
    ptf_mode = mode;
    ptf_installed = 1;
    ptf_restored = 0;
    ptf_done = 0;
    ptf_avoid_walks_done = 0;
    InterlockedExchange(&ptf_active, 1);
    for (unsigned i = 0; i < PTF_SITES; i++) {
        if (!ptf_site_cas(i, ptf_site_target(i), ptf_page + 0x10u * i)) {
            ptf_restore();
            ptf_stage = "cas";
            return 0;
        }
        ptf_done |= 1u << i;
    }
    if (mode != PTF_OBSERVE) {
        for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
            ptf_avoid_walks_done |= 1u << i; /* first: view hides patched bytes immediately */
            if (!ptf_avoid_walk_cas(i, 1)) {
                ptf_avoid_walks_done &= ~(1u << i);
                ptf_restore();
                ptf_stage = "cas";
                return 0;
            }
        }
    }
    ptf_stage = "armed";
    return 1;
}
static int ptf_owned(void) {
    if (!ptf_installed) {
        return 1;
    }
    for (unsigned i = 0; i < PTF_SITES; i++) {
        if (ptf_site_state(i) != 1) {
            return 0;
        }
    }
    if (ptf_mode != PTF_OBSERVE) {
        for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
            if (ptf_avoid_walk_state(i) != 1) {
                return 0;
            }
        }
    }
    unsigned char want[0x10u * PTF_SITES];
    ptf_write_code(want);
    return ptf_page && !memcmp(ptf_page, want, sizeof(want));
}
/* Gate tick (main thread, no pass running): any failure or a changed site stops the gate with reason 180. */
static int ptf_check(void) {
    InterlockedExchange64(&ptf_tick_rows, 0);
    if (ptf_dock_rows && stats.issued && stats.issued % PTF_GATE_FORGET == 0) {
        ptf_gate_sweep(stats.issued);
    }
    if (InterlockedCompareExchange64(&ptf_failures, 0, 0)) {
        return 0;
    }
    if (!ptf_owned()) {
        ptf_stage = "site_changed";
        InterlockedIncrement64(&ptf_failures);
        return 0;
    }
    return 1;
}
