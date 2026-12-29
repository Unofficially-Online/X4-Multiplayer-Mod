/* Mission waypoint, Lua surface: gate.mpp_waypoint(1) installs players/missions/mission_waypoint.h.
 * Before the first tick, after gate.missions_per_player: player.activemissionwaypoint in script frames comes
 * from each player's simulation active mission. 1 = the property's call is ours.
 * Turn on: native_gate_mission_waypoint (on by default; off in mixed Windows/Linux games).
 * History: docs/native/history/mission_waypoint.md */

#ifndef X4MP_RUST_MISSION_WAYPOINT /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

static int lua_mpp_waypoint(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && (!stats.issued || amw_installed) &&
                   p_lua_tonumber(L, 1) == 1.0 && amw_install();
    p_lua_pushnumber(L, ok);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/missions/mission_waypoint/rust_check.h"
#endif
#else
#include "players/missions/mission_waypoint/rust_lua.h"
#endif
