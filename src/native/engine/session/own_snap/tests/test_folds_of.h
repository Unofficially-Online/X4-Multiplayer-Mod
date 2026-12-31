/* A turret's animations and its flag (own_snap/folds_of.h). X4's step into a state is a stand-in that does what was read of it:
 * the state's stage alone in the list, from now on. THE RULE: whatever an animation played on this PC, behind a rest it
 * stands at the end of the state the turret's flag names, and once more changes nothing. Called by test_aims_of.h, whose gun is
 * a turret; included by test_own_snap_scope.h. */
#define TEST_FOLD_GOING 0xe61a21a4d5ebacf9ull /* "turret_deactivating" */
static struct {
    unsigned char seq[3][JOIN_ANIS_SEQ], stage[3][0x100], tmpl[0x40], unit[3][0x60];
    uint64_t state[4];       /* two that turrets have, one on the way, one of another kind of animation */
    uintptr_t states[4], lists[2][2], waits[1];
    unsigned entered;
} test_fold;
static double test_fold_now(void) {
    return 100.0;
}
static void test_fold_plays(unsigned at, unsigned state, unsigned first, unsigned many, double start) {
    unsigned char *const seq = test_fold.seq[at], *const unit = test_fold.unit[at];
    const uint64_t room = 4, count = many;
    const uintptr_t is = (uintptr_t)&test_fold.state[state];
    for (unsigned i = 0; i < many; i++) {
        const uintptr_t stage = (uintptr_t)test_fold.stage[(first + i) % 3];
        memcpy(seq + 0x10 + 8 * i, &stage, 8);
    }
    memcpy(seq + 0x08, &start, 8);
    memcpy(seq + 0x30, &room, 8);
    memcpy(seq + 0x38, &count, 8);
    memcpy(unit + 0x28, &is, 8);
}
static void test_fold_enter(unsigned char *owner, unsigned char *unit, unsigned char *state) {
    uint64_t key = 0;
    (void)owner;
    memcpy(&key, state, 8);
    for (unsigned at = 0; at < 3; at++) {
        if (unit == test_fold.unit[at]) {
            const unsigned is = key == OWN_SNAP_FOLD_OUT ? 0 : 1;
            test_fold_plays(at, is, is, 1, test_fold_now());
        }
    }
    test_fold.entered++;
}
/* The animation `at` stands at the end of the state `state`. */
static int test_fold_stands(unsigned at, unsigned state) {
    join_anis_rec own;
    double start = 0.0;
    assert(join_anis_read(test_fold.seq[at], &own));
    memcpy(&start, &own.start, 8);
    return own.state == test_fold.state[state] && !own.next && own.keys[own.stages - 1u] == test_fold.state[state] &&
           own_snap_fold_ends(test_fold.seq[at], start) <= test_fold_now();
}
/* What waits for the gun: one event, or none. */
static struct {
    uint64_t queue[6], node[6], event[3];
    unsigned removes;
} test_fold_waits;
static uint32_t test_fold_type(uint32_t vtable) {
    assert(vtable == OWN_SNAP_FOLDS_IN);
    return 0x86;
}
static void test_fold_remove(void *source, int type, double before) {
    assert(source && type == 0x86 && before < 0.0);
    test_fold_waits.queue[5] = 0;
    test_fold_waits.removes++;
}
static void test_fold_waits_put(uint32_t vtable) {
    const double due = 115.5;
    test_fold_waits.event[0] = (uintptr_t)X4P(vtable);
    memcpy(&test_fold_waits.node[4], &due, 8);
    test_fold_waits.node[5] = (uintptr_t)test_fold_waits.event;
    test_fold_waits.queue[4] = (uintptr_t)test_fold_waits.node;
    test_fold_waits.queue[5] = 1;
}
static void test_folds_of(unsigned char *gun) {
    const join_anis_set_fn set = join_anis_set;
    const float lengths[3] = {0.25f, 0.5f, 2.0f};
    const uintptr_t none[2] = {0, 0};
    unsigned char kept[JOIN_ANIS_SEQ];
    uintptr_t container[2] = {(uintptr_t)test_fold.seq[0], (uintptr_t)(test_fold.seq[0] + sizeof(test_fold.seq))};
    const uintptr_t at = (uintptr_t)container;
    uintptr_t word;
    join_anis_set = test_fold_enter;
    own_snap_fold_now = test_fold_now;
    memset(&test_fold, 0, sizeof(test_fold));
    test_fold.state[0] = OWN_SNAP_FOLD_OUT;
    test_fold.state[1] = OWN_SNAP_FOLD_IN;
    test_fold.state[2] = TEST_FOLD_GOING;
    test_fold.state[3] = 0x77;
    for (unsigned i = 0; i < 4; i++) {
        test_fold.states[i] = (uintptr_t)&test_fold.state[i];
    }
    test_fold.lists[0][0] = (uintptr_t)&test_fold.states[0];
    test_fold.lists[0][1] = test_fold.lists[1][0] = (uintptr_t)&test_fold.states[3];
    test_fold.lists[1][1] = (uintptr_t)(&test_fold.states[3] + 1);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(test_fold.stage[i], &test_fold.state[i], 8);
        memcpy(test_fold.stage[i] + OWN_SNAP_FOLD_STAGE_LENGTH, &lengths[i], 4);
    }
    word = (uintptr_t)test_fold.stage[0];
    memcpy(test_fold.tmpl + 0x28, &word, 8);
    word += sizeof(test_fold.stage);
    memcpy(test_fold.tmpl + 0x30, &word, 8);
    for (unsigned i = 0; i < 3; i++) {
        const uintptr_t vtable = (uintptr_t)X4P(JOIN_ANIS_UNIT_VT), seq = (uintptr_t)test_fold.seq[i],
                        unit = (uintptr_t)test_fold.unit[i], tmpl = (uintptr_t)test_fold.tmpl,
                        list = (uintptr_t)test_fold.lists[i == 2];
        memcpy(test_fold.unit[i], &vtable, 8);
        memcpy(test_fold.unit[i] + 8, &seq, 8);
        memcpy(test_fold.unit[i] + 0x38, &list, 8);
        memcpy(test_fold.seq[i] + 0x48, &tmpl, 8);
        memcpy(test_fold.seq[i] + 0x50, &unit, 8);
        test_fold.seq[i][0x88] = 1;
        test_fold_plays(i, i == 2 ? 3 : 0, 0, 1, 50.0); /* out, long ago; the third is another kind */
    }
    memcpy(kept, test_fold.seq[2], sizeof(kept));

    /* 1. gate42-peek, step 1,801: the owner's turret folded in, and its flag was told and written down here. The animation still shows
     * it out; the joints' rest alone leaves it so. Then it shows it folded in, and once more changes nothing. */
    own_snap_drive_rec r;
    gun[OWN_SNAP_TURRET_DEPLOYED] = 1;
    assert(own_snap_drive_of(0x41, gun, &r) == OWN_SNAP_GUNS && (r.on & OWN_SNAP_GUN_DEPLOYED));
    r.on &= ~OWN_SNAP_GUN_DEPLOYED;
    own_snap_gun_put(gun, &r);
    assert(!gun[OWN_SNAP_TURRET_DEPLOYED]);
    assert(!(own_snap_gun_rests(gun) & (OWN_SNAP_GUN_FOLD | OWN_SNAP_GUN_FOLD_LEFT))); /* far from this PC's player: it has none */
    memcpy(gun + JOIN_ANIS_CONTAINER, &at, 8);
    (void)own_snap_gun_settles(gun);
    assert(test_fold_stands(0, 0) && test_fold_stands(1, 0));
    assert((own_snap_gun_rests(gun) & (OWN_SNAP_GUN_FOLD | OWN_SNAP_GUN_FOLD_LEFT)) == OWN_SNAP_GUN_FOLD);
    assert(test_fold_stands(0, 1) && test_fold_stands(1, 1) && test_fold.entered == 2);
    assert(!own_snap_gun_rests(gun) && test_fold.entered == 2);

    /* 2. On the owner's PC it is still on its way in: there at once. One that came there by itself is let be. */
    test_fold_plays(0, 1, 2, 1, 99.0);
    word = (uintptr_t)test_fold.stage[1];
    memcpy(test_fold.seq[0] + 0x18, &word, 8);
    word = 2;
    memcpy(test_fold.seq[0] + 0x38, &word, 8);
    assert(!test_fold_stands(0, 1) && own_snap_gun_rests(gun) == OWN_SNAP_GUN_FOLD);
    assert(test_fold_stands(0, 1) && test_fold.entered == 3);
    test_fold_plays(1, 1, 2, 1, 97.5);
    word = (uintptr_t)test_fold.stage[1];
    memcpy(test_fold.seq[1] + 0x18, &word, 8);
    word = 2;
    memcpy(test_fold.seq[1] + 0x38, &word, 8);
    assert(test_fold_stands(1, 1) && !own_snap_gun_rests(gun) && test_fold.entered == 3);

    /* 3. Out again, but something waits for one of the two: that one is let be, and counted. */
    gun[OWN_SNAP_TURRET_DEPLOYED] = 1;
    uintptr_t waits[2] = {(uintptr_t)test_fold.waits, (uintptr_t)(test_fold.waits + 1)};
    memcpy(test_fold.unit[1] + 0x40, waits, sizeof(waits));
    assert(own_snap_gun_rests(gun) == (OWN_SNAP_GUN_FOLD | OWN_SNAP_GUN_FOLD_LEFT));
    assert(test_fold_stands(0, 0) && test_fold_stands(1, 1) && test_fold.entered == 4);
    memcpy(test_fold.unit[1] + 0x40, none, sizeof(none));
    assert(own_snap_gun_rests(gun) == OWN_SNAP_GUN_FOLD && test_fold_stands(1, 0) && !own_snap_gun_rests(gun));

    /* 4. join70-three, steps 1,674 to 1,836: the gun was to fold in on this PC once it had turned home, and its owner told meanwhile
     * that it is out. Its animation is out still, so there is nothing to put; but what waits would fold it in behind the opening. */
    uint32_t (*const type)(uint32_t) = join_evqt_type;
    void (*const removes)(void *, int, double) = join_evqt_remove;
    const uintptr_t queue = (uintptr_t)test_fold_waits.queue;
    uint64_t had;
    join_evqt_type = test_fold_type;
    join_evqt_remove = test_fold_remove;
    memcpy(&had, gun + 0x20, 8);
    memcpy(gun + 0x20, &queue, 8);
    test_fold_waits_put(OWN_SNAP_FOLDS_IN);
    assert(own_snap_gun_rests(gun) == OWN_SNAP_GUN_CALLED_OFF && test_fold_waits.removes == 1);
    assert(test_fold_stands(0, 0) && test_fold_stands(1, 0) && !own_snap_gun_rests(gun) && test_fold_waits.removes == 1);
    /* So with a gun far from this PC's player, which has no animation. */
    memset(gun + JOIN_ANIS_CONTAINER, 0, 8);
    test_fold_waits_put(OWN_SNAP_FOLDS_IN);
    assert(own_snap_gun_rests(gun) == OWN_SNAP_GUN_CALLED_OFF && test_fold_waits.removes == 2);
    memcpy(gun + JOIN_ANIS_CONTAINER, &at, 8);
    /* One that is to be in goes on as X4 has it, and so does what else waits for a gun. */
    test_fold_waits_put(OWN_SNAP_COOLED);
    assert(!own_snap_gun_rests(gun) && test_fold_waits.queue[5] == 1);
    gun[OWN_SNAP_TURRET_DEPLOYED] = 0;
    test_fold_waits_put(OWN_SNAP_FOLDS_IN);
    assert(own_snap_gun_rests(gun) == OWN_SNAP_GUN_FOLD && test_fold_waits.queue[5] == 1 && test_fold_waits.removes == 2);
    memcpy(gun + 0x20, &had, 8);
    gun[OWN_SNAP_TURRET_DEPLOYED] = 1;
    join_evqt_type = type;
    join_evqt_remove = removes;

    /* The animation of another kind was never touched. */
    assert(!memcmp(kept, test_fold.seq[2], sizeof(kept)));
    memset(gun + JOIN_ANIS_CONTAINER, 0, 8);
    own_snap_fold_now = own_snap_fold_now_x4;
    join_anis_set = set;
}
