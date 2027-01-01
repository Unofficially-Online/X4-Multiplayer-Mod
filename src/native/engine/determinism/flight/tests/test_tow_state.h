/* Tow state tests (determinism/flight/solver_init/tow_state.h).
 * Synthetic: two clients fly the same load; one is asked for its place and speed at other times. X4 as it was:
 * their states part when the tug comes to attention 7. With the cure: the same bytes, the tug's state of that
 * step with that step's clock, and nothing is set at the later steps. Also the change of space and the box.
 * The tug answers each client with another spin, as one does that has just changed space: the load has none.
 * A gate or highway of X4's own: loads that hung on their tugs with other spins from before (ttow_is_put).
 * Native image (X4.exe mapped): the six slots and pins; X4's own two getters on a stand-in tug give, bit for
 * bit, the state ours makes of it, in a zone and on a highway. */
static void *ttow_vtable[0x1d10 / 8];
static unsigned char ttow_tug[0x400], ttow_zone[0x400], ttow_load[0x100], ttow_space[0x100], ttow_tls[0x1000];
static int ttow_highway, ttow_steps;
static double ttow_step_time; /* the time the hook handed X4's step */
static float ttow_left_over;  /* a spin the tug's controller kept, each client's own */
static const void *ttow_seen_space;
static char ttow_is_active(void *self, int32_t attention, uint8_t published) {
    (void)self;
    return !published && attention >= 7;
}
static char ttow_is_class(void *self, int id) {
    return self == (void *)ttow_zone && id == TOW_CLASS_ZONE;
}
static void ttow_zone_pose(void *self, float *pose) {
    (void)self;
    pose[1] += ttow_highway ? 3.25f : 0.0f;
}
static void ttow_zone_speed(void *self, float *speed, float *pose) {
    (void)self;
    speed[2] += ttow_highway ? pose[1] * 0.5f : 0.0f;
}
static char ttow_is_highway(void *self) {
    (void)self;
    return (char)ttow_highway;
}
static void *ttow_get_tug(void *field) {
    uint64_t id;
    memcpy(&id, field, 8);
    return id ? ttow_tug : NULL;
}
/* A tug that turns while it flies: another place, turn and spin at every time. */
static void ttow_transform(void *self, float *pose, double time, void *space, uint8_t published) {
    const float t = (float)(time - 100.0), c = 1.0f - t * t * 0.125f, s = t * 0.5f;
    assert(self == ttow_tug && !published);
    ttow_seen_space = space;
    const float made[16] = {t * 551.0f, t * 31.5f, -t * 7.25f, 0, c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0};
    memcpy(pose, made, sizeof(made));
}
static void ttow_velocity(void *self, float *speed, double time, void *space, uint8_t a, uint8_t b, void *c) {
    const float t = (float)(time - 100.0);
    assert(self == ttow_tug && space == ttow_seen_space && !a && b == 1 && !c);
    const float kept = 0.0625f + ttow_left_over;
    const float made[8] = {551.0f + t, 31.5f, -7.25f, 0, 0.1f + t, 0.61f - t * 0.25f, kept, 0};
    memcpy(speed, made, sizeof(made));
}
/* X4's getters as they are: with the tug below attention 7 the answer goes into the controller. */
static uintptr_t ttow_pose(void *self, float *out, double time, uint8_t set) {
    unsigned char keep[8];
    assert(set == 1);
    if (!tow_active(ttow_tug)) {
        memcpy(keep, (unsigned char *)self + TOW_CLOCK, 8);
        unsigned char speed[TOW_SPEED_BYTES];
        memcpy(speed, (unsigned char *)self + TOW_SPEED, TOW_SPEED_BYTES);
        tow_from_tug(self, ttow_tug, time, ttow_space);
        memcpy((unsigned char *)self + TOW_SPEED, speed, TOW_SPEED_BYTES);
        memcpy((unsigned char *)self + TOW_CLOCK, keep, 8);
    }
    memcpy(out, (unsigned char *)self + TOW_POSE, TOW_POSE_BYTES);
    return 11;
}
static uintptr_t ttow_speed(void *self, float *out, double time, uint8_t set, uint64_t more) {
    assert(set == 1);
    (void)more;
    if (!tow_active(ttow_tug)) {
        unsigned char copy[TOW_BYTES];
        memcpy(copy, self, TOW_BYTES);
        tow_from_tug(copy, ttow_tug, time, ttow_space);
        memcpy((unsigned char *)self + TOW_SPEED, copy + TOW_SPEED, TOW_SPEED_BYTES);
    }
    memcpy(out, (unsigned char *)self + TOW_SPEED, TOW_SPEED_BYTES);
    return 12;
}
static double ttow_box(void *self, const void *box, double time) {
    double clock;
    assert(box == ttow_zone);
    memcpy(&clock, (unsigned char *)self + TOW_CLOCK, 8);
    return time > -0.9999 ? time - clock : clock;
}
/* The step: the spin turns the load on, the clock takes the step's time. */
static uintptr_t ttow_step(void *self, double time) {
    ++ttow_steps;
    ttow_step_time = time;
    if (tow_active(ttow_tug)) {
        float pose[16], speed[8];
        memcpy(pose, (unsigned char *)self + TOW_POSE, TOW_POSE_BYTES);
        memcpy(speed, (unsigned char *)self + TOW_SPEED, TOW_SPEED_BYTES);
        for (unsigned k = 0; k < 3; k++) {
            pose[4 + k] += speed[4 + k] * 0.05f;
        }
        memcpy((unsigned char *)self + TOW_POSE, pose, TOW_POSE_BYTES);
        memcpy((unsigned char *)self + TOW_CLOCK, ttow_tls + TOW_TLS_TIME, 8);
    }
    return 13;
}
static uintptr_t ttow_change(void *self, void *from, void *to) {
    (void)self;
    assert(from == ttow_zone && to == ttow_space);
    return 14;
}
static void ttow_make(void *self) {
    const double clock = 90.0;
    const float rope = 250.0f, span = 1.0f;
    const uint64_t id = 7;
    void *const load = ttow_load;
    memset(self, 0, TOW_BYTES);
    memcpy((unsigned char *)self + TOW_CLOCK, &clock, 8);
    memcpy((unsigned char *)self + TOW_LOAD, &load, 8);
    memcpy((unsigned char *)self + TOW_TUG, &id, 8);
    memcpy((unsigned char *)self + TOW_ROPE, &rope, 4);
    memcpy((unsigned char *)self + TOW_ROPE + 4, &span, 4);
}
static void ttow_world(void) {
    void *const vtable = ttow_vtable, *const zone = ttow_zone, *const space = ttow_space;
    memset(ttow_tug, 0, sizeof(ttow_tug));
    memset(ttow_zone, 0, sizeof(ttow_zone));
    memset(ttow_load, 0, sizeof(ttow_load));
    ttow_vtable[TOW_ACTIVE_SLOT / 8] = (void *)ttow_is_active;
    ttow_vtable[TOW_CLASS_SLOT / 8] = (void *)ttow_is_class;
    ttow_vtable[TOW_ZONE_POSE_SLOT / 8] = (void *)ttow_zone_pose;
    ttow_vtable[TOW_ZONE_SPEED_SLOT / 8] = (void *)ttow_zone_speed;
    ttow_vtable[TOW_ZONE_HIGHWAY_SLOT / 8] = (void *)ttow_is_highway;
    memcpy(ttow_tug, &vtable, 8);
    memcpy(ttow_zone, &vtable, 8);
    memcpy(ttow_space, &vtable, 8); /* a place, no zone: the witness of row 523 asks it (tow_tell) */
    memcpy(ttow_tug + TOW_PARENT, &zone, 8);
    memcpy(ttow_load + TOW_PARENT, &space, 8);
}
static int ttow_is_still(const unsigned char *self) {
    static const unsigned char none[TOW_SPIN_BYTES];
    return !memcmp(self + TOW_SPIN, none, sizeof(none));
}
static void ttow_attention(int32_t level) {
    memcpy(ttow_tug + TOW_ATTENTION, &level, 4);
}
static void ttow_at_time(double now) {
    memcpy(ttow_tls + TOW_TLS_PREVIOUS, ttow_tls + TOW_TLS_TIME, 8);
    tow_note(*(double *)(ttow_tls + TOW_TLS_TIME)); /* the gate's tick between the two steps */
    memcpy(ttow_tls + TOW_TLS_TIME, &now, 8);
}
/* The time X4 hands a step: the thread's own. */
#define TTOW_NOW (*(double *)(ttow_tls + TOW_TLS_TIME))
/* `call` with X4's thread block in place of this program's (no assert, print or thread-local inside). */
#define TTOW_RUN(call)                                                                                       \
    do {                                                                                                     \
        void **ttow_slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58), *ttow_own = ttow_slots[0];  \
        ttow_slots[0] = ttow_tls;                                                                            \
        call;                                                                                                \
        ttow_slots[0] = ttow_own;                                                                            \
    } while (0)
/* The tug is at attention 7 and the load has not flown yet (or, below attention 5, never will): it is asked in
 * the steps after, and its place is behind the tug at the time asked, not where its last step left it. */
static void ttow_early_questions(unsigned char *self) {
    _Alignas(16) unsigned char kept[TOW_BYTES], tug[TOW_BYTES];
    float out[16], speed[8];
    double left = 0;
    const void *const space = ttow_space;
    memcpy(ttow_load + TOW_PARENT, &space, 8);
    ttow_at_time(100.45);
    TTOW_RUN((void)tow_step_hook(self, TTOW_NOW)); /* flown at 100.45 */
    ttow_at_time(100.50); /* a step without the load */
    ttow_at_time(100.55);
    tow_asked = tow_early = tow_boxes = 0;
    memcpy(kept, self, TOW_BYTES);
    TTOW_RUN((void)tow_pose_hook(self, out, 100.52, 1));
    TTOW_RUN((void)tow_speed_hook(self, speed, 100.52, 1, 0));
    TTOW_RUN(left = tow_box_hook(self, ttow_zone, 100.52));
    memcpy(tug, self, TOW_BYTES);
    tow_from_tug(tug, ttow_tug, 100.52, ttow_space);
    assert(!memcmp(out, tug + TOW_POSE, TOW_POSE_BYTES) && !memcmp(speed, tug + TOW_SPEED, TOW_SPEED_BYTES));
    assert(left == 0.0 && tow_early == 2 && tow_boxes == 1 && !memcmp(kept, self, TOW_BYTES));
    /* It flies: from now on its own state answers, in this step and before the next one's. */
    TTOW_RUN((void)tow_step_hook(self, TTOW_NOW));
    memcpy(kept, self, TOW_BYTES);
    TTOW_RUN((void)tow_pose_hook(self, out, 100.57, 1));
    assert(!memcmp(out, kept + TOW_POSE, TOW_POSE_BYTES) && tow_early == 2);
    ttow_at_time(100.60);
    TTOW_RUN((void)tow_pose_hook(self, out, 100.57, 1));
    assert(!memcmp(out, kept + TOW_POSE, TOW_POSE_BYTES) && tow_early == 2);
    tow_clock = 0;
    TTOW_RUN((void)tow_step_hook(self, TTOW_NOW)); /* the time kept is the step's previous one */
    assert(!tow_clock);
    /* The first step after a load: this thread's previous time is the old world's, another on every client. Only
     * the time of the loaded world counts: its load, flown in the saved step, flies on. */
    const LONG64 starts = tow_starts;
    for (unsigned c = 0; c < 2; c++) {
        const double saved = 50.0, old_world = c ? 12.0 : 100.60;
        memcpy(self + TOW_CLOCK, &saved, 8);
        memcpy(ttow_tls + TOW_TLS_TIME, &old_world, 8);
        ttow_at_time(50.05);
        tow_note(saved);
        TTOW_RUN((void)tow_step_hook(self, TTOW_NOW));
        assert(tow_starts == starts);
    }
    ttow_at_time(100.45);
}
/* THE FAULT of s5-0562-13-walk: at the first client the load flew on for some steps, at the second one it was put on
 * the rope in the very crossing of its tug. X4 sets its place there with this moment's clock (0x4700c0), so each flew
 * on with a turn, speed and spin of its own. When every PC delivers the crossing (`is_told`), it begins from the tug. */
static void ttow_crosses(int is_told) {
    _Alignas(16) unsigned char client[2][TOW_BYTES];
    float out[16];
    const LONG64 starts = tow_starts;
    for (unsigned c = 0; c < 2; c++) {
        ttow_make(client[c]);
        ttow_at_time(100.40);
        ttow_attention(c ? 6 : 7);
        TTOW_RUN((void)tow_step_hook(client[c], TTOW_NOW));
        ttow_at_time(100.45);
        TTOW_RUN((void)tow_step_hook(client[c], TTOW_NOW)); /* the first one's flies on, the other hangs there */
        const float turn = c ? 0.25f : 0.5f;
        memcpy(client[c] + TOW_SPIN, &turn, 4);
        const float aside = c ? 0.0f : 3.0f; /* it swings 3 m aside where it flies */
        ((float *)(client[c] + TOW_POSE))[0] += aside;
#ifndef X4_RUST_BRIDGE
        test_tow_jump = 0.0f;
#endif
        const int32_t before = is_told ? tow_begins_anew(client[c]) : -1;
        assert(before == (is_told ? (int32_t)!c : -1));
#ifndef X4_RUST_BRIDGE
        assert(!is_told || c || (test_tow_jump > 2.0f && test_tow_jump < 4.0f)); /* what a player would see */
        assert(!is_told || !c || test_tow_jump == 0.0f);
#endif
        TTOW_RUN((void)tow_pose_hook(client[c], out, 100.45, 1));
        ttow_attention(7); /* X4 puts it into the other sector */
        memcpy(client[c] + TOW_POSE, out, TOW_POSE_BYTES);
        memcpy(client[c] + TOW_CLOCK, ttow_tls + TOW_TLS_TIME, 8);
        assert(!is_told || (tow_begins_anew(client[c]) == 1 && tow_begins_anew(client[c]) == 0));
        ttow_at_time(100.50);
        TTOW_RUN((void)tow_step_hook(client[c], TTOW_NOW));
    }
    assert((memcmp(client[0], client[1], TOW_BYTES) == 0) == is_told);
    assert(tow_starts == starts + 1 + 2 * is_told);
    if (is_told) {
        memset(client[0] + TOW_TUG, 0, 8);
        assert(tow_begins_anew(client[0]) == -1); /* the rope is gone */
        ttow_make(client[0]);
        tow_on = 0;
        assert(tow_begins_anew(client[0]) == -1);
        tow_on = 1;
        ttow_make(client[1]);
        assert(!memcmp(client[0], client[1], TOW_BYTES)); /* X4 as it was: nothing is written */
    }
    ttow_attention(6);
}
/* X4 takes a place: it writes that and the clock (0x4700c0). */
static uintptr_t ttow_place(void *place, const float *pose, double time) {
    memcpy((unsigned char *)place - TOW_PLACE + TOW_POSE, pose, TOW_POSE_BYTES);
    memcpy((unsigned char *)place - TOW_PLACE + TOW_CLOCK, &time, 8);
    return 15;
}
static uintptr_t ttow_place_moved(void *place, const float *pose, double time) {
    return place && pose && time > 0.0 ? 16 : 0;
}
/* THE FAULT of ring12-0582 (step 9,757): a tug far from every player comes onto a highway, and X4 puts its load there with
 * this moment's clock. The load had flown last on one PC long before the other, so each kept a spin of its own, and flew on
 * with it. With `rule` 2 it begins from the tug; 1 is without that. */
static void ttow_is_put(int rule) {
    _Alignas(16) unsigned char client[2][TOW_BYTES];
    const float there[16] = {40.0f, 0, -9.0f, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    const LONG64 starts = tow_starts;
    uintptr_t answer = 0;
#ifndef X4_RUST_BRIDGE
    test_tow_put = test_tow_put_spin = 0;
#endif
    tow_on = rule;
    for (unsigned c = 0; c < 2; c++) {
        const float spin[3] = {c ? 2.96f : 1.97f, -0.5f, c ? -2.45f : -2.28f};
        ttow_make(client[c]);
        memcpy(client[c] + TOW_SPIN, spin, sizeof(spin));
        ttow_at_time(100.45);
        ttow_attention(6);
        TTOW_RUN(answer = tow_place_hook(client[c] + TOW_PLACE, there, 100.45));
        assert(answer == 15 && !memcmp(client[c] + TOW_POSE, there, sizeof(there))); /* X4's place all the same */
        ttow_attention(7);
        ttow_at_time(100.50);
        TTOW_RUN((void)tow_step_hook(client[c], TTOW_NOW));
#ifndef X4_RUST_BRIDGE
        assert(test_tow_put == (rule > 1 ? c + 1 : 0) && test_tow_put_spin == (rule > 1 ? (c ? 2960u : 2280u) : 0));
#endif
    }
    assert((memcmp(client[0], client[1], TOW_BYTES) == 0) == (rule > 1));
    assert(tow_starts == starts + (rule > 1 ? 2 : 0) && ttow_is_still(client[0]) == (rule > 1));
    /* One that flies goes on from the place it is put at, and so does one whose rope was just made. */
    for (unsigned fresh = 0; fresh < 2; fresh++) {
        const double clock = fresh ? 0.0 : TTOW_NOW;
        double now;
        ttow_make(client[0]);
        memcpy(client[0] + TOW_CLOCK, &clock, 8);
        ttow_attention(fresh ? 6 : 7);
        TTOW_RUN((void)tow_place_hook(client[0] + TOW_PLACE, there, TTOW_NOW));
        memcpy(&now, client[0] + TOW_CLOCK, 8);
        assert(now == TTOW_NOW);
    }
#ifndef X4_RUST_BRIDGE
    assert(test_tow_put == (rule > 1 ? 2u : 0u));
#endif
    /* The controller is found from the place X4 has moved within it. */
    _Alignas(16) unsigned char moved[TOW_BYTES + 32];
    const int32_t by = 16;
    memset(moved, 0, sizeof(moved));
    ttow_make(moved);
    memcpy(moved + TOW_PLACE + by - 4, &by, 4);
    tow_x4.place = ttow_place_moved;
    ttow_attention(6);
    TTOW_RUN((void)tow_place_hook(moved + TOW_PLACE + by, there, 100.45));
    double left;
    memcpy(&left, moved + TOW_CLOCK, 8);
    assert(left == (rule > 1 ? TOW_BEGINS : 90.0));
    tow_x4.place = ttow_place;
    tow_starts = starts;
}
static void test_tow_state(void) {
    _Alignas(16) unsigned char client[2][TOW_BYTES], fresh[TOW_BYTES];
    float out[16];
    uintptr_t answer = 0;
    double left = 0;
    ttow_world();
    tow_x4.pose = ttow_pose;
    tow_x4.speed = ttow_speed;
    tow_x4.box = ttow_box;
    tow_x4.step = ttow_step;
    tow_x4.space = ttow_change;
    tow_x4.place = ttow_place;
    tow_x4.tug = ttow_get_tug;
    tow_x4.transform = ttow_transform;
    tow_x4.velocity = ttow_velocity;
    for (tow_on = 0; tow_on < 2; tow_on++) {
        tow_asked = tow_kept = tow_starts = tow_spaces = tow_boxes = tow_differ = 0;
        ttow_steps = 0;
        ttow_highway = 0;
        for (unsigned c = 0; c < 2; c++) {
            ttow_make(client[c]);
            ttow_left_over = 4.75f + 0.01f * (float)c;
            ttow_attention(6);
            ttow_at_time(100.40);
            memcpy(fresh, client[c], TOW_BYTES);
            /* The second client's picture asks later than the first one's. */
            TTOW_RUN(answer = tow_pose_hook(client[c], out, 100.35 + 0.02 * c, 1));
            assert(answer == 11);
            TTOW_RUN(answer = tow_speed_hook(client[c], out, 100.35 + 0.02 * c, 1, 0));
            assert(answer == 12 && (memcmp(fresh, client[c], TOW_BYTES) == 0) == tow_on);
            TTOW_RUN(answer = tow_step_hook(client[c], TTOW_NOW)); /* the tug is still below attention 7: nothing */
            assert(answer == 13 && tow_starts == (tow_on ? c : 0));
            ttow_at_time(100.45);
            ttow_attention(7);
            TTOW_RUN(answer = tow_step_hook(client[c], TTOW_NOW));
            TTOW_RUN(answer = tow_pose_hook(client[c], out, 100.45, 1));
            ttow_at_time(100.50);
            TTOW_RUN(answer = tow_step_hook(client[c], TTOW_NOW));
            assert(tow_starts == (tow_on ? c + 1 : 0)); /* set once, not at the second step */
            assert(ttow_step_time == 100.50); /* X4 gets the time it was called with */
        }
        assert(ttow_steps == 6 && (memcmp(client[0], client[1], TOW_BYTES) == 0) == tow_on);
        if (tow_on) {
            assert(tow_asked == 6 && tow_kept == 4 && !tow_differ);
        }
    }
    tow_on = 1;
    /* The state set is the tug's at the step's own time: the pose a rope's length behind it, and no spin. */
    ttow_make(client[0]);
    ttow_make(fresh);
    ttow_at_time(100.45);
    ttow_attention(7);
    TTOW_RUN((void)tow_step_hook(client[0], TTOW_NOW));
    ttow_at_time(100.45);
    ttow_transform(ttow_tug, out, 100.45, ttow_space, 0);
    {
        float at[4];
        memcpy(at, client[0] + TOW_POSE, 16);
        assert(at[0] == -250.0f * out[12] + out[0] && at[2] == -250.0f * out[14] + out[2]);
        memcpy(at, client[0] + TOW_SPEED, 16);
        assert(at[0] > 551.0f && at[1] == 31.5f); /* the tug's speed stays */
        assert(ttow_is_still(client[0]));
    }
    /* A change of space with the tug below attention 7: from the tug, in the old space, X4's getters agree. */
    ttow_attention(6);
    {
        const void *space = ttow_zone;
        memcpy(ttow_load + TOW_PARENT, &space, 8);
    }
    TTOW_RUN(answer = tow_space_hook(client[0], ttow_zone, ttow_space));
    assert(answer == 14 && tow_spaces == 1 && ttow_seen_space != NULL && ttow_is_still(client[0]));
    ttow_left_over = 0.0f;
    {
        const void *const space = ttow_space, *const zone = ttow_zone;
        const LONG64 set = tow_starts;
        memcpy(ttow_load + TOW_PARENT, &space, 8);
        ttow_crosses(0);
        ttow_crosses(1);
        ttow_is_put(1);
        ttow_is_put(2);
        tow_on = 1;
        ttow_attention(6);
        memcpy(ttow_load + TOW_PARENT, &zone, 8);
        tow_starts = set;
        ttow_at_time(100.45);
        ttow_at_time(100.45); /* the last step's time, too */
    }
    /* The box: a copy at the asked time, or now; the controller stays. */
    memcpy(fresh, client[0], TOW_BYTES);
    TTOW_RUN(left = tow_box_hook(client[0], ttow_zone, 101.0));
    assert(left == 0.0 && tow_boxes == 1 && !memcmp(fresh, client[0], TOW_BYTES));
    TTOW_RUN(left = tow_box_hook(client[0], ttow_zone, -1.0));
    assert(left == 100.45 && tow_boxes == 2);
    ttow_attention(7);
    TTOW_RUN(left = tow_box_hook(client[0], ttow_zone, 101.0));
    assert(tow_boxes == 2);
    ttow_early_questions(client[0]);
    /* No tug any more: X4's own way. */
    memset(client[0] + TOW_TUG, 0, 8);
    TTOW_RUN(answer = tow_step_hook(client[0], TTOW_NOW));
    TTOW_RUN(answer = tow_space_hook(client[0], ttow_zone, ttow_space));
    assert(answer == 14 && tow_spaces == 1);
    memset(&tow_x4, 0, sizeof(tow_x4));
    tow_on = 0;
    tow_asked = tow_kept = tow_starts = tow_spaces = tow_boxes = tow_differ = 0;
    tow_last_time = tow_step_time = tow_early = tow_clock = 0;
    printf("tow state: two clients whose pictures ask at other times part as X4 is and are byte-equal with the cure; the "
           "state comes from the tug at the step that brings it to attention 7, once, and without the spin a tug kept "
           "from its last space; change of space and box alike\n");
}
/* `image` is X4's file, laid out and executable, its pointers those of the preferred base. */
static void ttow_jump(uint32_t at, void *to) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    memcpy(X4P(at), jump, 6);
    memcpy(X4P(at) + 6, &to, 8);
}
static void test_tow_state_native(void) {
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        uint64_t at;
        memcpy(&at, tow_table(i) + tow_slots[i].slot, 8);
        assert(at == 0x140000000ULL + (uint64_t)(X4P(tow_slots[i].function) - image));
        void *const rebased = X4P(tow_slots[i].function);
        memcpy(tow_table(i) + tow_slots[i].slot, &rebased, 8);
    }
    assert(tow_pins_ok());
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        assert(tow_swap(i, X4P(tow_slots[i].function), tow_hook(i)) && tow_slot_state(i) == 1);
    }
    tow_restore();
    assert(tow_pins_ok());
    /* X4's getters on the stand-in tug. */
    unsigned char code[3][14];
    const uint32_t at[3] = {TOW_GET_TUG, TOW_TRANSFORM, TOW_VELOCITY};
    void *const to[3] = {(void *)ttow_get_tug, (void *)ttow_transform, (void *)ttow_velocity};
    for (unsigned i = 0; i < 3; i++) {
        memcpy(code[i], X4P(at[i]), 14);
        ttow_jump(at[i], to[i]);
    }
    ttow_world();
    ttow_attention(6);
    ttow_at_time(100.45);
    tow_x4.pose = (tow_pose_fn)(void *)X4P(tow_slots[TOW_SLOT_POSE].function);
    tow_x4.speed = (tow_speed_fn)(void *)X4P(tow_slots[TOW_SLOT_SPEED].function);
    tow_x4.tug = ttow_get_tug;
    tow_x4.transform = ttow_transform;
    tow_x4.velocity = ttow_velocity;
    tow_differ = 0;
    for (ttow_highway = 0; ttow_highway < 2; ttow_highway++) {
        _Alignas(16) unsigned char self[TOW_BYTES], kept[TOW_BYTES];
        float out[16], speed[8];
        ttow_make(self);
        tow_from_tug(self, ttow_tug, 100.45, ttow_space);
        TTOW_RUN(tow_compare(self, ttow_tug, 100.45, ttow_space));
        assert(!tow_differ);
        /* A question as X4 is: it changes the controller; on ours it does not, and the answer is X4's. */
        memcpy(kept, self, TOW_BYTES);
        tow_on = 1;
        TTOW_RUN((void)tow_pose_hook(self, out, 100.25, 1));
        TTOW_RUN((void)tow_speed_hook(self, speed, 100.25, 1, 0));
        assert(!memcmp(kept, self, TOW_BYTES));
        tow_from_tug(kept, ttow_tug, 100.25, ttow_space);
        assert(!memcmp(out, kept + TOW_POSE, TOW_POSE_BYTES) &&
               !memcmp(speed, kept + TOW_SPEED, TOW_SPEED_BYTES));
        tow_on = 0;
        TTOW_RUN((void)tow_pose_hook(self, out, 100.25, 1));
        assert(!memcmp(self + TOW_POSE, kept + TOW_POSE, TOW_POSE_BYTES));
    }
    /* A state of another time is seen by the comparison. */
    {
        _Alignas(16) unsigned char self[TOW_BYTES];
        ttow_make(self);
        tow_from_tug(self, ttow_tug, 100.40, ttow_space);
        TTOW_RUN(tow_compare(self, ttow_tug, 100.45, ttow_space));
        assert(tow_differ == 1);
    }
    for (unsigned i = 0; i < 3; i++) {
        memcpy(X4P(at[i]), code[i], 14);
    }
    memset(&tow_x4, 0, sizeof(tow_x4));
    tow_asked = tow_kept = tow_differ = 0;
    ttow_highway = 0;
    printf("tow state native: six slots and pins; X4's two getters on a stand-in tug write what ours makes, bit for bit, "
           "in a zone and on a highway, and write nothing through the hooks\n");
}
