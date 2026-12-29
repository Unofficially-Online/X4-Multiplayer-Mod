/* MD presentation, Lua surface: the owner rule's arming, help and status; the menu state's two calls.
 * The probe arms presentation/ui/menus/md_presentation.h before the first tick; the replay reads the status.
 * Turn on: native_gate_missions_per_player, native_gate_help_per_player (both on); the menu state: always.
 * History: docs/native/history/md_presentation.md */

#ifndef X4MP_RUST_MD_PRESENTATION /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (the probe, frame thread, unless named).
 *   lua_md_presentation(1)          with missions per player, before the first tick; 1 armed
 *   lua_md_presentation_help(on)    right after the arm: the help of a frame nobody owns; 1 set
 *   lua_md_presentation_status()    the probe and tools/dev/native_gate_ui_replay_core.lua: the
 *                                   OWNER_PRESENTATION row
 *   lua_md_raise_marks(on)          with mods that have Lua: our marks around a script's Lua event; 1 set
 *   lua_md_menu_state(1)            every session: MD's player.isinfullscreenmenu answers false everywhere
 *   lua_md_menu_state_status()      the MD_MENU_STATE_ARMED row */

/* ---- The owner rule ---- */

static int lua_md_presentation(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && mdp_arm());
    return 1;
}
static int lua_md_presentation_help(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && mdp_help(p_lua_tonumber(L, 1) == 1.0));
    return 1;
}
static int lua_md_presentation_status(lua_State *L) {
    char out[512];
    int n = mdp_status(out, sizeof(out));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}

/* X4's queue gets the marks from the Rust module alone: off here, and the Lua side is told so. */
static int lua_md_raise_marks(lua_State *L) {
    p_lua_pushnumber(L, mdp_marks(0));
    return 1;
}

/* ---- The menu state ---- */

static int lua_md_menu_state(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && mdm_arm());
    return 1;
}
static int lua_md_menu_state_status(lua_State *L) {
    char out[96];
    int n = mdm_status(out, sizeof(out));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/menus/md_presentation/rust_check.h"
#endif
#else
#include "presentation/ui/menus/md_presentation/rust_lua.h"
#endif
