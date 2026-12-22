/* UI missions, Lua surface: the gate.ui_missions_* functions the probe and the replay's Lua core call.
 * Arming, a captured conversation call, a mission event's apply, cue references, receipt and rows.
 * Used by tools/dev/native_gate_probe.lua and tools/dev/native_gate_ui_replay_core.lua, on the UI thread.
 * Turn on: with the UI missions module (native_gate_ui_replay families 'missions', 'conversation'; on).
 * History: docs/native/history/ui_missions.md */

#ifndef X4MP_RUST_UI_MISSIONS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* The capture's reader of a Lua call's number argument, handed to uimis_arm (tests hand their own). */
static double uimis_lua_tonumber(void *L, int index) {
    return (double)p_lua_tonumber((lua_State *)L, index);
}
/* gate.ui_missions([offers]): 1, or 0 and the reason.
 * After gate.ui_replay and gate.ui_guard with the families' groups, before the first step.
 * offers 1: a mission offer's interaction travels (native_gate_offer_monitor). */
static int lua_ui_missions(lua_State *L) {
    uimis_offer_monitor = p_lua_tonumber(L, 1) == 1.0;
    int ok = accept_ui() && uimis_arm(uimis_lua_tonumber);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uimis_why, strlen(uimis_why));
    return 2;
}

/* ---- Capture and apply ---- */

/* gate.ui_missions_push(op, hex): a conversation call the Lua core captured, pushed as an event; 1 or 0.
 * Slot 1's always; another slot's start, and its owner's other calls, with conversation owners armed.
 * The apply asks the same again, the same on every PC. */
static int lua_ui_missions_push(lua_State *L) {
    double op = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = "ui_conversation";
    const unsigned slot = pstk_capture_slot;
    int ok = accept_ui() && uirep_armed && uimis_armed && op == UIMIS_OP_CONVERSATION &&
             (slot == 1 || cvo_armed) && text && length <= 2 * UIREP_EVENT_MAX &&
             pstk_unhex(text, length, data, sizeof(data), &n) &&
             uimis_event_ok(slot, UIMIS_OP_CONVERSATION, data, n, &why) &&
             (slot == 1 || data[0] == UIMIS_C_START || cvo_may(slot));
    if (!ok) {
        if (uirep_armed) {
            uirep_note_refusal("conversation", why);
        }
        p_lua_pushnumber(L, 0);
        return 1;
    }
    p_lua_pushnumber(L, uirep_push(UIMIS_OP_CONVERSATION, data, n));
    return 1;
}
/* gate.ui_missions_run(slot, hex): one mission event in the probe's frame, on every PC.
 * 1 and X4's answer, or 0 and why nothing ran. A reference that differs, or a bad decode, stops. */
static int lua_ui_missions_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    char what[128] = "refused";
    int r = -1;
    if (accept_ui() && uirep_armed && uimis_armed && InterlockedCompareExchange(&uirep_replaying, 0, 0) &&
        isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS && text &&
        pstk_unhex(text, length, data, sizeof(data), &n)) {
        r = uimis_run((unsigned)slot, data, n, what, sizeof(what));
    }
    if (r < 0) {
        uirep_async_fail(!strcmp(what, "ref_mismatch") ? "ui_ref_mismatch" : "ui_missions");
    }
    p_lua_pushnumber(L, r > 0);
    p_lua_pushlstring(L, what, strlen(what));
    return 2;
}

/* ---- Cue references ---- */

/* gate.ui_missions_cue_ref(decimal ID): an MD cue's reference in hex, nil when the ID names no cue. */
static int lua_ui_missions_cue_ref(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    unsigned char ref[UIMIS_REF];
    char hex[2 * UIMIS_REF + 1];
    uint64_t id = text && length && length < 21 ? strtoull(text, NULL, 10) : 0;
    if (!accept_ui() || !uirep_armed || !uimis_armed || !id || !uimis_put_cue(ref, id)) {
        p_lua_pushnil(L);
        return 1;
    }
    pilot_hex(ref, UIMIS_REF, hex);
    p_lua_pushlstring(L, hex, 2 * UIMIS_REF);
    return 1;
}
/* gate.ui_missions_cue_resolve(hex): the decimal ID, or nil and 'gone' (the same on every PC).
 * nil and 'mismatch' stops the session. */
static int lua_ui_missions_cue_resolve(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    unsigned char ref[UIMIS_REF];
    unsigned n = 0;
    uint64_t id = 0;
    if (!accept_ui() || !uirep_armed || !uimis_armed || !pstk_unhex(text, length, ref, sizeof(ref), &n) ||
        n != UIMIS_REF) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "encoding", 8);
        return 2;
    }
    int resolved = uimis_resolve(ref, &id);
    if (resolved < 0) {
        uirep_async_fail("ui_ref_mismatch");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "mismatch", 8);
        return 2;
    }
    if (!resolved) {
        InterlockedIncrement64(&uirep_stale);
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "gone", 4);
        return 2;
    }
    char decimal[24];
    int m = snprintf(decimal, sizeof(decimal), "%llu", (unsigned long long)id);
    p_lua_pushlstring(L, decimal, (size_t)m);
    return 1;
}

/* ---- Receipt, rows and status ---- */

/* gate.ui_missions_frame(): this step's part of the receipt, nil when not armed. */
static int lua_ui_missions_frame(lua_State *L) {
    char out[96];
    int n = accept_ui() && uimis_armed ? uimis_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_missions_state(): the managers' counts, a row only (not in the receipt). */
static int lua_ui_missions_state(lua_State *L) {
    char out[128];
    int n = accept_ui() && uimis_armed ? uimis_state_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_missions_status(): the status row. */
static int lua_ui_missions_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? uimis_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_missions_rows(): what the guard's hook captured since the last call, nil when nothing. */
static int lua_ui_missions_rows(lua_State *L) {
    char out[2048];
    int n = accept_ui() && uimis_armed ? uimis_rows_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.raw_mission_offers(): Lua array of decimal offer IDs read directly from
 * UIMIS_MISSION_MANAGER + UIMIS_OFFERS (unfiltered by player/scope/discovery); nil when unreadable. */
static int lua_raw_mission_offers(lua_State *L) {
    static uint64_t ids[UIMIS_RAW_OFFERS_MAX];
    int n = accept_ui() && p_lua_rawseti ? uimis_raw_offers(ids, UIMIS_RAW_OFFERS_MAX) : -1;
    if (n < 0) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_createtable(L, n, 0);
    for (int i = 0; i < n; i++) {
        char decimal[24];
        int m = snprintf(decimal, sizeof(decimal), "%llu", (unsigned long long)ids[i]);
        p_lua_pushlstring(L, decimal, (size_t)m);
        p_lua_rawseti(L, -2, i + 1);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/missions/ui_missions/rust_check.h"
#endif
#else
#include "players/missions/ui_missions/rust_lua.h"
#endif
