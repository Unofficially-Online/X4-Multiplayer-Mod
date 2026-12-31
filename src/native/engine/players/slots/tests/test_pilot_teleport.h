/* players/slots/pilot_teleport.h, synthetic (X4's handler, its 55d2a0, the camera setter, the room's own answer and the bodies'
 * 3d8420 are stood in for; the move itself is checked live: the live-check recipe in the commit). On the three-slot fixtures
 * of test_pilot_slots (client 3): slots 2 and 3 walk out of two fighters docked under a war transport; X4 moves each to the
 * transport's bridge in its own scope (no ConnectTo, no camera, the room notices and the teleport event for MD), both in
 * one tick; slot 1 and every case that is not a walking slot's go to X4 or are held; the fail-safe names X4's connect and
 * its camera (stop 222, also from a failed leave), the leave's check is named, and the restore gives this client its camera
 * back and takes P_k off with X4's call, or keeps it where X4 put it; the pins on X4 9.00 in test_pilot_teleport_image. */
static __attribute__((aligned(16))) unsigned char test_ptele_bridge[0x400], test_ptele_carrier[0x400],
        test_ptele_dock[0x400], test_ptele_fpc[2][0x3c0], test_ptele_kids[0x20], test_ptele_camera[0x40],
        test_ptele_own_camera[0x40];
static void *test_ptele_bridge_vt[600], *test_ptele_carrier_vt[600], *test_ptele_dock_vt[600];
static void *test_ptele_bucket[4], *test_ptele_listed[2];
static unsigned char test_ptele_bridge_is(void *self, int cls) {
    (void)self;
    return cls == 0x54 || cls == 0x19 || cls == 0x10;
}
static int test_ptele_carrier_station; /* it is a station: what can be controlled, but no ship */
static unsigned char test_ptele_carrier_is(void *self, int cls) {
    (void)self;
    return cls == 0x49 || cls == 0x70 || (cls == 0x75 && !test_ptele_carrier_station) || cls == 0x6f;
}
static unsigned char test_ptele_dock_is(void *self, int cls) {
    (void)self;
    return cls == 0x54;
}
static unsigned char test_ptele_ship_is(void *self, int cls) {
    (void)self;
    return cls == 0x49 || cls == 0x70 || cls == 0x75;
}
typedef struct {
    void *self, *target, *room, *place, *singleton, *parent;
    double time;
    unsigned char a, b, c;
    unsigned scope;
} test_ptele_call;
static test_ptele_call test_ptele_x4_calls[8], test_ptele_room_calls[8];
static unsigned test_ptele_x4_count, test_ptele_room_count;
static void test_ptele_x4(void *self, void *target, double time, void *room, void *place,
                          unsigned char control, unsigned char posted, unsigned char bare) {
    assert(test_ptele_x4_count < 8);
    void *parent = NULL;
    memcpy(&parent, (unsigned char *)self + 0x70, 8);
    test_ptele_x4_calls[test_ptele_x4_count++] =
            (test_ptele_call){self, target,  room,   place, test_pslot_singleton(), parent,
                              time, control, posted, bare,  pstk_scope_slot};
}
static void test_ptele_room(void *self, void *target, double time, void *room, void *extra, unsigned char a,
                            unsigned char b) {
    assert(test_ptele_room_count < 8);
    void *parent = NULL;
    memcpy(&parent, (unsigned char *)self + 0x70, 8);
    test_ptele_room_calls[test_ptele_room_count++] = (test_ptele_call){
            self, target, room, extra, test_pslot_singleton(), parent, time, a, b, 0, pstk_scope_slot};
}
typedef struct {
    void *player;
    unsigned vtable;
    uint64_t first, second;
    unsigned char flag;
    unsigned scope;
} test_ptele_post;
static test_ptele_post test_ptele_posts[16];
static unsigned test_ptele_post_count;
static void test_ptele_event(void *player, unsigned vtable, uint64_t first, uint64_t second) {
    assert(test_ptele_post_count < 16);
    test_ptele_posts[test_ptele_post_count++] =
            (test_ptele_post){player, vtable, first, second, pvehk_event_test_flag, pstk_scope_slot};
    pvehk_event_test_flag = 0xee;
}
static unsigned test_ptele_set_cameras;
static void test_ptele_set_camera(void *camera) {
    ++test_ptele_set_cameras;
    memcpy(test_pnat_universe + PFBODY_CAMERAS, &camera, 8);
}
static unsigned char test_ptele_room_answer = 1;
static unsigned char test_ptele_room_ok(void *room) {
    (void)room;
    return test_ptele_room_answer;
}
/* X4 holds `child` in `parent`'s child table (one bucket), or nothing when child is NULL. */
static void test_ptele_list(unsigned char *parent, void *child) {
    void *kids = test_ptele_kids, *b = test_ptele_bucket, *e = (unsigned char *)test_ptele_bucket + 0x20;
    memset(test_ptele_kids, 0, sizeof(test_ptele_kids));
    memset(test_ptele_bucket, 0, sizeof(test_ptele_bucket));
    test_ptele_listed[0] = child;
    test_ptele_bucket[0] = &test_ptele_listed[0];
    test_ptele_bucket[1] = child ? (void *)&test_ptele_listed[1] : (void *)&test_ptele_listed[0];
    memcpy(test_ptele_kids + 8, &b, 8);
    memcpy(test_ptele_kids + 0x10, &e, 8);
    memcpy(parent + PSLOT_KIDS_TABLE, &kids, 8);
}
/* The bodies' 3d8420 for the restore's take-off: off the parent and out of the child table, held for the call. */
static unsigned test_ptele_takeoffs;
static unsigned char *test_ptele_takeoff_singleton;
static void test_ptele_connect(void *component, const void *filter, void *target, void *extra) {
    assert(!target && !extra && filter == test_pfbody_filter_object &&
           *(int32_t *)((unsigned char *)component + PFBODY_HOLD) >= 1);
    ++test_ptele_takeoffs;
    test_ptele_takeoff_singleton = test_pslot_singleton();
    memset((unsigned char *)component + 0x70, 0, 8);
    test_ptele_bucket[1] = test_ptele_bucket[0];
}
/* native_gate_teleport_room_entry: the game gets a connected walker, the original event and a protected
 * camera. The handler itself moves the player between the child lists. A failed move leaves it in the source. */
static struct {
    unsigned phase;
    int refuse;
} test_ptele_entry;
static void test_ptele_entry_connect(void *component, const void *filter, void *target, void *extra) {
    unsigned char *p = component;
    assert(component == test_pslot_singleton() && filter == test_pfbody_filter_object && !extra);
    assert(*(int32_t *)(p + PFBODY_HOLD) > 0 && *(void **)(p + PFBODY_CAMERA) == pfbody_no_camera);
    if (target) {
        assert(!test_ptele_entry.phase && !pfbody_parent(&pslots[pstk_scope_slot]));
        memcpy(p + 0x70, &target, 8);
        test_ptele_list(target, p);
        test_ptele_entry.phase = 1;
    } else {
        assert(test_ptele_entry.phase == 2 && pslot_listed(p));
        test_ptele_list(*(unsigned char **)(p + 0x70), NULL);
        memset(p + 0x70, 0, 8);
        p[PFBODY_PLACED] = 0;
        test_ptele_entry.phase = 3;
    }
}
static void test_ptele_entry_x4(void *self, void *target, double time, void *room, void *place,
                                unsigned char control, unsigned char posted, unsigned char bare) {
    unsigned char *p = self;
    assert(test_ptele_entry.phase == 1 && pslot_listed(p) && self == test_pslot_singleton() &&
           self == target);
    assert(*(int32_t *)(p + PFBODY_HOLD) > 0 && *(void **)(p + PFBODY_CAMERA) == pfbody_no_camera);
    test_ptele_x4(self, target, time, room, place, control, posted, bare);
    if (!test_ptele_entry.refuse) {
        test_ptele_list(*(unsigned char **)(p + 0x70), NULL);
        memcpy(p + 0x70, &room, 8);
        test_ptele_list(room, p);
    }
    test_ptele_entry.phase = 2;
}
#ifdef PTELE_STORY
/* X4's bare connect of a story's move (0x55b840): for a slot's player inside the bodies' guard as above, else as called. */
static struct {
    unsigned calls;
    void *actor, *room, *place;
    float at[16];
} test_ptele_story;
static uint64_t test_ptele_story_connect(void *actor, void *room, void *place) {
    unsigned char *p = actor;
    ++test_ptele_story.calls;
    test_ptele_story.actor = actor;
    test_ptele_story.room = room;
    test_ptele_story.place = place;
    if (!ptele_story_slot(actor)) {
        return 7;
    }
    assert(test_ptele_entry.phase == 1 && pslot_listed(p) && actor == test_pslot_singleton() && place);
    assert(*(int32_t *)(p + PFBODY_HOLD) > 0 && *(void **)(p + PFBODY_CAMERA) == pfbody_no_camera);
    memcpy(test_ptele_story.at, place, sizeof(test_ptele_story.at));
    if (!test_ptele_entry.refuse) {
        test_ptele_list(*(unsigned char **)(p + 0x70), NULL);
        memcpy(p + 0x70, &room, 8);
        test_ptele_list(room, p);
    }
    test_ptele_entry.phase = 2;
    return !test_ptele_entry.refuse;
}
static unsigned test_ptele_story_leaves;
static unsigned char test_ptele_story_allowed;
static void test_ptele_story_leave(void *action, void *state, void *frame) {
    test_ptele_story_leaves += action == &test_ptele_story_leaves && !state && !frame;
}
static unsigned char test_ptele_story_may(void *player) {
    return player == test_pslot_singleton() && test_ptele_story_allowed;
}
/* leave_control_position: X4's own player as X4 has it; slot 2's, in its scope, is noted when X4 lets it stand up. */
static void test_ptele_story_stands(void) {
    unsigned char (*const may)(void *) = pfslot_fn.may_stand;
    ptele_story_leave_original = test_ptele_story_leave;
    pfslot_fn.may_stand = test_ptele_story_may;
    ptele_story_leave(&test_ptele_story_leaves, NULL, NULL);
    assert(test_ptele_story_leaves == 1 && pslot_enter(2));
    pslots[2].walking = 0;
    ptele_story_leave(&test_ptele_story_leaves, NULL, NULL);
    assert(!pfslot_story_due[2]);
    test_ptele_story_allowed = 1;
    ptele_story_leave(&test_ptele_story_leaves, NULL, NULL);
    assert(pfslot_story_due[2] == (void *)pslots[2].ship && test_ptele_story_leaves == 1 && !ptele_story[2].due);
    pfslot_story_due[2] = NULL;
    pslots[2].walking = 1;
    ptele_story_leave(&test_ptele_story_leaves, NULL, NULL); /* on foot already */
    assert(!pfslot_story_due[2] && pslot_leave(2));
    pfslot_fn.may_stand = may;
    ptele_story_leave_original = NULL;
}
/* A story moves a player 2..N on foot: nobody else's move is touched; theirs is done at once in their scope, else by the next
 * pass, the last one of a step, by X4's own connect, no teleport; a room that is gone or refuses ends nothing. */
static void test_ptele_story_moves(unsigned char *p1, unsigned char *P2, unsigned char *here, unsigned char *there,
                                   float *place) {
    const uint64_t issued = stats.issued, digest = ptele_digest;
    const LONG64 applied = ptele_applied, applied2 = ptele_slots[2].applied;
    const unsigned x4 = test_ptele_x4_count, posts = test_ptele_post_count;
    const char *rows;
    char row[4096];
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    memset(&test_ptele_story, 0, sizeof(test_ptele_story));
    ptele_connect = test_ptele_story_connect;
    assert(ptele_story_connect(p1, there, place) == 7 && test_ptele_story.actor == p1 &&
           test_ptele_story.room == there && test_ptele_story.place == place && !ptele_story_asked);
    assert(ptele_story_pass() && test_ptele_story.calls == 1);
    assert(ptele_story_connect(P2, here, NULL) == 1 && !memcmp(ptele_story[2].place, identity, sizeof(identity)));
    assert(ptele_story_connect(P2, there, place) == 1);
    assert(ptele_story_asked == 2 && test_ptele_story.calls == 1 && *(void **)(P2 + 0x70) == here &&
           !pfslot_story_due[2]);
    test_ptele_entry.phase = 0;
    assert(ptele_story_pass() && test_ptele_story.calls == 2 && test_ptele_entry.phase == 5 && ptele_story_moved == 1);
    assert(*(void **)(P2 + 0x70) == there && pslots[2].walk_room == there && !pslot_listed(P2) && !pstk_scope_slot &&
           !memcmp(test_ptele_story.at, place, sizeof(identity)) && !ptele_connect_only);
    assert(ptele_story_pass() && test_ptele_story.calls == 2 && test_ptele_x4_count == x4 &&
           test_ptele_post_count == posts); /* once, and no teleport event */
    rows = ptele_take_rows();
    assert(rows && strstr(rows, "slot=2 ") && strstr(rows, " story:done"));
    /* In their own scope, where a script's action runs: there and back before the action ends. The second one as inside
     * another move, whose word stays as it was. */
    assert(pslot_enter(2));
    for (unsigned i = 0; i < 2; i++) {
        test_ptele_entry.phase = 0;
        ptele_connect_only = (int)i;
        assert(ptele_story_connect(P2, i ? there : here, place) == 1 && !ptele_story[2].due && pstk_scope_slot == 2);
        assert(ptele_connect_only == (int)i);
        assert(test_ptele_entry.phase == 5 && *(void **)(P2 + 0x70) == (i ? there : here) && !pslot_listed(P2));
    }
    ptele_connect_only = 0;
    assert(pslot_leave(2) && ptele_story_asked == 4 && ptele_story_moved == 3 && test_ptele_story.calls == 4);
    (void)ptele_take_rows();
    /* X4 does not take them: where they were, asked again until the wait is over, and the game goes on. */
    assert(ptele_story_connect(P2, here, place) == 1);
    test_ptele_entry.refuse = 1;
    for (unsigned i = 0; i < 2; i++) {
        test_ptele_entry.phase = 0;
        stats.issued = issued + i * PTELE_STORY_WAIT;
        assert(ptele_story_pass() && test_ptele_entry.phase == 5 && !ptele_failed && ptele_story[2].due == !i);
        assert(*(void **)(P2 + 0x70) == there && pslots[2].walk_room == there && !pslot_listed(P2));
    }
    test_ptele_entry.refuse = 0;
    rows = ptele_take_rows();
    assert(ptele_story_left == 1 && rows && strstr(rows, " story:teleport_arrival"));
    /* The room ended before the step did. */
    assert(ptele_story_connect(P2, here, place) == 1);
    ++*(uint64_t *)(here + 8);
    assert(ptele_story_pass() && !ptele_story[2].due && ptele_story_left == 2 && test_ptele_story.calls == 6);
    --*(uint64_t *)(here + 8);
    rows = ptele_take_rows();
    assert(rows && strstr(rows, " story:gone"));
    /* Seated: out of the seat first (pfslot_owner_pass), the move waits for it. A dead player's waits too. */
    pslots[2].walking = 0;
    assert(ptele_story_connect(P2, here, place) == 1 && pfslot_story_due[2] == (void *)pslots[2].ship);
    pfslot_story_due[2] = NULL;
    assert(ptele_story_pass() && ptele_story[2].due && pfslot_story_due[2] == (void *)pslots[2].ship);
    pfslot_story_due[2] = NULL;
    pslots[2].walking = 1;
    pilot_slots[1].dead = 1;
    assert(ptele_story_pass() && ptele_story[2].due && test_ptele_story.calls == 6);
    pilot_slots[1].dead = 0;
    test_ptele_entry.phase = 0;
    assert(ptele_story_pass() && !ptele_story[2].due && *(void **)(P2 + 0x70) == here && ptele_story_moved == 4);
    assert(ptele_status(row, sizeof(row)) && strstr(row, " story=0/7/4/0/2 "));
    (void)ptele_take_rows();
    (void)ptele_take_arrival();
    ptele_story_asked = ptele_story_moved = ptele_story_left = 0;
    ptele_connect = NULL;
    ptele_applied = applied;
    ptele_slots[2].applied = applied2;
    ptele_digest = digest;
    stats.issued = issued;
}
#endif
static void test_ptele_entry_mark(void *player, unsigned char in) {
    unsigned char *p = player;
    assert(test_ptele_entry.phase == 3 && in && !pslot_listed(p) && player == test_pslot_singleton());
    assert(*(void **)(p + 0x70) == pslot_at(&pslots[pstk_scope_slot]));
    p[PFBODY_PLACED] = in;
    test_ptele_entry.phase = 4;
}
static void test_ptele_entry_attention(void *player, int on) {
    assert(test_ptele_entry.phase == 4 && on == 1 && player == test_pslot_singleton());
    test_ptele_entry.phase = 5;
}
static void test_ptele_dispatch(void *self, void *target, void *room, void *place, unsigned char control,
                                unsigned char posted, unsigned char bare) {
    void *entry = NULL;
    memcpy(&entry, X4P(PTELE_ENTRY), 8); /* as TeleportEvent::Dispatch calls the listener's slot 76 */
    ((ptele_fn)entry)(self, target, 100.0, room, place, control, posted, bare);
}
/* The board's fixtures: the ship each slot left (stored in the war transport), its cockpit, the
 * registry's answer, the suit's kill, 70eee0 / d81ec0 for P_2 and P_3, X4's entry as the death module calls it. */
static __attribute__((aligned(16))) unsigned char test_ptele_home[2][0x500], test_ptele_home_room[2][0x400];
static void *test_ptele_fpc_vt[40];
static uint64_t test_ptele_ids[5];
static unsigned char *test_ptele_objects[5];
static void *test_ptele_find(void *map, uint64_t runtime, unsigned flags) {
    assert(map == test_ptele_ids && flags == 4);
    for (unsigned i = 0; i < 5; i++) {
        if (test_ptele_ids[i] == runtime) {
            return test_ptele_objects[i];
        }
    }
    return NULL;
}
/* A ship just claimed (the claim chain): its own cockpit; the slot's faction owns it once claimed; docked here. */
static __attribute__((aligned(16))) unsigned char test_ptele_claim[0x500], test_ptele_claim_room[0x400];
static void *test_ptele_claim_vt[1100];
static int test_ptele_claimed;
static int test_ptele_owner(unsigned char *ship, unsigned char *seat) {
    (void)seat;
    return ship != test_ptele_claim || test_ptele_claimed;
}
/* The rule without that answer: nobody's faction and the players' company, which owns the claimed ship once claimed. */
static unsigned char test_ptele_factions[2][0x1000];
static void *test_ptele_owner_of(void *object) {
    return test_ptele_factions[object == (void *)test_ptele_claim && test_ptele_claimed];
}
static int test_ptele_claim_docked(const unsigned char *ship) {
    return ship == test_ptele_claim;
}
/* The chair by the crosshair (lockstep_ui_compslot.h uics_seat_why / uics_seat_pick): X4's player with its pick, the picked
 * element's connection record, the faction X4 calls the player's, the chair's occupant and its owner. */
static __attribute__((aligned(16))) unsigned char test_seatp_player[PRES_TARGET + 8],
        test_seatp_element[0x180], test_seatp_parent[0x180], test_seatp_record[0x130], test_seatp_npc[0x40],
        test_seatp_faction[8], test_seatp_other_faction[8];
static unsigned char *test_seatp_occupant;
static int test_seatp_npc_foreign;
static float test_seatp_gap2;
static float test_seatp_distance(unsigned k, unsigned char *component, unsigned char *part) {
    assert(k >= 2 && component && part == test_seatp_parent);
    return test_seatp_gap2;
}
static void *test_seatp_owner(void *object) {
    if (object == test_seatp_npc) {
        return test_seatp_npc_foreign ? test_seatp_other_faction : test_seatp_faction;
    }
    return object == test_ptele_claim && test_ptele_claimed ? test_seatp_faction : test_seatp_other_faction;
}
static unsigned char *test_seatp_occupant_of(unsigned char *component, unsigned char *ship) {
    (void)component;
    (void)ship;
    return test_seatp_occupant;
}
static void test_seatp_click(void *player) {
    assert(player == test_seatp_player);
}
/* One click of the walking player with the chair in the crosshair and so many menus open (-1: the UI has told none). */
static unsigned test_seatp_clicked(int menus) {
    *(uint32_t *)(X4B(pnat_base, PRES_CLICK_ASKED)) = 1;
    pfoot_lua_menus = menus;
    pstk_build.count = 0;
    pres_menu_note();
    pres_click_take(test_seatp_player);
    assert(!*(uint32_t *)(X4B(pnat_base, PRES_CLICK_ASKED)));
    return pstk_build.count;
}
/* A click in the open map, any other menu or the chat box is not one on the chair behind it (a report of 30 December:
 * it seated a player who stood behind the chair). Nor is the click that closes the menu; the next one seats. */
static void test_seatp_menu_clicks(void) {
    void (*const click)(void *) = pres_fn.click;
    const int menus = pfoot_lua_menus, on = uics_seat_pick_on;
    const uint64_t issued = stats.issued, step = pres_menu_step;
    const LONG64 held = pres_menu_clicks, asked = pres_clicks, clicks = uics_seat_clicks, picks = uics_seat_picks,
                 whys = uics_seat_whys;
    pres_fn.click = test_seatp_click;
    uics_seat_pick_on = 1;
    pres_menu_step = 0;
    assert(test_seatp_clicked(-1) == 1 && test_seatp_clicked(0) == 1 && pres_menu_clicks == held);
    assert(!test_seatp_clicked(1) && !test_seatp_clicked(2) && pres_menu_clicks == held + 2);
    stats.issued += PRES_MENU_AFTER - 1;
    assert(!test_seatp_clicked(0) && pres_menu_clicks == held + 3 && uics_seat_picks == picks + 2);
    stats.issued++;
    assert(test_seatp_clicked(0) == 1 && pres_menu_clicks == held + 3 && uics_seat_picks == picks + 3);
    /* a session that starts anew counts from 1 again: an old one's menu holds nothing back */
    pres_menu_step = stats.issued + 100;
    assert(test_seatp_clicked(0) == 1);
    pres_fn.click = click;
    uics_seat_pick_on = on;
    pfoot_lua_menus = menus;
    stats.issued = issued;
    pres_menu_step = step;
    pstk_build.count = 0;
    InterlockedExchange64(&pres_menu_clicks, held);
    InterlockedExchange64(&pres_clicks, asked);
    InterlockedExchange64(&uics_seat_clicks, clicks);
    InterlockedExchange64(&uics_seat_picks, picks);
    InterlockedExchange64(&uics_seat_whys, whys);
}
/* The terms of slot k's click with the crosshair on the claimed ship's chair; the first failing term each, then the click. */
static void test_seatp_terms(unsigned k, int pilot_fixture) {
    int pilot = 0;
    memcpy(&pilot, X4B(pnat_base, PSLOT_PILOT_POSITION), 4);
    (void)pilot_fixture; /* as the code reads it (X4B: this image's place) */
    unsigned char *const room = test_ptele_claim_room, *element = test_seatp_element,
                         *parent = test_seatp_parent, *record = test_seatp_record;
    void **const faction_at = (void **)(X4B(pnat_base, UICS_PLAYER_FACTION));
    void *const faction_was = *faction_at;
    const float seat_near = 2.5f, zero_hit = 0.0f;
    const uint32_t interactable = 1u << 27;
    const uint64_t has = 1;
    {
        float walker[16], chair[16], box[8] = {1, 1, 0.5f, 0, 1, 0, 0, 0};
        pftr_identity(walker);
        pftr_identity(chair);
        chair[0] = 2;
        chair[4] = 0;
        chair[6] = 1;
        chair[12] = -1;
        chair[14] = 0;
        walker[0] = 2;
        walker[2] = 1;
        assert(uics_seat_gap2(walker, chair, box) == 0);
        walker[2] = 6;
        assert(uics_seat_gap2(walker, chair, box) == 16);
        walker[0] = 5.5f;
        assert(uics_seat_gap2(walker, chair, box) == 25);
        box[0] = -1;
        assert(uics_seat_gap2(walker, chair, box) < 0);
        box[0] = 1;
        chair[6] = 0;
        assert(uics_seat_gap2(walker, chair, box) < 0);
    }
    test_seatp_gap2 = 16;
    uics_seat_distance_test = test_seatp_distance;
    const int talk_was = cvo_talk_local_test;
    cvo_talk_local_test = 0; /* sector loading off: the click rides the record; on: test_ptele_seat_walked */
    char text[160];
    const char *sit = NULL;
    int picked = 0;
    memset(test_seatp_player, 0, sizeof(test_seatp_player));
    memset(element, 0, sizeof(test_seatp_element));
    memset(parent, 0, sizeof(test_seatp_parent));
    memset(record, 0, sizeof(test_seatp_record));
    memset(test_seatp_npc, 0, sizeof(test_seatp_npc));
    *(uint64_t *)(test_seatp_npc + 8) = 0x9051u;
    /* the element itself no interactable: its record's +0x40 is the one above it, which is */
    {
        static __attribute__((aligned(16))) unsigned char plain[0x130];
        unsigned char *const plain_at = plain;
        memset(plain, 0, sizeof(plain));
        memcpy(plain + 0x40, &parent, 8);
        memcpy(element + 0x170, &plain_at, 8);
    }
    memcpy(parent + 0x170, &record, 8);
    memcpy(record + 0x128, &has, 8);
    memcpy(record + 0xf0, &interactable, 4);
    memcpy(record + 0x120, &pilot, 4);
    memcpy(test_seatp_player + 0x6c80, &seat_near, 4);
    memcpy(test_seatp_player + 0x6c88, &room, 8);
    memcpy(test_seatp_player + 0x6c90, &element, 8);
    *faction_at = test_seatp_faction;
    uics_owner_test = test_seatp_owner;
    uics_occupant_test = test_seatp_occupant_of;
    test_seatp_occupant = NULL;
    test_seatp_npc_foreign = 0;
    {
        const char *why = uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked);
        if (why || strcmp(sit, "ok") || !strstr(text, "/ok/hit2.5/pick9011/")) {
            printf("seat pick terms, slot %u: %s (sit %s)\n", k, text, sit);
        }
        assert(!why && !strcmp(sit, "ok") && strstr(text, "/ok/hit2.5/pick9011/"));
    }
    /* an NPC of the player faction in the chair: X4 offers it (the click sends it away); another faction's: not */
    test_seatp_occupant = test_seatp_npc;
    assert(!uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked) &&
           strstr(text, "/occ9051.1/"));
    test_seatp_npc_foreign = 1;
    assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "occupant") &&
           !strcmp(sit, "-"));
    test_seatp_occupant = NULL;
    memcpy(test_seatp_player + 0x6c80, &zero_hit, 4);
    test_seatp_gap2 = 16.01f;
    assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "reach"));
    test_seatp_gap2 = -1;
    assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "reach_unknown"));
    test_seatp_gap2 = 4;
    memcpy(test_seatp_player + 0x6c80, &seat_near, 4);
    {
        const int post = pilot + 7;
        memcpy(record + 0x120, &post, 4);
        assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "position"));
        memcpy(record + 0x120, &pilot, 4);
    }
    {
        const uint32_t none = 0;
        memcpy(record + 0xf0, &none, 4);
        assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked),
                       "interactable"));
        memcpy(record + 0xf0, &interactable, 4);
    }
    {
        unsigned char *const home = test_ptele_home_room[0];
        memcpy(test_seatp_player + 0x6c88, &home, 8);
        assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked),
                       "pick_elsewhere"));
        memcpy(test_seatp_player + 0x6c88, &room, 8);
    }
    {
        const float miss = -1.0f;
        memcpy(test_seatp_player + 0x6c80, &miss, 4);
        assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "no_pick"));
        memcpy(test_seatp_player + 0x6c80, &seat_near, 4);
    }
    test_ptele_claimed = 0;
    assert(!strcmp(uics_seat_why(k, test_seatp_player, &sit, text, sizeof(text), &picked), "owner"));
    test_ptele_claimed = 1;
    {
        const LONG live = pnat_live, replaying = uirep_replaying;
        const int stopped = uirep_stopped, armed = uics_armed, on = uics_seat_pick_on;
        const DWORD thread = ui_thread;
        const pstk_record build = pstk_build;
        const LONG64 clicks = uics_seat_clicks;
        const LONG64 picks = uics_seat_picks, whys = uics_seat_whys;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pnat_live = 1;
        uirep_replaying = 0;
        uirep_stopped = 0;
        uics_armed = 1;
        ui_thread = GetCurrentThreadId();
        uics_seat_pick_on = 1;
        uics_seat_hover(test_seatp_player);
        assert(uics_seat_hint_take() && !uics_seat_hint_take());
        uics_seat_hover(test_seatp_player);
        uics_seat_hover(NULL);
        assert(!uics_seat_hint_take());
        test_ptele_claimed = 0;
        uics_seat_hover(test_seatp_player);
        assert(!uics_seat_hint_take());
        test_ptele_claimed = 1;
        test_seatp_gap2 = 25;
        uics_seat_hover(test_seatp_player);
        assert(!uics_seat_hint_take());
        test_seatp_gap2 = 4;
        uics_seat_hover(test_seatp_player);
        uics_hint_tick -= 2;
        assert(!uics_seat_hint_take());
        assert(!pstk_build.count && uics_seat_clicks == clicks);
        assert(!pstk_build.count && uics_seat_whys == whys && uics_seat_picks == picks);
        uics_seat_pick(test_seatp_player);
        assert(pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_ACTION &&
               pstk_build.events[0].id == PFOOT_GET_UP && pstk_build.events[0].value == PFOOT_SEAT_CLICK &&
               uics_seat_picks == picks + 1 && uics_seat_whys == whys + 1);
        {
            char out[640];
            assert(uics_status(out, sizeof(out)) > 0 && strstr(out, " seat_pick=1:") &&
                   strstr(out, " seat_why=") && strstr(out, "/ok/"));
        }
        test_ptele_claimed = 0;
        uics_seat_pick(test_seatp_player);
        test_ptele_claimed = 1;
        assert(pstk_build.count == 1 && uics_seat_picks == picks + 1 && uics_seat_whys == whys + 2 &&
               strstr(uics_seat_why_text, "/owner/"));
        uics_seat_pick_on = 0;
        uics_seat_pick(test_seatp_player);
        assert(pstk_build.count == 1 && uics_seat_whys == whys + 3); /* the row only */
        test_seatp_menu_clicks();
        /* 151831: on foot in our assigned ship after the suit return. The
         * crosshair sees its chair but the view has no soft target. */
        {
            unsigned char *const saved_ship = pslots[k].ship;
            const int saved_pos = uics_seen_position;
            const uint32_t seat = PFOOT_SEAT_CLICK | ((uint32_t)(pilot + 1) << 8);
            pslots[k].ship = test_ptele_claim;
            uics_seat_pick_on = 1;
            pstk_build.count = 0;
            assert(!pfslot_ship_here(k) && pfslot_ship_at(k, 1) == test_ptele_claim);
            *(uint64_t *)(test_seatp_player + PRES_TARGET) = 0x9001u;
            uics_seat_pick(test_seatp_player);
            assert(!pstk_build.count && strstr(uics_seat_why_text, "/target/"));
            *(uint64_t *)(test_seatp_player + PRES_TARGET) = 0;
            {
                const uint32_t nan_hit = 0x7fc00000u;
                memcpy(test_seatp_player + 0x6c80, &nan_hit, 4);
                uics_seat_pick(test_seatp_player);
                assert(!pstk_build.count && strstr(uics_seat_why_text, "/no_pick/"));
            }
            memcpy(test_seatp_player + 0x6c80, &zero_hit, 4);
            test_seatp_gap2 = 36;
            uics_seat_pick(test_seatp_player);
            assert(!pstk_build.count && strstr(uics_seat_why_text, "/reach/"));
            test_seatp_gap2 = 4;
            memcpy(test_seatp_player + 0x6c80, &seat_near, 4);
            test_ptele_claimed = 0;
            uics_seat_pick(test_seatp_player);
            test_ptele_claimed = 1;
            assert(!pstk_build.count && strstr(uics_seat_why_text, "/owner/"));
            test_seatp_occupant = test_seatp_npc;
            test_seatp_npc_foreign = 1;
            uics_seat_pick(test_seatp_player);
            assert(!pstk_build.count && strstr(uics_seat_why_text, "/occupant/"));
            test_seatp_occupant = NULL;
            {
                const phelm_fns saved = phelm_fn;
                uics_occupant_test = NULL;
                phelm_fn.occupant = NULL;
                uics_seat_pick(test_seatp_player);
                assert(!pstk_build.count && strstr(uics_seat_why_text, "/occupant_unknown/"));
                phelm_fn = saved;
                uics_occupant_test = test_seatp_occupant_of;
            }
            uics_seen_position = pilot + 7;
            uics_seat_pick(test_seatp_player);
            uics_seat_pick(test_seatp_player);
            assert(uics_seen_position == pilot + 7 && pstk_build.count == 1 && uics_seat_picks == picks + 2);
            assert(pstk_build.events[0].kind == PSTK_ACTION && pstk_build.events[0].id == PFOOT_GET_UP &&
                   pstk_build.events[0].value == seat);
            /* A native action arriving in either order wins, once. */
            assert(uics_seat_record(0) && pstk_build.count == 1 &&
                   (pstk_build.events[0].value >> 8) == (uint32_t)(pilot + 8));
            pstk_build.count = 0;
            uics_seen_position = pilot;
            assert(uics_seat_record(0));
            uics_seat_pick(test_seatp_player);
            assert(pstk_build.count == 1 && pstk_build.events[0].value == seat &&
                   uics_seat_picks == picks + 2);
            uics_seen_position = saved_pos;
            pslots[k].ship = saved_ship;
        }
        pnat_live = live;
        uirep_replaying = replaying;
        uirep_stopped = stopped;
        uics_armed = armed;
        uics_seat_pick_on = on;
        ui_thread = thread;
        pstk_build = build;
    }
    *faction_at = faction_was;
    cvo_talk_local_test = talk_was;
    uics_owner_test = NULL;
    uics_occupant_test = NULL;
    uics_seat_distance_test = NULL;
}
/* Sector loading on, slot 2 on foot in the claimed ship (its room `inside`), its own ship elsewhere. The clicking PC: the
 * click names that ship in an event of its own, once a step; the record's click means its own ship. The apply on a PC that
 * still has the slot in its own ship: into the claimed one first, then the seat's change; where it is there: only that. */
static void test_ptele_seat_walked(unsigned char *P2, unsigned char *claim, unsigned char *inside,
                                   int pilot) {
    pslot_slot *const x = &pslots[2];
    pfslot_slot *const f = &pfslots[2];
    const LONG64 seats = uics_walked_seats, moved = uics_walked_moved, lost = uics_walked_lost;
    const int events_was = pvehk_events_on, talk_was = cvo_talk_local_test, rep_was = uirep_armed,
              capturing_was = pstk_capturing, armed_was = uics_armed, foot_was = pfslot_armed;
    const unsigned slot_was = pstk_capture_slot, count_was = uirep_queue_count;
    const uint64_t start_was = pstk_capture_start, stop_was = pilot_stop, issued_was = stats.issued,
                   tick_was = uics_walked_tick;
    const LONG live_was = pnat_live;
    const DWORD thread_was = ui_thread;
    const pstk_record build_was = pstk_build;
    const pfbody_rebase_fn rebase_was = pfbody_rebase;
    void *const entry_was = test_ptele_fpc_vt[PFBODY_FPC_REBASE_SLOT];
    const uint32_t loading_was = x4perf_satt_mode_test(2);
    const pslot_slot xwas = *x;
    const pfslot_slot fwas = *f;
    unsigned char fpc_was[sizeof(test_ptele_fpc[0])];
    unsigned char *const fpc = f->fpc, flag_was = P2[PFOOT_PLAYER_FLAG];
    const int position = pilot + 7;
    const double hull = 100.0;
    double hull_was = 0.0;
    int stood = 0;
    uint64_t id = 0;
    const char *why = NULL;
    memcpy(fpc_was, fpc, sizeof(fpc_was));
    memcpy(&stood, P2 + PFSLOT_POSITION, 4);
    assert(pfslot_ship_here(2) == claim && x->ship && x->ship != claim && x->room && x->room != inside);
    memcpy(&hull_was, x->ship + PDEATH_HULL, 8);
    memcpy(x->ship + PDEATH_HULL, &hull, 8); /* a ship without hull is dying: no walk */
    assert(!pslot_ship_dying(x));
    x->ship[PDEATH_LIFECYCLE] = 1; /* X4 takes it away, its hull is whole: a script's destroy order */
    assert(pslot_ship_dying(x));
    x->ship[PDEATH_LIFECYCLE] = 0;
    pvehk_events_on = 0;
    ui_thread = GetCurrentThreadId();
    pfslot_armed = uics_armed = uirep_armed = pstk_capturing = 1;
    pstk_capture_slot = 2;
    pstk_capture_start = 10;
    pilot_stop = 1000;
    stats.issued = 100;
    pnat_live = 1;
    uics_walked_tick = 0;
    memset(&pstk_build, 0, sizeof(pstk_build));
    cvo_talk_local_test = 0;
    assert(uics_seat_record_at(position, 0, 0) && pstk_build.count == 1 && uirep_queue_count == count_was);
    pstk_build.count = 0;
    cvo_talk_local_test = 1;
    assert(uics_seat_record_at(position, 0, 0) && !pstk_build.count && uirep_queue_count == count_was + 1);
    const uirep_event event = uirep_queue[(uirep_queue_head + count_was) % UIREP_QUEUE];
    memcpy(&id, event.data, 8);
    assert(event.op == UICS_OP && event.length == UIREP_REF + 6u + UICS_WALKED_BYTES && id == 0x9001u &&
           !memcmp(event.data + UIREP_REF + 6u, &position, 4) &&
           uics_event_ok(2, UICS_OP, event.data, event.length, &why));
    assert(!uics_seat_record_at(pilot, 1, 0) &&
           uirep_queue_count == count_was + 1); /* the crosshair's, same step */
    x->walk_room = NULL;
    *(void **)(P2 + 0x70) = x->room;
    assert(!pfslot_ship_here(2) && uics_seat_record_at(position, 0, 0) && pstk_build.count == 1 &&
           uirep_queue_count == count_was + 1); /* in its own ship: the record */
    uirep_queue_count = count_was;

    pfbody_rebase = test_pfslot_rebase;
    test_ptele_fpc_vt[PFBODY_FPC_REBASE_SLOT] = (void *)test_pfslot_rebase;
    const int none = 0;
    assert(uics_seat_walked_run(2, claim, (const char *)&none, 4) &&
           uics_walked_seats == seats); /* no scope */
    assert(pslot_enter(2));
    assert(uics_seat_walked_run(2, claim, (const char *)&none, 4) && f->reseat == claim &&
           pfslot_ship_here(2) == claim && x->walk_room == inside && *(void **)(P2 + 0x70) == inside);
    assert(uics_walked_seats == seats + 1 && uics_walked_moved == moved + 1);
    f->reseat = NULL;
    assert(uics_seat_walked_run(2, claim, (const char *)&none, 4) && f->reseat == claim &&
           uics_walked_seats == seats + 2 && uics_walked_moved == moved + 1 && uics_walked_lost == lost);
    f->reseat = NULL;
    /* The test scripts' way back to the state before: this PC alone has it in its own ship again. */
    assert(!uics_seat_walk_back(2) && pslot_leave(2) && uics_seat_walk_back(2) && !pfslot_ship_here(2) &&
           !uics_seat_walk_back(2) && !uics_seat_walk_back(1) && pslot_enter(2));
    assert(uics_seat_walked_run(2, claim, (const char *)&none, 4) && f->reseat == claim &&
           uics_walked_moved == moved + 2 && uics_walked_lost == lost);
    f->reseat = NULL;
    /* The record's click on a post, while this PC has the slot in the claimed ship: its own ship's post. */
    assert(pfslot_get_up(2, 100.0, PFOOT_SEAT_CLICK | (uint32_t)(position + 1) << 8) && !f->walking &&
           !x->aboard && x->at_post == position && !x->walk_room && *(void **)(P2 + 0x70) == x->room);
    assert(pslot_leave(2));

    *x = xwas;
    *f = fwas;
    memcpy(x->ship + PDEATH_HULL, &hull_was, 8);
    memcpy(fpc, fpc_was, sizeof(fpc_was));
    memcpy(P2 + PFSLOT_POSITION, &stood, 4);
    P2[PFOOT_PLAYER_FLAG] = flag_was;
    *(void **)(P2 + 0x70) = inside;
    pfbody_rebase = rebase_was;
    test_ptele_fpc_vt[PFBODY_FPC_REBASE_SLOT] = entry_was;
    x4perf_satt_mode_test(loading_was);
    pvehk_events_on = events_was;
    cvo_talk_local_test = talk_was;
    uirep_armed = rep_was;
    pstk_capturing = capturing_was;
    uics_armed = armed_was;
    pfslot_armed = foot_was;
    pstk_capture_slot = slot_was;
    pstk_capture_start = start_was;
    pilot_stop = stop_was;
    stats.issued = issued_was;
    uics_walked_tick = tick_was;
    pnat_live = live_was;
    ui_thread = thread_was;
    pstk_build = build_was;
}
/* A player's report of 29 Dec: slot 2 on foot aboard its company's big ship (`claim`, its room `inside`) with the ship
 * it flew last docked in it. A click on the big ship's chair names that ship and seats the slot there, a post of it
 * too; a click on the docked ship's own seat, and a sit-down that names no seat, still lead into the docked one. */
static void test_ptele_seat_carrier(unsigned char *P2, unsigned char *claim, unsigned char *inside,
                                    int pilot) {
    pslot_slot *const x = &pslots[2];
    pfslot_slot *const f = &pfslots[2];
    const LONG64 taken = pfslot_carrier_seats, foreign = pfslot_foreign, aboard = pfslot_aboard_sits;
    const int events_was = pvehk_events_on, talk_was = cvo_talk_local_test, capturing_was = pstk_capturing,
              armed_was = uics_armed, foot_was = pfslot_armed, seen_was = uics_seen_position;
    const unsigned slot_was = pstk_capture_slot;
    const uint64_t start_was = pstk_capture_start, stop_was = pilot_stop, issued_was = stats.issued;
    const LONG live_was = pnat_live;
    const DWORD thread_was = ui_thread;
    const pstk_record build_was = pstk_build;
    const uint32_t loading_was = x4perf_satt_mode_test(0);
    const pslot_slot xwas = *x, x3was = pslots[3];
    const pfslot_slot fwas = *f, f3was = pfslots[3];
    unsigned char fpc_was[sizeof(test_ptele_fpc[0])];
    unsigned char *const fpc = f->fpc, *const own = x->ship, *const cockpit = x->room;
    unsigned char *const p3 = pslots[3].player, *own_at = NULL, *p3_at = NULL, flag_was = P2[PFOOT_PLAYER_FLAG];
    const unsigned char active_was = X4B(pnat_base, PFOOT_ACTIVE)[0];
    const uint32_t chair = PFOOT_SEAT_CLICK | (PFOOT_SEAT_ABOARD + (uint32_t)pilot + 1u) << 8;
    const int post = pilot + 7;
    const double hull = 100.0;
    double hull_was = 0.0;
    int stood = 0, stood3 = 0;
    memcpy(fpc_was, fpc, sizeof(fpc_was));
    memcpy(&stood, P2 + PFSLOT_POSITION, 4);
    memcpy(&stood3, p3 + PFSLOT_POSITION, 4);
    memcpy(&hull_was, own + PDEATH_HULL, 8);
    memcpy(own + PDEATH_HULL, &hull, 8);
    memcpy(&own_at, own + 0x70, 8);
    memcpy(&p3_at, p3 + 0x70, 8);
    pvehk_events_on = cvo_talk_local_test = 0;
    ui_thread = GetCurrentThreadId();
    pfslot_armed = uics_armed = pstk_capturing = 1;
    pstk_capture_slot = 2;
    pstk_capture_start = 10;
    pilot_stop = 1000;
    stats.issued = 100;
    pnat_live = 1;
    memset(&pstk_build, 0, sizeof(pstk_build));
    uics_seen_position = pilot;

    /* its ship elsewhere: any other ship of the company, as before; the click names no ship */
    assert(pfslot_ship_here(2) == claim && pfslot_ship_aboard(2) == claim && !pfslot_carrier(2) &&
           !uics_seat_carried(2, inside) && !uics_seat_term(2, UICS_CLASS_CONTROL, inside));
    assert(uics_seat_record(0) && pstk_build.count == 1 &&
           pstk_build.events[0].value == (PFOOT_SEAT_CLICK | ((uint32_t)pilot + 1u) << 8));
    assert(pslot_enter(2) && pfslot_get_up(2, 100.0, pstk_build.events[0].value) && pslot_leave(2) &&
           f->reseat == claim && pfslot_carrier_seats == taken);
    f->reseat = NULL;

    /* docked in it */
    memcpy(own + 0x70, &claim, 8);
    assert(!pfslot_ship_here(2) && pfslot_ship_at(2, 1) == claim && pfslot_ship_aboard(2) == claim &&
           pfslot_carrier(2) == claim && uics_seat_carried(2, inside) && !uics_seat_carried(2, cockpit));
    assert(!uics_seat_term(2, UICS_CLASS_CONTROL, inside)); /* was no_ship_here */
    pstk_build.count = 0;
    assert(uics_seat_record(1) && pstk_build.count == 1 && pstk_build.events[0].value == chair);
    assert(pslot_enter(2) && pfslot_get_up(2, 100.0, chair) && pslot_leave(2) && f->walking &&
           x->ship == own && f->reseat == claim && f->reseat_id == 0x9001u &&
           pfslot_carrier_seats == taken + 1 && pfslot_foreign == foreign);
    f->reseat = NULL;
    uics_seat_note("elsewhere", 2, inside);
    assert(strstr(uiguard_detail, "/here9001/"));
    uiguard_detail[0] = 0;

    /* another company's, or somebody's at its controls: neither the click nor its replay */
    test_ptele_claimed = 0;
    assert(!strcmp(uics_seat_term(2, UICS_CLASS_CONTROL, inside), "owner"));
    assert(pslot_enter(2) && pfslot_get_up(2, 100.0, chair) && pslot_leave(2) && f->walking && !f->reseat &&
           x->ship == own && pfslot_foreign == foreign + 1);
    test_ptele_claimed = 1;
    pslots[3].seated = 1;
    pslots[3].ship = claim;
    memcpy(p3 + PFSLOT_POSITION, &pilot, 4);
    assert(!strcmp(uics_seat_term(2, UICS_CLASS_CONTROL, inside), "slot_seat"));
    assert(pslot_enter(2) && pfslot_get_up(2, 100.0, chair) && pslot_leave(2) && f->walking && !f->reseat &&
           pfslot_foreign == foreign + 2 && pfslot_carrier_seats == taken + 1);
    memcpy(p3 + PFSLOT_POSITION, &stood3, 4);
    pslots[3] = x3was;
    pfslots[3] = f3was;

    /* somebody at the controls of a ship docked in it is not at its own: both chairs are what they are */
    *(void **)(p3 + 0x70) = cockpit;
    memcpy(p3 + PFSLOT_POSITION, &pilot, 4);
    assert(pfslot_at_controls(3, own) && !pfslot_at_controls(3, claim) && pfslot_may_sit(2, claim));
    *(void **)(p3 + 0x70) = inside;
    assert(pfslot_at_controls(3, claim) && !pfslot_at_controls(3, own));
    *(void **)(p3 + 0x70) = p3_at;
    memcpy(p3 + PFSLOT_POSITION, &stood3, 4);

    /* the way back: the docked ship's own seat goes without the ship's name, and to the docked ship */
    uics_seen_position = post;
    assert(!uics_seat_term(2, UICS_CLASS_CONTROL, cockpit) && !uics_seat_carried(2, cockpit));
    assert(pslot_enter(2) &&
           pfslot_get_up(2, 100.0, PFOOT_SEAT_CLICK | ((uint32_t)post + 1u) << 8) && pslot_leave(2) &&
           !f->walking && x->ship == own && !x->aboard && x->at_post == post && !f->reseat);
    *x = xwas;
    *f = fwas;
    memcpy(fpc, fpc_was, sizeof(fpc_was));
    *(void **)(P2 + 0x70) = inside;

    /* a post of the big ship: aboard it, its own ship kept */
    assert(!uics_seat_term(2, UICS_CLASS_CONTROL, inside));
    assert(pslot_enter(2) &&
           pfslot_get_up(2, 100.0, PFOOT_SEAT_CLICK | (PFOOT_SEAT_ABOARD + (uint32_t)post + 1u) << 8) &&
           pslot_leave(2) && !f->walking && x->ship == own && x->aboard == claim && x->at_post == post &&
           pfslot_aboard_sits == aboard + 1 && pfslot_carrier_seats == taken + 2);
    *x = xwas;
    *f = fwas;
    memcpy(fpc, fpc_was, sizeof(fpc_was));

    /* out of the big ship by the time the click is carried out: no other seat instead */
    *(void **)(P2 + 0x70) = cockpit;
    x->walk_room = NULL;
    assert(!pfslot_ship_aboard(2) && pslot_enter(2) && pfslot_get_up(2, 100.0, chair) && pslot_leave(2) &&
           f->walking && !f->reseat && x->ship == own && pfslot_foreign == foreign + 3);

    *x = xwas;
    *f = fwas;
    memcpy(own + 0x70, &own_at, 8);
    memcpy(own + PDEATH_HULL, &hull_was, 8);
    memcpy(fpc, fpc_was, sizeof(fpc_was));
    memcpy(P2 + PFSLOT_POSITION, &stood, 4);
    P2[PFOOT_PLAYER_FLAG] = flag_was;
    X4B(pnat_base, PFOOT_ACTIVE)[0] = active_was;
    *(void **)(P2 + 0x70) = inside;
    pfslot_carrier_seats = taken;
    pfslot_foreign = foreign;
    pfslot_aboard_sits = aboard;
    x4perf_satt_mode_test(loading_was);
    pvehk_events_on = events_was;
    cvo_talk_local_test = talk_was;
    pstk_capturing = capturing_was;
    uics_armed = armed_was;
    pfslot_armed = foot_was;
    uics_seen_position = seen_was;
    pstk_capture_slot = slot_was;
    pstk_capture_start = start_was;
    pilot_stop = stop_was;
    stats.issued = issued_was;
    pnat_live = live_was;
    ui_thread = thread_was;
    pstk_build = build_was;
}
static unsigned test_ptele_kills;
static void *test_ptele_killed[4];
static void test_ptele_kill(void *component, unsigned reason, void *killer, double now) {
    assert(reason == PDEATH_KILL_REMOVED && !killer && now == 100.0 && test_ptele_kills < 4);
    test_ptele_killed[test_ptele_kills++] = component;
}
static unsigned char test_ptele_fpc_is(void *self, int cls) {
    (void)self;
    return cls == PFSLOT_FPC_CLASS;
}
static void *test_ptele_fpc_next(void *self) {
    (void)self;
    return NULL;
}
static void test_ptele_make_fpc(void *player) {
    const int i = test_pslot3_of(test_pslot_singleton());
    assert(i >= 0 && player == test_pslot3_p[i] && pstk_scope_slot == (unsigned)i + 2);
    void *now = NULL;
    memcpy(&now, (unsigned char *)player + 0x200, 8);
    if (now) {
        return;
    }
    void *vt = test_ptele_fpc_vt, *fpc = test_ptele_fpc[i];
    memset(test_ptele_fpc[i], 0, sizeof(test_ptele_fpc[i]));
    memcpy(test_ptele_fpc[i], &vt, 8);
    memcpy((unsigned char *)player + 0x200, &fpc, 8);
}
static void test_ptele_pose(void *self, float *out, double time, unsigned char overwrite) {
    assert(time == 100.0 && overwrite == 1);
    ((unsigned char *)self)[PFSLOT_FPC_READY] = 1;
    memset(out, 0, 64);
    out[4] = out[9] = out[14] = 1.0f;
}
static unsigned test_ptele_entered;
static unsigned test_ptele_entered_scope;
static void *test_ptele_entered_singleton;
static void test_ptele_enter(void *player, void *suit, void *room, void *fourth, unsigned char fifth) {
    (void)player;
    (void)suit;
    (void)room;
    (void)fourth;
    (void)fifth;
    ++test_ptele_entered;
    test_ptele_entered_scope = pstk_scope_slot;
    test_ptele_entered_singleton = test_pslot_singleton();
}
/* The undock key's X4 calls: 715330's answer, TeleportTo and the notice as the module calls them. */
static int test_ptele_may_answer = 1;
static unsigned test_ptele_mays, test_ptele_notices;
static struct {
    void *player, *target;
    unsigned char a, b, c, d, last;
    double time;
    void *room, *offset;
    unsigned scope;
    void *singleton;
} test_ptele_tps[8];
static unsigned test_ptele_tp_count;
static int test_ptele_may(void *player, void *target, unsigned char control, unsigned char one) {
    (void)player;
    (void)target;
    assert(!control && one == 1);
    ++test_ptele_mays;
    return test_ptele_may_answer;
}
static unsigned char test_ptele_teleport(void *player, void *target, unsigned char a, unsigned char b,
                                         unsigned char c, unsigned char d, double time, void *room,
                                         void *offset, unsigned char last) {
    assert(test_ptele_tp_count < 8);
    test_ptele_tps[test_ptele_tp_count++] = (__typeof__(test_ptele_tps[0])){
            player, target, a, b, c, d, last, time, room, offset, pstk_scope_slot, test_pslot_singleton()};
    return 1;
}
static void test_ptele_notice(void *owner, unsigned action, unsigned kind, unsigned what, void *data) {
    assert(action == 0xd3u && kind == 8u && what == 0x4du && data == (void *)(pnat_base + PTELE_NOTICE_DATA));
    (void)owner;
    ++test_ptele_notices;
}
/* X4's answer at the window's first seat: slot 2's fighter docked (a continue of a save made at a pad), slot 3's not. */
static int test_ptele_first_docked = 1;
static int test_ptele_seat_docked(const unsigned char *ship) {
    return test_ptele_first_docked && ship == test_pslot3_ship[0];
}
static uint64_t test_ptele_reverse(uint64_t saved) {
    return saved == 0x3eaa7u ? 0x22fcc2u : saved == 0x3ce11u ? 0x7002u : 0;
} /* the bridge's, slot 3's home's */
static unsigned char *test_ptele_left;
static unsigned char *test_ptele_dock_left(unsigned char *ship) {
    (void)ship;
    return test_ptele_left;
}
static unsigned char test_ptele_isa_bay(void *c, int cls) {
    (void)c;
    return cls == 0x28;
}
static unsigned char test_ptele_isa_none(void *c, int cls) {
    (void)c;
    (void)cls;
    return 0;
}
/* Run just slot 2 with an intact guard in the fixture's mapped region. */
static int test_ptele_death_pass_of(unsigned slots, uint64_t tick) {
    const unsigned mask = pstk_slot_mask;
    const int installed = pdeath_guard_installed;
    unsigned char patch[sizeof(pdeath_guard_patched)];
    memcpy(patch, pdeath_guard_patched, sizeof(patch));
    memcpy(pdeath_guard_patched, X4B(pnat_base, PDEATH_GAME_OVER_CALL), sizeof(patch));
    pdeath_guard_installed = 1;
    pstk_slot_mask = slots;
    const int accepted = pdeath_pass(tick, NULL);
    pstk_slot_mask = mask;
    pdeath_guard_installed = installed;
    memcpy(pdeath_guard_patched, patch, sizeof(patch));
    return accepted;
}
static int test_ptele_death_pass(uint64_t tick) {
    return test_ptele_death_pass_of(2, tick);
}

/* Slot 2 has a valid saved room. An open presentation refuses its scope, so the whole death pass must
 * return the start failure before it can run the rest of the slot's turn. */
/* Whose ship holds the saved room, and that room's box: half sizes, centre, radius. */
static int test_pstart_players;
static float test_pstart_box[12];
static int test_pstart_ship(const unsigned char *ship) {
    assert(ship == test_ptele_carrier);
    return test_pstart_players;
}
static const float *test_pstart_bounds(const unsigned char *room) {
    (void)room;
    return test_pstart_box;
}
static int test_pstart_company(unsigned char *ship, unsigned char *own) {
    assert(ship == own);
    return test_pstart_players;
}
/* At the helm in travel mode at the save (slot 3, its controls in its hands): two ticks into the window it goes into it by
 * its own key's way, in its own scope; where X4 says its ship cannot, or without its controls, it rests. */
static unsigned test_pstart_sets, test_pstart_scope;
static unsigned char test_pstart_can;
static void test_pstart_setter(void *player, int activity) {
    ++test_pstart_sets;
    test_pstart_scope = pstk_scope_slot;
    memcpy((unsigned char *)player + UIREP_PLAYER_ACTIVITY, &activity, 4);
}
static unsigned char test_pstart_can_travel(void *ship) {
    return ship == pslots[3].ship && test_pstart_can;
}
static void **test_pstart_drive(void *ship, void **drive) {
    (void)ship;
    *drive = NULL;
    return drive;
}
static void test_pstart_told(unsigned k, const unsigned char *event) {
    assert(k == 3 && event);
}
static void test_pstart_travel(void) {
    pslot_slot *const x = &pslots[3];
    const __typeof__(uirep_fn) was = uirep_fn;
    const int armed = uirep_armed;
    unsigned char *const controller = x->controller;
    const uint64_t due = pilot_start + PSTART_LAG;
    _Static_assert(PSTART_ACTIVITY == UIREP_ACTIVITY_TRAVEL, "pilot_start: the travel activity");
    uirep_fn.set_activity = test_pstart_setter;
    uirep_fn.can_travel = test_pstart_can_travel;
    uirep_fn.drive = test_pstart_drive;
    uirep_activity_tell_test = test_pstart_told;
    uirep_armed = 1;
    (void)pdeath_take_events();
    for (unsigned way = 0; way < 4; way++) { /* its ship can, cannot, no controls, no replay */
        static const char *const whys[] = {"travel:3", "notravel:3", "notravel:3", "notravel:3"};
        test_pstart_can = way != 1;
        x->controller = way == 2 ? NULL : controller;
        uirep_armed = way != 3;
        test_pstart_sets = test_pstart_scope = 0;
        memset(&pstart[3], 0, sizeof(pstart[3]));
        pstart[3].kind = PSTART_TRAVEL;
        assert(pstart_pass(3, due - 1) && pstart[3].kind == PSTART_TRAVEL && !test_pstart_sets);
        assert(pstart_pass(3, due) && !pstart[3].kind && !pstk_scope_slot);
        assert(ptrv_activity(3) == !way && test_pstart_sets == !way && test_pstart_scope == (way ? 0u : 3u));
        const char *const e = pdeath_take_events();
        assert(e && !strcmp(e, whys[way]));
        memset(x->player + UIREP_PLAYER_ACTIVITY, 0, 4);
    }
    x->controller = controller;
    uirep_armed = armed;
    uirep_activity_tell_test = NULL;
    uirep_fn = was;
}
/* Player 1's own line in the save says travel mode: X4 has read the mode, no drive runs. Through the death module's whole
 * pass, as in the game: X4's start once, in the same step as the others', the mode never taken off; not with a drive that
 * runs, without the mode, with nobody there, or with the module off; where the ship cannot, only the event. */
static unsigned char test_pfirst_ship[0x400], test_pfirst_drive[UIREP_DRIVE_ACTIVE + 8], test_pfirst_can;
static unsigned test_pfirst_starts;
static uintptr_t test_pfirst_start(unsigned kind, void *ship, double duration) {
    int activity = 0;
    memcpy(&activity, pnat_player() + UIREP_PLAYER_ACTIVITY, 4);
    assert(kind == PTRV_KIND_START && ship == test_pfirst_ship && duration == 0.0 && !pstk_scope_slot &&
           activity == UIREP_ACTIVITY_TRAVEL);
    ++test_pfirst_starts;
    return 0;
}
static unsigned char test_pfirst_can_travel(void *ship) {
    return ship == test_pfirst_ship && test_pfirst_can;
}
static void **test_pfirst_drive_of(void *ship, void **drive) {
    *drive = ship == test_pfirst_ship ? test_pfirst_drive : NULL;
    return drive;
}
static void test_pfirst_setter(void *player, int activity) {
    (void)player;
    (void)activity;
    assert(!"player 1's mode is never set");
}
static void test_pstart_first_travel(void) {
    const __typeof__(uirep_fn) was = uirep_fn;
    const int armed = uirep_armed, installed = ptrv_installed, failed = pdeath_failed, suit = pveh_in_suit;
    const pilot_slot pilot = pilot_slots[0];
    const pdeath_slot death = pdeath_slots[0];
    const unsigned absent = pilot_absent;
    unsigned char *const flown = pnat_ship, *const player = pnat_player();
    const uint64_t due = pilot_start + PSTART_LAG, stop = pilot_stop;
    int activity = 0;
    assert(player && !pslots[1].seated);
    memcpy(&activity, player + UIREP_PLAYER_ACTIVITY, 4);
    memset(&pilot_slots[0], 0, sizeof(pilot_slots[0]));
    memset(&pdeath_slots[0], 0, sizeof(pdeath_slots[0]));
    pdeath_failed = pveh_in_suit = 0;
    pilot_stop = due + 8;
    pnat_ship = test_pfirst_ship;
    ptrv_target_test = test_pfirst_start;
    uirep_fn.set_activity = test_pfirst_setter;
    uirep_fn.can_travel = test_pfirst_can_travel;
    uirep_fn.drive = test_pfirst_drive_of;
    (void)pdeath_take_events();
    for (unsigned way = 0; way < 6; way++) { /* starts, cannot, runs already, no mode, nobody there, module off */
        static const char *const whys[] = {"travel:1", "notravel:1", NULL, NULL, NULL, NULL};
        const int mode = way == 3 ? 0 : UIREP_ACTIVITY_TRAVEL;
        test_pfirst_can = way != 1;
        test_pfirst_drive[UIREP_DRIVE_ACTIVE] = way == 2;
        memcpy(player + UIREP_PLAYER_ACTIVITY, &mode, 4);
        pilot_absent = way == 4 ? 1u : 0u;
        uirep_armed = 1;
        ptrv_installed = way != 5;
        test_pfirst_starts = 0;
        assert(test_ptele_death_pass_of(1, due - 1) && !test_pfirst_starts && !pdeath_take_events());
        assert(test_ptele_death_pass_of(1, due) && test_pfirst_starts == !way);
        const char *const e = pdeath_take_events();
        assert(whys[way] ? e && !strcmp(e, whys[way]) : !e);
        assert(test_ptele_death_pass_of(1, due + 1) && test_pfirst_starts == !way && !pdeath_take_events());
        int after = -1;
        memcpy(&after, player + UIREP_PLAYER_ACTIVITY, 4);
        assert(after == mode);
    }
    memcpy(player + UIREP_PLAYER_ACTIVITY, &activity, 4);
    ptrv_target_test = NULL;
    ptrv_installed = installed;
    uirep_armed = armed;
    uirep_fn = was;
    pilot_absent = absent;
    pnat_ship = flown;
    pilot_stop = stop;
    pdeath_failed = failed;
    pveh_in_suit = suit;
    pdeath_slots[0] = death;
    pilot_slots[0] = pilot;
    printf("travel mode of player 1 after a load: its drive starts with the others' PASS\n");
}
static void test_ptele_start_refusal(void) {
    const pstart_slot pending = pstart[2];
    const LONG64 refused = pslots[2].refused;
    const int failed = pdeath_failed;
    const char *why = pdeath_why, *stage = pdeath_stage;
    pdeath_failed = 0;
    pdeath_why = "-";
    const LONG open = InterlockedExchange(&pres_open, 1);
    const int accepted = test_ptele_death_pass(pilot_start + PSTART_LAG);
    InterlockedExchange(&pres_open, open);
    assert(!accepted && !pdeath_failed && !strcmp(pdeath_why, "start_scope"));
    assert(!pstart[2].kind && pslots[2].refused == refused + 1 && !pslots[2].walking);
    InterlockedExchange64(&pslots[2].refused, refused);
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
    pstart[2] = pending;
}

/* The player is already in the home cockpit while the slot still records the old suit. The home
 * ship's zero hull must not trigger a second transition in the same turn. */
static void test_ptele_taken_turn(void) {
    const pslot_slot seat = pslots[2];
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const uint64_t homes = pvehk_homes, taken = pvehk_taken_in, tick = pilot_start + PSTART_LAG;
    const char *stage = pdeath_stage, *why = pdeath_why;
    const int failed = pdeath_failed;
    unsigned char *suit = test_pslot3_ship[0];
    const unsigned char life = suit[PDEATH_LIFECYCLE];
    assert(!pdeath_event_length && *(double *)(test_ptele_home[0] + PDEATH_HULL) == 0.0);
    test_ptele_post_count = 0;
    pdeath_failed = 0;
    suit[PDEATH_LIFECYCLE] = 1;
    pslots[2].ship = pilot_slots[1].object = suit;
    pslots[2].room = test_pslot3_room[0];
    pslots[2].runtime = pilot_slots[1].runtime = test_ptele_ids[2];
    pdeath_slots[1] = (pdeath_slot){.out = 2, .home = test_ptele_ids[0], .dock_tick = tick};
    assert(test_ptele_death_pass(tick) && pvehk_taken_in == taken + 1 && pvehk_homes == homes + 1);
    assert(!pdeath_slots[1].out && !pdeath_slots[1].lost && !pilot_slots[1].dead && pilot_slots[1].seen &&
           pilot_slots[1].found == test_ptele_home[0] && pslots[2].seated && pslots[2].ship == seat.ship);
    const char *events = pdeath_take_events();
    assert(events && !strcmp(events, "home:2"));
    suit[PDEATH_LIFECYCLE] = life;
    pslots[2] = seat;
    pilot_slots[1] = pilot;
    pdeath_slots[1] = death;
    pvehk_homes = homes;
    pvehk_taken_in = taken;
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
}

static void *test_ptele_given_owner(void *object) {
    return tfp_faction(object == test_ptele_home[0] ? 0 : 1);
}
/* The ship slot 2 flew last is player 1's company's now (they gave it away) and is shot to pieces at once, while they
 * stand on the bridge: they let go of it where they stand, no loss, no death, no spacesuit; a step later nothing more.
 * Inside that ship they keep it. */
static void test_ptele_given_turn(unsigned char *P2, unsigned char *bridge) {
    static const unsigned order[TFP_NODES] = {5, 3, 7, 0, 1, 2, 4, 6, 8};
    pslot_slot *x = &pslots[2];
    const pslot_slot seat = *x;
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const uint64_t tick = pilot_start + PSTART_LAG;
    const char *const stage = pdeath_stage, *const why = pdeath_why;
    const int failed = pdeath_failed;
    const __typeof__(fpres_anchor_test) anchor = fpres_anchor_test;
    const __typeof__(uitrade_owner_fn) owner = uitrade_owner_fn;
    const __typeof__(uirep_post_ship_test) post = uirep_post_ship_test;
    unsigned char *const home = test_ptele_home[0];
    const double whole = 1000.0, none = 0.0;
    void *vector[3];
    memcpy(vector, P2 + 0x308, sizeof(vector));
    tfp_build(order);
    fpres_anchor_test = tfp_anchor;
    uitrade_owner_fn = test_ptele_given_owner;
    uirep_post_ship_test = test_uirep_post_ship;
    memset(test_uirep_post, 0, sizeof(test_uirep_post));
    assert(uitrade_company_keep(2, "x4lan_player2") == 1 && uitrade_ship_given(2, home));
    pdeath_failed = 0;
    pilot_slots[1].seen = 1;
    pilot_slots[1].dead = 0;
    pilot_slots[1].found = home;
    /* They stand in it: kept (its new owner's gift is refused then, a ship taken by boarding is not). */
    memcpy(home + PDEATH_HULL, &whole, sizeof(whole));
    *(void **)(P2 + 0x70) = x->walk_room = test_ptele_home_room[0];
    assert(test_ptele_death_pass(tick) && x->ship == home && pilot_slots[1].runtime == 0x7001u &&
           !pdeath_take_events());
    /* On the bridge, and its hull is gone in the same step. */
    *(void **)(P2 + 0x70) = x->walk_room = bridge;
    memcpy(home + PDEATH_HULL, &none, sizeof(none));
    assert(test_ptele_death_pass(tick + 1) && !pdeath_failed);
    const char *events = pdeath_take_events();
    assert(events && !strcmp(events, "given:2"));
    assert(!pdeath_slots[1].lost && !pdeath_slots[1].suit_tick && !pilot_slots[1].dead && !(pdeath_dead & 2u));
    assert(x->seated && x->walking && pfslots[2].walking && !x->ship && !x->room && !x->runtime &&
           !x->controller && x->walk_room == bridge && pslot_at(x) == bridge && *(void **)(P2 + 0x70) == bridge);
    assert(!pilot_slots[1].runtime && !pilot_slots[1].object && !pilot_slots[1].resolved && !pilot_slots[1].seen);
    assert(*(void **)(P2 + 0x308) == (void *)&x->vector[0] && *(void **)(P2 + 0x310) == (void *)&x->vector[0] &&
           !x->vector[seat.post] && pslot_enter(2) && pslot_leave(2) && !pslot_leave_last);
    assert(!pslot_ship_dying(x) && test_ptele_death_pass(tick + 2) && !pdeath_take_events() && x->walking);
    assert(!pslot_let_go(2) && !pslot_let_go(1)); /* nothing to let go of */
    assert(uitrade_company_keep(2, "") == 1);
    uirep_post_ship_test = post;
    uitrade_owner_fn = owner;
    fpres_anchor_test = anchor;
    pslots[2] = seat;
    pilot_slots[1] = pilot;
    pdeath_slots[1] = death;
    memcpy(P2 + 0x308, vector, sizeof(vector));
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
}
/* The empty ship slot 2 flew last is shot to pieces while they stand on the bridge of another one: an asset is lost, they
 * walk on without a ship, as X4's player does: no death, no spacesuit at the wreck. The bridge goes in the same step:
 * stranded, as before. */
static void test_ptele_lost_turn(unsigned char *P2, unsigned char *bridge) {
    pslot_slot *x = &pslots[2];
    const pslot_slot seat = *x;
    const pfslot_slot foot = pfslots[2];
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const uint64_t tick = pilot_start + PSTART_LAG;
    const char *const stage = pdeath_stage, *const why = pdeath_why;
    const int failed = pdeath_failed;
    const __typeof__(pdeath_dead) dead = pdeath_dead;
    unsigned char *const home = test_ptele_home[0];
    unsigned char flag = P2[PFOOT_PLAYER_FLAG];
    const double none = 0.0;
    void *vector[3], *parent = *(void **)(P2 + 0x70);
    memcpy(vector, P2 + 0x308, sizeof(vector));
    assert(!uitrade_ship_given(2, home));
    for (unsigned going = 0; going < 2; going++) {
        pdeath_failed = 0;
        pilot_slots[1].seen = 1;
        pilot_slots[1].dead = 0;
        pilot_slots[1].found = home;
        *(void **)(P2 + 0x70) = x->walk_room = bridge;
        memcpy(home + PDEATH_HULL, &none, sizeof(none));
        bridge[PFBODY_LIFECYCLE] = (unsigned char)going;
        assert(test_ptele_death_pass(tick + going) && !pdeath_failed);
        const char *events = pdeath_take_events();
        assert(events && !strncmp(events, going ? "lost:2" : "lost:2,walkson:2", going ? 6 : 16));
        assert(going == !strstr(events, "walkson"));
        assert(pdeath_slots[1].losses == death.losses + 1 && pdeath_slots[1].deaths == death.deaths);
        assert(pdeath_cause_ships[1] == 0x7001u && !x->ship && !pilot_slots[1].runtime);
        if (!going) {
            assert(!pdeath_slots[1].lost && !pdeath_slots[1].suit_tick && !pilot_slots[1].dead &&
                   !(pdeath_dead & 2u));
            assert(x->seated && x->walking && pfslots[2].walking && pslot_at(x) == bridge && !x->controller &&
                   *(void **)(P2 + 0x70) == bridge && pslot_enter(2) && pslot_leave(2) && !pslot_leave_last);
            assert(test_ptele_death_pass(tick + 1) && !pdeath_take_events() && x->walking);
        } else {
            assert(pdeath_slots[1].lost && pilot_slots[1].dead && (pdeath_dead & 2u) && !x->seated &&
                   !x->walking && !pfslots[2].walking);
        }
        bridge[PFBODY_LIFECYCLE] = 0;
        pslots[2] = seat;
        pfslots[2] = foot;
        pilot_slots[1] = pilot;
        pdeath_slots[1] = death;
        pdeath_dead = dead;
        *(void **)(P2 + 0x70) = parent;
        memcpy(P2 + 0x308, vector, sizeof(vector));
        P2[PFOOT_PLAYER_FLAG] = flag;
    }
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
}

/* No seat of X4's to stand up from in this scene: they stay where they stand. */
static int test_ptele_no_seat(int position) {
    (void)position;
    return PFSLOT_CONN_NONE;
}
/* The same with a LARGE ship, which X4 keeps as a wreck: known under its number, its life byte 0, its hull whole again, only
 * its state is 1 (pilot_death/wreck.rs). On foot on the bridge of another ship slot 2 walks on without a ship. At a post of
 * that ship they get up first and walk on, for a small ship's end too: no death, they sat safe in another ship. While the
 * own ship lives, or is being built (state 2), nothing happens to either. */
static void test_ptele_wreck_turn(unsigned char *P2, unsigned char *bridge) {
    enum { ALIVE, BUILT, WRECK, GONE };
    pslot_slot *x = &pslots[2];
    const pslot_slot seat = *x;
    const pfslot_slot foot = pfslots[2];
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const uint64_t tick = pilot_start + PSTART_LAG;
    const char *const stage = pdeath_stage, *const why = pdeath_why;
    const int failed = pdeath_failed;
    const __typeof__(pdeath_dead) dead = pdeath_dead;
    unsigned char *const home = test_ptele_home[0];
    static unsigned char other[0x1000]; /* the ship whose post it is */
    const unsigned char flag = P2[PFOOT_PLAYER_FLAG];
    const double whole = 1000.0, none = 0.0;
    const uint32_t states[] = {[ALIVE] = 0, [BUILT] = 2, [WRECK] = 1, [GONE] = 0}, sound = 0;
    void *vector[3], *parent = *(void **)(P2 + 0x70);
    int position = 0;
    int (*const time_was)(double *) = pnat_fn.time;
    int (*const type_was)(int) = pfslot_fn.conn_type;
    pnat_fn.time = test_pnat_time;
    pfslot_fn.conn_type = test_ptele_no_seat;
    memcpy(vector, P2 + 0x308, sizeof(vector));
    memcpy(&position, P2 + PFSLOT_POSITION, 4);
    for (unsigned post = 0; post < 2; post++) {
        for (unsigned end = ALIVE; end <= GONE; end++) {
            pdeath_failed = 0;
            pilot_slots[1].seen = 1;
            pilot_slots[1].dead = 0;
            pilot_slots[1].found = home;
            *(void **)(P2 + 0x70) = x->walk_room = bridge;
            memcpy(home + PDEATH_HULL, end == GONE ? &none : &whole, sizeof(whole));
            memcpy(home + X4_CAM_CULL_COMP_STATE_OFFSET, &states[end], 4);
            if (post) {
                assert(pfslot_sit_post_aboard(2, 5, other) && !x->walking && x->aboard == other);
            }
            const LONG64 stood = pfslots[2].stood;
            const int passed = test_ptele_death_pass(tick + 2 * post) && !pdeath_failed;
            if (!passed) {
                printf("wreck turn: post=%u end=%u why=%s foot=%s\n", post, end, pdeath_why, pfslot_why);
            }
            assert(passed);
            const char *events = pdeath_take_events();
            if (end <= BUILT) {
                assert(!events && x->ship == home && x->walking == !post && x->aboard == (post ? other : NULL));
            } else {
                assert(events && !strncmp(events, "lost:2,walkson:2", 16));
                assert(pdeath_slots[1].losses == death.losses + 1 && pdeath_slots[1].deaths == death.deaths);
                assert(!pdeath_slots[1].lost && !pdeath_slots[1].suit_tick && !pilot_slots[1].dead &&
                       !(pdeath_dead & 2u));
                assert(pfslots[2].stood == stood + (LONG64)post);
                assert(x->seated && x->walking && pfslots[2].walking && !x->ship && !x->aboard && !x->at_post &&
                       !x->docked && !x->controller && pslot_at(x) == bridge && view_walks_shipless(2));
                /* once: the wreck stays where it is, and is nobody's ship now */
                assert(!pilot_slots[1].runtime && test_ptele_death_pass(tick + 1 + 2 * post) &&
                       !pdeath_take_events() && x->walking && !pdeath_failed);
            }
            memcpy(home + X4_CAM_CULL_COMP_STATE_OFFSET, &sound, 4);
            pslots[2] = seat;
            pfslots[2] = foot;
            pilot_slots[1] = pilot;
            pdeath_slots[1] = death;
            pdeath_dead = dead;
            *(void **)(P2 + 0x70) = parent;
            memcpy(P2 + 0x308, vector, sizeof(vector));
            memcpy(P2 + PFSLOT_POSITION, &position, 4);
            P2[PFOOT_PLAYER_FLAG] = flag;
        }
    }
    pnat_fn.time = time_was;
    pfslot_fn.conn_type = type_was;
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
}

/* X4 does not let slot 2 get up from its post as its own small ship ends. What the world decides (the clock, the scope's
 * conditions, no controller, no first update) is the death as before that cure: the game goes on and P_k did not get up.
 * What one PC may have alone (its own presentation open, a fault inside X4's stand-up) stops the game as any failed one. */
static int test_ptele_no_time(double *now) {
    (void)now;
    return 0;
}
static void test_ptele_no_fpc(void *player) {
    (void)player;
}
static void test_ptele_fault_fpc(void *player) {
    (void)player;
    RaiseException(EXCEPTION_ACCESS_VIOLATION, 0, 0, NULL);
}
static void test_ptele_no_update(void *self, float *out, double time, unsigned char overwrite) {
    (void)self;
    (void)time;
    (void)overwrite;
    memset(out, 0, 64);
}
static void test_ptele_refused_turn(unsigned char *P2, unsigned char *bridge) {
    enum { CLOCK, SCOPE, NO_FPC, NO_UPDATE, SCREEN, FAULT, ENDS };
    static const char *const reasons[ENDS] = {"owner_time", "owner_scope", "slot_fpc", "slot_fpc_first_update",
                                              "owner_scope", "slot_stand_fault"};
    pslot_slot *x = &pslots[2];
    const pslot_slot seat = *x;
    const pfslot_slot foot = pfslots[2];
    const pilot_slot pilot = pilot_slots[1];
    const pdeath_slot death = pdeath_slots[1];
    const uint64_t tick = pilot_start + PSTART_LAG;
    const char *const stage = pdeath_stage, *const why = pdeath_why;
    const char *const foot_stage = pfslot_stage, *const foot_why = pfslot_why, *const last_why = pfoot_why;
    const int failed = pdeath_failed, foot_failed = pfslot_failed, last_failed = pfoot_failed;
    const __typeof__(pdeath_dead) dead = pdeath_dead;
    const __typeof__(pfslot_fn) calls = pfslot_fn;
    int (*const time_was)(double *) = pnat_fn.time;
    unsigned char *const home = test_ptele_home[0];
    static unsigned char other[0x1000]; /* the ship whose post it is */
    unsigned char fpc_was[sizeof(test_ptele_fpc[0])];
    const unsigned char flag = P2[PFOOT_PLAYER_FLAG];
    const double none = 0.0;
    double hull = 0.0;
    void *vector[3], *parent = *(void **)(P2 + 0x70), *fpc = *(void **)(P2 + 0x200);
    int position = 0;
    memcpy(fpc_was, test_ptele_fpc[0], sizeof(fpc_was));
    memcpy(vector, P2 + 0x308, sizeof(vector));
    memcpy(&position, P2 + PFSLOT_POSITION, 4);
    memcpy(&hull, home + PDEATH_HULL, sizeof(hull));
    for (unsigned end = CLOCK; end < ENDS; end++) {
        pdeath_failed = pfslot_failed = pfoot_failed = 0;
        pdeath_why = pfslot_why = pfoot_why = "-";
        pilot_slots[1].seen = 1;
        pilot_slots[1].dead = 0;
        pilot_slots[1].found = home;
        *(void **)(P2 + 0x70) = x->walk_room = bridge;
        memcpy(home + PDEATH_HULL, &none, sizeof(none));
        assert(pfslot_sit_post_aboard(2, 5, other) && !x->walking && x->aboard == other);
        pnat_fn.time = end == CLOCK ? test_ptele_no_time : test_pnat_time;
        pfslot_fn.conn_type = test_ptele_no_seat;
        if (end == SCOPE) {
            x->length = 0;
        }
        if (end == NO_FPC || end == NO_UPDATE) {
            *(void **)(P2 + 0x200) = NULL;
        }
        if (end == NO_FPC) {
            pfslot_fn.make_fpc = test_ptele_no_fpc;
        } else if (end == NO_UPDATE) {
            pfslot_fn.pose = test_ptele_no_update;
        } else if (end == FAULT) {
            pfslot_fn.make_fpc = test_ptele_fault_fpc;
        }
        pres_open = end == SCREEN;
        const LONG64 stood = pfslots[2].stood, refused = pfslot_lost_refused;
        const int passed = test_ptele_death_pass(tick + end) && !pdeath_failed;
        pres_open = 0;
        const char *const events = pdeath_take_events();
        const int stops = end >= SCREEN;
        if (passed == stops) {
            fprintf(stderr, "Assertion of the refused turn: end=%u passed=%d why=%s foot=%s events=%s\n", end, passed,
                    pdeath_why, pfslot_why, events ? events : "-");
        }
        assert(passed == !stops && pfslots[2].stood == stood && !pstk_scope_slot);
        if (stops) { /* they sit where they sat */
            assert(*(void **)(P2 + 0x70) == bridge && x->seated && x->aboard == other);
            assert(!events && pfslot_failed && pfoot_failed && !strcmp(pfslot_why, reasons[end]) &&
                   pfslot_lost_refused == refused && pdeath_slots[1].deaths == death.deaths && !pilot_slots[1].dead);
        } else {
            assert(events && !strncmp(events, "refused:2,die:2", 15));
            assert(!pfslot_failed && !pfoot_failed && !strcmp(pfslot_why, "-") && !strcmp(pfoot_why, "-") &&
                   pfslot_stage == foot_stage);
            assert(pfslot_lost_refused == refused + 1 && !strcmp(pfslot_lost_why, reasons[end]));
            assert(pdeath_slots[1].deaths == death.deaths + 1 && pdeath_slots[1].losses == death.losses &&
                   pilot_slots[1].dead && (pdeath_dead & 2u) && !x->walking);
            /* as after every death: out of the seat and the room */
            assert(!x->seated && !x->aboard && !x->ship && !*(void **)(P2 + 0x70));
        }
        pfslot_stage = foot_stage;
        pfslot_fn = calls;
        pslots[2] = seat;
        pfslots[2] = foot;
        pilot_slots[1] = pilot;
        pdeath_slots[1] = death;
        pdeath_dead = dead;
        *(void **)(P2 + 0x70) = parent;
        *(void **)(P2 + 0x200) = fpc;
        memcpy(test_ptele_fpc[0], fpc_was, sizeof(fpc_was));
        memcpy(P2 + 0x308, vector, sizeof(vector));
        memcpy(P2 + PFSLOT_POSITION, &position, 4);
        P2[PFOOT_PLAYER_FLAG] = flag;
    }
    memcpy(home + PDEATH_HULL, &hull, sizeof(hull));
    pnat_fn.time = time_was;
    pdeath_stage = stage;
    pdeath_why = why;
    pdeath_failed = failed;
    pfslot_why = foot_why;
    pfoot_why = last_why;
    pfslot_failed = foot_failed;
    pfoot_failed = last_failed;
}

static void test_pilot_teleport_slots(unsigned char *region, unsigned char *p1) {
    const uint64_t saved_issued = stats.issued, saved_start = pilot_start, saved_stop = pilot_stop;
    const unsigned saved_slot = stats.slot, saved_mode = pnat_mode, saved_mask = pfbody_mask;
    const int saved_bodies = pfbody_armed, saved_events = pvehk_events_on, saved_death = pdeath_armed;
    const pfbody_connect_fn saved_connect = pfbody_connect;
    const void *const saved_filter = pfbody_filter;
    unsigned char *saved_cams[2];
    memcpy(saved_cams, test_pnat_universe + PFBODY_CAMERAS, 16);
    unsigned char *saved_p1_camera = NULL;
    memcpy(&saved_p1_camera, p1 + PFBODY_CAMERA, 8);
    test_pslot_reset();
    test_pslot3_made = 0;
    test_pslot3_row_count = 0;
    pview_slot_player = NULL;
    pdeath_armed = 0;
    pfbody_mask = 0;
    void **cvt = (void **)(region + PSLOT_VTABLE);
    cvt[49] = (void *)test_pslot3_assist;
    cvt[50] = (void *)test_pslot3_mode;
    void *const saved_c_is = cvt[3], *const saved_c_next = cvt[20];
    cvt[3] = (void *)test_pchair_c_is;
    cvt[20] = (void *)test_pchair_c_next;
    vps_create = test_pslot3_factory;
    pnat_fn.controller = test_pslot3_controller_of;
    pslot_fn.take = test_pslot3_take;
    pslot_fn.release = test_pslot3_release;
    pslot_fn.update = test_pslot3_update;
    test_pslot3_ship_vt[PSLOT_TAKE] = (void *)test_pslot3_take;
    test_pslot3_ship_vt[PSLOT_RELEASE] = (void *)test_pslot3_release;
    test_pslot3_ship_vt[PSLOT_IS_CLASS] = (void *)test_ptele_ship_is;
    test_pslot3_room_vt[PSLOT_IS_CLASS] = (void *)test_pslot3_is_room;
    for (unsigned i = 0; i < 2; i++) {
        void *svt = test_pslot3_ship_vt, *rvt = test_pslot3_room_vt, *room = test_pslot3_room[i],
             *ship = test_pslot3_ship[i];
        memset(test_pslot3_ship[i], 0, 0x500);
        memcpy(test_pslot3_ship[i], &svt, 8);
        memcpy(test_pslot3_ship[i] + PSLOT_ROOM, &room, 8);
        test_pslot3_ship[i][0xd1] = 1;
        memset(test_pslot3_room[i], 0, 0x400);
        memcpy(test_pslot3_room[i], &rvt, 8);
        memcpy(test_pslot3_room[i] + 0x70, &ship, 8);
        pilot_slots[i + 1].resolved = 1;
        pilot_slots[i + 1].object = test_pslot3_ship[i];
        pilot_slots[i + 1].player = 0;
        pilot_slots[i + 1].dead = 0;
    }
    pilot_slot_count = 3;
    stats.slot = 3;
    pnat_mode = PNAT_MODE_STOCK;
    const uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    pilot_stop = take + 100;
    assert(pslot_arm_using(7) && pslot_mask == 6 && pslot_construct_all(take) && test_pslot3_made == 2);
    pfslot_armed = 1;
    stats.issued = take - 1;
    /* The window's first seat (take-1) of a ship that is docked (a continued session, player 2's fighter on an
     * NPC transport's pad; X4 makes no controller for its take, 161 take_controller on both clients): the docked seat, no
     * take, C_k's vtable ready; slot 3's ship in space: taken as before. Once X4 says slot 2's ship is out, the pass takes
     * its controls under that vtable. */
    {
        int (*const docked_was)(const unsigned char *) = pfslot_ship_docked_test;
        const LONG64 docked_seats = pslot_docked_seats;
        pfslot_ship_docked_test = test_ptele_seat_docked;
        test_ptele_first_docked = 1;
        assert(pslot_seat_all(take) && pslots[2].seated && pslots[3].seated && test_pslot_singleton() == p1 &&
               !pstk_scope_slot);
        assert(pslots[2].docked && pslots[2].dock_checked && !pslots[2].controller &&
               !*(void **)(test_pslot3_ship[0] + 0x200) && pslots[2].vt.slots[0] == pslot_thunks[0] &&
               pslot_docked_seats == docked_seats + 1);
        assert(!pslots[3].docked && pslots[3].controller == test_pslot3_c[1]);
        assert(pfslot_undocked() && pslots[2].docked); /* still docked: nothing */
        test_ptele_first_docked = 0;
        assert(pfslot_undocked() && !pslots[2].docked && pslots[2].controller == test_pslot3_c[0] &&
               *(void **)test_pslot3_c[0] == (void *)&pslots[2].vt.slots[0] && test_pslot_singleton() == p1 &&
               !pstk_scope_slot);
        {
            char row[4096];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " docked_seats="));
        }
        pfslot_ship_docked_test = docked_was;
    }
    test_pstart_travel();
    test_pstart_first_travel();
    unsigned char *const P2 = test_pslot3_p[0], *const P3 = test_pslot3_p[1],
                         *const bridge = test_ptele_bridge;
    /* The war transport (ID 0x3ca0) and its bridge (a cockpit, in the world, ID 0x22fcc2); each fighter under the transport's
     * dock room (0x4400); the fighters' IDs and their cockpits'. */
    {
        void *vt = test_ptele_bridge_vt, *carrier = test_ptele_carrier, *dock = test_ptele_dock;
        memset(test_ptele_bridge, 0, sizeof(test_ptele_bridge));
        memset(test_ptele_carrier, 0, sizeof(test_ptele_carrier));
        memset(test_ptele_dock, 0, sizeof(test_ptele_dock));
        test_ptele_bridge_vt[PSLOT_IS_CLASS] = (void *)test_ptele_bridge_is;
        memcpy(bridge, &vt, 8);
        *(uint64_t *)(bridge + 8) = 0x22fcc2u;
        bridge[PFBODY_PLACED] = 1;
        memcpy(bridge + 0x70, &carrier, 8);
        vt = test_ptele_carrier_vt;
        test_ptele_carrier_vt[PSLOT_IS_CLASS] = (void *)test_ptele_carrier_is;
        memcpy(test_ptele_carrier, &vt, 8);
        *(uint64_t *)(test_ptele_carrier + 8) = 0x3ca0u;
        vt = test_ptele_dock_vt;
        test_ptele_dock_vt[PSLOT_IS_CLASS] = (void *)test_ptele_dock_is;
        memcpy(test_ptele_dock, &vt, 8);
        *(uint64_t *)(test_ptele_dock + 8) = 0x4400u;
        test_ptele_dock[PFBODY_PLACED] = 1;
        memcpy(test_ptele_dock + 0x70, &carrier, 8);
        for (unsigned i = 0; i < 2; i++) {
            memcpy(test_pslot3_ship[i] + 0x70, &dock, 8);
            *(uint64_t *)(test_pslot3_ship[i] + 8) = 0x3d85bu + i;
            *(uint64_t *)(test_pslot3_room[i] + 8) = 0x3d862u + i;
        }
    }
    /* Both slots stood up (the seat's controller released in its scope, as the stand-up does) and walk, parked. */
    for (unsigned k = 2; k <= 3; k++) {
        pslot_slot *x = &pslots[k];
        pfslot_slot *f = &pfslots[k];
        assert(pslot_enter(k));
        assert(InterlockedCompareExchangePointer((void *volatile *)x->controller, pnat_base + PSLOT_VTABLE,
                                                 &x->vt.slots[0]) == (void *)&x->vt.slots[0]);
        test_pslot3_release(x->ship);
        x->controller = NULL;
        assert(pslot_leave(k));
        memset(test_ptele_fpc[k - 2], 0, sizeof(test_ptele_fpc[k - 2]));
        x->walking = 1;
        f->walking = 1;
        f->fpc = test_ptele_fpc[k - 2];
    }
    /* Arming: after the foot slots and the bodies, X4's functions there, the entry X4's own. */
    ptele_original = test_ptele_x4;
    ptele_room_ok_test = test_ptele_room_ok;
    ptele_room_handler = NULL;
    ptele_set_camera = NULL;
    {
        void *h = X4P(PTELE_HANDLER);
        memcpy(X4P(PTELE_ENTRY), &h, 8);
    }
    pfslot_armed = 0;
    assert(!ptele_arm_using() && !strcmp(pstk_arm_why, "teleport_without_foot_slots"));
    pfslot_armed = 1;
    pfbody_armed = 0;
    assert(!ptele_arm_using() && !strcmp(pstk_arm_why, "teleport_without_bodies"));
    pfbody_armed = 1;
    assert(!ptele_arm_using() && !strcmp(pstk_arm_why, "teleport_functions") && !ptele_armed);
    ptele_room_handler = test_ptele_room;
    ptele_set_camera = test_ptele_set_camera;
    assert(ptele_arm_using() && ptele_armed && ptele_installed && ptele_arm_using() &&
           pslot_moved_note == ptele_moved && ptele_fade_site);
    {
        void *entry = NULL;
        memcpy(&entry, X4P(PTELE_ENTRY), 8);
        assert(entry == (void *)ptele_handler);
    }
    assert(ptele_pass(take) && !strcmp(ptele_stage, "live"));
    pvehk_events_on = 1;
    pvehk_event_test = test_ptele_event;
    __attribute__((
            aligned(16))) float place[16] = {12.5f, 1.0f, -40.0f, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0},
                                place3[16] = {13.5f, 1.0f, -40.0f, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    stats.issued = take + 5;
    /* Slot 2, delivered outside any scope: moved in its own scope (P_2 the singleton), its upward pointer and walk_room the
     * bridge, X4's 55d2a0 with the event's place (1, 1); no X4 handler, no camera, this client's cameras as they were;
     * MD: the object and the room deferred, then the teleport at once with X4's flag, all in scope 2. */
    {
        test_ptele_x4_count = test_ptele_room_count = test_ptele_post_count = 0;
        (void)ptele_take_rows();
        test_ptele_dispatch(P2, P2, bridge, place, 0, 1, 0);
        pslot_slot *x = &pslots[2];
        const test_ptele_call *c = &test_ptele_room_calls[0];
        assert(*(void **)(P2 + 0x70) == bridge && x->walk_room == bridge && pslot_at(x) == bridge &&
               !test_ptele_x4_count && test_ptele_room_count == 1);
        assert(c->self == P2 && c->target == P2 && c->room == bridge && c->place == place && c->a == 1 &&
               c->b == 1 && c->scope == 2 && c->singleton == P2 && c->parent == bridge && c->time == 100.0);
        assert(!*(void **)(P2 + PFBODY_CAMERA) &&
               !memcmp(test_pnat_universe + PFBODY_CAMERAS, saved_cams, 16) && !pstk_scope_slot &&
               test_pslot_singleton() == p1);
        assert(test_ptele_post_count == 3);
        assert(test_ptele_posts[0].vtable == PVEHK_EVENT_OBJECT && test_ptele_posts[0].first == 0x3d85bu &&
               test_ptele_posts[0].second == 0x3ca0u && test_ptele_posts[0].player == P2);
        assert(test_ptele_posts[1].vtable == PVEHK_EVENT_ROOM && test_ptele_posts[1].first == 0x4400u &&
               test_ptele_posts[1].second == 0x22fcc2u);
        assert(test_ptele_posts[2].vtable == PVEHK_EVENT_TELEPORT && test_ptele_posts[2].first == 0x4400u &&
               test_ptele_posts[2].second == 0x22fcc2u && test_ptele_posts[2].flag == 1 &&
               test_ptele_posts[2].scope == 2 && test_ptele_posts[2].player == P2);
        assert(ptele_applied == 1 && ptele_slots[2].applied == 1 && ptele_slots[2].room == 0x22fcc2u &&
               ptele_digest != PTELE_DOMAIN);
        const char *rows = ptele_take_rows();
        assert(rows && strstr(rows, "slot=2 tick=") &&
               strstr(rows, " room=22fcc2 from=4400 at=12.500,1.000,-40.000 flags=0/1/0 applied") &&
               !ptele_take_rows());
        assert(pslot_enter(2) &&
               pslot_leave(2)); /* the scope's exit check takes the bridge as slot 2's room */
    }
    /* Slot 3 in the same tick, delivered inside its own scope (the event order's delivery): nothing nested, the scope still
     * open after it; slot 2 stays where it is. Both walk on the bridge. */
    {
        test_ptele_room_count = test_ptele_post_count = 0;
        const uint64_t digest = ptele_digest;
        assert(pslot_enter(3));
        test_ptele_dispatch(P3, P3, bridge, place3, 0, 1, 0);
        assert(pstk_scope_slot == 3 && test_pslot_singleton() == P3 && pslot_leave(3));
        assert(*(void **)(P3 + 0x70) == bridge && pslots[3].walk_room == bridge &&
               test_ptele_room_count == 1 && test_ptele_room_calls[0].scope == 3 &&
               test_ptele_room_calls[0].singleton == P3 && test_ptele_room_calls[0].place == place3 &&
               !test_ptele_x4_count);
        assert(*(void **)(P2 + 0x70) == bridge && pslots[2].walk_room == bridge && ptele_applied == 2 &&
               ptele_slots[3].applied == 1 && ptele_digest != digest);
        assert(test_ptele_post_count == 3 && test_ptele_posts[0].player == P3 &&
               test_ptele_posts[0].first == 0x3d85cu && test_ptele_posts[2].scope == 3);
        const char *rows = ptele_take_rows();
        assert(rows && strstr(rows, "slot=3 ") && strstr(rows, " at=13.500,1.000,-40.000 ") &&
               strstr(rows, " applied"));
    }
    /* Slot 2's event while slot 3's scope is open: held (X4 asks again next frame), nothing moved. */
    {
        test_ptele_room_count = 0;
        assert(pslot_enter(3));
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        assert(pslot_leave(3));
        assert(*(void **)(P2 + 0x70) == bridge && !test_ptele_room_count && !test_ptele_x4_count &&
               ptele_held == 1 && ptele_slots[2].held == 1);
        const char *rows = ptele_take_rows();
        assert(rows && strstr(rows, "slot=2 ") && strstr(rows, " held:scope"));
    }
    /* Slot 1 (X4's own player) and a target that is not the listener: X4's handler, as it was called. */
    {
        test_ptele_dispatch(p1, p1, bridge, place, 0, 1, 0);
        assert(test_ptele_x4_count == 1 && test_ptele_x4_calls[0].self == p1 &&
               test_ptele_x4_calls[0].room == bridge && test_ptele_x4_calls[0].place == place &&
               test_ptele_x4_calls[0].b == 1 && !test_ptele_x4_calls[0].scope &&
               test_ptele_x4_calls[0].time == 100.0);
        test_ptele_dispatch(P2, p1, bridge, place, 0, 1, 0);
        assert(test_ptele_x4_count == 2 && test_ptele_x4_calls[1].self == P2 &&
               test_ptele_x4_calls[1].target == p1 && ptele_passed == 2 && !test_ptele_room_count);
        const char *rows = ptele_take_rows();
        assert(rows && strstr(rows, "slot=1 ") && strstr(rows, " x4") && !strstr(rows, "slot=2"));
    }
    /* A room X4's handler refuses (flagged, or its own answer): X4's handler (its failure event), in slot 2's scope. */
    {
        test_ptele_room_answer = 0;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        test_ptele_room_answer = 1;
        test_ptele_dock[PTELE_ROOM_FLAG] = 1;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        test_ptele_dock[PTELE_ROOM_FLAG] = 0;
        test_ptele_dispatch(P2, P2, NULL, place, 0, 1, 0); /* the dispatch found no room */
        assert(test_ptele_x4_count == 5 && test_ptele_x4_calls[2].scope == 2 &&
               test_ptele_x4_calls[2].singleton == P2 && ptele_refused == 3 &&
               *(void **)(P2 + 0x70) == bridge && !test_ptele_room_count && !pstk_scope_slot);
        const char *rows = ptele_take_rows();
        assert(rows && strstr(rows, " refused"));
    }
    /* Held, never X4's handler on P_2: into control, without a place, a seated slot, its body in the tree, dead, its parent
     * not the seat's pointer. */
    {
        const LONG64 held = ptele_held;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 1, 1, 0);
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 1);
        test_ptele_dispatch(P2, P2, test_ptele_dock, NULL, 0, 1, 0);
        pslots[2].walking = 0;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        pslots[2].walking = 1;
        pfbody_mask = 2;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        pfbody_mask = 0;
        pilot_slots[1].dead = 1;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        pilot_slots[1].dead = 0;
        {
            void *other = test_ptele_carrier;
            memcpy(P2 + 0x70, &other, 8);
            test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
            other = bridge;
            memcpy(P2 + 0x70, &other, 8);
        }
        test_ptele_dock[PFBODY_PLACED] = 0;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        test_ptele_dock[PFBODY_PLACED] = 1;
        assert(ptele_held == held + 8 && test_ptele_x4_count == 5 && !test_ptele_room_count &&
               *(void **)(P2 + 0x70) == bridge && pslots[2].walk_room == bridge);
        const char *rows = ptele_take_rows();
        static const char *const why[] = {"held:control", "held:no_place", "held:seated", "held:body",
                                          "held:dead",    "held:moved",    "held:room"};
        for (unsigned i = 0; i < sizeof(why) / sizeof(*why); i++) {
            assert(rows && strstr(rows, why[i]));
        }
        /* a full ring of rows drops and says so */
        for (unsigned i = 0; i < PTELE_ROWS + 2; i++) {
            test_ptele_dispatch(P2, P2, test_ptele_dock, place, 1, 1, 0);
        }
        rows = ptele_take_rows();
        assert(rows && strstr(rows, "dropped=2") && !ptele_take_rows());
    }
    {
        char row[4096];
        assert(ptele_status(row, sizeof(row)) && strstr(row, " teleport=live/1/2/") &&
               strstr(row, " teleport_why=- teleport_slot=0 x4=0/0/0") && strstr(row, " tp2=1/") &&
               strstr(row, " tp3=1/0/22fcc2"));
    }
    { /* The same event with native room entry, both inside and outside a delivery scope. */
        const pfbody_mark_fn mark = pfbody_mark;
        const pfbody_attention_fn attention = pfbody_attention;
        const int32_t hold = *(int32_t *)(P2 + PFBODY_HOLD);
        const unsigned posts = test_ptele_post_count;
        pfbody_connect = test_ptele_entry_connect;
        pfbody_filter = test_pfbody_filter_object;
        pfbody_mark = test_ptele_entry_mark;
        pfbody_attention = test_ptele_entry_attention;
        ptele_original = test_ptele_entry_x4;
        ptele_room_entry = 1;
        test_ptele_x4_count = test_ptele_room_count = 0;
#ifndef X4MP_RUST_PILOT_TELEPORT /* the arrival refresh is C only (no Rust twin) */
        assert(!ptele_take_arrival()); /* the earlier path and player 1 do not request a refresh */
#endif
        assert(ptele_arm(1) && !ptele_arm(0) && ptele_room_entry);
        for (unsigned j = 0; j < 2; j++) {
            unsigned char *to = j ? bridge : test_ptele_dock, *from = j ? test_ptele_dock : bridge;
            if (j) {
                assert(pslot_enter(2));
            }
            test_ptele_entry.phase = 0;
            test_ptele_dispatch(P2, P2, to, place, 0, (unsigned char)j, 0);
            assert(test_ptele_entry.phase == 5 && !ptele_failed && test_ptele_x4_count == j + 1);
            const test_ptele_call *c = &test_ptele_x4_calls[j];
            assert(c->parent == from && c->room == to && c->place == place && c->time == 100.0 && !c->a &&
                   c->b == j && !c->c && c->scope == 2);
            assert(pstk_scope_slot == (j ? 2u : 0u) && pslots[2].walk_room == to &&
                   *(void **)(P2 + 0x70) == to && !pslot_listed(P2));
            assert(P2[PFBODY_PLACED] && !*(void **)(P2 + PFBODY_CAMERA) &&
                   *(int32_t *)(P2 + PFBODY_HOLD) == hold && !pfbody_mask);
            assert(test_ptele_post_count == posts && !test_ptele_room_count && ptele_pass(stats.issued));
            if (j) {
                assert(pslot_leave(2));
            }
        }
        {
            const char *rows = ptele_take_rows();
            assert(rows && strstr(rows, " applied entry"));
        }
#ifndef X4MP_RUST_PILOT_TELEPORT /* the arrival refresh is C only (no Rust twin) */
        assert(ptele_take_arrival() &&
               !ptele_take_arrival()); /* both moves, one refresh, independent of the rows */
#endif
#ifdef PTELE_STORY
        test_ptele_story_moves(p1, P2, bridge, test_ptele_dock, place);
        test_ptele_story_stands();
#endif
        const LONG64 applied = ptele_applied;
        test_ptele_entry.refuse = 1;
        test_ptele_entry.phase = 0;
        test_ptele_dispatch(P2, P2, test_ptele_dock, place, 0, 1, 0);
        assert(test_ptele_entry.phase == 3 && ptele_failed && !strcmp(ptele_why, "teleport_arrival") &&
               ptele_failed_slot == 2);
        assert(ptele_applied == applied && !pstk_scope_slot && !pslot_listed(P2) &&
               *(void **)(P2 + 0x70) == bridge);
        assert(!*(void **)(P2 + PFBODY_CAMERA) && *(int32_t *)(P2 + PFBODY_HOLD) == hold &&
               pilot_stop_reason() == 222u);
        test_ptele_entry.refuse = 0;
        ptele_failed = 0;
        ptele_why = "-";
        ptele_failed_slot = 0;
        ptele_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        P2[PFBODY_PLACED] = 1;
        pfbody_mark = mark;
        pfbody_attention = attention;
        pfbody_connect = saved_connect;
        pfbody_filter = saved_filter;
        ptele_original = test_ptele_x4;
        ptele_room_entry = 0;
        test_ptele_x4_count = 0;
        (void)ptele_take_rows();
    }
    /* The way back: GET_UP on the bridge sits slot 2 down in its fighter, which the carrier holds (its bay's lift took it
     * into storage: no dock connection, no docking controller): the docked seat, its controls not taken (live 24 Nov: 185
     * slot_take_controller). A ship with no container above it is not inside one. Then up again and onto the bridge. */
    {
        pslot_slot *x = &pslots[2];
        const LONG64 inside = pfslot_dock_inside, sits = pfslot_dock_sits;
        int (*const docked_test)(const unsigned char *) = pfslot_ship_docked_test;
        pfslot_ship_docked_test = NULL; /* X4's answer, not a test's */
        assert(pfslot_ship_inside(x->ship) && !pfslot_ship_inside(test_ptele_carrier));
        { /* A dock connection X4 left on a ship (a user's save of 6 Dec: slot 2 could not move): a ship out in its zone is not
           * docked by it, at its first seat or later, whichever slot's it is; under a docking bay it is, as X4 says. */
            static unsigned char bay[0x90], zone[0x90];
            static void *bay_vt[0x11e8 / 8 + 1], *zone_vt[0x11e8 / 8 + 1];
            static unsigned char ships[PILOT_SLOTS + 1][0x400];
            const LONG64 left = pfslot_dock_leftovers;
            LONG64 n = 0;
            const int poll = pvehk_poll_on;
            bay_vt[0x11e8 / 8] = (void *)test_ptele_isa_bay;
            zone_vt[0x11e8 / 8] = (void *)test_ptele_isa_none;
            *(void **)bay = bay_vt;
            *(void **)zone = zone_vt;
            pfslot_dock_test = test_ptele_dock_left;
            pvehk_poll_on = 1;
            for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
                unsigned char *ship = ships[k];
                *(void **)(ship + 0x70) = zone;
                test_ptele_left = bay;
                assert(!pfslot_seat_docked(ship) && !pfslot_ship_docked(ship));
                n += 2;
                assert(pfslot_dock_leftovers == left + n);
                *(void **)(ship + 0x70) = NULL;
                assert(!pfslot_seat_docked(ship));
                ++n; /* no parent at all */
                *(void **)(bay + 0x70) = zone;
                *(void **)(ship + 0x70) = bay;
                assert(pfslot_seat_docked(ship) && pfslot_ship_docked(ship)); /* on the pad */
                test_ptele_left = NULL;
                assert(!pfslot_seat_docked(ship) && !pfslot_ship_docked(ship)); /* X4 says no */
                assert(pfslot_dock_leftovers == left + n);
            }
            pfslot_dock_test = NULL;
            pvehk_poll_on = poll;
        }
        test_ptele_post_count = 0;
        assert(pslot_enter(2) && pfslot_sit_down(2) && pslot_leave(2));
        assert(!x->walking && !pfslots[2].walking && x->docked && !x->controller &&
               *(void **)(P2 + 0x70) == x->room && !x->walk_room && pfslot_dock_inside == inside + 1 &&
               pfslot_dock_sits == sits + 1 && !*(void **)(x->ship + 0x200) && test_pslot_singleton() == p1);
        {
            char row[4096];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " docked=2/") &&
                   strstr(row, " dock_inside="));
        }
        pfslot_ship_docked_test = docked_test;
        x->docked = 0;
        x->walking = 1;
        pfslots[2].walking = 1;
        test_ptele_dispatch(P2, P2, bridge, place, 0, 1, 0);
        assert(*(void **)(P2 + 0x70) == bridge && x->walk_room == bridge);
        (void)ptele_take_rows();
    }
    /* The board. Slots 2 and 3 in their suits (here the fighters play the suits: seated, at the
     * controls), each suit docked at the war transport, an NPC's ship; the ship each left is a fighter stored in that
     * transport. X4's entry (0x710390) runs for each in its own scope; its event names the bridge with X4's place: noted in
     * the dispatch, nothing moved. The death module's pass boards each: the suit's seat released, the suit killed, seated
     * WITHOUT a take in the ship it left (never the controls of it, nor of the transport), on foot on the bridge at X4's place
     * (its own scope); MD: object and room (deferred), the teleport at once, the suit's controls left. */
    {
        const pfslot_fns fn_was = pfslot_fn;
        void *const kill_was = test_pslot3_ship_vt[PDEATH_KILL_SLOT];
        const pvehk_enter_fn enter_was = pvehk_enter_original;
        void *fvt = test_ptele_fpc_vt;
        (void)fvt;
        test_ptele_fpc_vt[3] = (void *)test_ptele_fpc_is;
        test_ptele_fpc_vt[20] = (void *)test_ptele_fpc_next;
        pfslot_fn.make_fpc = test_ptele_make_fpc;
        pfslot_fn.pose = test_ptele_pose;
        test_pslot3_ship_vt[PDEATH_KILL_SLOT] = (void *)test_ptele_kill;
        test_ptele_kills = 0;
        for (unsigned i = 0; i < 2;
             i++) { /* the ships they left: under the transport's dock room, each with its cockpit */
            void *svt = test_pslot3_ship_vt, *rvt = test_pslot3_room_vt, *room = test_ptele_home_room[i],
                 *ship = test_ptele_home[i], *dock = test_ptele_dock;
            memset(test_ptele_home[i], 0, 0x500);
            memcpy(test_ptele_home[i], &svt, 8);
            memcpy(test_ptele_home[i] + PSLOT_ROOM, &room, 8);
            test_ptele_home[i][PFBODY_PLACED] = 1;
            memcpy(test_ptele_home[i] + 0x70, &dock, 8);
            *(uint64_t *)(test_ptele_home[i] + 8) = 0x7001u + i;
            memset(test_ptele_home_room[i], 0, 0x400);
            memcpy(test_ptele_home_room[i], &rvt, 8);
            memcpy(test_ptele_home_room[i] + 0x70, &ship, 8);
            *(uint64_t *)(test_ptele_home_room[i] + 8) = 0x7011u + i;
            test_ptele_ids[i] = 0x7001u + i;
            test_ptele_objects[i] = test_ptele_home[i];
            test_ptele_ids[2 + i] = 0x3d85bu + i;
            test_ptele_objects[2 + i] = test_pslot3_ship[i];
        }
        pdeath_find = (pilot_find_fn)test_ptele_find;
        pdeath_map = test_ptele_ids;
        pdeath_player = NULL;
        pdeath_armed = 1;
        pfire_armed = 0;
        for (unsigned k = 2; k <= 3; k++) { /* into the suit: off the bridge, seated at the suit's controls */
            pslot_slot *x = &pslots[k];
            pfslot_slot *f = &pfslots[k];
            pdeath_slot *d = &pdeath_slots[k - 1];
            assert(pslot_release(k) && !x->seated);
            f->walking = 0;
            pilot_slots[k - 1].resolved = 1;
            pilot_slots[k - 1].object = test_pslot3_ship[k - 2];
            pilot_slots[k - 1].runtime = 0x3d85bu + (k - 2);
            pilot_slots[k - 1].player = 0;
            assert(pslot_seat(k) && x->seated && x->controller == test_pslot3_c[k - 2] &&
                   *(void **)(x->player + 0x70) == test_pslot3_room[k - 2]);
            memset(d, 0, sizeof(*d));
            d->out = 2;
            d->home = 0x7001u + (k - 2);
            d->suit = 0x3d85bu + (k - 2);
        }
        assert(ptele_board_on() && pvehk_home_ship(2) == test_ptele_home[0] &&
               pvehk_home_ship(3) == test_ptele_home[1] && !pvehk_home_ship(1));
        /* X4's entry for P_2 from outside any scope (the pass's poll), for P_3 from inside its own (its
         * Move): X4's own, in the slot's scope; X4's own player's passes as it is. The ship it left gone,
         * or not known (behind every load, d->home 0): the same, counted; a dead slot's and one's not in
         * its suit: never. */
        {
            test_ptele_entered = 0;
            pvehk_enter_original = test_ptele_enter;
            pvehk_enter(P2, test_pslot3_ship[0], NULL, NULL, 0);
            assert(test_ptele_entered == 1 && test_ptele_entered_scope == 2 &&
                   test_ptele_entered_singleton == P2 && !pstk_scope_slot && pvehk_enters_x4 >= 1);
            assert(pslot_enter(3));
            pvehk_enter(P3, test_pslot3_ship[1], NULL, NULL, 0);
            assert(test_ptele_entered == 2 && test_ptele_entered_scope == 3 && pstk_scope_slot == 3 &&
                   pslot_leave(3));
            pvehk_enter(p1, NULL, NULL, NULL, 0);
            assert(test_ptele_entered == 3 && !test_ptele_entered_scope);
            const LONG64 none = pvehk_board_no_home;
            test_ptele_home[0][PDEATH_LIFECYCLE] = 1;
            const LONG64 x4 = pvehk_enters_x4;
            pvehk_enter(P2, test_pslot3_ship[0], NULL, NULL, 0);
            assert(test_ptele_entered == 4 && test_ptele_entered_scope == 2 &&
                   test_ptele_entered_singleton == P2 && !pstk_scope_slot);
            const __typeof__(pdeath_slots[1].home) left = pdeath_slots[1].home;
            pdeath_slots[1].home = 0;
            pvehk_enter(P2, test_pslot3_ship[0], NULL, NULL, 0);
            assert(test_ptele_entered == 5 && test_ptele_entered_scope == 2 && !pstk_scope_slot &&
                   pvehk_board_no_home == none + 2 && pvehk_enters_x4 == x4 + 2);
            const __typeof__(pilot_slots[1].dead) alive = pilot_slots[1].dead;
            pilot_slots[1].dead = 1;
            pvehk_enter(P2, test_pslot3_ship[0], NULL, NULL, 0);
            pilot_slots[1].dead = alive;
            pdeath_slots[1].out = 1;
            pvehk_enter(P2, test_pslot3_ship[0], NULL, NULL, 0);
            pdeath_slots[1].out = 2;
            pdeath_slots[1].home = left;
            assert(test_ptele_entered == 5 && pvehk_enters_x4 == x4 + 2);
            /* Boarding the spacesuit itself is refused as held:suit (not stowed onto itself). */
            {
                const unsigned char placed_was = test_pslot3_ship[0][PFBODY_PLACED];
                test_pslot3_ship[0][PFBODY_PLACED] = 1;
                test_ptele_dispatch(P2, P2, test_pslot3_ship[0], place, 0, 1, 0);
                assert(!ptele_slots[2].board);
                test_pslot3_ship[0][PFBODY_PLACED] = placed_was;
            }
            test_ptele_home[0][PDEATH_LIFECYCLE] = 0;
            pvehk_enter_original = enter_was;
            const char *rows = ptele_take_rows();
            assert(rows && strstr(rows, "held:suit"));
        }
        /* A ship X4 lets the suit into that is another player's (here slot 3's suit, for slot 2): no way in, the suit stays
         * (another player's ship is refused, as the claim's seat refuses it); X4's entry is not run. */
        {
            const LONG64 others = pvehk_board_others;
            const unsigned entered = test_ptele_entered;
            pvehk_enter_original = test_ptele_enter;
            pslot_slot *x3 = &pslots[3];
            unsigned char *const kept_ship = x3->ship;
            const int kept_seated = x3->seated;
            const __typeof__(pfslots[3].walking) walking3 = pfslots[3].walking;
            pfslots[3].walking = 0;
            x3->seated = 1;
            x3->ship = test_ptele_home[1]; /* slot 3 seated in the ship slot 2's suit would go into */
            pvehk_enter(P2, test_pslot3_ship[0], test_ptele_home_room[1], NULL, 0);
            assert(test_ptele_entered == entered && pvehk_board_others == others + 1);
            const __typeof__(pdeath_slots[1].home) left = pdeath_slots[1].home;
            pdeath_slots[1].home = 0; /* nor for a slot whose left ship is not known */
            pvehk_enter(P2, test_pslot3_ship[0], test_ptele_home_room[1], NULL, 0);
            assert(test_ptele_entered == entered && pvehk_board_others == others + 2);
            pdeath_slots[1].home = left;
            x3->seated = 0;
            x3->ship = kept_ship;
            unsigned char *const p1_was = pslot_p1;
            static _Alignas(16) unsigned char p1_foot[PFSLOT_POSITION + 8];
            unsigned char *room = test_ptele_home_room[1];
            memcpy(p1_foot + X4_OFF_COMPONENT_PARENT, &room, sizeof(room));
            pslot_p1 = p1_foot;
            int pilot = 119, none = 0;
            memcpy(p1_foot + PFSLOT_POSITION, &none, 4);
            assert(!pvehk_others_ship(2, test_ptele_home[1]));
            pfslot_pilot_position_test = pilot;
            memcpy(p1_foot + PFSLOT_POSITION, &pilot, 4);
            assert(pvehk_others_ship(2, test_ptele_home[1]));
            pfslot_pilot_position_test = 0;
            pslot_p1 = p1_was;
            x3->seated = kept_seated;
            pfslots[3].walking = walking3;
            x3->ship = kept_ship;
            pvehk_enter_original = enter_was;
        }
        /* The events: noted, nothing moved, nothing of X4's handler. */
        test_ptele_room_count = test_ptele_x4_count = test_ptele_post_count = 0;
        test_ptele_dispatch(P2, P2, bridge, place, 0, 1, 0);
        assert(pslot_enter(3));
        test_ptele_dispatch(P3, P3, bridge, place3, 0, 1, 0);
        assert(pslot_leave(3));
        assert(ptele_slots[2].board && ptele_slots[3].board && ptele_board_noted == 2 &&
               !test_ptele_room_count && !test_ptele_x4_count && !test_ptele_post_count);
        assert(*(void **)(P2 + 0x70) == test_pslot3_room[0] && *(void **)(P3 + 0x70) == test_pslot3_room[1] &&
               pslots[2].controller && pslots[3].controller);
        {
            const char *rows = ptele_take_rows();
            assert(rows && strstr(rows, "slot=2 ") && strstr(rows, "slot=3 ") && strstr(rows, " board") &&
                   !strstr(rows, "applied"));
        }
        /* Held, the suit's: into control, without a place. */
        test_ptele_dispatch(P2, P2, bridge, place, 1, 1, 0);
        test_ptele_dispatch(P2, P2, bridge, place, 0, 1, 1);
        {
            const char *rows = ptele_take_rows();
            assert(rows && strstr(rows, "held:control") && strstr(rows, "held:no_place"));
        }
#ifdef PTELE_STORY
        { /* a story moves a player in a suit: the same board, no stand-up */
            const LONG64 noted = ptele_board_noted;
            ptele_slots[2].board = 0;
            assert(ptele_story_connect(P2, bridge, place) == 1 && !pfslot_story_due[2] && !ptele_slots[2].board);
            assert(ptele_story_pass() && ptele_slots[2].board && ptele_story_boarded == 1 && !ptele_story[2].due);
            assert(!test_ptele_room_count && pslots[2].controller && ptele_board_noted == noted + 1);
            ptele_board_noted = noted;
            ptele_story_asked = ptele_story_boarded = 0;
            (void)ptele_take_rows();
        }
#endif
        /* The pass: slot 2, then slot 3. */
        for (unsigned k = 2; k <= 3; k++) {
            pslot_slot *x = &pslots[k];
            pfslot_slot *f = &pfslots[k];
            pdeath_slot *d = &pdeath_slots[k - 1];
            unsigned char *const P = test_pslot3_p[k - 2], *const home = test_ptele_home[k - 2];
            const float *const at = k == 2 ? place : place3;
            test_ptele_room_count = test_ptele_post_count = 0;
            const unsigned kills = test_ptele_kills;
            const LONG64 done = ptele_board_done;
            d->arrive = 1; /* an old-way arrival is no way home here */
            assert(pvehk_pass(k, take + 5) && !pstk_scope_slot && test_pslot_singleton() == p1);
            assert(x->seated && x->ship == home && !x->controller && !x->docked && x->walking && f->walking &&
                   x->vector[x->post] == NULL && x->walk_room == bridge && pslot_at(x) == bridge &&
                   *(void **)(P + 0x70) == bridge && x->room == test_ptele_home_room[k - 2] &&
                   pilot_slots[k - 1].runtime == 0x7001u + (k - 2) && pilot_slots[k - 1].object == home);
            assert(!*(void **)(home + 0x200) && !*(void **)(test_ptele_carrier + 0x200) &&
                   !*(void **)(test_pslot3_ship[k - 2] + 0x200)); /* no controls taken */
            assert(test_ptele_kills == kills + 1 && test_ptele_killed[kills] == test_pslot3_ship[k - 2] &&
                   ptele_board_done == done + 1 && !ptele_slots[k].board);
            assert(!d->out && !d->home && !d->suit && !d->arrive && f->fpc == test_ptele_fpc[k - 2] &&
                   !f->fpc[PFSLOT_FPC_SEAT] && P[PFOOT_PLAYER_FLAG] == 1 &&
                   *(int *)(P + PFSLOT_POSITION) == *(int *)(pnat_base + PFSLOT_POSITION_NONE));
            const test_ptele_call *c = &test_ptele_room_calls[0];
            assert(test_ptele_room_count == 1 && c->self == P && c->room == bridge && c->scope == k &&
                   c->singleton == P && c->parent == bridge && c->a == 1 && c->b == 1 &&
                   !memcmp(c->place, at, 64));
            assert(test_ptele_post_count == 4 && test_ptele_posts[0].vtable == PVEHK_EVENT_OBJECT &&
                   test_ptele_posts[0].first == 0x3d85bu + (k - 2) && test_ptele_posts[0].second == 0x3ca0u &&
                   test_ptele_posts[1].vtable == PVEHK_EVENT_ROOM &&
                   test_ptele_posts[1].first == 0x3d862u + (k - 2) &&
                   test_ptele_posts[1].second == 0x22fcc2u &&
                   test_ptele_posts[2].vtable == PVEHK_EVENT_TELEPORT &&
                   test_ptele_posts[2].first == 0x3d862u + (k - 2) &&
                   test_ptele_posts[2].second == 0x22fcc2u && test_ptele_posts[2].flag == 1 &&
                   !test_ptele_posts[2].scope && /* from the pass: the post opens the scope */
                   test_ptele_posts[3].vtable == PVEHK_EVENT_CONTROL_OFF &&
                   test_ptele_posts[3].first == 0x3d85bu + (k - 2) && test_ptele_posts[3].player == P);
            assert(pslot_enter(k) &&
                   pslot_leave(k)); /* the scope's exit check takes the bridge as its room */
        }
        {
            const char *e = pdeath_take_events();
            assert(e && strstr(e, "board:2") && strstr(e, "board:3"));
        }
        {
            char row[4096];
            assert(ptele_status(row, sizeof(row)) && strstr(row, " board=2/2/0"));
        }
        {
            char row[4096];
            assert(pdeath_status(row, sizeof(row)) && strstr(row, " enter="));
        }
        test_ptele_given_turn(P2, bridge);
        test_ptele_lost_turn(P2, bridge);
        test_ptele_wreck_turn(P2, bridge);
        test_ptele_refused_turn(P2, bridge);
        /* Suited teleport with NO home ship onto another player's walkable ship (slot 1's M/L/XL ship):
         * kills the suit identically, lands on foot shipless (x->ship == NULL) in the destination bridge so
         * slot 2 cannot steal slot 1's pilot chair and slot 1 is not locked out of its own chair. */
        {
            pslot_slot *x = &pslots[2];
            pfslot_slot *f = &pfslots[2];
            pdeath_slot *d = &pdeath_slots[1];
            const pslot_slot seat_was = *x;
            const pfslot_slot foot_was = *f;
            const pilot_slot pilot_was = pilot_slots[1];
            const pdeath_slot death_was = *d;
            const LONG64 noted_was = ptele_board_noted, done_was = ptele_board_done;
            const void *const p1_ship_was = pdeath_player;
            void *vec_was[3];
            memcpy(vec_was, P2 + 0x308, sizeof(vec_was));

            pdeath_player = test_ptele_carrier; /* slot 1's ship */

            assert(pslot_release(2) && !x->seated);
            f->walking = 0;
            pilot_slots[1].resolved = 1;
            pilot_slots[1].object = test_pslot3_ship[0];
            pilot_slots[1].runtime = 0x3d85bu;
            pilot_slots[1].player = 0;
            assert(pslot_seat(2) && x->seated && x->controller == test_pslot3_c[0]);
            memset(d, 0, sizeof(*d));
            d->out = 2;
            d->home = 0; /* NO home ship */
            d->suit = 0x3d85bu;

            test_ptele_room_count = test_ptele_post_count = 0;
            const unsigned kills_before = test_ptele_kills;
            test_ptele_dispatch(P2, P2, bridge, place, 0, 1, 0);
            assert(ptele_slots[2].board == 1);
            assert(pvehk_pass(2, take + 6) && !pstk_scope_slot && test_pslot_singleton() == p1);
            assert(x->seated && !x->ship && !x->room && x->walk_room == bridge && pslot_at(x) == bridge &&
                   !x->controller && !x->docked && x->walking && f->walking &&
                   *(void **)(P2 + 0x70) == bridge && !*(void **)(test_ptele_carrier + 0x200));
            /* Shipless scope enter/leave keeps empty controlled-object vector (regression: seat_leave:vector). */
            assert(*(void **)(P2 + 0x308) == (void *)&x->vector[0] &&
                   *(void **)(P2 + 0x310) == (void *)&x->vector[0] && pslot_enter(2) && pslot_leave(2) &&
                   !pslot_leave_last);
            assert(!pilot_slots[1].runtime && !pilot_slots[1].object && !pilot_slots[1].resolved &&
                   !pilot_slots[1].seen && !pilot_slots[1].dead);
            assert(!uics_other_slot_seat(bridge)); /* slot 1 keeps its own pilot chair */
            assert(pfslot_ship_here(2) == test_ptele_carrier && pfslot_sit_term(2, test_ptele_carrier));
            assert(!uics_slot_airlock(2, UICS_CLASS_AIRLOCK, bridge));
            assert(!pslot_ship_dying(x));
            bridge[PFBODY_LIFECYCLE] = 1;
            assert(pslot_ship_dying(x));
            bridge[PFBODY_LIFECYCLE] = 0;
            assert(test_ptele_kills == kills_before + 1 &&
                   test_ptele_killed[kills_before] == test_pslot3_ship[0]);
            assert(!d->out && !d->home && !d->suit && !ptele_slots[2].board);
            assert(test_ptele_room_count == 1 && test_ptele_room_calls[0].room == bridge);
            (void)ptele_take_rows();
            (void)pdeath_take_events();

            assert(pslot_release(2));
            *x = seat_was;
            *f = foot_was;
            pilot_slots[1] = pilot_was;
            *d = death_was;
            *(void **)(P2 + 0x70) = bridge;
            memcpy(P2 + 0x308, vec_was, sizeof(vec_was));
            ptele_board_noted = noted_was;
            ptele_board_done = done_was;
            pdeath_player = p1_ship_was;
        }
        /* The claim chain's seat: slot 2 on foot in a ship it just claimed (X4 put it there as above), the ship it left
         * elsewhere. Unclaimed, an NPC's: nothing (no seat for it there). Claimed, its faction's: the seat changes in the
         * pass outside every scope: the walk ended, seated in the claimed ship (docked: the docked seat, no take), the slot's
         * ship that one now. Slot 3 then in that ship: refused (slot 2's ship). */
        {
            void *cvt = test_ptele_claim_vt, *crvt = test_ptele_bridge_vt, *croom = test_ptele_claim_room,
                 *cship = test_ptele_claim;
            int (*const docked_was)(const unsigned char *) = pfslot_ship_docked_test;
            memset(test_ptele_claim, 0, sizeof(test_ptele_claim));
            memset(test_ptele_claim_room, 0, sizeof(test_ptele_claim_room));
            test_ptele_claim_vt[PSLOT_IS_CLASS] = (void *)test_ptele_carrier_is;
            test_ptele_claim_vt[PSLOT_TAKE] = (void *)test_pslot3_take;
            test_ptele_claim_vt[PSLOT_RELEASE] = (void *)test_pslot3_release;
            memcpy(test_ptele_claim, &cvt, 8);
            *(uint64_t *)(test_ptele_claim + 8) = 0x9001u;
            memcpy(test_ptele_claim + PSLOT_ROOM, &croom, 8);
            test_ptele_claim[PFBODY_PLACED] = 1;
            memcpy(test_ptele_claim_room, &crvt, 8);
            *(uint64_t *)(test_ptele_claim_room + 8) = 0x9011u;
            memcpy(test_ptele_claim_room + 0x70, &cship, 8);
            test_ptele_claim_room[PFBODY_PLACED] = 1;
            test_ptele_ids[4] = 0x9001u;
            test_ptele_objects[4] = test_ptele_claim;
            pfslot_owner_test = test_ptele_owner;
            pfslot_ship_docked_test = test_ptele_claim_docked;
            test_ptele_claimed = 0;
            for (unsigned k = 2; k <= 3; k++) {
                *(void **)(pslots[k].player + 0x70) = test_ptele_claim_room;
                pslots[k].walk_room = test_ptele_claim_room;
            }
            const LONG64 foreign = pfslot_foreign, reseats = pfslot_reseats;
            assert(pfslot_ship_here(2) == test_ptele_claim && !pfslot_may_sit(2, test_ptele_claim));
            /* Players' report of 24 Dec: a slot whose own ship was sold, taken or is a wreck (nobody's here), or that has
             * none, was refused every ship of its company. With own companies and none remembered: still refused. */
            {
                void *(*const owner_was)(void *) = uitrade_owner_fn;
                void *const company_was = *uitrade_player_faction();
                const int companies_was = uibuild_factions;
                pfslot_owner_test = NULL;
                uitrade_owner_fn = test_ptele_owner_of;
                *uitrade_player_faction() = test_ptele_factions[1];
                uibuild_factions = 0;
                for (unsigned k = 2; k <= 3; k++) {
                    unsigned char *const own = pslots[k].ship;
                    test_ptele_claimed = 0;
                    assert(!strcmp(pfslot_sit_term(k, test_ptele_claim), "owner"));
                    test_ptele_claimed = 1;
                    assert(own && !pfslot_sit_term(k, test_ptele_claim) &&
                           pfslot_may_post(k, test_ptele_claim));
                    pslots[k].ship = NULL;
                    assert(!pfslot_sit_term(k, test_ptele_claim) && !pfslot_may_post(k, test_ptele_claim));
                    pslots[k].ship = own;
                }
                uibuild_factions = 1;
                assert(!strcmp(pfslot_sit_term(2, test_ptele_claim), "owner"));
                uibuild_factions = companies_was;
                *uitrade_player_faction() = company_was;
                uitrade_owner_fn = owner_was;
                pfslot_owner_test = test_ptele_owner;
                test_ptele_claimed = 0;
            }
            /* The click on that ship's pilot's seat in the capture (presentation/ui/menus/ui_compslot.h uics_slot_seat, 6 Dec): unclaimed
             * refused; claimed, a seat click (the record's pilot position, or none read), for slot 2 and for slots 3 and 8
             * standing there alike; a gunner's post of it as before. Not while seated, not for slot 1. */
            int claim_pilot = 0;
            memcpy(&claim_pilot, pnat_base + PSLOT_PILOT_POSITION, 4);
            const int cap_armed = pfslot_armed, cap_capturing = pstk_capturing, cap_seen = uics_seen_position;
            const unsigned cap_slot = pstk_capture_slot;
            pfslot_armed = 1;
            pstk_capturing = 1;
            {
                const pslot_slot s8 = pslots[8];
                const pfslot_slot f8 = pfslots[8];
                const unsigned count = pilot_slot_count;
                const pilot_slot p8 = pilot_slots[7];
                pslots[8] = pslots[3];
                pfslots[8].walking = 1;
                memset(&pilot_slots[7], 0,
                       sizeof(pilot_slots[7])); /* slot 8 stands where slot 3 does (the check only) */
                if (pilot_slot_count < 8) {
                    pilot_slot_count = 8;
                }
                const unsigned slots[] = {2, 3, 8};
                for (unsigned i = 0; i < 3; i++) {
                    const unsigned k = slots[i];
                    pstk_capture_slot = k;
                    test_ptele_claimed = 0;
                    uics_seen_position = claim_pilot;
                    assert(!uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room));
                    test_ptele_claimed = 1;
                    assert(uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room) &&
                           !uics_slot_seat(k, UICS_CLASS_AIRLOCK, test_ptele_claim_room));
                    uics_seen_position = 0;
                    assert(uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room));
                    uics_seen_position = claim_pilot + 7;
                    assert(uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room)); /* a post */
                    uics_seen_position = claim_pilot;
                    pdeath_armed = 0;
                    assert(!uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room));
                    pdeath_armed = 1;
                    /* The click runs inside client k's presentation scope, where X4's player 1 points at slot k's room
                     * (players/slots/pilot_present.h pres_enter): asked is player 1's own place. Until then every such click was
                     * refused as if player 1 were aboard (live hand test 6 Dec). Player 1 really aboard: refused, in the
                     * scope and outside it. */
                    {
                        unsigned char *const p1_was = pslot_p1, *const place_was = pres_parent_saved;
                        void *const at_was = *(void **)(p1 + 0x70);
                        assert(!pres_open);
                        pslot_p1 = p1;
                        *(void **)(p1 + 0x70) = test_ptele_claim_room;
                        pres_parent_saved = test_ptele_home_room[0];
                        InterlockedExchange(&pres_open, 1);
                        assert(!uics_seat_term(k, UICS_CLASS_CONTROL, test_ptele_claim_room) &&
                               pfslot_may_sit(k, test_ptele_claim));
                        test_seatp_terms(k, claim_pilot);
                        pres_parent_saved = test_ptele_claim_room;
                        int position_was = 0, pilot = 119, stands = 85;
                        memcpy(&position_was, p1 + PFSLOT_POSITION, 4);
                        pfslot_pilot_position_test = pilot;
                        memcpy(p1 + PFSLOT_POSITION, &stands, 4);
                        assert(!uics_seat_term(k, UICS_CLASS_CONTROL, test_ptele_claim_room) &&
                               pfslot_may_sit(k, test_ptele_claim));
                        memcpy(p1 + PFSLOT_POSITION, &pilot, 4);
                        assert(!strcmp(uics_seat_term(k, UICS_CLASS_CONTROL, test_ptele_claim_room),
                                       "p1_controls") &&
                               !pfslot_may_sit(k, test_ptele_claim));
                        InterlockedExchange(&pres_open, 0);
                        pres_parent_saved = test_ptele_home_room[0];
                        assert(!strcmp(uics_seat_term(k, UICS_CLASS_CONTROL, test_ptele_claim_room),
                                       "p1_controls"));
                        pfslot_pilot_position_test = 0;
                        memcpy(p1 + PFSLOT_POSITION, &position_was, 4);
                        test_ptele_claimed = 0;
                        assert(!strcmp(uics_seat_term(k, UICS_CLASS_CONTROL, test_ptele_claim_room),
                                       "owner"));
                        test_ptele_claimed = 1;
                        *(void **)(p1 + 0x70) = at_was;
                        pslot_p1 = p1_was;
                        pres_parent_saved = place_was;
                    }
                    const int w = pfslots[k].walking;
                    pfslots[k].walking = 0;
                    assert(!uics_slot_seat(k, UICS_CLASS_CONTROL, test_ptele_claim_room));
                    pfslots[k].walking = w;
                }
                pstk_capture_slot = 1;
                assert(!uics_slot_seat(1, UICS_CLASS_CONTROL, test_ptele_claim_room));
                pslots[8] = s8;
                pfslots[8] = f8;
                pilot_slot_count = count;
                pilot_slots[7] = p8;
            }
            pfslot_armed = cap_armed;
            pstk_capturing = cap_capturing;
            pstk_capture_slot = cap_slot;
            uics_seen_position = cap_seen;
            test_ptele_claimed = 0;
            assert(pslot_enter(2) && pfslot_sit_down(2) && pslot_leave(2) && pslots[2].walking &&
                   !pfslots[2].reseat && pfslot_foreign == foreign + 1);
            test_ptele_claimed = 1;
            test_ptele_seat_walked(P2, test_ptele_claim, test_ptele_claim_room, claim_pilot);
            test_ptele_seat_carrier(P2, test_ptele_claim, test_ptele_claim_room, claim_pilot);
            assert(pslot_enter(2) && pfslot_sit_down(2) && pslot_leave(2) && pslots[2].walking &&
                   pfslots[2].reseat == test_ptele_claim);
            assert(pfslot_reseat(2) && !pfslots[2].reseat && pfslot_reseats == reseats + 1);
            pslot_slot *x = &pslots[2];
            assert(x->seated && x->ship == test_ptele_claim && x->docked && !x->controller && !x->walking &&
                   !pfslots[2].walking && !x->walk_room && *(void **)(P2 + 0x70) == test_ptele_claim_room &&
                   pilot_slots[1].runtime == 0x9001u && pilot_slots[1].object == test_ptele_claim &&
                   !*(void **)(test_ptele_claim + 0x200) && test_pslot_singleton() == p1 && !pstk_scope_slot);
            assert(pfslot_ship_here(3) == test_ptele_claim &&
                   !pfslot_may_sit(3, test_ptele_claim)); /* slot 2's ship now */
            /* slot 1's seat click there is refused (presentation/ui/menus/ui_compslot.h: another player's ship) */
            assert(uics_other_slot_seat(test_ptele_claim_room) && !uics_other_slot_seat(NULL));
            assert(pslot_enter(3) && pfslot_sit_down(3) && pslot_leave(3) && pslots[3].walking &&
                   !pfslots[3].reseat && pfslot_foreign == foreign + 2);
            {
                char row[4096];
                assert(pfslot_status(row, sizeof(row)) && strstr(row, " reseat="));
            }
            /* Several players on one ship: slot 3 on foot in slot 2's ship sits at its gunner's post (another player's ship of
             * its faction): aboard, its own ship and slot ship kept, P_3 in that ship's room, no take; released, the post
             * and the ship go with the seat. A post of a ship of another faction: nothing (counted foreign). */
            {
                const pslot_slot gwas = pslots[3];
                const pfslot_slot fwas = pfslots[3];
                int pilot = 0, pos_was = 0;
                memcpy(&pilot, pnat_base + PSLOT_PILOT_POSITION, 4);
                const int gunner = pilot + 7;
                memcpy(&pos_was, pslots[3].player + PFSLOT_POSITION, 4);
                const unsigned char seat_was = pfslots[3].fpc ? pfslots[3].fpc[PFSLOT_FPC_SEAT] : 0,
                                    flag_was = pslots[3].player[PFOOT_PLAYER_FLAG];
                const unsigned char active_was = X4B(pnat_base, PFOOT_ACTIVE)[0];
                unsigned char *own = pslots[3].ship;
                const uint64_t own_rt = pilot_slots[2].runtime;
                const LONG64 sits = pfslot_aboard_sits, f2 = pfslot_foreign;
                assert(pfslot_may_post(3, test_ptele_claim) && !pfslot_may_post(3, own));
                test_ptele_claimed = 0; /* another faction's ship: no post for this slot there */
                assert(pslot_enter(3) && pfslot_sit_down_at(3, gunner, 0) && pslot_leave(3) &&
                       pslots[3].walking && !pslots[3].aboard && pfslot_foreign == f2 + 1);
                test_ptele_claimed = 1;
                assert(pslot_enter(3) && pfslot_sit_down_at(3, gunner, 0) && pslot_leave(3));
                pslot_slot *g = &pslots[3];
                int at = 0;
                memcpy(&at, g->player + PFSLOT_POSITION, 4);
                assert(g->seated && g->at_post == gunner && g->aboard == test_ptele_claim && g->docked &&
                       !g->controller && !g->walking && !pfslots[3].walking && at == gunner &&
                       g->ship == own && pilot_slots[2].runtime == own_rt &&
                       *(void **)(g->player + 0x70) == test_ptele_claim_room &&
                       pfslot_aboard_sits == sits + 1);
                {
                    char row[4096];
                    assert(pfslot_status(row, sizeof(row)) && strstr(row, " aboard="));
                }
                /* No body back at the seat's room while aboard (6 Dec, 185 body_parent): P_3 stays parked in that ship's room. */
                assert(!pfbody_seat_ok(3));
                g->aboard = NULL;
                const int seat_ok = pfbody_seat_ok(3);
                g->aboard = test_ptele_claim;
                assert(seat_ok ==
                       ((pslot_mask >> 2 & 1u) && !g->roomless && g->room && !pilot_slots[2].dead));
                assert(pslot_release(3) && !g->seated && !g->at_post && !g->aboard);
                pslots[3] = gwas;
                pfslots[3] = fwas;
                memcpy(pslots[3].player + PFSLOT_POSITION, &pos_was, 4);
                if (pfslots[3].fpc) {
                    pfslots[3].fpc[PFSLOT_FPC_SEAT] = seat_was;
                }
                pslots[3].player[PFOOT_PLAYER_FLAG] = flag_was;
                X4B(pnat_base, PFOOT_ACTIVE)[0] = active_was;
                pfslot_aboard_sits = sits;
                pfslot_foreign = f2;
            }
            /* back for the blocks below: slot 2 on foot on the bridge again (its seat the fighter again below), slot 3 too */
            assert(pslot_release(2) && !pslots[2].seated);
            pilot_slots[1].resolved = 1;
            pilot_slots[1].object = test_ptele_home[0];
            pilot_slots[1].runtime = 0x7001u;
            pilot_slots[1].renewed = 1;
            pslot_seat_untaken = 1;
            assert(pslot_seat(2) && pslots[2].docked);
            pslot_seat_untaken = 0;
            assert(pslot_enter(2) && pfslot_stand(2, 100.0, 0, NULL) && pslot_leave(2));
            pslots[2].docked = 0;
            for (unsigned k = 2; k <= 3; k++) {
                *(void **)(pslots[k].player + 0x70) = bridge;
                pslots[k].walk_room = bridge;
            }
            pfslot_owner_test = NULL;
            pfslot_ship_docked_test = docked_was;
            test_ptele_ids[4] = 0;
            test_ptele_objects[4] = NULL;
            pfslot_reseats = reseats;
            pfslot_foreign = foreign;
        }
        /* Nothing due: the pass does nothing more (X4 asks again where it still wants to). */
        assert(pvehk_pass(2, take + 6) && pslots[2].walking && pslots[2].ship == test_ptele_home[0]);
        /* A continued session's slots where they were saved (players/slots/pilot_start.h). Slot 2 on foot on the bridge: its first seat
         * in its own ship is untaken and no body's, its controls are left alone, and in the window it stands at the saved
         * place in that room. A room that is not there: the seat stays. Slot 3 in its suit: out, with the ship it left. */
        {
            pslot_slot *x = &pslots[2];
            pdeath_slot *d = &pdeath_slots[2];
            float m[16];
            const pstart_slot foot = {PSTART_FOOT, 0x3eaa7u, {1.5f, 0.25f, -2.0f, 1.0f, 0.0f}, {0}},
                              gone = {PSTART_FOOT, 0xdeadu, {0}, {0}},
                              suit = {PSTART_SUIT, 0x3ce11u, {0}, {0}};
            pstart_posrot(foot.place, m);
            assert(m[0] == 1.5f && m[1] == 0.25f && m[2] == -2.0f && m[4] == 0.0f && m[6] == -1.0f &&
                   m[9] == 1.0f && m[12] == 1.0f && m[14] == 0.0f);
            pstart_reverse_test = test_ptele_reverse;
            test_ptele_ids[4] = 0x22fcc2u;
            test_ptele_objects[4] = bridge;
            (void)pdeath_take_events();
            const int vector_was = pslot_vector_on;
            pslot_vector_on = 1;
            pstart_test.ship = test_pstart_ship;
            pstart_test.box = test_pstart_bounds;
            /* the room gone; a stranger's ship; outside the place; there; there in a stranger's station */
            for (unsigned way = 0; way < 5; way++) {
                static const char *const whys[] = {"roomgone:2,nostart:2", "stranger:2,nostart:2",
                                                   "outside:2,nostart:2", "stood:2,board:2",
                                                   "stood:2,board:2"};
                const int pass = way >= 3;
                test_pstart_players = way != 1 && way != 4;
                test_ptele_carrier_station = way == 4;
                for (unsigned i = 0; i < 12; i++) {
                    test_pstart_box[i] = way == 2 ? 1.0f : i < 4 ? 30.0f : 0.5f;
                }
                if (way == 2) { /* its middle 40 m off: 1 m and the margin do not reach the place */
                    test_pstart_box[6] = 40.0f;
                }
                assert(pslot_release(2) && !x->seated);
                pfslots[2].walking = 0;
                pilot_slots[1].resolved = 1;
                pilot_slots[1].object = test_ptele_home[0];
                pilot_slots[1].runtime = 0x7001u;
                pilot_slots[1].renewed = 1;
                pstart[2] = way ? foot : gone;
                assert(pslot_seat(2) && x->seated && x->docked && !x->controller && !x->walking &&
                       !phelm_board && !pfbody_seat_ok(2) && x->vector[x->post] == test_ptele_home[0]);
                /* Regression: saved-on-foot untaken seat keeps s->vector[s->post] == s->ship until
                 * pstart_pass stands slot 2 up at pilot_start + PSTART_LAG, so GetPlayerOccupiedShipID
                 * (pres_start at pilot_start) and pslot_post_diag see the occupied ship (no reason=162 / pq_miss=0xc). */
                {
                    unsigned char **vec_begin = NULL, **vec_end = NULL, *first = NULL;
                    memcpy(&vec_begin, P2 + X4_OFF_ENTITY_OCCUPIED_BEGIN, 8);
                    memcpy(&vec_end, P2 + X4_OFF_ENTITY_OCCUPIED_END, 8);
                    for (unsigned char **vp = vec_begin; vp && vp < vec_end && !first; vp++) {
                        first = *vp;
                    }
                    assert(first == test_ptele_home[0]);
                }
                assert(pfslot_undocked() && x->docked && !x->controller);
                assert(pstart_pass(2, pilot_start + PSTART_LAG - 1) && !x->walking &&
                       pstart[2].kind == PSTART_FOOT && x->vector[x->post] == test_ptele_home[0]);
                if (pass) {
                    test_ptele_start_refusal();
                }
                test_ptele_room_count = test_ptele_post_count = 0;
                const pfbody_mark_fn mark_was = pfbody_mark;
                const unsigned char placed_was = P2[PFBODY_PLACED],
                                    ship_was = test_ptele_home[0][PFBODY_PLACED];
                pfbody_mark = test_pfbody_mark;
                P2[PFBODY_PLACED] = 0;
                test_ptele_home[0][PFBODY_PLACED] = 1;
                assert(pstart_pass(2, pilot_start + PSTART_LAG) && !pstart[2].kind && !pstk_scope_slot &&
                       test_pslot_singleton() == p1);
                assert(P2[PFBODY_PLACED] == pass); /* on foot: in the universe for X4 and MD */
                pfbody_mark = mark_was;
                P2[PFBODY_PLACED] = placed_was;
                test_ptele_home[0][PFBODY_PLACED] = ship_was;
                const char *e = pdeath_take_events();
                assert(e && strstr(e, whys[way]));
                if (!pass) {
                    assert(e && strstr(e, "nostart:2") && !x->walking && x->docked &&
                           !test_ptele_room_count && x->ship == test_ptele_home[0] &&
                           x->vector[x->post] == test_ptele_home[0]);
                    continue;
                }
                assert(e && strstr(e, "board:2") && x->walking && pfslots[2].walking && !x->docked &&
                       !x->controller && x->ship == test_ptele_home[0] && x->vector[x->post] == NULL);
                assert(x->walk_room == bridge && pslot_at(x) == bridge && *(void **)(P2 + 0x70) == bridge &&
                       test_ptele_room_count == 1 && test_ptele_room_calls[0].self == P2 &&
                       test_ptele_room_calls[0].room == bridge && test_ptele_room_calls[0].scope == 2);
            }
            pslot_vector_on = vector_was;
            test_ptele_carrier_station = 0;
            assert(pstart_pass(2, pilot_start + PSTART_LAG + 1) && x->walking); /* nothing more */
            /* The second /unstuck: the pilot's seat of its own ship, asked for in the step and taken in the foot
             * slots' pass; not for who sits, is dead or out in the suit, nor a ship of somebody else. */
            {
                const pfslot_slot f2 = pfslots[2];
                pdeath_slot *const d2 = &pdeath_slots[1];
                const int out_was = d2->out;
                pfslot_owner_test = test_pstart_company;
                pfslots[2].reseat = NULL;
                test_pstart_players = 0;
                assert(!strcmp(pstart_home(2), "no_ship") && !pfslots[2].reseat);
                test_pstart_players = 1;
                x->walking = 0;
                assert(!strcmp(pstart_home(2), "seated"));
                x->walking = 1;
                pilot_slots[1].dead = 1;
                assert(!strcmp(pstart_home(2), "dead"));
                pilot_slots[1].dead = 0;
                d2->out = 2;
                assert(!strcmp(pstart_home(2), "suit") && !pfslots[2].reseat);
                d2->out = out_was;
                assert(!strcmp(pstart_home(PILOT_SLOTS + 1), "slot"));
                (void)pdeath_take_events();
                assert(!pstart_home(2) && pfslots[2].reseat == x->ship && pfslots[2].reseat_id == 0x7001u);
                const char *const e = pdeath_take_events();
                assert(e && strstr(e, "seathome:2"));
                pfslot_owner_test = NULL;
                pfslots[2] = f2;
            }
            /* A room whose size X4 does not say: taken as it is. */
            memset(test_pstart_box, 0, sizeof(test_pstart_box));
            assert(!pstart_room_term(bridge, foot.place));
            /* At a post aboard: on foot there, then at that post of the ship around it in the same step (its own ship stays its
             * ship); a post this X4 does not have, the pilot's, or a ship of another faction: it stands there. */
            {
                static unsigned char table[0x60], names[3][32];
                void *begin = names, *end = names + 3, *at = table, *was = NULL;
                int pilot = 0;
                memset(names, 0, sizeof(names));
                memcpy(names[1], "pilotcontrol", 12);
                *(uint64_t *)(names[1] + 0x10) = 12;
                *(uint64_t *)(names[1] + 0x18) = 15;
                memcpy(names[2], "gunnercontrol", 13);
                *(uint64_t *)(names[2] + 0x10) = 13;
                *(uint64_t *)(names[2] + 0x18) = 15;
                memcpy(table + 0x40, &begin, 8);
                memcpy(table + 0x48, &end, 8);
                memcpy(&was, pnat_base + PSLOT_POST_NAMES, 8);
                memcpy(pnat_base + PSLOT_POST_NAMES, &at, 8);
                memcpy(&pilot, pnat_base + PSLOT_PILOT_POSITION, 4);
                {
                    const int one = 1;
                    memcpy(pnat_base + PSLOT_PILOT_POSITION, &one, 4);
                }
                pfslot_owner_test = test_ptele_owner;
                const char *const posts[] = {"nosuchpost", "pilotcontrol", "gunnercontrol"};
                for (unsigned i = 0; i < 3; i++) {
                    const LONG64 sits = pfslot_aboard_sits;
                    assert(pslot_release(2));
                    pfslots[2].walking = 0;
                    pilot_slots[1].resolved = 1;
                    pilot_slots[1].object = test_ptele_home[0];
                    pilot_slots[1].runtime = 0x7001u;
                    pilot_slots[1].renewed = 1;
                    pstart[2] = foot;
                    memcpy(pstart[2].post, posts[i], strlen(posts[i]) + 1);
                    void *const dock = *(void **)(test_ptele_home[0] + 0x70);
                    memset(test_ptele_home[0] + 0x70, 0, 8); /* its own ship not under this one */
                    test_ptele_room_count = test_ptele_post_count = 0;
                    assert(pslot_seat(2) && pstart_pass(2, pilot_start + PSTART_LAG) && !pstart[2].kind &&
                           x->ship == test_ptele_home[0] && pslot_at(x) == bridge);
                    if (i < 2) {
                        assert(x->walking && !x->at_post && !x->aboard && pfslot_aboard_sits == sits);
                    } else {
                        assert(!x->walking && !pfslots[2].walking && x->docked && x->at_post == 2 &&
                               x->aboard == test_ptele_carrier && pfslot_aboard_sits == sits + 1 &&
                               !pfbody_seat_ok(2));
                    }
                    memcpy(test_ptele_home[0] + 0x70, &dock, 8);
                }
                /* back on foot on the bridge for what follows */
                assert(pslot_release(2));
                pfslots[2].walking = 0;
                pfslot_owner_test = NULL;
                pilot_slots[1].resolved = 1;
                pilot_slots[1].object = test_ptele_home[0];
                pilot_slots[1].runtime = 0x7001u;
                pilot_slots[1].renewed = 1;
                pstart[2] = foot;
                test_ptele_room_count = test_ptele_post_count = 0;
                assert(pslot_seat(2) && pstart_pass(2, pilot_start + PSTART_LAG) && x->walking);
                memcpy(pnat_base + PSLOT_POST_NAMES, &was, 8);
                memcpy(pnat_base + PSLOT_PILOT_POSITION, &pilot, 4);
                (void)pdeath_take_events();
            }
            {
                unsigned char *const ship = pslots[3].ship;
                void *was = NULL, *const suit_vt = X4B(pnat_base, PVEH_SUIT_VTABLE);
                const pdeath_slot d_was = *d;
                memcpy(&was, ship, 8);
                memset(d, 0, sizeof(*d));
                pstart[3] = suit;
                assert(pstart_pass(3, take + 2) && !d->out && !pstart[3].kind); /* no suit: its seat stays */
                memcpy(ship, &suit_vt, 8);
                pstart[3] = suit;
                assert(pstart_pass(3, take + 2) && d->out == 2 && d->home == 0x7002u && !pstart[3].kind);
                memcpy(ship, &was, 8);
                *d = d_was;
                memset(&pvehk_watch[2], 0, sizeof(pvehk_watch[2]));
                const char *e = pdeath_take_events();
                assert(e && strstr(e, "nostart:3") && strstr(e, "suited:3"));
            }
            pilot_slots[1].dead = 1;
            pstart[2] = foot;
            assert(pstart_pass(2, pilot_start + PSTART_LAG) && !pstart[2].kind);
            pilot_slots[1].dead = 0;
            pstart_reverse_test = NULL;
            memset(&pstart_test, 0, sizeof(pstart_test));
            test_ptele_ids[4] = 0;
            test_ptele_objects[4] = NULL;
        }
        /* GET_UP on the bridge: slot 2 sits down in the ship it left, stored in the transport: the docked seat, no take. */
        {
            int (*const docked_test)(const unsigned char *) = pfslot_ship_docked_test;
            pfslot_ship_docked_test = NULL;
            assert(pslot_enter(2) && pfslot_sit_down(2) && pslot_leave(2));
            assert(pslots[2].docked && !pslots[2].controller && !pslots[2].walking &&
                   *(void **)(P2 + 0x70) == test_ptele_home_room[0] &&
                   !*(void **)(test_ptele_home[0] + 0x200));
            test_ptele_taken_turn();
            pfslot_ship_docked_test = docked_test;
        }
        /* Back to the fixture's state for the blocks below: both seated in their fighters again, walking on the bridge. */
        for (unsigned k = 2; k <= 3; k++) {
            pslot_slot *x = &pslots[k];
            pfslot_slot *f = &pfslots[k];
            assert(pslot_release(k) && !x->seated);
            f->walking = 0;
            memset(x->player + 0x200, 0, 8);
            pilot_slots[k - 1].resolved = 1;
            pilot_slots[k - 1].object = test_pslot3_ship[k - 2];
            pilot_slots[k - 1].runtime = 0;
            pilot_slots[k - 1].renewed = 0;
            assert(pslot_seat(k) && x->controller == test_pslot3_c[k - 2]);
            assert(pslot_enter(k));
            assert(InterlockedCompareExchangePointer((void *volatile *)x->controller,
                                                     pnat_base + PSLOT_VTABLE,
                                                     &x->vt.slots[0]) == (void *)&x->vt.slots[0]);
            test_pslot3_release(x->ship);
            x->controller = NULL;
            assert(pslot_leave(k));
            memset(test_ptele_fpc[k - 2], 0, sizeof(test_ptele_fpc[k - 2]));
            x->walking = 1;
            f->walking = 1;
            f->fpc = test_ptele_fpc[k - 2];
            *(void **)(x->player + 0x70) = bridge;
            x->walk_room = bridge;
        }
        /* Shift+D (UNDOCK) on the bridge: each slot's own fighter is docked under the transport it stands in, X4 may take it
         * there (715330): X4's TeleportTo into the fighter, in the slot's scope, on foot (0, 1, 0, 1, no room, no offset);
         * the notice on this client's own slot's UI only (client 3). DOCK_ACTION on foot: nothing. A fighter elsewhere, or
         * X4's no: nothing moves; a running conversation: nothing. No suit any more. */
        {
            const ptele_teleport_fn tp_was = ptele_teleport_to;
            const ptele_may_fn may_was = ptele_may;
            const ptele_notice_fn notice_was = ptele_notice;
            const unsigned own_was = pstk_capture_slot;
            const int talk_was = cvo_talk_local_test;
            cvo_talk_local_test = 0; /* sector loading off: the conversation is asked at the apply */
            ptele_teleport_to = test_ptele_teleport;
            ptele_may = test_ptele_may;
            ptele_notice = test_ptele_notice;
            pstk_capture_slot = 3;
            test_ptele_tp_count = test_ptele_mays = test_ptele_notices = 0;
            test_ptele_may_answer = 1;
            pdeath_armed = 1;
            const unsigned undock = X4_INPUT_ACTION_UNDOCK;
            assert(pvehk_home_key(2, undock) &&
                   pvehk_home_key(3, undock)); /* from the pass (no scope): opened for each */
            assert(test_ptele_tp_count == 2 && test_ptele_mays == 2 && test_ptele_notices == 1 &&
                   !pstk_scope_slot && test_pslot_singleton() == p1);
            for (unsigned i = 0; i < 2; i++) {
                assert(test_ptele_tps[i].player == test_pslot3_p[i] &&
                       test_ptele_tps[i].target == test_pslot3_ship[i] && !test_ptele_tps[i].a &&
                       test_ptele_tps[i].b == 1 && !test_ptele_tps[i].c && test_ptele_tps[i].d == 1 &&
                       !test_ptele_tps[i].room && !test_ptele_tps[i].offset && !test_ptele_tps[i].last &&
                       test_ptele_tps[i].scope == i + 2 && test_ptele_tps[i].singleton == test_pslot3_p[i] &&
                       test_ptele_tps[i].time == 100.0);
            }
            assert(pslot_enter(2) && pvehk_home_key(2, undock) && pstk_scope_slot == 2 && pslot_leave(2) &&
                   test_ptele_tp_count == 3 && test_ptele_tps[2].scope == 2);
            assert(pvehk_home_key(2, 0xaf) && test_ptele_tp_count == 3 &&
                   !pdeath_slots[1].out); /* DOCK_ACTION on foot: nothing, no suit */
            test_ptele_may_answer = 2;
            assert(pvehk_home_key(2, undock) && test_ptele_tp_count == 3 && ptele_keys_refused == 1);
            test_ptele_may_answer = 1;
            {
                void *elsewhere = test_ptele_carrier;
                memcpy(test_pslot3_ship[0] + 0x70, &elsewhere, 8);
            } /* under the transport, not in its dock room: still under it */
            assert(pvehk_home_key(2, undock) && test_ptele_tp_count == 4);
            memset(test_pslot3_ship[0] + 0x70, 0, 8);
            assert(pvehk_home_key(2, undock) && test_ptele_tp_count == 4 &&
                   ptele_keys_none == 1); /* in space */
            assert(!ptele_picker_take()); /* another client's request */
            pstk_capture_slot = 2;
            assert(pvehk_home_key(2, undock) && test_ptele_tp_count == 4 && ptele_picker_take() &&
                   !ptele_picker_take());
            ptele_picker_request(2);
            ptele_picker_tick -= 2;
            assert(!ptele_picker_take());
            pstk_capture_slot = 3;
            {
                void *dock = test_ptele_dock;
                memcpy(test_pslot3_ship[0] + 0x70, &dock, 8);
            }
            {
                static unsigned char talk[0x200];
                void *c = talk;
                memset(talk, 0, sizeof(talk));
                *(int *)(talk + X4_OFF_CONVERSATION_MANAGER_STATE) = 2;
                memcpy(pnat_base + PFSLOT_CONVERSATION, &c, 8);
                assert(pvehk_home_key(3, undock) && test_ptele_tp_count == 4 && ptele_keys_busy == 1 &&
                       !ptele_picker_take());
                const int armed_before = cvo_armed;
                const unsigned owner_before = cvo_owner;
                int (*const state_before)(int *, int *) = cvo_state;
                *(int *)(talk + X4_OFF_CONVERSATION_MANAGER_STATE) = 5;
                cvo_armed = 1;
                cvo_state = NULL;
                cvo_owner = 1;
                /* Another player's conversation (active state 5 or suspended menu state 6) must NOT block
                 * Slot 3 from teleporting directly to its docked ship. */
                assert(pvehk_home_key(3, undock) && test_ptele_tp_count == 5 && ptele_keys_busy == 1 &&
                       !ptele_picker_take());
                *(int *)(talk + X4_OFF_CONVERSATION_MANAGER_STATE) = 6;
                assert(pvehk_home_key(3, undock) && test_ptele_tp_count == 6 && ptele_keys_busy == 1 &&
                       !ptele_picker_take());
                /* Slot 3's own conversation DOES block Slot 3. */
                cvo_owner = 3;
                assert(pvehk_home_key(3, undock) && test_ptele_tp_count == 6 && ptele_keys_busy == 2 &&
                       !ptele_picker_take());
                cvo_armed = armed_before;
                cvo_owner = owner_before;
                cvo_state = state_before;
                memset(pnat_base + PFSLOT_CONVERSATION, 0, 8);
            }
            pslots[2].walking = 0;
            assert(!pvehk_home_key(2, undock) && test_ptele_tp_count == 6);
            pslots[2].walking = 1; /* seated: X4's own handler */
            {
                char row[4096];
                assert(ptele_status(row, sizeof(row)) && strstr(row, " undock=11/6/2/1/2"));
            }
            ptele_teleport_to = tp_was;
            ptele_may = may_was;
            ptele_notice = notice_was;
            pstk_capture_slot = own_was;
            cvo_talk_local_test = talk_was;
            ptele_keys = ptele_keys_moved = ptele_keys_none = ptele_keys_refused = ptele_keys_busy = 0;
        }
        memset(pdeath_slots, 0, sizeof(pdeath_slots));
        pdeath_armed = 0;
        pdeath_find = NULL;
        pdeath_map = NULL;
        pfslot_fn = fn_was;
        test_pslot3_ship_vt[PDEATH_KILL_SLOT] = kill_was;
        ptele_board_noted = ptele_board_done = ptele_board_gone = 0;
        (void)ptele_take_rows();
    }
    /* The fail-safe in the pass: X4 gave P_2 a camera (and made it this client's), or holds P_2 in the bridge's child table:
     * stop 222 with the why and the slot. */
    {
        void *camera = test_ptele_camera;
        memcpy(P2 + PFBODY_CAMERA, &camera, 8);
        assert(!ptele_pass(take + 6) && ptele_failed && !strcmp(ptele_why, "slot_camera") &&
               ptele_failed_slot == 2 && pnat_failed && pilot_stop_reason() == 222u);
        memset(P2 + PFBODY_CAMERA, 0, 8);
        ptele_failed = 0;
        ptele_why = "-";
        ptele_failed_slot = 0;
        ptele_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        assert(ptele_pass(take + 6));
        test_ptele_list(bridge, P2);
        assert(!ptele_pass(take + 7) && !strcmp(ptele_why, "slot_connected") && ptele_failed_slot == 2 &&
               pilot_stop_reason() == 222u);
        ptele_failed = 0;
        ptele_why = "-";
        ptele_failed_slot = 0;
        ptele_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        pfbody_mask = 2;
        assert(ptele_pass(take + 7));
        pfbody_mask = 0; /* a body of ours in the tree is no sign */
        test_ptele_list(bridge, NULL);
    }
    /* The leave's check is named; a failed parent check where X4 holds P_2 stops with 222 at once, before drive_leave. */
    {
        test_ptele_list(bridge, P2);
        pslots[2].walk_room = NULL; /* the seat's pointer is the cockpit, X4 put P_2 on the bridge */
        assert(pslot_enter(2) && !pslot_leave(2) && !strcmp(pslot_leave_last, "parent") &&
               pslot_leave_slot == 2 && pslot_leave_parent_id == 0x22fcc2u && pslot_leave_at_id == 0x3d862u &&
               !pstk_scope_slot && test_pslot_singleton() == p1);
        assert(ptele_failed && !strcmp(ptele_why, "slot_connected") &&
               !strcmp(pnat_fail_stage, "slot_connected") && pilot_stop_reason() == 222u);
        pslot_async("drive_leave");
        assert(!strcmp(pslot_why, "drive_leave:parent"));
        pfslot_async("slot_update_leave");
        assert(!strcmp(pfslot_why, "slot_update_leave:parent") && pilot_stop_reason() == 222u);
        pfslot_async("slot_update_leave");
        assert(!strcmp(pfslot_why, "slot_update_leave:parent")); /* the same text again */
        {
            char row[8192];
            assert(pslot_status(row, sizeof(row)) && strstr(row, " leave=") &&
                   strstr(row, "/parent/2/22fcc2/3d862 unseat_kept=0"));
        }
        {
            char row[1024];
            assert(pilot_why_text(row, sizeof(row)) &&
                   strstr(row, " teleport=failed teleport_why=slot_connected teleport_slot=2") &&
                   strstr(row, " leave=parent") && strstr(row, "slots_why=drive_leave:parent"));
        }
        assert(pslot_enter(2));
        pslot_slot *x = &pslots[2];
        x->walk_room = bridge;
        assert(pslot_leave(2) && !pslot_leave_last); /* passes: none named */
        pslot_why = "-";
        pslot_failed = 0;
        pslot_stage = "seated";
        pfslot_failed = 0;
        pfslot_why = "-";
        pfslot_stage = "walking";
        pfoot_failed = 0;
        pfoot_why = "-";
        ptele_failed = 0;
        ptele_why = "-";
        ptele_failed_slot = 0;
        ptele_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
    }
    /* The restore of an abnormal stop. Slot 2: X4 connected it to the bridge and made it a camera that is this client's: the
     * cameras back to this client's player's (X4's setter, then +0x3d0), P_2 off the bridge by X4's call in its scope and
     * held, the seat's pointer back; its release then ends the seat as usual. Slot 3: X4 holds it, but it cannot be taken off
     * (no call): kept where X4 put it, and its release does not write +0x70 = NULL. */
    {
        void *camera = test_ptele_camera, *own = test_ptele_own_camera;
        memcpy(P2 + PFBODY_CAMERA, &camera, 8);
        memcpy(p1 + PFBODY_CAMERA, &own, 8);
        memcpy(test_pnat_universe + PFBODY_CAMERAS, &camera, 8);
        memcpy(test_pnat_universe + PFBODY_CAMERAS + 8, &camera, 8);
        test_ptele_list(bridge, P2);
        pfbody_connect = test_ptele_connect;
        pfbody_filter = test_pfbody_filter_object;
        test_ptele_takeoffs = 0;
        test_ptele_set_cameras = 0;
        const int32_t hold = *(int32_t *)(P2 + PFBODY_HOLD);
        ptele_restore();
        void *now[2];
        memcpy(now, test_pnat_universe + PFBODY_CAMERAS, 16);
        assert(now[0] == own && now[1] == own && test_ptele_set_cameras == 1 && ptele_cameras_back == 1);
        assert(test_ptele_takeoffs == 1 && test_ptele_takeoff_singleton == P2 && ptele_taken_off == 1 &&
               *(int32_t *)(P2 + PFBODY_HOLD) == hold && *(void **)(P2 + 0x70) == bridge &&
               !pslot_listed(P2) && !pstk_scope_slot && test_pslot_singleton() == p1 && !ptele_installed);
        {
            void *entry = NULL;
            memcpy(&entry, X4P(PTELE_ENTRY), 8);
            assert(entry == (void *)(X4P(PTELE_HANDLER)));
        }
        const LONG64 kept = pslot_unseat_kept;
        assert(pslot_release(2) && !pslots[2].seated && !*(void **)(P2 + 0x70) && pslot_unseat_kept == kept);
        test_ptele_list(bridge, P3);
        pfbody_connect = NULL;
        ptele_restore();
        assert(ptele_kept == 1 && test_ptele_takeoffs == 1 && *(void **)(P3 + 0x70) == bridge &&
               pslot_listed(P3));
        assert(pslot_release(3) && !pslots[3].seated && *(void **)(P3 + 0x70) == bridge &&
               pslot_unseat_kept == kept + 1);
        {
            char row[4096];
            assert(ptele_status(row, sizeof(row)) && strstr(row, " x4=1/1/1"));
        }
        memset(P2 + PFBODY_CAMERA, 0, 8);
        memset(P3 + 0x70, 0, 8);
        test_ptele_list(bridge, NULL);
    }
    /* stop+1: the entry X4's again (a no-op after the restore here), released. */
    assert(ptele_pass(pilot_stop + 1) && !strcmp(ptele_stage, "released"));
    assert(pslot_release_all() && !pslots[2].seated && !pslots[3].seated);
    /* Reset everything this block set. */
    ptele_armed = 0;
    ptele_installed = 0;
    ptele_failed = 0;
    ptele_why = "-";
    ptele_stage = "off";
    ptele_failed_slot = 0;
    pslot_moved_note = NULL;
    ptele_fade_site = 0;
    ptele_original = NULL;
    ptele_room_ok_test = NULL;
    ptele_room_handler = NULL;
    ptele_set_camera = NULL;
    memset(X4P(PTELE_ENTRY), 0, 8);
    ptele_applied = ptele_held = ptele_refused = ptele_passed = ptele_cameras_back = ptele_taken_off =
            ptele_kept = 0;
    memset(ptele_slots, 0, sizeof(ptele_slots));
    pvehk_event_test = NULL;
    pvehk_events_on = saved_events;
    pfbody_armed = saved_bodies;
    pfbody_connect = saved_connect;
    pfbody_filter = saved_filter;
    pfbody_mask = saved_mask;
    pdeath_armed = saved_death;
    pfslot_armed = 0;
    memset(pfslots, 0, sizeof(pfslots));
    pslot_leave_last = NULL;
    memcpy(test_pnat_universe + PFBODY_CAMERAS, saved_cams, 16);
    memcpy(p1 + PFBODY_CAMERA, &saved_p1_camera, 8);
    test_pslot3_ship_vt[PSLOT_IS_CLASS] = NULL;
    for (unsigned i = 0; i < 2; i++) {
        memset(test_pslot3_room[i] + 0x70, 0, 8);
        memset(test_pslot3_ship[i] + 0x70, 0, 8);
    }
    memset(&pilot_slots[2], 0, sizeof(pilot_slots[2]));
    cvt[3] = saved_c_is;
    cvt[20] = saved_c_next;
    vps_create = test_pslot_factory;
    pnat_fn.controller = test_pslot_controller_of;
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    pnat_mode = saved_mode;
    pilot_start = saved_start;
    pilot_stop = saved_stop;
    printf("pilot teleport: slots 2 and 3 moved to the carrier's bridge in their own scopes in one tick (no ConnectTo, no camera, MD's "
           "notices), slot 1 and the rest X4's or held, stop 222 for X4's connect and camera (also from a failed leave), leave checks named, "
           "the restore's cameras and take-off, kept where X4 holds it; the board: both suits docked at the transport, X4's entry in each "
           "slot's scope, its event noted, then on foot on the bridge at X4's place, seated without a take in the stored fighter each left, "
           "the sit-down there the docked seat, another player's ship refused, a claimed ship's seat taken over in the pass; "
           "Shift+D on foot into each slot's own docked fighter by X4's TeleportTo PASS\n");
}
/* X4 9.00: the pins, the two vtable entries, and what the header says the code does around them. */
static void test_pilot_teleport_image(const char *path) {
    unsigned char *const mapped = test_pmath_map(path), *const saved = image;
    image = mapped;
    ptele_pins_checked = 0;
    assert(ptele_pins());
#define TPT_CALL(at) ((unsigned)X4REL((at) + 5u, *(const int32_t *)(X4B(mapped, at) + 1)))
#define TPT_RIP(at, len) ((unsigned)X4REL((at) + (len), *(const int32_t *)(X4B(mapped, (at) + (len) - 4))))
    /* The decision: rbx is zero from 0x711952 (xor ebx,ebx); the room and the offset are rbx, the fourth argument r8b 0. */
    assert(X4B(mapped, 0x711952)[0] == 0x33 && X4B(mapped, 0x711953)[0] == 0xdb);
    assert(!memcmp(X4B(mapped, 0x7136b9), "\x48\x89\x5c\x24\x40\x48\x89\x5c\x24\x38", 10) &&
           !memcmp(X4B(mapped, 0x7136d6), "\x45\x33\xc0", 3));
    assert(X4B(mapped, 0x713672)[0] == 0xe8 && TPT_CALL(0x713672) == 0x74cd30u &&
           X4B(mapped, 0x7136df)[0] == 0xe8 && TPT_CALL(0x7136df) == 0x7154b0u);
    /* ...7143c0's fourth argument is that byte, and its draw is in the branch the byte skips. */
    assert(!memcmp(X4B(mapped, 0x7154fa), "\x41\x0f\xb6\xd8", 4) &&
           !memcmp(X4B(mapped, 0x715b4b), "\x44\x0f\xb6\xcb", 4) && TPT_CALL(0x715b5a) == 0x7143c0u);
    assert(!memcmp(X4B(mapped, 0x714463), "\x84\xdb\x0f\x84", 4) &&
           X4REL(0x71446bu, *(int32_t *)(X4B(mapped, 0x714467))) == 0x714587u &&
           TPT_CALL(0x714508) == 0x4512f0u && 0x714508u > 0x71446bu && 0x714508u < 0x714587u);
    /* The target's two tags (transporter, location_cockpit) and the volume's (bit 40): their names where X4 registers them. */
    assert(TPT_RIP(0x714591, 6) == 0x395cf34u && TPT_RIP(0x71459a, 6) == 0x395ccf4u);
    assert(TPT_RIP(0x8da924, 6) == 0x395cf34u && TPT_RIP(0x8da8d9, 7) == 0x29fcaa0u &&
           !strcmp((const char *)X4B(mapped, 0x29fcaa0u), "transporter"));
    assert(TPT_RIP(0x8d8404, 6) == 0x395ccf4u && TPT_RIP(0x8d83b9, 7) == 0x2b8ab78u &&
           !strcmp((const char *)X4B(mapped, 0x2b8ab78u), "location_cockpit"));
    assert(TPT_RIP(0x8daa2c, 6) == 0x395cf44u && TPT_RIP(0x8da9e1, 7) == 0x2b8b0d0u &&
           !strcmp((const char *)X4B(mapped, 0x2b8b0d0u), "trigger_invalid_character_position"));
    assert(TPT_RIP(0x88a998, 6) == 0x395cf44u &&
           *(const uint64_t *)(X4B(mapped, 0x88a9c5)) == 0x10000000000ull &&
           *(const uint64_t *)(X4B(mapped, 0x74cd76)) == 0x10000000000ull);
    /* The event's dispatch calls slot 76 (+0x260) with the flags +0x60..+0x62 and the place at +0x20. */
    assert(!memcmp(X4B(mapped, 0x9b1fc8), "\x4c\x8b\xb0\x60\x02\x00\x00", 7) &&
           !memcmp(X4B(mapped, 0x9b2008), "\x48\x8d\x47\x20", 4) &&
           !memcmp(X4B(mapped, 0x9b2027), "\x41\xff\xd6", 3));
#ifdef PTELE_STORY
    /* A story's words: the connect of add_actor_to_room, leave_control_position's entry and the stand-up it asks and calls. */
    {
        uint64_t at = 0;
        memcpy(&at, X4B(mapped, PTELE_STORY_LEAVE_ENTRY), 8);
        assert(ptele_story_pinned() && X4B(mapped, PTELE_STORY_CALL)[0] == 0xe8 &&
               TPT_CALL(PTELE_STORY_CALL) == PTELE_STORY_CONNECT && (PTELE_STORY_CALL & 15u) + 5u <= 16u);
        assert(at == (uint64_t)(uintptr_t)(X4B(mapped, PTELE_STORY_LEAVE)) ||
               at == 0x140000000ull + x4_rva(PTELE_STORY_LEAVE));
        assert(TPT_CALL(0x11336da) == PFSLOT_MAY_STAND && TPT_CALL(0x11336f0) == PHELM_STAND);
    }
#endif
    /* The fade: 0xfa7330 from 0x713c3f, its handle kept at [0x6cf1578]+0x1d0. */
    assert(TPT_CALL(0x713c3f) == PVEHK_FADE && TPT_RIP(0x713c11, 7) == 0x6cf1578u &&
           !memcmp(X4B(mapped, 0x713c44), "\x48\x89\x87\xd0\x01\x00\x00", 7));
    /* UNDOCK on foot (71b190): the player faction's ships (g_PlayerFaction 0x38f4bd0), 715330 == 1, the notice (0xd3, 8, 0x4d),
     * TeleportTo(player, ship, 0, 1, 0, 1, now, NULL, NULL, 0). */
    assert(TPT_RIP(0x71b34c, 7) == 0x38f4bd0u && TPT_CALL(0x71b580) == PTELE_MAY_TELEPORT &&
           !memcmp(X4B(mapped, 0x71b585), "\x83\xf8\x01", 3));
    assert(TPT_RIP(0x71b58e, 7) == PTELE_NOTICE_DATA && TPT_RIP(0x71b5a9, 7) == PTELE_NOTICE_OWNER &&
           TPT_CALL(0x71b5b0) == PTELE_NOTICE &&
           !memcmp(X4B(mapped, 0x71b59a), "\x41\xb9\x4d\x00\x00\x00\x45\x8d\x41\xbb\xba\xd3\x00\x00\x00",
                   15));
    assert(!memcmp(X4B(mapped, 0x71b5d4), "\xc6\x44\x24\x48\x00", 5) &&
           !memcmp(X4B(mapped, 0x71b5f3), "\xc6\x44\x24\x28\x01\xc6\x44\x24\x20\x00\x41\xb1\x01\x45\x33\xc0",
                   16) &&
           TPT_CALL(0x71b609) == PTELE_TELEPORT_TO);
#undef TPT_CALL
#undef TPT_RIP
    /* Another build: a changed byte of the decision refuses the arming. */
    {
        X4B(mapped, 0x7136d6)[0] ^= 1;
        ptele_pins_checked = 0;
        assert(!ptele_pins() && pin_failed_rva == 0x713600u);
        X4B(mapped, 0x7136d6)[0] ^= 1;
    }
    ptele_pins_checked = 0;
    image = saved;
    VirtualFree(mapped, 0, MEM_RELEASE);
    printf("pinned native image pilot teleport verified (vfunc76 0x7052f0 at 0x2b32c08, the dispatch 0x9b1f80, TeleportTo's room and offset "
           "none, no draw, the bridge transporter's tags, bit 40 = trigger_invalid_character_position, the fade 0x713c3f, UNDOCK on foot 0x71b190)\n");
}
