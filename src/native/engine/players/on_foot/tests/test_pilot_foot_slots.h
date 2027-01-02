/* Slots 2..N on foot (players/on_foot/pilot_foot_slots.h) and the bodies' park around a get-up (players/on_foot/pilot_foot_body.h), on
 * the slot fixtures of test_pilot_slots (client 2, slot 2's seat in its scope): arming and every refusal, slot 2's
 * verdicts and Get Up claim, the stand-up consumed in slot 2's scope (the conversation manager and 716d80 asked, the
 * seat's controller released, the FPC made, its first update with this client's FIRST_PERSON flags held, X4's
 * placement target, the control position none, the seat flag, the bank start), slot 2's own walking bank swapped by the
 * scope, its walking key into that bank only, the update after X4's at 9fe604 in the scope, the walking checks, the
 * receipt, K1's own walking, the eye's walk mode, the sit-down, stop+1, the fail-closed paths; and the crash fix: every
 * body off the tree in the pass that replays slot 1's or slot 2's get-up, back after everyone sat for PFBODY_SETTLE. */
static __attribute__((aligned(16))) unsigned char test_pfslot_fpc[0x3c0], test_pfslot_fpc1[0x3c0],
        test_pfslot_dock[0x100], test_pfslot_target[0x100], test_pfslot_conversation[0x200],
        test_pfslot_deleted[0x400];
static void *test_pfslot_fpc_vt[40], *test_pfslot_dock_vt[600], *test_pfslot_target_vt[600];
static unsigned char test_pfslot_may = 1;
static unsigned test_pfslot_requests, test_pfslot_places, test_pfslot_poses, test_pfslot_updates,
        test_pfslot_ship_found;
static unsigned char *test_pfslot_update_singleton[4];
static unsigned char test_pfslot_update_key[4];
static unsigned char test_pfslot_fpc_is(void *self, int cls) {
    (void)self;
    return cls == PFSLOT_FPC_CLASS;
}
/* A docked ship's seat: X4's answer "the ship is docked", and X4 ending a slot's controller itself (0xd84730). */
static int test_pfslot_docked;
static int test_pfslot_ship_docked(const unsigned char *ship) {
    (void)ship;
    return test_pfslot_docked;
}
static unsigned char test_pfslot_isa_bay(void *c, int cls) {
    (void)c;
    return cls == 0x28;
}
static unsigned char test_pfslot_isa_none(void *c, int cls) {
    (void)c;
    (void)cls;
    return 0;
}
/* X4's docking controller on a ship, asked by the take: no player's, and nothing behind it in the chain. */
static unsigned test_pfslot_docking_asked;
static unsigned char test_pfslot_docking_is(void *self, int cls) {
    (void)self;
    assert(cls == PSLOT_CONTROLLER_CLASS);
    ++test_pfslot_docking_asked;
    return 0;
}
static void *test_pfslot_docking_next(void *self) {
    (void)self;
    return NULL;
}
static unsigned test_pslot_ctl_end_calls, test_pslot_ctl_end_slot;
static void test_pslot_ctl_end(void *controller) {
    (void)controller;
    ++test_pslot_ctl_end_calls;
    test_pslot_ctl_end_slot = pstk_scope_slot;
}
static void *test_pfslot_fpc_next(void *self) {
    (void)self;
    return NULL;
}
static void *test_pfslot_rebase_args[3], *test_pfslot_rebase_singleton;
static unsigned test_pfslot_rebases;
static void test_pfslot_rebase(void *controller, void *from, void *to) {
    test_pfslot_rebase_args[0] = controller;
    test_pfslot_rebase_args[1] = from;
    test_pfslot_rebase_args[2] = to;
    test_pfslot_rebase_singleton = test_pslot_singleton();
    ++test_pfslot_rebases;
}
static unsigned char test_pfslot_ship_is(void *self, int cls) {
    assert(self == test_pslot_ship2);
    return cls == PFSLOT_SHIP_CLASS;
}
static unsigned char test_pfslot_dock_is(void *self, int cls) {
    assert(self == test_pfslot_dock);
    return cls == PFSLOT_DOCK_CLASS;
}
static unsigned char test_pfslot_target_is(void *self, int cls) {
    assert(self == test_pfslot_target);
    return cls == PFSLOT_TARGET_CLASS;
}
static unsigned char test_pfslot_may_stand(void *player) {
    assert(player == test_pslot_p2 && test_pslot_singleton() == test_pslot_p2 && pstk_scope_slot == 2);
    return test_pfslot_may;
}
/* 70eee0 as X4's: an FPC for the singleton unless its chain has one (Positional::vfunc829 replaces the controller). */
static void test_pfslot_make_fpc(void *player) {
    assert(player == test_pslot_p2 && test_pslot_singleton() == test_pslot_p2 && pstk_scope_slot == 2);
    unsigned char *now = NULL;
    memcpy(&now, test_pslot_p2 + 0x200, 8);
    if (now) {
        return;
    }
    void *vt = test_pfslot_fpc_vt, *fpc = test_pfslot_fpc;
    memset(test_pfslot_fpc, 0, sizeof(test_pfslot_fpc));
    memcpy(test_pfslot_fpc, &vt, 8);
    memcpy(test_pslot_p2 + 0x200, &fpc, 8);
}
/* d81ec0: the first update (d7cdb0) once, then the pose from the FPC's own fields. d7cdb0 resets the live bank, asks
 * d81d20(1) (a request unless 0x38f4e7c says requested and no share) and sets the seat flag from the control position. */
static void test_pfslot_pose(void *self, float *out, double time, unsigned char overwrite) {
    unsigned char *fpc = self;
    assert(time == 100.0 && overwrite == 1);
    ++test_pfslot_poses;
    if (!fpc[PFSLOT_FPC_READY]) {
        fpc[PFSLOT_FPC_READY] = 1;
        pnat_base[0x38f4e8b] = 0;
        if (!(pnat_base[PFOOT_FP_REQUESTED] && !*(uint32_t *)(pnat_base + PFOOT_COUNTER))) {
            ++test_pfslot_requests;
            pnat_base[PFOOT_FP_REQUESTED] = 1;
        }
        fpc[PFSLOT_FPC_SEAT] = *(int *)(test_pslot_singleton() + PFSLOT_POSITION) !=
                               *(int *)(pnat_base + PFSLOT_POSITION_NONE);
    }
    memset(out, 0, 64);
    memcpy(out, fpc + 0x100, 12);
    out[4] = out[9] = out[14] = 1.0f;
}
/* 717c30: the FPC posed at the target's connection (a pose query first, as X4's runs d81ec0 through the vtable). */
static void test_pfslot_place(void *player, void *target, unsigned char flag) {
    assert(player == test_pslot_p2 && target == test_pfslot_target && flag == 1 &&
           test_pslot_singleton() == test_pslot_p2);
    float pose[16];
    test_pfslot_pose(test_pfslot_fpc, pose, 100.0, 1);
    float x = 5.0f;
    memcpy(test_pfslot_fpc + 0x100, &x, 4);
    ++test_pfslot_places;
}
/* 7176f0: the same for a connection whose record carries the get-up tag; 455f20 / 7713c0: the record; cb170: its tag. */
static unsigned test_pfslot_tagged_places;
static int test_pfslot_record_tagged;
static unsigned char test_pfslot_record[0x140], test_pfslot_record_name[8];
static void test_pfslot_place_tagged(void *player, void *target, void *name, unsigned char flag) {
    assert(player == test_pslot_p2 && target == test_pfslot_target && name == test_pfslot_record_name &&
           flag == 1 && test_pslot_singleton() == test_pslot_p2);
    float pose[16];
    test_pfslot_pose(test_pfslot_fpc, pose, 100.0, 1);
    float x = 7.0f;
    memcpy(test_pfslot_fpc + 0x100, &x, 4);
    ++test_pfslot_tagged_places;
}
static void *test_pfslot_ship_record(void *ship, int type) {
    assert(ship == test_pslot_ship2 && type == 3);
    void *name = test_pfslot_record_name;
    memcpy(test_pfslot_record + PFSLOT_RECORD_NAME, &name, 8);
    return test_pfslot_record;
}
static void *test_pfslot_dock_record(void *dock, int type) {
    (void)dock;
    assert(type == 3);
    return NULL;
} /* a connection without a record: 717c30 */
static unsigned char test_pfslot_tag_has(void *tags, const int *tag) {
    assert(tags == test_pfslot_record + PFSLOT_RECORD_TAGS && *tag == 0x4242);
    return test_pfslot_record_tagged != 0;
}
static int test_pfslot_conn_type(int position) {
    assert(position == 0x77);
    return 3;
}
static unsigned char test_pfslot_ship_conn(void *ship, void *out, int type) {
    assert(ship == test_pslot_ship2 && type == 3);
    if (!test_pfslot_ship_found) {
        return 0;
    }
    void *pair[2] = {test_pfslot_target, (void *)1};
    memcpy(out, pair, 16);
    return 1;
}
static unsigned char test_pfslot_dock_conn(void *dock, void *out, int type) {
    assert(dock == test_pfslot_dock && type == 3);
    void *pair[2] = {test_pfslot_target, (void *)1};
    memcpy(out, pair, 16);
    return 1;
}
/* d7f8d0: moves the FPC by the forward key of the live bank (0x38f4e8b), as its singleton sees it. */
static void test_pfslot_update_fn(void *fpc) {
    if (test_pfslot_updates < 4) {
        test_pfslot_update_singleton[test_pfslot_updates] = test_pslot_singleton();
        test_pfslot_update_key[test_pfslot_updates] = pnat_base[0x38f4e8b];
    }
    ++test_pfslot_updates;
    float x;
    memcpy(&x, (unsigned char *)fpc + 0x100, 4);
    x += pnat_base[0x38f4e8b];
    memcpy((unsigned char *)fpc + 0x100, &x, 4);
}
static void test_pfslot_forward(int id, unsigned char active) {
    assert(id == 0x1a);
    pnat_base[0x38f4e8b] = active;
} /* d7d3b0 */
/* The pilot chair's X4 side (pfslot_chair): SMem::Allocate from a pool, the event's constructor as X4's (its vtable, the
 * trigger +0x18, the name +0x20, the instant bytes +0x40/+0x41), PostEvent as rows (the scope and the singleton at the post),
 * the character's properties per macro (the player's macro: no chair config; one with chairconfig_paranid, a long name;
 * one with a short name the trigger table does not know) and the trigger table's lookup. */
typedef struct {
    void *source, *event, *name, *singleton;
    int trigger;
    unsigned char instant[2], immediate;
    unsigned scope;
    double time, clock; /* the time it was told for, and X4's own then (pchair_clock) */
} test_pchair_row;
static test_pchair_row test_pchair_rows[16];
static unsigned test_pchair_count, test_pchair_allocs;
static int test_pchair_no_memory;
static __attribute__((aligned(16))) unsigned char test_pchair_pool[16][PCHAIR_EVENT_SIZE],
        test_pchair_props[3][0x400], test_pchair_config[2][0x340], test_pchair_macros[2][0x80];
static void *test_pchair_allocate(size_t size, uintptr_t a, uintptr_t b, uintptr_t c, unsigned alignment) {
    assert(size == PCHAIR_EVENT_SIZE && !a && !b && !c && alignment == 0x10);
    if (test_pchair_no_memory) {
        return NULL;
    }
    return test_pchair_pool[test_pchair_allocs++ % 16];
}
static void *test_pchair_event(void *event, int trigger, void *name, unsigned char instant,
                               unsigned char again) {
    unsigned char *e = event;
    unsigned char *vt = pnat_base + PCHAIR_EVENT_VTABLE;
    memset(e, 0, PCHAIR_EVENT_SIZE);
    memcpy(e, &vt, 8);
    memcpy(e + 0x18, &trigger, 4);
    memcpy(e + 0x20, &name, 8);
    e[0x40] = instant;
    e[0x41] = again;
    return event;
}
static void test_pchair_post(void *source, void *event, double time, unsigned char immediate) {
    assert(test_pchair_count < 16);
    const unsigned char *e = event;
    test_pchair_row *r = &test_pchair_rows[test_pchair_count++];
    r->source = source;
    r->event = event;
    memcpy(&r->trigger, e + 0x18, 4);
    memcpy(&r->name, e + 0x20, 8);
    r->instant[0] = e[0x40];
    r->instant[1] = e[0x41];
    r->immediate = immediate;
    r->time = time;
    r->clock = pchair_test_clock ? *pchair_test_clock : 0;
    r->scope = pstk_scope_slot;
    r->singleton = test_pslot_singleton();
}
static unsigned char *test_pchair_character(void *macro) {
    if (macro == test_pchair_macros[0]) {
        return test_pchair_props[1];
    }
    if (macro == test_pchair_macros[1]) {
        return test_pchair_props[2];
    }
    return test_pchair_props[0];
}
static int test_pchair_trigger_id(uintptr_t length, const void *view) {
    const char *text = NULL;
    uint64_t n = 0;
    memcpy(&text, view, 8);
    memcpy(&n, (const unsigned char *)view + 8, 8);
    assert(length == n && text);
    return n == 19 && !memcmp(text, "chairconfig_paranid", 19) ? 0x12 : 0;
}
static void test_pchair_fixtures(void) {
    static const char paranid[] = "chairconfig_paranid";
    memset(test_pchair_props, 0, sizeof(test_pchair_props));
    memset(test_pchair_config, 0, sizeof(test_pchair_config));
    unsigned char *config = test_pchair_config[0];
    const char *text = paranid;
    uint64_t n = 19, capacity = 31; /* a long name: its text elsewhere */
    memcpy(test_pchair_props[1] + PCHAIR_CONFIG, &config, 8);
    memcpy(test_pchair_config[0] + PCHAIR_CONFIG_NAME, &text, 8);
    memcpy(test_pchair_config[0] + PCHAIR_CONFIG_NAME + 0x10, &n, 8);
    memcpy(test_pchair_config[0] + PCHAIR_CONFIG_NAME + 0x18, &capacity, 8);
    config = test_pchair_config[1];
    n = 9;
    capacity = 15; /* a short one: in its buffer */
    memcpy(test_pchair_props[2] + PCHAIR_CONFIG, &config, 8);
    memcpy(test_pchair_config[1] + PCHAIR_CONFIG_NAME, "chair_odd", 10);
    memcpy(test_pchair_config[1] + PCHAIR_CONFIG_NAME + 0x10, &n, 8);
    memcpy(test_pchair_config[1] + PCHAIR_CONFIG_NAME + 0x18, &capacity, 8);
    test_pchair_count = test_pchair_allocs = 0;
    test_pchair_no_memory = 0;
}
static const pchair_fns test_pchair_fns = {test_pchair_allocate, test_pchair_event, test_pchair_post,
                                           test_pchair_character, test_pchair_trigger_id};
static unsigned char test_pfslot_npc_is(void *self, int cls) {
    (void)self;
    return cls == PHELM_NPC_CLASS;
}
static void **test_pfslot_occupant(void *ship, void **out, int type) {
    (void)ship;
    assert(type == PHELM_PILOT_TYPE && pstk_scope_slot == 2);
    static _Alignas(16) unsigned char npc[64];
    typedef unsigned char (*class_fn)(void *, int);
    static class_fn methods[PSLOT_IS_CLASS + 1] = {[PSLOT_IS_CLASS] = test_pfslot_npc_is};
    class_fn *vt = methods;
    memcpy(npc, &vt, 8);
    *out = npc;
    return out;
}
static void **test_pfslot_no_room_occupant(void *room, void **out, int type) {
    (void)room;
    (void)type;
    *out = NULL;
    return out;
}
static unsigned char test_pfslot_no_other_post(void *ship) {
    (void)ship;
    return 0;
}

/* MD's events "the player stops control" and "starts control", as the gate posts them for slot 2. */
static unsigned test_pfslot_offs, test_pfslot_ons;
static uint64_t test_pfslot_off_ship, test_pfslot_on_ship;
static void test_pfslot_post(void *player, unsigned vtable, uint64_t first, uint64_t second) {
    (void)second;
    if (player == pslots[2].player && vtable == PVEHK_EVENT_CONTROL_OFF) {
        ++test_pfslot_offs;
        test_pfslot_off_ship = first;
    }
    if (player == pslots[2].player && vtable == PVEHK_EVENT_CONTROL_ON) {
        ++test_pfslot_ons;
        test_pfslot_on_ship = first;
    }
}
static void test_pfslot_giveback(pslot_slot *s) {
    unsigned char *stock = pnat_base + PSLOT_VTABLE, *c = test_pslot_c2;
    memset(test_pslot_c2, 0, sizeof(test_pslot_c2));
    memcpy(test_pslot_c2, &stock, 8);
    memcpy(test_pslot_c2 + X4_OFF_PLAYER_CONTROLLER_CONTROLLED, &s->ship, 8);
    memcpy(s->ship + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER, &c, 8);
}
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
/* ---- A ship that changes hands under its seated player (pilot_foot_slots/owner.h) ---- */

static void *test_pfslot_owner_pilot, *test_pfslot_owner_vt[PFSLOT_PILOT_SLOT + 1u];
static unsigned test_pfslot_owner_x4; /* times X4's own answer was asked */
static int test_pfslot_owner_mine, test_pfslot_owner_other; /* two factions */
static uint64_t test_pfslot_owner_original(void *ship, void *owner) {
    assert(ship);
    (void)owner;
    ++test_pfslot_owner_x4;
    return 1;
}
static void *test_pfslot_owner_pilot_of(void *ship, void **out) {
    assert(ship);
    *out = test_pfslot_owner_pilot;
    return out;
}
static void *test_pfslot_owner_company(unsigned k) {
    return k == 2 ? (void *)&test_pfslot_owner_mine : NULL;
}
/* Slot 2 sits at its ship's controls: who is asked, who keeps their owner; it leaves one stand-up due. */
static void test_pfslot_owner_changes(pslot_slot *s) {
    unsigned char stranger[16] = {0};
    void *const vt_was = *(void **)s->ship, *vt = test_pfslot_owner_vt;
    void *const other = &test_pfslot_owner_other;
    assert(s->seated && !s->walking && s->controller);
    test_pfslot_owner_vt[PFSLOT_PILOT_SLOT] = (void *)test_pfslot_owner_pilot_of;
    memcpy(s->ship, &vt, 8);
    memcpy(stranger, &vt, 8);
    pfslot_owner_original = test_pfslot_owner_original;
    pfslot_owner_company_test = test_pfslot_owner_company;
    pfslot_owner_on = 1;
    test_pfslot_owner_x4 = 0;
    test_pfslot_owner_pilot = s->player;
    /* its own company, no owner, somebody else's ship: X4's answer, nobody stands up */
    assert(pfslot_owner_question(s->ship, &test_pfslot_owner_mine) == 1 && pfslot_owner_question(s->ship, NULL) == 1 &&
           pfslot_owner_question(stranger, other) == 1 && test_pfslot_owner_x4 == 3 && !pfslot_owner_asked);
    /* at a post aboard, on foot, dead: X4's answer */
    s->aboard = s->ship;
    assert(pfslot_owner_question(s->ship, other) == 1);
    s->aboard = NULL;
    s->walking = 1;
    assert(pfslot_owner_question(s->ship, other) == 1);
    s->walking = 0;
    pilot_slots[1].dead = 1;
    assert(pfslot_owner_question(s->ship, other) == 1 && test_pfslot_owner_x4 == 6 && !pfslot_owner_asked);
    pilot_slots[1].dead = 0;
    /* an NPC flies it: that one goes over, the player stands up; it had left the seat by then: nothing */
    test_pfslot_owner_pilot = stranger;
    assert(pfslot_owner_question(s->ship, other) == 1 && test_pfslot_owner_x4 == 7 && pfslot_owner_asked == 1);
    s->walking = 1;
    assert(!pfslot_owner_take(2) && !pfslot_owner_take(2) && pfslot_owner_left == 1);
    s->walking = 0;
    /* it sits in another ship by then (dead and begun anew): the mark is that ship's alone, and it is gone */
    assert(pfslot_owner_question(s->ship, other) == 1 && pfslot_owner_due[2] == (void *)s->ship);
    pfslot_owner_due[2] = stranger;
    assert(!pfslot_owner_take(2) && !pfslot_owner_due[2] && pfslot_owner_left == 2 && s->seated && !s->walking);
    /* nobody at the controls (docked) and the player itself: the ship alone changes hands */
    test_pfslot_owner_pilot = NULL;
    assert(!pfslot_owner_question(s->ship, other) && pfslot_owner_take(2) && !pfslot_owner_take(2));
    test_pfslot_owner_pilot = s->player;
    assert(!pfslot_owner_question(s->ship, other) && test_pfslot_owner_x4 == 8 && pfslot_owner_asked == 4);
    memcpy(s->ship, &vt_was, 8);
}
static void test_pfslot_owner_after(const pslot_slot *s) {
    char row[1024];
    assert(s->walking && pfslot_owner_stood == 1 && pfslot_status(row, sizeof(row)) && strstr(row, " owner=4/1/2"));
    pfslot_owner_on = 0;
    pfslot_owner_original = NULL;
    pfslot_owner_company_test = NULL;
    pfslot_owner_asked = pfslot_owner_stood = pfslot_owner_left = 0;
}
#endif
/* Whom another PC moves is at the seat as soon as they sit, as X4 has its own player a second later; who stands is left alone. */
static void test_pfslot_to_seat(unsigned char *player) {
    static const float seat[16] = {[4] = 1, [9] = 1, [14] = 1};
    unsigned char fpc[0x3c0] = {0}, was[0x3c0];
    const int stands = 0x55, sits = 0x4d;
    const float stood = 12.1f;
    double since = 0;
    int position = 0;
    memcpy(&position, player + PFSLOT_POSITION, 4);
    memcpy(fpc + PFSLOT_FPC_OWN + 8, &stood, 4);
    memcpy(was, fpc, sizeof(was));
    memcpy(player + PFSLOT_POSITION, &stands, 4);
    pfslot_to_seat(player, fpc, 40.0);
    assert(!memcmp(fpc, was, sizeof(was)));
    memcpy(player + PFSLOT_POSITION, &sits, 4);
    pfslot_to_seat(player, fpc, 40.0);
    memcpy(&since, fpc + PFSLOT_FPC_SINCE, 8);
    assert(fpc[PFSLOT_FPC_SEAT] == 1 && since == 39.0 && !memcmp(fpc + PFSLOT_FPC_OWN, seat, sizeof(seat)));
    memcpy(player + PFSLOT_POSITION, &position, 4);
}
static void test_pilot_foot_slots_block(unsigned char *region, unsigned char *input, unsigned char *p1,
                                        unsigned char *p2) {
    unsigned char *agent = test_pslot_agent2, *room = test_pslot_room, *null = NULL;
    pfslot_fns saved_fn = pfslot_fn;
    uint64_t start = pilot_start, stop = pilot_stop, saved_issued = stats.issued;
    int capturing = pstk_capturing;
    unsigned capture_slot = pstk_capture_slot;
    unsigned char room_parent[8], ship_parent[8];
    memcpy(room_parent, test_pslot_room + 0x70, 8);
    memcpy(ship_parent, test_pslot_ship2 + 0x70, 8);
    void *ship_is = test_pslot_ship_vt[PSLOT_IS_CLASS];
    test_pslot_reset();
    assert(pslot_arm_using(3));
    pslots[2].player = p2;
    pslot_p1 = p1;
    memset(p2 + 0x70, 0, 8);
    memset(p2 + 0x200, 0, 8);
    memcpy(test_pslot_ship2 + 0x200, &agent, 8);
    memcpy(test_pslot_ship2 + PSLOT_ROOM, &room, 8);
    test_pslot_parent = test_pslot_room;
    stats.issued = 6;
    pilot_start = 10;
    pilot_stop = 40;
    pilot_slots[1].dead = 0;
    pilot_slots[0].dead = 0;
    assert(pslot_seat(2) && pslots[2].seated && pslots[2].controller == test_pslot_c2);
    if (!pslot_hook_installed) {
        assert(pslot_hook_install());
    }
    pslot_slot *s = &pslots[2];
    pfslot_slot *f = &pfslots[2];
    /* Fixtures: the FPC class, the docked ancestry (room -> ship -> dock), the placement target, the conversation idle,
     * the control position none, the FPC update's call site. */
    test_pfslot_fpc_vt[3] = (void *)test_pfslot_fpc_is;
    test_pfslot_fpc_vt[20] = (void *)test_pfslot_fpc_next;
    {
        void *vt = test_pfslot_fpc_vt;
        memset(test_pfslot_fpc1, 0, sizeof(test_pfslot_fpc1));
        memcpy(test_pfslot_fpc1, &vt, 8);
        test_pfslot_fpc1[PFSLOT_FPC_READY] = 1;
    }
    test_pslot_ship_vt[PSLOT_IS_CLASS] = (void *)test_pfslot_ship_is;
    {
        void *vt = test_pfslot_dock_vt, *dock = test_pfslot_dock, *ship = test_pslot_ship2;
        test_pfslot_dock_vt[PSLOT_IS_CLASS] = (void *)test_pfslot_dock_is;
        memset(test_pfslot_dock, 0, sizeof(test_pfslot_dock));
        memcpy(test_pfslot_dock, &vt, 8);
        memcpy(test_pslot_ship2 + 0x70, &dock, 8);
        memcpy(test_pslot_room + 0x70, &ship, 8);
    }
    {
        void *vt = test_pfslot_target_vt;
        test_pfslot_target_vt[0x11e0 / 8] = (void *)test_pfslot_target_is;
        memset(test_pfslot_target, 0, sizeof(test_pfslot_target));
        memcpy(test_pfslot_target, &vt, 8);
        test_pfslot_target_vt[PCHAIR_TARGET_SLOT / 8] = (void *)test_pfslot_target_is;
        *(uint64_t *)(test_pfslot_target + 8) = 0x4d00ULL;
    } /* 7173f0's test; its ID */
    {
        unsigned char *c = test_pfslot_conversation;
        memset(test_pfslot_conversation, 0, sizeof(test_pfslot_conversation));
        *(int *)(test_pfslot_conversation + 0x1a0) = 1;
        memcpy(region + PFSLOT_CONVERSATION, &c, 8);
    }
    *(int *)(region + PFSLOT_POSITION_NONE) = 0x55;
    test_pfslot_to_seat(p1);
    {
        int32_t rel = (int32_t)(PFSLOT_FPC_UPDATE - (PFSLOT_CALL_SITE + 5u));
        region[PFSLOT_CALL_SITE] = 0xe8;
        memcpy(region + PFSLOT_CALL_SITE + 1, &rel, 4);
    }
    /* Arming: after slot 1's foot and the stock slots, X4's functions there (with the death module too: its block below). */
    pfslot_fn = (pfslot_fns){test_pfslot_may_stand,
                             test_pfslot_make_fpc,
                             test_pfslot_update_fn,
                             test_pfslot_pose,
                             test_pfslot_place,
                             test_pfslot_conn_type,
                             test_pfslot_ship_conn,
                             test_pfslot_dock_conn,
                             test_pfslot_place_tagged,
                             test_pfslot_ship_record,
                             test_pfslot_dock_record,
                             test_pfslot_tag_has,
                             NULL};
    *(int *)(region + PFSLOT_GETUP_TAG) = 0x4242;
    pfoot_armed = 0;
    assert(!pfslot_arm_using() && !strcmp(pstk_arm_why, "foot_slots_without_foot"));
    pfoot_armed = 1;
    pfslot_fn.place = NULL;
    assert(!pfslot_arm_using() && !strcmp(pstk_arm_why, "foot_slots_functions"));
    pfslot_fn.place = test_pfslot_place;
    {
        unsigned mask = pslot_mask;
        pslot_mask = 0;
        assert(!pfslot_arm_using() && !strcmp(pstk_arm_why, "foot_slots_without_slots"));
        pslot_mask = mask;
    }
    /* Without the module slot 2's walking keys and GET_UP are refused; with it they are slot 2's replay ids. */
    assert(pstk_verdict_slot(PSTK_STATE, 0x1a, 2) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0x115, 2) == PSTK_REFUSE && !pfslot_claim_ok(2));
    /* The pilot chair (native_gate_pilot_chair) needs the foot slots and X4's five functions. */
    pchair_fns saved_chair = pchair_fn;
    test_pchair_fixtures();
    pchair_fn = test_pchair_fns;
    pchair_armed = 0;
    assert(!pchair_arm_using() && !strcmp(pstk_arm_why, "chair_without_foot_slots"));
    assert(pfslot_arm_using() && pfslot_armed && !strcmp(pfslot_stage, "armed") && pfslot_arm_using());
    pchair_fn.event = NULL;
    assert(!pchair_arm_using() && !strcmp(pstk_arm_why, "chair_functions"));
    pchair_fn.event = test_pchair_event;
    assert(pchair_arm_using() && pchair_armed && !strcmp(pchair_stage, "live") && pchair_arm_using() &&
           pchair_digest == PCHAIR_DOMAIN);
    assert(pstk_verdict_slot(PSTK_STATE, 0x1a, 2) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_ACTION, 0x115, 2) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_RANGE, 0xf, 2) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_RANGE, 7, 2) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_STATE, 0x78, 2) == PSTK_REFUSE);
    assert(pfslot_claim_ok(2) && !pfslot_claim_ok(1) && !pfslot_claim_ok(3));
    /* The scope swaps slot 2's walking bank; this client's FIRST_PERSON flags (0x38f4e7c, 0x38f4e80) stay its own. */
    region[0x38f4e8b] = 0x21;
    region[PFOOT_FP_REQUESTED] = 0;
    *(uint32_t *)(region + PFOOT_COUNTER) = 0;
    f->bank[0x4b] = 0x42;
    f->bank[0x3c] = 0x99;
    assert(pslot_enter(2) && region[0x38f4e8b] == 0x42 && !region[PFOOT_FP_REQUESTED] &&
           f->bank[0x4b] == 0x21);
    region[0x38f4e8b] = 0x43;
    assert(pslot_leave(2) && region[0x38f4e8b] == 0x21 && f->bank[0x4b] == 0x43 && f->bank[0x3c] == 0x99);
    /* A canonical bank byte changed inside the scope (X4 writing slot 1's bank there) fails the leave. */
    assert(pslot_enter(2));
    f->bank[0x4b] ^= 1;
    assert(!pslot_leave(2));
    f->bank[0x4b] ^= 1;
    region[0x38f4e8b] = 0;
    memset(f->bank, 0, sizeof(f->bank));
    /* Install the call on the first pass. Only take the seats at the usual tick. */
    assert(pfslot_pass(6) && pfslot_hook_installed && !strcmp(pfslot_stage, "early") && pfslot_pass(7) &&
           pfslot_hook_installed && !strcmp(pfslot_stage, "live"));
    void (*hooked)(void *) =
            (void (*)(void *))(region + PFSLOT_CALL_SITE + 5 + *(int32_t *)(region + PFSLOT_CALL_SITE + 1));
    {
        /* Simulate a standing load with locally held movement and mouse look. */
        unsigned char *const forward = region + X4_RVA_WALKING_BANK_INSTANCE + 75;
        unsigned char *const key = region + X4_RVA_WALKING_BANK_INSTANCE + 57;
        uint32_t counter = 2;
        const uint64_t issued = stats.issued;
        const LONG64 early = pfslot_early;
        float x0;
        memcpy(&x0, test_pfslot_fpc1 + 256, 4);
        const float look = 0.5f;
        const double tap = 3.0;
        double clock = 0;
        float seen = 1;
        stats.issued = 6;
        *forward = 1;
        memcpy(region + X4_RVA_WALKING_BANK_LOOK_YAW, &look, 4);
        memcpy(region + X4_RVA_WALKING_BANK_LOOK_PITCH, &look, 4);
        memcpy(region + X4_RVA_WALKING_BANK_LAST_FORWARD_PRESS, &tap, 8);
        region[PFOOT_FP_REQUESTED] = 1;
        region[PFOOT_ACTIVE] = 1;
        memcpy(region + PFOOT_COUNTER, &counter, 4);
        *key = 1;
        test_pfslot_updates = 0;
        hooked(test_pfslot_fpc1);
        memcpy(&clock, region + X4_RVA_WALKING_BANK_LAST_FORWARD_PRESS, 8);
        memcpy(&seen, region + X4_RVA_WALKING_BANK_LOOK_YAW, 4);
        assert(test_pfslot_updates == 1 && !test_pfslot_update_key[0] && !*forward && seen == 0.0f &&
               clock == -1.0 && !*key && region[PFOOT_FP_REQUESTED] == 1 && !region[PFOOT_ACTIVE] &&
               !memcmp(region + PFOOT_COUNTER, &counter, 4) && pfslot_early == early + 1);
        memcpy(&seen, region + X4_RVA_WALKING_BANK_LOOK_PITCH, 4);
        assert(seen == 0.0f);
        region[PFOOT_ACTIVE] = 0;
        *forward = 1;
        hooked(test_pfslot_fpc1);
        assert(!region[PFOOT_ACTIVE] && !test_pfslot_update_key[1] && pfslot_early == early + 2);
        stats.issued = 10;
        region[PFOOT_ACTIVE] = 1;
        *forward = 1;
        memcpy(region + X4_RVA_WALKING_BANK_LOOK_YAW, &look, 4);
        hooked(test_pfslot_fpc1);
        memcpy(&seen, region + X4_RVA_WALKING_BANK_LOOK_YAW, 4);
        assert(region[PFOOT_ACTIVE] == 1 && test_pfslot_update_key[2] == 1 && seen == look &&
               pfslot_early == early + 2);
        {
            char row[1024], want[48];
            snprintf(want, sizeof(want), " early=%lld stand_seed=", (long long)(early + 2));
            assert(pfslot_status(row, sizeof(row)) && strstr(row, want));
        }
        *forward = 0;
        memset(region + X4_RVA_WALKING_BANK_LOOK_YAW, 0, 4);
        region[PFOOT_FP_REQUESTED] = 0;
        region[PFOOT_ACTIVE] = 0;
        *key = 0;
        memset(region + PFOOT_COUNTER, 0, 4);
        memset(region + X4_RVA_WALKING_BANK_LAST_FORWARD_PRESS, 0, 8);
        memcpy(test_pfslot_fpc1 + 256, &x0, 4);
        stats.issued = issued;
        test_pfslot_updates = 0;
    }
    {
        int32_t at;
        memcpy(&at, region + PFSLOT_CALL_SITE + 1, 4);
        assert(region[PFSLOT_CALL_SITE] == 0xe8 &&
               region + PFSLOT_CALL_SITE + 5 + at == pslot_page + PFSLOT_STUB);
    }
    pnat_input = input;
    pstk_capturing = 1;
    pstk_capture_slot = 2;
    /* Live footlook4 (the death module off, as foot_slots and bodies require): slot 1's GET_UP applied, X4 deleted its
     * PlayerController (716e20 -> 70e0f0) and 9fc550 answers none, but the pass has not seen it yet: the latched pointer
     * is the deleted one (its memory reused: vtable NULL). Slot 2's replay and X4's update of slot 2 enter its scope: the
     * deleted controller is never called (before the fix: pslot_enter -> pslot_global_part -> [NULL+0x188], 0xC0000005 at
     * tick 2406), the canonical predicate is 0. The first pass that sees slot 1 walking forgets the pointer. */
    {
        unsigned char *latched = pnat_controller;
        int foot_state = pfoot_state;
        uint64_t transition = pfoot_transition_tick;
        LONG64 walk_passes = pfoot_walk_passes;
        const char *foot_stage = pfoot_stage;
        uint64_t tick = 11;
        stats.issued = tick;
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
        pstk_slot_frames[1].tick = tick;
        uint64_t autopilot = *(uint64_t *)(region + PNAT_AUTOPILOT);
        unsigned char flight = region[PNAT_FLIGHT];
        *(uint64_t *)(region + PNAT_AUTOPILOT) = 0;
        region[PNAT_FLIGHT] = 0; /* as live: no autopilot, flight control off: the getter is reached */
        memset(test_pfslot_deleted, 0, sizeof(test_pfslot_deleted));
        pnat_controller = test_pfslot_deleted;
        test_pslot_p1_stood = 1;
        assert(!pdeath_armed);
        LONG64 gone = pslot_canonical_gone, replays = s->replays;
        pslot_g1 = 1;
        assert(pslot_replay(tick) && s->replays == replays + 1 && !pslot_g1 &&
               pslot_canonical_gone == gone + 1 && test_pslot_singleton() == p1 && !pstk_scope_slot);
        test_pslot_call_count = 0;
        pslot_update_tick = tick;
        pslot_update_slots(100.0);
        assert(test_pslot_count('U') == 1 && pslot_canonical_gone == gone + 2 && !pslot_g1 &&
               test_pslot_singleton() == p1);
        {
            char row[1024];
            assert(pslot_status(row, sizeof(row)) && strstr(row, " canonical_gone="));
        }
        /* The pass sees no PlayerController after slot 1's GET_UP: walking, and the deleted controller is gone for good. */
        pfoot_state = PFOOT_LEAVING;
        pfoot_leave_tick = tick - 1;
        assert(pfoot_check(tick + 1, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
               pfoot_state == PFOOT_WALKING && !pnat_controller);
        assert(pslot_enter(2) && pslot_canonical_gone == gone + 2 && !pslot_g1 && pslot_leave(2));
        /* X4's live controller again (it sat down): read as before, nothing counted. */
        test_pslot_p1_stood = 0;
        pnat_controller = test_pnat_controller;
        assert(pslot_enter(2) && pslot_canonical_gone == gone + 2 && pslot_leave(2));
        pnat_controller = latched;
        pfoot_state = foot_state;
        pfoot_transition_tick = transition;
        pfoot_walk_passes = walk_passes;
        pfoot_stage = foot_stage;
        *(uint64_t *)(region + PNAT_AUTOPILOT) = autopilot;
        region[PNAT_FLIGHT] = flight;
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    }
    /* GET_UP refused by the conversation manager (sector loading off), then by 716d80: kept seated, nothing changed. */
    {
        const int talk_was = cvo_talk_local_test;
        uint64_t tick = 12;
        cvo_talk_local_test = 0;
        stats.issued = tick;
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.count = 1;
        pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, 0};
        *(int *)(test_pfslot_conversation + 0x1a0) = 0;
        assert(pslot_replay(tick) && f->kept == 1 && !f->walking && s->controller == test_pslot_c2);
        /* Armed conversation_owner: Slot 2's own conversation (including state 6 suspended menu) still blocks
         * Slot 2, whereas Slot 1's conversation does NOT block Slot 2. */
        {
            const int armed_was = cvo_armed;
            const unsigned owner_was = cvo_owner;
            int (*const state_was)(int *, int *) = cvo_state;
            cvo_armed = 1;
            cvo_state = NULL;
            *(int *)(test_pfslot_conversation + 0x1a0) = 6;
            cvo_owner = 2;
            assert(cvo_blocks_stand(2) && !cvo_blocks_stand(1));
            assert(pslot_replay(tick) && f->kept == 2 && !f->walking && s->controller == test_pslot_c2);
            cvo_owner = 1;
            assert(!cvo_blocks_stand(2) && cvo_blocks_stand(1));
            /* Sector loading on: around X4's own key handler the manager reads idle; a state the call sets stays. */
            LONG volatile *talk = NULL;
            cvo_talk_local_test = 1;
            LONG state = cvo_talk_aside(&talk);
            assert(state == 6 && talk && *(int *)(test_pfslot_conversation + 0x1a0) == CVO_IDLE);
            cvo_talk_back(talk, state);
            assert(*(int *)(test_pfslot_conversation + 0x1a0) == 6);
            state = cvo_talk_aside(&talk);
            *(int *)(test_pfslot_conversation + 0x1a0) = 2;
            cvo_talk_back(talk, state);
            assert(state == 6 && *(int *)(test_pfslot_conversation + 0x1a0) == 2);
            /* Sector loading off: player 1's own conversation, and nobody's, still keep player 1 ... */
            const LONG64 passed = cvo_talks_passed;
            cvo_talk_local_test = 0;
            assert(cvo_talk_aside(&talk) == CVO_IDLE && !talk &&
                   *(int *)(test_pfslot_conversation + 0x1a0) == 2);
            cvo_owner = 0;
            assert(cvo_talk_aside(&talk) == CVO_IDLE && !talk &&
                   *(int *)(test_pfslot_conversation + 0x1a0) == 2);
            /* ... another player's does not: X4's handler reads idle and sends the event, the conversation goes on. */
            for (int talking = 2; talking <= 6; talking++) {
                *(int *)(test_pfslot_conversation + 0x1a0) = talking;
                cvo_owner = 2;
                state = cvo_talk_aside(&talk);
                assert(state == talking && talk && *(int *)(test_pfslot_conversation + 0x1a0) == CVO_IDLE);
                cvo_talk_back(talk, state);
                assert(*(int *)(test_pfslot_conversation + 0x1a0) == talking);
            }
            assert(cvo_talks_passed == passed + 5);
            /* Not armed: X4 alone decides, whoever talks. */
            cvo_armed = 0;
            assert(cvo_talk_aside(&talk) == CVO_IDLE && !talk && cvo_talks_passed == passed + 5);
            cvo_armed = 1;
            cvo_armed = armed_was;
            cvo_owner = owner_was;
            cvo_state = state_was;
        }
        *(int *)(test_pfslot_conversation + 0x1a0) = 1;
        test_pfslot_may = 0;
        assert(pslot_replay(tick) && f->kept == 3 && !f->walking && s->controller == test_pslot_c2);
        test_pfslot_may = 1;
        cvo_talk_local_test = talk_was;
    }
    /* The bodies' guard sees slot 2's GET_UP of this tick (players/on_foot/pilot_foot_body.h parks before the replay). */
    assert(pfslot_getup_due(12) && !pfslot_getup_due(13));
    /* 13: slot 2 gets up in its scope: the seat's controller released (stock vtable back, X4's release), the FPC made, its first
     * update and X4's placement with this client's FIRST_PERSON flags held (no context request), the control position none,
     * the seat flag 0, P_2's first person flag, slot 2's bank started; the canonical bank and flags as they were. Slot 1
     * stood up in the same tick with the death module off (its deleted controller still latched): never read. */
    {
        uint64_t tick = 13;
        stats.issued = tick;
        test_pslot_call_count = 0;
        test_pfslot_requests = 0;
        test_pfslot_places = 0;
        test_pfslot_ship_found = 0;
        pstk_slot_frames[1].tick = tick;
        region[0x38f4e70] = 0x5c;
        region[PFOOT_ACTIVE] = 0;
        unsigned char *latched = pnat_controller;
        LONG64 gone = pslot_canonical_gone;
        memset(test_pfslot_deleted, 0, sizeof(test_pfslot_deleted));
        pnat_controller = test_pfslot_deleted;
        test_pslot_p1_stood = 1;
        assert(pslot_replay(tick) && f->walking && s->walking && s->seated && !s->controller &&
               f->fpc == test_pfslot_fpc && f->stood == 1 && f->placed == 1);
        assert(pslot_canonical_gone == gone + 1 && !pslot_g1);
        pnat_controller = latched;
        test_pslot_p1_stood = 0;
        assert(test_pslot_count('X') == 1 && *(void **)test_pslot_c2 == (void *)(region + PSLOT_VTABLE) &&
               *(void **)(test_pslot_ship2 + 0x200) == agent);
        assert(!test_pfslot_requests && test_pfslot_places == 1 && test_pfslot_fpc[PFSLOT_FPC_READY] == 1 &&
               !test_pfslot_fpc[PFSLOT_FPC_SEAT]);
        assert(*(int *)(p2 + PFSLOT_POSITION) == 0x55 && p2[PFOOT_PLAYER_FLAG] == 1 &&
               !region[PFOOT_FP_REQUESTED] && !*(uint32_t *)(region + PFOOT_COUNTER));
        {
            double e70;
            memcpy(&e70, f->bank + 0x30, 8);
            assert(e70 == -1.0 && f->bank[0x3d] == 1 && !f->bank[0x4b]);
        }
        assert(region[0x38f4e70] == 0x5c && !region[PFOOT_ACTIVE] && test_pslot_singleton() == p1 &&
               !pstk_scope_slot && *(void **)(p2 + 0x70) == room);
        float x;
        memcpy(&x, test_pfslot_fpc + 0x100, 4);
        assert(x == 5.0f);
    }
    /* The dock's connection was the target (the ship had none): X4's order, 455f90 first. A second GET_UP is the sit-down. */
    assert(pfslot_own_walking() && pfoot_own_walking() && !pfoot_own_seated() && !pfslot_claim_ok(2) &&
           pfslot_any_walking());
    /* K1 on the walking slot's own client: X4's first-person count holds one for the canonical player's seat, which is not
     * this client's; anything more (a menu, a conversation) still withdraws; a standing canonical player's count is others'. */
    {
        uint32_t *const holds = (uint32_t *)(region + PFOOT_COUNTER);
        void (*refresh)(char) = pfoot_fp_refresh;
        const int armed = pfoot_armed;
        const unsigned char contexts = region[0x2f4b829u];
        int none, seat, was;
        memcpy(&none, region + PFSLOT_POSITION_NONE, 4);
        memcpy(&was, p1 + PFSLOT_POSITION, 4);
        seat = none + 1;
        int pilot_was;
        const unsigned char *(*const player_was)(void) = pfoot_post_player_test;
        const unsigned char *const post_was = test_pfoot_post_player;
        memcpy(&pilot_was, region + PFOOT_PILOT_POSITION, 4);
        memcpy(region + PFOOT_PILOT_POSITION, &seat, 4);
        test_pfoot_post_player = p1;
        pfoot_post_player_test = test_pfoot_post_player_fn;
        const LONG64 unseated = pfoot_k1_unseated, k1_fixed = pfoot_k1_fixed, k1_ignored = pfoot_k1_ignored;
        pfoot_fp_refresh = test_pfoot_fp_refresh;
        pfoot_armed = 1;
        memcpy(p1 + PFSLOT_POSITION, &seat, 4);
        assert(pfslot_canon_seated());
        *holds = 1;
        region[PFOOT_FP_REQUESTED] = 0;
        pfoot_k1_reconcile();
        assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 1 && pfoot_k1_unseated == unseated + 1);
        *holds = 2;
        pfoot_k1_reconcile();
        assert(!region[PFOOT_FP_REQUESTED] && *holds == 2);
        { /* A seat plus another player's dialog. A third share from a local menu must still block. */
            const int armed_before = cvo_armed;
            const unsigned owner_before = cvo_owner;
            int (*const state_before)(int *, int *) = cvo_state;
            cvo_armed = 1;
            cvo_owner = 1;
            cvo_state = test_pfoot_dialog;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] && *holds == 2);
            *holds = 3;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && *holds == 3);
            memcpy(p1 + PFSLOT_POSITION, &none, 4);
            *holds = 1;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] && *holds == 1);
            cvo_owner = pstk_capture_slot;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && *holds == 1);
            cvo_armed = armed_before;
            cvo_owner = owner_before;
            cvo_state = state_before;
            InterlockedExchange64(&pfoot_k1_unseated, unseated + 2);
        }
        memcpy(p1 + PFSLOT_POSITION, &none, 4);
        assert(!pfslot_canon_seated());
        *holds = 1;
        pfoot_k1_reconcile();
        assert(!region[PFOOT_FP_REQUESTED] && pfoot_k1_unseated == unseated + 2);
        *holds = 0;
        pfoot_k1_reconcile();
        assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_k1_unseated == unseated + 2);
        {
            char out[4096];
            assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_fp=1/0/") && strstr(out, " k1_chair="));
        }
        { /* Player 1 in a chair that is not the pilot's: X4 holds nothing for it, so the own map keeps its hold (the
           * walking keys stayed on under it, and X4 showed no cursor). */
            const int chair = seat + 1;
            const LONG64 bare = pfoot_seat_bare;
            memcpy(p1 + PFSLOT_POSITION, &chair, 4);
            assert(pfslot_canon_seated());
            *holds = 1; /* the map, open as they sit down */
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && pfoot_k1_unseated == unseated + 2 && pfoot_seat_bare == bare + 1);
            *holds = 0;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_seat_bare == bare + 1);
            *holds = 1;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && pfoot_seat_bare == bare + 2);
            /* From the chair into the pilot's seat: X4 adds its hold, and it is taken off again. */
            memcpy(p1 + PFSLOT_POSITION, &seat, 4);
            *holds = 2;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && pfoot_k1_unseated == unseated + 3);
            *holds = 1;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_k1_unseated == unseated + 4);
            *holds = 0; /* a pilot whose hold is not in the count */
            pfoot_k1_reconcile();
            *holds = 1;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && pfoot_k1_unseated == unseated + 4 && pfoot_seat_bare == bare + 3);
            /* In the chair with a hold that no menu explains (a game saved at a post): the seat's after all. */
            memcpy(p1 + PFSLOT_POSITION, &chair, 4);
            (void)pfoot_menus_note(0);
            for (unsigned i = 0; i + 1 < PFOOT_STALE_PASSES; i++) {
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
            }
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_seat_in);
            (void)pfoot_menus_note(1);
            *holds = 2;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED] && pfoot_k1_unseated == unseated + 5);
            *holds = 1;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_k1_unseated == unseated + 6);
            memcpy(p1 + PFSLOT_POSITION, &none, 4);
            *holds = 0;
            pfoot_k1_reconcile();
            assert(!pfoot_seat_kind && !pfoot_seat_in);
            InterlockedExchange64(&pfoot_k1_unseated, unseated + 2);
            (void)pfoot_menus_note(-1);
            pfoot_stale_row_count = 0;
        }
        { /* A hold left over while the canonical seat is empty. */
            const LONG64 episodes = pfoot_stale_episodes, passes = pfoot_stale_passes;
            const char *rows;
            region[PFOOT_FP_REQUESTED] = 0;
            *holds = 1;
            (void)pfoot_menus_note(-1);
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED]); /* no report: kept */
            (void)pfoot_menus_note(1);
            for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
            } /* a menu shown: kept */
            (void)pfoot_menus_note(0);
            for (unsigned i = 0; i + 1 < PFOOT_STALE_PASSES; i++) {
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
            } /* a menu just closed */
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 1);
            assert(pfoot_stale_episodes == episodes + 1 && pfoot_stale_passes == passes + 1);
            rows = pfoot_menus_note(0);
            assert(rows && strstr(rows, "K1_FP_STALE tick=") &&
                   strstr(rows, " slot=2 count=1 left=1 seat=0 talk=0 requested=0 overrode=fp_request") &&
                   !strstr(rows, "by=unstuck") && !strstr(rows, "_END"));
            pfoot_k1_reconcile();
            assert(pfoot_stale_passes == passes + 2 && !pfoot_menus_note(0)); /* one row per episode */
            *holds = 0;
            region[PFOOT_FP_REQUESTED] = 0;
            pfoot_k1_reconcile(); /* the hold went: the episode ends */
            assert(region[PFOOT_FP_REQUESTED] == 1 && pfoot_stale_passes == passes + 2);
            rows = pfoot_menus_note(0);
            assert(rows && strstr(rows, "K1_FP_STALE_END tick=") && strstr(rows, " slot=2 count=0"));
            /* /unstuck: at once, even with a menu the chat could not close, and only once */
            *holds = 1;
            region[PFOOT_FP_REQUESTED] = 0;
            (void)pfoot_menus_note(1);
            pfoot_unstuck_due = 1;
            pfoot_k1_reconcile();
            assert(region[PFOOT_FP_REQUESTED] == 1 && !pfoot_unstuck_due &&
                   pfoot_stale_episodes == episodes + 2);
            rows = pfoot_menus_note(1);
            assert(rows && strstr(rows, "overrode=fp_request by=unstuck"));
            region[PFOOT_FP_REQUESTED] = 0;
            pfoot_k1_reconcile();
            assert(!region[PFOOT_FP_REQUESTED]); /* the menu holds again */
            rows = pfoot_menus_note(1);
            assert(rows && strstr(rows, "K1_FP_STALE_END"));
            { /* Never override an own choice or active speech, even manually. */
                const int armed_before = cvo_armed;
                const unsigned owner_before = cvo_owner;
                int (*const state_before)(int *, int *) = cvo_state;
                cvo_armed = 1;
                cvo_owner = pstk_capture_slot;
                cvo_state = test_pfoot_dialog;
                (void)pfoot_menus_note(0);
                pfoot_unstuck_due = 1;
                for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                }
                assert(!pfoot_unstuck_due && !pfoot_menus_note(0));
                /* Own active speech (state 4, before choice wheel): never overrides on slot 2 either. */
                cvo_state = test_pfoot_speech;
                (void)pfoot_menus_note(0);
                pfoot_unstuck_due = 1;
                for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                }
                assert(!pfoot_unstuck_due && !pfoot_menus_note(0));
                cvo_armed = armed_before;
                cvo_owner = owner_before;
                cvo_state = state_before;
            }
            { /* Another player talks from a ship's seat (kind 1: no hold of its own): this one's open map still holds the
               * keys. A talk on foot (kind 2) has its hold beside it. Slot 2 here, slot 1 below. */
                const int armed_before = cvo_armed, mode_before = cvo_mode_last;
                const unsigned owner_before = cvo_owner;
                int (*const state_before)(int *, int *) = cvo_state;
                const LONG64 unheld = cvo_talks_unheld;
                cvo_armed = 1;
                cvo_owner = 3;
                cvo_state = test_pfoot_speech;
                cvo_mode_last = CVO_KIND_SEAT;
                (void)pfoot_menus_note(1);
                *holds = 1;
                region[PFOOT_FP_REQUESTED] = 1;
                for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED] && *holds == 1);
                }
                assert(cvo_talks_unheld == unheld + 2 * PFOOT_STALE_PASSES);
                cvo_mode_last = CVO_KIND_ROOM;
                *holds = 2;
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
                (void)pfoot_menus_note(0); /* the map closes: the talk's hold alone is no reason to stand still */
                *holds = 1;
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 1);
                cvo_mode_last = CVO_KIND_SEAT;
                *holds = 0;
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1);
                cvo_armed = armed_before;
                cvo_owner = owner_before;
                cvo_state = state_before;
                cvo_mode_last = mode_before;
                region[PFOOT_FP_REQUESTED] = 0;
                pfoot_k1_reconcile();
                (void)pfoot_menus_note(0);
            }
            /* Slot 1 stale-hold recovery, /unstuck, unrequested refresh, and non-interference with
             * open menus, active conversations (states 4/5, owned or unowned), and seated states. */
            {
                const unsigned slot_was = pstk_capture_slot;
                const unsigned state_was = pfoot_state;
                const int armed_before = cvo_armed;
                const unsigned owner_before = cvo_owner;
                int (*const state_fn_before)(int *, int *) = cvo_state;
                unsigned char *const pc_was = pnat_controller;
                pstk_capture_slot = 1;
                pnat_controller = NULL;
                pfoot_state = PFOOT_WALKING;
                pfoot_stale_run = 0;
                pfoot_stale_on = 0;
                pfoot_stale_row_count = 0;
                /* Menu open: kept blocked. */
                *holds = 1;
                region[PFOOT_FP_REQUESTED] = 0;
                (void)pfoot_menus_note(1);
                for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED] && *holds == 1);
                }
                /* Menu closed with leaked count=1: recovers after PFOOT_STALE_PASSES, then stays requested. */
                (void)pfoot_menus_note(0);
                for (unsigned i = 0; i + 1 < PFOOT_STALE_PASSES; i++) {
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                }
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 1);
                rows = pfoot_menus_note(0);
                assert(rows && strstr(rows, "K1_FP_STALE tick=") &&
                       strstr(rows, " slot=1 count=1 left=1 seat=0 talk=0 requested=0 overrode=fp_request") &&
                       !strstr(rows, "detect=1"));
                /* Next pass with requested=1 ends episode and keeps FIRST_PERSON active. */
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 1);
                rows = pfoot_menus_note(0);
                assert(rows && strstr(rows, "K1_FP_STALE_END tick=") && strstr(rows, " slot=1 count=1"));
                /* Slot 1 /unstuck: immediate override even when menus report > 0, and only once. */
                region[PFOOT_FP_REQUESTED] = 0;
                (void)pfoot_menus_note(1);
                pfoot_unstuck_due = 1;
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1 && !pfoot_unstuck_due);
                rows = pfoot_menus_note(1);
                assert(rows && strstr(rows, " slot=1 ") && strstr(rows, "overrode=fp_request by=unstuck"));
                pfoot_k1_reconcile();
                (void)pfoot_menus_note(1);
                { /* Another player talks from a ship's seat: player 1's open map still holds the keys. */
                    const int mode = cvo_mode_last;
                    cvo_armed = 1;
                    cvo_owner = 2;
                    cvo_state = test_pfoot_speech;
                    cvo_mode_last = CVO_KIND_SEAT;
                    (void)pfoot_menus_note(1);
                    *holds = 1;
                    region[PFOOT_FP_REQUESTED] = 0;
                    for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                        pfoot_k1_reconcile();
                        assert(!region[PFOOT_FP_REQUESTED] && *holds == 1);
                    }
                    cvo_mode_last = mode;
                }
                { /* Another player talks while a hold is left over (r6-foot5-0296s6): the keys stay once it is found. */
                    const LONG64 kept = pfoot_stale_kept;
                    *holds = 0;
                    pfoot_k1_reconcile();
                    assert(!pfoot_stale_left);
                    cvo_armed = 1;
                    cvo_owner = 2;
                    cvo_state = test_pfoot_dialog;
                    (void)pfoot_menus_note(0);
                    *holds = 2;
                    region[PFOOT_FP_REQUESTED] = 0;
                    for (unsigned i = 0; i + 1 < PFOOT_STALE_PASSES; i++) {
                        pfoot_k1_reconcile();
                        assert(!region[PFOOT_FP_REQUESTED]);
                    }
                    for (unsigned i = 0; i < 3 * PFOOT_STALE_PASSES; i++) {
                        pfoot_k1_reconcile();
                        assert(region[PFOOT_FP_REQUESTED] == 1 && *holds == 2);
                    }
                    assert(pfoot_stale_kept == kept + 3 * PFOOT_STALE_PASSES - 1);
                    *holds = 3; /* a menu's own hold */
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                    *holds = 2;
                    pfoot_k1_reconcile();
                    assert(region[PFOOT_FP_REQUESTED] == 1);
                    (void)pfoot_menus_note(1); /* a menu Lua tells of */
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                    (void)pfoot_menus_note(0);
                    pfoot_k1_reconcile();
                    assert(region[PFOOT_FP_REQUESTED] == 1);
                    *holds = 1; /* the left-over went, the talk's own hold is no left-over */
                    pfoot_k1_reconcile();
                    assert(region[PFOOT_FP_REQUESTED] == 1 && !pfoot_stale_left);
                    *holds = 2;
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED]);
                }
                /* Slot 1 own active conversation (state 4 speech & state 5 choices, owned by 1 or unowned MD): never overrides. */
                cvo_armed = 1;
                for (unsigned kind_i = 0; kind_i < 2; kind_i++) {
                    cvo_state = kind_i ? test_pfoot_dialog : test_pfoot_speech;
                    for (unsigned own_id = 0; own_id <= 1; own_id++) {
                        cvo_owner = own_id;
                        *holds = 1;
                        region[PFOOT_FP_REQUESTED] = 0;
                        (void)pfoot_menus_note(0);
                        pfoot_unstuck_due = 1;
                        for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                            pfoot_k1_reconcile();
                            assert(!region[PFOOT_FP_REQUESTED]);
                        }
                        assert(!pfoot_unstuck_due && !pfoot_menus_note(0));
                    }
                }
                cvo_armed = armed_before;
                cvo_owner = owner_before;
                cvo_state = state_fn_before;
                /* Slot 1 seated / docked / post: never requests FIRST_PERSON. */
                *holds = 0;
                (void)pfoot_menus_note(0);
                pfoot_state = PFOOT_SEATED;
                region[PFOOT_FP_REQUESTED] = 0;
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
                pfoot_state = PFOOT_DOCKED;
                pfoot_k1_reconcile();
                assert(!region[PFOOT_FP_REQUESTED]);
                /* Slot 1 walking by its state but in a chair that is no post (X4's player holds a position): its
                 * walking keys stay off, whatever the menus say, until it is up. */
                pfoot_state = PFOOT_WALKING;
                memcpy(p1 + PFSLOT_POSITION, &seat, 4);
                for (unsigned i = 0; i < 2 * PFOOT_STALE_PASSES; i++) {
                    *holds = i & 1;
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_FP_REQUESTED] && !pfoot_menus_note(0));
                }
                memcpy(p1 + PFSLOT_POSITION, &none, 4);
                /* Slot 1 walking with count=0 (e.g. after walking_start healed count 1->0) and requested=0: refreshes immediately. */
                pfoot_state = PFOOT_WALKING;
                *holds = 0;
                region[PFOOT_FP_REQUESTED] = 0;
                pfoot_k1_reconcile();
                assert(region[PFOOT_FP_REQUESTED] == 1 && !pfoot_menus_note(0));
                pnat_controller = pc_was;
                pfoot_state = state_was;
                pstk_capture_slot = slot_was;
            }
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_stale=") &&
                       strstr(out, " k1_kept="));
            }
            *holds = 0;
            region[PFOOT_FP_REQUESTED] = 0;
            pfoot_lua_menus = -1;
            pfoot_stale_run = 0;
            pfoot_stale_on = 0;
            pfoot_stale_left = 0;
            pfoot_stale_row_count = 0;
        }
        region[PFOOT_FP_REQUESTED] = 0;
        region[0x2f4b829u] = contexts;
        memcpy(p1 + PFSLOT_POSITION, &was, 4);
        memcpy(region + PFOOT_PILOT_POSITION, &pilot_was, 4);
        test_pfoot_post_player = post_was;
        pfoot_post_player_test = player_was;
        pfoot_armed = armed;
        pfoot_fp_refresh = refresh;
        InterlockedExchange64(&pfoot_k1_fixed, k1_fixed);
        InterlockedExchange64(&pfoot_k1_ignored, k1_ignored); /* the foot test's own counts */
    }
    /* Slot 2's walking key into slot 2's bank only (d7d3b0 in its scope); X4's update at 9fe604 for the singleton's FPC,
     * then slot 2's in its scope (singleton P_2, its bank). */
    {
        pnat_node *states = (pnat_node *)(input + 0x63e0 + 0x40);
        test_pnat_insert((unsigned char *)states, 0x1a, (void *)test_pfslot_forward);
        uint64_t tick = 14;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_STATE, 0x1a, 1};
        assert(pslot_replay(tick) && f->bank[0x4b] == 1 && !region[0x38f4e8b] && f->walking);
        test_pfslot_updates = 0;
        LONG64 calls = pfslot_hook_calls;
        hooked(test_pfslot_fpc1);
        assert(test_pfslot_updates == 2 && test_pfslot_update_singleton[0] == p1 &&
               !test_pfslot_update_key[0] && test_pfslot_update_singleton[1] == p2 &&
               test_pfslot_update_key[1] == 1 && pfslot_hook_calls == calls + 1 && pfslot_update_tick == 14 &&
               f->updates == 1 && test_pslot_singleton() == p1);
        float x;
        memcpy(&x, test_pfslot_fpc + 0x100, 4);
        assert(x == 6.0f);
    }
    /* The walking slot: no d95180 for it, its controller checks skipped; its FPC and parent checked by the pass. */
    {
        test_pslot_call_count = 0;
        pslot_update_tick = 14;
        pslot_update_slots(100.0);
        assert(!test_pslot_count('U'));
        assert(pslot_check(15) && pfslot_pass(15) && !strcmp(pfslot_stage, "walking") && !pfslot_late);
        assert(pfslot_pass(17) && pfslot_late == 1 &&
               f->updates == 2); /* a frame without X4's call: the walkers here */
        pfslot_update_tick = 16;
    }
    /* The receipt: the same state the same text; slot 2's bank or pose moved, another hash. */
    {
        char a[128], b[128];
        pfslot_frame();
        assert(pfslot_frame_text(a, sizeof(a)) && !strncmp(a, "|W2:1:", 6) && strlen(a) == 6 + 16);
        pfslot_frame();
        assert(pfslot_frame_text(b, sizeof(b)) && !strcmp(a, b));
        f->bank[0x4b] ^= 1;
        pfslot_frame();
        assert(pfslot_frame_text(b, sizeof(b)) && strcmp(a, b));
        f->bank[0x4b] ^= 1;
        float x = 9.0f, old;
        memcpy(&old, test_pfslot_fpc + 0x100, 4);
        memcpy(test_pfslot_fpc + 0x100, &x, 4);
        pfslot_frame();
        assert(pfslot_frame_text(b, sizeof(b)) && strcmp(a, b));
        memcpy(test_pfslot_fpc + 0x100, &old, 4);
        pfslot_frame();
    }
    /* One PC alone moved it until now: what X4's update writes in the bank begins anew, the keys it holds stay held. */
    {
        unsigned char was[PFOOT_BANK_SIZE];
        memcpy(was, f->bank, sizeof(was));
        for (int runs = 0; runs < 2; runs++) {
            memset(f->bank, 0x5a, sizeof(was));
            pfslot_bank_anew(2, runs);
            for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
                assert(f->bank[i] == (i == 0x39 ? runs : pfoot_bank_moved(i) ? 0 : 0x5a));
            }
            assert(pfslot_runs(2) == runs);
        }
        /* the sideways and the forward stick, the last press, crouch, the slow key, jump, the held keys */
        static const unsigned char held[] = {0x1c, 0x28, 0x30, 0x38, 0x3a, 0x3b, 0x44, 0x4a, 0x4b, 0x4c};
        for (unsigned i = 0; i < sizeof(held); i++) {
            assert(!pfoot_bank_moved(held[i]));
        }
        memcpy(f->bank, was, sizeof(was));
    }
    /* The eye on client 2 (players/camera/pilot_eye.h): the presented pose is P_2's FPC pose. */
    {
        unsigned saved_pres_slot = pres_slot;
        peye_seat_fn saved_seat = peye_seat;
        peye_pose_fn saved_pose = peye_fpc_pose;
        void **saved_stock = peye_fpc_stock;
        unsigned char *saved_ship1 = pilot_slots[0].object;
        unsigned char *saved_parent1 = NULL;
        memcpy(&saved_parent1, p1 + PRES_PARENT, 8);
        static void *stock_vt[64];
        static unsigned char ctl[0x100];
        pres_slot = 2;
        peye_seat = (peye_seat_fn)(void *)test_pfslot_ship_conn;
        peye_fpc_pose = test_pfslot_pose;
        peye_fpc_stock = stock_vt + 1;
        pilot_slots[0].object = test_pnat_ship;
        {
            unsigned char *r = test_pslot_room;
            memcpy(p1 + PRES_PARENT, &r, 8);
        }
        assert(peye_update(s) && !strcmp(peye_stage, "walk") && peye_walk_fpc == test_pfslot_fpc);
        float out[16], x;
        peye_ctl = ctl;
        peye_live = 1;
        InterlockedExchange(&pres_open, 1);
        memcpy(&x, test_pfslot_fpc + 0x100, 4);
        peye_pose(ctl, out, 100.0, 1);
        assert(out[0] == x && x >= 6.0f && peye_poses >= 1);
        InterlockedExchange(&pres_open, 0);
        peye_live = 0;
        peye_ctl = NULL;
        peye_reset();
        pres_slot = saved_pres_slot;
        peye_seat = saved_seat;
        peye_fpc_pose = saved_pose;
        peye_fpc_stock = saved_stock;
        pilot_slots[0].object = saved_ship1;
        memcpy(p1 + PRES_PARENT, &saved_parent1, 8);
    }
    /* Fail closed: the FPC no longer P_2's movement controller; P_2 moved off its room. */
    {
        memset(p2 + 0x200, 0, 8);
        assert(!pfslot_pass(18) && !strcmp(pfslot_why, "slot_fpc_lost") && pfoot_failed &&
               !strcmp(pfoot_why, "slot_fpc_lost"));
        {
            unsigned char *fpc = test_pfslot_fpc;
            memcpy(p2 + 0x200, &fpc, 8);
        }
        pfslot_failed = 0;
        pfoot_failed = 0;
        pfslot_why = "-";
        pfoot_why = "-";
        {
            unsigned char *other = test_pfbody_elsewhere;
            memcpy(p2 + 0x70, &other, 8);
        }
        assert(!pfslot_check(2) && !strcmp(pfslot_why, "slot_moved"));
        memcpy(p2 + 0x70, &room, 8);
        pfslot_failed = 0;
        pfoot_failed = 0;
        pfslot_why = "-";
        pfoot_why = "-";
        pfslot_stage = "walking";
    }
    /* A room change X4 asks for a walking slot's player (players/on_foot/pilot_foot_body.h): its upward pointer to the new room,
     * X4's rebase on its controller with the two rooms in the slot's scope, and the slot's room follows in the checks.
     * With an offset, into a dying room or one out of the world: held. A room that is killed sends the pointer home.
     * The sit-down below starts from the other room. */
    {
        static unsigned char other[0x100];
        pfbody_rebase_fn saved = pfbody_rebase;
        pfbody_rebase = test_pfslot_rebase;
        test_pfslot_fpc_vt[PFBODY_FPC_REBASE_SLOT] = (void *)test_pfslot_rebase;
        memset(other, 0, sizeof(other));
        other[PFBODY_PLACED] = 1;
        test_pfslot_rebases = 0;
        pvehk_events_on =
                0; /* the notices ask X4's class tests of real components (the tests take posts by pvehk_event_test) */
        LONG64 held = pfbody_rooms_held, moved = pfbody_rooms_moved, home = pfbody_rooms_home;
        pfbody_room(p2, p2, 1.0, other, other, 0, 0);
        assert(pfbody_rooms_held == held + 1 && *(void **)(p2 + 0x70) == room && !s->walk_room);
        other[PFBODY_LIFECYCLE] = 1;
        pfbody_room(p2, p2, 1.0, other, NULL, 0, 0);
        other[PFBODY_LIFECYCLE] = 0;
        other[PFBODY_PLACED] = 0;
        pfbody_room(p2, p2, 1.0, other, NULL, 0, 0);
        other[PFBODY_PLACED] = 1;
        assert(pfbody_rooms_held == held + 3 && *(void **)(p2 + 0x70) == room && !s->walk_room &&
               !test_pfslot_rebases);
        pfbody_room(p2, p2, 1.0, room, NULL, 0, 0);
        assert(pfbody_rooms_held == held + 3 && pfbody_rooms_moved == moved &&
               !test_pfslot_rebases); /* there already */
        pfbody_room(p2, p2, 1.0, other, NULL, 0, 0);
        assert(*(void **)(p2 + 0x70) == (void *)other && s->walk_room == other && pslot_at(s) == other &&
               pfbody_rooms_moved == moved + 1 && test_pfslot_rebases == 1 &&
               test_pfslot_rebase_args[0] == (void *)test_pfslot_fpc &&
               test_pfslot_rebase_args[1] == (void *)room && test_pfslot_rebase_args[2] == (void *)other &&
               test_pfslot_rebase_singleton == p2 && test_pslot_singleton() == p1 && !pstk_scope_slot &&
               pfbody_rooms_held == held + 3);
        assert(pfslot_check(2) && !pfslot_failed && !pslot_failed);
        /* X4's player at the pilot's seat, and a transporter that would take them along: they stay. */
        {
            const LONG64 sat = pfbody_rooms_sat, passed = pfbody_rooms_passed;
            int was = 0, pilot = 0;
            assert(pfslot_read_pilot(&pilot) && pilot);
            memcpy(&was, p1 + PFSLOT_POSITION, 4);
            memcpy(p1 + PFSLOT_POSITION, &pilot, 4);
            assert(pfbody_at_controls(p1));
            pfbody_room(p1, p1, 1.0, other, other, 0, 0);
            assert(pfbody_rooms_sat == sat + 1 && pfbody_rooms_passed == passed);
            ++pilot; /* another post, or on foot: as X4 has it */
            memcpy(p1 + PFSLOT_POSITION, &pilot, 4);
            assert(!pfbody_at_controls(p1));
            memcpy(p1 + PFSLOT_POSITION, &was, 4);
        }
        {
            char row[1024];
            assert(pfbody_status(row, sizeof(row)) && strstr(row, " room=") && strstr(row, "/1/0/0 attn=") &&
                   strstr(row, " room_sat="));
        }
        (void)pfbody_kill_query(other); /* X4 kills that room */
        assert(*(void **)(p2 + 0x70) == room && !s->walk_room && pfbody_rooms_home == home + 1 &&
               test_pfslot_rebases == 1);
        pfbody_room(p2, p2, 1.0, other, NULL, 0, 0);
        assert(s->walk_room == other && test_pfslot_rebases == 2);
        const unsigned char was_placed = ((unsigned char *)room)[PFBODY_PLACED];
        ((unsigned char *)room)[PFBODY_PLACED] = 1; /* the cockpit is in the world */
        pfbody_room(p2, p2, 1.0, room, NULL, 0, 0); /* back into its seat's room by walking */
        ((unsigned char *)room)[PFBODY_PLACED] = was_placed;
        assert(*(void **)(p2 + 0x70) == room && !s->walk_room && test_pfslot_rebases == 3 &&
               test_pfslot_rebase_args[1] == (void *)other && test_pfslot_rebase_args[2] == (void *)room);
        pfbody_room(p2, p2, 1.0, other, NULL, 0, 0);
        assert(s->walk_room == other && test_pfslot_rebases == 4);
        pfbody_rebase = saved ? saved : test_pfslot_rebase;
    }
    /* Slot 2's get-up key while walking does nothing, as X4's own player's (716e20 withdrew GET_UP_ACTION): still walking,
     * nothing taken, counted ignored and walk_keys (the trigger audit of 4 Dec: it sat players 2 and 3 down, player 1 not).
     * Its click on its own seat (presentation/ui/menus/ui_compslot.h: GET_UP with PFOOT_SEAT_CLICK) sits it down: X4's take in its
     * scope, its PlayerController under the vtable copy again, the control position back, the seat flag 1, its bank
     * inactive. From another room: under its seat's room first. */
    {
        uint64_t tick = 20;
        stats.issued = tick;
        test_pslot_call_count = 0;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, 0};
        pfslot_ship_docked_test = test_pfslot_ship_docked;
        test_pfslot_docked = 0; /* the ship flies: X4's answer in the fixture */
        {
            const LONG64 getups = f->getups, ignored = f->ignored, keys = pfslot_walk_keys,
                         clicks = pfslot_seat_clicks;
            assert(pslot_replay(tick) && f->walking && s->walking && !s->controller && f->sat == 0 &&
                   !test_pslot_count('T') && test_pfslot_rebases == 4);
            assert(f->getups == getups + 1 && f->ignored == ignored + 1 && pfslot_walk_keys == keys + 1 &&
                   pfslot_seat_clicks == clicks && *(void **)(p2 + 0x70) == (void *)s->walk_room);
            assert(!pfslot_getup_due(tick)); /* walking: no stand-up to park the bodies for */
            pstk_slot_frames[1].r.events[0].value = PFOOT_SEAT_CLICK;
        }
        assert(pslot_replay(tick) && pfslot_seat_clicks == 1 && !f->walking && !s->walking && f->sat == 1 &&
               s->controller == test_pslot_c2 && *(void ***)test_pslot_c2 == &s->vt.slots[0]);
        assert(*(void **)(p2 + 0x70) == room && !s->walk_room && test_pfslot_rebases == 5 &&
               test_pfslot_rebase_args[2] == (void *)room);
        assert(test_pslot_count('T') == 1 && *(int *)(p2 + PFSLOT_POSITION) == 0x77 &&
               test_pfslot_fpc[PFSLOT_FPC_SEAT] == 1 && !f->bank[0x3d] && !p2[PFOOT_PLAYER_FLAG]);
        assert(!pfslot_own_walking() && pfoot_own_seated() && pfslot_claim_ok(2) && !pfslot_any_walking());
        /* The chair: the dock's connection without a record (717a90's case): nothing posted, counted untagged. */
        assert(!test_pchair_count && pchairs[2].untagged == 1 && !pchairs[2].posted &&
               pchair_digest == PCHAIR_DOMAIN);
        {
            char a[64];
            pfslot_frame();
            assert(pfslot_frame_text(a, sizeof(a)) && !strcmp(a, "|W2:0:0000000000000000"));
        }
        /* Up again: the FPC is there already (70eee0 keeps it); the ship's own stand-up connection this time, and its
         * record carries the get-up tag: 716e20's choice, the tagged placement with the record's name (never 717c30). */
        /* A seat click that finds it seated does nothing (the key's stand-up is the way up); the bodies park for none. */
        {
            const LONG64 getups = f->getups, ignored = f->ignored, stood = f->stood;
            assert(!pfslot_getup_due(tick) && pslot_replay(tick) && !f->walking && f->stood == stood &&
                   f->getups == getups + 1 && f->ignored == ignored + 1 && s->controller == test_pslot_c2 &&
                   test_pslot_count('T') == 1);
        }
        tick = 21;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        test_pfslot_ship_found = 1;
        test_pfslot_record_tagged = 1;
        pstk_slot_frames[1].r.events[0].value = 0; /* the key: up again */
        assert(pfslot_getup_due(tick) && !pfslot_getup_due(tick + 1));
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
        test_pfslot_owner_changes(s); /* its ship changed hands: that comes before the records, its PC there or not */
        assert(pfslot_getup_due(tick + 1)); /* no key in that step: the bodies leave the tree for it all the same */
#endif
        {
            const unsigned places = test_pfslot_places;
            const LONG64 keys = pfslot_walk_keys;
            test_pfslot_tagged_places = 0;
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
            assert(pfslot_owner_pass() && pfslot_owner_pass() && f->walking && pfslot_owner_stood == 1);
            assert(!pfslot_getup_due(tick + 1));
#endif
            assert(pslot_replay(tick) && f->walking && f->stood == 2 && f->placed == 2 && f->tagged == 1 &&
                   f->fpc == test_pfslot_fpc && !s->controller);
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
            assert(pfslot_walk_keys == keys + 1 && !pfslot_owner_due[2]);
            test_pfslot_owner_after(s);
            pfslot_walk_keys = keys; /* the rows below count the player's own keys */
            --f->ignored;
#else
            (void)keys;
#endif
            float x;
            memcpy(&x, test_pfslot_fpc + 0x100, 4);
            assert(test_pfslot_tagged_places == 1 && test_pfslot_places == places && x == 7.0f);
        }
        assert(!test_pchair_count); /* the get-up's deactivate_chair is X4's own post in 7176f0 */
        test_pfslot_record_tagged = 0;
    }
    /* The status row names each slot: walking/getups/kept/stood/sat/ignored/updates/placed/unplaced. */
    {
        char row[1024];
        assert(pfslot_status(row, sizeof(row)) &&
               strstr(row, " foot_slots=walking foot_slots_why=- foot_slots_hook=1/") &&
               strstr(row, " fs2=1/8/3/2/1/2/") && strstr(row, " seat_clicks=2 walk_keys=1"));
    }
    /* A docked ship's seat (16 Nov). Slot 2 walks; its ship is docked: the sit-down takes no controller, the seat is
     * 'docked'; the get-up from it releases nothing; the ship free again: the take, in its scope; and X4 ending C_2
     * itself (a docking: the destructor's entry hook) runs in slot 2's scope and leaves the seat docked. */
    {
        const int vector_was = pslot_vector_on;
        pslot_vector_on = 1;
        const LONG64 sat = f->sat, stood = f->stood;
        const unsigned takes = test_pslot_count('T'), releases = test_pslot_count('R');
        uint64_t tick = 22;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, PFOOT_SEAT_CLICK};
        pfslot_ship_docked_test = test_pfslot_ship_docked;
        test_pfslot_docked = 1;
        test_pfslot_record_tagged = 1;
        test_pchair_count = 0;
        test_pchair_allocs = 0; /* the ship's own seat connection, tagged */
        assert(pslot_replay(tick) && !f->walking && !s->walking && s->docked && s->seated && !s->controller &&
               f->sat == sat + 1 && pfslot_dock_sits == 1 && s->vector[s->post] == s->ship);
        assert(test_pslot_count('T') == takes && *(int *)(p2 + PFSLOT_POSITION) == 0x77 &&
               test_pfslot_fpc[PFSLOT_FPC_SEAT] == 1 && pfslot_claim_ok(2));
        /* The chair at the docked sit-down: 7173f0's two events (the player's chair config, here the default 0x11, then
         * activate_chair 6) with the record's name, played (instant 0), posted not immediate at the game time to the target,
         * in slot 2's scope (its player the singleton). */
        assert(test_pchair_count == 2 && pchairs[2].posted == 1 && !pchairs[2].instant &&
               pchairs[2].config == PCHAIR_CONFIG_DEFAULT && pchair_digest != PCHAIR_DOMAIN);
        for (unsigned i = 0; i < 2; i++) {
            const test_pchair_row *r = &test_pchair_rows[i];
            assert(r->source == test_pfslot_target && r->event == test_pchair_pool[i] &&
                   r->trigger == (i ? PCHAIR_ACTIVATE : PCHAIR_CONFIG_DEFAULT) &&
                   r->name == test_pfslot_record_name && !r->instant[0] && !r->instant[1] && !r->immediate &&
                   r->time == 100.0 && r->scope == 2 && r->singleton == p2 &&
                   *(void **)r->event == (void *)(region + PCHAIR_EVENT_VTABLE));
        }
        assert(pfslot_undocked() && s->docked && !s->controller &&
               !pfslot_dock_takes); /* still docked: nothing */
        {
            char row[1024];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " docked=2/0/1/0"));
        }
        tick = 23;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0].value = 0; /* up from the docked seat: MD hears of it as in flight */
        uint64_t docked_ship = 0;
        memcpy(&docked_ship, s->ship + 8, 8);
        test_pfslot_offs = 0;
        pvehk_event_test = test_pfslot_post;
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS
        { /* a story's word gets it up, before the records: the key finds it on foot */
            const LONG64 keys = pfslot_walk_keys, others = pfslot_owner_stood;
            assert(!pfslot_getup_due(tick + 1) && pfslot_owner_pass() && !f->walking);
            pfslot_story_due[2] = p1; /* said in another ship: it has left that seat */
            assert(pfslot_getup_due(tick + 1) && pfslot_owner_pass() && !f->walking && !pfslot_story_due[2]);
            pfslot_story_due[2] = s->ship;
            assert(pfslot_getup_due(tick + 1) && pfslot_owner_pass() && f->walking && !s->docked);
            assert(!pfslot_getup_due(tick + 1) && pfslot_story_stood == 1 && pfslot_owner_stood == others);
            assert(pslot_replay(tick) && pfslot_walk_keys == keys + 1);
            pfslot_walk_keys = keys;
            --f->ignored;
            pfslot_story_stood = 0;
        }
#else
        assert(pslot_replay(tick));
#endif
        assert(f->walking && s->walking && !s->docked && !s->controller && f->stood == stood + 1 &&
               pfslot_dock_getups == 1 && s->vector[s->post] == NULL);
        pvehk_event_test = NULL;
        assert(docked_ship && test_pfslot_offs == 1 && test_pfslot_off_ship == docked_ship);
        assert(test_pslot_count('R') == releases);
        tick = 24;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0].value = PFOOT_SEAT_CLICK; /* and down again: MD hears of it, docked as it is */
        test_pfslot_ons = 0;
        pvehk_event_test = test_pfslot_post;
        assert(pslot_replay(tick) && !f->walking && s->docked && !s->controller &&
               s->vector[s->post] == s->ship);
        pvehk_event_test = NULL;
        assert(test_pfslot_ons == 1 && test_pfslot_on_ship == docked_ship);
        assert(test_pchair_count == 4 && pchairs[2].posted == 2 &&
               test_pchair_rows[2].trigger == PCHAIR_CONFIG_DEFAULT &&
               test_pchair_rows[3].trigger == PCHAIR_ACTIVATE);
        { /* X4's answers, not a test's (s1-0550h-13-walk): its docking controller, on its bay, says docked. X4 lets the
           * ship go at once and leaves that controller on it, for it is not its own player's: the ship is free. */
            static unsigned char bay[0x90], zone[0x90];
            static void *bay_vt[0x11e8 / 8 + 1], *zone_vt[0x11e8 / 8 + 1], *docking[1];
            unsigned char *const ship = s->ship, *parent = NULL;
            const LONG64 left = pfslot_dock_leftovers;
            void **const docking_vt = (void **)(X4B(pnat_base, PFOOT_DOCK_VTABLE));
            void *const docking_vt_was[2] = {docking_vt[3], docking_vt[20]};
            docking_vt[3] = (void *)test_pfslot_docking_is;
            docking_vt[20] = (void *)test_pfslot_docking_next;
            test_pfslot_docking_asked = 0;
            bay_vt[0x11e8 / 8] = (void *)test_pfslot_isa_bay;
            zone_vt[0x11e8 / 8] = (void *)test_pfslot_isa_none;
            *(void **)bay = bay_vt;
            *(void **)zone = zone_vt;
            *(void **)(bay + 0x70) = zone;
            docking[0] = docking_vt;
            memcpy(&parent, ship + 0x70, 8);
            pfslot_ship_docked_test = NULL;
            *(void **)(ship + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER) = docking;
            *(void **)(ship + 0x70) = bay;
            assert(pfslot_seat_docked(ship) && pfslot_undocked() && s->docked && !s->controller &&
                   !pfslot_dock_takes && pfslot_dock_leftovers == left && test_pslot_count('T') == takes);
            *(void **)(ship + 0x70) = zone;
            assert(!pfslot_seat_docked(ship) && pfslot_dock_leftovers == left + 1);
            assert(pfslot_undocked() && !s->docked && s->controller == test_pslot_c2 &&
                   *(void ***)test_pslot_c2 == &s->vt.slots[0] && pfslot_dock_takes == 1 &&
                   pfslot_dock_leftovers == left + 2 && test_pslot_count('T') == takes + 1 &&
                   test_pfslot_docking_asked && !pfslot_giveback_drops && test_pslot_singleton() == p1);
            docking_vt[3] = docking_vt_was[0];
            docking_vt[20] = docking_vt_was[1];
            memcpy(ship + 0x70, &parent, 8);
            pfslot_ship_docked_test = test_pfslot_ship_docked;
            test_pfslot_docked = 0;
        }
        pslot_vector_on = vector_was;
        /* X4 ends C_2 itself: in slot 2's scope, the seat docked, the canonical state back. */
        pslot_ctl_end_original = test_pslot_ctl_end;
        test_pslot_ctl_end_calls = 0;
        test_pslot_ctl_end_slot = 0;
        pslot_ctl_end(test_pslot_c2);
        memset(s->ship + 0x200, 0, 8);
        assert(test_pslot_ctl_end_calls == 1 && test_pslot_ctl_end_slot == 2 && !s->controller && s->docked &&
               !s->dock_checked && s->seated && pslot_ctl_ends_scoped == 1 && !pslot_ctl_ends_plain &&
               !pstk_scope_slot && test_pslot_singleton() == p1);
        {
            unsigned char other[16] = {0};
            pslot_ctl_end(other);
            assert(test_pslot_ctl_end_calls == 2 && test_pslot_ctl_end_slot == 0 &&
                   pslot_ctl_ends_scoped == 1);
        } /* not a slot's: X4's call */
        pslot_ctl_end_original = NULL;
        s->dock_checked = 1;
        /* A give-back is released only when nobody else controls the ship. Also repeat the
         * case after standing up, with a critical NPC order refusing the first click. */
        {
            const uintptr_t copy = (uintptr_t)&s->vt.slots[0];
            const unsigned takes = test_pslot_count('T'), drops = test_pslot_count('X');
            const LONG64 dock_takes = pfslot_dock_takes;
            unsigned char *const canonical = pnat_controller;
            test_pfslot_giveback(s);
            assert(s->docked && !s->controller && !test_pfslot_docked);
            pslots[3].controller = test_pslot_c2; /* another slot's: held */
            assert(pfslot_undocked() && s->docked && !s->controller && test_pslot_count('X') == drops &&
                   test_pslot_count('T') == takes && !pfslot_giveback_drops);
            pslots[3].controller = NULL;
            pnat_controller = test_pslot_c2; /* X4's own player's: held */
            assert(pfslot_undocked() && s->docked && !s->controller && test_pslot_count('X') == drops &&
                   test_pslot_count('T') == takes && !pfslot_giveback_drops);
            pnat_controller = canonical; /* X4's give-back: the take */
            assert(pfslot_undocked() && !s->docked && s->controller == test_pslot_c2 &&
                   !memcmp(test_pslot_c2, &copy, 8) && pfslot_dock_takes == dock_takes + 1 &&
                   test_pslot_count('X') == drops + 1 && test_pslot_count('T') == takes + 1 &&
                   pfslot_giveback_drops == 1 && test_pslot_singleton() == p1 && !pstk_scope_slot);
            {
                char row[4096];
                assert(pfslot_status(row, sizeof(row)) && strstr(row, " giveback=1"));
            }
            pslot_ctl_end_original = test_pslot_ctl_end;
            pslot_ctl_end(test_pslot_c2);
            memset(s->ship + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER, 0, 8);
            pslot_ctl_end_original = NULL;
            s->dock_checked = 1;
            assert(s->docked && !s->controller && s->seated); /* docked again (as above) */
            /* Stand up at the dock, undock, then take the pilot chair. */
            unsigned char chairs_was[sizeof(pchairs[2])];
            memcpy(chairs_was, &pchairs[2], sizeof(chairs_was));
            const unsigned chair_count = test_pchair_count;
            const uint64_t chair_digest = pchair_digest;
            const int tagged = test_pfslot_record_tagged;
            const LONG64 sat = f->sat, ignored = f->ignored;
            test_pfslot_record_tagged = 0;
            test_pfslot_docked = 1;
            test_pfslot_giveback(s);
            tick = 25;
            stats.issued = tick;
            pstk_slot_frames[1].tick = tick;
            pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, 0};
            assert(pslot_replay(tick) && f->walking && s->walking && !s->docked && !s->controller &&
                   test_pslot_count('X') == drops + 1); /* up: nothing released */
            test_pfslot_docked = 0;
            assert(pfslot_undocked() && f->walking && !s->controller &&
                   test_pslot_count('T') == takes + 1); /* walking: no take */
            /* A critical NPC order keeps the chair and the temporary controller. */
            {
                const phelm_fns fn_was = phelm_fn;
                const int armed_was = phelm_armed;
                const LONG64 refused = phelms[2].refused;
                _Alignas(16) unsigned char order[64], definition[512];
                unsigned char *orders[1];
                unsigned char *order_at = order, *definition_at = definition;
                unsigned char **begin = orders, **end = begin + 1;
                const int critical = PHELM_ORDER_CRITICAL;
                memset(order, 0, sizeof(order));
                memset(definition, 0, sizeof(definition));
                memcpy(order + X4_OFF_ORDER_STATE, &critical, 4);
                memcpy(order + X4_OFF_ORDER_DEFINITION, &definition_at, 8);
                orders[0] = order_at;
                memcpy(s->ship + PHELM_ORDERS, &begin, 8);
                memcpy(s->ship + PHELM_ORDERS + 8, &end, 8);
                memset(s->ship + PHELM_ORDER_NOW, 0, 8);
                phelm_fn.occupant = test_pfslot_occupant;
                phelm_fn.room_occupant = test_pfslot_no_room_occupant;
                phelm_fn.other_post = test_pfslot_no_other_post;
                phelm_armed = 1;
                tick = 26;
                stats.issued = tick;
                pstk_slot_frames[1].tick = tick;
                pstk_slot_frames[1].r.events[0].value = PFOOT_SEAT_CLICK;
                assert(pslot_replay(tick) && f->walking && s->walking && !s->controller &&
                       f->ignored == ignored + 1 && phelms[2].refused == refused + 1 && !phelms[2].dues &&
                       test_pslot_count('X') == drops + 1 && test_pslot_count('T') == takes + 1 &&
                       x4_positional_read_movement_controller_at(s->ship, &order_at, 8) &&
                       order_at == test_pslot_c2 && !phelm_failed);
                phelm_fn = fn_was;
                phelm_armed = armed_was;
                phelms[2].refused = refused;
                f->ignored = ignored;
                memset(s->ship + PHELM_ORDERS, 0, 16);
            }
            tick = 27;
            stats.issued = tick;
            pstk_slot_frames[1].tick = tick;
            pstk_slot_frames[1].r.events[0].value = PFOOT_SEAT_CLICK;
            assert(pslot_replay(tick) && !f->walking && !s->walking && !s->docked && f->sat == sat + 1 &&
                   f->ignored == ignored && s->controller == test_pslot_c2 &&
                   !memcmp(test_pslot_c2, &copy, 8) && test_pslot_count('X') == drops + 2 &&
                   test_pslot_count('T') == takes + 2 && pfslot_giveback_drops == 2 &&
                   test_pfslot_fpc[PFSLOT_FPC_SEAT] == 1 && !p2[PFOOT_PLAYER_FLAG] &&
                   test_pslot_singleton() == p1);
            pslot_ctl_end_original = test_pslot_ctl_end;
            pslot_ctl_end(test_pslot_c2);
            memset(s->ship + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER, 0, 8);
            pslot_ctl_end_original = NULL;
            s->dock_checked = 1;
            test_pfslot_record_tagged = tagged;
            memcpy(&pchairs[2], chairs_was, sizeof(chairs_was));
            test_pchair_count = chair_count;
            pchair_digest = chair_digest;
            assert(s->docked && !s->controller && s->seated && !f->walking);
        }
        test_pfslot_docked = 1;
        tick = 28;
        stats.issued = tick;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.events[0].value = 0; /* as the tests below expect it: walking */
        {
            const LONG64 post_getups = pfslot_post_getups, dock_getups = pfslot_dock_getups;
            s->at_post =
                    4321; /* at a secondary post (as docked: no controller): its Get Up stands it the same way, the post ends */
            test_pfslot_offs = 0;
            pvehk_event_test = test_pfslot_post;
            assert(pslot_replay(tick) && f->walking && s->walking && !s->docked && !s->at_post &&
                   pfslot_post_getups == post_getups + 1 && pfslot_dock_getups == dock_getups);
            pvehk_event_test = NULL;
            assert(!test_pfslot_offs); /* a post is not the ship's controls */
        }
        test_pfslot_docked = 0;
        assert(test_pchair_count == 4 &&
               pchairs[2].posted == 2); /* the take after the undocking and the stand-up post nothing */
    }
    /* Every slot 2..N alike (slots 3 and PILOT_SLOTS here): the key while walking nothing, a seat click seated nothing, the
     * key seated without a seat to leave nothing, any other value fails closed; the bodies' guard parks for the key only. */
    for (unsigned k = 3; k <= PILOT_SLOTS; k += PILOT_SLOTS - 3) {
        pfslot_slot *g = &pfslots[k];
        pslot_slot *t = &pslots[k];
        const pfslot_slot gwas = *g;
        const pslot_slot twas = *t;
        const pstk_slot_frame frame = pstk_slot_frames[k - 1];
        const unsigned scope = pstk_scope_slot;
        const LONG64 keys = pfslot_walk_keys, clicks = pfslot_seat_clicks, ignored = g->ignored,
                     getups = g->getups;
        const char *stage = pfslot_stage, *why = pfslot_why, *foot_why = pfoot_why;
        const int failed = pfslot_failed, foot_failed = pfoot_failed;
        pstk_scope_slot = k;
        g->walking = 1;
        t->walking = 1;
        t->seated = 1;
        t->controller = NULL;
        t->docked = 0;
        pilot_slots[k - 1].dead = 0;
        assert(pfslot_get_up(k, 1.0, 0) && g->walking && t->walking && g->ignored == ignored + 1 &&
               g->getups == getups + 1 && pfslot_walk_keys == keys + 1 && pfslot_seat_clicks == clicks &&
               !g->sat);
        g->walking = 0;
        t->walking = 0;
        assert(pfslot_get_up(k, 1.0, PFOOT_SEAT_CLICK) && !g->walking && g->ignored == ignored + 2 &&
               pfslot_seat_clicks == clicks + 1 && !g->sat && !g->stood);
        assert(pfslot_get_up(k, 1.0, 0) && !g->walking && g->ignored == ignored + 3 && !g->stood &&
               pfslot_walk_keys == keys + 1); /* no controller, not docked */
        assert(!pfslot_get_up(k, 1.0, 2) && pfslot_failed && !strcmp(pfslot_why, "slot_getup_value") &&
               g->getups == getups + 3);
        pfslot_stage = stage;
        pfslot_why = why;
        pfoot_why = foot_why;
        pfslot_failed = failed;
        pfoot_failed = foot_failed;
        /* A seat click whose value carries a secondary post's control position (the gunner's seat; presentation/ui/menus/ui_compslot.h): at
         * that post, its position in P_k, seated without a controller (docked set), no take; the undocking's take leaves it;
         * the pilot's position in the value is the pilot's seat as before; a value whose low byte is no seat click fails. */
        {
            static unsigned char player[0x6c00], fpc[0x400], ship[0x100];
            unsigned char *player_was = t->player, *fpc_was = g->fpc, *ship_was = t->ship;
            int pilot = 0, at = 0;
            memcpy(&pilot, pnat_base + PSLOT_PILOT_POSITION, 4);
            const int gunner = pilot + 7;
            const LONG64 sits = pfslot_post_sits;
            memset(player, 0, sizeof(player));
            memset(fpc, 0, sizeof(fpc));
            memset(ship, 0, sizeof(ship));
            t->player = player;
            t->ship = ship;
            g->fpc = fpc;
            g->walking = 1;
            t->walking = 1;
            t->docked = 0;
            t->at_post = 0;
            assert(pfslot_get_up(k, 1.0, PFOOT_SEAT_CLICK | ((uint32_t)(gunner + 1) << 8)));
            memcpy(&at, player + PFSLOT_POSITION, 4);
            assert(t->at_post == gunner && at == gunner && t->docked && t->dock_checked && !t->walking &&
                   !g->walking && !t->controller && fpc[PFSLOT_FPC_SEAT] == 1 &&
                   pfslot_post_sits == sits + 1 && pfslot_seat_clicks == clicks + 2);
            assert(pfslot_undocked() && t->at_post == gunner && t->docked &&
                   !t->controller); /* its pilot's ship: no take */
            {
                char row[4096];
                assert(pfslot_status(row, sizeof(row)) && strstr(row, " posts="));
            }
            assert(!pfslot_get_up(k, 1.0, (uint32_t)(gunner + 1) << 8) &&
                   !strcmp(pfslot_why, "slot_getup_value")); /* low byte 0 */
            pfslot_stage = stage;
            pfslot_why = why;
            pfoot_why = foot_why;
            pfslot_failed = failed;
            pfoot_failed = foot_failed;
            t->player = player_was;
            t->ship = ship_was;
            g->fpc = fpc_was;
            pfslot_post_sits = sits;
        }
        pstk_slot_frames[k - 1].tick = 26;
        pstk_slot_frames[k - 1].r.count = 1;
        pstk_slot_frames[k - 1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, PFOOT_SEAT_CLICK};
        assert(!pfslot_getup_due(26));
        pstk_slot_frames[k - 1].r.events[0].value = 0;
        assert(pfslot_getup_due(26));
        g->walking = 1;
        assert(!pfslot_getup_due(26));
        pstk_slot_frames[k - 1] = frame;
        *g = gwas;
        *t = twas;
        pstk_scope_slot = scope;
    }
    /* The record: GET_UP carries 0 (the key) or PFOOT_SEAT_CLICK (a seat's click), nothing else, every other action 0; the
     * seat click is a slot 2..N's only (slot 1's own seat is X4's action: a record of slot 1 with it is refused). */
    {
        pstk_record r, d;
        unsigned char b[PSTK_HEAD + PSTK_EVENT * 2];
        unsigned n;
        memset(&r, 0, sizeof(r));
        r.count = 1;
        r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, PFOOT_SEAT_CLICK};
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && d.count == 1 && d.events[0].kind == PSTK_ACTION &&
               d.events[0].id == PFOOT_GET_UP && d.events[0].value == PFOOT_SEAT_CLICK);
        assert(pstk_slot_record_ok(&d, 2) && pstk_slot_record_ok(&d, 3) &&
               pstk_slot_record_ok(&d, PILOT_SLOTS) && !pstk_slot_record_ok(&d, 1));
        {
            const int armed = pfslot_armed;
            pfslot_armed = 0;
            assert(!pstk_slot_record_ok(&d, 2) && !pstk_slot_record_ok(&d, PILOT_SLOTS));
            pfslot_armed = armed;
        }
        r.events[0].value = 0;
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && pstk_slot_record_ok(&d, 1) && pstk_slot_record_ok(&d, 3));
        r.events[0].value = 2;
        n = pstk_encode(&r, b);
        assert(!pstk_decode(b, n, &d));
        /* a seat click with its seat's control position (a secondary post's seat) above the low byte: as the click; its low
         * byte no click: refused */
        r.events[0].value = PFOOT_SEAT_CLICK | (250u << 8);
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && d.events[0].value == (PFOOT_SEAT_CLICK | (250u << 8)) &&
               pstk_slot_record_ok(&d, 3) && !pstk_slot_record_ok(&d, 1));
        /* ...or with the pilot's seat as the clicking PC had it (sector loading on) */
        r.events[0].value = PFOOT_SEAT_CLICK | (PFOOT_SEAT_TOLD + 3u) << 8;
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && d.events[0].value == 0xfffff301u && pstk_slot_record_ok(&d, 3));
        r.events[0].value = 250u << 8;
        n = pstk_encode(&r, b);
        assert(!pstk_decode(b, n, &d));
        r.events[0] = (pstk_event){PSTK_ACTION, PSTK_ACTION_STOP, PFOOT_SEAT_CLICK};
        n = pstk_encode(&r, b);
        assert(!pstk_decode(b, n, &d));
        r.events[0].value = 0;
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d));
    }
    /* stop+1: the call site back before the seats go; the walking seat leaves with its pointers only. */
    {
        assert(pfslot_pass(41) && !pfslot_hook_installed && region[PFSLOT_CALL_SITE] == 0xe8 &&
               !strcmp(pfslot_stage, "released") && !f->walking);
        {
            int32_t rel;
            memcpy(&rel, region + PFSLOT_CALL_SITE + 1, 4);
            assert(X4REL(PFSLOT_CALL_SITE + 5u, rel) == PFSLOT_FPC_UPDATE);
        }
        assert(pslot_release(2) && !s->seated && !s->walking && !*(void **)(p2 + 0x70) &&
               test_pslot_singleton() == p1);
    }
    /* Bodies (the crash fix): connected while everyone sits; slot 1's GET_UP replayed (leaving) parks them in that pass,
     * before X4 stands it up; they come back PFBODY_SETTLE ticks after it sat down; slot 2's GET_UP of the tick parks too. */
    {
        memset(p2 + 0x70, 0, 8);
        memset(p2 + 0x200, 0, 8);
        stats.issued = 6;
        pilot_stop = 100;
        /* The chair at a seat: slot 2's first seat of the session (its earlier ones were before the chair was armed) is
         * instant, as X4's start seat; the status names the posts. */
        test_pchair_count = 0;
        assert(pslot_seat(2) && test_pchair_count == 2 && test_pchair_rows[0].instant[0] == 1 &&
               test_pchair_rows[1].instant[1] == 1 && test_pchair_rows[0].trigger == PCHAIR_CONFIG_DEFAULT &&
               test_pchair_rows[1].trigger == PCHAIR_ACTIVATE && test_pchair_rows[0].scope == 2 &&
               test_pchair_rows[1].source == test_pfslot_target && pchairs[2].posted == 3 &&
               pchairs[2].instant == 1 && pchairs[2].seats == 1);
        {
            char row[2048];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " chair=live/3/1/0/") &&
                   strstr(row, " chair_why=- chair2=3/1/0/1/11"));
        }
        pfbody_connect = test_pfbody_connect;
        pfbody_filter = test_pfbody_filter_object;
        test_pfbody_mode = 0;
        test_pfbody_calls = 0;
        memcpy(region + PFBODY_KILL_SITE, pfbody_kill_bytes, sizeof(pfbody_kill_bytes));
        assert(pfbody_arm_using() && pfbody_kill_install() && pfbody_connect_slot(2) && pfbody_mask == 2 &&
               *(void **)(p2 + 0x70) == room);
        /* X4 says 'player made' for that body: no cue hears it in this step nor in the next, every other
         * word is heard, and 'player made' itself again two steps on or behind a stop (a load's own). A body
         * off its room makes nobody. */
        {
            static _Alignas(16) unsigned char cue[64];
            unsigned char *const event_id = cue + X4_OFF_SCRIPT_EVENT_HANDLER_EVENT_ID;
            const uint32_t player_made = X4_MD_KEYWORD_EVENT_PLAYER_CREATED;
            const uint32_t loaded = X4_MD_KEYWORD_EVENT_GAME_LOADED;
            const LONG64 unheard = script_rng_load.made_unheard;
            const uint64_t issued = stats.issued;
            memcpy(event_id, &player_made, 4);
            assert(script_rng_cue_muted(cue) && script_rng_load.made_unheard == unheard + 1);
            stats.issued = issued + 1;
            assert(script_rng_cue_muted(cue) && script_rng_load.made_unheard == unheard + 2);
            memcpy(event_id, &loaded, 4);
            assert(!script_rng_cue_muted(cue) && !script_rng_cue_muted(NULL));
            memcpy(event_id, &player_made, 4);
            stats.issued = issued + 2;
            assert(!script_rng_cue_muted(cue));
            stats.issued = 0; /* a load behind it: the steps begin anew */
            assert(!script_rng_cue_muted(cue));
            stats.issued = issued;
            assert(script_rng_cue_muted(cue));
            script_rng_restore();
            assert(!script_rng_cue_muted(cue) && script_rng_load.made_unheard == unheard + 3);
            assert(pfbody_disconnect_slot(2) && !script_rng_cue_muted(cue) && pfbody_connect_slot(2) &&
                   script_rng_cue_muted(cue));
            char row[2048];
            assert(pfbody_status(row, sizeof(row)) && strstr(row, " made_unheard="));
            script_rng_restore();
        }
        /* A join save at T (players/slots/pilot_join.h, W3): armed from the join core's save_at on every client, ahead of this
         * tick; T's pass takes the body off as for a get-up (X4's save after step T holds one player), it comes back
         * PFBODY_SETTLE ticks of everyone seated later; another tick moves nothing. The state names slot 2's ranges. */
        {
            const int armed = pilot_armed;
            pilot_armed = 1;
            pfoot_state = PFOOT_SEATED;
            memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
            assert(!pjoin_park_arm(6) && pjoin_park_arm(12) && pjoin_park_arm(12) && !pjoin_park_arm(13) &&
                   pjoin_park_tick == 12);
            assert(pfbody_guard(11) && pfbody_mask == 2 && !pfbody_parked);
            assert(pfbody_guard(12) && !pfbody_mask && pfbody_parked && pjoin_parks == 1 &&
                   !pjoin_park_tick && pjoin_last_park == 12 && *(void **)(p2 + 0x70) == room &&
                   test_pslot_singleton() == p1 && !pstk_scope_slot);
            assert(pfbody_guard(13) && pfbody_parked && pfbody_seated_since == 13 &&
                   pfbody_guard(13 + PFBODY_SETTLE - 1) && pfbody_parked);
            assert(pfbody_guard(13 + PFBODY_SETTLE) && !pfbody_parked && pfbody_mask == 2 &&
                   test_pfbody_target == room);
            {
                char row[160];
                assert(pjoin_status_text(row, sizeof(row)) > 0 &&
                       strstr(row, " join_park=0/12 parks=1 bodies=2 parked=0"));
            }
            {
                char st[512];
                assert(pjoin_state(st, sizeof(st)) > 0 && !strncmp(st, "v2/m", 4) &&
                       strstr(st, "|2:0-0,0-0,0-0"));
            }
            pjoin_parks = 0;
            pjoin_last_park = 0;
            pfbody_parks = 0;
            pfbody_unparks = 0;
            pfbody_seated_since = 0;
            pilot_armed = armed;
        }
        pfoot_state = PFOOT_SEATED;
        memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
        assert(pfbody_guard(20) && pfbody_mask == 2 && !pfbody_parked);
        pfoot_state = PFOOT_LEAVING; /* slot 1's GET_UP was replayed in this pass */
        assert(pfbody_guard(21) && !pfbody_mask && pfbody_parked && pfbody_parks == 1 &&
               !test_pfbody_target && *(void **)(p2 + 0x70) == room && !strcmp(pfbody_stage, "parked") &&
               test_pslot_singleton() == p1 && !pstk_scope_slot);
        pfoot_state = PFOOT_WALKING;
        assert(test_pfbody_parking && !hwp_parking); /* parked: its ship stays out of a highway's traffic */
        assert(pfbody_guard(22) && pfbody_parks == 1 && pfbody_pass(23, 1) &&
               !strcmp(pfbody_stage, "parked"));
        pfoot_state = PFOOT_SEATED; /* adopted: it sat down again */
        assert(pfbody_guard(24) && pfbody_parked && pfbody_seated_since == 24 &&
               pfbody_guard(24 + PFBODY_SETTLE - 1) && pfbody_parked);
        assert(pfbody_guard(24 + PFBODY_SETTLE) && !pfbody_parked && pfbody_mask == 2 &&
               pfbody_unparks == 1 && test_pfbody_target == room && *(void **)(p2 + 0x70) == room);
        {
            char row[512];
            assert(pfbody_status(row, sizeof(row)) && strstr(row, " parks=1/1"));
        }
        /* Slot 2's GET_UP staged for this tick: parked before its replay reaches the scope. */
        uint64_t tick = 30;
        pstk_slot_frames[1].tick = tick;
        pstk_slot_frames[1].r.count = 1;
        pstk_slot_frames[1].r.events[0] = (pstk_event){PSTK_ACTION, PFOOT_GET_UP, 0};
        assert(pfbody_guard(tick) && !pfbody_mask && pfbody_parked && pfbody_parks == 2);
        /* Outside the window nothing moves. */
        assert(pfbody_guard(pilot_stop + 1) && pfbody_parked);
        assert(pfbody_disconnect_slot(2) && pslot_release(2) && pfbody_kill_uninstall() &&
               !memcmp(region + PFBODY_KILL_SITE, pfbody_kill_bytes, 8));
        pfbody_armed = 0;
        pfbody_failed = 0;
        pfbody_parked = 0;
        pfbody_seated_since = 0;
        pfbody_mask = 0;
        pfbody_stage = "off";
        pfbody_why = "-";
        pfbody_connects = pfbody_disconnects = pfbody_checks = pfbody_parks = pfbody_unparks = 0;
        pfbody_connect = NULL;
        pfbody_filter = NULL;
    }
    /* Reset everything this block set. */
    assert(pslot_hook_uninstall());
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    memset(p2 + 0x200, 0, 8);
    memset(p2 + 0x70, 0, 8);
    pfslot_armed = 0;
    pfslot_failed = 0;
    pfslot_hook_installed = 0;
    pfslot_stage = "off";
    pfslot_why = "-";
    pfslot_hook_calls = pfslot_late = pfslot_getups_claimed = 0;
    pchair_armed = 0;
    pchair_failed = 0;
    pchair_hold = 0;
    pchair_stage = "off";
    pchair_why = "-";
    memset(pchairs, 0, sizeof(pchairs));
    pchair_fn = saved_chair;
    test_pfslot_record_tagged = 0;
    memset(pfslots, 0, sizeof(pfslots));
    pfslot_fn = saved_fn;
    pfoot_armed = 0;
    pfoot_failed = 0;
    pfoot_why = "-";
    pfoot_state = PFOOT_SEATED;
    test_pslot_ship_vt[PSLOT_IS_CLASS] = ship_is;
    memcpy(test_pslot_room + 0x70, room_parent, 8);
    memcpy(test_pslot_ship2 + 0x70, ship_parent, 8);
    memset(region + PFSLOT_CONVERSATION, 0, 8);
    memset(region + PFOOT_BANK, 0, PFOOT_BANK_SIZE);
    (void)null;
    pilot_start = start;
    pilot_stop = stop;
    stats.issued = saved_issued;
    pstk_capturing = capturing;
    pstk_capture_slot = capture_slot;
    printf("pilot foot slots: slot 2 up in its scope (release, FPC, placement, bank), its walk and update, receipt, eye, sit-down, its chair (untagged, "
           "docked sit-downs played, first seat instant), bodies parked around get-ups and for a join save PASS\n");
}
/* The pilot chair for slots 2 and 3 (pfslot_chair), on the three-slot fixtures of test_pilot_slots (client 3): two players
 * in two ships, each chair activated in its own slot's scope with its own character's chair config, the first seats
 * instant; one ship cannot seat two players (the second seat is refused before anything is posted); slot 3's later seat
 * and its docked and flying sit-downs played; a record without the tag, without a name, a target of another class:
 * nothing; outside the slot's scope and an allocation that fails: stop 226; a joiner's rebuild posts nothing and its next
 * seat is the session's; the digest is the same for the same steps and holds no address. */
static __attribute__((aligned(16))) unsigned char test_pchair_target[2][0x40], test_pchair_record[2][0x140],
        test_pchair_name[2][8], test_pchair_fpc[0x3c0];
static void *test_pchair_target_vt[600];
static int test_pchair_tagged[2], test_pchair_other_class;
static unsigned char test_pchair_ship_is(void *self, int cls) {
    (void)self;
    return cls == PFSLOT_SHIP_CLASS;
}
static unsigned char test_pchair_target_is(void *self, int cls) {
    assert(self == test_pchair_target[0] || self == test_pchair_target[1]);
    return cls == PFSLOT_TARGET_CLASS && !test_pchair_other_class;
}
/* The three-slot controllers' class test and chain (test_pslot_c_is knows slot 2's fixture controller only). */
static unsigned char test_pchair_c_is(void *self, int cls) {
    assert(self == test_pslot3_c[0] || self == test_pslot3_c[1]);
    return cls == PSLOT_CONTROLLER_CLASS;
}
static void *test_pchair_c_next(void *self) {
    (void)self;
    return NULL;
}
static int test_pchair_ship_index(const void *ship) {
    for (int i = 0; i < 2; i++) {
        if (ship == test_pslot3_ship[i]) {
            return i;
        }
    }
    assert(0);
    return -1;
}
static int test_pchair_conn_type(int position) {
    assert(position == 0x77);
    return 3;
}
static unsigned char test_pchair_ship_conn(void *ship, void *out, int type) {
    const int i = test_pchair_ship_index(ship);
    void *pair[2] = {test_pchair_target[i], (void *)(uintptr_t)(0x10 + i)};
    assert(type == 3);
    memcpy(out, pair, 16);
    return 1;
}
static void *test_pchair_ship_record(void *ship, int type) {
    assert(type == 3);
    return test_pchair_record[test_pchair_ship_index(ship)];
}
static unsigned char test_pchair_dock_conn(void *dock, void *out, int type) {
    (void)dock;
    (void)out;
    (void)type;
    assert(0);
    return 0;
}
static void *test_pchair_dock_record(void *dock, int type) {
    (void)dock;
    (void)type;
    assert(0);
    return NULL;
}
static unsigned char test_pchair_tag_has(void *tags, const int *tag) {
    assert(*tag == 0x4242);
    for (int i = 0; i < 2; i++) {
        if (tags == test_pchair_record[i] + PFSLOT_RECORD_TAGS) {
            return (unsigned char)test_pchair_tagged[i];
        }
    }
    assert(0);
    return 0;
}
/* Fresh arming (a client's or a joiner's), both slots seated again at take-1 with every step as before: the digest. */
static uint64_t test_pchair_session(uint64_t take, unsigned later3) {
    pchair_armed = 0;
    assert(pchair_arm_using() && pchair_digest == PCHAIR_DOMAIN);
    pchairs[3].seats = later3; /* slot 3 sat before: its seat is a later one */
    for (unsigned k = 2; k <= 3; k++) {
        if (pslots[k].seated) {
            assert(pslot_release(k));
        }
    }
    stats.issued = take - 1;
    test_pchair_count = 0;
    assert(pslot_seat(2) && pslot_seat(3) && test_pchair_count == 4 &&
           test_pchair_rows[2].instant[0] == !later3);
    return pchair_digest;
}
static void test_pilot_chair_slots(unsigned char *region, unsigned char *p1) {
    const pfslot_fns saved_fn = pfslot_fn;
    const pchair_fns saved_chair = pchair_fn;
    const uint64_t saved_issued = stats.issued;
    const unsigned saved_slot = stats.slot;
    int (*saved_docked)(const unsigned char *) = pfslot_ship_docked_test;
    const unsigned saved_mode = pnat_mode;
    test_pslot_reset();
    test_pslot3_made = 0;
    test_pslot3_row_count = 0;
    pview_slot_player = NULL;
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
    test_pslot3_ship_vt[PSLOT_IS_CLASS] = (void *)test_pchair_ship_is;
    test_pslot3_room_vt[PSLOT_IS_CLASS] = (void *)test_pslot3_is_room;
    test_pchair_target_vt[PCHAIR_TARGET_SLOT / 8] = (void *)test_pchair_target_is;
    for (unsigned i = 0; i < 2; i++) {
        void *svt = test_pslot3_ship_vt, *rvt = test_pslot3_room_vt, *room = test_pslot3_room[i],
             *ship = test_pslot3_ship[i], *tvt = test_pchair_target_vt, *name = test_pchair_name[i];
        memset(test_pslot3_ship[i], 0, 0x500);
        memcpy(test_pslot3_ship[i], &svt, 8);
        memcpy(test_pslot3_ship[i] + PSLOT_ROOM, &room, 8);
        test_pslot3_ship[i][0xd1] = 1;
        memset(test_pslot3_room[i], 0, 0x400);
        memcpy(test_pslot3_room[i], &rvt, 8);
        memcpy(test_pslot3_room[i] + 0x70, &ship, 8); /* the cockpit in its ship */
        memset(test_pchair_target[i], 0, 0x40);
        memcpy(test_pchair_target[i], &tvt, 8);
        *(uint64_t *)(test_pchair_target[i] + 8) = 0x5100u + i; /* its ID */
        memset(test_pchair_record[i], 0, 0x140);
        memcpy(test_pchair_record[i] + PFSLOT_RECORD_NAME, &name, 8);
        test_pchair_tagged[i] = 1;
        pilot_slots[i + 1].resolved = 1;
        pilot_slots[i + 1].object = test_pslot3_ship[i];
        pilot_slots[i + 1].player = 0;
        pilot_slots[i + 1].dead = 0;
    }
    pfslot_fn = (pfslot_fns){NULL,
                             NULL,
                             NULL,
                             NULL,
                             NULL,
                             test_pchair_conn_type,
                             test_pchair_ship_conn,
                             test_pchair_dock_conn,
                             NULL,
                             test_pchair_ship_record,
                             test_pchair_dock_record,
                             test_pchair_tag_has,
                             NULL};
    *(int *)(region + PFSLOT_GETUP_TAG) = 0x4242;
    test_pchair_fixtures();
    pchair_fn = test_pchair_fns;
    pilot_slot_count = 3;
    stats.slot = 3;
    const uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    assert(pslot_arm_using(7) && pslot_mask == 6 && pslot_construct_all(take) && test_pslot3_made == 2);
    {
        unsigned char *m = test_pchair_macros[0];
        memcpy(test_pslot3_p[1] + PCHAIR_MACRO, &m, 8);
    } /* slot 3's player: another character (chairconfig_paranid) */
    pfslot_armed = 1;
    pchair_armed = 0;
    assert(pchair_arm_using() && pchair_armed);
    /* take-1: both seats, each chair in its own slot's scope with its own player the singleton, its own ship's target, its
     * own character's config, instant (the first seats: X4's start seat); X4's order: the config, then activate_chair. */
    stats.issued = take - 1;
    assert(pslot_seat_all(take) && pslots[2].seated && pslots[3].seated && test_pslot_singleton() == p1 &&
           !pstk_scope_slot && test_pchair_count == 4);
    for (unsigned i = 0; i < 4; i++) {
        const test_pchair_row *r = &test_pchair_rows[i];
        const unsigned j = i / 2;
        assert(r->source == test_pchair_target[j] && r->scope == j + 2 && r->singleton == test_pslot3_p[j] &&
               r->name == test_pchair_name[j] &&
               r->trigger == (i & 1 ? PCHAIR_ACTIVATE
                              : j   ? 0x12
                                    : PCHAIR_CONFIG_DEFAULT) &&
               r->instant[0] == 1 && r->instant[1] == 1 && !r->immediate && r->time == 100.0 &&
               r->event == test_pchair_pool[i]);
    }
    assert(pchairs[2].posted == 1 && pchairs[3].posted == 1 && pchairs[2].instant == 1 &&
           pchairs[3].instant == 1 && pchairs[2].config == 0x11 && pchairs[3].config == 0x12);
    {
        char row[4096];
        assert(pfslot_status(row, sizeof(row)) && strstr(row, " chair=live/2/0/0/") &&
               strstr(row, " chair2=1/0/0/1/11 chair3=1/0/0/1/12"));
    }
    /* One ship seats one player: slot 3 in slot 2's ship is refused (it has slot 2's PlayerController) before any post. */
    {
        pslot_slot *x = &pslots[3];
        assert(pslot_release(3) && !x->seated);
        test_pchair_count = 0;
        assert(!pslot_seat_ship(3, test_pslot3_ship[0]) && !strcmp(pslot_why, "ship_controlled") &&
               !test_pchair_count && pchairs[3].posted == 1 && pchairs[3].seats == 1 && !x->seated);
        pslot_failed = 0;
        pslot_why = "-";
        pslot_stage = "seated";
        /* Its own ship again (a later seat, as X4's teleport into a seat: the suit, the way home, a respawn): played. */
        assert(pslot_seat(3) && x->seated && test_pchair_count == 2 && !test_pchair_rows[0].instant[0] &&
               !test_pchair_rows[1].instant[1] && test_pchair_rows[0].trigger == 0x12 &&
               test_pchair_rows[1].trigger == PCHAIR_ACTIVATE && test_pchair_rows[0].scope == 3 &&
               test_pchair_rows[1].source == test_pchair_target[1] && pchairs[3].posted == 2 &&
               pchairs[3].instant == 1 && pchairs[3].seats == 2);
    }
    /* Slot 3 sits down (its GET_UP while walking, in its scope): in a docked ship, then flying; both played to its own ship's
     * target. Before each, the state its stand-up leaves: no controller (released), walking, its FPC. */
    {
        pslot_slot *x = &pslots[3];
        pfslot_slot *f = &pfslots[3];
        assert(pslot_enter(3));
        assert(InterlockedCompareExchangePointer((void *volatile *)x->controller, pnat_base + PSLOT_VTABLE,
                                                 &x->vt.slots[0]) == (void *)&x->vt.slots[0]);
        test_pslot3_release(x->ship);
        x->controller = NULL;
        assert(pslot_leave(3));
        memset(test_pchair_fpc, 0, sizeof(test_pchair_fpc));
        x->walking = 1;
        f->walking = 1;
        f->fpc = test_pchair_fpc;
        pfslot_ship_docked_test = test_pfslot_ship_docked;
        test_pfslot_docked = 1;
        test_pchair_count = 0;
        assert(pslot_enter(3) && pfslot_sit_down(3) && pslot_leave(3));
        assert(x->docked && !x->walking && !f->walking && !x->controller && test_pchair_count == 2 &&
               test_pchair_rows[0].source == test_pchair_target[1] && test_pchair_rows[0].scope == 3 &&
               test_pchair_rows[0].trigger == 0x12 && !test_pchair_rows[0].instant[0] &&
               pchairs[3].posted == 3);
        x->docked = 0;
        x->walking = 1;
        f->walking = 1;
        test_pfslot_docked = 0;
        test_pchair_count = 0;
        const int vector_was = pslot_vector_on;
        const LONG64 restored = pslot_vector_restored;
        pslot_vector_on = 1;
        x->vector[x->post] = NULL;
        assert(pslot_enter(3) && pfslot_sit_down(3) && pslot_leave(3));
        assert(x->vector[x->post] == x->ship && pslot_vector_restored == restored + 1);
        pslot_vector_on = vector_was;
        assert(x->controller == test_pslot3_c[1] && !x->walking && test_pchair_count == 2 &&
               test_pchair_rows[1].trigger == PCHAIR_ACTIVATE && !test_pchair_rows[1].instant[1] &&
               test_pchair_rows[1].singleton == test_pslot3_p[1] && pchairs[3].posted == 4 && f->sat == 2);
        pfslot_ship_docked_test = saved_docked;
        f->fpc = NULL;
    }
    /* No tagged record, no name, a target of another class: nothing (X4's 717a90, 7173f0's own tests). */
    {
        const LONG64 untagged = pchairs[2].untagged;
        void *name = NULL;
        test_pchair_count = 0;
        assert(pslot_enter(2));
        test_pchair_tagged[0] = 0;
        assert(pfslot_chair(2, 0));
        test_pchair_tagged[0] = 1;
        memcpy(test_pchair_record[0] + PFSLOT_RECORD_NAME, &name, 8);
        assert(pfslot_chair(2, 0));
        name = test_pchair_name[0];
        memcpy(test_pchair_record[0] + PFSLOT_RECORD_NAME, &name, 8);
        test_pchair_other_class = 1;
        assert(pfslot_chair(2, 0));
        test_pchair_other_class = 0;
        assert(pslot_leave(2) && !test_pchair_count && pchairs[2].untagged == untagged + 3 &&
               pchairs[2].posted == 1 && !pchair_failed);
    }
    /* A character whose config name the trigger table does not know (a short name, in its own buffer): the default. */
    {
        unsigned char *m = test_pchair_macros[1];
        memcpy(test_pslot3_p[0] + PCHAIR_MACRO, &m, 8);
        test_pchair_count = 0;
        assert(pslot_enter(2) && pfslot_chair(2, 0) && pslot_leave(2) && test_pchair_count == 2 &&
               test_pchair_rows[0].trigger == PCHAIR_CONFIG_DEFAULT);
        m = test_pslot_macro;
        memcpy(test_pslot3_p[0] + PCHAIR_MACRO, &m, 8);
    }
    /* Between two steps, outside every scope (pfslot_chair_stands): the chair of whoever sits stands at once, and X4 delivers
     * both events before this returns. It is no sit-down: neither the counts nor the digest know of it. Nobody, a seat
     * without the tag, chairs that are not armed: nothing. X4 has it as told a second ago, and its time is put right again. */
    {
        const uint64_t digest = pchair_digest;
        const LONG64 posted = pchairs[3].posted;
        unsigned char *sits = test_pslot3_p[1];
        double clock = 100.0;
        test_pchair_count = 0;
        pchair_test_clock = &clock;
        assert(pfslot_chair_stands(sits) == *(uint64_t *)(test_pchair_target[1] + 8));
        assert(test_pchair_count == 2);
        for (unsigned i = 0; i < 2; i++) {
            const test_pchair_row *r = &test_pchair_rows[i];
            assert(r->source == test_pchair_target[1] && !r->scope && r->immediate == 1);
            assert(r->instant[0] == 1 && r->instant[1] == 1 && r->time == 99.0 && r->clock == 99.0);
            assert(r->trigger == (i ? PCHAIR_ACTIVATE : pchairs[3].config));
        }
        test_pchair_tagged[1] = 0;
        assert(!pfslot_chair_stands(sits) && !pfslot_chair_stands(NULL));
        test_pchair_tagged[1] = 1;
        pchair_armed = 0;
        assert(!pfslot_chair_stands(sits) && clock == 100.0);
        assert(!pfslot_chair_kind(NULL) && !pfslot_chair_turns(sits, sits, PCHAIR_CONFIG_DEFAULT, 1));
        pchair_armed = 1;
        assert(test_pchair_count == 2 && clock == 100.0);
        /* What a script said to a chair (pfslot_chair_turns): its kind comes before it faces its desk, and behind its turn
         * away, for X4 gives a chair a kind only while it is turned away. */
        assert(pfslot_chair_kind(NULL) == PCHAIR_CONFIG_DEFAULT && pfslot_chair_kind(test_pchair_config[0]) == 0x12 &&
               pfslot_chair_kind(test_pchair_config[1]) == PCHAIR_CONFIG_DEFAULT);
        for (int is_active = 0; is_active < 2; is_active++) {
            unsigned char *const on = test_pchair_target[1];
            test_pchair_count = 0;
            assert(pfslot_chair_turns(on, sits, 0x12, is_active) == 1 && test_pchair_count == 2 && clock == 100.0);
            for (unsigned i = 0; i < 2; i++) {
                const test_pchair_row *r = &test_pchair_rows[i];
                assert(r->source == on && r->name == sits && r->immediate == 1 && r->instant[0] == 1);
                assert(r->time == 99.0 && r->clock == 99.0);
                assert(r->trigger == (is_active ? (i ? PCHAIR_ACTIVATE : 0x12) : (i ? 0x12 : PCHAIR_DEACTIVATE)));
            }
        }
        pchair_test_clock = NULL;
        assert(test_pchair_count == 2 && pchair_digest == digest && pchairs[3].posted == posted &&
               !pchair_failed);
    }
    /* Fail closed (stop 226): outside the slot's scope, and an allocation that fails (nothing posted). */
    pnat_mode = PNAT_MODE_STOCK;
    {
        test_pchair_count = 0;
        assert(!pfslot_chair(3, 0) && pchair_failed && !strcmp(pchair_why, "chair_scope") && pnat_failed &&
               pilot_stop_reason() == PCHAIR_STOP_REASON);
        pchair_failed = 0;
        pchair_why = "-";
        pchair_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
        test_pchair_no_memory = 1;
        assert(pslot_enter(3) && !pfslot_chair(3, 0) && pslot_leave(3) && pchair_failed &&
               !strcmp(pchair_why, "chair_allocate") && !strcmp(pchair_stage, "failed") &&
               pilot_stop_reason() == PCHAIR_STOP_REASON && !test_pchair_count);
        {
            char row[4096];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " chair=failed/") &&
                   strstr(row, " chair_why=chair_allocate"));
        }
        test_pchair_no_memory = 0;
        pchair_failed = 0;
        pchair_why = "-";
        pchair_stage = "live";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
    }
    pnat_mode = saved_mode;
    /* A joiner: its save holds slot 2's chair, its rebuild of the seat posts nothing and counts as the slot's seat; its next
     * seat (a respawn's) is played as the session's second seat is. */
    {
        pchair_armed = 0;
        assert(pchair_arm_using() && !pchairs[2].posted && !pchairs[2].seats);
        assert(pslot_release(2));
        test_pchair_count = 0;
        pchair_hold = 1;
        assert(pslot_seat(2));
        pchair_hold = 0; /* as players/slots/pilot_join.h's pjoin_rebuild_slot */
        assert(!test_pchair_count && pchairs[2].skipped == 1 && pchairs[2].seats == 1 && !pchairs[2].posted &&
               pchair_digest == PCHAIR_DOMAIN);
        assert(pslot_release(2) && pslot_seat(2) && test_pchair_count == 2 &&
               !test_pchair_rows[0].instant[0] && pchairs[2].posted == 1 && !pchairs[2].instant);
        {
            char row[4096];
            assert(pfslot_status(row, sizeof(row)) && strstr(row, " chair=live/1/0/1/") &&
                   strstr(row, " chair2=1/0/1/0/11 chair3=0/0/0/0/0"));
        }
    }
    /* The digest: the same steps, the same digest (another event pool, the same value); a later seat of slot 3 another. */
    {
        const uint64_t a = test_pchair_session(take, 0);
        test_pchair_allocs = 7;
        const uint64_t b = test_pchair_session(take, 0), c = test_pchair_session(take, 1);
        assert(a == b && a != c && a != PCHAIR_DOMAIN);
    }
    assert(pslot_release_all() && !pslots[2].seated && !pslots[3].seated);
    pchair_armed = 0;
    pchair_failed = 0;
    pchair_hold = 0;
    memset(pchairs, 0, sizeof(pchairs));
    pchair_stage = "off";
    pchair_why = "-";
    pchair_fn = saved_chair;
    pfslot_armed = 0;
    memset(pfslots, 0, sizeof(pfslots));
    pfslot_fn = saved_fn;
    pfslot_ship_docked_test = saved_docked;
    test_pslot3_ship_vt[PSLOT_IS_CLASS] = NULL;
    for (unsigned i = 0; i < 2; i++) {
        memset(test_pslot3_room[i] + 0x70, 0, 8);
    }
    memset(&pilot_slots[2], 0, sizeof(pilot_slots[2]));
    *(int *)(region + PFSLOT_GETUP_TAG) = 0;
    cvt[3] = saved_c_is;
    cvt[20] = saved_c_next;
    vps_create = test_pslot_factory;
    pnat_fn.controller = test_pslot_controller_of;
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    printf("pilot chair: slots 2 and 3 in two ships, each chair in its own scope with its own config, first seats instant, one ship one player, "
           "later seats and docked and flying sit-downs played, untagged/nameless/other class nothing, stop 226 outside the scope and without memory, "
           "a joiner's rebuild held, the digest PASS\n");
}
