/* Speak order, Lua surface: gate.speak_order(on), gate.speak_order_status().
 * Module: determinism/scripts/npc/speak_order.h; both from tools/dev/native_gate_probe.lua, UI thread. */

/* gate.speak_order(on): lines due at one moment get moments of their own by their speakers' shared IDs
 * (default on). */
static int lua_speak_order(lua_State *L) {
    speak_order_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
static int lua_speak_order_status(lua_State *L) {
    char out[256];
    out[0] = 0;
    int n = srow_done("speak_order_status", out, sizeof(out),
                      accept_ui() ? speak_order_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
