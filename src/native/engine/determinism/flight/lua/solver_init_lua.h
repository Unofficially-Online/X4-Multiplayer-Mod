/* Solver init (Lua): gate.solver_init, gate.solver_init_site, gate.solver_init_row and
 * gate.solver_init_status (determinism/flight/solver_init.h). The probe (tools/dev/native_gate_probe.lua)
 * calls them on the UI thread. core/gate.c includes this file where these functions stood in the unit.
 * History: docs/native/history/solver_init.md */

#ifndef X4MP_RUST_SOLVER_INIT /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.solver_init(mode, cats, only_from, only_to, skip, fill): before the first frame; mode 1 zero,
 * 2 measure, 3 cross, 4 verify, or no arguments (sinit_call_form). The rest are diagnostic. 1 armed. */
static int lua_solver_init(lua_State *L) {
    unsigned skip = 0;
    /* No arguments: the release line's form. */
    const int m = sinit_call_form(p_lua_tonumber(L, 1), p_lua_tonumber(L, 5), &skip);
    double c = p_lua_tonumber(L, 2);
    if (!isfinite(c) || c < 1 || c > 255 || floor(c) != c) {
        c = 255;
    }
    double fill = p_lua_tonumber(L, 6);
    if (!isfinite(fill) || fill < 1 || fill > 255 || floor(fill) != fill) {
        fill = SINIT_MEASURE_FILL;
    }
    {
        /* A diagnostic: the site indices 'measure' and 'cross' apply to. */
        const double lo = p_lua_tonumber(L, 3), hi = p_lua_tonumber(L, 4);
        if (!sinit_armed && isfinite(lo) && isfinite(hi) && lo >= 0 && hi > lo && hi <= SINIT_SITES) {
            sinit_only_lo = (unsigned)lo;
            sinit_only_hi = (unsigned)hi;
        }
    }
    p_lua_pushnumber(L, m != SINIT_OFF && sinit_arm(m, stats.slot, (unsigned)c, skip, (unsigned)fill));
    return 1;
}

/* ---- Rows and status ---- */

/* gate.solver_init_site(index): a site's counts ("" none yet), nil past the last site. */
static int lua_solver_init_site(lua_State *L) {
    const double index = p_lua_tonumber(L, 1);
    static char out[256];
    int n = -1;
    if (accept_ui() && isfinite(index) && index >= 0 && floor(index) == index) {
        n = sinit_site_text((unsigned)index, out, sizeof(out));
    }
    if (n >= 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.solver_init_row(index): the SOLVER_INIT_ROW of that index ('measure'), or nil. */
static int lua_solver_init_row(lua_State *L) {
    const double index = p_lua_tonumber(L, 1);
    static char out[512];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && floor(index) == index) {
        n = sinit_row_text((unsigned)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.solver_init_status(): the SOLVER_INIT row; (1): the BOND_ENDED row (solver_init/nav_set.h); or nil. */
static int lua_solver_init_status(lua_State *L) {
    char out[1024];
    const int bonds = p_lua_tonumber(L, 1) == 1;
    out[0] = 0;
    int n = !accept_ui() ? 0 : bonds ? nset_status(out, sizeof(out)) : sinit_status(out, sizeof(out));
    n = srow_done("solver_init_status", out, sizeof(out), n);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/flight/solver_init/rust_check.h"
#endif
#else
#include "determinism/flight/solver_init/rust_lua.h"
#endif
