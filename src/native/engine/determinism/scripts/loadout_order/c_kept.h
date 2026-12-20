/* Loadout order, kept C part (included by loadout_order.h in the C build and by rust.h in the Rust build):
 * the entries' table, the call stubs and rest-loop detours written as machine code on a near page, the site
 * states, pins, the rel32 and 5-byte swaps and the restore. They call the Rust entries and ll_rest by their
 * C names. RESHAPE CORE-REQUESTS: loadout_order. */

static const ll_fn ll_entries[LL_CALLS] = {ll_wares_entry, ll_ammo_entry,     ll_deployable_entry,
                                           ll_unit_entry,  ll_existing_entry, ll_pick_entry};

/* ---- Stubs and install ---- */

/* The Linux gate has its own stubs, install and checks. */
#ifndef LL_OWN_PLATFORM
static void ll_write_stub(unsigned char *p, unsigned i) {
    static const unsigned char code[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *t = (void *)ll_entries[i];
    memcpy(p, code, 6);
    memcpy(p + 6, &t, 8);
}
/* Reached by jmp at the start of the rest loop, stack aligned as there:
 * 0x503349: map r10, todo ebx, left r11d (read back at 0x5033e4);
 * 0x5043ce: map [rbp+0x57], todo and left r10d (read back at 0x504464).
 * The loops' volatile registers are not used after them. */
static void ll_write_detour(unsigned char *p, unsigned j, const void *exit) {
    static const unsigned char head0[8] = {0x4c, 0x89, 0xd1, 0x89, 0xda,
                                           0x45, 0x89, 0xd8}; /* mov rcx,r10; mov edx,ebx; mov r8d,r11d */
    static const unsigned char head1[10] = {
            0x48, 0x8b, 0x4d, 0x57, 0x44,
            0x89, 0xd2, 0x45, 0x89, 0xd0}; /* mov rcx,[rbp+0x57]; mov edx,r10d; mov r8d,r10d */
    unsigned n = 0;
    int32_t d;
    void *entry = (void *)ll_rest;
    memset(p, 0xcc, LL_DETOUR_STUB);
    if (j == 0) {
        memcpy(p, head0, sizeof(head0));
        n = sizeof(head0);
    } else {
        memcpy(p, head1, sizeof(head1));
        n = sizeof(head1);
    }
    p[n++] = 0x41;
    p[n++] = 0xb9;
    p[n++] = (unsigned char)j;
    p[n++] = 0;
    p[n++] = 0;
    p[n++] = 0; /* mov r9d,j */
    p[n++] = 0x48;
    p[n++] = 0x83;
    p[n++] = 0xec;
    p[n++] = 0x20; /* sub rsp,0x20 */
    p[n++] = 0xff;
    p[n++] = 0x15;
    d = (int32_t)(0x30 - (n + 4));
    memcpy(p + n, &d, 4);
    n += 4; /* call [rip] -> +0x30 */
    p[n++] = 0x48;
    p[n++] = 0x83;
    p[n++] = 0xc4;
    p[n++] = 0x20; /* add rsp,0x20 */
    p[n++] = 0x41;
    p[n++] = 0x89;
    p[n++] = j == 0 ? 0xc3 : 0xc2; /* mov r11d/r10d,eax */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(0x38 - (n + 4));
    memcpy(p + n, &d, 4);
    n += 4; /* jmp [rip] -> +0x38 */
    memcpy(p + 0x30, &entry, 8);
    memcpy(p + 0x38, &exit, 8);
}
static unsigned char *ll_detour_stub(unsigned j) {
    return ll_page + LL_DETOUR_BASE + LL_DETOUR_STUB * j;
}
static unsigned char *ll_gl_stub(void) {
    return ll_page + LL_GL_STUB_BASE;
}
static int32_t ll_call_rel(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(ll_calls[i].site) + 5));
}
static int32_t ll_detour_rel(unsigned j) {
    return (int32_t)((intptr_t)ll_detour_stub(j) - (intptr_t)(X4P(ll_detours[j].site) + 5));
}
static int32_t ll_gl_rel(void) {
    return (int32_t)((intptr_t)ll_gl_stub() - (intptr_t)(X4P(LL_GL_SITE) + 5));
}
/* 0 original, 1 ours, -1 anything else. */
static int ll_call_state(unsigned i) {
    unsigned char now[5];
    if (!read_local(X4P(ll_calls[i].site), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 1, 4);
    if (d == ll_call_rel(i, X4P(ll_calls[i].target))) {
        return 0;
    }
    if (ll_page && d == ll_call_rel(i, ll_page + LL_STUB * i)) {
        return 1;
    }
    return -1;
}
static int ll_detour_state(unsigned j) {
    unsigned char now[5];
    if (!read_local(X4P(ll_detours[j].site), now, 5)) {
        return -1;
    }
    if (!memcmp(now, ll_detours[j].orig, 5)) {
        return 0;
    }
    if (ll_page && now[0] == 0xe9) {
        int32_t d;
        memcpy(&d, now + 1, 4);
        if (d == ll_detour_rel(j)) {
            return 1;
        }
    }
    return -1;
}
static int ll_gl_state(void) {
    unsigned char now[5], orig[5];
    if (!read_local(X4P(LL_GL_SITE), now, 5)) {
        return -1;
    }
    ll_gl_orig(orig);
    if (!memcmp(now, orig, 5)) {
        return 0;
    }
    if (ll_page && now[0] == 0xe9) {
        int32_t d;
        memcpy(&d, now + 1, 4);
        if (d == ll_gl_rel()) {
            return 1;
        }
    }
    return -1;
}
static int ll_pins(void) {
    for (unsigned i = 0; i < LL_CALLS; i++) {
        unsigned char copy[0x20];
        if (ll_call_state(i) < 0 || !read_local(X4P(ll_calls[i].site) - 0x10, copy, sizeof(copy))) {
            return 0;
        }
        int32_t d = ll_call_rel(i, X4P(ll_calls[i].target));
        memcpy(copy + 0x11, &d, 4);
        if (!hash_ok(copy, sizeof(copy), ll_calls[i].sha)) {
            return 0;
        }
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        unsigned char copy[LL_PIN_MAX];
        unsigned size = ll_detours[j].exit - ll_detours[j].site;
        if (ll_detour_state(j) < 0 || size > sizeof(copy) ||
            !read_local(X4P(ll_detours[j].site), copy, size)) {
            return 0;
        }
        memcpy(copy, ll_detours[j].orig, 5);
        if (!hash_ok(copy, size, ll_detours[j].sha)) {
            return 0;
        }
    }
    {
        int st = ll_gl_state();
        if (st < 0 || !ll_gl_pin(X4P(LL_GL_SITE), st == 1)) {
            return 0;
        }
    }
    return 1;
}
static unsigned char *ll_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(0x480000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int ok = 1;
            for (unsigned i = 0; i < LL_CALLS && ok; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(ll_calls[i].site) + 5);
                ok = d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000;
            }
            for (unsigned j = 0; j < LL_DETOURS && ok; j++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(ll_detours[j].site) + 5);
                ok = d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000;
            }
            if (ok) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(LL_GL_SITE) + 5);
                ok = d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000;
            }
            if (ok) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int ll_call_cas(unsigned i, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(ll_calls[i].site + 1, e, v, 4);
}
static void ll_restore(void) {
    if (!ll_installed) {
        return;
    }
    for (unsigned i = 0; i < LL_CALLS; i++) {
        if ((ll_done >> i) & 1u && ll_call_state(i) == 1 &&
            ll_call_cas(i, ll_call_rel(i, ll_page + LL_STUB * i), ll_call_rel(i, X4P(ll_calls[i].target)))) {
            ll_done &= ~(1u << i);
        }
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        if (!((ll_done >> (LL_CALLS + j)) & 1u) || ll_detour_state(j) != 1) {
            continue;
        }
        unsigned char now[5];
        memcpy(now, X4P(ll_detours[j].site), 5);
        if (view_cas_bytes(ll_detours[j].site, now, ll_detours[j].orig, 5)) {
            ll_done &= ~(1u << (LL_CALLS + j));
        }
    }
    if (((ll_done >> LL_GL_BIT) & 1u) && ll_gl_state() == 1) {
        unsigned char now[5], orig[5];
        memcpy(now, X4P(LL_GL_SITE), 5);
        ll_gl_orig(orig);
        if (view_cas_bytes(LL_GL_SITE, now, orig, 5)) {
            ll_done &= ~(1u << LL_GL_BIT);
        }
    }
    if (!ll_done) {
        ll_installed = 0;
        ll_restored = 1;
        ll_mode = LL_OFF;
    }
}
#endif
