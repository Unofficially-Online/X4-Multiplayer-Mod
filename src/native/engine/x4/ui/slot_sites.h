/* Compare and restore both calls to the same walk and the two places of its groups (slot_walk/names.h).
 * Check both windows, the entry and the draws. */
static void slotw_write_stub(unsigned char *p) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *to = (void *)slotw_entry;
    memset(p, 0xcc, SLOTW_STUB);
    memcpy(p, jump, sizeof(jump));
    memcpy(p + sizeof(jump), &to, 8);
}
static int32_t slotw_rel(unsigned site, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(site) + 5));
}
/* 0 native call, 1 ours, -1 anything else. */
static int slotw_site_state(unsigned site) {
    unsigned char now[5];
    if (!read_local(X4P(site), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 1, 4);
    if (d == slotw_rel(site, X4P(SLOTW_TARGET))) {
        return 0;
    }
    if (slotw.page && d == slotw_rel(site, slotw.page)) {
        return 1;
    }
    return -1;
}
/* The four places: the two calls, then the walk's first and next group. */
#define SLOTW_PLACES (2u + SLOTW_NAME_PLACES)
static int slotw_place_state(unsigned i) {
    return i < 2 ? slotw_site_state(i ? SLOTW_SITE_B : SLOTW_SITE_A) : slotw_name_state(i - 2);
}
static int slotw_state(void) {
    const int first = slotw_place_state(0);
    for (unsigned i = 1; i < SLOTW_PLACES; i++) {
        if (slotw_place_state(i) != first) {
            return -1;
        }
    }
    return first;
}
static int slotw_window_ok(unsigned site, const char *sha) {
    unsigned char copy[SLOTW_WINDOW];
    if (slotw_site_state(site) < 0 || !read_local(X4P(site) - 0x10, copy, sizeof(copy))) {
        return 0;
    }
    int32_t d = slotw_rel(site, X4P(SLOTW_TARGET));
    memcpy(copy + 0x11, &d, 4);
    return hash_ok(copy, sizeof(copy), sha);
}
static int slotw_pins(void) {
    return slotw_window_ok(SLOTW_SITE_A, SLOTW_SHA_A) && slotw_window_ok(SLOTW_SITE_B, SLOTW_SHA_B) &&
           hash_ok(X4P(SLOTW_TARGET), SLOTW_HEAD_SIZE, SLOTW_SHA_HEAD) &&
           hash_ok(X4P(SLOTW_DRAWS), SLOTW_DRAWS_SIZE, SLOTW_SHA_DRAWS);
}
static unsigned char *slotw_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(SLOTW_SITE_A)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4P(SLOTW_SITE_A) + 5),
                     e = (intptr_t)p - (intptr_t)(X4P(SLOTW_SITE_B) + 5);
            if (d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000 && e > INT32_MIN + 0x1000 &&
                e < INT32_MAX - 0x1000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int slotw_cas(unsigned site, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(site + 1, e, v, 4);
}
static int slotw_put(unsigned i, int ours) {
    if (i >= 2) {
        return slotw_name_put(i - 2, ours);
    }
    const unsigned site = i ? SLOTW_SITE_B : SLOTW_SITE_A;
    const int32_t native = slotw_rel(site, X4P(SLOTW_TARGET)), own = slotw_rel(site, slotw.page);
    return slotw_cas(site, ours ? native : own, ours ? own : native);
}
static void slotw_put_back(void) {
    for (unsigned i = 0; i < SLOTW_PLACES; i++) {
        if (slotw_place_state(i) == 1) {
            slotw_put(i, 0);
        }
    }
}
static void slotw_restore(void) {
    if (!slotw.installed) {
        return;
    }
    slotw_put_back();
    if (slotw_state() == 0) {
        slotw.installed = 0;
        slotw.restored = 1;
    }
}
/* Before the snapshot load, on the MoveWorker; a rerun is accepted. */
static int slotw_arm(void) {
    if (slotw.installed) {
        return stats.active != 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!world_identity_installed) {
        slotw.stage = "needs";
        return 0;
    }
    if (!ul_lua_base) {
        ul_lua_module();
    }
    if (slotw_state() != 0 || !slotw_pins()) {
        slotw.stage = "pins";
        return 0;
    }
    if (!slotw.page) {
        slotw.page = slotw_alloc_page();
    }
    if (!slotw.page) {
        slotw.stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(slotw.page, 0x1000, PAGE_READWRITE, &old)) {
        slotw.stage = "page";
        return 0;
    }
    slotw_write_stub(slotw.page);
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        slotw_name_write(slotw_name_stub(i), i);
    }
    if (!VirtualProtect(slotw.page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        slotw.stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), slotw.page, 0x1000);
    if (!slotw_name_unwind()) {
        slotw.stage = "unwind";
        return 0;
    }
    slotw.restored = 0;
    for (unsigned i = 0; i < SLOTW_PLACES; i++) {
        if (!slotw_put(i, 1)) {
            slotw_put_back();
            slotw.stage = "cas";
            return 0;
        }
    }
    slotw.installed = 1;
    slotw.stage = "armed";
    return 1;
}
