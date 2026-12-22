/* Body pose, part: the stubs, the three call sites, the page near them, X4's original bytes for
 * the pin view, and the pins. */

/* The stubs, site i's at page+0x10*i: jmp [rip] -> its hook (the caller's return address stays the
 * caller's). */
static void bpose_write_code(unsigned char *p) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *const hooks[BPOSE_SITES + 1] = {(void *)bpose_hook,          (void *)bpose_hook_greet,
                                          (void *)bpose_hook_npc,      (void *)bpose_hook_mining,
                                          (void *)bpose_hook_nav_ship, (void *)bpose_hook_nav_hit,
                                          (void *)bpose_dock_contact};
    memset(p, 0xcc, BPOSE_CODE_SIZE);
    for (unsigned i = 0; i <= BPOSE_SITES; i++) {
        memcpy(p + 0x10 * i, jump, 6);
        memcpy(p + 0x10 * i + 6, &hooks[i], 8);
    }
}
static unsigned char *bpose_stub(unsigned i) {
    return bpose_page ? bpose_page + 0x10 * i : NULL;
}
static int32_t bpose_rel_at(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(bpose_sites[i].site) + 5));
}
/* Site i: 0 original, 1 ours, -1 anything else. Read raw: read_local would show the view. */
static int bpose_site_state_at(unsigned i) {
    unsigned char now[5];
    int32_t d;
    memcpy(now, (const void *)(X4P(bpose_sites[i].site)), 5);
    if (now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == bpose_rel_at(i, X4P(PTF_HIER))) {
        return 0;
    }
    if (bpose_page && d == bpose_rel_at(i, bpose_stub(i))) {
        return 1;
    }
    return -1;
}
/* Every site alike: 0 all original, 1 all ours, -1 anything else (a mix included). */
static int bpose_site_state(void) {
    const int s = bpose_site_state_at(0);
    for (unsigned i = 1; i < BPOSE_SITES; i++) {
        if (bpose_site_state_at(i) != s) {
            return -1;
        }
    }
    return s;
}
/* The view word test: 0 original, 1 the live byte's, -1 anything else (raw). */
static int bpose_active_state(void) {
    unsigned char now[BPOSE_ACTIVE_SIZE + 1];
    memcpy(now, (const void *)(X4P(BPOSE_ACTIVE) - 1), sizeof(now));
    if (now[0] != 0xf7) {
        return -1;
    }
    if (!memcmp(now + 1, bpose_active_original, BPOSE_ACTIVE_SIZE)) {
        return 0;
    }
    if (!memcmp(now + 1, bpose_active_patched, BPOSE_ACTIVE_SIZE)) {
        return 1;
    }
    return -1;
}
/* Both pathing tests (native_gate_body_pose_refs): 0 original, 1 the live byte's, -1 anything else (a mix
 * included; raw). */
static int bpose_refs_state(void) {
    int all = -2;
    for (unsigned i = 0; i < BPOSE_REFS; i++) {
        unsigned char now[BPOSE_REFS_SIZE + 1];
        memcpy(now, (const void *)(X4P(bpose_refs_at[i]) - 1), sizeof(now));
        const int s = now[0] != 0xf7                                           ? -1
                      : !memcmp(now + 1, bpose_refs_original, BPOSE_REFS_SIZE) ? 0
                      : !memcmp(now + 1, bpose_refs_patched, BPOSE_REFS_SIZE)  ? 1
                                                                               : -1;
        if (s < 0 || (all != -2 && s != all)) {
            return -1;
        }
        all = s;
    }
    return all;
}
/* 1 every test swapped (on) or restored (off), 0 a CAS failed. */
static int bpose_refs_swap(int on) {
    int ok = 1;
    for (unsigned i = 0; i < BPOSE_REFS; i++) {
        if (!view_cas_bytes(bpose_refs_at[i], on ? bpose_refs_original : bpose_refs_patched,
                            on ? bpose_refs_patched : bpose_refs_original, BPOSE_REFS_SIZE)) {
            ok = 0;
        }
    }
    return ok;
}
/* NavigationController::vfunc33 inline fixes (live zone walk + deterministic collision layer): 0 all original,
 * 1 all ours, -1 anything else (raw). */
static int bpose_nav_state(void) {
    const struct {
        uint32_t rva;
        unsigned size;
        const unsigned char *orig, *pat;
    } patches[3] = {
            {BPOSE_NAV_WALK1, BPOSE_NAV_WALK_SIZE, bpose_nav_walk1_original, bpose_nav_walk1_patched},
            {BPOSE_NAV_WALK2, BPOSE_NAV_WALK_SIZE, bpose_nav_walk2_original, bpose_nav_walk2_patched},
            {BPOSE_NAV_LAYER, BPOSE_NAV_LAYER_SIZE, bpose_nav_layer_original, bpose_nav_layer_patched}};
    int all = -2;
    for (unsigned i = 0; i < 3; i++) {
        const void *p = X4P(patches[i].rva);
        const int s = !memcmp(p, patches[i].orig, patches[i].size)  ? 0
                      : !memcmp(p, patches[i].pat, patches[i].size) ? 1
                                                                    : -1;
        if (s < 0 || (all != -2 && s != all)) {
            return -1;
        }
        all = s;
    }
    return all;
}
static int bpose_nav_swap(int on) {
    const struct {
        uint32_t rva;
        unsigned size;
        const unsigned char *orig, *pat;
    } patches[3] = {
            {BPOSE_NAV_WALK1, BPOSE_NAV_WALK_SIZE, bpose_nav_walk1_original, bpose_nav_walk1_patched},
            {BPOSE_NAV_WALK2, BPOSE_NAV_WALK_SIZE, bpose_nav_walk2_original, bpose_nav_walk2_patched},
            {BPOSE_NAV_LAYER, BPOSE_NAV_LAYER_SIZE, bpose_nav_layer_original, bpose_nav_layer_patched}};
    int ok = 1;
    for (unsigned i = 0; i < 3; i++) {
        const unsigned char *want = on ? patches[i].pat : patches[i].orig;
        const unsigned char *from = on ? patches[i].orig : patches[i].pat;
        if (!memcmp(X4P(patches[i].rva), want, patches[i].size)) {
            continue;
        }
        if (!view_cas_bytes(patches[i].rva, from, want, patches[i].size)) {
            ok = 0;
        }
    }
    return ok;
}
/* A page within rel32 of every site. */
static unsigned char *bpose_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(BPOSE_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < BPOSE_SITES; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(bpose_sites[i].site) + 5);
                if (!(d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000)) {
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
static int bpose_site_cas(unsigned i, const void *expected, const void *value) {
    const int32_t e = bpose_rel_at(i, expected), v = bpose_rel_at(i, value);
    unsigned char eb[4], vb[4];
    memcpy(eb, &e, 4);
    memcpy(vb, &v, 4);
    return view_cas_bytes(bpose_sites[i].site + 1, eb, vb, 4);
}
/* ---- The original-byte view (core/gate.c fp_patch_view) ---- */
static int bpose_overlaps(const void *source, size_t bytes) {
    if (!*(volatile int *)&bpose_done || !image || !source) {
        return 0;
    }
    const uintptr_t a = (uintptr_t)source, b = a + bytes;
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        const uintptr_t s = (uintptr_t)(X4P(bpose_sites[i].site) + 1);
        if (s < b && s + 4 > a) {
            return 1;
        }
    }
    if (bpose_dock_overlaps(a, b)) {
        return 1;
    }
    if (*(volatile int *)&bpose_active_done) {
        const uintptr_t s = (uintptr_t)X4P(BPOSE_ACTIVE);
        if (s < b && s + BPOSE_ACTIVE_SIZE > a) {
            return 1;
        }
    }
    if (*(volatile int *)&bpose_refs_done) {
        for (unsigned i = 0; i < BPOSE_REFS; i++) {
            const uintptr_t s = (uintptr_t)X4P(bpose_refs_at[i]);
            if (s < b && s + BPOSE_REFS_SIZE > a) {
                return 1;
            }
        }
    }
    if (*(volatile int *)&bpose_nav_done) {
        const struct {
            uint32_t rva;
            unsigned size;
        } nav_ranges[3] = {{BPOSE_NAV_WALK1, BPOSE_NAV_WALK_SIZE},
                           {BPOSE_NAV_WALK2, BPOSE_NAV_WALK_SIZE},
                           {BPOSE_NAV_LAYER, BPOSE_NAV_LAYER_SIZE}};
        for (unsigned i = 0; i < 3; i++) {
            const uintptr_t s = (uintptr_t)X4P(nav_ranges[i].rva);
            if (s < b && s + nav_ranges[i].size > a) {
                return 1;
            }
        }
    }
    return 0;
}
static void bpose_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!bpose_overlaps(source, bytes)) {
        return;
    }
    const uintptr_t a = (uintptr_t)source;
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        const int32_t d = bpose_rel_at(i, X4P(PTF_HIER));
        unsigned char rel[4];
        memcpy(rel, &d, 4);
        const uintptr_t s = (uintptr_t)(X4P(bpose_sites[i].site) + 1);
        for (unsigned k = 0; k < 4; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = rel[k];
            }
        }
    }
    if (*(volatile int *)&bpose_active_done) {
        const uintptr_t s = (uintptr_t)X4P(BPOSE_ACTIVE);
        for (unsigned k = 0; k < BPOSE_ACTIVE_SIZE; k++) {
            if (s + k >= a && s + k < a + bytes) {
                ((unsigned char *)copy)[s + k - a] = bpose_active_original[k];
            }
        }
    }
    if (*(volatile int *)&bpose_refs_done) {
        for (unsigned i = 0; i < BPOSE_REFS; i++) {
            const uintptr_t s = (uintptr_t)X4P(bpose_refs_at[i]);
            for (unsigned k = 0; k < BPOSE_REFS_SIZE; k++) {
                if (s + k >= a && s + k < a + bytes) {
                    ((unsigned char *)copy)[s + k - a] = bpose_refs_original[k];
                }
            }
        }
    }
    if (*(volatile int *)&bpose_nav_done) {
        const struct {
            uint32_t rva;
            unsigned size;
            const unsigned char *orig;
        } nav_ranges[3] = {{BPOSE_NAV_WALK1, BPOSE_NAV_WALK_SIZE, bpose_nav_walk1_original},
                           {BPOSE_NAV_WALK2, BPOSE_NAV_WALK_SIZE, bpose_nav_walk2_original},
                           {BPOSE_NAV_LAYER, BPOSE_NAV_LAYER_SIZE, bpose_nav_layer_original}};
        for (unsigned i = 0; i < 3; i++) {
            const uintptr_t s = (uintptr_t)X4P(nav_ranges[i].rva);
            for (unsigned k = 0; k < nav_ranges[i].size; k++) {
                if (s + k >= a && s + k < a + bytes) {
                    ((unsigned char *)copy)[s + k - a] = nav_ranges[i].orig[k];
                }
            }
        }
    }
    bpose_dock_original_copy(a, copy, bytes);
}
static int bpose_pinned(void) {
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        for (unsigned p = 0; p < 2; p++) {
            if (bpose_sites[i].pin_size[p] &&
                !hash_ok(X4P(bpose_sites[i].pin[p]), bpose_sites[i].pin_size[p], bpose_sites[i].pin_sha[p])) {
                return 0;
            }
        }
    }
    return hash_ok(X4P(BPOSE_DOCK_TEST) - 6, 24, BPOSE_DOCK_HEAD_SHA) &&
           hash_ok(X4P(BPOSE_NAV_WALK1), BPOSE_NAV_WALK1_PIN_SIZE, BPOSE_NAV_WALK1_PIN_SHA) &&
           hash_ok(X4P(BPOSE_NAV_WALK2), BPOSE_NAV_WALK2_PIN_SIZE, BPOSE_NAV_WALK2_PIN_SHA) &&
           hash_ok(X4P(BPOSE_NAV_LAYER), BPOSE_NAV_LAYER_PIN_SIZE, BPOSE_NAV_LAYER_PIN_SHA) &&
           hash_ok(X4P(PTF_HIER), PTF_HIER_SIZE, PTF_HIER_SHA) &&
           hash_ok(X4P(PTF_GTR), PTF_GTR_SIZE, PTF_GTR_SHA);
}
