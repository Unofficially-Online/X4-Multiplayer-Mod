#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the object lookup, the offsets of versions 2 and 3, HEALTH, POSE and SHIELD. Included by
 * session/join/join_world.h only. */

/* ---- Offsets of the first sections (versions 2 and 3) ---- */

#define JOIN_HULL 0x280u
#define JOIN_SHIELD_GROUP 0x290u
#define JOIN_SHIELD_BEGIN 0x10u
#define JOIN_SHIELD_RATE 0x28u
#define JOIN_SHIELD_MAX 0x40u
#define JOIN_SHIELD_DELAY 0x48u
#define JOIN_SHIELD_FACTOR 0x50u
#define JOIN_SHIELD_VALUE 0x68u
#define JOIN_SHIELD_CHANGED 0x70u
/* the group's ShieldRechargeSource, whose second word is the group */
#define JOIN_SHIELD_SOURCE 0x90u
#define JOIN_SHIELD_MODS 0xa0u
#define JOIN_SHIELD_SOURCE_VT 0x2b19700u
#define JOIN_CONTROLLER 0x200u
#define JOIN_POSE_GETTER_10 0x10ba20u /* pose form 1: four vectors at controller+0x10 */
#define JOIN_POSE_GETTER_20 0x46ff70u /* pose form 2: four vectors at controller+0x20 */
/* U::LinearAccelerationController: pose form 3, its start transform at controller+0x20 */
#define JOIN_POSE_GETTER_LINEAR 0xe247a0u
/* U::LinearVelocityController, its base: the same */
#define JOIN_POSE_GETTER_LINEARV 0xe237c0u
/* U::LinearDecelerationController, a LinearVelocityController: the same */
#define JOIN_POSE_GETTER_LINEARD 0xe27580u
/* U::TargetSpeedController, a LinearAccelerationController: the same */
#define JOIN_POSE_GETTER_TSPEED 0xe25cd0u
#define JOIN_NAV_VTABLE 0x2c51158u
#define JOIN_WORLD_ROWS 2u /* sampled rows per kind at the admission */
#define JOIN_ATTENTION 0x1ecu /* the attention level SetAttention writes */
#define JOIN_ATTENTION_DUE 0x2e0u /* an Object's attention timer due */
/* while this byte is set, SetAttention(level 1) computes the level itself */
#define JOIN_ATTN_OWN 0xd1u
/* the level the renderer reads, in view cache 0; view 1 is one stride further */
#define JOIN_ATTN_VIEW 0x118u
#define JOIN_ATTN_VIEW_STRIDE 0x80u
/* in Rust: session/join/join_world/state.rs */
static int join_attn_states_on; /* native_gate_join_attn_states (ATTN set) */
static int join_attn_settled(unsigned char *object, uint32_t level);
#define JOIN_NAV_REFRESH 0xc0u /* the last refresh's game time */
#define JOIN_NAV_CURSOR 0xc8u /* the read selector at the last refresh: 0, 1, or 2 for none */
/* the parameter refresh's due and its enable (determinism/navigation/nav_cadence.h) */
#define JOIN_NAV_PARAMS_DUE 0xd0u
#define JOIN_NAV_PARAMS_ON 0xd8u
/* the obstacle probe's due and enable, in the controller's probe block */
#define JOIN_NAV_PROBE_DUE 0x3e0u
#define JOIN_NAV_PROBE_ON 0x3e8u
/* the shield modifiers' three factors (determinism/physics/shield_state.h) */
#define JOIN_SHIELD_MOD_FACTORS 0x18u

/* ---- The object lookup ---- */
#endif

#ifndef X4MP_RUST_JOIN_WORLD
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_kept_dead(uint64_t runtime, uintptr_t object);
#endif
/* X4's component lookup; tests replace it and its map. */
typedef void *(*join_find_fn)(void *map, uint64_t runtime, unsigned mode);
/* in Rust: session/join/join_world/state.rs */
static join_find_fn join_world_find;
static void *join_world_map;
/* in Rust: a hub in session/join/join_world/state.rs (None: the neighbour's call) */
/* The joiner's own (runtime, portable) pairs, built as the saver's IDS section; tests replace it. */
static int join_capture_ids(join_tables *t);
static int (*join_world_ids)(join_tables *) = join_capture_ids;
/* in Rust: session/join/join_world/object_find.rs */
/* An object by runtime ID through X4's registry; NULL when it is absent or holds another ID. `mode`: the marks its
 * entry must bear, 4 a component's (its constructor's), 0 any (a story script's cue has none but "used"). */
static unsigned char *join_object_of(uint64_t runtime, unsigned mode) {
    void *map = join_world_map;
    join_find_fn find = join_world_find;
    if (!find) {
        find = (join_find_fn)(X4P(0xced70));
        map = NULL;
        if (!join_read(X4P(0x6cf1500), &map, 8)) {
            return NULL;
        }
    }
    if (!map || !runtime) {
        return NULL;
    }
    unsigned char *object = find(map, runtime, mode);
    uint64_t id = 0;
    object = object && join_read(object + 8, &id, 8) && id == runtime ? object : NULL;
#ifdef X4_RUST_BRIDGE
    if (object && x4sown_kept_dead(runtime, (uintptr_t)object)) {
        return NULL; /* dead, and there for X4's scripts alone (perf/sector_owner/remains) */
    }
#endif
    return object;
}
static unsigned char *join_object(uint64_t runtime) {
    return join_object_of(runtime, 4);
}

/* ---- HEALTH, POSE, SHIELD ---- */

/* in Rust: session/join/join_world/health_read.rs */
/* The shield group an object reads, checked as shield_state checks it; *group is NULL when it has none.
 * With now: value and changed time in the census's canonical form (a complete recharge reads value = max,
 * changed = 0, and sets *full). 0: a group that is no ShieldRechargeSource's, or unreadable fields. */
static int join_shield_read(const unsigned char *object, unsigned char **group, uint64_t *value,
                            uint64_t *changed, uint64_t *maximum, uint32_t *count, const double *now,
                            int *full) {
    unsigned char *g = NULL, *source_group = NULL, *modifiers = NULL;
    void *source_vt = NULL;
    uintptr_t begin = 0, end = 0;
    uint64_t delay = 0;
    uint32_t rate = 0, factor = 0, mods[3] = {0x3f800000u, 0x3f800000u, 0x3f800000u};
    *group = NULL;
    *value = *changed = *maximum = 0;
    *count = 0;
    *full = 0;
    if (!join_read(object + JOIN_SHIELD_GROUP, &g, 8)) {
        return 0;
    }
    if (!g) {
        return 1;
    }
    if (!join_read(g + JOIN_SHIELD_SOURCE, &source_vt, 8) ||
        source_vt != (void *)(X4P(JOIN_SHIELD_SOURCE_VT)) ||
        !join_read(g + JOIN_SHIELD_SOURCE + 8, &source_group, 8) || source_group != g ||
        !join_read(g + JOIN_SHIELD_BEGIN, &begin, 8) || !join_read(g + JOIN_SHIELD_BEGIN + 8, &end, 8) ||
        end < begin || (end - begin) % 8 || (end - begin) / 8 > 4096 ||
        !join_read(g + JOIN_SHIELD_VALUE, value, 8) || !join_read(g + JOIN_SHIELD_CHANGED, changed, 8) ||
        !join_read(g + JOIN_SHIELD_MAX, maximum, 8) || !join_read(g + JOIN_SHIELD_DELAY, &delay, 8) ||
        !join_read(g + JOIN_SHIELD_RATE, &rate, 4) || !join_read(g + JOIN_SHIELD_FACTOR, &factor, 4) ||
        !join_read(g + JOIN_SHIELD_MODS, &modifiers, 8) ||
        (modifiers && !join_read(modifiers + 0x18, mods, 12))) {
        return 0;
    }
    *count = (uint32_t)((end - begin) / 8);
    *group = g;
    if (now) {
        double v, c, m, d, full_value;
        float r, f, fm[3];
        memcpy(&v, value, 8);
        memcpy(&c, changed, 8);
        memcpy(&m, maximum, 8);
        memcpy(&d, &delay, 8);
        memcpy(&r, &rate, 4);
        memcpy(&f, &factor, 4);
        memcpy(fm, mods, 12);
        if (shield_full_at(v, c, m, d, r, f, *count, fm, *now, &full_value)) {
            memcpy(value, &full_value, 8);
            *changed = 0;
            *full = 1;
        }
    }
    return 1;
}
/* X4 puts one mover into another (U::NestableMovementController): the cube a scrap works presses is thrown out by the formula for
 * slowing down, inside of one that makes it small (U::ScaleController), and stays so for good. The outer one hands every question
 * on to the one inside (0x675590, READING), so where the cube lies is the inner one's word alone. A turn saw the outer one, which
 * it does not know, and told nothing of it. MEASURED (row 479, find479b-0594, both PCs' saves of 30,655): of 346 wrecks five lay
 * 130 to 550 m elsewhere on each PC, all five such cubes, pressed while their sectors had owners. X4's search for a free place
 * goes round one: a ship far from everybody flew to another place on each PC, and the game parted.
 * The mover that says where a thing is: `controller`, or the one inside of it when that is one of the three linear ones. Only
 * where a turn or a put reads and writes (own_snap): a late join has all of it from the save.
 * X4MP_CUBES=0: as before, the same on every PC, for the red game. */
#define JOIN_MOVERS_DEEP 4u
static int join_movers_want = -1;
static volatile LONG64 join_movers_inside; /* movers found inside of another one, each PC's own: above 0 this stands */
static unsigned char *join_mover(unsigned char *controller) {
    unsigned char *at = controller;
    if (join_movers_want < 0) {
        char v[4] = "";
        join_movers_want = !(GetEnvironmentVariableA("X4MP_CUBES", v, sizeof(v)) == 1 && v[0] == '0');
    }
    for (unsigned deep = 0; join_movers_want && at && deep < JOIN_MOVERS_DEEP; deep++) {
        uintptr_t vtable = 0, getter = 0;
        if (!join_read(at, &vtable, 8) || !join_read((void *)(vtable + 0x30), &getter, 8)) {
            break;
        }
        if (getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEARD)) || getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEARV)) ||
            getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEAR))) {
            if (deep) {
                InterlockedIncrement64(&join_movers_inside);
            }
            return at;
        }
        if (getter != (uintptr_t)(X4P(X4_RVA_NESTABLE_MOVEMENT_CONTROLLER_POSE_AT_TIME)) ||
            !join_read(at + X4_OFF_NESTABLE_MOVEMENT_CONTROLLER_INSIDE, &at, 8)) {
            break;
        }
    }
    return controller;
}
/* A controller's pose form as the census reads it; *kind is its vtable RVA. -1: unreadable.
 * 1 and 2: the two transform getters. 3: the linear controllers' start transform, which the census does not
 * hash. 0: none (navigation, dock, unknown, stop-and-align and towing controllers). */
static int join_pose_form(const unsigned char *controller, uint32_t *kind) {
    uintptr_t vtable = 0, getter = 0;
    *kind = 0;
    if (!join_read(controller, &vtable, 8)) {
        return -1;
    }
    vtable = pslot_canonical_vtable(vtable);
    if (vtable < (uintptr_t)image || vtable >= (uintptr_t)(X4P(0x6fa9000))) {
        return -1;
    }
    *kind = (uint32_t)(X4R(vtable));
    if (*kind == JOIN_NAV_VTABLE || *kind == DOCK_CONTROLLER_VTABLE || *kind == UNDOCK_CONTROLLER_VTABLE) {
        return 0;
    }
    if (!join_read((void *)(vtable + 0x30), &getter, 8)) {
        return -1;
    }
    return getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_10))   ? 1
           : getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_20)) ? 2
           : getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEAR)) ||
                           getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEARV)) ||
                           getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_LINEARD)) ||
                           getter == (uintptr_t)(X4P(JOIN_POSE_GETTER_TSPEED))
                   ? 3
                   : 0;
}
/* Form 3: is the joiner's start transform the session's but for the save's rounding? */
static int join_pose_near(const uint32_t mine[12], const uint32_t theirs[12]) {
    for (unsigned i = 0; i < 12u; i++) {
        float a, b;
        memcpy(&a, &mine[i], 4);
        memcpy(&b, &theirs[i], 4);
        if (!(fabsf(a - b) <= 1e-4f + 1e-6f * fabsf(b))) {
            return 0;
        }
    }
    return 1;
}
static int join_pose_lanes(const unsigned char *controller, unsigned form, uint32_t xyz[12]) {
    uint32_t words[16];
    if (!join_read(controller + (form == 1 ? 0x10u : 0x20u), words, sizeof(words))) {
        return 0;
    }
    for (unsigned v = 0; v < 4; v++) {
        memcpy(xyz + 3 * v, words + 4 * v, 12);
    }
    return 1;
}
static int join_health_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_health_rec *)a)->portable, y = ((const join_health_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_pose_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_pose_rec *)a)->portable, y = ((const join_pose_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* A shield group's census fields beyond value and changed time: delay, rate, factor and the modifiers'
 * three factors (1.0 each without modifiers). 0: unreadable. */
static int join_shield_params(const unsigned char *group, join_shield_rec *r) {
    unsigned char *modifiers = NULL;
    r->mods[0] = r->mods[1] = r->mods[2] = 0x3f800000u;
    r->flags = 0;
    if (!join_read(group + JOIN_SHIELD_DELAY, &r->delay, 8) ||
        !join_read(group + JOIN_SHIELD_RATE, &r->rate, 4) ||
        !join_read(group + JOIN_SHIELD_FACTOR, &r->factor, 4) ||
        !join_read(group + JOIN_SHIELD_MODS, &modifiers, 8)) {
        return 0;
    }
    if (modifiers) {
        if (!join_read(modifiers + JOIN_SHIELD_MOD_FACTORS, r->mods, 12)) {
            return 0;
        }
        r->flags |= JOIN_SHIELD_MODS_PRESENT;
    }
    return 1;
}
#endif
