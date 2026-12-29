/* Pilot death, Lua surface (players/slots/pilot_death.h): the arming of the shared listeners, chains and
 * kinds, the autopilot's hand-over, the ship computer, the death and the suit; MD's answers for a slot's new
 * ship and suit, the chat's death causes, test calls and the PILOT_DEATH_STATUS row.
 * Turn on: native_gate_pilot_death, _pilot_death_suit, _pilot_respawn, _shared_listeners, _shared_chains,
 * _shared_kinds, _computer_forward, _autopilot_handover (all on by default).
 * History: docs/native/history/pilot_death.md */

#ifndef X4MP_RUST_PILOT_DEATH /* the C Lua methods; Rust: rust_lua.h */
/* Entry points of the first section (tools/dev/native_gate_probe.lua, UI thread; each answers 1 armed); each
 * call of the second section names its caller in its own comment.
 *   gate.shared_listeners(1)     scripts nobody owns hear every player
 *   gate.shared_chains(1)        right after gate.shared_listeners(1): what slot k's forwarded event starts
 *                                is slot k's
 *   gate.shared_kinds(1)         right after gate.shared_listeners(1): the four kinds X4 posts at once on a
 *                                slot's player, and event.object; a refusal also answers why
 *   gate.autopilot_handover(1)   with pilot travel: an autopilot's stop hands the ship back to manual
 *                                flight */

/* ---- Arming ---- */

static int lua_shared_listeners(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && pvehk_forward_arm());
    return 1;
}
static int lua_autopilot_handover(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && pvehk_handover_arm());
    return 1;
}
static int lua_shared_chains(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && pvehk_chains_arm());
    return 1;
}
static int lua_shared_kinds(lua_State *L) {
    const int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && pvehk_kinds_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pvehk_kinds_why, strlen(pvehk_kinds_why));
    return 2; /* why it refused */
}

/* ---- The death, the suit and their answers ---- */

/* gate.computer_forward(1) (native_gate_computer_forward): a slot's ship computer's autopilot signals also
 * reach the cues nobody owns on player 1's computer, in that slot's scope. After gate.shared_listeners(1). */
static int lua_computer_forward(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && pvehk_computer_arm());
    return 1;
}
/* gate.pilot_death(delay, suit): a slot ship's death does not end the session; delay > 0: the slot comes back
 * after that many ticks, 0: it stays dead; suit 1: a dead slot 2..N waits in a spacesuit (3: without
 * the eject's later steps, the suit hatch). After
 * gate.pilot_stock, before the first tick. 1, or 0 and the reason. */
static int lua_pilot_death(lua_State *L) {
    double delay = p_lua_tonumber(L, 1), suit = p_lua_tonumber(L, 2);
    pstk_arm_refuse("arguments");
    /* suit + 4: the stay (PDEATH_SUIT_STAY) */
    if (!isfinite(delay) || delay < 0 || floor(delay) != delay ||
        (suit != 0 && suit != 1 && suit != 3 && suit != 5 && suit != 7)) {
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
        return 2;
    }
    pstk_arm_refuse("thread");
    int ok = accept_ui() &&
             pdeath_arm((unsigned)(delay > PILOT_TICK_MAX ? PILOT_TICK_MAX + 1u : delay), (int)suit);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_death_frame(): what changed since the last call ("die:1,create:1,live:1"), nil if nothing. */
static int lua_pilot_death_frame(lua_State *L) {
    const char *text = accept_ui() ? pdeath_take_events() : NULL;
    if (text) {
        p_lua_pushlstring(L, text, strlen(text));
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_death_cause(slot): how slot k's ship died, as X4's KillEvent for it said (pdeath_cause_note; the
 * chat's death lines, presentation only): tick, kill method, killer runtime ID (0: none or gone), the ship's
 * runtime ID, kills noted for the slot, and the ship it had at its last death or loss; nil before any.
 * gate.pilot_death_cause(0): kills noted, deliveries off the UI thread (not kept). Runtime IDs past 2^53 read
 * as 0. */
static double lua_pilot_death_id(uint64_t id) {
    return id < (1ULL << 53) ? (double)id : 0.0;
}
static int lua_pilot_death_cause(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    pdeath_cause_t c;
    uint64_t dead = 0;
    if (!accept_ui() || !isfinite(slot) || floor(slot) != slot || slot < 0 || slot > PILOT_SLOTS) {
        p_lua_pushnil(L);
        return 1;
    }
    if (slot == 0) {
        if (!pdeath_armed) {
            p_lua_pushnil(L);
            return 1;
        }
        p_lua_pushnumber(L, (double)pdeath_causes_noted);
        p_lua_pushnumber(L, (double)pdeath_causes_elsewhere);
        return 2;
    }
    if (!pdeath_cause_of((unsigned)slot, &c, &dead)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)c.tick);
    p_lua_pushnumber(L, (double)c.method);
    p_lua_pushnumber(L, lua_pilot_death_id(c.killer));
    p_lua_pushnumber(L, lua_pilot_death_id(c.ship));
    p_lua_pushnumber(L, (double)c.count);
    p_lua_pushnumber(L, lua_pilot_death_id(dead));
    return 6;
}
/* A slot number and a runtime ID as a decimal string, from an MD answer. */
static int lua_pilot_death_answer(lua_State *L, unsigned *slot_out, uint64_t *runtime_out) {
    double slot = p_lua_tonumber(L, 1);
    size_t size = 0;
    const char *text = p_lua_tolstring(L, 2, &size);
    uint64_t runtime = 0;
    if (!accept_ui() || !text || !size || size > 20 || !isfinite(slot) || slot < 1 || slot > PILOT_SLOTS ||
        floor(slot) != slot) {
        return 0;
    }
    for (size_t i = 0; i < size; i++) {
        unsigned digit = (unsigned)(text[i] - '0');
        if (digit > 9 || runtime > (UINT64_MAX - digit) / 10) {
            return 0;
        }
        runtime = runtime * 10 + digit;
    }
    *slot_out = (unsigned)slot;
    *runtime_out = runtime;
    return 1;
}
/* gate.pilot_death_ship(slot, runtime): the ship MD built for a slot waiting for one. */
static int lua_pilot_death_ship(lua_State *L) {
    unsigned slot = 0;
    uint64_t runtime = 0;
    p_lua_pushnumber(L, lua_pilot_death_answer(L, &slot, &runtime) && pdeath_ship(slot, runtime));
    return 1;
}
/* gate.pilot_slot_made(slot, runtime) takes a new player's hull before the pilot window. */
static int lua_pilot_slot_made(lua_State *L) {
    unsigned slot = 0;
    uint64_t runtime = 0;
    p_lua_pushnumber(L, lua_pilot_death_answer(L, &slot, &runtime) && pilot_slot_made(slot, runtime));
    return 1;
}
/* gate.pilot_death_suit(slot, runtime): the spacesuit MD built for a dead slot 2..N. */
static int lua_pilot_death_suit(lua_State *L) {
    unsigned slot = 0;
    uint64_t runtime = 0;
    p_lua_pushnumber(L, lua_pilot_death_answer(L, &slot, &runtime) && pdeath_suit_ship(slot, runtime));
    return 1;
}
/* gate.pilot_death_home(slot): the runtime ID of the ship a slot in its own spacesuit left, or nil. */
static int lua_pilot_death_home(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    uint64_t home = 0;
    if (accept_ui() && pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
        slot <= PILOT_SLOTS) {
        home = pvehk_home((unsigned)slot);
    }
    if (home && home < (1ULL << 53)) {
        p_lua_pushnumber(L, (double)home);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_death_leaves(slot): the runtime ID of the ship a walking slot 2..N goes into its suit from (pvehk_leaves:
 * the one it stands in; the one shot down around it), or nil. */
static int lua_pilot_death_leaves(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    uint64_t id = 0;
    if (accept_ui() && pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
        slot <= PILOT_SLOTS && pvehk_thrown((unsigned)slot)) {
        id = pdeath_slots[(unsigned)slot - 1].home;
    } else if (accept_ui() && pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
               slot <= PILOT_SLOTS && pslots[(unsigned)slot].seated && pslots[(unsigned)slot].walking) {
        unsigned char *const ship = pvehk_leaves((unsigned)slot);
        if (ship) {
            (void)read_local(ship + 8, &id, 8);
        }
    }
    if (id && id < (1ULL << 53)) {
        p_lua_pushnumber(L, (double)id);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_death_range(slot, meters): the probe's distance from that suit to that ship (negative: none). */
static int lua_pilot_death_range(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), meters = p_lua_tonumber(L, 2);
    p_lua_pushnumber(L, accept_ui() && pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
                                slot <= PILOT_SLOTS && pvehk_range((unsigned)slot, meters));
    return 1;
}
/* gate.pilot_death_out(slot): test only (the plan op slot_airlock, in every client's plan at the same tick):
 * a walking slot 2..N leaves its ship as its airlock action's apply makes it (pvehk_ask). */
static int lua_pilot_death_out(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
                                slot <= PILOT_SLOTS && pvehk_ask((unsigned)slot, stats.issued));
    return 1;
}
/* gate.pilot_death_in_suit(slot): 1 while slot 1..N is alive in a spacesuit, else 0. */
static int lua_pilot_death_in_suit(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 &&
                                slot <= PILOT_SLOTS && pdeath_in_suit((unsigned)slot));
    return 1;
}
/* gate.pilot_slot_dead(slot): 1 from player 2..N's death to their respawn, else 0: the same on every PC. */
static int lua_pilot_slot_dead(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
                                slot <= PILOT_SLOTS && pilot_slots[(unsigned)slot - 1].dead);
    return 1;
}
/* gate.pilot_death_suit_die(slot, due_tick, method): schedule a spacesuit death at due_tick. */
static int lua_pilot_death_suit_die(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), due = p_lua_tonumber(L, 2), method = p_lua_tonumber(L, 3);
    int ok = accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS &&
             isfinite(due) && floor(due) == due && due >= 1.0 && due < (double)(1ULL << 53) &&
             isfinite(method) && floor(method) == method && method >= 0.0 && method <= 255.0 &&
             pdeath_suit_die((unsigned)slot, (uint64_t)due, (unsigned)method, 0);
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_death_respawn(slot, due_tick): schedule a prompt /respawn for suited slot 1..N at due_tick. */
static int lua_pilot_death_respawn(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), due = p_lua_tonumber(L, 2);
    int ok = accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS &&
             isfinite(due) && floor(due) == due && due >= 1.0 && due < (double)(1ULL << 53) &&
             pdeath_suit_die((unsigned)slot, (uint64_t)due, 0u, 1);
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_suit_wares(slot): what X4's eject would build slot 2..N's spacesuit from (psuit_wares): the suit
 * macro of the slot's own player and "ware:count,..." by ware id (the wares tagged equipment it holds, the
 * suit's built-in engine), or nil and why. Read only; the probe hands it to MD's Suit cue with the event. */
static int lua_pilot_suit_wares(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    psuit_list l;
    char text[PSUIT_WARES * (PSUIT_ID + 12)];
    if (!accept_ui() || !pdeath_armed || !isfinite(slot) || floor(slot) != slot || slot < 2 ||
        slot > PILOT_SLOTS) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "slot", 4);
        return 2;
    }
    if (!psuit_wares((unsigned)slot, &l)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, l.why, strlen(l.why));
        return 2;
    }
    const size_t n = psuit_text(&l, text, sizeof(text));
    if (l.n && !n) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "text", 4);
        return 2;
    }
    p_lua_pushlstring(L, l.macro, strlen(l.macro));
    p_lua_pushlstring(L, text, n);
    return 2;
}
/* gate.pilot_death_status(): the PILOT_DEATH row, or nil. */
static int lua_pilot_death_status(lua_State *L) {
    char out[8192];
    out[0] = 0;
    int n = srow_done("pilot_death_status", out, sizeof(out),
                      accept_ui() && pdeath_armed ? pdeath_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_death/rust_check.h"
#endif
#else
#include "players/slots/pilot_death/rust_lua.h"
#endif
