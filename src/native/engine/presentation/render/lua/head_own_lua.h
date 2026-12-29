/* Head own, Lua surface: gate.head_own(1|2), gate.head_own_status().
 * The probe arms presentation/render/head_own.h before the first tick and reads its row.
 * Turn on: native_gate_head_own (on in every session; 'observe' only counts).
 * History: docs/native/history/head_own.md */

#ifndef X4MP_RUST_HEAD_OWN /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (all from tools/dev/native_gate_probe.lua, UI thread).
 *   lua_head_own(1|2[+4])    1 on, 2 'observe'; +4 the teleport's resets stay X4's; 1 armed
 *   lua_head_own_status()    the HEAD_OWN row */

/* ---- Lua bindings ---- */

static int lua_head_own(lua_State *L) {
    double mode = p_lua_tonumber(L, 1);
    const int known = mode == 1 || mode == 2 || mode == 5 || mode == 6;
    p_lua_pushnumber(L, accept_ui() && known && hown_arm((int)mode));
    return 1;
}
static int lua_head_own_status(lua_State *L) {
    char out[2048];
    out[0] = 0;
    int n = srow_done("head_own_status", out, sizeof(out), accept_ui() ? hown_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/render/head_own/rust_check.h"
#endif
#else
#include "presentation/render/head_own/rust_lua.h"
#endif
