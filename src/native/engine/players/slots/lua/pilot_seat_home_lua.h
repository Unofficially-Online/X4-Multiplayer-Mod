/* The own ship's seat for a player who is stuck, Lua surface: gate.pilot_seat_home(slot), the second /unstuck
 * (tools/dev/native_gate_chat.lua). The chat carries the player's word, so every client asks in the same step,
 * outside every scope.
 *   Players 2 and up: pstart_seat_ask (players/slots/pilot_start.h), the pilot's seat.
 *   Player 1: X4's own "Go to Ship" (uics_goto_run), aboard; the chair is a click away then.
 * History: docs/native/history/pilot_start.md */

/* ---- Why not ---- */

/* Player 1 into the ship they flew last: NULL done, else why not. X4 is told to go in any case (its research
 * for teleporting is not asked, as for a click on the own ship). */
static const char *pstart_first_home(void) {
    const pilot_slot *const s = &pilot_slots[0];
    const char *why = "-";
    uint64_t id = 0;
    if (!pdeath_armed || !pslot_p1) {
        return "unseated";
    }
    if (s->dead || pdeath_slots[0].lost) {
        return "dead";
    }
    if (pdeath_in_suit(1)) {
        return "suit";
    }
    if (!uics_goto_may(1, 0)) {
        return "seated";
    }
    if (!s->object || !s->runtime || !read_local(s->object + 8, &id, 8) || id != s->runtime) {
        return "no_ship";
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].seated && !pslots[k].walking && pslots[k].ship == s->object) {
            return "taken";
        }
    }
    const LONG64 before = uics_goto_applied;
    if (!uics_goto_run(1, id, 1, &why)) {
        return "fault";
    }
    return uics_goto_applied != before ? NULL : "unseated";
}
static const char *pstart_home(unsigned k) {
    if (k == 1) {
        return pstart_first_home();
    }
#ifndef X4MP_RUST_PILOT_START
    return pstart_seat_ask(k) ? NULL : pstart_seat_why;
#else
    return "unavailable"; /* the Rust half has no seat to ask for yet */
#endif
}

/* ---- The call ---- */

/* gate.pilot_seat_home(slot): 1 and "-" when the player's way into their own ship has begun, else 0 and why:
 * seated (not on foot), suit, dead, no_ship, taken (another player flies it), unseated, slot, fault. */
static int lua_pilot_seat_home(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    const char *why = "slot";
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS) {
        why = pstart_home((unsigned)slot);
    }
    p_lua_pushnumber(L, !why);
    if (!why) {
        why = "-";
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
