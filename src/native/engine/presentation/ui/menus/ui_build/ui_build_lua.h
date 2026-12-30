/* UI build, Lua surface: the gate.ui_build* methods of the build and assets families.
 * ui_build.h and ui_construct.h do the work; the build Lua core and the probe call them.
 * No switch of its own: the build and assets families of native_gate_ui_replay (on in every session).
 * History: docs/native/history/ui_build.md */

#ifndef X4MP_RUST_UI_BUILD /* the C Lua methods; Rust: rust_lua.h */
/* Entry points: gate.* methods on the UI thread. Callers in tools/dev/: the probe is native_gate_probe.lua,
 * the build core native_gate_ui_build_core.lua, the replay core native_gate_ui_replay_core.lua.
 *   gate.ui_build(factions, ids)         the probe, at arming after gate.ui_replay and gate.ui_guard
 *   gate.ui_build_add(id, hex, scoped[, sale])   a Lua record into the open batch, in the local phase
 *   gate.ui_build_flush()                the build core, at a commit scope's end and in the probe's frame
 *   gate.ui_build_part(slot, hex)        the build core, one batch part at its apply, every client
 *   gate.ui_build_step(slot, tick)       the build core, the next record of a whole batch at the apply
 *   gate.ui_build_lua_done(slot, ok)     the build core, after it ran a Lua record
 *   gate.ui_build_plan(station, spec)    the build core, a scripted plan (native_gate_ui_build_script 'plan')
 *   gate.ui_build_plot(station,...)          the build core: a plot's size as the menus show it
 *   gate.ui_build_planned(station)       the build and replay cores, a read
 *   gate.ui_build_frame(tick)            the build core, every frame: UI_BUILD_FRAME
 *   gate.ui_build_status()               the build core, every status tick: UI_BUILD_STATUS
 *   gate.ui_build_refusals()             the build core, every frame: the refusals since the last call
 * A malformed batch or a record that fails at the apply stops the replay: UIREP_STOP_REASON. */

/* ---- Arming ---- */
/* gate.ui_build_long(on): long transfers (native_gate_ui_build_long, a session default), before
 * gate.ui_build, the same on every client. 1, or 0 once armed with the other value. The probe arms twice in
 * one X4 (the load reloads the UI and runs it again; gate.ui_build answers the second arming as a rerun): the
 * same value again is 1. */
static int lua_ui_build_long(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && (on == 0 || on == 1) && (!uibuild_armed || uibuild_stream.enabled == (on == 1));
#ifdef X4MP_RUST_UI_CONSTRUCT
    if (on == 1) {
        ok = 0;
    }
#endif
    if (ok) {
        uibuild_stream.enabled = on == 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

/* gate.ui_build(factions[, faction_ids]): 1, or 0 and why.
 * factions 1 is factions mode: slots 2+ only build stations, in the trade family's faction scope.
 * faction_ids "player,x4lan_player2,..." is the identity plan's faction of each slot, a plot's faction. */
static int lua_ui_build(lua_State *L) {
    double factions = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *ids = p_lua_tolstring(L, 2, &length);
    uibuild_refuse("arguments");
    int ok = (factions == 0 || factions == 1) && accept_ui() &&
             (!ids || (length < PILOT_SLOTS * (UIBUILD_FACTION_ID + 1) && uibuild_faction_ids(ids))) &&
             uibuild_arm(factions == 1);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uibuild_arm_why, strlen(uibuild_arm_why));
    return 2;
}

/* ---- Batches: add, flush, parts, steps ---- */

/* gate.ui_build_add(id, hex[, scoped[, sale]]): a Lua record in this client's batch.
 * sale: the local yard and quoted hull IDs as 64-bit words. They are never appended to the record.
 * scoped 1: made inside a station construction scope, with its budget, plot and builder fee.
 * 1, or 0 and why. */
static int lua_ui_build_add(lua_State *L) {
    double id = p_lua_tonumber(L, 1), scoped = p_lua_tonumber(L, 3);
    size_t length = 0, size = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    const char *sale = id == 2 ? p_lua_tolstring(L, 4, &size) : NULL;
    static unsigned char data[UIBUILD_BATCH_MAX];
    unsigned n = 0;
    const char *why = "arguments";
    int ok = accept_ui() && uibuild_armed && isfinite(id) && floor(id) == id && id >= 1 &&
             id <= UIBUILD_LUA_MAX && text && pstk_unhex(text, length, data, sizeof(data), &n) &&
             (sale ? scoped == 1 && uibuild_add_sale(data, n, sale, size, &why)
                   : uibuild_add_lua((unsigned)id, data, n, scoped == 1, &why));
    if (!ok && uibuild_armed) {
        uibuild_note(id == 1   ? "TransferPlayerMoneyTo"
                     : id == 2 ? "TransferMoneyToPlayer"
                     : id == 3 ? "SetComponentName"
                               : "SignalObject",
                     why);
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_build_flush(): the open batch goes out now. 1 sent, 0 nothing or dropped. */
static int lua_ui_build_flush(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && uibuild_armed ? uibuild_flush("lua") : 0);
    return 1;
}
/* gate.ui_build_part(slot, hex, tick): one part at its apply, every client.
 * 1 the batch is whole, 0 more to come, nil and why when dropped as torn. A malformed batch stops. */
static int lua_ui_build_part(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 3);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    uibuild_stream.part_tick = isfinite(tick) && tick >= 0 ? (uint64_t)tick : 0;
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = NULL;
    int r = -2;
    if (accept_ui() && uibuild_armed && isfinite(slot) && floor(slot) == slot && slot >= 1 &&
        slot <= PILOT_SLOTS && text && pstk_unhex(text, length, data, sizeof(data), &n)) {
        r = uibuild_part((unsigned)slot, data, n, &why);
    }
    if (r == 1) {
        p_lua_pushnumber(L, r);
        p_lua_pushnumber(L, uibuild_rx_slot[(unsigned)slot - 1].seq);
        return 2;
    }   /* whole: and its sequence */
    if (r >= 0) {
        p_lua_pushnumber(L, r);
        return 1;
    }
    if (r == -2 && uibuild_armed) {
        uirep_async_fail(why ? why : "ui_build");
    }
    p_lua_pushnil(L);
    why = why ? why : "ui_build";
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_build_step(slot, tick): the next record of the slot's whole batch. The answers:
 *   'ran', what             a claimed call ran or was skipped
 *   'lua', id, hex, scope   the Lua core runs it, inside gate.ui_trade_scope(slot) when scope is 1,
 *                           then calls gate.ui_build_lua_done. For id 2 a fifth result flags a checked sale.
 *   'done', what            the batch is through
 *   nil, why                stopped */
static int lua_ui_build_step(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 2);
    char what[128] = "";
    unsigned lua = 0, length = 0;
    const unsigned char *payload = NULL;
    const char *why = "ui_build_step";
    static char hex[2 * UIBUILD_BATCH_MAX + 1];
    int r = -1, scope = 0;
    if (accept_ui() && uibuild_armed && InterlockedCompareExchange(&uirep_replaying, 0, 0) &&
        isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS && isfinite(tick) &&
        tick >= 1) {
        r = uibuild_step((unsigned)slot, (uint64_t)tick, what, sizeof(what), &lua, &payload, &length, &why,
                         &scope);
    }
    if (r == 1) {
        p_lua_pushlstring(L, "ran", 3);
        p_lua_pushlstring(L, what, strlen(what));
        return 2;
    }
    if (r == 2) {
        pilot_hex(payload, length, hex);
        p_lua_pushlstring(L, "lua", 3);
        p_lua_pushnumber(L, lua);
        p_lua_pushlstring(L, hex, 2 * length);
        p_lua_pushnumber(L, scope);
        if (lua == 2) {
            p_lua_pushnumber(L, uibuild_sales()->end[(unsigned)slot - 1] != 0);
            return 5;
        }
        return 4;
    }
    if (r == 0) {
        p_lua_pushlstring(L, "done", 4);
        p_lua_pushlstring(L, what, strlen(what));
        return 2;
    }
    if (uibuild_armed) {
        uirep_async_fail(why);
    }
    p_lua_pushnil(L);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_build_lua_done(slot, ok): what the stock Lua function made of the Lua record.
 * It joins the batch's hash. */
static int lua_ui_build_lua_done(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), ok = p_lua_tonumber(L, 2);
    int r = accept_ui() && uibuild_armed && isfinite(slot) && floor(slot) == slot && slot >= 1 &&
            slot <= PILOT_SLOTS && uibuild_lua_done((unsigned)slot, ok == 1);
    if (!r && uibuild_armed) {
        uirep_async_fail("ui_build_lua");
    }
    p_lua_pushnumber(L, r);
    return 1;
}

/* ---- Station plans ---- */

/* gate.ui_build_plan(station, spec): a scripted station plan commit of this client's slot, in a local phase.
 * station is a decimal runtime ID; spec is "macro,connection,pred,predconnection,x,y,z;...".
 * 1, or 0 and why. */
static int lua_ui_build_plan(lua_State *L) {
    size_t length = 0, slen = 0;
    const char *station = p_lua_tolstring(L, 1, &length), *spec = p_lua_tolstring(L, 2, &slen);
    const char *why = "arguments";
    uint64_t runtime = 0;
    int ok = 0;
    if (accept_ui() && station && spec && length && length < 21 && slen && slen < UICONS_SPEC_MAX) {
        ok = 1;
        for (size_t i = 0; i < length; i++) {
            if (station[i] < '0' || station[i] > '9') {
                ok = 0;
            } else {
                runtime = runtime * 10 + (uint64_t)(station[i] - '0');
            }
        }
        ok = ok && runtime && uicons_script_plan(runtime, spec, &why);
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_build_planned(station): the station's planned sequence as the plan family sees it, a read.
 * Its fingerprint in 16 hex digits and its entry count; nil and why when it cannot be read.
 * The fingerprint is ui_construct.h's uicons_fingerprint, UICONS_BASE_NONE when the station has none.
 * The station menu waits on it after a plan commit, before it reloads the plan (plan_settle). */
static int lua_ui_build_planned(lua_State *L) {
    size_t length = 0;
    const char *station = p_lua_tolstring(L, 1, &length);
    const char *why = "arguments";
    uint64_t runtime = 0;
    int ok = accept_ui() && station && length && length < 21;
    for (size_t i = 0; ok && i < length; i++) {
        if (station[i] < '0' || station[i] > '9') {
            ok = 0;
        } else {
            runtime = runtime * 10 + (uint64_t)(station[i] - '0');
        }
    }
    if (ok && (!uibuild_armed || !uicons_ready)) {
        ok = 0;
        why = "plan_off";
    }
    unsigned char *object = ok && runtime ? uirep_component(runtime) : NULL;
    if (ok && (!object || !uicons_is(object, UICONS_IS_CLASS_SLOT, UICONS_CLASS_CONTAINER))) {
        ok = 0;
        why = object ? "container" : "unmapped";
    }
    if (!ok) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    void *planned = uicons_planned(object);
    size_t count = 0;
    if (planned) {
        uicons_entries(planned, &count);
    }
    char hex[17];
    snprintf(hex, sizeof(hex), "%016llx", (unsigned long long)uicons_fingerprint(planned));
    p_lua_pushlstring(L, hex, 16);
    p_lua_pushnumber(L, (double)count);
    return 2;
}

/* gate.ui_build_plot(station, least...): what the menus show of a station's build plot whose modules need six halves of
 * at least so many metres: 0 as it stands, 1 this player's own size, still on its way, 2 cut to what the sliders can
 * show; then its six halves in metres (+x, +y, +z, -x, -y, -z). nil: not known. */
static int lua_ui_build_plot(lua_State *L) {
    size_t length = 0;
    const char *station = p_lua_tolstring(L, 1, &length);
    uint64_t runtime = 0;
    int ok = accept_ui() && uibuild_armed && station && length && length < 21;
    for (size_t i = 0; ok && i < length; i++) {
        ok = station[i] >= '0' && station[i] <= '9';
        runtime = runtime * 10 + (uint64_t)(station[i] - '0');
    }
    float stands[UIBUILD_HALVES], least[UIBUILD_HALVES], shown[UIBUILD_HALVES];
    for (int i = 0; ok && i < (int)UIBUILD_HALVES; i++) {
        const double need = p_lua_tonumber(L, 2 + i);
        ok = isfinite(need);
        least[i] = (float)need;
    }
    if (!ok || !uirep_component(runtime) || !uibuild_plot_stands(runtime, stands)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, x4plot_show(runtime, stands, least, stats.issued, shown));
    for (unsigned i = 0; i < UIBUILD_HALVES; i++) {
        p_lua_pushnumber(L, shown[i]);
    }
    return 1 + (int)UIBUILD_HALVES;
}

/* ---- Rows ---- */

/* gate.ui_build_frame(tick) and gate.ui_build_status(): readable rows, nil when off. */
static int lua_ui_build_frame(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    char out[96];
    int n = accept_ui() && uibuild_armed && isfinite(tick) && tick >= 0
                    ? uibuild_frame_text((uint64_t)tick, out, sizeof(out))
                    : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_ui_build_status(lua_State *L) {
    char out[512];
    int n = accept_ui() && uibuild_armed ? uibuild_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_build_refusals(): "tick:what:why,..." since the last call, nil when none. */
static int lua_ui_build_refusals(lua_State *L) {
    char out[2048];
    int n = accept_ui() && uibuild_armed ? uibuild_refusals_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_ui_build_sweep(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && uibuild_armed && isfinite(tick) && tick >= 0
                                ? uibuild_sweep((uint64_t)tick)
                                : 0);
    return 1;
}
/* Report the part count, sequence and data bytes (the check and the batch) of a new batch once. */
static int lua_ui_build_sent(lua_State *L) {
    if (!accept_ui() || !uibuild_armed || !uibuild_stream.sent_new) {
        p_lua_pushnil(L);
        return 1;
    }
    uibuild_stream.sent_new = 0;
    p_lua_pushnumber(L, uibuild_stream.sent_parts);
    p_lua_pushnumber(L, uibuild_stream.sent_seq);
    p_lua_pushnumber(L, uibuild_stream.sent_bytes);
    return 3;
}
/* Report progress for the selected slot while parts are arriving. */
static int lua_ui_build_transfer(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    unsigned next = 0, count = 0;
    if (!accept_ui() || !uibuild_armed || !isfinite(slot) || floor(slot) != slot || slot < 1 ||
        slot > PILOT_SLOTS || !uibuild_transfer((unsigned)slot, &next, &count)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, next);
    p_lua_pushnumber(L, count);
    return 2;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/menus/ui_build/rust_check.h"
#endif
#else
#include "presentation/ui/menus/ui_build/rust_lua.h"
#endif
