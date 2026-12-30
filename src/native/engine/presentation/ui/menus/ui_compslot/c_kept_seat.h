/* UI compslot, part kept in C in both builds: the pilot's seat at the first click, on every PC alike.
 * X4's click on the seat of the ship's NPC pilot seats nobody: it tells the pilot to leave, and the next click finds
 * the seat free. The pilot takes the seat whenever the player gets up or goes out, so the first click behind that
 * never seated. Here the first click does both: the pilot is told to leave and the player sits, in the same step
 * (counted: helm_first= in the PILOT_INPUTS row). A pilot under a critical order refuses, as in X4.
 * With sector loading on the pilot walks on each PC by itself, so the same click can find the seat free on one PC
 * and refused on the other. So the PC of the player who clicks says what it found, in the click's own event, and
 * every PC goes by that. With sector loading off nothing is said and each PC asks its own world, which is the same
 * everywhere. */

static int cvo_talk_local(void); /* sector loading is on (presentation/ui/replay/conversation_owner) */

/* `position` is X4's pilot position. */
static int uics_seat_pilots(int position) {
    int pilot = uics_pilot_position_test;
    return (pilot || read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), &pilot, sizeof(pilot))) && pilot &&
           position == pilot;
}
/* The pilot's seat (position 0, or X4's pilot position) in this PC's world: PHELM_FREE, _TAKEN, _REFUSES; 0 nothing
 * to say: sector loading off, another seat, or not readable. */
static int uics_seat_ask(int position, unsigned char *ship, unsigned char *room) {
    if (!cvo_talk_local() || !ship || (position && !uics_seat_pilots(position))) {
        return 0;
    }
    return phelm_ask(ship, room);
}
/* A slot 2..N's click on a seat of its own ship, or (carried) of the ship that carries it: what goes above the low
 * byte of its GET_UP. */
static uint32_t uics_seat_word(int position, int carried) {
    const unsigned k = pstk_capture_slot;
    if (carried) {
        return PFOOT_SEAT_ABOARD + (position ? (uint32_t)position + 1u : 0u);
    }
    const int told = k >= 2 && k <= PILOT_SLOTS ? uics_seat_ask(position, pslots[k].ship, pslots[k].room) : 0;
    if (told) {
        return PFOOT_SEAT_TOLD + (uint32_t)told;
    }
    return position ? (uint32_t)position + 1u : 0u;
}

/* ---- Player 1: X4's own click, carried out on every PC ---- */

/* the action's number in its menu: below this, what was found in the two bits above */
#define UICS_SEAT_ACTIONS 64u
static int uics_seat_told, uics_seat_here; /* the click being carried out: as told, and in this PC's world */
static unsigned char *uics_seat_at; /* the ship or room it is made in */
static int uics_seat_sat_test; /* tests: player 1 sits at the controls, 1; -1 it does not; 0 X4's player */
static unsigned char *uics_seat_hidden; /* the action whose seat type is hidden, and that type */
static int uics_seat_type;

/* The clicking PC, at the capture: the event's action byte with what it found. 256, which no event carries (the
 * click is refused), when the number leaves no room. */
static unsigned uics_seat_tell(uint32_t klass, unsigned action, const unsigned char *component) {
    if (klass != UICS_CLASS_CONTROL || !cvo_talk_local()) {
        return action;
    }
    if (action >= UICS_SEAT_ACTIONS || !component) {
        return 256u;
    }
    unsigned char *seat = (unsigned char *)component;
    return action | (unsigned)uics_seat_ask(uics_seen_position, pfslot_ship_of(seat), seat) << 6;
}
/* Every PC, at the apply: the action's number out of that byte. */
static unsigned uics_seat_heard(uint32_t klass, unsigned action, unsigned char *component) {
    uics_seat_told = 0;
    uics_seat_here = 0;
    uics_seat_at = klass == UICS_CLASS_CONTROL ? component : NULL;
    if (klass != UICS_CLASS_CONTROL || !cvo_talk_local()) {
        return action;
    }
    uics_seat_told = (int)(action / UICS_SEAT_ACTIONS);
    if (uics_seat_told) {
        uics_seat_here = component ? phelm_ask(pfslot_ship_of(component), component) : 0;
        InterlockedIncrement64(&phelm_told);
        if (uics_seat_told != uics_seat_here) {
            InterlockedIncrement64(&phelm_apart);
        }
    }
    return action % UICS_SEAT_ACTIONS;
}
/* Player 1 sits at a pilot's seat already: the second click of a pair in quick succession. */
static int uics_seat_sat(void) {
    const unsigned char *const player = uics_seat_sat_test ? NULL : pnat_player();
    int position = 0;
    return uics_seat_sat_test > 0 ||
           (player && read_local(player + PFSLOT_POSITION, &position, 4) && uics_seat_pilots(position));
}
/* What this PC does with it: X4's click for another seat, a free one, and a pilot who refuses here as told. Else the
 * player sits: where the pilot is in the seat, after X4's click has told it to leave. Told that it refuses, and here
 * it does not: the player stays on foot. */
static int uics_seat_way(void) {
    unsigned char *const at = uics_seat_at;
    const int told = uics_seat_told;
    int here = uics_seat_here;
    uics_seat_told = 0;
    uics_seat_at = NULL;
    if (!told) {
        here = at && uics_seat_pilots(uics_seen_position) ? phelm_ask(pfslot_ship_of(at), at) : 0;
    }
    const int seat = told ? told : here;
    if (!seat || (here == PHELM_TAKEN && uics_seat_sat())) {
        return UICS_SEAT_CLICK; /* sat down already, the pilot still on his way out: he is told once more, no more */
    }
    if (seat == PHELM_REFUSES) {
        return here == PHELM_REFUSES ? UICS_SEAT_CLICK : 0;
    }
    if (seat == PHELM_TAKEN) {
        InterlockedIncrement64(&phelms[1].first);
    }
    return here == PHELM_FREE    ? UICS_SEAT_CLICK
           : here == PHELM_TAKEN ? UICS_SEAT_CLICK | UICS_SEAT_HIDDEN
                                 : UICS_SEAT_HIDDEN;
}
/* X4's click looks for the occupant by the action's seat type and seats the player by its control position. With a
 * type nobody has it finds nobody. The position stays, so the seat is the same one. */
static int uics_seat_hide(unsigned char *action) {
    const int nobody = 0x7fffffff;
    if (!action || !read_local(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, &uics_seat_type, 4)) {
        return 0;
    }
    uics_seat_hidden = action;
    memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, &nobody, 4);
    return 1;
}
/* After the call, and again after a fault from it. */
static void uics_seat_unhide(void) {
    unsigned char *const action = uics_seat_hidden;
    uics_seat_hidden = NULL;
    if (action) {
        memcpy(action + X4_OFF_CONTROL_POSITION_ACTION_POSITION_TYPE, &uics_seat_type, 4);
    }
}

/* ---- Slots 2..N: a seat in another ship than the slot's own ----
 * A walker's own PC moves it from room to room. With sector loading on its Move, and so that step, runs only on the PCs
 * that have it in their world, so the others still have it where they last knew it. The seat click in the stock record
 * names a position, not a ship: it means the slot's own ship on every PC (pilot_foot_slots, pfslot_get_up). A click in
 * another ship goes as an event that names that ship, and every PC puts the slot there first. */

/* the event's name: the seat's control position */
#define UICS_WALKED_BYTES 4u
/* the clicks carried out, the walkers brought to the ship first, those that could not be */
static volatile LONG64 uics_walked_seats, uics_walked_moved, uics_walked_lost;
static uint64_t uics_walked_tick; /* the last click's tick, plus one */

/* This client's slot clicks a seat: 1 it went as that event, -1 refused, 0 its own ship's or sector loading off.
 * carried: a seat of the ship that carries its own. */
static int uics_seat_walked(int position, int fallback, int carried) {
    const unsigned k = pstk_capture_slot;
    unsigned char *const ship = !cvo_talk_local() || k < 2 || k > PILOT_SLOTS ? NULL
                                : carried                                     ? pfslot_carrier(k)
                                                                              : pfslot_ship_here(k);
    uint64_t id = 0;
    if (!ship) {
        return 0;
    }
    if ((fallback && uics_walked_tick == stats.issued + 1u) || !read_local(ship + 8, &id, 8) || !id) {
        return -1; /* X4's own click of this step comes first */
    }
    unsigned char data[UIREP_REF + 1 + 4 + 1 + UICS_WALKED_BYTES];
    unsigned n = UIREP_REF;
    uirep_put_ref(data, id);
    data[n++] = 0;
    for (unsigned i = 0; i < 4; i++) {
        data[n++] = (unsigned char)(UICS_CLASS_CONTROL >> (8 * i));
    }
    data[n++] = UICS_WALKED_BYTES;
    memcpy(data + n, &position, UICS_WALKED_BYTES);
    if (!uirep_push(UICS_OP, data, n + UICS_WALKED_BYTES)) {
        return -1;
    }
    uics_walked_tick = stats.issued + 1u;
    return 1;
}
/* Every PC, at the apply in slot k's scope: the slot into that ship if this PC has it elsewhere, then its sit-down.
 * 0 the sit-down failed. */
static int uics_seat_walked_run(unsigned k, unsigned char *ship, const char *name, unsigned length) {
    unsigned char *room = NULL;
    int position = 0;
    if (length != UICS_WALKED_BYTES || pstk_scope_slot != k || !pfslot_walking_fpc(k)) {
        InterlockedIncrement64(&uics_stale); /* it sits by now, or is gone */
        return 1;
    }
    memcpy(&position, name, sizeof(position));
    InterlockedIncrement64(&uics_walked_seats);
    const int own = ship == pslots[k].ship;
    if (own) { /* its own by now */
        pfbody_walk_home(k, 1);
    } else if (pfslot_ship_aboard(k) != ship) {
        if (!read_local(ship + PSLOT_ROOM, &room, 8) || !room || !pfbody_walk_to(k, room)) {
            InterlockedIncrement64(&uics_walked_lost);
            InterlockedIncrement64(&uics_stale);
            return 1;
        }
        InterlockedIncrement64(&uics_walked_moved);
    }
    InterlockedIncrement64(&uics_applied);
    return pfslot_sit_down_at(k, position, own ? 0 : PFOOT_TOLD_ABOARD);
}
/* Test scripts only (gate.ui_compslot_walk_back): slot k, on foot in another ship, back into its own ship's cockpit on
 * this PC alone, as a PC has it that did not run the steps of its walk. 1 put back, 0 not in another ship. */
static int uics_seat_walk_back(unsigned k) {
    if (!cvo_talk_local() || k < 2 || k > PILOT_SLOTS || pstk_scope_slot || !pfslot_ship_here(k) ||
        !pslot_enter(k)) {
        return 0;
    }
    pfbody_walk_home(k, 1);
    return pslot_leave(k);
}
/* The status row's part of it: 0 carried out, 1 brought first, 2 lost. */
static long long uics_walked_count(int which) {
    return which == 0 ? uics_walked_seats : which == 1 ? uics_walked_moved : uics_walked_lost;
}
