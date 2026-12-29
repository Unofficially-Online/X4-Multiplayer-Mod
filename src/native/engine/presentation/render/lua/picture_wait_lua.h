/* Picture wait, Lua surface (presentation/render/picture_wait.h). Set before the start; read at any time. */

/* gate.picture_limit(ms): how long a step waits for an image at most; 0: X4's own endless wait. 1: taken. */
static int lua_picture_limit(lua_State *L) {
    p_lua_pushnumber(L, picture_configure(p_lua_tonumber(L, 1)));
    return 1;
}
/* gate.picture_desk(kind, ms, from, to), test only: a desktop that holds pictures back in those steps. 1: taken. */
static int lua_picture_desk(lua_State *L) {
    p_lua_pushnumber(L, picture_desk_configure(p_lua_tonumber(L, 1), p_lua_tonumber(L, 2),
                                               p_lua_tonumber(L, 3), p_lua_tonumber(L, 4)));
    return 1;
}
/* gate.picture_wait_status(): the module's row. */
static int lua_picture_wait_status(lua_State *L) {
    char out[1024];
    const int n = picture_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
