/* Frame generation rests while the window is left, Lua surface (presentation/render/framegen_left.h). Set before the start;
 * read at any time. */

/* gate.framegen_left(on): 1: taken. */
static int lua_framegen_left(lua_State *L) {
    p_lua_pushnumber(L, framegen_configure(p_lua_tonumber(L, 1)));
    return 1;
}
/* gate.framegen_left_status(): the module's row. */
static int lua_framegen_left_status(lua_State *L) {
    char out[512];
    const int n = framegen_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
