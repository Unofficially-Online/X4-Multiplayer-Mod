/* The step's word at slot boundaries: arm (1 guard, 0 observe) and the two status rows. */
static int lua_frame_word(lua_State *L) {
    double mode = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && (mode == 0 || mode == 1) && fw_arm((int)mode));
    return 1;
}
static int lua_frame_word_status(lua_State *L) {
    char out[512];
    out[0] = 0;
    int n = srow_done("frame_word_status", out, sizeof(out), accept_ui() ? fw_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_frame_word_draws_status(lua_State *L) {
    char out[4096];
    out[0] = 0;
    int n = srow_done("frame_word_draws_status", out, sizeof(out),
                      accept_ui() ? fw_draws_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
