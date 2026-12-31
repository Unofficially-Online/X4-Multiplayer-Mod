/* UI lazy, part: the install, the tick check (stop 170) and the restore.
 * Each target's first bytes jump to an entry stub on our page; its trampoline holds X4's stolen bytes. */

/* ---- Install, check, restore ---- */

#include "presentation/ui/replay/ui_lazy/c_kept_code.h"

/* X4's bytes back at the stop; a target no longer ours stays as it is. */
static void ul_restore(void) {
    if (!ul_installed) {
        return;
    }
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        if (!((ul_done >> i) & 1u) || ul_state(i) != 1) {
            continue;
        }
        unsigned char now[5], orig[5];
        read_local(X4P(ul_targets[i].rva), now, 5);
        memcpy(orig, ul_page + UL_STUB * i, 5);
        if (view_cas_bytes(ul_targets[i].rva, now, orig, 5)) {
            ul_done &= ~(1u << i);
        }
    }
    if (!ul_done) {
        ul_installed = 0;
        ul_restored = 1;
        ul_mode = UL_OFF;
    }
}
#include "presentation/ui/replay/ui_lazy/c_kept_module.h"
/* Before the snapshot load and the first admitted frame, on the MoveWorker. */
static int ul_arm(int mode) {
    if (ul_installed) {
        return stats.active && ul_mode == mode;
    }
    if (mode != UL_OBSERVE && mode != UL_BLOCK && mode != UL_KEY) {
        ul_stage = "mode";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!world_identity_installed) {
        ul_stage = "needs";
        return 0;
    }
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        if (ul_state(i) != 0) {
            ul_stage = "pins";
            return 0;
        }
    }
    if (!ul_from_lua_fn && !ul_lua_module()) {
        ul_stage = "lua";
        return 0;
    }
    if (!ul_ring) {
        ul_ring = VirtualAlloc(NULL, sizeof(ul_row_t) * UL_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(ul_ring);
    }
    if (!ul_page) {
        ul_page = ul_alloc_page();
    }
    if (!ul_ring || !ul_page) {
        ul_stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ul_page, 0x1000, PAGE_READWRITE, &old)) {
        ul_stage = "page";
        return 0;
    }
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        ul_write_code(ul_page + UL_STUB * i, i, X4P(ul_targets[i].rva));
    }
    if (!VirtualProtect(ul_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        ul_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ul_page, 0x1000);
    memset(ul_lua, 0, sizeof(ul_lua));
    memset(ul_sim, 0, sizeof(ul_sim));
    memset(ul_callers, 0, sizeof(ul_callers));
    ul_callers_full = 0;
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        ul_other[i] = 0;
    }
    ul_blocked = ul_unmapped = ul_unkeyed = ul_early = 0;
    memset(ul_keyed, 0, sizeof(ul_keyed));
    ul_rows = 0;
    ul_failures = 0;
    ul_restored = 0;
    ul_map_blocked = ul_map_passed = 0;
    ul_need_clear();
    ul_note_clear();
    ul_money_clear();
    ul_reserved_clear();
    ul_display_blocked = ul_display_passed = 0;
    memset(ul_display_target, 0, sizeof(ul_display_target));
    ul_mode = mode;
    ul_installed = 1;
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        unsigned char orig[5], patch[5] = {0xe9};
        int32_t d = ul_rel(i);
        memcpy(orig, X4P(ul_targets[i].rva), 5);
        memcpy(patch + 1, &d, 4);
        if (!view_cas_bytes(ul_targets[i].rva, orig, patch, 5)) {
            ul_stage = "cas";
            ul_restore();
            ul_installed = 0;
            ul_mode = UL_OFF;
            return 0;
        }
        ul_done |= 1u << i;
    }
    ul_stage = "armed";
    return 1;
}
static int ul_owned(void) {
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        if ((ul_done >> i) & 1u && (ul_state(i) != 1 || !ul_code_ok(i))) {
            return 0;
        }
    }
    return 1;
}
/* The tick check: 0 stops with 170 (stage site_changed). */
static int ul_check(void) {
    if (InterlockedCompareExchange64(&ul_failures, 0, 0)) {
        return 0;
    }
    if (!ul_owned()) {
        ul_stage = "site_changed";
        InterlockedIncrement64(&ul_failures);
        return 0;
    }
    return 1;
}
