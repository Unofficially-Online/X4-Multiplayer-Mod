/* Pilot slots, Lua surface (players/slots/pilot_slots.h): a diagnostic of the slots' players in X4's
 * component registry, and the calls for seats and posts: the first stores and live poses of late seats, the
 * posts that saves and continued sessions name, a slot aboard another ship, and the stock callers' table.
 * Turn on: native_gate_pilot_stock_slots = 'all' (session default); the registry call is a diagnostic,
 * native_gate_pilot_slots_registry (off by default). History: docs/native/history/pilot_slots.md */

#ifndef X4MP_RUST_PILOT_SLOTS /* the C Lua methods; Rust: rust_lua.h */
/* Entry points of the first section (tools/dev/native_gate_probe.lua, UI thread); each call of the second
 * section names its caller in its own comment.
 *   gate.pilot_slots_registry()   every 600 ticks (PILOT_SLOTS_REGISTRY): "k:id:found" per constructed slot
 *                                 player (found 1 = P_k, 2 = another object, 0 = none); "-" none; nil off the
 *                                 UI thread or without the registry
 * MD finds "the player" by its runtime ID in that registry, so P_k can be the player of slot k's scripts only
 * if the registry answers P_k's ID with P_k. Never in the tests: the stubbed factory's players are in no
 * registry. */

/* ---- The registry's answer ---- */

static int lua_pilot_slots_registry(lua_State *L) {
    char out[PILOT_SLOTS * 40 + 8];
    size_t at = 0;
    out[0] = 0;
    void *map = NULL;
    if (!accept_ui() || !read_local(X4P(0x6cf1500u), &map, 8) || !map) {
        p_lua_pushnil(L);
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS && at < sizeof(out) - 40; k++) {
        unsigned char *made = pslots[k].player;
        uint64_t id = 0;
        if (!made || !read_local(made + 8, &id, 8)) {
            continue;
        }
        void *got = id ? ((pilot_find_fn)(void *)(X4P(0xced70u)))(map, id, 4) : NULL;
        at += (size_t)snprintf(out + at, sizeof(out) - at, "%s%u:%llx:%d", at ? "," : "", k,
                               (unsigned long long)id,
                               got == (void *)made ? 1
                               : got               ? 2
                                                   : 0);
    }
    if (at) {
        p_lua_pushlstring(L, out, at);
    } else {
        p_lua_pushlstring(L, "-", 1);
    }
    return 1;
}

/* ---- Seats, posts and the stock callers ---- */

/* gate.pilot_first_stores(on) (native_gate_pilot_first_stores): an absent slot's first store at the take,
 * every first store in the join package, a joiner keeping the session's. Every client, before the take. */
static int lua_pilot_first_stores(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    const int ok =
            on == 0.0 || on == 1.0; /* the probe's config block, before the UI frames (as join_attn_set) */
    if (ok) {
        pslot_first_stores = (int)on;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_slots_post(on) (native_gate_pilot_slots_post): inside slot k's scope ship k's pilot post holds
 * P_k, so the ship answers its player as its pilot. Every client, in the probe's config block. */
static int lua_pilot_slots_post(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    const int ok = (on == 0.0 || on == 1.0 || on == 2.0) &&
                   (!stats.issued ||
                    pslot_post_on == (int)on); /* asked again by a reloaded UI: the same answer; 2: held */
    if (ok) {
        pslot_post_on = (int)on;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* Restore the seat vector on take. A UI reload may repeat the same setting. */
static int lua_pilot_seat_vector(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    const int ok = (on == 0.0 || on == 1.0) && (!stats.issued || pslot_vector_on == (int)on);
    if (ok) {
        pslot_vector_on = (int)on;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* Settle the ship and take its live pose on the starting seat. The session enables this by default.
 * A UI reload can only repeat the setting after the first tick. */
static int lua_pilot_seat_settle(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    const int ok = (on == 0.0 || on == 1.0) && (!stats.issued || pslot_seat_settle == (int)on);
    if (ok) {
        pslot_seat_settle = (int)on;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_seat_live_pose(on) (native_gate_pilot_seat_live_pose): a late seat clears the slot ship's view
 * parents around its take, so every client reads the live pose (pslot_seat_live). Armed by every client
 * before the HANDOVER it applies to. */
static int lua_pilot_seat_live_pose(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    const int ok = accept_ui() && (on == 0.0 || on == 1.0);
    if (ok) {
        pslot_seat_live_pose = (int)on;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_slot_post(slot): the name of the secondary control post a slot 2..N sits at ('gunnercontrol',
 * ...), else nil (the save's SAVE_SLOT row post=). Simulation state. */
static int lua_pilot_slot_post(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    char name[PSLOT_POST_NAME_MAX + 1];
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <= PILOT_SLOTS) {
        const unsigned k = (unsigned)slot;
        if (pslots[k].seated && pslots[k].at_post && !pslots[k].aboard &&
            pslot_post_name(
                    pslots[k].at_post, name,
                    sizeof(name))) { /* aboard another ship: not yet (its own ship's seat at a continue) */
            p_lua_pushlstring(L, name, strlen(name));
            return 1;
        }
    }
    p_lua_pushnil(L);
    return 1;
}
/* gate.pilot_slot_start_post(slot, name): a continued session's slot 2..N saved at that post takes its first
 * seat there (pslot_start_post); before its first seat; 1 kept. */
static int lua_pilot_slot_start_post(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    const char *name = p_lua_tolstring(L, 2, NULL);
    int ok = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <= PILOT_SLOTS && name &&
        *name && strlen(name) <= PSLOT_POST_NAME_MAX && !pslots[(unsigned)slot].seated) {
        ok = *name >= 'a' && *name <= 'z';
        for (const char *c = name; *c; c++) {
            if (!((*c >= 'a' && *c <= 'z') || (*c >= '0' && *c <= '9') || *c == '_')) {
                ok = 0;
            }
        }
        if (ok) {
            memcpy(pslot_start_post[(unsigned)slot], name, strlen(name) + 1);
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_slot_throttle(slot): how far slot 2..N's throttle is open, nil when it flies no ship (a save's
 * SAVE_SLOT_AFTER row throttle=). Simulation state. */
static int lua_pilot_slot_throttle(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    float open = 0.0f;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <= PILOT_SLOTS &&
        pslot_throttle((unsigned)slot, &open) && isfinite(open)) {
        p_lua_pushnumber(L, open);
        return 1;
    }
    p_lua_pushnil(L);
    return 1;
}
/* gate.pilot_slot_start_throttle(slot, open, travel): a continued session's slot 2..N had its throttle open so
 * far (pslot_start_throttle), and with travel 1 it flew in travel mode (pilot_start); before its first seat;
 * 1 kept. */
static int lua_pilot_slot_start_throttle(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), open = p_lua_tonumber(L, 2);
    const int ok = accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <= PILOT_SLOTS &&
                   isfinite(open) && open >= -1.0 && open <= 1.0 && !pslots[(unsigned)slot].seated;
    if (ok) {
        pslot_start_throttle[(unsigned)slot] = (float)open;
        pslot_start_throttled[(unsigned)slot] = 1;
        if (p_lua_tonumber(L, 3) == 1.0 && pdeath_armed && !pstart[(unsigned)slot].kind) {
            pstart[(unsigned)slot].kind = PSTART_TRAVEL;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_slot_aboard(slot): for a slot 2..N at a secondary post aboard another ship, the post's name and
 * the runtime ID of the room it is in, else nil (the save's SAVE_SLOT row aboard=). Simulation state. */
static int lua_pilot_slot_aboard(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    char name[PSLOT_POST_NAME_MAX + 1];
    uint64_t room = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <= PILOT_SLOTS) {
        const pslot_slot *s = &pslots[(unsigned)slot];
        if (s->seated && s->at_post && s->aboard && s->walk_room && read_local(s->walk_room + 8, &room, 8) &&
            room && room < (1ULL << 53) && pslot_post_name(s->at_post, name, sizeof(name))) {
            p_lua_pushlstring(L, name, strlen(name));
            p_lua_pushnumber(L, (double)room);
            return 2;
        }
    }
    p_lua_pushnil(L);
    return 1;
}
/* gate.pilot_stock_callers(): slot:caller rva:count of a slot controller's stock entries called outside its
 * scope while simulating (nil without slots 2..N). */
static int lua_pilot_stock_callers(lua_State *L) {
    static char out[7168];
    int n = accept_ui() && pslot_armed ? pslot_callers_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_slots/rust_check.h"
#endif
#else
#include "players/slots/pilot_slots/rust_lua.h"
#endif
