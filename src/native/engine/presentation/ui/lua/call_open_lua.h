/* A video call opens as X4 opens it, Lua surface (presentation/ui/call_open.h). Set before the start; read at any time. */

/* gate.call_open(on): 1: taken. Said twice (native_gate_probe.lua): as an option before the start, and behind
 * gate.cutscene_ready(), which arms it: only then is there an event to keep. */
static int lua_call_open(lua_State *L) {
    const int taken = copen_configure(p_lua_tonumber(L, 1));
    if (taken) {
        copen_arm();
    }
    p_lua_pushnumber(L, taken);
    return 1;
}
/* gate.call_open_status(): the module's row. */
static int lua_call_open_status(lua_State *L) {
    char out[512];
    const int n = copen_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
