/* Anim load, Lua surface: gate.anim_load(mode), gate.anim_load_status(), gate.anim_load_row(i).
 * The probe arms presentation/render/anim_load.h before the snapshot load and reads its rows.
 * Turn on: native_gate_anim_load = 'sync' | 'observe' (off in every session).
 * History: docs/native/history/anim_load.md */

/* Entry points (all from tools/dev/native_gate_probe.lua, UI thread).
 *   lua_anim_load(mode)       'sync' or 'observe', before the snapshot load; 1 armed
 *   lua_anim_load_status()    the ANIM_LOAD row
 *   lua_anim_load_row(i)      ANIM_LOAD_ROW i, nil past the last */

/* ---- Lua bindings ---- */

static int lua_anim_load(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    int m = mode && length == 7 && !memcmp(mode, "observe", 7) ? ANIMLD_OBSERVE
            : mode && length == 4 && !memcmp(mode, "sync", 4)  ? ANIMLD_SYNC
                                                               : ANIMLD_OFF;
    p_lua_pushnumber(L, m != ANIMLD_OFF && accept_ui() && animld_arm(m));
    return 1;
}
static int lua_anim_load_status(lua_State *L) {
    char out[1280];
    out[0] = 0;
    int n = srow_done("anim_load_status", out, sizeof(out),
                      accept_ui() ? animld_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_anim_load_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[384];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = animld_row_text((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
