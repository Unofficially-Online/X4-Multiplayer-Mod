/* Foot slots, Lua surface (players/on_foot/pilot_foot_slots.h): gate.pilot_foot_slots() and its parts
 * gate.pilot_chair(), gate.pilot_foot_seed(), gate.pilot_foot_settle() and gate.pilot_foot_owner(), armed by the probe before the
 * first tick; and two test readings of a walking player, gate.pilot_foot_floor(slot) and
 * gate.pilot_foot_walking(slot). Turn on: native_gate_pilot_foot_slots, _pilot_chair, _pfslot_seed and
 * _pfslot_settle (on by default). History: docs/native/history/pilot_foot_slots.md */

#ifndef X4MP_RUST_PILOT_FOOT_SLOTS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming, the chair and test readings ---- */

/* gate.pilot_foot_slots(): slots 2..N get up and walk on every client (players/on_foot/pilot_foot_slots.h).
 * After gate.pilot_foot (and gate.pilot_foot_bodies when used) and the stock slots, before the first tick. 1,
 * or 0 and the reason. */
static int lua_pilot_foot_slots(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pfslot_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_chair(): the pilot chair of slots 2..N plays at their sit-downs and get-ups as X4's own player's
 * does (players/on_foot/pilot_foot_slots.h). After gate.pilot_foot_slots, before the first tick. 1, or 0 and
 * the reason. */
static int lua_pilot_chair(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pchair_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_foot_seed(): a slot's FPC base pose at a placing stand-up is its seat's UI anchor, what X4's
 * camera holds for its own seated player (pfslot_seed). After gate.pilot_foot_slots, before the first tick.
 * 1, or 0 and the reason. */
static int lua_pilot_foot_seed(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pfslot_seed_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_foot_settle(): the STOPGAP of a second stand-up (pfslot_settle): a seated slot's FPC own pose is
 * identity at a placing stand-up. After gate.pilot_foot_slots, before the first tick. 1, or 0 and the
 * reason. */
static int lua_pilot_foot_settle(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pfslot_settle_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_foot_owner(): the player of a ship that changes hands stands up, as player 1 (pilot_foot_slots/owner.h, C
 * only). After gate.pilot_foot_slots, before the first tick. 1, or 0 and the reason. */
static int lua_pilot_foot_owner(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pfslot_owner_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_foot_floor(slot): the connection name of the part that slot's walking player stands on, or nil.
 * Read only, for the test ops: X4's transporter menu is opened for a transporter's component and this
 * name. */
static int lua_pilot_foot_floor(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    char name[64];
    size_t length = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS) {
        const unsigned k = (unsigned)slot;
        unsigned char *fpc = NULL, *part = NULL, *connection = NULL, *text = NULL;
        uint64_t size = 0, capacity = 0;
        if (k >= 2) {
            fpc = pfslot_walking_fpc(k);
        } else if (pslot_p1 && pfoot_armed && pfoot_state == PFOOT_WALKING) {
            __try {
                fpc = pfslot_fpc_of(pslot_p1);
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                fpc = NULL;
            }
        }
        if (fpc && read_local(fpc + 0x398, &part, 8) && part && read_local(part + 0x170, &connection, 8) &&
            connection && read_local(connection + 0x20, &size, 8) &&
            read_local(connection + 0x28, &capacity, 8) && size && size < sizeof(name)) {
            text = connection + 0x10;
            if (capacity > 0xf && !read_local(connection + 0x10, &text, 8)) {
                text = NULL;
            }
            if (text && read_local(text, name, (size_t)size)) {
                length = (size_t)size;
            }
        }
    }
    if (length) {
        p_lua_pushlstring(L, name, length);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_foot_walking(slot): 1 while that slot's player is on foot (slot 1: X4's own player off its seat
 * with no PlayerController and not docked in it; slots 2..N: the slot walks), else 0. Simulation state: the
 * same answer on every client at the same tick (the probe starts and ends the players' stand-in figures by
 * it). */
static int lua_pilot_foot_walking(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int walking = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS) {
        const unsigned k = (unsigned)slot;
        if (k == 1) {
            walking = pfoot_stands();
        } else {
            walking = pfslot_armed && pslots[k].seated && pfslots[k].walking;
        }
    }
    p_lua_pushnumber(L, walking);
    return 1;
}
#else
#include "players/on_foot/pilot_foot_slots/rust_lua.h"
#endif
#include "players/on_foot/lua/pilot_foot_recovery_lua.h"
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS

#ifdef X4MP_RUST_SHELL_CHECK
#include "players/on_foot/pilot_foot_slots/rust_check.h"
#endif
#endif
