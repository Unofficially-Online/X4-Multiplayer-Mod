/* Foot transport, Lua surface: gate.pilot_foot_place(slot, space), a reading of a walking player's place in a
 * station, or in the room it stands in (players/on_foot/pilot_foot_transport.h).
 * Turn on: part of native_gate_pilot_foot_bodies (on by default).
 * History: docs/native/history/pilot_foot_transport.md */

#ifndef X4MP_RUST_PILOT_FOOT_TRANSPORT /* the C Lua methods; Rust: rust_lua.h */
/* ---- A walking player's place ---- */

/* gate.pilot_foot_place(slot, space): x, y, z of that slot's walking player in the component `space` (a
 * station), then the x and z of its forward axis there, or nil. Read only, for the test ops: a walking
 * player's figure lags the player, and for a slot 2..N the UI's own player is not that slot's player
 * object. space 0, a slot 2..N: the room it stands in, whose ID is a sixth answer (the row behind a save). */
static int lua_pilot_foot_place(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), space = p_lua_tonumber(L, 2);
    int ok = 0;
    uint64_t room = 0;
    __attribute__((aligned(16))) float m[16];
    if (accept_ui() && pftr_relative && isfinite(slot) && floor(slot) == slot && slot >= 1 &&
        slot <= PILOT_SLOTS && isfinite(space) && space >= (slot >= 2 ? 0 : 1) &&
        space < 9007199254740992.0 && floor(space) == space) {
        const unsigned k = (unsigned)slot;
        double now = 0;
        unsigned char *player = k == 1 ? (pfoot_armed && pfoot_state == PFOOT_WALKING ? pslot_p1 : NULL)
                                       : (pfslot_walking_fpc(k) ? pslots[k].player : NULL);
        room = space < 1 && player ? pfbody_up_id(pslot_at(&pslots[k]), X4_CLASS_ID_ROOM) : 0;
        unsigned char *where = uirep_component(space < 1 ? room : (uint64_t)space);
        if (player && where && pnat_fn.time && pnat_fn.time(&now)) {
            memset(m, 0, sizeof(m));
            m[4] = m[9] = m[14] = 1.0f;
            __try {
                pftr_relative(player, m, now, where, 0);
                ok = 1;
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                ok = 0;
            }
        }
    }
    if (!ok || !isfinite(m[0]) || !isfinite(m[1]) || !isfinite(m[2])) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, m[0]);
    p_lua_pushnumber(L, m[1]);
    p_lua_pushnumber(L, m[2]);
    if (!isfinite(m[12]) || !isfinite(m[14])) {
        return 3;
    }
    p_lua_pushnumber(L, m[12]);
    p_lua_pushnumber(L, m[14]);
    if (room) {
        p_lua_pushnumber(L, (double)room);
        return 6;
    }
    return 5;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/on_foot/pilot_foot_transport/rust_check.h"
#endif
#else
#include "players/on_foot/pilot_foot_transport/rust_lua.h"
#endif
