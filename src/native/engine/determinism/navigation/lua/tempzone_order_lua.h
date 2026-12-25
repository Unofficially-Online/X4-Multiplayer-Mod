/* Tempzone order (Lua): gate.tempzone_order, gate.tempzone_record, gate.tempzone_live, gate.tempzone_near,
 * gate.tempzone_order_status and gate.tempzone_order_row (determinism/navigation/tempzone_order.h).
 * The probe (tools/dev/native_gate_probe.lua) calls them on the UI thread. core/gate.c includes this file
 * where these functions stood in the unit.
 * History: docs/native/history/tempzone_order.md */

#ifndef X4MP_RUST_TEMPZONE_ORDER /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.tempzone_order(mode): 'order' or 'observe', before the first admitted frame; 1 armed. */
static int lua_tempzone_order(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    int m = mode && length == 5 && !memcmp(mode, "order", 5)     ? TZ_ORDER
            : mode && length == 7 && !memcmp(mode, "observe", 7) ? TZ_OBSERVE
                                                                 : TZ_OFF;
    p_lua_pushnumber(L, m != TZ_OFF && tz_arm(m, path_options));
    return 1;
}
/* gate.tempzone_record(): native_gate_tempzone_record, right after gate.tempzone_order('order'). */
static int lua_tempzone_record(lua_State *L) {
    p_lua_pushnumber(L, tz_record_arm());
    return 1;
}
/* gate.tempzone_live(): native_gate_tempzone_live, right after gate.tempzone_order('order'). */
static int lua_tempzone_live(lua_State *L) {
    p_lua_pushnumber(L, tz_live_arm());
    return 1;
}
/* gate.tempzone_near(): native_gate_tempzone_near, right after gate.tempzone_order('order'). */
static int lua_tempzone_near(lua_State *L) {
    p_lua_pushnumber(L, tz_near_arm());
    return 1;
}

/* ---- Status and rows ---- */

/* gate.tempzone_order_status(): the module's status row, or nil. */
static int lua_tempzone_order_status(lua_State *L) {
    /* With the live and record fields: about 1150 characters at the widest values. */
    char out[1536];
    int n = 0;
    out[0] = 0;
    if (accept_ui()) {
        n = srow_done("tempzone_order_status", out, sizeof(out), tz_status(out, sizeof(out)));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.tempzone_order_row(index): the TEMPZONE_ROW of that index, or nil. */
static int lua_tempzone_order_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[384];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = tz_row((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/tempzone_order/rust_check.h"
#endif
#else
#include "determinism/navigation/tempzone_order/rust_lua.h"
#endif
