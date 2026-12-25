/* Parallel pathing (Lua): gate.path_parallel, gate.path_keyed and gate.path_parallel_status
 * (determinism/navigation/path_parallel.h). gate.path_parallel also arms path_lean, path_stamp and path_pass.
 * The probe (tools/dev/native_gate_probe.lua) calls them on the UI thread. core/gate.c includes this file
 * where these functions stood in the unit.
 * History: docs/native/history/path_parallel.md */

#ifndef X4MP_RUST_PATH_PARALLEL /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.path_parallel(H, order, lean, stamp, pass, from): native_gate_path_parallel; 1 armed.
 *   H       helper threads, 0..PPAR_MAX_HELPERS
 *   order   'size' (nil: the default), 'forward' or 'reverse' (the order tests)
 *   lean    path_lean (determinism/creation/registry.h): 'lean' or 'check'; nil: off
 *   stamp   native_gate_path_stamp (determinism/navigation/path_stamp.h): 'stamp' or 'check'; nil: off
 *   pass    native_gate_path_pass (determinism/navigation/path_pass.h): 'own' or 'check'; nil: off
 *   from    the step from which 'check' turns into 'own' (a test); absent: never */
static int lua_path_parallel(lua_State *L) {
    double h = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *o = p_lua_tolstring(L, 2, &length);
    int order = !o || (length == 4 && !memcmp(o, "size", 4)) ? PPAR_ORDER_SIZE
                : length == 7 && !memcmp(o, "forward", 7)    ? PPAR_ORDER_FORWARD
                : length == 7 && !memcmp(o, "reverse", 7)    ? PPAR_ORDER_REVERSE
                                                             : -1;
    size_t lean_length = 0;
    const char *lean = p_lua_tolstring(L, 3, &lean_length);
    const int mode = lean && lean_length == 4 && !memcmp(lean, "lean", 4)    ? 1
                     : lean && lean_length == 5 && !memcmp(lean, "check", 5) ? 2
                     : lean                                                  ? -1
                                                                             : 0;
    size_t stamp_length = 0;
    const char *stamp = p_lua_tolstring(L, 4, &stamp_length);
    const int pstamp = stamp && stamp_length == 5 && !memcmp(stamp, "stamp", 5)   ? PSTAMP_ON
                       : stamp && stamp_length == 5 && !memcmp(stamp, "check", 5) ? PSTAMP_CHECK
                       : stamp                                                    ? -1
                                                                                  : 0;
    int ok = accept_ui() && isfinite(h) && h >= 0 && h <= PPAR_MAX_HELPERS && floor(h) == h && order >= 0 &&
             mode >= 0 && pstamp >= 0;
    size_t pass_length = 0;
    const char *pass = p_lua_tolstring(L, 5, &pass_length);
    const int own = pass && pass_length == 3 && !memcmp(pass, "own", 3)     ? 1
                    : pass && pass_length == 5 && !memcmp(pass, "check", 5) ? 2
                    : pass                                                  ? -1
                                                                            : 0;
    const double from = p_lua_tonumber(L, 6);
    ok = ok && own >= 0 && isfinite(from) && from >= 0 && from <= 1e9 && floor(from) == from &&
         ppar_arm((unsigned)h, order);
    /* Stamp and pass are a client's own choice: one that cannot be armed stays off, and the session plays. */
    if (ok && pstamp) {
        pstamp_arm(pstamp);
    }
    if (ok && own) {
        ppass_arm(own);
    }
    if (ok) {
        lean_mode = mode;
        ppass_from = (uint64_t)from;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.path_keyed(P, N, every, count, P1, ..): native_gate_path_keyed, native_gate_path_deal (N; 0: off) and
 * native_gate_path_keyed_test (every, count and the alternative turns); a missing argument reads 0. */
static int lua_path_keyed(lua_State *L) {
    unsigned v[4 + PPAR_ALTS] = {0};
    int ok = accept_ui();
    for (int i = 0; i < 4 + (int)PPAR_ALTS && ok; i++) {
        const double d = p_lua_tonumber(L, i + 1);
        if (!(isfinite(d) && d >= 0 && d <= 100000 && floor(d) == d)) {
            ok = 0;
        } else {
            v[i] = (unsigned)d;
        }
    }
    p_lua_pushnumber(L, ok && ppar_keyed_arm(v[0], v[1], v[2], v + 4, v[3]));
    return 1;
}

/* ---- Status ---- */

/* gate.path_parallel_status(): the PATH_PARALLEL row, or nil. */
static int lua_path_parallel_status(lua_State *L) {
    char out[4096];
    out[0] = 0;
    int n = srow_done("path_parallel_status", out, sizeof(out),
                      accept_ui() ? ppar_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/path_parallel/rust_check.h"
#endif
#else
#include "determinism/navigation/path_parallel/rust_lua.h"
#endif
