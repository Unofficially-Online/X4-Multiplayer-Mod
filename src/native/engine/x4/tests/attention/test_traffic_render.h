/* X4's update of one object as far as it touches the object's time, with our two stubs in their places: the start
 * test's read (into *seen; 0 where the stub lets no window start) and the write at the end. */
typedef void (*test_tp_walk_fn)(double now, unsigned char *object, double *seen);
static test_tp_walk_fn test_tp_walk;
static void test_tp_walk_jump(unsigned char *code, unsigned at, unsigned to) {
    const int32_t d = (int32_t)to - (int32_t)(at + 5);
    code[at] = 0xe9;
    memcpy(code + at + 1, &d, 4);
}
static void test_tp_walk_make(void) {
    unsigned char *code = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(code);
    /* push r15; sub rsp,16; movaps [rsp],xmm12; mov r15,rdx; movaps xmm12,xmm0 */
    memcpy(code, "\x41\x57\x48\x83\xec\x10\x44\x0f\x29\x24\x24\x49\x89\xd7\x44\x0f\x28\xe0", 18);
    test_tp_walk_jump(code, 18, 0x80);
    memcpy(code + 0x20, "\xf2\x41\x0f\x11\x10", 5); /* movsd [r8],xmm2 */
    test_tp_walk_jump(code, 0x25, 0x100);
    memcpy(code + 0x40, "\x49\xc7\x00\x00\x00\x00\x00", 7); /* mov qword [r8],0 */
    test_tp_walk_jump(code, 0x47, 0x100);
    /* movaps xmm12,[rsp]; add rsp,16; pop r15; ret */
    memcpy(code + 0x60, "\x44\x0f\x28\x24\x24\x48\x83\xc4\x10\x41\x5f\xc3", 12);
    assert(x4_traffic_start_bytes(code + 0x80, &tp_render_state.only, code + 0x20, code + 0x40) == 69);
    assert(x4_traffic_end_bytes(code + 0x100, &tp_render_state.only, &tp_render_state.kept,
                                &tp_render_state.own, code + 0x60) == 94);
    FlushInstructionCache(GetCurrentProcess(), code, 4096);
    test_tp_walk = (test_tp_walk_fn)(void *)code;
}
/* The two threads in one network at once, on purpose: a window of the object starts at 6.0, its last update was at 5.0,
 * the pass comes at 7.0 while the render pass (at 6.5) is in there. */
static struct {
    HANDLE in, out;
    unsigned char *network;
    int pass_starts, render_starts;
} test_tp_meeting;
static void test_tp_meet_traffic(void *network, void *zone, void *view) {
    (void)zone;
    (void)view;
    unsigned char *object = *(unsigned char **)((unsigned char *)network + 0x40);
    const int pass = tp_thread == GetCurrentThreadId();
    double seen = 0;
    if (!pass) {
        SetEvent(test_tp_meeting.in);
        assert(WaitForSingleObject(test_tp_meeting.out, 20000) == WAIT_OBJECT_0);
    }
    test_tp_walk(pass ? 7.0 : 6.5, object, &seen);
    *(pass ? &test_tp_meeting.pass_starts : &test_tp_meeting.render_starts) += seen != 0 && seen < 6.0;
}
/* The pass's update with a stub that does not know the pass. */
static void test_tp_refuse_traffic(void *network, void *zone, void *view) {
    (void)zone;
    (void)view;
    double seen = 0;
    tp_render_state.only = 1;
    test_tp_walk(9.0, *(unsigned char **)((unsigned char *)network + 0x40), &seen);
}
static DWORD WINAPI test_tp_meet_render(void *unused) {
    (void)unused;
    tp_render(test_tp_meeting.network, test_rc_zone, NULL);
    return 0;
}
static void test_tp_meet(unsigned char *network, unsigned char *object) {
    const LONG64 zones = tp_zones, calls = tp_calls, renders = tp_render_state.calls,
                 held = tp_render_state.held, stubs = rc_stub_calls[TP_RENDER_CALL],
                 checks = rc_stub_calls[TQ_CHECK_CALL];
    const LONG64 only = tp_render_state.only;
    const int still = tp_still;
    const tp_traffic_fn native = tp_traffic_native;
    tp_traffic_native = test_tp_meet_traffic;
    test_tp_walk_make();
    test_tp_meeting.network = network;
    test_tp_meeting.in = CreateEventA(NULL, FALSE, FALSE, NULL);
    test_tp_meeting.out = CreateEventA(NULL, FALSE, FALSE, NULL);
    for (int mode = 0; mode <= 2; mode += 2) {
        double time = 5.0;
        memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &time, 8);
        tp_still = mode;
        tp_render_state.only = 1;
        tp_render_state.kept = tp_render_state.own = tp_render_state.refused = tp_render_state.met = 0;
        test_tp_meeting.pass_starts = test_tp_meeting.render_starts = 0;
        HANDLE thread = CreateThread(NULL, 0, test_tp_meet_render, NULL, 0, NULL);
        assert(thread && WaitForSingleObject(test_tp_meeting.in, 20000) == WAIT_OBJECT_0);
        assert(tq_check(network, test_rc_zone) == 1 && tp_render_state.met == 1);
        SetEvent(test_tp_meeting.out);
        assert(WaitForSingleObject(thread, 20000) == WAIT_OBJECT_0);
        CloseHandle(thread);
        memcpy(&time, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
        /* Holding: the pass reads the held time, starts nothing, and its own time is lost under the old one. Still:
         * the pass starts the window, whatever the render pass does meanwhile, and its time stays. */
        assert(test_tp_meeting.pass_starts == (mode ? 1 : 0) && time == (mode ? 7.0 : 5.0));
        assert(!test_tp_meeting.render_starts && tp_render_state.kept == 1 && !tp_render_state.inside);
        assert(tp_render_state.own == 1 && !tp_render_state.refused); /* the pass's one write */
    }
    /* No pass in 'view' (only 0): both stubs are X4's own code. */
    double time = 5.0, seen = 0;
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &time, 8);
    tp_render_state.only = 0;
    test_tp_walk(7.0, object, &seen);
    memcpy(&time, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(seen == 5.0 && time == 7.0 && tp_render_state.kept == 1 && tp_render_state.own == 2);
    /* The mark decides, not the thread: one out of reach above this frame and one below it are strangers. */
    const LONG64 strangers[] = {(LONG64)(uintptr_t)&time + 2 * X4_TRAFFIC_STACK_SPAN,
                                (LONG64)(uintptr_t)&time - X4_TRAFFIC_STACK_SPAN};
    for (unsigned k = 0; k < 2; k++) {
        tp_render_state.only = strangers[k];
        test_tp_walk(8.0, object, &seen);
        memcpy(&time, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
        assert(seen == 0 && time == 7.0 && tp_render_state.kept == (LONG64)k + 2 && tp_render_state.own == 2);
    }
    /* A pass whose own write is kept back, as on a Mac until 0.29.5.4, is counted. */
    tp_traffic_native = test_tp_refuse_traffic;
    assert(tq_check(network, test_rc_zone) == 1 && tp_render_state.refused == 1 && tp_render_state.own == 2);
    CloseHandle(test_tp_meeting.in);
    CloseHandle(test_tp_meeting.out);
    VirtualFree((void *)test_tp_walk, 0, MEM_RELEASE);
    tp_traffic_native = native;
    tp_zones = zones;
    tp_calls = calls;
    tp_render_state.calls = renders;
    tp_render_state.held = held;
    tp_render_state.kept = tp_render_state.own = tp_render_state.refused = tp_render_state.met = 0;
    tp_render_state.only = only;
    tp_still = still;
    rc_stub_calls[TP_RENDER_CALL] = stubs;
    rc_stub_calls[TQ_CHECK_CALL] = checks;
}
/* The switch as the arm reads it: from the environment, through the reset, into the row. */
static void test_tp_switch(void) {
    static const struct {
        const char *text;
        const char *row;
        unsigned stretch;
    } cases[] = {{"0", ",still:0/0/0", 0},  {"0t3", ",still:0/0/0", 3},  {"2t40", ",still:2/0/0", 40},
                 {"1", ",still:2/0/0", 0},  {"x", ",still:2/0/0", 0},    {"tt", ",still:2/0/0", 0},
                 {"2t", ",still:2/0/0", 0}, {"2t999", ",still:2/0/0", 0}, {"0t3000000", ",still:2/0/0", 0},
                 {NULL, ",still:2/0/0", 0}};
    char before[16] = {0}, status[400];
    const DWORD had = GetEnvironmentVariableA("X4MP_PICTURE_STILL", before, sizeof(before));
    for (unsigned i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        SetEnvironmentVariableA("X4MP_PICTURE_STILL", cases[i].text);
        tp_reset();
        tp_mode = TP_VIEW;
        tp_status(status, sizeof(status));
        assert(strstr(status, cases[i].row) && tp_stretch == cases[i].stretch);
    }
    SetEnvironmentVariableA("X4MP_PICTURE_STILL", had && had < sizeof(before) ? before : NULL);
    tp_reset();
}
/* The render pass writes nothing by default; held times (tp_still 0) must be undone after the native call. */
static void test_tp_render(unsigned char *network, unsigned char *object) {
    const double before = 5.0;
    double after;
    assert(tp_still == 2 && !tp_stretch);
    test_tp_meet(network, object);
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &before, 8);
    tp_render(network, test_rc_zone, NULL);
    memcpy(&after, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(test_tp_calls == 8 && test_tp_hook.time == 5.0 && after == 99.0 && tp_render_state.calls == 1 &&
           !tp_render_state.held); /* 99.0: the stand-in's own write, X4's goes through the end stub */
    test_tp_calls = 7;
    tp_render_state.calls = 0;
    rc_stub_calls[TP_RENDER_CALL]--;
    tp_still = 0;
    const LONG64 render_stubs = rc_stub_calls[TP_RENDER_CALL];
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &before, 8);
    tp_render(network, test_rc_zone, NULL);
    memcpy(&after, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(test_tp_calls == 8 && test_tp_hook.time == TP_E8_HELD && after == 5.0 &&
           tp_render_state.calls == 1 && tp_render_state.held == 1 && !tp_render_state.full);
    assert(test_tp_hook.only == 1 &&
           !test_tp_inside); /* a render thread: no pass thread, the hook stub skips it */
    const double held = TP_E8_HELD;
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &held,
           8); /* already held by another render call: left to it */
    tp_render(network, test_rc_zone, NULL);
    memcpy(&after, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(test_tp_calls == 9 && after == 99.0 && tp_render_state.calls == 2 && tp_render_state.held == 1);
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &before, 8);
    tp_thread = GetCurrentThreadId(); /* the pass's own thread: as natively */
    tp_render(network, test_rc_zone, NULL);
    memcpy(&after, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(test_tp_calls == 10 && test_tp_hook.time == 5.0 && after == 99.0 && tp_render_state.calls == 2);
    tp_thread = 0;
    tp_mode = TP_OBSERVE;
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &before,
           8); /* 'observe': the render pass is untouched */
    tp_render(network, test_rc_zone, NULL);
    memcpy(&after, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(test_tp_calls == 11 && test_tp_hook.time == 5.0 && after == 99.0 && tp_render_state.calls == 2);
    tp_mode = TP_VIEW;
    tp_still = 2;
    assert(rc_stub_calls[TP_RENDER_CALL] == render_stubs + 4);
    test_tp_calls = 7;
    tp_render_state.only = 0;
}
static void test_tp_hook_code(void) {
    unsigned char code[128];
    void *word;
    assert(tp_hook_stub_bytes(code) == 90 && !memcmp(code, "\x41\x0f\x28\xd4\x48\x8b\xd6\x49\xbb", 9));
    memcpy(&word, code + 9, 8);
    assert(word == &tp_render_state.skip);
    assert(code[17] == 0x49 && code[18] == 0xba);
    memcpy(&word, code + 19, 8);
    assert(word == &tp_render_state.only);
    assert(!memcmp(code + 27, "\x4d\x8b\x1b\x4c\x2b\xdc\x49\x81\xfb\0\0\1\0\x72\x22", 15)); /* jb skip (76) */
    assert(!memcmp(code + 42, "\x4d\x8b\x12\x4d\x85\xd2\x74\x0c", 8)); /* je call (62) */
    assert(!memcmp(code + 50, "\x4c\x2b\xd4\x49\x81\xfa\0\0\1\0\x73\x0e", 12)); /* jae skip */
    assert(!memcmp(code + 62, "\xff\x25\0\0\0\0", 6) && !memcmp(code + 76, "\xff\x25\0\0\0\0", 6));
    assert(42 + 0x22 == 76 && 50 + 0x0c == 62 && 62 + 0x0e == 76);
    memcpy(&word, code + 68, 8);
    assert(word == X4P(TP_HOOK_CALL));
    memcpy(&word, code + 82, 8);
    assert(word == X4P(TP_HOOK_AFTER));
}
/* members.h: the running sum over the members of a network. Two PCs hold the same members at other addresses and in
 * another order; one start time a quarter of a second later parts them, and the sum stays apart when they are level. */
typedef struct {
    uint64_t id;
    double start;
    uint64_t other;
    const unsigned char *lane;
    void *behaviour;
} test_tp_member_entry;
_Static_assert(sizeof(test_tp_member_entry) == X4_MASS_TRAFFIC_MEMBER_ENTRY_SIZE, "a member entry");
static uint64_t test_tp_members_zone(void *zone) {
    return zone ? 0x5a5a : 0;
}
static void test_tp_members_list(unsigned char *object, const test_tp_member_entry *first, unsigned count) {
    const void *list[2] = {first, first + count};
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_MEMBERS, list, sizeof(list));
}
static void test_tp_members(void) {
    static __declspec(align(16)) unsigned char pc[2][2][0x400], net[2][0x400], lanes[2][3][0x120];
    static test_tp_member_entry entries[2][3];
    const uint64_t issued = stats.issued;
    char text[256], other[256];
    memset(pc, 0, sizeof(pc));
    memset(net, 0, sizeof(net));
    for (unsigned k = 0; k < 2; k++) {
        for (uint32_t lane = 0; lane < 3; lane++) {
            const uint32_t number = 40 + lane;
            memcpy(lanes[k][lane] + X4_OFF_MASS_TRAFFIC_WAY_PLACE, &number, 4);
            /* the second PC has them the other way round */
            entries[k][k ? 2 - lane : lane] =
                    (test_tp_member_entry){k, 100.0 + lane, k, lanes[k][lane], NULL};
        }
        *(void **)(net[k] + 0x40) = pc[k][0];
        *(void **)(net[k] + 0x48) = pc[k][1];
        *(uint64_t *)(net[k] + 0x368) = 100;
        *(uint64_t *)(net[k] + 0x370) = 1;
        test_tp_members_list(pc[k][1], entries[k], 3); /* the first object has none */
    }
    tp_zone_key_test = test_tp_members_zone;
    uint64_t sum[2], now[2];
#define TEST_TP_MEMBERS(k, ...)                            \
    do {                                                   \
        SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", NULL); \
        tp_members_reset();                                \
        unsigned char *const network = net[k];             \
        __VA_ARGS__;                                       \
        sum[k] = tp_members.sum;                           \
        now[k] = tp_members.now_sum;                       \
    } while (0)
    for (unsigned k = 0; k < 2; k++) {
        TEST_TP_MEMBERS(k, {
            stats.issued = 16;
            tp_members_note(network, test_rc_zone, 0);
            assert(tp_members.seen == 3 && tp_members.now == 3 && tp_members.tick == 16 && !tp_members.bad);
            stats.issued = 17; /* not every step */
            tp_members_note(network, test_rc_zone, 0);
            assert(tp_members.seen == 3 && tp_members.tick == 16);
        });
    }
    assert(sum[0] && sum[0] == sum[1] && now[0] == now[1]);
    /* the second PC: one member starts a quarter of a second later in one step, and is level again in the next */
    for (unsigned k = 0; k < 2; k++) {
        TEST_TP_MEMBERS(k, {
            stats.issued = 16;
            entries[k][1].start += k ? 0.25 : 0.0;
            tp_members_note(network, test_rc_zone, 0);
            entries[k][1].start = 101.0;
            stats.issued = 32;
            tp_members_note(network, test_rc_zone, 0);
            assert(tp_members.seen == 6 && tp_members.now == 3);
        });
    }
    assert(sum[0] != sum[1] && now[0] == now[1]);
    /* another lane, the same times */
    for (unsigned k = 0; k < 2; k++) {
        TEST_TP_MEMBERS(k, {
            const unsigned char *const lane = entries[k][1].lane;
            stats.issued = 16;
            entries[k][1].lane = k ? entries[k][0].lane : lane;
            tp_members_note(network, test_rc_zone, 0);
            entries[k][1].lane = lane;
        });
    }
    assert(sum[0] != sum[1] && now[0] != now[1]);
    /* a join's restart: nothing is counted for a while, then the sum begins anew, as on the joiner */
    TEST_TP_MEMBERS(0, {
        stats.issued = 16;
        tp_members_note(network, test_rc_zone, 0);
        stats.issued = 1008 + TP_MEMBERS_SETTLE - 16;
        tp_members_note(network, test_rc_zone, 1008);
        assert(tp_members.seen == 3 && !tp_members.from);
        stats.issued = 1008 + TP_MEMBERS_SETTLE;
        tp_members_note(network, test_rc_zone, 1008);
        assert(tp_members.seen == 3 && tp_members.from == 1008);
    });
    TEST_TP_MEMBERS(1, tp_members_note(network, test_rc_zone, 1008));
    assert(sum[0] == sum[1]);
    status_row row = status_begin(text, sizeof(text));
    tp_members_status(&row);
    assert(status_end(&row) > 0);
    snprintf(other, sizeof(other), "traffic_members=1008/3/%016llx traffic_members_now=1072/3/%016llx",
             (unsigned long long)sum[1], (unsigned long long)now[1]);
    assert(strstr(text, other) && strstr(text, " traffic_members_bad=0 traffic_members_us="));
    /* a list that is none is counted and left alone, and so is a member without a lane */
    TEST_TP_MEMBERS(0, {
        stats.issued = 16;
        const uintptr_t broken[2] = {(uintptr_t)entries[0], (uintptr_t)entries[0] + 7};
        memcpy(pc[0][1] + X4_OFF_MASS_TRAFFIC_OBJECT_MEMBERS, broken, sizeof(broken));
        tp_members_note(network, test_rc_zone, 0);
        assert(tp_members.bad == 1 && !tp_members.seen && !tp_members.sum);
        test_tp_members_list(pc[0][1], entries[0], 3);
        entries[0][2].lane = NULL;
        tp_members_note(network, test_rc_zone, 0);
        assert(tp_members.bad == 2 && !tp_members.seen && !tp_members.sum);
        entries[0][2].lane = lanes[0][2];
    });
    /* X4MP_TRAFFIC_SUM=0: nothing is read and the row has no such field */
    SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", "0");
    tp_members_reset();
    tp_members_note(net[0], test_rc_zone, 0);
    row = status_begin(text, sizeof(text));
    tp_members_status(&row);
    status_text(&row, "end", "x");
    assert(!tp_members.seen && status_end(&row) > 0 && !strstr(text, "traffic_members"));
    SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", NULL);
    tp_members_reset();
#undef TEST_TP_MEMBERS
    tp_zone_key_test = NULL;
    stats.issued = issued;
}
/* X4's switch-on: the object goes on (or stays off, when a path tree is missing). */
static int test_tp_lanes_fails;
static void test_tp_lanes_on(void *traffic) {
    ((unsigned char *)traffic)[X4_OFF_MASS_TRAFFIC_OBJECT_ON] = !test_tp_lanes_fails;
}
static void test_tp_lanes(void) {
    static __declspec(align(16)) unsigned char object[2][0x400], lanes[2][3][0x120];
    static const unsigned char *list[2][3];
    const uint64_t issued = stats.issued;
    char text[256], other[256];
    memset(object, 0, sizeof(object));
    for (unsigned k = 0; k < 2; k++) {
        for (uint32_t lane = 0; lane < 3; lane++) {
            const float ends[8] = {1.0f + (float)lane, 2, 3, (float)k, 4, 5, 6, (float)k}; /* the 4th: none */
            const uint32_t speed = 15 + lane;
            /* behind the lane: something else on each PC */
            memset(lanes[k][lane] + X4_MASS_TRAFFIC_LANE_SIZE, (int)(k + 1), 0x120 - X4_MASS_TRAFFIC_LANE_SIZE);
            memcpy(lanes[k][lane] + X4_OFF_MASS_TRAFFIC_LANE_START, ends, sizeof(ends));
            memcpy(lanes[k][lane] + X4_OFF_MASS_TRAFFIC_LANE_SPEED, &speed, 4);
            list[k][lane] = lanes[k][lane];
        }
        const void *range[2] = {list[k], list[k] + 3};
        memcpy(object[k] + X4_OFF_MASS_TRAFFIC_OBJECT_LANES, range, sizeof(range));
    }
    uint64_t sum[2], order[2];
    rc_activate_native = test_tp_lanes_on;
#define TEST_TP_LANES(k)                                       \
    do {                                                       \
        SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", NULL);     \
        tp_members_reset();                                    \
        tp_lanes_reset();                                      \
        object[k][X4_OFF_MASS_TRAFFIC_OBJECT_ON] = 0;          \
        rc_activate_pass(object[k]);                           \
        assert(tp_lanes.builds == 1 && tp_lanes.lanes == 3);   \
        assert(tp_lanes.tick == stats.issued && !tp_lanes.bad); \
        sum[k] = tp_lanes.sum;                                 \
        order[k] = tp_lanes.order;                             \
    } while (0)
    stats.issued = 40;
    TEST_TP_LANES(0);
    TEST_TP_LANES(1);
    assert(sum[0] && sum[0] == sum[1] && order[0] == order[1]);
    /* an object that is on already, and one that stays off, lay nothing */
    rc_activate_pass(object[1]);
    object[1][X4_OFF_MASS_TRAFFIC_OBJECT_ON] = 0;
    test_tp_lanes_fails = 1;
    rc_activate_update_a(object[1]);
    test_tp_lanes_fails = 0;
    assert(tp_lanes.builds == 1);
    /* the same lanes in another order: only the second sum */
    list[1][0] = lanes[1][2];
    list[1][2] = lanes[1][0];
    TEST_TP_LANES(1);
    assert(sum[0] == sum[1] && order[0] != order[1]);
    list[1][0] = lanes[1][0];
    list[1][2] = lanes[1][2];
    /* one lane ends elsewhere, by the smallest step a float knows */
    lanes[1][1][X4_OFF_MASS_TRAFFIC_LANE_END] ^= 1;
    TEST_TP_LANES(1);
    assert(sum[0] != sum[1]);
    /* or has another speed */
    lanes[1][1][X4_OFF_MASS_TRAFFIC_LANE_END] ^= 1;
    lanes[1][1][X4_OFF_MASS_TRAFFIC_LANE_SPEED] ^= 1;
    TEST_TP_LANES(1);
    assert(sum[0] != sum[1]);
    status_row row = status_begin(text, sizeof(text));
    tp_lanes_status(&row);
    assert(status_end(&row) > 0);
    snprintf(other, sizeof(other),
             "traffic_lanes=1/3/%016llx/%016llx traffic_lanes_last=40/3 traffic_lanes_bad=0 "
             "traffic_lanes_at=40:0000000000000000:3:0",
             (unsigned long long)sum[1], (unsigned long long)order[1]);
    assert(strstr(text, other));
    /* a list that is none, and a lane that is none: counted, nothing half added */
    list[1][1] = NULL;
    object[1][X4_OFF_MASS_TRAFFIC_OBJECT_ON] = 0;
    rc_activate_pass(object[1]);
    list[1][1] = lanes[1][1];
    assert(tp_lanes.bad == 1 && tp_lanes.builds == 1 && tp_lanes.sum == sum[1]);
    const void *const broken[2] = {list[1] + 3, list[1]};
    memcpy(object[1] + X4_OFF_MASS_TRAFFIC_OBJECT_LANES, broken, sizeof(broken));
    object[1][X4_OFF_MASS_TRAFFIC_OBJECT_ON] = 0;
    rc_activate_pass(object[1]);
    assert(tp_lanes.bad == 2 && tp_lanes.builds == 1);
    /* X4MP_TRAFFIC_SUM=0: nothing is read and the row has no such field */
    SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", "0");
    tp_members_reset();
    tp_lanes_reset();
    object[0][X4_OFF_MASS_TRAFFIC_OBJECT_ON] = 0;
    rc_activate_pass(object[0]);
    row = status_begin(text, sizeof(text));
    tp_lanes_status(&row);
    status_text(&row, "end", "x");
    assert(!tp_lanes.builds && status_end(&row) > 0 && !strstr(text, "traffic_lanes"));
    SetEnvironmentVariableA("X4MP_TRAFFIC_SUM", NULL);
    tp_members_reset();
    tp_lanes_reset();
#undef TEST_TP_LANES
    rc_activate_native = NULL;
    stats.issued = issued;
}
