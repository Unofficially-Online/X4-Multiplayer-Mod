/* Gravidar round-robin, Lua functions: gate.ai_schedule([mask]) arms it before the load, mask 1..7 (none: the
 * cursor checks only); ai_schedule_status() and ai_schedule_fallbacks() read it.
 * Module: determinism/scripts/radar/gravidar_round_robin.h. */

#ifndef X4MP_RUST_GRAVIDAR_ROUND_ROBIN /* the C Lua methods; Rust: rust_lua.h */
/* ---- Turn on ---- */

static int lua_ai_schedule(lua_State *L) {
    double mask = p_lua_tonumber(L, 1);
    if (mask == 0) {
        mask = AI_SCHED_GRAVIDAR; /* no argument: cursor checks only */
    }
    p_lua_pushnumber(L, isfinite(mask) && mask >= 1 && mask <= 7 && floor(mask) == mask &&
                                ai_sched_arm((unsigned)mask));
    return 1;
}

/* ---- Status ---- */

static int lua_ai_schedule_status(lua_State *L) {
    char out[1280];
    out[0] = 0;
    int n = srow_done("ai_schedule_status", out, sizeof(out),
                      accept_ui() ? ai_sched_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_ai_schedule_fallbacks(lua_State *L) {
    char out[1200];
    int n = accept_ui() ? ai_sched_fallbacks(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/scripts/radar/gravidar_round_robin/rust_check.h"
#endif
#else
#include "determinism/scripts/radar/gravidar_round_robin/rust_lua.h"
#endif
