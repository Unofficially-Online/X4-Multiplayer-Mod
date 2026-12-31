/* UI lazy, Lua surface: gate.ui_lazy(mode[, from, to]), its callers, status and rows.
 * The probe arms presentation/ui/replay/ui_lazy.h before the snapshot load and reads its rows.
 * Turn on: native_gate_ui_lazy = 'key' (on in every session); native_gate_ui_lazy_rows = {from, to} for rows.
 * History: docs/native/history/ui_lazy.md */

#ifndef X4MP_RUST_UI_LAZY /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (all from tools/dev/native_gate_probe.lua, UI thread).
 *   lua_ui_lazy(mode, from, to)   'key', 'block' or 'observe'; from..to the ticks whose every call is a row
 *   lua_ui_lazy_callers()         the simulation's calls per call site (UI_LAZY_CALLERS)
 *   lua_ui_lazy_status()          the ui_lazy_status row
 *   lua_ui_lazy_row(i)            UI_LAZY_ROW i, nil past the last */

/* ---- Lua bindings ---- */

static int lua_ui_lazy(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    int m = mode && length == 5 && !memcmp(mode, "block", 5)     ? UL_BLOCK
            : mode && length == 3 && !memcmp(mode, "key", 3)     ? UL_KEY
            : mode && length == 7 && !memcmp(mode, "observe", 7) ? UL_OBSERVE
                                                                 : -1;
    double from = p_lua_tonumber(L, 2), to = p_lua_tonumber(L, 3);
    int window = 1;
    if (isfinite(from) && isfinite(to) && to > 0) {
        window = from >= 1 && to >= from && to < 9007199254740992.0 && floor(from) == from &&
                 floor(to) == to && ul_window((uint64_t)from, (uint64_t)to);
    }
    p_lua_pushnumber(L, m > 0 && window && ul_arm(m));
    return 1;
}
static int lua_ui_lazy_callers(lua_State *L) {
    static char out[65536];
    out[0] = 0;
    int n = srow_done("ui_lazy_callers", out, sizeof(out),
                      accept_ui() ? ul_callers_text(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_ui_lazy_status(lua_State *L) {
    char out[2048];
    out[0] = 0;
    int n = srow_done("ui_lazy_status", out, sizeof(out), accept_ui() ? ul_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_ui_lazy_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[288];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = ul_row((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/ui_lazy/rust_check.h"
#endif
#else
#include "presentation/ui/replay/ui_lazy/rust_lua.h"
#endif
