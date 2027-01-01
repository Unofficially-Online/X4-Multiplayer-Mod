/* Stock piloting (players/input/pilot_stock.h) on the fake image region of the native
 * controls tests: record codec and verdicts, capture of the dispatch stream and the
 * SPACE edge, wire staging, the replay through the multimap and the simulation half
 * of d88710, the cursor substitution, the schedule and every fail-closed path. */
typedef struct {
    char what;
    int id;
    float value;
    unsigned char flight;
    void *object;
} test_pstk_call;
static test_pstk_call test_pstk_calls[64];
static unsigned test_pstk_call_count;
static unsigned char test_pstk_authority_value = 1;
static float test_pstk_curve_scale = 1.0f;
static void test_pstk_log(char what, int id, float value, void *object) {
    assert(test_pstk_call_count < 64);
    test_pstk_calls[test_pstk_call_count++] =
            (test_pstk_call){what, id, value, pnat_base ? *PNAT_U8(PNAT_FLIGHT) : 0, object};
}
static unsigned test_pstk_count(char what) {
    unsigned n = 0;
    for (unsigned i = 0; i < test_pstk_call_count; i++) {
        n += test_pstk_calls[i].what == what;
    }
    return n;
}
static void test_pstk_handoff(void *controller, char authority) {
    test_pstk_log('H', authority, 0, controller);
}
static void test_pstk_release(void *controller) {
    test_pstk_log('L', 0, 0, controller);
}
static void test_pstk_started(void *player) {
    test_pstk_log('+', 0, 0, player);
}
static void test_pstk_stopped(void *player) {
    test_pstk_log('-', 0, 0, player);
}
static float test_pstk_curve(void *curve, float x) {
    (void)curve;
    return x * test_pstk_curve_scale;
}
static unsigned char test_pstk_authority(void *controller) {
    test_pstk_log('A', 0, 0, controller);
    return test_pstk_authority_value;
}
static void test_pstk_action(int id) {
    test_pstk_log('a', id, 0, NULL);
}
static void test_pstk_state(int id, unsigned char active) {
    test_pstk_log('s', id, active, NULL);
}
static unsigned char test_pstk_range_switch = 9;
static void test_pstk_range(int id, float value) {
    test_pstk_range_switch = test_pnat_input[PSTK_THROTTLE_TWO_WAY];
    test_pstk_log('g', id, value, NULL);
}
static void test_pstk_foreign(int id, unsigned char active) {
    (void)id;
    (void)active;
    assert(0);
}
static void test_pstk_local_handler(int id) {
    test_pstk_log('l', id, 0, NULL);
}
/* A view key's handler: what X4's conversation manager reads during the call. */
static unsigned char test_pstk_talk[0x200];
static int test_pstk_view_state;
static void test_pstk_view_handler(int id) {
    (void)id;
    test_pstk_view_state = *(int *)(test_pstk_talk + UIMIS_CONV_STATE);
}
static unsigned char test_pstk_roll_seen;
static void test_pstk_roll_handler(int id) { /* as X4's: the option's byte turned */
    assert(id == PSTK_KEY_AUTO_ROLL);
    test_pstk_roll_seen = pnat_base[X4_RVA_OPTIONS_OPTION_AUTOROLL];
    pnat_base[X4_RVA_OPTIONS_OPTION_AUTOROLL] = !test_pstk_roll_seen;
}
static void test_pstk_cursor_original(void *controller) {
    assert(controller == test_pnat_controller);
    float *out = (float *)(pnat_base + 0x2f4b738);
    out[0] = 0.25f;
    out[1] = -0.5f;
    out[2] = 0.0f;
    test_pstk_log('C', 0, 0, controller);
}
static uint32_t test_pstk_bits(float f) {
    uint32_t v;
    memcpy(&v, &f, 4);
    return v;
}
/* X4's direct mouse steering: the ranges' handler (0xd87f70) and the cursor read that uses the way up (0xd88a10). */
static float test_pstk_way[3], test_pstk_ramp[3];
static void test_pstk_direct_handler(int id, float value) {
    ((float *)(pnat_base + 0x2f4b744))[id - 0x1d] = value;
}
static void test_pstk_direct_cursor(void *controller) {
    (void)controller;
    float *out = (float *)(pnat_base + 0x2f4b738), *way = (float *)(pnat_base + 0x2f4b744);
    memcpy(test_pstk_way, way, sizeof(test_pstk_way));
    memcpy(test_pstk_ramp, out, sizeof(test_pstk_ramp));
    for (unsigned i = 0; i < 3; i++) {
        out[i] = 0.2f * way[i];
        way[i] = 0.0f;
    }
}
/* Every slot's client: the mouse's way reaches its own record, X4's ramp goes on from its own last value, and the bytes the
 * other player's canonical update reads stay as they were; with the mode off nothing is touched. */
static void test_pstk_direct(unsigned char *map, unsigned char *input, void *controller, unsigned k) {
    void (*const original)(void *) = pnat_fn.cursor_original;
    float *const out = (float *)(pnat_base + 0x2f4b738), *const way = (float *)(pnat_base + 0x2f4b744);
    static const float others[3] = {9.0f, 8.0f, 7.0f};
    const int scoped = k >= 2;
    const LONG64 kept = pstk_direct_kept, read = pstk_direct_read;
    unsigned char mode[0x10];
    memcpy(mode, input + 0x9053, sizeof(mode));
    memset(input + 0x9053, 0, sizeof(mode));
    memset(pstk_direct, 0, sizeof(pstk_direct));
    memcpy(way, others, sizeof(others));
    pstk_capture_slot = k;
    pstk_scope_slot = 0;
    pnat_fn.cursor_original = test_pstk_direct_cursor;
    for (int id = 0x1d; id <= 0x1f; id++) {
        if (k == 1) {
            test_pnat_insert(map + 0x40 * PSTK_RANGE, id, (void *)test_pstk_direct_handler);
        }
        pstk_local_walk(PSTK_RANGE, map, id, test_pstk_bits(5.0f * (float)(id - 0x1c)), scoped);
    }
    assert(pstk_direct_kept == kept + 3 * scoped && way[0] == (scoped ? 9.0f : 5.0f));
    input[0x9058] = 0; /* the mode off: X4's cursor read as before */
    input[0x9062] = 1;
    out[0] = 0.75f;
    pstk_cursor(controller);
    assert(pstk_direct_read == read && test_pstk_ramp[0] == 0.75f &&
           pstk_direct[0] == (scoped ? 5.0f : 0.0f));
    if (!scoped) {
        const float again[3] = {5.0f, 10.0f, 15.0f};
        memcpy(way, again, sizeof(again));
    } else {
        memcpy(way, others, sizeof(others));
    }
    input[0x9058] = 1;
    out[0] = 0.75f; /* what the step before replayed: not this client's last value */
    pstk_cursor_live[0] = 0.125f;
    pstk_cursor(controller);
    assert(test_pstk_way[0] == 5.0f && test_pstk_way[1] == 10.0f && test_pstk_way[2] == 15.0f &&
           test_pstk_ramp[0] == 0.125f && pstk_direct_read == read + 1);
    assert(pstk_cursor_live[0] == 0.2f * 5.0f && pstk_cursor_live[1] == 0.2f * 10.0f &&
           pstk_cursor_live[2] == 0.2f * 15.0f);
    assert(!pstk_direct[0] && !pstk_direct[1] && !pstk_direct[2] && way[0] == (scoped ? 9.0f : 0.0f) &&
           way[2] == (scoped ? 7.0f : 0.0f));
    pstk_cursor(controller); /* the mouse stands still: used up, the ramp from what was just recorded */
    assert(test_pstk_way[0] == 0.0f && test_pstk_ramp[0] == 0.2f * 5.0f && pstk_direct_read == read + 1);
    input[0x9056] = 1; /* cursor steering goes before it */
    assert(!pstk_direct_mode());
    input[0x9056] = 0;
    input[0x9059] = 1; /* only while its key is held */
    assert(!pstk_direct_mode());
    input[0x9128] = 1;
    assert(pstk_direct_mode());
    input[0x9128] = 0;
    memcpy(input + 0x9053, mode, sizeof(mode));
    pnat_fn.cursor_original = original;
}
#include "x4/tests/input/adaptive.h"
/* Aim fixtures: the ship sits at +10/+20/+30 in its zone, axes aligned; the cursor
 * ray point is 1/2/3 in the ship's frame; the stock aim reports what it read. */
static unsigned char test_pstk_zone[64];
static float test_pstk_seen_point[4], test_pstk_seen_distance;
static void *test_pstk_seen_picked;
static unsigned char test_pstk_seen_steer, test_pstk_seen_options[10];
static unsigned test_pstk_aim_calls;
static void test_pstk_transform(void *from, float *t, void *to, uint64_t flag) {
    assert(!flag && t[4] == 1.0f && t[9] == 1.0f && t[14] == 1.0f);
    float d = from == (void *)test_pnat_ship && to == (void *)test_pstk_zone   ? 1.0f
              : from == (void *)test_pstk_zone && to == (void *)test_pnat_ship ? -1.0f
                                                                               : 0.0f;
    assert(d != 0.0f);
    t[0] = 10.0f * d;
    t[1] = 20.0f * d;
    t[2] = 30.0f * d;
}
static void **test_pstk_ship(void *player, void **out) {
    assert(player == test_pnat_player);
    *out = test_pnat_ship;
    return out;
}
static void test_pstk_ray(void *player, float *out, void *relative, uint64_t flag) {
    assert(player == test_pnat_player && relative == test_pnat_ship && !flag);
    out[0] = 1.0f;
    out[1] = 2.0f;
    out[2] = 3.0f;
    out[3] = 0.0f;
}
static unsigned char *test_pstk_zone_of(unsigned char *player) {
    assert(player == test_pnat_player);
    return test_pstk_zone;
}
static unsigned char test_pstk_aim_original(void *controller, float *first, float *second, void *space,
                                            void *weapon, void *transform, float a7, float a8,
                                            unsigned char a9, unsigned char a10, unsigned char a11,
                                            unsigned char a12, unsigned char a13) {
    assert(controller == (void *)test_pnat_controller && space == (void *)test_pstk_zone &&
           weapon == (void *)test_pnat_ship && !transform && a7 == 1.5f && a8 == -2.5f && a9 == 1 && !a10 &&
           a11 == 1 && !a12 && a13 == 1);
    unsigned char *player = test_pnat_player, *input = test_pnat_input;
    memcpy(test_pstk_seen_point, player + 0x6c60, 16);
    memcpy(&test_pstk_seen_distance, player + 0x6c80, 4);
    memcpy(&test_pstk_seen_picked, player + 0x6c88, 8);
    test_pstk_seen_steer = input[0x9053];
    memcpy(test_pstk_seen_options, pnat_base + X4_RVA_OPTIONS_OPTION_AIM_ASSIST, 8); /* the assist words */
    test_pstk_seen_options[8] = pnat_base[X4_RVA_PLAYER_CONTROLLER_INPUT_FIRE_AT_CURSOR];
    test_pstk_seen_options[9] = pnat_base[X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR];
    ++test_pstk_aim_calls;
    memcpy(first, test_pstk_seen_point, 16);
    memcpy(second, test_pstk_seen_point, 16);
    return 1;
}
/* View fixtures: a cockpit camera with FOV factor 0.5, floating off, soft target runtime 0x55. */
static unsigned char test_pview_camera[0x900];
static unsigned char test_pview_floating_value;
static float test_pview_fov(void *camera) {
    assert(camera == (void *)test_pview_camera);
    return 0.5f;
}
static unsigned char test_pview_floating(void) {
    return test_pview_floating_value;
}
static uint64_t test_pview_portable(uint64_t runtime) {
    return runtime == 0x55 ? 0x1055 : 0;
}
/* A call through the PlayerShootController vtable slot, as Weapon::Move makes it (8141c2). */
static unsigned char test_pstk_weapon_aim(unsigned char *region, float *out) {
    pstk_aim_fn fn = *(pstk_aim_fn *)(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT);
    float second[4];
    return fn(test_pnat_controller, out, second, test_pstk_zone, test_pnat_ship, NULL, 1.5f, -2.5f, 1, 0, 1,
              0, 1);
}
/* d88a10's body as the own-ship mapping sees it: the steering mode and the toggle at its call. */
static unsigned char *test_pstk_steer_region, *test_pstk_steer_player;
static unsigned test_pstk_steer_seen;
static void test_pstk_steer_cursor(void *controller) {
    (void)controller;
    test_pstk_steer_seen =
            0x10000u | (unsigned)test_pstk_steer_region[0x2f4b787] << 8 | test_pstk_steer_player[0x6ab0];
}
static void test_pstk_codec(void) {
    pstk_record r, d;
    unsigned char b[PSTK_BYTES_MAX];
    memset(&r, 0, sizeof(r));
    r.flags = PSTK_FLAG_ACTIVE | PSTK_FLAG_CURSOR;
    r.capture16 = 0x0102;
    r.cursor[0] = 0.5f;
    r.cursor[2] = -1.0f;
    r.count = 3;
    r.events[0] = (pstk_event){PSTK_SPACE, 8, 1};
    r.events[1] = (pstk_event){PSTK_STATE, 0x11, 1};
    r.events[2] = (pstk_event){PSTK_RANGE, 4, test_pstk_bits(0.75f)};
    unsigned n = pstk_encode(&r, b);
    assert(n == PSTK_HEAD + 3 * PSTK_EVENT && b[0] == PSTK_VERSION && b[1] == 3 && b[2] == 2 && b[3] == 1 &&
           b[42] == 3 && b[43] == 8 && b[44] == 0xc0 && b[45] == 1);
    assert(pstk_decode(b, n, &d) && d.count == 3 && d.capture16 == 0x0102 && d.cursor[0] == 0.5f &&
           d.cursor[2] == -1.0f && d.events[1].kind == PSTK_STATE && d.events[1].id == 0x11 &&
           d.events[1].value == 1 && d.events[2].value == test_pstk_bits(0.75f));
    /* A menu's edge with the answer of its player's own PC beside it: slots 2..N; nothing above it, and no other kind. */
    for (unsigned v = 0; v < 5; v++) {
        r.events[0].value = v;
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) == (v <= (1u | PSTK_SPACE_HELD)));
        if (v <= (1u | PSTK_SPACE_HELD)) {
            d.count = 1;
            d.flags = 0;
            assert(d.events[0].value == v && pstk_slot_record_ok(&d, 2) && pstk_slot_record_ok(&d, 1) == (v < 2));
        }
    }
    r.events[0].value = 1;
    r.events[1].value = PSTK_SPACE_HELD;
    n = pstk_encode(&r, b);
    assert(!pstk_decode(b, n, &d));
    /* The wire test vector of tests/test_native_gate_inputs.py (STOCK). */
    memset(&r, 0, sizeof(r));
    r.flags = PSTK_FLAG_ACTIVE;
    r.capture16 = 0x0102;
    r.count = 1;
    r.events[0] = (pstk_event){PSTK_STATE, 0x11, 1};
    n = pstk_encode(&r, b);
    char hex[2 * PSTK_BYTES_MAX + 1];
    pilot_hex(b, n, hex);
    assert(!strcmp(hex, "05010201"
                        "000000000000000000000000"
                        "000000000000000000000000"
                        "00"
                        "00000000000000000000000000"
                        "01"
                        "1140"
                        "01000000"));
    /* Refusals: version, count/length, id, values, SPACE id, non-replay id, cursor and aim bits without their flag (the
     * flags byte has no unknown bit left: the stall mark decodes). */
    unsigned char c[PSTK_BYTES_MAX];
    memcpy(c, b, n);
    c[0] = 2;
    assert(!pstk_decode(c, n, &d));
    assert(PSTK_FLAGS_KNOWN ==
           0xffu);   /* every bit of the flags byte has a meaning (the pick 64, the stall mark 128) */
    memcpy(c, b, n);
    c[1] = (unsigned char)(b[1] | PSTK_FLAG_HITCH);
    assert(pstk_decode(c, n, &d) && (d.flags & PSTK_FLAG_HITCH));
    memcpy(c, b, n);
    assert(!pstk_decode(c, n - 1, &d));
    c[42] = 32;
    assert(!pstk_decode(c, n, &d));
    memcpy(c, b, n);
    c[43] = 0x00;
    c[44] = 0x42;
    assert(!pstk_decode(c, n, &d));                 /* state id 512 */
    memcpy(c, b, n);
    c[45] = 2;
    assert(!pstk_decode(c, n, &d));                                 /* state value 2 */
    memcpy(c, b, n);
    c[43] = 0x7b;
    c[44] = 0x00;
    assert(!pstk_decode(c, n, &d));                  /* action 0x7b with value 1 */
    memcpy(c, b, n);
    c[43] = 0x7b;
    c[44] = 0x00;
    c[45] = 0;
    assert(pstk_decode(c, n, &d));            /* action 0x7b, value 0 */
    memcpy(c, b, n);
    c[43] = 0x09;
    c[44] = 0xc0;
    assert(!pstk_decode(c, n, &d));                  /* SPACE context 9 */
    memcpy(c, b, n);
    c[43] = 0x30;
    c[44] = 0x01;
    assert(!pstk_decode(c, n, &d));                  /* action 0x130 scan: refused id */
    memcpy(c, b, n);
    c[43] = 0x18;
    c[44] = 0x40;
    assert(!pstk_decode(c, n, &d));                  /* fire: refused */
    memcpy(c, b, n);
    c[43] = 0x04;
    c[44] = 0x80;
    c[45] = 0;
    c[46] = 0;
    c[47] = 0xc0;
    c[48] = 0x7f;
    assert(!pstk_decode(c, n, &d)); /* range NaN */
    memcpy(c, b, n);
    c[5] = 1;
    assert(!pstk_decode(c, n, &d));                                  /* cursor bits without the flag */
    memcpy(c, b, n);
    c[17] = 1;
    assert(!pstk_decode(c, n, &d));                                 /* aim bits without the flag */
    memcpy(c, b, n);
    c[28] = 1;
    assert(!pstk_decode(c, n, &d));                                 /* steering flag without the aim flag */
    memcpy(c, b, n);
    c[29] = 1;
    assert(!pstk_decode(c, n, &d));                                 /* view bits without the view flag */
    memcpy(c, b, n);
    c[31] = 1;
    assert(!pstk_decode(c, n, &d));                                 /* FOV bits without the view flag */
    memcpy(c, b, n);
    c[34] = 1;
    assert(!pstk_decode(c, n, &d));                                 /* soft target without the view flag */
    /* View: cockpit and floating bits, the FOV factor, the soft target's portable ID. */
    memset(&r, 0, sizeof(r));
    r.flags = PSTK_FLAG_VIEW;
    r.view = 3;
    r.fov = 0.75f;
    r.target = 0x0102030405060708ULL;
    n = pstk_encode(&r, b);
    assert(n == PSTK_HEAD && b[29] == 3 && b[34] == 8 && b[41] == 1);
    assert(pstk_decode(b, n, &d) && d.view == 3 && d.fov == 0.75f && d.target == 0x0102030405060708ULL);
    memcpy(c, b, n);
    c[29] = 4;
    assert(!pstk_decode(c, n, &d));
    memcpy(c, b, n);
    c[30] = 0;
    c[31] = 0;
    c[32] = 0xc0;
    c[33] = 0x7f;
    assert(!pstk_decode(c, n, &d));  /* FOV NaN */
    /* Aim: a point in the ship's frame and the mouse steering flag. */
    memset(&r, 0, sizeof(r));
    r.flags = PSTK_FLAG_AIM;
    r.aim[0] = 1.5f;
    r.aim[1] = -2.0f;
    r.aim[2] = 3.0f;
    r.steer = 1;
    n = pstk_encode(&r, b);
    assert(n == PSTK_HEAD && b[1] == PSTK_FLAG_AIM && b[28] == 1);
    assert(pstk_decode(b, n, &d) && d.aim[0] == 1.5f && d.aim[1] == -2.0f && d.aim[2] == 3.0f &&
           d.steer == 1 && !d.count);
    memcpy(c, b, n);
    c[28] = (PSTK_FLY_KNOWN + 1u) << PSTK_FLY_SHIFT;
    assert(!pstk_decode(c, n, &d)); /* bits 1 and 2: players/input/pilot_aim.h; a flight option nobody knows */
    /* The player's own flight options, beside the steering bits and without the aim. */
    r.fly = PSTK_FLY_NO_ROLL;
    n = pstk_encode(&r, b);
    assert(b[28] == 9 && pstk_decode(b, n, &d) && d.steer == 1 && d.fly == PSTK_FLY_NO_ROLL);
    memset(&r, 0, sizeof(r));
    r.fly = PSTK_FLY_NO_ROLL;
    n = pstk_encode(&r, b);
    assert(!b[1] && b[28] == 8 && pstk_decode(b, n, &d) && !d.steer && d.fly == PSTK_FLY_NO_ROLL);
    memcpy(c, b, n);
    c[16] = 0;
    c[17] = 0;
    c[18] = 0xc0;
    c[19] = 0x7f;
    assert(!pstk_decode(c, n, &d));  /* aim NaN */
    /* Verdicts: the replay, refuse and local sets are disjoint per kind. */
    for (unsigned k = 0; k < 3; k++) {
        for (int id = 0; id < 512; id++) {
            unsigned v = pstk_verdict(k, id);
            int listed = 0;
            if (k == 0) {
                listed = pstk_listed(pstk_replay_actions, PSTK_COUNT(pstk_replay_actions), id) +
                         pstk_listed(pstk_refuse_actions, PSTK_COUNT(pstk_refuse_actions), id);
            }
            if (k == 1) {
                listed = pstk_listed(pstk_replay_states, PSTK_COUNT(pstk_replay_states), id) +
                         pstk_listed(pstk_refuse_states, PSTK_COUNT(pstk_refuse_states), id);
            }
            if (k == 2) {
                listed = pstk_listed(pstk_replay_ranges, PSTK_COUNT(pstk_replay_ranges), id) +
                         pstk_listed(pstk_refuse_ranges, PSTK_COUNT(pstk_refuse_ranges), id);
            }
            assert(listed <= 1 && (listed == 1) == (v != PSTK_LOCAL));
        }
    }
    assert(pstk_verdict(PSTK_STATE, 0x11) == PSTK_REPLAY && pstk_verdict(PSTK_ACTION, 0x12f) == PSTK_REPLAY &&
           pstk_verdict(PSTK_RANGE, 4) == PSTK_REPLAY);
    assert(pstk_verdict(PSTK_STATE, 0x5b) == PSTK_REFUSE && pstk_verdict(PSTK_ACTION, 0xb3) == PSTK_REFUSE &&
           pstk_verdict(PSTK_RANGE, 0x11) == PSTK_REFUSE);
    assert(pstk_verdict(PSTK_ACTION, 0xa9) == PSTK_LOCAL && pstk_verdict(PSTK_RANGE, 0x1d) == PSTK_LOCAL &&
           pstk_verdict(PSTK_STATE, 0x82) == PSTK_LOCAL);
    /* The session keys (pause, quick save, quick load, the save and load menus): refused for every slot, and named. */
    {
        static const int keys[] = {0x75, 0x82, 0x83, 0xa0, 0xa1};
        static const char *const names[] = {"PAUSE", "QUICKSAVE", "QUICKLOAD", "SAVEGAMEMENU",
                                            "LOADGAMEMENU"};
        for (unsigned i = 0; i < 5; i++) {
            assert(pstk_verdict(PSTK_ACTION, keys[i]) == PSTK_REFUSE &&
                   pstk_verdict_slot(PSTK_ACTION, keys[i], 1) == PSTK_REFUSE &&
                   pstk_verdict_slot(PSTK_ACTION, keys[i], 2) == PSTK_REFUSE);
            assert(!strcmp(pnat_name(PNAT_ACTION, (unsigned)keys[i]), names[i]) &&
                   pnat_blocked(PNAT_ACTION, keys[i]));
            assert(pstk_verdict(PSTK_STATE, keys[i]) != PSTK_REFUSE ||
                   keys[i] == 0x5b);   /* the action ids only */
        }
    }
    /* SETA: refused for every slot, player 1 too (one game speed for everybody). */
    assert(pstk_verdict(PSTK_ACTION, 0xe1) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 1) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 2) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 3) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 8) == PSTK_REFUSE &&
           !strcmp(pnat_name(PNAT_ACTION, 0xe1), "TOGGLE_SETA_MODE"));
    /* Every pnat refused id stays out of the replay set. */
    for (unsigned i = 0; i < PNAT_BLOCKED_COUNT; i++) {
        const pnat_id *b2 = &pnat_blocked_ids[i];
        int allowed = (b2->kind == PNAT_ACTION && (b2->id == 0x12f || b2->id == 0x131 || b2->id == 0xdd)) ||
                      (b2->kind == PNAT_STATE && (b2->id == 0x11 || b2->id == 0x50 || b2->id == 0x85)) ||
                      (b2->kind == PNAT_ACTION && b2->id == 0x148);
        assert(allowed ? pstk_verdict(b2->kind, b2->id) == PSTK_REPLAY
                       : pstk_verdict(b2->kind, b2->id) == PSTK_REFUSE);
    }
}
static int test_pstk_quiet_8(uint64_t capture) {
    return capture == 8;
}
static int test_pstk_travel;   /* uirep_menu_hold_travel's answer in the menu tests */
static int test_pstk_menu_travel(unsigned k) {
    (void)k;
    return test_pstk_travel;
}
static int test_pmag_feedback_n, test_pmag_feedback_state;
static void test_pmag_feedback(int state) {
    ++test_pmag_feedback_n;
    test_pmag_feedback_state = state;
}   /* the magnet's X4 feedback call */
static void test_pstk_lever(unsigned char *input, unsigned char *map, unsigned two, float value,
                            int release) {
    const float want = two ? value : (value + 1.0f) * 0.5f;
    unsigned char *header = map + 0x40 * PSTK_RANGE;
    input[PSTK_THROTTLE_TWO_WAY] = (unsigned char)two;
    memset(&pstk_build, 0, sizeof(pstk_build));
    test_pstk_call_count = 0;
    pnat_dispatch_range(map, 4, value);
    assert(pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_RANGE && pstk_build.events[0].id == 4 &&
           pstk_build.events[0].value == test_pstk_bits(want));
    assert(!test_pstk_call_count && input[PSTK_THROTTLE_TWO_WAY] == two);
    for (unsigned sw = 0; sw < 2; sw++) {
        input[PSTK_THROTTLE_TWO_WAY] = (unsigned char)sw;
        test_pstk_call_count = 0;
        test_pstk_range_switch = 9;
        pstk_replay_walk(header, PSTK_RANGE, 4, pstk_build.events[0].value);
        assert(test_pstk_call_count >= 1 && test_pstk_calls[0].what == 'g' && test_pstk_calls[0].id == 4 &&
               test_pstk_calls[0].value == want && test_pstk_range_switch == 1 &&
               input[PSTK_THROTTLE_TWO_WAY] == sw);
        if (release) {
            test_pstk_call_count = 0;
            test_pstk_range_switch = 9;
            pstk_walk(header, PSTK_RANGE, 4, 0);
            assert(test_pstk_call_count >= 1 && test_pstk_calls[0].value == 0.0f &&
                   test_pstk_range_switch == 1 && input[PSTK_THROTTLE_TWO_WAY] == sw);
        }
    }
}
/* Each player's own flight options: X4's byte is slot 1's while the world runs, slot k's in its scope, this PC's
 * while its UI runs, and its own again when the session stops. */
/* X4's find for one ship (another ship's chair, below). */
static unsigned char *test_pstk_other_ship;
static void *test_pstk_find_other(void *map, uint64_t id, unsigned kind) {
    (void)map;
    (void)kind;
    return test_pstk_other_ship && !memcmp(test_pstk_other_ship + 8, &id, 8) ? test_pstk_other_ship : NULL;
}

static void test_pstk_flight(unsigned char *region) {
    unsigned char *const roll = region + X4_RVA_OPTIONS_OPTION_AUTOROLL,
                         *const avoid = region + X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST,
                         *const boost = region + X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST,
                         *const menus = region + X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS;
    const int own_was = pstk_own_options;
    const unsigned char roll_was = *roll, avoid_was = *avoid, boost_was = *boost, menus_was = *menus;
    char text[128];
    *avoid = 1;
    *boost = *menus = 0;
    pstk_record on, off;
    memset(&on, 0, sizeof(on));
    memset(&off, 0, sizeof(off));
    off.fly = PSTK_FLY_NO_ROLL;
    pstk_own_options = 0; /* every option is the session's: nothing here touches it */
    assert(pstk_verdict(PSTK_ACTION, PSTK_KEY_AUTO_ROLL) == PSTK_REFUSE &&
           pstk_verdict(PSTK_ACTION, PSTK_KEY_AIM_ASSIST) == PSTK_REFUSE);
    pstk_fly_start();
    *roll = 0;
    pstk_fly_step();
    pstk_fly_show();
    pstk_fly_shown();
    pstk_fly_replay(1, &off);
    pstk_fly_enter(2);
    pstk_fly_leave();
    pstk_fly_stop();
    assert(!*roll && pstk_fly_rolls(1) && pstk_fly_rolls(2) && !pstk_fly_told);
    pstk_own_options = 1;
    assert(pstk_verdict_slot(PSTK_ACTION, PSTK_KEY_AUTO_ROLL, 1) == PSTK_LOCAL &&
           pstk_verdict_slot(PSTK_ACTION, PSTK_KEY_AUTO_ROLL, 2) == PSTK_LOCAL &&
           pstk_verdict_slot(PSTK_ACTION, PSTK_KEY_AIM_ASSIST, 1) == PSTK_LOCAL &&
           pstk_verdict_slot(PSTK_ACTION, PSTK_KEY_AIM_ASSIST, 2) == PSTK_LOCAL);
    pstk_fly_start(); /* off on this PC: X4's default until the first record says it */
    pstk_fly_step();
    assert(*roll == 1 && pstk_fly_own == PSTK_FLY_NO_ROLL && pstk_fly_rolls(1));
    pstk_fly_show();
    assert(!*roll); /* the menu and the HUD show this PC's */
    pstk_fly_shown();
    assert(*roll == 1 && !pstk_fly_turned);
    pstk_fly_replay(1, &off);
    pstk_fly_replay(2, &on);
    pstk_fly_replay(PILOT_SLOTS, &off);
    assert(!*roll && !pstk_fly_rolls(1) && pstk_fly_rolls(2) && !pstk_fly_rolls(PILOT_SLOTS) &&
           pstk_fly_told == 2);
    pstk_fly_enter(2);
    assert(*roll == 1);
    pstk_fly_leave();
    assert(!*roll);
    pstk_fly_enter(PILOT_SLOTS);
    assert(!*roll);
    pstk_fly_leave();
    pstk_fly_step(); /* nobody turned anything */
    assert(!*roll && pstk_fly_own == PSTK_FLY_NO_ROLL && !pstk_fly_turned);
    pstk_fly_show();
    *roll = 1; /* turned on in the options menu: this PC's, the ship's not before a record says it */
    pstk_fly_shown();
    assert(!*roll && !pstk_fly_own && pstk_fly_turned == 1 && !pstk_fly_rolls(1));
    pstk_fly_show();
    assert(*roll == 1);
    pstk_fly_shown();
    pstk_fly_replay(1, &on);
    assert(*roll == 1 && pstk_fly_rolls(1) && pstk_fly_told == 3);
    *roll = 0; /* turned outside the menu, by the key: taken over at the next step */
    pstk_fly_step();
    assert(*roll == 1 && pstk_fly_own == PSTK_FLY_NO_ROLL && pstk_fly_turned == 2);
    pstk_fly_replay(PILOT_SLOTS, NULL); /* a slot without a record: X4's default */
    assert(pstk_fly_rolls(PILOT_SLOTS) && pstk_fly_told == 4);
    assert(pstk_fly_status(text, sizeof(text)) && !strcmp(text, " fly=1/0.0.0.0.0.0.0.0/2/4") &&
           !pstk_fly_status(text, 8));
    pstk_fly_start(); /* a load in the running game: this PC's own is read again, not slot 1's */
    assert(!*roll);
    pstk_fly_step();
    assert(*roll == 1 && pstk_fly_own == PSTK_FLY_NO_ROLL);
    pstk_fly_stop();
    assert(!*roll);
    pstk_fly_step(); /* over: X4's byte is this PC's */
    pstk_fly_show();
    pstk_fly_shown();
    assert(!*roll && *avoid == 1);
    /* Every option by itself: on this PC, in the record, in slot k's scope, in the menu. */
    static const struct {
        unsigned rva;
        unsigned char bit, plain;
    } options[] = {{X4_RVA_OPTIONS_OPTION_AUTOROLL, 1, 1},
                   {X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST, 2, 1},
                   {X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST, 4, 0},
                   {X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS, 8, 0}};
    assert(PSTK_COUNT(options) == PSTK_COUNT(pstk_fly_options));
    for (unsigned i = 0; i < PSTK_COUNT(options); i++) {
        unsigned char *const byte = region + options[i].rva;
        const unsigned char plain = options[i].plain;
        pstk_fly_start();
        for (unsigned j = 0; j < PSTK_COUNT(options); j++) {
            region[options[j].rva] = options[j].plain ^ (j == i); /* only this one is not X4's plain value */
        }
        pstk_fly_step();
        assert(pstk_fly_own == options[i].bit && *byte == plain);
        assert(pstk_fly_toggles() == (byte == boost)); /* the look ahead asks for the own, not slot 1's byte */
        off.fly = options[i].bit;
        pstk_fly_replay(2, &off);
        pstk_fly_enter(2);
        for (unsigned j = 0; j < PSTK_COUNT(options); j++) {
            assert(region[options[j].rva] == (options[j].plain ^ (j == i)));
        }
        pstk_fly_leave();
        pstk_fly_show();
        assert(*byte == !plain);
        *byte = plain; /* turned back in the menu */
        pstk_fly_shown();
        assert(!pstk_fly_own && pstk_fly_turned == 1 && *byte == plain);
        pstk_fly_stop();
        assert(*byte == plain);
    }
    pstk_fly_start();
    *boost = 1; /* without a session X4's byte answers */
    assert(pstk_fly_toggles());
    pstk_own_options = own_was;
    *roll = roll_was;
    *avoid = avoid_was;
    *boost = boost_was;
    *menus = menus_was;
}
static void test_pilot_stock(void) {
    pstk_focus_forced = 1;
    test_pstk_codec();
    unsigned char *saved_image_base = pnat_base;
    pnat_fns saved_fns = pnat_fn;
    pstk_fns saved_pstk = pstk_fn;
    uint64_t saved_issued = stats.issued;
    unsigned saved_slot = stats.slot;
    const void *saved_ptrs[PSTK_HANDLERS];
    memcpy(saved_ptrs, pstk_handler_ptrs, sizeof(saved_ptrs));
    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    pnat_fn = (pnat_fns){test_pnat_refresh,    test_pnat_controller_of,  test_pnat_option,
                         test_pnat_steer_mode, test_pnat_steer_direct,   test_pnat_steer_reset,
                         test_pnat_throttle,   test_pnat_match_reset,    test_pnat_state,
                         test_pnat_range,      test_pnat_space_original, test_pstk_cursor_original,
                         test_pnat_time};
    pstk_fn = (pstk_fns){test_pstk_handoff, test_pstk_release,   test_pstk_started,      test_pstk_stopped,
                         test_pstk_curve,   test_pstk_authority, test_pstk_aim_original, test_pstk_transform,
                         test_pstk_ship,    test_pstk_ray,       test_pstk_zone_of};
    {
        void *aim = (void *)test_pstk_aim_original;
        memcpy(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT, &aim, 8);
    }
    pview_fns saved_view = pview_fn;
    pview_fn = (pview_fns){test_pview_fov, test_pview_floating, test_pview_portable};
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        memcpy(region + pview_sites[i].rva, pview_sites[i].original, pview_sites[i].length);
    }
    test_pview_floating_value = 0;
    *(uint64_t *)(test_pnat_player + 0x6dd0) = 0x55;
    /* No registry map here (an earlier synthetic test can leave one at image+0x6cf1500): the soft target
     * above stays unresolved, as it did while the retired tests ran in between. */
    void *saved_registry_map = NULL;
    if (image) {
        memcpy(&saved_registry_map, X4P(0x6cf1500), 8);
        memset(X4P(0x6cf1500), 0, 8);
    }
    DWORD saved_ui_thread = ui_thread;
    ui_thread = GetCurrentThreadId();
    memset(test_pnat_player + 0x6c60, 0, 0x40);
    pstk_handler_ptrs[0] = (void *)test_pstk_action;
    pstk_handler_ptrs[1] = (void *)test_pstk_state;
    pstk_handler_ptrs[2] = (void *)test_pstk_range;
    pstk_handler_ptrs[3] = (void *)test_pstk_action;
    pstk_handler_ptrs[4] = (void *)test_pstk_state;
    unsigned char *input = test_pnat_input, *controller = test_pnat_controller, *map = input + 0x63e0;
    memset(test_pnat_input, 0, sizeof(test_pnat_input));
    input[PSTK_THROTTLE_TWO_WAY] = 1;
    memset(test_pnat_universe, 0, sizeof(test_pnat_universe));
    void *p = input;
    memcpy(region + PNAT_INPUT, &p, 8);
    p = test_pnat_universe;
    memcpy(region + PNAT_UNIVERSE, &p, 8);
    memcpy(region + PNAT_OPTIONS, &p, 8);
    p = test_pnat_player;
    memcpy(test_pnat_universe + 0x230, &p, 8);
    static unsigned char config[0x300];
    memset(config, 0, sizeof(config));
    p = config;
    memcpy(region + PNAT_CONFIG, &p, 8);
    test_pnat_vtable[49] = (void *)test_pnat_assist;
    p = test_pnat_vtable;
    memcpy(controller, &p, 8);
    p = test_pnat_ship;
    memcpy(controller + 0x28, &p, 8);
    test_pnat_ship[0xd1] = 1;
    test_pnat_cursor_vtable[1] = (void *)test_pnat_cursor_slot1;
    test_pnat_cursor_vtable[2] = (void *)test_pnat_cursor_slot2;
    p = test_pnat_cursor_vtable;
    memcpy(test_pnat_cursor_object, &p, 8);
    p = test_pnat_cursor_object;
    memcpy(input + 0x8fe0, &p, 8);
    test_pnat_vector[0] = (void *)test_pnat_handler_action;
    test_pnat_vector[1] = region + PNAT_SPACE_RVA;
    test_pnat_vector[2] = (void *)test_pnat_handler_state;
    p = test_pnat_vector;
    memcpy(input + 0x10, &p, 8);
    p = test_pnat_vector + 3;
    memcpy(input + 0x18, &p, 8);
    for (unsigned i = 0; i < 3; i++) {
        p = region + pnat_vf_originals[i];
        memcpy(region + PNAT_VTABLE + 8 * pnat_vf_slots[i], &p, 8);
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        test_pnat_bytes(pnat_patches[i].rva, pnat_patches[i].expected);
    }
    for (unsigned kind = 0; kind < 3; kind++) {
        pnat_node *h = (pnat_node *)(map + 0x40 * kind);
        memset(h, 0, 0x40);
        h->parent = h;
    }
    test_pnat_node_count = 0;
    unsigned char *states = map + 0x40, *ranges = map + 0x80;
    test_pnat_insert(map, 0x12f, (void *)test_pstk_action);
    test_pnat_insert(map, 0xa9, (void *)test_pstk_local_handler);
    test_pnat_insert(map, 0x130, (void *)test_pstk_action);
    test_pnat_insert(states, 0x11, (void *)test_pstk_state);
    test_pnat_insert(states, 0xd, (void *)test_pstk_state);
    test_pnat_insert(ranges, 4, (void *)test_pstk_range);
    {
        void *camera = test_pview_camera;
        memset(test_pview_camera, 0, sizeof(test_pview_camera));
        memcpy(test_pnat_universe + 0x3d0, &camera, 8);
    }
    /* Arming: slot 1's client captures (no device), every other client replays. */
    pilot_armed = 1;
    pilot_suppress = 1;
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_slot_count = 2;
    pilot_delay = 3;
    /* Every refusal names itself (gate.pilot_stock returns it to the probe). */
    pnat_armed = 0;
    pnat_mode = 0;
    stats.slot = 2;
    assert(!pnat_arm_stock_using(1, 1) && !strcmp(pstk_arm_why, "capture_not_a_stock_slot"));
    stats.slot = 1;
    pilot_source = PILOT_SOURCE_SCRIPT;
    assert(!pnat_arm_stock_using(1, 1) && !strcmp(pstk_arm_why, "not_wire"));
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_suppress = 0;
    assert(!pnat_arm_stock_using(1, 1) && !strcmp(pstk_arm_why, "no_suppress"));
    pilot_suppress = 1;
    pilot_armed = 0;
    assert(!pnat_arm_stock_using(1, 1) && !strcmp(pstk_arm_why, "pilot_not_armed"));
    pilot_armed = 1;
    assert(!pnat_arm_stock_using(1, 2) && !strcmp(pstk_arm_why, "slots_without_1")); /* slot 1 always */
    assert(!pnat_arm_stock_using(1, 5) && !strcmp(pstk_arm_why, "slots_range")); /* slots in range */
    assert(!pnat_arm_stock_using(0, 1) &&
           !strcmp(pstk_arm_why, "stock_slot_not_capturing")); /* capture on its client */
    assert(pnat_arm_stock_using(1, 1) && pnat_mode == PNAT_MODE_STOCK && pstk_capturing && pstk_slot == 1 &&
           pilot_stock_slots == 1 && pstk_slot_mask == 1 && pstk_capture_slot == 1 && !pslot_armed);
    /* Identical rerun only. */
    assert(pnat_arm_stock_using(1, 1) && !pnat_arm_stock_using(0, 1) &&
           !strcmp(pstk_arm_why, "rerun_capture") && !pnat_arm_stock_using(1, 3) &&
           !strcmp(pstk_arm_why, "rerun_slots") && !pnat_arm_using(1));
    /* Schedule: start 10 (take 7, live 8), stop 40, delay 3: records from 8, replay from 11. */
    pilot_start = 10;
    pilot_stop = 40;
    pilot_controls_owned = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pnat_installed = 0;
    pnat_restored = 1;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].player = 0;
    uint32_t *counter = (uint32_t *)(region + PNAT_COUNTER);
    unsigned char *contexts = region + PNAT_CONTEXTS, *flight = region + PNAT_FLIGHT;
    *counter = 0;
    *contexts = 1;
    *flight = 0;
    /* The aim slot is taken from the first pass of the session; until the first replay it aims straight ahead. */
    assert(pnat_pass(7, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           pilot_controls_owned);
    assert(pstk_aim_installed && pstk_aim_intact() &&
           *(void **)(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT) == (void *)pstk_aim);
    /* The view sites: a jump (or the re-pointed call) to the trampolines near the image; neutral until a record. */
    assert(pview_installed && pview_intact() && pview_page);
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        const pview_site *s = &pview_sites[i];
        int32_t rel;
        memcpy(&rel, region + s->rva + 1, 4);
        assert(region[s->rva] == (s->kind == PVIEW_CALL ? 0xe8 : 0xe9) &&
               region + s->rva + 5 + rel == pview_tramp(i));
        assert(!memcmp(region + s->rva + PVIEW_PATCH, s->original + PVIEW_PATCH,
                       s->length - PVIEW_PATCH)); /* the tail is left */
    }
    {
        const unsigned char *t = pview_tramp(PVIEW_FOV);
        void *target = NULL;
        static const unsigned char tail[12] = {0xff, 0xd0, 0xf3, 0x44, 0x0f, 0x59,
                                               0xd8, 0xf3, 0x44, 0x0f, 0x59, 0xc8};
        memcpy(&target, t + 2, 8);
        assert(t[0] == 0x48 && t[1] == 0xb8 && target == (void *)pview_fov_stub && !memcmp(t + 10, tail, 12));
        memcpy(&target, t + 28, 8);
        assert(t[22] == 0xff && t[23] == 0x25 && target == region + 0xd93087);
        t = pview_tramp(PVIEW_SHIP);
        assert(t[0] == 0x48 && t[1] == 0x8b && t[2] == 0xd8);
        memcpy(&target, t + 5, 8);
        assert(target == (void *)pview_external_stub);
        memcpy(&target, t + 28, 8);
        assert(target == region + 0x7d4eb5);
        memcpy(&target, t + 42, 8);
        assert(target == region + 0x7d4d93);
        t = pview_tramp(PVIEW_WEAPON);
        memcpy(&target, t + 6, 8);
        assert(t[0] == 0xff && t[1] == 0x25 && target == (void *)pview_floating_stub);
    }
    stats.issued = 7;
    assert(pview_fov_stub() == 1.0f && pview_cockpit_stub() == 1 && !pview_external_stub() &&
           !pview_floating_stub());
    {
        float out[4];
        stats.issued = 7;
        test_pnat_player[0x6c80] = 0x11;
        input[0x9053] = 1;
        assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_aim_calls == 1 &&
               test_pstk_seen_point[0] == 10.0f && test_pstk_seen_point[1] == 20.0f &&
               test_pstk_seen_point[2] == 1030.0f && test_pstk_seen_distance == 1.0f &&
               test_pstk_seen_picked == (void *)test_pnat_player && !test_pstk_seen_steer &&
               out[2] == 1030.0f && pstk_aim_neutral == 1 && pstk_aim_replaced == 1);
        assert(test_pnat_player[0x6c80] == 0x11 && input[0x9053] == 1 &&
               !*(uint64_t *)(test_pnat_player + 0x6c88)); /* put back */
        input[0x9053] = 0;
        test_pnat_player[0x6c80] = 0;
    }
    assert(!pnat_pass(8, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pnat_stage, "stock_slot_not_occupied") && pilot_stop_reason() == PSTK_STOP_REASON);
    pnat_failed = 0;
    pilot_slots[0].player = 1;
    /* Flight Assist OFF in a save/resync snapshot makes unpatched AGENT_HAS_AUTHORITY return 0;
     * go_live (tick 8) must still succeed while controls are parked and flight == 0. */
    test_pnat_assist_value = 0;
    assert(pnat_authority_stock(controller) == 0);
    assert(pnat_pass(8, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           pnat_installed && pnat_is_live() && !pilot_controls_owned && pstk_capture_start == 8 &&
           pstk_first_apply == 11 && !pstk_flight && pstk_flight_known);
    test_pnat_assist_value = 1;
    /* Stock subset: no transform routers, no authority patch, no routed controller. */
    assert(*(void **)(region + PNAT_VTABLE + 48) == region + 0xd8a680 &&
           !memcmp(region + PNAT_AUTHORITY_RVA, pnat_patches[0].expected, 16) && !pnat_route_controller &&
           test_pnat_vector[1] == (void *)pnat_space);
    for (unsigned i = 1; i < PNAT_PATCH_COUNT; i++) {
        assert(pnat_patches[i].installed && region[pnat_patches[i].rva] == 0x48);
    }
    /* Capture on slot 1's client: SPACE edge, replay ids recorded (not run), refused logged, local run. */
    stats.issued = 8;
    test_pstk_call_count = 0;
    test_pnat_refreshes = 0;
    input[0x9053] = 0;
    pnat_space(8, 1);
    assert(input[0x9062] == 1 && input[0x9064] == 1 && !*flight && test_pnat_refreshes == 1 &&
           !test_pstk_count('H') && pstk_local_active == 1);
    pnat_dispatch_state(map, 0x11, 1);
    pnat_dispatch_range(map, 4, 0.75f);
    pnat_dispatch_action(map, 0x12f);
    assert(!test_pstk_call_count && pstk_build.count == 4);
    pnat_refused = 0;
    pnat_dispatch_action(map, 0x130);
    pnat_dispatch_state(map, 0x18, 1);
    assert(!test_pstk_call_count && pnat_refused == 2);
    pnat_dispatch_action(map, 0xa9);
    assert(test_pstk_count('l') == 1 && pstk_build.count == 4);
    /* The focus rule: without the focus an engaging presentation id does not run (two windows on one PC share the cursor),
     * a release does; nothing is recorded either way. */
    {
        const LONG64 dropped = pstk_local_unfocused, ranges = pstk_local_ranges;
        pstk_focus_forced = -1;
        pnat_dispatch_action(map, 0xa9);
        pnat_dispatch_range(map, 0x1d, 0.5f);
        assert(test_pstk_count('l') == 1 && pstk_local_unfocused == dropped + 2 &&
               pstk_local_ranges == ranges && pstk_build.count == 4);
        pnat_dispatch_range(map, 0x1d, 0.0f);
        assert(pstk_local_ranges == ranges + 1 && pstk_local_unfocused == dropped + 2 &&
               pstk_build.count == 4);
        pstk_focus_forced = 1;
    }
    /* Local keys name themselves. Scripted local input queues a presentation id (never a replay or refused id, never off
     * the frame thread) and the pass runs it as this client's own key, through the local path, recording nothing. */
    {
        const pstk_local_key *last = &pstk_local_keys[(pstk_local_key_count - 1) % PSTK_LOCAL_KEYS];
        assert(pstk_local_key_count >= 1 && last->id == 0xa9 && last->kind == PSTK_ACTION &&
               !last->scripted && last->tick == 8);
        const LONG64 pressed = pstk_local_pressed, ranges = pstk_local_ranges;
        pstk_local_queued = 0;
        assert(pstk_local_press(PSTK_ACTION, 0xa9, 0) && pstk_local_queued == 1 &&
               test_pstk_count('l') == 1 && pstk_local_pressed == pressed);
        assert(!pstk_local_press(PSTK_ACTION, 0x12f, 0) && !pstk_local_press(PSTK_ACTION, 0x130, 0) &&
               !pstk_local_press(PSTK_ACTION, 0xa9, 1) && !pstk_local_press(PSTK_STATE, 0xa9, 2) &&
               !pstk_local_press(PSTK_KINDS, 0xa9, 0) && !pstk_local_press(PSTK_ACTION, 512, 0));
        ui_thread = GetCurrentThreadId() + 1;
        assert(!pstk_local_press(PSTK_ACTION, 0xa9, 0));
        ui_thread = GetCurrentThreadId();
        assert(pstk_local_queued == 1);
        pstk_local_drain();
        assert(!pstk_local_queued && test_pstk_count('l') == 2 && pstk_local_pressed == pressed + 1 &&
               pstk_build.count == 4 && !uirep_dispatch_depth);
        pstk_local_drain();
        assert(test_pstk_count('l') == 2 && pstk_local_pressed == pressed + 1); /* once */
        for (unsigned i = 0; i < PSTK_LOCAL_QUEUE; i++) {
            assert(pstk_local_press(PSTK_ACTION, 0xa9, 0));
        }
        assert(!pstk_local_press(PSTK_ACTION, 0xa9, 0) && pstk_local_queued == PSTK_LOCAL_QUEUE);
        pstk_local_queued = 0; /* full */
        pstk_local_note(PSTK_RANGE, 0x33, 0);
        assert(pstk_local_ranges == ranges + 1);
        char keys[PSTK_LOCAL_KEYS * 32 + 2];
        pstk_local_keys_text(keys, sizeof(keys));
        assert(!strcmp(keys + strlen(keys) - 14, "8:a:a9,8:a:a9*"));
        char small[10];
        pstk_local_keys_text(small, sizeof(small));
        assert(strlen(small) < sizeof(small)); /* stops before an entry that does not fit */
        const uint64_t saved_count = pstk_local_key_count;
        pstk_local_key_count = 0;
        pstk_local_keys_text(keys, sizeof(keys));
        assert(!strcmp(keys, "-"));
        for (unsigned i = 0; i < PSTK_LOCAL_KEYS + 3; i++) {
            pstk_local_note(PSTK_STATE, 0x40 + (int)i, 0);
        }
        pstk_local_keys_text(keys, sizeof(keys));
        assert(!strncmp(keys, "8:s:43,", 7) && strstr(keys, ",8:s:4a"));
        pstk_local_key_count = saved_count;
        /* The auto roll key turns this PC's own choice; the ships of the step it falls in fly by their records. */
        {
            unsigned char *const roll = pnat_base + X4_RVA_OPTIONS_OPTION_AUTOROLL;
            const unsigned char roll_was = *roll;
            const int own_was = pstk_own_options;
            pstk_own_options = 1;
            pstk_fly_start();
            *roll = 1;
            pstk_fly_step();
            pstk_fly_slots[0] = PSTK_FLY_NO_ROLL; /* player 1 has it off */
            pstk_fly_place(PSTK_FLY_NO_ROLL);
            test_pnat_insert(map, PSTK_KEY_AUTO_ROLL, (void *)test_pstk_roll_handler);
            pnat_dispatch_action(map, PSTK_KEY_AUTO_ROLL);
            assert(test_pstk_roll_seen == 1 && !*roll && (pstk_fly_own & PSTK_FLY_NO_ROLL) &&
                   pstk_fly_turned == 1 && pstk_build.count == 4);
            pnat_dispatch_action(map, PSTK_KEY_AUTO_ROLL);
            assert(!test_pstk_roll_seen && !*roll && !(pstk_fly_own & PSTK_FLY_NO_ROLL) &&
                   pstk_fly_turned == 2);
            pstk_fly_stop();
            pstk_fly_start();
            pstk_own_options = own_was;
            *roll = roll_was;
        }
        /* The view keys while somebody talks: X4's handler sees another player's conversation as idle, for every player,
         * and it goes on behind the call; the player's own, or nobody's, keeps the view. No other key is let through. */
        {
            static const int keys[] = {0xb4, 0xb5, 0xb6, 0x106, 0x13e, 0xa8};
            unsigned char *const manager = test_pstk_talk;
            int *const talk = (int *)(test_pstk_talk + UIMIS_CONV_STATE);
            const int armed_was = cvo_armed;
            const unsigned owner_was = cvo_owner, slot_was = pstk_capture_slot;
            int (*const reader_was)(int *, int *) = cvo_state;
            const LONG64 passed = cvo_views_passed, stood = cvo_talks_passed;
            LONG64 expected = 0;
            memcpy(region + UIMIS_CONVERSATION_MANAGER, &manager, 8);
            for (unsigned i = 0; i < PSTK_COUNT(keys); i++) {
                test_pnat_insert(map, keys[i], (void *)test_pstk_view_handler);
            }
            cvo_state = NULL;
            for (unsigned slot = 1; slot <= PILOT_SLOTS; slot++) {
                pstk_capture_slot = slot;
                for (unsigned owner = 0; owner <= PILOT_SLOTS; owner++) {
                    cvo_owner = owner;
                    for (unsigned i = 0; i < 2 * PSTK_COUNT(keys); i++) {
                        const int key = keys[i / 2], through = i % 2 && owner && owner != slot && key != 0xa8;
                        cvo_armed = i % 2; /* not armed: X4 alone decides */
                        *talk = 5;
                        test_pstk_view_state = 0;
                        pstk_local_run(PSTK_ACTION, map, key, 0);
                        assert(test_pstk_view_state == (through ? CVO_IDLE : 5) && *talk == 5);
                        expected += through;
                    }
                }
            }
            assert(cvo_views_passed == passed + expected && expected && cvo_talks_passed == stood);
            *talk = CVO_IDLE; /* nobody talks: nothing is laid aside */
            cvo_armed = 1;
            pstk_local_run(PSTK_ACTION, map, 0xb5, 0);
            assert(test_pstk_view_state == CVO_IDLE && cvo_views_passed == passed + expected);
            pstk_capture_slot = slot_was;
            cvo_armed = armed_was;
            cvo_owner = owner_was;
            cvo_state = reader_was;
            memset(region + UIMIS_CONVERSATION_MANAGER, 0, 8);
        }
        pstk_local_key_count = saved_count;
    }
    /* Cursor: the stock body inside a flight window (local active, replayed off), outputs kept, zero to d95180. */
    test_pstk_call_count = 0;
    pnat_cursor(controller);
    { /* The focus rule: without the focus the record's cursor is neutral (X4 reads the one cursor at this window's edge). */
        const LONG64 dropped = pstk_cursor_unfocused;
        pstk_focus_forced = -1;
        pnat_cursor(controller);
        assert(pstk_cursor_live_set && pstk_cursor_live[0] == 0.0f && pstk_cursor_live[1] == 0.0f &&
               pstk_cursor_live[2] == 0.0f && pstk_cursor_unfocused == dropped + 1 &&
               *PNAT_F32(0x2f4b738) == 0.0f);
        pstk_focus_forced = 1;
        test_pstk_call_count = 0;
        pnat_cursor(controller);
        assert(pstk_cursor_unfocused == dropped + 1);
    }
    assert(test_pstk_calls[0].what == 'C' && test_pstk_calls[0].flight == 1 && !*flight &&
           pstk_cursor_live[0] == 0.25f && pstk_cursor_live_set && *PNAT_F32(0x2f4b738) == 0.0f &&
           *PNAT_F32(0x2f4b73c) == 0.0f);
    /* Scripted input joins the same record; foreign or refused ids are not injected. */
    assert(pstk_inject(PSTK_STATE, 0xd, 1) && !pstk_inject(PSTK_STATE, 0x18, 1) &&
           !pstk_inject(PSTK_ACTION, 0x7b, 1) && !pstk_inject(PSTK_STATE, 0xd, 2));
    unsigned char rec[PSTK_BYTES_MAX], again[PSTK_BYTES_MAX];
    unsigned length = 0, length2 = 0;
    const char *why = "";
    stats.issued = 7;
    assert(!pstk_capture(7, rec, &length, &why) && !strcmp(why, "not_live"));
    /* Past the window (stop 40, delay 3): nothing would apply it, nothing is built or kept. */
    why = "";
    stats.issued = 38;
    assert(!pstk_capture(38, rec, &length, &why) && !strcmp(why, "not_live") &&
           !pstk_locals[38 % PSTK_RING].used);
    test_pview_floating_value = 1;
    /* A shorter delay can leave a proposal tick empty. Keep the events and cursor until the
     * next record and leave the local ring alone. */
    {
        const unsigned events = pstk_build.count;
        const LONG64 kept = pstk_quiet_kept;
        const pstk_local local = pstk_locals[8 % PSTK_RING];
        assert(events == 5 && pstk_cursor_live_set);
        pilot_quiet_of = test_pstk_quiet_8;
        why = "";
        stats.issued = 8;
        assert(!pstk_capture(8, rec, &length, &why) && !strcmp(why, "quiet") && pstk_build.count == events &&
               pstk_cursor_live_set && !memcmp(&local, &pstk_locals[8 % PSTK_RING], sizeof(local)) &&
               pstk_quiet_kept == kept + 1);
        pilot_quiet_of = NULL;
    }
    /* Slot 1's aim of this frame: the camera pick (zone frame) as a point in the ship's frame, and +0x9053. */
    {
        float pick[4] = {100.0f, 0.0f, 50.0f, 0.0f}, distance = 5.0f;
        void *picked = test_pstk_zone;
        memcpy(test_pnat_player + 0x6c60, pick, 16);
        memcpy(test_pnat_player + 0x6c80, &distance, 4);
        memcpy(test_pnat_player + 0x6c88, &picked, 8);
    }
    input[0x9053] = 1;
    test_pview_floating_value = 1;
    stats.issued = 8;
    assert(pstk_capture(8, rec, &length, &why) && length == PSTK_HEAD + 5 * PSTK_EVENT &&
           rec[1] == (PSTK_FLAG_ACTIVE | PSTK_FLAG_CURSOR | PSTK_FLAG_AIM | PSTK_FLAG_VIEW) && rec[28] == 1 &&
           rec[29] == 3);
    test_pview_floating_value = 0;
    input[0x9053] = 0;
    {
        float aim[3];
        unsigned char steer = 0;
        float none = -1.0f;
        memcpy(test_pnat_player + 0x6c80, &none, 4); /* no pick: the cursor ray */
        assert(pstk_aim_sample(aim, &steer) && aim[0] == 1.0f && aim[1] == 2.0f && aim[2] == 3.0f && !steer);
        void *ship = test_pnat_ship;
        float some = 5.0f;
        memcpy(test_pnat_player + 0x6c80, &some, 4);
        memcpy(test_pnat_player + 0x6c88, &ship, 8); /* the own ship */
        assert(pstk_aim_sample(aim, &steer) && aim[2] == 3.0f);
        /* The focus rule: no aim without the focus (neutral, not a failed sample). */
        const LONG64 dropped = pstk_aim_unfocused;
        pstk_focus_forced = -1;
        assert(pstk_aim_take(aim, &steer) == -1 && pstk_aim_unfocused == dropped + 1);
        pstk_focus_forced = 1;
        assert(pstk_aim_take(aim, &steer) == 1 && pstk_aim_unfocused == dropped + 1);
        /* Armed gun aim (players/input/pilot_aim.h): slot 1's sample with X4's manual aim predicate as bit 1 of the steering byte. */
        {
            const int armed = paim_armed;
            const LONG64 samples = paim_samples;
            paim_armed = 1;
            paim_manual_override = test_paim_manual;
            test_paim_manual_value = 1;
            steer = 0;
            paim_assist_override = -1;
            assert(paim_take(1, aim, &steer) == 1 && steer == PAIM_STEER_MANUAL && aim[2] == 3.0f);
            test_paim_manual_value = 0;
            steer = 0;
            assert(paim_take(1, aim, &steer) == 1 && !steer && paim_samples == samples + 2);
            paim_assist_override = 1;
            steer = 0;
            assert(paim_take(1, aim, &steer) == 1 && steer == PAIM_STEER_ASSIST);
            /* manual aim with the aim assist wanted: both bits (X4's mode 1 assists with mouse steering too) */
            test_paim_manual_value = 1;
            steer = 0;
            assert(paim_take(1, aim, &steer) == 1 && steer == (PAIM_STEER_MANUAL | PAIM_STEER_ASSIST));
            test_paim_manual_value = 0;
            paim_assist_override = -1;
            pstk_focus_forced = -1;
            assert(paim_take(1, aim, &steer) == -1);
            pstk_focus_forced = 1;
            paim_armed = 0;
            assert(paim_take(1, aim, &steer) == 1 && !steer && paim_samples == samples + 4 &&
                   !paim_take(2, aim, &steer));
            paim_armed = armed;
            paim_manual_override = NULL;
            paim_assist_override = 0;
        }
        memset(test_pnat_player + 0x6c60, 0, 0x40);
    }
    assert(pstk_capture(8, again, &length2, &why) && length2 == length && !memcmp(again, rec, length) &&
           !pstk_build.count); /* idempotent per tick */
    { /* The stall mark (SETA armed only): a capture a second or more after the last one, no save of this client between;
       * the record carries it and decodes with it. */
        const int seta_was = seta_armed;
        const ULONGLONG cap_was = pstk_capture_ms, hold_was = pstk_hold_ms;
        const LONG64 hitches = pstk_hitches;
        seta_armed = 0;
        pstk_capture_ms = 0;
        pstk_hold_ms = 0;
        assert(!pstk_hitch_mark(1000) && pstk_capture_ms == 1000 &&
               !pstk_hitch_mark(5000)); /* unarmed: never */
        seta_armed = 1;
        pstk_capture_ms = 0;
        assert(!pstk_hitch_mark(1000)); /* the first capture */
        assert(!pstk_hitch_mark(1999) && pstk_hitch_mark(2999) == PSTK_FLAG_HITCH &&
               pstk_hitches == hitches + 1);
        pstk_hold_ms = 3500;
        assert(!pstk_hitch_mark(4500) && pstk_hitches == hitches + 1); /* a save of its own in the gap */
        assert(pstk_hitch_mark(5600) == PSTK_FLAG_HITCH); /* the save was before this gap */
        unsigned char marked[PSTK_BYTES_MAX];
        memcpy(marked, rec, length);
        marked[1] |= PSTK_FLAG_HITCH;
        pstk_record m;
        assert(pstk_decode(marked, length, &m) && (m.flags & PSTK_FLAG_HITCH));
        marked[1] |= PSTK_FLAG_PICK;
        assert(!pstk_decode(marked, length, &m)); /* a flag without its bytes refused */
        seta_armed = seta_was;
        pstk_capture_ms = cap_was;
        pstk_hold_ms = hold_was;
    }
    { /* Sector loading on: the reason with which X4 ends this player's SETA here (session/seta/own_tell.h) rides the next
       * record as the SETA key's event, once; a full tick keeps it for the one after. */
        const pstk_local slot_was = pstk_locals[9 % PSTK_RING];
        const int seta_was = seta_armed;
        const unsigned families_was = uirep_families;
        const ULONGLONG cap_was = pstk_capture_ms;
        const LONG64 recorded_was = pstk_recorded, samples_was = pstk_aim_samples;
        unsigned char told[PSTK_BYTES_MAX];
        unsigned n = 0;
        pstk_record t;
        seta_armed = 1;
        uirep_families |= UIREP_FAMILY_TRAVEL;
        seta_own_wanted = 10;
        pstk_build.count = PSTK_EVENTS_MAX;
        assert(pstk_capture(9, told, &n, &why) && seta_own_wanted == 10 && !pstk_build.count);
        pstk_locals[9 % PSTK_RING] = slot_was;
        assert(pstk_capture(9, told, &n, &why) && pstk_decode(told, n, &t) && t.count == 1 &&
               t.events[0].kind == PSTK_ACTION && t.events[0].id == PSTK_ACTION_SETA &&
               t.events[0].value == 10 && !seta_own_wanted && !pstk_build.count);
        pstk_locals[9 % PSTK_RING] = slot_was;
        seta_own_asked = seta_own_asks = 0;
        pstk_recorded = recorded_was;
        pstk_aim_samples = samples_was;
        pstk_capture_ms = cap_was;
        uirep_families = families_was;
        seta_armed = seta_was;
    }
    pstk_record r;
    int decoded = pstk_decode(rec, length, &r);
    assert(decoded && r.events[0].kind == PSTK_SPACE && r.events[1].id == 0x11 &&
           r.events[2].kind == PSTK_RANGE && r.events[3].id == 0x12f && r.events[4].id == 0xd &&
           r.cursor[0] == 0.25f && r.aim[0] == 90.0f && r.aim[1] == -20.0f && r.aim[2] == 20.0f &&
           r.steer == 1 && r.view == 3 && r.fov == 0.5f && r.target == 0x1055);
    /* An external camera: not cockpit, factor 1; a soft target without a portable ID is 1. */
    {
        unsigned char bits = 0;
        float fov = 0;
        uint64_t target = 0;
        int mode = 1;
        memcpy(test_pview_camera + 0x868, &mode, 4);
        *(uint64_t *)(test_pnat_player + 0x6dd0) = 0x77;
        assert(pview_sample(&bits, &fov, &target) && bits == 0 && fov == 1.0f && target == 1);
        mode = 0;
        memcpy(test_pview_camera + 0x868, &mode, 4);
        *(uint64_t *)(test_pnat_player + 0x6dd0) = 0x55;
    }
    /* Staging: only slot 1, apply = capture + delay, the capturing client's echo must match. */
    assert(!pstk_stage(2, rec, length, 8) && pstk_stage(1, rec, length, 8) && pstk_stage(1, rec, length, 9));
    memcpy(again, rec, length);
    again[43] ^= 1;
    assert(!pstk_stage(1, again, length, 8)); /* echo mismatch (and not a valid id) */
    /* Before the first apply tick: no replay, flight stays 0. */
    assert(pnat_pass(9, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           pnat_pass(10, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !*flight);
    /* Tick 11: replay on this client as on every other one. */
    stats.issued = 11;
    test_pstk_call_count = 0;
    test_pnat_call_count = 0;
    input[0x9062] = 1;
    input[0x9064] = 1;
    assert(pnat_pass(11, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock));
    assert(test_pstk_calls[0].what == 'A' && test_pstk_calls[1].what == 'H' && test_pstk_calls[1].id == 1 &&
           test_pstk_calls[1].object == controller && test_pstk_calls[2].what == '+' &&
           test_pstk_calls[2].object == test_pnat_player && *flight == 1 && pstk_flight == 1 &&
           ((double *)(region + PNAT_TIMERS))[0] == 100.5 && input[0x9062] == 1 && input[0x9064] == 1);
    assert(test_pstk_calls[3].what == 's' && test_pstk_calls[3].id == 0x11 &&
           test_pstk_calls[3].value == 1.0f && test_pstk_calls[3].flight == 1);
    assert(test_pstk_calls[4].what == 'g' && test_pstk_calls[4].id == 4 &&
           test_pstk_calls[4].value == 0.75f && test_pstk_calls[5].what == 'a' &&
           test_pstk_calls[5].id == 0x12f && test_pstk_calls[6].what == 's' && test_pstk_calls[6].id == 0xd &&
           test_pstk_call_count == 7);
    char text[1024];
    assert(pstk_frame_text(text, sizeof(text)) && !strncmp(text, "PSTOCK_1:11:5:", 14) &&
           strstr(text, ":1:"));
    /* This frame's d95180 reads the replayed cursor values. */
    test_pstk_call_count = 0;
    pnat_cursor(controller);
    assert(test_pstk_calls[0].flight == 1 && *PNAT_F32(0x2f4b738) == 0.25f && *PNAT_F32(0x2f4b73c) == -0.5f);
    /* ...and every weapon of slot 1 aims at the replayed point on every client (back into the zone's frame, steering 1). */
    {
        float out[4];
        LONG64 neutral = pstk_aim_neutral;
        assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_seen_point[0] == 100.0f &&
               test_pstk_seen_point[1] == 0.0f && test_pstk_seen_point[2] == 50.0f &&
               test_pstk_seen_steer == 1 && pstk_aim_neutral == neutral && !input[0x9053]);
        /* Own options: X4's aim sees the record's decisions (assist, manual), this PC's values after it. */
        {
            unsigned char *const o = pnat_base;
            const size_t MODE = X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE,
                         OTHER = X4_RVA_OPTIONS_OPTION_AIM_ASSIST,
                         FIRE = X4_RVA_PLAYER_CONTROLLER_INPUT_FIRE_AT_CURSOR,
                         FORCE = X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR;
            const unsigned char was[4] = {o[MODE], o[OTHER], o[FIRE], o[FORCE]};
            const unsigned char steer_was = pstk_aim_steer_replay;
            o[MODE] = 3; /* mode 3: the other word's, 0 (assist off on this PC) */
            o[OTHER] = 0;
            o[FIRE] = 0;
            o[FORCE] = 1;
            pstk_own_options = 1;
            pstk_aim_steer_replay = 1u | PAIM_STEER_MANUAL | PAIM_STEER_ASSIST;
            assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_seen_options[4] == 1 &&
                   test_pstk_seen_options[0] == 1 && test_pstk_seen_options[8] == 1 &&
                   !test_pstk_seen_options[9]);
            assert(o[MODE] == 3 && !o[OTHER] && !o[FIRE] && o[FORCE] == 1); /* put back */
            pstk_aim_steer_replay = 1u;
            assert(test_pstk_weapon_aim(region, out) == 1 && !test_pstk_seen_options[4] &&
                   !test_pstk_seen_options[0] && !test_pstk_seen_options[8] && !test_pstk_seen_options[9]);
            pstk_own_options = 0;
            assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_seen_options[4] == 3 &&
                   test_pstk_seen_options[9] == 1); /* off: this PC's own, as before */
            o[MODE] = was[0];
            o[OTHER] = was[1];
            o[FIRE] = was[2];
            o[FORCE] = was[3];
            pstk_aim_steer_replay = steer_was;
        }
        InterlockedExchange(&pstk_aim_on, 0);
        unsigned calls = test_pstk_aim_calls;
        float marker = 7.0f;
        memcpy(test_pnat_player + 0x6c60, &marker, 4);
        assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_aim_calls == calls + 1 &&
               test_pstk_seen_point[0] == 7.0f); /* off: untouched */
        InterlockedExchange(&pstk_aim_on, 1);
        memset(test_pnat_player + 0x6c60, 0, 0x40);
        stats.issued = 12;
        assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_seen_point[2] == 1030.0f &&
               pstk_aim_neutral == neutral + 1);
        stats.issued = 11;
    }
    /* ...and slot 1's view answers the four camera reads on every client (neutral the tick after). */
    {
        unsigned char c = 0, f = 0;
        float fov = 0;
        uint64_t target = 0;
        assert(pview_fov_stub() == 0.5f && pview_cockpit_stub() == 1 && !pview_external_stub() &&
               pview_floating_stub() == 1);
        assert(pview_of(1, &c, &f, &fov, &target) && c == 1 && f == 1 && fov == 0.5f && target == 0x1055);
        assert(pview_of(2, &c, &f, &fov, &target) && c == 1 && !f && fov == 1.0f && !target &&
               !pview_of(PILOT_SLOTS + 1, &c, &f, &fov, &target)); /* no record: neutral */
        assert(vpl_slot_count() == 2 && vpl_soft_target(1) == 0x1055 && !vpl_soft_target(2) &&
               !vpl_soft_target(3) && !vpl_external_view(1) && !vpl_external_view(2));
        stats.issued = 12;
        assert(pview_fov_stub() == 1.0f && !pview_floating_stub() && pview_of(1, &c, &f, &fov, &target) &&
               !target);
        stats.issued = 11;
        /* During presentation on the UI thread outside a slot scope (pres_open != 0, pstk_scope_slot == 0),
         * pview_external_stub reads the local camera mode instead of Slot 1's replayed view. */
        {
            static unsigned char test_pv_uni[0x400], test_pv_cam[0x900];
            unsigned char *saved_uni = NULL;
            memcpy(&saved_uni, region + PNAT_UNIVERSE, 8);
            unsigned char *u = test_pv_uni, *cam = test_pv_cam;
            memset(test_pv_uni, 0, sizeof(test_pv_uni));
            memset(test_pv_cam, 0, sizeof(test_pv_cam));
            memcpy(test_pv_uni + 0x3d0, &cam, 8);
            memcpy(region + PNAT_UNIVERSE, &u, 8);
            const LONG open_was = InterlockedCompareExchange(&pres_open, 0, 0);
            const unsigned scope_was = pstk_scope_slot;
            const DWORD thread_was = ui_thread;
            ui_thread = GetCurrentThreadId();
            /* Slot 1 replayed = cockpit (0), local camera = external (mode 1). */
            *(int *)(test_pv_cam + 0x868) = 1;
            pstk_scope_slot = 0;
            InterlockedExchange(&pres_open, 0);
            assert(pview_external_stub() == 0); /* outside presentation: replayed Slot 1 */
            InterlockedExchange(&pres_open, 1);
            assert(pview_external_stub() == 1); /* inside presentation: local camera external */
            pstk_scope_slot = 1;
            assert(pview_external_stub() == 0); /* inside slot scope: deterministic replayed Slot 1 */
            pstk_scope_slot = 0;
            /* Slot 1 replayed = external (1), local camera = cockpit (mode 0). */
            pview_replay(1, 11, 1, 0, 0.5f, 0x1055);
            *(int *)(test_pv_cam + 0x868) = 0;
            InterlockedExchange(&pres_open, 0);
            assert(pview_external_stub() == 1); /* outside presentation: replayed Slot 1 external */
            InterlockedExchange(&pres_open, 1);
            assert(pview_external_stub() == 0); /* inside presentation: local camera cockpit */
            /* Restore Slot 1 replayed state and globals. */
            pview_replay(1, 11, 1, 3, 0.5f, 0x1055);
            InterlockedExchange(&pres_open, open_was);
            pstk_scope_slot = scope_was;
            ui_thread = thread_was;
            memcpy(region + PNAT_UNIVERSE, &saved_uni, 8);
        }
    }
    /* Fail closed: a missing record, flight control moved locally, a foreign handler under a replay id. */
    assert(!pnat_pass(12, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pnat_stage, "stock_missing") && pilot_stop_reason() == PSTK_STOP_REASON);
    pnat_failed = 0;
    *flight = 0;
    assert(!pnat_pass(12, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pnat_stage, "stock_flight_drift"));
    *flight = 1;
    pnat_failed = 0;
    /* Issue #39 Part 1: deterministic same-ship new PlayerController adoption (e.g. bare UndockPlayerShip(false)
     * after docked NPC conversation close): ResetBank zeroes *flight while pstk_flight was 1. Adopting the new
     * controller reconciles flight control to 0 on every client and re-edges SPACE on Client 1 when active,
     * avoiding stock_flight_drift even past PFOOT_GRACE, while steady-state drift still stops with reason 155. */
    {
        unsigned char undocked_ctl[0x100];
        memset(undocked_ctl, 0, sizeof(undocked_ctl));
        memcpy(undocked_ctl + 0x28, &pnat_ship, 8);
        const int foot_armed_was = pfoot_armed, foot_state_was = pfoot_state;
        const uint64_t foot_tr_was = pfoot_transition_tick, issued_was = stats.issued;
        const LONG64 foot_adopted_was = pfoot_adopted;
        const char *foot_stage_was = pfoot_stage;
        unsigned char *ctl_was = pnat_controller;
        const unsigned flight_was = pstk_flight, flight_known_was = pstk_flight_known;
        const int local_active_was = pstk_local_active;
        const pstk_record build_was = pstk_build;
        pfoot_armed = 1;
        pfoot_state = PFOOT_DOCKED;
        pfoot_transition_tick = 10;
        pnat_controller = NULL;
        pstk_flight = 1;
        pstk_flight_known = 1;
        *flight = 0;
        pstk_local_active = 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        stats.issued = 12;
        assert(pnat_check(undocked_ctl, counter, contexts));
        assert(pnat_controller == undocked_ctl && *flight == 0 && pnat_flight_seen == 0 && pstk_flight == 0 &&
               pstk_flight_known == 1 && pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_SPACE &&
               pstk_build.events[0].id == 8u && pstk_build.events[0].value == 1u);
        /* Past PFOOT_GRACE: reconciled state stays clean with no stock_flight_drift. */
        stats.issued = 12 + PFOOT_GRACE + 10;
        assert(pnat_check(undocked_ctl, counter, contexts));
        /* Steady state (same controller, past PFOOT_GRACE): genuine drift still fails closed with reason 155. */
        *flight = 1;
        assert(!pnat_check(undocked_ctl, counter, contexts) && !strcmp(pnat_stage, "stock_flight_drift") &&
               pilot_stop_reason() == PSTK_STOP_REASON);
        pnat_failed = 0;
        pnat_stage = "live";
        pilot_stage = "live";
        /* THE FAULT: where one PC alone moves slot 1, the others adopt its controls behind the edge that came with the start:
         * their flight control went off and stayed so. What was replayed last stays, on or off. */
        pstk_flight = 1;
        *flight = 0;
        pstk_adopts(1);
        assert(*flight == 1 && pstk_flight == 1);
        pstk_flight = 0;
        *flight = 1;
        pstk_adopts(1);
        assert(*flight == 0 && pstk_flight == 0);
        *flight = 1;
        pstk_flight = 1;
        pstk_adopts(0);
        assert(*flight == 0 && pstk_flight == 0 && pstk_flight_known == 1);
        *flight = 1;
        pfoot_armed = foot_armed_was;
        pfoot_state = foot_state_was;
        pfoot_transition_tick = foot_tr_was;
        pfoot_adopted = foot_adopted_was;
        pfoot_stage = foot_stage_was;
        pnat_controller = ctl_was;
        pstk_flight = flight_was;
        pstk_flight_known = flight_known_was;
        pstk_local_active = local_active_was;
        pstk_build = build_was;
        stats.issued = issued_was;
    }
    /* The map's Teleport took slot 1 out of its chair with flight control on, and no edge came: both words stay on
     * while it walks. In another ship's chair X4 clears its own; ours follows and the slot's client sends the on edge
     * again, else the session stops PFOOT_GRACE ticks later. With the sectors shared (way 4) the word stays on
     * on every PC and the new controls get it. */
#ifdef X4_RUST_BRIDGE
    const unsigned ways = 4; /* Rust answers x4sown_is_far there: pieces_verify.rs tests it */
#else
    const unsigned ways = 5;
#endif
    for (unsigned way = 0; way < ways; way++) {
        const unsigned char stays = way == 4;
        static _Alignas(16) unsigned char other_ship[0x1000], other_ctl[0x100];
        unsigned char *const other = other_ship, *const ctl_was = pnat_controller, *const ship_was = pnat_ship;
        const uint64_t other_id = 0x21407, foot_tr_was = pfoot_transition_tick, issued_was = stats.issued,
                       allow_was = pveh_allow_until, adopts_was = pveh_adopts;
        const pilot_slot slot_was = pilot_slots[0];
        const pdeath_slot death_was = pdeath_slots[0];
        const pilot_find_fn find_was = pdeath_find;
        void *const map_was = pdeath_map;
        const int foot_armed_was = pfoot_armed, foot_state_was = pfoot_state, death_armed_was = pdeath_armed,
                  fire_armed_was = pfire_armed, suit_was = pveh_in_suit, held_was = pfoot_k1_held,
                  local_active_was = pstk_local_active;
        const unsigned flight_was = pstk_flight, flight_known_was = pstk_flight_known;
        const char *const foot_stage_was = pfoot_stage;
        const pstk_record build_was = pstk_build;
        memset(other_ship, 0, sizeof(other_ship));
        memset(other_ctl, 0, sizeof(other_ctl));
        memcpy(other_ship + 8, &other_id, 8);
        memcpy(other_ctl + 0x28, &other, 8);
        test_pstk_other_ship = other_ship;
        pdeath_find = test_pstk_find_other;
        pdeath_map = other_ship;
        pdeath_armed = 1;
        pfire_armed = 0;
        pilot_slots[0].dead = 0;
        pfoot_armed = 1;
        pfoot_state = PFOOT_WALKING;
        pfoot_transition_tick = 10;
        pnat_controller = NULL;
        pveh_allow(40);
        /* 0: the word left on; 1: the same, K1 left the off edge out and the on edge is still to come; 2: a menu is
         * open here, its edge comes by itself; 3: an ordinary seat, both words off; 4: as 0, the sectors shared */
#ifndef X4_RUST_BRIDGE
        test_sown_far = stays;
#endif
        pstk_flight = way == 3 ? 0u : 1u;
        pstk_flight_known = 1;
        *flight = 0;
        pstk_local_active = way == 0 || stays;
        pfoot_k1_held = way == 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        stats.issued = 50;
        assert(pnat_check(other_ctl, counter, contexts));
        assert(pnat_ship == other_ship && pnat_controller == other_ctl && pveh_adopts == adopts_was + 1 &&
               pfoot_state == PFOOT_SEATED && pfoot_transition_tick == 50);
        assert(*flight == stays && pnat_flight_seen == stays && pstk_flight == stays && pstk_flight_known == 1);
        assert(pstk_build.count == (way < 2 || stays ? 1u : 0u));
        if (way < 2 || stays) {
            assert(pstk_build.events[0].kind == PSTK_SPACE && pstk_build.events[0].id == 8u &&
                   pstk_build.events[0].value == 1u);
        }
        stats.issued = 50 + PFOOT_GRACE + 10; /* red without it: stock_flight_drift */
        assert(pnat_check(other_ctl, counter, contexts));
        *flight = !stays; /* a drift in the chair still stops */
        assert(!pnat_check(other_ctl, counter, contexts) && !strcmp(pnat_stage, "stock_flight_drift"));
        (void)pdeath_take_events();
#ifndef X4_RUST_BRIDGE
        test_sown_far = 0;
#endif
        pnat_failed = 0;
        pnat_stage = "live";
        pilot_stage = "live";
        *flight = 1;
        pilot_slots[0] = slot_was;
        pdeath_slots[0] = death_was;
        pdeath_find = find_was;
        pdeath_map = map_was;
        pdeath_armed = death_armed_was;
        pfire_armed = fire_armed_was;
        pveh_in_suit = suit_was;
        pveh_allow_until = allow_was;
        pveh_adopts = adopts_was;
        pfoot_armed = foot_armed_was;
        pfoot_state = foot_state_was;
        pfoot_transition_tick = foot_tr_was;
        pfoot_stage = foot_stage_was;
        pfoot_k1_held = held_was;
        pnat_controller = ctl_was;
        pnat_ship = ship_was;
        pstk_flight = flight_was;
        pstk_flight_known = flight_known_was;
        pstk_local_active = local_active_was;
        pstk_build = build_was;
        stats.issued = issued_was;
    }
    /* SPACE left on the capturing client (a menu): recorded, replayed through d9c250 and Flight Stopped. */
    stats.issued = 12;
    test_pstk_call_count = 0;
    pnat_space(8, 0);
    assert(!input[0x9062] && *flight == 1 && pstk_build.count == 1);
    assert(pstk_capture(12, rec, &length, &why) && pstk_stage(1, rec, length, 12));
    test_pnat_insert(states, 0x11, (void *)test_pstk_foreign); /* a second, foreign handler under BOOST */
    pstk_record_event(PSTK_STATE, 0x11, 0);
    stats.issued = 13;
    pstk_own_options = 1;
    pstk_fly_own = PSTK_FLY_NO_ROLL; /* this PC's own flight options go with every record */
    assert(pstk_capture(13, again, &length2, &why) && pstk_stage(1, again, length2, 13));
    assert(again[28] >> PSTK_FLY_SHIFT == PSTK_FLY_NO_ROLL);
    pstk_own_options = pstk_fly_own = 0;
    *(uint64_t *)(region + 0x2f4b750) = ~0ULL;
    *(uint64_t *)(region + 0x2f4b794) = ~0ULL;
    pstk_ring[0][14 % PSTK_RING].present = 0; /* tick 14 missing, checked below */
    stats.issued = 15;
    test_pstk_call_count = 0;
    assert(pnat_pass(15, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !*flight && pstk_flight == 0 && test_pstk_calls[0].what == 'L' && test_pstk_calls[1].what == '-' &&
           !*(uint64_t *)(region + 0x2f4b750) && !*(uint64_t *)(region + 0x2f4b794) && !input[0x9062]);
    assert(!pnat_pass(16, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !strcmp(pnat_stage, "stock_foreign_handler"));
    pnat_failed = 0;
    /* Overflow fails closed; the settings fingerprint follows options and the curve. */
    memset(&pstk_build, 0, sizeof(pstk_build));
    for (unsigned i = 0; i < PSTK_EVENTS_MAX; i++) {
        assert(pstk_record_event(PSTK_STATE, 0xd, i & 1));
    }
    assert(!pstk_record_event(PSTK_STATE, 0xd, 1) && pnat_fail_stage &&
           !strcmp(pnat_fail_stage, "stock_overflow"));
    pnat_fail_stage = NULL;
    pnat_failed = 0;
    memset(&pstk_build, 0, sizeof(pstk_build));
    uint64_t fp = pstk_settings_using(region);
    assert(fp && fp == pstk_settings_using(region));
    input[PSTK_THROTTLE_TWO_WAY] ^= 1;
    assert(pstk_settings_using(region) == fp);
    input[PSTK_THROTTLE_TWO_WAY] ^= 1;
    region[0x2f4b9bf] ^= 1;
    assert(pstk_settings_using(region) != fp);
    region[0x2f4b9bf] ^= 1;
    test_pstk_curve_scale = 2.0f;
    assert(pstk_settings_using(region) != fp);
    test_pstk_curve_scale = 1.0f;
    input[0x912c] = 1;
    assert(pstk_settings_using(region) != fp);
    input[0x912c] = 0;
    assert(pstk_settings_using(region) == fp);
    test_pstk_preferences(region, input, fp);
    /* Every one of them held: a changed value goes back to the session's, with its name; the same again nothing. */
    {
        const LONG live = pnat_live;
        unsigned char *was_base = pnat_base;
        pnat_live = 1;
        pnat_base = region;
        pstk_held_set = 0;
        pstk_held_back = 0;
        pstk_held_last = "-";
        assert(!pstk_settings_poke(0));
        pstk_settings_after_ui();
        assert(!pstk_held_set); /* nothing to hold before the first step */
        pstk_settings_hold(region);
        assert(pstk_held_set && !pstk_held_back && pstk_settings_using(region) == fp);
        input[PSTK_THROTTLE_TWO_WAY] = 0;
        pstk_settings_after_ui();
        pstk_settings_hold(region);
        assert(!input[PSTK_THROTTLE_TWO_WAY] && !pstk_held_back);
        input[PSTK_THROTTLE_TWO_WAY] = 1;
        for (unsigned i = 0; i < PSTK_HELD; i++) {
            const char *name = pstk_settings_poke(i);
            assert(name && !strcmp(name, pstk_held_names[i]) && pstk_settings_using(region) != fp);
            if (i & 1) {
                pstk_settings_after_ui();
            } else {
                pstk_settings_hold(region);
            }
            assert(pstk_settings_using(region) == fp && pstk_held_back == (LONG64)i + 1 &&
                   !strcmp(pstk_held_last, name));
            pstk_settings_hold(region);
            assert(pstk_held_back == (LONG64)i + 1);
        }
        assert(!pstk_settings_poke(PSTK_HELD));
        test_pstk_preferences_in_menu(region, input, fp);
        test_pstk_flight(region);
        /* Own options (native_gate_pilot_aim_own_options): the aim assist words, "shoot at the cursor" and auto
         * roll are neither in the fingerprint nor held (each player's own); the other options are still held. */
        pstk_own_options = 1;
        {
            const size_t MODE = X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE,
                         OTHER = X4_RVA_OPTIONS_OPTION_AIM_ASSIST,
                         FORCE = X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR,
                         ROLL = X4_RVA_OPTIONS_OPTION_AUTOROLL,
                         STOPSHIP = X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS;
            const uint64_t own_fp = pstk_settings_using(region);
            const LONG64 back = pstk_held_back;
            region[MODE] ^= 1;
            region[OTHER] ^= 2;
            region[FORCE] ^= 1;
            region[ROLL] ^= 1;
            pstk_settings_after_ui();
            pstk_settings_hold(region);
            assert(pstk_settings_using(region) == own_fp && pstk_held_back == back);
            region[STOPSHIP] ^= 1; /* stop ship in menus: a player's own too */
            pstk_settings_hold(region);
            assert(pstk_held_back == back && pstk_settings_using(region) == own_fp);
            region[STOPSHIP] ^= 1;
            input[0x905b] ^= 1; /* inverted mouse steering: still the session's */
            pstk_settings_hold(region);
            assert(pstk_held_back == back + 1 && pstk_settings_using(region) == own_fp);
            region[MODE] ^= 1;
            region[OTHER] ^= 2;
            region[FORCE] ^= 1;
            region[ROLL] ^= 1;
        }
        pstk_own_options = 0;
        assert(pstk_settings_using(region) == fp);
        pnat_live = 0;
        region[0x2f4b9bf] ^= 1;
        pstk_settings_after_ui();
        assert(pstk_settings_using(region) != fp);
        region[0x2f4b9bf] ^= 1; /* no session: X4's own */
        /* Lobby-modified control options before an in-place start: canonical session values are enforced on the
         * first hold (and from tick 1 of pnat_pass, before slot seating and before go_live), matching a clean
         * client's receipt fingerprint while leaving own options and mod game parameters untouched. */
        {
            const uint32_t saved_cfg = *(uint32_t *)(config + 0x68);
            const unsigned char saved_mode = region[X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE];
            const unsigned char saved_force = region[X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR];
            pstk_own_options = 1;
            const uint64_t clean_fp = pstk_settings_using(region);
            /* Dirty every user-editable session option/input as if changed in the Lobby Options menu. */
            region[X4_RVA_OPTIONS_OPTION_AUTOROLL] = 0;
            region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] = 1;
            region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] = 0;
            region[X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST] = 1;
            input[0x905b] = 1;
            input[0x905c] = 0;
            *(uint32_t *)(input + 0x912c) = 2u;
            /* Own options must NOT be overwritten when pstk_own_options == 1. */
            region[X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE] = 2;
            region[X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR] = 1;
            assert(pstk_settings_using(region) != clean_fp);
            pstk_held_set = 0;
            pstk_held_back = 0;
            pstk_held_last = "-";
            pstk_settings_hold(region);
            assert(pstk_held_set == 1 && pstk_held_back == 0);
            assert(input[0x905b] == 0 && input[0x905c] == 1 && *(uint32_t *)(input + 0x912c) == 0u);
            assert(region[X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE] == 2 &&
                   region[X4_RVA_OPTIONS_OPTION_AUTOROLL] == 0 &&
                   region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] == 0 &&
                   region[X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST] == 1 &&
                   region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] == 1 &&
                   region[X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR] == 1);
            region[X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST] = 0;
            assert(pstk_settings_using(region) == clean_fp);
            /* Custom game_parameters (e.g. from a mod's parameters.xml) are preserved and held. */
            *(uint32_t *)(config + 0x68) = 0x3f400000u;
            pstk_held_set = 0;
            pstk_settings_hold(region);
            assert(*(uint32_t *)(config + 0x68) == 0x3f400000u);
            *(uint32_t *)(config + 0x68) = saved_cfg;
            /* pnat_pass enforces canonical defaults on tick 1 (before take=7 and before go_live=8),
             * and reverts any toggle on tick 2 before simulation steps; the flight options are this PC's own, and
             * X4's defaults for the ship until a record says them. */
            pstk_fly_start();
            region[X4_RVA_OPTIONS_OPTION_AUTOROLL] = 0;
            region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] = 1;
            region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] = 0;
            pstk_held_set = 0;
            pstk_held_back = 0;
            pstk_held_last = "-";
            assert(pnat_pass(1, controller, test_pnat_refresh, counter, contexts, flight,
                             pnat_authority_stock));
            assert(pstk_held_set == 1 && pstk_held_back == 0 && region[X4_RVA_OPTIONS_OPTION_AUTOROLL] == 1 &&
                   region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] == 0 &&
                   region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] == 1 &&
                   pstk_fly_own == (PSTK_FLY_NO_ROLL | PSTK_FLY_NO_AVOID | PSTK_FLY_MENU_STOPS) &&
                   pstk_settings_using(region) == clean_fp);
            region[X4_RVA_OPTIONS_OPTION_AUTOROLL] = 0; /* the key */
            input[0x905b] = 1;
            assert(pnat_pass(2, controller, test_pnat_refresh, counter, contexts, flight,
                             pnat_authority_stock));
            assert(region[X4_RVA_OPTIONS_OPTION_AUTOROLL] == 1 &&
                   pstk_fly_own == (PSTK_FLY_NO_AVOID | PSTK_FLY_MENU_STOPS) && pstk_held_back == 1 &&
                   input[0x905b] == 0 && region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] == 0 &&
                   region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] == 1);
            pstk_fly_stop();
            pstk_fly_start();
            region[X4_RVA_OPTIONS_OPTION_AUTOROLL] = 1;
            region[X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST] = 1;
            region[X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS] = 0;
            region[X4_RVA_OPTIONS_OPTION_AIM_ASSIST_MODE] = saved_mode;
            region[X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR] = saved_force;
            pstk_own_options = 0;
        }
        pnat_live = live;
        pnat_base = was_base;
        pstk_held_set = 0;
        pstk_held_back = 0;
        pstk_held_last = "-";
    }
    /* A pad's steering axis (0x15, 0x16): recorded as the yaw or roll axis X4's handler makes of it, nothing run here. */
    {
        static const unsigned char yaw[2][2][2] = {
                {{1, 1}, {0, 0}}, {{0, 1}, {1, 0}}}; /* primary is yaw: [adaptive][toggle][mode] */
        for (unsigned a = 0; a < 2; a++) {
            for (unsigned t = 0; t < 2; t++) {
                for (unsigned m = 0; m < 2; m++) {
                    assert(pstk_axis_of(0x15, (int)a, (unsigned char)t, (unsigned char)m) ==
                           (yaw[a][t][m] ? 1u : 3u));
                    assert(pstk_axis_of(0x16, (int)a, (unsigned char)t, (unsigned char)m) ==
                           (yaw[a][t][m] ? 3u : 1u));
                }
            }
        }
        const unsigned slot = pstk_capture_slot, scope = pstk_scope_slot;
        const int capturing = pstk_capturing, forced = pstk_focus_forced;
        const LONG live = pnat_live;
        unsigned char *map = input + 0x63e0, *player = pnat_player(), *was_input = pnat_input, bank[0x30];
        memcpy(bank, region + 0x2f4b720, sizeof(bank));
        pstk_scope_slot = 0;
        pstk_capturing = 1;
        pstk_capture_slot = 1;
        pstk_focus_forced = 1;
        pnat_live = 1;
        pnat_input = input;
        memset(input + 0x6340, 0, 0x40);
        memset(input + 0x9129, 0, 3);
        region[0x2f4b787] = 0;
        if (player) {
            player[0x6ab0] = 0;
        }
        memset(pstk_axis_drives, 0, sizeof(pstk_axis_drives));
        memset(&pstk_build, 0, sizeof(pstk_build));
        test_pstk_call_count = 0;
        pnat_dispatch_range(map, 0x15, 0.5f);
        pnat_dispatch_range(map, 0x16, -0.25f);
        assert(pstk_build.count == 2 && pstk_build.events[0].kind == PSTK_RANGE &&
               pstk_build.events[0].id == 1 && pstk_build.events[0].value == test_pstk_bits(0.5f) &&
               pstk_build.events[1].id == 3 && pstk_build.events[1].value == test_pstk_bits(-0.25f));
        assert(!test_pstk_call_count &&
               !memcmp(bank, region + 0x2f4b720, sizeof(bank))); /* no handler ran, the bank is as it was */
        test_pstk_adaptive_replay(map, input, region, player);
        /* adaptive, the ship's mode changes under the held stick: the axis it left gets a 0, the other one the value */
        input[0x9129] = 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_axis_drives[0] = 1; /* the primary range had been driving yaw */
        pstk_axis_drives[1] = 0;
        pnat_dispatch_range(map, 0x15, 0.5f);
        assert(pstk_build.count == 2 && pstk_build.events[0].id == 1 && !pstk_build.events[0].value &&
               pstk_build.events[1].id == 3);
        memset(&pstk_build, 0, sizeof(pstk_build));
        pnat_dispatch_range(map, 0x15, 0.0f); /* let go: the axis it drives */
        assert(pstk_build.count == 1 && pstk_build.events[0].id == 3 && !pstk_build.events[0].value);
        /* both ranges change places: no 0 for an axis the other range drives */
        pstk_axis_drives[0] = 3;
        pstk_axis_drives[1] = 3;
        region[0x2f4b787] = 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pnat_dispatch_range(map, 0x15, 0.5f);
        assert(pstk_build.count == 1 && pstk_build.events[0].id == 1);
        /* inverted yaw (X4's set, a small tree), for that axis alone; +0x912b counts as adaptive */
        {
            unsigned char nodes[3][0x40];
            memset(nodes, 0, sizeof(nodes));
            *(int *)(nodes[0] + 0x1c) = 2;
            *(int *)(nodes[1] + 0x1c) = 1;
            *(int *)(nodes[2] + 0x1c) = 5;
            *(void **)(nodes[0] + 8) = nodes[1];
            *(void **)(nodes[0] + 0x10) = nodes[2];
            *(void **)(input + 0x6348) = nodes[0];
            assert(pstk_axis_inverted(input, 1) && pstk_axis_inverted(input, 2) &&
                   pstk_axis_inverted(input, 5) && !pstk_axis_inverted(input, 3) &&
                   !pstk_axis_inverted(input, 6));
            memset(&pstk_build, 0, sizeof(pstk_build));
            pnat_dispatch_range(map, 0x15, 0.5f);
            assert(pstk_build.count == 1 && pstk_build.events[0].id == 1 &&
                   pstk_build.events[0].value == test_pstk_bits(-0.5f));
            pnat_dispatch_range(map, 0x15, 0.0f);
            assert(pstk_build.count == 1 && pstk_build.events[0].id == 1 && !pstk_build.events[0].value);
            input[0x9129] = 0;
            input[0x912b] = 1;
            region[0x2f4b787] = 0;
            memset(&pstk_build, 0, sizeof(pstk_build));
            pstk_axis_drives[0] = 3;
            pnat_dispatch_range(map, 0x15, 0.5f);
            assert(pstk_build.count == 1 && pstk_build.events[0].id == 3 &&
                   pstk_build.events[0].value == test_pstk_bits(0.5f));
            *(void **)(input + 0x6348) = NULL;
            input[0x912b] = 0;
        }
        /* Every capture mode must replay identically with both local throttle settings. */
        {
            static const float lever[] = {-1.0f, -0.5f, 0.0f, 0.6f, 1.0f};
            const LONG64 one_way = pstk_throttle_one_way;
            for (unsigned two = 0; two < 2; two++) {
                for (unsigned i = 0; i < 5; i++) {
                    test_pstk_lever(input, map, two, lever[i], 1);
                }
            }
            assert(pstk_throttle_one_way == one_way + 5);
            input[PSTK_THROTTLE_TWO_WAY] = 0;
            memset(&pstk_build, 0, sizeof(pstk_build));
            assert(pstk_inject(PSTK_RANGE, 4, test_pstk_bits(0.0f)) && pstk_build.count == 1 &&
                   pstk_build.events[0].value == test_pstk_bits(0.5f));
            input[PSTK_THROTTLE_TWO_WAY] = 1;
            memset(&pstk_build, 0, sizeof(pstk_build));
            test_pstk_call_count = 0;
            test_pstk_range_switch = 9;
        }
        /* without the focus only a release goes out; a client that does not capture records nothing */
        pstk_focus_forced = -1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_axis_drives[0] = 1;
        pnat_dispatch_range(map, 0x15, 0.5f);
        assert(!pstk_build.count);
        pnat_dispatch_range(map, 0x15, 0.0f);
        assert(pstk_build.count == 1 && pstk_build.events[0].id == 1);
        pstk_capturing = 0;
        pnat_dispatch_range(map, 0x15, 0.0f);
        assert(pstk_build.count == 1);
        pstk_capturing = 1;
        /* the scripted axis comes in at the range dispatcher, with the focus; not a number, nothing */
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_range_entry = pnat_dispatch_range;
        assert(pstk_inject(PSTK_RANGE, 0x15, test_pstk_bits(0.75f)) && pstk_build.count == 1 &&
               pstk_build.events[0].id == 1 && pstk_focus_forced == -1);
        assert(!pstk_inject(PSTK_RANGE, 0x15, 0x7fc00000u) && pstk_build.count == 1);
        pstk_range_entry = NULL;
        pstk_focus_forced = 1;
        /* a record with the pad's own ids is refused: they never go on the wire */
        {
            pstk_record r;
            unsigned char b[PSTK_BYTES_MAX];
            memset(&r, 0, sizeof(r));
            r.count = 1;
            r.events[0] = (pstk_event){PSTK_RANGE, 0x15, 0};
            unsigned n = pstk_encode(&r, b);
            assert(!pstk_decode(b, n, &r));
        }
        /* players 2, 3 and 8: their own ship's mode, not player 1's; the same for the mouse's d88a10 in the canonical update */
        static const unsigned slots[] = {2, 3, 8};
        for (unsigned i = 0; i < 3; i++) {
            const unsigned k = slots[i];
            static pslot_slot keep;
            keep = pslots[k];
            unsigned char mode = 9;
            pslots[k].seated = 1;
            pslots[k].length = pslot_store_init(pslots[k].store);
            unsigned at = 0;
            for (unsigned j = 0; vpl_regions[j].offset != 0x2f4b787u || vpl_regions[j].base != VPL_BASE_IMAGE;
                 j++) {
                if (vpl_regions[j].base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> vpl_regions[j].cls & 1u)) {
                    at += vpl_regions[j].size;
                }
            }
            /* A half-travel one-way lever with a seated guest. */
            test_pstk_lever(input, map, 0, 0.0f, 0);
            input[PSTK_THROTTLE_TWO_WAY] = 1;
            memset(&pstk_build, 0, sizeof(pstk_build));
            pslots[k].store[at] = 1;
            pslots[k].player = NULL;
            pstk_capture_slot = k;
            region[0x2f4b787] = 0;
            input[0x9129] = 1;
            assert(pslot_bank_u8(k, 0x2f4b787u, &mode) && mode == 1 && !pslot_bank_u8(k, 0x10u, &mode) &&
                   !pslot_bank_u8(1, 0x2f4b787u, &mode));
            memset(&pstk_build, 0, sizeof(pstk_build));
            memset(pstk_axis_drives, 0, sizeof(pstk_axis_drives));
            pnat_dispatch_range(map, 0x15, 0.5f);
            assert(pstk_build.count == 1 &&
                   pstk_build.events[0].id == 1); /* player 1's mode would say roll */
            test_pstk_adaptive_slot(map, input, k, at);
            if (player) {
                void (*original)(void *) = pnat_fn.cursor_original;
                const LONG64 own = pstk_cursor_own;
                test_pstk_steer_region = region;
                test_pstk_steer_player = player;
                pnat_fn.cursor_original = test_pstk_steer_cursor;
                player[0x6ab0] = 1;
                test_pstk_steer_seen = 0;
                pstk_scope_slot = 0;
                pstk_cursor(controller);
                assert(test_pstk_steer_seen == 0x10100 && pstk_cursor_own == own + 1 && !region[0x2f4b787] &&
                       player[0x6ab0] == 1); /* mode 1, toggle 0; put back */
                test_pstk_steer_seen = 0;
                pstk_scope_slot = k;
                pstk_cursor(controller);
                assert(test_pstk_steer_seen == 0x10001); /* its own scope: untouched */
                pstk_scope_slot = 0;
                pstk_capture_slot = 1;
                test_pstk_steer_seen = 0;
                pstk_cursor(controller);
                assert(test_pstk_steer_seen == 0x10001);
                pnat_fn.cursor_original = original;
                player[0x6ab0] = 0;
            }
            if (k == 2) {
                test_pstk_direct(map, input, controller, 1);
            }
            test_pstk_direct(map, input, controller, k);
            pslots[k].seated = 0;
            pstk_capture_slot = k;
            assert(!pslot_bank_u8(k, 0x2f4b787u, &mode));
            pslots[k] = keep;
        }
        char st[4096];
        assert(pstk_status(st, sizeof(st)) > 0 && strstr(st, " axis="));
        memset(input + 0x9129, 0, 3);
        region[0x2f4b787] = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        memset(pstk_axis_drives, 0, sizeof(pstk_axis_drives));
        pstk_cursor_live_set = 0;
        pstk_capture_slot = slot;
        pstk_scope_slot = scope;
        pstk_capturing = capturing;
        pstk_focus_forced = forced;
        pnat_live = live;
        pnat_input = was_input;
        memcpy(region + 0x2f4b720, bank, sizeof(bank));
    }
    /* No canonical update in a tick (slot 1 on foot): this client's own slot's scope takes the device's cursor, another
     * slot's scope never, and not again once the tick has one. */
    {
        const unsigned slot = pstk_capture_slot, scope = pstk_scope_slot;
        const int set = pstk_cursor_live_set, capturing = pstk_capturing;
        float keep[3];
        memcpy(keep, pstk_cursor_live, sizeof(keep));
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        pstk_cursor_live_set = 0;
        pstk_scope_slot = 3;
        pnat_cursor(controller);
        assert(!pstk_cursor_live_set);
        pstk_scope_slot = 2;
        pnat_cursor(controller);
        assert(pstk_cursor_live_set == 1);
        pstk_cursor_live[0] = 7.0f;
        pnat_cursor(controller);
        assert(pstk_cursor_live[0] == 7.0f); /* the tick has one already */
        pstk_capture_slot = slot;
        pstk_scope_slot = scope;
        pstk_cursor_live_set = set;
        pstk_capturing = capturing;
        memcpy(pstk_cursor_live, keep, sizeof(keep));
    }
    /* A client that does not capture: replay ids dropped, SPACE local only, no record. */
    pstk_capturing = 0;
    LONG64 dropped = pstk_dropped;
    test_pstk_call_count = 0;
    pnat_dispatch_state(map, 0x11, 1);
    pnat_dispatch_action(map, 0xa9);
    pnat_space(8, 1);
    assert(pstk_dropped == dropped + 1 && test_pstk_count('l') == 1 && !pstk_build.count &&
           !pstk_capture(16, rec, &length, &why));
    test_pstk_call_count = 0;
    *PNAT_F32(0x2f4b738) = 0;
    pnat_cursor(controller);
    assert(!pstk_cursor_live_set || pstk_cursor_live[0] == 0.25f);
    /* stop+1 restores the subset; stop+2 releases the returning share. */
    assert(pnat_pass(41, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !pnat_installed && pnat_restored && test_pnat_vector[1] == region + PNAT_SPACE_RVA &&
           !pstk_aim_installed && !pstk_aim_on &&
           *(void **)(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT) == (void *)test_pstk_aim_original &&
           !pview_installed);
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        assert(!memcmp(region + pview_sites[i].rva, pview_sites[i].original, pview_sites[i].length));
    }
    /* A player 2..N's menu over its flight in travel (0.24 report: player 2's map took the travel drive): the off edge
     * leaves its flight control on and runs no release, the on edge no handoff; slots 3 and 8 alike. Player 1, a slot
     * out of travel, under the autopilot or with 'stop ship in menus' get X4's release as before. */
    {
        uirep_menu_hold_test = test_pstk_menu_travel;
        unsigned char keep_flight = *flight, keep_stop = region[PNAT_STOP_IN_MENU];
        uint64_t keep_ap = *(uint64_t *)(region + PNAT_AUTOPILOT);
        static pstk_slot_frame keep_frames[PILOT_SLOTS];
        memcpy(keep_frames, pstk_slot_frames, sizeof(keep_frames));
        LONG64 holds = pstk_menu_holds, ends = pstk_menu_hold_ends;
        *(uint64_t *)(region + PNAT_AUTOPILOT) = 0;
        region[PNAT_STOP_IN_MENU] = 0;
        static const unsigned slots[] = {2, 3, 8};
        /* the player's own PC says so beside the edge (row 519), slots 2..N; player 1's has nothing beside it */
        for (unsigned k = 1; k <= 3; k++) {
            for (test_pstk_travel = 0; test_pstk_travel < 2; test_pstk_travel++) {
                pstk_record own;
                memset(&own, 0, sizeof(own));
                own.count = 3;
                own.events[0] = (pstk_event){PSTK_SPACE, 8, 0};
                own.events[1] = (pstk_event){PSTK_STATE, 0x11, 1};
                own.events[2] = (pstk_event){PSTK_SPACE, 8, 1};
                pstk_menu_answer(&own, k);
                const uint32_t beside = k >= 2 && test_pstk_travel ? PSTK_SPACE_HELD : 0u;
                assert(own.events[0].value == beside && own.events[1].value == 1 &&
                       own.events[2].value == (1u | beside));
            }
        }
        /* and every client does what it said, whatever its own copy of the ship does (test_pstk_travel) */
        test_pstk_travel = 1;
        *flight = 1;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(2, 0, 1.0);
        assert(!*flight && test_pstk_count('L') == 1 && test_pstk_count('-') == 1 && pstk_menu_holds == holds);
        for (unsigned i = 0; i < 3; i++) {
            const unsigned k = slots[i];
            test_pstk_travel = (int)(i & 1u);
            *flight = 1;
            test_pstk_call_count = 0;
            pstk_space_replay_slot(k, PSTK_SPACE_HELD, 1.0);
            assert(*flight == 1 && !test_pstk_count('L') && !test_pstk_count('-') &&
                   pstk_slot_frames[k - 1].flight == 1 && pstk_slot_frames[k - 1].flight_known);
            pstk_space_replay_slot(k, 1u | PSTK_SPACE_HELD, 2.0);
            assert(*flight == 1 && !test_pstk_count('H') && !test_pstk_count('+') &&
                   pstk_slot_frames[k - 1].flight == 1);
        }
        assert(pstk_menu_holds == holds + 3 && pstk_menu_hold_ends == ends + 3);
        /* 'stop ship in menus' turned on inside the held menu: the release in that step, once; not at a slot's first
         * record (a joiner's), not with the flight control in the player's hands */
        {
            const int own_was = pstk_own_options;
            const unsigned char placed_was = pstk_fly_placed;
            const int known_was = pstk_fly_known;
            const unsigned char slot_was = pstk_fly_slots[1], had_was = pstk_fly_had[1];
            const LONG64 told_was = pstk_fly_told;
            pstk_record turned;
            memset(&turned, 0, sizeof(turned));
            pstk_own_options = 1;
            pstk_fly_slots[1] = 0;
            for (unsigned step = 0; step < 5; step++) {
                /* first record says so already; back; turned in flight; back; turned in the menu */
                turned.fly = step == 1 || step == 3 ? 0u : PSTK_FLY_MENU_STOPS;
                turned.flags = step == 2 ? PSTK_FLAG_ACTIVE : 0u;
                pstk_fly_had[1] = step != 0;
                *flight = 1;
                test_pstk_call_count = 0;
                pstk_fly_replay(2, &turned);
                pstk_menu_hold_turned(2, &turned, 1.0);
                assert(*flight == (step != 4) && test_pstk_count('L') == (step == 4) &&
                       test_pstk_count('-') == (step == 4));
            }
            assert(!pstk_slot_frames[1].flight);
            pstk_fly_replay(2, &turned);
            *flight = 1;
            test_pstk_call_count = 0;
            pstk_menu_hold_turned(2, &turned, 1.0);
            assert(*flight == 1 && !test_pstk_count('L')); /* the next step: said before */
            {
                /* a load in the running game: the first record behind it says so already, and is a first record on
                 * this PC as on one that came with a new X4 */
                const unsigned char own = pstk_fly_own;
                const LONG64 turns = pstk_fly_turned;
                const int ended = pstk_fly_ended;
                assert(pstk_fly_had[1] && pstk_fly_slots[1]);
                pstk_fly_known = 0; /* X4's bytes stay as they are: not this test's */
                pstk_fly_start();
                assert(!pstk_fly_had[1] && !pstk_fly_slots[1] && !pstk_fly_stops[1]);
                *flight = 1;
                test_pstk_call_count = 0;
                pstk_fly_replay(2, &turned);
                pstk_menu_hold_turned(2, &turned, 1.0);
                assert(*flight == 1 && !test_pstk_count('L') && pstk_fly_slots[1] == PSTK_FLY_MENU_STOPS);
                pstk_fly_own = own;
                pstk_fly_turned = turns;
                pstk_fly_ended = ended;
            }
            pstk_own_options = own_was;
            pstk_fly_placed = placed_was;
            pstk_fly_known = known_was;
            pstk_fly_slots[1] = slot_was;
            pstk_fly_had[1] = had_was;
            pstk_fly_told = told_was;
        }
        /* player 1: X4's release (flight control off, the release and the stopped event), then its handoff */
        *flight = 1;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(1, 0, 1.0);
        assert(!*flight && test_pstk_count('L') == 1 && test_pstk_count('-') == 1);
        pstk_space_replay_slot(1, 1, 2.0);
        assert(*flight == 1 && test_pstk_count('H') == 1 && test_pstk_count('+') == 1);
        /* slot 2 out of travel, with 'stop ship in menus', under the autopilot: as before */
        test_pstk_travel = 0;
        *flight = 1;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(2, 0, 1.0);
        assert(!*flight && test_pstk_count('L') == 1 && test_pstk_count('-') == 1);
        pstk_space_replay_slot(2, 1, 2.0);
        assert(*flight == 1 && test_pstk_count('H') == 1);
        test_pstk_travel = 1;
        region[PNAT_STOP_IN_MENU] = 1;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(2, PSTK_SPACE_HELD, 1.0);
        assert(!*flight && test_pstk_count('L') == 1);
        region[PNAT_STOP_IN_MENU] = 0;
        *flight = 1;
        *(uint64_t *)(region + PNAT_AUTOPILOT) = 0x77;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(2, 0, 1.0);
        assert(!*flight && !test_pstk_count('L') &&
               test_pstk_count('-') == 1); /* the autopilot keeps the ship: no release */
        *(uint64_t *)(region + PNAT_AUTOPILOT) = 0;
        /* switched off: X4's release for slot 2 in travel too */
        pstk_menu_hold_on = 0;
        *flight = 1;
        test_pstk_call_count = 0;
        pstk_space_replay_slot(2, PSTK_SPACE_HELD, 1.0);
        assert(!*flight && test_pstk_count('L') == 1);
        pstk_menu_hold_on = 1;
        assert(pstk_menu_holds == holds + 3);
        char st[2048];
        assert(pstk_status(st, sizeof(st)) > 0 && strstr(st, " menu_hold=1/"));
        uirep_menu_hold_test = NULL;
        *flight = keep_flight;
        region[PNAT_STOP_IN_MENU] = keep_stop;
        *(uint64_t *)(region + PNAT_AUTOPILOT) = keep_ap;
        memcpy(pstk_slot_frames, keep_frames, sizeof(keep_frames));
        test_pstk_call_count = 0;
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        assert(!memcmp(region + pnat_patches[i].rva, pnat_patches[i].expected, 16));
    }
    assert(pnat_pass(42, controller, test_pnat_refresh, counter, contexts, flight, pnat_authority_stock) &&
           !pilot_controls_owned);
    assert(pnat_status(text, sizeof(text)) && strstr(text, " mode=stock ") &&
           strstr(text, " stock=replay slot=1 "));
    { /* gate.pilot_input_bank: the bank as X4's flight control reads it now, nothing written (highway_laps' trace) */
        char bank[224];
        const LONG saved_open = pres_open;
        const unsigned saved_pres = pres_slot, saved_scope = pstk_scope_slot;
        unsigned char keep[0x300];
        memcpy(keep, region + 0x2f4b720u, sizeof(keep));
        const unsigned char keep_locks[2] = {region[PIB_STEER_LOCK], region[PIB_THROTTLE_LOCK]};
        memset(region + 0x2f4b720u, 0, sizeof(keep));
        region[PIB_STEER_LOCK] = 0;
        region[PIB_THROTTLE_LOCK] = 0;
        pres_open = 0;
        pstk_scope_slot = 0;
        assert(pib_text(bank, sizeof(bank)) > 0 &&
               !strcmp(bank, "flight=0 ap=0 keys=00000000 ramp=0.000/0.000/0.000 "
                             "rot=0.000/0.000/0.000 lock=0/0 scope=-"));
        region[PIB_FLIGHT] = 1;
        *(uint64_t *)(region + PIB_AUTOPILOT) = 0x1234;
        region[PIB_KEYS] = 1;
        region[PIB_KEYS + 2] = 1; /* states 2 and 4 held */
        {
            const float ramp[3] = {0.25f, -0.5f, 0}, rot[3] = {0.125f, -1.0f, 0.75f};
            memcpy(region + PIB_RAMP, ramp, 12);
            memcpy(region + PIB_ROT, rot, 12);
        }
        region[PIB_STEER_LOCK] = 1;
        pres_open = 1;
        pres_slot = 3;
        assert(pib_text(bank, sizeof(bank)) > 0 &&
               !strcmp(bank, "flight=1 ap=1 keys=01000100 ramp=0.250/-0.500/0.000 "
                             "rot=0.125/-1.000/0.750 lock=1/0 scope=pres:3"));
        pres_open = 0;
        pstk_scope_slot = 8;
        region[PIB_THROTTLE_LOCK] = 1;
        *(uint64_t *)(region + PIB_AUTOPILOT) = 0;
        assert(pib_text(bank, sizeof(bank)) > 0 && strstr(bank, " ap=0 ") &&
               strstr(bank, " lock=1/1 scope=sim:8"));
        assert(pib_text(bank, 40) == 0); /* a buffer too short: nothing */
        unsigned char *const base = pnat_base;
        pnat_base = NULL;
        assert(pib_text(bank, sizeof(bank)) == 0);
        pnat_base = base;
        memcpy(region + 0x2f4b720u, keep, sizeof(keep));
        region[PIB_STEER_LOCK] = keep_locks[0];
        region[PIB_THROTTLE_LOCK] = keep_locks[1];
        pres_open = saved_open;
        pres_slot = saved_pres;
        pstk_scope_slot = saved_scope;
    }
    { /* the magnet key's replay: X4's handler for this client's own key, for another state and for another handler; the
       * restated case only with its pins (none in this image: X4's handler, counted plain) */
        void *handler = (void *)X4B(pnat_base, PMAG_HANDLER);
        const unsigned saved_scope = pstk_scope_slot, saved_capture = pstk_capture_slot;
        const LONG64 own = pmag_own, plain = pmag_plain, kept = pmag_kept;
        pmag_pins_state = 0;
        pstk_capture_slot = 2;
        pstk_scope_slot = 2;
        assert(!pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 1) && pmag_own == own + 1);
        assert(!pmag_key_walk(handler, PSTK_STATE, 0x5a, 1) &&
               !pmag_key_walk((void *)test_pstk_state, PSTK_STATE, PMAG_STATE, 1) &&
               !pmag_key_walk(handler, PSTK_ACTION, PMAG_STATE, 0) &&
               !pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 2));
        pstk_scope_slot = 3;
        assert(!pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 1) && pmag_plain == plain + 1 &&
               pmag_pins_state == -1);
        pstk_scope_slot = 0;
        assert(!pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 0) && pmag_plain == plain + 2 &&
               pmag_kept == kept);
        pstk_capture_slot = 0;
        assert(!pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 0) &&
               pmag_own == own + 2); /* client 1, slot 1's key */
        /* with X4's case and SetLootMagnet's head in the image: another slot's key sets only the flag of the universe's
         * player (the slot's own in its scope; X4's SetLootMagnet and its hum do not run here), then X4's feedback with the
         * case's state (2 on, 0x14 off), which presentation/ui/input_feedback.h answers for the key's player */
        pmag_feedback_test = test_pmag_feedback;
        test_pmag_feedback_n = 0;
        static unsigned char magnet_player[PMAG_SOUND + 8];
        memset(magnet_player, 0, sizeof(magnet_player));
        unsigned char *saved_player;
        memcpy(&saved_player, test_pnat_universe + 0x230, 8);
        {
            void *q = magnet_player;
            memcpy(test_pnat_universe + 0x230, &q, 8);
        }
        memcpy(pnat_base + PMAG_SET, pmag_set_head, sizeof(pmag_set_head));
        memcpy(pnat_base + PMAG_CASE, pmag_case_head, sizeof(pmag_case_head));
        {
            const unsigned calls[][2] = {{PMAG_CASE_CALL, PMAG_SET}, {PMAG_FEEDBACK_CALL, PMAG_FEEDBACK}};
            for (unsigned i = 0; i < 2; i++) {
                int32_t rel = (int32_t)(calls[i][1] - (calls[i][0] + 5u));
                pnat_base[calls[i][0]] = 0xe8;
                memcpy(pnat_base + calls[i][0] + 1, &rel, 4);
            }
        }
        pmag_pins_state = 0;
        pstk_capture_slot = 2;
        pstk_scope_slot = 3;
        assert(pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 1) && magnet_player[PMAG_FLAG] == 1 &&
               pmag_kept == kept + 1 && pmag_pins_state == 1);
        assert(test_pmag_feedback_n == 1 && test_pmag_feedback_state == 2);
        assert(!*(uint32_t *)(magnet_player + PMAG_SOUND));
        pstk_scope_slot = 0;
        assert(pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 0) && magnet_player[PMAG_FLAG] == 0 &&
               pmag_kept == kept + 2); /* slot 1's */
        assert(test_pmag_feedback_n == 2 && test_pmag_feedback_state == 0x14);
        pstk_scope_slot = 2;
        magnet_player[PMAG_FLAG] = 0;
        assert(!pmag_key_walk(handler, PSTK_STATE, PMAG_STATE, 1) && magnet_player[PMAG_FLAG] == 0); /* own */
        assert(test_pmag_feedback_n == 2);
        pmag_feedback_test = NULL; /* X4's handler runs for its own key: the feedback there */
        memcpy(test_pnat_universe + 0x230, &saved_player, 8);
        memset(pnat_base + PMAG_SET, 0, sizeof(pmag_set_head));
        memset(pnat_base + PMAG_CASE, 0, sizeof(pmag_case_head));
        memset(pnat_base + PMAG_CASE_CALL, 0, 5);
        memset(pnat_base + PMAG_FEEDBACK_CALL, 0, 5);
        pstk_scope_slot = saved_scope;
        pstk_capture_slot = saved_capture;
        pmag_pins_state = 0;
    }
    /* Weapon-group UI-flag decode, local capture suppression, and replay bypass (0xaf1db0). */
    {
        unsigned char *wg_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(wg_page);
        unsigned char wg_holder[16], wg_ui_obj[0x80];
        memset(wg_holder, 0, sizeof(wg_holder));
        memset(wg_ui_obj, 0, sizeof(wg_ui_obj));
        void *ui_ptr = wg_ui_obj;
        memcpy(wg_holder + 8, &ui_ptr, 8);
        void *holder_ptr = wg_holder;
        memcpy(wg_page + 0x100, &holder_ptr, 8);
        void *act_fn = (void *)test_pstk_action;
        memcpy(wg_page + 0x108, &act_fn, 8);
        unsigned n = 0;
        /* +0x00: mov [rsp+8], rbx; mov [rsp+0x18], rdi; push rbp; mov rbp, rsp; sub rsp, 0x50 */
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x89;
        wg_page[n++] = 0x5c;
        wg_page[n++] = 0x24;
        wg_page[n++] = 0x08;
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x89;
        wg_page[n++] = 0x7c;
        wg_page[n++] = 0x24;
        wg_page[n++] = 0x18;
        wg_page[n++] = 0x55;
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x8b;
        wg_page[n++] = 0xec;
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x83;
        wg_page[n++] = 0xec;
        wg_page[n++] = 0x50;
        /* +0x12: mov rbx, [rip + disp32] (-> +0x100) */
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x8b;
        wg_page[n++] = 0x1d;
        int32_t disp = 0x100 - 0x19;
        memcpy(wg_page + n, &disp, 4);
        n += 4;
        /* +0x19: mov r8, [rbx+8]; test r8, r8; je +0xb; cmp byte [r8+0x74], 0; jne +0xc */
        wg_page[n++] = 0x4c;
        wg_page[n++] = 0x8b;
        wg_page[n++] = 0x43;
        wg_page[n++] = 0x08;
        wg_page[n++] = 0x4d;
        wg_page[n++] = 0x85;
        wg_page[n++] = 0xc0;
        wg_page[n++] = 0x74;
        wg_page[n++] = 0x0b;
        wg_page[n++] = 0x41;
        wg_page[n++] = 0x80;
        wg_page[n++] = 0x78;
        wg_page[n++] = 0x74;
        wg_page[n++] = 0x00;
        wg_page[n++] = 0x0f;
        wg_page[n++] = 0x85;
        int32_t jne_disp = 0x0c;
        memcpy(wg_page + n, &jne_disp, 4);
        n += 4;
        /* +0x2d: call [rip + disp32] (-> +0x108 test_pstk_action), 6 nops */
        wg_page[n++] = 0xff;
        wg_page[n++] = 0x15;
        int32_t call_disp = 0x108 - 0x33;
        memcpy(wg_page + n, &call_disp, 4);
        n += 4;
        for (unsigned k = 0; k < 6; k++) {
            wg_page[n++] = 0x90;
        }
        /* +0x39: add rsp, 0x50; pop rbp; mov rbx, [rsp+8]; mov rdi, [rsp+0x18]; ret */
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x83;
        wg_page[n++] = 0xc4;
        wg_page[n++] = 0x50;
        wg_page[n++] = 0x5d;
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x8b;
        wg_page[n++] = 0x5c;
        wg_page[n++] = 0x24;
        wg_page[n++] = 0x08;
        wg_page[n++] = 0x48;
        wg_page[n++] = 0x8b;
        wg_page[n++] = 0x7c;
        wg_page[n++] = 0x24;
        wg_page[n++] = 0x18;
        wg_page[n++] = 0xc3;
        DWORD old_prot = 0, ign_prot = 0;
        assert(VirtualProtect(wg_page, 0x1000, PAGE_EXECUTE_READ, &old_prot));
        FlushInstructionCache(GetCurrentProcess(), wg_page, 0x1000);
        const void *saved_wg = pstk_handler_ptrs[PSTK_WGROUP_HANDLER];
        unsigned saved_families = uirep_families;
        int saved_cap = pstk_capturing, saved_focus = pstk_focus_forced;
        LONG saved_live = InterlockedExchange(&pnat_live, 1);
        pstk_handler_ptrs[PSTK_WGROUP_HANDLER] = wg_page;
        assert(pstk_wgroup_ui_flag() == &wg_ui_obj[0x74]);
        test_pnat_insert(map, 0x8, wg_page);
        uirep_families |= UIREP_FAMILY_WEAPONS;
        pstk_capturing = 1;
        pstk_focus_forced = 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        /* Local menu open: capture suppressed. */
        wg_ui_obj[0x74] = 1;
        pstk_dispatch(PSTK_ACTION, map, 0x8, 0);
        assert(pstk_build.count == 0);
        /* Local menu closed: capture succeeds. */
        wg_ui_obj[0x74] = 0;
        pstk_dispatch(PSTK_ACTION, map, 0x8, 0);
        assert(pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_ACTION &&
               pstk_build.events[0].id == 0x8);
        /* Replay while local menu is open: bypass clears flag during call and restores it after. */
        wg_ui_obj[0x74] = 1;
        test_pstk_call_count = 0;
        pstk_replay_walk(map, PSTK_ACTION, 0x8, 0);
        assert(test_pstk_call_count == 1 && test_pstk_calls[0].what == 'a' && test_pstk_calls[0].id == 0x8 &&
               wg_ui_obj[0x74] == 1);
        /* Fail-soft on unverified bytes. */
        assert(VirtualProtect(wg_page, 0x1000, PAGE_READWRITE, &ign_prot));
        wg_page[0x12] ^= 1;
        assert(pstk_wgroup_ui_flag() == NULL);
        InterlockedExchange(&pnat_live, saved_live);
        pstk_handler_ptrs[PSTK_WGROUP_HANDLER] = saved_wg;
        uirep_families = saved_families;
        pstk_capturing = saved_cap;
        pstk_focus_forced = saved_focus;
        memset(&pstk_build, 0, sizeof(pstk_build));
        VirtualFree(wg_page, 0, MEM_RELEASE);
    }
    pnat_armed = 0;
    pnat_mode = 0;
    pstk_capturing = 0;
    pstk_slot = 0;
    pilot_stock_slots = 0;
    pstk_slot_mask = 0;
    pstk_capture_slot = 0;
    pnat_stage = "off";
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_armed = 0;
    pilot_suppress = 0;
    pilot_source = 0;
    pilot_slot_count = 0;
    pilot_delay = 0;
    pilot_controls_owned = 0;
    pilot_failures = 0;
    pilot_start = pilot_stop = 0;
    pilot_stage = "off";
    memset(pilot_slots, 0, sizeof(pilot_slots));
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    memcpy(pstk_handler_ptrs, saved_ptrs, sizeof(saved_ptrs));
    pstk_fn = saved_pstk;
    ui_thread = saved_ui_thread;
    pstk_aim_tick = 0;
    pstk_aim_valid_replay = 0;
    pstk_aim_installed = 0;
    InterlockedExchange(&pstk_aim_on, 0);
    pview_fn = saved_view;
    if (pview_page) {
        unwind_page_free(pview_page, PVIEW_PAGE);
        VirtualFree(pview_page, 0, MEM_RELEASE);
        pview_page = NULL;
    }
    pview_installed = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        InterlockedExchange64(&pview_state[i], 0);
    }
    memset(test_pnat_universe + 0x3d0, 0, 8);
    *(uint64_t *)(test_pnat_player + 0x6dd0) = 0;
    if (image) {
        memcpy(X4P(0x6cf1500), &saved_registry_map, 8);
    }
    pnat_base = saved_image_base;
    pnat_fn = saved_fns;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("pilot stock codec/verdicts/capture/staging/replay/space/cursor/aim/view/settings/schedule/fail-closed tests PASS\n");
}
static void test_pilot_stock_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    unsigned count = nt.FileHeader.NumberOfSections;
    assert(fread(sections, sizeof(*sections), count, f) == count);
    static unsigned char bytes[4096];
#ifndef X4MP_RUST_PILOT_NATIVE
    unsigned pins = sizeof(pstk_pin_table) / sizeof(*pstk_pin_table);
    for (unsigned i = 0; i < pins; i++) {
        assert(pstk_pin_table[i].size <= sizeof(bytes) &&
               test_pnat_file_bytes(f, sections, count, pstk_pin_table[i].rva, pstk_pin_table[i].size,
                                    bytes));
        assert(hash_ok(bytes, pstk_pin_table[i].size, pstk_pin_table[i].sha));
    }
#else
    unsigned pins = 18; /* Rust: pins_verify.rs STOCK_PINS, facts (x4_facts.py --image checks each one) */
#endif
    /* d88710 calls d9c590(controller, d8dd50(controller)), d9c250(controller), 70eb10/70ec00(player) in that order. */
    assert(test_pnat_file_bytes(f, sections, count, 0xd88710, 759, bytes));
    static const unsigned calls[][2] = {{0xd888a7, 0xd9c590},
                                        {0xd888da, 0x70eb10},
                                        {0xd889b9, 0xd9c250},
                                        {0xd889e1, 0x70ec00},
                                        {0xd88892, 0xd8dd50}};
    for (unsigned i = 0; i < sizeof(calls) / sizeof(*calls); i++) {
        const unsigned char *c = bytes + (calls[i][0] - 0xd88710);
        int32_t rel;
        memcpy(&rel, c + 1, 4);
        assert(c[0] == 0xe8 && X4REL(calls[i][0] + 5u, rel) == calls[i][1]);
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    }
    /* Weapon::Move asks the controller for the aim through vtable slot 21 (mov r13,[rax+0xa8] ... call r13), and
     * the player's controller class has 7e8650 there. */
    static const unsigned char load_slot[7]={0x4c,0x8b,0xa8,0xa8,0x00,0x00,0x00},call_r13[3]={0x41,0xff,0xd5};
    assert(test_pnat_file_bytes(f,sections,count,0x8140f1,7,bytes) && !memcmp(bytes,load_slot,7));
    // clang-format on
    assert(test_pnat_file_bytes(f, sections, count, 0x8141c2, 3, bytes) && !memcmp(bytes, call_r13, 3));
    uint64_t slot = 0;
    assert(test_pnat_file_bytes(f, sections, count, PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT, 8, bytes));
    memcpy(&slot, bytes, 8);
    assert(slot == 0x140000000ULL + x4_rva(PSTK_AIM_RVA));
    /* View sites: the original bytes, one 16-byte block each, the calls' target, and the continuations the
     * trampolines jump to (mulss xmm11/xmm9 by xmm0 at d9307d is what the FOV trampoline repeats). */
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        const pview_site *s = &pview_sites[i];
        assert(test_pnat_file_bytes(f, sections, count, s->rva, s->length, bytes) &&
               !memcmp(bytes, PVIEW_ORIGINAL(s), s->length));
        assert(((s->rva + PVIEW_PATCH - 1) & ~15u) == (s->rva & ~15u));
        if (s->kind == PVIEW_CALL) {
            int32_t rel;
            memcpy(&rel, bytes + 1, 4);
            assert(X4REL(s->rva + 5u, rel) == 0x9fbf50u);
        }
    }
    static const struct {
        unsigned rva, n;
        unsigned char b[10];
    } cont[] = {{0xd9307d, 10, {0xf3, 0x44, 0x0f, 0x59, 0xd8, 0xf3, 0x44, 0x0f, 0x59, 0xc8}},
                {0xd93087, 4, {0x41, 0x0f, 0x28, 0xc3}},
                {0x54efd6, 9, {0xf3, 0x44, 0x0f, 0x59, 0x85, 0x70, 0x0b, 0x00, 0x00}},
                {0x54efdf, 8, {0x48, 0x8b, 0xac, 0x24, 0x88, 0x00, 0x00, 0x00}},
                {0x7d4eb5, 2, {0x32, 0xc0}},
                {0x7d4d93, 7, {0x48, 0x8d, 0x98, 0x30, 0x02, 0x00, 0x00}}};
    for (unsigned i = 0; i < sizeof(cont) / sizeof(*cont); i++) {
        assert(test_pnat_file_bytes(f, sections, count, cont[i].rva, cont[i].n, bytes) &&
               !memcmp(bytes, cont[i].b, cont[i].n));
    }
    /* The magnet key's case (pmag_key_walk): movzx edx,bl; mov rcx,r8; call SetLootMagnet, then the feedback's call;
     * SetLootMagnet's head with the flag's offset. */
    assert(test_pnat_file_bytes(f, sections, count, PMAG_CASE, 6, bytes) &&
           !memcmp(bytes, pmag_case_head, 6));
    {
        static const unsigned calls[][2] = {{PMAG_CASE_CALL, PMAG_SET}, {PMAG_FEEDBACK_CALL, PMAG_FEEDBACK}};
        for (unsigned i = 0; i < 2; i++) {
            int32_t rel;
            assert(test_pnat_file_bytes(f, sections, count, calls[i][0], 5, bytes) && bytes[0] == 0xe8);
            memcpy(&rel, bytes + 1, 4);
            assert(X4REL(calls[i][0] + 5u, rel) == calls[i][1]);
        }
    }
    assert(test_pnat_file_bytes(f, sections, count, PMAG_SET, sizeof(pmag_set_head), bytes) &&
           !memcmp(bytes, pmag_set_head, sizeof(pmag_set_head)));
    /* gate.pilot_input_bank's keys and lock: X4's state handler 0xd870b0 takes the steering states 2..5 through its jump
     * table (index id-2: the byte table 0xd87b90, the image-relative dword table 0xd87b28) to four cases, each
     * cmp byte [rip+lock],0; jne; mov byte [rip+key],dil, the lock 0x38f4dc9 and the keys 0x2f4b7e8..0x2f4b7eb, in this
     * image's build (the hotfix moves the lock by -18 and the handler's code: each address mapped, none by distance). */
    {
        static const unsigned cases[4] = {0xd870feu, 0xd87117u, 0xd87130u, 0xd87149u};
        for (unsigned i = 0; i < 4; i++) {
            unsigned char index = 0;
            uint32_t target = 0;
            int32_t rel;
            assert(test_pnat_file_bytes(f, sections, count, 0xd87b90u + i, 1, &index) && index == i);
            assert(test_pnat_file_bytes(f, sections, count, 0xd87b28u + 4u * index, 4, bytes));
            memcpy(&target, bytes, 4);
            assert(target == x4_rva(cases[i]));
            assert(test_pnat_file_bytes(f, sections, count, cases[i], 20, bytes));
            assert(bytes[0] == 0x80 && bytes[1] == 0x3d && bytes[6] == 0x00 && bytes[7] == 0x0f &&
                   bytes[8] == 0x85);
            memcpy(&rel, bytes + 2, 4);
            assert(X4REL(cases[i] + 7u, rel) == PIB_STEER_LOCK);
            assert(bytes[13] == 0x40 && bytes[14] == 0x88 && bytes[15] == 0x3d);
            memcpy(&rel, bytes + 16, 4);
            assert(X4REL(cases[i] + 20u, rel) == PIB_KEYS + i);
        }
    }
    /* Weapon-groups handler (0xaf1db0) entry sequence decoded by pstk_wgroup_ui_flag_from. */
    assert(test_pnat_file_bytes(f, sections, count, 0xaf1db0u + 0x12u, 23, bytes) && bytes[0] == 0x48 &&
           bytes[1] == 0x8b && bytes[2] == 0x1d && bytes[7] == 0x4c && bytes[8] == 0x8b && bytes[9] == 0x43 &&
           bytes[10] == 0x08 && bytes[11] == 0x4d && bytes[12] == 0x85 && bytes[13] == 0xc0 &&
           bytes[14] == 0x74 && bytes[15] == 0x0b && bytes[16] == 0x41 && bytes[17] == 0x80 &&
           bytes[18] == 0x78 && bytes[19] == 0x74 && bytes[20] == 0x00 && bytes[21] == 0x0f &&
           bytes[22] == 0x85);
    fclose(f);
    printf("pinned native image pilot stock verified (%u functions, d88710 call order, aim slot and call site, view sites)\n",
           pins);
}
