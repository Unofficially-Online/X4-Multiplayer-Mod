/* Pilot foot, part: the pass's state check. */

/* ---- The pass's state check ---- */

/* The pass's controller check: 1 a walking pass (the controller checks are done), 0 the seated checks
 * apply, -1 failed (pfoot_why), 2 another vehicle for the caller to adopt. */
static int pfoot_check(uint64_t tick, unsigned char *controller, unsigned char **pnat_controller_io,
                       unsigned char *pnat_ship_now, unsigned flight, unsigned replayed_flight) {
    unsigned char *ship = NULL;
    if (!pfoot_armed) {
        return 0;
    }
    if (pfoot_state == PFOOT_SEATED) {
        /* Re-entering TakeControl on the same ship (e.g. double-clicking the pilot chair across
         * input delay while flight_control == 0) allocates a fresh PlayerController on pnat_ship_now.
         * Adopt it instead of aborting the session with reason=155 (stock_controller_changed). */
        if (controller && *pnat_controller_io && controller != *pnat_controller_io) {
            if (read_local(controller + 0x28, &ship, 8) && ship == pnat_ship_now) {
                *pnat_controller_io = controller;
                pfoot_transition_tick = tick;
                InterlockedIncrement64(&pfoot_adopted);
                return 0;
            }
        }
        if (controller || !*pnat_controller_io) {
            return 0;
        }
        if (pfoot_ship_docks(pnat_ship_now)) {
            /* Its ship docks: X4 replaced the PlayerController the pass held with its docking controller. */
            pfoot_state = PFOOT_DOCKED;
            InterlockedIncrement64(&pfoot_docks);
        } else if (pfoot_put_out(pfoot_post_player(), pnat_ship_now)) {
            /* X4 stood its player up itself, as it does when the ship the player sits in is sold. */
            pfoot_state = PFOOT_WALKING;
            InterlockedIncrement64(&pfoot_put_outs);
        } else if (pfoot_moved_out(pfoot_post_player(), pnat_ship_now)) {
            /* An X4 script put its player into another room: in a seat without a controller until they get up. */
            pfoot_script_seat = pfoot_in_pilot_seat(pfoot_post_player());
            pfoot_state = pfoot_script_seat ? PFOOT_DOCKED : PFOOT_WALKING;
            InterlockedIncrement64(&pfoot_moved_outs);
        } else {
            return 0;
        }
        pfoot_transition_tick = tick;
        *pnat_controller_io = NULL;
    }
    if (pfoot_state == PFOOT_LEAVING) {
        if (controller && controller == *pnat_controller_io) {
            if (tick > pfoot_leave_tick + PFOOT_LEAVE_TICKS) {
                pfoot_state = PFOOT_SEATED;
                InterlockedIncrement64(&pfoot_kept_seated);
            }
            return 0; /* X4 has not taken the player out (yet): seated */
        }
        if (controller) {
            pfoot_fail("foot_controller");
            return -1;
        }
        /* X4 deleted the seat's PlayerController with the stand-up: nothing may hold it now. */
        pfoot_state = PFOOT_WALKING;
        pfoot_transition_tick = tick;
        *pnat_controller_io = NULL;
    }
    if (!controller) {
        /* Walking: flight control is the replayed SPACE state once its edge (capture + delay) is through. */
        if (tick > pfoot_transition_tick + PFOOT_GRACE && flight != replayed_flight) {
            pfoot_fail("foot_flight_drift");
            return -1;
        }
        /* X4's fast travel or chair click puts slot 1 in the pilot's seat of a docked ship with no
         * PlayerController: docked, as a save made there starts (the docked menu's Get Up is then slot 1's
         * GET_UP). When that docked ship is another ship than pnat_ship_now (e.g. walking onto a ship docked
         * on a station or carrier, sitting down, and undocking later), adopt it immediately so Get Up works,
         * SAVE_SLOT saves it, and undocking later sees ship == pnat_ship_now. Out of that seat without a
         * GET_UP (a teleport): walking. Simulation state. */
        const unsigned char *player = pfoot_post_player();
        if (pfoot_left_pilot_seat(player)) {
            pfoot_script_seat = 0;
        }
        if (pfoot_state == PFOOT_WALKING || pfoot_state == PFOOT_POST || pfoot_state == PFOOT_DOCKED) {
            unsigned char *seat_ship =
                    pfoot_in_pilot_seat(player) && !pfoot_script_seat ? pveh_ship_around(player) : NULL;
            if (seat_ship && seat_ship != pnat_ship_now) {
                if (pfoot_ship_docked_seat(seat_ship) && pveh_adopt_docked(seat_ship)) {
                    pfoot_state = PFOOT_DOCKED;
                    pfoot_transition_tick = tick;
                    InterlockedIncrement64(&pfoot_docks);
                }
            } else if ((pfoot_state == PFOOT_WALKING || pfoot_state == PFOOT_POST) &&
                       pfoot_docked_seat(player, pnat_ship_now)) {
                pfoot_state = PFOOT_DOCKED;
                pfoot_transition_tick = tick;
                InterlockedIncrement64(&pfoot_docks);
            } else if (pfoot_state == PFOOT_DOCKED && pfoot_left_pilot_seat(player)) {
                pfoot_state = PFOOT_WALKING;
                pfoot_transition_tick = tick;
            }
        }
        /* At a post and walking follow X4's control position (simulation state). */
        if (pfoot_state == PFOOT_WALKING && pfoot_at_post(pfoot_post_player(), pnat_ship_now)) {
            pfoot_state = PFOOT_POST;
            pfoot_transition_tick = tick;
            InterlockedIncrement64(&pfoot_posts);
            if (!pfoot_post_aboard(pfoot_post_player(), pnat_ship_now)) {
                InterlockedIncrement64(&pfoot_posts_other);
            }
        } else if (pfoot_state == PFOOT_POST && !pfoot_at_post(pfoot_post_player(), pnat_ship_now)) {
            pfoot_state = PFOOT_WALKING;
            pfoot_transition_tick = tick;
            InterlockedIncrement64(&pfoot_post_leaves);
        }
        InterlockedIncrement64(&pfoot_walk_passes);
        pfoot_stage = pfoot_state == PFOOT_DOCKED ? "docked" : pfoot_state == PFOOT_POST ? "post" : "walking";
        return 1;
    }
    /* A PlayerController again: sat down (adopted), another vehicle where one is expected or the suit X4
     * threw its player into (2), else stop. */
    pfoot_script_seat = 0;
    if (!read_local(controller + 0x28, &ship, 8) || !ship) {
        pfoot_fail("foot_controller");
        return -1;
    }
    if (ship != pnat_ship_now) {
        if (!pveh_adopt_ok(tick, pnat_ship_now) && !pveh_thrown(ship)) {
            pfoot_fail("foot_controller");
            return -1;
        }
        pfoot_state = PFOOT_SEATED;
        pfoot_transition_tick = tick;
        pfoot_stage = "seated";
        return 2;
    }
    *pnat_controller_io = controller;
    pfoot_state = PFOOT_SEATED;
    pfoot_transition_tick = tick;
    pfoot_stage = "seated";
    InterlockedIncrement64(&pfoot_adopted);
    return 0;
}
/* Slot 1's ship died while a replayed GET_UP waited for X4's stand-up: the eject took the player into its
 * suit, so the GET_UP is void (counted as kept). */
static void pfoot_void_leave(uint64_t tick) {
    if (!pfoot_armed || pfoot_state != PFOOT_LEAVING) {
        return;
    }
    pfoot_state = PFOOT_SEATED;
    pfoot_transition_tick = tick;
    InterlockedIncrement64(&pfoot_kept_seated);
}
/* Within the grace after a transition a seated pass's flight control check waits for the replayed edge. */
static int pfoot_flight_grace(uint64_t tick) {
    return pfoot_armed && pfoot_transition_tick && tick <= pfoot_transition_tick + PFOOT_GRACE;
}
