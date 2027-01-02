/* native_gate_region_camera / _region_fields / _mass_traffic_camera: stand-in
 * camera layout, slots and stubs, group arming, lazy install, per-frame update,
 * replacements, checks, stop, the pinned build. */
#include "x4/tests/test_keeps.h"
static __declspec(align(16)) unsigned char test_rc_object[0x100], test_rc_zone[0x100], test_rc_sector[0x100];
static void *test_rc_vtable[0x11e8 / 8 + 1];
static char test_rc_is_class(void *object, int klass) {
    return (klass == 0x6d && object == test_rc_zone) ||
           ((klass == 0xf || klass == 0x58) && object == test_rc_sector);
}
static unsigned char *test_rc_ship, *test_rc_carrier, *test_rc_holder;
static int test_rc_carrier_is_ship = 1;
/* Policy world: ship_a in zone_a in sector_a, ship_b in zone_b in sector_b (both in one cluster). */
static __declspec(align(16)) unsigned char test_rcp_ship_a[0x200], test_rcp_ship_b[0x200],
        test_rcp_zone_a[0x200], test_rcp_zone_b[0x200], test_rcp_sector_a[0x200], test_rcp_sector_b[0x200],
        test_rcp_cluster[0x200], test_rcp_part_a[0x200], test_rcp_part_b[0x200], test_rcp_traffic[0x300];
static void *test_rcp_vtable[0x11e8 / 8 + 1];
static void *test_rcp_extra_sector;
static char test_rcp_class(void *o, int klass) {
    if (klass == 0x58) {
        return o == test_rcp_sector_a || o == test_rcp_sector_b || (o && o == test_rcp_extra_sector);
    }
    if (klass == 0x6d) {
        return o == test_rcp_zone_a || o == test_rcp_zone_b;
    }
    if (klass == 0xf) {
        return o == test_rcp_cluster;
    }
    if (klass == 0x28) {
        return o == test_rcp_part_b;
    }
    return 0;
}
/* The effect creation's camera (rc_effect_camera): GetOffset and X4's 0x9fcb90 stand-ins. */
static void *test_rcp_offset_camera, *test_rcp_offset_space;
static double test_rcp_offset_time;
static unsigned test_rcp_offset_calls, test_rcp_effect_calls;
static void test_rcp_offset(void *camera, void *posrot, double time, void *space) {
    const float t[4] = {7, 8, 9, 0};
    assert(((uintptr_t)posrot & 15u) == 0);
    test_rcp_offset_camera = camera;
    test_rcp_offset_time = time;
    test_rcp_offset_space = space;
    ++test_rcp_offset_calls;
    memcpy(posrot, t, 16);
}
static double test_rcp_effect_time;
static void *test_rcp_effect_owner;
static void *test_rcp_effect_native(void *unused, void *out, double time, void *owner) {
    (void)unused;
    test_rcp_effect_time = time;
    test_rcp_effect_owner = owner;
    const float t[4] = {-1, -2, -3, 0};
    memcpy(out, t, 16);
    ++test_rcp_effect_calls;
    return out;
}
static void test_rcp_world(void) {
    unsigned char *all[] = {test_rcp_ship_a,  test_rcp_ship_b,   test_rcp_zone_a,
                            test_rcp_zone_b,  test_rcp_sector_a, test_rcp_sector_b,
                            test_rcp_cluster, test_rcp_part_a,   test_rcp_part_b};
    test_rcp_vtable[0x11e8 / 8] = (void *)test_rcp_class;
    void *vt = test_rcp_vtable;
    for (unsigned i = 0; i < sizeof(all) / sizeof(*all); i++) {
        memset(all[i], 0, 0x200);
        memcpy(all[i], &vt, 8);
    }
    struct {
        unsigned char *child, *parent;
    } links[] = {{test_rcp_ship_a, test_rcp_zone_a},    {test_rcp_ship_b, test_rcp_zone_b},
                 {test_rcp_part_a, test_rcp_zone_a},    {test_rcp_part_b, test_rcp_zone_b},
                 {test_rcp_zone_a, test_rcp_sector_a},  {test_rcp_zone_b, test_rcp_sector_b},
                 {test_rcp_sector_a, test_rcp_cluster}, {test_rcp_sector_b, test_rcp_cluster}};
    for (unsigned i = 0; i < sizeof(links) / sizeof(*links); i++) {
        memcpy(links[i].child + 0x70, &links[i].parent, 8);
    }
    *(uint64_t *)(test_rcp_ship_a + 8) = 0x5ca81;
    *(uint64_t *)(test_rcp_ship_b + 8) = 0x5ca82;
    memset(test_rcp_traffic, 0, sizeof(test_rcp_traffic));
    void *zb = test_rcp_zone_b;
    memcpy(test_rcp_traffic + 0x100, &zb, 8); /* +0x108 empty: +0x100 */
}
/* Calls a policy thunk as its site does: r12 and rdi hold the object, the volatile registers and xmm0..xmm5
 * hold sentinels; stores rax, rcx, rdx, r8..r11 and xmm0..xmm5 after the thunk into out[0..6] and out+0x40. */
static unsigned char *test_rcp_harness_code;
static uint64_t test_rcp_out[20];
static void test_rcp_harness(void *thunk) {
    unsigned char *p = test_rcp_harness_code;
    unsigned n = 0;
    uint64_t v;
    void *out = test_rcp_out;
#define EMIT(...)                                        \
    do {                                                 \
        static const unsigned char b_[] = {__VA_ARGS__}; \
        memcpy(p + n, b_, sizeof(b_));                   \
        n += sizeof(b_);                                 \
    } while (0)
#define IMM(x)                \
    do {                      \
        v = (uint64_t)(x);    \
        memcpy(p + n, &v, 8); \
        n += 8;               \
    } while (0)
    EMIT(0x41, 0x54, 0x57, 0x48, 0x83, 0xec, 0x08, 0x49, 0x89, 0xcc, 0x48, 0x89,
         0xcf);             /* push r12; push rdi; sub rsp,8; mov r12,rcx; mov rdi,rcx */
    EMIT(0x48, 0xba);
    IMM(0x1111111111111111ULL);
    EMIT(0x49, 0xb8);
    IMM(0x2222222222222222ULL);  /* mov rdx/r8, sentinel */
    EMIT(0x49, 0xb9);
    IMM(0x3333333333333333ULL);
    EMIT(0x49, 0xba);
    IMM(0x4444444444444444ULL);  /* r9, r10 */
    EMIT(0x49, 0xbb);
    IMM(0x5555555555555555ULL);                                                /* r11 */
    static const unsigned char movq[6] = {0xc0, 0xc8, 0xd0, 0xd8, 0xe0, 0xe8};
    for (unsigned x = 0; x < 6; x++) {
        EMIT(0x48, 0xb8);
        IMM(0xa0a0a0a000000000ULL + x);
        p[n++] = 0x66;
        p[n++] = 0x48;
        p[n++] = 0x0f;
        p[n++] = 0x6e;
        p[n++] = movq[x];
    }
    EMIT(0x48, 0xb8);
    IMM(thunk);
    EMIT(0xff, 0xd0);                                                /* mov rax, thunk; call rax */
    EMIT(0x50, 0x48, 0xb8);
    IMM(out);                                                             /* push rax; mov rax, out */
    EMIT(0x48, 0x89, 0x48, 0x08, 0x48, 0x89, 0x50, 0x10, 0x4c, 0x89, 0x40, 0x18, 0x4c, 0x89, 0x48, 0x20, 0x4c,
         0x89, 0x50, 0x28, 0x4c, 0x89, 0x58, 0x30);
    EMIT(0xf3, 0x0f, 0x7f, 0x40, 0x40, 0xf3, 0x0f, 0x7f, 0x48, 0x50, 0xf3, 0x0f, 0x7f, 0x50, 0x60, 0xf3, 0x0f,
         0x7f, 0x58, 0x70);
    EMIT(0xf3, 0x0f, 0x7f, 0xa0, 0x80, 0x00, 0x00, 0x00, 0xf3, 0x0f, 0x7f, 0xa8, 0x90, 0x00, 0x00, 0x00);
    EMIT(0x59, 0x48, 0x89, 0x08, 0x48, 0x83, 0xc4, 0x08, 0x5f, 0x41, 0x5c,
         0xc3);                        /* pop rcx; mov [rax],rcx; add rsp,8; pop rdi; pop r12; ret */
#undef EMIT
#undef IMM
    assert(n < 0x200);
    FlushInstructionCache(GetCurrentProcess(), p, n);
}
/* Stand-ins for GetTransformRelativeTo 0x3db8a0 and the two view-cache helpers behind the policy's position stubs. */
static void *test_rcp_gtr_self[8], *test_rcp_gtr_ancestor[8];
static double test_rcp_gtr_time[8];
static unsigned test_rcp_gtr_calls, test_rcp_native_calls;
/* As the engine's: composes each object's local transform into the matrix it is given (here
 * translations only: ship_b (5,6,7) in zone_b, zone_b (60,0,0) in sector_b, sector_b (40,20,3) in the
 * cluster) up the +0x70 chain to the ancestor; asserts the matrix it is given is the identity PosRot. */
static float test_rcp_local(const void *o, unsigned axis) {
    static const float ship[3] = {5, 6, 7}, zone[3] = {60, 0, 0}, sector[3] = {40, 20, 3};
    return o == test_rcp_ship_b     ? ship[axis]
           : o == test_rcp_zone_b   ? zone[axis]
           : o == test_rcp_sector_b ? sector[axis]
                                    : 0;
}
static void test_rcp_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)flag;
    if (test_rcp_gtr_calls < 8) {
        test_rcp_gtr_self[test_rcp_gtr_calls] = self;
        test_rcp_gtr_ancestor[test_rcp_gtr_calls] = ancestor;
        test_rcp_gtr_time[test_rcp_gtr_calls] = time;
    }
    ++test_rcp_gtr_calls;
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    assert(!memcmp(out, identity, sizeof(identity)));
    for (unsigned char *p = self; p && p != ancestor; p = *(unsigned char **)(p + 0x70)) {
        for (unsigned a = 0; a < 3; a++) {
            out[a] += test_rcp_local(p, a);
        }
    }
}
static void *test_rcp_traffic_rel_native(void *a, float *out, void *b, unsigned char flag) {
    (void)a;
    (void)b;
    (void)flag;
    ++test_rcp_native_calls;
    out[0] = -9;
    return out;
}
static void test_rcp_gtr_rot(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)ancestor;
    (void)flag;
    static const float ta[16] = {1000, 10, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0},
                       tb[16] = {1000, 0, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0};
    memcpy(out, self == test_rcp_ship_b ? ta : tb, 64);
}
static void test_rcp_zone_native(void *component, float *out, void *camera) {
    (void)component;
    (void)camera;
    ++test_rcp_native_calls;
    out[0] = -1;
    out[1] = -2;
    out[2] = -3;
}
/* GetTransformRelativeTo for the effect's nearest view point: fixed places in the owner's frame (ship_b x=100, part_b
 * x=10, ship_a x=-7), y and z 1 and 2; records the calls as test_rcp_gtr does. */
static void test_rcp_gtr_place(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)flag;
    if (test_rcp_gtr_calls < 8) {
        test_rcp_gtr_self[test_rcp_gtr_calls] = self;
        test_rcp_gtr_ancestor[test_rcp_gtr_calls] = ancestor;
        test_rcp_gtr_time[test_rcp_gtr_calls] = time;
    }
    ++test_rcp_gtr_calls;
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    assert(!memcmp(out, identity, sizeof(identity)));
    out[0] = self == test_rcp_ship_b   ? 100.0f
             : self == test_rcp_part_b ? 10.0f
             : self == test_rcp_ship_a ? -7.0f
                                       : 1e6f;
    out[1] = 1;
    out[2] = 2;
}
static void *test_rcp_lane_native(void *camera, float *out, void *zone) {
    (void)camera;
    (void)zone;
    ++test_rcp_native_calls;
    out[0] = -4;
    return out;
}
/* A ship in a bay (part_b in zone_b, 60 m along x in sector_b): 0x53f280's place in the bay's own frame, the platform
 * test_trade_lift above its rest, and 0x7d3030's, which takes the platform as it stands. */
static float test_trade_lift;
static unsigned test_trade_natives;
static void test_trade_pose(float *out, float x, float y, float z) {
    const float pose[16] = {x, y, z, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    assert(((uintptr_t)out & 15u) == 0);
    memcpy(out, pose, sizeof(pose));
}
static void test_trade_bay(void *bay, float *out, void *ship, void *space, char animated, char turned, double time) {
    assert(bay == test_rcp_part_b && space == bay && ship == test_rcp_ship_a && !turned && time == rc_thread_time());
    test_trade_pose(out, 1, animated ? 2 + test_trade_lift : 2, 3);
}
static void test_trade_x4(void *ship, float *out, void *space) {
    assert(ship == test_rcp_ship_a && space == test_rcp_sector_b);
    ++test_trade_natives;
    test_trade_pose(out, 61, 2 + test_trade_lift, 3);
}
/* Stand-ins for the traffic switch-on 0x8aacb0 and the build's collection 0x8afaf0. */
static void test_rcp_activate(void *traffic) {
    ((unsigned char *)traffic)[0x1d0] = 1;
    ((unsigned char *)traffic)[0x228] = 0;
}
static void *test_rcp_collect_items[3];
static void *test_rcp_collect(void *traffic, void **vector) {
    (void)traffic;
    vector[0] = test_rcp_collect_items;
    vector[1] = test_rcp_collect_items + 3;
    return vector;
}
/* BuildLanes waypoint filter / RB-tree emplace stand-ins (calls 91..98). */
static unsigned test_mt_wp_filter_calls, test_mt_wp_emplace_native_calls, test_mt_rbtree_rebalance_calls;
static unsigned char test_mt_tree_pool[16][0x90];
static unsigned test_mt_tree_alloc_idx;
static void test_mt_wp_filter_native(void *traffic, void **wp_vec) {
    (void)traffic;
    (void)wp_vec;
    test_mt_wp_filter_calls++;
}
static rc_mt_emplace_result_t *test_mt_wp_emplace_native(void *tree, rc_mt_emplace_result_t *out, void *hint,
                                                         const void *wp) {
    (void)tree;
    (void)hint;
    (void)wp;
    test_mt_wp_emplace_native_calls++;
    out->node = (void *)(uintptr_t)0xdeadbeefu;
    out->inserted = 7;
    return out;
}
static void *test_mt_wp_alloc(void *tree) {
    (void)tree;
    assert(test_mt_tree_alloc_idx < 16u);
    unsigned char *n = test_mt_tree_pool[test_mt_tree_alloc_idx++];
    memset(n, 0, 0x90u);
    return n;
}
static void test_mt_wp_construct(void *at, const void *wp) {
    memcpy(at, wp, 0x60u);
}
static void test_mt_rbtree_rebalance(void *node) {
    *(uint32_t *)((unsigned char *)node + 0x18) = 0;
    test_mt_rbtree_rebalance_calls++;
}
/* Shape refresh stand-ins: the macro getter 0x7ad890, Random::FloatState, the native interval and refresh, a compound
 * shape whose slot 3 (0x18) returns the bounds test_shape_box (min xyz, pad, max xyz, pad). */
static unsigned char test_shape_macro_data[0x300];
static unsigned char *test_shape_macro(void *macro) {
    (void)macro;
    return test_shape_macro_data;
}
static void *test_shape_rand_state;
static float test_shape_rand_range;
static unsigned test_shape_rand_calls;
static uint64_t test_shape_rand_word;
static float test_shape_rand(void *state, float range) {
    test_shape_rand_state = state;
    test_shape_rand_word = *(uint64_t *)state;
    test_shape_rand_range = range;
    ++test_shape_rand_calls;
    return 0.25f;
}
/* sound_rng stand-ins: FloatState, and the choice drawing from the thread's word. */
static uint64_t test_sound_float_word;
static void *test_sound_float_state;
static float test_sound_float_range;
static float test_sound_float(void *state, float range) {
    test_sound_float_state = state;
    test_sound_float_word = *(uint64_t *)state;
    test_sound_float_range = range;
    return 0.5f;
}
static uint64_t test_sound_seen, test_sound_args[4];
static int test_sound_throw;
static uint64_t test_sound_choice(void *a, void *b, void *c, void *d) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *word = (uint64_t *)((unsigned char *)tls[0] + 0x318);
    test_sound_seen = *word;
    *word = *word * 3u + 1u;
    test_sound_args[0] = (uint64_t)(uintptr_t)a;
    test_sound_args[1] = (uint64_t)(uintptr_t)b;
    test_sound_args[2] = (uint64_t)(uintptr_t)c;
    test_sound_args[3] = (uint64_t)(uintptr_t)d;
    if (test_sound_throw) {
        RaiseException(0xe0534e44, 0, 0, NULL);
    }
    return 0x1234;
}
static void test_sound_choice_throw(uint64_t (*stub)(void *, void *, void *, void *)) {
    __try {
        stub(NULL, NULL, NULL, NULL);
    } __except (GetExceptionCode() == 0xe0534e44 ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH) {
    }
}
static unsigned test_shape_native_calls;
static float test_shape_interval_native(void *holder, void *owner) {
    (void)holder;
    (void)owner;
    ++test_shape_native_calls;
    return 9.0f;
}
static void *test_shape_update_args[3];
static unsigned test_shape_update_calls;
static char test_shape_update_native(void *holder, void *owner, unsigned char force) {
    test_shape_update_args[0] = holder;
    test_shape_update_args[1] = owner;
    test_shape_update_args[2] = (void *)(uintptr_t)force;
    ++test_shape_update_calls;
    return 1;
}
static float test_shape_box[8];
static float *test_shape_bounds(void *shape, float *out) {
    (void)shape;
    memcpy(out, test_shape_box, sizeof(test_shape_box));
    return out;
}
static void *test_shape_vtable[4];
static __declspec(align(16)) unsigned char test_shape_holder[0x40], test_shape_compound[0x10],
        test_shape_shape[0x20];
/* Every step must use the current height even when the ordinary refresh is not due yet. */
static float test_lift_floor_step(unsigned char *ship, unsigned up, double due, float floor_y) {
    for (unsigned step = 1; step <= 32; step++) {
        const float part_y = up ? -1.6f + 0.1f * step : 1.6f - 0.1f * step;
        rc_shape_latch();
        memcpy(test_shape_holder + X4_OFF_SHAPE_HOLDER_DUE_TIME, &due, 8);
        assert(rc_shape_update(test_shape_holder, ship, 0) == 1);
        if (test_shape_update_args[2]) {
            floor_y = part_y;
        }
        assert(floor_y == part_y);
    }
    assert(up ? floor_y > 1.5f : floor_y < -1.5f);
    return floor_y;
}

/* A ship's collision surface follows the animated part on a refresh. Keep the ordinary deadline
 * beyond the ride so only the player-chain force passed to the native call can update it. */
static void test_rc_shape_lift(double now) {
    static unsigned char ship[768], other[768], room[16], station[16], player[16];
    const uint64_t id = 379507, other_id = 379508;
    const double due = now + 10.0;
    const int saved_on = pflift_on;
    memcpy(ship + X4_OFF_COMPONENT_RUNTIME_ID, &id, 8);
    memcpy(other + X4_OFF_COMPONENT_RUNTIME_ID, &other_id, 8);
    rc_shape_update(test_shape_holder, ship, 0);   /* past first-key alignment */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        unsigned char *const saved_player = pslots[k].player;
        const int saved_walking = pslots[k].walking;
        pslots[k].player = player;
        pslots[k].walking = 1;
        pflift_reset();
        pflift_on = 1;
        float floor_y = 1.6f;
        for (unsigned up = 0; up < 2; up++) {
            /* The rider starts the return trip in the cockpit room. */
            pflift_start(k, ship, id, room, now + PFLIFT_RIDE);
            assert(pflift_decide(k, room, station, now, 1, -2.2f, -0.2f));
            floor_y = test_lift_floor_step(ship, up, due, floor_y);
            assert(rc_shape_update(test_shape_holder, ship, 1) == 1 &&
                   (uintptr_t)test_shape_update_args[2] == 1);
            assert(rc_shape_update(test_shape_holder, other, 0) == 1 && !test_shape_update_args[2]);
            assert(rc_shape_update(test_shape_holder, other, 1) == 1 &&
                   (uintptr_t)test_shape_update_args[2] == 1);
            memcpy(ship + X4_OFF_COMPONENT_RUNTIME_ID, &other_id,
                   8);   /* an address reused for another object */
            assert(rc_shape_update(test_shape_holder, ship, 0) == 1 && !test_shape_update_args[2]);
            memcpy(ship + X4_OFF_COMPONENT_RUNTIME_ID, &id, 8);
            if (up) {
                assert(!pflift_decide(k, room, station, now, 1, -0.6f, -0.2f));   /* stepped off */
            } else {
                pflift[k].until = now - 1.0;   /* no more room events to expire the window */
            }
            rc_shape_latch();
            assert(rc_shape_update(test_shape_holder, ship, 0) == 1 && !test_shape_update_args[2]);
        }
        assert(pflift_windows == 2 && !pflift_moved && pflift_held == 2 && pflift_ended == 1);
        char status[1024];
        assert(uics_status(status, sizeof(status)) > 0 && strstr(status, " lift_shape=64/64/2"));
        pflift_start(k, ship, id, room, now + PFLIFT_RIDE);
        pflift_on = 0;
        rc_shape_latch();
        assert(rc_shape_update(test_shape_holder, ship, 0) == 1 && !test_shape_update_args[2]);
        pflift_on = 1;
        pslots[k].walking = 0;
        rc_shape_latch();
        assert(rc_shape_update(test_shape_holder, ship, 0) == 1 && !test_shape_update_args[2]);
        pslots[k].player = saved_player;
        pslots[k].walking = saved_walking;
    }
    pflift_reset();
    pflift_on = saved_on;
    rc_shape_latch();
}

static void test_shape_world(void) {
    test_shape_vtable[3] = (void *)test_shape_bounds;
    void *vt = test_shape_vtable;
    memset(test_shape_shape, 0, sizeof(test_shape_shape));
    memcpy(test_shape_shape, &vt, 8);
    void *s = test_shape_shape;
    memset(test_shape_compound, 0, sizeof(test_shape_compound));
    memcpy(test_shape_compound + 8, &s, 8);
    void *c = test_shape_compound;
    memset(test_shape_holder, 0, sizeof(test_shape_holder));
    memcpy(test_shape_holder + 0x10, &c, 8);
    const float box[8] = {0, 0, 0, 0, 1, 2, 2, 0};
    memcpy(test_shape_box, box, sizeof(box));
    memset(test_shape_macro_data, 0, sizeof(test_shape_macro_data));
}
/* Stand-ins behind the XS detail and camera probe stubs. */
static char test_xs_external(void) {
    return 0;
}
static unsigned test_vpl_slots;
static uint64_t test_vpl_targets[3];
static int test_vpl_external_flags[3];
static void *test_vpl_ships[3];
static unsigned test_vpl_count(void) {
    return test_vpl_slots;
}
static uint64_t test_vpl_target(unsigned k) {
    return k >= 1 && k <= 2 ? test_vpl_targets[k] : 0;
}
static int test_vpl_external(unsigned k) {
    return k >= 1 && k <= 2 ? test_vpl_external_flags[k] : 0;
}
static void *test_vpl_ship(unsigned k) {
    return k >= 1 && k <= 2 ? test_vpl_ships[k] : NULL;
}
static void **test_xs_target(void *ship, void **out) {
    (void)ship;
    *out = (void *)0x77;
    return out;
}
static float test_xs_distance(void *ship) {
    (void)ship;
    return 7.0f;
}
static void *test_xs_from, *test_xs_space;
static uint32_t test_xs_flag;
static float test_xs_player(void *from, void *ship, void *space, uint32_t flag) {
    (void)ship;
    test_xs_from = from;
    test_xs_space = space;
    test_xs_flag = flag;
    return 9.0f;
}
static float test_probe_value;
static double test_probe_time;
static float test_probe_distance(void *object, void *camera) {
    (void)object;
    (void)camera;
    return test_probe_value;
}
static void **test_probe_walk(void *unused, void **out) {
    (void)unused;
    return out;
}
static void *test_probe_vector(void *a, float *out, void *camera) {
    (void)a;
    (void)camera;
    return out;
}
static void *test_probe_offset(void *camera, float *out, double time, void *frame) {
    (void)camera;
    (void)frame;
    test_probe_time = time;
    return out;
}
/* Stand-ins behind the highway rows stubs: GetOffset writes a translation; 0x5f7a50 stores the parameter and a spline position. */
static double test_hw_time;
static float test_hw_t;
static void *test_hw_offset(void *camera, float *out, double time, void *highway) {
    (void)camera;
    (void)highway;
    test_hw_time = time;
    out[0] = 100.0f;
    out[1] = -2.0f;
    out[2] = 3.0f;
    out[3] = 0.0f;
    return out;
}
static void test_hw_set(void *highway, float t) {
    test_hw_t = t;
    unsigned char *p = highway;
    const float pos[3] = {1.0f, 2.0f, 3.0f};
    memcpy(p + 0x560, &t, 4);
    memcpy(p + 0x570, pos, 12);
}
/* Every player's highway frame (rc_hw_others): a stand-in camera's anchor in a ship (class 0x75) in a highway (class 0x33,
 * attention +0x1ec) whose controller (+0x200) slot 6 answers the pose of its z (the spline parameter) at the asked time. */
static __declspec(align(16)) unsigned char test_rch_ship[0x300], test_rch_highway[0x700],
        test_rch_other[0x700], test_rch_controller[0x40];
static void *test_rch_vtable[0x11e8 / 8 + 1], *test_rch_cvtable[8];
static float test_rch_z;
static double test_rch_time;
static unsigned test_rch_poses, test_rch_sets;
static void *test_rch_set_highway;
static char test_rch_class(void *o, int klass) {
    return (klass == 0x75 && o == test_rch_ship) ||
           (klass == 0x33 && (o == test_rch_highway || o == test_rch_other));
}
static void test_rch_pose(void *controller, float *out, double time, unsigned char flag) {
    assert(controller == test_rch_controller && flag == 1 && ((uintptr_t)out & 15u) == 0);
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    assert(!memcmp(out, identity, sizeof(identity)));
    test_rch_time = time;
    ++test_rch_poses;
    out[0] = 5.0f;
    out[1] = 6.0f;
    out[2] = test_rch_z;
}
static void test_rch_set(void *highway, float t) {
    test_rch_set_highway = highway;
    ++test_rch_sets;
    test_hw_set(highway, t);
}
static void test_rc_highway_frames(void *camera) {
    void *vt = test_rch_vtable, *cvt = test_rch_cvtable, *p;
    test_rch_vtable[0x11e8 / 8] = (void *)test_rch_class;
    test_rch_cvtable[0x30 / 8] = (void *)test_rch_pose;
    memset(test_rch_ship, 0, sizeof(test_rch_ship));
    memset(test_rch_highway, 0, sizeof(test_rch_highway));
    memset(test_rch_other, 0, sizeof(test_rch_other));
    memcpy(test_rch_ship, &vt, 8);
    memcpy(test_rch_highway, &vt, 8);
    memcpy(test_rch_other, &vt, 8);
    memcpy(test_rch_controller, &cvt, 8);
    p = test_rch_highway;
    memcpy(test_rch_ship + 0x70, &p, 8);
    p = test_rch_controller;
    memcpy(test_rch_ship + 0x200, &p, 8);
    int attention = 8;
    memcpy(test_rch_highway + 0x1ec, &attention, 4);
    memcpy(test_rch_other + 0x1ec, &attention, 4);
    unsigned char *c = camera;
    void *anchor;
    memcpy(&anchor, c + 0x770, 8);
    p = test_rch_ship;
    memcpy(c + 0x770, &p, 8);
    const double now = 1234.5;
    rc_hw_now_test = &now;
    rc_hw_set_native = test_rch_set;
    test_rch_poses = test_rch_sets = 0;
    rc_hw_others_set = rc_hw_others_asked = 0;
    void *found = (void *)1;
    /* X4's block: the clamp (min against 1, then max against 0; a NaN stays), the time, the highway */
    static const float zs[5] = {0.25f, 1.7f, -0.3f, 1.0f, 0.0f}, want[5] = {0.25f, 1.0f, 0.0f, 1.0f, 0.0f};
    for (unsigned i = 0; i < 5; i++) {
        test_rch_z = zs[i];
        test_hw_t = -9.0f;
        assert(rc_controllable_a(NULL, &found) == &found);
        assert(test_rch_poses == i + 1 && test_rch_sets == i + 1 &&
               test_rch_set_highway == test_rch_highway && test_hw_t == want[i] && test_rch_time == now);
        float stored;
        memcpy(&stored, test_rch_highway + 0x560, 4);
        assert(stored == want[i]);
    }
    test_rch_z = NAN;
    assert(rc_controllable_a(NULL, &found) == &found && test_rch_sets == 6 && isnan(test_hw_t));
    assert(rc_hw_others_set == 6 && rc_hw_others_asked == 6);
    /* X4's own call answers view point 1 (its anchor is no controllable here): the stand-in's ship is never handed to X4 */
    assert(!found);
    /* the second walk of the block (0x9fe337) sets nothing */
    test_rch_z = 0.5f;
    assert(rc_controllable_b(NULL, &found) == &found && test_rch_sets == 6 && rc_hw_others_asked == 6);
    /* attention under 8 (5..7: Highway::vfunc674 sets it), no class-0x33 ancestor, no controller, no slot 6: nothing set */
    attention = 7;
    memcpy(test_rch_highway + 0x1ec, &attention, 4);
    rc_controllable_a(NULL, &found);
    assert(test_rch_sets == 6 && rc_hw_others_asked == 7);
    attention = 8;
    memcpy(test_rch_highway + 0x1ec, &attention, 4);
    p = NULL;
    memcpy(test_rch_ship + 0x70, &p, 8);
    rc_controllable_a(NULL, &found);
    assert(test_rch_sets == 6);
    p = test_rch_other;
    memcpy(test_rch_ship + 0x70, &p, 8);
    p = NULL;
    memcpy(test_rch_ship + 0x200, &p, 8);
    rc_controllable_a(NULL, &found);
    assert(test_rch_sets == 6);
    p = test_rch_controller;
    memcpy(test_rch_ship + 0x200, &p, 8);
    test_rch_cvtable[0x30 / 8] = NULL;
    rc_controllable_a(NULL, &found);
    assert(test_rch_sets == 6);
    test_rch_cvtable[0x30 / 8] = (void *)test_rch_pose;
    /* a highway above a non-highway parent: found through it (X4 walks up to the class-0x33 ancestor) */
    {
        static __declspec(align(16)) unsigned char mid[0x100];
        memset(mid, 0, sizeof(mid));
        memcpy(mid, &vt, 8);
        p = mid;
        memcpy(test_rch_ship + 0x70, &p, 8);
        p = test_rch_other;
        memcpy(mid + 0x70, &p, 8);
        rc_controllable_a(NULL, &found);
        assert(test_rch_sets == 7 && test_rch_set_highway == test_rch_other);
    }
    /* view point 1's own highway is X4's to set: a stand-in in the same highway is skipped */
    {
        unsigned char *first = *rc_manager_camera();
        void *first_anchor;
        memcpy(&first_anchor, first + 0x770, 8);
        p = test_rch_highway;
        memcpy(test_rch_ship + 0x70, &p, 8);
        p = test_rch_ship;
        memcpy(first + 0x770, &p, 8);
        rc_controllable_a(NULL, &found);
        assert(test_rch_sets == 7 && found == test_rch_ship);
        memcpy(first + 0x770, &first_anchor, 8);
    }
#ifndef X4_RUST_BRIDGE /* with the bridge the real rule is asked, and no session has it here */
    /* while the PCs share the sectors out the frames are laid by perf/sector_owner's rule: nobody's stand-in is asked, and X4's
     * block hears of no ship, so it sets nothing behind it */
    {
        const LONG64 asked = rc_hw_others_asked;
        test_rc_rides[0] = test_rch_ship;
        test_rc_rides[1] = test_rch_other;
        test_rch_z = 0.75f;
        found = (void *)1;
        assert(rc_controllable_a(NULL, &found) == &found && !found && rc_hw_others_asked == asked);
        assert(test_rch_sets == 8 && test_rch_set_highway == test_rch_other && test_hw_t == 0.75f);
        /* the block's second walk is not reached then, and lays nothing by itself */
        rc_controllable_b(NULL, &found);
        assert(test_rch_sets == 8);
        test_rc_rides[0] = test_rc_rides[1] = NULL;
    }
#endif
    memcpy(c + 0x770, &anchor, 8);
    rc_hw_now_test = NULL;
    rc_hw_set_native = NULL;
    rc_hw_others_set = rc_hw_others_asked = 0;
}
/* Stands in for Camera 0x97dff0 behind SetParent's context call. */
static void *test_rc_context_args[3];
static unsigned test_rc_context_hits;
static void test_rc_context_native(void *camera, void *old_parent, void *new_parent) {
    test_rc_context_args[0] = camera;
    test_rc_context_args[1] = old_parent;
    test_rc_context_args[2] = new_parent;
    ++test_rc_context_hits;
}
/* ship (0x75) -> holder (neither) -> carrier (0x6f, and 0x75 unless switched off). */
static char test_rc_controllable_class(void *object, int klass) {
    if (klass == 0x75) {
        return object == test_rc_ship || (object == test_rc_carrier && test_rc_carrier_is_ship);
    }
    if (klass == 0x6f) {
        return object == test_rc_carrier;
    }
    return 0;
}
static void trs_write_x4_sites(void); /* x4/tests/scripts/test_region_spawn.h */
static void test_rc_write_original_sites(void) {
    *(void **)(X4P(VSC_ZONE_SLOT)) = X4P(VSC_ZONE);
    *(void **)(X4P(VSC_HIGHWAY_SLOT)) = X4P(VSC_HIGHWAY);
    for (unsigned i = 0; i < RC_SITES; i++) {
        unsigned char *p = X4P(rc_sites[i].rva);
        memcpy(p, rc_sites[i].prefix, 3);
        int32_t d = rc_disp_to(rc_sites[i].rva, X4P(rc_site_target(i)));
        memcpy(p + 3, &d, 4);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        unsigned char *p = X4P(rc_calls[i].rva);
        p[0] = 0xe8;
        int32_t d = rc_rel_to(rc_calls[i].rva, X4P(rc_calls[i].target));
        memcpy(p + 1, &d, 4);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        memcpy(X4P(rc_jumps[i].rva), rc_jumps[i].original, 7);
    }
    trs_write_x4_sites(); /* the mining group's spawn order sites (x4/scripts/region_spawn.h) */
}
static void test_rc_clear_sites(void) {
    for (unsigned i = 0; i < RC_SITES; i++) {
        memset(X4P(rc_sites[i].rva), 0, 7);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        memset(X4P(rc_calls[i].rva), 0, 5);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        memset(X4P(rc_jumps[i].rva), 0, 7);
    }
}
static void test_rc_reset(void) {
    rc_mode = RC_OFF;
    rc_installed = rc_restored = rc_patched = 0;
    rc_armed_groups = rc_installed_groups = 0;
    memset(rc_site_done, 0, sizeof(rc_site_done));
    memset(rc_call_done, 0, sizeof(rc_call_done));
    rc_next = 0;
    rc_updates = rc_native_frames = rc_viewpoint_id = rc_viewpoint_key = rc_install_tick = rc_install_waits =
            0;
    rc_tick = UINT64_MAX;
    rc_failures = 0;
    rc_stage = "idle";
    rc_view_zone = rc_view_sector = NULL;
    for (unsigned i = 0; i < RC_CALLS; i++) {
        rc_stub_calls[i] = 0;
    }
    rc_context_skipped = 0;
    rc_context_native = NULL;
    rc_early_tick = UINT64_MAX;
    rc_early_waits = 0;
    rc_gone = 0;
    rc_universe = NULL;   /* a new session's world */
}
/* Drive the same single-step walk as C quiet_cells with the camera in Rust. The header holds the root
 * and leftmost level. A level's links can change before the caller asks for its successor. */
static void test_rc_level_steps(void) {
    unsigned char *head[5] = {0}, *root[3] = {0}, *right[3] = {0};
    unsigned char *store = (unsigned char *)head, *first = (unsigned char *)root,
                  *last = (unsigned char *)right;
    assert(!rc_fs_level_after(store, NULL));
    head[4] = store;
    assert(!rc_fs_level_after(store, NULL));
    head[1] = head[4] = first;
    root[0] = store;
    assert(rc_fs_level_after(store, NULL) == first);
    assert(!rc_fs_level_after(store, first));
    root[2] = last;
    right[0] = first;
    assert(rc_fs_level_after(store, first) == last);
    assert(!rc_fs_level_after(store, last));
}
/* A fresh page and stub page as rc_arm prepares them (the plain image has no pinned code). */
static void test_rc_pages(void) {
    if (!rc_page) {
        rc_page = rc_alloc_near(RC_PAGE_SIZE, PAGE_READWRITE);
    }
    if (!rc_stubs) {
        rc_stubs = rc_alloc_near(RC_STUB_SIZE, PAGE_EXECUTE_READ);
    }
    assert(rc_page && rc_stubs);
    memset(rc_page, 0, RC_PAGE_SIZE);
    rc_page_slots();
    assert(rc_page_slots_ok() && rc_write_stubs() && rc_stubs_owned());
}
/* vfunc876's soft target call as X4 makes it: the ship in rsi (the stub moves it into rcx), the result's place in rdx. */
__attribute__((naked)) static void **test_xs_target_stub(__attribute__((unused)) void *stub,
                                                         __attribute__((unused)) void *ship,
                                                         __attribute__((unused)) void **out) {
    __asm__ volatile(
            "pushq %rsi; subq $0x20, %rsp; movq %rcx, %rax; movq %rdx, %rsi; movq %r8, %rdx; xorl %ecx, %ecx; callq *%rax; "
            "addq $0x20, %rsp; popq %rsi; retq");
}
/* X4's pass that ends while the stop waits for it: its ready byte, 30 ms from now. */
static DWORD WINAPI test_rc_pass_ends(LPVOID ready) {
    Sleep(30);
    *(volatile unsigned char *)ready = 1;
    return 0;
}
static void test_region_camera(void) {
    test_rc_level_steps();
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_view = view_installed, saved_region = mt_region.mode, saved_traffic = mt_traffic.mode;
    unsigned saved_latched = view_latched, saved_count = view_count;
    int saved_mt = mt_installed;
    LONG64 saved_waits = mt_worker_waits, saved_wakes = mt_worker_wakes;
    void *saved_point = x4_component_pointer(view_points[0]);
    uint64_t saved_id = view_ids[0];
    void *saved_universe = *(void **)(X4P(RC_UNIVERSE));
    /* Layout as 0x979ef0 and Camera::GetOffset 0x97a300 read it. */
    static __declspec(align(16)) unsigned char camera[RC_CAMERA_SIZE];
    void *object = test_rc_object;
    memset(camera, 0xcc, sizeof(camera));
    memset(camera, 0, sizeof(camera));
    rc_write_camera(camera, object);
    for (unsigned b = 0; b < 2; b++) {
        unsigned char *bank = camera + b * RC_BANK;
        void *parent, *key;
        uint64_t capacity, count;
        float rows[12], translation[4];
        memcpy(&parent, bank + 0x30, 8);
        memcpy(&key, bank + 0x40, 8);
        memcpy(&capacity, bank + 0x2c0, 8);
        memcpy(&count, bank + 0x2d0, 8);
        memcpy(translation, bank + 0x50, 16);
        memcpy(rows, bank + 0x60, 48);
        assert(parent == object && key == object && capacity == 8 && count == 1);
        assert(!translation[0] && !translation[1] && !translation[2] && !translation[3]);
        assert(rows[0] == 1 && rows[5] == 1 && rows[10] == 1 && !rows[1] && !rows[2] && !rows[4] &&
               !rows[6] && !rows[8] && !rows[9] && !rows[3] && !rows[7] && !rows[11]);
        assert(((uintptr_t)(bank + 0x60) & 15u) == 0 &&
               ((uintptr_t)(bank + 0x50) & 15u) == 0); /* mulps/addps with memory operands */
    }
    void *anchor, *second;
    int32_t mode;
    float local[16];
    memcpy(&anchor, camera + 0x770, 8);
    memcpy(&second, camera + 0x778, 8);
    memcpy(&mode, camera + 0x868, 4);
    memcpy(local, camera + 0x590, 64);
    assert(anchor == object && second == object && mode == 1);
    assert(!local[0] && !local[1] && !local[2] && !local[3] && local[4] == 1 && local[9] == 1 &&
           local[14] == 1 && !local[5] && !local[8] && !local[13]);
    assert(1 * RC_BANK + 0x2d0 + 8 <= 0x590 && 0x868 + 4 <= RC_CAMERA_SIZE);
    /* Ancestors through the class test, the object itself first. */
    void *vt = test_rc_vtable;
    test_rc_vtable[0x11e8 / 8] = (void *)test_rc_is_class;
    memset(test_rc_object, 0, sizeof(test_rc_object));
    memset(test_rc_zone, 0, sizeof(test_rc_zone));
    memset(test_rc_sector, 0, sizeof(test_rc_sector));
    memcpy(test_rc_object, &vt, 8);
    memcpy(test_rc_zone, &vt, 8);
    memcpy(test_rc_sector, &vt, 8);
    void *z = test_rc_zone, *s = test_rc_sector;
    memcpy(test_rc_object + 0x70, &z, 8);
    memcpy(test_rc_zone + 0x70, &s, 8);
    assert(rc_ancestor(test_rc_object, 0x6d) == test_rc_zone &&
           rc_ancestor(test_rc_object, 0xf) == test_rc_sector && !rc_ancestor(test_rc_object, 0x33));
    assert(rc_ancestor(test_rc_zone, 0x6d) == test_rc_zone && !rc_ancestor(NULL, 0x6d));
    /* Sites and calls: original -> ours -> original by CAS; anything else is foreign. */
    test_rc_reset();
    test_rc_write_original_sites();
    unsigned char *saved_page = rc_page, *saved_stubs = rc_stubs;
    test_rc_pages();
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 0);
    }
    for (unsigned g = 0; g < RC_GROUPS; g++) {
        assert(rc_install_group(g));
    }
    assert(rc_installed_groups == (1u << RC_GROUPS) - 1 && rc_patched);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 1);
        int32_t d;
        memcpy(&d, X4P(rc_sites[i].rva) + 3, 4);
        assert(X4P(rc_sites[i].rva) + 7 + d == rc_page + 8u * rc_sites[i].slot);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 1);
        int32_t d;
        memcpy(&d, X4P(rc_calls[i].rva) + 1, 4);
        assert(X4P(rc_calls[i].rva) + 5 + d == rc_stubs + 0x20u * i);
    }
    /* The mining jump: jmp rel32 to its thunk, 66 90; the thunk calls rc_mining_near and resumes at 0x788720. */
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        assert(rc_jump_state(i) == 1 && rc_jump_done[i]);
        unsigned char *at = X4P(rc_jumps[i].rva);
        int32_t d;
        memcpy(&d, at + 1, 4);
        assert(at[0] == 0xe9 && at + 5 + d == rc_jump_stub(i) && at[5] == 0x66 && at[6] == 0x90);
    }
    {
        unsigned char *stub = rc_jump_stub(0);
        void *fn, *resume;
        assert(!memcmp(stub, "\x48\x83\xec\x20\x48\x89\xf9\x4c\x89\xea\x49\x89\xf0\x48\xb8", 15));
        memcpy(&fn, stub + 15, 8);
        assert(fn == (void *)rc_mining_near);
        assert(!memcmp(
                stub + 23,
                "\xff\xd0\x48\x83\xc4\x20\x0f\xb6\xd8\x41\xbc\x02\x00\x00\x00\x41\xbe\x17\x00\x00\x00"
                "\x44\x89\xb5\xe8\x01\x00\x00\x48\xc7\x44\x24\x60\x00\x00\x00\x00\xff\x25\x00\x00\x00\x00",
                43));
        memcpy(&resume, stub + 66, 8);
        assert(resume == X4P(0x788720u) && RC_JUMP_STUBS + 0x80u * RC_JUMPS <= RC_STUB_SIZE);
        assert(RC_CALLS * 0x20u <= RC_THUNKS && RC_THUNKS + RC_THUNK_SITES * RC_THUNK_SIZE <= RC_JUMP_STUBS);
    }
    /* region_sim's thunk: rax rcx rdx r8 kept, rc_rsim_zone_sector(rsi), rel32 jumps to X4's four labels from where it lies. */
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jumps[i].rva == RCF_ZONE_SECTOR_SITE) {
            unsigned char *const stub = rc_jump_stub(i);
            void *fn;
            assert(!memcmp(
                    stub,
                    "\x48\x83\xec\x40\x48\x89\x44\x24\x20\x48\x89\x4c\x24\x28\x48\x89\x54\x24\x30\x4c\x89\x44\x24\x38\x48\x89\xf1\x48\xb8",
                    29));
            memcpy(&fn, stub + 29, 8);
            assert(fn == (void *)rc_rsim_zone_sector && rc_jumps[i].group == RC_REGION_SIM);
            const unsigned at[4] = {37 + 44, 37 + 49, 37 + 66, 37 + 71},
                           to[4] = {RCF_ZONE_SECTOR_FOUND, RCF_ZONE_SECTOR_UNTESTED, RCF_ZONE_SECTOR_UNTESTED,
                                    RCF_ZONE_SECTOR_WALK};
            for (unsigned k = 0; k < 4; k++) {
                int32_t d;
                memcpy(&d, stub + at[k], 4);
                assert(stub + at[k] + 4 + d == X4P(to[k]));
            }
            assert(!memcmp(stub + 37, "\xff\xd0\x49\x89\xc1", 5) &&
                   !memcmp(stub + 37 + 29, "\x49\x83\xf9\x01\x72\x12\x74\x0b\x4c\x89\xcb\x41\xb4\x01\xe9",
                           15));
            assert(stub[37 + 48] == 0xe9 && stub[37 + 64] == 0x0f && stub[37 + 65] == 0x84 &&
                   stub[37 + 70] == 0xe9);
            {
                unsigned char copy[0x80];
                assert(rc_rsim_zone_stub_bytes(copy, stub) == 112u && !memcmp(copy, stub, 112));
            }
            assert(!memcmp(stub + 37 + 53, "\xf7\x84\x30\x1c\x01\x00\x00\x00\x00\x01\x00",
                           11)); /* X4's test, whole */
        }
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        if (rc_jumps[i].rva == RCF_ZONE_REMOVED_SITE) {
            unsigned char *const stub = rc_jump_stub(i);
            void *fn;
            assert(!memcmp(stub,
                           "\x48\x83\xec\x30\x48\x89\x44\x24\x20\x48\x89\x4c\x24\x28\x48\x89\xc1\x48\xb8",
                           19));
            memcpy(&fn, stub + 19, 8);
            assert(fn == (void *)rc_rsim_zone_kept && rc_jumps[i].group == RC_REGION_SIM &&
                   rc_jumps[i].resume == RCF_ZONE_REMOVED_KEEP);
            const unsigned at[4] = {27 + 27, 27 + 32, 27 + 49, 27 + 54},
                           to[4] = {RCF_ZONE_REMOVED_SKIP, RCF_ZONE_REMOVED_KEEP, RCF_ZONE_REMOVED_SKIP,
                                    RCF_ZONE_REMOVED_KEEP};
            for (unsigned k = 0; k < 4; k++) {
                int32_t d;
                memcpy(&d, stub + at[k], 4);
                assert(stub + at[k] + 4 + d == X4P(to[k]));
            }
            assert(!memcmp(stub + 27, "\xff\xd0\x48\x89\xc2", 5) &&
                   !memcmp(stub + 27 + 19, "\x48\x83\xfa\x01\x72\x0b\x0f\x87", 8) && stub[27 + 31] == 0xe9);
            assert(!memcmp(stub + 27 + 36, "\xf7\x84\x01\x1c\x01\x00\x00\x00\x00\x04\x00\x0f\x85", 13) &&
                   stub[27 + 53] == 0xe9);
            {
                unsigned char copy[0x80];
                assert(rc_rsim_kept_stub_bytes(copy, stub) == 85u && !memcmp(copy, stub, 85));
            }
        }
    }
    /* The address table: unique names and RVAs, and every call, jump and pin of the fields work's groups in it. */
    {
        const unsigned rows = (unsigned)(sizeof(rc_field_addresses) / sizeof(*rc_field_addresses));
        assert(rows >= 45);
        for (unsigned a = 0; a < rows; a++) {
            for (unsigned b = a + 1; b < rows; b++) {
                assert(strcmp(rc_field_addresses[a].name, rc_field_addresses[b].name) &&
                       rc_field_addresses[a].rva != rc_field_addresses[b].rva);
            }
        }
#define TEST_FA_HAS(x)                                 \
    do {                                               \
        int found = 0;                                 \
        for (unsigned a = 0; a < rows; a++)            \
            found |= rc_field_addresses[a].rva == (x); \
        assert(found);                                 \
    } while (0)
        for (unsigned i = 57; i <= RC_SCAN_CALL; i++) {
            TEST_FA_HAS(rc_calls[i].rva);
            TEST_FA_HAS(rc_calls[i].target);
        }
        for (unsigned i = 0; i < RC_JUMPS; i++) {
            if (rc_jumps[i].group == RC_REGION_SIM) {
                TEST_FA_HAS(rc_jumps[i].rva);
                TEST_FA_HAS(rc_jumps[i].resume);
            }
        }
        for (unsigned p = 0; p < RC_PINS; p++) {
            if (rc_pins[p].group == RC_FIELD_STORES || rc_pins[p].group == RC_REGION_SIM ||
                rc_pins[p].group == RC_FIELD_SCAN) {
                TEST_FA_HAS(rc_pins[p].rva);
            }
        }
        TEST_FA_HAS(RC_FILL_MANAGER);
        TEST_FA_HAS(RC_FILL_RADII);
        TEST_FA_HAS(RC_VIEW_INDEX);
        TEST_FA_HAS(RC_VIEW_INDEX_ALT);
        TEST_FA_HAS(RC_FV_FACTOR);
        TEST_FA_HAS(RCF_ZONE_SECTOR_FOUND);
        TEST_FA_HAS(RCF_ZONE_SECTOR_NONE);
        TEST_FA_HAS(RCF_ZONE_SECTOR_UNTESTED);
        TEST_FA_HAS(RCF_VECTOR_INSERT);
#undef TEST_FA_HAS
    }
    assert(rc_stubs[0] == 0xff && rc_stubs[1] == 0x25 && *(void **)(rc_stubs + 6) == (void *)rc_camera_zone &&
           *(void **)(rc_stubs + 0x29) == (void *)rc_camera_sector &&
           *(void **)(rc_stubs + 0x49) == (void *)rc_active_camera &&
           *(void **)(rc_stubs + 0x66) == (void *)rc_effect_creator);
    /* Stubs 1 and 2 first move the policy's object (r12) into a free volatile register. */
    assert(!memcmp(rc_stubs + 0x20, "\x4d\x89\xe0\xff\x25\x00\x00\x00\x00", 9) &&
           !memcmp(rc_stubs + 0x40, "\x4c\x89\xe1\xff\x25\x00\x00\x00\x00", 9));
    assert(rc_owned());
    *rc_manager_camera() = rc_page + 0x10;
    assert(!rc_owned());
    *rc_manager_camera() = NULL;
    assert(rc_owned());
    void *wrong = rc_page;
    memcpy(rc_page + 8, &wrong, 8);
    assert(!rc_owned());
    void *shadow = rc_page + RC_SHADOW;
    memcpy(rc_page + 8, &shadow, 8);
    /* The settings stand-in: its slot and the session's effect distance (a player's own value never reaches the cull). */
    memcpy(rc_page + 24, &wrong, 8);
    assert(!rc_owned());
    rc_page_slots();
    assert(rc_owned());
    {
        const float own = 0.3f;
        memcpy(rc_page + RC_SETTINGS_SHADOW + 0x24, &own, 4);
        assert(!rc_owned());
        rc_page_slots();
        assert(rc_owned());
        unsigned site = RC_SITES;
        for (unsigned i = 0; i < RC_SITES; i++) {
            if (rc_sites[i].slot == RC_SLOT_SETTINGS) {
                site = i;
            }
        }
        assert(site < RC_SITES && rc_sites[site].group == RC_EFFECTS && !rc_sites[site].object &&
               rc_site_target(site) == RC_SETTINGS);
        int32_t d;
        memcpy(&d, X4P(rc_sites[site].rva) + 3, 4);
        const unsigned char *settings = *(unsigned char *const *)(X4P(rc_sites[site].rva) + 7 + d);
        float distance = 0;
        memcpy(&distance, settings + 0x24, 4);
        assert(settings == rc_page + RC_SETTINGS_SHADOW && distance == RC_EFFECT_DISTANCE);
    }
    /* The load window: the arm holds X4's own field at the session's value and keeps the player's, the install gives it
     * back (not over a value the menu set meanwhile); unreadable settings refuse. */
    {
        void *const saved_settings = *(void **)(X4P(RC_SETTINGS));
        static __declspec(align(16)) unsigned char fake_settings[0x40];
        float now = 0;
        const float own = 0.3f, menu = 0.8f;
        memset(fake_settings, 0, sizeof(fake_settings));
        memcpy(fake_settings + 0x24, &own, 4);
        *(void **)(X4P(RC_SETTINGS)) = NULL;
        assert(!rc_effect_hold() && !rc_effect_held);
        *(void **)(X4P(RC_SETTINGS)) = fake_settings + 1;
        assert(!rc_effect_hold() && !rc_effect_held);
        *(void **)(X4P(RC_SETTINGS)) = fake_settings;
        assert(rc_effect_hold() && rc_effect_held && rc_effect_own == own);
        memcpy(&now, fake_settings + 0x24, 4);
        assert(now == RC_EFFECT_DISTANCE);
        assert(rc_effect_hold() &&
               rc_effect_own == own); /* the rerun after the loading-UI reload keeps the first value */
        rc_effect_give_back();
        memcpy(&now, fake_settings + 0x24, 4);
        assert(!rc_effect_held && now == own);
        rc_effect_give_back();
        memcpy(&now, fake_settings + 0x24, 4);
        assert(now == own);
        assert(rc_effect_hold());
        memcpy(fake_settings + 0x24, &menu, 4); /* the slider while held */
        rc_effect_give_back();
        memcpy(&now, fake_settings + 0x24, 4);
        assert(!rc_effect_held && now == menu);
        *(void **)(X4P(RC_SETTINGS)) = saved_settings;
    }
    X4P(rc_sites[5].rva + 1)[0] ^= 0x40;
    assert(rc_site_state(5) < 0 && !rc_owned());
    assert(!rc_remove_patches() && rc_site_done[5] && !rc_site_done[0] && !rc_call_done[0]);
    X4P(rc_sites[5].rva + 1)[0] ^= 0x40;
    X4P(rc_calls[1].rva)[0] = 0xe9;
    assert(rc_call_state(1) < 0);
    X4P(rc_calls[1].rva)[0] = 0xe8; /* call already restored */
    assert(rc_remove_patches() && !rc_installed_groups);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        assert(rc_jump_state(i) == 0 && !rc_jump_done[i]);
    }
    rc_patched = 0;
    /* Under the policy the ten object sites take the thunk form (call rel32 to their thunk, 66 90). */
    {
        unsigned thunks = 0;
        rc_policy = 1;
        for (unsigned g = 0; g < RC_GROUPS; g++) {
            assert(rc_install_group(g));
        }
        for (unsigned i = 0; i < RC_SITES; i++) {
            if (!rc_sites[i].object) {
                assert(rc_site_state(i) == 1 && rc_site_ours(i) == 1);
                continue;
            }
            ++thunks;
            assert(rc_site_state(i) == 2 && rc_site_ours(i) == 2);
            unsigned char *at = X4P(rc_sites[i].rva);
            int32_t d;
            memcpy(&d, at + 1, 4);
            assert(at[0] == 0xe8 && at + 5 + d == rc_thunk(i) && at[5] == 0x66 && at[6] == 0x90);
        }
        assert(thunks == RC_THUNK_SITES && rc_thunk(RC_SITES - 1) == NULL && rc_owned());
        unsigned site = 0;
        while (!rc_sites[site].object) {
            ++site;
        }
        X4P(rc_sites[site].rva + 6)[0] = 0x91;
        assert(rc_site_state(site) < 0 && !rc_owned());
        X4P(rc_sites[site].rva + 6)[0] = 0x90;
        assert(rc_owned());
        DWORD prot;
        assert(VirtualProtect(rc_stubs, RC_STUB_SIZE, PAGE_EXECUTE_READWRITE, &prot));
        rc_thunk(site)[0x10] ^= 1;
        assert(!rc_stubs_owned());
        rc_thunk(site)[0x10] ^= 1;
        assert(rc_stubs_owned());
        assert(VirtualProtect(rc_stubs, RC_STUB_SIZE, prot, &prot));
        assert(rc_remove_patches() && !rc_installed_groups);
        for (unsigned i = 0; i < RC_SITES; i++) {
            assert(rc_site_state(i) == 0);
        }
        rc_policy = 0;
        rc_patched = 0;
    }
    /* Arming refusals (the plain image has no pinned code). */
    test_rc_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    view_installed = 1;
    mt_region.mode = MT_SYNC;
    mt_traffic.mode = MT_SYNC;
    mt_installed = 1;
    assert(!rc_arm(-1) && !rc_arm(RC_GROUPS));
    mt_installed = 0;
    assert(!rc_arm(RC_FIELDS) && !strcmp(rc_stage, "needs"));
    mt_installed = 1; /* the install needs the pass join */
    stats.active = 0;
    assert(!rc_arm(RC_REGION));
    stats.active = 1;
    stats.issued = 1;
    assert(!rc_arm(RC_REGION));
    stats.issued = 0;
    boot_phase = 1;
    assert(!rc_arm(RC_FIELDS));
    boot_phase = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!rc_arm(RC_TRAFFIC));
    ui_thread = GetCurrentThreadId();
    view_installed = 0;
    assert(!rc_arm(RC_FIELDS) && !strcmp(rc_stage, "needs"));
    view_installed = 1;
    mt_region.mode = MT_OBSERVE;
    assert(!rc_arm(RC_REGION) && !strcmp(rc_stage, "needs"));
    mt_region.mode = MT_SYNC;
    mt_traffic.mode = MT_OFF;
    assert(!rc_arm(RC_TRAFFIC) && !strcmp(rc_stage, "needs"));
    mt_traffic.mode = MT_SYNC;
    for (unsigned g = 0; g < RC_GROUPS; g++) {
        assert(!rc_arm((int)g) &&
               !strcmp(rc_stage, g == RC_POLICY || g == RC_VIEW_SCENES || g == RC_FIELD_FILL ||
                                                 g == RC_TRAFFIC_PASS || g == RC_FIELD_STORES ||
                                                 g == RC_REGION_SIM || g == RC_EFFECT_VIEWS
                                         ? "needs"
                                         : "pins") &&
               !rc_installed);
    }
    /* The policy needs the traffic or the highway group armed first. */
    rc_armed_groups = 1u << RC_HIGHWAY;
    assert(!rc_arm(RC_POLICY) && !strcmp(rc_stage, "pins"));
    rc_armed_groups = 0;
    for (unsigned i = 0; i < RC_SITES; i++) {
        rc_armed_groups = rc_sites[i].group == RC_FIELD_FILL ? 1u << RC_FIELDS
                                                             : 0; /* the fill arms after the fields group */
        X4P(rc_sites[i].rva + 3)[0] ^= 1;
        assert(!rc_arm(rc_sites[i].group) && !strcmp(rc_stage, "site"));
        X4P(rc_sites[i].rva + 3)[0] ^= 1;
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        rc_armed_groups =
                rc_calls[i].group == RC_POLICY         ? 1u << RC_HIGHWAY
                : rc_calls[i].group == RC_VIEW_SCENES  ? 1u << RC_SCENES
                : rc_calls[i].group == RC_FIELD_FILL   ? 1u << RC_FIELDS
                : rc_calls[i].group == RC_TRAFFIC_PASS ? 1u << RC_TRAFFIC_ROWS
                : rc_calls[i].group == RC_FIELD_STORES
                        ? (1u << RC_REGION) | (1u << RC_FIELD_FILL)
                        : 0; /* the policy arms after the highway or traffic group, view scenes after the scenes, the fill after the fields, the pass after the rows, the stores after region sim and fill views */
        rc_rsim = rc_fill_views = rc_calls[i].group == RC_FIELD_STORES;
        X4P(rc_calls[i].rva + 2)[0] ^= 1;
        assert(!rc_arm(rc_calls[i].group) && !strcmp(rc_stage, "site"));
        X4P(rc_calls[i].rva + 2)[0] ^= 1;
    }
    rc_rsim = rc_fill_views = 0;
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        rc_armed_groups = rc_jumps[i].group == RC_TRAFFIC_PASS  ? 1u << RC_TRAFFIC_ROWS
                          : rc_jumps[i].group == RC_VIEW_SCENES ? 1u << RC_SCENES
                          : rc_jumps[i].group == RC_REGION_SIM  ? 1u << RC_REGION
                                                                : 0;
        rc_rsim = rc_jumps[i].group == RC_REGION_SIM; /* region_sim arms after region 'sim' */
        X4P(rc_jumps[i].rva + 3)[0] ^= 1;
        assert(!rc_arm(rc_jumps[i].group) && !strcmp(rc_stage, "site"));
        X4P(rc_jumps[i].rva + 3)[0] ^= 1;
    }
    rc_rsim = 0;
    rc_armed_groups = 0;
    /* Frames: values first, then the lazy install of every armed group (fields and traffic here). */
    world_identity_entry *prior_identities = world_identities;
    unsigned prior_identity_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x5ca73, 0x176a99));
    static __declspec(align(16)) unsigned char universe[0x400];
    void *live_player = (void *)0x1111, *live_camera = (void *)0x2222;
    memset(universe, 0, sizeof(universe));
    memcpy(universe + 0x230, &live_player, 8);
    memcpy(universe + 0x3d0, &live_camera, 8);
    *(void **)(X4P(RC_UNIVERSE)) = universe;
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = (1u << RC_FIELDS) | (1u << RC_TRAFFIC);
    *(uint64_t *)(test_rc_object + 8) = 0x5ca73;
    view_latched = 1;
    view_count = 1;
    view_points[0] = x4_component_from_pointer(object);
    view_ids[0] = 0x5ca73;
    mt_worker_waits = 1;
    mt_worker_wakes = 0; /* the MoveWorker is parked at its frame start */
    assert(rc_join_point(6) && !rc_installed_groups &&
           !rc_install_waits); /* no stand-in yet: nothing to install */
    stats.issued = 7;
    assert(rc_frame(7) && !rc_installed_groups && !rc_patched); /* slot 6 only sets the stand-in */
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    assert(rc_join_point(7) && !strcmp(rc_stage, "installed") && rc_install_tick == 7 && !rc_install_waits);
    assert(rc_installed_groups == ((1u << RC_FIELDS) | (1u << RC_TRAFFIC)) && rc_patched);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) ==
               (rc_sites[i].group == RC_FIELDS || rc_sites[i].group == RC_TRAFFIC ? 1 : 0));
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) ==
               (rc_calls[i].group == RC_FIELDS || rc_calls[i].group == RC_TRAFFIC ? 1 : 0));
    }
    unsigned char *a = rc_page + RC_CAMERAS, *b = a + RC_CAMERA_SIZE;
    void *parent;
    assert(*rc_manager_camera() == a && *rc_shadow_camera() == a && *rc_shadow_player() == object &&
           rc_next == 1 && rc_updates == 1);
    assert(rc_viewpoint_id == 0x5ca73 && rc_viewpoint_key == 0x176a99 && rc_tick == 7 &&
           rc_view_zone == test_rc_zone && rc_view_sector == test_rc_sector);
    memcpy(&parent, a + 0x30, 8);
    assert(parent == object);
    memcpy(&parent, a + RC_BANK + 0x30, 8);
    assert(parent == object);
    memcpy(&parent, a + 0x770, 8);
    assert(parent == object);
    /* The replacements answer for the stand-in. */
    void *out = (void *)1;
    assert(rc_camera_zone(NULL, &out) == &out && out == test_rc_zone);
    assert(rc_camera_sector(NULL, &out, NULL) == &out && out == test_rc_sector);
    assert(rc_active_camera(NULL) == a && rc_stub_calls[0] == 1 && rc_stub_calls[1] == 1 &&
           rc_stub_calls[2] == 1);
    /* The controllable for UniverseFrameUpdate's highway parameter: the viewpoint's class-0x75 ancestor, then
     * class-0x75 parents of class 0x6f (a ship carried by a carrier) until a class-0x6f parent is not one. */
    {
        static __declspec(align(16)) unsigned char ship[0x100], carrier[0x100], holder[0x100];
        static void *cvt[0x11e8 / 8 + 1];
        cvt[0x11e8 / 8] = (void *)test_rc_controllable_class;
        void *cv = cvt;
        memset(ship, 0, sizeof(ship));
        memset(carrier, 0, sizeof(carrier));
        memset(holder, 0, sizeof(holder));
        memcpy(ship, &cv, 8);
        memcpy(carrier, &cv, 8);
        memcpy(holder, &cv, 8);
        test_rc_ship = ship;
        test_rc_carrier = carrier;
        test_rc_holder = holder;
        void *q = holder;
        memcpy(ship + 0x70, &q, 8);
        q = carrier;
        memcpy(holder + 0x70, &q, 8);
        unsigned char *anchor_now = NULL;
        memcpy(&anchor_now, a + 0x770, 8);
        void *saved_anchor = anchor_now, *sp = ship;
        memcpy(a + 0x770, &sp, 8);
        void *found = (void *)1;
        assert(rc_controllable_a(NULL, &found) == &found && found == carrier && rc_stub_calls[4] == 1);
        test_rc_carrier_is_ship = 0;
        found = (void *)1;
        assert(rc_controllable_b(NULL, &found) == &found && found == ship && rc_stub_calls[5] == 1);
        test_rc_carrier_is_ship = 1;
        memcpy(a + 0x770, &saved_anchor, 8);
        /* The viewpoint itself is no controllable and has none above: none. */
        found = (void *)1;
        assert(rc_controllable_a(NULL, &found) == &found && !found);
    }
    /* Through the executable stubs, as the patched calls reach them. */
    assert(((void *(*)(void))(void *)rc_stub(2))() == a && rc_stub_calls[2] == 2);
    out = NULL;
    assert(((void **(*)(void *, void **))(void *)rc_stub(1))(NULL, &out) == &out && out == test_rc_sector &&
           rc_stub_calls[1] == 2);
    stats.issued = 8;
    assert(rc_frame(8) && *rc_manager_camera() == b && *rc_shadow_camera() == b && rc_next == 0);
    memcpy(&parent, b + 0x30, 8);
    assert(parent == object);
    /* The viewpoint's ID no longer matches (reused memory): no stand-in; the shadow universe holds the live player and camera. */
    *(uint64_t *)(test_rc_object + 8) = 0x999;
    stats.issued = 9;
    assert(rc_frame(9) && !*rc_manager_camera() && *rc_shadow_player() == live_player &&
           *rc_shadow_camera() == live_camera && rc_native_frames == 1 && !rc_viewpoint_id &&
           !rc_viewpoint_key);
    *(uint64_t *)(test_rc_object + 8) = 0x5ca73;
    view_count = 0;
    stats.issued = 10;
    assert(rc_frame(10) && !*rc_manager_camera() && rc_native_frames == 2);
    view_count = 1;
    stats.issued = 11;
    assert(rc_frame(11) && *rc_manager_camera() == a);
    /* The world going (appStateFlags & 8 while X4's teardown runs: Exit to main menu): at the first look the stand-ins go
     * off (no camera, the shadow universe with X4's own player, and no camera either: X4 deletes its own first and clears
     * only its own pointer) and every stub read is X4's; the frame latches
     * none; with the flag down again (the teardown returned) the world is still gone. g_Universe no longer the latched
     * universe is gone as well, the flag never seen. A new install (rc_arm) starts again. */
    {
        uint32_t *flags = (uint32_t *)(X4P(MT_APP_FLAGS));
        const uint32_t kept = *flags;
        const LONG64 offs = rc_gone_offs, asks = rc_gone_asks;
        const uint64_t natives = rc_native_frames, updates = rc_updates, tick = rc_tick;
        assert(rc_universe == (void *)universe && rc_standin(rc_manager_camera()) == a &&
               rc_gone_offs == offs && rc_gone_asks == asks && !rc_gone);
        *flags = kept | MT_TEARDOWN;
        assert(!rc_standin(rc_manager_camera()) && rc_gone && rc_gone_offs == offs + 1 &&
               rc_gone_asks == asks + 1);
        assert(!*rc_manager_camera() && !*rc_manager2_camera() && *rc_shadow_player() == live_player &&
               !*rc_shadow_camera());
        assert(!rc_two_sectors() && !rc_standin(rc_manager2_camera()) && rc_gone_offs == offs + 1 &&
               rc_gone_asks == asks + 2 + (rc_policy ? 1 : 0));
        for (unsigned k = 2; k < VIEW_MAX; k++) {
            assert(!*rc_k_manager_camera(k));
        }
        stats.issued = 12;
        assert(rc_frame(12) && !*rc_manager_camera() && *rc_shadow_player() == live_player &&
               !*rc_shadow_camera() && rc_native_frames == natives + 1);
        *flags = kept;
        stats.issued = 13;
        assert(rc_frame(13) && !*rc_manager_camera() && !rc_standin(rc_manager_camera()) &&
               rc_native_frames == natives + 2);
        rc_teardown_watch();
        assert(rc_gone && rc_gone_offs == offs + 1);
        char gone[3072];
        assert(rc_status(gone, sizeof(gone)) > 0 && strstr(gone, " gone=1/"));
        /* g_Universe another (the flag never seen): gone as well. */
        static __declspec(align(16)) unsigned char universe2[0x400];
        void *player2 = (void *)0x3333, *camera2 = (void *)0x4444;
        memset(universe2, 0, sizeof(universe2));
        memcpy(universe2 + 0x230, &player2, 8);
        memcpy(universe2 + 0x3d0, &camera2, 8);
        InterlockedExchange(&rc_gone, 0);
        stats.issued = 14;
        assert(rc_frame(14) && *rc_manager_camera() == b && rc_standin(rc_manager_camera()) == b);
        *(void **)(X4P(RC_UNIVERSE)) = universe2;
        assert(!rc_standin(rc_manager_camera()) && rc_gone && rc_gone_offs == offs + 2 &&
               *rc_shadow_player() == player2 && !*rc_shadow_camera());
        *(void **)(X4P(RC_UNIVERSE)) = universe;
        assert(!rc_standin(rc_manager_camera())); /* kept: not the universe that decides once gone */
        /* A new install's world (rc_arm with nothing installed clears it; here by hand). */
        InterlockedExchange(&rc_gone, 0);
        rc_universe = NULL;
        stats.issued = 15;
        assert(rc_frame(15) && *rc_manager_camera() == a && rc_universe == (void *)universe &&
               rc_standin(rc_manager_camera()) == a);
        rc_native_frames = natives;
        rc_updates = updates;
        rc_tick = tick;
        stats.issued = 11; /* the frames above as if not run (the rows below) */
    }
    /* Guards: the admitted tick on the MoveWorker only; a failure stops at the next check. */
    assert(rc_owned());
    assert(!rc_frame(10) && rc_failures == 1 && !strcmp(rc_stage, "frame_guard") && !rc_check());
    char text[4096];
    assert(rc_status(text, sizeof(text)) > 0);
    /* Between the two parts: pin_fail=, the last pin an earlier part of this test made fail. */
    assert(strstr(text, "mode=view installed=1 frame=11 viewpoint=5ca73 key=0000000000176a99 updates=5 native_frames=2 restored=0 stage=frame_guard failures=1 "));
    assert(strstr(
            text,
            " groups=fields,traffic patched=fields,traffic stub_calls=1/2/2/0/2/1 install_tick=7 install_waits=0 join_install=0/0/0 effects=0/0 effect_rows=0"));
    /* Viewpoint 2 (the second latched view point): the second manager's stand-in camera, its zone (0x6d) and
     * class-0x58 ancestor for the scene choice's active-camera calls; gone when its ID no longer matches. */
    {
        static __declspec(align(16)) unsigned char second[0x100];
        memset(second, 0, sizeof(second));
        void *sv = test_rc_vtable, *zp = test_rc_zone;
        memcpy(second, &sv, 8);
        memcpy(second + 0x70, &zp, 8);
        *(uint64_t *)(second + 8) = 0x5ca74;
        assert(!*rc_manager2_camera() && !rc_vp2_zone && !rc_vp2_sector);
        LONG64 before[RC_CALLS];
        for (unsigned i = 0; i < RC_CALLS; i++) {
            before[i] = rc_stub_calls[i];
        }
        view_count = 2;
        view_points[1] = x4_component_from_pointer(second);
        view_ids[1] = 0x5ca74;
        stats.issued = 12;
        assert(rc_frame(12));
        unsigned char *c2 = rc_page + RC_CAMERAS2;
        void *anchor2;
        memcpy(&anchor2, c2 + 0x770, 8);
        assert(*rc_manager2_camera() == c2 && anchor2 == second && rc_vp2_zone == test_rc_zone &&
               rc_vp2_sector == test_rc_sector && rc_vp2_id == 0x5ca74);
        assert(*rc_manager_camera() != c2 && rc_owned());
        void *out = NULL;
        assert(rc_scene_sector6(NULL, &out) == &out && out == test_rc_sector);
        out = NULL;
        assert(rc_scene_zone7(NULL, &out) == &out && out == test_rc_zone);
        assert(rc_scene_active8() == c2);
        /* as X4 calls it: what it holds in the registers its own function leaves alone is there afterwards */
        test_keeps_all(rc_stub(8), c2, second, (uintptr_t)c2);
        before[8]++; /* the call just made */
        out = NULL;
        assert(rc_scene_sector9(NULL, &out) == &out && out == test_rc_sector);
        out = NULL;
        assert(rc_scene_sector10(NULL, &out) == &out && out == test_rc_sector);
        for (unsigned i = 6; i <= 10; i++) {
            assert(rc_stub_calls[i] == before[i] + 1);
        }
        /* Through the executable stub, as the patched call in Zone::vfunc943 reaches it. */
        out = NULL;
        assert(((void **(*)(void *, void **))(void *)rc_stub(6))(NULL, &out) == &out &&
               out == test_rc_sector);
        stats.issued = 13;
        assert(rc_frame(13) && *rc_manager2_camera() == c2 + RC_CAMERA_SIZE &&
               rc_vp2_updates == 2); /* alternates */
        *rc_manager2_camera() = rc_page + 0x10;
        assert(!rc_owned());
        *rc_manager2_camera() = c2;
        assert(rc_owned());
        void *wrong = rc_page;
        memcpy(rc_page + 16, &wrong, 8);
        assert(!rc_owned());
        void *m2 = rc_page + RC_MANAGER2;
        memcpy(rc_page + 16, &m2, 8);
        *(uint64_t *)(second + 8) = 0x999;
        stats.issued = 14;
        assert(rc_frame(14) && !*rc_manager2_camera() && !rc_vp2_zone && !rc_vp2_id);
        view_count = 1;
        view_points[1] = x4_component_none();
        view_ids[1] = 0;
        char status[3072];
        assert(rc_status(status, sizeof(status)) > 0 &&
               strstr(status, " key2=0000000000000000 scene_calls="));
    }
    /* SetParent's camera context call: the anchor test read a stand-in (viewpoint 1), the events go out for
     * the live player camera; any other camera passes unchanged; a stand-in without a live camera: no call. */
    {
        LONG64 before = rc_stub_calls[RC_CONTEXT_CALL];
        void *old_parent = (void *)0x3333, *new_parent = (void *)0x4444;
        rc_context_native = test_rc_context_native;
        test_rc_context_hits = 0;
        memset(test_rc_context_args, 0, sizeof(test_rc_context_args));
        assert(*rc_shadow_camera() == a || *rc_shadow_camera() == b);
        rc_context_events(a, old_parent, new_parent);
        assert(test_rc_context_hits == 1 && test_rc_context_args[0] == live_camera &&
               test_rc_context_args[1] == old_parent && test_rc_context_args[2] == new_parent);
        rc_context_events(b, new_parent, old_parent);
        assert(test_rc_context_hits == 2 && test_rc_context_args[0] == live_camera &&
               test_rc_context_args[1] == new_parent);
        void *other = (void *)0x5555;
        rc_context_events(other, old_parent, new_parent);
        assert(test_rc_context_hits == 3 &&
               test_rc_context_args[0] == other); /* the live camera itself (no stand-in latched) */
        /* Through the executable stub, as the patched call in SetParent reaches it. */
        ((void (*)(void *, void *, void *))(void *)rc_stub(RC_CONTEXT_CALL))(a, old_parent, new_parent);
        assert(test_rc_context_hits == 4 && test_rc_context_args[0] == live_camera);
        void *none = NULL;
        memcpy(universe + 0x3d0, &none, 8);
        rc_context_events(a, old_parent, new_parent);
        assert(test_rc_context_hits == 4 && rc_context_skipped == 1);
        memcpy(universe + 0x3d0, &live_camera, 8);
        assert(rc_stub_calls[RC_CONTEXT_CALL] == before + 5);
        char status[3072];
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " context_calls=") &&
               strstr(status, " context_skipped=1"));
        rc_context_native = NULL;
        rc_context_skipped = 0;
    }
    /* Viewpoint policy: the object's sector picks the view point (2 only where view point 1 is not). */
    {
        test_rcp_world();
        void *saved_points[2] = {x4_component_pointer(view_points[0]), x4_component_pointer(view_points[1])};
        uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
        unsigned saved_vcount = view_count;
        view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
        view_ids[0] = 0x5ca81;
        view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
        view_ids[1] = 0x5ca82;
        view_count = 2;
        stats.issued = 20;
        assert(rc_frame(20));
        void *camera2 = *rc_manager2_camera();
        void *shadow2_player, *shadow2_camera;
        memcpy(&shadow2_player, rc_page + RC_SHADOW2 + 0x230, 8);
        memcpy(&shadow2_camera, rc_page + RC_SHADOW2 + 0x3d0, 8);
        assert(camera2 && shadow2_player == test_rcp_ship_b && shadow2_camera == camera2 &&
               rc_view_sector58 == test_rcp_sector_a && rc_vp2_sector == test_rcp_sector_b &&
               rc_vp2_cluster == test_rcp_cluster && *rc_shadow_player() == test_rcp_ship_a);
        unsigned manager_site = RC_SITES, universe_site = RC_SITES, traffic_site = RC_SITES;
        for (unsigned i = 0; i < RC_SITES; i++) {
            if (rc_sites[i].object == RC_OBJ_R12 && manager_site == RC_SITES) {
                manager_site = i;
            }
            if (rc_sites[i].object == RC_OBJ_RDI && rc_sites[i].slot == RC_SLOT_UNIVERSE &&
                universe_site == RC_SITES) {
                universe_site = i;
            }
            if (rc_sites[i].object == RC_OBJ_R12_TRAFFIC && rc_sites[i].slot == RC_SLOT_UNIVERSE) {
                traffic_site = i;
            }
        }
        assert(manager_site < RC_SITES && universe_site < RC_SITES && traffic_site < RC_SITES);
        /* Off: always view point 1. */
        assert(rc_pick(test_rcp_part_b, manager_site) == rc_page + RC_MANAGER &&
               rc_pick(test_rcp_part_b, universe_site) == rc_page + RC_SHADOW);
        rc_policy = 1;
        rc_picks = rc_picks_two = 0;
        assert(rc_pick(test_rcp_part_b, manager_site) == rc_page + RC_MANAGER2 &&
               rc_pick(test_rcp_part_a, manager_site) == rc_page + RC_MANAGER);
        assert(rc_pick(test_rcp_part_b, universe_site) == rc_page + RC_SHADOW2 &&
               rc_pick(test_rcp_part_a, universe_site) == rc_page + RC_SHADOW);
        assert(rc_pick(test_rcp_traffic, traffic_site) == rc_page + RC_SHADOW2 &&
               rc_pick(NULL, universe_site) == rc_page + RC_SHADOW);
        void *za = test_rcp_zone_a;
        memcpy(test_rcp_traffic + 0x108, &za, 8); /* +0x108 wins over +0x100 */
        assert(rc_pick(test_rcp_traffic, traffic_site) == rc_page + RC_SHADOW);
        memset(test_rcp_traffic + 0x108, 0, 8);
#ifndef X4_RUST_BRIDGE /* a super highway's player: the one the sharing names, where its Move asks and nowhere else */
        {
            const LONG64 picks = rc_picks, picks_two = rc_picks_two;
            unsigned move = RC_SITES, camera = RC_SITES, world = 0;
            for (unsigned i = 0; i < RC_SITES; i++) {
                move = rc_sites[i].rva == RC_HIGHWAY_PLAYER ? i : move;
                camera = rc_sites[i].rva == 0x5f4d30u ? i : camera;
            }
            assert(move < RC_SITES && camera < RC_SITES && rc_sites[move].slot == RC_SLOT_UNIVERSE);
            const LONG64 at_move = rc_site_picks[move], at_camera = rc_site_picks[camera];
            test_rc_highway = test_rcp_part_b;
            test_rc_highway_world = &world;
            assert(rc_pick(test_rcp_part_b, move) == &world);
            assert(rc_pick(test_rcp_part_b, camera) == rc_page + RC_SHADOW2);
            assert(rc_pick(test_rcp_part_a, move) == rc_page + RC_SHADOW);
            test_rc_highway_world = NULL;
            assert(rc_pick(test_rcp_part_b, move) == rc_page + RC_SHADOW2);
            test_rc_highway = NULL;
            rc_picks = picks;
            rc_picks_two = picks_two;
            rc_site_picks[move] = at_move;
            rc_site_picks[camera] = at_camera;
        }
#endif
        assert(rc_picks == 7 && rc_picks_two == 3 && rc_site_picks[manager_site] == 3 &&
               rc_site_picks[universe_site] == 4 &&
               rc_site_picks[traffic_site] == 2 /* the two off picks too */);
        /* Policy rows: tick, site, choice, the object's runtime ID (a traffic object: its zone's), MoveWorker flag. */
        assert(!rc_pick_rows_arm(5, 0)); /* not before the first frame here: refused */
        *(uint64_t *)(test_rcp_part_b + 8) = 0x777;
        *(uint64_t *)(test_rcp_zone_b + 8) = 0x888;
        rc_pick_rows_ticks = stats.issued;
        rc_pick_rows = 0;
        assert(rc_pick(test_rcp_part_b, manager_site) == rc_page + RC_MANAGER2 &&
               rc_pick(test_rcp_traffic, traffic_site) == rc_page + RC_SHADOW2);
        out = NULL;
        rc_camera_sector(NULL, &out, test_rcp_part_b);
        assert(rc_pick_rows == 3);
        char prow[192];
        assert(rc_pick_row(0, prow, sizeof(prow)) > 0 &&
               strstr(prow, " two=1 key=0000000000000000 runtime=777 mover="));
        assert(rc_pick_row(1, prow, sizeof(prow)) > 0 && strstr(prow, " runtime=888 ") &&
               rc_pick_row(2, prow, sizeof(prow)) > 0 && strstr(prow, " site=101 two=1 "));
        assert(!rc_pick_row(3, prow, sizeof(prow)));
        rc_pick_rows_ticks = stats.issued - 1;
        assert(rc_pick(test_rcp_part_b, manager_site) && rc_pick_rows == 3); /* past the limit: none */
        /* a window from a tick: none before it, rows inside it */
        rc_pick_rows_ticks = 2;
        rc_pick_rows_from = stats.issued + 5;
        assert(rc_pick(test_rcp_part_b, manager_site) && rc_pick_rows == 3);
        rc_pick_rows_from = stats.issued - 1;
        assert(rc_pick(test_rcp_part_b, manager_site) && rc_pick_rows == 4);
        rc_pick_rows_from = 0;
        rc_pick_rows = RC_PICK_ROWS + 4;
        assert(rc_pick_row(1, prow, sizeof(prow)) > 0 && !strcmp(prow, "index=1 evicted=1"));
        /* View points 1 and 2's zone test and lane camera from the simulation's transforms at the thread's game time;
         * non-standin (foreign) cameras through the original helpers; all logged with their vector (sites 0x103, 0x104). */
        {
            rc_gtr_native = test_rcp_gtr;
            rc_zone_test_native = test_rcp_zone_native;
            rc_lane_camera_native = test_rcp_lane_native;
            test_rcp_gtr_calls = test_rcp_native_calls = 0;
            rc_pick_rows = 0;
            rc_pick_rows_ticks = stats.issued;
            void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
            double now = 0;
            memcpy(&now, (unsigned char *)tls[0] + 0x300, 8);
            void *cam2 = *rc_manager2_camera(), *cam1 = *rc_manager_camera();
            static unsigned char foreign_cam[0x100];
            __declspec(align(16)) float v[16];
            memset(v, 0x7f, sizeof(v));
            rc_zone_test(test_rcp_zone_b, v, cam2);
            assert(test_rcp_gtr_calls == 2 && test_rcp_gtr_self[0] == test_rcp_zone_b &&
                   test_rcp_gtr_ancestor[0] == test_rcp_cluster && test_rcp_gtr_self[1] == test_rcp_ship_b &&
                   test_rcp_gtr_ancestor[1] == test_rcp_cluster && test_rcp_gtr_time[0] == now);
            assert(v[0] == -5 && v[1] == -6 && v[2] == -7 && v[3] == 0 && v[4] == 1 && v[9] == 1 &&
                   v[14] == 1 && !test_rcp_native_calls); /* zone minus ship */
            /* View point 1 (cam1, k = 0) ALSO routes through rc_gtr (never published view caches). */
            memset(v, 0x7f, sizeof(v));
            rc_zone_test(test_rcp_zone_b, v, cam1);
            assert(test_rcp_gtr_calls == 4 && test_rcp_gtr_self[2] == test_rcp_zone_b &&
                   test_rcp_gtr_ancestor[2] == test_rcp_cluster && test_rcp_gtr_self[3] == test_rcp_ship_a &&
                   test_rcp_gtr_ancestor[3] == test_rcp_cluster && v[0] == 100 && v[1] == 20 && v[2] == 3 &&
                   v[3] == 0 && !test_rcp_native_calls);
            /* Foreign camera (not on rc_page) falls back to native. */
            rc_zone_test(test_rcp_zone_b, v, foreign_cam);
            assert(test_rcp_native_calls == 1 && v[0] == -1 && test_rcp_gtr_calls == 4);
            memset(v, 0x7f, sizeof(v));
            assert(rc_lane_camera(cam2, v, test_rcp_zone_b) == v && v[0] == 5 && v[1] == 6 && v[2] == 7 &&
                   v[4] == 1 && v[9] == 1 && v[14] == 1 && test_rcp_gtr_calls == 5 &&
                   test_rcp_gtr_self[4] == test_rcp_ship_b && test_rcp_gtr_ancestor[4] == test_rcp_zone_b);
            /* View point 1 (cam1, k = 0) lane camera routes through rc_gtr. */
            memset(v, 0x7f, sizeof(v));
            assert(rc_lane_camera(cam1, v, test_rcp_zone_b) == v && v[0] == 0 && v[1] == 0 && v[2] == 0 &&
                   v[4] == 1 && v[9] == 1 && v[14] == 1 && test_rcp_gtr_calls == 6 &&
                   test_rcp_gtr_self[5] == test_rcp_ship_a && test_rcp_gtr_ancestor[5] == test_rcp_zone_b &&
                   test_rcp_native_calls == 1);
            assert(rc_lane_camera(foreign_cam, v, test_rcp_zone_b) == v && v[0] == -4 &&
                   test_rcp_native_calls == 2);
            /* Through the executable stubs, as the patched calls reach them. */
            memset(v, 0x7f, sizeof(v));
            ((void (*)(void *, float *, void *))(void *)rc_stub(RC_ZONE_TEST_CALL))(test_rcp_zone_b, v, cam2);
            assert(v[0] == -5 && test_rcp_gtr_calls == 8);
            ((void *(*)(void *, float *, void *))(void *)rc_stub(RC_LANE_CAMERA_CALL))(cam1, v,
                                                                                       test_rcp_zone_b);
            assert(v[0] == 0 && test_rcp_gtr_calls == 9);
            /* Policy off: the originals for every camera (both cam1 and cam2). */
            rc_policy = 0;
            rc_zone_test(test_rcp_zone_b, v, cam2);
            rc_zone_test(test_rcp_zone_b, v, cam1);
            assert(test_rcp_native_calls == 4 && test_rcp_gtr_calls == 9);
            rc_policy = 1;
            char prow[192];
            assert(rc_pick_rows == 10 && rc_pick_row(0, prow, sizeof(prow)) > 0 &&
                   strstr(prow, " site=103 two=1 ") && strstr(prow, " pos=-5.000,-6.000,-7.000"));
            assert(rc_pick_row(1, prow, sizeof(prow)) > 0 && strstr(prow, " site=103 two=0 ") &&
                   strstr(prow, " pos=100.000,20.000,3.000"));
            assert(rc_pick_row(4, prow, sizeof(prow)) > 0 && strstr(prow, " site=104 two=0 ") &&
                   strstr(prow, " pos=0.000,0.000,0.000"));
            assert(rc_pick_row(5, prow, sizeof(prow)) > 0 && strstr(prow, " site=104 two=0 ") &&
                   strstr(prow, " pos=-4.000,"));
            /* Mass Traffic simulation 0x3dde10 sites (calls 75..90): compose incoming PosRot from `a` into `b`
             * via rc_gtr + rc_pose_forward + rc_pose_relative; a == b is a no-op; policy off or disjoint cluster
             * falls back to native. */
            rc_traffic_rel_native = test_rcp_traffic_rel_native;
            rc_gtr_native = test_rcp_gtr_rot;
            test_rcp_native_calls = 0;
            static const float incoming[16] = {5, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
            static const float expected_rel[16] = {15, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
            memcpy(v, incoming, sizeof(v));
            assert(rc_traffic_rel0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v &&
                   !memcmp(v, expected_rel, sizeof(v)) && test_rcp_native_calls == 0);
            /* Through executable stubs for all 16 sites. */
            for (unsigned idx = 0; idx < 16u; idx++) {
                memcpy(v, incoming, sizeof(v));
                const LONG64 before = rc_stub_calls[RC_TRAFFIC_REL_CALL + idx];
                void *ret = ((void *(*)(void *, float *, void *, unsigned char))(void *)rc_stub(
                        RC_TRAFFIC_REL_CALL + idx))(test_rcp_ship_b, v, test_rcp_zone_b, 0);
                assert(ret == v && !memcmp(v, expected_rel, sizeof(v)) &&
                       rc_stub_calls[RC_TRAFFIC_REL_CALL + idx] == before + 1);
            }
            /* a == b leaves `v` untouched without calling native. */
            memcpy(v, incoming, sizeof(v));
            assert(rc_traffic_rel1(test_rcp_zone_b, v, test_rcp_zone_b, 0) == v &&
                   !memcmp(v, incoming, sizeof(v)) && test_rcp_native_calls == 0);
            /* Disjoint / unreadable cluster falls back to native. */
            static unsigned char orphan[0x100];
            memset(orphan, 0, sizeof(orphan));
            memcpy(v, incoming, sizeof(v));
            assert(rc_traffic_rel2(test_rcp_ship_b, v, orphan, 0) == v && v[0] == -9 &&
                   test_rcp_native_calls == 1);
            /* Policy off falls back to native. */
            rc_policy = 0;
            memcpy(v, incoming, sizeof(v));
            assert(rc_traffic_rel0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == -9 &&
                   test_rcp_native_calls == 2);
            /* A repair's box (call 103): policy off, X4's answer and nothing counted; on, the answer of calls 75..90,
             * X4's asked once beside it and found elsewhere; the part being the ship itself, nothing to do. */
            memcpy(v, incoming, sizeof(v));
            assert(rc_repair_box(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == -9 &&
                   test_rcp_native_calls == 3 && !rc_repair_boxes);
            rc_policy = 1;
            const LONG64 box_calls = rc_stub_calls[RC_REPAIR_BOX_CALL], box_ours = rc_repair_ours;
            memcpy(v, incoming, sizeof(v));
            assert(((void *(*)(void *, float *, void *, unsigned char))(void *)rc_stub(RC_REPAIR_BOX_CALL))(
                           test_rcp_ship_b, v, test_rcp_zone_b, 0) == v);
            assert(!memcmp(v, expected_rel, sizeof(v)) && test_rcp_native_calls == 4 &&
                   rc_stub_calls[RC_REPAIR_BOX_CALL] == box_calls + 1);
            assert(rc_repair_boxes == 1 && rc_repair_apart == 1 && rc_repair_ours != box_ours &&
                   rc_repair_x4 != rc_repair_ours);
            memcpy(v, incoming, sizeof(v));
            assert(rc_repair_box(test_rcp_zone_b, v, test_rcp_zone_b, 0) == v && !memcmp(v, incoming, sizeof(v)) &&
                   test_rcp_native_calls == 4 && rc_repair_boxes == 1);
            /* A script's place (calls 107..139), through every stub: by the nearest parent both share, here the space
             * itself (one transform: +5 along the turned axis from 1000,10) or the thing (its way back). X4's is asked
             * once beside it and found elsewhere. */
            static const unsigned char place_kinds[RC_PLACE_CALLS] = {0, 0, 0, 1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7};
            static const float place_down[16] = {1000, 15, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0};
            const DWORD place_main = main_thread, place_ui = ui_thread;
            main_thread = GetCurrentThreadId() + 8; /* X4's main loop is another thread than the MoveWorker */
            ui_thread = GetCurrentThreadId();
            assert(SetEnvironmentVariableA("X4MP_SCRIPT_PLACE", NULL));
            rc_place_prepare();
            for (unsigned idx = 0; idx < RC_PLACE_CALLS; idx++) {
                const LONG64 calls = rc_stub_calls[RC_PLACE_CALL + idx], asked = rc_place_asked[place_kinds[idx]],
                             apart = rc_place_apart[place_kinds[idx]], sum = rc_place_ours;
                const unsigned native = test_rcp_native_calls;
                void *(*const stub)(void *, float *, void *, unsigned char) =
                        (void *(*)(void *, float *, void *, unsigned char))(void *)rc_stub(RC_PLACE_CALL + idx);
                memcpy(v, incoming, sizeof(v));
                assert(stub(test_rcp_ship_b, v, test_rcp_zone_b, (unsigned char)(idx & 1u)) == v);
                assert(!memcmp(v, place_down, sizeof(v)) && test_rcp_native_calls == native + 1);
                assert(stub(test_rcp_zone_b, v, test_rcp_ship_b, 0) == v && v[0] == 5 && v[1] == 0 && v[2] == 0);
#ifndef X4MP_RUST_REGION_CAMERA
                const rc_place_kept *const kept = &rc_places_kept[(uint64_t)(rc_places_seen - 1) % RC_PLACES_KEPT];
                assert(kept->index == idx && kept->asked[1] == 15 && kept->ours[0] == 5 && kept->x4[0] == -9 &&
                       !kept->owner && !strcmp(kept->script, "-"));
#endif
                assert(rc_stub_calls[RC_PLACE_CALL + idx] == calls + 2 && rc_place_ours != sum &&
                       rc_place_asked[place_kinds[idx]] == asked + 2 && rc_place_apart[place_kinds[idx]] == apart + 2);
            }
            /* No parent in common or no space: X4's own answer, counted and in both sums. Another thread than the steps':
             * X4's own, counted, in no sum. The policy off: X4's own and nothing counted. */
            {
                const LONG64 asked = rc_place_asked[0], none = rc_place_none, helper = rc_place_helper;
                LONG64 ours = rc_place_ours, theirs = rc_place_x4;
                const unsigned native = test_rcp_native_calls;
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, orphan, 0) == v && v[0] == -9);
                const LONG64 one = rc_place_ours - ours;
                assert(one && rc_place_x4 - theirs == one);
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, NULL, 0) == v && v[0] == -9);
                assert(rc_place_none == none + 2 && rc_place_ours - ours == 2 * one && rc_place_x4 - theirs == 2 * one);
                ours = rc_place_ours;
                theirs = rc_place_x4;
                ui_thread = GetCurrentThreadId() + 4;
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == -9);
                assert(rc_place0(test_rcp_ship_b, v, orphan, 0) == v && v[0] == -9);
                assert(rc_place_helper == helper + 2);
                ui_thread = GetCurrentThreadId();
                rc_policy = 0;
                assert(rc_place0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == -9);
                rc_policy = 1;
                assert(test_rcp_native_calls == native + 5 && rc_place_asked[0] == asked && rc_place_none == none + 2 &&
                       rc_place_helper == helper + 2 && rc_place_ours == ours && rc_place_x4 == theirs);
                /* X4MP_SCRIPT_PLACE=0: X4's own answer, counted; unset or 1: ours. While the walk of the ships is
                 * spread over cores nobody is the MoveWorker: ours too. */
                const LONG64 apart = rc_place_apart[0];
                assert(SetEnvironmentVariableA("X4MP_SCRIPT_PLACE", "0"));
                rc_place_prepare();
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == -9);
                assert(rc_place_asked[0] == asked + 1 && rc_place_apart[0] == apart + 1);
                assert(SetEnvironmentVariableA("X4MP_SCRIPT_PLACE", NULL));
                rc_place_prepare();
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == 1000 && v[1] == 15);
                assert(SetEnvironmentVariableA("X4MP_SCRIPT_PLACE", NULL));
                rc_place_prepare();
                ui_thread = 0;
                memcpy(v, incoming, sizeof(v));
                assert(rc_place0(test_rcp_ship_b, v, test_rcp_zone_b, 0) == v && v[0] == 1000 && v[1] == 15);
                assert(rc_place_helper == helper + 2);
                main_thread = place_main;
                ui_thread = place_ui;
            }
            rc_traffic_rel_native = NULL;
            /* A trade's traffic keeps the place of a docked ship: with the platform up on one PC and down on the other
             * X4's answers are 17 m apart, ours are one place and one sum. Through the three stubs. */
            {
                typedef void (*place_fn)(void *, float *, void *);
                __declspec(align(16)) float place[16];
                static const float at_rest[16] = {61, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
                void *const parent = *(void **)(test_rcp_ship_a + 0x70), *const bay = test_rcp_part_b;
                LONG64 x4_sum[2], rest_sum[2];
                rc_trade_place_native = test_trade_x4;
                rc_bay_place_native = test_trade_bay;
                rc_gtr_native = test_rcp_gtr;
                rc_trade_bays = rc_trade_apart = 0;
                test_trade_natives = 0;
                assert(rc_calls[RC_TRADE_PLACE_CALL].rva == 0x83cef7u &&
                       rc_calls[RC_TRADE_PLACE_CALL + 1u].rva == 0x83cf71u &&
                       rc_calls[RC_TRADE_PLACE_CALL + 2u].rva == 0x11ef548u &&
                       rc_calls[RC_TRADE_PLACE_CALL].target == 0x7d3030u);
                memcpy(test_rcp_ship_a + 0x70, &bay, 8);
                for (unsigned pc = 0; pc < 2; pc++) {
                    test_trade_lift = pc ? 0.0f : 17.0f;
                    rc_trade_x4 = rc_trade_rest = 0;
                    rc_pick_rows = 0;
                    for (unsigned k = 0; k < 3; k++) {
                        memset(place, 0x7f, sizeof(place));
                        ((place_fn)(void *)rc_stub(RC_TRADE_PLACE_CALL + k))(test_rcp_ship_a, place,
                                                                             test_rcp_sector_b);
                        assert(!memcmp(place, at_rest, sizeof(place)));
                    }
                    x4_sum[pc] = rc_trade_x4;
                    rest_sum[pc] = rc_trade_rest;
                    assert(rc_trade_bays == 3 * (LONG64)(pc + 1) && rc_trade_apart == 3);
                    assert(rc_pick_rows == 9 && rc_pick_row(3, prow, sizeof(prow)) > 0 &&
                           strstr(prow, " site=120 two=1 ") &&
                           strstr(prow, pc ? " pos=61.000,2.000,3.000" : " pos=61.000,19.000,3.000"));
                    assert(rc_pick_row(4, prow, sizeof(prow)) > 0 && strstr(prow, " site=121 two=1 ") &&
                           strstr(prow, " pos=61.000,2.000,3.000"));
                    assert(rc_pick_row(5, prow, sizeof(prow)) > 0 && strstr(prow, " site=122 two=1 ") &&
                           strstr(prow, pc ? " pos=0.000,0.000,0.000" : " pos=0.000,17.000,0.000"));
                }
                assert(rest_sum[0] == rest_sum[1] && x4_sum[0] != x4_sum[1] && x4_sum[1] == rest_sum[1]);
                /* A bay turned a quarter: the ship's place turns with it. */
                rc_gtr_native = test_rcp_gtr_rot;
                rc_trade_place0(test_rcp_ship_a, place, test_rcp_sector_b);
                assert(place[0] == 998 && place[1] == 1 && place[2] == 3 && place[5] == 1 && place[8] == -1);
                rc_gtr_native = test_rcp_gtr;
                /* No bay, or the policy off: X4's answer as it is, uncounted. */
                test_trade_lift = 17.0f;
                rc_policy = 0;
                rc_trade_place1(test_rcp_ship_a, place, test_rcp_sector_b);
                assert(place[1] == 19);
                rc_policy = 1;
                memcpy(test_rcp_ship_a + 0x70, &parent, 8);
                rc_trade_place2(test_rcp_ship_a, place, test_rcp_sector_b);
                assert(place[1] == 19 && rc_trade_bays == 7 && test_trade_natives == 9);
                char trade[4096];
                assert(rc_status(trade, sizeof(trade)) > 0 && strstr(trade, " trade_place=7/4,x4:"));
                rc_trade_place_native = NULL;
                rc_bay_place_native = NULL;
            }
            rc_gtr_native = NULL;
            rc_zone_test_native = NULL;
            rc_lane_camera_native = NULL;
            /* Switch-on and collection rows (diagnostic): +0x1d0 before/after, +0x228; the cached-waypoint count. */
            rc_activate_native = test_rcp_activate;
            rc_collect_native = test_rcp_collect;
            rc_pick_rows = 0;
            test_rcp_traffic[0x1d0] = 0;
            test_rcp_traffic[0x228] = 1;
            *(uint64_t *)(test_rcp_zone_b + 8) = 0x888;
            ((void (*)(void *))(void *)rc_stub(RC_ACTIVATE_CALL))(test_rcp_traffic);
            assert(test_rcp_traffic[0x1d0] == 1 && rc_pick_rows == 1 &&
                   rc_pick_row(0, prow, sizeof(prow)) > 0 &&
                   strstr(prow, " site=105 two=1 key=0000000000000000 runtime=888 ") &&
                   strstr(prow, " a=0 b=1 pend=0"));
            rc_activate_update_a(test_rcp_traffic);
            rc_activate_update_b(test_rcp_traffic);
            assert(rc_pick_row(1, prow, sizeof(prow)) > 0 && strstr(prow, " site=106 ") &&
                   strstr(prow, " a=1 b=1 ") && rc_pick_row(2, prow, sizeof(prow)) > 0 &&
                   strstr(prow, " site=107 "));
            void *vec[3] = {0};
            assert(((void *(*)(void *, void **))(void *)rc_stub(RC_COLLECT_CALL))(test_rcp_traffic, vec) ==
                   vec);
            assert(rc_pick_row(3, prow, sizeof(prow)) > 0 && strstr(prow, " site=108 ") &&
                   strstr(prow, " a=3 b=0 pend=0"));
            /* BuildLanes deterministic ordering: rc_collect sorts Component* by RuntimeID, rc_mt_wp_filter0..4
             * sort 0x60-byte Waypoints by (RuntimeID, def, idx), and rc_mt_wp_emplace0..2 order the RB-tree
             * by (RuntimeID, def, idx) regardless of raw Component* heap addresses. */
            static unsigned char mt_comp[3][0x20];
            memset(mt_comp, 0, sizeof(mt_comp));
            /* Ascending addresses, descending RuntimeIDs: comp[0]=300, comp[1]=200, comp[2]=100. */
            *(uint64_t *)(mt_comp[0] + 8) = 300u;
            *(uint64_t *)(mt_comp[1] + 8) = 200u;
            *(uint64_t *)(mt_comp[2] + 8) = 100u;
            test_rcp_collect_items[0] = mt_comp[0];
            test_rcp_collect_items[1] = mt_comp[1];
            test_rcp_collect_items[2] = mt_comp[2];
            assert(((void *(*)(void *, void **))(void *)rc_stub(RC_COLLECT_CALL))(test_rcp_traffic, vec) == vec);
            assert(test_rcp_collect_items[0] == mt_comp[2] && test_rcp_collect_items[1] == mt_comp[1] &&
                   test_rcp_collect_items[2] == mt_comp[0]);
            memset(test_rcp_collect_items, 0, sizeof(test_rcp_collect_items));
            rc_mt_wp_filter_native = test_mt_wp_filter_native;
            rc_mt_wp_emplace_native = test_mt_wp_emplace_native;
            rc_mt_wp_alloc_native = test_mt_wp_alloc;
            rc_mt_wp_construct_native = test_mt_wp_construct;
            rc_mt_rbtree_rebalance_native = test_mt_rbtree_rebalance;
            static unsigned char mt_wps[4][0x60];
            for (unsigned idx = 0; idx < 5u; idx++) {
                memset(mt_wps, 0, sizeof(mt_wps));
                void *c0 = mt_comp[0], *c1 = mt_comp[1], *c2 = mt_comp[2];
                void *d_lo = (void *)(uintptr_t)0x1000u, *d_hi = (void *)(uintptr_t)0x2000u;
                uint32_t i1 = 1u, i2 = 2u;
                memcpy(mt_wps[0] + 0x00, &c0, 8);
                memcpy(mt_wps[0] + 0x08, &d_lo, 8);
                mt_wps[0][0x20] = 4u;
                memcpy(mt_wps[1] + 0x00, &c2, 8);
                memcpy(mt_wps[1] + 0x08, &d_hi, 8);
                memcpy(mt_wps[1] + 0x10, &i2, 4);
                mt_wps[1][0x20] = 2u;
                memcpy(mt_wps[2] + 0x00, &c1, 8);
                memcpy(mt_wps[2] + 0x08, &d_lo, 8);
                mt_wps[2][0x20] = 3u;
                memcpy(mt_wps[3] + 0x00, &c2, 8);
                memcpy(mt_wps[3] + 0x08, &d_hi, 8);
                memcpy(mt_wps[3] + 0x10, &i1, 4);
                mt_wps[3][0x20] = 1u;
                void *wp_vec[2] = {mt_wps, mt_wps + 4};
                test_mt_wp_filter_calls = 0;
                const LONG64 before = rc_stub_calls[RC_MT_WP_FILTER_CALL + idx];
                ((void (*)(void *, void **))(void *)rc_stub(RC_MT_WP_FILTER_CALL + idx))(test_rcp_traffic, wp_vec);
                assert(test_mt_wp_filter_calls == 1u &&
                       rc_stub_calls[RC_MT_WP_FILTER_CALL + idx] == before + 1 &&
                       mt_wps[0][0x20] == 1u && mt_wps[1][0x20] == 2u && mt_wps[2][0x20] == 3u &&
                       mt_wps[3][0x20] == 4u);
            }
            /* RB-tree emplace through all 3 stubs (calls 96..98): insert 200, 300, 100, then duplicate 200. */
            static unsigned char mt_tree[0x40];
            memset(mt_tree, 0, sizeof(mt_tree));
            void *hdr = mt_tree;
            memcpy(mt_tree + 0x00, &hdr, 8);
            memcpy(mt_tree + 0x20, &hdr, 8);
            *(uint32_t *)(mt_tree + 0x18) = 1u;
            test_mt_tree_alloc_idx = 0;
            test_mt_rbtree_rebalance_calls = 0;
            test_mt_wp_emplace_native_calls = 0;
            rc_mt_emplace_result_t res;
            memset(&res, 0, sizeof(res));
            /* Insert RuntimeID=200 (mt_wps[2], tag=3) as root via emplace0. */
            assert(((rc_mt_emplace_result_t *(*)(void *, rc_mt_emplace_result_t *, void *, const void *))(void *)
                            rc_stub(RC_MT_WP_EMPLACE_CALL))(mt_tree, &res, NULL, mt_wps[2]) == &res &&
                   res.inserted == 1u && *(uint64_t *)(mt_tree + 0x28) == 1u);
            unsigned char *n200 = (unsigned char *)res.node;
            /* Insert RuntimeID=300 (mt_wps[3], tag=4) via emplace1: comp[0] < comp[1] by address, but 300 > 200 -> right child. */
            assert(((rc_mt_emplace_result_t *(*)(void *, rc_mt_emplace_result_t *, void *, const void *))(void *)
                            rc_stub(RC_MT_WP_EMPLACE_CALL + 1u))(mt_tree, &res, NULL, mt_wps[3]) == &res &&
                   res.inserted == 1u && *(void **)(n200 + 0x10) == res.node &&
                   *(uint64_t *)(mt_tree + 0x28) == 2u);
            /* Insert RuntimeID=100 (mt_wps[0], tag=1) via emplace2: comp[2] > comp[1] by address, but 100 < 200 -> left child & new leftmost. */
            assert(((rc_mt_emplace_result_t *(*)(void *, rc_mt_emplace_result_t *, void *, const void *))(void *)
                            rc_stub(RC_MT_WP_EMPLACE_CALL + 2u))(mt_tree, &res, NULL, mt_wps[0]) == &res &&
                   res.inserted == 1u && *(void **)(n200 + 0x08) == res.node &&
                   *(void **)(mt_tree + 0x20) == res.node && *(uint64_t *)(mt_tree + 0x28) == 3u &&
                   test_mt_rbtree_rebalance_calls == 2u);
            /* Duplicate lookup of RuntimeID=200 returns existing node with inserted=0 and no allocation. */
            assert(((rc_mt_emplace_result_t *(*)(void *, rc_mt_emplace_result_t *, void *, const void *))(void *)
                            rc_stub(RC_MT_WP_EMPLACE_CALL + 2u))(mt_tree, &res, NULL, mt_wps[2]) == &res &&
                   res.inserted == 0u && res.node == n200 && test_mt_tree_alloc_idx == 3u &&
                   test_mt_wp_emplace_native_calls == 0u);
            /* Policy off falls back to native emplace. */
            rc_policy = 0;
            assert(((rc_mt_emplace_result_t *(*)(void *, rc_mt_emplace_result_t *, void *, const void *))(void *)
                            rc_stub(RC_MT_WP_EMPLACE_CALL))(mt_tree, &res, NULL, mt_wps[0]) == &res &&
                   res.inserted == 7u && test_mt_wp_emplace_native_calls == 1u);
            rc_policy = 1;
            rc_mt_wp_filter_native = NULL;
            rc_mt_wp_emplace_native = NULL;
            rc_mt_wp_alloc_native = NULL;
            rc_mt_wp_construct_native = NULL;
            rc_mt_rbtree_rebalance_native = NULL;
            rc_activate_native = NULL;
            rc_collect_native = NULL;
            test_rcp_traffic[0x1d0] = 0;
            test_rcp_traffic[0x228] = 0;
        }
        rc_pick_rows = 0;
        rc_pick_rows_ticks = 0;
        *(uint64_t *)(test_rcp_part_b + 8) = 0;
        *(uint64_t *)(test_rcp_zone_b + 8) = 0;
        rc_picks = rc_picks_two = 0;
        for (unsigned i = 0; i < RC_SITES; i++) {
            rc_site_picks[i] = 0;
        }
        /* The camera-cluster and active-camera calls with their objects. */
        void *out = NULL;
        assert(rc_camera_sector(NULL, &out, test_rcp_part_b) == &out && out == test_rcp_cluster);
        out = NULL;
        assert(rc_camera_sector(NULL, &out, test_rcp_part_a) == &out && out == rc_view_sector);
        assert(rc_active_camera(test_rcp_traffic) == camera2 &&
               rc_active_camera(test_rcp_part_a) == *rc_manager_camera());
        /* EffectObject creation's camera: an owner in view point 2's sector answers view point 2's stand-in (its
         * GetOffset translation), view point 1's sector X4's (view point 1's stand-in); an owner in a seated player
         * 2..N's ship answers the effect's own position (frame-0x80), in any sector, for slots 2, 3 and 8. */
        {
            pslot_slot kept[PILOT_SLOTS + 1];
            memcpy(kept, pslots, sizeof(kept));
            __declspec(align(16)) float pos[4], fx[(0x80u + RC_EFFECT_TIME + 0x10u) / 4u];
            for (unsigned i = 0; i < sizeof(fx) / 4u; i++) {
                fx[i] = 100.0f + (float)i;
            }
            unsigned char *const frame = (unsigned char *)fx + 0x80;
            const unsigned held_latched = view_latched;
            view_latched = 0; /* no latch: the stand-ins and X4's camera (the nearest view point below) */
            rc_get_offset_native = test_rcp_offset;
            rc_effect_native = test_rcp_effect_native;
            test_rcp_offset_calls = test_rcp_effect_calls = 0;
            rc_effect_policy_own = rc_effect_policy_standin = 0;
            for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
                pslots[k].seated = 0;
            }
            const LONG64 calls_before = rc_stub_calls[RC_EFFECT_CAMERA_CALL];
            const double made = 1234.5;
            memcpy(frame + RC_EFFECT_TIME, &made, 8);
            memset(pos, 0, sizeof(pos));
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 7 && pos[1] == 8 &&
                   pos[2] == 9 && test_rcp_offset_camera == camera2 && test_rcp_offset_calls == 1 &&
                   test_rcp_offset_time == made && test_rcp_offset_space == test_rcp_part_b &&
                   !test_rcp_effect_calls);
            memset(pos, 0, sizeof(pos));
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == -1 &&
                   test_rcp_effect_calls == 1 && test_rcp_offset_calls == 1 && test_rcp_effect_time == made &&
                   test_rcp_effect_owner == test_rcp_part_a);
            static const unsigned own_slots[3] = {2, 3, 8};
            for (unsigned i = 0; i < 3; i++) {
                const unsigned k = own_slots[i];
                pslots[k].seated = 1;
                pslots[k].ship = test_rcp_ship_a; /* part_a lies in slot k's ship */
                memcpy(test_rcp_part_a + 0x70, &pslots[k].ship, 8);
                memset(pos, 0, sizeof(pos));
                assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == 100 &&
                       pos[1] == 101 && pos[2] == 102 && pos[3] == 103);
                pslots[k].seated = 0;
                {
                    void *zone = test_rcp_zone_a;
                    memcpy(test_rcp_part_a + 0x70, &zone, 8);
                }
            }
            assert(rc_effect_policy_own == 3 && rc_effect_policy_standin == 1 && test_rcp_effect_calls == 1);
            /* a seated slot's ship that is not the owner's: as before */
            pslots[3].seated = 1;
            pslots[3].ship = test_rcp_ship_b;
            memset(pos, 0, sizeof(pos));
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == -1 &&
                   test_rcp_effect_calls == 2);
            pslots[3].seated = 0;
            /* the policy off, no owner, no frame (the own-ship answer needs it): X4's */
            rc_policy = 0;
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == -1 &&
                   test_rcp_effect_calls == 3);
            rc_policy = 1;
            assert(rc_effect_camera(NULL, pos, frame, NULL) == pos && test_rcp_effect_calls == 4);
            pslots[2].seated = 1;
            pslots[2].ship = test_rcp_ship_a;
            {
                void *s = test_rcp_ship_a;
                memcpy(test_rcp_part_a + 0x70, &s, 8);
            }
            assert(rc_effect_camera(NULL, pos, NULL, test_rcp_part_a) == pos && test_rcp_effect_calls == 5);
            /* through the executable stub, as the patched call reaches it: mov r8, rbp first (part_a in slot 2's ship) */
            {
                unsigned char *code =
                        VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
                assert(code);
                unsigned n = 0;
                uint64_t v;
                /* push rbp; mov rbp, rcx (the frame); mov rcx, 0; mov r9, rdx (the owner); mov rdx, r8 (out); mov rax, stub; call rax; pop rbp; ret */
                static const unsigned char head[] = {0x55, 0x48, 0x89, 0xcd, 0x48, 0x83, 0xec, 0x20, 0x31,
                                                     0xc9, 0x49, 0x89, 0xd1, 0x4c, 0x89, 0xc2, 0x48, 0xb8};
                memcpy(code, head, sizeof(head));
                n = sizeof(head);
                v = (uint64_t)(uintptr_t)rc_stub(RC_EFFECT_CAMERA_CALL);
                memcpy(code + n, &v, 8);
                n += 8;
                static const unsigned char tail[] = {0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20, 0x5d, 0xc3};
                memcpy(code + n, tail, sizeof(tail));
                FlushInstructionCache(GetCurrentProcess(), code, 0x1000);
                memset(pos, 0, sizeof(pos));
                ((void *(*)(void *, void *, void *))(void *)code)(frame, test_rcp_part_a, pos);
                assert(pos[0] == 100 && pos[3] == 103 && rc_effect_policy_own == 4);
                memset(pos, 0, sizeof(pos));
                ((void *(*)(void *, void *, void *))(void *)code)(frame, test_rcp_part_b, pos);
                assert(pos[0] == 7 && rc_effect_policy_standin == 2);
                VirtualFree(code, 0, MEM_RELEASE);
            }
            {
                void *zone = test_rcp_zone_a;
                memcpy(test_rcp_part_a + 0x70, &zone, 8);
            }
            /* view point 1's sector shared with a seated player 2..N and no latch: X4's camera (the rule of 1 Dec that made
             * every effect there is gone; the nearest view point below answers for every player of a sector) */
            {
                const LONG64 native = test_rcp_effect_calls;
                for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
                    pslots[k].seated = 0;
                }
                for (unsigned i = 0; i < 3; i++) {
                    const unsigned k = own_slots[i];
                    pslots[k].seated = 1;
                    pslots[k].ship = test_rcp_ship_a;
                    memset(pos, 0, sizeof(pos));
                    assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == -1);
                    pslots[k].seated = 0;
                }
                assert(test_rcp_effect_calls == native + 3);
            }
            assert(rc_stub_calls[RC_EFFECT_CAMERA_CALL] == calls_before + 14);
            memcpy(pslots, kept, sizeof(kept));
            rc_get_offset_native = NULL;
            rc_effect_native = NULL;
            rc_effect_policy_own = rc_effect_policy_standin = 0;
            view_latched = held_latched;
        }
        /* Every player's surroundings: the latched view point of the owner's sector nearest to the effect answers, its
         * transform in the owner's frame at the effect's time ([rbp+0x3f0]); ties to the lower index; no view point in
         * that sector, no latch or no frame: as above. */
        {
            pslot_slot kept[PILOT_SLOTS + 1];
            memcpy(kept, pslots, sizeof(kept));
            for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
                pslots[k].seated = 0;
            }
            void *held_points[3] = {x4_component_pointer(view_points[0]),
                                    x4_component_pointer(view_points[1]),
                                    x4_component_pointer(view_points[2])};
            uint64_t held_ids[3] = {view_ids[0], view_ids[1], view_ids[2]};
            const unsigned held_count = view_count, held_latched = view_latched;
            *(uint64_t *)(test_rcp_part_b + 8) = 0x5ca86;
            view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
            view_ids[0] = 0x5ca81;
            view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
            view_ids[1] = 0x5ca82; /* ship_a: sector_a */
            view_points[2] = x4_component_from_pointer(test_rcp_part_b);
            view_ids[2] = 0x5ca86;
            view_count = 3;
            view_latched = 1; /* ship_b, part_b: sector_b */
            void *held_sectors[3] = {rc_vp_sector[0], rc_vp_sector[1], rc_vp_sector[2]};
            rc_vp_sector[0] = test_rcp_sector_a;
            rc_vp_sector[1] = rc_vp_sector[2] = test_rcp_sector_b; /* as the latch sets them */
            assert(rc_effect_sector(test_rcp_part_b) == test_rcp_sector_b &&
                   rc_effect_sector(test_rcp_ship_a) == test_rcp_sector_a && !rc_effect_sector(NULL));
            static __declspec(align(16)) unsigned char fxb[0x500];
            memset(fxb, 0, sizeof(fxb));
            unsigned char *const frame = fxb + 0x80;
            const double when = 1234.5;
            memcpy(frame + RC_EFFECT_TIME, &when, 8);
            rc_gtr_native = test_rcp_gtr_place;
            rc_effect_native = test_rcp_effect_native;
            rc_get_offset_native = test_rcp_offset;
            test_rcp_gtr_calls = 0;
            test_rcp_effect_calls = test_rcp_offset_calls = 0;
            rc_effect_policy_near = rc_effect_policy_first = 0;
            __declspec(align(16)) float pos[4], at[4] = {12, 0, 0, 0};
            /* owner in sector_b, the effect at x=12: part_b (x=10) nearer than ship_b (x=100) */
            memcpy(frame - 0x80, at, 16);
            memset(pos, 0, sizeof(pos));
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 10 &&
                   pos[1] == 1 && pos[2] == 2);
            assert(test_rcp_gtr_calls == 2 && test_rcp_gtr_time[0] == when &&
                   test_rcp_gtr_ancestor[0] == test_rcp_part_b && test_rcp_gtr_self[0] == test_rcp_ship_b &&
                   test_rcp_gtr_self[1] == test_rcp_part_b && rc_effect_policy_near == 1 &&
                   !test_rcp_effect_calls && !test_rcp_offset_calls);
            /* the effect at x=95: ship_b */
            at[0] = 95;
            memcpy(frame - 0x80, at, 16);
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 100 &&
                   rc_effect_policy_near == 2);
            /* the effect halfway (x=55): a tie goes to the lower index, ship_b */
            at[0] = 55;
            memcpy(frame - 0x80, at, 16);
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 100);
            /* owner in sector_a: view point 1 alone there */
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == -7 &&
                   rc_effect_policy_first == 1);
            /* no view point in sector_a: X4's camera (view point 1 is elsewhere) */
            view_points[0] = x4_component_from_pointer(test_rcp_part_b);
            view_ids[0] = 0x5ca86;
            rc_vp_sector[0] = test_rcp_sector_b;
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] == -1 &&
                   test_rcp_effect_calls == 1);
            view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
            view_ids[0] = 0x5ca81;
            rc_vp_sector[0] = test_rcp_sector_a;
            /* a view point whose ID changed is no view point */
            view_ids[2] = 0x777;
            at[0] = 12;
            memcpy(frame - 0x80, at, 16);
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 100);
            view_ids[2] = 0x5ca86;
            /* a time that is no number, no frame, no latch: as before */
            const double nan_time = NAN;
            memcpy(frame + RC_EFFECT_TIME, &nan_time, 8);
            const unsigned near_before = (unsigned)rc_effect_policy_near;
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos &&
                   rc_effect_policy_near == near_before);
            memcpy(frame + RC_EFFECT_TIME, &when, 8);
            assert(rc_effect_camera(NULL, pos, NULL, test_rcp_part_b) == pos &&
                   rc_effect_policy_near == near_before);
            view_latched = 0;
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos &&
                   rc_effect_policy_near == near_before);
            view_latched = 1;
            /* the player's object that the asked camera hangs on went in this very step: X4 is not asked, the effect is
             * out of everybody's sight; for player 2's camera (GetOffset) and for player 1's (X4's own answer) */
            {
                const uint64_t here = view_ids[1], first = view_ids[0], other = view_ids[2];
                const unsigned offsets = test_rcp_offset_calls, natives = test_rcp_effect_calls;
                view_ids[1] = 0x778;
                view_ids[2] = 0x777;
                assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] > 1e17f &&
                       pos[1] > 1e17f && pos[2] > 1e17f && rc_effect_policy_gone == 1);
                view_ids[1] = here;
                view_ids[2] = other;
                view_ids[0] = 0x779;
                assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_a) == pos && pos[0] > 1e17f &&
                       rc_effect_policy_gone == 2 && test_rcp_offset_calls == offsets &&
                       test_rcp_effect_calls == natives);
                view_ids[0] = first;
                rc_effect_policy_gone = 0;
            }
            /* slot 8's view point (index 7) alone in sector_b: it answers, near= counts it */
            {
                void *kp[5];
                uint64_t ki[5];
                void *ks[5];
                for (unsigned i = 0; i < 5; i++) {
                    kp[i] = x4_component_pointer(view_points[3 + i]);
                    ki[i] = view_ids[3 + i];
                    ks[i] = rc_vp_sector[3 + i];
                }
                for (unsigned i = 3; i < 7; i++) {
                    view_points[i] = x4_component_none();
                    rc_vp_sector[i] = NULL;
                }
                rc_vp_sector[1] = rc_vp_sector[2] = NULL;
                view_points[7] = x4_component_from_pointer(test_rcp_ship_b);
                view_ids[7] = 0x5ca82;
                rc_vp_sector[7] = test_rcp_sector_b;
                view_count = 8;
                const LONG64 near_was = rc_effect_policy_near;
                at[0] = 95;
                memcpy(frame - 0x80, at, 16);
                assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 100 &&
                       rc_effect_policy_near == near_was + 1);
                for (unsigned i = 0; i < 5; i++) {
                    view_points[3 + i] = x4_component_from_pointer(kp[i]);
                    view_ids[3 + i] = ki[i];
                    rc_vp_sector[3 + i] = ks[i];
                }
                rc_vp_sector[1] = rc_vp_sector[2] = test_rcp_sector_b;
                view_count = 3;
                at[0] = 12;
            }
            /* a seated player 2..N's own ship still answers the effect's own position first */
            pslots[2].seated = 1;
            pslots[2].ship = test_rcp_part_b;
            memcpy(frame - 0x80, at, 16);
            assert(rc_effect_camera(NULL, pos, frame, test_rcp_part_b) == pos && pos[0] == 12);
            pslots[2].seated = 0;
            memcpy(pslots, kept, sizeof(kept));
            *(uint64_t *)(test_rcp_part_b + 8) = 0;
            for (unsigned i = 0; i < 3; i++) {
                view_points[i] = x4_component_from_pointer(held_points[i]);
                view_ids[i] = held_ids[i];
                rc_vp_sector[i] = held_sectors[i];
            }
            view_count = held_count;
            view_latched = held_latched;
            rc_gtr_native = NULL;
            rc_effect_native = NULL;
            rc_get_offset_native = NULL;
            rc_effect_policy_near = rc_effect_policy_first = rc_effect_policy_own = rc_effect_policy_standin =
                    0;
        }
        /* UniverseFrameUpdate's controllable: view point 1 for X4's block at every tick; the first call sets view point 2's
         * highway itself before it (every player's highway frame), the second call none. */
        void *found;
        test_rc_highway_frames(camera2);
        rc_hw_others_set = rc_hw_others_asked = 0;
        rc_tick = 21;
        found = (void *)1;
        rc_controllable_a(NULL, &found);
        assert(rc_hw_others_asked == 1 && !rc_hw_others_set);
        rc_tick = 22;
        found = (void *)1;
        rc_controllable_b(NULL, &found);
        assert(rc_hw_others_asked == 1);
        /* Through every thunk: only the load's register changes; it holds the pick for the object. */
        test_rcp_harness_code = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        assert(test_rcp_harness_code);
        for (unsigned i = 0; i < RC_SITES; i++) {
            if (rc_sites[i].object) {
                void *object = rc_sites[i].object == RC_OBJ_R12_TRAFFIC ? (void *)test_rcp_traffic
                                                                        : (void *)test_rcp_part_b;
                unsigned reg = ((rc_sites[i].prefix[2] >> 3) & 7u) | (rc_sites[i].prefix[0] & 4u ? 8u : 0u);
                unsigned slot = reg == 0 ? 0 : reg == 1 ? 1 : reg == 2 ? 2 : reg == 8 ? 3 : 99;
                assert(slot < 99);
                void *want =
                        rc_sites[i].slot == RC_SLOT_UNIVERSE ? rc_page + RC_SHADOW2 : rc_page + RC_MANAGER2;
                memset(test_rcp_out, 0, sizeof(test_rcp_out));
                test_rcp_harness(rc_thunk(i));
                ((void (*)(void *))(void *)test_rcp_harness_code)(object);
                const uint64_t sentinel[4] = {(uint64_t)(uintptr_t)rc_thunk(i), (uint64_t)(uintptr_t)object,
                                              0x1111111111111111ULL, 0x2222222222222222ULL};
                for (unsigned r = 0; r < 4; r++) {
                    assert(test_rcp_out[r == 3 ? 3 : r] ==
                           (r == slot ? (uint64_t)(uintptr_t)want : sentinel[r]));
                }
                assert(test_rcp_out[4] == 0x3333333333333333ULL && test_rcp_out[5] == 0x4444444444444444ULL &&
                       test_rcp_out[6] == 0x5555555555555555ULL);
                for (unsigned x = 0; x < 6; x++) {
                    assert(test_rcp_out[8 + 2 * x] == 0xa0a0a0a000000000ULL + x);
                }
                memset(test_rcp_out, 0, sizeof(test_rcp_out));
                ((void (*)(void *))(void *)test_rcp_harness_code)(test_rcp_part_a);
                assert(test_rcp_out[slot == 3 ? 3 : slot] ==
                       (uint64_t)(uintptr_t)(rc_sites[i].slot == RC_SLOT_UNIVERSE ? rc_page + RC_SHADOW
                                                                                  : rc_page + RC_MANAGER));
            }
        }
        VirtualFree(test_rcp_harness_code, 0, MEM_RELEASE);
        test_rcp_harness_code = NULL;
        /* One sector for both view points: nearest stand-in wins (part_a near ship_a -> stand-in 0,
         * part_b/traffic near ship_b -> stand-in 1); highway_others still waits for two sectors. */
        void *sa = test_rcp_sector_a;
        memcpy(test_rcp_zone_b + 0x70, &sa, 8);
        stats.issued = 21;
        assert(rc_frame(21));
        rc_gtr_native = test_rcp_gtr;
        assert(rc_vp2_sector == test_rcp_sector_a &&
               rc_pick(test_rcp_part_a, manager_site) == rc_page + RC_MANAGER &&
               rc_pick(test_rcp_part_b, manager_site) == rc_page + RC_MANAGER2 &&
               rc_pick(test_rcp_traffic, traffic_site) == rc_page + RC_SHADOW2);
        rc_gtr_native = NULL;
        rc_hw_others_asked = 0;
        found = (void *)1;
        rc_controllable_a(NULL, &found);
        assert(!rc_hw_others_asked);
        /* More view points than stand-ins (a 4 client session): the second stand-in goes to the first view point in another sector. */
        {
            void *sb = test_rcp_sector_b;
            memcpy(test_rcp_zone_b + 0x70, &sb, 8); /* ship_b back in sector_b */
            *(uint64_t *)(test_rcp_part_a + 8) = 0x5ca83;
            *(uint64_t *)(test_rcp_part_b + 8) = 0x5ca84;
            void *const held_points[VIEW_MAX] = {
                    x4_component_pointer(view_points[0]), x4_component_pointer(view_points[1]),
                    x4_component_pointer(view_points[2]), x4_component_pointer(view_points[3])};
            uint64_t held_ids[VIEW_MAX];
            memcpy(held_ids, view_ids, sizeof(held_ids));
            view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
            view_ids[0] = 0x5ca81;
            view_points[1] = x4_component_from_pointer(test_rcp_part_a);
            view_ids[1] = 0x5ca83; /* slot 2 beside slot 1 */
            view_points[2] = x4_component_from_pointer(test_rcp_ship_b);
            view_ids[2] = 0x5ca82;
            view_points[3] = x4_component_from_pointer(test_rcp_part_b);
            view_ids[3] = 0x5ca84;
            view_count = 4;
            stats.issued = 211;
            assert(rc_frame(211));
            assert(rc_vp2_id == 0x5ca82 && rc_vp2_sector == test_rcp_sector_b && !rc_uncovered_now &&
                   !rc_uncovered_ticks);
            void *second = NULL;
            memcpy(&second, rc_page + RC_SHADOW2 + 0x230, 8);
            assert(second == test_rcp_ship_b);
            /* All in one sector: the second view point, as before. */
            void *sa2 = test_rcp_sector_a;
            memcpy(test_rcp_zone_b + 0x70, &sa2, 8);
            stats.issued = 212;
            assert(rc_frame(212));
            assert(rc_vp2_id == 0x5ca83 && !rc_uncovered_now);
            /* A third sector: the first other one is chosen, the third counted, on every client alike. */
            memcpy(test_rcp_zone_b + 0x70, &sb, 8);
            static unsigned char sector_c[0x200], zone_c[0x200];
            void *vt = test_rcp_vtable, *cluster = test_rcp_cluster, *sc = sector_c, *zc = zone_c;
            memset(sector_c, 0, sizeof(sector_c));
            memset(zone_c, 0, sizeof(zone_c));
            memcpy(sector_c, &vt, 8);
            memcpy(zone_c, &vt, 8);
            memcpy(sector_c + 0x70, &cluster, 8);
            memcpy(zone_c + 0x70, &sc, 8);
            test_rcp_extra_sector = sector_c;
            void *held_parent;
            memcpy(&held_parent, test_rcp_part_b + 0x70, 8);
            memcpy(test_rcp_part_b + 0x70, &zc, 8);
            stats.issued = 213;
            assert(rc_frame(213));
            assert(rc_vp2_id == 0x5ca82 && rc_uncovered_now == 1 && rc_uncovered_ticks == 1);
            char text[3072];
            assert(rc_status(text, sizeof(text)) > 0 && strstr(text, " uncovered=1/1 "));
            test_rcp_extra_sector = NULL;
            memcpy(test_rcp_part_b + 0x70, &held_parent, 8);
            rc_uncovered_ticks = 0;
            rc_uncovered_now = 0;
            for (unsigned i = 0; i < VIEW_MAX; i++) {
                view_points[i] = x4_component_from_pointer(held_points[i]);
                view_ids[i] = held_ids[i];
            }
            *(uint64_t *)(test_rcp_part_a + 8) = 0;
            *(uint64_t *)(test_rcp_part_b + 8) = 0;
            memcpy(test_rcp_zone_b + 0x70, &sa, 8);
            view_count = 2;
            stats.issued = 214;
            assert(rc_frame(214));
        }
        /* No view point 2: the second shadow universe holds view point 1's values. */
        view_count = 1;
        stats.issued = 22;
        assert(rc_frame(22) && !*rc_manager2_camera());
        memcpy(&shadow2_player, rc_page + RC_SHADOW2 + 0x230, 8);
        assert(shadow2_player == test_rcp_ship_a &&
               rc_pick(test_rcp_part_b, manager_site) == rc_page + RC_MANAGER);
        char status[3072];
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " policy=sector picks="));
        rc_policy = 0;
        view_points[0] = x4_component_from_pointer(saved_points[0]);
        view_points[1] = x4_component_from_pointer(saved_points[1]);
        view_ids[0] = saved_ids[0];
        view_ids[1] = saved_ids[1];
        view_count = saved_vcount;
    }
    /* Shape refresh: the interval from the simulation and the nearest view point latched in the body's sector (the
     * native rule's view-cache reads replaced), the native flag, bounds and RNG draw; the first refresh per object key
     * after the install aligned to the thread's game time. */
    {
        test_rcp_world();
        test_shape_world();
        void *saved_points[2] = {x4_component_pointer(view_points[0]), x4_component_pointer(view_points[1])};
        uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
        unsigned saved_vcount = view_count;
        view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
        view_ids[0] = 0x5ca81;
        view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
        view_ids[1] = 0x5ca82;
        view_count = 2;
        view_latched = 1;
        stats.issued = 30;
        assert(rc_frame(30) && rc_shape_count == 2 && rc_shape_points[0] == test_rcp_ship_a &&
               rc_shape_sectors[0] == test_rcp_sector_a && rc_shape_points[1] == test_rcp_ship_b &&
               rc_shape_sectors[1] == test_rcp_sector_b);
        rc_gtr_native = test_rcp_gtr;
        rc_shape_macro_native = test_shape_macro;
        rc_shape_rand_native = test_shape_rand;
        rc_shape_interval_native = test_shape_interval_native;
        rc_shape_update_native = test_shape_update_native;
        rc_shape_near = rc_shape_far = rc_shape_native = rc_shape_aligned = rc_shape_unmapped =
                rc_shape_unkeyed = 0;
        test_shape_rand_calls = test_shape_native_calls = 0;
        void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        double now = 0;
        memcpy(&now, (unsigned char *)tls[0] + 0x300, 8);
        /* part_b at (60,0,0) and ship_b at (65,6,7) in sector_b: sqrt(110) from view point 2; bounds diagonal 3. */
        test_rcp_gtr_calls = 0;
        float r = rc_shape_interval(test_shape_holder, test_rcp_part_b);
        assert(fabsf(r - ((sqrtf(110.0f) - 3.0f) / 3.0f - 0.25f)) < 1e-5f && test_shape_rand_calls == 1 &&
               test_shape_rand_range == 0.1f && test_shape_rand_state != (unsigned char *)tls[0] + 0x318 &&
               test_shape_rand_word == lockstep_seed(RC_SHAPE_RNG_DOMAIN, 30, 0, 0, 0, 0) &&
               rc_shape_unkeyed == 1 && rc_shape_near == 1 && test_rcp_gtr_calls == 2 &&
               test_rcp_gtr_ancestor[0] == test_rcp_sector_b && test_rcp_gtr_time[0] == now);
        /* part_a at the origin of sector_a with ship_a: (0 - 3) / 3 clamps to 0.5. */
        r = rc_shape_interval(test_shape_holder, test_rcp_part_a);
        assert(r == 0.5f - 0.25f && test_shape_rand_calls == 2);
        /* A small compound far away: (d - 0.01) / 0.01 clamps to 5. */
        test_shape_box[4] = 0.01f;
        test_shape_box[5] = test_shape_box[6] = 0;
        r = rc_shape_interval(test_shape_holder, test_rcp_part_b);
        assert(r == 5.0f - 0.25f);
        /* No bounds (diagonal below 1e-4): 0.5 without a draw. */
        test_shape_box[4] = 0;
        r = rc_shape_interval(test_shape_holder, test_rcp_part_b);
        assert(r == 0.5f && test_shape_rand_calls == 3);
        test_shape_world();
        /* The macro flag (+0x278): 0 s; no owner: 0.5. */
        test_shape_macro_data[0x278] = 1;
        assert(rc_shape_interval(test_shape_holder, test_rcp_part_b) == 0.0f);
        test_shape_macro_data[0x278] = 0;
        assert(rc_shape_interval(test_shape_holder, NULL) == 0.5f && test_shape_rand_calls == 3);
        /* No view point in the body's sector: 5 s without a draw (the native other-sector answer). */
        view_count = 1;
        stats.issued = 31;
        assert(rc_frame(31) && rc_shape_count == 1);
        r = rc_shape_interval(test_shape_holder, test_rcp_part_b);
        assert(r == 5.0f && test_shape_rand_calls == 3 && rc_shape_far == 1);
        /* Two view points in one sector: the nearer counts (ship_a at the origin of sector_b now, 60 away; ship_b sqrt(110)). */
        void *sb = test_rcp_sector_b;
        memcpy(test_rcp_zone_a + 0x70, &sb, 8);
        view_count = 2;
        stats.issued = 32;
        assert(rc_frame(32) && rc_shape_count == 2 && rc_shape_sectors[0] == test_rcp_sector_b);
        r = rc_shape_interval(test_shape_holder, test_rcp_part_b);
        assert(fabsf(r - ((sqrtf(110.0f) - 3.0f) / 3.0f - 0.25f)) < 1e-5f);
        void *sa = test_rcp_sector_a;
        memcpy(test_rcp_zone_a + 0x70, &sa, 8);
        /* Not latched yet (or after stop): the native interval. */
        LONG latched = rc_shape_count;
        rc_shape_count = -1;
        assert(rc_shape_interval(test_shape_holder, test_rcp_part_b) == 9.0f &&
               test_shape_native_calls == 1 && rc_shape_native == 1);
        rc_shape_count = latched;
        /* Through the executable stub, as the patched call in 0xc2c00 reaches it. */
        r = ((float (*)(void *, void *))(void *)rc_stub(RC_SHAPE_INTERVAL_CALL))(test_shape_holder,
                                                                                 test_rcp_part_b);
        assert(fabsf(r - ((sqrtf(110.0f) - 3.0f) / 3.0f - 0.25f)) < 1e-5f);
        /* Alignment: the first refresh per object key sets the due time (+0x28) to the thread's game time, then the native
         * refresh with the same arguments; later calls and objects without a key keep their due times. */
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
#ifdef X4MP_RUST_SHAPE
        /* perf/shape_due.rs only looks: its question leaves a new key new, so the first refresh still aligns it. */
        int x4shape_c_align_known_c(uint64_t);
        assert(!x4shape_c_align_known_c(0x123));
        assert(rc_shape_key_first(0x123) == 1 && x4shape_c_align_known_c(0x123) == 1);
        assert(!x4shape_c_align_known_c(0x124) && rc_shape_key_first(0x124) == 1);
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
#endif
        assert(rc_shape_key_first(0x123) == 1 && rc_shape_key_first(0x123) == 0);
        /* A slot that holds another key is passed by: the key goes into the next one and is found there. */
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
        const unsigned shape_home = (unsigned)(lockstep_mix(0x123) & (RC_SHAPE_KEYS - 1));
        const unsigned shape_next = (shape_home + 1) & (RC_SHAPE_KEYS - 1);
        rc_shape_keys[shape_home] = 0x456;
        assert(rc_shape_key_first(0x123) == 1 && rc_shape_keys[shape_next] == 0x123);
        assert(rc_shape_key_first(0x123) == 0 && rc_shape_keys[shape_home] == 0x456);
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
        *(uint64_t *)(test_rcp_part_b + 8) = 0x5ca73; /* key 0x176a99 */
        double due = 1e9;
        memcpy(test_shape_holder + 0x28, &due, 8);
        test_shape_update_calls = 0;
        assert(rc_shape_update(test_shape_holder, test_rcp_part_b, 0) == 1 && test_shape_update_calls == 1 &&
               test_shape_update_args[0] == test_shape_holder &&
               test_shape_update_args[1] == test_rcp_part_b && !test_shape_update_args[2] &&
               rc_shape_aligned == 1);
        memcpy(&due, test_shape_holder + 0x28, 8);
        assert(due == now);
        due = 1e9;
        memcpy(test_shape_holder + 0x28, &due, 8);
        assert(((char (*)(void *, void *, unsigned char))(void *)rc_stub(RC_SHAPE_UPDATE_CALL))(
                       test_shape_holder, test_rcp_part_b, 1) == 1 &&
               test_shape_update_calls == 2 && test_shape_update_args[2] == (void *)1 &&
               rc_shape_aligned == 1);
        memcpy(&due, test_shape_holder + 0x28, 8);
        assert(due == 1e9);
#ifndef X4_RUST_BRIDGE /* what a walking player of place 2 to 8 is aboard of is due now; the bridge's: perf/shape_aboard.rs */
        test_rc_aboard = test_rcp_part_b;
        assert(rc_shape_update(test_shape_holder, test_rcp_part_b, 0) == 1 && !test_shape_update_args[2]);
        memcpy(&due, test_shape_holder + 0x28, 8);
        assert(due == now && rc_shape_aligned == 1);
        test_rc_aboard = NULL;
        due = 1e9;
        memcpy(test_shape_holder + 0x28, &due, 8);
#endif
        *(uint64_t *)(test_rcp_part_b + 8) = 0;
        rc_shape_update(test_shape_holder, test_rcp_part_b, 0);
        assert(rc_shape_unmapped == 1 && rc_shape_aligned == 1);
        /* Per body record: an object with holders at its +0x260 and +0x268 records and a third (a sensor) aligns each
         * once (build module 0x3f4bd's sensor kept its loading-time due time when only the first record was). */
        {
            static __attribute__((aligned(16))) unsigned char owner3[0x300], records3[2][0x40],
                    holders3[3][0x40];
            memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
            memset(owner3, 0, sizeof(owner3));
            memset(records3, 0, sizeof(records3));
            memset(holders3, 0, sizeof(holders3));
            memcpy(owner3 + 8, test_rcp_part_b + 8, 8);
            *(uint64_t *)(owner3 + 8) = 0x5ca73; /* key 0x176a99 */
            for (unsigned i = 0; i < 2; i++) {
                void *r = records3[i], *h = holders3[i];
                memcpy(owner3 + 0x260 + 8 * i, &r, 8);
                memcpy(records3[i] + 0x20, &h, 8);
            }
            assert(rc_shape_record_key(0x176a99, owner3, holders3[0]) !=
                           rc_shape_record_key(0x176a99, owner3, holders3[1]) &&
                   rc_shape_record_key(0x176a99, owner3, holders3[1]) !=
                           rc_shape_record_key(0x176a99, owner3, holders3[2]) &&
                   rc_shape_record_key(0x176a99, owner3, holders3[2]) ==
                           rc_shape_record_key(0x176a99, NULL, holders3[2]));
            const LONG64 aligned_before = rc_shape_aligned;
            for (unsigned pass = 0; pass < 2; pass++) {
                for (unsigned i = 0; i < 3; i++) {
                    double d3 = 1e9;
                    memcpy(holders3[i] + 0x28, &d3, 8);
                    rc_shape_update(holders3[i], owner3, 0);
                    memcpy(&d3, holders3[i] + 0x28, 8);
                    assert(pass ? d3 == 1e9 : d3 == now);
                }
            }
            assert(rc_shape_aligned == aligned_before + 3);
            rc_shape_aligned = aligned_before;
            /* A +0x268 word that is no record (unaligned, as 0xff0100001f, or outside the user range) is not read
             * through: the holder behind an unaligned but readable word is "another" (2), not record 1. */
            static __attribute__((aligned(16))) unsigned char fake3[0x40];
            memset(fake3, 0, sizeof(fake3));
            {
                void *h = holders3[1], *r = fake3 + 1;
                memcpy(fake3 + 1 + 0x20, &h, 8);
                memcpy(owner3 + 0x268, &r, 8);
            }
            assert(rc_shape_record_key(0x176a99, owner3, holders3[1]) ==
                           rc_shape_record_key(0x176a99, NULL, holders3[1]) &&
                   rc_shape_record_key(0x176a99, owner3, holders3[0]) !=
                           rc_shape_record_key(0x176a99, NULL, holders3[0]));
            {
                uint64_t bad = 0xff0100001fULL;
                memcpy(owner3 + 0x268, &bad, 8);
            }
            assert(rc_shape_record_key(0x176a99, owner3, holders3[1]) ==
                   rc_shape_record_key(0x176a99, NULL, holders3[1]));
            assert(!rc_shape_record_ok((const unsigned char *)(uintptr_t)0xff0100001fULL) &&
                   !rc_shape_record_ok(NULL) &&
                   !rc_shape_record_ok((const unsigned char *)(uintptr_t)0x8000) &&
                   !rc_shape_record_ok((const unsigned char *)(uintptr_t)0xffff800000001000ULL) &&
                   rc_shape_record_ok(records3[0]));
            {
                void *r = records3[1];
                memcpy(owner3 + 0x268, &r, 8);
            }
        }
        *(uint64_t *)(test_rcp_part_b + 8) = 0x5ca73;
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
        rc_shape_count = -1;
        rc_shape_update(test_shape_holder, test_rcp_part_b, 0);
        memcpy(&due, test_shape_holder + 0x28, 8);
        assert(due == 1e9 && rc_shape_aligned == 1); /* not latched */
        rc_shape_count = latched;
        *(uint64_t *)(test_rcp_part_b + 8) = 0;
        char status[2048];
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " shape_refresh=") &&
               strstr(status, " aligned=1 unmapped=1 near=") && strstr(status, " far=1 shape_native=1"));
        test_rc_shape_lift(now);
        rc_gtr_native = NULL;
        rc_shape_macro_native = NULL;
        rc_shape_rand_native = NULL;
        rc_shape_interval_native = NULL;
        rc_shape_update_native = NULL;
        rc_shape_near = rc_shape_far = rc_shape_native = rc_shape_aligned = rc_shape_unmapped = 0;
        memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys));
        view_points[0] = x4_component_from_pointer(saved_points[0]);
        view_points[1] = x4_component_from_pointer(saved_points[1]);
        view_ids[0] = saved_ids[0];
        view_ids[1] = saved_ids[1];
        view_count = saved_vcount;
    }
    /* Mining (0x7884a0's camera test), XS detail (ShipExtraSmall::vfunc876's camera terms) and the camera probe. */
    {
        test_rcp_world();
        void *saved_points[2] = {x4_component_pointer(view_points[0]), x4_component_pointer(view_points[1])};
        uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
        unsigned saved_vcount = view_count;
        view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
        view_ids[0] = 0x5ca81;
        view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
        view_ids[1] = 0x5ca82;
        view_count = 2;
        view_latched = 1;
        stats.issued = 40;
        assert(rc_frame(40) && rc_shape_count == 2 && rc_shape_clusters[0] == test_rcp_cluster &&
               rc_shape_clusters[1] == test_rcp_cluster);
        rc_gtr_native = test_rcp_gtr;
        rc_mining_calls = rc_mining_near_count = rc_mining_foreign = 0;
        /* In zone_b's frame ship_b sits at (5,6,7) and ship_a at (-100,-20,-3): near (within 50 km) at (5,6,7). */
        const float here[4] = {5, 6, 7, 0}, far_away[4] = {60000, 0, 0, 0};
        assert(rc_mining_near(test_rcp_cluster, here, test_rcp_zone_b) == 1 && rc_mining_near_count == 1);
        assert(rc_mining_near(test_rcp_cluster, far_away, test_rcp_zone_b) ==
               0); /* 59995 km from ship_b, 60100 from ship_a */
        const float off_a[4] = {-100, -20 + 49999.0f, -3, 0};
        assert(rc_mining_near(test_rcp_cluster, off_a, test_rcp_zone_b) == 1); /* 49999 from ship_a */
        /* Another cluster than the view points': not near; a frame outside the cluster: not near, counted. */
        assert(rc_mining_near(test_rcp_sector_a, here, test_rcp_zone_a) == 0 && !rc_mining_foreign);
        static __declspec(align(16)) unsigned char loose[0x100];
        memset(loose, 0, sizeof(loose));
        assert(rc_mining_near(test_rcp_cluster, here, loose) == 0 && rc_mining_foreign == 1 &&
               rc_mining_calls == 5);
        {
            const float near_b[4] = {5, 6 + 49990.0f, 7, 0};
            const LONG64 mining_calls = rc_mining_calls, mining_near = rc_mining_near_count;
            assert(rc_mining_near(test_rcp_cluster, near_b, test_rcp_zone_b) == 1);
            rc_mining_calls = mining_calls;
            rc_mining_near_count = mining_near; /* the counts below are the rows' */
        }
        /* Rows (site 0x109): the cluster's key, near flag, best squared distance and candidates. */
        rc_pick_rows = 0;
        rc_pick_rows_ticks = (unsigned)stats.issued + 10;
        *(uint64_t *)(test_rcp_cluster + 8) = 0x999;
        assert(rc_mining_near(test_rcp_cluster, here, test_rcp_zone_b) == 1 && rc_pick_rows == 1);
        char row[256];
        assert(rc_pick_row(0, row, sizeof(row)) > 0 &&
               strstr(row, " site=109 two=1 key=0000000000000000 runtime=999 ") &&
               strstr(row, " pos=0.000,2.000,1.000"));
        /* XS: the external view answers yes, the camera distance is the squared distance to the nearest view point in the ship's sector. */
        rc_pick_rows = 0;
        rc_xs_near = rc_xs_far = 0;
        assert(rc_xs_external() == 1);
        float d = rc_xs_distance(test_rcp_part_b);
        assert(d == 110.0f && rc_xs_near == 1); /* part_b (60,0,0), ship_b (65,6,7) in sector_b */
        /* How far is a player: the same view point, whatever object X4 asks from and wherever its picture stands. */
        rc_xs_players = 0;
        {
            const rc_xs_player_fn place = (rc_xs_player_fn)(void *)rc_stub(RC_XS_PLAYER_CALL),
                                  other = (rc_xs_player_fn)(void *)rc_stub(RC_XS_PLAYER_CALL + 1u);
            assert(rc_calls[RC_XS_PLAYER_CALL].rva == 0x7e5391u &&
                   rc_calls[RC_XS_PLAYER_CALL + 1u].rva == 0x7e5404u);
            assert(place(test_rcp_ship_a, test_rcp_part_b, NULL, 1) == 110.0f && rc_xs_players == 1);
            assert(other(test_rcp_ship_b, test_rcp_part_b, NULL, 1) == 110.0f && rc_xs_players == 2);
        }
        view_count = 1;
        stats.issued = 41;
        assert(rc_frame(41) && rc_shape_count == 1);
        d = rc_xs_distance(test_rcp_part_b);
        assert(d == 3.0e38f && rc_xs_far == 1); /* no view point in sector_b */
        assert(rc_xs_player_place(test_rcp_ship_b, test_rcp_part_b, NULL, 1) == 3.0e38f && rc_xs_players == 2);
        assert(rc_pick_rows == 2 && rc_pick_row(0, row, sizeof(row)) > 0 && strstr(row, " site=10a two=1 ") &&
               rc_pick_row(1, row, sizeof(row)) > 0 && strstr(row, " two=0 "));
        rc_pick_rows = 0;
        rc_pick_rows_ticks = 0;
        *(uint64_t *)(test_rcp_cluster + 8) = 0;
        /* Before the first latch: the natives. */
        LONG latched = rc_shape_count;
        rc_shape_count = -1;
        rc_xs_external_native = test_xs_external;
        rc_xs_distance_native = test_xs_distance;
        rc_xs_player_native = test_xs_player;
        assert(rc_xs_external() == 0 && rc_xs_distance(test_rcp_part_b) == 7.0f);
        assert(rc_xs_player_place(test_rcp_ship_b, test_rcp_part_b, test_rcp_zone_b, 1) == 9.0f &&
               test_xs_from == test_rcp_ship_b && test_xs_space == test_rcp_zone_b && test_xs_flag == 1);
        rc_xs_player_native = NULL;
        rc_shape_count = latched;
        rc_xs_external_native = NULL;
        rc_xs_distance_native = NULL;
        rc_gtr_native = NULL;
        /* Through the executable stubs. */
        assert(((char (*)(void))(void *)rc_stub(RC_XS_EXTERNAL_CALL))() == 1);
        /* A stock session: the slots' replayed soft targets, external views and ships (slot 1 ship_b in external view targeting part_b,
         * slot 2 ship_a in the cockpit). */
        {
            unsigned (*saved_count)(void) = rc_vpl_count;
            uint64_t (*saved_target)(unsigned) = rc_vpl_target;
            int (*saved_external)(unsigned) = rc_vpl_external;
            void *(*saved_ship)(unsigned) = rc_vpl_ship;
            rc_vpl_count = test_vpl_count;
            rc_vpl_target = test_vpl_target;
            rc_vpl_external = test_vpl_external;
            rc_vpl_ship = test_vpl_ship;
            rc_gtr_native = test_rcp_gtr;
            test_vpl_slots = 2;
            test_vpl_ships[1] = test_rcp_ship_b;
            test_vpl_ships[2] = test_rcp_ship_a;
            test_vpl_external_flags[1] = 1;
            test_vpl_external_flags[2] = 0;
            *(uint64_t *)(test_rcp_part_b + 8) = 0x5ca73;
            test_vpl_targets[1] = 0x176a99;
            test_vpl_targets[2] = 1; /* slot 2: a target without a portable ID */
            void *found = (void *)0x55;
            rc_xs_targets = 0;
            assert(rc_xs_target(test_rcp_part_b, &found) == &found && found == test_rcp_part_b &&
                   rc_xs_targets == 1);
            test_vpl_targets[1] = 0;
            found = (void *)0x55;
            assert(rc_xs_target(test_rcp_part_b, &found) == &found && !found);
            assert(test_xs_target_stub(rc_stub(RC_XS_TARGET_CALL), test_rcp_part_b, &found) == &found &&
                   !found);
            test_vpl_targets[1] = 0x176a99;
            assert(test_xs_target_stub(rc_stub(RC_XS_TARGET_CALL), test_rcp_part_b, &found) == &found &&
                   found == test_rcp_part_b);
            test_vpl_targets[1] = 0;
            found = NULL;
            assert(rc_xs_external() == 1);
            test_vpl_external_flags[1] = 0;
            assert(rc_xs_external() == 0);
            test_vpl_external_flags[1] = 1;
            assert(rc_xs_distance(test_rcp_part_b) == 110.0f); /* slot 1's ship_b, in sector_b */
            test_vpl_external_flags[1] = 0;
            assert(rc_xs_distance(test_rcp_part_b) == 3.0e38f);
            test_vpl_external_flags[1] = 1;
            test_vpl_ships[1] = test_rcp_ship_a;
            assert(rc_xs_distance(test_rcp_part_b) == 3.0e38f); /* external, but in sector_a */
            /* No stock session: the native getter. */
            test_vpl_slots = 0;
            rc_xs_target_native = test_xs_target;
            found = NULL;
            assert(rc_xs_target(test_rcp_part_b, &found) == &found && found == (void *)0x77);
            rc_xs_target_native = NULL;
            *(uint64_t *)(test_rcp_part_b + 8) = 0;
            rc_gtr_native = NULL;
            rc_xs_targets = 0;
            rc_vpl_count = saved_count;
            rc_vpl_target = saved_target;
            rc_vpl_external = saved_external;
            rc_vpl_ship = saved_ship;
        }
        /* Camera probe: every call passes through and is counted by thread class; the crystal pass also counts distances above 3 km. */
        memset((void *)rc_probe_counts, 0, sizeof(rc_probe_counts));
        rc_probe_crystal_far = 0;
        const unsigned cls = rc_thread_class();
        rc_probe_distance_native = test_probe_distance;
        rc_probe_walk_native = test_probe_walk;
        rc_probe_vector_native = test_probe_vector;
        rc_probe_offset_native = test_probe_offset;
        /* The Crystal pass (group mining): before the first latch the native distance; then the nearest view point in the object's sector. */
        LONG latched2 = rc_shape_count;
        rc_shape_count = -1;
        test_probe_value = 1.0e7f;
        assert(rc_probe_crystal((void *)1, (void *)2) == 1.0e7f);
        test_probe_value = 4.0e6f;
        assert(rc_probe_crystal((void *)1, (void *)2) == 4.0e6f);
        assert(rc_probe_counts[0][cls] == 2 && rc_probe_crystal_far == 1);
        rc_shape_count = latched2;
        view_count = 2;
        stats.issued = 42;
        assert(rc_frame(42) && rc_shape_count == 2);
        rc_gtr_native = test_rcp_gtr;
        assert(rc_probe_crystal(test_rcp_part_b, NULL) == 110.0f &&
               rc_probe_crystal_far == 1); /* ship_b sqrt(110) away: no respawn */
        view_count = 1;
        stats.issued = 43;
        assert(rc_frame(43));
        assert(rc_probe_crystal(test_rcp_part_b, NULL) == 3.0e38f && rc_probe_crystal_far == 2 &&
               rc_probe_counts[0][cls] == 4); /* nobody in sector_b */
        rc_gtr_native = NULL;
        assert(((float (*)(void *, void *))(void *)rc_stub(RC_PROBE_CALL))(test_rcp_part_b, NULL) ==
                       3.0e38f &&
               rc_probe_counts[0][cls] == 5);
        void *out = NULL;
        assert(rc_probe_walk1(NULL, &out) == &out && rc_probe_walk9(NULL, &out) == &out &&
               rc_probe_counts[1][cls] == 1 && rc_probe_counts[9][cls] == 1);
        float v[4];
        assert(rc_probe_booster_a(NULL, v, NULL) == v && rc_probe_booster_b(NULL, v, NULL) == v &&
               rc_probe_counts[10][cls] == 1 && rc_probe_counts[11][cls] == 1);
        assert(rc_probe_zone921(NULL, v, 1.5, NULL) == v && test_probe_time == 1.5 &&
               rc_probe_counts[12][cls] == 1);
        assert(((void **(*)(void *, void **))(void *)rc_stub(RC_PROBE_CALL + 5))(NULL, &out) == &out &&
               rc_probe_counts[5][cls] == 1);
        char status[3072];
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " mining=6/") &&
               strstr(status, " crystal=") && strstr(status, ",far:3 xs=") && strstr(status, " probe=walk:"));
        rc_probe_distance_native = NULL;
        rc_probe_walk_native = NULL;
        rc_probe_vector_native = NULL;
        rc_probe_offset_native = NULL;
        memset((void *)rc_probe_counts, 0, sizeof(rc_probe_counts));
        rc_probe_crystal_far = 0;
        rc_mining_calls = rc_mining_near_count = rc_mining_foreign = 0;
        rc_xs_near = rc_xs_far = 0;
        view_points[0] = x4_component_from_pointer(saved_points[0]);
        view_points[1] = x4_component_from_pointer(saved_points[1]);
        view_ids[0] = saved_ids[0];
        view_ids[1] = saved_ids[1];
        view_count = saved_vcount;
    }
    /* Highway rows: the three calls pass through; rows only inside the armed tick window (key, attention, parameter before, values). */
    {
        static __declspec(align(16)) unsigned char highway[0x600];
        memset(highway, 0, sizeof(highway));
        *(uint64_t *)(highway + 8) = 0x5ca73;
        *(uint32_t *)(highway + 0x1ec) = 7;
        const float t0 = 0.25f;
        memcpy(highway + 0x560, &t0, 4); /* key 0x176a99 */
        rc_hw_offset_native = test_hw_offset;
        rc_hw_set_native = test_hw_set;
        rc_hw_rows = 0;
        for (unsigned k = 0; k < 3; k++) {
            rc_stub_calls[RC_HWROW_CALL + k] = 0;
        }
        const uint64_t tick = stats.issued;
        rc_hw_from = tick;
        rc_hw_to = tick + 1;
        float out[16];
        memset(out, 0, sizeof(out));
        char row[320];
        assert(rc_hw_offset((void *)0x11, out, 2.5, highway) == out && test_hw_time == 2.5 &&
               out[0] == 100.0f && rc_hw_rows == 1);
        rc_hw_set_move(highway, 0.5f);
        assert(test_hw_t == 0.5f && rc_hw_rows == 2);
        rc_hw_set_frame(highway, 0.75f);
        assert(test_hw_t == 0.75f && rc_hw_rows == 3);
        assert(rc_hw_row(0, row, sizeof(row)) > 0 &&
               strstr(row, " site=offset key=0000000000176a99 attention=7 mover=") &&
               strstr(row, " before=3e800000 v=42c80000,c0000000,40400000,00000000 f=100,-2,3,0 b=0.25"));
        assert(rc_hw_row(1, row, sizeof(row)) > 0 && strstr(row, " site=move ") &&
               strstr(row, " before=3e800000 v=3f000000,3f800000,40000000,40400000 "));
        assert(rc_hw_row(2, row, sizeof(row)) > 0 && strstr(row, " site=frame ") &&
               strstr(row, " before=3f000000 v=3f400000,3f800000,"));
        assert(!rc_hw_row(3, row, sizeof(row)));
        assert(rc_stub_calls[RC_HWROW_CALL] == 1 && rc_stub_calls[RC_HWROW_CALL + 1] == 1 &&
               rc_stub_calls[RC_HWROW_CALL + 2] == 1);
        /* Outside the window: passed through, not recorded; no highway: no row. */
        rc_hw_from = tick + 1;
        rc_hw_to = tick + 2;
        rc_hw_set_move(highway, 0.125f);
        assert(test_hw_t == 0.125f && rc_hw_rows == 3);
        rc_hw_from = tick;
        rc_hw_to = tick;
        assert(rc_hw_offset(NULL, out, 1.0, NULL) == out && rc_hw_rows == 3);
        /* Through the executable stubs. */
        ((void (*)(void *, float))(void *)rc_stub(RC_HWROW_CALL + 2))(highway, 0.375f);
        assert(rc_hw_rows == 4 && test_hw_t == 0.375f);
        assert(((void *(*)(void *, float *, double, void *))(void *)rc_stub(RC_HWROW_CALL))(NULL, out, 3.5,
                                                                                            highway) == out &&
               test_hw_time == 3.5 && rc_hw_rows == 5);
        ((void (*)(void *, float))(void *)rc_stub(RC_HWROW_CALL + 1))(highway, 0.0625f);
        assert(rc_hw_rows == 6 && test_hw_t == 0.0625f);
        LONG64 saved_rows = rc_hw_rows;
        rc_hw_rows = RC_HWROW_RING + 5;
        assert(rc_hw_row(1, row, sizeof(row)) > 0 && !strcmp(row, "index=1 evicted=1"));
        rc_hw_rows = saved_rows;
        char status[3072];
        assert(rc_status(status, sizeof(status)) > 0 &&
               strstr(status, " highway_rows=3/3/2,rows:6 highway_speed="));
        /* sound_rng, through the executable stubs: the thread's word as it was, whatever the sound draws; a different private word each call. */
        {
            void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
            uint64_t *word = (uint64_t *)((unsigned char *)tls[0] + 0x318);
            const uint64_t held = *word;
            rc_sound_float_native = test_sound_float;
            rc_sound_choice_native = test_sound_choice;
            rc_sound_seeds = 0;
            LONG64 floats = rc_stub_calls[RC_SOUND_CALL], choices = rc_stub_calls[RC_SOUND_CALL + 1u];
            float (*fstub)(void *, float) = (float (*)(void *, float))(void *)rc_stub(RC_SOUND_CALL);
            uint64_t (*cstub)(void *, void *, void *, void *) =
                    (uint64_t (*)(void *, void *, void *, void *))(void *)rc_stub(RC_SOUND_CALL + 1u);
            assert(fstub(word, 0.05f) == 0.5f && test_sound_float_range == 0.05f &&
                   test_sound_float_state != word && *word == held);
            const uint64_t first = test_sound_float_word;
            assert(fstub(word, 0.05f) == 0.5f && test_sound_float_word != first && *word == held);
            assert(cstub((void *)1, (void *)2, (void *)3, (void *)4) == 0x1234 && *word == held &&
                   test_sound_seen != held && test_sound_seen != first);
            assert(test_sound_args[0] == 1 && test_sound_args[1] == 2 && test_sound_args[2] == 3 &&
                   test_sound_args[3] == 4);
            test_sound_throw = 1;
            test_sound_choice_throw(cstub);
            test_sound_throw = 0;
            assert(*word == held); /* unwinding puts it back */
            assert(rc_stub_calls[RC_SOUND_CALL] == floats + 2 &&
                   rc_stub_calls[RC_SOUND_CALL + 1u] == choices + 2);
            assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " sound="));
            rc_sound_float_native = NULL;
            rc_sound_choice_native = NULL;
        }
        /* Arming: before the first admitted frame with the group armed, 1..3600 ticks from a tick >= 1; identical reruns only. */
        uint64_t saved_issued2 = stats.issued;
        int saved_boot2 = boot_mode, saved_phase2 = boot_phase;
        unsigned saved_armed2 = rc_armed_groups;
        rc_hw_from = rc_hw_to = 0;
        stats.issued = 0;
        boot_mode = 1;
        boot_phase = 0;
        rc_armed_groups &= ~(1u << RC_HIGHWAY_ROWS);
        assert(!rc_hw_rows_arm(10, 1100));
        rc_armed_groups |= 1u << RC_HIGHWAY_ROWS;
        assert(!rc_hw_rows_arm(0, 1100) && !rc_hw_rows_arm(3601, 1100) && !rc_hw_rows_arm(10, 0) &&
               !rc_hw_from);
        assert(rc_hw_rows_arm(10, 1100) && rc_hw_from == 1100 && rc_hw_to == 1109 && !rc_hw_rows);
        assert(rc_hw_rows_arm(10, 1100) && !rc_hw_rows_arm(11, 1100) && !rc_hw_rows_arm(10, 1));
        stats.issued = saved_issued2;
        boot_mode = saved_boot2;
        boot_phase = saved_phase2;
        rc_armed_groups = saved_armed2;
        rc_hw_offset_native = NULL;
        rc_hw_set_native = NULL;
        rc_hw_rows = 0;
        rc_hw_from = rc_hw_to = 0;
        for (unsigned k = 0; k < 3; k++) {
            rc_stub_calls[RC_HWROW_CALL + k] = 0;
        }
    }
    /* Highway speed: the seed is the portable key (no key: 0), and the thunk leaves rbp = seed, rax = the multiplier, xmm0 kept, at the resume. */
    {
        rc_hw_speed_keyed = rc_hw_speed_unmapped = 0;
        assert(rc_hw_speed_seed(0x5ca73) == 0x176a99 && rc_hw_speed_keyed == 1 && !rc_hw_speed_unmapped);
        assert(!rc_hw_speed_seed(0x999) && !rc_hw_speed_seed(0) && rc_hw_speed_keyed == 1 &&
               rc_hw_speed_unmapped == 2);
        static uint64_t seen[3];
        unsigned char *code = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        assert(code);
        memset(code, 0xcc, 0x1000);
        unsigned char *thunk = code + 0x200, *resume = code + 0x100;
        unsigned n = 0;
        void *where = seen;
        /* entry(runtime rcx, factor xmm1): push rbp; mov rbp, rcx; movss xmm0, xmm1; jmp thunk (rsp 16-aligned as in vfunc8's body) */
        static const unsigned char entry[] = {0x55, 0x48, 0x89, 0xcd, 0xf3, 0x0f, 0x10, 0xc1, 0xe9};
        memcpy(code, entry, sizeof(entry));
        int32_t rel = (int32_t)(thunk - (code + sizeof(entry) + 4));
        memcpy(code + sizeof(entry), &rel, 4);
        /* resume: mov r11, seen; mov [r11], rbp; mov [r11+8], rax; movss [r11+0x10], xmm0; pop rbp; ret */
        resume[n++] = 0x49;
        resume[n++] = 0xbb;
        memcpy(resume + n, &where, 8);
        n += 8;
        static const unsigned char store[] = {0x49, 0x89, 0x2b, 0x49, 0x89, 0x43, 0x08, 0xf3,
                                              0x41, 0x0f, 0x11, 0x43, 0x10, 0x5d, 0xc3};
        memcpy(resume + n, store, sizeof(store));
        assert(rc_hw_speed_stub_bytes(thunk, resume) <= 0x80u);
        FlushInstructionCache(GetCurrentProcess(), code, 0x1000);
        void (*run)(uint64_t, float) = (void (*)(uint64_t, float))(void *)code;
        float factor;
        run(0x5ca73, 0.05f);
        memcpy(&factor, seen + 2, 4);
        assert(seen[0] == 0x176a99 && seen[1] == 0x5851f42d4c957f2dULL && factor == 0.05f);
        run(0x999, 0.25f);
        memcpy(&factor, seen + 2, 4);
        assert(!seen[0] && seen[1] == 0x5851f42d4c957f2dULL && factor == 0.25f);
        assert(rc_hw_speed_keyed == 2 && rc_hw_speed_unmapped == 3);
        /* The wobble's thunk: [rsp+0x38] of the caller's frame = the seed of [rax+8]; xmm1 kept, rsp as it was.
         * entry(object rcx, range xmm1): sub rsp,0x48; mov rax,rcx; jmp thunk. resume: mov r11,seen; mov rax,[rsp+0x38]; mov [r11],rax;
         * movss [r11+0x10],xmm1; add rsp,0x48; ret. */
        static __declspec(align(16)) unsigned char ship[0x20];
        memset(ship, 0, sizeof(ship));
        memset(code, 0xcc, 0x1000);
        static const unsigned char wobble_entry[] = {0x48, 0x83, 0xec, 0x48, 0x48, 0x89, 0xc8, 0xe9};
        memcpy(code, wobble_entry, sizeof(wobble_entry));
        rel = (int32_t)(thunk - (code + sizeof(wobble_entry) + 4));
        memcpy(code + sizeof(wobble_entry), &rel, 4);
        n = 0;
        resume[n++] = 0x49;
        resume[n++] = 0xbb;
        memcpy(resume + n, &where, 8);
        n += 8;
        static const unsigned char wobble_store[] = {0x48, 0x8b, 0x44, 0x24, 0x38, 0x49, 0x89,
                                                     0x03, 0xf3, 0x41, 0x0f, 0x11, 0x4b, 0x10,
                                                     0x48, 0x83, 0xc4, 0x48, 0xc3};
        memcpy(resume + n, wobble_store, sizeof(wobble_store));
        assert(rc_hw_wobble_stub_bytes(thunk, resume) <= 0x80u);
        FlushInstructionCache(GetCurrentProcess(), code, 0x1000);
        void (*wobble)(void *, float) = (void (*)(void *, float))(void *)code;
        *(uint64_t *)(ship + 8) = 0x5ca73;
        wobble(ship, 4.0f);
        memcpy(&factor, seen + 2, 4);
        assert(seen[0] == 0x176a99 && factor == 4.0f);
        *(uint64_t *)(ship + 8) = 0x999;
        wobble(ship, 6.0f);
        memcpy(&factor, seen + 2, 4);
        assert(!seen[0] && factor == 6.0f);
        /* The bump's thunk: rdx = the seed of [rcx+8], flags of test rdx,rdx, xmm4 kept, xmm1 zero.
         * entry(object rcx, xmm1): sub rsp,0x48; movaps xmm4,xmm1; jmp thunk. resume: mov r11,seen; mov [r11],rdx; setz al; movzx eax,al; mov [r11+8],rax;
         * movss [r11+0x10],xmm4; movd eax,xmm1; mov [r11+0x14],eax; add rsp,0x48; ret. */
        memset(code, 0xcc, 0x1000);
        static const unsigned char bump_entry[] = {0x48, 0x83, 0xec, 0x48, 0x0f, 0x28, 0xe1, 0xe9};
        memcpy(code, bump_entry, sizeof(bump_entry));
        rel = (int32_t)(thunk - (code + sizeof(bump_entry) + 4));
        memcpy(code + sizeof(bump_entry), &rel, 4);
        n = 0;
        resume[n++] = 0x49;
        resume[n++] = 0xbb;
        memcpy(resume + n, &where, 8);
        n += 8;
        static const unsigned char bump_store[] = {0x49, 0x89, 0x13, 0x0f, 0x94, 0xc0, 0x0f, 0xb6,
                                                   0xc0, 0x49, 0x89, 0x43, 0x08, 0xf3, 0x41, 0x0f,
                                                   0x11, 0x63, 0x10, 0x66, 0x0f, 0x7e, 0xc8, 0x41,
                                                   0x89, 0x43, 0x14, 0x48, 0x83, 0xc4, 0x48, 0xc3};
        memcpy(resume + n, bump_store, sizeof(bump_store));
        assert(rc_hw_bump_stub_bytes(thunk, resume) <= 0x80u);
        FlushInstructionCache(GetCurrentProcess(), code, 0x1000);
        void (*bump)(void *, float) = (void (*)(void *, float))(void *)code;
        *(uint64_t *)(ship + 8) = 0x5ca73;
        bump(ship, 0.5f);
        memcpy(&factor, seen + 2, 4);
        uint32_t zero;
        memcpy(&zero, (unsigned char *)(seen + 2) + 4, 4);
        assert(seen[0] == 0x176a99 && !seen[1] && factor == 0.5f && !zero);
        *(uint64_t *)(ship + 8) = 0x999;
        bump(ship, 0.75f);
        memcpy(&factor, seen + 2, 4);
        memcpy(&zero, (unsigned char *)(seen + 2) + 4, 4);
        assert(!seen[0] && seen[1] == 1 && factor == 0.75f &&
               !zero); /* no key: seed 0, and ZF from the test */
        /* Every highway jump's thunk through the emitter, within its 0x80 stub. */
        for (unsigned j = 1; j < RC_JUMPS; j++) {
            unsigned char sized[0x100];
            assert(rc_jump_stub_bytes(j, sized, resume) <= 0x80u);
        }
        assert(VirtualFree(code, 0, MEM_RELEASE));
        rc_hw_speed_keyed = rc_hw_speed_unmapped = 0;
    }
    /* Stop reasons: a changed site of mining, xs_detail, camera_probe or highway_rows stops with 166, 167, 168, 169; anything else with 130. */
    {
        unsigned saved_armed = rc_armed_groups, saved_installed = rc_installed_groups;
        static const unsigned groups[4] = {RC_MINING, RC_XS, RC_PROBE, RC_HIGHWAY_ROWS},
                              reasons[4] = {166, 167, 168, 169};
        for (unsigned k = 0; k < 4; k++) {
            rc_failures = 0;
            rc_stop = RC_STOP_REASON;
            rc_armed_groups = 1u << groups[k];
            const unsigned i = groups[k] == RC_XS      ? RC_XS_DISTANCE_CALL
                               : groups[k] == RC_PROBE ? RC_PROBE_CALL + 12
                                                       : RC_HWROW_CALL + 1;
            if (groups[k] == RC_MINING) {
                rc_jump_done[0] = 1;
                X4P(rc_jumps[0].rva)[0] ^= 1;
            } else {
                rc_call_done[i] = 1;
                X4P(rc_calls[i].rva)[0] ^= 1;
            }
            assert(!rc_check() && rc_stop_reason() == reasons[k] && !strcmp(rc_stage, "site_changed"));
            if (groups[k] == RC_MINING) {
                rc_jump_done[0] = 0;
                X4P(rc_jumps[0].rva)[0] ^= 1;
            } else {
                rc_call_done[i] = 0;
                X4P(rc_calls[i].rva)[0] ^= 1;
            }
        }
        rc_failures = 0;
        rc_stop = RC_STOP_REASON;
        rc_armed_groups = saved_armed;
        rc_installed_groups = saved_installed;
    }
    /* Effect deferral rows: owner key from the spawn context +0x38, delay +0x68, shot time, the thread's game time. */
    {
        static __declspec(align(16)) unsigned char element[0x80], context[0x40];
        float delay = 0.25f;
        memset(element, 0, sizeof(element));
        memcpy(element + 0x68, &delay, 4);
        memset(context, 0, sizeof(context));
        void *owner = test_rc_object;
        memcpy(context + 0x38, &owner, 8);
        void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        double now = 0, shot;
        assert(tls && tls[0] && read_local((unsigned char *)tls[0] + 0x300, &now, 8));
        uint64_t before = (uint64_t)rc_effect_rows, bits;
        shot = now - 0.5;
        memcpy(&bits, &shot, 8);
        rc_effect_note((uint64_t)(uintptr_t)element, (uint64_t)(uintptr_t)context, bits);
        shot = now - 0.1;
        memcpy(&bits, &shot, 8);
        rc_effect_note((uint64_t)(uintptr_t)element, 0, bits);
        assert((uint64_t)rc_effect_rows == before + 2);
        const rc_effect_row_t *r0 = &rc_effect_ring[before % RC_EFFECT_ROW_RING],
                              *r1 = &rc_effect_ring[(before + 1) % RC_EFFECT_ROW_RING];
        assert(r0->key == 0x176a99 && r0->klass == WORLD_KEY_SAVED && !r0->deferred && !r0->unreadable &&
               r0->tick == stats.issued);
        assert(!r1->key && r1->klass == WORLD_KEY_NONE &&
               r1->deferred); /* 0.25 s delay still ahead of the thread's time */
        char row[256];
        assert(rc_effect_row(before, row, sizeof(row)) > 0 &&
               strstr(row, " key=0000000000176a99 klass=0 delay=3e800000 time=") &&
               strstr(row, " deferred=0 unreadable=0"));
        assert(rc_effect_row(before + 1, row, sizeof(row)) > 0 && strstr(row, " deferred=1 "));
        assert(!rc_effect_row(before + 2, row, sizeof(row)));
        LONG64 saved_rows = rc_effect_rows;
        rc_effect_rows = RC_EFFECT_ROW_RING + 5;
        assert(rc_effect_row(1, row, sizeof(row)) > 0 && !strcmp(row, "index=1 evicted=1"));
        rc_effect_rows = saved_rows;
    }
    /* Status bounds at the widest values. */
    rc_tick = UINT64_MAX - 1;
    rc_viewpoint_id = rc_viewpoint_key = rc_updates = rc_native_frames = rc_install_tick = rc_install_waits =
            UINT64_MAX;
    rc_failures = INT64_MAX;
    rc_stage = "block_changed";
    rc_armed_groups = rc_installed_groups = (1u << RC_GROUPS) - 1;
    for (unsigned i = 0; i < RC_CALLS; i++) {
        rc_stub_calls[i] = INT64_MAX;
    }
    rc_effect_rows = INT64_MAX;
    rc_context_skipped = INT64_MAX;
    for (unsigned i = 0; i < RC_SITES; i++) {
        rc_site_picks[i] = INT64_MAX;
    }
    rc_picks = rc_picks_two = rc_hw_others_set = rc_hw_others_asked = rc_pick_rows = INT64_MAX;
    rc_shape_aligned = rc_shape_unmapped = rc_shape_near = rc_shape_far = rc_shape_native = INT64_MAX;
    rc_mining_calls = rc_mining_near_count = rc_mining_foreign = rc_xs_near = rc_xs_far = rc_xs_targets =
            rc_probe_crystal_far = INT64_MAX;
    for (unsigned k = 0; k < RC_PROBE_SITES; k++) {
        for (unsigned t = 0; t < 3; t++) {
            rc_probe_counts[k][t] = INT64_MAX / 16;
        }
    }
    rc_hw_rows = rc_hw_speed_keyed = rc_hw_speed_unmapped = INT64_MAX;
    /* the row's own buffer is 8192 (lua_region_camera_status); this one keeps a margin under 4096 */
    assert(rc_status(text, sizeof(text)) > 0 && strlen(text) < 3900);
    rc_hw_rows = rc_hw_speed_keyed = rc_hw_speed_unmapped = 0;
    rc_mining_calls = rc_mining_near_count = rc_mining_foreign = rc_xs_near = rc_xs_far = rc_xs_targets =
            rc_probe_crystal_far = 0;
    memset((void *)rc_probe_counts, 0, sizeof(rc_probe_counts));
    rc_context_skipped = 0;
    for (unsigned i = 0; i < RC_SITES; i++) {
        rc_site_picks[i] = 0;
    }
    rc_shape_aligned = rc_shape_unmapped = rc_shape_near = rc_shape_far = rc_shape_native = 0;
    rc_picks = rc_picks_two = rc_hw_others_set = rc_hw_others_asked = rc_pick_rows = 0;
    rc_armed_groups = rc_installed_groups = (1u << RC_FIELDS) | (1u << RC_TRAFFIC);
    rc_effect_rows = 0;
    /* Stop: the stand-in is withdrawn at once; the sites go back only while no traffic pass runs. */
    static __declspec(align(16)) unsigned char task[0x200];
    memset(task, 0, sizeof(task));
    InitializeCriticalSection((CRITICAL_SECTION *)(task + MT_TASK_LOCK));
    void *saved_task = *(void **)(X4P(MT_TASK));
    *(void **)(X4P(MT_TASK)) = task;
    assert(!rc_passes_idle());
    rc_failures = 0;
    rc_restore();
    assert(rc_installed && rc_patched && !rc_restored && !*rc_manager_camera() &&
           !*rc_shadow_player() && !*rc_shadow_camera() && !strcmp(rc_stage, "restore_busy"));
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) ==
               (rc_calls[i].group == RC_FIELDS || rc_calls[i].group == RC_TRAFFIC ? 1 : 0));
    }
    /* A pass that ends a moment later: the stop waits for it, as X4's own does. */
    HANDLE ends = CreateThread(NULL, 0, test_rc_pass_ends, task + MT_READY, 0, NULL);
    assert(ends && !rc_passes_idle());
    rc_restore();
    assert(WaitForSingleObject(ends, 5000) == WAIT_OBJECT_0 && CloseHandle(ends) && rc_passes_idle());
    assert(!rc_installed && !rc_patched && rc_restored && !rc_armed_groups);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 0);
    }
    /* A pass still running at the first join (cam-B8: the pass kicked by the last loading
     * frame runs into the first admitted frame): the install waits, counted, for a later join. */
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = 1u << RC_TRAFFIC;
    task[MT_READY] = 0;
    view_count = 1;
    stats.issued = 12;
    assert(rc_frame(12) && !rc_installed_groups);
    assert(rc_join_point(12) && rc_install_waits == 1 && !rc_installed_groups && !rc_failures);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    task[MT_READY] = 1;
    mt_worker_waits = mt_worker_wakes; /* pass done, but the MoveWorker is not parked */
    assert(rc_join_point(12) && rc_install_waits == 2 && !rc_installed_groups);
    mt_worker_waits = mt_worker_wakes + 1;
    stats.issued = 13;
    assert(rc_frame(13) && rc_join_point(13) && rc_installed_groups == 1u << RC_TRAFFIC &&
           rc_install_tick == 13 && !strcmp(rc_stage, "installed"));
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == (rc_sites[i].group == RC_TRAFFIC ? 1 : 0));
    }
    assert(rc_join_point(14) && rc_install_waits == 2); /* installed: nothing more to do */
    assert(rc_remove_patches());
    rc_patched = 0;
    /* Bounded: a pass that never finishes stops the gate (reason 165) without writing a site. */
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = 1u << RC_TRAFFIC;
    task[MT_READY] = 0;
    stats.issued = 15;
    assert(rc_frame(15));
    for (unsigned i = 1; i < RC_INSTALL_WAITS; i++) {
        assert(rc_join_point(15));
    }
    assert(!rc_join_point(15) && !strcmp(rc_stage, "busy") && rc_failures == 1 && !rc_installed_groups &&
           !rc_check());
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    /* A hot joiner's first admitted frame (rc_join_install, from rc_frame of T+1): parked and idle, every pending group
     * goes in before the step; the join point after it has nothing left. Busy or not parked: counted, left to the join point. */
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = 1u << RC_TRAFFIC;
    task[MT_READY] = 1;
    mt_worker_waits = mt_worker_wakes + 1;
    {
        const uint64_t joins = rc_join_installs;
        stats.issued = 16;
        assert(rc_frame(16) && !rc_installed_groups);
        assert(rc_join_install(16) && rc_installed_groups == 1u << RC_TRAFFIC && rc_install_tick == 16 &&
               rc_join_installs == joins + 1 && !rc_install_waits);
        for (unsigned i = 0; i < RC_SITES; i++) {
            assert(rc_site_state(i) == (rc_sites[i].group == RC_TRAFFIC ? 1 : 0));
        }
        assert(rc_join_point(16) && !rc_install_waits && rc_installed_groups == 1u << RC_TRAFFIC);
        assert(rc_remove_patches());
        rc_patched = 0;
    }
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = 1u << RC_TRAFFIC;
    task[MT_READY] = 0;
    {
        const uint64_t busy = rc_join_busy, parked = rc_join_not_parked;
        stats.issued = 17;
        assert(rc_frame(17));
        assert(rc_join_install(17) && !rc_installed_groups && rc_join_busy == busy + 1);
        mt_worker_waits = mt_worker_wakes;
        assert(rc_join_install(17) && !rc_installed_groups && rc_join_not_parked == parked + 1);
        mt_worker_waits = mt_worker_wakes + 1;
    }
    assert(rc_remove_patches());
    rc_patched = 0;
    /* sound_rng before the first admitted frame (rk15: frame 1 ran the sound calls native, and a UI sound of the load drew
     * from the frame's word on the client that plays sound only): the join point before any stand-in writes the early
     * group's calls and nothing else, whatever the passes do; the MoveWorker not parked: counted, the next join point. */
    test_rc_reset();
    test_rc_pages();
    rc_installed = 1;
    rc_mode = RC_VIEW;
    rc_armed_groups = (1u << RC_TRAFFIC) | (1u << RC_SOUND);
    task[MT_READY] = 0;
    {
        char status[3072];
        mt_worker_waits = mt_worker_wakes;
        assert(rc_join_point(0) && !rc_installed_groups && rc_early_waits == 1 &&
               rc_early_tick == UINT64_MAX && !rc_install_waits && !rc_patched);
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " sound_early=-/1"));
        mt_worker_waits = mt_worker_wakes + 1;
        assert(rc_join_point(0) && rc_installed_groups == 1u << RC_SOUND && rc_early_tick == 0 &&
               rc_patched && !rc_install_waits);
        assert(strcmp(rc_stage, "installed") && !rc_failures); /* traffic is still to come */
        for (unsigned i = 0; i < RC_SITES; i++) {
            assert(rc_site_state(i) == 0);
        }
        for (unsigned i = 0; i < RC_CALLS; i++) {
            assert(rc_call_state(i) == (rc_calls[i].group == RC_SOUND ? 1 : 0));
        }
        assert(rc_owned() && rc_status(status, sizeof(status)) > 0 && strstr(status, " sound_early=0/1") &&
               strstr(status, " patched=sound_rng "));
        stats.issued = 1;
        assert(rc_frame(1) && rc_join_point(1) && rc_install_waits == 1 &&
               rc_installed_groups == 1u << RC_SOUND); /* traffic: its pass runs */
        task[MT_READY] = 1;
        assert(rc_join_point(1) && rc_installed_groups == ((1u << RC_TRAFFIC) | (1u << RC_SOUND)) &&
               rc_install_tick == 1 && !strcmp(rc_stage, "installed") && rc_early_tick == 0);
        for (unsigned i = 0; i < RC_CALLS; i++) {
            assert(rc_call_state(i) ==
                   (rc_calls[i].group == RC_SOUND || rc_calls[i].group == RC_TRAFFIC ? 1 : 0));
        }
        assert(rc_remove_patches());
        rc_patched = 0;
        for (unsigned i = 0; i < RC_CALLS; i++) {
            assert(rc_call_state(i) == 0);
        }
        /* Only the early group armed: in at the first join point, the stage too. */
        test_rc_reset();
        test_rc_pages();
        rc_installed = 1;
        rc_mode = RC_VIEW;
        rc_armed_groups = 1u << RC_SOUND;
        assert(rc_join_point(0) && rc_installed_groups == 1u << RC_SOUND && !strcmp(rc_stage, "installed") &&
               rc_install_tick == 0 && rc_early_tick == 0);
        assert(rc_join_point(1) && rc_installed_groups == 1u << RC_SOUND && !rc_install_waits);
        assert(rc_remove_patches());
        rc_patched = 0;
    }
    *(void **)(X4P(MT_TASK)) = saved_task;
    DeleteCriticalSection((CRITICAL_SECTION *)(task + MT_TASK_LOCK));
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior_identities;
    world_identity_count = prior_identity_count;
    world_identity_sealed = prior_sealed;
    *(void **)(X4P(RC_UNIVERSE)) = saved_universe;
    test_rc_reset();
    test_rc_clear_sites();
    if (!saved_page) {
        VirtualFree(rc_page, 0, MEM_RELEASE);
        rc_page = NULL;
    } else {
        rc_page = saved_page;
    }
    if (!saved_stubs) {
        unwind_page_free(rc_stubs, RC_STUB_SIZE); /* its "region_camera thunk" unwind entries go with it */
        VirtualFree(rc_stubs, 0, MEM_RELEASE);
        rc_stubs = NULL;
    } else {
        rc_stubs = saved_stubs;
    }
    view_installed = saved_view;
    mt_region.mode = saved_region;
    mt_traffic.mode = saved_traffic;
    mt_installed = saved_mt;
    mt_worker_waits = saved_waits;
    mt_worker_wakes = saved_wakes;
    view_latched = saved_latched;
    view_count = saved_count;
    view_points[0] = x4_component_from_pointer(saved_point);
    view_ids[0] = saved_id;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("region camera layout/slots/stubs/arm/frame/install/stop tests PASS\n");
}
/* field_fill: the fill of a store of two cells against the render pass's rules. */
static __declspec(align(16)) unsigned char test_ff_manager[0x200], test_ff_entry[2][0x940],
        test_ff_cell[2][0x420], test_ff_zone[0x200], test_ff_view[0x100], test_ff_tls[0x400];
static __declspec(align(16)) unsigned char test_ff_fields[2][0x100], test_ff_tree[3][0x40],
        test_ff_lists[3][0x10], test_ff_new_node[0x120];
static void *test_ff_zone_vt[0x11e8 / 8 + 1], *test_ff_cell_vt[0x1580 / 8 + 1],
        *test_ff_field_vt[0xe8 / 8 + 1];
static int test_ff_zone_33, test_ff_cell_active, test_ff_field_on[2], test_ff_refreshes, test_ff_released,
        test_ff_rows, test_ff_nodes_made, test_ff_emplaced;
static void *test_ff_variants[2];
static float test_ff_at[3];
static uint64_t test_ff_word, test_ff_area_word;
static struct {
    void *tree, *key;
    float x;
} test_ff_row[16];
static int test_ff_zone_cluster; /* 'views': the zone also answers as view point 1's cluster and as a zone */
static char test_ff_zone_class(void *o, int k) {
    (void)o;
    return (k == 0x33 && test_ff_zone_33) || (test_ff_zone_cluster && (k == 0xf || k == 0x6d));
}
static __declspec(align(16)) unsigned char test_ff_view2[0x100];
static void *test_ff_view2_vt[0x11e8 / 8 + 1];
static float test_ff_at2[3];
static char test_ff_view2_class(void *o, int k) {
    (void)o;
    (void)k;
    return 0;
}
static char test_ff_cell_on(void *o, int32_t attention, int zero) {
    assert((o == test_ff_cell[0] || o == test_ff_cell[1]) && attention == 5 && !zero);
    return (char)test_ff_cell_active;
}
static float test_ff_value(void *f) {
    return f == test_ff_fields[0] ? 6000.0f : 10.0f;
}
static char test_ff_active(void *f) {
    return (char)test_ff_field_on[f == test_ff_fields[0] ? 0 : 1];
}
static void **test_ff_field_variants(void *f) {
    (void)f;
    return test_ff_variants;
}
static void test_ff_note(void *tree, void *key, void *record) {
    assert(test_ff_rows < 16);
    test_ff_row[test_ff_rows].tree = tree;
    test_ff_row[test_ff_rows].key = key;
    memcpy(&test_ff_row[test_ff_rows].x, record, 4);
    ++test_ff_rows;
}
static void test_ff_position(void *record, float *out, void *zone, void *cell, unsigned char late) {
    assert((zone == test_ff_zone || (test_ff_zone_cluster && zone == cell)) &&
           (cell == test_ff_cell[0] || cell == test_ff_cell[1]) && !late);
    memcpy(out, record, 12);
    memcpy(&test_ff_word, test_ff_tls + 0x318, 8);
}
static void *test_ff_emplace(void *tree, void *out, void *hint, void **key, void *record) {
    assert(out && !hint);
    ++test_ff_emplaced;
    test_ff_note(tree, *key, record);
    return out;
}
static void *test_ff_node(void *tree) {
    (void)tree;
    ++test_ff_nodes_made;
    return test_ff_new_node;
}
static void test_ff_construct(void *at, void **key, void *record) {
    assert(at == test_ff_new_node + 0x20);
    test_ff_note(*(void **)test_ff_new_node, *key, record);
}
static void test_ff_release(void *node, size_t size) {
    assert(size == 0xa0);
    ++test_ff_released;
    free(node);
}
static void test_ff_refresh(void *entry) {
    assert((entry == test_ff_entry[0] || entry == test_ff_entry[1]) &&
           ((CRITICAL_SECTION *)((unsigned char *)entry + 0x8f0))->RecursionCount > 0);
    ++test_ff_refreshes;
}
static void *test_ff_area(void *sector, float *pos, void *wares, char a, char b, char c, char d, unsigned e,
                          float *factor) {
    assert(sector == test_ff_zone && wares == test_ff_view && a == 1 && b == 2 && c == 3 && d == 4 &&
           e == 5 && factor == test_ff_at);
    (void)pos;
    memcpy(&test_ff_area_word, test_ff_tls + 0x318, 8);
    return test_ff_cell[0];
}
static void test_ff_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    double now;
    memcpy(&now, test_ff_tls + 0x300, 8);
    assert((self == test_ff_view || self == test_ff_view2) &&
           (ancestor == test_ff_zone ||
            (test_ff_zone_cluster && (ancestor == test_ff_cell[0] || ancestor == test_ff_cell[1]))) &&
           time == now && !flag);
    memcpy(out, self == test_ff_view2 ? test_ff_at2 : test_ff_at, 12);
}
static unsigned char *test_ff_add(unsigned k, float x, unsigned char flag) {
    unsigned char *n = calloc(1, 0xa0), *head = test_ff_lists[k], *prev = *(unsigned char **)(head + 8);
    assert(n);
    const float v[3] = {x, 0, 0};
    memcpy(n + 0x10, v, 12);
    n[0x90] = flag;
    *(unsigned char **)n = head;
    *(unsigned char **)(n + 8) = prev;
    *(unsigned char **)prev = n;
    *(unsigned char **)(head + 8) = n;
    ++*(uint64_t *)(test_ff_tree[k] + 0x30);
    return n;
}
static unsigned test_ff_left(unsigned k, float out[8]) {
    unsigned n = 0;
    unsigned char *head = test_ff_lists[k];
    for (unsigned char *p = *(unsigned char **)head; p != head; p = *(unsigned char **)p) {
        assert(n < 8);
        memcpy(&out[n++], p + 0x10, 4);
    }
    assert(n == *(uint64_t *)(test_ff_tree[k] + 0x30));
    return n;
}
/* What Field::vfunc10 does with the pending tree in the next Region::Move. */
static void test_ff_consume(void) {
    for (unsigned k = 0; k < 2; k++) {
        *(void **)(test_ff_fields[k] + 0x58) = NULL;
        *(void **)(test_ff_fields[k] + 0x70) = NULL;
        *(uint64_t *)(test_ff_fields[k] + 0x78) = 0;
    }
}
static uint64_t test_ff_yield_word;
static float test_ff_yield_float(void *state, float range) {
    uint64_t w = 0;
    memcpy(&w, state, 8);
    test_ff_yield_word = w;
    w += 1;
    memcpy(state, &w, 8);
    return ((float)(uint32_t)test_ff_yield_word / 4294967296.0f) * range;
}
static unsigned char test_ff_obj_a[0x40], test_ff_obj_b[0x40];
static void test_ff_area_transform(void *obj, float *out, void *sector, unsigned char late) {
    (void)sector;
    (void)late;
    if (obj == test_ff_obj_a) {
        out[0] = 11.0f;
        out[1] = 22.0f;
        out[2] = 33.0f;
    } else {
        out[0] = 44.0f;
        out[1] = 55.0f;
        out[2] = 66.0f;
    }
}
static int test_ff_activate_order;
static float test_ff_activate_out[4];
static uint64_t test_ff_activate_words[4];
static void test_ff_area_activate_cb(void *field, void *area, void *list_ptr, void *cell, void *aabb) {
    (void)field;
    (void)list_ptr;
    (void)cell;
    (void)aabb;
    /* Simulate 2 unspawned records and 2 live objects visited in either forward or reversed heap order. */
    unsigned char rec0[0x30] = {0}, rec1[0x30] = {0};
    const float r0[3] = {1.5f, -2.5f, 3.5f}, r1[3] = {7.5f, 8.5f, -9.5f};
    memcpy(rec0 + 0x10, r0, 12);
    memcpy(rec1 + 0x10, r1, 12);
    unsigned char obj0[0x20] = {0}, obj1[0x20] = {0};
    void *pa = test_ff_obj_a, *pb = test_ff_obj_b;
    memcpy(obj0 + 0x10, &pa, 8);
    memcpy(obj1 + 0x10, &pb, 8);
    uint64_t tls_word = test_ff_activate_order ? 0xaaaa1111ULL : 0xbbbb2222ULL;
    memcpy(test_ff_tls + 0x318, &tls_word, 8);
    if (!test_ff_activate_order) {
        test_ff_activate_out[0] = rc_area_rec_prob(test_ff_tls + 0x318, 1.0f, rec0, area);
        test_ff_activate_words[0] = test_ff_yield_word;
        test_ff_activate_out[1] = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_words[1] = test_ff_yield_word;
        (void)rc_area_rec_prob(test_ff_tls + 0x318, 1.0f, rec1, area);
        (void)rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_out[2] = rc_area_obj_prob(test_ff_tls + 0x318, 1.0f, obj0, area);
        test_ff_activate_words[2] = test_ff_yield_word;
        test_ff_activate_out[3] = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_words[3] = test_ff_yield_word;
        (void)rc_area_obj_prob(test_ff_tls + 0x318, 1.0f, obj1, area);
        (void)rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
    } else {
        (void)rc_area_rec_prob(test_ff_tls + 0x318, 1.0f, rec1, area);
        (void)rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_out[0] = rc_area_rec_prob(test_ff_tls + 0x318, 1.0f, rec0, area);
        test_ff_activate_words[0] = test_ff_yield_word;
        test_ff_activate_out[1] = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_words[1] = test_ff_yield_word;
        (void)rc_area_obj_prob(test_ff_tls + 0x318, 1.0f, obj1, area);
        (void)rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_out[2] = rc_area_obj_prob(test_ff_tls + 0x318, 1.0f, obj0, area);
        test_ff_activate_words[2] = test_ff_yield_word;
        test_ff_activate_out[3] = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        test_ff_activate_words[3] = test_ff_yield_word;
    }
    /* Deliberately dirty TLS+0x318 inside 0xedd610 so we verify rc_area_activate_tls restores it. */
    uint64_t dirty = 0xdeadbeefcafebabeULL;
    memcpy(test_ff_tls + 0x318, &dirty, 8);
}
static void test_rc_field_fill(void) {
    static const rc_fill_calls_t calls = {test_ff_position, test_ff_emplace, test_ff_node, test_ff_construct,
                                          test_ff_release,  test_ff_refresh, test_ff_area};
    static float radii[10] = {5000, 0, 0, 1000, 0, 0, 0, 0, 3000, 0};
    static void *pair[2];
    pair[0] = radii;
    pair[1] = radii + 10;
    void *const saved_manager = *(void **)(X4P(RC_FILL_MANAGER)), *const saved_radii =
                                                                          *(void **)(X4P(RC_FILL_RADII));
    *(void **)(X4P(RC_FILL_MANAGER)) = test_ff_manager;
    *(void **)(X4P(RC_FILL_RADII)) = pair;
    rc_fill_test = &calls;
    rc_gtr_native = test_ff_gtr;
    test_ff_zone_vt[0x11e8 / 8] = (void *)test_ff_zone_class;
    *(void **)test_ff_zone = test_ff_zone_vt;
    test_ff_cell_vt[0x1580 / 8] = (void *)test_ff_cell_on;
    test_ff_field_vt[0x20 / 8] = (void *)test_ff_value;
    test_ff_field_vt[0xd8 / 8] = (void *)test_ff_active;
    test_ff_field_vt[0xe8 / 8] = (void *)test_ff_field_variants;
    static void *entries[2];
    entries[0] = test_ff_entry[0];
    entries[1] = test_ff_entry[1];
    unsigned char *const store = test_ff_manager + 0x60;
    *(void ***)(store + 0x40) = entries;
    *(void ***)(store + 0x48) = entries + 2;
    InitializeCriticalSection((CRITICAL_SECTION *)(store + 0x68));
    for (unsigned k = 0; k < 2; k++) {
        *(void **)test_ff_cell[k] = test_ff_cell_vt;
        *(int32_t *)(test_ff_cell[k] + 0x1ec) = 5;
        InitializeCriticalSection((CRITICAL_SECTION *)(test_ff_entry[k] + 0x8f0));
        *(void **)(test_ff_entry[k] + 0x8e0) = test_ff_cell[k];
        *(void **)test_ff_fields[k] = test_ff_field_vt;
        InitializeCriticalSection((CRITICAL_SECTION *)(test_ff_fields[k] + 0x20));
        test_ff_field_on[k] = 1;
    }
    /* Cell 0's tree: fields[1] the root, fields[0] its left child. Cell 1's: fields[0] alone. */
    unsigned char *const header0 = test_ff_entry[0] + 0x10, *const header1 = test_ff_entry[1] + 0x10;
    *(void **)(header0 + 8) = test_ff_tree[1];
    *(void **)(test_ff_entry[0] + 0x30) = test_ff_tree[0];
    *(void **)test_ff_tree[1] = header0;
    *(void **)(test_ff_tree[1] + 8) = test_ff_tree[0];
    *(void **)test_ff_tree[0] = test_ff_tree[1];
    *(void **)(test_ff_tree[0] + 0x20) = test_ff_fields[0];
    *(void **)(test_ff_tree[1] + 0x20) = test_ff_fields[1];
    *(void **)(header1 + 8) = test_ff_tree[2];
    *(void **)(test_ff_entry[1] + 0x30) = test_ff_tree[2];
    *(void **)test_ff_tree[2] = header1;
    *(void **)(test_ff_tree[2] + 0x20) = test_ff_fields[0];
    for (unsigned k = 0; k < 3; k++) {
        *(void **)(test_ff_tree[k] + 0x28) = test_ff_lists[k];
        *(void **)test_ff_lists[k] = test_ff_lists[k];
        *(void **)(test_ff_lists[k] + 8) = test_ff_lists[k];
    }
    assert(rc_fill_next(test_ff_tree[0]) == test_ff_tree[1] && rc_fill_next(test_ff_tree[1]) == header0 &&
           rc_fill_next(test_ff_tree[2]) == header1);
    /* Cell 0, field 0 (radius 1000): in range, out of range, in range but consumed. Field 1 (radius 3000). Cell 1, field 0: in range. */
    test_ff_add(0, 500, 0);
    test_ff_add(0, 1500, 0);
    test_ff_add(0, 900, 1);
    test_ff_add(1, 2000, 0);
    test_ff_add(1, 2500, 0);
    test_ff_add(1, 3500, 0);
    test_ff_add(2, 700, 0);
    test_ff_cell_active = 1;
    test_ff_variants[0] = NULL;
    test_ff_variants[1] = (void *)8;
    *(int32_t *)(test_ff_zone + 0x1ec) = 8;
    void *const saved_zone = rc_view_zone, *const saved_sector = rc_view_sector;
    rc_view_zone = test_ff_zone;
    rc_view_sector = test_ff_zone;
    const double now = 12.5;
    memcpy(test_ff_tls + 0x300, &now, 8);
    const uint64_t before = 0x1234;
    memcpy(test_ff_tls + 0x318, &before, 8);
    rc_fill_frames = rc_fill_cells = rc_fill_nodes = rc_fill_spawned = 0;
    /* A class-0x33 zone or a zone below attention 8: the refreshes only. No zone, no thread block, no manager: nothing. */
    test_ff_zone_33 = 1;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 2);
    test_ff_zone_33 = 0;
    *(int32_t *)(test_ff_zone + 0x1ec) = 7;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 4);
    *(int32_t *)(test_ff_zone + 0x1ec) = 8;
    rc_view_zone = NULL;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 4);
    rc_view_zone = test_ff_zone;
    assert(rc_fill_frame_tls(test_ff_view, 7, NULL) && test_ff_refreshes == 4);
    *(void **)(X4P(RC_FILL_MANAGER)) = NULL;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 4);
    *(void **)(X4P(RC_FILL_MANAGER)) = test_ff_manager;
    assert(rc_fill_frames == 2 && !test_ff_rows);
    /* A flagged or missing zone is left alone; an inactive one gets its refresh only; so does a field off or without variants. */
    *(uint32_t *)(test_ff_cell[0] + 0x1e4) = 0x20000;
    *(void **)(test_ff_entry[1] + 0x8e0) = NULL;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 4 && !test_ff_rows);
    *(uint32_t *)(test_ff_cell[0] + 0x1e4) = 0;
    *(void **)(test_ff_entry[1] + 0x8e0) = test_ff_cell[1];
    test_ff_cell_active = 0;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && test_ff_refreshes == 6 && !test_ff_rows);
    test_ff_cell_active = 1;
    test_ff_field_on[0] = test_ff_field_on[1] = 0;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && !test_ff_rows);
    test_ff_field_on[0] = test_ff_field_on[1] = 1;
    test_ff_variants[1] = NULL;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls) && !test_ff_rows);
    test_ff_variants[1] = (void *)8;
    assert(!rc_fill_nodes && !rc_fill_spawned);
    /* The fill: each list's order, the key the cell's zone; the first insert makes the root, the next emplaces. Cell 1 waits: its field's tree holds cell 0's. */
    test_ff_refreshes = 0;
    rc_fill_frames = rc_fill_cells = 0;
    test_ff_word = 0;
    assert(rc_fill_frame_tls(test_ff_view, 7, test_ff_tls));
    assert(test_ff_refreshes == 2 && test_ff_rows == 3 && test_ff_nodes_made == 2 && test_ff_emplaced == 1 &&
           test_ff_released == 3);
    assert(test_ff_row[0].x == 500 && test_ff_row[1].x == 2000 && test_ff_row[2].x == 2500);
    assert(test_ff_row[0].tree == test_ff_fields[0] + 0x50 &&
           test_ff_row[1].tree == test_ff_fields[1] + 0x50 &&
           test_ff_row[2].tree == test_ff_fields[1] + 0x50);
    assert(test_ff_row[0].key == test_ff_cell[0] && test_ff_row[1].key == test_ff_cell[0] &&
           test_ff_row[2].key == test_ff_cell[0]);
    for (unsigned k = 0; k < 2; k++) {
        assert(*(void **)(test_ff_fields[k] + 0x58) == test_ff_new_node &&
               *(void **)(test_ff_fields[k] + 0x70) == test_ff_new_node &&
               *(uint64_t *)(test_ff_fields[k] + 0x78) == 1);
    }
    assert(*(void **)test_ff_new_node == test_ff_fields[1] + 0x50 &&
           *(uint32_t *)(test_ff_new_node + 0x18) == 1);
    float left[8];
    assert(test_ff_left(0, left) == 2 && left[0] == 1500 && left[1] == 900);
    assert(test_ff_left(1, left) == 1 && left[0] == 3500);
    assert(test_ff_left(2, left) == 1 && left[0] == 700);
    /* The word is the tick's while the fill runs and the caller's after. */
    uint64_t after;
    memcpy(&after, test_ff_tls + 0x318, 8);
    assert(after == before && test_ff_word == lockstep_seed(RC_FILL_DOMAIN, 7, 0, 0, 0, 0));
    assert(rc_fill_frames == 1 && rc_fill_cells == 2 && rc_fill_nodes == 5 && rc_fill_spawned == 3);
    /* Both trees still pending: the next frame touches no list. Consumed: cell 1's node goes, keyed by its own zone. */
    assert(rc_fill_frame_tls(test_ff_view, 8, test_ff_tls) && test_ff_rows == 3 && rc_fill_nodes == 5);
    test_ff_consume();
    assert(rc_fill_frame_tls(test_ff_view, 9, test_ff_tls) && test_ff_rows == 4 && test_ff_row[3].x == 700 &&
           test_ff_row[3].key == test_ff_cell[1] && rc_fill_nodes == 8);
    assert(!test_ff_left(2, left));
    /* The view moves: the nodes now in range go, the consumed one stays. */
    test_ff_consume();
    test_ff_at[0] = 1500;
    assert(rc_fill_frame_tls(test_ff_view, 10, test_ff_tls) && test_ff_rows == 6 &&
           test_ff_row[4].x == 1500 && test_ff_row[5].x == 3500 && test_ff_released == 6 &&
           rc_fill_nodes == 10);
    assert(test_ff_left(0, left) == 1 && left[0] == 900 && !test_ff_left(1, left));
    test_ff_at[0] = 0;
    /* 'views' (2 Dec): view point 2 in view point 1's cluster, its zone taking field objects, 8 km off: the nodes within the
     * radius of either go, in each list's order; 'view' takes view point 1's only; a view point elsewhere or in a highway none. */
    {
        test_ff_consume();
        test_ff_view2_vt[0x11e8 / 8] = (void *)test_ff_view2_class;
        *(void **)test_ff_view2 = test_ff_view2_vt;
        void *const z = test_ff_zone;
        memcpy(test_ff_view2 + 0x70, &z, 8);
        *(uint64_t *)(test_ff_view2 + 8) = 0x5cb02;
        /* the frames 'views' walks: view point 1 and the cells as children of the zone (here also the cluster), classless */
        *(void **)test_ff_view = test_ff_view2_vt;
        memcpy(test_ff_view + 0x70, &z, 8);
        test_ff_cell_vt[0x11e8 / 8] = (void *)test_ff_view2_class;
        for (unsigned k = 0; k < 2; k++) {
            memcpy(test_ff_cell[k] + 0x70, &z, 8);
        }
        void *const saved_points[2] = {x4_component_pointer(view_points[0]),
                                       x4_component_pointer(view_points[1])};
        const uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
        const unsigned saved_count = view_count, saved_latched = view_latched;
        view_points[0] = x4_component_from_pointer(test_ff_view);
        view_points[1] = x4_component_from_pointer(test_ff_view2);
        view_ids[1] = 0x5cb02;
        view_count = 2;
        view_latched = 1;
        test_ff_zone_cluster = 1;
        test_ff_at2[0] = 8000;
        test_ff_at2[1] = test_ff_at2[2] = 0;
        const int rows0 = test_ff_rows;
        const LONG64 counts[4] = {rc_fill_frames, rc_fill_cells, rc_fill_nodes, rc_fill_spawned};
        test_ff_add(0, 8200, 0);
        test_ff_add(0, 9500, 0);
        test_ff_add(0, 300, 0); /* field 0, radius 1000: vp2's, out of both, vp1's */
        rc_fill_views = 0;
        assert(rc_fill_frame_tls(test_ff_view, 12, test_ff_tls) && test_ff_rows == rows0 + 1 &&
               test_ff_row[rows0].x == 300 && rc_fill_points == 1);
        test_ff_consume();
        rc_fill_views = 1;
        assert(rc_fill_frame_tls(test_ff_view, 13, test_ff_tls) && test_ff_rows == rows0 + 2 &&
               test_ff_row[rows0 + 1].x == 8200 && rc_fill_points == 2);
        float rest[8];
        assert(test_ff_left(0, rest) == 2 && rest[0] == 900 && rest[1] == 9500);
        /* View point 1's zone below attention 8 (every view point here shares it): nobody takes nodes. */
        test_ff_consume();
        test_ff_add(0, 8100, 0);
        *(int32_t *)(test_ff_zone + 0x1ec) = 7;
        assert(rc_fill_frame_tls(test_ff_view, 14, test_ff_tls) && test_ff_rows == rows0 + 2 &&
               rc_fill_points == 0);
        *(int32_t *)(test_ff_zone + 0x1ec) = 8;
        /* View point 2 outside view point 1's cluster, or gone (another ID): view point 1 alone. */
        unsigned char other_cluster[0x100];
        memset(other_cluster, 0, sizeof(other_cluster));
        *(void **)other_cluster = test_ff_view2_vt;
        void *const oc = other_cluster;
        memcpy(test_ff_view2 + 0x70, &oc, 8);
        assert(rc_fill_frame_tls(test_ff_view, 15, test_ff_tls) && test_ff_rows == rows0 + 2 &&
               rc_fill_points == 1);
        memcpy(test_ff_view2 + 0x70, &z, 8);
        view_ids[1] = 0x5cb03;
        assert(rc_fill_frame_tls(test_ff_view, 16, test_ff_tls) && test_ff_rows == rows0 + 2 &&
               rc_fill_points == 1);
        view_ids[1] = 0x5cb02;
        assert(rc_fill_frame_tls(test_ff_view, 17, test_ff_tls) && test_ff_rows == rows0 + 3 &&
               test_ff_row[rows0 + 2].x == 8100 && rc_fill_points == 2);
        test_ff_consume();
        rc_fill_views = 0;
        test_ff_zone_cluster = 0;
        rc_fill_frames = counts[0];
        rc_fill_cells = counts[1];
        rc_fill_nodes = counts[2];
        rc_fill_spawned = counts[3];
        memset(test_ff_view, 0, 16);
        memset(test_ff_view + 0x70, 0, 8);
        test_ff_cell_vt[0x11e8 / 8] = NULL;
        for (unsigned k = 0; k < 2; k++) {
            memset(test_ff_cell[k] + 0x70, 0, 8);
        }
        view_points[0] = x4_component_from_pointer(saved_points[0]);
        view_points[1] = x4_component_from_pointer(saved_points[1]);
        view_ids[0] = saved_ids[0];
        view_ids[1] = saved_ids[1];
        view_count = saved_count;
        view_latched = saved_latched;
    }
    /* More entries than the copy holds: no pass at all, the caller stops the gate. */
    static void *many[RC_FILL_ENTRIES + 1];
    *(void ***)(store + 0x40) = many;
    *(void ***)(store + 0x48) = many + RC_FILL_ENTRIES + 1;
    const LONG64 frames = rc_fill_frames;
    assert(!rc_fill_frame_tls(test_ff_view, 11, test_ff_tls) && rc_fill_frames == frames);
    *(void ***)(store + 0x40) = entries;
    *(void ***)(store + 0x48) = entries + 2;
    /* A node's resource area: the word from its position alone, the caller's after, no thread block: the native call. */
    float pos[3] = {1.0f, 2.0f, 3.0f}, other[3] = {1.0f, 2.0f, 4.0f};
    uint32_t bits[3];
    memcpy(bits, pos, 12);
    uint64_t other_word = 0x77;
    memcpy(test_ff_tls + 0x318, &other_word, 8);
    assert(rc_fill_area_tls(test_ff_tls, test_ff_zone, pos, test_ff_view, 1, 2, 3, 4, 5, test_ff_at) ==
           test_ff_cell[0]);
    const uint64_t first_word = test_ff_area_word;
    assert(first_word ==
           lockstep_seed(RC_FILL_AREA_DOMAIN, ((uint64_t)bits[0] << 32) | bits[1], bits[2], 0, 0, 0));
    memcpy(&after, test_ff_tls + 0x318, 8);
    assert(after == other_word);
    other_word = 0x88;
    memcpy(test_ff_tls + 0x318, &other_word, 8);
    rc_fill_area_tls(test_ff_tls, test_ff_zone, pos, test_ff_view, 1, 2, 3, 4, 5, test_ff_at);
    assert(test_ff_area_word == first_word);
    rc_fill_area_tls(test_ff_tls, test_ff_zone, other, test_ff_view, 1, 2, 3, 4, 5, test_ff_at);
    assert(test_ff_area_word != first_word);
    memcpy(&after, test_ff_tls + 0x318, 8);
    assert(after == other_word);
    test_ff_area_word = 0;
    assert(rc_fill_area_tls(NULL, test_ff_zone, pos, test_ff_view, 1, 2, 3, 4, 5, test_ff_at) ==
                   test_ff_cell[0] &&
           test_ff_area_word == other_word);
    /* Bug A (0xee6da1 -> 0xedfa93): rc_fill_area_tls arms a position-keyed yield seed consumed once by
     * rc_fill_yield_float without mutating TLS+0x318; NULL tls or render refresh clears the armed flag. */
    {
        rc_yield_float_native = test_ff_yield_float;
        uint64_t caller_word = 0x1122334455667788ULL;
        memcpy(test_ff_tls + 0x318, &caller_word, 8);
        assert(rc_fill_area_tls(test_ff_tls, test_ff_zone, pos, test_ff_view, 1, 2, 3, 4, 5, test_ff_at) ==
               test_ff_cell[0]);
        const float y1 = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        const uint64_t expected_yword =
                lockstep_seed(RC_FILL_YIELD_DOMAIN, ((uint64_t)bits[0] << 32) | bits[1], bits[2], 0, 0, 0);
        assert(test_ff_yield_word == expected_yword);
        memcpy(&after, test_ff_tls + 0x318, 8);
        assert(after == caller_word);
        /* A second un-armed call falls through to caller_word and advances it. */
        (void)rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        assert(test_ff_yield_word == caller_word);
        memcpy(&after, test_ff_tls + 0x318, 8);
        assert(after == caller_word + 1);
        /* Different incoming TLS+0x318 still yields bit-identical result for the same pos. */
        uint64_t diff_word = 0x9988776655443322ULL;
        memcpy(test_ff_tls + 0x318, &diff_word, 8);
        assert(rc_fill_area_tls(test_ff_tls, test_ff_zone, pos, test_ff_view, 1, 2, 3, 4, 5, test_ff_at) ==
               test_ff_cell[0]);
        const float y2 = rc_fill_yield_float(test_ff_tls + 0x318, 0.5f);
        assert(memcmp(&y1, &y2, 4) == 0 && test_ff_yield_word == expected_yword);
        memcpy(&after, test_ff_tls + 0x318, 8);
        assert(after == diff_word);
        /* Bug B (0xeef06b -> 0xedd610 -> 0xedd6a0 / 0xedd8a8 / 0xedfa93): order-independent across records
         * and live objects, domain-separated between prob and yield, and restores TLS+0x318 on exit. */
        rc_area_activate_native = test_ff_area_activate_cb;
        rc_area_transform_native = test_ff_area_transform;
        unsigned char area[0x90] = {0}, aabb[0x30] = {0};
        void *fake_sector = test_ff_zone;
        const float area_pos[3] = {100.0f, -200.0f, 300.0f}, cell_pos[3] = {500.0f, 600.0f, 700.0f};
        memcpy(area + 0x38, &fake_sector, 8);
        memcpy(area + 0x40, area_pos, 12);
        memcpy(aabb + 0x10, cell_pos, 12);
        const uint64_t saved_issued = stats.issued;
        stats.issued = 118800;
        const uint64_t saved_tls_before = 0xabcdef0123456789ULL;
        memcpy(test_ff_tls + 0x318, &saved_tls_before, 8);
        test_ff_activate_order = 0;
        rc_area_activate_tls(test_ff_tls, test_ff_fields[0], area, test_ff_tree[0], test_ff_cell[0], aabb);
        memcpy(&after, test_ff_tls + 0x318, 8);
        assert(after == saved_tls_before);
        float fwd_out[4];
        uint64_t fwd_words[4];
        memcpy(fwd_out, test_ff_activate_out, sizeof(fwd_out));
        memcpy(fwd_words, test_ff_activate_words, sizeof(fwd_words));
        assert(fwd_words[0] != fwd_words[1] && fwd_words[2] != fwd_words[3] && fwd_words[0] != fwd_words[2]);
        test_ff_activate_order = 1;
        rc_area_activate_tls(test_ff_tls, test_ff_fields[0], area, test_ff_tree[0], test_ff_cell[0], aabb);
        memcpy(&after, test_ff_tls + 0x318, 8);
        assert(after == saved_tls_before);
        assert(memcmp(fwd_out, test_ff_activate_out, sizeof(fwd_out)) == 0);
        assert(memcmp(fwd_words, test_ff_activate_words, sizeof(fwd_words)) == 0);
        stats.issued = saved_issued;
        rc_area_activate_native = NULL;
        rc_area_transform_native = NULL;
        rc_yield_float_native = NULL;
    }
    /* The render pass's refresh: nothing while the fill runs, the native one in 'block'. */
    test_ff_refreshes = 0;
    rc_fill_view = 1;
    rc_fill_render_refresh(test_ff_entry[0]);
    assert(!test_ff_refreshes);
    rc_fill_view = 0;
    EnterCriticalSection((CRITICAL_SECTION *)(test_ff_entry[0] + 0x8f0));
    rc_fill_render_refresh(test_ff_entry[0]);
    LeaveCriticalSection((CRITICAL_SECTION *)(test_ff_entry[0] + 0x8f0));
    assert(test_ff_refreshes == 1);
    /* Status: the mode and the counters. */
    char status[3072];
    const unsigned saved_armed = rc_armed_groups;
    /* Records clearly out of reach, by their place now: position + drift * age against every point, a margin kept. */
    {
        unsigned char record[0x80] = {0};
        const float pos[3] = {1000, 0, 0}, drift[3] = {10, 0, 0};
        const double placed = 5;
        memcpy(record, pos, 12);
        memcpy(record + 0x40, drift, 12);
        memcpy(record + 0x60, &placed, 8);
        const float one[1][3] = {{0, 0, 0}}, two[2][3] = {{0, 0, 0}, {1500, 0, 0}};
        assert(rc_fill_far(record, 5.0, one, 1, 900.0f * 900.0f) &&
               !rc_fill_far(record, 5.0, one, 1, 1000.0f * 1000.0f) &&
               !rc_fill_far(record, 5.0, one, 1, 999.9f * 999.9f));
        /* The margin itself: 1e6 lies above 990000 * 1.002 + 1 and below 998500 * 1.002 + 1. */
        assert(rc_fill_far(record, 5.0, one, 1, 990000.0f) && !rc_fill_far(record, 5.0, one, 1, 998500.0f));
        assert(rc_fill_far(record, 25.0, one, 1, 1100.0f * 1100.0f) &&
               !rc_fill_far(record, 25.0, one, 1, 1200.0f * 1200.0f)); /* drifted to 1200 */
        assert(!rc_fill_far(record, 25.0, two, 2, 400.0f * 400.0f) &&
               rc_fill_far(record, 25.0, two, 2, 250.0f * 250.0f) &&
               !rc_fill_far(record, 25.0, two, 0, 1.0f));
        const float nan = (float)(0.0 / (placed - 5.0));
        memcpy(record, &nan, 4);
        assert(!rc_fill_far(record, 5.0, one, 1, 1.0f));
        assert(!rc_fill_far_bad && !rc_fill_far_off);
    }
    rc_armed_groups = 1u << RC_FIELD_FILL;
    rc_fill_view = 1;
    assert(rc_status(status, sizeof(status)) > 0 &&
           strstr(status, " field_fill=view,frames:4,cells:8,nodes:10,spawned:6,far_bad:0 "));
    rc_fill_view = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " field_fill=block,frames:4,"));
    rc_armed_groups = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " field_fill=off "));
    rc_armed_groups = saved_armed;
    /* The native functions behind the seam when no test replaces them. */
    rc_fill_test = NULL;
    const rc_fill_calls_t native = rc_fill_calls();
    assert((void *)native.position == X4P(0xee5b30u) && (void *)native.emplace == X4P(0xf33dd0u) &&
           (void *)native.node == X4P(0x6976e0u) && (void *)native.construct == X4P(0xf35460u) &&
           (void *)native.release == X4P(0x174f310u) && (void *)native.refresh == X4P(0xee6a80u) &&
           (void *)native.area == X4P(0x78a690u));
    /* Cleanup. */
    for (unsigned k = 0; k < 3; k++) {
        unsigned char *head = test_ff_lists[k];
        for (unsigned char *p = *(unsigned char **)head, *next; p != head; p = next) {
            next = *(unsigned char **)p;
            free(p);
        }
    }
    for (unsigned k = 0; k < 2; k++) {
        DeleteCriticalSection((CRITICAL_SECTION *)(test_ff_fields[k] + 0x20));
        DeleteCriticalSection((CRITICAL_SECTION *)(test_ff_entry[k] + 0x8f0));
    }
    DeleteCriticalSection((CRITICAL_SECTION *)(store + 0x68));
    rc_gtr_native = NULL;
    rc_view_zone = saved_zone;
    rc_view_sector = saved_sector;
    *(void **)(X4P(RC_FILL_MANAGER)) = saved_manager;
    *(void **)(X4P(RC_FILL_RADII)) = saved_radii;
    rc_fill_frames = rc_fill_cells = rc_fill_nodes = rc_fill_spawned = 0;
    puts("field fill zone guards, cell and field guards, one cell per field, tree walk and insert, node release, keyed words, render refresh, overflow and status verified");
}
/* traffic_rows: rows for queue growth inside and outside Zone::Move, the render pass's late and early queue, the thunk. */
static int test_tq_sims, test_tq_checks, test_tq_lates;
static unsigned char *test_tq_grow;
static char test_tq_member_says = 1;
static unsigned test_tq_arrive_calls;
static void test_tq_arrive(void *ship, float *out, double time, void *space, unsigned char flag) {
    (void)ship;
    (void)time;
    (void)space;
    (void)flag;
    ++test_tq_arrive_calls;
    out[0] = 4.0f;
    out[1] = 5.0f;
    out[2] = 6.0f;
}
static void test_tq_sim(void *network, void *zone) {
    (void)network;
    (void)zone;
    ++test_tq_sims;
    if (test_tq_grow) {
        ++*(uint64_t *)(test_tq_grow + 0x2b8);
    }
}
static char test_tq_check(void *network) {
    (void)network;
    ++test_tq_checks;
    return 1;
}
static void **test_tq_late(void *tree, void **out, void *record) {
    (void)tree;
    ++test_tq_lates;
    *out = record;
    return out;
}
static char test_tq_member(void *member) {
    (void)member;
    return test_tq_member_says;
}
/* region 'sim' and field_fill 'views' in Field::vfunc10 (2 Dec). World: vp in zone in sector in cluster (live +0x70), the
 * published bank 0 still holding vp in an old zone of an old sector of an old cluster (a client that did not draw there);
 * vp2 in zone2 of the same sector, an object in zone2; a highway zone. */
static __declspec(align(16)) unsigned char test_rs_vp[0x200], test_rs_vp2[0x200], test_rs_zone[0x200],
        test_rs_zone2[0x200], test_rs_highway[0x200], test_rs_sector[0x200], test_rs_cluster[0x200],
        test_rs_old_zone[0x200], test_rs_old_sector[0x200], test_rs_old_cluster[0x200], test_rs_object[0x200],
        test_rs_field[0x100];
static void *test_rs_vtable[0x11e8 / 8 + 1], *test_rs_field_vt[0x20 / 8 + 1];
static char test_rs_class(void *o, int k) {
    if (k == 0x58) {
        return o == test_rs_sector || o == test_rs_old_sector;
    }
    if (k == 0xf) {
        return o == test_rs_cluster || o == test_rs_old_cluster;
    }
    if (k == 0x6d) {
        return o == test_rs_zone || o == test_rs_zone2 || o == test_rs_old_zone || o == test_rs_highway;
    }
    if (k == 0x33) {
        return o == test_rs_highway;
    }
    return 0;
}
static float test_rs_value(void *f) {
    (void)f;
    return 6000.0f;
} /* the first radius row: 1000 m */
static unsigned test_rs_native[3];
static void **test_rs_cached(void *object, void **out, unsigned char self, int klass) {
    unsigned char *p = rc_cached_ancestor(object, klass, self);
    if (p) {
        rc_addref(p);
    }
    *out = p;
    return out;
}
static void **test_rs_native_sector(void *object, void **out, unsigned char self) {
    ++test_rs_native[0];
    return test_rs_cached(object, out, self, 0x58);
}
static void **test_rs_native_cluster(void *object, void **out, unsigned char self) {
    ++test_rs_native[1];
    return test_rs_cached(object, out, self, 0xf);
}
static float test_rs_cached_pos[4] = {100, 0, 0, 0};
static float *test_rs_native_position(void *unused, float *out, void *cluster) {
    (void)unused;
    (void)cluster;
    ++test_rs_native[2];
    memcpy(out, test_rs_cached_pos, 16);
    return out;
}
static float test_rs_cached_distance = 1.0e6f;
static float test_rs_native_distance(void *object, float *point, void *space, uint32_t flag, uint64_t e,
                                     float f) {
    (void)object;
    (void)point;
    (void)space;
    (void)flag;
    (void)e;
    (void)f;
    ++test_rs_native[2];
    return test_rs_cached_distance;
}
/* Translations only: vp (5,6,7) and vp2 (5000,0,0) in the cluster; the object (5500,0,0) in the cluster, (9000,0,0) in any zone. */
static void test_rs_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)flag;
    float t[3] = {0, 0, 0};
    if (ancestor == test_rs_cluster) {
        if (self == test_rs_vp) {
            t[0] = 5;
            t[1] = 6;
            t[2] = 7;
        } else if (self == test_rs_vp2) {
            t[0] = 5000;
        } else if (self == test_rs_object) {
            t[0] = 5500;
        }
    } else if (self == test_rs_object) {
        t[0] = 9000;
    }
    out[0] += t[0];
    out[1] += t[1];
    out[2] += t[2];
}
static void *test_rs_offset(void *camera, float *out, double time, void *zone) {
    (void)camera;
    (void)time;
    (void)zone;
    out[0] = 1;
    out[1] = 2;
    out[2] = 3;
    out[3] = 0;
    return out;
}
/* effect_views' entry driven as X4's site drives it (rbx = the sector, r9d 1, the 5th argument 0, the 6th 0.0f); rbx after
 * it into *out. */
__asm__(".text\n.p2align 4\n.def test_rc_ev_drive; .scl 3; .type 32; .endef\n"
        ".seh_proc test_rc_ev_drive\ntest_rc_ev_drive:\n"
        " pushq %rbx\n .seh_pushreg %rbx\n subq $0x40,%rsp\n .seh_stackalloc 0x40\n .seh_endprologue\n"
        " movq %r9,%rbx\n movl $1,%r9d\n movq $0,0x20(%rsp)\n movq $0,0x28(%rsp)\n"
        " call rc_ev_entry\n"
        " movq 0x70(%rsp),%rcx\n movq %rbx,(%rcx)\n addq $0x40,%rsp\n popq %rbx\n ret\n.seh_endproc\n");
float test_rc_ev_drive(void *object, float *point, void *space, void *sector, void **out);
static void test_rsim_world(void) {
    unsigned char *all[] = {test_rs_vp,         test_rs_vp2,         test_rs_zone,    test_rs_zone2,
                            test_rs_highway,    test_rs_sector,      test_rs_cluster, test_rs_old_zone,
                            test_rs_old_sector, test_rs_old_cluster, test_rs_object};
    test_rs_vtable[0x11e8 / 8] = (void *)test_rs_class;
    void *vt = test_rs_vtable;
    for (unsigned i = 0; i < sizeof(all) / sizeof(*all); i++) {
        memset(all[i], 0, 0x200);
        memcpy(all[i], &vt, 8);
        *(int32_t *)(all[i] + 0x44) = 1;
    }
    struct {
        unsigned char *child, *parent;
    } live[] = {{test_rs_vp, test_rs_zone},       {test_rs_vp2, test_rs_zone2},
                {test_rs_object, test_rs_zone2},  {test_rs_zone, test_rs_sector},
                {test_rs_zone2, test_rs_sector},  {test_rs_highway, test_rs_sector},
                {test_rs_sector, test_rs_cluster}},
      cached[] = {{test_rs_vp, test_rs_old_zone},
                  {test_rs_old_zone, test_rs_old_sector},
                  {test_rs_old_sector, test_rs_old_cluster},
                  {test_rs_sector, test_rs_cluster}};
    for (unsigned i = 0; i < sizeof(live) / sizeof(*live); i++) {
        memcpy(live[i].child + 0x70, &live[i].parent, 8);
    }
    for (unsigned i = 0; i < sizeof(cached) / sizeof(*cached); i++) {
        memcpy(cached[i].child + 0xe0, &cached[i].parent, 8); /* bank 0 */
    }
    *(uint64_t *)(test_rs_vp + 8) = 0x5cc01;
    *(uint64_t *)(test_rs_vp2 + 8) = 0x5cc02;
}
static void test_rc_region_sim_views(void) {
    test_rsim_world();
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    unsigned char *block = tls[0];
    int32_t saved_view;
    memcpy(&saved_view, block + 0x314, 4);
    const int32_t no_view = 0;
    memcpy(block + 0x314, &no_view, 4);
    const uint32_t saved_index = *(uint32_t *)(X4P(RC_VIEW_INDEX));
    *(uint32_t *)(X4P(RC_VIEW_INDEX)) = 0;
    unsigned char *saved_page = rc_page, *saved_stubs = rc_stubs;
    rc_page = rc_stubs = NULL;
    test_rc_reset();
    test_rc_pages();
    rc_rsim_ancestor_native[0] = test_rs_native_sector;
    rc_rsim_ancestor_native[1] = test_rs_native_cluster;
    rc_rsim_position_native = test_rs_native_position;
    rc_gtr_native = test_rs_gtr;
    rc_rsim_parents = rc_rsim_moved = 0;
    rc_rsim_max = 0;
    static unsigned char camera[16];
    *rc_manager_camera() = camera;
    /* The cached walk: the object first (self) or its cached parent first, the bank of the thread. */
    assert(rc_cached_ancestor(test_rs_vp, 0x58, 1) == test_rs_old_sector &&
           rc_cached_ancestor(test_rs_sector, 0xf, 0) == test_rs_cluster &&
           !rc_cached_ancestor(NULL, 0x58, 1));
    /* 'view': X4's calls. */
    void *out = NULL;
    rc_rsim = 0;
    assert(rc_rsim_sector(test_rs_vp, &out, 1) == &out && out == test_rs_old_sector &&
           test_rs_native[0] == 1 && rc_rsim_object == test_rs_vp);
    float pos[4];
    assert(rc_rsim_position(NULL, pos, test_rs_cluster) == pos && pos[0] == 100 && test_rs_native[2] == 1 &&
           !rc_rsim_parents && !rc_rsim_moved);
    /* 'sim': the live parents with X4's reference, counted where the cached walk differs; the position by GetTransformRelativeTo. */
    rc_rsim = 1;
    const int32_t refs = *(int32_t *)(test_rs_sector + 0x40);
    assert(rc_rsim_sector(test_rs_vp, &out, 1) == &out && out == test_rs_sector && test_rs_native[0] == 1 &&
           rc_rsim_parents == 1 && rc_rsim_object == test_rs_vp);
    assert(*(int32_t *)(test_rs_sector + 0x40) == refs + 1 && *(int32_t *)(test_rs_sector + 0x44) == 2);
    assert(rc_rsim_cluster(test_rs_sector, &out, 0) == &out && out == test_rs_cluster &&
           test_rs_native[1] == 0 && rc_rsim_parents == 1); /* the sector's caches agree */
    assert(rc_rsim_position(NULL, pos, test_rs_cluster) == pos && pos[0] == 5 && pos[1] == 6 && pos[2] == 7 &&
           !pos[3] && test_rs_native[2] == 2 && rc_rsim_moved == 1);
    assert(rc_rsim_max > 94 && rc_rsim_max < 96);
    test_rs_cached_pos[0] = 5.25f;
    test_rs_cached_pos[1] = 6;
    test_rs_cached_pos[2] = 7;
    assert(rc_rsim_position(NULL, pos, test_rs_cluster) && rc_rsim_moved == 1); /* within 0.5 m */
    test_rs_cached_pos[0] = 100;
    test_rs_cached_pos[1] = test_rs_cached_pos[2] = 0;
    /* A field store's pass (rc_rsim_view): that view point's sector and position, no comparison. */
    rc_rsim_view = test_rs_vp2;
    assert(rc_rsim_sector(test_rs_vp, &out, 1) && out == test_rs_sector && rc_rsim_object == test_rs_vp2 &&
           rc_rsim_parents == 1);
    assert(rc_rsim_position(NULL, pos, test_rs_cluster) && pos[0] == 5000 && test_rs_native[2] == 3 &&
           rc_rsim_moved == 1);
    rc_rsim_view = NULL;
    /* No stand-in (no view point latched): X4's. */
    *rc_manager_camera() = NULL;
    assert(rc_rsim_sector(test_rs_vp, &out, 1) && out == test_rs_old_sector && test_rs_native[0] == 2);
    assert(rc_rsim_cluster(test_rs_old_sector, &out, 0) && out == test_rs_old_cluster &&
           test_rs_native[1] == 1);
    assert(rc_rsim_position(NULL, pos, test_rs_cluster) && pos[0] == 100 && test_rs_native[2] == 4);
    *rc_manager_camera() = camera;
    /* EffectField::vfunc10's distance: with 'sim' the simulation's (vp (5,6,7) in the cluster, the point (5,6,9): 4), the cached
     * answer counted where it differs by more than 1 m; X4's in 'view', for another flag or radius, without a stand-in. */
    {
        float point[4] = {5, 6, 9, 0};
        rc_rsim_distance_native = test_rs_native_distance;
        test_rs_native[2] = 0;
        rc_rsim_effects = 0;
        assert(rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 1, 0, 0.0f) == 4.0f &&
               test_rs_native[2] == 1 && rc_rsim_effects == 1);
        test_rs_cached_distance = 4.5f;
        assert(rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 1, 0, 0.0f) == 4.0f &&
               rc_rsim_effects == 1); /* 2.0 against 2.12 m */
        test_rs_cached_distance = 1.0e6f;
        assert(rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 0, 0, 0.0f) == 1.0e6f &&
               rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 1, 0, 5.0f) == 1.0e6f);
        rc_rsim = 0;
        assert(rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 1, 0, 0.0f) == 1.0e6f);
        rc_rsim = 1;
        *rc_manager_camera() = NULL;
        assert(rc_rsim_distance(test_rs_vp, point, test_rs_cluster, 1, 0, 0.0f) == 1.0e6f);
        *rc_manager_camera() = camera;
        assert(rc_rsim_effects == 1);
        rc_rsim_distance_native = NULL;
    }
    /* effect_views (F2): view point 2 in the region's cluster nearer the point wins, with its sector for rbx; view point 1
     * keeps a tie and its own answer; another cluster, a view point gone, off, nothing latched: view point 1's answer
     * and rbx as it came. */
    {
        const unsigned count_was = view_count, latched_was = view_latched;
        void *const p0 = x4_component_pointer(view_points[0]), *const p1 =
                                                                       x4_component_pointer(view_points[1]);
        const uint64_t i0 = view_ids[0], i1 = view_ids[1];
        const LONG64 effects_was = rc_rsim_effects,
                     stub_was = rc_stub_calls[RC_RSIM_EFFECT_CALL]; /* rc_rsim_distance's counters: kept */
        view_points[0] = x4_component_from_pointer(test_rs_vp);
        view_ids[0] = 0x5cc01;
        view_points[1] = x4_component_from_pointer(test_rs_vp2);
        view_ids[1] = 0x5cc02;
        view_count = 2;
        view_latched = 1;
        rc_rsim_distance_native = test_rs_native_distance;
        rc_effect_views = 1;
        rc_ev_calls = rc_ev_moved = 0;
        rc_rsim = 1;
        void *sector = test_rs_old_sector;
        float far1[4] = {4990, 0, 0,
                         0}; /* view point 1 (5,6,7): about 4985 m; view point 2 (5000,0,0): 10 m */
        assert(rc_ev_distance(test_rs_vp, far1, test_rs_cluster, 1, 0, 0.0f, &sector) == 100.0f &&
               sector == test_rs_sector && rc_ev_moved == 1 && rc_ev_calls == 1);
        float near1[4] = {5, 6, 9, 0};
        sector = test_rs_old_sector; /* view point 1 nearer: its answer, rbx kept */
        assert(rc_ev_distance(test_rs_vp, near1, test_rs_cluster, 1, 0, 0.0f, &sector) == 4.0f &&
               sector == test_rs_old_sector && rc_ev_moved == 1);
        float tie[4] = {2502.5f, 3, 3.5f, 0};
        sector = test_rs_old_sector; /* the same distance from both (in floats): view point 1 */
        assert(rc_ev_distance(test_rs_vp, tie, test_rs_cluster, 1, 0, 0.0f, &sector) > 6.0e6f &&
               sector == test_rs_old_sector && rc_ev_moved == 1);
        sector = test_rs_old_sector; /* another cluster's region: view point 2 is not asked */
        rc_ev_distance(test_rs_vp, far1, test_rs_old_cluster, 1, 0, 0.0f, &sector);
        assert(sector == test_rs_old_sector && rc_ev_moved == 1);
        view_ids[1] = 0x999;
        rc_ev_distance(test_rs_vp, far1, test_rs_cluster, 1, 0, 0.0f, &sector);
        assert(sector == test_rs_old_sector && rc_ev_moved == 1);
        view_ids[1] = 0x5cc02;
        rc_effect_views = 0;
        assert(rc_ev_distance(test_rs_vp, far1, test_rs_cluster, 1, 0, 0.0f, &sector) > 1.0e7f &&
               sector == test_rs_old_sector);
        rc_effect_views = 1;
        view_latched = 0;
        rc_ev_distance(test_rs_vp, far1, test_rs_cluster, 1, 0, 0.0f, &sector);
        assert(sector == test_rs_old_sector && rc_ev_moved == 1);
        view_latched = 1;
        rc_rsim = 0;
        rc_ev_distance(test_rs_vp, far1, test_rs_cluster, 1, 0, 0.0f, &sector);
        assert(sector == test_rs_old_sector && rc_ev_moved == 1);
        rc_rsim = 1;
        /* The entry, called as X4's site calls it (rbx = the sector, arguments 5 and 6 on the stack): rbx comes back as the
         * chosen view point's sector, the answer in xmm0. */
        {
            void *got = NULL;
            assert(test_rc_ev_drive(test_rs_vp, far1, test_rs_cluster, test_rs_old_sector, &got) == 100.0f &&
                   got == (void *)test_rs_sector);
            got = NULL;
            assert(test_rc_ev_drive(test_rs_vp, near1, test_rs_cluster, test_rs_old_sector, &got) == 4.0f &&
                   got == (void *)test_rs_old_sector);
        }
        rc_effect_views = 0;
        rc_ev_calls = rc_ev_moved = 0;
        rc_rsim_distance_native = NULL;
        rc_rsim_effects = effects_was;
        rc_stub_calls[RC_RSIM_EFFECT_CALL] = stub_was;
        view_points[0] = x4_component_from_pointer(p0);
        view_points[1] = x4_component_from_pointer(p1);
        view_ids[0] = i0;
        view_ids[1] = i1;
        view_count = count_was;
        view_latched = latched_was;
    }
    /* Field::vfunc10 with 'views': the camera zone (and the thread), the camera offset kept, an object near view point 2 kept. */
    void *const saved_points[2] = {x4_component_pointer(view_points[0]),
                                   x4_component_pointer(view_points[1])};
    const uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
    const unsigned saved_count = view_count, saved_latched = view_latched;
    void *const saved_zone = rc_view_zone;
    view_points[0] = x4_component_from_pointer(test_rs_vp);
    view_ids[0] = 0x5cc01;
    view_points[1] = x4_component_from_pointer(test_rs_vp2);
    view_ids[1] = 0x5cc02;
    view_count = 2;
    view_latched = 1;
    rc_view_zone = test_rs_zone;
    static float radii[10] = {5000, 0, 0, 1000, 0, 0, 0, 0, 3000, 0};
    static void *pair[2];
    pair[0] = radii;
    pair[1] = radii + 10;
    void *const saved_radii = *(void **)(X4P(RC_FILL_RADII));
    *(void **)(X4P(RC_FILL_RADII)) = pair;
    test_rs_field_vt[0x20 / 8] = (void *)test_rs_value;
    *(void **)test_rs_field = test_rs_field_vt;
    rc_fv_offset_native = test_rs_offset;
    rc_fv_factor_test = 1.0201f;
    rc_fill_views = 1;
    rc_fv_keeps = rc_fv_highways = rc_fv_foreign = 0;
    out = NULL;
    assert(rc_camera_zone(NULL, &out) == &out && out == test_rs_zone && !rc_fv_highway &&
           rc_fv_thread == GetCurrentThreadId());
    __declspec(align(16)) float off[4];
    assert(rc_fv_offset(camera, off, 1.0, test_rs_zone) == off && off[0] == 1 && rc_fv_camera[0] == 1 &&
           rc_fv_camera[2] == 3);
    __declspec(align(16)) float where[16];
#define TEST_RS_GTR(zone) \
    (memset(where, 0, sizeof(where)), rc_fv_gtr(test_rs_object, where, test_rs_field, zone, 0))
    assert(TEST_RS_GTR(test_rs_zone) == where && where[0] == 1 && where[1] == 2 && where[2] == 3 &&
           rc_fv_keeps == 1);
    /* View point 2 farther than the radius x 1.0201: X4's answer (removed); in a highway: the same. */
    const float saved_radius = radii[3];
    radii[3] = 400;
    assert(TEST_RS_GTR(test_rs_zone) && where[0] == 9000 && rc_fv_keeps == 1);
    radii[3] = saved_radius;
    void *const hw = test_rs_highway;
    memcpy(test_rs_vp2 + 0x70, &hw, 8);
    assert(TEST_RS_GTR(test_rs_zone) && where[0] == 9000 && rc_fv_keeps == 1);
    void *const z2 = test_rs_zone2;
    memcpy(test_rs_vp2 + 0x70, &z2, 8);
    /* X4 keeps what is near the camera's offset itself: untouched. Another thread's call: X4's answer, counted. */
    float saved_cam[4];
    memcpy(saved_cam, rc_fv_camera, 16);
    rc_fv_camera[0] = 8990;
    rc_fv_camera[1] = rc_fv_camera[2] = 0;
    assert(TEST_RS_GTR(test_rs_zone) && where[0] == 9000 && rc_fv_keeps == 1);
    memcpy(rc_fv_camera, saved_cam, 16);
    rc_fv_thread = GetCurrentThreadId() + 1;
    assert(TEST_RS_GTR(test_rs_zone) && where[0] == 9000 && rc_fv_foreign == 1);
    /* 'view' (not views): X4's answer. */
    rc_fv_thread = GetCurrentThreadId();
    rc_fill_views = 0;
    assert(TEST_RS_GTR(test_rs_zone) && where[0] == 9000 && rc_fv_keeps == 1);
    rc_fill_views = 1;
    /* View point 1 in a highway: the camera zone is view point 2's, the offset far from everything; view point 2 still keeps. */
    rc_view_zone = test_rs_highway;
    out = NULL;
    assert(rc_camera_zone(NULL, &out) && out == test_rs_zone2 && rc_fv_highway == 1);
    assert(rc_fv_offset(camera, off, 1.0, test_rs_zone2) && off[0] == RC_FV_FAR &&
           rc_fv_camera[1] == RC_FV_FAR && rc_fv_highways == 1);
    assert(TEST_RS_GTR(test_rs_zone2) && where[0] == RC_FV_FAR && rc_fv_keeps == 2);
    /* ... and with every view point in a highway X4's own rule (the highway zone: everything goes). */
    memcpy(test_rs_vp2 + 0x70, &hw, 8);
    assert(rc_camera_zone(NULL, &out) && out == test_rs_highway && !rc_fv_highway);
    memcpy(test_rs_vp2 + 0x70, &z2, 8);
    rc_fill_views = 0;
    assert(rc_camera_zone(NULL, &out) && out == test_rs_highway && !rc_fv_highway);
    /* Status. */
    char status[3072];
    rc_armed_groups = (1u << RC_REGION) | (1u << RC_FIELD_FILL);
    rc_fill_views = 1;
    rc_rsim = 1;
    rc_fill_points = 2;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " region_sim=sim,calls:") &&
           strstr(status, ",parents:1,moved:1,max:95.4,effects:1,zones:0/0,effect_views:0/0/0 ") &&
           strstr(status, " field_views=points:2,keeps:2,highway:1,foreign:1"));
    rc_rsim = 0;
    rc_fill_views = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " region_sim=view,") &&
           strstr(status, " field_views=off"));
    rc_armed_groups = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " region_sim=off field_views=off"));
    /* region_sim: the cell zone's sector by its live parents (zone -> sector), X4's answer counted where it differs. */
    {
        *rc_manager_camera() = camera;
        rc_rsim = 0;
        assert(!rc_rsim_zone_sector(test_rs_zone) && rc_rsim_zone_calls == 1 &&
               !rc_rsim_zones); /* 'view': X4's test */
        rc_rsim = 1;
        assert(!rc_rsim_zone_sector(NULL));
        assert(rc_rsim_zone_sector(test_rs_zone) == (uintptr_t)test_rs_sector &&
               rc_rsim_zones == 1); /* not published: X4 kept it untested */
        const uint32_t published = 0x10000u;
        memcpy(test_rs_zone + 0x11c, &published, 4);
        void *cs = test_rs_sector;
        memcpy(test_rs_zone + 0xe0, &cs, 8);
        assert(rc_rsim_zone_sector(test_rs_zone) == (uintptr_t)test_rs_sector &&
               rc_rsim_zones == 1); /* published and current: the same */
        void *stale = test_rs_old_sector;
        memcpy(test_rs_zone + 0xe0, &stale, 8);
        assert(rc_rsim_zone_sector(test_rs_zone) == (uintptr_t)test_rs_sector &&
               rc_rsim_zones == 2); /* published and stale */
        memcpy(test_rs_old_zone + 0x11c, &published, 4);
        assert(rc_rsim_zone_sector(test_rs_old_zone) == 1u &&
               rc_rsim_zones == 3); /* not attached: untested */
        *rc_manager_camera() = NULL;
        assert(!rc_rsim_zone_sector(test_rs_zone) && rc_rsim_zones == 3); /* no stand-in: X4's */
        /* The removed test (flag 0x40000): an attached zone goes on, one not attached is left; X4's answer counted where it differs. */
        *rc_manager_camera() = camera;
        assert(rc_rsim_zone_kept(test_rs_zone) == 1u &&
               rc_rsim_zones == 3); /* published, not removed: the same */
        const uint32_t removed = 0x50000u;
        memcpy(test_rs_zone + 0x11c, &removed, 4);
        assert(rc_rsim_zone_kept(test_rs_zone) == 1u &&
               rc_rsim_zones == 4); /* the cache says removed, it is attached */
        assert(rc_rsim_zone_kept(test_rs_old_zone) == 2u &&
               rc_rsim_zones == 5); /* the cache says there, it is not */
        const uint32_t gone = 0x20000u;
        memcpy(test_rs_zone + 0x1e4, &gone, 4);
        assert(rc_rsim_zone_kept(test_rs_zone) == 2u && rc_rsim_zone_sector(test_rs_zone) == 1u &&
               rc_rsim_zones == 6); /* destroyed: not attached */
        memset(test_rs_zone + 0x1e4, 0, 4);
        rc_rsim = 0;
        assert(!rc_rsim_zone_kept(test_rs_zone));
        rc_rsim = 1;
        rc_armed_groups = 1u << RC_REGION;
        assert(rc_status(status, sizeof(status)) > 0 &&
               strstr(status, ",effects:1,zones:6/13,effect_views:0/0/0 "));
        rc_armed_groups = 0;
        memset(test_rs_zone + 0xe0, 0, 8);
        memset(test_rs_zone + 0x11c, 0, 4);
        memset(test_rs_old_zone + 0x11c, 0, 4);
        rc_rsim_zone_calls = rc_rsim_zones = 0;
        rc_rsim = 0;
    }
    /* Cleanup. */
    view_points[0] = x4_component_from_pointer(saved_points[0]);
    view_points[1] = x4_component_from_pointer(saved_points[1]);
    view_ids[0] = saved_ids[0];
    view_ids[1] = saved_ids[1];
    view_count = saved_count;
    view_latched = saved_latched;
    rc_view_zone = saved_zone;
    *(void **)(X4P(RC_FILL_RADII)) = saved_radii;
    *(uint32_t *)(X4P(RC_VIEW_INDEX)) = saved_index;
    memcpy(block + 0x314, &saved_view, 4);
    rc_rsim_ancestor_native[0] = rc_rsim_ancestor_native[1] = NULL;
    rc_rsim_position_native = NULL;
    rc_gtr_native = NULL;
    rc_fv_offset_native = NULL;
    rc_fv_factor_test = 0;
    rc_rsim = 0;
    rc_fill_views = 0;
    rc_fv_highway = 0;
    rc_fv_thread = 0;
    rc_rsim_parents = rc_rsim_moved = rc_rsim_effects = 0;
    rc_rsim_max = 0;
    rc_rsim_object = NULL;
    rc_fill_points = 0;
    rc_fv_keeps = rc_fv_highways = rc_fv_foreign = 0;
    *rc_manager_camera() = NULL;
    rc_page = saved_page;
    rc_stubs = saved_stubs;
    test_rc_reset();
#undef TEST_RS_GTR
    puts("region sim: live parents with X4's reference, the position from the simulation, cached answers counted, extra view points; field views: kept near another view point, highways, threads, status verified");
}
/* field_stores (2 Dec): fake stores of one level (key 2, an int32) with three entries each, X4's functions replaced. */
static unsigned char *test_fs_made[8];
static unsigned test_fs_new_calls, test_fs_unload_calls, test_fs_pass_calls, test_fs_gen_calls,
        test_fs_out_calls, test_fs_removed_calls;
static void *test_fs_passes[16];
static void *test_fs_views[16];
static void *test_fs_excluded[8];
static unsigned test_fs_exclusions;
static void *test_fs_returned_store;
static int test_fs_return_answer;
static unsigned char *test_fs_level(unsigned char *store) {
    return *(unsigned char **)(store + 0x20);
}
static unsigned char *test_fs_entry(unsigned char *store, unsigned i) {
    return *(unsigned char **)(test_fs_level(store) + 0x28) + i * RC_FS_ENTRY;
}
/* A store as 0xeea060 leaves it, with one level: header the store, the level its root and leftmost, its three entries' cells. */
static void test_fs_build(unsigned char *store) {
    unsigned char *const level = calloc(1, 0x40), *const entries = calloc(3, RC_FS_ENTRY);
    assert(level && entries);
    *(void **)store = store;
    *(void **)(store + 8) = level;
    *(void **)(store + 0x20) = level;
    *(uint64_t *)(store + 0x28) = 1;
    *(void **)level = store;
    const int32_t key = 2;
    memcpy(level + 0x20, &key, 4); /* an int32, as 0xeead5c reads it */
    *(void **)(level + 0x28) = entries;
    *(void **)(level + 0x30) = entries + 3 * RC_FS_ENTRY;
    for (int i = 0; i < 3; i++) {
        int32_t xyz[3] = {i, 0, 0};
        memcpy(entries + (unsigned)i * RC_FS_ENTRY, xyz, 12);
    }
}
static void *test_fs_new(void *store) {
    ++test_fs_new_calls;
    test_fs_build(store);
    for (unsigned i = 0; i < 8; i++) {
        if (!test_fs_made[i]) {
            test_fs_made[i] = store;
            break;
        }
    }
    return store;
}
static void test_fs_unload(void *store) {
    ++test_fs_unload_calls;
    memset((unsigned char *)store + 0x58, 0, 8);
}
/* region_reader: the order of the registration (1), each store's pass (2) and the release (0). */
static int test_fs_reader_log_v[16];
static unsigned test_fs_reader_log_n;
static void test_fs_reader_log(int enter) {
    if (test_fs_reader_log_n < 16) {
        test_fs_reader_log_v[test_fs_reader_log_n++] = enter ? 1 : 0;
    }
}
static unsigned test_fs_writer_at,
        test_fs_writer_looks; /* the look (from 1) at which a writer holds the readers' lock */
static int test_fs_writer(void) {
    return ++test_fs_writer_looks == test_fs_writer_at;
}
static void test_fs_native_pass(void *store);
static void test_fs_pass_logged(void *store) {
    if (test_fs_reader_log_n < 16) {
        test_fs_reader_log_v[test_fs_reader_log_n++] = 2;
    }
    test_fs_native_pass(store);
}
static unsigned char test_fs_cluster_a[0x40], test_fs_cluster_b[0x40];
static void *test_fs_vp2_cluster = test_fs_cluster_b;
/* X4's pass: the holder as region 'sim' answers it, the entries' generation through the stub (rc_fs_generate). */
static void test_fs_native_pass(void *store) {
    test_fs_passes[test_fs_pass_calls % 16] = store;
    test_fs_views[test_fs_pass_calls % 16] = rc_rsim_view;
    ++test_fs_pass_calls;
    void *const cluster = rc_rsim_view == test_rs_vp2 ? test_fs_vp2_cluster : test_fs_cluster_a;
    uint64_t id;
    memcpy(&id, (unsigned char *)cluster + 8, 8);
    rc_fs_cluster_id = id;
    memcpy((unsigned char *)store + 0x58, &id, 8);
    for (unsigned i = 0; i < 3; i++) {
        rc_fs_generate(test_fs_entry(store, i), NULL, NULL, NULL, NULL, 2u, 0);
    }
}
/* X4's generation: content (a zone) for every entry it is asked for. */
static uint64_t test_fs_generate_native(void *entry, void *centre, void *list, void *sector, void *regions,
                                        uint32_t size, unsigned char flag) {
    (void)centre;
    (void)list;
    (void)sector;
    (void)regions;
    (void)flag;
    assert(size == 2u);
    ++test_fs_gen_calls;
    *(void **)((unsigned char *)entry + 0x8e0) = (void *)0x5eed;
    return 7;
}
#ifndef X4MP_RUST_REGION_CAMERA
static unsigned test_fs_rans, test_fs_zones;
static void test_fs_kept(unsigned char *zone, void *ctx) {
    assert(zone == (unsigned char *)0x5eed && ctx == &test_fs_zones);
    ++test_fs_zones;
}
static void test_fs_ran(void) {
    ++test_fs_rans;
    rc_fs_ran = NULL;
    test_fs_zones = 0;
    rc_fs_kept_zones(test_fs_kept, &test_fs_zones);
}
#endif
static void test_fs_exclude_native(void *store, void *a, void *b, void *c, int32_t size, float *position,
                                   void *d) {
    (void)a;
    (void)b;
    (void)c;
    (void)position;
    (void)d;
    assert(size == 16);
    if (test_fs_exclusions < 8) {
        test_fs_excluded[test_fs_exclusions] = store;
    }
    ++test_fs_exclusions;
}
static char test_fs_return_native(void *store, void *field, void *object, void *cluster) {
    (void)field;
    (void)object;
    (void)cluster;
    test_fs_returned_store = store;
    return (char)(test_fs_return_answer && store == test_fs_made[0]);
}
static void test_fs_field_out(void *entry, void *field) {
    (void)entry;
    assert(field == (void *)0xf1e1d);
    ++test_fs_out_calls;
}
static void test_fs_removed_native(void *manager) {
    (void)manager;
    ++test_fs_removed_calls;
}
/* X4's vector insert (0xb2a30) on the fake active list: a bigger array, the value at the position, the rest moved up. */
static void *test_fs_list_mem[4][64];
static unsigned test_fs_list_grows;
static void test_fs_insert(void *vec, void *at, void *value) {
    void ***v = vec;
    const size_t used = v[0] ? (size_t)(v[1] - v[0]) : 0, pos = v[0] ? (size_t)((void **)at - v[0]) : 0;
    assert(used < 63 && test_fs_list_grows < 4);
    void **fresh = test_fs_list_mem[test_fs_list_grows++];
    for (size_t i = 0; i < pos; i++) {
        fresh[i] = v[0][i];
    }
    fresh[pos] = *(void **)value;
    for (size_t i = pos; i < used; i++) {
        fresh[i + 1] = v[0][i];
    }
    v[0] = fresh;
    v[1] = fresh + used + 1;
    v[2] = fresh + used + 1 + (test_fs_list_grows == 1 ? 0 : 4);
}
static unsigned test_fs_listed(unsigned char *manager, void *entry) {
    unsigned n = 0;
    for (void **p = *(void ***)(manager + 0xa0); p && p < *(void ***)(manager + 0xa8); p++) {
        n += *p == entry;
    }
    return n;
}
static void test_rc_field_stores(void) {
    /* The world of the region sim test: vp (slot 1) and vp2 (slot 2), cluster IDs for the holders. */
    test_rsim_world();
    unsigned char *saved_page = rc_page, *saved_stubs = rc_stubs;
    rc_page = rc_stubs = NULL;
    test_rc_reset();
    test_rc_pages();
    static __declspec(align(16)) unsigned char manager[0x200], camera[16];
    memset(manager, 0, sizeof(manager));
    void *const saved_manager = *(void **)(X4P(RC_FILL_MANAGER));
    *(void **)(X4P(RC_FILL_MANAGER)) = manager;
    test_fs_build(manager + 0x60);
    InitializeCriticalSection((CRITICAL_SECTION *)(manager + 0xc8));
    rc_fs_insert_test = test_fs_insert;
    test_fs_list_grows = 0;
    *(uint64_t *)(test_fs_cluster_a + 8) = 0xc1a;
    *(uint64_t *)(test_fs_cluster_b + 8) = 0xc1b;
    rc_fs_new_test = test_fs_new;
    rc_fs_unload_test = test_fs_unload;
    rc_fs_pass_test = test_fs_native_pass;
    rc_fs_generate_test = test_fs_generate_native;
    rc_fs_exclude_test = test_fs_exclude_native;
    rc_fs_return_test = test_fs_return_native;
    rc_fs_field_out_test = test_fs_field_out;
    rc_fs_removed_test = test_fs_removed_native;
    void *const saved_points[2] = {x4_component_pointer(view_points[0]),
                                   x4_component_pointer(view_points[1])};
    const uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
    const unsigned saved_count = view_count, saved_latched = view_latched;
    view_points[0] = x4_component_from_pointer(test_rs_vp);
    view_ids[0] = 0x5cc01;
    view_points[1] = x4_component_from_pointer(test_rs_vp2);
    view_ids[1] = 0x5cc02;
    view_count = 2;
    view_latched = 1;
    /* Off, or no stand-in: X4's pass alone. */
    rc_field_stores = 0;
    rc_rsim = 1;
    *rc_manager_camera() = camera;
    rc_fs_pass(manager + 0x60);
    assert(test_fs_pass_calls == 1 && test_fs_passes[0] == manager + 0x60 && !test_fs_new_calls &&
           test_fs_gen_calls == 3);
    rc_field_stores = 1;
    *rc_manager_camera() = NULL;
    rc_fs_pass(manager + 0x60);
    assert(test_fs_pass_calls == 2 && !test_fs_new_calls);
    /* On: X4's store first, then view point 2's, made at its first pass, generated for view point 2 (region 'sim' answers for it). */
    for (unsigned i = 0; i < 3; i++) {
        *(void **)(test_fs_entry(manager + 0x60, i) + 0x8e0) = NULL;
    }
    *rc_manager_camera() = camera;
    test_fs_gen_calls = 0;
    rc_fs_pass(manager + 0x60);
    assert(test_fs_pass_calls == 4 && test_fs_new_calls == 1 && rc_fs_store[1] == test_fs_made[0] &&
           rc_fs_owner[1] == test_rs_vp2 && rc_fs_made == 1 && rc_fs_passes == 1);
    assert(test_fs_passes[2] == manager + 0x60 && !test_fs_views[2] && test_fs_passes[3] == rc_fs_store[1] &&
           test_fs_views[3] == test_rs_vp2 && !rc_rsim_view);
    assert(test_fs_gen_calls == 6 && !rc_fs_skips); /* other holders: both generate their cells */
    /* The relist after X4's pass: view point 2's store had no entries yet then (made in this pass): none listed. */
    assert(!rc_fs_relisted && !*(void **)(manager + 0xa0));
    /* The next pass lists view point 2's zoned entries (X4's pushes its own itself), once; X4's unload (the list emptied)
     * and the next pass lists them again, in pool order, at the end after what X4's pass put in. */
    rc_fs_pass(manager + 0x60);
    assert(rc_fs_relisted == 3 && test_fs_list_grows == 2 &&
           *(void ***)(manager + 0xa8) - *(void ***)(manager + 0xa0) == 3);
    for (unsigned i = 0; i < 3; i++) {
        assert((*(void ***)(manager + 0xa0))[i] == test_fs_entry(rc_fs_store[1], i) &&
               test_fs_listed(manager, test_fs_entry(rc_fs_store[1], i)) == 1);
    }
    rc_fs_pass(manager + 0x60);
    assert(rc_fs_relisted == 3 &&
           *(void ***)(manager + 0xa8) - *(void ***)(manager + 0xa0) == 3); /* listed already */
    void *const x4_entry = test_fs_entry(manager + 0x60, 0);
    *(void ***)(manager + 0xa8) = *(void ***)(manager + 0xa0); /* 0xeeb530: the list emptied ... */
    **(void ***)(manager + 0xa0) = x4_entry;
    *(void ***)(manager + 0xa8) = *(void ***)(manager + 0xa0) + 1; /* ... and X4's own entry pushed again */
    *(void **)(test_fs_entry(rc_fs_store[1], 1) + 0x8e0) = NULL; /* one of the others without a zone now */
    rc_fs_pass(manager + 0x60);
    assert(rc_fs_relisted == 5 && test_fs_listed(manager, x4_entry) == 1 &&
           (*(void ***)(manager + 0xa0))[0] == x4_entry);
    assert(test_fs_listed(manager, test_fs_entry(rc_fs_store[1], 0)) == 1 &&
           test_fs_listed(manager, test_fs_entry(rc_fs_store[1], 2)) == 1);
    assert(!test_fs_listed(
            manager,
            test_fs_entry(rc_fs_store[1], 1))); /* no zone at the relist; its store's pass gave it one ... */
    rc_fs_pass(manager + 0x60);
    assert(rc_fs_relisted == 6 &&
           test_fs_listed(manager, test_fs_entry(rc_fs_store[1], 1)) == 1); /* ... listed at the next */
    assert(test_fs_list_grows == 2 && (*(void ***)(manager + 0xa0))[3] == test_fs_entry(rc_fs_store[1], 1));
    *(void ***)(manager + 0xa8) = *(void ***)(manager + 0xa0);
    rc_fs_relisted = 0;
    /* The same holder: X4's store holds the cells with content, view point 2's store skips them (the table before the pass). */
    for (unsigned i = 0; i < 3; i++) {
        *(void **)(test_fs_entry(rc_fs_store[1], i) + 0x8e0) = NULL;
    }
    test_fs_vp2_cluster = test_fs_cluster_a; /* view point 2 now in X4's holder */
    test_fs_gen_calls = 0;
#ifndef X4MP_RUST_REGION_CAMERA
    rc_fs_ran = test_fs_ran; /* a late join's call: behind every store's pass, once */
#endif
    rc_fs_pass(manager + 0x60);
#ifndef X4MP_RUST_REGION_CAMERA
    assert(test_fs_rans == 1 && !rc_fs_ran && test_fs_zones == 3); /* the three cells of X4's store keep zones */
#endif
    assert(test_fs_gen_calls == 3 &&
           rc_fs_skips == 3); /* X4's store generated its three again; view point 2's three skipped */
    for (unsigned i = 0; i < 3; i++) {
        assert(!*(void **)(test_fs_entry(rc_fs_store[1], i) + 0x8e0));
    }
    /* An entry with content in X4's store and none in the other the other way round: the first holder keeps it. */
    *(void **)(test_fs_entry(manager + 0x60, 1) + 0x8e0) = NULL;
    *(void **)(test_fs_entry(rc_fs_store[1], 1) + 0x8e0) = (void *)0x5eed;
#ifndef X4MP_RUST_REGION_CAMERA
    test_fs_zones = 0;
    rc_fs_kept_zones(test_fs_kept, &test_fs_zones);
    assert(test_fs_zones == 3); /* two of X4's store, one of the other */
#endif
    test_fs_gen_calls = 0;
    const LONG64 skips = rc_fs_skips;
    rc_fs_current = 0;
    rc_fs_table();
    rc_fs_cluster_id = 0xc1a;
#ifndef X4_RUST_BRIDGE
    test_rc_filled = NULL;
#endif
    assert(!rc_fs_generate(test_fs_entry(manager + 0x60, 1), NULL, NULL, NULL, NULL, 2u, 0) &&
           rc_fs_skips == skips + 1 && !test_fs_gen_calls);
#ifndef X4_RUST_BRIDGE
    assert(!test_rc_filled); /* X4 was not asked: nothing new in it */
#endif
    rc_fs_current = 1;
    assert(rc_fs_generate(test_fs_entry(rc_fs_store[1], 1), NULL, NULL, NULL, NULL, 2u, 0) == 7 &&
           test_fs_gen_calls == 1); /* its own: generated */
#ifndef X4_RUST_BRIDGE
    assert(test_rc_filled == test_fs_entry(rc_fs_store[1], 1)); /* and its new rocks get their moment */
#endif
    rc_fs_current = 0;
    /* The exclusion goes to every store of the generating holder: both in cluster a, then only X4's for b's... */
    test_fs_exclusions = 0;
    rc_fs_cluster_id = 0xc1a;
    *(uint64_t *)(rc_fs_store[1] + 0x58) = 0xc1a;
    *(uint64_t *)(manager + 0x60 + 0x58) = 0xc1a;
    float where[4] = {0};
    rc_fs_exclude(manager + 0x60, NULL, NULL, NULL, 16, where, NULL);
    assert(test_fs_exclusions == 2 && test_fs_excluded[0] == manager + 0x60 &&
           test_fs_excluded[1] == rc_fs_store[1]);
    test_fs_exclusions = 0;
    rc_fs_cluster_id = 0xc1b;
    rc_fs_exclude(manager + 0x60, NULL, NULL, NULL, 16, where, NULL);
    assert(!test_fs_exclusions); /* nobody holds b */
    rc_fs_cluster_id = 0;
    rc_fs_exclude(manager + 0x60, NULL, NULL, NULL, 16, where, NULL);
    assert(test_fs_exclusions == 1 && test_fs_excluded[0] == manager + 0x60); /* no pass: X4's call */
    /* The record's return: X4's store of the object's cluster first, then the others of that cluster. */
    test_fs_return_answer = 1;
    assert(rc_fs_return(manager + 0x60, NULL, NULL, test_fs_cluster_a) == 1 &&
           test_fs_returned_store == rc_fs_store[1] && rc_fs_returns == 1);
    test_fs_return_answer = 0;
    assert(!rc_fs_return(manager + 0x60, NULL, NULL, test_fs_cluster_a) && rc_fs_returns == 1);
    assert(!rc_fs_return(manager + 0x60, NULL, NULL, test_fs_cluster_b) &&
           test_fs_returned_store == rc_fs_store[1]); /* no store holds b: not asked */
#ifndef X4_RUST_BRIDGE
    assert(!test_rc_backs); /* no field, or none took it: nobody notes one */
#endif
    /* With the field: the store whose cell holding the object has content first (level 2: cells 4 km; the object at
     * 9000 m in cluster a lies in cell 2), X4's store's cell without content left alone. The level is an int32 in the
     * radii row and in the store's level key. */
    {
        static float rows[5] = {5000, 0, 0, 1000, 0};
        static void *pair[2];
        pair[0] = rows;
        pair[1] = rows + 5;
        {
            const int32_t two = 2;
            memcpy(rows + 4, &two, 4);
        }
        void *const saved_radii = *(void **)(X4P(RC_FILL_RADII));
        *(void **)(X4P(RC_FILL_RADII)) = pair;
        test_rs_field_vt[0x20 / 8] = (void *)test_rs_value;
        *(void **)test_rs_field = test_rs_field_vt;
        rc_gtr_native = test_rs_gtr;
        *(void **)(test_fs_entry(manager + 0x60, 2) + 0x8e0) = NULL;
        *(void **)(test_fs_entry(rc_fs_store[1], 2) + 0x8e0) = (void *)0x5eed;
        test_fs_return_answer = 1;
        test_fs_returned_store = NULL;
        const LONG64 returns = rc_fs_returns;
        assert(rc_fs_return(manager + 0x60, test_rs_field, test_rs_object, test_fs_cluster_a) == 1 &&
               test_fs_returned_store == rc_fs_store[1] && rc_fs_returns == returns + 1);
#ifndef X4_RUST_BRIDGE
        assert(test_rc_backs == 1 && test_rc_back_store == rc_fs_store[1] && test_rc_back_chunk == 2);
#endif
        {
            /* The cell is found by the row's level and no other: level 2 holds the object at 9000 m (cell 2 of 4 km
             * cells), level 5 is no level of this store, and the bits of the float 2.0 are no level either (what the
             * code compared until 5 Dec). A row of another level leaves the choice to X4's order. */
            const float at[3] = {9000.0f, 0, 0}, out[3] = {30000.0f, 0, 0};
            /* The cell's half width is the limit (Chebyshev, 2000 m at level 2): 1900 m off the centre
             * in y is inside, 2500 m outside (the margin itself: a wider limit passed every assert). */
            const float inside[3] = {8000.0f, 1900.0f, 0}, outside[3] = {8000.0f, 2500.0f, 0};
            const float as_float = 2.0f;
            int32_t float_bits;
            memcpy(&float_bits, &as_float, 4);
            assert(rc_fill_chunk((unsigned char *)test_rs_field) == 2);
            assert(rc_fs_holds(rc_fs_store[1], 2, at) == 1 && !rc_fs_holds(rc_fs_store[1], 2, out) &&
                   !rc_fs_holds(rc_fs_store[1], 5, at) && !rc_fs_holds(rc_fs_store[1], float_bits, at) &&
                   !rc_fs_holds(manager + 0x60, 2, at));
            assert(rc_fs_holds(rc_fs_store[1], 2, inside) == 1 && !rc_fs_holds(rc_fs_store[1], 2, outside));
            const int32_t five = 5, two = 2;
            memcpy(rows + 4, &five, 4);
            assert(rc_fill_chunk((unsigned char *)test_rs_field) == 5 &&
                   !rc_fs_holds(rc_fs_store[1], rc_fill_chunk((unsigned char *)test_rs_field), at));
            memcpy(rows + 4, &two, 4);
        }
        /* Neither holds it with content: X4's order (X4's store asked first). */
        *(void **)(test_fs_entry(rc_fs_store[1], 2) + 0x8e0) = NULL;
        test_fs_returned_store = NULL;
        assert(rc_fs_return(manager + 0x60, test_rs_field, test_rs_object, test_fs_cluster_a) == 1 &&
               test_fs_returned_store == rc_fs_store[1]);
#ifndef X4_RUST_BRIDGE
        assert(test_rc_backs == 2 && test_rc_back_store == rc_fs_store[1]); /* by X4's order, too */
#endif
        test_fs_return_answer = 0;
        rc_gtr_native = NULL;
        *(void **)(X4P(RC_FILL_RADII)) = saved_radii;
    }
    /* A removed field leaves every extra store's entries, then X4's removal. */
    static void *removed[1] = {(void *)0xf1e1d};
    InitializeCriticalSection((CRITICAL_SECTION *)(manager + 0x30));
    *(void ***)(manager + 0x100) = removed;
    *(void ***)(manager + 0x108) = removed + 1;
    rc_fs_removed(manager);
    assert(test_fs_out_calls == 3 && test_fs_removed_calls == 1);
    /* View point 2 gone: its store unloaded once; the stop unloads what is held. */
    view_ids[1] = 0x5cc09;
    rc_fs_pass(manager + 0x60);
    assert(test_fs_unload_calls == 1 && !rc_fs_owner[1] && rc_fs_unloads == 1);
    rc_fs_pass(manager + 0x60);
    assert(test_fs_unload_calls == 1);
    view_ids[1] = 0x5cc02;
    rc_fs_pass(manager + 0x60);
    assert(rc_fs_owner[1] == test_rs_vp2 && test_fs_new_calls == 1); /* the same store again */
    /* region_reader: one registration before the first store's pass and one release after the last, the passes the same;
     * none when the stores are off or there is no camera (X4's pass alone, its own registrations), none unarmed. */
    {
        unsigned passes = test_fs_pass_calls;
        test_fs_reader_log_n = 0;
        rc_fs_reader_test = test_fs_reader_log;
        rc_fs_reader = 1;
        rc_fs_pass_test = test_fs_pass_logged;
        rc_fs_pass(manager + 0x60);
        const unsigned ran = test_fs_pass_calls - passes;
        assert(ran >= 1 && ran <= 8 && rc_fs_reader_passes == 1 && test_fs_reader_log_n == ran + 2);
        assert(test_fs_reader_log_v[0] == 1 && test_fs_reader_log_v[ran + 1] == 0);
        for (unsigned i = 1; i <= ran; i++) {
            assert(test_fs_reader_log_v[i] == 2);
        }
        test_fs_reader_log_n = 0;
        rc_field_stores = 0;
        rc_fs_pass(manager + 0x60);
        rc_field_stores = 1;
        void *const camera_now = *rc_manager_camera();
        *rc_manager_camera() = NULL;
        rc_fs_pass(manager + 0x60);
        *rc_manager_camera() = camera_now;
        assert(test_fs_reader_log_n == 2 && test_fs_reader_log_v[0] == 2 && test_fs_reader_log_v[1] == 2 &&
               rc_fs_reader_passes == 1);
        rc_fs_reader = 0;
        test_fs_reader_log_n = 0;
        passes = test_fs_pass_calls;
        rc_fs_pass(manager + 0x60); /* not armed */
        assert(test_fs_reader_log_n == test_fs_pass_calls - passes && test_fs_reader_log_v[0] == 2 &&
               rc_fs_reader_passes == 1);
        /* A writer at the readers' lock: the registration given up and taken again before the next cell's generation
         * (and between the stores), once per look that sees it; nothing without a held registration. */
        rc_fs_reader = 1;
        test_fs_reader_log_n = 0;
        test_fs_writer_at = 2;
        test_fs_writer_looks = 0;
        rc_fs_writer_test = test_fs_writer;
        passes = test_fs_pass_calls;
        rc_fs_pass(manager + 0x60);
        assert(test_fs_writer_looks >= 2 && rc_fs_reader_yields == 1 && rc_fs_reader_passes == 2 &&
               !rc_fs_reader_held);
        {
            unsigned enters = 0, leaves = 0;
            for (unsigned i = 0; i < test_fs_reader_log_n; i++) {
                enters += test_fs_reader_log_v[i] == 1;
                leaves += test_fs_reader_log_v[i] == 0;
            }
            assert(enters == 2 && leaves == 2 && test_fs_reader_log_v[0] == 1 &&
                   test_fs_reader_log_v[test_fs_reader_log_n - 1] == 0);
        }
        rc_fs_reader = 0;
        test_fs_writer_at = 1;
        test_fs_writer_looks = 0;
        rc_fs_pass(manager + 0x60);
        assert(!test_fs_writer_looks && rc_fs_reader_yields == 1);
        rc_fs_writer_test = NULL;
        char text[3072];
        const unsigned groups = rc_armed_groups;
        rc_armed_groups = 1u << RC_REGION;
        rc_fs_reader = 1;
        assert(rc_status(text, sizeof(text)) && strstr(text, ",reader:2/1"));
        rc_fs_reader = 0;
        assert(rc_status(text, sizeof(text)) && !strstr(text, ",reader:"));
        rc_armed_groups = groups;
        rc_fs_reader_test = NULL;
        rc_fs_pass_test = test_fs_native_pass;
        rc_fs_reader_passes = rc_fs_reader_yields = 0;
    }
    rc_fs_unload_all();
    assert(test_fs_unload_calls == 2 && !rc_fs_owner[1]);
    /* Status. */
    char status[3072];
    rc_armed_groups = 1u << RC_REGION;
    rc_fs_owner[1] = test_rs_vp2;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " field_stores=stores:1/1,passes:") &&
           strstr(status, ",failed:0,relisted:"));
    rc_fs_owner[1] = NULL;
    /* The stop once the world went (Exit to main menu): no X4 unload of an extra store (X4's fatal check, 5 Dec), counted
     * as abandoned=; with the world still there the unloads as before. */
    {
        rc_fs_owner[1] = test_rs_vp2;
        const unsigned unloads = test_fs_unload_calls;
        const LONG64 left = rc_fs_abandoned;
        const int installed = rc_installed;
        rc_installed = 1;
        InterlockedExchange(&rc_gone, 1);
        rc_field_stores = 1;
        rc_fs_stop();
        assert(test_fs_unload_calls == unloads && rc_fs_abandoned == left + 1 && !rc_field_stores &&
               rc_fs_owner[1] == test_rs_vp2);
        rc_field_stores = 1;
        assert(rc_status(status, sizeof(status)) > 0 && strstr(status, ",abandoned:"));
        InterlockedExchange(&rc_gone, 0);
        rc_universe = NULL;
        rc_fs_stop();
        assert(test_fs_unload_calls == unloads + 1 && rc_fs_abandoned == left + 1 && !rc_fs_owner[1] &&
               !rc_field_stores);
        rc_installed = installed;
        rc_field_stores = 1;
        rc_fs_abandoned = left;
    }
    rc_field_stores = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " field_stores=off"));
    rc_armed_groups = 0;
    /* Cleanup. */
    DeleteCriticalSection((CRITICAL_SECTION *)(manager + 0x30));
    DeleteCriticalSection((CRITICAL_SECTION *)(manager + 0xc8));
    rc_fs_insert_test = NULL;
    view_points[0] = x4_component_from_pointer(saved_points[0]);
    view_points[1] = x4_component_from_pointer(saved_points[1]);
    view_ids[0] = saved_ids[0];
    view_ids[1] = saved_ids[1];
    view_count = saved_count;
    view_latched = saved_latched;
    rc_fs_new_test = NULL;
    rc_fs_unload_test = rc_fs_pass_test = rc_fs_removed_test = NULL;
    rc_fs_generate_test = NULL;
    rc_fs_exclude_test = NULL;
    rc_fs_return_test = NULL;
    rc_fs_field_out_test = NULL;
    test_fs_vp2_cluster = test_fs_cluster_b;
    rc_rsim = 0;
    rc_field_stores = 0;
    rc_fs_current = 0;
    rc_fs_cluster_id = 0;
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        rc_fs_store[i] = NULL;
        rc_fs_owner[i] = NULL;
    }
    rc_fs_made = rc_fs_passes = rc_fs_skips = rc_fs_returns = rc_fs_unloads = rc_fs_failed = rc_fs_relisted =
            0;
    *(void **)(X4P(RC_FILL_MANAGER)) = saved_manager;
    *rc_manager_camera() = NULL;
    rc_page = saved_page;
    rc_stubs = saved_stubs;
    test_rc_reset();
    puts("field stores: a store per further view point made, passed and unloaded, cells held once, exclusions per holder, records returned, removed fields, entries listed again after X4's unload, status verified");
}
static void test_rc_traffic_rows(void) {
    static __declspec(align(16)) unsigned char network[0x400], first[0x400], second[0x400], zone[0x200];
    void *const vt = test_rc_vtable;
    memcpy(zone, &vt, 8);
    *(uint64_t *)(zone + 8) = 0x777;
    memset(network, 0, sizeof(network));
    memset(first, 0, sizeof(first));
    memset(second, 0, sizeof(second));
    *(void **)(first + 0x100) = zone;
    *(void **)(second + 0x100) = zone;
    *(void **)(network + 0x40) = first;
    *(uint64_t *)(network + 0x368) = 100;
    *(void **)(network + 0x48) = second;
    *(uint64_t *)(network + 0x370) = 1;
    unsigned char *objects[4];
    assert(tq_objects(network, objects, 4) == 2 && objects[0] == first && objects[1] == second);
    static unsigned char *outside[2];
    outside[0] = second;
    outside[1] = first; /* a separate array when the capacity is not 100 */
    *(uint64_t *)(network + 0x368) = 4;
    *(void **)(network + 0x48) = outside;
    *(uint64_t *)(network + 0x370) = 2;
    assert(tq_objects(network, objects, 4) == 3 && objects[1] == second && objects[2] == first);
    *(uint64_t *)(network + 0x368) = 100;
    *(void **)(network + 0x48) = second;
    *(uint64_t *)(network + 0x370) = 1;
    tq_reset();
    tq_sim_native = test_tq_sim;
    tq_check_native = test_tq_check;
    tq_late_native = test_tq_late;
    const LONG64 rows = rc_pick_rows;
    const unsigned ticks = rc_pick_rows_ticks;
    const uint64_t issued = stats.issued;
    rc_pick_rows_ticks = 10;
    stats.issued = 4;
    /* The first count is growth from nothing; none since then; Zone::Move's own queue; then growth outside it. */
    *(uint64_t *)(first + 0x2b8) = 2;
    assert(tq_check(network, zone) == 1 && test_tq_checks == 1 && tq_outside_count == 1 &&
           rc_pick_rows == rows + 1);
    assert(tq_check(network, zone) == 1 && tq_outside_count == 1 && rc_pick_rows == rows + 1);
    test_tq_grow = second;
    tq_sim(network, zone);
    assert(test_tq_sims == 1 && tq_sim_count == 1 && tq_outside_count == 1 && rc_pick_rows == rows + 2);
    const rc_pick_row_t *r = &rc_pick_ring[(uint64_t)(rows + 1) % RC_PICK_ROWS];
    assert(r->site == 0x10cu && r->a == 0 && r->b == 1 && r->pend == 1 && r->tick == 4 &&
           r->runtime == 0x777);
    ++*(uint64_t *)(first + 0x2b8);
    test_tq_grow = NULL;
    tq_sim(network, zone);
    assert(tq_outside_count == 2 && tq_sim_count == 1);
    r = &rc_pick_ring[(uint64_t)(rows + 2) % RC_PICK_ROWS];
    assert(r->site == 0x10du && r->a == 2 && r->b == 3 && r->pend == 0);
    --*(uint64_t *)(first + 0x2b8);
    assert(tq_check(network, zone) == 1 && tq_outside_count == 2); /* shrinking is no row */
    /* The render pass: the late queue with the record's ID; the early queue only for a tracked member not yet queued. */
    static uint64_t record[2] = {0x123456789aULL, 0};
    void *slot = NULL;
    assert(tq_late(first + 0x290, &slot, record) == &slot && slot == record && test_tq_lates == 1 &&
           tq_late_count == 1);
    r = &rc_pick_ring[(uint64_t)(rows + 3) % RC_PICK_ROWS];
    assert(r->site == 0x10bu && r->a == 0x3456789au && r->runtime == 0x777);
    static void *member_vt[10];
    member_vt[9] = (void *)test_tq_member;
    static unsigned char member[0x20];
    void *mv = member_vt;
    memcpy(member, &mv, 8);
    *(uint64_t *)(member + 8) = 0x55;
    assert(tq_tracked(member, first + 0x290, first + 0x290) == 1 && tq_early_count == 1);
    r = &rc_pick_ring[(uint64_t)(rows + 4) % RC_PICK_ROWS];
    assert(r->site == 0x10au && r->a == 0x55 && r->b == 1);
    assert(tq_tracked(member, &slot, first + 0x290) == 1 && tq_early_count == 1); /* already queued */
    test_tq_member_says = 0;
    assert(!tq_tracked(member, first + 0x290, first + 0x290) && tq_early_count == 1);
    test_tq_member_says = 1;
    stats.issued = 11;
    assert(tq_late(first + 0x290, &slot, record) == &slot &&
           rc_pick_rows == rows + 5); /* rows only within the ticks */
    /* The thunk. */
    unsigned char code[0x80];
    void *word;
    assert(tq_early_stub_bytes(code) == 50 && !memcmp(code, "\x48\x89\xda\x4d\x89\xf0\x48\xb8", 8));
    memcpy(&word, code + 8, 8);
    assert(word == (void *)tq_tracked);
    assert(!memcmp(code + 16, "\xff\xd0\x84\xc0\x74\x0e\xff\x25\0\0\0\0", 12));
    memcpy(&word, code + 28, 8);
    assert(word == X4P(TQ_EARLY_TRACKED));
    memcpy(&word, code + 42, 8);
    assert(word == X4P(TQ_EARLY_UNTRACKED));
    /* Status. */
    char status[3072];
    const unsigned saved_armed = rc_armed_groups;
    rc_armed_groups = 1u << RC_TRAFFIC_ROWS;
    assert(rc_status(status, sizeof(status)) > 0 &&
           strstr(status, " traffic_rows=early:1,late:2,sim:1,outside:2 "));
    rc_armed_groups = 0;
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " traffic_rows=off "));
    rc_armed_groups = saved_armed;
    /* The arrival test's row (site 113): the call passes through; with rows on, place - ship and the three float words. */
    {
        __declspec(align(16)) float frame[32];
        memset(frame, 0, sizeof(frame));
        frame[0] = 10.0f;
        frame[1] = 20.0f;
        frame[2] = 30.0f;
        static unsigned char ship[32];
        rc_pick_rows_ticks = 10;
        rc_pick_rows_from = 0;
        stats.issued = 4;
        const LONG64 before = rc_pick_rows;
        tq_arrive_native = test_tq_arrive;
        tq_arrive_count = 0;
        tq_arrive(ship, frame + 16, 2.5, (void *)7, 0);
        assert(test_tq_arrive_calls == 1 && frame[16] == 4.0f && tq_arrive_count == 1 &&
               rc_pick_rows == before + 1);
        const rc_pick_row_t *r = &rc_pick_ring[(uint64_t)before % RC_PICK_ROWS];
        float at;
        memcpy(&at, &r->a, 4);
        assert(r->site == 0x113u && r->has_pos && r->pos[0] == 6.0f && r->pos[1] == 15.0f &&
               r->pos[2] == 24.0f && r->has_ab && at == 2.5f);
        const LONG held = (LONG)rc_pick_rows_ticks;
        rc_pick_rows_ticks = 0;
        tq_arrive(ship, frame + 16, 2.5, (void *)7, 0);
        assert(test_tq_arrive_calls == 2 && tq_arrive_count == 1);
        rc_pick_rows_ticks = (unsigned)held; /* rows off: nothing recorded */
        tq_arrive_native = NULL;
        tq_arrive_count = 0;
    }
    tq_sim_native = NULL;
    tq_check_native = NULL;
    tq_late_native = NULL;
    tq_reset();
    rc_pick_rows = rows;
    rc_pick_rows_ticks = ticks;
    stats.issued = issued;
    puts("traffic rows: network objects, growth inside and outside Zone::Move, render late and early queue, thunk and status verified");
}
/* traffic_pass: the pass per view point, the calls per mode and thread, the relative transform, the hook's thunk, status. */
static int test_tp_calls, test_tp_places, test_tp_filters, test_tp_draws, test_tp_natives;
static DWORD test_tp_inside;
static void *test_tp_view;
static struct {
    LONG64 skip, only;
    double time;
} test_tp_hook;
/* The mark is on this thread's stack, below the caller's local and near enough for the stubs. */
static int test_tp_marked(LONG64 mark, const void *local) {
    return mark && (uintptr_t)local - (uintptr_t)mark < X4_TRAFFIC_STACK_SPAN;
}
static void test_tp_traffic(void *network, void *zone, void *view) {
    (void)zone;
    ++test_tp_calls;
    test_tp_inside = tp_thread;
    test_tp_hook.skip = tp_render_state.skip;
    test_tp_hook.only = tp_render_state.only;
    test_tp_view = view;
    unsigned char *first = *(unsigned char **)((unsigned char *)network + 0x40);
    if (first) {
        memcpy(&test_tp_hook.time, first + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
        const double now = 99.0;
        memcpy(first + 0xe8, &now, 8);
    }
}
static void test_tp_place(void *a, void *b, void *c, void *d) {
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    ++test_tp_places;
}
/* A craft of the traffic whose zone changes: X4's write (0x6e59b0) and its order that turns the numbers. */
static __declspec(align(16)) unsigned char test_tset_craft[0x300], test_tset_controller[0x80],
        test_tset_agent[0xf00], test_tset_zones[2][0x80];
static int test_tset_gone;
static unsigned char *test_tset_component(uint64_t id) {
    return !test_tset_gone && id == 0xc1 ? test_tset_craft : NULL;
}
static float *test_tset_target(unsigned bank) {
    return (float *)(void *)(test_tset_agent + 0xad0 + bank * 0x1a0 + 0xd0);
}
static void test_tset_write(void *craft, void *pos, void *posrot, void *carrier) {
    (void)carrier;
    assert(craft == test_tset_craft);
    const uint32_t bank = *(uint32_t *)(X4P(0x38f4ee4));
    memcpy(test_tset_target(bank), pos, 64);
    memcpy(test_tset_target(bank) + 16, posrot, 64);
}
/* The agent counts in zone `to` from now on; the order turns both banks when it says so. */
static void test_tset_order(uint64_t to, float shift) {
    memcpy(test_tset_agent + 0xef8, &to, 8);
    for (unsigned bank = 0; bank < 2; bank++) {
        test_tset_target(bank)[0] += shift;
        test_tset_target(bank)[16] += shift;
    }
}
static void test_rc_traffic_settle(void) {
    static const uint64_t ids[2] = {0xa1, 0xb2}, craft_id = 0xc1;
    const tp_place_fn place = tp_place_native;
    const uint32_t read_bank = *(uint32_t *)(X4P(0x38f4ee4));
    void *const pointers[6] = {test_tset_zones[0], test_tset_controller, X4P(0x2c51158), test_tset_craft,
                               test_tset_agent, test_tset_agent + 0xad0};
    memcpy(test_tset_craft + 0x8, &craft_id, 8);
    memcpy(test_tset_craft + 0x70, &pointers[0], 8);
    memcpy(test_tset_craft + 0x200, &pointers[1], 8);
    memcpy(test_tset_controller, &pointers[2], 8);
    memcpy(test_tset_controller + 0x28, &pointers[3], 8);
    memcpy(test_tset_controller + 0x40, &pointers[4], 8);
    memcpy(test_tset_controller + 0x30, &pointers[5], 8);
    for (unsigned k = 0; k < 2; k++) {
        memcpy(test_tset_zones[k] + 0x8, &ids[k], 8);
    }
    float pos[16] = {7, 1, 2}, after[16] = {9, 1, 2};
    char status[1200];
    tp_place_native = test_tset_write;
    tp_component_native = test_tset_component;
    for (uint32_t bank = 0; bank < 2; bank++) {
        *(uint32_t *)(X4P(0x38f4ee4)) = bank;
        /* In its own zone: nothing is kept, nothing is written once more. */
        tp_reset();
        tp_mode = TP_VIEW;
        tp_thread = GetCurrentThreadId();
        void *zone = test_tset_zones[0];
        memcpy(test_tset_craft + 0x70, &zone, 8);
        test_tset_order(ids[0], 0);
        tp_place_a(test_tset_craft, pos, after, NULL);
        test_tset_target(bank)[0] = 70;
        tp_settle();
        assert(test_tset_target(bank)[0] == 70 && !tp_turned_kept);
        /* Another zone since this step's event: the order turns the new target once more; it is put right. */
        zone = test_tset_zones[1];
        memcpy(test_tset_craft + 0x70, &zone, 8);
        tp_place_b(test_tset_craft, pos, after, NULL);
        test_tset_order(ids[1], 3000);
        assert(test_tset_target(bank)[0] == 3007);
        test_tset_target(1 - bank)[0] = 55;
        tp_settle();
        assert(test_tset_target(bank)[0] == 7 && test_tset_target(bank)[16] == 9 &&
               test_tset_target(1 - bank)[0] == 55);
        assert(tp_turned_kept == 1 && tp_turned_righted == 1 && !tp_turned_left &&
               (LONG64)tp_turned_metres == 3000);
        tp_settle(); /* once only */
        assert(tp_turned_kept == 1);
        /* An order that turns nothing (a warp to a given place): the numbers are right and stay. */
        test_tset_order(ids[0], 0);
        tp_place_a(test_tset_craft, pos, after, NULL);
        test_tset_order(ids[1], 0);
        tp_settle();
        assert(test_tset_target(bank)[0] == 7 && tp_turned_kept == 2 && tp_turned_righted == 1);
        /* Never told (it hangs in something that is no zone of its own), or gone: left alone. */
        test_tset_order(ids[0], 0);
        tp_place_a(test_tset_craft, pos, after, NULL);
        test_tset_target(bank)[0] = 71;
        tp_settle();
        assert(test_tset_target(bank)[0] == 71 && tp_turned_left == 1);
        tp_place_a(test_tset_craft, pos, after, NULL);
        test_tset_gone = 1;
        test_tset_order(ids[1], 3000);
        tp_settle();
        test_tset_gone = 0;
        assert(test_tset_target(bank)[0] == 3007 && tp_turned_left == 2 && tp_turned_righted == 1);
        /* The picture's own call places nothing in 'view' and keeps nothing; a full list counts. */
        test_tset_order(ids[0], 0);
        tp_thread = 0;
        tp_place_a(test_tset_craft, pos, after, NULL);
        tp_thread = GetCurrentThreadId();
        tp_settle();
        assert(tp_turned_kept == 4);
        for (unsigned k = 0; k < TP_KEPT + 3; k++) {
            tp_place_a(test_tset_craft, pos, after, NULL);
        }
        tp_settle();
        assert(tp_turned_kept == 4 + (LONG64)TP_KEPT && tp_turned_full == 3);
        tp_status(status, sizeof(status));
        char want[80];
        snprintf(want, sizeof(want), ",turned:1/%u/%u/3/3000@", 4 + TP_KEPT, 2 + TP_KEPT);
        assert(strstr(status, want));
    }
    *(uint32_t *)(X4P(0x38f4ee4)) = read_bank;
    tp_component_native = NULL;
    tp_place_native = place;
    tp_thread = 0;
    tp_reset();
    puts("traffic pass: a target written before the order that turns its craft's numbers is put right behind it");
}
static void *test_tp_filter(void *a, void *b, double c, double d, double e, void *f) {
    (void)b;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    ++test_tp_filters;
    return a;
}
static void *test_tp_near_zone;
static int test_tp_near_copy;
static char test_tp_near(void *zone, char copy) {
    test_tp_near_zone = zone;
    test_tp_near_copy = copy;
    return 5;
}
static void test_tp_draw(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, uint64_t g,
                         uint64_t h) {
    (void)a;
    (void)b;
    (void)c;
    (void)d;
    (void)e;
    (void)f;
    (void)g;
    (void)h;
    ++test_tp_draws;
}
static void *test_tp_relative(void *a, float *out, void *b, unsigned char flag) {
    (void)a;
    (void)b;
    (void)flag;
    ++test_tp_natives;
    out[0] = -1;
    return out;
}
static __declspec(align(16)) unsigned char test_tp_a[0x100], test_tp_b[0x100];
static void test_tp_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)ancestor;
    (void)flag;
    static const float a[16] = {10, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0},
                       b[16] = {4, 0, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0};
    memcpy(out, self == test_tp_a ? a : b, 64);
}
#include "x4/tests/attention/test_traffic_render.h"
static void test_rc_traffic_pass(void) {
    const unsigned saved_installed = rc_installed_groups;
    void *const saved_zone_parent = *(void **)(test_rc_zone + 0x70);
    void *const vt = test_rc_vtable;
    test_rc_vtable[0x11e8 / 8] = (void *)test_rc_is_class;
    memcpy(test_rc_zone, &vt, 8);
    memcpy(test_rc_sector, &vt, 8);
    *(void **)(test_rc_zone + 0x70) = test_rc_sector;
    *(void **)(test_rc_sector + 0x70) = NULL;
    memcpy(test_tp_a, &vt, 8);
    memcpy(test_tp_b, &vt, 8);
    *(void **)(test_tp_a + 0x70) = test_rc_sector;
    *(void **)(test_tp_b + 0x70) = test_rc_sector;
    tq_reset();
    tp_reset();
    tq_check_native = test_tq_check;
    tp_traffic_native = test_tp_traffic;
    tp_place_native = test_tp_place;
    tp_filter_native = test_tp_filter;
    tp_draw_native = test_tp_draw;
    tq_late_native = test_tq_late;
    tp_relative_native = test_tp_relative;
    rc_gtr_native = test_tp_gtr;
    /* The camera 0x82f1e0 compares with: the cutscene manager's, else the universe's; the stand-ins once traffic_views is in. */
    static __declspec(align(16)) unsigned char manager[0x100], universe[0x400];
    static unsigned char camera_a, camera_b;
    void *const saved_cut = *(void **)(X4P(RC_CUTSCENE)), *const saved_uni = *(void **)(X4P(RC_UNIVERSE));
    *(void **)(X4P(RC_CUTSCENE)) = manager;
    *(void **)(X4P(RC_UNIVERSE)) = universe;
    rc_installed_groups = 0;
    *(void **)(manager + 0xb0) = NULL;
    *(void **)(universe + 0x3d0) = &camera_b;
    assert(tp_camera() == &camera_b);
    *(void **)(manager + 0xb0) = &camera_a;
    assert(tp_camera() == &camera_a);
    test_rc_pages();
    rc_installed_groups = 1u << RC_TRAFFIC_VIEWS;
    *rc_manager_camera() = NULL;
    *rc_shadow_camera() = &camera_b;
    assert(tp_camera() == &camera_b);
    *rc_manager_camera() = &camera_a;
    assert(tp_camera() == &camera_a);
    *rc_manager_camera() = NULL;
    *rc_shadow_camera() = NULL;
    rc_installed_groups = 0;
    /* The pass runs at the check, after it passes, with the pass group in: one call per view point in the zone's sector. */
    static __declspec(align(16)) unsigned char network[0x400];
    static unsigned char point_a, point_b;
    memset(network, 0, sizeof(network));
    *(int32_t *)(test_rc_zone + 0x1ec) = 8;
    const LONG saved_count = rc_shape_count;
    rc_shape_points[0] = &point_a;
    rc_shape_sectors[0] = test_rc_sector;
    rc_shape_points[1] = &point_b;
    rc_shape_sectors[1] = test_rc_zone;
    InterlockedExchange(&rc_shape_count, 2);
    tp_mode = TP_OBSERVE;
    assert(tq_check(network, test_rc_zone) == 1 && !test_tp_calls); /* the group is not in */
    rc_installed_groups = 1u << RC_TRAFFIC_PASS;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 1 && tp_zones == 1 && tp_calls == 1 &&
           !tp_thread);
    assert(test_tp_inside == GetCurrentThreadId() && test_tp_view == &tp_views[0] &&
           tp_views[0].slot[0] == tp_eyes[0] && tp_views[0].slot[1] == &point_a);
    assert(tp_views[0].slot[0x12] == &camera_a);
    for (unsigned k = 0; k < 0x90; k++) {
        assert(!tp_eyes[0][k]);
    }
    rc_shape_sectors[1] = test_rc_sector;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 3 && tp_zones == 2 &&
           test_tp_view == &tp_views[1]);
    *(int32_t *)(test_rc_zone + 0x1ec) = 7;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 5 && tp_zones == 3);
    *(int32_t *)(test_rc_zone + 0x1ec) = 8; /* any attention */
    tp_mode = TP_OFF;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 5);
    tp_mode = TP_OBSERVE;
    tp_thread = GetCurrentThreadId();
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 5);
    tp_thread = 0; /* never nested */
    /* 'observe' puts the objects' last update times back and skips the hook; 'view' keeps the pass's time and runs it. */
    static __declspec(align(16)) unsigned char object[0x400];
    memset(object, 0, sizeof(object));
    *(void **)(network + 0x40) = object;
    const double before = 5.0;
    double after;
    memcpy(object + 0xe8, &before, 8);
    rc_shape_sectors[1] = test_rc_zone;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 6 &&
           test_tp_marked(test_tp_hook.skip, &after) && !tp_render_state.skip);
    assert(!test_tp_hook.only && !tp_render_state.only);
    memcpy(&after, object + 0xe8, 8);
    assert(after == 5.0);
    tp_mode = TP_VIEW;
    assert(tq_check(network, test_rc_zone) == 1 && test_tp_calls == 7 && !test_tp_hook.skip);
    assert(test_tp_marked(test_tp_hook.only, &after) && tp_render_state.only == 1);
    memcpy(&after, object + 0xe8, 8);
    assert(after == 99.0);
    test_tp_render(network, object);
    *(void **)(network + 0x40) = NULL;
    rc_shape_sectors[1] = test_rc_sector;
    /* The writing calls per mode, ours (this thread in the pass) or the render pass's. */
    static void *tree_header;
    static uint64_t record[2] = {0x77, 0};
    void *slot = NULL;
    static void *member_vt[10];
    member_vt[9] = (void *)test_tq_member;
    static unsigned char member[0x20];
    void *mv = member_vt;
    memcpy(member, &mv, 8);
    for (int mode = TP_OBSERVE; mode <= TP_VIEW; mode++) {
        for (int ours = 0; ours < 2; ours++) {
            tp_mode = mode;
            tp_thread = ours ? GetCurrentThreadId() : 0;
            const int skip = ours ? mode == TP_OBSERVE : mode == TP_VIEW;
            const int places = test_tp_places, filters = test_tp_filters, draws = test_tp_draws,
                      lates = test_tq_lates;
            tp_place_a(NULL, NULL, NULL, NULL);
            tp_place_b(NULL, NULL, NULL, NULL);
            assert(test_tp_places == places + (skip ? 0 : 2));
            assert(tp_filter_call(&slot, NULL, 0, 0, 0, NULL) == (skip ? NULL : (void *)&slot) &&
                   test_tp_filters == filters + (skip ? 0 : 1));
            tp_draw(0, 0, 0, 0, 0, 0, 0, 0);
            assert(test_tp_draws == draws + (ours ? 0 : 1));
            slot = NULL;
            assert(tq_late(&tree_header, &slot, record) == &slot);
            if (ours && mode == TP_OBSERVE) {
                assert(slot == &tree_header && test_tq_lates == lates);
            } else {
                assert(slot == record && test_tq_lates == lates + 1);
            }
            test_tq_member_says = 0;
            assert(!tq_tracked(member, &tree_header, &tree_header));
            test_tq_member_says = 1;
            assert(tq_tracked(member, &slot, &tree_header) == 1);
            assert(tq_tracked(member, &tree_header, &tree_header) == (skip ? 0 : 1));
        }
    }
    assert(tp_late[1] == 2 && tp_late[0] == 2 && tq_late_count == 2 && tp_early[1] == 2 && tp_early[0] == 2 &&
           tq_early_count == 2);
    assert(tp_place[1] == 2 && tp_place[0] == 2 && tp_place_skipped == 4 && tp_filter[1] == 1 &&
           tp_filter[0] == 1 && tp_filter_skipped == 2 && tp_draw_skipped == 2);
    /* The relative transform: ours from the simulation in the common cluster, a's frame in b's; else native. */
    float out[16];
    tp_thread = 0;
    assert(tp_relative_a(test_tp_a, out, test_tp_b, 0) == out && out[0] == -1 && test_tp_natives == 1);
    tp_thread = GetCurrentThreadId();
    assert(tp_relative_b(test_tp_a, out, test_tp_b, 0) == out && test_tp_natives == 1 && tp_relative == 1);
    static const float expected[16] = {0, -6, 0, 0, 0, -1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0};
    assert(!memcmp(out, expected, sizeof(expected)));
    static void *none_vt[0x11e8 / 8 + 1];
    void *nv = none_vt;
    memcpy(test_tp_b, &nv, 8); /* b outside a's cluster: native */
    assert(tp_relative_c(test_tp_a, out, test_tp_b, 0) == out && test_tp_natives == 2);
    tp_thread = 0;
    test_tp_hook_code();
    /* Is a player near this zone: the simulation asks the zone itself, whatever the picture's two copies of its level say
     * (a late joiner's still held its load's); the picture's own question stays X4's. */
    tp_near_native = test_tp_near;
    for (unsigned apart = 0; apart < 3; apart++) {
        *(int32_t *)(test_rc_zone + 0x118) = apart == 1 ? 4 : 8;
        *(int32_t *)(test_rc_zone + 0x198) = apart == 2 ? 4 : 8;
        const LONG64 calls = rc_stub_calls[TP_NEAR_CALL], tasks = rc_stub_calls[TP_NEAR_CALL + 1];
        tp_mode = TP_VIEW;
        tp_thread = GetCurrentThreadId();
        test_tp_near_copy = 9;
        assert(tp_near_view(test_rc_zone, 1) == 5 && test_tp_near_zone == test_rc_zone && !test_tp_near_copy);
        tp_thread = 0;
        assert(tp_near_view(test_rc_zone, 1) == 5 && test_tp_near_copy == 1);
        test_tp_near_copy = 9;
        assert(tp_near_task(test_rc_zone, 1) == 5 && !test_tp_near_copy);
        tp_mode = TP_OFF;
        assert(tp_near_task(test_rc_zone, 1) == 5 && test_tp_near_copy == 1);
        assert(rc_stub_calls[TP_NEAR_CALL] == calls + 2 && rc_stub_calls[TP_NEAR_CALL + 1] == tasks + 2);
        assert(tp_near == 2 * (LONG64)(apart + 1) && tp_near_apart == 2 * (LONG64)apart);
    }
    tp_near_native = NULL;
    assert(rc_calls[TP_NEAR_CALL].rva == 0x82f207u && rc_calls[TP_NEAR_CALL + 1].rva == 0x8c0b0bu &&
           rc_calls[TP_NEAR_CALL].target == 0x83ef20u && rc_calls[TP_NEAR_CALL + 1].target == 0x83ef20u);
    /* Status. */
    char status[600];
    tp_mode = TP_VIEW;
    tp_status(status, sizeof(status));
    assert(strstr(
            status,
            "view,zones:5,calls:7,late:2/2,early:2/2,place:2/2/4,turned:0/0/0/0/0@0,filter:1/1/2,draw_skip:2,relative:1,grown:0,near:6/4,"));
    assert(strstr(status, ",render:2/1/0,still:2/0/0,own:0/0,quiet:"));
    test_tp_switch();
    test_tp_members();
    test_tp_lanes();
    tp_reset();
    tp_status(status, sizeof(status));
    assert(!strcmp(status, "off"));
    tq_check_native = NULL;
    tq_late_native = NULL;
    tp_traffic_native = NULL;
    tp_place_native = NULL;
    test_rc_traffic_settle();
    tp_filter_native = NULL;
    tp_draw_native = NULL;
    tp_relative_native = NULL;
    rc_gtr_native = NULL;
    InterlockedExchange(&rc_shape_count, saved_count);
    rc_shape_points[0] = rc_shape_points[1] = NULL;
    tq_reset();
    *(void **)(X4P(RC_CUTSCENE)) = saved_cut;
    *(void **)(X4P(RC_UNIVERSE)) = saved_uni;
    *(void **)(test_rc_zone + 0x70) = saved_zone_parent;
    rc_installed_groups = saved_installed;
    puts("traffic pass camera, per view point calls, writes per mode and thread, relative transform, hook thunk and status verified");
}
#include "x4/tests/attention/test_traffic_keep.h"
/* Stand-ins 2..7: a third to an eighth sector's first view point get a stand-in of their own when allowed. */
static __declspec(align(16)) unsigned char test_rcs_ship_c[0x200], test_rcs_sector_c[0x200],
        test_rcs_ship_d[0x200], test_rcs_sector_d[0x200];
static __declspec(align(16)) unsigned char test_rcs_more_ships[4][0x200],
        test_rcs_more_sectors[4][0x200]; /* sectors 5..8 */
static void *test_rcs_vtable[0x11e8 / 8 + 1];
static char test_rcs_class(void *o, int klass) {
    if (klass == 0x58 && (o == test_rcs_sector_c || o == test_rcs_sector_d)) {
        return 1;
    }
    for (unsigned i = 0; i < 4; i++) {
        if (klass == 0x58 && o == test_rcs_more_sectors[i]) {
            return 1;
        }
    }
    return test_rcp_class(o, klass);
}
static unsigned char **test_ss_objs_ptr;
static float (*test_ss_pos_ptr)[3];
static void test_ss_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)ancestor;
    (void)flag;
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    assert(!memcmp(out, identity, sizeof(identity)));
    for (unsigned i = 0; i < 7; i++) {
        if (self == test_ss_objs_ptr[i]) {
            out[0] = test_ss_pos_ptr[i][0];
            out[1] = test_ss_pos_ptr[i][1];
            out[2] = test_ss_pos_ptr[i][2];
            return;
        }
    }
}
static void test_rc_standins(void) {
    test_rcp_world();
    test_rcs_vtable[0x11e8 / 8] = (void *)test_rcs_class;
    void *vt = test_rcs_vtable;
    unsigned char *all[] = {test_rcs_ship_c, test_rcs_sector_c, test_rcs_ship_d, test_rcs_sector_d};
    for (unsigned i = 0; i < 4; i++) {
        memset(all[i], 0, 0x200);
        memcpy(all[i], &vt, 8);
    }
    void *sc = test_rcs_sector_c, *sd = test_rcs_sector_d, *cl = test_rcp_cluster;
    memcpy(test_rcs_ship_c + 0x70, &sc, 8);
    memcpy(test_rcs_ship_d + 0x70, &sd, 8);
    memcpy(test_rcs_sector_c + 0x70, &cl, 8);
    memcpy(test_rcs_sector_d + 0x70, &cl, 8);
    *(uint64_t *)(test_rcs_ship_c + 8) = 0x5ca83;
    *(uint64_t *)(test_rcs_ship_d + 8) = 0x5ca84;
    void *saved_points[VIEW_MAX];
    uint64_t saved_ids[VIEW_MAX];
    memcpy(saved_points, view_points, sizeof(saved_points));
    memcpy(saved_ids, view_ids, sizeof(saved_ids));
    const unsigned saved_count = view_count, saved_latched = view_latched;
    const uint64_t saved_issued = stats.issued;
    const DWORD saved_ui = ui_thread;
    const uint32_t saved_active = stats.active;
    const int saved_installed = rc_installed, saved_policy = rc_policy;
    test_rc_pages();
    rc_installed = 1;
    stats.active = 1;
    ui_thread = GetCurrentThreadId();
    view_latched = 1;
    rc_policy = 1;
    rc_more = 0;
    rc_standins_max = 2;
    view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
    view_ids[0] = 0x5ca81;
    view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
    view_ids[1] = 0x5ca82;
    view_points[2] = x4_component_from_pointer(test_rcs_ship_c);
    view_ids[2] = 0x5ca83;
    view_points[3] = x4_component_from_pointer(test_rcs_ship_d);
    view_ids[3] = 0x5ca84;
    view_count = 4;
    /* Two (the default): sectors c and d stay uncovered and answer as view point 1. */
    stats.issued = 30;
    assert(rc_frame(30) && rc_more == 0 && rc_uncovered_now == 2 && !*rc_k_manager_camera(2) &&
           !*rc_k_manager_camera(3));
    assert(rc_object_k(test_rcp_ship_b, RC_OBJ_R12) == 1 && rc_object_k(test_rcs_ship_c, RC_OBJ_R12) == 0);
    /* Arming: only before the first admitted frame, 2..VIEW_MAX, with the policy. */
    assert(!rc_standins_arm(3));
    stats.issued = 0;
    assert(!rc_standins_arm(1) && !rc_standins_arm(VIEW_MAX + 1));
    rc_policy = 0;
    assert(!rc_standins_arm(4));
    rc_policy = 1;
    assert(rc_standins_arm(4) && rc_standins_max == 4);
    stats.issued = 1;
    assert(rc_standins_arm(4) && !rc_standins_arm(3) && rc_standins_max == 4);
    stats.issued = 0; /* identical re-arm after a UI reload */
    /* Four: each further sector gets the next stand-in, its camera at its view point. */
    stats.issued = 31;
    assert(rc_frame(31) && rc_more == 2 && !rc_uncovered_now);
    void *c2 = *rc_k_manager_camera(2), *c3 = *rc_k_manager_camera(3), *p2, *s2;
    assert(c2 == rc_page + rc_k_cameras[2] && c3 == rc_page + rc_k_cameras[3]);
    memcpy(&p2, rc_page + rc_k_shadow[2] + 0x230, 8);
    memcpy(&s2, rc_page + rc_k_shadow[2] + 0x3d0, 8);
    assert(p2 == test_rcs_ship_c && s2 == c2);
    memcpy(&p2, (unsigned char *)c3 + 0x770, 8);
    assert(p2 == test_rcs_ship_d && rc_k_sector[3] == test_rcs_sector_d &&
           rc_k_cluster[3] == test_rcp_cluster);
    assert(rc_object_k(test_rcs_ship_c, RC_OBJ_R12) == 2 && rc_object_k(test_rcs_ship_d, RC_OBJ_R12) == 3 &&
           rc_object_k(test_rcp_ship_b, RC_OBJ_R12) == 1);
    assert(rc_object_k(test_rcp_ship_a, RC_OBJ_R12) == 0 && rc_object_two(test_rcs_ship_d, RC_OBJ_R12));
    assert(rc_camera_k(c2) == 2 && rc_camera_k(c3) == 3 && rc_camera_k(*rc_manager2_camera()) == 1 &&
           !rc_camera_k(*rc_manager_camera()) && rc_is_camera2(c3));
    unsigned site = RC_SITES;
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object == RC_OBJ_R12 && site == RC_SITES) {
            site = i;
        }
    }
    assert(site < RC_SITES && rc_pick(test_rcs_ship_d, site) == rc_page + rc_k_manager[3] &&
           rc_pick(test_rcs_ship_c, site) == rc_page + rc_k_manager[2]);
    void *answer = NULL;
    rc_camera_sector(NULL, &answer, test_rcs_ship_c);
    assert(answer == test_rcp_cluster);
    assert(rc_owned());
    /* The next frame writes the other buffer; three view points: one further stand-in, the fourth unused. */
    stats.issued = 32;
    assert(rc_frame(32) && *rc_k_manager_camera(2) == rc_page + rc_k_cameras[2] + RC_CAMERA_SIZE);
    view_count = 3;
    stats.issued = 33;
    assert(rc_frame(33) && rc_more == 1 && !*rc_k_manager_camera(3) &&
           rc_object_k(test_rcs_ship_d, RC_OBJ_R12) == 0);
    memcpy(&p2, rc_page + rc_k_shadow[3] + 0x230, 8);
    assert(p2 == *rc_shadow_player());
    /* Two view points in one further sector: the first in slot order holds it. */
    view_points[3] = x4_component_from_pointer(test_rcs_ship_c);
    view_ids[3] = 0x5ca83;
    view_count = 4;
    stats.issued = 34;
    assert(rc_frame(34) && rc_more == 1);
    char status[3072];
    assert(rc_status(status, sizeof(status)) > 0 && strstr(status, " standins=3/4 "));
    /* View point 2 in view point 1's sector: no further stand-ins either. */
    view_points[1] = x4_component_from_pointer(test_rcp_ship_a);
    view_points[2] = x4_component_from_pointer(test_rcp_ship_a);
    view_count = 3;
    stats.issued = 35;
    assert(rc_frame(35) && rc_more == 0);
    /* Eight view points in eight sectors (more than four players): stand-ins 4..7 in the page's further blocks, each the
     * first view point of its sector; with four stand-ins allowed the fifth further sector stays uncovered. */
    {
        for (unsigned i = 0; i < 4; i++) {
            unsigned char *ship = test_rcs_more_ships[i], *sector = test_rcs_more_sectors[i];
            void *s = sector;
            memset(ship, 0, 0x200);
            memset(sector, 0, 0x200);
            memcpy(ship, &vt, 8);
            memcpy(sector, &vt, 8);
            memcpy(ship + 0x70, &s, 8);
            memcpy(sector + 0x70, &cl, 8);
            *(uint64_t *)(ship + 8) = 0x5ca85u + i;
        }
        view_points[0] = x4_component_from_pointer(test_rcp_ship_a);
        view_ids[0] = 0x5ca81;
        view_points[1] = x4_component_from_pointer(test_rcp_ship_b);
        view_ids[1] = 0x5ca82;
        view_points[2] = x4_component_from_pointer(test_rcs_ship_c);
        view_ids[2] = 0x5ca83;
        view_points[3] = x4_component_from_pointer(test_rcs_ship_d);
        view_ids[3] = 0x5ca84;
        for (unsigned i = 0; i < 4; i++) {
            view_points[4 + i] = x4_component_from_pointer(test_rcs_more_ships[i]);
            view_ids[4 + i] = 0x5ca85u + i;
        }
        view_count = VIEW_MAX;
        rc_standins_max = VIEW_MAX;
        stats.issued = 36;
        assert(rc_frame(36) && rc_more == (LONG)VIEW_MAX - 2 && !rc_uncovered_now);
        for (unsigned k = 4; k < VIEW_MAX; k++) {
            void *ck = *rc_k_manager_camera(k), *p = NULL, *c = NULL;
            assert(ck == rc_page + rc_k_cameras[k] && rc_camera_k(ck) == (int)k &&
                   rc_k_sector[k] == test_rcs_more_sectors[k - 4]);
            memcpy(&p, rc_page + rc_k_shadow[k] + 0x230, 8);
            memcpy(&c, rc_page + rc_k_shadow[k] + 0x3d0, 8);
            assert(p == test_rcs_more_ships[k - 4] && c == ck);
            assert(rc_object_k(test_rcs_more_ships[k - 4], RC_OBJ_R12) == (int)k &&
                   rc_k_cluster_of(k) == test_rcp_cluster);
            assert(rc_k_manager[k] >= 0xa000u && rc_k_manager[k] + 0xb8u <= rc_k_shadow[k] &&
                   rc_k_shadow[k] + 0x3d8u <= rc_k_cameras[k] &&
                   rc_k_cameras[k] + 2u * RC_CAMERA_SIZE <=
                           (k + 1u < VIEW_MAX ? rc_k_manager[k + 1] : RC_PAGE_SIZE));
        }
        assert(rc_owned());
        rc_standins_max = 4;
        view_count = 5;
        stats.issued = 37;
        assert(rc_frame(37) && rc_more == 2 && rc_uncovered_now == 1 && !*rc_k_manager_camera(4) &&
               !rc_object_k(test_rcs_more_ships[0], RC_OBJ_R12));
    }
    /* Same-sector nearest stand-in (live report: players 38.3 km apart in the same sector):
     * station/traffic objects near P1 pick stand-in 0, objects near P2 pick stand-in 1, ties pick lower k,
     * 3 players in one sector or 2 in Sector A + 1 in Sector B each get a stand-in via Pass 2. */
    {
        static __declspec(align(16)) unsigned char ss_p1[0x200], ss_p2[0x200], ss_p3[0x200],
                ss_st1[0x200], ss_st2[0x200], ss_st3[0x200], ss_mid[0x200], ss_mt1[0x300], ss_mt2[0x300];
        static float ss_pos[7][3];
        static unsigned char *ss_objs[7];
        ss_objs[0] = ss_p1;
        ss_objs[1] = ss_p2;
        ss_objs[2] = ss_p3;
        ss_objs[3] = ss_st1;
        ss_objs[4] = ss_st2;
        ss_objs[5] = ss_st3;
        ss_objs[6] = ss_mid;
        void *sa = test_rcp_sector_a;
        for (unsigned i = 0; i < 7; i++) {
            memset(ss_objs[i], 0, 0x200);
            memcpy(ss_objs[i], &vt, 8);
            memcpy(ss_objs[i] + 0x70, &sa, 8);
            *(uint64_t *)(ss_objs[i] + 8) = 0x7ca01u + i;
        }
        memset(ss_mt1, 0, sizeof(ss_mt1));
        memset(ss_mt2, 0, sizeof(ss_mt2));
        void *st1 = ss_st1, *st2 = ss_st2;
        memcpy(ss_mt1 + 0x108, &st1, 8);
        memcpy(ss_mt2 + 0x108, &st2, 8);
        /* Exact reported coordinates: P1 (79178, 2222, 39055), P2 (116853, 1387, 32078) — 38.3 km apart. */
        ss_pos[0][0] = 79178.0f;
        ss_pos[0][1] = 2222.0f;
        ss_pos[0][2] = 39055.0f;
        ss_pos[1][0] = 116853.0f;
        ss_pos[1][1] = 1387.0f;
        ss_pos[1][2] = 32078.0f;
        ss_pos[2][0] = 160000.0f;
        ss_pos[2][1] = 0.0f;
        ss_pos[2][2] = 32000.0f;
        ss_pos[3][0] = 80000.0f;
        ss_pos[3][1] = 2200.0f;
        ss_pos[3][2] = 39100.0f; /* station near P1 */
        ss_pos[4][0] = 116500.0f;
        ss_pos[4][1] = 1400.0f;
        ss_pos[4][2] = 32000.0f; /* station near P2 (38.3 km from P1) */
        ss_pos[5][0] = 159500.0f;
        ss_pos[5][1] = 50.0f;
        ss_pos[5][2] = 32010.0f; /* station near P3 */
        ss_pos[6][0] = 98015.5f;
        ss_pos[6][1] = 1804.5f;
        ss_pos[6][2] = 35566.5f; /* midpoint */
        test_ss_objs_ptr = ss_objs;
        test_ss_pos_ptr = ss_pos;
        rc_gtr_native = test_ss_gtr;
        /* Case A: 2 players in Sector A, 38.3 km apart. */
        view_points[0] = x4_component_from_pointer(ss_p1);
        view_ids[0] = 0x7ca01;
        view_points[1] = x4_component_from_pointer(ss_p2);
        view_ids[1] = 0x7ca02;
        view_count = 2;
        rc_standins_max = VIEW_MAX;
        stats.issued = 38;
        assert(rc_frame(38) && rc_more == 0 && rc_vp2_sector == test_rcp_sector_a);
        assert(rc_object_k(ss_st1, RC_OBJ_R12) == 0 && rc_object_k(ss_st2, RC_OBJ_R12) == 1);
        assert(rc_object_k(ss_mt1, RC_OBJ_R12_TRAFFIC) == 0 &&
               rc_object_k(ss_mt2, RC_OBJ_R12_TRAFFIC) == 1);
        assert(rc_active_camera(ss_mt1) == *rc_manager_camera() &&
               rc_active_camera(ss_mt2) == *rc_manager2_camera());
        assert(rc_pick(ss_st1, site) == rc_page + rc_k_manager[0] &&
               rc_pick(ss_st2, site) == rc_page + rc_k_manager[1]);
        char ss_status[3072];
        assert(rc_status(ss_status, sizeof(ss_status)) > 0 && strstr(ss_status, " standins=2/8 "));
        /* Tie-breaking: exact equal distance picks lower index k = 0. */
        ss_pos[0][0] = 0.0f;
        ss_pos[0][1] = 0.0f;
        ss_pos[0][2] = 0.0f;
        ss_pos[1][0] = 1000.0f;
        ss_pos[1][1] = 0.0f;
        ss_pos[1][2] = 0.0f;
        ss_pos[6][0] = 500.0f;
        ss_pos[6][1] = 0.0f;
        ss_pos[6][2] = 0.0f;
        assert(rc_object_k(ss_mid, RC_OBJ_R12) == 0);
        /* Case B: 3 players in Sector A -> stand-in 2 allocated via Pass 2, ties between k=1 & k=2 pick 1. */
        ss_pos[2][0] = 2000.0f;
        ss_pos[2][1] = 0.0f;
        ss_pos[2][2] = 0.0f;
        ss_pos[3][0] = 50.0f;
        ss_pos[3][1] = 0.0f;
        ss_pos[3][2] = 0.0f;
        ss_pos[4][0] = 1050.0f;
        ss_pos[4][1] = 0.0f;
        ss_pos[4][2] = 0.0f;
        ss_pos[5][0] = 1950.0f;
        ss_pos[5][1] = 0.0f;
        ss_pos[5][2] = 0.0f;
        view_points[2] = x4_component_from_pointer(ss_p3);
        view_ids[2] = 0x7ca03;
        view_count = 3;
        stats.issued = 39;
        assert(rc_frame(39) && rc_more == 1 && *rc_k_manager_camera(2) != NULL &&
               rc_k_sector[2] == test_rcp_sector_a);
        assert(rc_object_k(ss_st1, RC_OBJ_R12) == 0 && rc_object_k(ss_st2, RC_OBJ_R12) == 1 &&
               rc_object_k(ss_st3, RC_OBJ_R12) == 2);
        ss_pos[6][0] = 1500.0f; /* exact midpoint between k=1 (1000) and k=2 (2000) -> picks lower k=1 */
        assert(rc_object_k(ss_mid, RC_OBJ_R12) == 1);
        assert(rc_status(ss_status, sizeof(ss_status)) > 0 && strstr(ss_status, " standins=3/8 "));
        /* Case C: 2 players in Sector A (p1, p2) + 1 player in Sector B (ship_b):
         * stand-in 0 = p1 (A), stand-in 1 = ship_b (B), stand-in 2 = p2 (A via Pass 2)! */
        view_points[0] = x4_component_from_pointer(ss_p1);
        view_ids[0] = 0x7ca01;
        view_points[1] = x4_component_from_pointer(ss_p2);
        view_ids[1] = 0x7ca02;
        view_points[2] = x4_component_from_pointer(test_rcp_ship_b);
        view_ids[2] = 0x5ca82;
        view_count = 3;
        stats.issued = 40;
        assert(rc_frame(40) && rc_more == 1 && rc_vp2_sector == test_rcp_sector_b &&
               rc_k_sector[2] == test_rcp_sector_a);
        assert(rc_object_k(ss_st1, RC_OBJ_R12) == 0 && rc_object_k(ss_st2, RC_OBJ_R12) == 2 &&
               rc_object_k(test_rcp_part_b, RC_OBJ_R12) == 1);
        assert(rc_active_camera(ss_mt2) == *rc_k_manager_camera(2));
        rc_gtr_native = NULL;
        test_ss_objs_ptr = NULL;
        test_ss_pos_ptr = NULL;
    }
    memcpy(view_points, saved_points, sizeof(saved_points));
    memcpy(view_ids, saved_ids, sizeof(saved_ids));
    view_count = saved_count;
    view_latched = saved_latched;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    rc_installed = saved_installed;
    rc_policy = saved_policy;
    rc_more = 0;
    rc_standins_max = 2;
    puts("viewpoint stand-ins: arming, further sectors in slot order, cameras and shadows, object and camera mapping, picks, buffers, status verified");
}
/* The view points' poses for the pass threads (rc_pose_latch, rc_gtr): a fake world (root, cluster, sector, two zones,
 * view point 1's ship in zone a with a turret below it, view point 2's ship in zone b), every object's own transform
 * a turn and a shift. X4's GetTransformRelativeTo stand-in composes through the common ancestor and counts each ask that
 * reaches a view point's controller from the pass thread. After a latch on the "MoveWorker", the pass thread's asks never
 * reach one: a view point in a frame of its chain is the copied matrix itself, the other cases are composed (to 1e-4). */
#define TRPO_N 8
enum {
    TRPO_ROOT,
    TRPO_CLUSTER,
    TRPO_SECTOR,
    TRPO_ZONE_A,
    TRPO_SHIP,
    TRPO_TURRET,
    TRPO_ZONE_B,
    TRPO_SHIP2
};
static unsigned char test_rpo[TRPO_N][0x80];
static float test_rpo_local[TRPO_N][16];
static volatile LONG
        test_rpo_off_asks; /* asks reaching a view point's controller from test_rpo_pass_thread */
static DWORD test_rpo_pass_thread;
static int test_rpo_index(const void *object) {
    for (int i = 0; i < TRPO_N; i++) {
        if (object == test_rpo[i]) {
            return i;
        }
    }
    return -1;
}
static void test_rpo_world(int i, float out[16]) { /* i in the root's frame */
    memcpy(out, rc_identity, 64);
    for (int k = i; k >= 0 && k != TRPO_ROOT;) {
        rc_pose_forward(out, out, test_rpo_local[k]);
        unsigned char *parent = *(unsigned char **)(test_rpo[k] + 0x70);
        k = test_rpo_index(parent);
    }
}
static void test_rpo_note(int i) {
    if ((i == TRPO_SHIP || i == TRPO_SHIP2) && GetCurrentThreadId() == test_rpo_pass_thread) {
        InterlockedIncrement(&test_rpo_off_asks);
    }
}
static void test_rpo_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)flag;
    for (int k = 0; k < 16; k++) {
        assert(out[k] == rc_identity[k]);
    }
    const int a = test_rpo_index(self), b = test_rpo_index(ancestor);
    assert(a >= 0 && b >= 0);
    /* the asks X4 makes: a's chain and b's chain below their common ancestor */
    int mine[TRPO_N], n = 0;
    for (int k = a; k >= 0; k = test_rpo_index(*(void **)(test_rpo[k] + 0x70))) {
        mine[n++] = k;
    }
    int common = -1;
    for (int k = b; k >= 0 && common < 0; k = test_rpo_index(*(void **)(test_rpo[k] + 0x70))) {
        for (int j = 0; j < n; j++) {
            if (mine[j] == k) {
                common = k;
            }
        }
        if (common < 0) {
            test_rpo_note(k);
        }
    }
    for (int j = 0; j < n && mine[j] != common; j++) {
        test_rpo_note(mine[j]);
    }
    float wa[16], wb[16];
    test_rpo_world(a, wa);
    test_rpo_world(b, wb);
    rc_pose_relative(out, wa, wb);
}
static void test_rpo_turn(float m[16], float yaw, float x, float y, float z) {
    const float c = cosf(yaw), s = sinf(yaw);
    const float t[16] = {x, y, z, 0, c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0};
    memcpy(m, t, 64);
}
static int test_rpo_near(const float a[16], const float b[16]) {
    for (int k = 0; k < 16; k++) {
        if (fabsf(a[k] - b[k]) > 1e-4f * (1.0f + fabsf(b[k]))) {
            return 0;
        }
    }
    return 1;
}
typedef struct {
    int self, ancestor;
    float out[16];
} test_rpo_ask;
static test_rpo_ask test_rpo_asks[16];
static int test_rpo_nasks;
static DWORD WINAPI test_rpo_pass(void *unused) {
    (void)unused;
    test_rpo_pass_thread = GetCurrentThreadId();
    for (int i = 0; i < test_rpo_nasks; i++) {
        rc_gtr(test_rpo[test_rpo_asks[i].self], test_rpo_asks[i].out, 1.5,
               test_rpo[test_rpo_asks[i].ancestor]);
    }
    test_rpo_pass_thread = 0;
    return 0;
}
static DWORD WINAPI test_rpo_worker(void *running) {
    return (DWORD)rc_pose_latch(1, running != NULL);
}
static DWORD test_rpo_run(LPTHREAD_START_ROUTINE fn, void *arg) {
    HANDLE h = CreateThread(NULL, 0, fn, arg, 0, NULL);
    assert(h && WaitForSingleObject(h, 10000) == WAIT_OBJECT_0);
    DWORD code = 0;
    assert(GetExitCodeThread(h, &code));
    CloseHandle(h);
    return code;
}
static void test_rpo_expect(int self, int ancestor, float out[16]) {
    float ws[16], wa[16];
    test_rpo_world(self, ws);
    test_rpo_world(ancestor, wa);
    rc_pose_relative(out, ws, wa);
}
static void test_region_camera_poses(void) {
    const int saved_installed = rc_installed;
    const DWORD saved_ui = ui_thread;
    const unsigned saved_count = view_count, saved_latched = view_latched;
    void *saved_points[2] = {x4_component_pointer(view_points[0]), x4_component_pointer(view_points[1])};
    uint64_t saved_ids[2] = {view_ids[0], view_ids[1]};
    rc_gtr_fn saved_native = rc_gtr_native;
    memset(test_rpo, 0, sizeof(test_rpo));
    static const int parent[TRPO_N] = {-1,          TRPO_ROOT, TRPO_CLUSTER, TRPO_SECTOR,
                                       TRPO_ZONE_A, TRPO_SHIP, TRPO_SECTOR,  TRPO_ZONE_B};
    for (int i = 0; i < TRPO_N; i++) {
        *(uint64_t *)(test_rpo[i] + 8) = 0x7000 + (uint64_t)i;
        *(void **)(test_rpo[i] + 0x70) = parent[i] < 0 ? NULL : test_rpo[parent[i]];
        test_rpo_turn(test_rpo_local[i], 0.3f * (float)i + 0.1f, 10.0f * (float)i + 1.0f, -3.0f * (float)i,
                      2.5f * (float)(i * i));
    }
    rc_installed = 1;
    ui_thread = GetCurrentThreadId();
    rc_gtr_native = test_rpo_gtr;
    rc_pose_reset();
    mt_pose_latches = mt_pose_skips = mt_pose_hits = mt_pose_composed = mt_pose_native = mt_pose_other_time =
            mt_pose_stale = 0;
    view_latched = 1;
    view_count = 2;
    view_points[0] = x4_component_from_pointer(test_rpo[TRPO_SHIP]);
    view_ids[0] = 0x7000 + TRPO_SHIP;
    view_points[1] = x4_component_from_pointer(test_rpo[TRPO_SHIP2]);
    view_ids[1] = 0x7000 + TRPO_SHIP2;
    static const int asks[][2] = {
            {TRPO_SHIP, TRPO_CLUSTER},   {TRPO_SHIP, TRPO_ZONE_A},    {TRPO_SHIP, TRPO_ROOT},
            {TRPO_TURRET, TRPO_CLUSTER}, {TRPO_SHIP, TRPO_ZONE_B},    {TRPO_ZONE_B, TRPO_SHIP},
            {TRPO_SHIP, TRPO_SHIP2},     {TRPO_ZONE_A, TRPO_CLUSTER}, {TRPO_TURRET, TRPO_SHIP2}};
    const int nasks = (int)(sizeof(asks) / sizeof(asks[0]));
    for (int i = 0; i < nasks; i++) {
        test_rpo_asks[i].self = asks[i][0];
        test_rpo_asks[i].ancestor = asks[i][1];
    }
    test_rpo_nasks = nasks;
    /* No copy yet: X4 answers, and the view points' controllers are asked from the pass thread. */
    test_rpo_off_asks = 0;
    test_rpo_run(test_rpo_pass, NULL);
    assert(test_rpo_off_asks > 0 && !mt_pose_hits && !mt_pose_composed);
    /* A running pass: no copy. The latch on the MoveWorker: both view points, each with its chain. */
    assert(!test_rpo_run(test_rpo_worker, (void *)1) && mt_pose_skips == 1 && rc_pose_side == -1);
    assert(test_rpo_run(test_rpo_worker, NULL) == 1 && mt_pose_latches == 1 && rc_pose_side == 0 &&
           rc_pose_thread && rc_pose_thread != GetCurrentThreadId());
    const rc_pose_copy *c = &rc_poses[0];
    assert(c->count == 2 && c->e[0].n == 5 && c->e[1].n == 5 && c->e[0].chain[4] == test_rpo[TRPO_ROOT]);
    assert(!memcmp(c->e[0].m[0], rc_identity, 64) && c->e[1].chain[1] == test_rpo[TRPO_ZONE_B]);
    /* The pass thread: no ask reaches a view point; its own frames are the copy, the rest composed. */
    test_rpo_off_asks = 0;
    test_rpo_run(test_rpo_pass, NULL);
    assert(test_rpo_off_asks == 0);
    assert(mt_pose_hits == 4 && mt_pose_composed == 4 && !mt_pose_stale && !mt_pose_native);
    assert(!memcmp(test_rpo_asks[0].out, c->e[0].m[3], 64) &&
           !memcmp(test_rpo_asks[1].out, c->e[0].m[1], 64) &&
           !memcmp(test_rpo_asks[2].out, c->e[0].m[4], 64));
    for (int i = 0; i < nasks; i++) {
        float want[16];
        test_rpo_expect(asks[i][0], asks[i][1], want);
        assert(test_rpo_near(test_rpo_asks[i].out, want));
    }
    /* The UI thread and the MoveWorker ask X4 (nothing runs beside them there). */
    {
        float m[16];
        const LONG64 hits = mt_pose_hits;
        rc_gtr(test_rpo[TRPO_SHIP], m, 1.5, test_rpo[TRPO_CLUSTER]);
        assert(mt_pose_hits == hits);
    }
    /* Moved since the latch (another zone): not in the copy's chain, X4's answer, counted. */
    *(void **)(test_rpo[TRPO_SHIP] + 0x70) = test_rpo[TRPO_ZONE_B];
    test_rpo_nasks = 1;
    test_rpo_asks[0].self = TRPO_SHIP;
    test_rpo_asks[0].ancestor = TRPO_ZONE_B;
    test_rpo_run(test_rpo_pass, NULL);
    assert(mt_pose_stale == 1);
    *(void **)(test_rpo[TRPO_SHIP] + 0x70) = test_rpo[TRPO_ZONE_A];
    /* Another object at the address (id differs): not a view point of the copy, X4's answer. */
    *(uint64_t *)(test_rpo[TRPO_SHIP2] + 8) = 0x9999;
    test_rpo_asks[0].self = TRPO_SHIP2;
    test_rpo_asks[0].ancestor = TRPO_CLUSTER;
    test_rpo_off_asks = 0;
    {
        const LONG64 hits = mt_pose_hits;
        test_rpo_run(test_rpo_pass, NULL);
        assert(mt_pose_hits == hits && test_rpo_off_asks == 1);
    }
    *(uint64_t *)(test_rpo[TRPO_SHIP2] + 8) = 0x7000 + TRPO_SHIP2;
    /* The next latch writes the other copy; a duplicate view point is copied once; reset: X4 again. */
    view_points[1] = x4_component_from_pointer(test_rpo[TRPO_SHIP]);
    view_ids[1] = 0x7000 + TRPO_SHIP;
    assert(test_rpo_run(test_rpo_worker, NULL) == 1 && rc_pose_side == 1 && rc_poses[1].count == 1);
    rc_installed = 0;
    assert(!test_rpo_run(test_rpo_worker, NULL) && rc_pose_side == 1);
    rc_installed = 1;
    rc_pose_reset();
    assert(rc_pose_side == -1 && !rc_pose_thread);
    test_rpo_asks[0].self = TRPO_SHIP;
    test_rpo_off_asks = 0;
    test_rpo_run(test_rpo_pass, NULL);
    assert(test_rpo_off_asks == 1); /* X4's answer again */
    char status[1024];
    mt_pose_latches = INT64_MAX;
    mt_pose_stale = INT64_MAX;
    assert(mt_region_status(status, sizeof(status)) > 0 &&
           strstr(status, " pose_site=0 pose=9223372036854775807/"));
    mt_pose_latches = mt_pose_skips = mt_pose_hits = mt_pose_composed = mt_pose_native = mt_pose_other_time =
            mt_pose_stale = 0;
    rc_installed = saved_installed;
    ui_thread = saved_ui;
    view_count = saved_count;
    view_latched = saved_latched;
    rc_gtr_native = saved_native;
    view_points[0] = x4_component_from_pointer(saved_points[0]);
    view_points[1] = x4_component_from_pointer(saved_points[1]);
    view_ids[0] = saved_ids[0];
    view_ids[1] = saved_ids[1];
    puts("region camera view point poses: MoveWorker copy, pass thread answers without a controller ask, composed frames, stale/foreign/busy/reset PASS");
}
static void test_region_camera_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    unsigned char *saved_page = rc_page, *saved_stubs = rc_stubs;
    rc_page = rc_stubs = NULL;
    test_rc_reset();
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0); /* every load reads 0x3d19900 or g_Universe */
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 0); /* e8 calls of the camera zone, sector and active camera */
    }
    assert(rc_pins_ok((1u << RC_GROUPS) - 1));
    /* field_fill: what the fill reproduces. The camera compare and the consumed flag, the insert, the node's free, the calls. */
    assert(!memcmp(X4P(0xeec70f), "\x48\x39\x88\x90\x00\x00\x00", 7) &&
           !memcmp(X4P(0xeec71c), "\x80\xbb\x90\x00\x00\x00\x00", 7));
    assert(!memcmp(X4P(0xeec9aa), "\x49\x8d\x4f\x50\xe8", 5) &&
           !memcmp(X4P(0xeec9c5), "\x4c\x89\x58\x08\x4c\x89\x58\x20\x49\x89\x03", 11));
    assert(!memcmp(X4P(0xeec9e2), "\x49\xc7\x47\x78\x01\x00\x00\x00\x41\xc7\x43\x18\x01\x00\x00\x00", 16));
    assert(!memcmp(X4P(0xeebed8), "\x49\xff\x4c\x24\x30\xba\xa0\x00\x00\x00", 10));
    /* region 'sim': the stand-in camera's bank parent into rcx with self 1 for 0xcd350, the sector into rcx with self 0 for
     * 0x490040, the cluster (rbx) into r8 for 0x9fcc10. */
    assert(!memcmp(X4P(0xeea9b1), "\x4a\x8b\x4c\x01\x30\x48\x85\xc9\x74\x2d\x41\xb0\x01\x48\x8d\x55", 16));
    assert(!memcmp(X4P(0xeeaa0e), "\x45\x33\xc0\x48\x8d\x55\xd8\xe8", 8) &&
           !memcmp(X4P(0xeeaa36), "\x4c\x8b\xc3\x48\x8d\x55\x70\xe8", 8));
    /* field_fill 'views' in Field::vfunc10: rsi the field from the entry on, r9 the camera zone for GetOffset and for
     * GetTransformRelativeTo, the object compared with the offset at rbp-0x49, the radius' square times 1.0201. */
    assert(!memcmp(X4P(0xedc562), "\x48\x8b\xf1", 3) && !memcmp(X4P(0xedc61b), "\x4c\x8b\x4d\x6f", 4) &&
           !memcmp(X4P(0xedc71d), "\x4c\x8b\x4d\x6f", 4));
    assert(!memcmp(X4P(0xedc731), "\x48\x8b\xcf", 3) &&
           !memcmp(X4P(0xedc739), "\x0f\x28\x54\x24\x40\x0f\x5c\x55\xb7", 9));
    assert(!memcmp(X4P(0xedc680), "\xf3\x0f\x10\x3d", 4) &&
           X4REL(0xedc688u, *(int32_t *)(X4P(0xedc684))) == RC_FV_FACTOR);
    {
        float k;
        memcpy(&k, X4P(RC_FV_FACTOR), 4);
        assert(k == 1.0201f);
    }
    /* region 'sim' in EffectField::vfunc10: the player object (r14: the universe's +0x230, a fields-group load) in rcx, the point at
     * rsp+0x40, flag 1, radius 0.0 (xmm15) on the stack. */
    assert(!memcmp(X4P(0xee0945), "\x4c\x8d\xb0\x30\x02\x00\x00", 7) &&
           !memcmp(X4P(0xee0958),
                   "\xf3\x44\x0f\x11\x7c\x24\x28\x41\xb9\x01\x00\x00\x00\x48\x8d\x54\x24\x40\x49\x8b\x0e\xe8",
                   22));
    /* field_stores: Run's two calls take the manager (rsi-0x20) and its store (rsi+0x40); the generation the entry in rcx (rbx), the
     * level's key in r13d, the store's +0x61 flag; the exclusion and the record's return get X4's store, manager+0x60. */
    assert(!memcmp(X4P(0xef3246), "\x48\x8d\x4e\xe0", 4) && !memcmp(X4P(0xef325a), "\x48\x8d\x4e\x40", 4));
    assert(!memcmp(X4P(0xeeb329), "\x0f\xb6\x46\x61", 4) ||
           !memcmp(X4P(0xeeb329), "\x41\x0f\xb6\x46\x61", 5));
    assert(!memcmp(X4P(0xeeb332), "\x44\x89\x6c\x24\x28", 5) && !memcmp(X4P(0xeeb34d), "\x48\x8b\xcb", 3));
    assert(!memcmp(X4P(0xee8fcc), "\x48\x8b\x0d", 3) && !memcmp(X4P(0xee8fd3), "\x48\x83\xc1\x60", 4) &&
           X4REL(0xee8fd3u, *(int32_t *)(X4P(0xee8fcf))) == RC_FILL_MANAGER);
    /* region_sim: 0xee7290's sector test of the cell zone: the zone in rsi from [rbp-0x78], the bank's index in rax
     * shifted, the test (all 11 bytes) and its je to the untested label; the walk's start (r12b 1), its found end (the
     * references on rbx), its none end (rax rbx from rdi, 0), the untested label, the last call before the site and the
     * walk's first test of rbx. */
    assert(!memcmp(X4P(0xee794f), "\x48\x8b\x75\x88", 4) && !memcmp(X4P(0xee799b), "\x48\xc1\xe0\x07", 4) &&
           !memcmp(X4P(RCF_ZONE_SECTOR_SITE), "\xf7\x84\x30\x1c\x01\x00\x00\x00\x00\x01\x00\x0f\x84", 13) &&
           X4REL(RCF_ZONE_SECTOR_WALK, *(int32_t *)(X4P(0xee79ac))) == RCF_ZONE_SECTOR_UNTESTED &&
           !memcmp(X4P(RCF_ZONE_SECTOR_WALK), "\x41\xb4\x01", 3) &&
           !memcmp(X4P(RCF_ZONE_SECTOR_FOUND), "\xb8\x01\x00\x00\x00\xba\x02", 7) &&
           !memcmp(X4P(RCF_ZONE_SECTOR_NONE), "\x48\x8b\xc7\x48\x89\xbd\xc0\x00\x00\x00\x48\x8b\xdf", 13) &&
           !memcmp(X4P(RCF_ZONE_SECTOR_UNTESTED), "\x45\x32\xe4", 3) &&
           !memcmp(X4P(0xee78c9), "\xff\x15", 2) && !memcmp(X4P(0xee79c7), "\x48\x85\xdb\x74\x47", 5));
    /* ... and its removed test (rax the zone from [rsp+0x48], rcx the bank's offset), reached only from 0xee7b72 right after
     * the call of 0x490040 at 0xee7b51; its two ends set what they read. */
    assert(!memcmp(X4P(RCF_ZONE_REMOVED_SITE), "\xf7\x84\x01\x1c\x01\x00\x00\x00\x00\x04\x00\x0f\x85", 13) &&
           X4REL(RCF_ZONE_REMOVED_KEEP, *(int32_t *)(X4P(0xee7e01))) == RCF_ZONE_REMOVED_SKIP &&
           !memcmp(X4P(0xee7def), "\x48\x8b\x44\x24\x48", 5) &&
           !memcmp(X4P(0xee7deb), "\x48\xc1\xe1\x07", 4) && X4P(0xee7b51)[0] == 0xe8 &&
           X4REL(0xee7b56u, *(int32_t *)(X4P(0xee7b52))) == RCF_CACHED_CLUSTER &&
           !memcmp(X4P(0xee7b72), "\x0f\x85", 2) &&
           X4REL(0xee7b78u, *(int32_t *)(X4P(0xee7b74))) == 0xee7dc7u &&
           !memcmp(X4P(RCF_ZONE_REMOVED_KEEP), "\xbb\xff\xff\xff\xff\x8b\xc3", 7) &&
           !memcmp(X4P(RCF_ZONE_REMOVED_SKIP), "\xbb\xff\xff\xff\xff\x8b\xc3", 7));
    /* field_stores' relist: X4's push of an entry onto the manager's active list (begin +0xa0, end +0xa8, capacity +0xb0,
     * lock +0xc8: the store's +0x40, +0x48, +0x50, +0x68) and its insert where the list is full. */
    assert(!memcmp(X4P(0xee7d73), "\x49\x8d\x8d\xa0\x00\x00\x00\x48\x8b\x51\x08\x48\x3b\x51\x10", 15) &&
           X4P(0xee7d9c)[0] == 0xe8 && X4REL(0xee7da1u, *(int32_t *)(X4P(0xee7d9d))) == RCF_VECTOR_INSERT &&
           !memcmp(X4P(0xee7d5b), "\x49\x8d\xb5\xc8\x00\x00\x00", 7));
    assert(!memcmp(X4P(0xedca25), "\x49\x8d\x4e\x60\x4c\x8b\xcb\x4c\x8b\xc7", 10));
    /* traffic_rows: Zone::Move's two calls (rcx the network, r14 the zone), the tracked test and its branch, the late queue's record. */
    assert(!memcmp(X4P(0x834c8d), "\x48\x85\xc9\x74\x17\x49\x8b\xd6\xe8", 9) &&
           !memcmp(X4P(0x834ca2), "\x49\x8b\x8e\xf0\x04\x00\x00\xe8", 8));
    assert(!memcmp(X4P(0x8abf21),
                   "\x48\x8b\x4e\x20\x48\x85\xc9\x74\x0a\x48\x8b\x01\xff\x50\x48\x84\xc0\x75\x12", 19));
    assert(!memcmp(X4P(0x8abf34), "\x40\x84\xff", 3) && !memcmp(X4P(0x8abf46), "\x49\x3b\xde", 3));
    assert(!memcmp(X4P(0x8ac59e), "\x4c\x8d\x85\x60\x01\x00\x00",
                   7)); /* r8 = the record, its first word the member's ID */
    /* traffic_pass: the hook's moves and call, the view's two words read, 0x82f1e0's compare with the view's camera. */
    assert(!memcmp(X4P(0x8abd6f), "\x41\x0f\x28\xd4\x48\x8b\xd6\xff\x90\x80\x00\x00\x00", 13));
    assert(!memcmp(X4P(0x82f24f), "\x49\x39\x85\x90\x00\x00\x00", 7));
    assert(!memcmp(X4P(0x8acc97), "\xf2\x45\x0f\x11\xa7\xe8\x00\x00\x00",
                   9)); /* the object's last update time: the end stub's site */
    assert(!memcmp(X4P(TP_START_SITE),
                   "\xf2\x41\x0f\x10\x97\xe8\x00\x00\x00\x66\x0f\x2f\x15", 13)); /* its read in the start test */
    assert(!memcmp(X4P(TP_START_SKIP), "\x84\xd2\x74\x13\x66\x45\x0f\x2f\xe2", 9) &&
           !memcmp(X4P(TP_END_AFTER), "\x48\x8b\x85\x58\x03\x00\x00\x48\x83\xf8\x06", 11));
    /* traffic_views: the two loads feed the compare with the view's camera (+0x90), whose result is the player-view flag. */
    assert(!memcmp(X4P(0xeec6f0), "\x48\x8b\x05", 3)); /* (field fill's load, unchanged) */
    assert(!memcmp(X4P(0x82f22b), "\x48\x85\xc0\x74\x0c\x48\x8b\x80\xb0\x00\x00\x00", 12));
    assert(!memcmp(
            X4P(0x82f243),
            "\x48\x85\xc0\x74\x07\x48\x8b\x80\xd0\x03\x00\x00\x49\x39\x85\x90\x00\x00\x00\x40\x0f\x94\xc5",
            23));
    {
        int32_t rel;
        assert(X4P(0x82f207)[0] == 0xe8);
        memcpy(&rel, X4P(0x82f208), 4);
        assert(X4REL(0x82f20c, rel) == 0x83ef20);
        assert(X4P(0x842a58)[0] == 0xe8);
        memcpy(&rel, X4P(0x842a59), 4);
        assert(X4REL(0x842a5d, rel) == 0x82f1e0);
    }
    /* An entry's +0x8e0 is the zone 0x785db0 gives at the cell's centre; the node is tested against the zone's box and the zone's activity. */
    assert(!memcmp(X4P(0xee7cea), "\x49\x8d\x8d\xe0\x08\x00\x00", 7) &&
           !memcmp(X4P(0xee78d0), "\x48\x8b\x8b\xe0\x08\x00\x00", 7));
    assert(!memcmp(X4P(0xeec95a), "\x8b\x97\xec\x01\x00\x00\x48\x8b\xcf\xff\x90\x80\x15\x00\x00", 15));
    static const struct {
        unsigned at, target;
    } fill_calls[] = {{0xeec9ae, 0xf33dd0}, {0xeec9b9, 0x6976e0}, {0xeec9dd, 0xf35460}, {0xeebee5, 0x174f310},
                      {0xeeb98a, 0xee6a80}, {0xeebf37, 0xee5b30}, {0xee6d32, 0x78a690}, {0xee7c7a, 0x785db0}};
    for (unsigned i = 0; i < sizeof(fill_calls) / sizeof(*fill_calls); i++) {
        int32_t rel;
        assert(X4P(fill_calls[i].at)[0] == 0xe8);
        memcpy(&rel, X4P(fill_calls[i].at) + 1, 4);
        assert(X4REL(fill_calls[i].at + 5, rel) == fill_calls[i].target);
    }
    /* What each load feeds: the manager's camera (+0xb0) or the player (+0x230) / player camera (+0x3d0). */
    assert(!memcmp(X4P(0xeea970), "\x4d\x8b\x81\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0xeeaa6f), "\x49\x8b\x89\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x9fcc51), "\x48\x8b\x89\xb0\x00\x00\x00", 7));
    assert(!memcmp(X4P(0xedc5f7), "\x48\x8b\x89\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x83f367), "\x4d\x8b\x80\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x8be867), "\x48\x8b\x92\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x8ab365), "\x48\x83\xb8\xb0\x00\x00\x00\x00", 8));
    assert(!memcmp(X4P(0xee087d), "\x48\x05\x30\x02\x00\x00", 6) &&
           !memcmp(X4P(0xee0945), "\x4c\x8d\xb0\x30\x02\x00\x00", 7) &&
           !memcmp(X4P(0xee28f1), "\x48\x05\x30\x02\x00\x00", 6) &&
           !memcmp(X4P(0x8ab2b3), "\x48\x05\x30\x02\x00\x00", 6));
    assert(!memcmp(X4P(0x8be7ba), "\x48\x8b\x88\xd0\x03\x00\x00", 7) &&
           !memcmp(X4P(0x8be878), "\x48\x8b\x90\xd0\x03\x00\x00", 7));
    /* Scene choice: Zone::vfunc943 returns scene A (0x38f0748) for the player's class-0x58 ancestor and B (0x38f0740)
     * for the cutscene camera's; Highway::vfunc943 the same; the three manager loads and five active-camera calls. */
    assert(X4P(0x83ff21)[0] == 0x48 && X4REL(0x83ff28u, *(int32_t *)(X4P(0x83ff24))) == 0x38f0748u &&
           X4P(0x83ff92)[0] == 0x48 && X4REL(0x83ff99u, *(int32_t *)(X4P(0x83ff95))) == 0x38f0740u);
    assert(X4REL(0x5f97ddu, *(int32_t *)(X4P(0x5f97d9))) == 0x38f0748u &&
           X4REL(0x5f981au, *(int32_t *)(X4P(0x5f9816))) == 0x38f0740u &&
           X4REL(0x5f9934u, *(int32_t *)(X4P(0x5f9930))) == 0x38f0740u);
    assert(!memcmp(X4P(0x83ff4d), "\x48\x8b\x89\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x5f971d), "\x48\x8b\x89\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x5f98eb), "\x48\x8b\x89\xb0\x00\x00\x00", 7));
    /* Highway::vfunc674: the player object (+0x230) for the sector guard, the player camera (+0x3d0) whose
     * GetOffset relative to the highway (0x5f4d7a) gives the spline parameter set by 0x5f7a50. */
    assert(!memcmp(X4P(0x5f4a91), "\x48\x05\x30\x02\x00\x00", 6) &&
           !memcmp(X4P(0x5f4d61), "\x48\x8b\x89\xd0\x03\x00\x00", 7) && X4P(0x5f4d7a)[0] == 0xe8 &&
           X4REL(0x5f4d7fu, *(int32_t *)(X4P(0x5f4d7b))) == 0x97a300u &&
           !memcmp(X4P(0x5f4d77), "\x4c\x8b\xcf", 3) && X4P(0x5f4fee)[0] == 0xe8 &&
           X4REL(0x5f4ff3u, *(int32_t *)(X4P(0x5f4fef))) == 0x5f7a50u);
    /* highway_rows: 0x5f7a50(highway rcx -> r14, parameter xmm1 -> xmm6) stores +0x560 and the spline position +0x570; its callers
     * pass the highway in rcx and the parameter in xmm1 (movaps xmm1, xmm9; mov rcx, rdi / movss xmm1, [rax]; mov rcx, rbx). */
    assert(!memcmp(X4P(0x5f7a6c), "\x0f\x28\xf1\x4c\x8b\xf1", 6) &&
           !memcmp(X4P(0x5f7aaa), "\xf3\x41\x0f\x11\xb6\x60\x05\x00\x00", 9) &&
           !memcmp(X4P(0x5f4fe7), "\x41\x0f\x28\xc9\x48\x8b\xcf", 7) &&
           !memcmp(X4P(0x9fe3f6), "\xf3\x0f\x10\x08\x48\x8b\xcb", 7));
    /* highway_speed: vfunc8 takes the ship (model+0x10 -> +0xef0) and its runtime ID (+8) into rbp, the factor comes back in xmm0, then
     * movabs rax, multiplier (0xeb0a2c, only reached by the jae at 0xeb0a10); imul rbp, rax; movabs rax, increment; add rax, rbp; ror rax, 30;
     * the low word to a float times 2^-32 times xmm0, stored at +0x80. The local tube's factor call precedes it. */
    assert(!memcmp(X4P(0xeb09e1), "\x48\x8b\x46\x10\x48\x8b\x90\xf0\x0e\x00\x00\x48\x8b\x6a\x08", 15) &&
           !memcmp(X4P(0xeb0a10), "\x73\x1a", 2) &&
           !memcmp(X4P(0xeb0a2c),
                   "\x48\xb8\x2d\x7f\x95\x4c\x2d\xf4\x51\x58\x48\x0f\xaf\xe8\x48\xb8\x4f\x81\x67\xf7\x7e\x7b\x05\x14\x48\x03\xc5\x48\xc1\xc8\x1e\x8b\xc0",
                   33) &&
           !memcmp(X4P(0xeb0a5d), "\xf3\x0f\x59\xf0\xf3\x0f\x11\xb6\x80\x00\x00\x00", 12) &&
           X4P(0xeb0a05)[0] == 0xe8 && X4REL(0xeb0a0au, *(int32_t *)(X4P(0xeb0a06))) == 0x605250u);
    assert(!memcmp(X4P(0xeb0a2c), RC_JUMP_ORIGINAL(1), 7) && rc_jumps[1].resume == 0xeb0a36u);
    /* The flight step: the ship (model+0x10 -> +0xef0) in rax, xmm1 the range, the ID into the local state [rsp+0x38], then FloatState(&state, range)
     * twice; the bump: the ship in rcx, the ID into rdx with its sign tested, xmm4 the sine, xmm1 zero, the only values live past the sine's call. */
    assert(!memcmp(X4P(0xeb0ef7), "\x48\x8b\x80\xf0\x0e\x00\x00", 7) &&
           !memcmp(X4P(0xeb0f10), "\x41\x0f\x28\xcf", 4) && !memcmp(X4P(0xeb0f19), RC_JUMP_ORIGINAL(2), 7) &&
           !memcmp(X4P(0xeb0f20), "\x24\x38\x48\x8d\x4c\x24\x38", 7) && X4P(0xeb0f27)[0] == 0xe8 &&
           X4REL(0xeb0f2cu, *(int32_t *)(X4P(0xeb0f28))) == 0x14ddc90u && X4P(0xeb0f44)[0] == 0xe8 &&
           X4REL(0xeb0f49u, *(int32_t *)(X4P(0xeb0f45))) == 0x14ddc90u);
    assert(X4P(0xeb107c)[0] == 0xe8 &&
           !memcmp(X4P(0xeb1085), "\x0f\x28\xe0\x0f\x57\xc9\x48\x8b\x88\xf0\x0e\x00\x00", 13) &&
           !memcmp(X4P(0xeb1092), RC_JUMP_ORIGINAL(3), 7) && !memcmp(X4P(0xeb1099), "\x78\x07", 2) &&
           rc_jumps[3].resume == 0xeb1099u && rc_jumps[2].resume == 0xeb0f22u);
    /* The highway frame carries the parameter: GetLocalTransform 0x5f79f0 adds +0x570, which 0x5f7a50 sets. */
    assert(*(uint64_t *)(X4P(0x2b091e0) + 0x1440) == 0x140000000ULL + x4_rva(0x5f79f0u) &&
           !memcmp(X4P(0x5f7a37), "\x0f\x58\x81\x70\x05\x00\x00", 7) &&
           !memcmp(X4P(0x5f7ac7), "\x41\x0f\x11\x86\x70\x05\x00\x00", 8));
    /* UniverseFrameUpdate: the controllable (0x9fe2e0), its class-0x33 (Highway) parent with attention >= 8, the
     * controllable again (0x9fe337), its controller transform and 0x5f7a50 (0x9fe3fd). */
    assert(!memcmp(X4P(0x9fe2dc), "\x48\x8d\x55\xd0", 4) &&
           !memcmp(X4P(0x9fe306), "\xba\x33\x00\x00\x00", 5) &&
           !memcmp(X4P(0x9fe326), "\x83\xbb\xec\x01\x00\x00\x08", 7) && X4P(0x9fe3fd)[0] == 0xe8 &&
           X4REL(0x9fe402u, *(int32_t *)(X4P(0x9fe3fe))) == 0x5f7a50u &&
           !memcmp(X4P(0x9f9dcf), "\x48\x8b\x8b\x80\x07\x00\x00", 7) &&
           !memcmp(X4P(0x9f9e11), "\x48\x8b\x9b\x70\x07\x00\x00", 7));
    /* SetParent's camera context test: g_Universe (0x6ce5cc), its player camera (+0x3d0), the camera's anchor (+0x770)
     * walked up +0x70 against the re-parented object ([rbp+0x510]), then 0x97dff0(camera, old rdi, new rbx). */
    assert(!memcmp(X4P(0x6ce5d8), "\x48\x8b\x88\xd0\x03\x00\x00", 7) &&
           !memcmp(X4P(0x6ce5e4), "\x48\x8b\x81\x70\x07\x00\x00", 7) &&
           !memcmp(X4P(0x6ce5f0), "\x48\x8b\x95\x10\x05\x00\x00", 7) &&
           !memcmp(X4P(0x6ce5fc), "\x48\x8b\x40\x70", 4) &&
           !memcmp(X4P(0x6ce607), "\x4c\x8b\xc3\x48\x8b\xd7", 6));
    /* 0x97dff0 keeps camera / old / new (rcx, rdx, r8) and checks the camera against the manager's +0xb0/+0xb8 and the player camera. */
    assert(!memcmp(X4P(0x97dff0), "\x48\x89\x54\x24\x10\x48\x89\x4c\x24\x08", 10) &&
           !memcmp(X4P(0x97e015), "\x4d\x8b\xe0\x48\x8b\xfa", 6) &&
           !memcmp(X4P(0x97e400), "\x48\x3b\x90\xb0\x00\x00\x00", 7) &&
           !memcmp(X4P(0x97e41e), "\x48\x8b\x88\xd0\x03\x00\x00", 7));
    /* Policy objects: 0x83ef20's component (r12 = rcx), 0x8ab1e0's traffic object (r12 = rcx; its zone +0x108, else +0x100),
     * 0x8be450's component (rdi, set per loop), Highway::vfunc674's highway (rdi = rcx), then never written before the sites;
     * vfunc674 compares sectors (class 0x58). The two calls' moves read r12; 0x8ab40a's r8 is set after it. */
    assert(!memcmp(X4P(0x83ef37), "\x4c\x8b\xe1", 3) && !memcmp(X4P(0x8ab217), "\x4c\x8b\xe1", 3) &&
           !memcmp(X4P(0x8be55d), "\x48\x8b\xf8", 3) && !memcmp(X4P(0x5f4a51), "\x48\x8b\xf9", 3) &&
           !memcmp(X4P(0x5f4ab4), "\xba\x58\x00\x00\x00", 5));
    assert(!memcmp(X4P(0x8ab41e), "\x4d\x8b\x84\x24\x08\x01\x00\x00", 8) &&
           !memcmp(X4P(0x8ab42b), "\x4d\x8b\x84\x24\x00\x01\x00\x00", 8) &&
           !memcmp(X4P(0x8ab40f), "\x4c\x8b\xc3", 3) && !memcmp(X4P(0x83f2fb), "\x48\x8d\x55\xc7", 4) &&
           !memcmp(X4P(0x8be884), "\x48\x8b\xcf", 3));
    test_tk_image();
    /* The policy's position calls: 0x3e35d0(component r12, out, camera) at 0x83f26f; 0x979ef0(camera, out [rbp-0x70], frame zone rbx)
     * at 0x8ab419; GetTransformRelativeTo 0x3db8a0 takes the ancestor in r9 (cmp r9, rcx). */
    assert(!memcmp(X4P(0x83f268), "\x48\x8d\x55\xd7\x49\x8b\xcc", 7) &&
           !memcmp(X4P(0x8ab40f), "\x4c\x8b\xc3\x48\x8d\x55\x90\x48\x8b\xc8", 10) &&
           !memcmp(X4P(0x3db8a0), "\x4c\x3b\xc9\x0f\x84", 5));
    /* GetTransformRelativeTo composes into the caller's matrix: each object's slot 0x1440 gets the same out (r12)
     * (mov rdx, r12; mov rcx, rbx; call [rax+0x1440]); self == ancestor returns at once. The identity PosRot its
     * callers set: translation 0, then the rows at 0x22c01d0..0x22c01f0 (rc_gtr starts from the same). */
    assert(!memcmp(X4P(0x3db99e), "\x49\x8b\xd4\x48\x8b\xcb\xff\x90\x40\x14\x00\x00", 12));
    {
        const float rows[12] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        assert(!memcmp(X4P(0x22c01d0), rows, sizeof(rows)));
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        if (rc_sites[i].object) { /* each policy site loads rax, rcx, rdx or r8 */
            unsigned reg = ((rc_sites[i].prefix[2] >> 3) & 7u) | (rc_sites[i].prefix[0] & 4u ? 8u : 0u);
            assert(reg == 0 || reg == 1 || reg == 2 || reg == 8);
        }
    }
    /* Effect creation: the camera offset helper (only called from 0xd717a0) reads the manager's camera; the cull counts. */
    assert(!memcmp(X4P(0x9fcbd1), "\x48\x8b\x89\xb0\x00\x00\x00", 7) && X4P(0xd723e8)[0] == 0xe8 &&
           X4REL(0xd723ed, *(int32_t *)(X4P(0xd723e9))) == 0x9fcb90 &&
           !memcmp(X4P(0xd7241f), X4EXPECT(0xd7241f, "\xff\x05\x03\xd9\xd6\x05\xff\x05\x01\xd9\xd6\x05", 12),
                   12) &&
           X4REL(0xd72425u, *(int32_t *)(X4P(0xd72421))) == RC_EFFECT_ATTEMPTS &&
           X4REL(0xd7242bu, *(int32_t *)(X4P(0xd72427))) == RC_EFFECT_CULLS);
    /* The effect's visible distance (header, Effect distance): 0xd715e0 loads the settings (mov rax, [0x6cf1910]), 0xd715fe
     * reads the effect distance (movss xmm7, [rax+0x24]) and scales it (* 4900, + 100) or a named effect's own; X4's loader
     * gives a profile without the setting 0.5 (mov dword [rax+0x24], 0x3f000000 at 0x121efbd). */
    assert(!memcmp(X4P(0xd715e0), "\x48\x8b\x05", 3) &&
           X4REL(0xd715e7u, *(int32_t *)(X4P(0xd715e3))) == RC_SETTINGS &&
           !memcmp(X4P(0xd715fe), "\xf3\x0f\x10\x78\x24", 5) &&
           !memcmp(X4P(0x121efbd), "\xc7\x40\x24\x00\x00\x00\x3f", 7) &&
           X4REL(0x121efbdu, *(int32_t *)(X4P(0x121efb9))) == RC_SETTINGS && RC_EFFECT_DISTANCE == 0.5f);
    /* 0x979ef0's bank layout and GetOffset's anchor, +0x778, mode table and local PosRot. */
    assert(!memcmp(X4P(0x979f20), "\x48\x69\xd8\xb0\x02\x00\x00", 7) &&
           !memcmp(X4P(0x979f2a), "\x4c\x8d\x4b\x40", 4) &&
           !memcmp(X4P(0x979f2e), "\x49\x83\xb9\x80\x02\x00\x00\x08", 8) &&
           !memcmp(X4P(0x979f4c), "\x49\x8b\x89\x90\x02\x00\x00", 7) &&
           !memcmp(X4P(0x979f71), "\x48\x8b\x4b\x30", 4) && RC_BANK == 0x2b0);
    assert(!memcmp(X4P(0x97a313), "\x4c\x8b\x81\x70\x07\x00\x00", 7) &&
           !memcmp(X4P(0x97a337), "\x48\x8b\x99\x78\x07\x00\x00", 7) &&
           !memcmp(X4P(0x97a34b), "\x48\x63\x81\x68\x08\x00\x00", 7) &&
           x4_rva900(*(uint32_t *)(X4P(0x97a6c4))) == 0x97a36eu &&
           !memcmp(X4P(0x97a5b9), "\x0f\x10\xae\x90\x05\x00\x00", 7));
    /* Shape refresh: Body_UpdateShape calls 0xc2c00(holder [rbx+0x20], owner [rbx], force dil) at 0xbffb7; 0xc2c00 refreshes
     * when the due time [rsi+0x28] <= the thread's game time [r15+0x300], calls the interval 0xc2810(holder rsi, owner rdi) at
     * 0xc2dac and stores now + interval at +0x28; 0xc2810: the macro flag (0x7ad890 of owner+0x60, +0x278), the compound's bounds
     * (holder+0x10 -> +8, slot 0x18), Random::FloatState 0x14ddc90(TLS+0x318, 0.1) and the constants 1e-4, 5, 0.5. */
    assert(!memcmp(X4P(0xbffac), "\x48\x8b\x13\x44\x0f\xb6\xc7\x48\x8b\x4b\x20\xe8", 12));
    assert(!memcmp(X4P(0xc2c77), "\xf2\x0f\x10\x46\x28\x33\xed\x66\x43\x0f\x2f\x04\x3e\x0f\x86", 15));
    assert(!memcmp(X4P(0xc2da6), "\x48\x8b\xd7\x48\x8b\xce\xe8", 7) &&
           !memcmp(X4P(0xc2db1), "\x0f\x57\xc9\xf3\x0f\x5a\xc8\xf2\x43\x0f\x58\x0c\x3e\xf2\x0f\x11\x4e\x28",
                   18));
    assert(!memcmp(X4P(0xc2846), "\x48\x8b\x4a\x60\xe8", 5) &&
           X4REL(0xc284fu, *(int32_t *)(X4P(0xc284b))) == 0x7ad890u &&
           !memcmp(X4P(0xc284f), "\x38\x98\x78\x02\x00\x00", 6));
    assert(!memcmp(X4P(0xc2b30),
                   "\x48\x8b\x45\x67\x48\x8b\x40\x10\x48\x8b\x48\x08\x48\x8b\x01\x48\x8d\x55\xe7\xff\x50\x18",
                   22));
    assert(!memcmp(X4P(0xc2bb2), "\xb9\x18\x03\x00\x00\x49\x03\xcf", 8) && X4P(0xc2bc2)[0] == 0xe8 &&
           X4REL(0xc2bc7u, *(int32_t *)(X4P(0xc2bc3))) == 0x14ddc90u);
    {
        float c;
        memcpy(&c, X4P(0x2cbe2a8), 4);
        assert(c == 0.1f);
        memcpy(&c, X4P(0x2cbeb7c), 4);
        assert(c == 5.0f);
        memcpy(&c, X4P(0x2cbe430), 4);
        assert(c == 0.5f);
        memcpy(&c, X4P(0x2cbe0ac), 4);
        assert(c == 0.0001f);
    }
    /* Mining: 0x7884a0 walks the region (rcx -> r15) up to its class-0xf ancestor into rdi, keeps the position (r8 -> r13) and the
     * frame (r9 -> rsi); the jump site loads g_Universe; the camera block (cutscene manager +0xb0, else the player camera) ends in
     * 0x979ef0(camera, &pos, frame) and the 2.5e9 compare; the no-reference path stores 0x18 then 0x17 at [rbp+0x1e8] with r12d 2
     * and [rsp+0x60] 0; 0x78871e xor bl,bl then 0x788720 test r14b,1 (release when [rsp+0x60] is set). */
    assert(!memcmp(X4P(0x7884d2), "\x49\x8b\xf1\x4d\x8b\xe8\x4c\x8b\xf9", 9) &&
           !memcmp(X4P(0x7884e5), "\x48\x8b\x79\x70", 4) &&
           !memcmp(X4P(0x7884f3), "\xba\x0f\x00\x00\x00", 5) && X4P(0x788503)[0] == 0x75 &&
           0x788505u + X4P(0x788504)[0] == 0x78854au);
    assert(!memcmp(X4P(0x78854a), RC_JUMP_ORIGINAL(0), 7) &&
           X4REL(0x788551u, *(int32_t *)(X4P(0x78854d))) == RC_UNIVERSE);
    assert(!memcmp(X4P(0x7885a0), "\x41\xbc\x02\x00\x00\x00", 6) &&
           !memcmp(X4P(0x7885ed), "\x33\xc0\x48\x89\x44\x24\x60\x33\xdb", 9) &&
           !memcmp(X4P(0x78862d), "\x41\xbe\x16\x00\x00\x00", 6) &&
           !memcmp(X4P(0x788674), "\x41\x83\xce\x01\x44\x89\xb5\xe8\x01\x00\x00", 11));
    assert(X4P(0x7886ea)[0] == 0xe8 && X4REL(0x7886efu, *(int32_t *)(X4P(0x7886eb))) == 0x979ef0u &&
           !memcmp(X4P(0x7886e3), "\x4c\x8b\xc6", 3) && !memcmp(X4P(0x7886f3), "\x41\x0f\x5c\x55\x00", 5) &&
           X4REL(0x788718u, *(int32_t *)(X4P(0x788714))) == 0x2cbef14u);
    {
        float c;
        memcpy(&c, X4P(0x2cbef14), 4);
        assert(c == 2.5e9f);
        memcpy(&c, X4P(0x2cbeee8), 4);
        assert(c == 4.0e6f);
    }
    assert(!memcmp(X4P(0x78871e), "\x32\xdb\x41\xf6\xc6\x01\x74\x32\x48\x8b\x44\x24\x60", 13) &&
           !memcmp(X4P(0x788758), "\x84\xdb", 2));
    /* XS: vfunc876 keeps the ship in rsi, asks the soft target (0x7e5346: lea rdx,[rsp+0x50]; the target compared with rsi), then
     * IsExternalViewActive (0x7e5412) and the ship's (rsi -> rcx) camera distance (0x7e541e) against 4e6. */
    assert(!memcmp(X4P(0x7e5321), "\x48\x8b\xf1", 3) && !memcmp(X4P(0x7e5341), "\x48\x8d\x54\x24\x50", 5) &&
           !memcmp(X4P(0x7e534b), "\x48\x39\x30", 3));
    assert(!memcmp(X4P(0x7e541b), "\x48\x8b\xce", 3) && !memcmp(X4P(0x7e5423), "\x0f\x2f\x05", 3) &&
           X4REL(0x7e542au, *(int32_t *)(X4P(0x7e5426))) == 0x2cbeee8u &&
           !memcmp(X4P(0x7e5417), "\x84\xc0\x74\x23", 4));
    /* Crystal pass: the distance (object rdi, player camera rdx) against xmm7, then the respawn call 0x9082c0 when farther. */
    assert(!memcmp(X4P(0x73f6a0), "\x48\x8b\xcf", 3) && !memcmp(X4P(0x73f6a8), "\x0f\x2f\xc7\x76\x0f", 5) &&
           X4P(0x73f6b7)[0] == 0xe8 && X4REL(0x73f6bcu, *(int32_t *)(X4P(0x73f6b8))) == 0x9082c0u);
    /* quiet_cells: the constants of 0xee7290's box and near tests where its code loads them (2000 s, 1000 s, 1000 s *
     * 1.7320508), and the unit rows its transform starts from (0xee742a..0xee744d). The walk itself is pinned. */
    {
        float k;
        static const float unit[12] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        memcpy(&k, X4P(0x2cbee18u), 4);
        assert(k == 2000.0f && *(int32_t *)(X4P(0xee73d2)) == X4D(0x2cbee18u, 0xee73d6u));
        memcpy(&k, X4P(0x2cbedf8u), 4);
        assert(k == 1000.0f && *(int32_t *)(X4P(0xee73ec)) == X4D(0x2cbedf8u, 0xee73f0u));
        memcpy(&k, X4P(0x2cbe7e0u), 4);
        assert(k == 1.7320508f && *(int32_t *)(X4P(0xee73f9)) == X4D(0x2cbe7e0u, 0xee73fdu));
        assert(!memcmp(X4P(0x22c01d0u), unit, 48) &&
               *(int32_t *)(X4P(0xee742d)) == X4D(0x22c01d0u, 0xee7431u));
        assert(!memcmp(X4P(0xee7776), "\x0f\x97\x85\xa0\x08\x00\x00", 7) &&
               !memcmp(X4P(0xee76d8), "\x39\x48\x10", 3));
    } /* seta [rbp+0x8a0]; cmp [rax+0x10], ecx */
    /* A region store's level and a radii row's level are int32: the pass reads the key into r13d and converts it
     * (0xeead5c mov r13d, [rax+0x20]; 0xeeae29 movd xmm2, r13d; cvtdq2ps), the record return reads the row's into
     * r15d and finds the level by a signed compare (0xeed792 mov r15d, [rax+0x10]; 0xeed7a6 cmp [rax+0x20], r15d; jl),
     * the generation compares the row's with its level argument (0xee76d8 cmp [rax+0x10], ecx). */
    assert(!memcmp(X4P(0xeead5c), "\x44\x8b\x68\x20", 4) &&
           !memcmp(X4P(0xeeae29), "\x66\x41\x0f\x6e\xd5\x0f\x5b\xd2", 8) &&
           !memcmp(X4P(0xeed792), "\x44\x8b\x78\x10", 4) &&
           !memcmp(X4P(0xeed7a6), "\x44\x39\x78\x20\x7c", 5) && !memcmp(X4P(0xee76d8), "\x39\x48\x10", 3));
    /* field_scan: the loop keeps its counter in [rsp+0x58], its chain state in [rbp+0xa0] and [rbp+0x78], the candidate's own
     * state in [rsp+0x50] (the draws' argument), the count in [rbp-0x70]; the density's caller tests |density| against 0.0001;
     * the tail steps the counter and loads the chain state. The classes the scan reads, by the functions in their vtables'
     * slots (not relocated here: the preferred base): the cylinder, sphere and box boundaries (slot 6) with their shapes
     * (slot 1), the spline tube (slot 6); a field's offset (slot 20) and its answer for an arrival (slot 27). */
    assert(!memcmp(X4P(0xee917a), "\x89\x7c\x24\x58\x83\x7d\x90\x00", 8) &&
           !memcmp(X4P(0xee9188), "\x48\x8b\x45\x78", 4));
    assert(!memcmp(X4P(0xee91ab),
                   "\x48\xc1\xc8\x1e\x48\x89\x85\xa0\x00\x00\x00\x48\x89\x45\x78\x48\x89\x44\x24\x50", 20));
    assert(!memcmp(X4P(0xee92f5), "\x48\x8d\x95\x50\x04\x00\x00\x48\x8b\xcb\xe8", 11) &&
           X4REL(0xee9304u, *(int32_t *)(X4P(0xee9300))) == RCF_REGION_DENSITY);
    assert(X4REL(0xee9320u, *(int32_t *)(X4P(0xee931c))) == 0x2cbe0acu &&
           !memcmp(X4P(0xee9320), "\x41\x0f\x2f\xca\x0f\x82", 6) &&
           X4REL(0xee932au, *(int32_t *)(X4P(0xee9326))) == RCF_SCAN_TAIL);
    assert(!memcmp(X4P(RCF_SCAN_TAIL), "\x8b\x44\x24\x58\xff\xc0\x89\x44\x24\x58\x3b\x45\x90", 13) &&
           !memcmp(X4P(0xee9e08), "\x48\x8b\x85\xa0\x00\x00\x00\x0f\x82", 9) &&
           X4REL(0xee9e15u, *(int32_t *)(X4P(0xee9e11))) == 0xee9190u);
    assert(!memcmp(X4P(RCF_SCAN_FIELD_LOAD) + 9, "\x4c\x8b\x6d\xe0", 4) &&
           !memcmp(X4P(0xee92d7), "\x49\x8b\x5d\x10\x49\x8b\x45\x00\x49\x8b\xcd\xff\x90\xa0\x00\x00\x00",
                   17));
    assert(!memcmp(X4P(0xee923d), "\x80\xbd\xb0\x08\x00\x00\x00", 7) &&
           !memcmp(X4P(0xee9246), "\x49\x8b\x45\x00\x49\x8b\xcd\xff\x90\xd8\x00\x00\x00", 13));
    /* A spline tube asks the box at its +0x128 through slot 1 (add rcx, 0x128; mov rax, [rcx]; call [rax+8]); outside
     * it the answer is no (test al, al; je; xor al, al), inside it the answer is the group's at its +0x70 (mov rax,
     * [rdi+0x70]; lea rcx, [rdi+0x70]; ...; jmp [rax+8]). The group (0x96e800): excluding shapes [+0x20, +0x28),
     * including ones [+8, +0x10), rows at +0x50..+0x70, offset at +0x40; each element's shape at its +8, asked
     * through slot 1. */
    /* The capsule test's ends: t = v.d / d.d; below 0 or above 1.0 the point is outside (xorps xmm0, xmm0; divss
     * xmm4, xmm2; comiss xmm4, xmm0; jb out; comiss xmm4, [1.0]; ja out). The rows of the scan's grid rely on it. */
    assert(!memcmp(X4P(0x9714a7), "\x0f\x57\xc0\xf3\x0f\x5e\xe2\x0f\x2f\xe0\x72\x40\x0f\x2f\x25", 15) &&
           X4P(0x9714b3)[7] == 0x77);
    {
        float one;
        memcpy(&one, X4P(0x2cbe5d4u), 4);
        assert(one == 1.0f && *(int32_t *)(X4P(0x9714b6)) == X4D(0x2cbe5d4u, 0x9714bau));
    }
    assert(!memcmp(X4P(0x972890), "\x48\x81\xc1\x28\x01\x00\x00\x48\x8b\x01\xff\x50\x08", 13));
    assert(!memcmp(
            X4P(0x97289d),
            "\x84\xc0\x74\x19\x48\x8b\x47\x70\x48\x8d\x4f\x70\x48\x8b\xd3\x48\x8b\x5c\x24\x30\x48\x83\xc4\x20\x5f\x48\xff\x60\x08"
            "\x48\x8b\x5c\x24\x30\x32\xc0\x48\x83\xc4\x20\x5f\xc3",
            42));
    assert(!memcmp(X4P(0x96e80f), "\x48\x8b\x59\x20\x48\x8b\xf9\x48\x8b\x71\x28", 11) &&
           !memcmp(X4P(0x96e82d), "\x0f\x10\x51\x70\x0f\x10\x69\x50\x0f\x10\x59\x60", 12) &&
           !memcmp(X4P(0x96e859), "\x0f\x5c\x71\x40", 4) &&
           !memcmp(X4P(0x96e8af), "\x48\x8b\x5f\x08\x48\x8b\x7f\x10", 8));
    assert(!memcmp(X4P(0x96e890), "\x48\x8b\x0b\x48\x8d\x54\x24\x20\x48\x83\xc1\x08\x48\x8b\x01\xff\x50\x08",
                   18) &&
           !memcmp(X4P(0x96e8c0), "\x48\x8b\x0b\x48\x8d\x54\x24\x20\x48\x83\xc1\x08\x48\x8b\x01\xff\x50\x08",
                   18));
    {
        static const struct {
            unsigned vtable, slot, function;
        } slots[] = {{0x2b18348u, 6, RCF_SHAPE_CONTAINS},
                     {0x2b18418u, 1, RCF_CAPSULE_TEST}, /* CylinderBoundary, its shape */
                     {0x2b18438u, 6, RCF_TUBE_CONTAINS},
                     {0x2bafe28u, 1, RCF_GROUP_TEST}, /* SplineTubeBoundary, its group of capsules (+0x70) */
                     {0x2b45dd8u, 6, RCF_SHAPE_CONTAINS},
                     {0x2b45db8u, 1, RCF_SPHERE_TEST}, /* SphereBoundary, its shape */
                     {0x2b88e70u, 6, RCF_SHAPE_CONTAINS},
                     {0x2b88f40u, 1, RCF_BOX_TEST}, /* BoxBoundary, its shape */
                     {0x2c4bc78u, 20, RCF_FIELD_OFFSET_OWN},
                     {0x2c4bc78u, 27, RCF_FIELD_TRUE}, /* AsteroidField */
                     {0x2c4ba90u, 20, RCF_FIELD_OFFSET_OWN},
                     {0x2c4ba90u, 27, RCF_FIELD_TRUE}, /* DebrisField */
                     {0x2c4be60u, 20, RCF_FIELD_OFFSET_OWN},
                     {0x2c4be60u, 27, RCF_FIELD_TRUE}, /* ObjectField */
                     {0x2c4af20u, 20, RCF_FIELD_OFFSET_OWN},
                     {0x2c4af20u, 27, RCF_FIELD_TRUE}, /* ResourceObjectField */
                     {0x2c4c048u, 20, RCF_FIELD_OFFSET_OWN},
                     {0x2c4c048u, 27, RCF_FIELD_FALSE}, /* PositionalField */
                     {0x2c4c7e8u, 20, RCF_FIELD_OFFSET_FOG},
                     {0x2c4c7e8u, 27, RCF_FIELD_FALSE}, /* VolumetricFogField */
                     {0x2c4c9d0u, 20, RCF_FIELD_OFFSET_CLOUD},
                     {0x2c4c9d0u, 27, RCF_FIELD_FALSE}, /* VolumetricCloudField */
                     {0x2c4cda0u, 20, RCF_FIELD_OFFSET_NONE},
                     {0x2c4cda0u, 27, RCF_FIELD_FALSE}}; /* Field */
        for (unsigned i = 0; i < sizeof(slots) / sizeof(*slots); i++) {
            assert(*(uint64_t *)(X4P(slots[i].vtable) + slots[i].slot * 8u) ==
                   0x140000000ull + x4_rva(slots[i].function));
        }
        float c;
        memcpy(&c, X4P(0x2cbe008), 4);
        assert(c == 2.3283064e-10f); /* the draws' 2^-32 */
    }
    /* Tampering in a pinned block or a site's opcode refuses. */
    for (unsigned p = 0; p < RC_PINS; p++) {
        unsigned at = rc_pins[p].rva + rc_pins[p].size / 2;
        X4P(at)[0] ^= 1;
        assert(!rc_pins_ok(1u << rc_pins[p].group));
        X4P(at)[0] ^= 1;
    }
    for (unsigned i = 0; i < RC_SITES; i++) {
        X4P(rc_sites[i].rva + 1)[0] ^= 0x40;
        assert(rc_site_state(i) < 0 && !rc_pins_ok(1u << rc_sites[i].group));
        X4P(rc_sites[i].rva + 1)[0] ^= 0x40;
    }
    assert(rc_pins_ok((1u << RC_GROUPS) - 1));
    test_view_scenes_native_image(image);
    /* The vtable entries as the loader would have them: this copy is not relocated. */
    *(void **)(X4P(VSC_ZONE_SLOT)) = X4P(VSC_ZONE);
    *(void **)(X4P(VSC_HIGHWAY_SLOT)) = X4P(VSC_HIGHWAY);
    /* Arm all three groups, install at the first frame, check, restore on the mapped image. */
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_view = view_installed, saved_region = mt_region.mode, saved_traffic = mt_traffic.mode;
    unsigned saved_latched = view_latched, saved_count = view_count;
    int saved_mt = mt_installed;
    LONG64 saved_waits = mt_worker_waits, saved_wakes = mt_worker_wakes;
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    boot_mode = 1;
    boot_phase = 0;
    view_installed = 1;
    mt_region.mode = MT_SYNC;
    mt_traffic.mode = MT_SYNC;
    mt_installed = 1;
    /* X4's settings object as the loader leaves it, with a player's own effect distance of 0.3 (the load window: the arm
     * holds the session's 0.5 in X4's field, the install gives the player's back). */
    void *const saved_settings = *(void **)(X4P(RC_SETTINGS));
    static __declspec(align(16)) unsigned char native_settings[0x40];
    float effect_now = 0;
    const float effect_own = 0.3f;
    memset(native_settings, 0, sizeof(native_settings));
    memcpy(native_settings + 0x24, &effect_own, 4);
    *(void **)(X4P(RC_SETTINGS)) = native_settings;
    assert(rc_arm(RC_REGION) && rc_arm(RC_FIELDS) && rc_arm(RC_TRAFFIC) && rc_arm(RC_EFFECTS) &&
           rc_arm(RC_EFFECT_ROWS) && rc_arm(RC_HIGHWAY) && rc_arm(RC_SCENES) && rc_arm(RC_CONTEXT) &&
           rc_arm(RC_POLICY) && rc_policy && rc_arm(RC_SHAPE_REFRESH) && rc_arm(RC_MINING) && rc_arm(RC_XS) &&
           rc_arm(RC_PROBE) && rc_arm(RC_HIGHWAY_ROWS) && rc_arm(RC_HIGHWAY_SPEED) && rc_arm(RC_SOUND) &&
           rc_arm(RC_VIEW_SCENES) && rc_arm(RC_FIELD_FILL) && rc_arm(RC_TRAFFIC_VIEWS) &&
           rc_arm(RC_TRAFFIC_ROWS) && rc_arm(RC_TRAFFIC_PASS) &&
           (rc_rsim = rc_fill_views = 1, rc_arm(RC_FIELD_STORES)) && rc_arm(RC_REGION_SIM) &&
           rc_arm(RC_EFFECT_VIEWS) && rc_effect_views && rc_arm(RC_FIELD_SCAN) && rc_arm(RC_QUIET_CELLS) &&
           vsc_armed && rc_installed && !rc_patched && rc_page && rc_stubs &&
           rc_armed_groups == (1u << RC_GROUPS) - 1);
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0); /* nothing written before the first admitted frame */
    }
    assert(view_refresh_hold == vsc_refresh_hold &&
           vsc_refresh_hold()); /* the latch's refresh held until the zone slot is ours */
    join_rx.based = 1;
    join_rx.t.gate.tick = 14;
    assert(!vsc_refresh_hold());
    join_rx.based = 0;
    join_rx.t.gate.tick = 0; /* not a hot joiner's */
    memcpy(&effect_now, native_settings + 0x24, 4);
    assert(rc_effect_held && rc_effect_own == effect_own && effect_now == RC_EFFECT_DISTANCE);
    void *slots[2];
    memcpy(slots, rc_page, 16);
    assert(slots[0] == rc_page + RC_MANAGER && slots[1] == rc_page + RC_SHADOW && !*rc_manager_camera() &&
           rc_stubs_owned());
    assert(rc_arm(RC_FIELDS)); /* identical rerun */
    view_latched = 0;
    view_count = 0;
    stats.issued = 1;
    assert(rc_frame(1) && !rc_patched && rc_native_frames == 1);
    memcpy(&effect_now, native_settings + 0x24, 4);
    assert(rc_effect_held && effect_now == RC_EFFECT_DISTANCE); /* held until the install */
    mt_worker_waits = mt_worker_wakes + 1;
    assert(rc_join_point(1) && rc_installed_groups == (1u << RC_GROUPS) - 1 && rc_patched &&
           rc_install_tick == 1); /* no task: idle */
    assert(!vsc_refresh_hold());
    memcpy(&effect_now, native_settings + 0x24, 4);
    assert(!rc_effect_held && effect_now == effect_own); /* the player's own, the site on the stand-in */
    assert(mt_pins_ok()); /* the mass traffic pin over Zone::Move reads traffic_rows's calls as the originals */
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == rc_site_ours(i) && (rc_sites[i].object ? 2 : 1) == rc_site_ours(i));
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 1);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        assert(rc_jump_state(i) == 1);
    }
    assert(rc_pins_ok((1u << RC_GROUPS) - 1) && rc_owned() &&
           rc_check()); /* the thunk forms read as the original loads */
    X4P(rc_pins[4].rva + 0x40)[0] ^= 1;
    assert(!rc_check() && !strcmp(rc_stage, "block_changed"));
    X4P(rc_pins[4].rva + 0x40)[0] ^= 1;
    rc_failures = 0;
    assert(rc_check());
    assert(vsc_installed && vsc_owned() && *(void **)(X4P(VSC_ZONE_SLOT)) == (void *)vsc_zone_scene);
    rc_restore();
    assert(rc_restored && !rc_installed && !rc_patched && rc_pins_ok((1u << RC_GROUPS) - 1));
    rc_policy = 0;
    assert(!vsc_installed && !vsc_armed && !vsc_active && vsc_slots_native() && !view_refresh_hold &&
           !view_before_refresh);
    memcpy(&effect_now, native_settings + 0x24, 4);
    assert(!rc_effect_held && effect_now == effect_own);
    *(void **)(X4P(RC_SETTINGS)) = saved_settings;
    for (unsigned i = 0; i < RC_SITES; i++) {
        assert(rc_site_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        assert(rc_call_state(i) == 0);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        assert(rc_jump_state(i) == 0);
    }
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    view_installed = saved_view;
    mt_region.mode = saved_region;
    mt_traffic.mode = saved_traffic;
    view_latched = saved_latched;
    view_count = saved_count;
    mt_installed = saved_mt;
    mt_worker_waits = saved_waits;
    mt_worker_wakes = saved_wakes;
    VirtualFree(rc_page, 0, MEM_RELEASE);
    unwind_page_free(rc_stubs, RC_STUB_SIZE); /* its "region_camera thunk" unwind entries go with it */
    VirtualFree(rc_stubs, 0, MEM_RELEASE);
    rc_page = saved_page;
    rc_stubs = saved_stubs;
    test_rc_reset();
    rc_rsim = rc_fill_views = rc_fill_view = rc_field_stores = rc_effect_views = 0;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("region camera native pins, loads, calls, bank and GetOffset layout, tamper refusals and arm/install/restore verified");
}
/* X4MP_LOAD_TRAFFIC_ONCE (rc_lt_*): on by default, =0 off; patched once per latch; an owned word reads as X4's for the pins
 * and a foreign one does not; the first join puts X4's JE back, once; a foreign word there fails closed. */
static void test_rc_load_traffic(void) {
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, 0x1600000u, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    DWORD saved_ui = ui_thread;
    unsigned char *site = X4P(RC_LT_SITE), copy[16];
    assert(SetEnvironmentVariableA("X4MP_LOAD_TRAFFIC_ONCE", NULL) ||
           GetLastError() == ERROR_ENVVAR_NOT_FOUND);
    rc_lt_prepare();
    assert(rc_lt_prepared); /* default ON */
    assert(SetEnvironmentVariableA("X4MP_LOAD_TRAFFIC_ONCE", "0"));
    rc_lt_prepare();
    assert(!rc_lt_prepared);
    assert(SetEnvironmentVariableA("X4MP_LOAD_TRAFFIC_ONCE", "1"));
    rc_lt_prepare();
    assert(rc_lt_prepared);
    site[0] = 0x74;
    site[1] = 0x50;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 1;
    ui_thread = GetCurrentThreadId();
    rc_installed = 1;
    rc_armed_groups = 1u << RC_POLICY;
    rc_lt_begin();
    assert(!rc_lt_prepared && rc_lt_patched && site[0] == 0xeb && site[1] == 0x50 && rc_lt_why == 4);
    rc_lt_begin();
    assert(rc_lt_why == 1 && site[0] == 0xeb); /* once per latch */
    memcpy(copy, site - 4, 16);
    assert(rc_read_original(RC_LT_SITE - 4u, copy, 16) && copy[4] == 0x74 && copy[5] == 0x50);
    site[0] = 0x90;
    memcpy(copy, site - 4, 16);
    assert(!rc_read_original(RC_LT_SITE - 4u, copy, 16));
    site[0] = 0xeb;
    const uint64_t restores = rc_lt_restores;
    assert(rc_lt_finish() && !rc_lt_patched && site[0] == 0x74 && site[1] == 0x50 &&
           rc_lt_restores == restores + 1);
    assert(rc_lt_finish() && rc_lt_restores == restores + 1);
    site[0] = 0x90;
    rc_lt_patched = 1;
    assert(!rc_lt_finish() && rc_lt_patched && !strcmp(rc_stage, "traffic_load_restore"));
    rc_lt_patched = 0;
    site[0] = 0x90;
    rc_lt_prepared = 1;
    rc_lt_begin();
    assert(!rc_lt_patched && rc_lt_why == 5 && site[0] == 0x90); /* not X4's word */
    rc_lt_prepared = 1;
    boot_phase = 0;
    rc_lt_begin();
    assert(!rc_lt_patched && rc_lt_why == 2);
    boot_phase = 1;
    rc_lt_prepared = 1;
    rc_armed_groups = 0;
    rc_lt_begin();
    assert(!rc_lt_patched && rc_lt_why == 3);
    rc_armed_groups = 1u << RC_POLICY;
    rc_lt_patched = 0;
    rc_lt_prepared = 0;
    assert(SetEnvironmentVariableA("X4MP_LOAD_TRAFFIC_ONCE", NULL));
    rc_installed = 0;
    rc_armed_groups = 0;
    rc_stage = "idle";
    rc_failures = 0;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    ui_thread = saved_ui;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("load traffic once: on by default (=0 off), patched once per latch, owned word read as X4's, restored once, foreign "
         "word refused");
}
