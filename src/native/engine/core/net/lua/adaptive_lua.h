/* Adaptive (Lua): the gate methods of protocol 5 and its fields in gate.poll().
 * The probe arms the relay-chosen input delay and relay forwarding, and reads the plan and each step's lag.
 * Turn on: native_gate_lookahead = 'adaptive', native_gate_lookahead_max (4), native_gate_adaptive_forward.
 * Limits: arm before gate.start or gate.boot; after a UI reload only the same values return 1.
 * History: docs/native/history/adaptive.md */

#ifndef X4MP_RUST_ADAPTIVE /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (UI thread, the probe).
 *   gate.lookahead_adaptive(kmax)   after gate.wire(3, N), before the start: the relay picks windows 1..kmax
 *   gate.adaptive_forward(on)       after gate.lookahead_adaptive, before the start: run on forwarded copies
 *   gate.adaptive_status()          the ADAPTIVE status text
 *   gate.adaptive_plan()            pilot delay, lag and entries held once the plan arrived; nil before
 *   adapt_push(L)                   gate.poll() (core/gate_lua_inputs.h): protocol 5's fields */

/* Allow a longer first permit only when configured before the gate starts. */
static int lua_first_wait(lua_State *L) {
    double ms = p_lua_tonumber(L, 1);
    int ok = !used && isfinite(ms) && ms >= 1000 && ms <= FIRST_WAIT_MAX_MS && floor(ms) == ms;
    if (ok) {
        first_wait_ms = (unsigned)ms;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

/* Switches and stop reasons: core/net/adaptive.h. */

/* ---- Arming ---- */

static int lua_lookahead_adaptive(lua_State *L) {
    double k = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, isfinite(k) && floor(k) == k && k >= 1 && k <= ADAPT_KMAX_MAX && p_lua_rawseti &&
                                adapt_configure((unsigned)k));
    return 1;
}
static int lua_adaptive_forward(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, (on == 0 || on == 1) && adapt_forward_configure(on == 1));
    return 1;
}

/* ---- Plan and status ---- */

static int lua_adaptive_status(lua_State *L) {
    char out[768];
    int n = adapt_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* The plan arrives with the first permits, before the first gated step. After a UI reload the probe
 * re-arms the pilot records with its delay. */
#ifdef ADAPT_WITH_PILOT
/* What the pilot modules are armed with now: the delay follows the step rate. */
#define ADAPT_PILOT_NOW pilot_delay
#else
#define ADAPT_PILOT_NOW adapt_e(adapt_epoch - 1)->pilot
#endif
static int lua_adaptive_plan(lua_State *L) {
    if (!wire_adaptive || !adapt_epoch) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, adapt_follows ? ADAPT_PILOT_NOW : adapt_entries[0].pilot);
    p_lua_pushnumber(L, adapt_follows ? adapt_e(adapt_epoch - 1)->lag : adapt_entries[0].lag);
    p_lua_pushnumber(L, adapt_epoch);
    return 3;
}

/* ---- Poll fields ---- */

/* gate.poll() fields of protocol 5, after s.inputs (the keys are an interface):
 *   adaptive      schedule entries held
 *   lookahead     the window of the inputs taken
 *   inputs_tick   their proposal tick; absent for a gap permit and before the first sourced one
 *   quiet         1 when the proposal of s.issued must stay empty: it is held back for a later tick
 *   lag           that proposal's lag: it applies at tick s.issued + lag
 *   pilot_delay   the plan's
 *   dropped       the mask of dropped slots */
static void adapt_push(lua_State *L) {
    p_lua_pushnumber(L, adapt_epoch);
    p_lua_setfield(L, -2, "adaptive");
    p_lua_pushnumber(L, wire_lookahead);
    p_lua_setfield(L, -2, "lookahead");
    if (adapt_source_set) {
        p_lua_pushnumber(L, (double)adapt_source);
        p_lua_setfield(L, -2, "inputs_tick");
    }
    if (!adapt_epoch) {
        return;
    }
    int quiet = adapt_quiet(stats.issued);
    p_lua_pushnumber(L, quiet);
    p_lua_setfield(L, -2, "quiet");
    if (!quiet) {
        p_lua_pushnumber(L, adapt_lag(stats.issued));
        p_lua_setfield(L, -2, "lag");
    }
    p_lua_pushnumber(L, adapt_follows ? adapt_e(adapt_epoch - 1)->pilot : adapt_entries[0].pilot);
    p_lua_setfield(L, -2, "pilot_delay");
    p_lua_pushnumber(L, adapt_mask);
    p_lua_setfield(L, -2, "dropped");
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "core/net/adaptive/rust_check.h"
#endif
#else
#include "core/net/adaptive/rust_lua.h"
#endif
