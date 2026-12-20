/* Loadout order, kept C part (included by loadout_order.h in the C build and by rust.h in the Rust build):
 * the stubs written onto the page, their unwind entries, the arming, the per-tick ownership and check. They
 * read and write the Rust state by its C names. RESHAPE CORE-REQUESTS: loadout_order. */

#ifndef LL_OWN_PLATFORM
static void ll_write_code(void) {
    for (unsigned i = 0; i < LL_CALLS; i++) {
        ll_write_stub(ll_page + LL_STUB * i, i);
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        ll_write_detour(ll_detour_stub(j), j, X4P(ll_detours[j].exit));
    }
    ll_gl_write_stub(ll_gl_stub(), (const void *)ll_upgrade_groups_entry, X4P(LL_GL_BACK));
}
/* The detours' unwind entries (x4/unwind.h): each runs in its loop's frame (jumped to), sub rsp,0x20 after
 * its moves; GenerateLoadout's entry stub runs at function entry (offset 0), sub rsp,0x48 at byte 4. */
static int ll_unwind(void) {
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        const unwind_op_t ops[1] = {UNWIND_ALLOC((j == 0 ? 8u : 10u) + 10u, 0x20)};
        if (!unwind_stub_add("loadout_order", ll_detour_stub(j), LL_DETOUR_STUB, ll_detours[j].site, ops,
                             1)) {
            return 0;
        }
    }
    {
        const unwind_op_t gl_ops[1] = {UNWIND_ALLOC(4u, 0x48)};
        if (!unwind_stub_add("loadout_order", ll_gl_stub(), LL_GL_STUB_SIZE, LL_GL_SITE, gl_ops, 1)) {
            return 0;
        }
    }
    return 1;
}
/* Before the snapshot load and the first admitted frame, on the MoveWorker; a rerun with the same mode is
 * accepted. */
static int ll_arm(int mode) {
    if (ll_installed) {
        return stats.active && ll_mode == mode;
    }
    if (mode != LL_OBSERVE && mode != LL_CANONICAL) {
        ll_stage = "mode";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (ll_to && !world_identity_installed) {
        ll_stage = "needs";
        return 0;
    }
    for (unsigned i = 0; i < LL_CALLS; i++) {
        if (ll_call_state(i) != 0) {
            ll_stage = "pins";
            return 0;
        }
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        if (ll_detour_state(j) != 0) {
            ll_stage = "pins";
            return 0;
        }
    }
    if (ll_gl_state() != 0) {
        ll_stage = "pins";
        return 0;
    }
    if (!ll_pins()) {
        ll_stage = "pins";
        return 0;
    }
    if (!ll_ring) {
        ll_ring = VirtualAlloc(NULL, sizeof(ll_row_t) * LL_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(ll_ring);
    }
    if (!ll_page) {
        ll_page = ll_alloc_page();
    }
    if (!ll_ring || !ll_page) {
        ll_stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ll_page, 0x1000, PAGE_READWRITE, &old)) {
        ll_stage = "page";
        return 0;
    }
    ll_write_code();
    if (!VirtualProtect(ll_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        ll_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ll_page, 0x1000);
    if (!ll_unwind()) {
        ll_stage = "unwind";
        return 0;
    }
    memset(ll_count, 0, sizeof(ll_count));
    ll_rests = ll_moved = ll_relinked = 0;
    ll_rows = 0;
    ll_failures = 0;
    ll_restored = 0;
    ll_mode = mode;
    ll_installed = 1;
    for (unsigned i = 0; i < LL_CALLS; i++) {
        if (!ll_call_cas(i, ll_call_rel(i, X4P(ll_calls[i].target)), ll_call_rel(i, ll_page + LL_STUB * i))) {
            ll_stage = "cas";
            ll_restore();
            ll_installed = 0;
            ll_mode = LL_OFF;
            return 0;
        }
        ll_done |= 1u << i;
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        unsigned char patch[5] = {0xe9};
        int32_t d = ll_detour_rel(j);
        memcpy(patch + 1, &d, 4);
        if (!view_cas_bytes(ll_detours[j].site, ll_detours[j].orig, patch, 5)) {
            ll_stage = "cas";
            ll_restore();
            ll_installed = 0;
            ll_mode = LL_OFF;
            return 0;
        }
        ll_done |= 1u << (LL_CALLS + j);
    }
    {
        unsigned char orig[5], patch[5] = {0xe9};
        int32_t d = ll_gl_rel();
        ll_gl_orig(orig);
        memcpy(patch + 1, &d, 4);
        if (!view_cas_bytes(LL_GL_SITE, orig, patch, 5)) {
            ll_stage = "cas";
            ll_restore();
            ll_installed = 0;
            ll_mode = LL_OFF;
            return 0;
        }
        ll_done |= 1u << LL_GL_BIT;
    }
    ll_stage = "armed";
    return 1;
}
static int ll_owned(void) {
    for (unsigned i = 0; i < LL_CALLS; i++) {
        if ((ll_done >> i) & 1u) {
            unsigned char want[14];
            ll_write_stub(want, i);
            if (ll_call_state(i) != 1 || memcmp(ll_page + LL_STUB * i, want, 14)) {
                return 0;
            }
        }
    }
    for (unsigned j = 0; j < LL_DETOURS; j++) {
        if ((ll_done >> (LL_CALLS + j)) & 1u) {
            unsigned char want[LL_DETOUR_STUB];
            ll_write_detour(want, j, X4P(ll_detours[j].exit));
            if (ll_detour_state(j) != 1 || memcmp(ll_detour_stub(j), want, LL_DETOUR_STUB)) {
                return 0;
            }
        }
    }
    if ((ll_done >> LL_GL_BIT) & 1u) {
        unsigned char want[LL_GL_STUB_SIZE];
        ll_gl_write_stub(want, (const void *)ll_upgrade_groups_entry, X4P(LL_GL_BACK));
        if (ll_gl_state() != 1 || memcmp(ll_gl_stub(), want, LL_GL_STUB_SIZE)) {
            return 0;
        }
    }
    return 1;
}
static int ll_check(void) {
    if (InterlockedCompareExchange64(&ll_failures, 0, 0)) {
        return 0;
    }
    const char *why = !ll_owned() ? "site_changed" : !ll_pins() ? "block_changed" : NULL;
    if (why) {
        ll_stage = why;
        InterlockedIncrement64(&ll_failures);
        return 0;
    }
    return 1;
}
#endif
