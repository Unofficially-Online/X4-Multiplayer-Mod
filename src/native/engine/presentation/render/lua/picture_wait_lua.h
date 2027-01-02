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
/* gate.left_window_early(): an X4 whose window is left goes on from now on, not only from the arming on (minimize.h). 1: so.
 * X4's base is not set before the arming (verify()): the running X4's, for this call only. Its build is known from the library's
 * load on, and where it is not one of ours the pins refuse. */
static int lua_left_window_early(lua_State *L) {
    unsigned char *const was = image;
    if (!image) {
        image = (unsigned char *)GetModuleHandleW(NULL);
    }
    p_lua_pushnumber(L, minimize_early());
    image = was;
    return 1;
}
/* gate.picture_wait_status(): the module's row, and behind it how often the window was left already when the cure for that went
 * in (minimize.h). A second answer when rows of the picture's fit wait (picture_fit.h): those, one a line, each given once. */
static int lua_picture_wait_status(lua_State *L) {
    char out[1100];
    int n = picture_status(out, 1024);
    if (n > 0) {
        n += snprintf(out + n, sizeof(out) - (size_t)n, " left_at_start=%u", minimize_found);
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    char fit[PICTURE_FIT_KEPT * PICTURE_FIT_ROW];
    if (!picture_fit.started) { /* later only from X4's own asking: there its card and its window are sure to be there */
        picture_fit_look((int64_t)(picture_us() / 1000));
    }
    const int rows = picture_fit_take(fit, sizeof(fit));
    if (rows) {
        p_lua_pushlstring(L, fit, (size_t)rows);
    }
    return rows ? 2 : 1;
}
