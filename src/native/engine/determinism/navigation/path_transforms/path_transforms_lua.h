/* Path transforms (Lua): gate.path_transforms, gate.path_transforms_status, gate.path_transforms_dock_rows,
 * gate.path_transforms_rows_all and gate.path_transforms_row (determinism/navigation/path_transforms.h).
 * The probe (tools/dev/native_gate_probe.lua) calls them on the UI thread. core/gate.c includes this file
 * where these functions stood in the unit.
 * History: docs/native/history/path_transforms.md */

#ifndef X4MP_RUST_PATH_TRANSFORMS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming and status ---- */

/* gate.path_transforms(mode, from, to): native_gate_path_transforms, mode 'sim', 'observe', 'all' or
 * 'all+outside'; from and to, when given, the row window. 1 armed. */
static int lua_path_transforms(lua_State *L) {
    const char *mode = p_lua_tolstring(L, 1, NULL);
    int m = mode && !strcmp(mode, "sim")       ? PTF_SIM
            : mode && !strcmp(mode, "observe") ? PTF_OBSERVE
            : mode && !strcmp(mode, "all")     ? PTF_ALL
            : mode && !strcmp(mode, "all+outside") ? PTF_ALL_OUTSIDE
                                               : PTF_OFF;
    double from = p_lua_tonumber(L, 2), to = p_lua_tonumber(L, 3);
    int window = 1;
    if (isfinite(from) && isfinite(to) && to > 0) {
        window = from >= 1 && to >= from && to < 9007199254740992.0 && floor(from) == from &&
                 floor(to) == to && ptf_window((uint64_t)from, (uint64_t)to);
    }
    p_lua_pushnumber(L, m != PTF_OFF && window && ptf_arm(m));
    return 1;
}
/* gate.path_transforms_status(): the module's status row, or nil. */
static int lua_path_transforms_status(lua_State *L) {
    char out[1536]; /* 1024 was cut at the widest with all counts */
    out[0] = 0;
    int n = srow_done("path_transforms_status", out, sizeof(out),
                      accept_ui() ? ptf_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- Rows (diagnostic) ---- */

/* gate.path_transforms_dock_rows(): native_gate_path_transforms_dock_rows, before gate.path_transforms. */
static int lua_path_transforms_dock_rows(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && ptf_dock_rows_arm());
    return 1;
}
/* gate.path_transforms_rows_all(): native_gate_path_transforms_rows_all, before gate.path_transforms. */
static int lua_path_transforms_rows_all(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && ptf_window_all_arm());
    return 1;
}
/* gate.path_transforms_row(index): the PATH_TRANSFORMS row of that index, or nil; index -1: how many there
 * are. */
static int lua_path_transforms_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[1024];
    if (index == -1 && accept_ui()) {
        p_lua_pushnumber(L, (double)InterlockedCompareExchange64(&ptf_rows, 0, 0));
        return 1;
    }
    int n = accept_ui() && isfinite(index) && index >= 0 && floor(index) == index
                    ? ptf_row_text((uint64_t)index, out, sizeof(out))
                    : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/path_transforms/rust_check.h"
#endif
#else
#include "determinism/navigation/path_transforms/rust_lua.h"
#endif
