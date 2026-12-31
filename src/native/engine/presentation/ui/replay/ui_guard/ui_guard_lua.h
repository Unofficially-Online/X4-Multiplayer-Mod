/* UI guard, Lua surface: gate.ui_guard_pins, gate.ui_guard, gate.ui_guard_status, gate.ui_guard_refusals,
 * and the arming calls of two neighbours: gate.ui_compslot, gate.ui_compslot_talk, gate.ui_reload_hold.
 * The probe calls them while it arms a session (native_gate_ui_guard, native_gate_ui_compslot,
 * native_gate_ui_reload_hold: all on in every session). Every call runs on X4's UI thread.
 * History: docs/native/history/ui_guard.md */

#ifndef X4MP_RUST_UI_GUARD /* the C Lua methods; Rust: rust_lua.h */
/* Entry points: Lua methods registered in core/gate.c.
 *   lua_ui_guard_pins       tools/dev/native_gate_probe.lua, at the pin check before modules patch X4
 *   lua_ui_guard            native_gate_probe.lua, after gate.ui_replay, before the first admitted tick
 *   lua_ui_compslot         native_gate_probe.lua, after gate.ui_guard (presentation/ui/menus/ui_compslot.h)
 *   lua_ui_reload_hold      native_gate_probe.lua, after gate.pilot_stock (players/ui_reload_hold.h)
 *   lua_ui_compslot_talk    tools/dev/native_gate_ui_replay_core.lua, every UI poll
 *   lua_ui_guard_refusals   native_gate_ui_replay_core.lua, every UI poll: the refusals for the info line
 *   lua_ui_guard_wait       native_gate_probe.lua, after gate.ui_guard (native_gate_ui_guard_wait)
 *   lua_ui_guard_wait_status  native_gate_ui_replay_core.lua, every frame from there to the first step
 *   lua_ui_guard_status     the UI_GUARD_STATUS row: every 120 ticks and at the stop */

/* ---- The guard ---- */

/* gate.ui_guard_pins(): 1, or 0 and the first entry whose bytes differ from the pinned build.
 * gate.ui_guard answers later from this cached check. */
static int lua_ui_guard_pins(lua_State *L) {
    char why[32];
    int ok = accept_ui() && uiguard_pins();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_guard:%x", pin_failed_rva);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_guard(groups): a bit mask of the groups in ui_guard.h's order, all = 65535.
 * 1 and the number of entries, or 0 and the reason. */
static int lua_ui_guard(lua_State *L) {
    double groups = p_lua_tonumber(L, 1);
    uiguard_refuse("arguments");
    uiguard_lua_string = (const char *(*)(
            void *, int, size_t *))p_lua_tolstring; /* the rows' arguments (UIGUARD_ARGS_*) */
    uiguard_lua_known(L);
    int ok = isfinite(groups) && floor(groups) == groups && groups >= 1 && groups <= UIGUARD_ALL_GROUPS &&
             accept_ui() && uiguard_arm((unsigned)groups);
    p_lua_pushnumber(L, ok);
    if (ok) {
        unsigned n = 0;
        for (unsigned i = 0; i < uiguard_count; i++) {
            n += uiguard_selected(&uiguard_tab[i]);
        }
        p_lua_pushnumber(L, n);
        return 2;
    }
    p_lua_pushlstring(L, uiguard_arm_why, strlen(uiguard_arm_why));
    return 2;
}

/* ---- Neighbours armed after the guard ---- */
#else
#include "presentation/ui/replay/ui_guard/rust_lua.h"
#endif
#include "presentation/ui/replay/lua/ui_guard_neighbours_lua.h"
#ifndef X4MP_RUST_UI_GUARD

/* ---- The guard's status and refusals ---- */

/* gate.ui_guard_wait(groups): arms the wait before the first step; `groups` as gate.ui_guard's are refused in it,
 * 0 counts alone. 1, or 0 and the reason. */
static int lua_ui_guard_wait(lua_State *L) {
    double groups = p_lua_tonumber(L, 1);
    uiguard_refuse("arguments");
    int ok = isfinite(groups) && floor(groups) == groups && groups >= 0 && groups <= UIGUARD_ALL_GROUPS &&
             accept_ui() && uiguard_arm_wait((unsigned)groups);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uiguard_arm_why, strlen(uiguard_arm_why));
    return 2;
}
/* gate.ui_guard_wait_status(): the wait's state (UIGUARD_WAIT_*), how many calls it refused, and its row. Reads alone,
 * from any thread: in the wait the gate does not know the UI's thread yet (accept_ui). */
static int lua_ui_guard_wait_status(lua_State *L) {
    char out[4096];
    int n = uiguard_wait_status(out, sizeof(out));
    p_lua_pushnumber(L, uiguard_wait);
    p_lua_pushnumber(L, (double)uiguard_wait_refusals());
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 3;
}
/* gate.ui_guard_status(): the guard's status row, nil when it is not armed. */
static int lua_ui_guard_status(lua_State *L) {
    static char out[4096];
    int n = accept_ui() && uiguard_armed ? uiguard_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_guard_refusals(): "tick:name:group,..." since the last call, nil when none. */
static int lua_ui_guard_refusals(lua_State *L) {
    char out[4096];
    int n = accept_ui() && uiguard_armed ? uiguard_refusals_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/ui_guard/rust_check.h"
#endif
#endif
