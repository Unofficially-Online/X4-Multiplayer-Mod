/* Pilot foot slots, part: standing up, its seed and settle poses, a lost ship. */

/* ---- The stand-up's base pose (seed) ---- */

/* X4's first-person controller takes its base pose from the local camera, which for X4's seated player sits
 * at its seat's UI anchor; the stand-up's placement starts from it. Slot k's would start from slot 1's seat.
 * So in slot k's scope, before each placing stand-up, the base pose is slot k's own seat's UI anchor. Counted
 * stand_seed=seeded/unseeded (no target, no anchor, no function: left as is). Simulation state only. */
static volatile LONG64 pfslot_seeded, pfslot_unseeded;
/* native_gate_pfslot_seed: gate.pilot_foot_seed() after gate.pilot_foot_slots, before the first tick. Off:
 * the base pose as X4's first update copied it; nothing is written or counted. Status: stand_seed's fifth
 * field. */
static int pfslot_seed_on;
static int pfslot_seed_arm(void) {
    if (pfslot_seed_on) {
        return 1; /* an identical re-arm (the UI's reload) */
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        return pstk_arm_refuse("late_or_thread");
    }
    if (!pfslot_armed) {
        return pstk_arm_refuse("foot_slots");
    }
    pfslot_seed_on = 1;
    return 1;
}
static void pfslot_seed(pslot_slot *s, unsigned char *fpc) {
    pfslot_pair out = {NULL, NULL};
    int position = 0;
    __attribute__((aligned(16))) float base[16];
    if (!pfslot_seed_on) {
        return;
    }
    if (!pfslot_fn.seat_pose || !fpc) {
        InterlockedIncrement64(&pfslot_unseeded);
        return;
    }
    (void)pfslot_seat_lookup(s, out);
    memcpy(&position, s->player + PFSLOT_POSITION, 4);
    memset(base, 0, sizeof(base));
    base[4] = base[9] = base[14] = 1.0f;
    if (!out[0] || !out[1] || !pfslot_fn.seat_pose(out[0], base, pslot_at(s), &position)) {
        InterlockedIncrement64(&pfslot_unseeded);
        return;
    }
    memcpy(fpc + PFSLOT_FPC_BASE, base, sizeof(base));
    InterlockedIncrement64(&pfslot_seeded);
}
/* The same seed by the player and the room it is under: the Rust build's export (c_kept.h's pfslot_seed);
 * unused in the C build. */
__attribute__((unused)) static void pfslot_seed_player(unsigned char *player, unsigned char *at,
                                                       unsigned char *fpc) {
    pslot_slot s; /* the seed reads only the player and the room it is under (pslot_at) */
    memset(&s, 0, sizeof(s));
    s.player = player;
    s.room = at;
    pfslot_seed(&s, fpc);
}
/* ---- The stand-up's own pose (settle, a stopgap) ---- */

/* X4's seated update glides its own player's controller pose to identity, so its stand-ups start from the
 * base alone. Slot k's controller gets no update while it sits, so a second stand-up started where the first
 * walk ended (on a bridge: outside the hull). STOPGAP, not X4's own path: at each placing stand-up, before
 * the seed, a seated controller gets that glide's end state, identity. Counted stand_seed's third field
 * (settled). Running X4's own update for seated slots would need X4's seat-time preparation at every gate
 * seat. */
static volatile LONG64 pfslot_settled;
/* native_gate_pfslot_settle: gate.pilot_foot_settle() after gate.pilot_foot_slots, before the first tick.
 * Status: stand_seed's fourth field. */
static int pfslot_settle_on;
static int pfslot_settle_arm(void) {
    if (pfslot_settle_on) {
        return 1; /* an identical re-arm (the UI's reload) */
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        return pstk_arm_refuse("late_or_thread");
    }
    if (!pfslot_armed) {
        return pstk_arm_refuse("foot_slots");
    }
    pfslot_settle_on = 1;
    return 1;
}
static void pfslot_settle(unsigned char *fpc) {
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    if (!pfslot_settle_on || !fpc || !fpc[PFSLOT_FPC_SEAT]) {
        return;
    }
    if (!memcmp(fpc + PFSLOT_FPC_OWN, identity, sizeof(identity))) {
        return;
    }
    memcpy(fpc + PFSLOT_FPC_OWN, identity, sizeof(identity));
    InterlockedIncrement64(&pfslot_settled);
}
/* ---- Standing up ---- */

/* Slot k in its scope, its seat's controller gone: the FPC, its first update at the seat, the placement when
 * `place` (*placed as pfslot_place answers), all with this client's first-person flags held; then the control
 * position none, the seat flag 0, first person on and slot k's walking bank. Without `place` the caller puts
 * P_k where X4 puts its own player (players/slots/pilot_teleport.h, the board). */
static int pfslot_stand(unsigned k, double now, int place, int *placed) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    int fault = 0;
    volatile unsigned char *requested = X4B(pnat_base, PFOOT_FP_REQUESTED);
    volatile uint32_t *share = (volatile uint32_t *)(X4B(pnat_base, PFOOT_COUNTER));
    unsigned char was_requested = *requested;
    uint32_t was_share = *share;
    unsigned char *fpc = NULL;
    int at = 0;
    __attribute__((aligned(16))) float pose[16];
    *requested = 1;
    *share = 0;
    __try {
        pfslot_fn.make_fpc(s->player);
        fpc = pfslot_fpc_of(s->player);
        if (fpc) {
            vsc_fpc_rescene(fpc); /* a character made in an earlier walk: into this sector's scene */
            if (!fpc[PFSLOT_FPC_READY]) {
                pfslot_fn.pose(fpc, pose, now, 1);
            }
            if (place && fpc[PFSLOT_FPC_READY]) { /* without its first update it is refused below, where P_k sits */
                pfslot_settle(fpc);
                pfslot_seed(s, fpc);
                at = pfslot_place(s);
            } /* X4's seated FPC: own pose, base */
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    *requested = was_requested;
    *share = was_share;
    if (fault) {
        return pfslot_fail("slot_stand_fault");
    }
    if (!fpc) {
        return pfslot_refuse("slot_fpc");
    }
    if (!fpc[PFSLOT_FPC_READY]) {
        return pfslot_refuse("slot_fpc_first_update");
    }
    {
        int none = *(volatile int *)(X4B(pnat_base, PFSLOT_POSITION_NONE));
        memcpy(s->player + PFSLOT_POSITION, &none, 4);
    }
    /* Standing clears the player's controlled-object entry even on paths without Controllable::ReleaseControl
     * (docked stand-up and spacesuit boarding), so a walking player never falsely claims ship.controlled. */
    if (pslot_vector_on && s->post < PSLOT_VEC_MAX - 1) {
        s->vector[s->post] = NULL;
    }
    fpc[PFSLOT_FPC_SEAT] = 0;
    s->player[PFOOT_PLAYER_FLAG] = 1;
    pfslot_bank_start(1); /* the live bank is slot k's in this scope */
    f->fpc = fpc;
    f->walking = 1;
    s->walking = 1;
    f->stood_tick = stats.issued;
    InterlockedIncrement64(&f->stood);
    if (placed) {
        *placed = at;
    }
    return 1;
}
static volatile LONG64 pfslot_walk_keys,
        pfslot_seat_clicks; /* the key while walking (nothing), seat clicks */
#ifdef X4_RUST_BRIDGE
extern uint32_t x4perf_satt_mode(void); /* sector loading: 2 on */
#else
static uint32_t x4perf_satt_mode(void);
#endif
static int pfslot_rise(unsigned k, double now);
/* Slot k's replayed GET_UP in its scope. While it walks the key does nothing, as for X4's own player; a seat
 * click (value) sits it down. Seated, X4's own checks, then the release and the stand-up. */
static int pfslot_get_up(unsigned k, double now, uint32_t value) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    pfslot_slot *f = s ? &pfslots[k] : NULL;
    if (!s || !pfslot_armed || pstk_scope_slot != k || !pslot_frame_thread()) {
        return pfslot_fail("slot_scope");
    }
    if (value && (value & 0xffu) != PFOOT_SEAT_CLICK) {
        return pfslot_fail("slot_getup_value");
    }
    InterlockedIncrement64(&f->getups);
    if (value) { /* a seat click; above the low byte the seat's control position plus one (0: the pilot's), or
                  * the pilot's seat as told */
        InterlockedIncrement64(&pfslot_seat_clicks);
        if (f->walking) {
            const uint32_t seat = value >> 8;
            const int told = seat > PFOOT_SEAT_TOLD && seat - PFOOT_SEAT_TOLD <= 3u
                                     ? (int)(seat - PFOOT_SEAT_TOLD)
                                     : 0;
            if (!told && seat >= PFOOT_SEAT_ABOARD && seat < 2u * PFOOT_SEAT_ABOARD) {
                const int named = (int)(seat - PFOOT_SEAT_ABOARD);
                return pfslot_sit_down_at(k, named ? named - 1 : 0, PFOOT_TOLD_ABOARD);
            }
            /* Sector loading on: this click means the slot's own ship (another one's goes as an event, ui_compslot),
             * whatever room this PC has it in. */
            if (x4perf_satt_mode() == 2u && pfslot_ship_here(k)) {
                pfbody_walk_home(k, 1);
            }
            return pfslot_sit_down_at(k, seat && !told ? (int)seat - 1 : 0, told);
        }
        InterlockedIncrement64(&f->ignored);
        return 1;
    }
    if (f->walking) {
        InterlockedIncrement64(&f->ignored);
        InterlockedIncrement64(&pfslot_walk_keys);
        return 1;
    } /* as X4's own player: nothing */
    if (!s->seated || (!s->controller && !s->docked) || pilot_slots[k - 1].dead) {
        InterlockedIncrement64(&f->ignored);
        return 1;
    }
    unsigned char may = 0;
    int fault = 0;
    /* As X4's GetUpEvent handler asks: the conversation manager allows slot k, then may it stand up. */
    if (cvo_blocks_stand(k)) {
        InterlockedIncrement64(&f->kept);
        return 1;
    }
    __try {
        may = pfslot_fn.may_stand(s->player);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        return pfslot_fail("slot_may_stand_fault");
    }
    if (!may) {
        InterlockedIncrement64(&f->kept);
        return 1;
    }
    return pfslot_rise(k, now);
}
/* The seated slot k out of its seat, in its scope, nothing asked: its key (pfslot_get_up), or its ship changed hands
 * (owner.h). */
static int pfslot_rise(unsigned k, double now) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    int fault = 0;
    /* The seat's controller released in this scope, as pslot_release does at stop+1. A docked seat has
     * none. */
    const int from_dock = s->docked && !s->controller;
    if (!from_dock) {
        void **vtable = NULL, *release = NULL;
        if (!read_local(s->ship, &vtable, 8) || !vtable || !read_local(vtable + PSLOT_RELEASE, &release, 8) ||
            release != (void *)pslot_fn.release) {
            return pfslot_fail("slot_release_vtable");
        }
        if (InterlockedCompareExchangePointer((void *volatile *)s->controller, X4B(pnat_base, PSLOT_VTABLE),
                                              &s->vt.slots[0]) != (void *)&s->vt.slots[0]) {
            return pfslot_fail("slot_controller_vtable");
        }
        ++pslot_own_release;
        __try {
            ((void (*)(void *))release)(s->ship);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        --pslot_own_release;
        s->controller = NULL;
        if (fault) {
            return pfslot_fail("slot_release_fault");
        }
    }
    if (!s->aboard) { /* another ship's post: its NPC pilot is none of this slot's */
        phelm_stand(k); /* X4's signal to the ship's NPC pilot: back to its chair */
        if (phelm_failed) {
            return 0;
        }
    }
    int placed = 0;
    if (!pfslot_stand(k, now, 1, &placed)) {
        return 0;
    }
    const int from_post = from_dock && s->at_post;
    if (from_dock) {
        s->docked = 0;
        InterlockedIncrement64(from_post ? &pfslot_post_getups : &pfslot_dock_getups);
        s->at_post = 0;
        s->aboard = NULL;
    }
    if (!from_post) { /* in a dock, too: X4's own stand-up tells it wherever the ship is */
        pvehk_control(k, 0); /* MD: its player left the ship's controls */
    }
    InterlockedIncrement64(placed ? &f->placed : &f->unplaced);
    if (placed == 2) {
        InterlockedIncrement64(&f->tagged);
    }
    return 1;
}

/* ---- A walker's ship lost ---- */

/* The death module (players/slots/pilot_death.h): slot k's ship went while it walked. The walk ends where it
 * is, as a sit-down leaves P_k but without a take: there is no ship. The next seat (a respawn) starts from
 * there. */
static void pfslot_lose(unsigned k) {
    pfslot_slot *f = k >= 2 && k <= PILOT_SLOTS ? &pfslots[k] : NULL;
    if (!f || !pfslot_armed || !f->walking) {
        return;
    }
    if (f->fpc) {
        f->fpc[PFSLOT_FPC_SEAT] = 1;
    }
    if (pslots[k].player) {
        pslots[k].player[PFOOT_PLAYER_FLAG] = 0;
    }
    memset(f->bank, 0, sizeof(f->bank)); /* outside any scope the store is slot k's bank */
    f->walking = 0;
    InterlockedIncrement64(&f->lost);
}
