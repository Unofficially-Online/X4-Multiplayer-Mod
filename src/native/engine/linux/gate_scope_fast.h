/* Fast scope tracking on Native Linux ELF64 (611726 & 634655):
 * eliminates glibc backtrace() / libgcc_s.so.1 DWARF unwinding (~73 calls/tick on Movement worker)
 * across gate_ui_lazy.h, gate_view_points.h, and gate_runtime_ids.h by tracking UI::CUIController::Move
 * (vtable 0x3ab4988 -> 0xa77e90) on slot 1 alongside GameRender::Move (lx_rrng_in_slot) and
 * pilot_present (lx_pres_open / lx_uirep_ui_depth).
 *
 * Self-verifying & fail-closed: each call site samples the first 16 calls plus 1-in-256 thereafter
 * against the full backtrace() path and permanently falls back to backtrace() on any mismatch.
 * Opt out via X4MP_LINUX_SCOPE_FAST=0. Included by gate_linux.c after gate_ui_replay.h. */
#ifndef X4MP_LINUX_GATE_SCOPE_FAST_H
#define X4MP_LINUX_GATE_SCOPE_FAST_H

static int lx_scope_fast_env_checked;
static int lx_scope_fast_on;
static int lx_scope_ui_installed;
static volatile LONG lx_scope_ui_depth;
static uint64_t lx_scope_ui_orig, lx_scope_ui_patched;
static lx_pres_vbi_fn lx_scope_ui_override;

static int lx_scope_fast_enabled(void) {
    if (!lx_scope_fast_env_checked) {
        lx_scope_fast_env_checked = 1;
        lx_scope_fast_on = lx_park_flag_enabled("X4MP_LINUX_SCOPE_FAST");
    }
    return lx_scope_fast_on;
}

static int lx_scope_ui_tracked(void) {
    return lx_pres_ui_installed || lx_scope_ui_installed;
}

static int lx_scope_ui_active(void) {
    return InterlockedCompareExchange(&lx_scope_ui_depth, 0, 0) > 0 ||
           InterlockedCompareExchange(&lx_uirep_ui_depth, 0, 0) > 0;
}

static void lx_scope_ui_move_hook(void *self) {
    lx_pres_vbi_fn orig =
            lx_scope_ui_override ? lx_scope_ui_override : (lx_pres_vbi_fn)(void *)LX(LX_PRES_UI_MOVE_THUNK_VA);
    InterlockedIncrement(&lx_scope_ui_depth);
    orig(self);
    InterlockedDecrement(&lx_scope_ui_depth);
}

static void lx_scope_fast_ensure(void) {
    if (!lx_scope_fast_enabled() || lx_scope_ui_installed || lx_pres_ui_installed || !image) {
        return;
    }
    uint64_t cur = 0;
    uint64_t orig = (uint64_t)x4_linux_va(LX_PRES_UI_MOVE_THUNK_VA);
    if (!gate_read_local(LX(LX_PRES_UI_ENTRY_VA), &cur, 8) || cur != orig) {
        return;
    }
    uint64_t patch = (uint64_t)(uintptr_t)lx_scope_ui_move_hook;
    if (gate_code_swap64(LX(LX_PRES_UI_ENTRY_VA), orig, patch)) {
        lx_scope_ui_orig = orig;
        lx_scope_ui_patched = patch;
        lx_scope_ui_installed = 1;
    }
}

static int lx_scope_fast_restore(void) {
    if (!lx_scope_ui_installed) {
        return 1;
    }
    if (gate_code_swap64(LX(LX_PRES_UI_ENTRY_VA), lx_scope_ui_patched, lx_scope_ui_orig)) {
        lx_scope_ui_installed = 0;
        InterlockedExchange(&lx_scope_ui_depth, 0);
        return 1;
    }
    return 0;
}

static int lx_scope_fast_status(char *out, size_t cap) {
    int n = snprintf(out, cap,
                     "scope_fast=%d ui_hook=%d ul=%llu/%llu view=%llu/%llu rid=%llu/%llu",
                     lx_scope_fast_enabled(), lx_scope_ui_installed,
                     (unsigned long long)lx_scope_ul_spared, (unsigned long long)lx_scope_ul_verified,
                     (unsigned long long)lx_scope_view_spared, (unsigned long long)lx_scope_view_verified,
                     (unsigned long long)lx_scope_rid_spared, (unsigned long long)lx_scope_rid_verified);
    return n > 0 && (size_t)n < cap ? n : 0;
}

static int lua_scope_fast_status(lua_State *L) {
    char out[256];
    int n = accept_ui() ? lx_scope_fast_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

#endif
