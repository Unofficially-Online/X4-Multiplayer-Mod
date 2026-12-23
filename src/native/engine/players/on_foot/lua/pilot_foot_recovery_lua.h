/* Lua polls once per local frame. Drain at most one pair of start and end records. */
static const char *pfoot_menus_note(int menus) {
    static char out[392];
    pfoot_stale_log *log = pfoot_stale_log_get();
    pfoot_lua_menus = menus < 0 ? -1 : menus;
    pfoot_lua_menus_tick = stats.issued;
    if (!log->count) {
        return NULL;
    }
    snprintf(out, sizeof(out), "%s%s%s", log->rows[0], log->count > 1 ? " | " : "",
             log->count > 1 ? log->rows[1] : "");
    log->count = 0;
    return out;
}

/* The menu count and manual refresh apply to this client only. */
static int lua_pilot_foot_menus(lua_State *L) {
    double n = p_lua_tonumber(L, 1);
    const char *text = NULL;
    if (accept_ui()) {
        text = pfoot_menus_note(isfinite(n) && n >= 0 && n < 1e6 ? (int)n : -1);
    }
    if (text) {
        p_lua_pushlstring(L, text, strlen(text));
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* Any player can request one refresh after the chat closes. */
static int lua_pilot_unstuck(lua_State *L) {
    char out[128];
    const unsigned k = pstk_capture_slot;
    if (!accept_ui() || !pfoot_armed || !pnat_base || k < 1 || k > PILOT_SLOTS) {
        p_lua_pushnil(L);
        return 1;
    }
    const int walks = k >= 2 ? pfoot_own_walking() : (pfoot_state == PFOOT_WALKING);
    InterlockedIncrement64(&pfoot_unstuck_calls);
    pfoot_unstuck_due = 1;
    snprintf(out, sizeof(out), "slot=%u walks=%d choices=%d count=%u requested=%u", k, walks,
             cvo_own_choices(k), *(volatile uint32_t *)(X4B(pnat_base, PFOOT_COUNTER)),
             (unsigned)pfoot_request_byte());
    p_lua_pushlstring(L, out, strlen(out));
    return 1;
}
