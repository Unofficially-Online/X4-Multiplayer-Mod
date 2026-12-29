/* Offer discovery, Lua surface: gate.mpp_discovery(1) installs players/missions/offer_discovery.h.
 * Before the first tick, after gate.missions_per_player: mission offers are discovered in lockstep, every
 * player's in its own scope. 1 = the routine's entry is ours.
 * Turn on: native_gate_offer_discovery (on by default; off in mixed Windows/Linux games).
 * History: docs/native/history/offer_discovery.md */

#ifndef X4MP_RUST_OFFER_DISCOVERY /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

static int lua_mpp_discovery(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && (!stats.issued || ofd_installed) &&
                   p_lua_tonumber(L, 1) == 1.0 && ofd_install();
    p_lua_pushnumber(L, ok);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/missions/offer_discovery/rust_check.h"
#endif
#else
#include "players/missions/offer_discovery/rust_lua.h"
#endif
