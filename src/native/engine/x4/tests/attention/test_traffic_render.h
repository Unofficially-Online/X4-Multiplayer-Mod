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
    assert(x4_traffic_start_bytes(code + 0x80, &tp_render_state.only, code + 0x20, code + 0x40) == 66);
    assert(x4_traffic_end_bytes(code + 0x100, &tp_render_state.only, &tp_render_state.kept, code + 0x60) == 77);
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
static DWORD WINAPI test_tp_meet_render(void *unused) {
    (void)unused;
    tp_render(test_tp_meeting.network, test_rc_zone, NULL);
    return 0;
}
static void test_tp_meet(unsigned char *network, unsigned char *object) {
    const LONG64 zones = tp_zones, calls = tp_calls, renders = tp_render_state.calls,
                 held = tp_render_state.held, stubs = rc_stub_calls[TP_RENDER_CALL],
                 checks = rc_stub_calls[TQ_CHECK_CALL];
    const DWORD only = tp_render_state.only;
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
        tp_render_state.kept = tp_render_state.met = 0;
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
    }
    /* No pass in 'view' (only 0): both stubs are X4's own code. */
    double time = 5.0, seen = 0;
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &time, 8);
    tp_render_state.only = 0;
    test_tp_walk(7.0, object, &seen);
    memcpy(&time, object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, 8);
    assert(seen == 5.0 && time == 7.0 && tp_render_state.kept == 1);
    CloseHandle(test_tp_meeting.in);
    CloseHandle(test_tp_meeting.out);
    VirtualFree((void *)test_tp_walk, 0, MEM_RELEASE);
    tp_traffic_native = native;
    tp_zones = zones;
    tp_calls = calls;
    tp_render_state.calls = renders;
    tp_render_state.held = held;
    tp_render_state.kept = tp_render_state.met = 0;
    tp_render_state.only = only;
    tp_still = still;
    rc_stub_calls[TP_RENDER_CALL] = stubs;
    rc_stub_calls[TQ_CHECK_CALL] = checks;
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
    assert(tp_hook_stub_bytes(code) == 88 && !memcmp(code, "\x41\x0f\x28\xd4\x48\x8b\xd6\x49\xbb", 9));
    memcpy(&word, code + 9, 8);
    assert(word == &tp_render_state.skip);
    assert(code[17] == 0x49 && code[18] == 0xba);
    memcpy(&word, code + 19, 8);
    assert(word == &tp_render_state.only);
    assert(!memcmp(code + 27, "\x45\x8b\x1b\x45\x8b\x12\x65\x44\x3b\x1c\x25\x48\0\0\0\x74\x1e",
                   17)); /* je skip (74) */
    assert(!memcmp(code + 44, "\x45\x85\xd2\x74\x0b\x65\x44\x3b\x14\x25\x48\0\0\0\x75\x0e",
                   16)); /* je call (60), jne skip */
    assert(!memcmp(code + 60, "\xff\x25\0\0\0\0", 6) && !memcmp(code + 74, "\xff\x25\0\0\0\0", 6));
    assert(44 + 0x1e == 74 && 49 + 0x0b == 60 && 60 + 0x0e == 74);
    memcpy(&word, code + 66, 8);
    assert(word == X4P(TP_HOOK_CALL));
    memcpy(&word, code + 80, 8);
    assert(word == X4P(TP_HOOK_AFTER));
}
