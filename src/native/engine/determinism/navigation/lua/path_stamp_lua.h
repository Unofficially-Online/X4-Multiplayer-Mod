/* Path stamp (Lua): gate.path_stamp_status (determinism/navigation/path_stamp.h).
 * The module is armed by gate.path_parallel's fourth argument (navigation/path_parallel/path_parallel_lua.h).
 * The probe (tools/dev/native_gate_probe.lua) calls it on the UI thread. core/gate.c includes this file
 * where the function stood in the unit.
 * History: docs/native/history/path_stamp.md */

#ifndef X4MP_RUST_PATH_STAMP /* the C Lua methods; Rust: rust_lua.h */
/* ---- Status ---- */

/* gate.path_stamp_status(): the PATH_STAMP row, or nil. */
static int lua_path_stamp_status(lua_State *L) {
    char out[4096];
    out[0] = 0;
    int n = srow_done("path_stamp_status", out, sizeof(out),
                      accept_ui() ? pstamp_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/path_stamp/rust_check.h"
#endif
#else
#include "determinism/navigation/path_stamp/rust_lua.h"
#endif
