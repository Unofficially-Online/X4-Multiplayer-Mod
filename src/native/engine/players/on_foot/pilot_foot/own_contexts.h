/* Pilot foot, part: K1: this client's input contexts follow its own slot. */

/* ---- K1: this client's input contexts follow its own slot ---- */

/* The input contexts are one set per process, and X4 asks about its own player, slot 1. A SPACE edge of
 * another slot's stand-up or sit-down is not recorded as this client's own, and every live pass puts both
 * context sets back to what this client's own slot wants, through X4's own request and withdraw. */
static void *
vpl_slot_controller(unsigned k); /* players/slots/pilot_slots.h: slot k's PlayerController while seated */
static void (*pfoot_fp_refresh)(char); /* d81d20, or a test's */
/* Who made an edge: inside another slot's scope that slot; outside every scope, who holds controls now. */
static int
        pfoot_k1_held; /* a foreign SPACE edge was not recorded (+1 off, -1 on): nor the edge answering it */
static volatile LONG64 pfoot_k1_ignored, pfoot_k1_fixed, pfoot_k1_enabled, pfoot_k1_turned;
static int pfslot_armed; /* players/on_foot/pilot_foot_slots.h */
static unsigned pstk_scope_slot; /* players/input/pilot_stock.h: the slot whose scope is open, 0 none */
/* K1 applies: this client captures a slot; for slot 1 only once slots can walk. */
static int pfoot_k1(void) {
    return pfoot_armed && pstk_capturing && pstk_capture_slot >= 1 && pstk_capture_slot <= PILOT_SLOTS &&
           (pstk_capture_slot >= 2 || pfslot_armed);
}
/* This client's own slot holds its ship's controls: slot k seated or dead; slot 1 its PlayerController. */
static int pfoot_own_seated(void) {
    unsigned k = pstk_capture_slot;
    if (k == 1) {
        return pnat_controller != NULL;
    }
    if (k < 2 || k > PILOT_SLOTS) {
        return 0;
    }
    return pilot_slots[k - 1].dead || vpl_slot_controller(k) != NULL;
}
/* This client's own slot k (2..N) walks: players/on_foot/pilot_foot_slots.h. */
static int pfoot_own_walking(void);
static int pfslot_own_walking(void);
/* pstk_space's refresh answer on this client (X4's: the canonical player has a controller). */
static char pfoot_refresh_answer(char canonical) {
    return pfoot_k1() && pstk_capture_slot >= 2 ? (char)pfoot_own_seated() : canonical;
}
static volatile LONG64 pfoot_k1_unlocked;
static int pfoot_canon_lock(void) {
    unsigned char *universe = NULL, *player = NULL, lock = 0;
    if (pstk_scope_slot || !pnat_base) {
        return 0;
    }
    return read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) && universe &&
           read_local(universe + 0x230, &player, 8) && player &&
           read_local(player + PFOOT_EJECT_LOCK, &lock, 1) && lock;
}
/* The menus, the map and the locks of this client's own that hold the controls: X4's count, without the canonical
 * player's eject on a client of slot 2..N (pfoot_canon_lock). */
static uint32_t pfoot_own_holds(void) {
    const uint32_t share = *(volatile uint32_t *)(X4B(pnat_base, 0x2f4b7e4u));
    return share && pstk_capture_slot >= 2 && pfoot_canon_lock() ? share - 1u : share;
}
/* This client's own slot flies its ship by hand: it holds its controls, and nothing of this client's holds them back. */
static int pfoot_own_flies(void) {
    return pfoot_own_seated() && !pfoot_own_holds();
}
/* A SPACE edge on this client that is not to be recorded as its slot's (1), or one that is (0). */
static int pfoot_space_foreign(unsigned char active) {
    if (!pfoot_k1()) {
        return 0;
    }
    const unsigned own = pstk_capture_slot, scope = pstk_scope_slot;
    int foreign = 0;
    /* The answer to an edge that was not recorded. */
    if (active ? pfoot_k1_held > 0 : pfoot_k1_held < 0) {
        pfoot_k1_held = 0;
        InterlockedIncrement64(&pfoot_k1_ignored);
        return 1;
    }
    if (scope && scope != own) {
        foreign = 1; /* another slot's stand-up or sit-down, replayed in its scope */
    } else {
        /* The edge of another slot's change arrives outside every scope: who holds controls now tells. */
        const uint32_t share = pfoot_own_holds();
        const int holds = own >= 2 ? pfoot_own_seated()
                                   : (pnat_fn.controller &&
                                      pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)) != NULL);
        /* Whatever clears the enabled byte outside a scope is X4 acting for its own player: client 1 only. */
        if (!active) {
            foreign = holds && !share &&
                      (own >= 2 || *(volatile unsigned char *)(X4B(pnat_base, PFOOT_CONTROLS_ENABLED)));
        } else {
            /* X4 asks for the contexts (0xd9cc30) only while nothing holds the controls back: under this client's own
             * open map or menu the edge comes of another slot's seat, taken in that slot's scope. */
            foreign = !scope && (!holds || share);
        }
    }
    if (foreign) {
        pfoot_k1_held = active ? -1 : 1;
        InterlockedIncrement64(&pfoot_k1_ignored);
        return 1;
    }
    pfoot_k1_held = 0;
    return 0; /* a menu, the map, a lock, its own stand-up or seat: this client's own, recorded */
}
/* A run of unclaimed first-person holds on this client. Keep cumulative counters across arms. */
static struct {
    int menus, active, due;
    uint64_t reported;
    unsigned run, left; /* left: the holds of the last run that nobody claimed */
    int seat, held;     /* player 1's seat (PFOOT_SEAT_*), and whether X4's count holds one for it */
    volatile LONG64 episodes, passes, calls, unseated, kept, bare;
} pfoot_recovery = {.menus = -1};
#define pfoot_k1_unseated pfoot_recovery.unseated
#define pfoot_lua_menus pfoot_recovery.menus
#define pfoot_lua_menus_tick pfoot_recovery.reported
#define pfoot_stale_run pfoot_recovery.run
#define pfoot_stale_on pfoot_recovery.active
#define pfoot_stale_left pfoot_recovery.left
#define pfoot_stale_kept pfoot_recovery.kept
#define pfoot_seat_kind pfoot_recovery.seat
#define pfoot_seat_in pfoot_recovery.held
#define pfoot_seat_bare pfoot_recovery.bare
#define pfoot_unstuck_due pfoot_recovery.due
#define pfoot_stale_episodes pfoot_recovery.episodes
#define pfoot_stale_passes pfoot_recovery.passes
#define pfoot_unstuck_calls pfoot_recovery.calls
