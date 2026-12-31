/* ---- The phase ---- */

/* spline_phase(1): the spline route calculator runs at the frame's phase points only, on every client. */
static int lua_spline_phase(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && scw_phase_arm());
    return 1;
}
/* ---- Test delay and status ---- */

/* spline_calc_delay(ms), tests only: the calculator's worker sleeps ms at every job, a starved worker on
 * one client. */
static int lua_spline_calc_delay(lua_State *L) {
    p_lua_pushnumber(L, scw_delay_arm(p_lua_tonumber(L, 1)));
    return 1;
}
static int lua_spline_calc_watch_status(lua_State *L) {
    char out[1536]; /* the last ways of ships are the row's end */
    int n = accept_ui() ? scw_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
