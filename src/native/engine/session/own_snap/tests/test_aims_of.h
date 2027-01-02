/* Whom a gun aims at, at a hand-over (own_snap/aims_of.h), in the walk's world: the gun 0x41, the ship 0x31 and the places
 * 0x30 and 0x40, which it aims at. X4's own functions are stand-ins here that do what was read of them; what X4 does itself
 * no test without a game shows. THE RULE: what is told of one PC's gun makes the other's the same, number by number, and once more
 * changes nothing. Included by test_own_snap_scope.h. */
static struct {
    unsigned made, set, dropped, stopped, listed, list_freed, freed, allocated;
    unsigned char memory[24][0x100];
    unsigned char *several[4]; /* the further targets of the last one made for several */
} test_aim;
static unsigned char *test_aim_ship; /* it has lists */
static int test_aim_class(const unsigned char *object, unsigned klass) {
    return klass == OWN_SNAP_AIM_HOLDER_CLASS && object == test_aim_ship;
}
static void *test_aim_alloc(size_t bytes) {
    assert(bytes <= sizeof(test_aim.memory[0]) && test_aim.allocated < 24);
    memset(test_aim.memory[test_aim.allocated], 0xcc, sizeof(test_aim.memory[0])); /* X4's memory is not empty */
    return test_aim.memory[test_aim.allocated++];
}
static void test_aim_make(unsigned kind, unsigned char *controller, unsigned char *target,
                          unsigned char *const *others, uint32_t n, unsigned char flag, float cone) {
    const uintptr_t vtable = (uintptr_t)X4P(join_shoot_ctl_vt[kind == OWN_SNAP_AIM_SEVERAL ? 3 : 0]);
    assert(kind == OWN_SNAP_AIM_SEVERAL || !n);
    memcpy(controller, &vtable, 8);
    memcpy(controller + OWN_SNAP_AIM_TARGET, &target, 8);
    memcpy(controller + OWN_SNAP_AIM_CONE, &cone, 4);
    controller[OWN_SNAP_AIM_FLAGS + 2] = flag;
    if (kind == OWN_SNAP_AIM_SEVERAL) {
        assert(n <= 4);
        memcpy(test_aim.several, others, n * sizeof(*others));
        const uintptr_t list[3] = {(uintptr_t)test_aim.several, (uintptr_t)(test_aim.several + n),
                                   (uintptr_t)(test_aim.several + n)};
        memcpy(controller + OWN_SNAP_AIM_TARGETS, list, sizeof(list));
    }
    test_aim.made++;
}
static void test_aim_set(unsigned char *gun, unsigned char *controller) {
    unsigned char *had = NULL;
    uint32_t has = 0;
    memcpy(&had, gun + OWN_SNAP_AIM_CONTROLLER, 8);
    if (had) { /* X4 would say that its aim and its burst are over */
        memcpy(&has, had + OWN_SNAP_AIM_HAS, 4);
        assert(!has && !gun[OWN_SNAP_GUN_OUT]);
    }
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    test_aim.set++;
}
static void test_aim_drop(unsigned char *gun, unsigned char *controller, unsigned char *target) {
    static const unsigned char *const none = NULL;
    unsigned char *is = NULL;
    uintptr_t list[2];
    assert(gun == test_osw[8].o && target);
    memcpy(&is, controller + OWN_SNAP_AIM_TARGET, 8);
    test_aim.dropped++;
    if (is == target) {
        memcpy(controller + OWN_SNAP_AIM_TARGET, &none, 8);
        return;
    }
    memcpy(list, controller + OWN_SNAP_AIM_TARGETS, sizeof(list));
    assert(list[0] < list[1] && *(unsigned char **)list[0] == target);
    list[0] += 8;
    memcpy(controller + OWN_SNAP_AIM_TARGETS, list, sizeof(list));
}
static void test_aim_stop(unsigned char *gun) {
    memset(gun + OWN_SNAP_AIM_CONTROLLER, 0, 8);
    test_aim.stopped++;
}
static void test_aim_list(unsigned char *lists, uintptr_t list[3], unsigned char *first, uint32_t mode) {
    static uintptr_t kept[OWN_SNAP_AIM_MODES + 1][3];
    uintptr_t *now = kept[mode], *none = NULL;
    uintptr_t had[3] = {0, 0, 0};
    unsigned char *own = NULL;
    assert(mode >= 1 && mode <= OWN_SNAP_AIM_MODES);
    memcpy(&own, lists + 8 * mode, 8);
    if (own) {
        memcpy(had, own, sizeof(had));
    }
    memcpy(lists + 8 * mode, list[0] == list[1] ? &none : &now, 8);
    if (list[0] != list[1]) {
        memcpy(now, list, sizeof(had));
        memcpy(list, had, sizeof(had));
    }
    memcpy(lists + OWN_SNAP_AIM_FIRST + 8 * mode, &first, 8);
    test_aim.listed++;
}
static void test_aim_list_free(uintptr_t list[3]) {
    memset(list, 0, 3 * sizeof(*list));
    test_aim.list_freed++;
}
static void test_aim_free(void *memory) {
    (void)memory;
    test_aim.freed++;
}
static uint64_t test_aim_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime == 0x601 ? 0x31 : runtime == 0x701 ? 0x41 : 0;
}
/* The gun's skeleton: a group of two joints. */
static struct {
    unsigned char animations[0x50], skeleton[0x20];
    uintptr_t group[3];
    unsigned char joints[2][JOIN_IKV_JOINT];
} test_aim_body;
static void test_aim_joints(unsigned char *gun, float value, double at, int in_place) {
    const uintptr_t vbt = (uintptr_t)X4P(JOIN_IKV_VBT), animations = (uintptr_t)test_aim_body.animations;
    const uintptr_t skeleton = (uintptr_t)test_aim_body.skeleton;
    const uintptr_t groups[2] = {(uintptr_t)test_aim_body.group, (uintptr_t)(test_aim_body.group + 3)};
    test_aim_body.group[0] = (uintptr_t)test_aim_body.joints;
    test_aim_body.group[1] = test_aim_body.group[2] = (uintptr_t)(test_aim_body.joints + 2);
    memcpy(test_aim_body.animations + JOIN_IKV_SKELETON, &skeleton, 8);
    memcpy(test_aim_body.skeleton + JOIN_IKV_GROUP_VEC, groups, sizeof(groups));
    test_aim_body.skeleton[8] = in_place != 0;
    memcpy(gun + JOIN_IKV_CONTAINER, &animations, 8);
    for (unsigned j = 0; j < 2; j++) {
        const float state[2] = {value * (float)(j + 1), value * 2.0f}; /* how fast, and where to */
        const float now = value * (float)(j + 3);
        memcpy(test_aim_body.joints[j], &vbt, 8);
        memcpy(test_aim_body.joints[j] + JOIN_IKV_AT, &now, 4);
        memcpy(test_aim_body.joints[j] + JOIN_IKV_AT + 8, &at, 8);
        memcpy(test_aim_body.joints[j] + JOIN_IKV_AT + 16, state, 8);
    }
}
/* All that is told of the gun and of the ship's lists, as a turn that closes tells it; how many records. */
static uint32_t test_aim_tell(const join_tables *t, own_snap_drive_rec *out, uint32_t room) {
    const uint32_t n = own_snap_drives_tell(t, NULL, t->nids, OWN_SNAP_GUNS, out);
    const uint32_t aims = own_snap_aims_tell(t, NULL, 0, NULL, 0);
    assert(n == 1 && n + aims <= room && own_snap_aims_tell(t, NULL, 0, out + n, aims) == aims);
    return n + aims;
}
static void test_aim_take(const own_snap_drive_rec *told, uint32_t n) {
    own_snap_aims_put(told, n, NULL);
    own_snap_drives_put(told, n, NULL);
}
/* A controller of a kind at `target`, with a number in each of its places. */
static void test_aim_controller(unsigned char *at, unsigned which, unsigned char *target, double first) {
    const uintptr_t vtable = (uintptr_t)X4P(join_shoot_ctl_vt[which]);
    const float has = 0.75f, cone = 0.05f;
    memset(at, 0, 0x100);
    memcpy(at, &vtable, 8);
    memcpy(at + OWN_SNAP_AIM_TARGET, &target, 8);
    for (unsigned i = 0; i < sizeof(own_snap_aim_times) / sizeof(own_snap_aim_times[0]); i++) {
        const double time = first + i;
        memcpy(at + own_snap_aim_times[i], &time, 8);
    }
    for (unsigned i = 0; i < 32; i++) {
        at[OWN_SNAP_AIM_HOW + i] = (unsigned char)(i + 1);
    }
    memcpy(at + OWN_SNAP_AIM_HAS, &has, 4);
    memcpy(at + OWN_SNAP_AIM_CONE, &cone, 4);
    at[OWN_SNAP_AIM_FLAGS + 1] = 1;
    at[OWN_SNAP_AIM_CHARGED] = 1;
}
static void test_own_snap_aims(void) {
    unsigned char *gun = test_osw[8].o, *ship = test_osw[5].o, *zone = test_osw[4].o, *place = test_osw[7].o;
    static unsigned char owners[0x100], holder[0x700], gun_was[sizeof(test_osw[8].o)];
    uint64_t counts[9]; /* who counts them */
    const uintptr_t is_gun = (uintptr_t)X4P(0x2b6e910);
    const unsigned char *none = NULL, *controller = owners, *lists = NULL;
    join_id_rec ids[3] = {{0x600, 0x30, WORLD_KEY_SAVED, 0},
                          {0x601, 0x31, WORLD_KEY_SAVED, 0},
                          {0x701, 0x41, WORLD_KEY_SAVED, 0}};
    own_snap_drive_rec told[32], again[32];
    join_tables t;
    int (*const klass)(const unsigned char *, unsigned) = own_snap_drive_class;
    void *(*const alloc)(size_t) = join_flight_alloc;
    const __typeof__(own_snap_aim_x4) x4 = own_snap_aim_x4;
    const __typeof__(own_snap_aim_x4) stands = {test_aim_make, test_aim_set, test_aim_drop, test_aim_stop,
                                                test_aim_list, test_aim_list_free, test_aim_free};
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 3;
    memcpy(gun_was, gun, sizeof(gun_was));
    for (unsigned i = 0; i < 9; i++) {
        memcpy(&counts[i], test_osw[i].o + JOIN_REF_COUNT, 8);
    }
    memset(&test_aim, 0, sizeof(test_aim));
    own_snap_aim_x4 = stands;
    own_snap_drive_class = test_aim_class;
    join_flight_alloc = test_aim_alloc;
    test_aim_ship = NULL;
    own_snap_aims_want = 1;
    const uint64_t was[6] = {own_snap_aims_told, own_snap_aims_given, own_snap_aims_cleared,
                             own_snap_aims_lost, own_snap_aims_left,  own_snap_aims_lists};
    const uint64_t stiff = own_snap_aims_stiff;

    /* 1. The owner's gun aims at the ship and turns to it; here it aims at nobody, at rest. */
    const uint64_t barrels[2] = {1, 2}, first_barrels[2] = {0, 0};
    memset(gun + 0x200, 0, sizeof(test_osw[8].o) - 0x200);
    memcpy(gun, &is_gun, 8);
    test_aim_controller(owners, 0, ship, 100.5);
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    memcpy(gun + OWN_SNAP_GUN_BARRELS, barrels, 16);
    gun[JOIN_GUN_AIMING] = 1;
    test_aim_joints(gun, 0.25f, 99.5, 0);
    const uint64_t owner = own_snap_guns_sum(&t);
    const uint32_t n = test_aim_tell(&t, told, 32);
    assert(n == 1 + 4 && told[0].ramp == 0x31 && told[1].on == OWN_SNAP_AIM_MARK && told[4].on == OWN_SNAP_AIM_MARK);
    assert(told[0].on == (OWN_SNAP_GUN_AIM_TOLD | OWN_SNAP_GUN_AIMING | OWN_SNAP_GUN_TURNS |
                          (uint32_t)OWN_SNAP_AIM_BASIC << OWN_SNAP_GUN_AIM_AT));
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8);
    memcpy(gun + OWN_SNAP_GUN_BARRELS, first_barrels, 16);
    gun[JOIN_GUN_AIMING] = 0;
    test_aim_joints(gun, 0.0f, 3.0, 1);
    assert(own_snap_guns_sum(&t) != owner);
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && test_aim.made == 1 && test_aim.set == 1 && !test_aim.stopped);
    assert(gun[JOIN_GUN_AIMING] == 1 && !memcmp(gun + OWN_SNAP_GUN_BARRELS, barrels, 16) && !test_aim_body.skeleton[8]);
    assert(own_snap_aims_given == was[1] + 1 && own_snap_aims_lost == was[3] && own_snap_aims_cleared == was[2]);
    memcpy(&controller, gun + OWN_SNAP_AIM_CONTROLLER, 8);
    assert(controller == test_aim.memory[0] && !memcmp(controller, owners, 0xa0)); /* every number of it */
    assert(test_aim_tell(&t, again, 32) == n && !memcmp(again, told, n * sizeof(told[0])));
    /* once more: nothing new */
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && test_aim.made == 1 && own_snap_aims_stiff == stiff);
    /* Nobody is near the gun here, so it has no joints: counted, and as told once it has some. */
    const uintptr_t animations = (uintptr_t)test_aim_body.animations, no_animations = 0;
    memcpy(gun + JOIN_IKV_CONTAINER, &no_animations, 8);
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) != owner && own_snap_aims_stiff == stiff + 1 && test_aim.made == 1);
    memcpy(gun + JOIN_IKV_CONTAINER, &animations, 8);
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && own_snap_aims_stiff == stiff + 1);

    /* 2. The same target, another moment: the numbers go in, and the controller stays. */
    const double other_time = 7.0;
    memcpy(test_aim.memory[0] + 0x38, &other_time, 8);
    assert(own_snap_guns_sum(&t) != owner);
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && test_aim.made == 1);

    /* 2a. A station's guns by themselves (guns_of.h), by a list of runtime IDs: one number, written down and set. An object
     * without a name, or that is not here, is left out; when a gun is updated next counts, too, unlike in a sector's row. */
    static unsigned char piece[0x400];
    const uint64_t runtimes[3] = {0x601, 0x701, 0x7ff};
    uint64_t (*const key_was)(uint64_t, unsigned *) = join_key;
    uint64_t marks[2] = {0, 0};
    double next_was;
    join_key = test_aim_key;
    memcpy(&next_was, gun + JOIN_TURT_NEXT, 8);
    const uint32_t number = own_snap_guns_number(runtimes, 3, &marks[0]);
    const int64_t bytes = own_snap_guns_state(runtimes, 3, 900, piece, sizeof(piece));
    assert(number && bytes == (int64_t)(n * sizeof(told[0]) + 24u));
    assert(own_snap_guns_state(runtimes, 3, 900, piece, (size_t)bytes - 1u) == -1);
    assert(own_snap_guns_state(runtimes, 1, 900, piece + bytes, sizeof(piece) - (size_t)bytes) == -1); /* no gun */
    memcpy(gun + JOIN_TURT_NEXT, &other_time, 8);
    assert(own_snap_guns_sum(&t) == owner && own_snap_guns_number(runtimes, 3, &marks[1]) != number);
    assert(own_snap_guns_set(piece, (size_t)bytes) == 0);
    assert(own_snap_guns_number(runtimes, 3, &marks[1]) == number && marks[1] == marks[0]);
    assert(!memcmp(gun + JOIN_TURT_NEXT, &next_was, 8) && test_aim.made == 1);
    assert(own_snap_guns_set(piece, 0) == -1 && own_snap_guns_set(piece, (size_t)bytes - 1u) == -1);
    join_key = key_was;

    /* 3. Another target here: a new controller, and X4 says nothing of the old one's end (test_aim_set). */
    memcpy(test_aim.memory[0] + OWN_SNAP_AIM_TARGET, &zone, 8);
    gun[OWN_SNAP_GUN_OUT] = 1;
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && test_aim.made == 2 && !gun[OWN_SNAP_GUN_OUT]);

    /* 4. A sector's turn leaves a gun alone that is elsewhere, and so does a turn older than what was told by itself. */
    uint64_t newer = 0x41;
    own_snap_newer_list list = {&newer, 1, 1};
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8);
    own_snap_aims_put(told, n, test_osw[2].o);
    own_snap_newer_now = &list;
    own_snap_aims_put(told, n, NULL);
    own_snap_newer_now = NULL;
    assert(test_aim.made == 2 && !memcmp(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8));

    /* 5. A target this PC does not have: counted, and nobody is aimed at. Records cut short: counted, nothing done. */
    own_snap_drive_rec gone[32];
    const uint64_t nowhere = 0x77;
    memcpy(gone, told, sizeof(gone));
    memcpy((unsigned char *)&gone[1] + 16, &nowhere, 8); /* the second word */
    test_aim_take(gone, n);
    assert(own_snap_aims_lost == was[3] + 1 && test_aim.made == 2 && !memcmp(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8));
    own_snap_aims_put(told, n - 1, NULL);
    assert(own_snap_aims_lost == was[3] + 2 && test_aim.made == 2);
    const uint64_t no_kind = 77;
    memcpy(gone, told, sizeof(gone));
    memcpy((unsigned char *)&gone[1] + 8, &no_kind, 8);
    own_snap_aims_put(gone, n, NULL);
    assert(own_snap_aims_lost == was[3] + 3 && test_aim.made == 2);
    test_aim_take(told, n);
    assert(own_snap_guns_sum(&t) == owner && test_aim.made == 3);

    /* 6. The owner's aims at nobody any more, and is at rest. */
    test_aim_controller(owners, 0, ship, 100.5);
    unsigned char *const here = test_aim.memory[test_aim.allocated - 1];
    own_snap_drive_rec quiet[32];
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8);
    gun[JOIN_GUN_AIMING] = 0;
    test_aim_joints(gun, 0.0f, 3.0, 1);
    const uint64_t rests = own_snap_guns_sum(&t);
    assert(test_aim_tell(&t, quiet, 32) == 1);
    controller = here;
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    gun[JOIN_GUN_AIMING] = gun[OWN_SNAP_GUN_OUT] = 1;
    test_aim_joints(gun, 0.25f, 99.5, 0);
    test_aim_take(quiet, 1);
    assert(test_aim.dropped == 1 && test_aim.stopped == 1 && own_snap_aims_cleared == was[2] + 1);
    assert(own_snap_guns_sum(&t) == rests && test_aim_body.skeleton[8] == 1 && !gun[JOIN_GUN_AIMING]);
    /* A gun back from whole turns rests beside 0: from then on it stands as one that never turned, and is let be; one that turns, too. */
    test_aim_joints(gun, 6.2831855f, 99.5, 1);
    assert((own_snap_gun_settles(gun) & OWN_SNAP_GUN_BESIDE) && !own_snap_gun_settles(gun) && test_aim_body.skeleton[8] == 1);
    for (unsigned j = 0; j < 2; j++) {
        uint64_t turned[3];
        memcpy(turned, test_aim_body.joints[j] + JOIN_IKV_AT, sizeof(turned));
        assert(!(uint32_t)turned[0] && !turned[1] && !turned[2]);
    }
    /* One joint came to its place with a speed and keeps it: nothing else is otherwise, and no sum says so. */
    const float speed = 0.07f;
    test_aim_joints(gun, 0.0f, 0.0, 1);
    memcpy(test_aim_body.joints[1] + JOIN_IKV_AT + 16, &speed, 4);
    assert(own_snap_guns_sum(&t) == rests);
    assert(own_snap_gun_settles(gun) == OWN_SNAP_GUN_SPEED && !own_snap_gun_settles(gun));
    /* or it has but the time it last turned at */
    test_aim_joints(gun, 0.0f, 99.5, 1);
    assert(own_snap_gun_settles(gun) == OWN_SNAP_GUN_TIME && !own_snap_gun_settles(gun));
    uint64_t left = 1;
    memcpy(&left, test_aim_body.joints[1] + JOIN_IKV_AT + 16, 8);
    assert(!left && own_snap_guns_sum(&t) == rests);
    test_aim_joints(gun, 0.25f, 99.5, 0);
    float still = 0;
    assert(!own_snap_gun_settles(gun));
    memcpy(&still, test_aim_body.joints[0] + JOIN_IKV_AT, 4);
    assert(still == 0.75f);
    /* How it stands, in one number: on its way; all at 0, which X4 has not called at rest yet; at rest. */
    assert(own_snap_gun_joints(gun) > 2u);
    test_aim_joints(gun, 0.0f, 3.0, 0);
    assert(own_snap_gun_joints(gun) == 2u);
    test_aim_joints(gun, 0.0f, 3.0, 1);
    assert(own_snap_gun_joints(gun) == 1u);
    /* A ship's own joints, which X4 turns as it flies (row 475). They are read
     * and let be, or stand as if they had never turned; the byte that says that a gun rests stays as it is. */
    test_aim_joints(gun, 0.017f, 99.5, 0);
    const uint64_t turned_by = own_snap_ship_mounts(gun, 0);
    assert(turned_by > 1u && own_snap_ship_mounts(gun, 0) == turned_by && own_snap_ship_mounts(gun, 1) == turned_by);
    for (unsigned j = 0; j < 2; j++) {
        uint64_t turned[3];
        memcpy(turned, test_aim_body.joints[j] + JOIN_IKV_AT, sizeof(turned));
        assert(!(uint32_t)turned[0] && !turned[1] && !turned[2]);
    }
    assert(own_snap_ship_mounts(gun, 0) == 1u && own_snap_ship_mounts(gun, 1) == 1u && !test_aim_body.skeleton[8]);
    memcpy(test_aim_body.joints[1] + JOIN_IKV_AT + 16, &speed, 4); /* at 0, and with a speed: straight, and that goes, too */
    assert(own_snap_ship_mounts(gun, 1) == 1u);
    memcpy(&left, test_aim_body.joints[1] + JOIN_IKV_AT + 16, 8);
    assert(!left && own_snap_ship_mounts(test_osw[2].o, 1) == 0u); /* what has none is let be */
    /* row 533: on their way to one place from two, on two PCs: they stand there on both, the numbers alike */
    uint64_t arrived[2];
    for (unsigned pc = 0; pc < 2; pc++) {
        const float to = 0.3f, from = pc ? 0.0f : 0.25f;
        test_aim_joints(gun, 0.05f, 99.5 + pc, 0);
        for (unsigned j = 0; j < 2; j++) {
            memcpy(test_aim_body.joints[j] + JOIN_IKV_AT, &from, 4);
            memcpy(test_aim_body.joints[j] + JOIN_IKV_AT + 20, &to, 4);
        }
        const uint64_t way = own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_WAY);
        assert(pc ? way > 299990u && way < 300010u : way > 49990u && way < 50010u);
        arrived[pc] = own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_ARRIVE);
        assert(own_snap_ship_mounts(gun, 0) == arrived[pc]);
        assert(!own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_WAY));
        assert(!memcmp(test_aim_body.joints[1] + JOIN_IKV_AT, &to, 4));
    }
    assert(arrived[0] == arrived[1] && arrived[0] > 1u);
    assert(!own_snap_ship_mounts(test_osw[2].o, OWN_SNAP_MOUNTS_ARRIVE));
    /* row 554: a ship that flew straight on, its joints turned to another old place on each PC, one of them a whole turn on.
     * They stand straight for the shape and are back behind it, turn home in the steps between, and stand alike then. */
    for (unsigned pc = 0; pc < 2; pc++) {
        const float from = pc ? 6.2831855f : 0.3f;
        float value = 0.0f, before = 1.0f;
        test_aim_joints(gun, 0.05f, 99.5 + pc, 0);
        for (unsigned j = 0; j < 2; j++) {
            memcpy(test_aim_body.joints[j] + JOIN_IKV_AT, &from, 4);
            memcpy(test_aim_body.joints[j] + JOIN_IKV_AT + 20, &from, 4);
        }
        (void)own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_HOME);
        memcpy(&before, test_aim_body.joints[1] + JOIN_IKV_AT, 4);
        assert(pc ? before > -1e-5f && before < 1e-5f : before == 0.3f);
        assert(own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_KEEP) == 2u && own_snap_ship_mounts(gun, 0) == 1u);
        assert(own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_BACK) == 2u);
        memcpy(&value, test_aim_body.joints[1] + JOIN_IKV_AT, 4);
        assert(value == before && !own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_BACK));
        for (int32_t steps = 24; steps; steps--) {
            (void)own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_GLIDE | steps << 8);
            memcpy(&value, test_aim_body.joints[1] + JOIN_IKV_AT, 4);
            assert(pc || (value < before && value >= 0.0f && before - value < 0.0126f));
            before = value;
        }
        assert(value == 0.0f && own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_GRID) == 1u);
    }
    /* One that turned: last digits and whole turns apart, each with a way to go. They stand on one place of the grid. */
    for (unsigned pc = 0; pc < 2; pc++) {
        const float to = pc ? 0.30000007f + 6.2831855f : 0.3f;
        float value = 0.0f;
        test_aim_joints(gun, 0.05f, 99.5 + pc, 0);
        for (unsigned j = 0; j < 2; j++) {
            memcpy(test_aim_body.joints[j] + JOIN_IKV_AT + 20, &to, 4);
        }
        (void)own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_GLIDE | 1 << 8); /* X4 said where to: it does not turn home */
        memcpy(&value, test_aim_body.joints[1] + JOIN_IKV_AT, 4);
        assert(value != 0.0f);
        arrived[pc] = own_snap_ship_mounts(gun, OWN_SNAP_MOUNTS_GRID);
        memcpy(&value, test_aim_body.joints[1] + JOIN_IKV_AT, 4);
        assert(value > 0.297f && value < 0.303f);
    }
    assert(arrived[0] == arrived[1] && arrived[0] > 1u);
    assert(own_snap_turn_on_grid(-3.1415927f) == own_snap_turn_on_grid(3.1415925f));
    assert(own_snap_turn_on_grid(-1e-6f) == 0.0f && own_snap_turn_on_grid(6.2831855f) == 0.0f);
    test_aim_joints(gun, 0.0f, 3.0, 1);
    /* a player's trigger is left alone, both ways */
    test_aim_controller(owners, 2, NULL, 5.0);
    controller = owners;
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    test_aim_take(quiet, 1);
    test_aim_take(told, n);
    assert(!memcmp(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8) && test_aim.made == 3 && test_aim.stopped == 1);

    /* 7. A large target has a point that is aimed at, several have a list and the one chosen last. */
    for (unsigned kind = 1; kind <= 3; kind += 2) {
        unsigned char *several[2] = {zone, place};
        const uintptr_t vector[3] = {(uintptr_t)several, (uintptr_t)(several + 2), (uintptr_t)(several + 2)};
        const unsigned made = test_aim.made;
        own_snap_drive_rec more[32];
        test_aim_joints(gun, 0.0f, 3.0, 1);
        test_aim_controller(owners, kind, ship, 200.25);
        memset(owners + 0xa0, 0x11, 16);
        owners[OWN_SNAP_AIM_POINT_IS] = kind == 1;
        if (kind == 3) {
            const double chose = 201.5;
            unsigned char *const chosen = place;
            memcpy(owners + OWN_SNAP_AIM_TARGETS, vector, sizeof(vector));
            memcpy(owners + OWN_SNAP_AIM_CHOSE_AT, &chose, 8);
            memcpy(owners + OWN_SNAP_AIM_CHOSEN, &chosen, 8);
        }
        controller = owners;
        memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
        const uint64_t sum = own_snap_guns_sum(&t);
        const uint32_t records = test_aim_tell(&t, more, 32);
        memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8);
        test_aim_take(more, records);
        assert(own_snap_guns_sum(&t) == sum && test_aim.made == made + 1);
        test_aim_take(more, records);
        assert(own_snap_guns_sum(&t) == sum && test_aim.made == made + 1);
        memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &none, 8);
    }

    /* 8. What a ship's guns may shoot at: told with every ship, and one without lists is told, too. */
    memcpy(holder, ship, sizeof(test_osw[5].o));
    test_aim_ship = holder;
    join_find_fn finds = join_world_find;
    static unsigned char owned[OWN_SNAP_AIM_LISTS_BYTES];
    unsigned char *members[2] = {zone, gun};
    const uintptr_t member_list[3] = {(uintptr_t)members, (uintptr_t)(members + 2), (uintptr_t)(members + 2)};
    const uintptr_t member_at = (uintptr_t)member_list;
    const uint64_t cursor = 25;
    own_snap_aim empty, full, mine;
    own_snap_aim_lists_of(holder, &empty);
    assert(empty.n == 1 && own_snap_aim_has(holder, &mine) && mine.n == 1);
    memcpy(owned + 8 * 1, &member_at, 8);
    memcpy(owned + OWN_SNAP_AIM_FIRST + 8 * 1, &gun, 8);
    memcpy(owned + OWN_SNAP_AIM_FIRST + 8 * 3, &gun, 8); /* in no list: X4 has none like it, and it is not told */
    memcpy(owned + OWN_SNAP_AIM_CURSOR, &cursor, 8);
    lists = owned;
    memcpy(holder + OWN_SNAP_AIM_LISTS_AT, &lists, 8);
    own_snap_aim_lists_of(holder, &full);
    assert(full.n == 2 + 4 && full.words[1] == cursor && full.words[2] == (1 | 2u << 8) && full.words[3] == 0x41 &&
           full.words[4] == 0x30 && full.words[5] == 0x41 && !full.left);
    memcpy(holder + OWN_SNAP_AIM_LISTS_AT, &none, 8);
    own_snap_aim_lists_put(holder, &full);
    own_snap_aim_lists_of(holder, &mine);
    assert(mine.n == full.n && !memcmp(mine.words, full.words, full.n * 8) && test_aim.listed == OWN_SNAP_AIM_MODES);
    memcpy(&lists, holder + OWN_SNAP_AIM_LISTS_AT, 8);
    assert(lists && !memcmp(lists, &test_aim_ship, 8)); /* whose they are */
    own_snap_aim_lists_put(holder, &full);
    assert(test_aim.listed == OWN_SNAP_AIM_MODES && own_snap_aims_lists == was[5] + 1);
    own_snap_aim_lists_put(holder, &empty);
    assert(!memcmp(holder + OWN_SNAP_AIM_LISTS_AT, &none, 8) && test_aim.freed == 1 &&
           test_aim.listed == 2 * OWN_SNAP_AIM_MODES);
    /* One before all others that is not among the names, as from a list cut short, is none: X4 would not count it. */
    own_snap_aim cut = full;
    cut.words[2] = 1 | 1u << 8;
    cut.n--;
    own_snap_aim_lists_put(holder, &cut);
    memcpy(&lists, holder + OWN_SNAP_AIM_LISTS_AT, 8);
    assert(lists && !memcmp(lists + OWN_SNAP_AIM_FIRST + 8 * 1, &none, 8));
    own_snap_aim_lists_of(holder, &mine);
    assert(mine.n == cut.n && !mine.words[3] && mine.words[4] == 0x30);
    own_snap_aim_lists_put(holder, &full);
    memcpy(&lists, holder + OWN_SNAP_AIM_LISTS_AT, 8);
    assert(!memcmp(lists + OWN_SNAP_AIM_FIRST + 8 * 1, &gun, 8));
    /* THE FAULT (row 584): a missile of its owner's alone stays in such a list. It goes, and what else is in there stays. */
    assert(!own_snap_aim_lists_clear(holder) && !own_snap_aim_lists_clear(NULL));
    const uintptr_t missile = (uintptr_t)X4P(X4_RVA_MISSILE_VTABLE);
    const unsigned listed = test_aim.listed;
    uintptr_t no_missile = 0;
    memcpy(&no_missile, zone, 8);
    memcpy(zone, &missile, 8);
    assert(own_snap_aim_lists_clear(holder) == 1 && test_aim.listed == listed + 1);
    assert(!own_snap_aim_lists_clear(holder) && test_aim.listed == listed + 1);
    memcpy(zone, &no_missile, 8);
    own_snap_aim_lists_of(holder, &mine);
    assert(mine.n == 2 + 3 && mine.words[2] == (1 | 1u << 8) && mine.words[3] == 0x41 && mine.words[4] == 0x41);
    /* the last one: an empty list, and nobody before all others */
    memcpy(&no_missile, gun, 8);
    memcpy(gun, &missile, 8);
    assert(own_snap_aim_lists_clear(holder) == 1);
    memcpy(gun, &no_missile, 8);
    own_snap_aim_lists_of(holder, &mine);
    assert(mine.n == 2 && !memcmp(lists + OWN_SNAP_AIM_FIRST + 8 * 1, &none, 8));
    own_snap_aim_lists_put(holder, &full);
    own_snap_aim_lists_put(holder, &empty);
    assert(join_world_find == finds);

    /* 9. Switched off: nothing of it is told, summed or taken in. */
    test_aim_controller(owners, 0, ship, 100.5);
    controller = owners;
    memcpy(gun + OWN_SNAP_AIM_CONTROLLER, &controller, 8);
    own_snap_aims_want = 0;
    assert(own_snap_drives_tell(&t, NULL, 3, OWN_SNAP_GUNS, again) == 1 && !again[0].ramp && !(again[0].on >> 9) &&
           !own_snap_aims_tell(&t, NULL, 0, NULL, 0));
    const unsigned made = test_aim.made, stopped = test_aim.stopped;
    test_aim_take(told, n);
    test_aim_take(quiet, 1);
    assert(test_aim.made == made && test_aim.stopped == stopped);

    test_folds_of(gun);
    memcpy(gun, gun_was, sizeof(gun_was));
    for (unsigned i = 0; i < 9; i++) {
        memcpy(test_osw[i].o + JOIN_REF_COUNT, &counts[i], 8);
    }
    own_snap_aims_want = -1;
    own_snap_aim_x4 = x4;
    own_snap_drive_class = klass;
    join_flight_alloc = alloc;
    own_snap_aims_told = was[0];
    own_snap_aims_given = was[1];
    own_snap_aims_cleared = was[2];
    own_snap_aims_lost = was[3];
    own_snap_aims_left = was[4];
    own_snap_aims_lists = was[5];
    own_snap_aims_stiff = stiff;
    memset(&own_snap_dr, 0, sizeof(own_snap_dr));
}
