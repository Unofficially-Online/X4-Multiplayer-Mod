/* Faction notices, Lua surface: gate.faction_notices(1, attacked) arms it (players/factions/faction_notices.h).
 * After gate.shared_listeners(1), before the first tick: a company notice about player k's ship, or in
 * factions mode about its company, is player k's.
 * Turn on: native_gate_faction_notices, native_gate_company_attacked (on by default).
 * History: docs/native/history/faction_notices.md */

#ifndef X4MP_RUST_FACTION_NOTICES /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* 1, or 0 and why it refused. */
static int lua_faction_notices(lua_State *L) {
    const int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && fnot_arm(p_lua_tonumber(L, 2) == 1.0);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, fnot_stage, strlen(fnot_stage));
    return 2; /* why it refused */
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/factions/faction_notices/rust_check.h"
#endif
#else
#include "players/factions/faction_notices/rust_lua.h"
#endif
