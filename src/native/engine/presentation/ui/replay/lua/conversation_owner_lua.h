/* Conversation owner, Lua surface: arming, the tick's frame, a slot's take and may, the status, hot join.
 * The probe arms presentation/ui/replay/conversation_owner.h; the replay core takes it for a slot.
 * Turn on: native_gate_conversation_slots, native_gate_conversation_ends (on in every session).
 * History: docs/native/history/conversation_owner.md */

#ifndef X4MP_RUST_CONVERSATION_OWNER /* the C Lua methods; Rust: rust_lua.h */
/* Entry points (UI thread).
 *   lua_conversation_owner(1)          the probe, before the first tick; 1 armed
 *   lua_conversation_ends(1)           the probe, after it: a finished event in the ticks after its owner's
 *                                      release is that owner's
 *   lua_conversation_owner_frame()     the probe, once per tick in its frame: the owner, 0 nobody; -1 when a
 *                                      dispatch slot is not ours any more; and the player whose talk waits
 *                                      behind another player's, 0 none
 *   lua_conversation_owner_take(k, a)  tools/dev/native_gate_ui_replay_core.lua, at the apply of slot k's
 *                                      replayed start (a = 1: an answer's grace); 1 taken, 0 busy;
 *                                      a = 2: its click named a person this PC does not have, nothing is
 *                                      taken; 1 when every PC was told so
 *   lua_conversation_owner_may(k)      the replay core, at the apply
 *   lua_conversation_owner_status()    the probe, the replay core and the bots: CONVERSATION_OWNER
 *   lua_conversation_owner_state(), lua_conversation_owner_restore(text)
 *                                      the probe: hot join's state and its restore */

/* ---- Lua bindings ---- */

static int lua_conversation_owner(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && cvo_arm());
    return 1;
}
static int lua_conversation_ends(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && cvo_ends_arm());
    return 1;
}
static int lua_conversation_owner_frame(lua_State *L) {
    const int ok = accept_ui() && cvo_check();
    if (ok) {
        cvo_look_guard();
    }
    p_lua_pushnumber(L, ok ? (double)cvo_frame(stats.issued) : -1.0);
    p_lua_pushnumber(L, ok ? (double)cvo_waits_other() : 0.0);
    return 2;
}
static int lua_conversation_owner_take(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1), kind = p_lua_tonumber(L, 2);
    const int ok = accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS && floor(slot) == slot;
    if (kind == 2.0) { /* the person is not here */
        p_lua_pushnumber(L, ok && cvo_click((unsigned)slot, stats.issued));
        return 1;
    }
    const unsigned grace = kind == 1.0 ? CVO_ANSWER_GRACE : CVO_GRACE; /* 1: an answer's */
    p_lua_pushnumber(L, ok && cvo_take_for((unsigned)slot, stats.issued, grace));
    return 1;
}
static int lua_conversation_owner_may(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && cvo_may((unsigned)slot));
    return 1;
}
static int lua_conversation_skipline(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && cvo_armed && cvc_skipline_apply());
    return 1;
}
static int lua_conversation_owner_status(lua_State *L) {
    char out[1024];
    int n = cvo_status(out, sizeof(out));
    if (n > 0) { /* keys this PC's conversation kept (sector loading on), player 1's that another's did not stop, and
                  * this PC's view keys that another's did not stop, and passes on foot beside a talk without a hold */
        const int more = snprintf(out + n, sizeof(out) - (size_t)n,
                                  " keys_kept=%lld talks_passed=%lld views_passed=%lld unheld=%lld",
                                  (long long)cvo_keys_kept, (long long)cvo_talks_passed, (long long)cvo_views_passed,
                                  (long long)cvo_talks_unheld);
        n = more > 0 && (size_t)(n + more) < sizeof(out) ? n + more : n;
    }
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
static int lua_conversation_owner_state(lua_State *L) {
    char out[64];
    int n = cvo_join_state(out, sizeof(out));
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_conversation_owner_restore(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, accept_ui() && text && cvo_join_restore(text, length));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/conversation_owner/rust_check.h"
#endif
#else
#include "presentation/ui/replay/conversation_owner/rust_lua.h"
#endif
