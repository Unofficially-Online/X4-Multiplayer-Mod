/* Virtual players, kept C part (C in both builds; the Rust build includes it after its shell): 'construct'
 * and the factory: one more U::Player, X4's own way (vps_make serves the
 * pilot slots). */

/* 'construct': at the first pass at or after the admitted tick, one more U::Player from X4's own factory, as
 * Universe::CreateComponent calls it; every side effect on the canonical player is put back or accounted.
 * Afterwards every pass checks the singleton and the new player. The steps: docs/native/history. */
static const struct {
    unsigned rva, size;
    const char *sha;
} vps_pin_table[] = {
        {0x8e0250, 10656,
         "9b7b76642404e75a04ada6f4178e68447c6e7b60f7ed4078428db1ad0d1804c5"}, /* ComponentFactory::Create */
        {0x6fa0b0, 2085,
         "f93982a1ae6eb03f500a5e31826664c8754a9b7b4a14373435cd2cdd897234b0"}, /* Player constructor */
        {0x6fa8e0, 2377,
         "a669ec285e10150457eade7c50c09708a5f0abf93731315416a35624059ec63e"}, /* Player init: singleton, RNG, contexts */
        {0x879bc0, 27,
         "931ef573ad163e3c1f84eeed139b08cc67170a82f742e78496ee2a7a948249b8"}, /* allocate 0x8a7e0 */
        {0x6fb230, 401,
         "32fff926c235b9f2d3de1e5f3c5d456ea0883970fd3236f7e8aee6691771f321"}, /* Player::vfunc578 (post-init) */
        {0x3d2400, 352,
         "ed89094fc31b8fce5953daded20b73001c5af55c978acd85991917a9d8000d8a"}, /* Component::Component */
        {0x551d70, 583, "61c2e4f9dece1f0ff2445d4b0d25efdc4ef6d36b6fd16e507937c85c5f15401a"}, /* Entity base */
        {0x8e2bf0, 90,
         "ea775b0536683bdde05502a8a3ea0fd71c8c58f118d9950d6606349e29055300"}, /* factory post-init */
        {0x554a70, 612,
         "1a8b86c4b54cc19ea2c957122c490a348f15a4fd1ac4cef1555d2de8b5b09d3c"}, /* SetOwner (vfunc 721) */
        {0x47e7b0, 101,
         "daa5496a17ba992cd0d5bd02b6b207079673c1a343034b3c33fa8bcfb56a2c34"}}; /* out reference */
#define VPS_PIN_COUNT (sizeof(vps_pin_table) / sizeof(*vps_pin_table))
static vps_create_fn vps_create; /* production: image+VPS_FACTORY; tests override */
static uint64_t *(*vps_rng_word)(void); /* the calling thread's TLS RNG word */
static int vps_mode, vps_pins_checked; /* mode 1 = construct */
static uint64_t vps_tick, vps_at, vps_checks, vps_guard_bytes;
static const char *vps_stage = "off", *vps_why = "-";
static unsigned char *vps_p1, *vps_p2;
static int vps_p1_refs, vps_p2_refs, vps_rng_moved, vps_render_moved, vps_context_moved, vps_singleton_moved;
/* Player 1's references before and after the last factory call, and how many calls of this process saw them unlike. */
static int vps_refs_before, vps_refs_after;
static uint64_t vps_refs_unlike;
static unsigned vps_guard_rva[VPS_GUARD_LIST], vps_guard_listed; /* the first guard bytes the call moved */
static uint64_t *vps_tls_rng(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots && slots[0] ? (uint64_t *)((unsigned char *)slots[0] + 0x318) : NULL;
}
static int vps_pins(void) {
    if (!vps_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < VPS_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(vps_pin_table[i].rva), vps_pin_table[i].size, vps_pin_table[i].sha))) {
                pin_failed_rva = vps_pin_table[i].rva;
            }
        }
        /* case 0x4c of the factory's class switch (RVA table at 0x8e2a38) is the Player block 0x8e2149. */
        uint32_t entry = 0;
        if (ok && !(ok = sample_read(X4P(0x8e2a38) + 4 * VPS_PLAYER_CLASS, &entry, 4) &&
                         x4_rva900(entry) == 0x8e2149u)) {
            pin_failed_rva = 0x8e2a38u;
        }
        vps_pins_checked = ok ? 1 : -1;
    }
    return vps_pins_checked == 1;
}
static int vps_fail(const char *why) {
    vps_stage = "failed";
    vps_why = why;
    return 0;
}
/* One U::Player from X4's factory, every side effect on the canonical player put
 * back (the spike below and players/slots/pilot_slots.h): *p1 the canonical player, *made
 * the new one (one reference, ours). 0 = refused or failed (vps_why). */
static int vps_make(unsigned char *base, unsigned char **p1_out, unsigned char **made) {
    unsigned char *universe = NULL, *p1 = NULL, *macro = NULL, *render = NULL, *now = NULL;
    uintptr_t vt = 0;
    int cls = 0, refs = 0, render_value = 0;
    uint64_t empty_size = 1;
    unsigned char context = 0;
    static unsigned char before[VPL_BLOCK_MAX], after[VPL_BLOCK_MAX], pages[VPL_GUARD_COUNT][4096];
    if (!vps_create || !vps_rng_word) {
        return vps_fail("no_factory");
    }
    if (!sample_read(X4B(base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !sample_read(universe + VPS_SINGLETON, &p1, 8) || !p1) {
        return vps_fail("no_player");
    }
    if (!sample_read(p1, &vt, 8) || vt != (uintptr_t)(X4B(base, VPS_PLAYER_VTABLE))) {
        return vps_fail("player_vtable");
    }
    if (!sample_read(p1 + 0x60, &macro, 8) || !macro || !sample_read(macro + 0x44, &cls, 4) ||
        cls != VPS_PLAYER_CLASS) {
        return vps_fail("player_class");
    }
    if (!sample_read(p1 + 0x40, &refs, 4) || refs < 2) {
        return vps_fail("player_refs");
    }
    if (!sample_read(X4B(base, VPS_EMPTY_STRING) + 0x10, &empty_size, 8) || empty_size) {
        return vps_fail("empty_string");
    }
    if (!vpl_reentry_clear(base)) {
        return vps_fail("reentry");
    }
    if (!sample_read(X4B(base, VPS_RENDER_FLAG), &render, 8) || !render ||
        !sample_read(render + 8, &render_value, 4) ||
        !sample_read(X4B(base, VPS_CONTEXT_FLAG), &context, 1)) {
        return vps_fail("flags");
    }
    uint64_t *rng = vps_rng_word();
    if (!rng) {
        return vps_fail("rng");
    }
    int n = vpl_gather(base, p1, 0xffu, before, sizeof(before));
    if (n < 0) {
        return vps_fail("gather");
    }
    for (unsigned g = 0; g < VPL_GUARD_COUNT; g++) {
        if (!sample_read(X4B(base, vpl_guard_pages[g]), pages[g], 4096)) {
            return vps_fail("guard_read");
        }
    }
    uint64_t rng_before = *rng;
    void *out = NULL;
    int fault = 0;
    const void *empty = X4B(base, VPS_EMPTY_STRING);
    vps_p1_refs = refs;
    __try {
        vps_create(universe, &out, NULL, NULL, NULL, NULL, macro, NULL, 1, NULL, 0, empty, empty, empty, NULL,
                   0, 1);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    /* The calling thread's stream, the two flags: as they were. */
    vps_rng_moved = *rng != rng_before;
    *rng = rng_before;
    int render_now = 0;
    unsigned char context_now = 0;
    if (sample_read(render + 8, &render_now, 4) && render_now != render_value) {
        vps_render_moved = 1;
        *(volatile int *)(render + 8) = render_value;
    }
    if (sample_read(X4B(base, VPS_CONTEXT_FLAG), &context_now, 1) && context_now != context) {
        vps_context_moved = 1;
        *(volatile unsigned char *)(X4B(base, VPS_CONTEXT_FLAG)) = context;
    }
    if (!sample_read(universe + VPS_SINGLETON, &now, 8)) {
        return vps_fail("singleton_read");
    }
    if (fault) {
        if (now != p1) {
            *(unsigned char *volatile *)(universe + VPS_SINGLETON) = p1;
        }
        return vps_fail("construct_fault");
    }
    unsigned char *p2 = (unsigned char *)out;
    if (!p2 || p2 == p1) {
        if (now != p1) {
            *(unsigned char *volatile *)(universe + VPS_SINGLETON) = p1;
        }
        return vps_fail("no_object");
    }
    if (now != p2) {
        return vps_fail("singleton_unexpected"); /* 6fa8e0 always repoints: anything else is unknown */
    }
    /* Put the canonical player back: its Universe reference returns, the new one's leaves. */
    vps_singleton_moved = 1;
    *(unsigned char *volatile *)(universe + VPS_SINGLETON) = p1;
    InterlockedIncrement((volatile LONG *)(p1 + 0x40));
    LONG left = InterlockedDecrement((volatile LONG *)(p2 + 0x40));
    vps_p2_refs = (int)left;
    unsigned char *p2_macro = NULL, *parent = (unsigned char *)1;
    if (left < 1) {
        return vps_fail("p2_refs");
    }
    if (!sample_read(p2, &vt, 8) || vt != (uintptr_t)(X4B(base, VPS_PLAYER_VTABLE)) ||
        !sample_read(p2 + 0x60, &p2_macro, 8) || p2_macro != macro) {
        return vps_fail("p2_identity");
    }
    if (!sample_read(p2 + 0x70, &parent, 8) || parent) {
        return vps_fail("p2_parent");
    }
    /* A thread of X4 (picture, sound, a job) may hold player 1 for a moment at either look, so unlike counts are
     * counted and printed, no fault: one stopped a player's game in its first step. The factory's own part in the
     * count is in its pinned bytes (vps_pin_table). Fewer than it takes to begin: player 1 is about to go, a fault. */
    refs = 0;
    const int refs_read = sample_read(p1 + 0x40, &refs, 4);
    vps_refs_before = vps_p1_refs;
    vps_refs_after = refs;
    if (!refs_read || refs < 2) {
        return vps_fail("p1_refs");
    }
    if (refs != vps_p1_refs) {
        ++vps_refs_unlike;
    }
    if (vpl_gather(base, p1, 0xffu, after, sizeof(after)) != n || memcmp(before, after, (size_t)n)) {
        return vps_fail("block_changed");
    }
    vps_guard_bytes = 0;
    vps_guard_listed = 0;
    for (unsigned g = 0; g < VPL_GUARD_COUNT; g++) {
        unsigned char page[4096];
        if (!sample_read(X4B(base, vpl_guard_pages[g]), page, sizeof(page))) {
            return vps_fail("guard_read");
        }
        for (unsigned i = 0; i < 4096u; i++) {
            if (page[i] != pages[g][i]) {
                ++vps_guard_bytes;
                if (vps_guard_listed < VPS_GUARD_LIST) {
                    vps_guard_rva[vps_guard_listed++] = vpl_guard_pages[g] + i;
                }
            }
        }
    }
    *p1_out = p1;
    *made = p2;
    vps_why = "-";
    return 1;
}
static int vps_construct(unsigned char *base) {
    unsigned char *p1 = NULL, *p2 = NULL;
    if (!vps_make(base, &p1, &p2)) {
        return 0;
    }
    vps_p1 = p1;
    vps_p2 = p2;
    vps_stage = "constructed";
    return 1;
}
/* Every pass after the construction: the canonical player is still the singleton,
 * the new player intact, referenced and unparented. */
static int vps_check(unsigned char *base) {
    unsigned char *universe = NULL, *now = NULL, *parent = (unsigned char *)1;
    uintptr_t vt = 0;
    int refs = 0;
    ++vps_checks;
    if (!sample_read(X4B(base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !sample_read(universe + VPS_SINGLETON, &now, 8) || now != vps_p1) {
        return vps_fail("singleton_changed");
    }
    if (!sample_read(vps_p2, &vt, 8) || vt != (uintptr_t)(X4B(base, VPS_PLAYER_VTABLE)) ||
        !sample_read(vps_p2 + 0x40, &refs, 4) || refs < 1) {
        return vps_fail("p2_lost");
    }
    if (!sample_read(vps_p2 + 0x70, &parent, 8) || parent) {
        return vps_fail("p2_parented");
    }
    vps_p2_refs = refs;
    return 1;
}
/* The spike's part of a pass (before the observation): 0 stops the gate (160). */
static int vps_pass(uint64_t tick, unsigned char *base) {
    if (!vps_mode || !strcmp(vps_stage, "failed")) {
        return !vps_mode;
    }
    if (!vps_p2) {
        if (tick < vps_tick) {
            vps_stage = "waiting";
            return 1;
        }
        vps_at = tick;
        return vps_construct(base);
    }
    return vps_check(base);
}
