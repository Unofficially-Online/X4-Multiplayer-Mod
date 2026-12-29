#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: STEER, STEERPT, UNDK and the steering capture (version 9). Included by
 * session/join/join_world.h only. */

/* ---- STEER and STEERPT (version 9) ---- */

/* A steering model's scalars and vectors' x, y, z lanes, its two IDs as portable IDs, its behaviours by class
 * (the fields each constructor writes) and its path's points (STEERPT). A load builds a new model and new
 * behaviours, with their own draws and times. Not carried, counted: the avoidance cache (the joiner's model
 * refreshes it at its first step), a pending path job (steer job), a behaviour class this build does not know
 * (steer other). */
#define JOIN_STEER_VTABLE 0x2c4e9c8u /* U::Path::SteeringFlightControlModel */
#define JOIN_STEER_IDS_AT0 0x60u /* the target's runtime ID (SetState's third argument) */
#define JOIN_STEER_IDS_AT1 0x80u /* the runtime ID of the target's ancestor of class 0x49 */
#define JOIN_STEER_BEHAVIOURS 0x70u /* the active behaviour, then the default one */
#define JOIN_STEER_CONTACTS 0x90u /* the avoidance cache: {begin, end, capacity} of 0x80-byte contacts */
#define JOIN_STEER_CONTACT 0x80u
#define JOIN_STEER_PATH 0x360u /* {begin, end, capacity} of 0x90-byte FlightPoints */
#define JOIN_STEER_JOB_AT 0x388u /* the pending async path job (0 none) */
#define JOIN_STEER_LIST 2u /* STEERPT's points: ROUTE point records with list 2 */
/* join_steer_range: session/join/join_world/types.h */
#define JOIN_STEER_NRANGES 14u /* the facts table steering_flight_control_model.step_state */
/* in Rust: x4 facts (port_tail_join.facts), read by steers_carry.rs */
static const join_steer_range join_steer_ranges[JOIN_STEER_NRANGES] = {
        {0x20, 0x40, 1},  {0x68, 8, 0},     {0xa8, 12, 0},    {0xb8, 0x60, 0}, {0x120, 0xa0, 1},
        {0x1c0, 8, 0},    {0x1d0, 0x20, 0}, {0x1f0, 0x80, 1}, {0x270, 4, 0},   {0x280, 0x80, 1},
        {0x330, 0x14, 0}, {0x350, 0x10, 1}, {0x378, 9, 0},    {0x390, 8, 0}};
#endif /* X4MP_RUST_JOIN_WORLD */
/* Shared with load_steer (x4/loading/steer_fields.h) even when the join capture uses Rust. */
#ifndef JOIN_STEER_NCLASSES
#define JOIN_STEER_NCLASSES 47u /* the steering behaviours with a constructor_fields facts table */
#endif
/* in Rust: x4 facts (port_tail_join.facts), read by steers_carry.rs */
typedef struct {
    uint32_t vtable;
    uint32_t n;
    join_steer_range r[6];
} join_steer_class;
/* The behaviour classes and the fields their constructors write and their steps read: every kind X4's factory
 * (0xec54b0) makes, but the two of a docking path (UNDK carries them). */
static const join_steer_class join_steer_classes[JOIN_STEER_NCLASSES] = {
        /* GenericSteeringBehaviour (0x20 bytes) */
        {0x2c4edc0u, 2, {{0x10, 2, 0}, {0x18, 1, 0}}},
        /* DogfightBehaviour1 (0x80 bytes) */
        {0x2c4dc30u, 3, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 0x18, 0}}},
        /* ChaseBehaviour (0xa0 bytes: DogfightBehaviour1's fields and more) */
        {0x2c4e840u, 5, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 0x18, 0}, {0x80, 0xc, 0}, {0x90, 8, 0}}},
        /* GainDistanceBehaviour (0x28 bytes) */
        {0x2c4dab0u, 3, {{0x10, 2, 0}, {0x18, 5, 0}, {0x20, 8, 0}}},
        /* EvasiveSimpleSteeringBehaviour (0x70 bytes) */
        {0x2c4d288u, 3, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 10, 0}}},
        /* SpiralBehaviour (0x30 bytes): its creation time, the weave's phase, and a thread draw, its
         * direction */
        {0x2c4e3c0u, 4, {{0x10, 2, 0}, {0x18, 4, 0}, {0x20, 8, 0}, {0x28, 1, 0}}},
        /* The factory's other constructors that draw. DogfightBehaviour2 (0x90 bytes): a sign, its time */
        {0x2c4db70u, 5, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 0x18, 0}, {0x80, 4, 0}, {0x88, 8, 0}}},
        /* CrazyIvanBehaviour (0x50 bytes): its phase, its time, two drawn times, a drawn direction, and the
         * point its step chooses at the second time and flies at until the third */
        {0x2c4dcf0u, 5, {{0x10, 2, 0}, {0x18, 4, 0}, {0x20, 0x18, 0}, {0x38, 1, 0}, {0x40, 0x10, 1}}},
        /* EvasiveRandomSteeringBehaviour (0x70 bytes: EvasiveSimple's fields) */
        {0x2c4d1c8u, 3, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 10, 0}}},
        /* EvasiveSpiralSteeringBehaviour (0x48 bytes): its start time, three doubles, three floats, two bytes
         * (the two behind them stay the memory's) */
        {0x2c4d048u, 4, {{0x10, 2, 0}, {0x18, 0x20, 0}, {0x38, 0xc, 0}, {0x44, 2, 0}}},
        /* ParallelPathSteeringBehaviour (0x40 bytes): a drawn offset */
        {0x2c4f0c0u, 3, {{0x10, 2, 0}, {0x20, 0x10, 1}, {0x30, 4, 0}}},
        /* FrontalCapitalCombatSteeringBehaviour (0x50 bytes): a drawn time */
        {0x2c4ed00u, 5, {{0x10, 2, 0}, {0x18, 4, 0}, {0x20, 0x10, 0}, {0x30, 0x10, 1}, {0x40, 1, 0}}},
        /* MiningBehaviour (0x60 bytes): a drawn sign */
        {0x2c4e6c0u, 3, {{0x10, 2, 0}, {0x18, 8, 0}, {0x20, 0x40, 1}}},
        /* The big ships' attacks. +0x18 is the distance the ship keeps: 2,000 from the constructor, then the
         * turrets' range once X4 answers the request (slot 10); +0x1c and +0x10 are its step's flags.
         * KeepInRangeCapitalCombatSteeringBehaviour (0x20 bytes) */
        {0x2c4f3c0u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        /* BroadsideCapitalCombatSteeringBehaviour, its left and its right one (0x20 bytes each) */
        {0x2c4ec38u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        {0x2c4eb70u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        {0x2c4eaa8u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        /* BigFightBehaviour (0x90 bytes: DogfightBehaviour1's fields, a distance and a flag) */
        {0x2c4ee80u, 4, {{0x10, 2, 0}, {0x20, 0x40, 1}, {0x60, 0x18, 0}, {0x80, 5, 0}}},
        /* The rest of the factory's kinds. A fresh load made them anew: a ship in the middle of an evasive
         * loop began it again on the joiner's PC alone. */
        /* EvasiveLoopBehaviour: its start time, its length and its speed */
        {0x2c4d348u, 2, {{0x10, 2, 0}, {0x18, 0x10, 0}}},
        /* EvasiveRollSteeringBehaviour: EvasiveSpiral's fields */
        {0x2c4d108u, 4, {{0x10, 2, 0}, {0x18, 0x20, 0}, {0x38, 0xc, 0}, {0x44, 2, 0}}},
        /* AttackRunSteeringBehaviour: whether it turns away; no step reads its two matrices */
        {0x2c51b58u, 2, {{0x10, 2, 0}, {0xa0, 1, 0}}},
        /* CloseToObjectSteeringBehaviour */
        {0x2c4f180u, 1, {{0x10, 2, 0}}},
        /* DevelopmentSteeringBehaviour: no step reads its other fields */
        {0x2c4f240u, 1, {{0x10, 2, 0}}},
        /* DockBehaviour: its phase, distance, axis and place */
        {0x2c4dff0u, 4, {{0x10, 2, 0}, {0x18, 2, 0}, {0x1c, 4, 0}, {0x20, 0x50, 1}}},
        /* HighspeedDockBehaviour */
        {0x2c4d790u, 1, {{0x10, 2, 0}}},
        /* DroneAttachBehaviour */
        {0x2c4e480u, 3, {{0x10, 2, 0}, {0x18, 1, 0}, {0x20, 1, 0}}},
        /* DroneLaunchBehaviour */
        {0x2c4e540u, 1, {{0x10, 2, 0}}},
        /* FollowBehaviour */
        {0x2c4e240u, 1, {{0x10, 2, 0}}},
        /* GuidedMissileSteeringBehaviour: two distances, a countdown and a flag */
        {0x2c4f000u, 2, {{0x10, 2, 0}, {0x18, 0xd, 0}}},
        /* HalfLoopBehaviour: its phase, two angles and the ship's own flags */
        {0x2c4e300u, 2, {{0x10, 2, 0}, {0x18, 0x11, 0}}},
        /* HardBrakingBehaviour */
        {0x2c4ddb0u, 2, {{0x10, 2, 0}, {0x18, 4, 0}}},
        /* KhaakBehaviour: its phase */
        {0x2c4d610u, 2, {{0x10, 2, 0}, {0x18, 4, 0}}},
        /* LaserTowerBehaviour */
        {0x2c4d550u, 1, {{0x10, 2, 0}}},
        /* FullLoopBehaviour: HalfLoop's fields */
        {0x2c4e180u, 2, {{0x10, 2, 0}, {0x18, 0x11, 0}}},
        /* MineSteeringBehaviour */
        {0x2c4d408u, 1, {{0x10, 2, 0}}},
        /* ObserveBehaviour: three vectors of its last step and a distance */
        {0x2c4e780u, 4, {{0x10, 2, 0}, {0x18, 1, 0}, {0x20, 0x30, 1}, {0x50, 4, 0}}},
        /* PickupBehaviour: where the thing to pick up was */
        {0x2c4ef40u, 4, {{0x10, 2, 0}, {0x18, 1, 0}, {0x20, 0x40, 1}, {0x60, 9, 0}}},
        /* PlayerAutoPilotBehaviour */
        {0x2c51a98u, 1, {{0x10, 2, 0}}},
        /* PlayerAutoPilotBehaviour2: its target's box, place and runtime ID */
        {0x2c4d6d0u,
         6,
         {{0x10, 2, 0}, {0x18, 1, 0}, {0x20, 0x20, 1}, {0x40, 4, 0}, {0x50, 0x40, 1}, {0x90, 0xe, 0}}},
        /* RacingSteeringBehaviour */
        {0x2c4f300u, 1, {{0x10, 2, 0}}},
        /* RollClockwiseBehaviour: the ship's own flags */
        {0x2c519d0u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        /* RollCounterClockwiseBehaviour: the ship's own flags */
        {0x2c51908u, 2, {{0x10, 2, 0}, {0x18, 5, 0}}},
        /* BoardingPodBehaviour */
        {0x2c4cf88u, 1, {{0x10, 2, 0}}},
        /* RunAwayBehaviour */
        {0x2c4e600u, 2, {{0x10, 2, 0}, {0x18, 1, 0}}},
        /* SteerClearBehaviour: the way out and its side */
        {0x2c4de70u, 4, {{0x10, 2, 0}, {0x18, 1, 0}, {0x20, 0x10, 1}, {0x30, 1, 0}}},
        /* SwarmDroneBehaviour */
        {0x2c4d9f0u, 1, {{0x10, 2, 0}}},
        /* UndockBehaviour */
        {0x2c4df30u, 1, {{0x10, 2, 0}}}};
#ifndef X4MP_RUST_JOIN_WORLD
static __attribute__((unused)) unsigned join_steer_bytes(const join_steer_range *r, unsigned n) {
    unsigned b = 0;
    for (unsigned i = 0; i < n; i++) {
        b += r[i].vectors ? r[i].len / 16u * 12u : r[i].len;
    }
    return b;
}
static int join_steer_class_of(uint32_t vtable) {
    for (unsigned c = 0; c < JOIN_STEER_NCLASSES; c++) {
        if (join_steer_classes[c].vtable == vtable) {
#ifdef JW_PLANT_R1CLASS
            return -1;
#else
            return (int)c;
#endif
        }
    }
    return -1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
/* Shared with load_steer even when the join capture uses Rust. Copy a model or behaviour in range order. */
static int join_steer_read(const unsigned char *at, const join_steer_range *r, unsigned n,
                           unsigned char *out) {
    unsigned o = 0;
    for (unsigned i = 0; i < n; i++) {
        if (!r[i].vectors) {
            if (!join_read(at + r[i].at, out + o, r[i].len)) {
                return 0;
            }
            o += r[i].len;
            continue;
        }
        for (unsigned v = 0; v < r[i].len / 16u; v++, o += 12) {
            if (!join_read(at + r[i].at + 16u * v, out + o, 12)) {
                return 0;
            }
        }
    }
    return 1;
}
/* An object byte's place among the carried bytes of these ranges; -1: not carried. */
static int join_steer_place(const join_steer_range *r, unsigned n, unsigned at) {
    unsigned o = 0;
    for (unsigned i = 0; i < n; i++) {
        if (at >= r[i].at && at < (unsigned)r[i].at + r[i].len) {
            const unsigned k = at - r[i].at;
            if (!r[i].vectors) {
                return (int)(o + k);
            }
            return k % 16u < 12u ? (int)(o + k / 16u * 12u + k % 16u) : -1;
        }
        o += r[i].vectors ? r[i].len / 16u * 12u : r[i].len;
    }
    return -1;
}
#define JOIN_STEER_HALF_LOOP X4_RVA_HALF_LOOP_BEHAVIOUR_VTABLE
#define JOIN_STEER_FULL_LOOP X4_RVA_FULL_LOOP_BEHAVIOUR_VTABLE
#define JOIN_STEER_CRAZY_IVAN X4_RVA_CRAZY_IVAN_BEHAVIOUR_VTABLE /* its fields: phase, times, side, point */
#define JOIN_STEER_OBSERVE X4_RVA_OBSERVE_BEHAVIOUR_VTABLE
#define JOIN_STEER_OBSERVE_FRESH 0x501502f9u /* what its constructor writes at +0x30 */
#define JOIN_STEER_AUTOPILOT X4_RVA_PLAYER_AUTO_PILOT_BEHAVIOUR2_VTABLE
#define JOIN_STEER_AUTOPILOT_TARGET 0x90u /* the runtime ID its box and place belong to */
/* A behaviour's carried bytes, the same on every PC. A loop's two angles, an observer's first vector and a
 * CrazyIvan's point hold the memory's old bytes until a step sets them: zeros till then. The autopilot's runtime
 * ID is this process's: 1 when it is its model's target, else 0 (X4 then looks it up again in the next step). */
static int join_steer_state(const unsigned char *at, const join_steer_class *k, unsigned char *out) {
    if (!join_steer_read(at, k->r, k->n, out)) {
        return 0;
    }
    uint32_t word = 0;
    if (k->vtable == JOIN_STEER_HALF_LOOP || k->vtable == JOIN_STEER_FULL_LOOP) {
        memcpy(&word, out + join_steer_place(k->r, k->n, 0x18), 4);
        if (!word) {
            memset(out + join_steer_place(k->r, k->n, 0x1c), 0, 8);
        }
    } else if (k->vtable == JOIN_STEER_CRAZY_IVAN) {
        memcpy(&word, out + join_steer_place(k->r, k->n, k->r[1].at), 4);
        if (!word) {
            memset(out + join_steer_place(k->r, k->n, k->r[4].at), 0, 12);
        }
    } else if (k->vtable == JOIN_STEER_OBSERVE) {
        memcpy(&word, out + join_steer_place(k->r, k->n, 0x30), 4);
        if (word == JOIN_STEER_OBSERVE_FRESH) {
            memset(out + join_steer_place(k->r, k->n, 0x20), 0, 12);
        }
    } else if (k->vtable == JOIN_STEER_AUTOPILOT) {
        unsigned char *own = out + join_steer_place(k->r, k->n, JOIN_STEER_AUTOPILOT_TARGET), *model = NULL;
        uint64_t id = 0, target = 0;
        memcpy(&id, own, 8);
        if (id && (!join_read(at + 8, &model, 8) || !model ||
                   !join_read(model + JOIN_STEER_IDS_AT0, &target, 8))) {
            return 0;
        }
        id = id && id == target;
        memcpy(own, &id, 8);
    }
    return 1;
}
#ifndef X4MP_RUST_JOIN_WORLD
static int join_poke(uintptr_t at, const void *want, size_t n); /* the joiner's write, in the second half */
/* in Rust: session/join/join_world/steer_capture.rs */
/* The carried bytes back into `at` (the joiner's); 1 when one differed. */
static int join_steer_write(unsigned char *at, const join_steer_range *r, unsigned n,
                            const unsigned char *in) {
    unsigned o = 0;
    int changed = 0;
    for (unsigned i = 0; i < n; i++) {
        if (!r[i].vectors) {
            changed |= join_poke((uintptr_t)at + r[i].at, in + o, r[i].len);
            o += r[i].len;
            continue;
        }
        for (unsigned v = 0; v < r[i].len / 16u; v++, o += 12) {
            changed |= join_poke((uintptr_t)at + r[i].at + 16u * v, in + o, 12);
        }
    }
    return changed;
}
static __attribute__((unused)) int join_steer_zero(const unsigned char *p, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (p[i]) {
            return 0;
        }
    }
    return 1;
}
/* The wander's two angles. They start at 0 on every PC (determinism/flight, 6 Dec) and move by the Agent's keyed draws,
 * so the session has one pair: carried as every other word of the model. (Until 25 Dec the record held zeros, from the time
 * when they were each process's own.) */
#define JOIN_STEER_LOCAL 0x33cu
#define JOIN_STEER_LOCAL_LEN 8u
/* in Rust: session/join/join_world/steer_capture.rs */
/* A model byte's place among the carried bytes; -1: not carried. */
static __attribute__((unused)) int join_steer_packed_at(unsigned at) { /* for the tests */
    return join_steer_place(join_steer_ranges, JOIN_STEER_NRANGES, at);
}
/* in Rust: session/join/join_world/shapes_flight.rs */
/* A STEERPT point record as ROUTE's points are (join_route_shape), list 2. */
static int join_steer_point_shape(const join_route_rec *p, uint64_t portable, uint32_t index) {
    static const unsigned char zero[0x40];
    if (p->portable != portable || p->kind != JOIN_ROUTE_POINT || p->list != JOIN_STEER_LIST ||
        p->index != index || p->reserved ||
        (p->flags & ~(3u | JOIN_ROUTE_SUB | JOIN_ROUTE_CONN | JOIN_ROUTE_SUB_CONN)) || p->ref[2] ||
        p->ref[3] || p->ref[4] || p->data[0x48 + 0xf] || (p->ref[0] && (p->flags & 1u)) ||
        (p->ref[1] && (p->flags & 2u))) {
        return 0;
    }
    if (!(p->flags & JOIN_ROUTE_SUB) &&
        (p->ref[1] || (p->flags & (2u | JOIN_ROUTE_SUB_CONN)) || memcmp(p->data + 0x68, zero, 0x40))) {
        return 0;
    }
    return 1;
}
/* in Rust: session/join/join_world/shapes_flight.rs */
/* STEER: exactly one record per FLIGHT record of a steering model, in its order; unused bytes 0; a
 * behaviour's state only as its class carries it; an ID beside its unmapped bit refused. STEERPT: exactly the
 * points each names (none when flagged). */
static int join_steer_shape(const join_flight_rec *f, uint32_t nf, const join_steer_rec *s, uint32_t ns,
                            const join_route_rec *p, uint32_t np) {
    const unsigned model = join_steer_bytes(join_steer_ranges, JOIN_STEER_NRANGES);
    uint32_t k = 0, j = 0;
    for (uint32_t i = 0; i < nf; i++) {
        if (f[i].kind != JOIN_STEER_VTABLE) {
            continue;
        }
        if (k >= ns) {
            return 0;
        }
        const join_steer_rec *r = &s[k++];
        if (r->portable != f[i].portable || r->kind != JOIN_STEER_VTABLE || r->reserved ||
            (r->flags & ~63u) || !join_steer_zero(r->model + model, JOIN_STEER_MODEL - model)) {
            return 0;
        }
        for (unsigned slot = 0; slot < 2; slot++) {
            if (r->ref[slot] && (r->flags >> slot & 1u)) {
                return 0;
            }
        }
        for (unsigned b = 0; b < 2; b++) {
            const int c = r->behaviour[b] ? join_steer_class_of(r->behaviour[b]) : -1,
                      uncarried = (r->flags & (JOIN_STEER_UNCARRIED0 << b)) != 0;
            if (!r->behaviour[b] && uncarried) {
                return 0;
            }
            if (r->behaviour[b] && (c < 0) != uncarried) {
                return 0;
            }
            const unsigned used =
                    c < 0 ? 0u : join_steer_bytes(join_steer_classes[c].r, join_steer_classes[c].n);
            if (!join_steer_zero(r->state[b] + used, JOIN_STEER_STATE - used)) {
                return 0;
            }
        }
        if (r->flags & JOIN_STEER_POINTS) {
            continue;
        }
        if (r->points > JOIN_ROUTE_POINTS) {
            return 0;
        }
        for (uint32_t q = 0; q < r->points; q++, j++) {
            if (j >= np || !join_steer_point_shape(&p[j], r->portable, q)) {
                return 0;
            }
        }
    }
    return k == ns && j == np;
}
/* in Rust: session/join/join_world/steer_capture.rs */
static int join_steer_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_steer_rec *)a)->portable, y = ((const join_steer_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* in Rust: session/join/join_world/state.rs */
/* The saver: a steering model's STEER record and its path's STEERPT points. 0 with join_fault. The points'
 * scratch stays C (the Rust saver reaches it by import). */
static join_route_rec join_steer_points[JOIN_ROUTE_POINTS];

/* ---- UNDK: the undock path behaviour ---- */

/* A shipyard container's UndockPathBehaviour, which a load constructs afresh in the middle of an undock, so
 * the joiner restarted the undock a tick late. Its ID rides as a portable ID, its embedded vtables as RVAs;
 * the heap pointer at its end stays the joiner's. Status undk=on:written:equal:missing:unmapped. */
#define JOIN_UNDK_VTABLE 0x2c4e0b0u
/* the C twin's only */
static uint64_t join_runtime_of(const join_tables *mine, uint64_t portable); /* the second half */
static unsigned char *join_nav_agent(const unsigned char *object); /* agent.h */
#define JOIN_UNDK_FROM 0x10u
/* in Rust: session/join/join_world/state.rs */
static int join_undk_on;
static uint64_t join_undk_written, join_undk_equal, join_undk_missing, join_undk_unmapped;
static uint32_t join_undk_capn;
/* A docking ship uses the base class. Carry only +0x10..+0xcf in the fixed-size UNDK record (the switch and its
 * counters: types.h, both builds). */
#define JOIN_DOCKP_VTABLE 0x2c4d850u
#define JOIN_DOCKP_BYTES 0xc0u
/* in Rust: session/join/join_world/steer_capture.rs */
static const unsigned join_undk_vt_at[2] = {
        0x38u, 0x98u}; /* the embedded objects' vtables when set (offsets in the behaviour) */
/* The two qwords hold an image vtable on some containers and a float on others. Flags: 2 or 4, the slot rides
 * raw; 8 or 16, a heap pointer (an aligned value above 4 GB), where the joiner keeps its own. */
enum {
    JOIN_UNDK_RAW = 2u,
    JOIN_UNDK_HEAP = 8u,
    JOIN_UNDK_DOCK = 0x20u
};
/* in Rust: session/join/join_world/steer_capture.rs */
static int join_undk_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_undk_rec *)a)->portable, y = ((const join_undk_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_undk_push(join_tables *t, const unsigned char *behaviour, uint64_t portable, int dock) {
    join_undk_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    uint64_t id = 0;
    uint32_t f = 0;
    if (!join_read(behaviour + JOIN_UNDK_FROM, r.state, dock ? JOIN_DOCKP_BYTES : JOIN_UNDK_BYTES)) {
        return 1;
    }
    if (dock) {
        r.flags |= JOIN_UNDK_DOCK;
    }
    memcpy(&id, r.state + 8, 8);
    memset(r.state + 8, 0, 8);
    if (id) {
        r.ref = join_route_portable(id, &f, 0);
        if (!r.ref) {
            r.flags |= 1u;
        }
    }
    /* An image pointer rides as its RVA, a heap pointer is left (flags 8 << k), any other value raw (2 << k).
     */
    for (unsigned k = 0; k < 2; k++) {
        uintptr_t v = 0;
        memcpy(&v, r.state + join_undk_vt_at[k] - JOIN_UNDK_FROM, 8);
        uint64_t keep;
        if (v >= (uintptr_t)image && X4R(v) < JOIN_FLIGHT_IMAGE) {
            keep = (uint64_t)(X4R(v));
        } else if (v >= 0x100000000ull && v < 0x7fffffffffffull && !(v & 7u)) {
            /* the heap lies above 4 GB */
            keep = 0;
            r.flags |= JOIN_UNDK_HEAP << k;
        } else {
            keep = v;
            r.flags |= JOIN_UNDK_RAW << k;
        }
        memcpy(r.state + join_undk_vt_at[k] - JOIN_UNDK_FROM, &keep, 8);
    }
    return JOIN_PUSH(t->undk, t->nundk, join_undk_capn, r);
}
/* One record into a behaviour of the class: 1 written, 0 equal, -1 its ID unmapped (left). */
static int join_undk_write(unsigned char *behaviour, const join_undk_rec *r, const join_tables *mine) {
    unsigned char want[JOIN_UNDK_BYTES];
    memcpy(want, r->state, sizeof(want));
    uint64_t runtime = 0;
    if (r->flags & 1u) {
        return -1;
    }
    if (r->ref && !(runtime = join_runtime_of(mine, r->ref))) {
        return -1;
    }
    memcpy(want + 8, &runtime, 8);
    for (unsigned k = 0; k < 2; k++) {
        unsigned char *slot = want + join_undk_vt_at[k] - JOIN_UNDK_FROM;
        uint64_t rva = 0;
        uintptr_t v;
        memcpy(&rva, slot, 8);
        if (r->flags & (JOIN_UNDK_RAW << k)) {
            continue; /* the session's value as it was */
        }
        if (r->flags & (JOIN_UNDK_HEAP << k)) {
            /* the joiner's own */
            if (!join_read(behaviour + join_undk_vt_at[k], &v, 8)) {
                return -1;
            }
        } else {
            v = rva ? (uintptr_t)X4P((uintptr_t)rva) : 0;
        }
        memcpy(slot, &v, 8);
    }
    size_t n = (r->flags & JOIN_UNDK_DOCK) ? JOIN_DOCKP_BYTES : JOIN_UNDK_BYTES;
    return join_poke((uintptr_t)(behaviour + JOIN_UNDK_FROM), want, n);
}
static void join_admit_undk(const join_tables *s, const join_tables *mine) {
    join_undk_written = join_undk_equal = join_undk_missing = join_undk_unmapped = 0;
    join_dockp_written = join_dockp_equal = join_dockp_missing = join_dockp_unmapped = 0;
    for (uint32_t i = 0; i < s->nundk; i++) {
        const join_undk_rec *r = &s->undk[i];
        const int dock = (r->flags & JOIN_UNDK_DOCK) != 0;
        if (dock ? !join_dockp_on : !join_undk_on) {
            continue;
        }
        unsigned char *object = join_object(join_runtime_of(mine, r->portable)),
                      *agent = object ? join_nav_agent(object) : NULL, *model = NULL, *beh = NULL;
        uintptr_t mvt = 0, bvt = 0;
        if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model ||
            !join_read(model, &mvt, 8) || mvt != (uintptr_t)X4P(JOIN_STEER_VTABLE) ||
            !join_read(model + JOIN_STEER_BEHAVIOURS, &beh, 8) || !beh || !join_read(beh, &bvt, 8) ||
            bvt != (uintptr_t)X4P(dock ? JOIN_DOCKP_VTABLE : JOIN_UNDK_VTABLE)) {
#ifdef JW_PLANT_R1UNDK
            ++*(dock ? &join_dockp_unmapped : &join_undk_unmapped);
#else
            ++*(dock ? &join_dockp_missing : &join_undk_missing);
#endif
            continue;
        }
        const int w = join_undk_write(beh, r, mine);
        if (w < 0) {
            ++*(dock ? &join_dockp_unmapped : &join_undk_unmapped);
        } else if (w) {
            ++*(dock ? &join_dockp_written : &join_undk_written);
        } else {
            ++*(dock ? &join_dockp_equal : &join_undk_equal);
        }
    }
}
static int join_capture_steer(join_tables *t, const unsigned char *agent, const unsigned char *model,
                              uint64_t portable, uint32_t *scap, uint32_t *pcap) {
    join_steer_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    r.kind = JOIN_STEER_VTABLE;
    unsigned char *owner = NULL, *behaviour = NULL;
    uint64_t id = 0, n = 0, room = 0;
    uintptr_t v[3], job = 0, vtable = 0;
    uint32_t np = 0;
    if (!join_read(model + JOIN_FLIGHT_OWNER, &owner, 8) || owner != agent ||
        !join_steer_read(model, join_steer_ranges, JOIN_STEER_NRANGES, r.model)) {
        return join_note("steer,id=%llx,check=model", (unsigned long long)portable);
    }
    if (!join_read(model + JOIN_STEER_IDS_AT0, &id, 8)) {
        return join_note("steer,id=%llx,check=ids", (unsigned long long)portable);
    }
    r.ref[0] = join_route_portable(id, &r.flags, 0);
    if (!join_read(model + JOIN_STEER_IDS_AT1, &id, 8)) {
        return join_note("steer,id=%llx,check=ids", (unsigned long long)portable);
    }
    r.ref[1] = join_route_portable(id, &r.flags, 1);
    if (!join_flight_vector(model + JOIN_STEER_CONTACTS, JOIN_STEER_CONTACT, v, &n, &room)) {
        return join_note("steer,id=%llx,check=contacts", (unsigned long long)portable);
    }
    r.contacts = (uint16_t)(n > 0xffffu ? 0xffffu : n);
    if (!join_read(model + JOIN_STEER_JOB_AT, &job, 8)) {
        return join_note("steer,id=%llx,check=job", (unsigned long long)portable);
    }
    if (job) {
        r.flags |= JOIN_STEER_JOB;
    }
    for (unsigned b = 0; b < 2; b++) {
        if (!join_read(model + JOIN_STEER_BEHAVIOURS + 8u * b, &behaviour, 8)) {
            return join_note("steer,id=%llx,check=behaviour", (unsigned long long)portable);
        }
        if (!behaviour) {
            continue;
        }
        if (!join_read(behaviour, &vtable, 8) || vtable < (uintptr_t)image ||
            vtable >= (uintptr_t)X4P(JOIN_FLIGHT_IMAGE)) {
            return join_note("steer,id=%llx,check=behaviour_vtable,slot=%u", (unsigned long long)portable, b);
        }
        r.behaviour[b] = (uint32_t)(X4R(vtable));
        const int dock = r.behaviour[b] == JOIN_DOCKP_VTABLE && join_dockp_on;
        if (!b && (r.behaviour[b] == JOIN_UNDK_VTABLE || dock) &&
            !join_undk_push(t, behaviour, portable, dock)) {
            return join_note("memory"); /* UNDK */
        }
        const int c = join_steer_class_of(r.behaviour[b]);
        if (c < 0) {
            r.flags |= JOIN_STEER_UNCARRIED0 << b;
            continue;
        }
        if (!join_steer_state(behaviour, &join_steer_classes[c], r.state[b])) {
            return join_note("steer,id=%llx,check=behaviour_state,slot=%u", (unsigned long long)portable, b);
        }
    }
    if (!join_flight_vector(model + JOIN_STEER_PATH, JOIN_AGENT_WAYPOINT, v, &n, &room)) {
        return join_note("steer,id=%llx,check=path", (unsigned long long)portable);
    }
    r.points = (uint16_t)(n > 0xffffu ? 0xffffu : n);
    if (n > JOIN_ROUTE_POINTS) {
        r.flags |= JOIN_STEER_POINTS;
    }
    for (uint64_t k = 0; k < n && !(r.flags & JOIN_STEER_POINTS); k++) {
        unsigned char entry[JOIN_AGENT_WAYPOINT], sub[JOIN_ROUTE_SUBSIZE];
        uintptr_t subp = 0;
        uint64_t connection = 0;
        int got = join_route_entry(v[0] + (uintptr_t)k * JOIN_AGENT_WAYPOINT, entry, sub, &subp);
        if (!got) {
            return join_note("steer,id=%llx,check=point,index=%llu", (unsigned long long)portable,
                             (unsigned long long)k);
        }
        if (got < 0) {
            r.flags |= JOIN_STEER_POINTS;
            break;
        }
        join_route_rec *p = &join_steer_points[np++];
        memset(p, 0, sizeof(*p));
        p->portable = portable;
        p->kind = JOIN_ROUTE_POINT;
        p->list = JOIN_STEER_LIST;
        p->index = (uint16_t)k;
        memcpy(&id, entry + 0x10, 8);
        p->ref[0] = join_route_portable(id, &p->flags, 0);
        memcpy(&connection, entry + 0x18, 8);
        if (connection) {
            p->flags |= JOIN_ROUTE_CONN;
        }
        if (subp) {
            p->flags |= JOIN_ROUTE_SUB;
            memcpy(&id, sub + 0x10, 8);
            p->ref[1] = join_route_portable(id, &p->flags, 1);
            memcpy(&connection, sub + 0x18, 8);
            if (connection) {
                p->flags |= JOIN_ROUTE_SUB_CONN;
            }
        }
        join_route_pack(entry, subp ? sub : NULL, p->data);
    }
    if (r.flags & JOIN_STEER_POINTS) {
        np = 0;
    }
    if (!JOIN_PUSH(t->steer, t->nsteer, *scap, r)) {
        return join_note("memory");
    }
    for (uint32_t k = 0; k < np; k++) {
        if (!JOIN_PUSH(t->steerpt, t->nsteerpt, *pcap, join_steer_points[k])) {
            return join_note("memory");
        }
    }
    return 1;
}
#endif
