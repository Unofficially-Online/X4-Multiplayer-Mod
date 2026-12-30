/* Pilot foot, part: slot 1's states: walking, docked, at a post. */

/* ---- Slot 1's states: walking, docked, at a post ---- */

/* Slot 1 off its seat: X4 skips its PlayerController's update, and slots 2..N update the frame after. */
static int pfoot_walking(void) {
    return pfoot_armed && pfoot_state != PFOOT_SEATED;
}
/* Slot 1 seated somewhere it does not fly from: docked in its seat, or at a secondary post. */
static int pfoot_seated_off_controls(void) {
    return pfoot_state == PFOOT_DOCKED || pfoot_state == PFOOT_POST;
}
/* Slot 1 counts as walking, but sits: a chair that is no post of a ship a player flies (the captain's
 * quarters of a parked ship, a station's room). Read from X4's player, the same on every client. */
static int pfoot_in_chair(void) {
    return pfoot_state == PFOOT_WALKING && pfslot_canon_seated();
}
/* Slot 1 in a seat of any kind: it can get up. */
static int pfoot_sits(void) {
    return pfoot_state == PFOOT_SEATED || pfoot_seated_off_controls() || pfoot_in_chair();
}
static volatile LONG64 pfoot_chair_leaves; /* replayed GET_UPs out of such a chair */
static volatile LONG64 pfoot_posts, pfoot_post_leaves;
static const unsigned char *(*pfoot_post_player_test)(void); /* tests: in place of X4's player */
/* X4's player at a control position of `ship`, a parent within PFOOT_POST_DEPTH: want_pilot 1 the pilot's
 * seat, 0 a secondary post. Simulation state only. */
/* X4's player's control position and the pilot's one; 0 when either cannot be read. */
static int pfoot_position_read(const unsigned char *player, int *position, int *pilot) {
    return player && pnat_base && read_local(player + PFOOT_POSITION, position, 4) &&
           read_local(X4B(pnat_base, PFOOT_PILOT_POSITION), pilot, 4);
}
static int pfoot_aboard_at(const unsigned char *player, const unsigned char *ship, int want_pilot) {
    int position = 0, pilot = 0, none = 0;
    const unsigned char *p = NULL;
    if (!ship || !pfoot_position_read(player, &position, &pilot) ||
        !read_local(X4B(pnat_base, PFOOT_POSITION_NONE), &none, 4)) {
        return 0;
    }
    if (!position || position == none || (position == pilot) != (want_pilot != 0)) {
        return 0;
    }
    if (!read_local(player + 0x70, &p, 8)) {
        return 0;
    }
    for (unsigned d = 0; p && d < PFOOT_POST_DEPTH; d++) {
        if (p == ship) {
            return 1;
        }
        const unsigned char *up = NULL;
        if (!read_local(p + 0x70, &up, 8) || up == p) {
            break;
        }
        p = up;
    }
    return 0;
}
/* X4's player read and at the pilot's control position (neither 0 nor none). */
static int pfoot_in_pilot_seat(const unsigned char *player) {
    int position = 0, pilot = 0, none = 0;
    return pfoot_position_read(player, &position, &pilot) &&
           read_local(X4B(pnat_base, PFOOT_POSITION_NONE), &none, 4) &&
           position && position != none && position == pilot;
}
/* X4's player read and NOT at the pilot's control position (none, or a post): out of the seat. 0 unread:
 * a docked pilot stays docked (a normal dock while seated never turns walking by a failed read). */
static int pfoot_left_pilot_seat(const unsigned char *player) {
    int position = 0, pilot = 0;
    return pfoot_position_read(player, &position, &pilot) && position != pilot;
}
static int pfoot_post_aboard(const unsigned char *player, const unsigned char *ship) {
    return pfoot_aboard_at(player, ship, 0);
}
/* X4's player off the pilot's seat, but still inside `ship`: X4 stood it up without a GET_UP. X4 does so with its own
 * player when their ship changes hands (the owner change 0x44cb00 calls the stand-up 0x716e20): the sale of the ship
 * they sit in. Simulation state, the same on every client. */
static volatile LONG64 pfoot_put_outs;
static int pfoot_put_out(const unsigned char *player, const unsigned char *ship) {
    return ship && pfoot_left_pilot_seat(player) && pveh_ship_around(player) == ship;
}
/* X4's player in something else than `ship`, though nobody stood it up: an X4 script put it there (add_actor_to_room
 * 0xbe9550, for a player a bare connect 0x55b840). Only the stand-up 0x716e20 clears the control position, so a player
 * moved out of the pilot's seat still counts as in it, in a room of another ship: pfoot_script_seat until it changes,
 * that ship's seat is nobody's to adopt. Simulation state, the same on every client. */
static volatile LONG64 pfoot_moved_outs;
static int pfoot_script_seat;
static int pfoot_moved_out(const unsigned char *player, const unsigned char *ship) {
    const unsigned char *up = NULL;
    int position = 0, pilot = 0;
    return ship && pfoot_position_read(player, &position, &pilot) && read_local(player + 0x70, &up, 8) && up &&
           pveh_ship_around(player) != ship;
}
/* Player 1 as a save has them: on foot too where a script put them, though X4 still counts them as in the seat. A load
 * that takes them for the pilot of the ship around them would give them that ship. */
static int pfoot_stands(void) {
    return pfoot_armed && (pfoot_state == PFOOT_WALKING || (pfoot_state == PFOOT_DOCKED && pfoot_script_seat));
}
static const unsigned char *pfoot_post_player(void) {
    return pfoot_post_player_test ? pfoot_post_player_test() : pnat_player();
}
/* A secondary post of another player's ship counts as a post; any other ship's post: it walks. */
static volatile LONG64 pfoot_posts_other;
static int pfoot_post_other(const unsigned char *player) {
    for (unsigned j = 2; j <= pilot_slot_count && j <= PILOT_SLOTS; j++) {
        const pilot_slot *s = &pilot_slots[j - 1];
        if (s->resolved && s->object && !s->dead && pfoot_post_aboard(player, s->object)) {
            return 1;
        }
    }
    return 0;
}
static int pfoot_at_post(const unsigned char *player, const unsigned char *ship) {
    return pfoot_post_aboard(player, ship) || pfoot_post_other(player);
}
/* take+1: a save made at a secondary post of the stock slot's ship, or of a ship another player flies, starts
 * there (pfoot_check's rule). 1 = PFOOT_POST taken. Until 25 Dec only its own ship's: every PC stopped at the
 * take of a game saved while player 1 sat as a guest in another player's ship. */
static int pfoot_post_start(uint64_t tick, const unsigned char *controller, const unsigned char *ship) {
    const unsigned char *player = pfoot_post_player();
    if (!pfoot_armed || controller || !ship || !pfoot_at_post(player, ship)) {
        return 0;
    }
    pfoot_state = PFOOT_POST;
    pfoot_transition_tick = tick;
    pfoot_stage = "post";
    InterlockedIncrement64(&pfoot_posts);
    if (!pfoot_post_aboard(player, ship)) {
        InterlockedIncrement64(&pfoot_posts_other);
    }
    return 1;
}
/* The ship's movement controller is X4's docking or undocking one, which took its PlayerController. */
static volatile LONG64 pfoot_docks;
static int (*pfoot_ship_docks_test)(const unsigned char *ship); /* tests: in place of the read */
static int pfoot_ship_docks(const unsigned char *ship) {
    unsigned char *c = NULL;
    void *vtable = NULL;
    if (pfoot_ship_docks_test) {
        return pfoot_ship_docks_test(ship);
    }
    if (!ship || !pnat_base || !read_local(ship + 0x200, &c, 8) || !c || !read_local(c, &vtable, 8)) {
        return 0;
    }
    return vtable == (void *)(X4B(pnat_base, PFOOT_DOCK_VTABLE)) ||
           vtable == (void *)(X4B(pnat_base, PFOOT_UNDOCK_VTABLE));
}
/* The ship holds X4's undocking controller. It keeps it after the undocking is over: X4's undock routine
 * gives a PlayerController only to the ship of X4's own player. */
static int pfoot_ship_undocks(const unsigned char *ship) {
    unsigned char *c = NULL;
    void *vtable = NULL;
    if (pfoot_ship_docks_test) {
        return 0;
    }
    return ship && pnat_base && read_local(ship + 0x200, &c, 8) && c && read_local(c, &vtable, 8) &&
           vtable == (void *)(X4B(pnat_base, PFOOT_UNDOCK_VTABLE));
}

/* The ship is docked or stored inside a container (station or carrier): no PlayerController yet. */
static int pfoot_ship_docked_seat(const unsigned char *ship) {
    return pfoot_ship_docks(ship) || (!pfoot_ship_docks_test && pveh_ship_inside(ship));
}

/* In the pilot's seat of `ship` while it docks: where X4's fast travel (Shift+D, the undock menu's
 * 'Go to Ship') puts its player, with no PlayerController. */
static int pfoot_docked_seat(const unsigned char *player, const unsigned char *ship) {
    return pfoot_ship_docked_seat(ship) && pfoot_aboard_at(player, ship, 1);
}

/* take+1: a save made in the pilot's seat of a docked ship starts docked; the undocking's PlayerController
 * is adopted later. 1 = PFOOT_DOCKED taken. */
static volatile LONG64 pfoot_docked_starts;
static int pfoot_docked_start(uint64_t tick, const unsigned char *controller, const unsigned char *ship) {
    if (!pfoot_armed || controller || !ship || !pfoot_ship_docked_seat(ship) ||
        !pfoot_aboard_at(pfoot_post_player(), ship, 1)) {
        return 0;
    }
    pfoot_state = PFOOT_DOCKED;
    pfoot_transition_tick = tick;
    pfoot_stage = "docked";
    InterlockedIncrement64(&pfoot_docked_starts);
    return 1;
}

static void pfoot_canonicalize_bank(unsigned char active);
/* take+1: a save made on foot starts walking. X4 loads its player walking, with its FirstPersonController and
 * no PlayerController, the same on every PC. 1 = PFOOT_WALKING taken. So starts one who sits at a post of a ship
 * that no player flies, as while playing (pfoot_at_post). A save made where a script had put the player into another ship's
 * room still has the pilot's position, and X4 loads it: the state that move left (pfoot_moved_out). */
static volatile LONG64 pfoot_walking_starts;
static int pfoot_walking_start(uint64_t tick, const unsigned char *controller, const unsigned char *ship) {
    int position = 0, none = 0;
    const unsigned char *player = pfoot_post_player(), *room = NULL;
    if (pfoot_armed && !controller && player && pnat_base && pfoot_in_pilot_seat(player) &&
        pfoot_moved_out(player, ship)) {
        pfoot_state = PFOOT_DOCKED;
        pfoot_script_seat = 1;
        pfoot_transition_tick = tick;
        pfoot_stage = "moved";
        InterlockedIncrement64(&pfoot_moved_outs);
        return 1;
    }
    if (!pfoot_armed || controller || !ship || !player || !pnat_base ||
        !read_local(player + PFOOT_POSITION, &position, 4) ||
        !read_local(X4B(pnat_base, PFOOT_POSITION_NONE), &none, 4) ||
        (position != none && (!position || pfoot_in_pilot_seat(player) || pfoot_at_post(player, ship))) ||
        !read_local(player + 0x70, &room, 8) || !room) {
        return 0;
    }
    pfoot_state = PFOOT_WALKING;
    pfoot_transition_tick = tick;
    pfoot_stage = "walking";
    if (!pfoot_on) {
        pfoot_canonicalize_bank(0);
    }
    /* A save written while 0x2f4b7e0 was 1 (e.g. a seated slot 2..N host) made Player::Load
     * (0x6fbae5 / 0x6fbb03) set controls-enabled and increment PFOOT_COUNTER for a walking slot 1.
     * Release that spurious +1 once on load (preserving any other open menu hold). */
    if (pfoot_load_enabled) {
        pfoot_load_enabled = 0;
        uint32_t counter_val = 0;
        if (read_local(X4B(pnat_base, PFOOT_COUNTER), &counter_val, 4) && counter_val) {
            *(volatile uint32_t *)X4B(pnat_base, PFOOT_COUNTER) = counter_val - 1u;
        }
        if (pstk_capture_slot < 2) {
            unsigned char enabled_val = 0;
            if (read_local(X4B(pnat_base, PFOOT_CONTROLS_ENABLED), &enabled_val, 1) && enabled_val) {
                *(volatile unsigned char *)X4B(pnat_base, PFOOT_CONTROLS_ENABLED) = 0;
            }
        }
    }
    InterlockedIncrement64(&pfoot_walking_starts);
    return 1;
}
