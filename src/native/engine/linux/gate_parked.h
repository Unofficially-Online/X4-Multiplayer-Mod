/* Linux Parked Host (presentation/render/parked twin): skip X4::FrameTick's draw/present pass on a headless server.
 *
 * Linux X4 9.00 (611726 BuildID 77cf7ac0..., 634655 BuildID 74509410... via LX() segment +0x100)
 * inside X4::FrameTick (611726: 0x2024fc0):
 *   0x2025162: cmp byte ptr [rbx+0x200], 0  (1st test: uploads, RenderFrameData_Reset, buffer flip - KEPT INTACT!)
 *   0x2025208: cmp byte ptr [rbx+0x200], 0  (2nd test: draw + render + present)
 *   0x202520f: 0f 84 1b 02 00 00   je  0x2025430  -> patched to:
 *              e9 1c 02 00 00 90   jmp 0x2025430 ; nop
 *   0x2025430: ResourceStreamingTick + frame end without a picture -> jmp 0x20250f3.
 *
 * Armed via Lua gate.parked(stride) (0 = skip all pictures after admission, 1..3600 = draw 1 per N steps),
 * or fallback env X4MP_LINUX_PARKED=<stride>.
 * Fail-closed: verifies exact 13-byte pin at LX(0x2025208) before patching; restores original 6 bytes in finish(). */
#ifndef X4MP_LINUX_GATE_PARKED_H
#define X4MP_LINUX_GATE_PARKED_H

#define LX_PARK_CHECK_VA   0x2025208u
#define LX_PARK_BRANCH_VA  0x202520fu
#define LX_PARK_STRIDE_MAX 3600u
#define LX_PARK_STOP_REASON 245u

static const unsigned char lx_park_pin[13] = {
    0x80, 0xbb, 0x00, 0x02, 0x00, 0x00, 0x00, /* cmp byte ptr [rbx+0x200], 0 */
    0x0f, 0x84, 0x1b, 0x02, 0x00, 0x00        /* je  0x2025430 */
};
static const unsigned char lx_park_orig[6] = {0x0f, 0x84, 0x1b, 0x02, 0x00, 0x00};
static const unsigned char lx_park_jmp[6]  = {0xe9, 0x1c, 0x02, 0x00, 0x00, 0x90};

static int lx_park_env_checked;
static int lx_park_armed;
static int lx_park_pins_checked;
static volatile LONG lx_park_patched;
static volatile LONG64 lx_park_failures;
static unsigned lx_park_stride;
static uint64_t lx_park_skipped;
static uint64_t lx_park_drawn;
static const char *lx_park_stage = "off";
static const char *lx_park_why = "-";

static int lx_park_fail(const char *why) {
    lx_park_why = why;
    lx_park_stage = "failed";
    __atomic_fetch_add(&lx_park_failures, 1, __ATOMIC_SEQ_CST);
    return 0;
}

static int lx_park_write_bytes(const unsigned char want[6], const unsigned char put[6]) {
    unsigned char *site = (unsigned char *)LX(LX_PARK_BRANCH_VA);
    if (!site || memcmp(site, want, 6) != 0) {
        return 0;
    }
    uintptr_t page = (uintptr_t)site & ~(uintptr_t)4095u;
    size_t span = ((uintptr_t)site + 6u - page > 4096u) ? 8192u : 4096u;
    if (mprotect((void *)page, span, PROT_READ | PROT_WRITE | PROT_EXEC) != 0) {
        return 0;
    }
    memcpy(site, put, 6);
    __builtin___clear_cache((char *)site, (char *)site + 6);
    mprotect((void *)page, span, PROT_READ | PROT_EXEC);
    return 1;
}

static int lx_park_configure(double stride, int started) {
    if (!isfinite(stride) || floor(stride) != stride || stride < 0.0 || stride > (double)LX_PARK_STRIDE_MAX) {
        return 0;
    }
    unsigned u = (unsigned)stride;
    if (started) {
        return lx_park_armed && lx_park_stride == u;
    }
    lx_park_stride = u;
    lx_park_armed = 1;
    lx_park_pins_checked = 0;
    lx_park_stage = "armed";
    lx_park_why = "-";
    lx_park_skipped = 0;
    lx_park_drawn = 0;
    __atomic_store_n(&lx_park_failures, 0, __ATOMIC_SEQ_CST);
    return 1;
}

static void lx_park_env_once(void) {
    if (lx_park_env_checked || lx_park_armed) {
        return;
    }
    lx_park_env_checked = 1;
    const char *env = getenv("X4MP_LINUX_PARKED");
    if (!env || !env[0]) {
        return;
    }
    char *end = NULL;
    unsigned long val = strtoul(env, &end, 10);
    if (!end || *end != '\0' || val > (unsigned long)LX_PARK_STRIDE_MAX) {
        return;
    }
    (void)lx_park_configure((double)val, 0);
}

static int lx_park_step(uint64_t tick) {
    lx_park_env_once();
    if (!lx_park_armed) {
        return 1;
    }
    if (__atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST) != 0) {
        return 0;
    }
    if (lx_park_pins_checked == 0) {
        unsigned char *check = (unsigned char *)LX(LX_PARK_CHECK_VA);
        lx_park_pins_checked = (check && memcmp(check, lx_park_pin, sizeof(lx_park_pin)) == 0) ? 1 : -1;
    }
    if (lx_park_pins_checked != 1) {
        return lx_park_fail("pins");
    }
    int draw = (lx_park_stride != 0 && (tick % (uint64_t)lx_park_stride) == 0);
    if (draw) {
        if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) != 0) {
            if (!lx_park_write_bytes(lx_park_jmp, lx_park_orig)) {
                return lx_park_fail("site_lost");
            }
            __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            unsigned char *site = (unsigned char *)LX(LX_PARK_BRANCH_VA);
            if (!site || memcmp(site, lx_park_orig, 6) != 0) {
                return lx_park_fail("site_foreign");
            }
        }
        ++lx_park_drawn;
    } else {
        if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) == 0) {
            __atomic_store_n(&lx_park_patched, 1, __ATOMIC_SEQ_CST);
            if (!lx_park_write_bytes(lx_park_orig, lx_park_jmp)) {
                __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
                return lx_park_fail("site_foreign");
            }
        } else {
            unsigned char *site = (unsigned char *)LX(LX_PARK_BRANCH_VA);
            if (!site || memcmp(site, lx_park_jmp, 6) != 0) {
                return lx_park_fail("site_lost");
            }
        }
        ++lx_park_skipped;
    }
    lx_park_stage = "active";
    return 1;
}

static int lx_park_check(void) {
    return !lx_park_armed || __atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST) == 0;
}

static int lx_park_restore(void) {
    if (__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST) != 0) {
        if (lx_park_write_bytes(lx_park_jmp, lx_park_orig)) {
            __atomic_store_n(&lx_park_patched, 0, __ATOMIC_SEQ_CST);
        } else {
            (void)lx_park_fail("restore");
            return 0;
        }
    }
    return 1;
}

static int lua_parked(lua_State *L) {
    double stride = p_lua_tonumber(L, 1);
    int started = installed || stats.active || stats.issued != 0;
    p_lua_pushnumber(L, lx_park_configure(stride, started) ? 1.0 : 0.0);
    return 1;
}

static int lua_parked_status(lua_State *L) {
    char out[256];
    int n = snprintf(out, sizeof(out),
                     "stage=%s stride=%u patched=%ld skipped=%llu drawn=%llu failures=%lld why=%s",
                     lx_park_stage, lx_park_stride,
                     (long)__atomic_load_n(&lx_park_patched, __ATOMIC_SEQ_CST),
                     (unsigned long long)lx_park_skipped, (unsigned long long)lx_park_drawn,
                     (long long)__atomic_load_n(&lx_park_failures, __ATOMIC_SEQ_CST),
                     lx_park_why);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

#endif
