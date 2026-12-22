/* View events on Native Linux ELF64 (611726 & 634655): the Linux twin of determinism/attention/view_events.h
 * (native_gate_view_events). Drops the four client-local camera view switch events (cockpit, external,
 * external_target, floating) before EventSource::PostEvent so pressing camera view keys on one client
 * never fires MD frames on that client alone.
 *
 * Verified ELF64 611726 sites (all inside 0xbd1b1e..0x2241ef8, delta +256 on 634655; vtables delta 0):
 *   EventSource::PostEvent: 0x16c5fe0 (rdi=source, rsi=event, xmm0=time, dl=immediate)
 *   0 cockpit:         lea 0x1d7ef85 (block 0x1d7ef80), call 0x1d7ef8f, after 0x1d7ef94, vt 0x3b82cc8
 *   1 external:        lea 0x1d7e994 (block 0x1d7e990), call 0x1d7e99e, after 0x1d7e9a3, vt 0x3b82d10
 *   2 external_target: lea 0x1d7def2 (block 0x1d7def0), call 0x1d7defc, after 0x1d7df01, vt 0x3b82d58
 *   3 floating:        call 0x1d7e516 (block 0x1d7e510), lea 0x1d7e50c, after 0x1d7e51b, vt 0x3b82da0
 * Included by gate_linux.c only. */

#define LX_VEV_KINDS 4u
#define LX_VEV_POST_VA 0x16c5fe0u

typedef uintptr_t (*lx_vev_post_fn)(unsigned char *source, unsigned char *event, double time,
                                    unsigned char immediate);
typedef void (*lx_vev_dtor_fn)(void *event);

static const struct {
    uint32_t lea_va, call_va, after_va, patch_va, block_va, vtable_va;
    unsigned char patch_is_call;
    unsigned stub_off;
    const char *name;
} lx_vev_sites[LX_VEV_KINDS] = {
        {0x1d7ef85u, 0x1d7ef8fu, 0x1d7ef94u, 0x1d7ef85u, 0x1d7ef80u, 0x3b82cc8u, 0u, 0x00u, "cockpit"},
        {0x1d7e994u, 0x1d7e99eu, 0x1d7e9a3u, 0x1d7e994u, 0x1d7e990u, 0x3b82d10u, 0u, 0x30u, "external"},
        {0x1d7def2u, 0x1d7defcu, 0x1d7df01u, 0x1d7def2u, 0x1d7def0u, 0x3b82d58u, 0u, 0x60u, "external_target"},
        {0x1d7e50cu, 0x1d7e516u, 0x1d7e51bu, 0x1d7e516u, 0x1d7e510u, 0x3b82da0u, 1u, 0x90u, "floating"},
};

static volatile LONG lx_vev_on;
static int lx_vev_installed;
static unsigned lx_vev_swapped;
static const char *lx_vev_why = "-";
static unsigned char *lx_vev_page;
static unsigned char lx_vev_orig[LX_VEV_KINDS][5];
static unsigned char lx_vev_patched[LX_VEV_KINDS][5];
static lx_vev_post_fn lx_vev_native_post;
static lx_vev_dtor_fn lx_vev_dtors[LX_VEV_KINDS];
static volatile LONG64 lx_vev_dropped[LX_VEV_KINDS], lx_vev_passed;

static int lx_vev_kind(const unsigned char *event) {
    uintptr_t vt = 0;
    if (!event || !gate_read_local(event, &vt, 8)) {
        return -1;
    }
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        if (vt == (uintptr_t)LX(lx_vev_sites[i].vtable_va)) {
            return (int)i;
        }
    }
    return -1;
}

static uintptr_t lx_vev_post(unsigned char *source, unsigned char *event, double time,
                             unsigned char immediate) {
    const int k = InterlockedCompareExchange(&lx_vev_on, 0, 0) ? lx_vev_kind(event) : -1;
    if (k >= 0 && lx_vev_dtors[k]) {
        InterlockedIncrement64(&lx_vev_dropped[k]);
        lx_vev_dtors[k](event);
        return 0;
    }
    InterlockedIncrement64(&lx_vev_passed);
    return lx_vev_native_post(source, event, time, immediate);
}

static int lx_vev_rel(const unsigned char *from_end, const void *to, int32_t *out) {
    intptr_t d = (intptr_t)to - (intptr_t)from_end;
    if (d != (intptr_t)(int32_t)d) {
        return 0;
    }
    *out = (int32_t)d;
    return 1;
}

static int lx_vev_pins(void) {
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        unsigned char seq[15];
        if (!gate_read_local(LX(lx_vev_sites[i].lea_va), seq, sizeof(seq))) {
            return 0;
        }
        /* lea rax, [rip+disp32] (48 8d 05 <disp32>) -> LX(vtable_va) */
        int32_t lea_disp = 0, call_disp = 0;
        if (seq[0] != 0x48 || seq[1] != 0x8d || seq[2] != 0x05 ||
            !lx_vev_rel(LX(lx_vev_sites[i].lea_va) + 7, LX(lx_vev_sites[i].vtable_va), &lea_disp) ||
            memcmp(seq + 3, &lea_disp, 4)) {
            return 0;
        }
        /* mov [rsi], rax (48 89 06) */
        if (seq[7] != 0x48 || seq[8] != 0x89 || seq[9] != 0x06) {
            return 0;
        }
        /* call PostEvent (e8 <rel32>) */
        if (seq[10] != 0xe8 ||
            !lx_vev_rel(LX(lx_vev_sites[i].call_va) + 5, LX(LX_VEV_POST_VA), &call_disp) ||
            memcmp(seq + 11, &call_disp, 4)) {
            return 0;
        }
        /* Itanium ABI deleting destructor at vtable+8 */
        void *dtor = NULL;
        if (!gate_read_local(LX(lx_vev_sites[i].vtable_va) + 8, &dtor, 8) || !dtor) {
            return 0;
        }
        lx_vev_dtors[i] = (lx_vev_dtor_fn)dtor;
        memcpy(lx_vev_orig[i], lx_vev_sites[i].patch_is_call ? (seq + 10) : seq, 5);
    }
    return 1;
}

static int lx_vev_write_stubs(unsigned char *page) {
    unsigned char buf[0xc0];
    memset(buf, 0xcc, sizeof(buf));
    void *fn = (void *)lx_vev_post;
    memcpy(buf + 0xb0, &fn, 8);
    int32_t r = 0;
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        unsigned p = lx_vev_sites[i].stub_off;
        if (lx_vev_sites[i].patch_is_call) {
            /* jmp [rip + slot] */
            buf[p++] = 0xff;
            buf[p++] = 0x25;
            if (!lx_vev_rel(page + p + 4, page + 0xb0, &r)) {
                return 0;
            }
            memcpy(buf + p, &r, 4);
            p += 4;
        } else {
            /* movabs rax, LX(vtable_va); mov [rsi], rax; call [rip + slot]; jmp LX(after_va) */
            uint64_t vt = (uint64_t)(uintptr_t)LX(lx_vev_sites[i].vtable_va);
            buf[p++] = 0x48;
            buf[p++] = 0xb8;
            memcpy(buf + p, &vt, 8);
            p += 8;
            buf[p++] = 0x48;
            buf[p++] = 0x89;
            buf[p++] = 0x06;
            buf[p++] = 0xff;
            buf[p++] = 0x15;
            if (!lx_vev_rel(page + p + 4, page + 0xb0, &r)) {
                return 0;
            }
            memcpy(buf + p, &r, 4);
            p += 4;
            buf[p++] = 0xe9;
            if (!lx_vev_rel(page + p + 4, LX(lx_vev_sites[i].after_va), &r)) {
                return 0;
            }
            memcpy(buf + p, &r, 4);
            p += 4;
        }
    }
    memcpy(page, buf, sizeof(buf));
    return 1;
}

static int lx_vev_swap5(unsigned i, const unsigned char expected5[5], const unsigned char value5[5]) {
    unsigned char cur[16], want[16];
    const unsigned at = lx_vev_sites[i].patch_va - lx_vev_sites[i].block_va;
    if (at > 11u || !gate_read_local(LX(lx_vev_sites[i].block_va), cur, 16) ||
        memcmp(cur + at, expected5, 5)) {
        return 0;
    }
    memcpy(want, cur, 16);
    memcpy(want + at, value5, 5);
    unsigned __int128 e, v;
    memcpy(&e, cur, 16);
    memcpy(&v, want, 16);
    return gate_code_swap128(LX(lx_vev_sites[i].block_va), e, v);
}

static void lx_vev_restore(void) {
    InterlockedExchange(&lx_vev_on, 0);
    if (!lx_vev_installed) {
        return;
    }
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        if ((lx_vev_swapped & (1u << i)) && lx_vev_swap5(i, lx_vev_patched[i], lx_vev_orig[i])) {
            lx_vev_swapped &= ~(1u << i);
        }
    }
    if (!lx_vev_swapped) {
        lx_vev_installed = 0;
    }
}

static int lx_vev_arm(void) {
    if (lx_vev_installed) {
        InterlockedExchange(&lx_vev_on, 1);
        return 1;
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_vev_why = "late";
        return 0;
    }
    if (!lx_vev_pins()) {
        lx_vev_why = "site";
        return 0;
    }
    if (!lx_vev_page) {
        lx_vev_page = gate_near_page(LX(lx_vev_sites[0].patch_va));
    }
    if (!lx_vev_page) {
        lx_vev_why = "page";
        return 0;
    }
    if (mprotect(lx_vev_page, GATE_PAGE, PROT_READ | PROT_WRITE) ||
        !lx_vev_write_stubs(lx_vev_page) ||
        mprotect(lx_vev_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_vev_why = "page";
        return 0;
    }
    lx_vev_native_post = (lx_vev_post_fn)(void *)LX(LX_VEV_POST_VA);
    memset((void *)lx_vev_dropped, 0, sizeof(lx_vev_dropped));
    lx_vev_passed = 0;
    lx_vev_swapped = 0;
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        int32_t rel = 0;
        if (!lx_vev_rel(LX(lx_vev_sites[i].patch_va) + 5, lx_vev_page + lx_vev_sites[i].stub_off, &rel)) {
            lx_vev_installed = 1;
            lx_vev_restore();
            lx_vev_why = "page";
            return 0;
        }
        lx_vev_patched[i][0] = lx_vev_sites[i].patch_is_call ? 0xe8 : 0xe9;
        memcpy(lx_vev_patched[i] + 1, &rel, 4);
        if (!lx_vev_swap5(i, lx_vev_orig[i], lx_vev_patched[i])) {
            lx_vev_installed = 1;
            lx_vev_restore();
            lx_vev_why = "install";
            return 0;
        }
        lx_vev_swapped |= 1u << i;
    }
    lx_vev_installed = 1;
    lx_vev_why = "-";
    InterlockedExchange(&lx_vev_on, 1);
    return 1;
}

static int lx_vev_status(char *out, size_t size) {
    long long d0 = (long long)InterlockedCompareExchange64(&lx_vev_dropped[0], 0, 0);
    long long d1 = (long long)InterlockedCompareExchange64(&lx_vev_dropped[1], 0, 0);
    long long d2 = (long long)InterlockedCompareExchange64(&lx_vev_dropped[2], 0, 0);
    long long d3 = (long long)InterlockedCompareExchange64(&lx_vev_dropped[3], 0, 0);
    long long passed = (long long)InterlockedCompareExchange64(&lx_vev_passed, 0, 0);
    int n = snprintf(out, size,
                     "on=%d installed=%d dropped=%lld/%lld/%lld/%lld passed=%lld why=%s",
                     (int)InterlockedCompareExchange(&lx_vev_on, 0, 0), lx_vev_installed,
                     d0, d1, d2, d3, passed, lx_vev_why);
    return n > 0 && (size_t)n < size ? n : 0;
}

static int lua_view_events(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && on == 1.0 && lx_vev_arm() ? 1 : 0);
    return 1;
}

static int lua_view_events_status(lua_State *L) {
    char out[256];
    int n = accept_ui() ? lx_vev_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
