/* Periodic save, Lua surface: gate.save_arm arms the saves; gate.save_file and gate.save_result read one.
 * Turn on: native_gate_save_every (ticks), set by tools/build_play_overlay.py.
 * Module: session/periodic_save.h. History: docs/native/history/periodic_save.md */

#ifndef X4MP_RUST_PERIODIC_SAVE /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.save_arm(T, save_folder[, drop[, raw[, level]]]): native_gate_save_every = T.
 * raw 1: without X4's compression. raw 2: X4 writes the XML, and the job gzips it off the step where the
 * volume suits it, else at the level. level 1-9: X4's deflate level for the save. */
static int lua_save_arm(lua_State *L) {
    const double tick = p_lua_tonumber(L, 1), drop = p_lua_tonumber(L, 3), raw = p_lua_tonumber(L, 4),
                 level = p_lua_tonumber(L, 5);
    const char *folder = p_lua_tolstring(L, 2, NULL);
    int ok = 0;
    if (isfinite(tick) && floor(tick) == tick && tick > 0 && tick <= 4294967295.0 &&
        (!isfinite(drop) || (floor(drop) == drop && drop >= 0 && drop < tick))) {
        /* No area job in flight over the save (determinism/threads/area_jobs.h): every PC that asks for it answers
         * them behind the same step, also one whose own arming is refused. */
        areaj_save_at((uint64_t)tick, stats.issued);
        ok = psave_arm((uint64_t)tick, folder, isfinite(drop) ? (uint64_t)drop : 0,
                       isfinite(raw) && (raw == 1 || raw == 2) ? (int)raw : 0,
                       isfinite(level) && floor(level) == level && level >= 1 && level <= 9 ? (int)level : 0);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

/* ---- Results ---- */

/* gate.save_file([T]) and gate.save_result([T]): the save of tick T; without T the last arming's result,
 * the newest file. The file is relative to the save folder, once its hash is done; nil before. */
static uint64_t lua_save_tick(lua_State *L) {
    const double t = p_lua_tonumber(L, 1);
    return isfinite(t) && floor(t) == t && t > 0 && t <= 4294967295.0 ? (uint64_t)t : 0;
}
static int lua_save_file(lua_State *L) {
    char out[64];
    size_t n = accept_ui() ? psave_file(lua_save_tick(L), out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_save_result(lua_State *L) {
    char out[256];
    size_t n = accept_ui() ? psave_result(lua_save_tick(L), out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "session/periodic_save/rust_check.h"
#endif
#else
#include "session/periodic_save/rust_lua.h"
#endif
