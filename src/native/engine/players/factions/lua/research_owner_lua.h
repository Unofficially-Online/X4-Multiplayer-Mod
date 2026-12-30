/* Research owner, Lua surface: gate.research_per_faction(1) arms the module before the first tick, then
 * gate.research_known(1) (native_gate_research_known) the researchables list's exchange with it and
 * gate.research_diplomacy(1) (native_gate_diplomacy_company) the influence's and the agents';
 * gate.research_status(), gate.research_receipt() (the digest part or nil), gate.research_list(k) (slot k's
 * research wares and the number of its blueprints). players/factions/research_owner.h.
 * Turn on: native_gate_research_per_faction (on by default).
 * History: docs/native/history/research_owner.md */

#ifndef X4MP_RUST_RESEARCH_OWNER /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

static int lua_research_per_faction(lua_State *L) {
    const double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && on == 1 && rsch_arm());
    return 1;
}
/* gate.research_known(1) (native_gate_research_known): after gate.research_per_faction(1), before the first tick.
 * 1 = armed. */
static int lua_research_known(lua_State *L) {
    const double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && on == 1 && rsch_known_arm());
    return 1;
}
/* gate.research_diplomacy(1) (native_gate_diplomacy_company): as gate.research_known(1). 1 = armed. */
static int lua_research_diplomacy(lua_State *L) {
    const double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && on == 1 && rsch_diplomacy_arm());
    return 1;
}

/* ---- Status, receipt and a slot's list ---- */

static int lua_research_status(lua_State *L) {
    char out[1024];
    size_t n = accept_ui() ? rsch_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_research_receipt(lua_State *L) {
    char out[1024];
    size_t n = accept_ui() ? rsch_receipt(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_research_list(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    const int blueprints_asked = p_lua_tonumber(L, 2) == 1; /* gate.research_list(k, 1) */
    char out[65536]; /* every blueprint of the game: some 1,200 of about 35 bytes */
    unsigned count = 0;
    uint64_t hash = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS &&
        rsch_player((unsigned)slot) &&
        (blueprints_asked ? rsch_read_blueprints : rsch_read)((unsigned)slot, &count, &hash, out, sizeof(out))) {
        unsigned blueprints = 0;
        p_lua_pushlstring(L, out, strlen(out));
        if (blueprints_asked) {
            p_lua_pushnumber(L, count);
            p_lua_pushlstring(L, "blueprints", 10);
            return 3;
        }
        if (rsch_read_blueprints((unsigned)slot, &blueprints, &hash, NULL, 0)) {
            p_lua_pushnumber(L, blueprints);
        } else {
            p_lua_pushnil(L);
        }
        return 2;
    }
    p_lua_pushnil(L);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/factions/research_owner/rust_check.h"
#endif
#else
#include "players/factions/research_owner/rust_lua.h"
#endif
