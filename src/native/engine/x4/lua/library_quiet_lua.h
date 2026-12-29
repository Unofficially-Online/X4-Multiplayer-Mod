/* Library quiet, Lua surface (x4/scripts/library_quiet.h). */

/* gate.library_quiet(1): blueprints and research added on this thread are not told to X4's scripts, until
 * gate.library_quiet(0). Answers 1 when it is quiet (0: X4 would tell), then the module's row. */
static int lua_library_quiet(lua_State *L) {
    char out[128];
    const int quiet = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && libq_open();
    if (!quiet) {
        libq_close();
    }
    p_lua_pushnumber(L, quiet);
    p_lua_pushlstring(L, out, (size_t)libq_status(out, sizeof(out)));
    return 2;
}
