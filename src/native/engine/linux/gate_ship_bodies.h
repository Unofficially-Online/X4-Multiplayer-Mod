/* Ship bodies on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * determinism/attention/ship_bodies.h (native_gate_ship_bodies).
 * Keeps physics bodies alive for any ship within 250 km of ANY latched view point (not only player 1),
 * matching Windows' U::Ship::vfunc876 distance rule (x + (y + z) <= 6.25e10f) bit-for-bit.
 *
 * Verified ELF64 611726 sites (all mapped in build_table_linux.h for 634655):
 *   U::Ship::vfunc876 = 0x129a450 (delta +256), rbx = ship, stack 16B-aligned at both sites:
 *     - FALSE = 0x129a468 (xor ebp, ebp)
 *     - TRUE  = 0x129a46a (add rsp, 0x40; mov eax, ebp; ...)
 *     - Site 1 (zone): 0x129a5c0 (9B: 49 39 c6 0f 84 9f fe ff ff), GOON = 0x129a5c9
 *     - Site 2 (far):  0x129a66a (6B: 0f 87 f8 fd ff ff)
 *     - Range constant: 0x2d52750 (delta +64) = 0x5168d4a5 (6.25e10f)
 *
 * Stop reason 228 on site tampering. Included by gate_linux.c after gate_view_points.h. */

#define LX_SBODY_STOP_REASON 228u
#define LX_SBODY_FN_VA 0x129a450u
#define LX_SBODY_FALSE_VA 0x129a468u
#define LX_SBODY_TRUE_VA 0x129a46au
#define LX_SBODY_ZONE_SITE_VA 0x129a5c0u
#define LX_SBODY_ZONE_GOON_VA 0x129a5c9u
#define LX_SBODY_FAR_SITE_VA 0x129a66au
#define LX_SBODY_RANGE_VA 0x2d52750u
#define LX_SBODY_RANGE_BITS 0x5168d4a5u /* 6.25e10f */
#define LX_SBODY_STUB_FAR 0x80u

static const unsigned char lx_sbody_zone_orig[9] = {
        0x49, 0x39, 0xc6, 0x0f, 0x84, 0x9f, 0xfe, 0xff, 0xff,
};
static const unsigned char lx_sbody_far_orig[6] = {
        0x0f, 0x87, 0xf8, 0xfd, 0xff, 0xff,
};

static int lx_sbody_armed, lx_sbody_installed;
static const char *lx_sbody_why = "-", *lx_sbody_check_why = "-";
static unsigned char *lx_sbody_page;
static unsigned char lx_sbody_zone_patched[9], lx_sbody_far_patched[6];
static volatile LONG64 lx_sbody_asks, lx_sbody_near_count, lx_sbody_self, lx_sbody_no_time;
static lxmc_gtr_fn lx_sbody_gtr_override; /* tests */

static unsigned char lx_sbody_near(unsigned char *ship) {
    InterlockedIncrement64(&lx_sbody_asks);
    if (!lx_sbody_installed || !ship || lx_view_mode != LX_VIEW_PLAYERS ||
        !InterlockedCompareExchange(&lx_view_active, 0, 0) || !lx_view_latched) {
        return 0;
    }
    unsigned count = lx_view_count < LX_VIEW_MAX ? lx_view_count : LX_VIEW_MAX;
    double now = 0.0;
    int have_now = 0;
    const float range_sq = 6.25e10f; /* pinned to LX_SBODY_RANGE_VA == 0x5168d4a5u in lx_sbody_pins() */
    for (unsigned i = 1; i < count; i++) {
        unsigned char *point = (unsigned char *)lx_view_points[i];
        uint64_t id = 0;
        if (!point || !gate_read_local(point + 8, &id, 8) || id != lx_view_ids[i]) {
            continue;
        }
        if (point == ship) {
            InterlockedIncrement64(&lx_sbody_self);
            InterlockedIncrement64(&lx_sbody_near_count);
            return 1;
        }
        if (!have_now) {
            unsigned char *base = gate_tls_self();
            double *t = base ? gate_tls_time(base) : NULL;
            if (!t) {
                InterlockedIncrement64(&lx_sbody_no_time);
                return 0;
            }
            memcpy(&now, t, 8);
            have_now = 1;
        }
        float m[16] __attribute__((aligned(16))) = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        (lx_sbody_gtr_override ? lx_sbody_gtr_override : (lxmc_gtr_fn)(void *)LX(LX_WR_GTRT_VA))(point, m, now,
                                                                                                 ship, 0);
        const float x = m[0] * m[0], y = m[1] * m[1], z = m[2] * m[2], d = x + (y + z);
        if (!(d > range_sq)) {
            InterlockedIncrement64(&lx_sbody_near_count);
            return 1;
        }
    }
    return 0;
}

static unsigned char *lx_sbody_emit_jmp(unsigned char *p, const void *to) {
    static const unsigned char j[6] = {0xff, 0x25, 0, 0, 0, 0};
    memcpy(p, j, 6);
    memcpy(p + 6, &to, 8);
    return p + 14;
}

/* SysV ABI (stack already 16B-aligned): mov rdi,rbx; movabs rax,lx_sbody_near; call rax; test al,al;
 * jnz +14; jmp FALSE; mov ebp,1; jmp TRUE. */
static unsigned char *lx_sbody_emit_ask(unsigned char *p) {
    static const unsigned char head[5] = {0x48, 0x89, 0xdf, 0x48, 0xb8};
    static const unsigned char mid[6] = {0xff, 0xd0, 0x84, 0xc0, 0x75, 0x0e};
    static const unsigned char set_one[5] = {0xbd, 0x01, 0x00, 0x00, 0x00};
    void *rule = (void *)lx_sbody_near;
    memcpy(p, head, 5);
    memcpy(p + 5, &rule, 8);
    memcpy(p + 13, mid, 6);
    p += 19;
    p = lx_sbody_emit_jmp(p, LX(LX_SBODY_FALSE_VA));
    memcpy(p, set_one, 5);
    p += 5;
    return lx_sbody_emit_jmp(p, LX(LX_SBODY_TRUE_VA));
}

static void lx_sbody_write_stubs(unsigned char *page) {
    /* Stub 1 (zone site 0x129a5c0): cmp r14,rax; jne goon; ask...; goon: jmp GOON */
    unsigned char *p = page;
    p[0] = 0x49;
    p[1] = 0x39;
    p[2] = 0xc6;
    p[3] = 0x75;
    unsigned char *jne_disp = p + 4;
    p += 5;
    p = lx_sbody_emit_ask(p);
    *jne_disp = (unsigned char)(p - (jne_disp + 1));
    lx_sbody_emit_jmp(p, LX(LX_SBODY_ZONE_GOON_VA));

    /* Stub 2 (far site 0x129a66a): ja +14; jmp TRUE; ask... */
    p = page + LX_SBODY_STUB_FAR;
    p[0] = 0x77;
    p[1] = 14;
    p += 2;
    p = lx_sbody_emit_jmp(p, LX(LX_SBODY_TRUE_VA));
    lx_sbody_emit_ask(p);
}

static int lx_sbody_pins(void) {
    unsigned char z[9], f[6];
    uint32_t bits = 0;
    return gate_read_local(LX(LX_SBODY_ZONE_SITE_VA), z, 9) && !memcmp(z, lx_sbody_zone_orig, 9) &&
           gate_read_local(LX(LX_SBODY_FAR_SITE_VA), f, 6) && !memcmp(f, lx_sbody_far_orig, 6) &&
           gate_read_local(LX(LX_SBODY_RANGE_VA), &bits, 4) && bits == LX_SBODY_RANGE_BITS;
}

static void lx_sbody_restore(void) {
    if (!lx_sbody_installed) {
        return;
    }
    lx_sbody_installed = 0;
    if (!lx_view_swap_window(LX_SBODY_FAR_SITE_VA, 6, lx_sbody_far_patched, lx_sbody_far_orig)) {
        lx_sbody_why = "restore";
    }
    if (!lx_view_swap_window(LX_SBODY_ZONE_SITE_VA, 9, lx_sbody_zone_patched, lx_sbody_zone_orig)) {
        lx_sbody_why = "restore";
    }
}

static int lx_sbody_arm(void) {
    if (lx_sbody_installed) {
        return stats.active != 0;
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_sbody_why = "late";
        return 0;
    }
    if (!lx_sbody_pins()) {
        lx_sbody_why = "pins";
        return 0;
    }
    if (!lx_sbody_page) {
        lx_sbody_page = gate_near_page(LX(LX_SBODY_FN_VA));
    }
    if (!lx_sbody_page) {
        lx_sbody_why = "page";
        return 0;
    }
    intptr_t d1 = (intptr_t)lx_sbody_page - (intptr_t)(LX(LX_SBODY_ZONE_SITE_VA) + 5);
    intptr_t d2 = (intptr_t)(lx_sbody_page + LX_SBODY_STUB_FAR) - (intptr_t)(LX(LX_SBODY_FAR_SITE_VA) + 5);
    if (d1 != (intptr_t)(int32_t)d1 || d2 != (intptr_t)(int32_t)d2) {
        lx_sbody_why = "page";
        return 0;
    }
    if (mprotect(lx_sbody_page, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        lx_sbody_why = "page";
        return 0;
    }
    memset(lx_sbody_page, 0xcc, GATE_PAGE);
    lx_sbody_write_stubs(lx_sbody_page);
    if (mprotect(lx_sbody_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_sbody_why = "page";
        return 0;
    }
    static const unsigned char nop4[4] = {0x0f, 0x1f, 0x40, 0x00};
    int32_t r1 = (int32_t)d1, r2 = (int32_t)d2;
    lx_sbody_zone_patched[0] = 0xe9;
    memcpy(lx_sbody_zone_patched + 1, &r1, 4);
    memcpy(lx_sbody_zone_patched + 5, nop4, 4);
    lx_sbody_far_patched[0] = 0xe9;
    memcpy(lx_sbody_far_patched + 1, &r2, 4);
    lx_sbody_far_patched[5] = 0x90;

    lx_sbody_asks = lx_sbody_near_count = lx_sbody_self = lx_sbody_no_time = 0;
    lx_sbody_installed = 1;
    if (!lx_view_swap_window(LX_SBODY_ZONE_SITE_VA, 9, lx_sbody_zone_orig, lx_sbody_zone_patched)) {
        lx_sbody_installed = 0;
        lx_sbody_why = "site";
        return 0;
    }
    if (!lx_view_swap_window(LX_SBODY_FAR_SITE_VA, 6, lx_sbody_far_orig, lx_sbody_far_patched)) {
        lx_view_swap_window(LX_SBODY_ZONE_SITE_VA, 9, lx_sbody_zone_patched, lx_sbody_zone_orig);
        lx_sbody_installed = 0;
        lx_sbody_why = "site";
        return 0;
    }
    lx_sbody_armed = 1;
    lx_sbody_why = "-";
    lx_sbody_check_why = "-";
    return 1;
}

static int lx_sbody_check(void) {
    if (!lx_sbody_installed) {
        return 1;
    }
    unsigned char z[9], f[6];
    if (gate_read_local(LX(LX_SBODY_ZONE_SITE_VA), z, 9) && !memcmp(z, lx_sbody_zone_patched, 9) &&
        gate_read_local(LX(LX_SBODY_FAR_SITE_VA), f, 6) && !memcmp(f, lx_sbody_far_patched, 6)) {
        return 1;
    }
    lx_sbody_check_why = "site_lost";
    return 0;
}

static int lx_sbody_status(char *out, size_t cap) {
    int n = snprintf(out, cap, "installed=%d asks=%lld near=%lld self=%lld no_time=%lld why=%s check=%s",
                     lx_sbody_installed, (long long)lx_sbody_asks, (long long)lx_sbody_near_count,
                     (long long)lx_sbody_self, (long long)lx_sbody_no_time, lx_sbody_why,
                     lx_sbody_check_why);
    return n > 0 && (size_t)n < cap ? n : 0;
}

static int lua_ship_bodies(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_sbody_arm() ? 1 : 0);
    return 1;
}

static int lua_ship_bodies_status(lua_State *L) {
    char out[256];
    int n = accept_ui() ? lx_sbody_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
