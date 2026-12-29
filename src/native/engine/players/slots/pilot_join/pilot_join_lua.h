/* Pilot join, Lua surface (players/slots/pilot_join.h): the join core's calls at the join save and on the
 * joiner (the park at T, the slots' state for the package and back), the window's flag, the status row, and
 * gate.pilot_dump, a diagnostic of a slot's X4 objects.
 * Turn on: native_gate_join_in_window on the joiner (the play launcher sets it in games with open slots).
 * History: docs/native/history/pilot_join.md */

#ifndef X4MP_RUST_PILOT_JOIN /* the C Lua methods; Rust: rust_lua.h */
/* ---- Joining inside the window ---- */

/* gate.pilot_join_park_at(T): from the join core's save_at, on every client; 1 armed. */
static int lua_pilot_join_park_at(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && stats.active && isfinite(tick) && floor(tick) == tick && tick > 0 &&
                                pjoin_park_arm((uint64_t)tick));
    return 1;
}
/* gate.pilot_players_state(): the join provider 'pilot_players' (nil when it does not fit). */
static int lua_pilot_players_state(lua_State *L) {
    static char out[8192];
    int n = accept_ui() && pilot_armed ? pjoin_state(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_join_state(): the pilot tables a joiner needs at T+1 ('pilot_state'), nil when too large. */
static int lua_pilot_join_state(lua_State *L) {
    static char out[1u << 18];
    int n = accept_ui() && pilot_armed ? pjoin_tables_state(out, sizeof(out), stats.issued) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_join_in_window(1): the joiner's resume inside the window (diagnostic, before the first tick). */
static int lua_pilot_join_in_window(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && on == 1 && !stats.issued) {
        pjoin_in_window_diag = 1;
    }
    p_lua_pushnumber(L, pjoin_in_window_diag);
    return 1;
}
/* gate.pilot_join_slotk_quats(1): a joiner's slot k (k >= 2) also takes the session's three PlayerController
 * double quaternions (pjoin_pctl_quat; experiment, before the first tick). */
static int lua_pilot_join_slotk_quats(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && on == 1 && !stats.issued) {
        pjoin_slotk_quats = 1;
    }
    p_lua_pushnumber(L, pjoin_slotk_quats);
    return 1;
}
/* gate.pilot_join_slotk_words(mask): the slot-1-only word groups a joiner's slot k takes as well
 * (pjoin_pctl_group; 1..63; experiment, before the first tick; later the mask it has only). Returns the
 * mask, 0 refused. */
static int lua_pilot_join_slotk_words(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    if (!accept_ui() || !(m >= 1.0 && m <= 63.0) || (double)(unsigned)m != m ||
        (stats.issued && pjoin_slotk_mask != (unsigned)m)) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    pjoin_slotk_mask = (unsigned)m;
    p_lua_pushnumber(L, m);
    return 1;
}
/* gate.pilot_dump(slot, which, offset): 256 bytes from offset, as hex, of slot k's ship (0), its controller
 * (1, ship+0x200), agent (2), solver (3), player (4: slot 1 X4's own player, slot k its P_k) or the resume's
 * snapshots of its controller (5, 6); nil when unreadable. Diagnostic (native_gate_pilot_dump_tick): the
 * session's bytes and a joiner's side by side. Reads only. */
static int lua_pilot_dump(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1), which = p_lua_tonumber(L, 2), offset = p_lua_tonumber(L, 3);
    unsigned char bytes[256], *base = NULL;
    char hex[2 * sizeof(bytes)];
    if (!accept_ui() || !(slot >= 1 && slot <= PILOT_SLOTS) || floor(slot) != slot ||
        !(which >= 0 && which <= 6) || floor(which) != which || !(offset >= 0 && offset <= 0x8000) ||
        floor(offset) != offset) {
        p_lua_pushnil(L);
        return 1;
    }
    if (which >=
        5) { /* the resume's snapshots of the slot's controller (players/slots/pilot_join.h pjoin_snap) */
        const unsigned w = (unsigned)which - 5u, k = (unsigned)slot;
        if (!pjoin_snap_ok[w][k] || offset + sizeof(bytes) > PJOIN_SNAP) {
            p_lua_pushnil(L);
            return 1;
        }
        memcpy(bytes, pjoin_snap[w][k] + (unsigned)offset, sizeof(bytes));
        base = bytes;
    }
    const pilot_slot *s = &pilot_slots[(unsigned)slot - 1u];
    if (base)
        ;
    else if (which == 0) {
        base = s->object;
    } else if (which == 2) {
        base = s->agent;
    } else if (which == 3) {
        base = s->solver;
    } else if (which == 4) {
        base = slot == 1 ? pslot_p1 : pslots[(unsigned)slot].player;
    } else if (!s->object || !read_local(s->object + 0x200, &base, 8)) {
        base = NULL;
    }
    if (!base || (base != bytes && !read_local(base + (unsigned)offset, bytes, sizeof(bytes)))) {
        p_lua_pushnil(L);
        return 1;
    }
    static const char digits[] = "0123456789abcdef";
    for (unsigned i = 0; i < sizeof(bytes); i++) {
        hex[2 * i] = digits[bytes[i] >> 4];
        hex[2 * i + 1] = digits[bytes[i] & 15];
    }
    p_lua_pushlstring(L, hex, sizeof(hex));
    return 1;
}
/* gate.pilot_join_status(): the probe's join row, or nil. */
static int lua_pilot_join_status(lua_State *L) {
    char out[240];
    int n = accept_ui() ? pjoin_status_text(out, sizeof(out)) : 0;
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_join/rust_check.h"
#endif
#else
#include "players/slots/pilot_join/rust_lua.h"
#endif
