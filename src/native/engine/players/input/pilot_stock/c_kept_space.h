/* Pilot stock, part: the SPACE context edge (menus, map): this client's side and its replay on every
 * client. */

/* ---- This client's edge ---- */

/* SPACE on this client: only the input object's side of X4's edge (mouse steering saved and restored, its two
 * flags as the handoff and release leave them) and the context refresh; the capturing client records the
 * edge. Flight control and the handoff are replayed. */
static void pstk_space(unsigned char active) {
    volatile unsigned char *input = NULL;
    if (!read_local(X4B(pnat_base, PNAT_INPUT), (void *)&input, 8) || !input) {
        pstk_async_fail("space_input");
        return;
    }
    if (active) {
        if (input[0x9053]) {
            unsigned char *options = NULL;
            if (read_local(X4B(pnat_base, PNAT_OPTIONS), &options, 8) && options &&
                pnat_fn.option(options + 0x118, (const char *)(X4B(pnat_base, PNAT_PERSISTENT_NAME)), 0)) {
                pnat_fn.steer_mode((void *)input, (char)*PNAT_U8(PNAT_STEER_SAVED));
                pnat_fn.steer_direct((void *)input, (char)*PNAT_U8(PNAT_DIRECT_SAVED));
            }
            *PNAT_U8(PNAT_STEER_SAVED) = 0;
            *PNAT_U8(PNAT_DIRECT_SAVED) = 0;
        }
        input[0x9064] = 1;
        input[0x9062] = 1;
    } else {
        unsigned char was = input[0x9056];
        void **cursor = NULL;
        *PNAT_U8(PNAT_STEER_SAVED) = was;
        if (was) {
            input[0x9056] = 0;
            memcpy(&cursor, (const void *)(input + 0x8fe0), 8);
            if (cursor) {
                ((void (*)(void *, char))(*(void ***)cursor)[1])(cursor, 0);
            }
        }
        was = input[0x9058];
        *PNAT_U8(PNAT_DIRECT_SAVED) = was;
        if (was) {
            input[0x9058] = 0;
            pnat_fn.steer_reset((void *)input, 0);
            memcpy(&cursor, (const void *)(input + 0x8fe0), 8);
            if (cursor) {
                ((void (*)(void *, char))(*(void ***)cursor)[2])(cursor, 0);
            }
        }
        input[0x9064] = 0;
        input[0x9062] = 0;
        memset(pnat_fire.held, 0, sizeof(pnat_fire.held));
        pnat_fire.primary = 0;
    }
    pstk_local_active = active ? 1 : 0;
    InterlockedIncrement64(&pstk_space_local);
    /* pilot_foot: on a client of slot 2..N an edge of the canonical player's seat is not its slot's. */
    if (pstk_capturing && !pfoot_space_foreign(active)) {
        pstk_record_event(PSTK_SPACE, 8, active ? 1u : 0u);
    }
    pnat_fn.refresh(
            pfoot_refresh_answer((char)(pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)) != NULL)));
}

/* ---- The menu hold ---- */

/* The menu hold. A slot 2..N at its controls, flying by hand in travel (or its travel drive running), with
 * 'stop ship in menus' off: a menu's off edge keeps the flight control on, so the ship keeps its drive and
 * speed as X4's own player's ship does; the on edge that closes the menu leaves it so. Only the HUD's own
 * edge runs both times. Counted: menu_hold=holds/ends.
 * Whether the ship travels and its autopilot is off the player's own PC says, as it writes the edge into its record
 * (PSTK_SPACE_HELD): in an owned sector each PC has its own copy of the ship (perf/sector_owner/menu_word.rs, why and
 * what is counted). The flight control and the option come from the records, the same on every client. */
static volatile LONG64 pstk_menu_holds, pstk_menu_hold_ends;
static int pstk_menu_hold_on = 1; /* always on in a session; tests switch it off */
/* presentation/ui/replay/ui_replay.h: slot k at its controls, in travel or its drive running */
static int uirep_menu_hold_travel(unsigned k);
#ifdef X4_RUST_BRIDGE
extern uint32_t x4sown_menu_one(void); /* 0, the red game: every client asks its own copy of the ship */
/* the player's own PC: the hands stay on the controls; the ship travels here; a press is done so many steps later */
extern uint32_t x4sown_menu_keeps(uint32_t slot, uint32_t travels, uint32_t delay);
extern void x4sown_menu_done(uint32_t slot, uint32_t said, uint32_t held, uint32_t own);
#else
static uint32_t x4sown_menu_one(void) {
    return 1u;
}
static uint32_t x4sown_menu_keeps(uint32_t slot, uint32_t travels, uint32_t delay) {
    (void)slot;
    (void)delay;
    return travels;
}
static void x4sown_menu_done(uint32_t slot, uint32_t said, uint32_t held, uint32_t own) {
    (void)slot;
    (void)said;
    (void)held;
    (void)own;
}
#endif
static int pstk_menu_hold_wanted(unsigned slot, unsigned char flight, uint64_t autopilot,
                                 unsigned char stopship, int travel) {
    return pstk_menu_hold_on && slot >= 2 && slot <= PILOT_SLOTS && flight && !autopilot && !stopship &&
           travel;
}

/* The player's own PC, before its record goes out: its answer goes into every SPACE edge in it. */
static void pstk_menu_answer(pstk_record *r, unsigned slot) {
    int keeps = -1;
    for (unsigned i = 0; i < r->count; i++) {
        pstk_event *x = &r->events[i];
        if (x->kind != PSTK_SPACE || x->id != 8) {
            continue;
        }
        if (keeps < 0) {
            keeps = slot >= 2 && slot <= PILOT_SLOTS && x4sown_menu_one() &&
                    x4sown_menu_keeps(slot, uirep_menu_hold_travel(slot) != 0, pilot_delay);
        }
        x->value = (x->value & 1u) | (keeps ? PSTK_SPACE_HELD : 0u);
    }
}

/* ---- The replayed edge ---- */

static void pstk_space_edge(unsigned slot, unsigned char active, double now, int hud);
static void pstk_space_replay_slot(unsigned slot, unsigned char said, double now) {
    const unsigned char active = said & 1u;
    if (slot >= 2 && slot <= PILOT_SLOTS && pstk_menu_hold_on) {
        const unsigned char flight = *PNAT_U8(PNAT_FLIGHT), stopship = *PNAT_U8(PNAT_STOP_IN_MENU);
        /* a held menu's on edge finds the flight control on: X4's own off edge always clears it */
        const int own = pstk_menu_hold_wanted(slot, flight, *(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT)),
                                              stopship, uirep_menu_hold_travel(slot));
        const int hold = x4sown_menu_one() ? pstk_menu_hold_wanted(slot, flight, 0, stopship,
                                                                  (said & PSTK_SPACE_HELD) != 0)
                                           : own;
        x4sown_menu_done(slot, said, hold != 0, own != 0);
        if (hold) {
            InterlockedIncrement64(active ? &pstk_menu_hold_ends : &pstk_menu_holds);
            pstk_slot_frames[slot - 1].flight = 1u;
            pstk_slot_frames[slot - 1].flight_known = 1;
            phud_edge(slot, active, now);
            InterlockedIncrement64(&pstk_space_replayed);
            return;
        }
    }
    pstk_space_edge(slot, active, now, 1);
}
/* Slot 2..N turned 'stop ship in menus' on inside a held menu: X4's own player's ship stops in that very step, as
 * its flight control is off under a menu, so the edge the hold kept back comes now (the HUD has had it). After
 * the record's events, in the slot's scope. */
static void pstk_menu_hold_turned(unsigned slot, const pstk_record *r, double now) {
    if (pstk_fly_stops[slot - 1] && !(r->flags & PSTK_FLAG_ACTIVE) && *PNAT_U8(PNAT_FLIGHT)) {
        pstk_space_edge(slot, 0, now, 0);
    }
}
/* The simulation half of X4's SPACE edge on every client, in X4's order; the input object's two flags that
 * the handoff and the release write are put back (they follow this client's UI). */
static void pstk_space_edge(unsigned slot, unsigned char active, double now, int hud) {
    unsigned char *controller = (unsigned char *)pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)),
                  *player = pnat_player();
    volatile unsigned char *input = pnat_input;
    unsigned char keep62 = input ? input[0x9062] : 0, keep64 = input ? input[0x9064] : 0;
    if (!active) {
        *PNAT_U8(PNAT_FLIGHT) = 0;
        static const unsigned zero8[] = {0x2f4b750, 0x2f4b788, 0x2f4b720, 0x2f4b794},
                              zero4[] = {0x2f4b758, 0x2f4b728};
        for (unsigned i = 0; i < 4; i++) {
            *(volatile uint64_t *)(X4B(pnat_base, zero8[i])) = 0;
        }
        for (unsigned i = 0; i < 2; i++) {
            *(volatile uint32_t *)(X4B(pnat_base, zero4[i])) = 0;
        }
        if (controller && !*(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT))) {
            pstk_fn.release(controller);
        }
        if (player) {
            pstk_fn.stopped(player);
        }
    } else {
        for (unsigned i = 0; i < 5; i++) {
            ((volatile double *)(X4B(pnat_base, PNAT_TIMERS)))[i] = now + 0.5;
        }
        if (controller) {
            unsigned char authority = pstk_fn.authority(controller);
            if (!*(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT))) {
                pstk_fn.handoff(controller, (char)authority);
            }
        }
        *PNAT_U8(PNAT_FLIGHT) = 1;
        if (player) {
            pstk_fn.started(player);
        }
    }
    if (input) {
        input[0x9062] = keep62;
        input[0x9064] = keep64;
    }
    if (slot >= 2) {
        pstk_slot_frames[slot - 1].flight = active ? 1u : 0u;
        pstk_slot_frames[slot - 1].flight_known = 1;
    } else {
        pstk_flight = active ? 1u : 0u;
        pstk_flight_known = 1;
    }
    if (hud) { /* this client's own slot: its HUD's flight control event (players/slots/pilot_slots.h) */
        phud_edge(slot, active, now);
    }
    InterlockedIncrement64(&pstk_space_replayed);
}
static void pstk_space_replay(unsigned char active, double now) {
    pstk_space_replay_slot(1, active, now);
}
#ifdef X4_RUST_BRIDGE
extern void x4sown_keeps_flight(void); /* perf/sector_owner/moors.rs counts it */
#endif
/* Slot 1 has new controls on the ship it sits in, and X4 made them with the flight control off. Every client got them in the
 * same step: it is off on all then, and comes back with the next edge. Where one PC alone moves slot 1 (`apart`) the others
 * get them some steps later (perf/sector_owner/moors.rs), maybe behind that edge. There what was replayed last stays, on
 * every client, and the new controls get it. */
static void pstk_adopts(int apart) {
    double now = 0;
    if (apart && pstk_flight && pnat_fn.time && pnat_fn.time(&now)) {
        pstk_space_edge(1, 1, now, 0);
#ifdef X4_RUST_BRIDGE
        x4sown_keeps_flight();
#endif
        return;
    }
    *PNAT_U8(PNAT_FLIGHT) = 0;
    pstk_flight = 0;
    pstk_flight_known = 1;
}
