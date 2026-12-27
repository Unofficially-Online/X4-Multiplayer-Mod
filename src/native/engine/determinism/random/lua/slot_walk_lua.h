/* Keyed equipment walks, optional per-call diagnostics and status. */
static int lua_slot_walk(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && slotw_arm());
    return 1;
}
static int lua_slot_walk_rows(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && slotw_rows_arm());
    return 1;
}
static int lua_slot_walk_row(lua_State *L) {
    char out[320];
    double cursor = p_lua_tonumber(L, 1);
    int n = accept_ui() && isfinite(cursor) && cursor >= 0 && floor(cursor) == cursor
                    ? slotw_row_text((uint64_t)cursor, out, sizeof(out))
                    : 0;
    if (!n) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, out, (size_t)n);
    p_lua_pushnumber(L, cursor + 1);
    return 2;
}
static int lua_slot_walk_status(lua_State *L) {
    char out[768];
    out[0] = 0;
    int n = srow_done("slot_walk_status", out, sizeof(out), accept_ui() ? slotw_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
