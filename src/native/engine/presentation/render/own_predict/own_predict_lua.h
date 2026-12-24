/* Own predict, Lua surface: gate.own_predict, _feel, _frame, _status (module own_predict) and the
 * HUD's gate.own_predict_hud_arm, _hud, _hud_open, _hud_status (module own_predict_hud).
 * The probe arms them before the first admitted tick and calls the frame once per tick on the UI thread.
 * Turn on: native_gate_own_predict = 'present' (on in every session); native_gate_own_predict_hud (on).
 * History: docs/native/history/own_predict.md */

#ifndef X4MP_RUST_OWN_PREDICT /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (tools/dev/native_gate_probe.lua, UI thread).
 *   gate.own_predict(mode, others, tau_ms, horizon_cap)   at arming, before the first admitted tick
 *   gate.own_predict_feel(stop, turns, zones, smooth, ramp, suit) before gate.own_predict
 *   gate.own_predict_frame(tick)                         once per admitted tick, after the stock capture
 *   gate.own_predict_status()                            the OWN_PREDICT_STATUS row
 *   gate.own_predict_hud_arm()                           at arming, after gate.own_predict('present', ...)
 *   gate.own_predict_hud(0|1|2)                          around the probe's own frame; 2 a diagnostic scope
 *   gate.own_predict_hud_open(), _hud_status()           diagnostic: inside or outside; the HUD's status */

/* ---- Own ship prediction ---- */

/* mode 'observe', 'present' or 'swap'; others 0|1: also predict the other stock slots' ships; tau_ms 0..2000:
 * the correction's time constant; horizon_cap 1..30 ticks. After gate.pilot_stock and gate.pilot_present. An
 * identical rerun after a loading-UI reload succeeds. Returns 1, or 0 and why. */
static int lua_own_predict(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length), *why = "ui";
    double others = p_lua_tonumber(L, 2), tau = p_lua_tonumber(L, 3), cap = p_lua_tonumber(L, 4);
    int kind = mode && !strcmp(mode, "observe")   ? OPRED_OBSERVE
               : mode && !strcmp(mode, "present") ? OPRED_PRESENT
               : mode && !strcmp(mode, "swap")    ? OPRED_SWAP
                                                  : OPRED_OFF,
        ok = 0;
    if (!kind) {
        why = "mode";
    } else if (!(isfinite(others) && (others == 0 || others == 1) && isfinite(tau) && floor(tau) == tau &&
                 tau >= 0 && tau <= OPRED_TAU_MAX_MS && isfinite(cap) && floor(cap) == cap && cap >= 1 &&
                 cap <= OPRED_HORIZON_MAX)) {
        why = "range";
    } else if (accept_ui()) {
        ok = opred_arm_joined(kind, (int)others, (unsigned)tau, (unsigned)cap, &why);
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* Set stop, turns, zones, smooth and ramp before arming prediction. Repeating the values succeeds.
 * A stopped ship stands still. Score turn models on turning steps and keep the lead across zone
 * borders. Smooth changes in drawn speed. Return 1 for success or 0 for refusal. */
static int lua_own_predict_feel(lua_State *L) {
    double v[5];
    int ok = accept_ui();
    for (unsigned i = 0; i < 5; i++) {
        v[i] = p_lua_tonumber(L, (int)i + 1);
        ok = ok && (v[i] == 0 || v[i] == 1);
    }
    const double suit = p_lua_tonumber(L, 6);
    ok = ok && (suit == 0 || suit == 1 || suit == 2);
    p_lua_pushnumber(L, ok && opred_feel((int)v[0], (int)v[1], (int)v[2], (int)v[3], (int)v[4]) &&
                                opred_suit_set((int)suit));
    return 1;
}
/* One step: the per-tick row, or nil and a reason. */
static int lua_own_predict_frame(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    char out[2048];
    const char *why = "ui";
    int n = 0;
    if (accept_ui() && stats.active && boot_phase == 3 && isfinite(tick) && floor(tick) == tick &&
        tick >= 1 && tick < 9007199254740992.0 && opred_frame((uint64_t)tick, &why)) {
        n = opred_row(out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
        return 1;
    }
    if (!strcmp(why, "-")) {
        why = "row";
    }
    p_lua_pushnil(L);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* Totals, error and lead statistics, resets by cause: the OWN_PREDICT_STATUS row. */
static int lua_own_predict_status(lua_State *L) {
    char out[16384];
    out[0] = 0;
    int n = srow_done("own_predict_status", out, sizeof(out),
                      accept_ui() && opred_armed ? opred_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- The HUD on the displayed camera (presentation/ui/own_predict_hud.h) ---- */

/* After gate.own_predict('present', ...); 1, or 0 and why. */
static int lua_own_predict_hud_arm(lua_State *L) {
    const int ok = accept_ui() && ophud_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, ophud_why, strlen(ophud_why));
    return 2;
}
/* (0) before the probe's frame, which reads the simulated state, and (1) after it. (1) returns 1 when
 * displayed poses are in place: only when armed and inside a UI entry that closes the scope. (2) opens a
 * scope of its own for the diagnostic rows (native_gate_own_predict_hud_probe), closed by (0). */
static int lua_own_predict_hud(lua_State *L) {
    const double on = p_lua_tonumber(L, 1);
    int ok = 0;
    if (accept_ui() && (on == 1.0 || on == 2.0)) {
        ok = ophud_enter_as(on == 2.0); /* 2: the diagnostic's own scope */
        if (on == 1.0 && ophud_in_ui && !fpres_open && !pres_paused) {
            fpres_view_mark(stats.slot);
        }
    } else if (accept_ui() && on == 0.0) {
        if (ophud_open) {
            ophud_leave();
        } else {
            ++ophud_unbalanced;
        }
        if (ophud_in_ui && !fpres_open) {
            fpres_view_mark(0);
        }
        ok = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* Diagnostic: 1 inside the display scope. */
static int lua_own_predict_hud_open(lua_State *L) {
    p_lua_pushnumber(L, ophud_open);
    return 1;
}
/* The HUD's status row. */
static int lua_own_predict_hud_status(lua_State *L) {
    char out[512];
    int n = ophud_status(out, sizeof(out));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/render/own_predict/rust_check.h"
#endif
#else
#include "presentation/render/own_predict/rust_lua.h"
#endif
