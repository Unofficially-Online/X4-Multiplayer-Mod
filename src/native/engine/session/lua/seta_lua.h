/* SETA, Lua surface: gate.seta arms the vote; gate.seta_status and gate.seta_state read it.
 * Turn on: native_gate_seta = 'all' (default) | 'majority' | 'host' | false.
 * Module: session/seta.h. History: docs/native/history/seta.md */

#ifndef X4MP_RUST_SETA /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.seta(rule[, skip]): rule 1 all, 2 majority, 3 host, 4 off (docs/SETA.md).
 * skip: the present slots that never vote (bit k-1: a parked host, a server slot). */
static int lua_seta(lua_State *L) {
    const double rule = p_lua_tonumber(L, 1), skip = p_lua_tonumber(L, 2);
    p_lua_pushnumber(L, rule >= 1.0 && rule <= 4.0 && floor(rule) == rule && skip >= 0.0 &&
                                skip < (double)(1u << PILOT_SLOTS) && floor(skip) == skip && accept_ui() &&
                                seta_arm((int)rule, (unsigned)skip));
    return 1;
}

/* ---- Status and state ---- */

static int lua_seta_status(lua_State *L) {
    char text[1024];
    text[0] = 0;
    int n = srow_done("seta_status", text, sizeof(text), seta_status(text, sizeof(text)));
    if (n > 0) {
        p_lua_pushlstring(L, text, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.seta_state(): sixteen values, nil unarmed. Read in the frame: the main thread's boundary wrote them
 * with the MoveWorker joined.
 *   the speed of this step, running (0/1), the present, asking and held slots (masks, bit k-1),
 *   the last interruption's slot, reason and tick, the game time, the game seconds at another speed than 1,
 *   the session's rule (1 all, 2 majority, 3 host, 4 off), the last cancel's cause (SETA_CAUSE_*),
 *   its slots and tick, the starts refused (the rule off, or X4's conditions), the slots that never vote */
static int lua_seta_state(lua_State *L) {
    if (!seta_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    double game = 0;
    read_local(X4P(GAME_RVA), &game, 8);
    p_lua_pushnumber(L, seta_speed);
    p_lua_pushnumber(L, seta_engaged);
    p_lua_pushnumber(L, seta_present_mask);
    p_lua_pushnumber(L, seta_request_mask);
    p_lua_pushnumber(L, seta_veto);
    p_lua_pushnumber(L, (double)seta_last_slot);
    p_lua_pushnumber(L, (double)seta_last_reason);
    p_lua_pushnumber(L, (double)seta_last_tick);
    p_lua_pushnumber(L, game);
    p_lua_pushnumber(L, seta_game_fast);
    p_lua_pushnumber(L, seta_rule);
    p_lua_pushnumber(L, seta_cause);
    p_lua_pushnumber(L, seta_cause_mask);
    p_lua_pushnumber(L, (double)seta_cause_tick);
    p_lua_pushnumber(L, (double)seta_refused);
    p_lua_pushnumber(L, seta_skip);
    return 16;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "session/seta/rust_check.h"
#endif
#else
#include "session/seta/rust_lua.h"
#endif
