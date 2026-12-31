/* Pickup state tests (determinism/flight/solver_init/pickup_state.h).
 * Synthetic: two clients see the same drone pick up the same piece; each drew the drone at another time. X4 as
 * it was: a path job gets two answers, and the count says so. With the cure: the same bytes, whoever asked
 * before; no question writes; the picture's thread keeps the drawn place; a piece whose drone is gone stays
 * where its stop ends, stored once. Native image (X4.exe mapped): the slot and the pins. */
static unsigned char tpk_piece[0x100], tpk_drone[0x300], tpk_zone[0x100], tpk_controller[0x40];
static void *tpk_vtable[8];
static int tpk_drone_lives, tpk_walks, tpk_lives;
static float tpk_drawn_x, tpk_live_x;
static void *tpk_loop; /* the controller of a drone that is itself picked up */
static void *tpk_find(void *field) {
    uint64_t id;
    memcpy(&id, field, 8);
    return id == 7 && tpk_drone_lives ? tpk_drone : id == 9 ? tpk_piece : NULL;
}
static void tpk_live(void *self, float *pose, double time, void *space, uint8_t flag) {
    assert(self == tpk_drone && !space && !flag);
    (void)time;
    ++tpk_lives;
    if (tpk_loop) {
        float out[16];
        (void)pickup_answer(tpk_loop, out, time, 1, PATH_THREAD_MOVEWORKER, 0);
    }
    pose[0] += tpk_live_x;
}
static void *tpk_drawn(void *self, float *pose, void *space, uint64_t flag) {
    assert(!space && !flag);
    pose[0] += self == tpk_drone ? tpk_drawn_x : 5000.0f;
    return pose;
}
static void tpk_walk(float *pose, void *speed, void **from, void **to) {
    assert(!speed && *from == tpk_drone && *to == tpk_zone);
    ++tpk_walks;
    pose[0] += tpk_live_x;
}
static void tpk_blend(float *out, const float *from, const float *to, float a, float b) {
    assert(a == b);
    for (unsigned k = 0; k < 16; k++) {
        out[k] = from[k] + (to[k] - from[k]) * a;
    }
}
static uintptr_t tpk_ship_pose(void *self, float *out, double time, uint8_t set) {
    (void)self, (void)out, (void)time, (void)set;
    return 0;
}
/* X4's getter as it is, along x and with a turn in out[4]: it stores the stop's last answer (+0xf0) and, with
 * the drone gone, the drawn place. */
static uintptr_t tpk_pose(void *self, float *out, double time, uint8_t set) {
    unsigned char *c = self;
    float made[16];
    uint64_t id;
    memcpy(&id, c + PICKUP_SHIP, 8);
    memcpy(made, c + PICKUP_START, sizeof(made));
    const pickup_times_t t = pickup_times(c);
    void *ship = id ? tpk_find(c + PICKUP_SHIP) : NULL;
    if (id && !ship) {
        memset(c + PICKUP_SHIP, 0, 8);
        memset(made, 0, sizeof(made));
        (void)tpk_drawn(tow_at(c, PICKUP_THING), made, NULL, 0);
        memcpy(c + PICKUP_START, made, sizeof(made));
    } else if (id && pickup_glides(&t, time)) {
        float to[16], from[16];
        memcpy(to, c + PICKUP_BESIDE, sizeof(to));
        memcpy(from, c + 0xf0, sizeof(from));
        c[0x138] = 1;
        (void)tpk_drawn(ship, to, NULL, 0);
        tpk_blend(made, from, to, pickup_part(&t, time), pickup_part(&t, time));
    } else if (id) {
        made[4] += time > t.since ? (float)(time - t.since) : 0.0f;
        if (!c[0x138]) {
            memcpy(c + 0xf0, made, sizeof(made));
        }
    }
    for (unsigned k = 0; k < 16; k++) {
        out[k] = set ? made[k] : out[k] + made[k];
    }
    return 21;
}
static void tpk_make(void *self) {
    const double since = 100.0;
    const float seconds = 2.0f, start = 40.0f, beside = 15.0f;
    const uint64_t drone = 7;
    void *const piece = tpk_piece;
    memset(self, 0, PICKUP_BYTES);
    memcpy((unsigned char *)self + PICKUP_SINCE, &since, 8);
    memcpy((unsigned char *)self + PICKUP_GLIDE, &seconds, 4);
    memcpy((unsigned char *)self + PICKUP_STOP, &seconds, 4);
    memcpy((unsigned char *)self + PICKUP_START, &start, 4);
    memcpy((unsigned char *)self + PICKUP_BESIDE, &beside, 4);
    memcpy((unsigned char *)self + PICKUP_SHIP, &drone, 8);
    memcpy((unsigned char *)self + PICKUP_THING, &piece, 8);
}
static void tpk_world(void) {
    const uint64_t piece = 9;
    void *const vtable = tpk_vtable, *const controller = tpk_controller, *const zone = tpk_zone;
    tpk_vtable[PICKUP_SLOT / 8] = (void *)tpk_ship_pose;
    memcpy(tpk_controller, &vtable, 8);
    memcpy(tpk_drone + PICKUP_CONTROLLER, &controller, 8);
    memcpy(tpk_drone + TOW_PARENT, &zone, 8);
    memcpy(tpk_piece + X4_OFF_COMPONENT_RUNTIME_ID, &piece, 8);
    pickup_x4.pose = tpk_pose;
    pickup_x4.find = tpk_find;
    pickup_x4.live = tpk_live;
    pickup_x4.drawn = tpk_drawn;
    pickup_x4.walk = tpk_walk;
    pickup_x4.blend = tpk_blend;
    pickup_x4.ship_pose = (uintptr_t)tpk_ship_pose;
    tpk_drone_lives = 1;
    tpk_live_x = 200.0f;
}
static void tpk_reset(void) {
    pickup_asked = pickup_path = pickup_sum = pickup_apart = pickup_apart_mm = pickup_gone = pickup_failed = 0;
    pickup_other = 0;
    tpk_walks = tpk_lives = 0;
}
static void test_pickup_state(void) {
    _Alignas(16) unsigned char client[2][PICKUP_BYTES], kept[PICKUP_BYTES];
    float out[2][16], ignored[16];
    LONG64 sums[2];
    tpk_world();
    for (pickup_on = 0; pickup_on < 2; pickup_on++) {
        for (unsigned c = 0; c < 2; c++) {
            tpk_reset();
            tpk_make(client[c]);
            memcpy(kept, client[c], PICKUP_BYTES);
            tpk_drawn_x = 200.0f - 3.0f * (float)c; /* the second client's picture is older */
            /* The pictures ask during the stop, each at a time of its own; then a path job in the glide. */
            (void)pickup_answer(client[c], ignored, 101.0 + 0.5 * c, 1, PATH_THREAD_MAIN, 0);
            assert(pickup_answer(client[c], out[c], 103.0, 1, PATH_THREAD_PASS, 1) == 21);
            assert(pickup_asked == 2 && pickup_path == 1 && pickup_apart == c && !pickup_failed);
            assert(pickup_apart_mm == 3000 * (LONG64)c && tpk_walks == 1);
            assert((memcmp(kept, client[c], PICKUP_BYTES) == 0) == pickup_on);
            sums[c] = pickup_sum;
        }
        assert((memcmp(out[0], out[1], sizeof(out[0])) == 0) == pickup_on && (sums[0] == sums[1]) == pickup_on);
    }
    pickup_on = 1;
    /* Halfway: from the stop's end (its turn 2.0) to 15 beside the drone's own place. */
    assert(out[1][0] == 40.0f + (215.0f - 40.0f) * 0.5f && out[1][4] == 1.0f);
    /* The glide's end and after; X4's own frame for an answer that is added to `out`. An asker that is neither the
     * game's nor the picture's nor a path job gets the drawn place, as in X4, and is counted. */
    memset(ignored, 0, sizeof(ignored));
    ignored[0] = 1.0f;
    (void)pickup_answer(client[0], ignored, 200.0, 0, PATH_THREAD_OTHER, 0);
    assert(ignored[0] == 213.0f && pickup_path == 1 && pickup_other == 1 && tpk_walks == 1);
    /* The game's own thread asks the live place, the picture's the drawn one, no autopilot the live one. */
    tpk_reset();
    tpk_drawn_x = 190.0f;
    (void)pickup_answer(client[0], ignored, 200.0, 1, PATH_THREAD_MOVEWORKER, 0);
    assert(ignored[0] == 215.0f && tpk_lives == 1 && !tpk_walks);
    (void)pickup_answer(client[0], ignored, 200.0, 1, PATH_THREAD_MAIN, 0);
    assert(ignored[0] == 205.0f && tpk_lives == 1 && !tpk_walks && !pickup_other);
    memset(tpk_drone + PICKUP_CONTROLLER, 0, 8);
    (void)pickup_answer(client[0], ignored, 200.0, 1, PATH_THREAD_PASS, 1);
    assert(ignored[0] == 215.0f && tpk_lives == 2 && !tpk_walks);
    /* Before it began and during the stop: X4's own answer, and nothing is asked of the drone. */
    (void)pickup_answer(client[0], ignored, 99.0, 1, PATH_THREAD_PASS, 1);
    assert(ignored[0] == 40.0f && ignored[4] == 0.0f);
    (void)pickup_answer(client[0], ignored, 101.0, 1, PATH_THREAD_PASS, 1);
    assert(ignored[0] == 40.0f && ignored[4] == 1.0f && tpk_lives == 2);
    /* A drone that is picked up by the same piece's drone: it ends. */
    tpk_loop = client[0];
    (void)pickup_answer(client[0], ignored, 200.0, 1, PATH_THREAD_MOVEWORKER, 0);
    assert(ignored[0] == 215.0f && !pickup_depth);
    tpk_loop = NULL;
    /* The drone is gone: each client asks at a time of its own, both store the stop's end, once. */
    tpk_drone_lives = 0;
    for (unsigned c = 0; c < 2; c++) {
        tpk_reset();
        tpk_make(client[c]);
        tpk_drawn_x = 200.0f - 3.0f * (float)c;
        (void)pickup_answer(client[c], out[c], 101.0 + 2.5 * c, 1, c ? PATH_THREAD_PASS : PATH_THREAD_MAIN, (int)c);
        (void)pickup_answer(client[c], out[c], 104.0, 1, PATH_THREAD_PASS, 1);
        assert(pickup_gone == 1 && pickup_asked == 1 && out[c][0] == 40.0f && out[c][4] == 2.0f);
    }
    assert(!memcmp(client[0], client[1], PICKUP_BYTES) && !memcmp(out[0], out[1], sizeof(out[0])));
    memset(&pickup_x4, 0, sizeof(pickup_x4));
    pickup_on = 0;
    tpk_reset();
    printf("pickup state: two clients that drew a drone at other times place what it picks up apart as X4 is and "
           "byte-equal with the cure; no question writes; a gone drone's piece stays where its stop ends\n");
}
static void test_pickup_state_native(void) {
    uint64_t at;
    memcpy(&at, X4P(PICKUP_VTABLE) + PICKUP_SLOT, 8);
    assert(at == 0x140000000ULL + (uint64_t)(X4P(PICKUP_POSE) - image));
    void *const rebased = X4P(PICKUP_POSE);
    memcpy(X4P(PICKUP_VTABLE) + PICKUP_SLOT, &rebased, 8);
    assert(pickup_pins_ok() && pickup_swap(X4P(PICKUP_POSE), (void *)pickup_pose_hook));
    assert(pickup_slot_state() == 1);
    pickup_hooked = 1;
    assert(pickup_owned());
    pickup_restore();
    assert(pickup_pins_ok() && !pickup_hooked && pickup_owned());
    memset(&pickup_x4, 0, sizeof(pickup_x4));
    printf("pickup state, X4's image: slot and pins hold, the slot swaps and comes back\n");
}
