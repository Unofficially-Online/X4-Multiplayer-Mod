/* Pickup state, part of solver init: where a thing is that a ship picks up does not depend on who drew the ship.
 * A drone that picks up a piece of ore gives it X4's StopAndAlignController: the piece stops, then it glides to
 * a place beside the drone. Its pose getter asks for the drone's place in the view cache, the copy each client
 * publishes for its picture: another age of it on a client that looks at the sector than on one that does not.
 * Ships steer round the piece, so two clients flew them another way. The getter also stores where the stop ended
 * from whatever question came last, and a drone that is gone leaves the piece where it was last drawn.
 *
 * Here a question runs on a copy of the controller. The stop ends where X4's own formula puts it at the end of
 * the stop, and the ship's place is the simulation's: on the game's own thread its live place at the time asked,
 * on a path job the place of the pass (X4's own path walk). Every other thread keeps the drawn place, as X4 has
 * it, and those that are not the picture's are counted (pickup_other): the drawn copy also holds the ship's
 * parent, which the game may be changing while they ask. A thing whose ship is gone stays where its stop ends,
 * stored once, the same on every client.
 * On in every session; X4MP_PICKUP_STATE=0 is X4 as it was, still counted (all clients alike).
 * Counted in the SOLVER_INIT row (pickup_*). History: docs/native/history/solver_init.md */

/* ---- X4 facts ---- */

#define PICKUP_VTABLE 0x2c3e398u /* StopAndAlignController, primary */
#define PICKUP_SLOT 0x30u
#define PICKUP_POSE 0xe298d0u
#define PICKUP_FIND 0x494bf0u /* (ID field): the component, or NULL (tow_tug_pin) */
#define PICKUP_LIVE 0x3db8a0u /* Component::GetTransformRelativeTo; no space: relative to its parent */
#define PICKUP_DRAWN 0x3dde10u /* the same from the view cache */
#define PICKUP_WALK 0xe8a110u /* the path code's own walk from an object up to another */
#define PICKUP_BLEND 0x14df220u /* (out, from, to, part, part) */
#define PICKUP_SHIP_POSE 0xea5a70u /* NavigationController's pose getter: the object flies by its autopilot */
#define PICKUP_BYTES 0x150u /* the whole object: allocated at 0x7d3730 */
#define PICKUP_START 0x20u /* where it began: four rows of four floats, relative to the thing's parent */
#define PICKUP_POSE_BYTES 0x40u
#define PICKUP_SINCE 0x60u /* the time it began */
#define PICKUP_THING 0x70u
#define PICKUP_GLIDE 0xa0u /* seconds, behind the stop's */
#define PICKUP_STOP 0xa4u
#define PICKUP_BESIDE 0xb0u /* its place in the end, relative to the ship */
#define PICKUP_SHIP 0x130u /* ID; 0 none: the thing stands where it began */
#define PICKUP_CONTROLLER 0x200u /* Component: movement controller */

typedef uintptr_t (*pickup_pose_fn)(void *, float *, double, uint8_t);
typedef void (*pickup_live_fn)(void *, float *, double, void *, uint8_t);
typedef void *(*pickup_drawn_fn)(void *, float *, void *, uint64_t);
typedef void (*pickup_walk_fn)(float *, void *, void **, void **);
typedef void (*pickup_blend_fn)(float *, const float *, const float *, float, float);

/* What the offsets above stand on: windows of the getter and of the blend without an address in them. */
static const struct {
    uint32_t at, size;
    const char *sha;
} pickup_pins[] = {
        {0xe298edu, 0x14u, "9c9578c78f10fef4329890d8cf6165e1635ce6be372b29dd5b0c60d79e2e5ac9"},
        {0xe29925u, 0x9u, "16172961c34dc4eae04035c047d46dd97fbc1e9384e5beac501a7ca9c2623ffa"},
        {0xe2998cu, 0x13u, "1d119b397f084deacf11395c6a12b9f4b9cdb0542e5fce42a5f2d01246c3bab2"},
        {0xe29a3du, 0x3bu, "16b20cd4b22e474d311e7f300f7f640e18794cee3b912188ed7e3eb9bad90af1"},
        {0xe29a7du, 0x19u, "49542a23c00238e6999261a7aa956cdef397123ef7c2b809c721a336fb811376"},
        {0x14df220u, 0x1au, "8d20e76739f753617b893b068e37d5699db5ed288a1dee7a15bd39b0d60d8316"},
};

/* ---- State ---- */

/* X4's functions (tests put stand-ins there). */
static struct {
    pickup_pose_fn pose;
    void *(*find)(void *);
    pickup_live_fn live;
    pickup_drawn_fn drawn;
    pickup_walk_fn walk;
    pickup_blend_fn blend;
    uintptr_t ship_pose; /* the address of PICKUP_SHIP_POSE */
} pickup_x4;
static int pickup_on, pickup_hooked;
static SRWLOCK pickup_lock = SRWLOCK_INIT; /* a controller's copy against the store of a gone ship's thing */
static _Thread_local unsigned pickup_depth; /* a ship that is itself picked up, and so on */
/* Questions about a thing with a ship; those of path jobs while it glides; the sum of their answers (one number,
 * equal on all clients); those whose drawn ship was somewhere else than the simulation's; the furthest such in
 * millimetres; things whose ship was gone; walks that failed (must stay 0); questions in the glide from threads
 * that are neither the game's, nor the picture's, nor a path job's. */
static volatile LONG64 pickup_asked, pickup_path, pickup_sum, pickup_apart, pickup_apart_mm, pickup_gone;
static volatile LONG64 pickup_failed, pickup_other;

/* ---- The answer ---- */

typedef struct {
    double since, stopped, there; /* begun; the stop's end; the glide's end */
    float stop, glide;
} pickup_times_t;
static pickup_times_t pickup_times(const void *self) {
    pickup_times_t t;
    memcpy(&t.since, (const unsigned char *)self + PICKUP_SINCE, 8);
    memcpy(&t.glide, (const unsigned char *)self + PICKUP_GLIDE, 4);
    memcpy(&t.stop, (const unsigned char *)self + PICKUP_STOP, 4);
    t.stopped = (double)t.stop + t.since;
    t.there = (double)t.glide + t.stopped;
    return t;
}
/* X4 asks for the ship from here on; before, its answer is a formula of the controller alone. */
static int pickup_glides(const pickup_times_t *t, double time) {
    return time >= t->since && fabsf(t->glide + t->stop) >= 0.0001f && time > t->stopped;
}
/* Where the stop ends. X4 looks there only whether its ship lives, so the thing itself stands in for it. */
static void pickup_rest(const void *self, const pickup_times_t *t, float *rest) {
    _Alignas(16) unsigned char own[PICKUP_BYTES];
    memcpy(own, self, sizeof(own));
    memcpy(rest, own + PICKUP_START, PICKUP_POSE_BYTES);
    const unsigned char *thing = tow_at(own, PICKUP_THING);
    if (!thing) {
        return;
    }
    memcpy(own + PICKUP_SHIP, thing + X4_OFF_COMPONENT_RUNTIME_ID, 8);
    if (pickup_x4.find(own + PICKUP_SHIP)) {
        (void)pickup_x4.pose(own, rest, t->stopped, 1);
    }
}
/* The threads whose answers the simulation uses. */
static int pickup_simulates(unsigned thread) {
    return thread == PATH_THREAD_MOVEWORKER || thread == PATH_THREAD_PASS;
}
static int pickup_autopilot(const void *ship) {
    const void *controller = tow_at(ship, PICKUP_CONTROLLER);
    return controller && (uintptr_t)tow_method(controller, PICKUP_SLOT) == pickup_x4.ship_pose;
}
/* `pose`, relative to the ship, made relative to the ship's parent by the ship's place in the simulation. */
static void pickup_ship(void *ship, float *pose, double time, unsigned thread) {
    void *from = ship, *to = tow_at(ship, TOW_PARENT);
    if (thread != PATH_THREAD_MOVEWORKER && to && pickup_autopilot(ship)) {
        float before[16];
        int ok = 1;
        memcpy(before, pose, sizeof(before));
        __try {
            pickup_x4.walk(pose, NULL, &from, &to);
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            ok = 0;
        }
        if (ok) {
            return;
        }
        InterlockedIncrement64(&pickup_failed);
        memcpy(pose, before, sizeof(before));
    }
    pickup_x4.live(ship, pose, time, NULL, 0);
}
static float pickup_part(const pickup_times_t *t, double time) {
    if (fabsf(t->glide) < 0.0001f) {
        return 1.0f;
    }
    const float x = (float)((time < t->there ? time : t->there) - t->stopped) / t->glide;
    return ((1.0f - x) * 3.0f + x) * x * x;
}
/* A path job's question in the glide, answered `answer`: is the drawn ship where the simulation's is? */
static void pickup_count(const void *self, void *ship, double time, const float *there, const float *answer) {
    _Alignas(16) float drawn[16];
    uint64_t sum = 14695981039346656037ull;
    uint32_t word;
    for (unsigned k = 0; k < 16; k++) {
        memcpy(&word, answer + k, 4);
        sum = (sum ^ word) * 1099511628211ull;
    }
    uint64_t bits;
    memcpy(&bits, &time, 8);
    sum = (sum ^ bits) * 1099511628211ull;
    InterlockedIncrement64(&pickup_path);
    InterlockedExchangeAdd64(&pickup_sum, (LONG64)sum);
    memcpy(drawn, (const unsigned char *)self + PICKUP_BESIDE, sizeof(drawn));
    (void)pickup_x4.drawn(ship, drawn, NULL, 0);
    if (!memcmp(drawn, there, sizeof(drawn))) {
        return;
    }
    InterlockedIncrement64(&pickup_apart);
    const float x = drawn[0] - there[0], y = drawn[1] - there[1], z = drawn[2] - there[2];
    const float away = sqrtf(x * x + y * y + z * z) * 1000.0f;
    const LONG64 mm = away < 1e15f ? (LONG64)away : 0;
    for (LONG64 was = pickup_apart_mm; was < mm;) {
        const LONG64 now = InterlockedCompareExchange64(&pickup_apart_mm, mm, was);
        if (now == was) {
            break;
        }
        was = now;
    }
}
/* The ship is gone: the thing stays where its stop ends. Any thread; every client stores the same bytes. */
static void pickup_leave(void *self, unsigned char *copy, uint64_t ship) {
    const pickup_times_t t = pickup_times(copy);
    const uint64_t none = 0;
    _Alignas(16) float rest[16];
    pickup_rest(copy, &t, rest);
    memcpy(copy + PICKUP_START, rest, PICKUP_POSE_BYTES);
    memcpy(copy + PICKUP_SHIP, &none, 8);
    AcquireSRWLockExclusive(&pickup_lock);
    if (!memcmp((unsigned char *)self + PICKUP_SHIP, &ship, 8)) {
        memcpy((unsigned char *)self + PICKUP_START, rest, PICKUP_POSE_BYTES);
        memcpy((unsigned char *)self + PICKUP_SHIP, &none, 8);
        InterlockedIncrement64(&pickup_gone);
    }
    ReleaseSRWLockExclusive(&pickup_lock);
}
/* Any thread: `thread` its class, `job` a path job of the pass. */
static uintptr_t pickup_answer(void *self, float *out, double time, uint8_t set, unsigned thread, int job) {
    _Alignas(16) unsigned char copy[PICKUP_BYTES];
    uint64_t id;
    AcquireSRWLockShared(&pickup_lock);
    memcpy(copy, self, sizeof(copy));
    ReleaseSRWLockShared(&pickup_lock);
    memcpy(&id, copy + PICKUP_SHIP, 8);
    if (!id) {
        return pickup_x4.pose(pickup_on ? copy : self, out, time, set);
    }
    InterlockedIncrement64(&pickup_asked);
    void *ship = pickup_x4.find(copy + PICKUP_SHIP);
    const pickup_times_t t = pickup_times(copy);
    const int glides = ship && pickup_glides(&t, time) && pickup_depth < 4;
    _Alignas(16) float there[16], made[16];
    if (glides && !pickup_simulates(thread) && thread != PATH_THREAD_MAIN) {
        InterlockedIncrement64(&pickup_other);
    }
    if (glides && (pickup_on ? pickup_simulates(thread) : job)) {
        memcpy(there, copy + PICKUP_BESIDE, sizeof(there));
        ++pickup_depth;
        pickup_ship(ship, there, time, thread);
        --pickup_depth;
    }
    if (!pickup_on) { /* X4 as it was; its answer once more from a copy, without `out`'s frame */
        const uintptr_t answer = pickup_x4.pose(self, out, time, set);
        if (glides && job) {
            (void)pickup_x4.pose(copy, made, time, 1);
            pickup_count(copy, ship, time, there, made);
        }
        return answer;
    }
    if (!ship) {
        pickup_leave(self, copy, id);
    } else if (glides) {
        _Alignas(16) float rest[16];
        const uint64_t none = 0;
        const float part = pickup_part(&t, time);
        pickup_rest(copy, &t, rest);
        if (!pickup_simulates(thread)) {
            memcpy(there, copy + PICKUP_BESIDE, sizeof(there));
            (void)pickup_x4.drawn(ship, there, NULL, 0);
        }
        pickup_x4.blend(made, rest, there, part, part);
        if (job) {
            pickup_count(copy, ship, time, there, made);
        }
        memcpy(copy + PICKUP_START, made, PICKUP_POSE_BYTES); /* X4 hands out a stored place, in `out`'s frame */
        memcpy(copy + PICKUP_SHIP, &none, 8);
    } else if (pickup_glides(&t, time)) { /* too deep: ships that pick each other up */
        _Alignas(16) float rest[16];
        const uint64_t none = 0;
        pickup_rest(copy, &t, rest);
        memcpy(copy + PICKUP_START, rest, PICKUP_POSE_BYTES);
        memcpy(copy + PICKUP_SHIP, &none, 8);
    }
    return pickup_x4.pose(copy, out, time, set);
}
static uintptr_t pickup_pose_hook(void *self, float *out, double time, uint8_t set) {
    const unsigned thread = path_thread_class();
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint32_t view;
    memcpy(&view, (unsigned char *)slots[0] + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
    return pickup_answer(self, out, time, set, thread, thread == PATH_THREAD_PASS && !view);
}

/* ---- Install, check, restore ---- */

/* 0 X4's, 1 ours, -1 anything else. */
static int pickup_slot_state(void) {
    void *now = NULL;
    if (!read_local(X4P(PICKUP_VTABLE) + PICKUP_SLOT, &now, 8)) {
        return -1;
    }
    return now == (void *)X4P(PICKUP_POSE) ? 0 : now == (void *)pickup_pose_hook ? 1 : -1;
}
static int pickup_swap(void *expected, void *value) {
    unsigned char *p = X4P(PICKUP_VTABLE) + PICKUP_SLOT;
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
static int pickup_pins_ok(void) {
    for (unsigned i = 0; i < sizeof(pickup_pins) / sizeof(pickup_pins[0]); i++) {
        if (!hash_ok(X4P(pickup_pins[i].at), pickup_pins[i].size, pickup_pins[i].sha)) {
            return 0;
        }
    }
    return pickup_slot_state() == 0 && hash_ok(X4P(tow_tug_pin.function), tow_tug_pin.size, tow_tug_pin.sha);
}
static void pickup_restore(void) {
    if (pickup_hooked && pickup_slot_state() == 1) {
        (void)pickup_swap((void *)pickup_pose_hook, X4P(PICKUP_POSE));
    }
    pickup_hooked = 0;
}
/* UI thread, before the first frame (sinit_arm). */
static int pickup_arm(void) {
    if (!pickup_pins_ok()) {
        return 0;
    }
    pickup_x4.pose = (pickup_pose_fn)(void *)X4P(PICKUP_POSE);
    pickup_x4.find = (void *(*)(void *))(void *)X4P(PICKUP_FIND);
    pickup_x4.live = (pickup_live_fn)(void *)X4P(PICKUP_LIVE);
    pickup_x4.drawn = (pickup_drawn_fn)(void *)X4P(PICKUP_DRAWN);
    pickup_x4.walk = (pickup_walk_fn)(void *)X4P(PICKUP_WALK);
    pickup_x4.blend = (pickup_blend_fn)(void *)X4P(PICKUP_BLEND);
    pickup_x4.ship_pose = (uintptr_t)X4P(PICKUP_SHIP_POSE);
    pickup_asked = pickup_path = pickup_sum = pickup_apart = pickup_apart_mm = pickup_gone = pickup_failed = 0;
    pickup_other = 0;
    pickup_on = tow_switch("X4MP_PICKUP_STATE", 1u) != 0;
    pickup_hooked = pickup_swap(X4P(PICKUP_POSE), (void *)pickup_pose_hook);
    return pickup_hooked;
}
static int pickup_owned(void) {
    return pickup_slot_state() == pickup_hooked;
}
