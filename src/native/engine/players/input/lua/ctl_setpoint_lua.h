/* gate.ctl_setpoint(1) on, (2) observe: a change of input device (pad / mouse) puts no throttle
 * setpoint into the simulation (players/input/ctl_setpoint.h). gate.ctl_setpoint_status().
 * gate.start_stand(): the probe's frame while the world stands before step 1 (players/input/start_hands.h).
 * gate.pilot_ctl_flip([value]): test only, X4's own setter of "controller active" on this
 * client (no value: the other one); the new value, or -1. */
static int lua_ctl_setpoint(lua_State *L) {
    double mode = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && (mode == 1 || mode == 2) && ctls_arm((int)mode));
    return 1;
}
static int lua_ctl_setpoint_status(lua_State *L) {
    char out[320];
    out[0] = 0;
    int n = srow_done("ctl_setpoint_status", out, sizeof(out),
                      accept_ui() ? ctls_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_start_stand(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && ctls.mode == CTLS_ON && shands_stand());
    return 1;
}
static int lua_pilot_ctl_flip(lua_State *L) {
    size_t length = 0;
    const double value =
            p_lua_tolstring(L, 1, &length) ? p_lua_tonumber(L, 1) : -1.0; /* nil: the other one */
    int result = -1;
    if (accept_ui() && stats.active && boot_phase == 3 && (value == -1.0 || value == 0.0 || value == 1.0)) {
        result = ctls_flip((int)value);
    }
    p_lua_pushnumber(L, (double)result);
    return 1;
}
