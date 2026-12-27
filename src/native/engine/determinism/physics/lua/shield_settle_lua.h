/* Shield settle, Lua surface (x4/physics/shield_settle.h). */

/* gate.shield_settle(1): on the UI thread, once the pilot modules are armed. 1: all places are in. */
static int lua_shield_settle(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && shs_arm());
    return 1;
}
/* gate.shield_settle_status(): the module's row. */
static int lua_shield_settle_status(lua_State *L) {
    char out[160];
    p_lua_pushlstring(L, out, (size_t)shs_status(out, sizeof(out)));
    return 1;
}
