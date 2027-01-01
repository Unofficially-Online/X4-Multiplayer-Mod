/* Tow state, part of solver init: where a towed ship is, and how it spins, does not depend on who asked last.
 * X4's TowingMovementController answers from its tug while the tug is below attention 7. Its two getters write
 * the answer into the controller itself. When the tug comes to attention 7, X4 flies the load on from what the
 * last question left there, and it never damps the spin. The picture, the map and the publishing ask at times
 * of their own, so two clients flew the same load with another heading and spin, and ships steered round it.
 *
 * Here the getters run on a copy of the controller: a question writes nothing. The state is set from the tug,
 * at the step's own time, where X4 starts from the stored one: before the load's first step with the tug at
 * attention 7, and before a change of space. Between the two, and for a load below attention 5, which has no
 * step at all, X4 answers from the stored state although the tug is at 7: a question gets a copy made from the
 * tug there as well (tow_stale), and so does the "time until it leaves a box".
 * THE STATE A LOAD FLIES ON FROM HAS NO SPIN (tow_still). A tug's controller keeps a speed and a spin of its
 * last change of space, and answers with those until its flight state is of the new space. X4 takes them from
 * the flight state when that is of the old one, else it adds to what stands there (0xea8730, READING), and that is
 * each PC's own where sectors have owners. MEASURED (s4-0557b-20-starts, 7,530): tug and load came into a
 * highway in one step, the load's place, turn and speed alike on both PCs, and its spin 5.03 and 5.02 radians
 * a second, where no ship of 517 rows turned with 0.3; 0.87 and 0.005 in s4-0557b-19-mods. A tug that flies
 * has next to none (0.002 and 0.007 there), so a load begins as X4 has it but for what was left over.
 * A CROSSING THAT EVERY PC DELIVERS (tow_begins_anew) has the load begin from its tug in the next step, whatever
 * it did before. X4 puts the load where it was beside the tug, with this moment in its clock, and leaves it its
 * speed and spin; slot 0x110 is not asked, that is for a way without a place, inside one sector (Component's
 * connect 0x3d6e50, 0x748790 and the place's setter 0x4700c0, READING). So behind it the load flew on from what
 * each PC had. MEASURED (s5-0562-13-walk, 7,603): it had flown 36 steps through a highway at its owner, and
 * elsewhere it had been put on the rope in that very crossing; 19 steps on it was turned otherwise by some
 * hundredths, and the worlds parted.
 * X4 ITSELF DOES THE SAME AT EVERY GATE AND HIGHWAY (tow_place_hook). A load that hung on a tug below attention 7
 * is put into the new space with this moment in its clock, and then flies on with a speed and a spin it had
 * long before. MEASURED (ring12-0582, 9,757): tug and load, in everybody's sector for 281 steps and near nobody,
 * came onto a highway; place and turn alike on the three PCs, the spin (2.0, -0.7, -2.3) on the PC that had flown
 * the load before the tug crossed out of its sector, (3.0, -0.5, -2.5) on the others (READING for whose it was). The
 * highway sets the speed anew in each step and only slows the spin, and in 9,807 the worlds were parted. So a load
 * that answers from its tug when it is put somewhere goes on answering from it, and begins from it when it flies.
 * A rope that was just made is X4's: its clock is 0, and the load lies where the ship took hold of it.
 * A LOAD ON A HIGHWAY BEGAN ELSEWHERE ON ONE PC (row 523, rocks476-0595v, 6,262; no cure yet). In a highway's own coordinates, which X4
 * steps a load by there, a place is how far it is across the way, above it, and which part of the way lies behind it, 0 to 1
 * (READING, X4's 0x5f6a20). When a player came onto a highway its tug and load came near in one step on both PCs; then one PC's
 * load was 0.74 of the way along, and the other's had metres of the sector in that place, 171,586 and 63,250. So what puts
 * a load on a highway to a place is written down for the log (tow_tell, sown_tow_way_last).
 * On in every session; X4MP_TOW_STATE=1 is without this last rule, 0 X4 as it was (all clients alike).
 * X4MP_TOW_ASK=N, a test: client N
 * asks every load once more for its state of 0.1 s ago, as a late question would.
 * The motion digest reads the state of every load that flew in the step (tow_step_time).
 * Counted in the SOLVER_INIT row (tow_*). History: docs/native/history/solver_init.md */

/* ---- X4 facts ---- */

#define TOW_VTABLE 0x2b96cc8u /* TowingMovementController, primary */
#define TOW_PLACE_VTABLE 0x2b96c88u /* what of it takes a place (TOW_PLACE) */
#define TOW_GET_TUG 0x494bf0u /* (id field): the tug, or NULL; tow_tug_pin */
#define TOW_TRANSFORM 0x3db8a0u /* Component::GetTransformRelativeTo */
#define TOW_VELOCITY 0x3dc040u /* a component's velocity (component, out 8 floats, time, space, 0, 1, NULL) */
#define TOW_BYTES 0xd0u /* the whole object: solver_init_sites.h, constructor 0x8c1260 */
#define TOW_POSE 0x20u /* four rows of four floats, relative to the load's parent */
#define TOW_POSE_BYTES 0x40u
#define TOW_CLOCK 0x60u /* the time the state is of; the getters do not write it */
#define TOW_LOAD 0x70u
#define TOW_SPEED 0x80u /* velocity, spin */
#define TOW_SPEED_BYTES 0x20u
#define TOW_SPIN 0x90u /* the second half of TOW_SPEED: about the load's three axes */
#define TOW_SPIN_BYTES 0x10u
#define TOW_TUG 0xb0u
#define TOW_PLACE 0xc8u /* what takes a place, with a table of its own; four bytes ahead of it, how far X4 moved it */
#define TOW_ROPE 0xb8u
#define TOW_PARENT 0x70u /* Component: parent */
#define TOW_ATTENTION 0x1ecu /* Component: attention */
#define TOW_CLASS_SLOT 0x11e8u
#define TOW_CLASS_ZONE 0x6d
#define TOW_ACTIVE_SLOT 0x1580u /* IsActiveAtAttention(attention, published) */
#define TOW_ZONE_POSE_SLOT 0x1528u /* a highway's own coordinates; nothing in a zone */
#define TOW_ZONE_SPEED_SLOT 0x1538u
#define TOW_ZONE_HIGHWAY_SLOT 0x1d00u
/* In the clock: it begins from its tug. Long ago, and not the 0 of a rope that was just made. */
#define TOW_BEGINS 0x1p-20
#define TOW_TLS_TIME 0x300u
#define TOW_TLS_PREVIOUS 0x328u

typedef uintptr_t (*tow_pose_fn)(void *, float *, double, uint8_t);
typedef uintptr_t (*tow_speed_fn)(void *, float *, double, uint8_t, uint64_t);
typedef double (*tow_box_fn)(void *, const void *, double);
typedef uintptr_t (*tow_step_fn)(void *, double);
typedef uintptr_t (*tow_space_fn)(void *, void *, void *);
typedef uintptr_t (*tow_place_fn)(void *, const float *, double);
typedef void (*tow_transform_fn)(void *, float *, double, void *, uint8_t);
typedef void (*tow_velocity_fn)(void *, float *, double, void *, uint8_t, uint8_t, void *);

enum { TOW_SLOT_POSE, TOW_SLOT_SPEED, TOW_SLOT_BOX, TOW_SLOT_STEP, TOW_SLOT_SPACE, TOW_SLOT_PLACE, TOW_SLOTS };
static const struct {
    uint32_t slot, function, size; /* in tow_table */
    const char *sha;
} tow_slots[TOW_SLOTS] = {
        {0x30u, 0x8c1630u, 0x61u, "9b221cf038be45943b49ab20a3c0b36731d9745789e4a6db518f3f136857bbba"},
        {0x38u, 0x8c1960u, 0x68u, "f920bb88dfff2859ef9b6ce3c98f08cd4b931b51fc2306392ec10b6c08130c8a"},
        {0xf8u, 0xe28bd0u, 0x33au, "817ca17b012b89d293aebca365b125f17bedcc1f4f54f44564bb8fefd6bf4bfd"},
        {0x108u, 0x8c1ab0u, 0x7cu, "ac67c627ce22ae76861c5d5c305bf9ebdf4854e869e0a1c257ffbce657e22706"},
        {0x110u, 0x8c2420u, 0xb3u, "22f1eb4c50490d5d4a1b3d37ded084733756a6eeef6d9ad7346ee2febeda5a27"},
        {0x18u, 0x96da38u, 0x10u, "4f8c3614e7880baa9b12daade13a3df655fa406bcf1e9adc4add0a8da6642bbe"},
};
/* The tug's look-up. Address, length and hash in one row: tools/dev/x4_build_table.py finds a pin by them. */
static const struct {
    uint32_t function, size;
    const char *sha;
} tow_tug_pin = {0x494bf0u, 0x22u, "dcaa57f36429030dfd5f99246c41e5fe4df73c997a7863c3061c7ef67ec723aa"};

/* ---- State ---- */

/* X4's six functions, and the three calls the state is made of (tests put stand-ins there). */
static struct {
    tow_pose_fn pose;
    tow_speed_fn speed;
    tow_box_fn box;
    tow_step_fn step;
    tow_space_fn space;
    tow_place_fn place;
    void *(*tug)(void *);
    tow_transform_fn transform;
    tow_velocity_fn velocity;
} tow_x4;
static int tow_on, tow_ask_late, tow_hooked;
static volatile LONG64 tow_last_time; /* the bits of the last whole step's time (0: none), for every thread */
static volatile LONG64 tow_step_time; /* the bits of the last step in which a load was stepped; for the digest */
/* Questions; those whose copy differed from the controller; states set before a step and before a change of
 * space; box questions answered from the tug; questions answered from a tug at attention 7 (tow_stale). */
static volatile LONG64 tow_asked, tow_kept, tow_starts, tow_spaces, tow_boxes, tow_early;
/* X4's own getters, asked at the same time, answered otherwise (must stay 0); steps of a load whose thread's
 * previous time was not tow_last_time (none but in the first step after a load). */
static volatile LONG64 tow_differ, tow_clock;
/* The digest's: loads read, and loads passed over that have tow_step_time and did not fly in the step
 * (x4/diagnostics/motion_controller.h). */
static volatile LONG64 tow_read, tow_idle;

/* ---- The state from the tug ---- */

static void *tow_at(const void *object, uint32_t offset) {
    void *value;
    memcpy(&value, (const unsigned char *)object + offset, 8);
    return value;
}
static void *tow_method(const void *object, uint32_t slot) {
    return tow_at(tow_at(object, 0), slot);
}
static double tow_time(uint32_t offset) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    double value;
    memcpy(&value, (unsigned char *)slots[0] + offset, 8);
    return value;
}
static int tow_active(void *tug) {
    int32_t attention;
    memcpy(&attention, (unsigned char *)tug + TOW_ATTENTION, 4);
    return ((char (*)(void *, int32_t, uint8_t))tow_method(tug, TOW_ACTIVE_SLOT))(tug, attention, 0) != 0;
}
/* X4's own arithmetic of 0x8c1630 and 0x8c1960 for a tug below attention 7: the tug's pose and velocity relative
 * to `space`, on a highway in its coordinates, else a rope's length behind the tug. */
static void tow_from_tug(void *self, void *tug, double now, void *space) {
    float pose[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0}, speed[8] = {0}, rope;
    tow_x4.transform(tug, pose, now, space, 0);
    tow_x4.velocity(tug, speed, now, space, 0, 1, NULL);
    for (void *zone = tow_at(tug, TOW_PARENT); zone; zone = tow_at(zone, TOW_PARENT)) {
        if (!((char (*)(void *, int))tow_method(zone, TOW_CLASS_SLOT))(zone, TOW_CLASS_ZONE)) {
            continue;
        }
        ((void (*)(void *, float *))tow_method(zone, TOW_ZONE_POSE_SLOT))(zone, pose);
        if (!((char (*)(void *))tow_method(zone, TOW_ZONE_HIGHWAY_SLOT))(zone)) {
            memcpy(&rope, (unsigned char *)self + TOW_ROPE, 4);
            for (unsigned k = 0; k < 3; k++) {
                pose[k] = -rope * pose[12 + k] + pose[k];
            }
        }
        ((void (*)(void *, float *, float *))tow_method(zone, TOW_ZONE_SPEED_SLOT))(zone, speed, pose);
        break;
    }
    memcpy((unsigned char *)self + TOW_POSE, pose, TOW_POSE_BYTES);
    memcpy((unsigned char *)self + TOW_SPEED, speed, TOW_SPEED_BYTES);
    memcpy((unsigned char *)self + TOW_CLOCK, &now, 8);
}
/* For the row: a load begins here, and the most its tug answered as a spin, in thousandths of a radian a
 * second (perf/sector_owner/tows.rs). */
#ifdef X4_RUST_BRIDGE
extern void x4sown_tow_begins(uint32_t spin);
#else
static uint32_t test_tow_spin; /* tests: what was told last */
static void x4sown_tow_begins(uint32_t spin) {
    test_tow_spin = spin;
}
#endif
/* The most the state turns about one axis, in thousandths of a radian a second. */
static uint32_t tow_most_spin(const void *self) {
    float spin[4], most = 0.0f;
    memcpy(spin, (const unsigned char *)self + TOW_SPIN, TOW_SPIN_BYTES);
    for (unsigned k = 0; k < 3; k++) {
        const float own = spin[k] < 0.0f ? -spin[k] : spin[k];
        most = own > most ? own : most;
    }
    return most < 1000.0f ? (uint32_t)(most * 1000.0f) : 1000000u;
}
/* The state just set from the tug is the one the load flies on from: without a spin (the head). */
static void tow_still(void *self) {
    x4sown_tow_begins(tow_most_spin(self));
    memset((unsigned char *)self + TOW_SPIN, 0, TOW_SPIN_BYTES);
}
/* X4's getters asked at the same time, on a copy: the same bits, or it is counted. Only while they still
 * answer from the tug, and in the space they use. */
static void tow_compare(const void *self, void *tug, double now, const void *space) {
    _Alignas(16) unsigned char copy[TOW_BYTES];
    float pose[16], speed[8];
    memcpy(copy, self, sizeof(copy));
    void *load = tow_at(copy, TOW_LOAD);
    if (!load || tow_at(load, TOW_PARENT) != space || tow_active(tug)) {
        return;
    }
    (void)tow_x4.pose(copy, pose, now, 1);
    (void)tow_x4.speed(copy, speed, now, 1, 0);
    if (memcmp(copy + TOW_POSE, (const unsigned char *)self + TOW_POSE, TOW_POSE_BYTES) ||
        memcmp(copy + TOW_SPEED, (const unsigned char *)self + TOW_SPEED, TOW_SPEED_BYTES)) {
        InterlockedIncrement64(&tow_differ);
    }
}
/* The last whole step's time, the same number on every client and for every thread. A thread's own previous
 * time (TLS+0x328) is not: a job thread has none, and in the first step after a load it is the time the thread
 * was at before the load, each client's own. */
static void tow_note(double last) {
    LONG64 bits;
    memcpy(&bits, &last, 8);
    InterlockedExchange64(&tow_last_time, bits);
}
/* UI thread, every gate tick (sinit_check), between two steps: X4's game time is the last step's (after a load
 * the save's). */
static void tow_tick(void) {
    if (tow_hooked) {
        tow_note(*(const volatile double *)X4P(GAME_RVA));
    }
}
/* The load did not fly in the last step (nor yet in this one): a load that did has that step's time in its
 * clock. */
static int tow_old(const void *self) {
    const LONG64 bits = InterlockedCompareExchange64(&tow_last_time, 0, 0);
    double clock, last;
    memcpy(&clock, (const unsigned char *)self + TOW_CLOCK, 8);
    memcpy(&last, &bits, 8);
    return clock < last;
}
/* The stored state is not to be flown on from: the tug is below attention 7, or was at the last step. */
static int tow_due(const void *self, void *tug) {
    return !tow_active(tug) || tow_old(self);
}
/* Any thread. The tug is at attention 7 and the load has not flown yet: X4 would answer from a state as old as
 * its last step or change of space. */
static int tow_stale(const void *self, void *tug) {
    return tow_old(self) && tow_active(tug);
}
/* How far the load on the rope `self`, which flies by itself, hangs from the place `tug` would give it now, and how
 * much it is turned otherwise: so much it will jump in the next step (perf/sector_owner/tows.rs measures). */
#ifdef X4_RUST_BRIDGE
extern void x4sown_tow_jumps(const float *flown, const float *from_tug);
#else
static float test_tow_jump; /* tests: how far along the first axis, told last */
static void x4sown_tow_jumps(const float *flown, const float *from_tug) {
    test_tow_jump = flown[0] - from_tug[0];
}
#endif
static __attribute__((unused)) void tow_jump(const void *self, void *tug) {
    const LONG64 bits = InterlockedCompareExchange64(&tow_last_time, 0, 0);
    void *load = tow_at(self, TOW_LOAD);
    _Alignas(16) unsigned char copy[TOW_BYTES];
    float flown[16], from_tug[16];
    double last;
    if (!load || !bits) {
        return;
    }
    memcpy(&last, &bits, 8);
    memcpy(copy, self, sizeof(copy));
    memcpy(flown, copy + TOW_POSE, TOW_POSE_BYTES);
    tow_from_tug(copy, tug, last, tow_at(load, TOW_PARENT));
    memcpy(from_tug, copy + TOW_POSE, TOW_POSE_BYTES);
    x4sown_tow_jumps(flown, from_tug);
}
/* The load on the rope `self` begins from its tug in its next step, whatever it did: until then it answers from
 * the tug. 1: it would have flown on, 0: it would have begun so anyway, -1: X4 as it was, or no tug. Asked by
 * own_snap.h, which not every program has. */
static __attribute__((unused)) int32_t tow_begins_anew(void *self) {
    static const double long_ago = TOW_BEGINS;
    void *tug = tow_on ? tow_x4.tug((unsigned char *)self + TOW_TUG) : NULL;
    if (!tug) {
        return -1;
    }
    const int32_t flies_on = !tow_due(self, tug);
    if (flies_on) {
        tow_jump(self, tug);
    }
    memcpy((unsigned char *)self + TOW_CLOCK, &long_ago, 8);
    return flies_on;
}
/* THE WITNESS of row 523: what happened to the load on the rope `self`, when `space` is a highway or lies on one: it
 * began from its tug in a step, changed its space, was put to a place and waits for its tug, or was put and flies on from there. With it:
 * its clock was 0 before, its tug is at attention 7, it was due to begin. And where it is then, across the way and along it, as bits.
 * `tow_inside`: this thread is in the load's own step or change of space, in which X4 puts it, too. */
enum { TOW_BEGAN = 1, TOW_MOVED, TOW_PUT, TOW_STAYED, TOW_WAS_NEW = 0x10, TOW_TUG_NEAR = 0x20, TOW_WAS_DUE = 0x40 };
static _Thread_local int tow_inside;
#ifdef X4_RUST_BRIDGE
extern void x4sown_tow_tells(const void *load, uint32_t what, uint32_t across, uint32_t along);
static void tow_tell(const void *self, void *tug, const void *space, uint32_t what) {
    for (const void *zone = space; zone; zone = tow_at(zone, TOW_PARENT)) {
        uint32_t place[3];
        if (!((char (*)(const void *, int))tow_method(zone, TOW_CLASS_SLOT))(zone, TOW_CLASS_ZONE)) {
            continue;
        }
        if (((char (*)(const void *))tow_method(zone, TOW_ZONE_HIGHWAY_SLOT))(zone)) {
            memcpy(place, (const unsigned char *)self + TOW_POSE, sizeof(place));
            x4sown_tow_tells(tow_at(self, TOW_LOAD), what | (tug && tow_active(tug) ? TOW_TUG_NEAR : 0u), place[0],
                             place[2]);
        }
        return;
    }
}
#else
static void tow_tell(const void *self, void *tug, const void *space, uint32_t what) {
    (void)self, (void)tug, (void)space, (void)what;
}
#endif
/* A question's copy of the controller, for the time asked (-1: now). */
static void tow_copy(void *copy, void *self, double time) {
    memcpy(copy, self, TOW_BYTES);
    void *tug = tow_x4.tug((unsigned char *)copy + TOW_TUG), *load = tow_at(copy, TOW_LOAD);
    if (tug && load && tow_stale(copy, tug)) {
        tow_from_tug(copy, tug, time > -0.9999 ? time : tow_time(TOW_TLS_TIME), tow_at(load, TOW_PARENT));
        InterlockedIncrement64(&tow_early);
    }
}

/* ---- X4's six calls ---- */

/* The test X4MP_TOW_ASK: one question more, for 0.1 s ago, the way X4 asks (it writes when the cure is off). */
static void tow_late_question(void *self) {
    float pose[16], speed[8];
    const double then = tow_time(TOW_TLS_TIME) - 0.1;
    if (tow_on) {
        _Alignas(16) unsigned char copy[TOW_BYTES];
        memcpy(copy, self, sizeof(copy));
        (void)tow_x4.pose(copy, pose, then, 1);
        (void)tow_x4.speed(copy, speed, then, 1, 0);
    } else {
        (void)tow_x4.pose(self, pose, then, 1);
        (void)tow_x4.speed(self, speed, then, 1, 0);
    }
}
static void tow_count(const void *self, const unsigned char *copy) {
    if (memcmp((const unsigned char *)self + TOW_POSE, copy + TOW_POSE, TOW_POSE_BYTES) ||
        memcmp((const unsigned char *)self + TOW_SPEED, copy + TOW_SPEED, TOW_SPEED_BYTES)) {
        InterlockedIncrement64(&tow_kept);
    }
}
/* Any thread. */
static uintptr_t tow_pose_hook(void *self, float *out, double time, uint8_t set) {
    if (!tow_on) {
        const uintptr_t answer = tow_x4.pose(self, out, time, set);
        if (tow_ask_late) {
            tow_late_question(self);
        }
        return answer;
    }
    _Alignas(16) unsigned char copy[TOW_BYTES];
    tow_copy(copy, self, time);
    const uintptr_t answer = tow_x4.pose(copy, out, time, set);
    InterlockedIncrement64(&tow_asked);
    tow_count(self, copy);
    if (tow_ask_late) {
        tow_late_question(self);
    }
    return answer;
}
/* Any thread. The pose first: on a highway X4's velocity is turned by the stored pose. */
static uintptr_t tow_speed_hook(void *self, float *out, double time, uint8_t set, uint64_t more) {
    if (!tow_on) {
        const uintptr_t answer = tow_x4.speed(self, out, time, set, more);
        if (tow_ask_late) {
            tow_late_question(self);
        }
        return answer;
    }
    _Alignas(16) unsigned char copy[TOW_BYTES];
    float pose[16];
    tow_copy(copy, self, time);
    (void)tow_x4.pose(copy, pose, time, 1);
    const uintptr_t answer = tow_x4.speed(copy, out, time, set, more);
    InterlockedIncrement64(&tow_asked);
    tow_count(self, copy);
    if (tow_ask_late) {
        tow_late_question(self);
    }
    return answer;
}
/* The time until the load leaves a box, from the stored state: from the tug's while the tug decides. */
static double tow_box_hook(void *self, const void *box, double time) {
    void *tug = tow_on ? tow_x4.tug((unsigned char *)self + TOW_TUG) : NULL, *load = tow_at(self, TOW_LOAD);
    if (!tug || !load || (tow_active(tug) && !tow_stale(self, tug))) {
        return tow_x4.box(self, box, time);
    }
    _Alignas(16) unsigned char copy[TOW_BYTES];
    memcpy(copy, self, sizeof(copy));
    tow_from_tug(copy, tug, time > -0.9999 ? time : tow_time(TOW_TLS_TIME), tow_at(load, TOW_PARENT));
    InterlockedIncrement64(&tow_boxes);
    return tow_x4.box(copy, box, time);
}
/* The load's step (MoveWorker), `time` the thread's game time (X4's caller 0x748120; X4 asks the tug's velocity
 * for it on a highway). X4 does nothing here while the tug is below attention 7. */
static uintptr_t tow_step_hook(void *self, double time) {
    void *tug = tow_on ? tow_x4.tug((unsigned char *)self + TOW_TUG) : NULL, *load = tow_at(self, TOW_LOAD);
    if (tug && load && tow_active(tug) && tow_due(self, tug)) {
        tow_from_tug(self, tug, tow_time(TOW_TLS_TIME), tow_at(load, TOW_PARENT));
        tow_still(self);
        InterlockedIncrement64(&tow_starts);
        tow_tell(self, tug, tow_at(load, TOW_PARENT), TOW_BEGAN | TOW_WAS_DUE);
    }
    tow_inside++;
    const uintptr_t answer = tow_x4.step(self, time);
    tow_inside--;
    const double now = tow_time(TOW_TLS_TIME), before = tow_time(TOW_TLS_PREVIOUS);
    LONG64 bits;
    memcpy(&bits, &before, 8);
    if (InterlockedCompareExchange64(&tow_last_time, 0, 0) != bits) {
        InterlockedIncrement64(&tow_clock);
    }
    memcpy(&bits, &now, 8);
    InterlockedExchange64(&tow_step_time, bits);
    return answer;
}
/* A change of space: X4 turns the stored state from the old space into the new one. */
static uintptr_t tow_space_hook(void *self, void *from, void *to) {
    void *tug = tow_on ? tow_x4.tug((unsigned char *)self + TOW_TUG) : NULL;
    const uint32_t was = tug && tow_due(self, tug) ? TOW_WAS_DUE : 0u;
    if (tug && from && was) {
        const double now = tow_time(TOW_TLS_TIME);
        tow_from_tug(self, tug, now, from);
        InterlockedIncrement64(&tow_spaces);
        tow_compare(self, tug, now, from);
        tow_still(self);
    }
    tow_inside++;
    const uintptr_t answer = tow_x4.space(self, from, to);
    tow_inside--;
    if (tug) {
        tow_tell(self, tug, to, TOW_MOVED | was);
    }
    return answer;
}

/* For the row: the load, and the spin it would have flown on with (perf/sector_owner/tows.rs). */
#ifdef X4_RUST_BRIDGE
extern void x4sown_tow_put(const void *load, uint32_t spin);
#else
static uint32_t test_tow_put, test_tow_put_spin; /* tests: how many, and what was told last */
static void x4sown_tow_put(const void *load, uint32_t spin) {
    test_tow_put += load != NULL;
    test_tow_put_spin = spin;
}
#endif
/* The load is put at a place, by a warp or by its own step and change of space: X4 writes the place and this moment
 * as the clock. One that answered from its tug until now does so still (the head). */
static uintptr_t tow_place_hook(void *place, const float *pose, double time) {
    static const double begins = TOW_BEGINS;
    int32_t moved;
    double clock;
    memcpy(&moved, (unsigned char *)place - 4, 4);
    unsigned char *const self = (unsigned char *)place - moved - TOW_PLACE;
    memcpy(&clock, self + TOW_CLOCK, 8);
    void *tug = tow_on > 1 && clock != 0.0 ? tow_x4.tug(self + TOW_TUG) : NULL;
    const int waits = tug && tow_due(self, tug);
    const uintptr_t answer = tow_x4.place(place, pose, time);
    if (waits) {
        memcpy(self + TOW_CLOCK, &begins, 8);
        x4sown_tow_put(tow_at(self, TOW_LOAD), tow_most_spin(self));
    }
    void *load = tow_on > 1 && !tow_inside ? tow_at(self, TOW_LOAD) : NULL;
    if (load) {
        tow_tell(self, tug, tow_at(load, TOW_PARENT),
                 (waits ? TOW_PUT | TOW_WAS_DUE : TOW_STAYED) | (clock == 0.0 ? TOW_WAS_NEW : 0u));
    }
    return answer;
}

/* ---- Install, check, restore ---- */

static void *tow_hook(unsigned i) {
    void *const hooks[TOW_SLOTS] = {(void *)tow_pose_hook, (void *)tow_speed_hook, (void *)tow_box_hook,
                                    (void *)tow_step_hook, (void *)tow_space_hook,
                                    (void *)tow_place_hook};
    return hooks[i];
}
/* What takes a place has a table of its own, and another X4 has it elsewhere than the controller's. */
static unsigned char *tow_table(unsigned i) {
    return i == TOW_SLOT_PLACE ? X4P(TOW_PLACE_VTABLE) : X4P(TOW_VTABLE);
}
/* 0 X4's, 1 ours, -1 anything else. */
static int tow_slot_state(unsigned i) {
    void *now = NULL;
    if (!read_local(tow_table(i) + tow_slots[i].slot, &now, 8)) {
        return -1;
    }
    return now == (void *)X4P(tow_slots[i].function) ? 0 : now == tow_hook(i) ? 1 : -1;
}
static int tow_swap(unsigned i, void *expected, void *value) {
    unsigned char *p = tow_table(i) + tow_slots[i].slot;
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
static int tow_pins_ok(void) {
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        if (tow_slot_state(i) != 0 ||
            !hash_ok(X4P(tow_slots[i].function), tow_slots[i].size, tow_slots[i].sha)) {
            return 0;
        }
    }
    return hash_ok(X4P(tow_tug_pin.function), tow_tug_pin.size, tow_tug_pin.sha);
}
static void tow_restore(void) {
    tow_last_time = 0; /* the next world's first tick notes its own */
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        if (tow_slot_state(i) == 1) {
            (void)tow_swap(i, tow_hook(i), X4P(tow_slots[i].function));
        }
    }
}
/* A one-digit environment variable, or `unset`. */
static unsigned tow_switch(const char *name, unsigned unset) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA(name, value, sizeof(value));
    return got == 1 && value[0] >= '0' && value[0] <= '9' ? (unsigned)(value[0] - '0') : unset;
}
/* UI thread, before the first frame (sinit_arm). */
static int tow_arm(unsigned slot) {
    if (!tow_pins_ok()) {
        return 0;
    }
    tow_x4.pose = (tow_pose_fn)(void *)X4P(tow_slots[TOW_SLOT_POSE].function);
    tow_x4.speed = (tow_speed_fn)(void *)X4P(tow_slots[TOW_SLOT_SPEED].function);
    tow_x4.box = (tow_box_fn)(void *)X4P(tow_slots[TOW_SLOT_BOX].function);
    tow_x4.step = (tow_step_fn)(void *)X4P(tow_slots[TOW_SLOT_STEP].function);
    tow_x4.space = (tow_space_fn)(void *)X4P(tow_slots[TOW_SLOT_SPACE].function);
    tow_x4.place = (tow_place_fn)(void *)X4P(tow_slots[TOW_SLOT_PLACE].function);
    tow_x4.tug = (void *(*)(void *))(void *)X4P(TOW_GET_TUG);
    tow_x4.transform = (tow_transform_fn)(void *)X4P(TOW_TRANSFORM);
    tow_x4.velocity = (tow_velocity_fn)(void *)X4P(TOW_VELOCITY);
    tow_asked = tow_kept = tow_starts = tow_spaces = tow_boxes = tow_differ = 0;
    tow_step_time = tow_last_time = tow_early = tow_clock = tow_read = tow_idle = 0;
    tow_on = (int)tow_switch("X4MP_TOW_STATE", 2u);
    tow_on = tow_on > 2 ? 2 : tow_on;
    tow_ask_late = slot && tow_switch("X4MP_TOW_ASK", 0u) == slot;
    /* Off, and nobody's test: X4 as it was. Off with the test: every client's slots, for the digest. */
    tow_hooked = tow_on || tow_switch("X4MP_TOW_ASK", 0u);
    if (!tow_hooked) {
        return 1;
    }
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        if (!tow_swap(i, X4P(tow_slots[i].function), tow_hook(i))) {
            tow_restore();
            return 0;
        }
    }
    return 1;
}
static int tow_owned(void) {
    for (unsigned i = 0; i < TOW_SLOTS; i++) {
        if (tow_slot_state(i) != tow_hooked) {
            return 0;
        }
    }
    return 1;
}
