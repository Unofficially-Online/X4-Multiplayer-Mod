/* MD full screen, Lua surface: gate.md_fullscreen(1), gate.md_fullscreen_owner(), _status().
 * The probe arms presentation/ui/menus/md_fullscreen.h after gate.md_media(1), before the first tick.
 * Turn on: native_gate_md_fullscreen (on in every session).
 * History: docs/native/history/md_fullscreen.md */

#ifndef X4MP_RUST_MD_FULLSCREEN /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (all from tools/dev/native_gate_probe.lua, UI thread).
 *   lua_md_fullscreen(1)          1 armed
 *   lua_md_fullscreen_owner()     the slot whose full-screen cutscene is live now; 0 none or everybody's (the
 *                                 waiting save's notice); with (1) the slot whose live stream runs, 0 none
 *   lua_md_fullscreen_status()    the MD_FULLSCREEN row */

/* ---- Lua bindings ---- */

static int lua_md_fullscreen(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && mfs_arm());
    return 1;
}
static int lua_md_fullscreen_owner(lua_State *L) {
    const int stream = p_lua_tonumber(L, 1) == 1.0;
    p_lua_pushnumber(L, !accept_ui() ? 0 : stream ? mfs_stream_owner() : mfs_live_owner());
    return 1;
}
static int lua_md_fullscreen_status(lua_State *L) {
    char out[1600];
    out[0] = 0;
    int n = srow_done("md_fullscreen_status", out, sizeof(out), mfs_status(out, sizeof(out)));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/menus/md_fullscreen/rust_check.h"
#endif
#else
#include "presentation/ui/menus/md_fullscreen/rust_lua.h"
#endif
