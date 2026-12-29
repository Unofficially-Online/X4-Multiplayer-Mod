/* The write-back's order, Lua surface (x4/physics/write_back.h). */

/* gate.write_back_order(1): on the UI thread, before the first step. 1: the walk is ours. */
static int lua_write_back_order(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && wback_arm());
    return 1;
}
/* gate.write_back_order_status(): the module's row. */
static int lua_write_back_order_status(lua_State *L) {
    char out[200];
    p_lua_pushlstring(L, out, (size_t)wback_status(out, sizeof(out)));
    return 1;
}
