/* Pilot native, part: one pass (the schedule of every slot module) and the restore chain. */

#ifdef X4_RUST_BRIDGE
extern void x4sown_players_came(void); /* perf/sector_owner/afoot.rs: who is on foot where one PC works things out by now */
#else
static void x4sown_players_came(void) {}
#endif

/* ---- Failing a pass ---- */

/* The stage names the failure; the stop reason follows from the mode and the module that failed. */
static int pnat_fail(const char *stage) {
    pnat_stage = stage;
    pilot_stage = stage;
    pnat_failed = 1;
    InterlockedExchange(&pstk_replay_phase, 0);
    return 0;
}
/* What stock_controller_changed found, for the stop's why text (changed=): X4's PlayerController (none, the
 * one held, another), its ship, the input object, and whether the pass knew the slot dead, walking or in a
 * suit. */
static char pnat_changed[96];
#include "players/input/pilot_native/c_shared_suit.h" /* pilot_death's tentative definition */
static int pnat_fail_changed(const unsigned char *controller, int dead, int foot) {
    unsigned char *ship = NULL, *input = NULL;
    const int has_ship = controller && read_local(controller + 0x28, &ship, 8),
              has_input = read_local(X4B(pnat_base, PNAT_INPUT), &input, 8);
    snprintf(pnat_changed, sizeof(pnat_changed), "ctl:%s/ship:%s/input:%s/dead:%d/foot:%d/suit:%d",
             !controller                     ? "none"
             : controller == pnat_controller ? "held"
                                             : "other",
             !has_ship           ? "-"
             : ship == pnat_ship ? "held"
                                 : "other",
             !has_input            ? "-"
             : input == pnat_input ? "held"
                                   : "other",
             dead, foot, pveh_in_suit);
    return pnat_fail("stock_controller_changed");
}

/* ---- The check of a live pass ---- */

/* One live pass (start-1 .. stop): every invariant the pieces rely on. */
static int pnat_read_count(const uint32_t *counter, uint32_t *count) {
    return read_local(counter, count, sizeof(*count));
}
static int pnat_check(unsigned char *controller, const uint32_t *counter, const unsigned char *contexts) {
    unsigned char *ship = NULL, *input = NULL;
    uint32_t count = 0;
    unsigned char requested = 0;
    InterlockedIncrement64(&pnat_passes);
    if (pnat_fail_stage) {
        return pnat_fail(pnat_fail_stage);
    }
    if (!pnat_intact()) {
        return pnat_fail("native_patch_lost");
    }
    pnat_flight_seen = *PNAT_U8(PNAT_FLIGHT);
    if (pnat_mode == PNAT_MODE_STOCK) {
        /* Flight control is the replayed state: anything else moved it on this client only. A dead slot 1
         * has neither (players/slots/pilot_death.h): X4's player sits in what the eject built. */
        int dead = pilot_slots[0].dead != 0;
        /* Slot 1 on foot (players/on_foot/pilot_foot.h): walking without a PlayerController, or seated. */
        if (pfoot_armed && !dead) {
            unsigned char *prev_controller = pnat_controller;
            int foot = pfoot_check(stats.issued, controller, &pnat_controller, pnat_ship, pnat_flight_seen,
                                   pstk_flight);
            if (foot < 0) {
                return pnat_fail(pfoot_why);
            }
            if (foot == 2 && !pveh_adopt(stats.issued, controller)) {
                return pnat_fail(pveh_why); /* another vehicle: slot 1's ship now */
            }
            if (foot == 1) {
                if (!read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || input != pnat_input) {
                    return pnat_fail_changed(controller, dead, 1);
                }
                return 1;
            }
            /* Deterministic same-ship new PlayerController adoption (e.g. bare UndockPlayerShip(false)
             * after docked NPC conversation close): TakeControl -> ResetBank zeroes *PNAT_U8(PNAT_FLIGHT)
             * on every client identically without firing a SPACE callback when SPACE is already registered.
             * Reconcile flight control to 0 identically across all peers (as pveh_adopt does across ships)
             * and re-edge SPACE on Client 1 when local controls remain active. Not where one PC alone moves
             * slot 1, for the others adopt it later: pilot_stock/c_kept_space.h pstk_adopts.
             * The same in another ship's chair while the replayed flight control is still on: the map's Teleport
             * takes slot 1 out of a chair without an edge, and X4 clears its own byte in the next chair only. There
             * the sectors shared or not decides, one answer for the whole session: whether slot 1 is alone hangs on
             * the step, and the other PCs give it that chair some steps later. */
            if ((foot == 0 && controller && controller != prev_controller && pnat_controller == controller) ||
                (foot == 2 && pstk_flight && !pnat_flight_seen)) {
                pstk_adopts(foot == 2 ? x4sown_is_far() : x4sown_player_apart(1));
                pnat_flight_seen = *PNAT_U8(PNAT_FLIGHT);
                /* an off edge K1 left out (pfoot_k1_held) is not this slot's, nor is the on edge behind it */
                if (pstk_capturing && pstk_capture_slot == 1 && (pstk_local_active == 1 || pfoot_k1_held > 0)) {
                    (void)pstk_record_event(PSTK_SPACE, 8, 1u);
                }
            }
        }
        if (!dead && pnat_flight_seen != pstk_flight && !pfoot_flight_grace(stats.issued)) {
            return pnat_fail("stock_flight_drift");
        }
        if ((!dead && (!controller || controller != pnat_controller ||
                       !read_local(controller + 0x28, &ship, 8) || ship != pnat_ship)) ||
            !read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || input != pnat_input) {
            return pnat_fail_changed(controller, dead, 0);
        }
        pnat_stop_in_menu = *PNAT_U8(PNAT_STOP_IN_MENU);
        if (counter && contexts && pnat_read_count(counter, &count) && read_local(contexts, &requested, 1) &&
            (count || !requested)) {
            InterlockedIncrement64(&pnat_ui_passes);
        }
        return 1;
    }
    if (pnat_flight_seen) {
        return pnat_fail("native_flight_control");
    }
    if (*(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT))) {
        return pnat_fail("native_autopilot");
    }
    if (*PNAT_U8(PNAT_HIGHWAY)) {
        return pnat_fail("native_highway");
    }
    if (!controller || controller != pnat_controller || !read_local(controller + 0x28, &ship, 8) ||
        ship != pnat_ship || !read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || input != pnat_input) {
        return pnat_fail("native_controller_changed");
    }
    pnat_natural = pnat_authority_stock(controller);
    if (!pnat_natural) {
        return pnat_fail("native_authority");
    }
    pnat_assist = pnat_assist_of(controller);
    if (!pnat_assist) {
        return pnat_fail("native_assist_off");
    }
    if (!pnat_player_quiet()) {
        return pnat_fail("native_player_activity");
    }
    pnat_stop_in_menu = *PNAT_U8(PNAT_STOP_IN_MENU); /* local throttle only: reported, not a stop */
    if (counter && contexts && pnat_read_count(counter, &count) && read_local(contexts, &requested, 1) &&
        (count || !requested)) {
        InterlockedIncrement64(&pnat_ui_passes);
    }
    return 1;
}
/* A menu, the map or another view holds controls on this client. */
static int pnat_ui_hold(void) {
    uint32_t count = 0;
    unsigned char requested = 0;
    if (pilot_controls_owned) {
        return pilot_controls_ui_hold();
    }
    return !read_local(X4B(pnat_base, PNAT_COUNTER), &count, 4) ||
           !read_local(X4B(pnat_base, PNAT_CONTEXTS), &requested, 1) || count || !requested;
}

/* Take a share before a local menu can disable flight control on just one peer. Recheck at take
 * because another seat may have requested contexts while its own input bank was active. */
static int pnat_start_controls(uint64_t tick, uint64_t take, int present, pilot_refresh_fn refresh,
                               uint32_t *counter, const unsigned char *contexts,
                               const unsigned char *flight) {
    if (tick > take) {
        return 1;
    }
    if (tick < take &&
        (pnat_mode != PNAT_MODE_STOCK || !(pstk_slot_mask & ~1u) || (!present && !pilot_controls_owned))) {
        return 1;
    }
    if (!pilot_controls_owned) {
        if (!pilot_controls_take(refresh, counter, contexts, present)) {
            return pnat_fail("controls_take");
        }
    } else {
        /* The seats at take-1 can request contexts in their own banks. Withdraw those requests in that
         * same pass, even with our request byte clear: X4 delivers SPACE on the next input update,
         * before the authority check at take. Keep the normal withdrawal at take too. */
        if (tick == take - 1 || tick == take) {
            uint32_t count = 0;
            if (!pnat_read_count(counter, &count)) {
                return pnat_fail("controls_take");
            }
            /* At zero the check below reacquires the share before refreshing. */
            if (count) {
                pilot_controls_withdraw(refresh, contexts, present);
            }
        }
        if (!pilot_controls_check(refresh, counter, contexts, flight, NULL, NULL, present)) {
            return pnat_fail("authority_lost");
        }
    }
    pnat_stage = tick == take ? "parked" : "startup_hold";
    return 1;
}

/* ---- The pass: the schedule of every slot module ---- */

static void hown_frame(void); /* presentation/render/head_own.h, before the first scope */

/* One pass, inside pilot_before_release_using with suppress on: the slot modules in a fixed order, then the
 * window's steps: park at take, install at start-2, check every live pass, uninstall at stop+1. */
static int pnat_pass(uint64_t tick, unsigned char *controller, pilot_refresh_fn refresh, uint32_t *counter,
                     const unsigned char *contexts, const unsigned char *flight,
                     pilot_authority_fn authority) {
    (void)authority;
    int present = controller != NULL;
    uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    /* Refresh the local camera owner on the actual frame thread before entering any player scope. */
    if (pnat_mode == PNAT_MODE_STOCK) {
        hown_frame();
    }
    /* Enforce canonical session control options from tick 1 (before slot seating and flight physics). */
    if (pnat_mode == PNAT_MODE_STOCK && tick <= pilot_stop) {
        pstk_fly_step(); /* each player's own flight options (pilot_stock/c_kept_flight.h) */
        pstk_settings_hold(pnat_base);
    }
    /* A failure found outside the pass stops here, on the frame thread, with its own stage and reason. */
    if (pnat_mode == PNAT_MODE_STOCK && pnat_failed && pnat_fail_stage) {
        return pnat_fail(pnat_fail_stage);
    }
    /* UI reloads wait from the session's first step to the stop (players/ui_reload_hold.h): this pass comes
     * before X4's test of the flag in the same frame. */
    if (tick <= pilot_stop && !uirh_pass(tick)) {
        return pnat_fail(uirh_why);
    }
    /* A slot's ship died: before the pieces below rely on it. */
    if (pnat_mode == PNAT_MODE_STOCK && pdeath_armed && !pdeath_pass(tick, controller)) {
        return pnat_fail(pdeath_why);
    }
    /* The UI replay (presentation/ui/replay/ui_replay.h): its hooks from the session's first pass. */
    if (pnat_mode == PNAT_MODE_STOCK && uirep_armed && !uirep_pass(tick)) {
        return pnat_fail(uirep_why);
    }
    /* This client's own slot's presentation: from the window start to stop+1, before the release. */
    if (pnat_mode == PNAT_MODE_STOCK && pres_armed && !pres_pass(tick)) {
        return pnat_fail(pres_why);
    }
    /* Slots 2..N: players built at take-2, seated at take-1, checked, released at stop+1. Their bodies in the
     * tree (players/on_foot/pilot_foot_body.h): off before the release, on after the seats. */
    if (pnat_mode == PNAT_MODE_STOCK && pfbody_armed && !pfbody_pass(tick, 0)) {
        return pnat_fail(pfbody_why);
    }
    /* X4 connecting a slot's player on foot or giving it a camera (players/slots/pilot_teleport.h) stops here
     * with 222, before the walking checks would call it slot_moved. Its entry goes back at stop+1. */
    if (pnat_mode == PNAT_MODE_STOCK && ptele_armed && !ptele_pass(tick)) {
        return pnat_fail(ptele_why);
    }
    /* Slots 2..N on foot (players/on_foot/pilot_foot_slots.h): the walking update's call site from take on,
     * back at stop+1. */
    if (pnat_mode == PNAT_MODE_STOCK && pfslot_armed && !pfslot_pass(tick)) {
        return pnat_fail(pfslot_why);
    }
    if (pnat_mode == PNAT_MODE_STOCK && (pstk_slot_mask & ~1u) && !pslot_pass(tick)) {
        return pnat_fail(pslot_why);
    }
    if (pnat_mode == PNAT_MODE_STOCK && pfbody_armed && !pfbody_pass(tick, 1)) {
        return pnat_fail(pfbody_why);
    }
    /* Stock aim from the first pass of the session (neutral until the first replayed record). */
    if (pnat_mode == PNAT_MODE_STOCK && tick <= pilot_stop) {
        if (pnat_fail_stage) {
            return pnat_fail(pnat_fail_stage);
        }
        if (!pstk_aim_installed) {
            if (!pstk_aim_install()) {
                return pnat_fail("stock_aim_install");
            }
        } else if (!pstk_aim_intact()) {
            return pnat_fail("stock_aim_lost");
        }
        if (!pview_installed) {
            if (!pview_install()) {
                return pnat_fail("stock_view_install");
            }
        } else if (!pview_intact()) {
            return pnat_fail("stock_view_lost");
        }
    }
    if (tick <= take) {
        return pnat_start_controls(tick, take, present, refresh, counter, contexts, flight);
    }
    if (tick == take + 1) {
        /* Pass NULL (matching pnat_start_controls): go_live runs before pnat_install_on patches
         * AGENT_HAS_AUTHORITY (0xd8dd50), and unpatched 0xd8dd50 returns 0 when Flight Assist is OFF
         * even though flight == 0 and controls are parked. */
        if (!pilot_controls_check(refresh, counter, contexts, flight, NULL, NULL, present)) {
            return pnat_fail("authority_lost");
        }
        /* The stock slot must be the ship every client sits in: X4's player at its controls, or at a
         * secondary post of it with no PlayerController (players/on_foot/pilot_foot.h PFOOT_POST). */
        unsigned char *post_ship = NULL;
        if (pnat_mode == PNAT_MODE_STOCK &&
            (!pstk_slot || pstk_slot > pilot_slot_count || !pilot_slots[pstk_slot - 1].player)) {
            if (!pstk_slot || pstk_slot > pilot_slot_count || !pilot_slots[pstk_slot - 1].object ||
                (!pfoot_post_start(tick, controller, pilot_slots[pstk_slot - 1].object) &&
                 !pfoot_docked_start(tick, controller, pilot_slots[pstk_slot - 1].object) &&
                 !pfoot_walking_start(tick, controller, pilot_slots[pstk_slot - 1].object))) {
                return pnat_fail("stock_slot_not_occupied");
            }
            post_ship = pilot_slots[pstk_slot - 1].object;
        }
        if (!pnat_install_on(post_ship ? NULL : controller, post_ship)) {
            return pnat_fail("native_install");
        }
        if (pnat_mode == PNAT_MODE_STOCK && pfoot_armed && !pfoot_pass()) {
            return pnat_fail(pfoot_why); /* the FIRST_PERSON swap */
        }
        /* Parked: flight control 0 on every client; records from this tick on. */
        if (pnat_mode == PNAT_MODE_STOCK) {
            pstk_flight = 0;
            pstk_flight_known = 1;
            pstk_capture_start = tick;
            pstk_first_apply = tick + pilot_delay_for(tick);
        }
        pilot_controls_release(refresh, counter, present); /* contexts come back; pnat_space answers SPACE */
        pnat_stage = "live";
        return 1;
    }
    if (tick > take + 1 && tick <= pilot_stop) {
        if (pnat_mode == PNAT_MODE_STOCK && pfoot_armed && !pfoot_pass()) {
            return pnat_fail(pfoot_why);
        }
        if (!pnat_check(controller, counter, contexts)) {
            return 0;
        }
        if (pnat_mode == PNAT_MODE_STOCK) {
            const char *why = "stock";
            /* The replays below, slot 1's to the UI replay's (presentation/ui/input_feedback.h). */
            InterlockedExchange(&pstk_replay_phase, 1);
            pearly_delay(tick);
            if (!pearly_stage(tick, &why) || !pstk_frame(tick, &why)) {
                return pnat_fail(why); /* pearly: players/input/pilot_early.h */
            }
            /* Bodies off the tree (players/on_foot/pilot_foot_body.h) before any get-up of this tick reaches
             * X4 or a slot's scope. */
            if (pfbody_armed && !pfbody_guard(tick)) {
                return pnat_fail(pfbody_why);
            }
            /* Slot 1's scan. */
            if (scl_armed && tick >= pstk_first_apply) {
                double scan_now = 0;
                if (pnat_fn.time(&scan_now)) {
                    scl_frame_slot(1, scan_now);
                }
            }
            /* Slot 1's deep scan. */
            if (scm_scan_on && tick >= pstk_first_apply) {
                double scan_now = 0;
                if (pnat_fn.time(&scan_now)) {
                    scm_scan_step(pnat_player(), scan_now);
                }
            }
            if (tick >= pstk_first_apply) {
                uirep_target_sweep(pnat_player()); /* slot 1's target that left the world */
            }
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
            if (!pfslot_owner_pass()) { /* a ship that changed hands: its player stands up, before any key */
                return pnat_fail(pfoot_why);
            }
#ifndef X4MP_RUST_PILOT_TELEPORT
            if (!ptele_story_pass()) { /* a story moves its player into a room: on foot by now */
                return pnat_fail(ptele_why);
            }
#endif
#endif
            if ((pstk_slot_mask & ~1u) && tick >= pstk_first_apply && !pslot_replay(tick)) {
                return pnat_fail(pfoot_failed ? pfoot_why : pslot_why);
            }
            x4sown_players_came(); /* whom the replay took into a sector one PC works out, before their word is made */
            if (pfslot_armed) {
                pfslot_frame(); /* slots 2..N on foot: this tick's receipt part */
            }
            if (uirep_armed && !uirep_frame(tick, &why)) {
                return pnat_fail(why);
            }
#ifndef X4MP_RUST_UI_COMPSLOT
            if (uirep_armed && !uics_arrivals_go(&why)) {
                return pnat_fail(why);
            }
#endif
            pearly_note(tick);
            if (pstk_capturing && tick > pilot_delay) {
                itime_apply(tick - pilot_delay); /* players/input/input_times.h */
            }
            InterlockedExchange(&pstk_replay_phase, 0);
            pstk_local_drain(); /* scripted local keys (native_gate_pilot_local_script), after the replay */
        }
        return 1;
    }
    if (tick == pilot_stop + 1) {
        pnat_uninstall();
        if (!pnat_restored) {
            return pnat_fail("native_restore");
        }
        /* Controls go back through X4's own path: a share now, so X4's callback leaves SPACE, released in the
         * next pass, when X4's Steering handoff takes over. */
        pnat_stage = pilot_controls_take(refresh, counter, contexts, present) ? "returning" : "released";
        return 1;
    }
    if (tick == pilot_stop + 2 && pilot_controls_owned) {
        pilot_controls_release(refresh, counter, present);
        pnat_stage = "returned";
    }
    return 1;
}

/* ---- The restore chain ---- */

/* At the stop: every module's sites back, in the order their dependencies need. */
static void pnat_restore(void) {
    if (!pnat_armed) {
        return;
    }
    uirep_restore(); /* first: its adapter needs the seats */
    ophud_restore(); /* the HUD's display scope and its UI entry, before the presentation's */
    othr_restore(); /* the own throttle's join with own_predict */
    paim_restore(); /* the Mindless vtable's aim entry */
    pres_restore(); /* the presentation next: its scope needs the seats */
    pfslot_restore(); /* the walking update's call site back */
    pfbody_restore(); /* the slots' bodies off their rooms before the seats go */
    ptele_restore(); /* a player X4 connected: the cameras back, by X4's own call, never behind X4 */
    pslot_restore(); /* slots 2..N next: their seats use the authority patch */
    if (pdeath_armed) {
        pdeath_restore();
    }
    areaj_restore(); /* determinism/threads/area_jobs.h: its call site sits on the same near page */
    swseed_restore(); /* determinism/random/swarm_seed.h: its one byte */
    zpend_restore(); /* determinism/physics/zone_pending.h: its two call sites too */
    animl_restore(); /* presentation/render/anim_listeners.h: its call site sits on the same near page */
    udscr_restore(); /* presentation/ui/undock_screen.h: the UI event raise's entry, the same page */
    fpres_restore(); /* players/factions/faction_present.h: the "known to" tail jumps, the same page */
    cacc_restore(); /* players/factions/company_accounts.h: its four call sites (a page of its own) */
    pown_restore(); /* players/factions/price_owner.h: its modifier sites (a page of its own) */
    esc_restore(); /* presentation/render/escort_present.h: the colour test's entry, the map colour's calls */
    odrag_restore(); /* presentation/ui/menus/order_drag.h: the order location's entry */
    pcol_restore(); /* players/player_colours.h: the relation answer, elapsed time and map colour entries */
    if (pnat_installed || pstk_aim_installed || pview_installed || pfoot_installed || uirh_patched) {
        pnat_uninstall();
    }
    if (pnat_installed) {
        pnat_stage = "restore_refused";
    }
}
