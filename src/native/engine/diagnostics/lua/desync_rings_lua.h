/* gate.event_rows_ring(): the event order's rows in ring mode (diagnostics/desync_rings.h);
 * gate.rows_dump(kind, path): kind 'event' | 'view' | 'script' | 'script-old' | 'timer', the newest rows into path:
 * a summary row, or nil and why. */
static int lua_event_rows_ring(lua_State *L) {
    p_lua_pushnumber(L, event_order_rows_ring());
    return 1;
}
static int lua_script_draw_ring(lua_State *L) {
    p_lua_pushnumber(L, drows_script_arm());
    return 1;
}
static int lua_rows_dump(lua_State *L) {
    const char *kind = p_lua_tolstring(L, 1, NULL), *path = p_lua_tolstring(L, 2, NULL);
    char out[256];
    out[0] = 0;
    const int ok = accept_ui() && drows_dump(kind, path, out, sizeof(out));
    if (ok) {
        p_lua_pushlstring(L, out, strlen(out));
        return 1;
    }
    p_lua_pushnil(L);
    p_lua_pushlstring(L, out, strlen(out));
    return 2;
}
