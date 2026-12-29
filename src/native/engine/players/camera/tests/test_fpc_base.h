/* players/camera/fpc_base.h: whose FPC base becomes its seat (synthetic: the players, their ships, the seat function, the seat's
 * own target and X4's copy are substituted; the entry, the trampoline's source bytes and the seat function are checked
 * against the image below). */
static unsigned test_fpcb_copied, test_fpcb_seats, test_fpcb_targets, test_fpcb_p1_lookups;
static void *test_fpcb_copy_of;
static unsigned char test_fpcb_bridge[0x100]; /* a seat's own target (an L bridge): answers every position */
static unsigned char test_fpcb_other_ship[0x800]; /* another ship p1 sits in (docked S/M): answers position != 7 */
static unsigned char test_fpcb_xl_ship[0x800]; /* docked XL ship: ship itself answers 0, target answers 1 */
static int test_fpcb_no_target;
static void *test_fpcb_p1_ship_ans, *test_fpcb_p1_target_ans;
static unsigned char *test_fpcb_p1_seen_parent;
static int test_fpcb_p1_seen_pos;
static void test_fpcb_original(void *fpc) {
    ++test_fpcb_copied;
    test_fpcb_copy_of = fpc;
}
static unsigned char test_fpcb_seat(void *ship, float *out, void *room, const int *position) {
    ++test_fpcb_seats;
    (void)room;
    if (ship == (void *)test_fpcb_bridge) {
        out[0] = 0.0f;
        out[1] = 1.25f;
        out[2] = -2.5f;
        return 1;
    }
    if (ship == (void *)test_fpcb_xl_ship) {
        return 0; /* XL ship itself has no UI anchor; must fall through to bridge seat target */
    }
    if (ship == (void *)test_fpcb_other_ship) {
        if (*position == 7) {
            return 0;
        }
        out[0] = 0.0f;
        out[1] = 0.75f;
        out[2] = -1.25f;
        return 1;
    }
    if (*position == 7) {
        return 0; /* a position without a seat */
    }
    out[0] = 0.0f;
    out[1] = -0.0383f;
    out[2] = -0.1493f; /* the scout's seat: con_uianchor - con_cockpit */
    return 1;
}
static void *test_fpcb_target(const pslot_slot *s) {
    ++test_fpcb_targets;
    (void)s;
    return test_fpcb_no_target ? NULL : (void *)test_fpcb_bridge;
}
static void *test_fpcb_p1_lookup(unsigned char *parent, int position, void **ship_out) {
    ++test_fpcb_p1_lookups;
    test_fpcb_p1_seen_parent = parent;
    test_fpcb_p1_seen_pos = position;
    if (ship_out) {
        *ship_out = test_fpcb_p1_ship_ans;
    }
    return test_fpcb_p1_target_ans;
}
static void test_fpcb_base_is(const unsigned char *fpc, float y, float z) {
    float b[16];
    memcpy(b, fpc + FPCB_BASE, 64);
    assert(b[0] == 0.0f && b[1] == y && b[2] == z && b[3] == 0.0f && b[4] == 1.0f && b[9] == 1.0f &&
           b[14] == 1.0f && b[5] == 0.0f && b[15] == 0.0f);
}
/* The UI's camera asks the head's and a shake's pose (X4's are substituted; the caller's address is given). */
static unsigned test_fpcb_poses;
static void *test_fpcb_pose(void *link, float *out, double time, unsigned char replace) {
    ++test_fpcb_poses;
    assert(time == 12.5 && !replace);
    out[2] -= 0.02f;
    out[4] = 0.99f;
    out[7] = 3.0f;
    return link; /* travel: 2 cm back */
}
static void test_fpc_base_ui(void) {
    static __attribute__((aligned(16))) unsigned char universe[0x400], player[0x7000], camera[0x900],
            other[0x900];
    unsigned char *at = universe, *p = player, *c = camera, *o = other;
    const int none = -5;
    int position = 3, mode = 0, link = 0;
    const fpcb_pose_fn saved[2] = {fpcb_pose_of[0], fpcb_pose_of[1]};
    const int saved_mode = fpcb_mode;
    const LONG saved_seat = fpcb_at_seat;
    unsigned char *const volatile *const saved_universe = fpcb_ui_universe;
    const int *const saved_none = fpcb_ui_none;
    const uintptr_t back[2] = {fpcb_ui_back[0], fpcb_ui_back[1]};
    memset(universe, 0, sizeof(universe));
    memset(player, 0, sizeof(player));
    memset(camera, 0, sizeof(camera));
    memcpy(universe + FPCB_UNIVERSE_PLAYER, &p, 8);
    memcpy(universe + FPCB_UNIVERSE_CAMERA, &c, 8);
    memcpy(universe + FPCB_UNIVERSE_SHOWN, &c, 8);
    memcpy(player + FPCB_POSITION, &position, 4);
    fpcb_pose_of[0] = fpcb_pose_of[1] = test_fpcb_pose;
    fpcb_ui_universe = (unsigned char *const volatile *)&at;
    fpcb_ui_none = &none;
    fpcb_ui_back[0] = 0x1080;
    fpcb_ui_back[1] = 0x2080;
    fpcb_mode = FPCB_ON;
    fpcb_at_seat = 1;
    fpcb_ui_kept = fpcb_ui_now = fpcb_ui_max = 0;
    test_fpcb_poses = 0;
    unsigned expected = 0;
#define TEST_FPCB_UI(which, caller, left_out)                                                             \
    do {                                                                                                  \
        __attribute__((aligned(16))) float out[16] = {0, 0, 0.5f, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0}, \
                                           was[16];                                                       \
        memcpy(was, out, 64);                                                                             \
        assert(fpcb_ui_pose((which), &link, out, 12.5, 0, (caller)) == (void *)&link &&                   \
               test_fpcb_poses == ++expected);                                                            \
        if (left_out)                                                                                     \
            assert(!memcmp(out, was, 64));                                                                \
        else                                                                                              \
            assert(out[2] == 0.5f - 0.02f && out[4] == 0.99f && out[7] == 3.0f);                          \
    } while (0)
    /* Seated: the UI camera's place and turn get no head and no shake; X4's function still ran. */
    TEST_FPCB_UI(0, 0x1080, 1);
    TEST_FPCB_UI(1, 0x1080, 1);
    TEST_FPCB_UI(0, 0x2080, 1);
    TEST_FPCB_UI(1, 0x2080, 1);
    assert(fpcb_ui_kept == 4 && fpcb_ui_now >= 19998 && fpcb_ui_now <= 20002 && fpcb_ui_max == fpcb_ui_now);
    /* Any other caller: X4's pose. */
    TEST_FPCB_UI(0, 0x1081, 0);
    TEST_FPCB_UI(0, 0x107f, 0);
    TEST_FPCB_UI(1, 0x2000, 0);
    TEST_FPCB_UI(1, 0, 0);
    /* An external view, another camera's picture, on foot, X4's own base, observe, off: X4's pose. */
    mode = 1;
    memcpy(camera + FPCB_CAMERA_MODE, &mode, 4);
    TEST_FPCB_UI(0, 0x1080, 0);
    mode = 0;
    memcpy(camera + FPCB_CAMERA_MODE, &mode, 4);
    memcpy(universe + FPCB_UNIVERSE_SHOWN, &o, 8);
    TEST_FPCB_UI(0, 0x1080, 0);
    memcpy(universe + FPCB_UNIVERSE_SHOWN, &c, 8);
    memcpy(player + FPCB_POSITION, &none, 4);
    TEST_FPCB_UI(0, 0x1080, 0);
    memcpy(player + FPCB_POSITION, &position, 4);
    fpcb_at_seat = 0;
    TEST_FPCB_UI(0, 0x1080, 0);
    /* Player 1 on foot, slot k's picture from slot k's seat (a presentation scope): player 1's links stay out. */
    InterlockedExchange(&pres_open, 1);
    TEST_FPCB_UI(0, 0x1080, 1);
    TEST_FPCB_UI(1, 0x2080, 1);
    memcpy(player + FPCB_POSITION, &none, 4); /* slot k on foot as well: X4's pose */
    TEST_FPCB_UI(1, 0x1080, 0);
    memcpy(player + FPCB_POSITION, &position, 4);
    InterlockedExchange(&pres_open, 0);
    fpcb_ui_kept -= 2;
    fpcb_at_seat = 1;
    fpcb_mode = FPCB_OBSERVE;
    TEST_FPCB_UI(0, 0x1080, 0);
    fpcb_mode = FPCB_OFF;
    TEST_FPCB_UI(0, 0x1080, 0);
    fpcb_mode = FPCB_ON;
    at = NULL;
    TEST_FPCB_UI(0, 0x1080, 0);
    at = universe;
    assert(fpcb_ui_kept == 4);
    TEST_FPCB_UI(0, 0x1080, 1);
    assert(fpcb_ui_kept == 5);
#undef TEST_FPCB_UI
    fpcb_pose_of[0] = saved[0];
    fpcb_pose_of[1] = saved[1];
    fpcb_mode = saved_mode;
    fpcb_at_seat = saved_seat;
    fpcb_ui_universe = saved_universe;
    fpcb_ui_none = saved_none;
    fpcb_ui_back[0] = back[0];
    fpcb_ui_back[1] = back[1];
    fpcb_ui_kept = fpcb_ui_now = fpcb_ui_max = 0;
    puts("fpc base, the UI: at player 1's seat the UI's camera gets no head movement and no shake, so the menus keep their size in travel; "
         "any other caller, an external view, on foot, X4's own base and observe get X4's PASS");
}
static void test_fpc_base(void) {
    static __attribute__((aligned(16))) unsigned char p1[0x7000], fpc[0x400], other[0x400], ship[0x800],
            room[0x100], slot2_room[0x100];
    static __attribute__((aligned(16))) unsigned char p2[0x7000], fpc2[0x400], suit[0x800], ship2[0x800],
            room2[0x100];
    static pslot_slot saved_slots[PILOT_SLOTS + 1];
    static pfslot_slot saved_foot[PILOT_SLOTS + 1];
    unsigned char *const saved_p1 = pslot_p1, *const saved_ship = pilot_slots[0].object;
    const int saved_mode = fpcb_mode;
    const fpcb_seat_fn saved_seat = fpcb_seat;
    const fpcb_fn saved_original = fpcb_original_test;
    void *(*const saved_target)(const pslot_slot *) = fpcb_target_of;
    void *(*const saved_p1_lookup)(unsigned char *, int, void **) = fpcb_p1_lookup_of;
    unsigned char *at = fpc, *parent = room, *cockpit = room, *none = NULL;
    int position = 3;
    memcpy(saved_slots, pslots, sizeof(pslots));
    memcpy(saved_foot, pfslots, sizeof(pfslots));
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslots[k].player = NULL;
        pfslots[k].fpc = NULL;
    }
    memset(p1, 0, sizeof(p1));
    memset(fpc, 0x11, sizeof(fpc));
    memset(other, 0x22, sizeof(other));
    memset(ship, 0, sizeof(ship));
    memcpy(p1 + FPCB_MOVEMENT, &at, 8);
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    memcpy(p1 + FPCB_POSITION, &position, 4);
    memcpy(ship + PSLOT_ROOM, &cockpit, 8);
    pslot_p1 = p1;
    pilot_slots[0].object = ship;
    fpcb_seat = test_fpcb_seat;
    fpcb_original_test = test_fpcb_original;
    fpcb_target_of = test_fpcb_target;
    fpcb_p1_lookup_of = test_fpcb_p1_lookup;
    fpcb_calls = fpcb_p1 = fpcb_seated = fpcb_original = fpcb_slots = fpcb_slot_seated = fpcb_slot_target =
            fpcb_kept = 0;
    test_fpcb_copied = test_fpcb_seats = test_fpcb_targets = test_fpcb_p1_lookups = 0;
    test_fpcb_no_target = 0;
    test_fpcb_p1_ship_ans = NULL;
    test_fpcb_p1_target_ans = NULL;
    test_fpcb_p1_seen_parent = NULL;
    test_fpcb_p1_seen_pos = 0;
    /* On: the canonical player's FPC, seated in its ship's cockpit room, gets the seat; X4's copy does not run. */
    fpcb_at_seat = 0;
    fpcb_mode = FPCB_ON;
    fpcb_copy(fpc);
    test_fpcb_base_is(fpc, -0.0383f, -0.1493f);
    assert(fpcb_at_seat == 1);
    assert(!test_fpcb_copied && test_fpcb_seats == 1 && fpcb_seated == 1 && fpcb_p1 == 1 &&
           fpc[FPCB_BASE + 64] == 0x11);
    /* A controller of no player (an NPC's): X4's copy, nothing written. */
    fpcb_copy(other);
    assert(test_fpcb_copied == 1 && test_fpcb_copy_of == other && other[FPCB_BASE] == 0x22 && fpcb_p1 == 1 &&
           !fpcb_slots && fpcb_at_seat == 1);
    /* Seated in the ship itself (no room): the seat too. */
    parent = ship;
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    memset(fpc + FPCB_BASE, 0x11, 64);
    fpcb_copy(fpc);
    assert(fpcb_seated == 2 && test_fpcb_copied == 1);
    /* On foot elsewhere (a station room: no ship ancestor, no target): X4's copy. */
    parent = slot2_room;
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    test_fpcb_p1_ship_ans = NULL;
    test_fpcb_p1_target_ans = NULL;
    fpcb_copy(fpc);
    assert(test_fpcb_copied == 2 && fpcb_seated == 2 && !fpcb_at_seat && test_fpcb_p1_lookups == 1 &&
           test_fpcb_p1_seen_parent == slot2_room && test_fpcb_p1_seen_pos == 3);
    /* A presentation scope holds slot k's room and position on the player: the canonical ones count. */
    pres_parent_saved = room;
    memcpy(&pres_position_saved, &position, 4);
    InterlockedExchange(&pres_open, 1);
    fpcb_copy(fpc);
    assert(fpcb_seated == 3 && test_fpcb_copied == 2 && fpcb_at_seat == 1);
    InterlockedExchange(&pres_open, 0);
    pres_parent_saved = NULL;
    /* L/XL bridge seat of pilot_slots[0].object (ship answers no seat for position 7): resolved via seat target,
     * never X4's local-camera copy. */
    parent = room;
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    position = 7;
    memcpy(p1 + FPCB_POSITION, &position, 4);
    test_fpcb_p1_ship_ans = ship;
    test_fpcb_p1_target_ans = test_fpcb_bridge;
    memset(fpc + FPCB_BASE, 0x11, 64);
    fpcb_copy(fpc);
    test_fpcb_base_is(fpc, 1.25f, -2.5f);
    assert(test_fpcb_copied == 2 && fpcb_seated == 4 && fpcb_at_seat == 1 && test_fpcb_p1_lookups == 2 &&
           test_fpcb_seats == 5 && !test_fpcb_targets);
    /* Seated in pilot_slots[0].object with neither ship nor seat target answering: kept (-1), never local camera,
     * and fpcb_at_seat is 0 (not truthy). */
    test_fpcb_p1_target_ans = NULL;
    memset(fpc + FPCB_BASE, 0x44, 64);
    fpcb_copy(fpc);
    assert(fpc[FPCB_BASE] == 0x44 && fpc[FPCB_BASE + 63] == 0x44 && test_fpcb_copied == 2 && fpcb_seated == 4 &&
           fpcb_kept == 1 && !fpcb_at_seat && test_fpcb_p1_lookups == 3 && test_fpcb_seats == 6);
    /* Repro: player 1 teleported onto a docked XL ship (parent = other bridge room !=
     * pilot_slots[0].object) and sat at its bridge seat -> occ_ship answers 0, seat target answers 1. */
    parent = slot2_room;
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    position = 3;
    memcpy(p1 + FPCB_POSITION, &position, 4);
    test_fpcb_p1_ship_ans = test_fpcb_xl_ship;
    test_fpcb_p1_target_ans = test_fpcb_bridge;
    memset(fpc + FPCB_BASE, 0x55, 64);
    fpcb_copy(fpc);
    test_fpcb_base_is(fpc, 1.25f, -2.5f);
    assert(test_fpcb_copied == 2 && fpcb_seated == 5 && fpcb_at_seat == 1 && test_fpcb_p1_lookups == 4 &&
           test_fpcb_seats == 8);
    /* Same docked XL bridge inside a presentation scope (p1's live parent/position swapped to slot k's):
     * lookup receives canonical (pres_parent_saved, pres_position_saved). */
    {
        unsigned char *swapped_parent = room;
        int swapped_pos = 99;
        memcpy(p1 + FPCB_PARENT, &swapped_parent, 8);
        memcpy(p1 + FPCB_POSITION, &swapped_pos, 4);
        pres_parent_saved = slot2_room;
        pres_position_saved = 5;
        InterlockedExchange(&pres_open, 1);
        memset(fpc + FPCB_BASE, 0x55, 64);
        fpcb_copy(fpc);
        InterlockedExchange(&pres_open, 0);
        pres_parent_saved = NULL;
        test_fpcb_base_is(fpc, 1.25f, -2.5f);
        assert(test_fpcb_p1_seen_parent == slot2_room && test_fpcb_p1_seen_pos == 5 && fpcb_seated == 6 &&
               test_fpcb_copied == 2 && fpcb_at_seat == 1);
        memcpy(p1 + FPCB_PARENT, &parent, 8);
        memcpy(p1 + FPCB_POSITION, &position, 4);
    }
    /* Seated aboard another docked S/M ship (even with pilot_slots[0].object == NULL): occ_ship answers directly. */
    pilot_slots[0].object = NULL;
    test_fpcb_p1_ship_ans = test_fpcb_other_ship;
    test_fpcb_p1_target_ans = NULL;
    memset(fpc + FPCB_BASE, 0x66, 64);
    fpcb_copy(fpc);
    test_fpcb_base_is(fpc, 0.75f, -1.25f);
    assert(test_fpcb_copied == 2 && fpcb_seated == 7 && fpcb_at_seat == 1);
    /* Seated aboard another ship with no anchor on ship or target: kept (-1), never local camera. */
    test_fpcb_p1_ship_ans = test_fpcb_xl_ship;
    test_fpcb_p1_target_ans = NULL;
    memset(fpc + FPCB_BASE, 0x77, 64);
    fpcb_copy(fpc);
    assert(fpc[FPCB_BASE] == 0x77 && fpc[FPCB_BASE + 63] == 0x77 && fpcb_kept == 2 && test_fpcb_copied == 2 &&
           !fpcb_at_seat);
    pilot_slots[0].object = ship;
    test_fpcb_p1_ship_ans = NULL;
    test_fpcb_p1_target_ans = NULL;
    parent = room;
    memcpy(p1 + FPCB_PARENT, &parent, 8);
    position = 3;
    memcpy(p1 + FPCB_POSITION, &position, 4);
    /* Slot 2's player in its suit (a ship without a cockpit room: its seat's room is the suit), its controller made at its
     * first stand-up: 3 Dec, X4 copied each client's own camera into it every tick. Now the seat, X4's copy not run. */
    {
        unsigned char *ctl = fpc2, *up = suit;
        int pos = 3;
        pslot_slot *s = &pslots[2];
        memset(p2, 0, sizeof(p2));
        memset(fpc2, 0x33, sizeof(fpc2));
        memset(suit, 0, sizeof(suit));
        memset(ship2, 0, sizeof(ship2));
        memcpy(p2 + FPCB_MOVEMENT, &ctl, 8);
        memcpy(p2 + FPCB_PARENT, &up, 8);
        memcpy(p2 + FPCB_POSITION, &pos, 4);
        s->player = p2;
        s->ship = suit;
        s->room = suit;
        s->seated = 1;
        s->walking = 0;
        fpcb_copy(fpc2);
        test_fpcb_base_is(fpc2, -0.0383f, -0.1493f);
        assert(test_fpcb_copied == 2 && fpcb_slots == 1 && fpcb_slot_seated == 1 && test_fpcb_seats == 13 &&
               fpc2[FPCB_BASE + 64] == 0x33 && fpc2[FPCB_BASE - 1] == 0x33);
        /* In a ship's cockpit room: the seat of that ship. */
        up = room2;
        memcpy(p2 + FPCB_PARENT, &up, 8);
        memcpy(ship2 + PSLOT_ROOM, &up, 8);
        s->ship = ship2;
        s->room = room2;
        memset(fpc2 + FPCB_BASE, 0x33, 64);
        fpcb_copy(fpc2);
        test_fpcb_base_is(fpc2, -0.0383f, -0.1493f);
        assert(fpcb_slot_seated == 2 && test_fpcb_copied == 2);
        /* Found by the controller its stand-up made while another one is its movement controller. */
        memcpy(p2 + FPCB_MOVEMENT, &none, 8);
        pfslots[2].fpc = fpc2;
        memset(fpc2 + FPCB_BASE, 0x33, 64);
        fpcb_copy(fpc2);
        test_fpcb_base_is(fpc2, -0.0383f, -0.1493f);
        assert(fpcb_slot_seated == 3 && fpcb_slots == 3);
        pfslots[2].fpc = NULL;
        memcpy(p2 + FPCB_MOVEMENT, &ctl, 8);
        /* The ship answers no seat for the position (an L bridge): the seat's own target's. */
        pos = 7;
        memcpy(p2 + FPCB_POSITION, &pos, 4);
        memset(fpc2 + FPCB_BASE, 0x33, 64);
        fpcb_copy(fpc2);
        test_fpcb_base_is(fpc2, 1.25f, -2.5f);
        assert(fpcb_slot_seated == 4 && fpcb_slot_target == 1 && test_fpcb_targets == 1 &&
               test_fpcb_seats == 17 && test_fpcb_copied == 2);
        /* Neither answers: the base stays, X4's copy not run. */
        test_fpcb_no_target = 1;
        memset(fpc2 + FPCB_BASE, 0x33, 64);
        fpcb_copy(fpc2);
        assert(fpc2[FPCB_BASE] == 0x33 && fpc2[FPCB_BASE + 63] == 0x33 && fpcb_kept == 3 &&
               test_fpcb_copied == 2 && fpcb_slot_seated == 4 && test_fpcb_targets == 2);
        test_fpcb_no_target = 0;
        pos = 3;
        memcpy(p2 + FPCB_POSITION, &pos, 4);
        /* Walking, or its parent another room than its seat's: kept, no seat asked. */
        s->walking = 1;
        fpcb_copy(fpc2);
        assert(fpcb_kept == 4 && fpc2[FPCB_BASE] == 0x33 && test_fpcb_seats == 18);
        s->walking = 0;
        up = slot2_room;
        memcpy(p2 + FPCB_PARENT, &up, 8);
        fpcb_copy(fpc2);
        assert(fpcb_kept == 5 && fpc2[FPCB_BASE] == 0x33 && test_fpcb_seats == 18);
        up = room2;
        memcpy(p2 + FPCB_PARENT, &up, 8);
        assert(test_fpcb_copied == 2 && fpcb_slots == 7 && fpcb_p1 == 10);
    }
    /* Observe: counted, X4's copy runs, for the canonical player and a slot alike. */
    position = 3;
    memcpy(p1 + FPCB_POSITION, &position, 4);
    fpcb_mode = FPCB_OBSERVE;
    fpcb_copy(fpc);
    assert(test_fpcb_copied == 3 && fpcb_p1 == 11 && fpcb_seated == 7);
    fpcb_copy(fpc2);
    assert(test_fpcb_copied == 4 && test_fpcb_copy_of == fpc2 && fpcb_slots == 8 && fpcb_slot_seated == 4);
    {
        char row[320];
        assert(fpcb_status(row, sizeof(row)) &&
               strstr(row,
                      " mode=observe calls=20 p1=11 seated=7 original=4 slots=8 slot_seated=4 slot_target=1 kept=5 ") &&
               strstr(row, " ui=0/0/0/0"));
    }
    assert(!fpcb_at_seat);
    /* Arming refuses an unknown mode and a late call. */
    {
        const int installed = fpcb_installed;
        fpcb_installed = 0;
        assert(!fpcb_arm(3));
        const uint64_t issued = stats.issued;
        stats.issued = 5;
        assert(!fpcb_arm(FPCB_ON));
        stats.issued = issued;
        fpcb_installed = installed;
    }
    pslot_p1 = saved_p1;
    pilot_slots[0].object = saved_ship;
    fpcb_mode = saved_mode;
    fpcb_seat = saved_seat;
    fpcb_original_test = saved_original;
    fpcb_target_of = saved_target;
    fpcb_p1_lookup_of = saved_p1_lookup;
    memcpy(pslots, saved_slots, sizeof(pslots));
    memcpy(pfslots, saved_foot, sizeof(pfslots));
    fpcb_calls = fpcb_p1 = fpcb_seated = fpcb_original = fpcb_slots = fpcb_slot_seated = fpcb_slot_target =
            fpcb_kept = 0;
    puts("fpc base: the canonical player's FPC at its seat (cockpit room, the ship, in a presentation scope) gets the seat's "
         "UI anchor and X4's camera copy does not run; a slot's FPC at its seat (its suit, a cockpit room, the controller its "
         "stand-up made) gets its seat's, or its seat's own target's where the ship answers none, and never X4's copy: off "
         "its seat or without a seat it is kept; a controller of no player, the canonical player on foot or without a seat "
         "and observe go to X4's copy; arming refuses another mode and a late call PASS");
    test_fpc_base_ui();
}
/* The live pin on X4 9.00's own image: the copy's bytes, the two instructions the trampoline re-issues (the universe load
 * is rip-relative to VPL_UNIVERSE), its three callers, and the seat function. */
static void test_fpc_base_native_image(const char *path) {
    unsigned char *const m = test_pmath_map(path);
    assert(hash_ok(X4B(m, FPCB_FN), FPCB_SIZE, FPCB_SHA) &&
           !memcmp(X4B(m, FPCB_FN), fpcb_head, sizeof(fpcb_head)));
    {
        static const unsigned char load[3] = {0x48, 0x8b, 0x05};
        int32_t rel;
        assert(!memcmp(X4B(m, FPCB_FN) + 4, load, 3));
        memcpy(&rel, X4B(m, FPCB_FN) + 7, 4);
        assert(X4REL(FPCB_RESUME, rel) == VPL_UNIVERSE && FPCB_FN + 11u == FPCB_RESUME);
    }
    static const uint32_t sites[3] = {0x9fa1dbu, 0xd7ceafu, 0xd813beu};
    for (unsigned i = 0; i < 3; i++) {
        int32_t rel;
        assert(X4B(m, sites[i])[0] == 0xe8);
        memcpy(&rel, X4B(m, sites[i]) + 1, 4);
        assert(X4REL(sites[i] + 5u, rel) == FPCB_FN);
    }
    assert(hash_ok(X4B(m, FPCB_SEAT), FPCB_SEAT_SIZE, FPCB_SEAT_SHA));
    /* With the hook in, the other modules' pins of 0xd83220 (foot slots, walk and seat cameras) still see X4's bytes. */
    {
        unsigned char *const base = pnat_base;
        const int installed = fpcb_installed;
        unsigned char head[5];
        static const unsigned char jump[5] = {0xe9, 0x11, 0x22, 0x33, 0x44};
        memcpy(head, X4B(m, FPCB_FN), 5);
        memcpy(X4B(m, FPCB_FN), jump, 5);
        pnat_base = m;
        fpcb_installed = 1;
        assert(!hash_ok(X4B(m, FPCB_FN), FPCB_SIZE, FPCB_SHA) &&
               fpcb_pin_hash(m, FPCB_FN, FPCB_SIZE, FPCB_SHA));
        assert(fpcb_pin_hash(m, FPCB_SEAT, FPCB_SEAT_SIZE, FPCB_SEAT_SHA) &&
               !fpcb_pin_hash(m, FPCB_FN, FPCB_SIZE, FPCB_SEAT_SHA));
        fpcb_installed = 0;
        assert(!fpcb_pin_hash(m, FPCB_FN, FPCB_SIZE, FPCB_SHA));
        memcpy(X4B(m, FPCB_FN), head, 5);
        pnat_base = base;
        fpcb_installed = installed;
    }
    /* The UI's camera: its two functions and their calls, the two classes' slot 49, their slot 58 (mov al,1 / ret: the UI takes their
     * pose off); the hooks in and out on the image. */
    {
        unsigned char *const base = pnat_base;
        assert(fpcb_ui_pins(m) && !fpcb_ui_installed);
        assert(!memcmp(X4B(m, 0x978637u), "\xff\x90\xd0\x01\x00\x00", 6) &&
               !memcmp(X4B(m, 0x978986u), "\xff\x90\xd0\x01\x00\x00", 6)); /* slot 58 */
        for (unsigned i = 0; i < 2; i++) {
            void *const *const vt = (void *const *)(void *)(X4B(m, fpcb_ui_links[i].vtable));
            assert(vt[FPCB_POSE_SLOT] == (void *)(X4B(m, fpcb_ui_links[i].pose)) &&
                   !memcmp(vt[58], "\xb0\x01\xc3", 3));
        }
        pnat_base = m;
        fpcb_ui_arm();
        assert(fpcb_ui_installed);
        for (unsigned i = 0; i < 2; i++) {
            assert(((void *const *)(void *)(X4B(m, fpcb_ui_links[i].vtable)))[FPCB_POSE_SLOT] ==
                   fpcb_ui_hooks[i]);
        }
        fpcb_ui_restore();
        assert(!fpcb_ui_installed);
        for (unsigned i = 0; i < 2; i++) {
            assert(((void *const *)(void *)(X4B(m, fpcb_ui_links[i].vtable)))[FPCB_POSE_SLOT] ==
                   (void *)(X4B(m, fpcb_ui_links[i].pose)));
        }
        /* one entry that is not X4's: neither stays hooked */
        {
            void **const slot = (void **)(void *)(X4B(m, PWCAM_SHAKE_VTABLE)) + FPCB_POSE_SLOT, *const was =
                                                                                                        *slot;
            *slot = NULL;
            fpcb_ui_arm();
            assert(!fpcb_ui_installed && !*slot &&
                   ((void *const *)(void *)(X4B(m, PWCAM_HEAD_VTABLE)))[FPCB_POSE_SLOT] ==
                           (void *)(X4B(m, FPCB_HEAD_POSE)));
            *slot = was;
        }
        pnat_base = base;
        fpcb_ui_universe = NULL;
        fpcb_ui_none = NULL;
    }
    VirtualFree(m, 0, MEM_RELEASE);
    puts("fpc base native image: the copy's pin and its two first instructions, its three callers, the seat function's pin, the other pins of the copy through the hook, the UI camera's two functions and the two poses it asks, hooked and put back PASS");
}
