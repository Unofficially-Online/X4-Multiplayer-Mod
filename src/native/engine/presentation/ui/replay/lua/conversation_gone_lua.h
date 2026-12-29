/* Conversation gone, Lua surface: gate.conversation_gone_frame(), gate.conversation_gone_status().
 * Module: presentation/ui/replay/conversation_gone.h; both from tools/dev/native_gate_probe.lua, UI thread. */

static int lua_conversation_gone_frame(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() ? (double)cgone_frame(stats.issued) : 0.0);
    return 1;
}
static int lua_conversation_gone_status(lua_State *L) {
    char out[128];
    out[0] = 0;
    const int n = srow_done("conversation_gone_status", out, sizeof(out),
                            accept_ui() ? cgone_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
