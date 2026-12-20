/* Bulk lane (Lua): gate.bulk_lane(op, ...), the lane's one method (core/net/bulk_lane.h).
 * The UI replay core pumps it every step; the build batches use the lane natively (ui_build.h, ui_replay.h).
 * Turn on: the relay's --bulk-lane (NGBLON); protocol 5 only.
 * Limits: hex in and out; a record of at most BLANE_RECORD_MAX bytes.
 * History: docs/native/history/bulk_lane.md */

/* Entry points (UI thread, the probe and the cores).
 *   gate.bulk_lane('pump')           every step: the hello until the relay's NGBLON, chunks, offers, resends
 *   gate.bulk_lane('status')         the BULK_LANE row's fields
 *   gate.bulk_lane('on')             1 when the lane is on for this session, else 0
 *   gate.bulk_lane('put', hex)       a record of this client: its name (32 hex) and 'sending' | 'ok',
 *                                    or nil and why
 *   gate.bulk_lane('state', name)    'ok' | 'sending' | 'whole' | 'partial' | nil
 *   gate.bulk_lane('get', name)      a whole record's hex, or nil */

static int bulk_lane_name(lua_State *L, int at, unsigned char id[BLANE_ID]) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, at, &length);
    return text && blane_unhex(text, length, id, BLANE_ID);
}
static int bulk_lane_text(lua_State *L, const char *text, size_t length) {
    if (text) {
        p_lua_pushlstring(L, text, length);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.bulk_lane('put', hex): the record's name and 'sending' | 'ok', or nil and why. */
static int bulk_lane_put(lua_State *L) {
    size_t length = 0;
    const char *hex = p_lua_tolstring(L, 2, &length), *why = "hex";
    unsigned char id[BLANE_ID];
    char name[2 * BLANE_ID + 1];
    int r = 0;
    if (hex && length && !(length & 1u) && length / 2u <= BLANE_RECORD_MAX) {
        unsigned char *bytes = malloc(length / 2u);
        why = "memory";
        if (bytes) {
            why = "hex";
            if (blane_unhex(hex, length, bytes, (unsigned)(length / 2u))) {
                r = blane_put(bytes, (unsigned)(length / 2u), id);
                why = "refused";
            }
            free(bytes);
        }
    }
    if (!r) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    blane_hex(id, BLANE_ID, name);
    p_lua_pushlstring(L, name, strlen(name));
    p_lua_pushlstring(L, r == 2 ? "ok" : "sending", r == 2 ? 2u : 7u);
    return 2;
}
/* gate.bulk_lane('get', name): the whole record's hex, or nil. */
static int bulk_lane_get(lua_State *L) {
    static unsigned char record[BLANE_RECORD_MAX];
    static char hex[2u * BLANE_RECORD_MAX + 1u];
    unsigned char id[BLANE_ID];
    unsigned n = bulk_lane_name(L, 2, id) ? blane_get(id, record, sizeof(record)) : 0u;
    if (n) {
        blane_hex(record, n, hex);
    }
    return bulk_lane_text(L, n ? hex : NULL, 2u * (size_t)n);
}
static int lua_bulk_lane(lua_State *L) {
    const char *op = p_lua_tolstring(L, 1, NULL);
    unsigned char id[BLANE_ID];
    if (op && !strcmp(op, "pump")) {
        if (used && wire_adaptive) {
            blane_pump(GetTickCount64());
        }
        p_lua_pushnumber(L, blane_armed());
        return 1;
    }
    if (op && !strcmp(op, "on")) {
        p_lua_pushnumber(L, blane_armed());
        return 1;
    }
    if (op && !strcmp(op, "status")) {
        char out[640];
        int n = blane_status(out, sizeof(out));
        return bulk_lane_text(L, n ? out : NULL, n > 0 ? (size_t)n : 0u);
    }
    if (op && !strcmp(op, "put")) {
        return bulk_lane_put(L);
    }
    if (op && !strcmp(op, "state")) {
        const char *state = bulk_lane_name(L, 2, id) ? blane_held(id) : NULL;
        return bulk_lane_text(L, state, state ? strlen(state) : 0u);
    }
    if (op && !strcmp(op, "get")) {
        return bulk_lane_get(L);
    }
    p_lua_pushnil(L);
    return 1;
}
