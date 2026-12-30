/* Pilot foot slots, part: sitting down. */

/* ---- Sitting down ---- */

static int pfslot_sit_down_at(unsigned k, int position, int told);
__attribute__((unused)) static int pfslot_sit_down(unsigned k) {
    return pfslot_sit_down_at(k, 0, 0);
} /* the pilot's seat (tests, teleport) */
static void pdeath_event(const char *kind, unsigned k); /* players/slots/pilot_death.h */
/* A seat taken in the ship that carries slot k's own: counted, and named in the frame's row. */
static void pfslot_carrier_seat(unsigned k, const unsigned char *here) {
    if (here == pfslot_carrier(k)) {
        InterlockedIncrement64(&pfslot_carrier_seats);
        pdeath_event("carrierseat", k);
    }
}
/* position: the clicked seat's control position (0: the pilot's seat, as before). told: that seat as the PC of
 * the player who clicked had it (sector loading on; players/slots/pilot_helm.h phelm_sit), 0 not told, or
 * PFOOT_TOLD_ABOARD: a seat of the ship they stand in, also where that ship carries the one they flew last. */
static int pfslot_sit_down_at(unsigned k, int position, int told) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    {
        unsigned char *here = told == PFOOT_TOLD_ABOARD ? pfslot_ship_aboard(k) : pfslot_ship_here(k);
        uint64_t id = 0; /* another ship than its seat's */
        if (told == PFOOT_TOLD_ABOARD && !here) { /* no longer aboard it: never another ship's seat instead */
            InterlockedIncrement64(&f->ignored);
            InterlockedIncrement64(&pfslot_foreign);
            return 1;
        }
        if (here && position) { /* a secondary post there: aboard, its own ship kept */
            int pilot = 0;
            if (!pfslot_read_pilot(&pilot) || !pilot) {
                return pfslot_fail("slot_pilot_position");
            }
            if (position != pilot) {
                if (!pfslot_may_post(k, here)) {
                    InterlockedIncrement64(&f->ignored);
                    InterlockedIncrement64(&pfslot_foreign);
                    return 1;
                }
                pfslot_carrier_seat(k, here);
                return pfslot_sit_post_aboard(k, position, here);
            }
        }
        if (here) {
            if (!pdeath_armed || !pfslot_may_sit(k, here) || !read_local(here + 8, &id, 8)) {
                InterlockedIncrement64(&f->ignored);
                InterlockedIncrement64(&pfslot_foreign);
                return 1;
            }
            pfslot_carrier_seat(k, here);
            f->reseat = here;
            f->reseat_id = id;
            return 1; /* the seat changes in the pass (pfslot_reseat) */
        }
        if (uitrade_ship_given(k, s->ship)) { /* the ship they flew last, given to another player since */
            InterlockedIncrement64(&f->ignored);
            InterlockedIncrement64(&pfslot_foreign);
            return 1;
        }
    }
    if (!s->ship) {
        InterlockedIncrement64(&f->ignored);
        return 1;
    }
    /* A seat the ship's NPC pilot holds: the NPC is told to leave and the player stays on foot until its next
     * sit-down (players/slots/pilot_helm.h). */
    {
        int pilot = 0;
        if (position && (!pfslot_read_pilot(&pilot) || !pilot)) {
            return pfslot_fail("slot_pilot_position");
        }
        if (position && position != pilot) {
            return pfslot_sit_post(k, position);
        }
    }
    if (!phelm_sit(k, told)) {
        if (phelm_failed) {
            return 0;
        }
        InterlockedIncrement64(&f->ignored);
        return 1;
    }
    pfbody_walk_home(k, 1); /* from another room: P_k under its seat's room again (no walk back) */
    if (pfslot_ship_docked(s->ship)) { /* a docked ship's seat: no controller */
        int position = 0;
        if (!pfslot_read_pilot(&position) || !position) {
            return pfslot_fail("slot_pilot_position");
        }
        memcpy(s->player + PFSLOT_POSITION, &position, 4);
        pslot_seat_vector(s);
        f->fpc[PFSLOT_FPC_SEAT] = 1;
        X4B(pnat_base, PFOOT_ACTIVE)[0] = 0;
        s->player[PFOOT_PLAYER_FLAG] = 0;
        f->walking = 0;
        s->walking = 0;
        s->docked = 1;
        s->dock_checked = 1;
        InterlockedIncrement64(&f->sat);
        InterlockedIncrement64(&pfslot_dock_sits);
        pvehk_control(k, 1); /* MD: its player took the controls, as X4 says it of a docked ship, too */
        (void)pfslot_chair(k,
                           0); /* the chair plays as at X4's seat click (a failure stops after this pass) */
        return 1;
    }
    const int taken = pfslot_take(k);
    if (!taken) {
        return 0;
    }
    if (taken == 2) {
        InterlockedIncrement64(&f->ignored);
        return 1;
    }
    f->fpc[PFSLOT_FPC_SEAT] = 1;
    X4B(pnat_base, PFOOT_ACTIVE)[0] = 0;
    s->player[PFOOT_PLAYER_FLAG] = 0;
    f->walking = 0;
    s->walking = 0;
    InterlockedIncrement64(&f->sat);
    pvehk_control(k, 1); /* MD: its player took the ship's controls */
    (void)pfslot_chair(k, 0); /* after the control events, as X4's sit-down: the chair plays */
    return 1;
}
/* A docked slot whose ship is free again takes its controls (pfslot_pass, every tick, outside every
 * scope). */
static int pfslot_undocked(void) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        if (!s->seated || !s->docked || s->at_post || s->walking || !s->dock_checked ||
            pilot_slots[k - 1].dead || pstart[k].kind == PSTART_FOOT || pfslot_ship_docked(s->ship)) {
            continue; /* a post: its pilot's ship */
        }
        if (!pslot_enter(k)) {
            return pfslot_fail("slot_undock_scope");
        }
        const int taken = pfslot_take(k);
        if (taken == 1) {
            s->docked = 0;
            InterlockedIncrement64(&pfslot_dock_takes);
        }
        const int left = pslot_leave(k);
        if (!taken) {
            return 0;
        }
        if (!left) {
            return pfslot_fail("slot_undock_leave");
        }
        if (taken == 1) {
            pvehk_control(k, 1); /* MD: its player took the ship's controls */
        }
    }
    return 1;
}
