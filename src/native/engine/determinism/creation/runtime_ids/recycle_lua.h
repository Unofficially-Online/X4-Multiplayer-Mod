/* runtime_ids_recycle(slot): right after a set runtime_ids, on the protocol 3 wire; this client's
 * wire slot. Freed shared slots come back once every playing client freed them
 * (determinism/creation/runtime_ids/recycle.h, native_gate_runtime_ids_recycle). */
static int lua_runtime_ids_recycle(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && wire_version == 3 && isfinite(slot) && floor(slot) == slot &&
                                slot >= 1 && slot <= wire_clients && slot <= RRC_CLIENTS &&
                                rrc_arm(rrc, (unsigned)slot));
    return 1;
}
/* runtime_ids_recycle_report(tick, budget hex characters): this client's 'ids' section for the
 * proposal of tick, or nil. */
static int lua_runtime_ids_recycle_report(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), budget = p_lua_tonumber(L, 2);
    char out[2 * (RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES) + 1];
    int n = 0;
    if (accept_ui() && isfinite(tick) && tick >= 0 && floor(tick) == tick && isfinite(budget) &&
        budget >= 0 && budget <= 4096) {
        n = rrc_report_text(rrc, rid_map(), (uint64_t)tick, (size_t)budget, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* runtime_ids_recycle_refused(tick): the multiplexer dropped that proposal; its cells go again. */
static int lua_runtime_ids_recycle_refused(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    if (accept_ui() && isfinite(tick) && tick >= 0 && floor(tick) == tick && rid_map()) {
        CRITICAL_SECTION *lock = rid_map_lock(rid_map());
        EnterCriticalSection(lock);
        rrc_refused(rrc, (uint64_t)tick);
        LeaveCriticalSection(lock);
    }
    return 0;
}
/* runtime_ids_recycle_agree(tick, clients, payloads, apart): the admitted 'ids' sections of every slot,
 * comma separated ('' for none); the receipt for the declared state, nil when refused. A slot that
 * does not play (noct_silent_slots) is not waited for. apart 1: the players' worlds have parted, at the same
 * step on every client (recycle_apart.h). */
static int lua_runtime_ids_recycle_agree(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), clients = p_lua_tonumber(L, 2);
    const char *payloads = p_lua_tolstring(L, 3, NULL);
    char out[160];
    int n = 0;
    if (accept_ui() && isfinite(tick) && tick >= 0 && floor(tick) == tick && isfinite(clients) &&
        floor(clients) == clients && clients >= 1 && clients <= RRC_CLIENTS && clients == wire_clients) {
        if (p_lua_tonumber(L, 4) == 1) {
            rrc_part(rrc, rid_map());
        }
        n = rrc_agree_text(rrc, rid_map(), (uint64_t)tick, (unsigned)clients, payloads,
                           noct_silent_slots((unsigned)clients, (uint64_t)tick), out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_runtime_ids_recycle_status(lua_State *L) {
    char out[1200];
    int n = accept_ui() ? rrc_status_text(rrc, out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
