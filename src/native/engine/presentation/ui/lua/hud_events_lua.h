/* HUD events, Lua surface: gate.hud_event(kind), gate.hud_mission(), gate.hud_event_status().
 * The UI replay's HUD watch raises X4's HUD events for a player 2..N; the probe renews the mission panel.
 * Turn on: native_gate_hud_ship_refresh and native_gate_missions_per_player (both on in every session).
 * History: docs/native/history/hud_events.md */

#ifndef X4MP_RUST_HUD_EVENTS /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (UI thread).
 *   lua_hud_event(kind)       tools/dev/native_gate_ui_replay_core.lua: 1 weaponGroupChanged,
 *                             2 teleportSucceeded, 6 the radar made anew; 1 queued
 *   lua_hud_mission()         the probe: X4's HUD looks at the active mission again, on every client at one
 *                             tick; 1 told
 *   lua_hud_event_status()    the probe and the replay core: the counts */

/* ---- Lua bindings ---- */

static int lua_hud_event(lua_State *L) {
    const double kind = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, kind == 1 || kind == 2 || kind == HUDEV_RADAR ? hudev_raise((int)kind) : 0);
    return 1;
}
static int lua_hud_mission(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() ? hudev_mission() : 0);
    return 1;
}
static int lua_hud_event_status(lua_State *L) {
    char out[160];
    int n = hudev_status(out, sizeof(out));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/hud_events/rust_check.h"
#endif
#else
#include "presentation/ui/hud_events/rust_lua.h"
#endif
