/* A world that stands is quiet, Lua surface (presentation/ui/held_sound.h). Set before the start; read at any time. */

/* gate.held_sound(on): 1: taken. */
static int lua_held_sound(lua_State *L) {
    p_lua_pushnumber(L, hsound_configure(p_lua_tonumber(L, 1)));
    return 1;
}
/* gate.held_sound_status(): the module's row. */
static int lua_held_sound_status(lua_State *L) {
    char out[512];
    const int n = hsound_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
