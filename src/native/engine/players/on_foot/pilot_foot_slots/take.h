/* Pilot foot slots, part: the seat's take. */

static int pfslot_read_pilot(int *position) {
    return read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), position, 4);
}

/* A stock controller points back at its ship. The local player and every slot keep their own. */
static int pfslot_stock_controller(unsigned char *controller, unsigned char *ship) {
    unsigned char *cvt = NULL, *back = NULL;
    return controller && read_local(controller, &cvt, 8) && cvt == X4B(pnat_base, PSLOT_VTABLE) &&
           x4_player_controller_read_controlled_at(controller, &back, 8) && back == ship;
}
static int pfslot_giveback(unsigned char *ship) {
    if (!ship || ship == pnat_ship) {
        return 0;
    }
    unsigned char *found = pfslot_controller_of(ship, PSLOT_CONTROLLER_CLASS, 1);
    if (!found || found == pnat_controller || !pfslot_stock_controller(found, ship)) {
        return 0;
    }
    for (unsigned j = 2; j <= PILOT_SLOTS; j++) {
        if (pslots[j].controller == found) {
            return 0;
        }
    }
    return 1;
}
/* X4 can return a temporary controller to the undocked ship before its slot takes the seat. */
static int pfslot_drop_giveback(unsigned k, pslot_slot *s, void **vtable) {
    void (*release)(void *) = NULL;
    if (!pslot_controller_has(s->ship, PSLOT_CONTROLLER_CLASS, NULL)) {
        return 1;
    }
    if (!pfslot_giveback(s->ship)) {
        return 2;
    }
    if (pstk_scope_slot != k || !read_local(vtable + PSLOT_RELEASE, &release, 8) ||
        release != pslot_fn.release) {
        return pfslot_fail("slot_giveback_release");
    }
    __try {
        release(s->ship);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return pfslot_fail("slot_giveback_fault");
    }
    if (pslot_controller_has(s->ship, PSLOT_CONTROLLER_CLASS, NULL) != 0) {
        return pfslot_fail("slot_giveback_kept");
    }
    InterlockedIncrement64(&pfslot_giveback_drops);
    return 1;
}

/* In scope k: a PlayerController for slot k's ship, under C_k's vtable copy. 1 taken, 2 the ship is held by
 * another controller (nothing taken), 0 failed. */
static int pfslot_take(unsigned k) {
    pslot_slot *s = &pslots[k];
    void **vtable = NULL;
    void (*take)(void *) = NULL;
    unsigned char *controller = NULL;
    int fault = 0, position = 0, flag_held = 0;
    if (!read_local(s->ship, &vtable, 8) || !vtable || !read_local(vtable + PSLOT_TAKE, &take, 8) ||
        take != pslot_fn.take) {
        return pfslot_fail("slot_take_vtable");
    }
    int held = pfslot_drop_giveback(k, s, vtable);
    if (held != 1) {
        return held;
    }
    if (!pfslot_read_pilot(&position) || !position) {
        return pfslot_fail("slot_pilot_position");
    }
    memcpy(s->player + PFSLOT_POSITION, &position, 4);
    pslot_seat_vector(s);
    /* Use the slot's flight control during the take, then restore the local input byte. */
    volatile unsigned char *flag_at = NULL;
    unsigned char flag_was = 0;
    {
        unsigned char *object = NULL;
        if (read_local(X4B(pnat_base, PSLOT_TAKE_INPUT), &object, 8) && object &&
            read_local(object + PSLOT_TAKE_FLIGHT_FLAG, &flag_was, 1)) {
            const unsigned char want = *PNAT_U8(PNAT_FLIGHT) ? 1u : 0u;
            flag_at = object + PSLOT_TAKE_FLIGHT_FLAG;
            if ((flag_was != 0) != (want != 0)) {
                *flag_at = want;
                flag_held = 1;
                InterlockedIncrement64(&pslot_take_flags);
            }
        }
    }
    __try {
        take(s->ship);
        controller = pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY));
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (flag_held) {
        *flag_at = flag_was;
    }
    if (fault) {
        return pfslot_fail("slot_take_fault");
    }
    if (!pfslot_stock_controller(controller, s->ship) || pslot_controller_has(s->ship, 0, controller) != 1) {
        return pfslot_fail("slot_take_controller");
    }
    if (InterlockedCompareExchangePointer((void *volatile *)controller, &s->vt.slots[0],
                                          X4B(pnat_base, PSLOT_VTABLE)) !=
        (void *)(X4B(pnat_base, PSLOT_VTABLE))) {
        return pfslot_fail("slot_controller_vtable");
    }
    s->controller = controller;
    pslot_set_routes(s, 1);
    pslot_seat_vector(s);
    return 1;
}
/* ---- A sit-down in another ship than the seat's ----
 *
 * A slot on foot can stand in another ship than its seat's (the board, a transporter). As X4's own player:
 *   its seat's ship, one that carries its seat's ship, or no ship: the sit-down below
 *   a click on a seat of that carrier itself: as the next one (pfslot_carrier, PFOOT_SEAT_ABOARD)
 *   another ship of the slot's own faction, alive, nobody else's: the seat changes there, in the next pass
 *   any other: nothing (counted foreign)
 * Status reseat=done/foreign, carrier_seat= the seats taken in a ship that carries the slot's own. */
static struct {
    int (*owner)(unsigned char *ship, unsigned char *seat);
    int pilot_position;
} pfslot_test;
#define pfslot_owner_test pfslot_test.owner
#define pfslot_pilot_position_test pfslot_test.pilot_position
static volatile LONG64 pfslot_reseats, pfslot_foreign, pfslot_carrier_seats;
static unsigned char *pfslot_ship_of(unsigned char *c) {
    for (unsigned depth = 0; c && depth < 32; depth++) {
        void **vt = NULL;
        unsigned char is = 0;
        int fault = 0;
        if (!read_local(c, &vt, 8) || !vt) {
            return NULL;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vt[0x11e8 / 8])(c, PFSLOT_SHIP_CLASS);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return NULL;
        }
        if (is) {
            return c;
        }
        if (!read_local(c + 0x70, &c, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* The other ship slot k stands in, also one that carries its seat's ship: NULL in its seat's ship or none. */
static unsigned char *pfslot_ship_aboard(unsigned k) {
    unsigned char *here = pfslot_ship_of(pslot_at(&pslots[k]));
    return here == pslots[k].ship ? NULL : here;
}
/* That ship when its seat's ship is docked or stored in it, else NULL. */
static unsigned char *pfslot_carrier(unsigned k) {
    unsigned char *here = pfslot_ship_aboard(k);
    return here && uics_under(pslots[k].ship, here) ? here : NULL;
}
/* The local chair probe can include the assigned ship and its carrier. A sit-down that names no seat cannot:
 * aboard the carrier it leads home into the docked ship. */
static unsigned char *pfslot_ship_at(unsigned k, int probe) {
    if (probe) {
        return pfslot_ship_of(pslot_at(&pslots[k]));
    }
    return pfslot_carrier(k) ? NULL : pfslot_ship_aboard(k);
}
static unsigned char *pfslot_ship_here(unsigned k) {
    return pfslot_ship_at(k, 0);
}
/* Where player 1 is: what its Player is under. Inside this client's presentation scope that pointer is the
 * room slot k stands in, so player 1's own, kept aside by the scope, is read there. */
static unsigned char *pfslot_p1_place(void) {
    unsigned char *at = NULL;
    if (!pslot_p1) {
        return NULL;
    }
    if (InterlockedCompareExchange(&pres_open, 0, 0)) {
        return pres_parent_saved;
    }
    return read_local(pslot_p1 + 0x70, &at, 8) ? at : NULL;
}
/* The seat or the player's control position identifies the pilot, of the ship they are in: not of one that carries
 * it. Use player 1's saved parent inside the presentation scope, where its live parent can be another player's room. */
static unsigned char *pfslot_walking_fpc(unsigned k);
static int pfslot_at_controls(unsigned j, unsigned char *ship) {
    unsigned char *const player = j == 1 ? pslot_p1 : (j >= 2 && j <= PILOT_SLOTS ? pslots[j].player : NULL);
    unsigned char *at = NULL;
    int position = 0, pilot = pfslot_pilot_position_test;
    if (!ship) {
        return 0;
    }
    if (j >= 2 && j <= PILOT_SLOTS && pslots[j].seated && pslots[j].ship == ship && !pfslot_walking_fpc(j)) {
        return 1;
    }
    if (!player || !read_local(player + PFSLOT_POSITION, &position, 4)) {
        return 0;
    }
    if (!pilot && (!pnat_base || !pfslot_read_pilot(&pilot))) {
        return 0;
    }
    if (!pilot || position != pilot) {
        return 0;
    }
    if (j == 1) {
        return pfslot_ship_of(pfslot_p1_place()) == ship;
    }
    return pslots[j].ship == ship ||
           (read_local(player + X4_OFF_COMPONENT_PARENT, &at, 8) && pfslot_ship_of(at) == ship);
}
/* included later: ui_trade/factions.h, faction_present.h, ui_build/state.h */
static void *uitrade_slot_faction(unsigned slot);
static int uitrade_ship_given(unsigned slot, const unsigned char *ship);
static void *volatile *uitrade_player_faction(void);
static int fpres_named(const unsigned char *faction, const char *id);
static int fpres_pool_faction(const unsigned char *faction);
static int uibuild_factions;
/* The company slot k plays for: its own ship's owner, else the one it last had (the ship was sold, taken or is
 * a wreck). In a game of one company that is X4's player faction even when none is remembered. */
static void *pfslot_company(unsigned k) {
    unsigned char *kept = uitrade_slot_faction(k);
    if (kept && (fpres_named(kept, "player") || fpres_pool_faction(kept))) {
        return kept;
    }
    return uibuild_factions ? NULL : *uitrade_player_faction();
}
/* The ship belongs to slot k's company. Never asked of the slot's own ship: one that is lost would shut every
 * other ship to the slot. */
static int pfslot_same_company(unsigned k, unsigned char *ship) {
    if (pfslot_owner_test) {
        return pfslot_owner_test(ship, pslots[k].ship);
    }
    void *owner = uitrade_owner(ship);
    return owner && owner == pfslot_company(k);
}
/* Why slot k may not sit down at that ship's controls: NULL it may, else the term (the click's row names
 * it). */
static const char *pfslot_sit_term(unsigned k, unsigned char *ship) {
    void **vtable = NULL, *take = NULL;
    unsigned char life = 1;
    uint64_t id = 0;
    if (!ship || !read_local(ship + 8, &id, 8) || !id) {
        return "no_ship";
    }
    if (!read_local(ship + PFBODY_LIFECYCLE, &life, 1) || life) {
        return "dying";
    }
    if (!read_local(ship, &vtable, 8) || !vtable || !read_local(vtable + PSLOT_TAKE, &take, 8) ||
        take != (void *)pslot_fn.take) {
        return "take";
    }
    if (!pfslot_same_company(k, ship)) {
        return "owner";
    }
    if (pfslot_at_controls(1, ship)) {
        return "p1_controls";
    }
    for (unsigned j = 2; j <= pilot_slot_count && j <= PILOT_SLOTS; j++) {
        if (j != k && pfslot_at_controls(j, ship)) {
            return "slot_seat";
        }
    }
    return NULL;
}
static int pfslot_may_sit(unsigned k, unsigned char *ship) {
    return !pfslot_sit_term(k, ship);
}
/* The seat's change, in the pass outside every scope: the walk ends, the seat is released and the slot is
 * seated in that ship as a respawn seats it: the ship it stands in, or its own from wherever it stands
 * (players/slots/pilot_start.h pstart_seat_ask). 1 done or nothing due, 0 failed. */
static int pvehk_seat_as(unsigned k, uint64_t runtime, const char *event,
                         int standing); /* players/slots/pilot_death.h */
static int pfslot_reseat(unsigned k) {
    pfslot_slot *f = &pfslots[k];
    pslot_slot *s = &pslots[k];
    unsigned char *ship = f->reseat;
    uint64_t id = 0;
    if (!ship) {
        return 1;
    }
    f->reseat = NULL;
    if (!pdeath_armed || !s->seated || !f->walking || pilot_slots[k - 1].dead ||
        !read_local(ship + 8, &id, 8) || id != f->reseat_id || !pfslot_may_sit(k, ship) ||
        (ship != s->ship && pfslot_ship_aboard(k) != ship)) {
        InterlockedIncrement64(&pfslot_foreign);
        return 1;
    }
    unsigned char *const at = pslot_at(s);
    const uint64_t left_object = pfbody_up_id(at, 0x49), left_room = pfbody_up_id(at, 0x54);
    if (f->fpc) {
        f->fpc[PFSLOT_FPC_SEAT] = 1; /* the walk ends as a sit-down ends it */
    }
    s->player[PFOOT_PLAYER_FLAG] = 0;
    memset(f->bank, 0, sizeof(f->bank));
    f->walking = 0;
    if (!pfbody_release_slot(k)) {
        return pfslot_fail("slot_reseat_body");
    }
    if (!pslot_release(k)) {
        return pfslot_fail("slot_reseat_release");
    }
    const int docked = pfslot_ship_docked(ship);
    pslot_seat_untaken = docked;
    const int seated = pvehk_seat_as(k, id, "seat", docked);
    pslot_seat_untaken = 0;
    if (!seated) {
        return pfslot_fail("slot_reseat_seat");
    }
    pvehk_changed(k, left_object, left_room); /* MD: its player in that ship's cockpit now */
    pvehk_control(k, 1); /* ...at its controls, docked or not, as X4 says it */
    InterlockedIncrement64(&f->sat);
    InterlockedIncrement64(&pfslot_reseats);
    return 1;
}
#include "players/on_foot/pilot_foot_slots/forward.h" /* pilot_helm's (both builds) */
