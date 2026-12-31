/* UI replay (presentation/ui/replay/ui_replay.h) on stubs and on a private executable region: arming and its refusals, capture
 * in and outside the local phases, the queue and its budget, the section's validation, the delay rule, travel for
 * slot k through the adapter (availability, the last ship's ID, start and stop) and for slot 1 through X4's
 * functions, the soft target's two blocks with the stale, mismatch and hint rules, the order hooks and guards, the
 * Lua-run list, the receipt being equal on two clients, every stride executed for real, the restore, and the
 * stop reason. The image test checks every pinned function, the prefixes and the vtable slots relied on. */
typedef struct {
    char what;
    void *a;
    uint64_t b, c;
    unsigned char scope;
} test_uirep_call;
static test_uirep_call test_uirep_calls[128];
static unsigned test_uirep_call_count;
static int test_uirep_available, test_uirep_drive_on, test_uirep_enter_ok = 1, test_uirep_leave_ok = 1,
                                                      test_uirep_fault, test_uirep_events_back;
static unsigned char test_uirep_drive[0x400];
static uint64_t test_uirep_portable_salt;
/* uirep_post_ship in the tests: the ship each slot's player holds a post on (NULL: none, on foot or in its suit). */
static unsigned char *test_uirep_post[PILOT_SLOTS + 1];
static unsigned char *test_uirep_post_ship(unsigned k) {
    return k <= PILOT_SLOTS ? test_uirep_post[k] : NULL;
}
static __attribute__((aligned(16))) unsigned char test_uirep_player[0x7000], test_uirep_ship[0x400],
        test_uirep_target[X4_OFF_CONTROLLABLE_ORDERS + 0x20], test_uirep_element[0x100];
static unsigned char test_uirep_offset_seen[UIREP_OFFSET];
static void test_uirep_log(char what, void *a, uint64_t b, uint64_t c) {
    assert(test_uirep_call_count < 128);
    test_uirep_calls[test_uirep_call_count++] =
            (test_uirep_call){what, a, b, c, (unsigned char)pstk_scope_slot};
}
static unsigned test_uirep_count(char what) {
    unsigned n = 0;
    for (unsigned i = 0; i < test_uirep_call_count; i++) {
        n += test_uirep_calls[i].what == what;
    }
    return n;
}
static void test_uirep_ui(void *self) {
    test_uirep_log('U', self, (uint64_t)uirep_ui_depth, 0);
}
static void test_uirep_start(void *a, int activity, unsigned char flag) {
    test_uirep_log('S', a, (uint64_t)activity, flag);
}
static void test_uirep_stop(void *a, int activity, unsigned char flag) {
    test_uirep_log('E', a, (uint64_t)activity, flag);
}
static void test_uirep_set_activity(void *player, int activity) {
    if (test_uirep_fault) {
        volatile int *nothing = NULL;
        *nothing = 1;
    }
    test_uirep_log('A', player, (uint64_t)activity, 0);
    /* As X4's: the teardown's events reach U::Player while the activity still reads the old one, its answer lands here. */
    if (test_uirep_events_back) {
        int old = 0;
        memcpy(&old, (unsigned char *)player + UIREP_PLAYER_ACTIVITY, 4);
        uirep_activity_stop(NULL, old, 1);
        uirep_activity_start(NULL, activity, 0);
    }
    memcpy((unsigned char *)player + UIREP_PLAYER_ACTIVITY, &activity, 4);
}
static unsigned char test_uirep_can_travel(void *ship) {
    assert(ship == test_uirep_ship);
    return (unsigned char)test_uirep_available;
}
static void **test_uirep_drive_of(void *ship, void **out) {
    assert(ship == test_uirep_ship);
    *out = test_uirep_drive;
    test_uirep_drive[UIREP_DRIVE_ACTIVE] = (unsigned char)test_uirep_drive_on;
    return out;
}
static void test_uirep_target_set(void *association, const void *offset, unsigned char flag) {
    test_uirep_log('T', association, flag, 0);
    memcpy(test_uirep_offset_seen, offset, UIREP_OFFSET);
    uirep_set_hint(0xdead);
}
static void test_uirep_target_clear(void *association) {
    test_uirep_log('C', association, 0, 0);
    uirep_set_hint(0xbeef);
}
/* AutopilotStart's place (4 Dec): a temporary zone (0x7a02, no portable ID) in a sector (0x7a03), the same rotated (0x7a04),
 * a zone in no known sector (0x7a05), a component without a runtime ID (test_uirep_noid). */
static __attribute__((aligned(16))) unsigned char test_uirep_zone[0x100], test_uirep_sector[0x100],
        test_uirep_rotated[0x100], test_uirep_lost[0x100], test_uirep_noid[0x100], test_uirep_macro[0x40];
static void *test_uirep_find(void *map, uint64_t id, unsigned flags) {
    assert(flags == 4 && map == (void *)test_uirep_drive);
    if (id == 0x7001) {
        return test_uirep_target;
    }
    if (id == 0x7a02) {
        return test_uirep_zone;
    }
    if (id == 0x7a03) {
        return test_uirep_sector;
    }
    if (id == 0x7a04) {
        return test_uirep_rotated;
    }
    if (id == 0x7a05) {
        return test_uirep_lost;
    }
    return NULL;
}
static const char *test_uirep_class_of(uint64_t id) {
    return id == 0x7a03 ? "sector" : id >= 0x7a02 && id <= 0x7a05 ? "zone" : "ship";
}
static uint64_t test_uirep_context(uint64_t id, const char *klass, unsigned char self) {
    assert(!strcmp(klass, "sector") && !self);
    return id == 0x7a02 || id == 0x7a04 ? 0x7a03 : 0;
}
static uirep_posrot test_uirep_position(uint64_t id, uint64_t space) {
    assert(space == 0x7a03); /* the target's place in its sector's frame */
    uirep_posrot at = {100.0f, 200.0f, 300.0f, 0, 0, 0};
    if (id == 0x7a04) {
        at.yaw = 0.5f;
    }
    return at;
}
static unsigned char test_uirep_p1[0x7000], *test_uirep_universe;
static int test_uirep_enter(unsigned k) {
    test_uirep_log('{', NULL, k, 0);
    if (!test_uirep_enter_ok) {
        return 0;
    }
    if (test_uirep_universe) {
        void *p = pslots[k].player;
        memcpy(test_uirep_universe + VPS_SINGLETON, &p, 8);
    }
    pstk_scope_slot = k;
    return 1;
}
static int test_uirep_leave(unsigned k) {
    if (test_uirep_universe) {
        void *p = test_uirep_p1;
        memcpy(test_uirep_universe + VPS_SINGLETON, &p, 8);
    }
    pstk_scope_slot = 0;
    test_uirep_log('}', NULL, k, 0);
    return test_uirep_leave_ok;
}
static uint64_t test_uirep_portable(uint64_t runtime) {
    return runtime == 0x7001 ? 0x123456 ^ test_uirep_portable_salt : runtime == 0x7a03 ? 0x654321 : 0;
}
static uint64_t test_uirep_forward(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,
                                   uint64_t g, uint64_t h) {
    test_uirep_log('F', (void *)(uintptr_t)a, b, c);
    assert(d == 4 && e == 5 && f == 6);
    (void)g;
    (void)h;
    return 77;
}
/* The generic calls: what reaches the trampoline, with the singleton of the moment. */
static uint64_t test_uirep_call_args[UIREP_ARGS];
/* The queue editor: the queue's length and X4's answer. */
static uint32_t test_uirep_orders;
static uint64_t test_uirep_queue_answer;
static int test_uirep_queue_strings;
/* The names of the orders of a ship by their places, from 1 on; 0 ends them (uirep_order_fn). */
static uint64_t test_uirep_order_names[8];
static uint64_t test_uirep_order_name(uint64_t ctl, uint32_t place) {
    (void)ctl;
    return place && place < 8 ? test_uirep_order_names[place - 1] : 0;
}
static uint32_t test_uirep_order_place(uint64_t ctl, uint64_t name, uint32_t place) {
    (void)ctl;
    (void)place;
    for (uint32_t i = 0; i < 8; i++) {
        if (test_uirep_order_names[i] == name) {
            return i + 1;
        }
    }
    return 0;
}
static char test_uirep_queue_string[UIREP_STRING_MAX + 1];
static uint32_t test_uirep_num_orders(uint64_t ctl) {
    assert(ctl == 0x7001);
    return test_uirep_orders;
}
static uint64_t test_uirep_queue_fwd(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,
                                     uint64_t g, uint64_t h) {
    uint64_t v[UIREP_ARGS] = {a, b, c, d, e, f, g, h};
    memcpy(test_uirep_call_args, v, sizeof(v));
    if (test_uirep_queue_strings) {
        snprintf(test_uirep_queue_string, sizeof(test_uirep_queue_string), "%s", (const char *)(uintptr_t)b);
    }
    test_uirep_log('Q', (void *)(uintptr_t)a, b, c);
    return test_uirep_queue_answer;
}
static unsigned char test_uirep_call_vector[16];
static char test_uirep_call_string[UIREP_STRING_MAX + 1];
static uint64_t test_uirep_call_fwd(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,
                                    uint64_t g, uint64_t h) {
    uint64_t v[UIREP_ARGS] = {a, b, c, d, e, f, g, h};
    memcpy(test_uirep_call_args, v, sizeof(v));
    test_uirep_log('K', pnat_player(), a, g);
    return 55 + (g & 0xff) + (e & 0xff) * 2;
}
static uint64_t test_uirep_call_vec_fwd(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                        uint64_t f, uint64_t g, uint64_t h) {
    if (c) {
        memcpy(test_uirep_call_vector, (const void *)(uintptr_t)c, 16);
    }
    return test_uirep_call_fwd(a, b, c, d, e, f, g, h);
}
static uint64_t test_uirep_call_str_fwd(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                        uint64_t f, uint64_t g, uint64_t h) {
    if (b) {
        snprintf(test_uirep_call_string, sizeof(test_uirep_call_string), "%s", (const char *)(uintptr_t)b);
    }
    return test_uirep_call_fwd(a, b, c, d, e, f, g, h);
}
/* The soft target's route outside the local phases: the image return addresses above 0xaecb60, as the walk would find them. */
static uint32_t test_uirep_route[UIREP_ROUTE_DEPTH];
static unsigned test_uirep_route_count, test_uirep_route_site;
static unsigned test_uirep_route_of(unsigned site, uint32_t *frames, unsigned capacity) {
    unsigned n = test_uirep_route_count < capacity ? test_uirep_route_count : capacity;
    test_uirep_route_site = site;
    memcpy(frames, test_uirep_route, n * sizeof(*frames));
    return n;
}
static void test_uirep_route_set(unsigned n, const uint32_t *frames) {
    assert(n <= UIREP_ROUTE_DEPTH);
    test_uirep_route_count = n;
    memcpy(test_uirep_route, frames, n * sizeof(*frames));
    uirep_route_override = test_uirep_route_of;
}
static DWORD WINAPI test_uirep_off_thread(LPVOID unused) {
    (void)unused;
    uirep_target_clear_stub(test_uirep_target);
    return 0;
}
static void test_uirep_reset(void) {
    uirep_target_ui = uirep_target_ui_refused = uirep_target_md = uirep_route_faults = 0;
    uirep_route_last_count = 0;
    uirep_route_override = NULL;
    uirep_route_reached = 0;
    test_uirep_call_count = 0;
    test_uirep_available = 1;
    test_uirep_drive_on = 0;
    test_uirep_enter_ok = test_uirep_leave_ok = 1;
    test_uirep_portable_salt = 0;
    uirep_armed = 0;
    uirep_families = 0;
    uirep_failed = 0;
    uirep_stopped = 0;
    uirep_installed = 0;
    uirep_restored = 1;
    uirep_why = "-";
    uirep_stage_name = "off";
    uirep_queue_head = uirep_queue_count = 0;
    uirep_refusal_head = uirep_refusal_tail = 0;
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_frame_tick = uirep_results_tick = uirep_frame_hash = uirep_results_hash = 0;
    uirep_frame_events = 0;
    uirep_ui_depth = 0;
    uirep_dispatch_depth = 0;
    uirep_replaying = 0;
    memset(test_uirep_player, 0, sizeof(test_uirep_player));
    memset(test_uirep_ship, 0, sizeof(test_uirep_ship));
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pstk_scope_slot = 0;
    uirep_captured = uirep_refused = uirep_taken = uirep_staged_count = uirep_applied_native =
            uirep_applied_lua = uirep_stale = uirep_passed = 0;
    uirep_scope_start = uirep_scope_stop = uirep_scope_refused = uirep_scope_nested = uirep_unavailable =
            uirep_guard_refused = uirep_target_passed = uirep_lua_errors = uirep_waits = uirep_travel_left =
                    0;
}
/* A stride reached as its patch reaches it: inside X4's frame (rsp 16-aligned, shadow space there), by a jump. */
extern void test_uirep_site_back(void);
__attribute__((naked)) static void test_uirep_run_site(__attribute__((unused)) void *stride,
                                                       __attribute__((unused)) void *rbx_value,
                                                       __attribute__((unused)) void *r13_value,
                                                       __attribute__((unused)) void *rax_value) {
    __asm__ volatile(
            "pushq %rbx\n\tpushq %r13\n\tsubq $0x28, %rsp\n\tmovq %rdx, %rbx\n\tmovq %r8, %r13\n\tmovq %r9, %rax\n\tjmpq *%rcx\n\t"
            ".globl test_uirep_site_back\n\ttest_uirep_site_back:\n\tmovq %rbx, test_uirep_rbx_after(%rip)\n\tmovq %r13, test_uirep_r13_after(%rip)\n\t"
            "addq $0x28, %rsp\n\tpopq %r13\n\tpopq %rbx\n\tretq\n\t");
}
__attribute__((used)) static void *test_uirep_rbx_after, *test_uirep_r13_after;
static void test_ui_replay_section(void) {
    /* Sections as the wire carries them. */
    unsigned char s[64] = {UIREP_VERSION, 0x64, 0, 1, UIREP_OP_ACTIVITY_START, 2, 1, 0};
    uint16_t c = 0;
    const char *why = "";
    assert(uirep_section_ok(2, s, 8, &c, &why) && c == 0x64);
    assert(!uirep_section_ok(2, s, 7, &c, &why) && !strcmp(why, "ui_section")); /* truncated */
    assert(!uirep_section_ok(2, s, 9, &c, &why) && !strcmp(why, "ui_section")); /* trailing */
    s[0] = 2;
    assert(!uirep_section_ok(2, s, 8, &c, &why));
    s[0] = UIREP_VERSION;
    s[3] = 0;
    assert(!uirep_section_ok(2, s, 8, &c, &why));
    s[3] = 1;
    s[4] = 9;
    assert(!uirep_section_ok(2, s, 8, &c, &why) && !strcmp(why, "ui_op"));
    s[4] = UIREP_OP_ACTIVITY_START;
    s[6] = 4;
    assert(!uirep_section_ok(2, s, 8, &c, &why) && !strcmp(why, "ui_activity")); /* SETA on slot 2 */
    assert(!uirep_section_ok(1, s, 8, &c, &why) &&
           !strcmp(why, "ui_activity")); /* slot 1 too: no SETA in a session */
    s[4] = UIREP_OP_ACTIVITY_STOP;
    assert(uirep_section_ok(1, s, 8, &c, &why));
    s[4] = UIREP_OP_ACTIVITY_START; /* its stop passes */
    s[6] = 1;
    s[7] = 2;
    assert(!uirep_section_ok(2, s, 8, &c, &why) && !strcmp(why, "ui_activity"));
    s[7] = 0;
    {
        unsigned f = uirep_families;
        uirep_families = UIREP_FAMILY_ORDERS;
        assert(!uirep_section_ok(2, s, 8, &c, &why));
        uirep_families = f;
    }
    unsigned char t[UIREP_HEAD + 2 + UIREP_REF] = {UIREP_VERSION, 1, 0, 1, UIREP_OP_TARGET_CLEAR, UIREP_REF};
    assert(uirep_section_ok(2, t, sizeof(t), &c, &why));
    t[5] = UIREP_REF - 1;
    assert(!uirep_section_ok(2, t, sizeof(t) - 1, &c, &why) && !strcmp(why, "ui_target"));
    assert(!uirep_section_ok(2, s, UIREP_SECTION_MAX + 1, &c, &why));
}
#ifdef X4MP_RUST_UI_REPLAY
/* The map cap's release rule. A repeat in a layout burst runs, and a skip does not reset the clock. */
extern int x4uicap_skip_due(uint64_t now, uint64_t last, uint64_t interval);
extern int x4step_cap_due(uint64_t tick, uint64_t full, uint64_t now, uint64_t at, uint32_t hz);
static void test_uirep_ui_half(void) {
    assert(x4step_cap_due(2, 1, 33333, 1, 30) && !x4step_cap_due(2, 1, 33334, 1, 30));
    assert(!x4step_cap_due(3, 1, 2, 1, 30) && !x4step_cap_due(2, 1, 1, 2, 30));
    assert(!x4step_cap_due(1, 0, 10, 1, 30) && !x4step_cap_due(2, 1, 2, 1, 0));
    static const uint64_t edges[] = {0, 1, 999, 1000, 1001, 49999, 50000, 50001, UINT64_MAX};
    uint32_t seed = 9143;
    for (unsigned i = 0; i < 4096; ++i) {
        seed = seed * 1664525u + 1013904223u;
        const uint64_t t = i < 9 ? edges[i] : (seed >> 8) % 100000u;
        const uint64_t now = t + 1;
        const uint64_t last = i < 9 ? 1 : (seed & 16u) ? (uint64_t)(seed & 8191u) : 0;
        const uint64_t interval = i < 9 ? 50000u : (seed & 1) ? 1000000u / (1u + seed % 120u) : 0;
        const int old = last && now >= last && interval && now - last >= 1000 && now - last < interval;
        assert(x4uicap_skip_due(now, last, interval) == old);
        const uint32_t hz = seed % 124u;
        const uint64_t prior = (seed >> 4) % 4u;
        const int due = prior == 1 && hz && hz <= 120 && last && now >= last && now - last < 1000000u / hz;
        assert(x4step_cap_due(2, prior, now, last, hz) == due);
    }
}

/* Exercise the mounted Move wrapper and its real frame/probe state. Stack samples here are synthetic.
 * A truncated walk and a probe inside Move deliberately disagree. Shadow must still use the old key. */
typedef struct {
    int shadow, has_lua;
} test_uirep_scope_fixture;

static test_uirep_scope_fixture *test_uirep_scope_state(void) {
    static test_uirep_scope_fixture state;
    return &state;
}

#ifdef X4MP_RUST_UI_LAZY
static int test_uirep_lua_stack(uint32_t *chain, int *display) {
    *display = 0;
    memset(chain, 0, UL_CHAIN * sizeof(*chain));
    return test_uirep_scope_state()->has_lua;
}
#endif

/* A first window where the keys agree. Include both values of the probe mark, and keep the
 * diagnostics for synthetic lazy refreshes separate from test_ui_lazy's own counts and ring. */
static void test_uirep_matching_keys(void) {
#ifdef X4MP_RUST_UI_LAZY
    const uint32_t active = stats.active;
    const int phase = boot_phase, mode = ul_mode;
    int (*walk)(uint32_t *, int *) = ul_from_lua_fn;
    ul_row_t *ring = ul_ring;
    static ul_caller_t callers[UL_CALLERS];
    memcpy(callers, ul_callers, sizeof(callers));
    const uint64_t sim = ul_sim[UL_TRADE], lua = ul_lua[UL_TRADE], full = ul_callers_full;
    const uint64_t blocked = ul_blocked, unmapped = ul_unmapped;
    stats.active = 1;
    boot_phase = 3;
    ul_mode = UL_BLOCK;
    ul_from_lua_fn = test_uirep_lua_stack;
    ul_ring = NULL;
#endif
    uint32_t seed = 4721;
    for (unsigned i = 0; i < 64; ++i) {
        seed = seed * 1664525u + 1013904223u;
        const int probe = i < 2 ? (int)i : (int)(seed >> 31);
        InterlockedExchange(&rid_probe_frame, probe);
        if (!probe) {
            assert(uirep_local_phase());
        }
#ifdef X4MP_RUST_RUNTIME_IDS
        const uint32_t frames[] = {X4_I_COM_ICOM_MESSAGE_ASSIGN_RETURN, X4_RVA_UI_CONTROLLER_MOVE + 48};
        assert(rid_site_route(frames, 2, probe) == (probe ? RID_ROUTE_VIEW : RID_ROUTE_UI));
#endif
#ifdef X4MP_RUST_VIEW_POINTS
        assert(view_ui_scope() == (probe ? VIEW_UI_NONE : VIEW_UI_SLOT6));
#endif
#ifdef X4MP_RUST_UI_LAZY
        test_uirep_scope_state()->has_lua = !probe;
        assert(ul_ui_query(UL_TRADE, NULL, 0, 0) == !probe);
#endif
    }
    InterlockedExchange(&rid_probe_frame, 0);
    char text[2048];
    assert(uirep_status(text, sizeof(text)) > 0 && strstr(text, " ui_diff=0/0/0/0 ") && strstr(text, " cine_view=0/0 ") &&
           strstr(text, " ui_mismatch=0 "));
#ifdef X4MP_RUST_UI_LAZY
    /* A truncated Lua walk inside Move. Only the re-keyed mode should skip this refresh. */
    test_uirep_scope_state()->has_lua = 0;
    assert(ul_ui_query(UL_TRADE, NULL, 0, 0) == !test_uirep_scope_state()->shadow);
    stats.active = active;
    boot_phase = phase;
    ul_mode = mode;
    ul_from_lua_fn = walk;
    ul_ring = ring;
    memcpy(ul_callers, callers, sizeof(callers));
    ul_sim[UL_TRADE] = sim;
    ul_lua[UL_TRADE] = lua;
    ul_callers_full = full;
    ul_blocked = blocked;
    ul_unmapped = unmapped;
#endif
}
static void test_uirep_scope_move(__typeof__(test_uirep_calls[0].a) object) {
    if (object) {
        assert(uirep_ui_depth == 1);
        uirep_ui_move(NULL);
        assert(uirep_ui_depth == 1);
    } else {
        assert(uirep_ui_depth == 2);
        test_uirep_matching_keys();
    }
    uint32_t seed = 835601835u;
    for (unsigned i = 0; i < 128; ++i) {
        seed = seed * 1664525u + 1013904223u;
        const unsigned bits = i < 8 ? i : seed >> 24;
        const int probe = (bits & 1) != 0;
        InterlockedExchange(&rid_probe_frame, probe);
        assert(uirep_local_phase() == (test_uirep_scope_state()->shadow || !probe));
#ifdef X4MP_RUST_RUNTIME_IDS
        const int visible = (bits & 2) != 0;
        const int constructor = (bits & 4) != 0;
        const uint32_t frames[] = {constructor ? X4_UI_ELEMENT_CONSTRUCT_POSITIONAL_RETURN
                                               : X4_I_COM_ICOM_MESSAGE_ASSIGN_RETURN,
                                   X4_RVA_UI_CONTROLLER_MOVE + 48};
        const unsigned old = constructor || (visible && !probe) ? RID_ROUTE_UI : RID_ROUTE_VIEW;
        const unsigned scoped = constructor || !probe ? RID_ROUTE_UI : RID_ROUTE_VIEW;
        assert(rid_site_route(frames, 1u + (unsigned)visible, probe) ==
               (test_uirep_scope_state()->shadow ? old : scoped));
#endif
    }
    InterlockedExchange(&rid_probe_frame, 0);
    assert(uirep_local_phase());
}

/* Two synthetic installs in test_ui_replay. The environment is sampled at install only. */
static void test_uirep_scope_run(void) {
    __typeof__(uirep_fn.ui_move) saved = uirep_fn.ui_move;
    const LONG probe = InterlockedExchange(&rid_probe_frame, 0);
    assert(!uirep_local_phase());
    uirep_fn.ui_move = test_uirep_scope_move;
    uirep_ui_move(test_uirep_player);
    uirep_fn.ui_move = saved;
    assert(!uirep_ui_depth && !uirep_local_phase());
    InterlockedExchange(&rid_probe_frame, probe);
    char text[2048];
    assert(uirep_status(text, sizeof(text)) > 0);
    assert(strstr(text, test_uirep_scope_state()->shadow ? " ui_scope=shadow " : " ui_scope=scope "));
    assert(strstr(text, " ui_moves=2 ") && strstr(text, " ui_probe=") && !strstr(text, " ui_probe=0 "));
    assert(strstr(text, " ui_mismatch=") &&
           (!!strstr(text, " ui_mismatch=0") == !test_uirep_scope_state()->shadow));
    if (test_uirep_scope_state()->shadow) {
        assert(strstr(text, " handoff=1 ") && strstr(text, " handoff_failed=0 "));
    } else {
        assert(!strstr(text, " handoff="));
    }
}
#endif

/* The step driver and the UI cap on the live hook (uirep_ui_move): the probe's step runs exactly once a step, at the
 * end of the Move or in the place of a Move the cap leaves out. Without the hook's calls no window opens and no Move is
 * ever left out. Lua's functions are stand-ins; the fake Move is X4's with the probe's onUpdate in it. */
#ifdef X4_RUST_BRIDGE
extern int x4step_lua_step_driver(lua_State *L);
extern uint64_t x4step_count(int which);
extern void x4step_move_reset(void);
static uint64_t test_step_state[16], test_step_mark;
static int test_step_moves, test_step_steps, test_step_deferred, test_step_cap;
static double test_step_number(__attribute__((unused)) lua_State *L, int at) {
    return at == 1 ? 2 : at == 3 ? test_step_cap : 0;
}
static void test_step_push(__attribute__((unused)) lua_State *L, double value) {
    test_step_deferred = value != 0;
}
static int test_step_type(__attribute__((unused)) lua_State *L, __attribute__((unused)) int at) {
    return 6; /* a function */
}
static int test_step_gettop(__attribute__((unused)) lua_State *L) {
    return 0;
}
static void test_step_index(__attribute__((unused)) lua_State *L, __attribute__((unused)) int at) {
}
static void test_step_field(__attribute__((unused)) lua_State *L, __attribute__((unused)) int at,
                            __attribute__((unused)) const char *key) {
}
static int test_step_pcall(__attribute__((unused)) lua_State *L, __attribute__((unused)) int arguments,
                           __attribute__((unused)) int results, __attribute__((unused)) int handler) {
    assert(uirep_ui_depth == 1); /* still the UI's local phase */
    test_step_steps++;
    return 0;
}
static void *test_step_userdata(__attribute__((unused)) lua_State *L, size_t size) {
    assert(size == sizeof(test_step_mark));
    return &test_step_mark;
}
static void test_step_table(__attribute__((unused)) lua_State *L, __attribute__((unused)) int array,
                            __attribute__((unused)) int records) {
}
static void test_step_closure(__attribute__((unused)) lua_State *L,
                              __attribute__((unused)) int (*function)(lua_State *),
                              __attribute__((unused)) int values) {
}
static int test_step_metatable(__attribute__((unused)) lua_State *L, __attribute__((unused)) int at) {
    return 1;
}
static int test_step_cpcall(lua_State *L, int (*function)(lua_State *), __attribute__((unused)) void *data) {
    return function(L);
}
static void test_step_move(__attribute__((unused)) void *object) {
    test_step_moves++;
    test_step_deferred = 0;
    x4step_lua_step_driver((lua_State *)test_step_state);
    test_step_steps += !test_step_deferred; /* not taken over: onUpdate goes on with the step itself */
}
static void test_uirep_step_driver(void) {
    const __typeof__(pcol_lua) old_pcol = pcol_lua;
    const __typeof__(hbox_lua) old_hbox = hbox_lua;
    const __typeof__(p_lua_tonumber) old_number = p_lua_tonumber;
    const __typeof__(p_lua_pushnumber) old_push = p_lua_pushnumber;
    const __typeof__(uirep_fn.ui_move) old_move = uirep_fn.ui_move;
    const uint64_t old_issued = stats.issued;
    const __typeof__(stats.active) old_active = stats.active;
    const int old_held = uirh_patched, old_phase = boot_phase;
    pcol_lua = (__typeof__(pcol_lua)){.gettop = test_step_gettop,
                                      .settop = test_step_index,
                                      .getfield = test_step_field,
                                      .type = test_step_type,
                                      .pushvalue = test_step_index,
                                      .pcall = test_step_pcall};
    hbox_lua = (__typeof__(hbox_lua)){.getupvalue = old_hbox.getupvalue ? old_hbox.getupvalue
                                                                        : (__typeof__(hbox_lua.getupvalue))(void *)test_step_type,
                                      .setfield = test_step_field,
                                      .newuserdata = test_step_userdata,
                                      .createtable = test_step_table,
                                      .pushcclosure = test_step_closure,
                                      .setmetatable = test_step_metatable,
                                      .cpcall = test_step_cpcall};
    p_lua_tonumber = test_step_number;
    p_lua_pushnumber = test_step_push;
    uirep_fn.ui_move = test_step_move;
    stats.active = 1;
    boot_phase = 3;
    uirh_patched = 1;
    x4step_move_reset();
    test_step_moves = test_step_steps = 0;
    test_step_cap = 1; /* one Move a second: every second step of this loop leaves its Move out */
    for (int i = 0; i < 5; i++) {
        stats.issued = 100 + (uint64_t)i;
        uirep_ui_move(NULL);
        assert(test_step_steps == i + 1 && !uirep_ui_depth);
    }
    /* 100: onUpdate asks for the first time; 101: at the Move's end; 102 and 104: without a Move. */
    assert(test_step_moves == 3 && x4step_count(3) == 4 && x4step_count(6) == 2 && x4step_count(7) == 2);
    assert(!x4step_count(2) && !x4step_count(4));
    /* No cap: every Move runs, its step still once and at its end. */
    test_step_cap = 0;
    for (int i = 5; i < 9; i++) {
        stats.issued = 100 + (uint64_t)i;
        uirep_ui_move(NULL);
        assert(test_step_steps == i + 1);
    }
    assert(test_step_moves == 7 && x4step_count(7) == 2 && !x4step_count(2));
    x4step_move_reset();
    assert(!x4step_count(0) && !x4step_count(7));
    pcol_lua = old_pcol;
    hbox_lua = old_hbox;
    p_lua_tonumber = old_number;
    p_lua_pushnumber = old_push;
    uirep_fn.ui_move = old_move;
    stats.issued = old_issued;
    stats.active = old_active;
    uirh_patched = old_held;
    boot_phase = old_phase;
}
#endif
#ifndef X4MP_RUST_UI_REPLAY
/* A section that waits for a shared sector's owner (wait.h). */
static int32_t test_uirep_waits_on;
static uint64_t test_uirep_ready; /* the sections up to this number may run */
static unsigned test_uirep_begun;
static int32_t test_uirep_waits(uint32_t slot) {
    return slot == 2 && test_uirep_waits_on;
}
static uint64_t test_uirep_begin(uint32_t slot, uint64_t tick, const unsigned char *bytes, size_t length) {
    assert(slot == 2 && bytes[0] == UIREP_VERSION && length);
    test_uirep_begun++;
    return tick * 16u + slot;
}
static int32_t test_uirep_take(uint64_t number, uint64_t tick) {
    assert(number / 16u <= tick);
    return number <= test_uirep_ready;
}
/* One section of slot 2 for `tick`, with the one event `op`. */
static void test_uirep_put(uint64_t tick, unsigned char op, unsigned char mark) {
    uirep_staged *e = &uirep_ring[1][tick % UIREP_RING];
    const unsigned char bytes[UIREP_HEAD + 3] = {UIREP_VERSION, 0, 0, 1, op, 1, mark};
    memset(e, 0, sizeof(*e));
    e->tick = tick;
    e->present = 1;
    e->length = sizeof(bytes);
    memcpy(e->bytes, bytes, sizeof(bytes));
}
/* What Lua runs of slot 2 in `tick`: the event's byte, 0: nothing. */
static unsigned test_uirep_lua_mark(uint64_t tick) {
    char out[256] = "";
    unsigned slot = 0, op = 0, mark = 0;
    const int n = uirep_lua_events(tick, out, sizeof(out));
    assert(n >= 0);
    return n && sscanf(out, "%u:%u:%x", &slot, &op, &mark) == 3 && slot == 2 ? mark : 0;
}
static void test_uirep_line(const unsigned char *section, unsigned length) {
    const __typeof__(uirep_wait_fn) saved = uirep_wait_fn;
    const LONG64 applied = uirep_applied_lua;
    const char *why = "";
    uirep_wait_fn = (__typeof__(uirep_wait_fn)){test_uirep_waits, test_uirep_begin, test_uirep_take};
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_line_reset();
    test_uirep_ready = test_uirep_begun = 0;
    /* Nobody waits: the section runs in its own tick. */
    test_uirep_waits_on = 0;
    test_uirep_put(210, UIREP_OP_ORDERS_CLEAR, 0x11);
    assert(uirep_frame(210, &why) && uirep_frame_events == 1 && test_uirep_lua_mark(210) == 0x11 && !test_uirep_begun);
    /* It waits: its tick's receipt is what it was, and it runs in the tick in which it may, in Lua's frame, once. */
    test_uirep_put(211, UIREP_OP_ORDERS_CLEAR, 0x11);
    assert(uirep_frame(211, &why));
    const uint64_t receipt = uirep_frame_hash;
    test_uirep_lua_mark(211);
    test_uirep_waits_on = 1;
    test_uirep_put(212, UIREP_OP_ORDERS_CLEAR, 0x11);
    assert(uirep_frame(212, &why) && uirep_frame_events == 1 && uirep_frame_hash == receipt && test_uirep_begun == 1);
    assert(!test_uirep_lua_mark(212));
    /* What comes behind it waits too, though the slot's sections need not wait any more, and a native one with it. */
    test_uirep_waits_on = 0;
    test_uirep_put(213, UIREP_OP_ORDERS_CLEAR, 0x22);
    assert(uirep_frame(213, &why) && !test_uirep_lua_mark(213) && test_uirep_begun == 2);
    uirep_ring[1][214 % UIREP_RING] = (uirep_staged){.tick = 214, .present = 1, .length = length};
    memcpy(uirep_ring[1][214 % UIREP_RING].bytes, section, length);
    test_uirep_call_count = 0;
    assert(uirep_frame(214, &why) && !test_uirep_call_count && test_uirep_begun == 3);
    test_uirep_lua_mark(214);
    /* All may run: one a tick, in their order, the native one at its tick's head. */
    test_uirep_ready = UINT64_MAX;
    assert(uirep_frame(215, &why) && test_uirep_lua_mark(215) == 0x11);
    assert(uirep_frame(216, &why) && test_uirep_lua_mark(216) == 0x22 && !test_uirep_call_count);
    assert(uirep_frame(217, &why) && test_uirep_call_count && !uirep_line[1].count);
    test_uirep_lua_mark(217);
    /* The line is full: the next section runs at once, and that is counted. */
    const LONG64 full = uirep_line_full;
    test_uirep_ready = 0;
    test_uirep_waits_on = 1;
    for (unsigned i = 0; i <= UIREP_LINE; i++) {
        test_uirep_put(220 + i, UIREP_OP_ORDERS_CLEAR, 0x33);
        assert(uirep_frame(220 + i, &why));
        assert(test_uirep_lua_mark(220 + i) == (i < UIREP_LINE ? 0u : 0x33u));
    }
    assert(uirep_line_full == full + 1 && uirep_line[1].count == UIREP_LINE);
    /* Travel mode and the ship's own settings never wait, a launch does. */
    test_uirep_put(300, UIREP_OP_ACTIVITY_START, 1);
    assert(!uirep_section_acts(&uirep_ring[1][300 % UIREP_RING]));
    test_uirep_put(300, UIREP_OP_CALL, UIREP_H_FASSIST);
    assert(!uirep_section_acts(&uirep_ring[1][300 % UIREP_RING]));
    test_uirep_put(300, UIREP_OP_CALL, UIREP_H_LAUNCH_SATELLITE);
    assert(uirep_section_acts(&uirep_ring[1][300 % UIREP_RING]));
    /* What a PC tells by itself waits only behind what waits already; a mission, a trade that is over do. */
    for (unsigned kind = 0; kind < 0x100u; kind++) {
        const int is_state = kind == 0x45u || kind == 0x46u || kind == 0x48u;
        const int by_itself = is_state || (kind >= 0x40u && kind <= 0x42u);
        test_uirep_put(300, UIREP_OP_MISSION, (unsigned char)kind);
        assert(uirep_section_acts(&uirep_ring[1][300 % UIREP_RING]) == !by_itself);
    }
    uirep_line_reset();
    test_uirep_begun = 0;
    test_uirep_put(301, UIREP_OP_MISSION, 0x48);
    assert(uirep_frame(301, &why) && !test_uirep_begun && !uirep_line[1].count);
    test_uirep_lua_mark(301);
    test_uirep_put(302, UIREP_OP_ORDERS_CLEAR, 0x33);
    assert(uirep_frame(302, &why) && test_uirep_begun == 1);
    test_uirep_put(303, UIREP_OP_MISSION, 0x48);
    assert(uirep_frame(303, &why) && test_uirep_begun == 2 && uirep_line[1].count == 2);
    uirep_wait_fn = saved;
    uirep_applied_lua = applied; /* the tests behind this one count from there */
    uirep_line_reset();
    memset(uirep_ring, 0, sizeof(uirep_ring));
}
#endif
/* In place of x4sown_compares: one PC works out player 1's place, and player 3's target has another number on each. */
static int32_t test_uirep_compares(uint32_t slot, uint64_t *target) {
    if (slot == 3 && *target == 0x9c) {
        *target = 0x5f00;
    }
    return slot != 1;
}
static void test_uirep_compared(void) {
    const char *row = "PUIREP_1:203:0:0:0|1/7a8/0/0.0,0/0,3/9c/1/1.2";
    const int length = (int)strlen(row);
    char out[128];
    assert(!uirep_frame_compared(row, length, out, sizeof(out))); /* without sharing: as it is */
    uirep_compares = test_uirep_compares;
    const int n = uirep_frame_compared(row, length, out, sizeof(out));
    assert(n == (int)strlen(out) && !strcmp(out, "PUIREP_1:203:0:0:0|own,0/0,3/5f00/1/1.2"));
    assert(!uirep_frame_compared(row, length, out, 30) && !uirep_frame_compared(row, 12, out, sizeof(out)));
    uirep_compares = x4sown_compares;
}
/* Two companies as X4 holds them: player 2's in its tree of factions, player 1's at 0x200, the tree's anchor at 0x400. */
static unsigned char test_uirep_companies[0x600];
static unsigned char *test_uirep_owned_by;
static unsigned char *test_uirep_anchor(void) {
    return test_uirep_companies + 0x400;
}
static void *test_uirep_owner(void *object) {
    return object ? test_uirep_owned_by : NULL;
}
static void test_uirep_company(unsigned char *faction, const char *id) {
    const uint64_t words[2] = {strlen(id), 15}, hash = fpres_hash(id);
    memcpy(faction + FPRES_F_HASH, &hash, 8);
    memcpy(faction + FPRES_F_ID, id, words[0]);
    memcpy(faction + FPRES_F_ID + 0x10, words, sizeof(words));
}
static void test_ui_replay(void) {
    test_uirep_compared();
    /* The cinematic camera's target / location: a repeat of the same value is not sent again; an activate starts over. */
    {
        uint64_t a[UIREP_ARGS] = {0};
        const LONG64 repeats = uirep_cine_repeats;
        uirep_cine_have[0] = uirep_cine_have[1] = 0;
        a[1] = 7;
        assert(!uirep_cine_repeat(UIREP_H_CINE_TARGET, a) && uirep_cine_repeat(UIREP_H_CINE_TARGET, a) &&
               !uirep_cine_repeat(UIREP_H_CINE_LOCATION, a));
        a[1] = 8;
        assert(!uirep_cine_repeat(UIREP_H_CINE_TARGET, a) && uirep_cine_repeat(UIREP_H_CINE_TARGET, a));
        assert(!uirep_cine_repeat(UIREP_H_CINE_DEACTIVATE, a) && !uirep_cine_repeat(UIREP_H_CINE_TARGET, a) &&
               !uirep_cine_repeat(UIREP_H_STANCE, a));
        assert(uirep_cine_repeats == repeats + 2);
        uirep_cine_have[0] = uirep_cine_have[1] = 0;
        assert(!strcmp(uirep_spec_of(UIREP_H_CINE_LIVESTREAM)->spec, "-C") &&
               !strcmp(uirep_spec_of(UIREP_H_CINE_DEACTIVATE)->spec, "-b"));
    }
    /* A view switch's deactivate outside the UI (X4 moving this client's camera alone) is not raised, inside a
     * replay neither; the replay's own call, the cutscene start's and the key handler's still run. */
    {
        const unsigned long saved_thread = ui_thread;
        const LONG saved_replaying = uirep_replaying;
        ui_thread = 0; /* no thread has id 0: not this client's UI */
        uirep_replaying = 0;
        assert(uirep_cine_view_local(0x9fa36du) && uirep_cine_view_local(0x9fa8e4u) &&
               uirep_cine_view_local(0x9fafcdu) && uirep_cine_view_local(0x9fb642u));
        assert(!uirep_cine_view_local(0x9fa368u) && !uirep_cine_view_local(0x10f135bu) &&
               !uirep_cine_view_local(0x10f257du) && !uirep_cine_view_local(0x10d2f89u));
        uirep_replaying = 1;
        assert(uirep_cine_view_local(0x9fa36du) && uirep_cine_view_local(0x9fb642u) &&
               !uirep_cine_view_local(0x10f135bu) && !uirep_cine_view_local(0x7fff0000u));
        uirep_replaying = saved_replaying;
        ui_thread = saved_thread;
    }
    unsigned char *saved_base = pnat_base;
    uirep_fns saved_fn = uirep_fn;
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued;
    unsigned saved_slot = stats.slot;
    uint64_t saved_stop = pilot_stop, saved_start = pstk_capture_start;
    unsigned saved_delay = pilot_delay, saved_count = pilot_slot_count, saved_mask = pstk_slot_mask;
    int saved_capturing = pstk_capturing, saved_armed = pnat_armed, saved_mode = pnat_mode,
        saved_slots = pslot_armed, saved_present = pres_armed, saved_rid = rid_mode;
    pslot_slot saved_pslot = pslots[2];
    unsigned char *region =
            VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(region);
    pnat_base = region;
    ui_thread = GetCurrentThreadId();
    test_uirep_reset();
    {
        void *map = test_uirep_drive;
        memcpy(region + UIREP_MAP, &map, 8);
    }
    uirep_fn = (uirep_fns){.ui_move = test_uirep_ui,
                           .start = test_uirep_start,
                           .stop = test_uirep_stop,
                           .set_activity = test_uirep_set_activity,
                           .can_travel = test_uirep_can_travel,
                           .drive = test_uirep_drive_of,
                           .target_set = test_uirep_target_set,
                           .target_clear = test_uirep_target_clear,
                           .find = test_uirep_find,
                           .enter = test_uirep_enter,
                           .leave = test_uirep_leave,
                           .portable = test_uirep_portable};
    for (unsigned i = UIREP_H_CLEAR; i < UIREP_HOOKS; i++) {
        uirep_fn.forward[i] = test_uirep_forward;
    }
    /* Arming: what it needs, one refusal at a time. */
    pnat_armed = 0;
    pnat_mode = 0;
    pstk_capturing = 0;
    pilot_slot_count = 2;
    pstk_slot_mask = 3;
    pslot_armed = 0;
    pres_armed = 0;
    rid_mode = RID_OBSERVE;
    assert(!uirep_arm_using(7) && !strcmp(uirep_arm_why, "needs_stock"));
    pnat_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    pstk_capturing = 1;
    assert(!uirep_arm_using(7) && !strcmp(uirep_arm_why, "needs_all_stock_slots"));
    pslot_armed = 1;
    assert(!uirep_arm_using(7) && !strcmp(uirep_arm_why, "needs_present"));
    pres_armed = 1;
    assert(!uirep_arm_using(0) && !uirep_arm_using(UIREP_FAMILIES + 1) && !strcmp(uirep_arm_why, "families"));
    pstk_slot_mask = 1;
    assert(!uirep_arm_using(7) && !strcmp(uirep_arm_why, "needs_all_stock_slots"));
    pstk_slot_mask = 3;
    assert(uirep_arm_using(7) && uirep_armed && uirep_arm_using(7) && !uirep_arm_using(3) &&
           !strcmp(uirep_arm_why, "rerun"));
    test_ui_replay_section();
    /* The verdicts the families open. */
    assert(pstk_verdict_slot(PSTK_ACTION, 0x12f, 2) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_ACTION, 0x131, 2) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 2) == PSTK_REFUSE);
    assert(pstk_verdict(PSTK_STATE, 0x5b) == PSTK_REPLAY && pstk_verdict(PSTK_STATE, 0x18) == PSTK_REFUSE);
    {
        unsigned f = uirep_families;
        uirep_families = 0;
        assert(pstk_verdict_slot(PSTK_ACTION, 0x12f, 2) == PSTK_REFUSE &&
               pstk_verdict(PSTK_STATE, 0x5b) == PSTK_REFUSE);
        uirep_families = f;
    }
    /* Capture on client 2. Simulation code passes through, the UI is captured and never applied here. */
    stats.slot = 2;
    stats.issued = 100;
    pstk_capture_start = 50;
    pilot_stop = 1000;
    pilot_delay = 3;
    uirep_activity_start((void *)1, 1, 0);
    assert(test_uirep_count('S') == 1 && uirep_passed == 1 && !uirep_queue_count);
    uirep_ui_depth = 1;
    uirep_activity_start(NULL, 1, 0);
    assert(test_uirep_count('S') == 1 && uirep_queue_count == 1 && uirep_captured == 1);
    uirep_ui_depth = 0;
    uirep_dispatch_depth = 1;
    uirep_activity_stop(NULL, 1, 1);
    assert(test_uirep_count('E') == 0 && uirep_queue_count == 2);
    uirep_dispatch_depth = 0;
    InterlockedExchange(&render_rng_in_slot, 1);
    uirep_activity_stop(NULL, 1, 1);
    assert(uirep_queue_count == 3);
    InterlockedExchange(&render_rng_in_slot, 0);
    /* The hit claims' damage (determinism/physics/hit_native.h) in a local phase: the simulation's travel disruption, stock at once and never
     * this client's own (apxtalk 20261203-144919: player 1's hits stopped player 2's travel). */
    {
        const LONG64 passed = uirep_passed;
        const uint64_t stock = hitn_apply_stock;
        InterlockedExchange(&render_rng_in_slot, 1);
        InterlockedExchange(&hitn_apply_depth, 1);
        uirep_activity_stop(NULL, 1, 1);
        assert(uirep_queue_count == 3 && test_uirep_count('E') == 1 && uirep_passed == passed + 1 &&
               hitn_apply_stock == stock + 1);
        InterlockedExchange(&hitn_apply_depth, 0);
        InterlockedExchange(&render_rng_in_slot, 0);
    }
    /* the diagnostics' last activity calls: captured (c) and X4's at once (s), op*16+activity, the scope slot */
    {
        char text[UIREP_ACT_ROWS * (48 + 9 * UIREP_ACT_FRAMES)];
        assert(uirep_act_text(text, sizeof(text)) > 0 && !strncmp(text, " act=", 5) &&
               strstr(text, "100:c:21:0:") && strstr(text, "100:s:21:0:"));
        assert(!uirep_act_text(text, 12));
    } /* too small: nothing */
    InterlockedExchange(&pres_open, 1);
    uirep_activity_start(NULL, 4, 0);
    assert(uirep_queue_count == 3 && uirep_refused == 1);
    InterlockedExchange(&pres_open, 0); /* SETA on slot 2 */
    {
        char text[256];
        assert(uirep_refusals_text(text, sizeof(text)) && !strcmp(text, "100:activity_start:activity"));
    }
    /* The UI's Move is a local phase for its whole length. */
    test_uirep_ui(NULL);
    test_uirep_call_count = 0;
    uirep_ui_move((void *)5);
    assert(test_uirep_count('U') == 1 && test_uirep_calls[0].b == 1 && !uirep_ui_depth);
#ifdef X4_RUST_BRIDGE
    test_uirep_step_driver();
#endif
    /* Outside the window: refused, nothing runs. */
    test_uirep_call_count = 0;
    stats.issued = 20;
    uirep_ui_depth = 1;
    uirep_activity_start(NULL, 1, 0);
    assert(!test_uirep_call_count && uirep_queue_count == 3 && uirep_refused == 2);
    stats.issued = 1001;
    uirep_activity_start(NULL, 1, 0);
    assert(uirep_queue_count == 3 && uirep_refused == 3);
    /* Before it, a mod's answer to the scripts: it waits, and goes out when the window opens. */
    unsigned char section[UIREP_SECTION_MAX];
    stats.issued = 20;
    const unsigned made = uirep_mute(-1, 0);
    uirep_activity_start(NULL, 1, 0);
    assert(uirep_queue_count == 4 && uirep_refused == 3 && uirep_mute(-1, 0) == made + 1u);
    assert(!uirep_take(20, UIREP_SECTION_MAX, section) && uirep_queue_count == 4 && !uirep_waits);
    stats.issued = 1001; /* behind the window there is nobody to wait for */
    uirep_activity_start(NULL, 1, 0);
    assert(uirep_queue_count == 4 && uirep_refused == 4 && uirep_mute(0, 0) == made + 1u);
    --uirep_queue_count;
    uirep_captured = 3;
    uirep_refused = 3;
    uirep_ui_depth = 0;
    stats.issued = 100;
    /* The queue: budget, order, the rest kept. */
    assert(!uirep_take(100, UIREP_HEAD + 3, section) && uirep_waits == 1 && uirep_queue_count == 3);
    unsigned length = uirep_take(100, UIREP_HEAD + 4 + 4, section);
    assert(length == UIREP_HEAD + 8 && section[3] == 2 && section[1] == 100 && uirep_queue_count == 1 &&
           uirep_taken == 2);
    assert(section[4] == UIREP_OP_ACTIVITY_START && section[8] == UIREP_OP_ACTIVITY_STOP &&
           section[10] == 1 && section[11] == 1);
    /* Stage: the one apply tick, ahead of every pass; identical again is fine, different is not. */
    const char *why = "";
    assert(!uirep_stage(3, section, length, 101, &why) && !strcmp(why, "ui_slot"));
    assert(uirep_stage(2, section, length, 101, &why) && uirep_stage(2, section, length, 101, &why) &&
           uirep_staged_count == 1);
    section[11] = 0;
    assert(!uirep_stage(2, section, length, 101, &why) && !strcmp(why, "ui_conflict"));
    section[11] = 1;
    assert(!uirep_stage(2, section, length, 103, &why) && !strcmp(why, "ui_late")); /* apply tick == now */
    /* native_gate_pilot_early: the gate staged it at this step's start; the probe's copy is the same, or refused. */
    pilot_early = 1;
    assert(uirep_stage(2, section, length, 103, &why));
    section[11] = 0;
    assert(!uirep_stage(2, section, length, 103, &why) && !strcmp(why, "ui_early"));
    pilot_split_tick = 103; /* a held stop dropped the step's pass: its section goes with it */
    pilot_frame_tick = 102;
    assert(uirep_stage(2, section, length, 103, &why));
    pilot_split_tick = 0;
    assert(!uirep_stage(2, section, length, 103, &why));
    section[11] = 1;
    pilot_early = 0;
    {
        unsigned char early[UIREP_SECTION_MAX];
        memcpy(early, section, length);
        early[1] = 40;
        assert(!uirep_stage(2, early, length, 41, &why) && !strcmp(why, "ui_late"));
    } /* before the capture window */
    /* Slot 2's seat for the apply. */
    {
        uint64_t id = 0x5001;
        memcpy(test_uirep_ship + UIREP_ID, &id, 8);
    }
    memset(&pslots[2], 0, sizeof(pslots[2]));
    pslots[2].player = test_uirep_player;
    pslots[2].ship = test_uirep_ship;
    /* Apply at 103: start then stop, in slot 2's scope, through the setter; the capturing client did nothing before. */
    test_uirep_call_count = 0;
    stats.issued = 103;
    assert(uirep_frame(102, &why) && !test_uirep_call_count && !uirep_frame_events); /* nothing due */
    assert(uirep_frame(103, &why) && uirep_frame_events == 2 && uirep_applied_native == 2 && !uirep_failed);
    assert(test_uirep_call_count == 4 && test_uirep_calls[0].what == '{' && test_uirep_calls[0].b == 2 &&
           test_uirep_calls[3].what == '}');
    assert(test_uirep_calls[1].what == 'A' && test_uirep_calls[1].a == test_uirep_player &&
           test_uirep_calls[1].b == 1 && test_uirep_calls[1].scope == 2);
    assert(test_uirep_calls[2].what == 'A' && test_uirep_calls[2].b == 0);
    {
        uint64_t last = 0;
        memcpy(&last, test_uirep_player + UIREP_PLAYER_LAST_SHIP, 8);
        assert(last == 0x5001);
    } /* 0x710ed0 stops travel on this ID */
    assert(!uirep_scope_refused && uirep_scope_start == 1 && uirep_scope_stop == 1);
    /* The two wrappers inside a slot scope (the J key's record, the simulation's own stops): the adapter. */
    test_uirep_call_count = 0;
    pstk_scope_slot = 2;
    test_uirep_available = 0;
    uirep_activity_start(NULL, 1, 0);
    assert(!test_uirep_call_count && uirep_unavailable == 1); /* MD's check */
    *(uint64_t *)(region + UIREP_AUTOPILOT) = 0x5001; /* its autopilot flies */
    test_uirep_drive_on = 1;
    uirep_activity_start(NULL, 1, 0);
    assert(test_uirep_count('A') == 1);
    test_uirep_drive_on = 0;
    test_uirep_available = 1; /* already charging */
    *(uint64_t *)(region + UIREP_AUTOPILOT) = 0;
    uirep_activity_start(NULL, 1, 0);
    assert(test_uirep_count('A') == 1); /* already the activity */
    uirep_activity_start(NULL, 3, 0);
    assert(test_uirep_count('A') == 1 && uirep_scope_refused == 1); /* only travel here */
    uirep_activity_stop(NULL, 3, 1);
    assert(test_uirep_count('A') == 1); /* not the activity */
    uirep_activity_stop(NULL, 1, 1);
    assert(test_uirep_count('A') == 2 && test_uirep_calls[1].b == 0);
    uirep_activity_stop(NULL, 0, 1);
    assert(test_uirep_count('A') == 2); /* none */
    /* A drive left running by an autopilot that was stopped (no activity, no autopilot): the key ends it, taken over
     * and stopped on this ship (the two-PC game of 24 Nov). */
    {
        const LONG64 starts = uirep_scope_start;
        uint64_t last = 0;
        memset(test_uirep_player + UIREP_PLAYER_LAST_SHIP, 0, 8);
        test_uirep_drive_on = 1;
        test_uirep_available = 0;
        uirep_activity_start(NULL, 1, 0);
        assert(test_uirep_count('A') == 4 && test_uirep_calls[2].b == 1 && test_uirep_calls[3].b == 0 &&
               uirep_travel_left == 1 && uirep_scope_start == starts);
        memcpy(&last, test_uirep_player + UIREP_PLAYER_LAST_SHIP, 8);
        assert(last == 0x5001);
        int now = -1;
        memcpy(&now, test_uirep_player + UIREP_PLAYER_ACTIVITY, 4);
        assert(!now);
        {
            char text[1024];
            assert(uirep_status(text, sizeof(text)) > 0 && strstr(text, " unavailable=1 travel_left=1"));
        }
        test_uirep_drive_on = 0;
        test_uirep_available = 1;
    }
    /* The same for slot 8 (every player 2..N), in its own scope on its own player: with its autopilot flying the drive is
     * taken over (as before), without it the leftover is ended. */
    {
        static __attribute__((aligned(16))) unsigned char player8[sizeof(test_uirep_player)];
        const pslot_slot kept = pslots[PILOT_SLOTS];
        memset(player8, 0, sizeof(player8));
        memset(&pslots[PILOT_SLOTS], 0, sizeof(pslots[PILOT_SLOTS]));
        pslots[PILOT_SLOTS].player = player8;
        pslots[PILOT_SLOTS].ship = test_uirep_ship;
        pstk_scope_slot = PILOT_SLOTS;
        test_uirep_drive_on = 1;
        test_uirep_available = 0;
        test_uirep_call_count = 0;
        *(uint64_t *)(region + UIREP_AUTOPILOT) = 0x5001;
        uirep_activity_start(NULL, 1, 0);
        assert(test_uirep_count('A') == 1 && test_uirep_calls[0].a == player8 && test_uirep_calls[0].b == 1 &&
               test_uirep_calls[0].scope == PILOT_SLOTS && uirep_travel_left == 1);
        int now = 0;
        memcpy(&now, player8 + UIREP_PLAYER_ACTIVITY, 4);
        assert(now == 1);
        memset(player8 + UIREP_PLAYER_ACTIVITY, 0, 4);
        *(uint64_t *)(region + UIREP_AUTOPILOT) = 0;
        uirep_activity_start(NULL, 1, 0);
        assert(test_uirep_count('A') == 3 && test_uirep_calls[1].a == player8 && test_uirep_calls[2].b == 0 &&
               uirep_travel_left == 2);
        memcpy(&now, player8 + UIREP_PLAYER_ACTIVITY, 4);
        assert(!now);
        {
            int other = -1;
            memcpy(&other, test_uirep_player + UIREP_PLAYER_ACTIVITY, 4);
            assert(!other);
        } /* slot 2's player untouched */
        test_uirep_drive_on = 0;
        test_uirep_available = 1;
        pstk_scope_slot = 2;
        pslots[PILOT_SLOTS] = kept;
    }
    assert(!test_uirep_count('S') && !test_uirep_count('E'));
    pstk_scope_slot = 0;
    /* The setter's own events coming back (live u1..u3, a stack overflow at the stop): the setter runs once, stop and start. */
    {
        LONG64 nested = uirep_scope_nested;
        test_uirep_call_count = 0;
        pstk_scope_slot = 2;
        test_uirep_events_back = 1;
        uirep_activity_start(NULL, 1, 0);
        assert(test_uirep_count('A') == 1 && test_uirep_calls[0].b == 1 && uirep_scope_nested == nested + 2);
        int now = 0;
        memcpy(&now, test_uirep_player + UIREP_PLAYER_ACTIVITY, 4);
        assert(now == 1);
        uirep_activity_stop(NULL, 1, 1);
        assert(test_uirep_count('A') == 2 && test_uirep_calls[1].b == 0 && uirep_scope_nested == nested + 4);
        memcpy(&now, test_uirep_player + UIREP_PLAYER_ACTIVITY, 4);
        assert(!now && !uirep_setter_depth);
        /* Afterwards the adapter answers again: the simulation's own stop of a later travel still ends it. */
        test_uirep_events_back = 0;
        uirep_activity_start(NULL, 1, 0);
        uirep_activity_stop(NULL, 1, 1);
        assert(test_uirep_count('A') == 4);
        pstk_scope_slot = 0;
    }
    /* Slot 1 goes through X4's own functions, canonical: MD on every client. */
    test_uirep_call_count = 0;
    stats.slot = 1;
    uirep_ui_depth = 1;
    uirep_activity_start(NULL, 3, 0);
    uirep_activity_stop(NULL, 1, 1);
    uirep_activity_start(NULL, 4, 0);
    uirep_ui_depth = 0;
    stats.slot = 2; /* SETA: no capture, for slot 1 neither */
    assert(!test_uirep_call_count &&
           uirep_queue_count ==
                   3); /* slot 1 captures any other activity; the left-over event of client 2 goes first */
    uirep_queue_head = uirep_queue_count = 0;
    memset(uirep_ring, 0, sizeof(uirep_ring));
    uirep_staged_count = 0;
    {
        unsigned char one[] = {UIREP_VERSION,          110, 0, 2, UIREP_OP_ACTIVITY_START, 2, 3, 0,
                               UIREP_OP_ACTIVITY_STOP, 2,   1, 1};
        assert(uirep_stage(1, one, sizeof(one), 111, &why));
        test_uirep_call_count = 0;
        assert(uirep_frame(113, &why) && test_uirep_call_count == 2);
        assert(test_uirep_calls[0].what == 'S' && test_uirep_calls[0].b == 3 &&
               test_uirep_calls[0].scope == 0 && test_uirep_calls[1].what == 'E' &&
               test_uirep_calls[1].b == 1 && test_uirep_calls[1].c == 1);
    }
    /* A fault in a replayed call stops, the scope closed. */
    {
        unsigned char one[] = {UIREP_VERSION, 120, 0, 1, UIREP_OP_ACTIVITY_START, 2, 1, 0};
        memset(test_uirep_player + UIREP_PLAYER_ACTIVITY, 0, 4);
        assert(uirep_stage(2, one, sizeof(one), 121, &why));
        test_uirep_fault = 1;
        test_uirep_call_count = 0;
        assert(!uirep_frame(123, &why) && !strcmp(why, "ui_fault") && uirep_failed &&
               !strcmp(uirep_why, "ui_fault") && test_uirep_count('}') == 1 && !pstk_scope_slot &&
               !uirep_replaying && !uirep_setter_depth);
        test_uirep_fault = 0;
        uirep_failed = 0;
        uirep_why = "-";
        assert(uirep_stage(2, one, sizeof(one), 121, &why)); /* the same section, staged again by the test */
        test_uirep_enter_ok = 0;
        assert(!uirep_frame(123, &why) && !strcmp(why, "ui_scope"));
        test_uirep_enter_ok = 1;
        uirep_failed = 0;
        uirep_why = "-";
        test_uirep_leave_ok = 0;
        assert(!uirep_frame(123, &why) && !strcmp(why, "ui_scope_leave"));
        test_uirep_leave_ok = 1;
        uirep_failed = 0;
        uirep_why = "-";
    }
    /* The soft target's blocks: the UI half goes on, the simulation half becomes an event. */
    {
        uint64_t id = 0x7001;
        memset(test_uirep_target, 0, sizeof(test_uirep_target));
        memcpy(test_uirep_target + UIREP_ID, &id, 8);
        test_uirep_target[0xd1] = 1;
    } /* in the world */
    for (unsigned i = 0; i < UIREP_OFFSET; i++) {
        test_uirep_element[UIREP_ELEMENT_OFFSET + i] = (unsigned char)(0x40 + i);
    }
    test_uirep_element[UIREP_ELEMENT_FLAG] = 1;
    stats.slot = 2;
    stats.issued = 200;
    uirep_queue_head = uirep_queue_count = 0;
    memset(uirep_ring, 0, sizeof(uirep_ring));
    test_uirep_call_count = 0;
    uirep_set_hint(0x11);
    /* Outside the local phases, MD's clear_player_target / set_player_target (their call's return address above 0xaecb60): at once, stock. */
    {
        static const uint32_t md_clear[] = {0xae849au, 0xaebf87u, 0xae809fu, UIREP_MD_CLEAR_RETURN},
                              md_set[] = {0xaeb2b0u, 0xb3f84bu, UIREP_MD_SET_RETURN, 0x1111aaau};
        test_uirep_route_set(4, md_clear);
        uirep_target_clear_stub(test_uirep_target);
        assert(test_uirep_count('C') == 1 && uirep_get_hint() == 0xbeef && uirep_target_passed == 1 &&
               uirep_target_md == 1 && test_uirep_route_site == UIREP_S_TARGET_CLEAR);
        test_uirep_route_set(4, md_set);
        uirep_target_set_stub(test_uirep_target, test_uirep_element);
        assert(test_uirep_count('T') == 1 && uirep_target_passed == 2 &&
               test_uirep_calls[1].a == test_uirep_target + UIREP_ASSOCIATION && test_uirep_calls[1].b == 1 &&
               test_uirep_offset_seen[3] == 0x43);
        assert(uirep_target_md == 2 && test_uirep_route_site == UIREP_S_TARGET_SET && !uirep_target_ui &&
               !uirep_queue_count);
    }
    test_uirep_call_count = 0;
    uirep_set_hint(0x11);
    InterlockedExchange(&pres_open, 1);
    uirep_target_clear_stub(test_uirep_target);
    assert(!test_uirep_call_count && uirep_queue_count == 1 && !uirep_get_hint());
    uirep_target_set_stub(test_uirep_target, test_uirep_element);
    assert(!test_uirep_call_count && uirep_queue_count == 2 && uirep_get_hint() == 0x7001);
    InterlockedExchange(&pres_open, 0);
    length = uirep_take(200, UIREP_SECTION_MAX, section);
    assert(length == UIREP_HEAD + 2 + UIREP_REF + 2 + UIREP_REF + 1 + UIREP_OFFSET);
    /* The UI's own writes outside the local phases (missile1: its target element dying with the slot ship, 0xaeb4e0 -> 0xaeb970 ->
     * 0xaecb60): nothing at once, the very events a click makes, the route in the status. An address next to MD's is not MD. */
    {
        static const uint32_t ui[] = {
                0xaeba54u, 0xaeb510u, 0xad7064u, UIREP_MD_SET_RETURN - 1u, UIREP_MD_CLEAR_RETURN + 1u,
                0x9fdf8bu, 0xef46b6u};
        unsigned char again[UIREP_SECTION_MAX];
        char text[2048];
        test_uirep_route_set(7, ui);
        test_uirep_call_count = 0;
        uirep_set_hint(0x11);
        uirep_target_clear_stub(test_uirep_target);
        assert(!test_uirep_call_count && uirep_queue_count == 1 && !uirep_get_hint() && uirep_target_ui == 1);
        uirep_target_set_stub(test_uirep_target, test_uirep_element);
        assert(!test_uirep_call_count && uirep_queue_count == 2 && uirep_get_hint() == 0x7001 &&
               uirep_target_ui == 2);
        assert(uirep_take(200, UIREP_SECTION_MAX, again) == length && !memcmp(again, section, length) &&
               uirep_target_passed == 2 && uirep_target_md == 2);
        assert(uirep_status(text, sizeof(text)) &&
               strstr(text,
                      " target_ui=2/0 target_md=2 target_route=aeba54,aeb510,ad7064,1135ea5,1135f3c,9fdf8b route_faults=0"));
        /* Off the frame thread: refused, nothing runs anywhere, nothing queued; the shown route stays the frame thread's. */
        HANDLE h = CreateThread(NULL, 0, test_uirep_off_thread, NULL, 0, NULL);
        assert(h);
        assert(WaitForSingleObject(h, 5000) == WAIT_OBJECT_0);
        CloseHandle(h);
        assert(!test_uirep_call_count && !uirep_queue_count && uirep_target_ui_refused == 1 &&
               uirep_target_ui == 2 && uirep_route_last_count == 6);
        /* The replay applying and the time past the window stay stock, whatever the route. */
        InterlockedExchange(&uirep_replaying, 1);
        uirep_target_clear_stub(test_uirep_target);
        InterlockedExchange(&uirep_replaying, 0);
        assert(test_uirep_count('C') == 1 && uirep_target_passed == 3 && !uirep_queue_count);
        uirep_stopped = 1;
        uirep_target_set_stub(test_uirep_target, test_uirep_element);
        uirep_stopped = 0;
        assert(test_uirep_count('T') == 1 && uirep_target_passed == 4 && !uirep_queue_count &&
               uirep_target_ui == 2 && uirep_target_md == 2);
        /* No frame at all (a walk that unwinds nothing): not MD, captured. */
        test_uirep_route_set(0, ui);
        test_uirep_call_count = 0;
        uirep_target_clear_stub(test_uirep_target);
        assert(!test_uirep_call_count && uirep_queue_count == 1 && uirep_target_ui == 3 &&
               !uirep_route_last_count);
        uirep_queue_head = uirep_queue_count = 0;
        uirep_route_override = NULL;
        test_uirep_call_count = 0;
    }
    /* Two clients apply it alike: the same calls in slot 2's scope, the same receipt, the local hint kept. */
    char receipt[2][192];
    for (unsigned client = 0; client < 2; client++) {
        const char *w = "";
        test_uirep_call_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        assert(uirep_stage(2, section, length, 201, &w));
        uirep_set_hint(client ? 0x22 : 0x7001);
        assert(uirep_frame(203, &w) && uirep_frame_events == 2);
        assert(test_uirep_call_count == 4 && test_uirep_calls[1].what == 'C' &&
               test_uirep_calls[2].what == 'T' &&
               test_uirep_calls[1].a == test_uirep_target + UIREP_ASSOCIATION &&
               test_uirep_calls[2].scope == 2);
        assert(test_uirep_calls[2].b == 1 && test_uirep_offset_seen[15] == 0x4f &&
               uirep_get_hint() == (client ? 0x22u : 0x7001u));
        assert(uirep_frame_text(receipt[client], sizeof(receipt[client])));
    }
    assert(!strcmp(receipt[0], receipt[1]) && !strncmp(receipt[0], "PUIREP_1:203:2:", 15));
    /* The receipt holds every slot's activity and soft target: what took on one client only shows. */
    {
        char text[192];
        memcpy(test_uirep_player + UIREP_PLAYER_ACTIVITY, (int[]){1}, 4);
        *(uint64_t *)(test_uirep_player + PRES_TARGET) = 0x7001;
        const unsigned char alive_was = test_uirep_target[0xd1];
        test_uirep_target[0xd1] = 1;
        assert(uirep_frame_text(text, sizeof(text)) && strstr(text, "|0/0,1/7001"));
        /* out of the world (destroyed, still in the ID table for a client-dependent moment): no target */
        test_uirep_target[0xd1] = 0;
        assert(uirep_frame_text(text, sizeof(text)) && strstr(text, "|0/0,1/0"));
        /* and the slot's replay of the tick clears it with X4's own function, once (a live target and no target stay) */
        {
            const LONG64 swept = uirep_target_swept;
            const unsigned logged = test_uirep_call_count;
            const uint64_t hint = uirep_get_hint();
            test_uirep_target[0xd1] = 1;
            uirep_target_sweep(test_uirep_player);
            assert(uirep_target_swept == swept && test_uirep_call_count == logged);
            test_uirep_target[0xd1] = 0;
            uirep_target_sweep(test_uirep_player);
            assert(uirep_target_swept == swept + 1 && test_uirep_call_count == logged + 1 &&
                   test_uirep_calls[logged].what == 'C' &&
                   test_uirep_calls[logged].a == (void *)(test_uirep_target + UIREP_ASSOCIATION) &&
                   uirep_get_hint() == hint);
            *(uint64_t *)(test_uirep_player + PRES_TARGET) = 0;
            uirep_target_sweep(test_uirep_player);
            assert(uirep_target_swept == swept + 1);
            *(uint64_t *)(test_uirep_player + PRES_TARGET) = 0x7001;
        }
        /* a replayed target event for a component out of the world is stale, as for one that is gone */
        {
            unsigned char dead[UIREP_HEAD + 2 + UIREP_REF] = {UIREP_VERSION,         211 & 0xff, 0, 1,
                                                              UIREP_OP_TARGET_CLEAR, UIREP_REF};
            const char *why = NULL;
            uirep_staged e;
            memset(&e, 0, sizeof(e));
            const LONG64 stale = uirep_stale;
            const unsigned logged = test_uirep_call_count;
            uirep_put_ref(dead + UIREP_HEAD + 2, 0x7001);
            memcpy(e.bytes, dead, sizeof(dead));
            e.length = sizeof(dead);
            test_uirep_target[0xd1] = 0;
            assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 1 &&
                   test_uirep_call_count == logged);
            test_uirep_target[0xd1] = 1;
            assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 1 &&
                   test_uirep_call_count == logged + 1);
            /* its identity is lost with it: still stale; in the world and another identity: a stranger, as stale */
            const LONG64 strangers = uirep_strangers;
            test_uirep_portable_salt = 1;
            test_uirep_target[0xd1] = 0;
            assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 2 &&
                   test_uirep_call_count == logged + 1);
            test_uirep_target[0xd1] = 1;
            assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 3 &&
                   uirep_strangers == strangers + 2 && test_uirep_call_count == logged + 1);
            uirep_stale = stale + 2;
            uirep_strangers = strangers;
            test_uirep_portable_salt = 0;
            /* X4 has ended it (its life byte, in one step on every PC) and this PC's menus still hold it: gone as
             * well, its identity lost or not, whatever its place says; dying in this very step is not ended */
            for (unsigned lost = 0; lost < 2; lost++) {
                test_uirep_portable_salt = lost;
                test_uirep_target[0xd3] = 2;
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 3 + lost &&
                       test_uirep_call_count == logged + 1);
            }
            test_uirep_target[0xd3] = 1;
            assert(uirep_strangers == strangers && uirep_run_section(1, &e, &why) &&
                   uirep_strangers == strangers + 1 && test_uirep_call_count == logged + 1);
            uirep_strangers = strangers;
            test_uirep_target[0xd3] = 0;
            test_uirep_portable_salt = 0;
            uirep_stale = stale + 2;
            /* sent before the object had an identity (made in that step): it is that object */
            memset(e.bytes + UIREP_HEAD + 2 + 8, 0, 4);
            assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 2 &&
                   test_uirep_call_count == logged + 2);
            /* the sender's ID names another object here, then none: the identity finds it, with sector loading off (the
             * IDs of two PCs can part) as with it on. Nobody has the identity: gone, and off, the first is counted as a
             * stranger's */
            {
                unsigned char *id = e.bytes + UIREP_HEAD + 2;
                const LONG64 elsewhere = uirep_elsewhere;
                const unsigned char sector_was = test_uirep_sector[0xd1], zone_was = test_uirep_zone[0xd1];
                test_uirep_sector[0xd1] = 1; /* the stranger is in the world */
                uirep_put_ref(id, 0x7001);
                id[0] = 0x03, id[1] = 0x7a;
                assert(uirep_run_section(1, &e, &why) && uirep_strangers == strangers + 1 &&
                       uirep_stale == stale + 3 && test_uirep_call_count == logged + 2);
                char row[1024];
                assert(uirep_status(row, sizeof(row)) && strstr(row, " strangers="));
                uirep_stale = stale + 2;
                uirep_elsewhere_test = 0x7001;
                assert(uirep_run_section(1, &e, &why) && uirep_elsewhere == elsewhere + 1 &&
                       test_uirep_call_count == logged + 3);
                id[1] = 0x7f;
                assert(uirep_run_section(1, &e, &why) && uirep_elsewhere == elsewhere + 2 &&
                       test_uirep_call_count == logged + 4 && uirep_stale == stale + 2);
                uirep_elsewhere_test = 0x7a03; /* the search names an object of another identity: not taken */
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 3 &&
                       test_uirep_call_count == logged + 4);
                id[1] = 0x7a;
                assert(uirep_run_section(1, &e, &why) && uirep_strangers == strangers + 2 &&
                       uirep_stale == stale + 4 && test_uirep_call_count == logged + 4);
                uirep_strangers = strangers;
                uirep_elsewhere = elsewhere;
                uirep_stale = stale + 2;
                test_uirep_call_count = logged + 2;
                uirep_elsewhere_test = 0x7001;
                uirep_apart_test = 1;
                memset(id + 8, 0, 4); /* no identity sent: gone on every PC, whoever has the ID here */
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 3 &&
                       uirep_elsewhere == elsewhere && test_uirep_call_count == logged + 2);
                test_uirep_zone[0xd1] = 1; /* a stranger without an identity either */
                id[0] = 0x02;
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 4 &&
                       uirep_elsewhere == elsewhere && test_uirep_call_count == logged + 2);
                test_uirep_zone[0xd1] = zone_was;
                uirep_put_ref(id, 0x7001);
                id[0] = 0x03, id[1] = 0x7a;
                assert(uirep_run_section(1, &e, &why) && uirep_elsewhere == elsewhere + 1 &&
                       test_uirep_call_count == logged + 3);
                id[1] = 0x7f;
                assert(uirep_run_section(1, &e, &why) && uirep_elsewhere == elsewhere + 2 &&
                       test_uirep_call_count == logged + 4);
                /* the ID is an ended stranger's here: the object is found all the same; ended itself, it is gone */
                id[1] = 0x7a;
                test_uirep_sector[0xd3] = 2;
                assert(uirep_run_section(1, &e, &why) && uirep_elsewhere == elsewhere + 3 &&
                       test_uirep_call_count == logged + 5);
                test_uirep_sector[0xd3] = 0;
                test_uirep_target[0xd3] = 2;
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 5 &&
                       uirep_elsewhere == elsewhere + 3 && test_uirep_call_count == logged + 5);
                test_uirep_target[0xd3] = 0;
                uirep_stale = stale + 4;
                uirep_elsewhere = elsewhere + 2;
                test_uirep_call_count = logged + 4;
                id[1] = 0x7f;
                uirep_elsewhere_test = 0x7a03; /* the search names an object of another identity: not taken */
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 5 &&
                       test_uirep_call_count == logged + 4);
                id[1] = 0x7a; /* the same with a stranger under the ID: gone too, no stop */
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 6 &&
                       test_uirep_call_count == logged + 4);
                id[1] = 0x7f;
                uirep_elsewhere_test = 0;
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 7 &&
                       uirep_elsewhere == elsewhere + 2 && test_uirep_call_count == logged + 4);
                /* a thing only the sender may have (sectors with owners): gone on every PC, the sender's too, by the
                 * reference's bytes alone; every other thing is found as before */
                uirep_nameless_test = 0x7001;
                uirep_put_ref(id, 0x7001);
                uirep_nameless_test = 0;
                assert(id[8] == UIREP_NAMELESS && !id[9] && !id[10] && !id[11]);
                assert(uirep_run_section(1, &e, &why) && uirep_stale == stale + 8 &&
                       test_uirep_call_count == logged + 4);
                uirep_put_ref(id, 0x7001);
                assert((id[8] & 1) && uirep_run_section(1, &e, &why) && uirep_stale == stale + 8 &&
                       test_uirep_call_count == logged + 5);
                uirep_apart_test = 0;
                assert(uirep_strangers == strangers); /* with sector loading on a stranger is nothing to count */
                uirep_elsewhere = elsewhere;
                test_uirep_sector[0xd1] = sector_was;
            }
        }
        test_uirep_target[0xd1] = alive_was;
        memset(test_uirep_player + UIREP_PLAYER_ACTIVITY, 0, 4);
        *(uint64_t *)(test_uirep_player + PRES_TARGET) = 0;
    }
    /* A dead slot's event is consumed and hashed, not applied. */
    {
        const char *w = "";
        memset(uirep_ring, 0, sizeof(uirep_ring));
        assert(uirep_stage(2, section, length, 201, &w));
        LONG64 stale = uirep_stale;
        test_uirep_call_count = 0;
        pdeath_armed = 1;
        pdeath_dead = 2u;
        assert(uirep_frame(203, &w) && uirep_frame_events == 2 && !test_uirep_call_count &&
               uirep_stale == stale + 1);
        pdeath_armed = 0;
        pdeath_dead = 0;
    }
#ifndef X4MP_RUST_UI_REPLAY
    test_uirep_line(section, length);
#endif
    /* A target gone is the same everywhere, and so is one whose ID is another object's here. */
    {
        unsigned char gone[UIREP_HEAD + 2 + UIREP_REF] = {UIREP_VERSION,         210 & 0xff, 0,   1,
                                                          UIREP_OP_TARGET_CLEAR, UIREP_REF,  0x99};
        LONG64 stale = uirep_stale;
        assert(uirep_stage(1, gone, sizeof(gone), 211, &why));
        test_uirep_call_count = 0;
        assert(uirep_frame(213, &why) && !test_uirep_call_count && uirep_stale == stale + 1);
        memset(uirep_ring, 0, sizeof(uirep_ring));
        assert(uirep_stage(2, section, length, 201, &why));
        test_uirep_portable_salt = 1;
        const LONG64 strangers = uirep_strangers;
        stale = uirep_stale;
        assert(uirep_frame(203, &why) && !uirep_failed && uirep_frame_events == 2 && uirep_stale == stale + 2 &&
               uirep_strangers == strangers + 2); /* the clear's object and the set's */
        uirep_strangers = strangers;
        test_uirep_portable_salt = 0;
    }
#ifndef X4MP_RUST_UI_REPLAY /* the refusal is the C build's (apply.h's uirep_split) */
    /* Known out of sync (gate.ui_replay_split('apart')): the same section is refused whole and counted, the
     * replay runs on, its Lua-run events of the tick are dropped; a Lua-run event's reference is refused too.
     * In sync again the same references are gone, each for itself. */
    {
        memset(uirep_ring, 0, sizeof(uirep_ring));
        assert(uirep_stage(2, section, length, 201, &why));
        test_uirep_portable_salt = 1;
        LONG64 sections = uirep_split.sections, refs = uirep_split.refs;
        uirep_split.apart = 1;
        test_uirep_call_count = 0;
        assert(uirep_frame(203, &why) && !uirep_failed && !test_uirep_call_count);
        assert(uirep_split.sections == sections + 1 && uirep_split.refs == refs + 1);
        assert(uirep_split.slot == 2 && uirep_split.tick == 203 && strcmp(uirep_split.kind, "-"));
        assert(uirep_section_dropped(203, 2) && !uirep_section_dropped(203, 1));
        assert(!uirep_section_dropped(204, 2));
        uirep_async_fail("ui_ref_mismatch");
        assert(!uirep_failed && uirep_split.refs == refs + 2 && !strcmp(uirep_why, "-"));
        uirep_split.apart = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        assert(uirep_stage(2, section, length, 201, &why));
        const LONG64 strangers = uirep_strangers;
        assert(uirep_frame(203, &why) && !uirep_failed && uirep_strangers == strangers + 2);
        assert(uirep_split.sections == sections + 1);
        uirep_strangers = strangers;
        test_uirep_portable_salt = 0;
        uirep_split.drop_mask = 0;
    }
#endif
    /* Order hooks: captured in the UI for Lua to run, forwarded otherwise. Guards refuse with the failure value. */
    test_uirep_call_count = 0;
    uirep_queue_head = uirep_queue_count = 0;
    memset(uirep_ring, 0, sizeof(uirep_ring));
    assert(uirep_orders_clear2(0x7001, 1, 0, 4, 5, 6, 7, 8) == 77 && test_uirep_count('F') == 1);
    assert(uirep_guard_create3(0x7001, 1, 2, 4, 5, 6, 7, 8) == 77 && test_uirep_count('F') == 2 &&
           !uirep_guard_refused);
    uirep_ui_depth = 1;
    test_uirep_call_count = 0;
    assert(uirep_orders_clear(0x7001, 0, 0, 0, 0, 0, 7, 8) == 1 &&
           uirep_orders_clear2(0x7001, 1, 1, 0, 0, 0, 7, 8) == 1 && !test_uirep_call_count &&
           uirep_queue_count == 2);
    assert(!uirep_guard_enable(0x7001, 1, 2, 4, 5, 6, 7, 8) && !uirep_guard_adjust(1, 1, 2, 4, 5, 0, 7, 8) &&
           uirep_guard_refused == 2 && !test_uirep_call_count);
    assert(uirep_guard_adjust(1, 1, 2, 4, 5, 6, 7, 8) == 77 && uirep_guard_refused == 2 &&
           test_uirep_count('F') == 1);
    test_uirep_call_count = 0; /* check-only: a query */
    {
        char text[256];
        assert(uirep_refusals_text(text, sizeof(text)) && strstr(text, "200:EnableOrder:not_replayed_yet"));
    }
    InterlockedExchange(&uirep_replaying, 1);
    assert(uirep_guard_enable(0x7001, 1, 2, 4, 5, 6, 7, 8) == 77);
    assert(uirep_orders_clear2(0x7001, 1, 2, 4, 5, 6, 7, 8) == 77);
    InterlockedExchange(&uirep_replaying, 0);
    uirep_stopped = 1;
    assert(uirep_guard_enable(0x7001, 1, 2, 4, 5, 6, 7, 8) == 77);
    uirep_stopped = 0;
    uirep_ui_depth = 0;
    /* Lua's own event, in order with them; the Lua-run list; no scope opens for them natively. */
    {
        unsigned char lua_event[3] = {2, 0, 0};
        assert(uirep_push(UIREP_OP_LUA_CALL, lua_event, 3));
    }
    length = uirep_take(200, UIREP_SECTION_MAX, section);
    assert(length && section[3] == 3);
    assert(uirep_stage(2, section, length, 201, &why));
    test_uirep_call_count = 0;
    assert(uirep_frame(203, &why) && !test_uirep_call_count && uirep_frame_events == 3);
    {
        char text[1024];
        int n = uirep_lua_events(203, text, sizeof(text));
        assert(n > 0 && !strncmp(text, "2:65:", 5) && strstr(text, ";2:66:") &&
               strstr(text, ";2:67:020000") && uirep_applied_lua == 3);
        assert(!uirep_lua_events(203, text, sizeof(text)));
    }
    uirep_result(203, 1);
    uirep_result(203, 0);
    assert(uirep_lua_errors == 1);
    {
        char text[192];
        assert(uirep_frame_text(text, sizeof(text)));
        char ok_only[192];
        uint64_t h = uirep_results_hash;
        uirep_results_tick = 0;
        uirep_result(203, 1);
        uirep_result(203, 1);
        assert(uirep_frame_text(ok_only, sizeof(ok_only)) && strcmp(text, ok_only) &&
               uirep_results_hash != h);
    }
    /* A push that is too long or a full queue refuses and runs nothing. */
    {
        static unsigned char big[UIREP_EVENT_MAX + 1];
        unsigned before = uirep_queue_count;
        LONG64 refused = uirep_refused;
        assert(!uirep_push(UIREP_OP_LUA_CALL, big, UIREP_EVENT_MAX + 1) && uirep_queue_count == before &&
               uirep_refused == refused + 1);
        for (unsigned i = 0; i < UIREP_QUEUE; i++) {
            assert(uirep_push(UIREP_OP_LUA_CALL, big, 1));
        }
        assert(!uirep_push(UIREP_OP_LUA_CALL, big, 1) && uirep_queue_count == UIREP_QUEUE);
        unsigned n = uirep_take(201, UIREP_SECTION_MAX, section);
        assert(n && section[3] == UIREP_EVENTS_MAX && uirep_queue_count == UIREP_QUEUE - UIREP_EVENTS_MAX);
        uirep_queue_head = uirep_queue_count = 0;
    }
    /* The longest event the queue takes leaves with a playing client's blob: the stock record's 43 bytes and four
     * changed keys take 240-2-(2+43+24)-2 = 167 bytes of room for this section. One byte more is refused at the push
     * (before 17 Nov it was queued up to 200 bytes and then stood at the head for good, with every later event of
     * that player behind it). An event that long at the head anyway is given up with a refusal, not waited for. */
    {
        static unsigned char fit[UIREP_EVENT_MAX];
        const unsigned room = 240u - 2u - (2u + 43u + 4u * 6u) - 2u;
        LONG64 refused = uirep_refused, waits = uirep_waits;
        assert(!uirep_push(UIREP_OP_LUA_CALL, fit, UIREP_EVENT_FIT + 1) && !uirep_queue_count &&
               uirep_refused == refused + 1);
        assert(uirep_push(UIREP_OP_LUA_CALL, fit, UIREP_EVENT_FIT) && uirep_push(UIREP_OP_LUA_CALL, fit, 5));
        unsigned n = uirep_take(202, room, section);
        assert(n == UIREP_HEAD + 2 + UIREP_EVENT_FIT && section[3] == 1 && uirep_queue_count == 1 &&
               uirep_waits == waits);
        n = uirep_take(203, room, section);
        assert(n == UIREP_HEAD + 2 + 5 && !uirep_queue_count);
        /* with eight changed keys in the tick it waits for the next one */
        assert(uirep_push(UIREP_OP_LUA_CALL, fit, UIREP_EVENT_FIT));
        assert(!uirep_take(204, room - 24u, section) && uirep_waits == waits + 1 && uirep_queue_count == 1);
        assert(uirep_take(205, room, section) == UIREP_HEAD + 2 + UIREP_EVENT_FIT && !uirep_queue_count);
        /* an oversized head (put there by hand) is dropped; the event behind it leaves in the same tick */
        uirep_event *e = &uirep_queue[uirep_queue_head];
        e->op = UIREP_OP_LUA_CALL;
        e->length = UIREP_EVENT_FIT + 1;
        uirep_queue_count = 1;
        refused = uirep_refused;
        assert(uirep_push(UIREP_OP_LUA_CALL, fit, 7));
        n = uirep_take(206, room, section);
        assert(n == UIREP_HEAD + 2 + 7 && section[3] == 1 && !uirep_queue_count &&
               uirep_refused == refused + 1);
        uirep_queue_head = uirep_queue_count = 0;
    }
    /* Generic calls: autopilot, dock and weapon hooks capture by their spec and apply through the trampoline with the
     * slot's player. A fake Universe: slot 1's player, swapped for slot 2's inside its scope. */
    {
        static unsigned char universe[0x400];
        test_uirep_universe = universe;
        void *u = universe, *p1 = test_uirep_p1;
        memcpy(region + PNAT_UNIVERSE, &u, 8);
        memcpy(universe + VPS_SINGLETON, &p1, 8);
        assert(pnat_player() == test_uirep_p1);
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
        for (unsigned i = UIREP_H_AP_START; i < UIREP_HOOKS; i++) {
            uirep_fn.forward[i] = test_uirep_call_fwd;
        }
        uirep_fn.forward[UIREP_H_AP_START] = test_uirep_call_vec_fwd;
        uirep_fn.forward[UIREP_H_WMODE] = test_uirep_call_str_fwd;
        unsigned saved_families = uirep_families;
        uirep_families = UIREP_FAMILIES & ~UIREP_FAMILY_FLIGHT;
        __attribute__((aligned(16))) float offset[4] = {1.5f, -2.0f, 3.25f, 0.0f};
        /* Outside the local phases every hook is X4's own; a check-only call is a query everywhere. */
        assert(uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1, (uint64_t)(uintptr_t)test_uirep_target,
                                   (uint64_t)(uintptr_t)offset, 1, 1, 3, 0, 0) == 55 + 2 &&
               test_uirep_count('K') == 1 && !uirep_queue_count);
        uirep_ui_depth = 1;
        assert(uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1, (uint64_t)(uintptr_t)test_uirep_target,
                                   (uint64_t)(uintptr_t)offset, 1, 0, 3, 1, 0) == 55 + 1 &&
               test_uirep_count('K') == 2 && !uirep_queue_count);
        /* Captured: nothing runs here, the event holds the target and the offset. */
        assert(uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1, (uint64_t)(uintptr_t)test_uirep_target,
                                   (uint64_t)(uintptr_t)offset, 1, 0, 3, 0, 0) == 1 &&
               test_uirep_count('K') == 2 && uirep_queue_count == 1);
        /* Stop predicts its answer through the check-only variant: one forward with the flag set, then it is queued. */
        assert(uirep_call_ap_stop((uint64_t)(uintptr_t)test_uirep_p1, 1, 0, 1, 0, 0, 0, 0) == 57 &&
               test_uirep_count('K') == 3 && test_uirep_call_args[4] == 1 && uirep_queue_count == 2);
        /* both captured calls noted with their callers (act=...:a:51 start, :a:52 stop) */
        {
            char text[UIREP_ACT_ROWS * (48 + 9 * UIREP_ACT_FRAMES)];
            assert(uirep_act_text(text, sizeof(text)) > 0 && strstr(text, ":a:51:") &&
                   strstr(text, ":a:52:"));
        }
        /* Another player, an unknown component, a long string: refused, nothing runs, nothing queued. */
        LONG64 refused = uirep_refused;
        assert(!uirep_call_quickdock((uint64_t)(uintptr_t)test_uirep_player, 0, 0, 0, 0, 0, 0, 0) &&
               uirep_refused == refused + 1);
        assert(!uirep_call_dockat(0x9999, 0, 0, 0, 0, 0, 0, 0) && uirep_refused == refused + 2);
        {
            static char longmode[UIREP_STRING_MAX + 2];
            memset(longmode, 'x', sizeof(longmode) - 1);
            assert(!uirep_call_wmode(0x7001, (uint64_t)(uintptr_t)longmode, 0, 0, 0, 0, 0, 0) &&
                   uirep_refused == refused + 3);
        }
        {
            char text[512];
            assert(uirep_refusals_text(text, sizeof(text)) && strstr(text, "QuickDock:not_the_player") &&
                   strstr(text, "RequestDockAt:unmapped") && strstr(text, "SetWeaponMode:string"));
        }
        assert(test_uirep_count('K') == 3 && uirep_queue_count == 2);
#ifdef X4_RUST_BRIDGE
        /* Sharing stops another player's autopilot between two steps, while the UI is open (session/own_snap/sums.h): done
         * here, and nobody's click. */
        {
            const unsigned calls = (unsigned)test_uirep_call_count;
            assert(!own_snap_no_click(1));
            (void)uirep_call_ap_stop((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0);
            assert(own_snap_no_click(0) == 1 && !uirep_replaying);
            assert(test_uirep_count('K') == 4 && !test_uirep_call_args[4] && uirep_queue_count == 2);
            test_uirep_call_count = calls;
            assert(test_uirep_count('K') == 3);
        }
#endif
        /* Ids, bytes, words and strings. */
        assert(uirep_call_wgroup_set(0x7001, 0x7001, 1, 0x01020304, 0, 0, 0, 0) == 1 &&
               uirep_call_wmode(0x7001, (uint64_t)(uintptr_t)"attackenemies", 0, 0, 0, 0, 0, 0) == 1);
        assert(uirep_call_undock((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 55 + 0 &&
               test_uirep_call_args[1] == 1 && uirep_queue_count == 5);
        uirep_ui_depth = 0;
        test_uirep_call_count = 0;
        /* On the wire, staged, applied in slot 2's scope: the player is slot 2's, the target resolved, the offset copied. */
        length = uirep_take(300, UIREP_SECTION_MAX, section);
        assert(length && section[3] == 5 && !uirep_queue_count);
        {
            uint16_t c16 = 0;
            const char *w = "";
            assert(uirep_section_ok(2, section, length, &c16, &w));
            unsigned char bad[UIREP_SECTION_MAX];
            memcpy(bad, section, length);
            bad[5] -= 1;
            assert(!uirep_section_ok(2, bad, length, &c16, &w) && !strcmp(w, "ui_call"));
            uirep_families = UIREP_FAMILY_TRAVEL;
            assert(!uirep_section_ok(2, section, length, &c16, &w) && !strcmp(w, "ui_call"));
            uirep_families = UIREP_FAMILIES & ~UIREP_FAMILY_FLIGHT;
        }
        assert(uirep_stage(2, section, length, 301, &why));
        memset(test_uirep_call_vector, 0, 16);
        LONG64 applied = uirep_calls_applied;
        assert(uirep_frame(303, &why) && uirep_calls_applied == applied + 5);
        unsigned seen = 0;
        for (unsigned i = 0; i < test_uirep_call_count; i++) {
            if (test_uirep_calls[i].what == 'K') {
                assert(test_uirep_calls[i].scope == 2 && test_uirep_calls[i].a == test_uirep_player);
                ++seen;
            }
        }
        assert(seen == 5 && !memcmp(test_uirep_call_vector, offset, 16));
        assert(!strcmp(test_uirep_call_string, "attackenemies"));
        /* The same calls when X4 has ended the object they name and this PC still has it in the ID table (its own
         * menus hold it): the three that name it run on no PC, with its identity (an object of the save keeps it) or
         * without; the two that name none run. A living object with another identity stops, as ever. */
        {
            uirep_staged e;
            const char *w = NULL;
            const LONG64 ended = uirep_ended_refs;
            memset(&e, 0, sizeof(e));
            memcpy(e.bytes, section, length);
            e.length = length;
            for (unsigned lost = 0; lost < 2; lost++) {
                const LONG64 stale = uirep_stale, ran = uirep_calls_applied;
                test_uirep_portable_salt = lost;
                test_uirep_target[0xd3] = 2;
                test_uirep_call_count = 0;
                assert(!uirep_section_refs_differ(&e) && uirep_run_section(2, &e, &w) && !w &&
                       uirep_stale == stale + 3 && uirep_calls_applied == ran + 2 &&
                       test_uirep_count('K') == 2);
            }
            test_uirep_target[0xd3] = 0;
            assert(uirep_ended_refs >= ended + 6);
            char row[1024], shown[40];
            snprintf(shown, sizeof(shown), " ended=%lld ", (long long)uirep_ended_refs);
            assert(uirep_status(row, sizeof(row)) && strstr(row, shown));
            const LONG64 stale = uirep_stale, strangers = uirep_strangers;
            assert(!uirep_section_refs_differ(&e) && uirep_run_section(2, &e, &w) && !w &&
                   uirep_stale == stale + 3 && uirep_strangers >= strangers + 6);
            uirep_strangers = strangers;
            test_uirep_portable_salt = 0;
        }
        /* The second call's arguments were the weapon group's: ids as ids, the bool, the word. */
        /* Slot 1 applies canonical, with slot 1's player. UndockPlayerShip (UIREP_H_UNDOCK) re-arms
         * pveh_allow(stats.issued) for slot 1 (not slot 2+) as defense-in-depth for docked ship switches. */
        {
            const uint64_t saved_allow = pveh_allow_until, saved_issued = stats.issued, saved_pstop = pilot_stop;
            const int saved_death = pdeath_armed;
            pveh_allow_until = 0;
            pilot_stop = 200000;
            stats.issued = 150225;
            uirep_ui_depth = 1;
            stats.slot = 1;
            assert(uirep_call_quickdock((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 1);
            uirep_ui_depth = 0;
            length = uirep_take(310, UIREP_SECTION_MAX, section);
            assert(uirep_stage(1, section, length, 311, &why));
            test_uirep_call_count = 0;
            assert(uirep_frame(313, &why) && test_uirep_count('K') == 1 &&
                   test_uirep_calls[0].a == test_uirep_p1 && test_uirep_calls[0].scope == 0 &&
                   !test_uirep_count('{'));
            assert(pveh_allow_until == 0); /* QuickDock does not arm pveh_allow */
            uirep_ui_depth = 1;
            assert(uirep_call_undock((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 55 + 0);
            uirep_ui_depth = 0;
            length = uirep_take(311, UIREP_SECTION_MAX, section);
            assert(uirep_stage(1, section, length, 312, &why));
            test_uirep_call_count = 0;
            assert(uirep_frame(314, &why) && test_uirep_count('K') == 1);
            pdeath_armed = 1;
            assert(pveh_allow_until == 150225 + PVEH_WINDOW && pveh_adopt_ok(150350, test_uirep_p1));
            /* Slot 2's Undock never touches slot 1's pveh_allow_until. */
            pveh_allow_until = 0;
            stats.slot = 2;
            uirep_ui_depth = 1;
            assert(uirep_call_undock((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 55 + 0);
            uirep_ui_depth = 0;
            length = uirep_take(312, UIREP_SECTION_MAX, section);
            assert(uirep_stage(2, section, length, 313, &why));
            test_uirep_call_count = 0;
            assert(uirep_frame(315, &why) && test_uirep_count('K') == 1 && pveh_allow_until == 0);
            pdeath_armed = saved_death;
            pveh_allow_until = saved_allow;
            stats.issued = saved_issued;
            pilot_stop = saved_pstop;
        }
        stats.slot = 2;
        /* AutopilotStart on a target the other clients cannot name (live 4 Dec: Shift+A on a course to a temporary zone of
         * the simulation's, refused 48 times as 'unmapped'): sent as its sector and the place in the sector's frame;
         * a rotated target with an offset, a zone in no known sector, a component without a runtime ID and none at all
         * stay refused, each saying why. */
        {
            uirep_fn.class_of = test_uirep_class_of;
            uirep_fn.context = test_uirep_context;
            uirep_fn.position = test_uirep_position;
            const uint64_t ids[4] = {0x7a02, 0x7a03, 0x7a04, 0x7a05};
            unsigned char *parts[4] = {test_uirep_zone, test_uirep_sector, test_uirep_rotated,
                                       test_uirep_lost};
            for (unsigned i = 0; i < 4; i++) {
                memset(parts[i], 0, 0x100);
                memcpy(parts[i] + UIREP_ID, &ids[i], 8);
            }
            memset(test_uirep_noid, 0, sizeof(test_uirep_noid));
            { /* the zone's macro: an MSVC string held in place ('tempzone', 8 of 15) */
                memset(test_uirep_macro, 0, sizeof(test_uirep_macro));
                memcpy(test_uirep_macro + 0x20, "tempzone", 8);
                uint64_t size = 8, capacity = 15;
                memcpy(test_uirep_macro + 0x30, &size, 8);
                memcpy(test_uirep_macro + 0x38, &capacity, 8);
                void *m = test_uirep_macro;
                memcpy(test_uirep_zone + 0x60, &m, 8);
            }
            uirep_queue_head = uirep_queue_count = 0;
            test_uirep_call_count = 0;
            LONG64 refused = uirep_refused, placed = uirep_ap_placed;
            __attribute__((aligned(16))) float off[4] = {10.0f, 20.0f, 30.0f, 0.0f}, none[4] = {0, 0, 0, 0};
            uirep_ui_depth = 1;
            assert(uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1,
                                       (uint64_t)(uintptr_t)test_uirep_zone, (uint64_t)(uintptr_t)off, 1, 0,
                                       3, 0, 0) == 1 &&
                   uirep_queue_count == 1 && uirep_ap_placed == placed + 1 && uirep_refused == refused &&
                   !test_uirep_call_count);
            assert(strstr(uirep_ap_last,
                          "no_portable/id=7a02/class=zone/macro=tempzone/sector=7a03/at=110/220/330"));
            /* rotated: with no offset its place is its position; with one, refused */
            assert(uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1,
                                       (uint64_t)(uintptr_t)test_uirep_rotated, (uint64_t)(uintptr_t)none, 1,
                                       0, 3, 0, 0) == 1 &&
                   uirep_queue_count == 2 && uirep_ap_placed == placed + 2);
            LONG64 rotated = uirep_ap_rotated, unnamed = uirep_ap_unnamed;
            assert(!uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1,
                                        (uint64_t)(uintptr_t)test_uirep_rotated, (uint64_t)(uintptr_t)off, 1,
                                        0, 3, 0, 0) &&
                   uirep_ap_rotated == rotated + 1 && uirep_refused == refused + 1);
            assert(!uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1,
                                        (uint64_t)(uintptr_t)test_uirep_lost, (uint64_t)(uintptr_t)off, 1, 0,
                                        3, 0, 0) &&
                   uirep_ap_unnamed == unnamed + 1 && uirep_refused == refused + 2);
            assert(!uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1,
                                        (uint64_t)(uintptr_t)test_uirep_noid, (uint64_t)(uintptr_t)off, 1, 0,
                                        3, 0, 0) &&
                   uirep_refused == refused + 3);
            assert(!uirep_call_ap_start((uint64_t)(uintptr_t)test_uirep_p1, 0, (uint64_t)(uintptr_t)off, 1, 0,
                                        3, 0, 0) &&
                   uirep_refused == refused + 4);
            assert(uirep_queue_count == 2 && !test_uirep_call_count);
            {
                char text[1024];
                assert(uirep_refusals_text(text, sizeof(text)));
                assert(strstr(text,
                              ":AutopilotStart:rotated:no_portable/id=7a04/class=zone/macro=-/sector=7a03"));
                assert(strstr(text,
                              ":AutopilotStart:unmapped:no_portable/id=7a05/class=zone/macro=-/sector=none"));
                assert(strstr(text, ":AutopilotStart:unmapped:no_runtime_id/class=-/macro=-"));
                assert(strstr(text, ":AutopilotStart:unmapped:null"));
            }
            {
                char status[2048];
                assert(uirep_status(status, sizeof(status)) > 0 && strstr(status, " ap_place=") &&
                       strstr(status, "last_ap="));
            }
            /* other component arguments say why too (RequestDockAt's I: a runtime ID nobody has) */
            assert(!uirep_call_dockat(0x9999, 0, 0, 0, 0, 0, 0, 0));
            {
                char text[256];
                assert(uirep_refusals_text(text, sizeof(text)) &&
                       strstr(text, ":RequestDockAt:unmapped:gone/id=9999"));
            }
            uirep_ui_depth = 0;
            /* On the wire, applied in slot 2's scope: the sector and the place, on every client alike */
            length = uirep_take(315, UIREP_SECTION_MAX, section);
            assert(length && section[3] == 2 && !uirep_queue_count);
            assert(uirep_stage(2, section, length, 316, &why));
            memset(test_uirep_call_vector, 0, 16);
            test_uirep_call_count = 0;
            assert(uirep_frame(318, &why) && test_uirep_count('K') == 2);
            /* the last applied: the rotated target without an offset, at its position */
            {
                const float want[4] = {100.0f, 200.0f, 300.0f, 0.0f};
                assert(test_uirep_call_args[1] == (uint64_t)(uintptr_t)test_uirep_sector &&
                       !memcmp(test_uirep_call_vector, want, 16));
            }
            uirep_fn.class_of = NULL;
            uirep_fn.context = NULL;
            uirep_fn.position = NULL;
        }
        /* The receipt: autopilot on and the weapon groups, from the canonical bank for slot 1 and slot 2's store. */
        {
            static __attribute__((aligned(16))) unsigned char ship1[0x700], ship2[0x700];
            pilot_slot saved_slots[2];
            memcpy(saved_slots, pilot_slots, sizeof(saved_slots));
            pilot_slots[0].resolved = pilot_slots[1].resolved = 1;
            pilot_slots[0].object = ship1;
            pilot_slots[1].object = ship2;
            *(int32_t *)(ship1 + UIREP_GROUP_PRIMARY) = 0;
            *(int32_t *)(ship1 + UIREP_GROUP_PRIMARY + 4) = 1;
            *(int32_t *)(ship2 + UIREP_GROUP_PRIMARY) = 2;
            *(int32_t *)(ship2 + UIREP_GROUP_PRIMARY + 4) = -1;
            *(uint64_t *)(region + UIREP_AUTOPILOT) = 0x1234;
            pslots[2].length = pslot_store_init(pslots[2].store);
            unsigned at = test_pslot_store_offset(UIREP_AUTOPILOT);
            memset(pslots[2].store + at, 0, 8);
            char text[192];
            assert(uirep_frame_text(text, sizeof(text)) && strstr(text, "/1/0.1,") &&
                   strstr(text, "/0/2.-1"));
            *(uint64_t *)(pslots[2].store + at) = 7;
            assert(uirep_frame_text(text, sizeof(text)) && strstr(text, "/1/2.-1"));
            uirep_families = UIREP_FAMILY_TRAVEL;
            assert(uirep_frame_text(text, sizeof(text)) && !strstr(text, "/1/0.1"));
            uirep_families = UIREP_FAMILIES & ~UIREP_FAMILY_FLIGHT;
            memcpy(pilot_slots, saved_slots, sizeof(saved_slots));
            *(uint64_t *)(region + UIREP_AUTOPILOT) = 0;
            pslots[2].length = 0;
        }
        /* The flight family: flight assist on the player (the singleton's at the capture; slot 2's own, P_2, in its scope at
         * the apply), the HUD's own-ship buttons by their number. Captured in the UI, nothing runs here; on the wire, staged,
         * applied in slot 2's scope; refused on the wire without the family. Its receipt part: assist and drones armed. */
        {
            uirep_families = UIREP_FAMILY_FLIGHT;
            uirep_queue_head = uirep_queue_count = 0;
            test_uirep_call_count = 0;
            assert(uirep_call_fassist((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 55 &&
                   test_uirep_count('K') == 1); /* outside: X4's own */
            uirep_ui_depth = 1;
            test_uirep_call_count = 0;
            assert(uirep_call_fassist((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 1 &&
                   uirep_call_turret_mode(3, 0, 0, 0, 0, 0, 0, 0) == 1 &&
                   uirep_call_turret_missile(1, 0, 0, 0, 0, 0, 0, 0) == 1 &&
                   uirep_call_drones(2, 0, 0, 0, 0, 0, 0, 0) == 1 &&
                   uirep_call_drone_mode(3, 0, 0, 0, 0, 0, 0, 0) == 1);
            assert(!test_uirep_call_count && uirep_queue_count == 5);
            {
                LONG64 refused =
                        uirep_refused; /* another player than the singleton: refused, nothing queued */
                assert(!uirep_call_fassist((uint64_t)(uintptr_t)test_uirep_ship, 0, 0, 0, 0, 0, 0, 0) &&
                       uirep_refused == refused + 1 && uirep_queue_count == 5);
                char text[256];
                assert(uirep_refusals_text(text, sizeof(text)) &&
                       strstr(text, "FlightAssistToggle:not_the_player"));
            }
            uirep_ui_depth = 0;
            length = uirep_take(320, UIREP_SECTION_MAX, section);
            assert(length && section[3] == 5 && !uirep_queue_count);
            {
                uint16_t c16 = 0;
                const char *w = "";
                assert(uirep_section_ok(2, section, length, &c16, &w));
                uirep_families = UIREP_FAMILY_WEAPONS;
                assert(!uirep_section_ok(2, section, length, &c16, &w) && !strcmp(w, "ui_call"));
                uirep_families = UIREP_FAMILY_FLIGHT;
            }
            assert(uirep_stage(2, section, length, 321, &why));
            LONG64 applied = uirep_calls_applied;
            assert(uirep_frame(323, &why) && uirep_calls_applied == applied + 5 &&
                   test_uirep_count('K') == 5);
            static const uint64_t args[5] = {0, 3, 1, 2, 3};
            for (unsigned i = 0, j = 0; i < test_uirep_call_count; i++) {
                if (test_uirep_calls[i].what != 'K') {
                    continue;
                }
                assert(test_uirep_calls[i].scope == 2 && test_uirep_calls[i].a == test_uirep_player);
                assert(test_uirep_calls[i].b ==
                       (j ? args[j]
                          : (uint64_t)(uintptr_t)test_uirep_player)); /* the player argument is slot 2's */
                ++j;
            }
            /* Slot 1 canonical: the singleton's own player, no scope. */
            uirep_ui_depth = 1;
            assert(uirep_call_fassist((uint64_t)(uintptr_t)test_uirep_p1, 0, 0, 0, 0, 0, 0, 0) == 1);
            uirep_ui_depth = 0;
            length = uirep_take(330, UIREP_SECTION_MAX, section);
            assert(uirep_stage(1, section, length, 331, &why));
            test_uirep_call_count = 0;
            assert(uirep_frame(333, &why) && test_uirep_count('K') == 1 &&
                   test_uirep_calls[0].a == test_uirep_p1 &&
                   test_uirep_calls[0].b == (uint64_t)(uintptr_t)test_uirep_p1 &&
                   !test_uirep_calls[0].scope && !test_uirep_count('{'));
            static __attribute__((aligned(16))) unsigned char ship1[0x700], ship2[0x700];
            pilot_slot saved_slots[2];
            memcpy(saved_slots, pilot_slots, sizeof(saved_slots));
            pilot_slots[0].resolved = pilot_slots[1].resolved = 1;
            pilot_slots[0].object = ship1;
            pilot_slots[1].object = ship2;
            test_uirep_p1[UIREP_PLAYER_ASSIST] = 1;
            test_uirep_player[UIREP_PLAYER_ASSIST] = 0;
            ship1[UIREP_SHIP_DRONES + 1] = 1;
            ship2[UIREP_SHIP_DRONES + 2] = 1;
            char text[256];
            assert(uirep_frame_text(text, sizeof(text)) && strstr(text, "|0/0/f1.010,0/0/f0.001"));
            test_uirep_player[UIREP_PLAYER_ASSIST] = 1;
            assert(uirep_frame_text(text, sizeof(text)) && strstr(text, ",0/0/f1.001"));
            uirep_families = UIREP_FAMILY_TRAVEL;
            assert(uirep_frame_text(text, sizeof(text)) && !strstr(text, "/f"));
            memcpy(pilot_slots, saved_slots, sizeof(saved_slots));
            test_uirep_p1[UIREP_PLAYER_ASSIST] = 0;
            test_uirep_player[UIREP_PLAYER_ASSIST] = 0;
            /* Deployables (the flight family): the launching ship as a reference, the macro's name. Captured in the UI,
             * nothing runs here; a ship without an identity or a name too long is refused; on the wire, staged, applied in
             * slot 2's scope with the ship resolved and the name as sent; refused on the wire without the family. */
            {
                static const char *const macros[5] = {
                        "eq_arg_satellite_01_macro", "eq_arg_satellite_02_macro",
                        "eq_arg_resourceprobe_01_macro", "weapon_gen_mine_01_macro",
                        "ship_gen_xs_lasertower_01_a_macro"};
                for (unsigned i = UIREP_H_LAUNCH_LASERTOWER; i <= UIREP_H_LAUNCH_SATELLITE; i++) {
                    uirep_fn.forward[i] = test_uirep_call_str_fwd;
                }
                uirep_families = UIREP_FAMILY_FLIGHT;
                uirep_queue_head = uirep_queue_count = 0;
                test_uirep_call_count = 0;
                assert(uirep_call_launch_satellite(0x7001, (uint64_t)(uintptr_t)macros[0], 0, 0, 0, 0, 0,
                                                   0) == 55 &&
                       test_uirep_count('K') == 1); /* outside: X4's own */
                uirep_ui_depth = 1;
                test_uirep_call_count = 0;
                assert(uirep_call_launch_satellite(0x7001, (uint64_t)(uintptr_t)macros[0], 0, 0, 0, 0, 0,
                                                   0) == 1 &&
                       uirep_call_launch_navbeacon(0x7001, (uint64_t)(uintptr_t)macros[1], 0, 0, 0, 0, 0,
                                                   0) == 1 &&
                       uirep_call_launch_probe(0x7001, (uint64_t)(uintptr_t)macros[2], 0, 0, 0, 0, 0, 0) ==
                               1 &&
                       uirep_call_launch_mine(0x7001, (uint64_t)(uintptr_t)macros[3], 0, 0, 0, 0, 0, 0) == 1);
                assert(!test_uirep_call_count && uirep_queue_count == 4);
                {
                    LONG64 refused = uirep_refused;
                    static char longname[UIREP_STRING_MAX + 2];
                    memset(longname, 'm', sizeof(longname) - 1);
                    assert(!uirep_call_launch_satellite(0x9999, (uint64_t)(uintptr_t)macros[0], 0, 0, 0, 0, 0,
                                                        0) &&
                           uirep_refused == refused + 1);
                    assert(!uirep_call_launch_mine(0x7001, (uint64_t)(uintptr_t)longname, 0, 0, 0, 0, 0, 0) &&
                           uirep_refused == refused + 2);
                    assert(!uirep_call_launch_lasertower(0x7001, 0, 0, 0, 0, 0, 0, 0) &&
                           uirep_refused == refused + 3 && uirep_queue_count == 4);
                    char text[512];
                    assert(uirep_refusals_text(text, sizeof(text)) &&
                           strstr(text, "LaunchSatellite:unmapped") && strstr(text, "LaunchMine:string") &&
                           strstr(text, "LaunchLaserTower:string"));
                }
                uirep_ui_depth = 0;
                length = uirep_take(340, UIREP_SECTION_MAX, section);
                assert(length && section[3] == 4 && !uirep_queue_count);
                {
                    uint16_t c16 = 0;
                    const char *w = "";
                    assert(uirep_section_ok(2, section, length, &c16, &w));
                    uirep_families = UIREP_FAMILY_WEAPONS;
                    assert(!uirep_section_ok(2, section, length, &c16, &w) && !strcmp(w, "ui_call"));
                    uirep_families = UIREP_FAMILY_FLIGHT;
                }
                assert(uirep_stage(2, section, length, 341, &why));
                {
                    LONG64 applied = uirep_calls_applied;
                    test_uirep_call_string[0] = 0;
                    assert(uirep_frame(343, &why) && uirep_calls_applied == applied + 4 &&
                           test_uirep_count('K') == 4);
                }
                for (unsigned i = 0; i < test_uirep_call_count; i++) {
                    if (test_uirep_calls[i].what == 'K') {
                        assert(test_uirep_calls[i].scope == 2 && test_uirep_calls[i].b == 0x7001);
                    }
                }
                assert(!strcmp(test_uirep_call_string, macros[3]) && test_uirep_call_args[0] == 0x7001);
                /* A laser tower from slot 1: canonical, no scope. */
                uirep_ui_depth = 1;
                stats.slot = 1;
                assert(uirep_call_launch_lasertower(0x7001, (uint64_t)(uintptr_t)macros[4], 0, 0, 0, 0, 0,
                                                    0) == 1);
                uirep_ui_depth = 0;
                length = uirep_take(350, UIREP_SECTION_MAX, section);
                assert(uirep_stage(1, section, length, 351, &why));
                test_uirep_call_count = 0;
                assert(uirep_frame(353, &why) && test_uirep_count('K') == 1 && !test_uirep_calls[0].scope &&
                       !test_uirep_count('{') && !strcmp(test_uirep_call_string, macros[4]));
                stats.slot = 2;
                for (unsigned i = UIREP_H_LAUNCH_LASERTOWER; i <= UIREP_H_LAUNCH_SATELLITE; i++) {
                    uirep_fn.forward[i] = test_uirep_call_fwd;
                }
            }
            /* A named ship's settings (the flight family): ids, bools, strings, a word, and the turret group's context, a
             * component or 0 ('i'): 0 travels as 0, a component as a reference, one without an identity is refused. */
            {
                uirep_families = UIREP_FAMILY_FLIGHT;
                uirep_queue_head = uirep_queue_count = 0;
                test_uirep_call_count = 0;
                uirep_ui_depth = 1;
                assert(uirep_call_weapon_armed(0x7001, 1, 0, 0, 0, 0, 0, 0) == 1 &&
                       uirep_call_turrets_mode(0x7001, (uint64_t)(uintptr_t)"defend", 0, 0, 0, 0, 0, 0) ==
                               1 &&
                       uirep_call_tgroup_armed(0x7001, 0, (uint64_t)(uintptr_t)"..",
                                               (uint64_t)(uintptr_t)"group_front", 1, 0, 0, 0) == 1 &&
                       uirep_call_tgroup_mode(0x7001, 0x7001, (uint64_t)(uintptr_t)"..",
                                              (uint64_t)(uintptr_t)"group_back",
                                              (uint64_t)(uintptr_t)"attackenemies", 0, 0, 0) == 1 &&
                       uirep_call_drop_cargo(0x7001, (uint64_t)(uintptr_t)"energycells", 0x01020304, 0, 0, 0,
                                             0, 0) == 1);
                assert(!test_uirep_call_count && uirep_queue_count == 5);
                {
                    LONG64 refused = uirep_refused;
                    assert(!uirep_call_tgroup_armed(0x7001, 0x9999, (uint64_t)(uintptr_t)"..",
                                                    (uint64_t)(uintptr_t)"g", 1, 0, 0, 0) &&
                           uirep_refused == refused + 1);
                    assert(!uirep_call_self_destruct(0x9999, 0, 0, 0, 0, 0, 0, 0) &&
                           uirep_refused == refused + 2 && uirep_queue_count == 5);
                    char text[512];
                    assert(uirep_refusals_text(text, sizeof(text)) &&
                           strstr(text, "SetTurretGroupArmed:unmapped") &&
                           strstr(text, "SelfDestructComponent:unmapped"));
                }
                uirep_ui_depth = 0;
                length = uirep_take(360, UIREP_SECTION_MAX, section);
                assert(length && section[3] == 5 && !uirep_queue_count);
                {
                    uint16_t c16 = 0;
                    const char *w = "";
                    assert(uirep_section_ok(2, section, length, &c16, &w));
                    unsigned char bad[UIREP_SECTION_MAX];
                    memcpy(bad, section, length);
                    bad[5] -= 1;
                    assert(!uirep_section_ok(2, bad, length, &c16, &w) && !strcmp(w, "ui_call"));
                }
                assert(uirep_stage(2, section, length, 361, &why));
                {
                    LONG64 applied = uirep_calls_applied;
                    test_uirep_call_count = 0;
                    assert(uirep_frame(363, &why) && uirep_calls_applied == applied + 5 &&
                           test_uirep_count('K') == 5);
                }
                {
                    unsigned j = 0;
                    static const uint64_t second[5] = {
                            1, 0, 0, 0x7001,
                            0}; /* weapon_armed's bool; tgroup_armed's context 0; tgroup_mode's context */
                    for (unsigned i = 0; i < test_uirep_call_count; i++) {
                        if (test_uirep_calls[i].what == 'K') {
                            assert(test_uirep_calls[i].scope == 2 && test_uirep_calls[i].b == 0x7001);
                            ++j;
                        }
                    }
                    assert(j == 5);
                    (void)second;
                }
                /* the last call was the drop: container, ware, amount */
                assert(test_uirep_call_args[0] == 0x7001 &&
                       !strcmp((const char *)(uintptr_t)test_uirep_call_args[1], "energycells") &&
                       test_uirep_call_args[2] == 0x01020304);
                /* the group mode alone: its context arrives as the component, its three strings in their places */
                uirep_ui_depth = 1;
                assert(uirep_call_tgroup_mode(0x7001, 0x7001, (uint64_t)(uintptr_t)"p",
                                              (uint64_t)(uintptr_t)"g", (uint64_t)(uintptr_t)"m", 0, 0,
                                              0) == 1);
                uirep_ui_depth = 0;
                length = uirep_take(370, UIREP_SECTION_MAX, section);
                assert(uirep_stage(2, section, length, 371, &why));
                test_uirep_call_count = 0;
                assert(uirep_frame(373, &why) && test_uirep_count('K') == 1 &&
                       test_uirep_call_args[0] == 0x7001 && test_uirep_call_args[1] == 0x7001 &&
                       !strcmp((const char *)(uintptr_t)test_uirep_call_args[2], "p") &&
                       !strcmp((const char *)(uintptr_t)test_uirep_call_args[3], "g") &&
                       !strcmp((const char *)(uintptr_t)test_uirep_call_args[4], "m"));
                /* and with no context: 0 */
                uirep_ui_depth = 1;
                assert(uirep_call_tgroup_armed(0x7001, 0, (uint64_t)(uintptr_t)"p", (uint64_t)(uintptr_t)"g",
                                               1, 0, 0, 0) == 1);
                uirep_ui_depth = 0;
                length = uirep_take(380, UIREP_SECTION_MAX, section);
                assert(uirep_stage(2, section, length, 381, &why));
                test_uirep_call_count = 0;
                assert(uirep_frame(383, &why) && test_uirep_count('K') == 1 &&
                       test_uirep_call_args[0] == 0x7001 && !test_uirep_call_args[1] &&
                       test_uirep_call_args[4] == 1);
            }
            /* Another player's ship as the player's own object (manual test of 0.24.0): 0x7001 is slot 2's ship. On slot 1's
             * client its self-destruct, drop and turret calls on it are refused at capture (nothing runs, nothing queued); a
             * dock request at it passes (a container to dock at). On slot 2's client it is the own ship: captured. On the wire
             * a call on it in slot 1's section (a client that sent one anyway) is skipped by every client; slot 2's runs. */
            {
                pilot_slot saved_slots[2];
                memcpy(saved_slots, pilot_slots, sizeof(saved_slots));
                unsigned saved_capture = pstk_capture_slot;
                pilot_slots[0].object = NULL;
                pilot_slots[1].object = test_uirep_target;
                uirep_families = UIREP_FAMILY_FLIGHT | UIREP_FAMILY_DOCK;
                uirep_queue_head = uirep_queue_count = 0;
                test_uirep_call_count = 0;
                uirep_ui_depth = 1;
                pstk_capture_slot = 1;
                LONG64 refused = uirep_refused, other = uirep_other_ship_refused;
                assert(!uirep_call_self_destruct(0x7001, 0, 0, 0, 0, 0, 0, 0) &&
                       !uirep_call_drop_cargo(0x7001, (uint64_t)(uintptr_t)"energycells", 1, 0, 0, 0, 0, 0) &&
                       !uirep_call_turrets_armed(0x7001, 1, 0, 0, 0, 0, 0, 0));
                assert(uirep_refused == refused + 3 && uirep_other_ship_refused == other + 3 &&
                       !uirep_queue_count && !test_uirep_count('K'));
                {
                    char text[512];
                    assert(uirep_refusals_text(text, sizeof(text)) &&
                           strstr(text, "SelfDestructComponent:other_slot_ship") &&
                           strstr(text, "DropCargo:other_slot_ship") &&
                           strstr(text, "SetAllTurretsArmed:other_slot_ship"));
                }
                uirep_call_dockat(0x7001, 0, 0, 0, 0, 0, 0, 0);
                assert(uirep_queue_count == 1 && uirep_other_ship_refused == other + 3);
                uirep_queue_head = uirep_queue_count = 0;
                pstk_capture_slot = 2;
                assert(uirep_call_self_destruct(0x7001, 0, 0, 0, 0, 0, 0, 0) == 1 && uirep_queue_count == 1);
                uirep_ui_depth = 0;
                length = uirep_take(390, UIREP_SECTION_MAX, section);
                assert(length && uirep_stage(1, section, length, 391, &why));
                test_uirep_call_count = 0;
                {
                    LONG64 skipped = uirep_other_ship_skipped, applied = uirep_calls_applied;
                    assert(uirep_frame(393, &why) && !test_uirep_count('K') &&
                           uirep_other_ship_skipped == skipped + 1 && uirep_calls_applied == applied);
                }
                uirep_ui_depth = 1;
                assert(uirep_call_self_destruct(0x7001, 0, 0, 0, 0, 0, 0, 0) == 1);
                uirep_ui_depth = 0; /* slot 2's own, again */
                length = uirep_take(400, UIREP_SECTION_MAX, section);
                assert(length && uirep_stage(2, section, length, 401, &why));
                test_uirep_call_count = 0;
                assert(uirep_frame(403, &why) && test_uirep_count('K') == 1 &&
                       test_uirep_call_args[0] == 0x7001);
                {
                    char text[1024];
                    assert(uirep_status(text, sizeof(text)) > 0 && strstr(text, " other_ship="));
                }
                memcpy(pilot_slots, saved_slots, sizeof(saved_slots));
                pstk_capture_slot = saved_capture;
            }
            uirep_families = UIREP_FAMILIES & ~UIREP_FAMILY_FLIGHT;
            test_uirep_call_count = 0;
        }
        /* The stock record: dock and weapon keys replayed, the autopilot and the guidance key run here, all off without
         * their family. */
        assert(pstk_verdict_slot(PSTK_ACTION, 0xaf, 2) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_ACTION, 0xd3, 2) == PSTK_REPLAY);
        assert(pstk_verdict_slot(PSTK_ACTION, 0x8c, 2) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_ACTION, 0x9e, 1) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_ACTION, 0x9, 2) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_ACTION, 0x141, 2) == PSTK_REPLAY);
        assert(pstk_verdict_slot(PSTK_ACTION, 0xb3, 2) == PSTK_LOCAL &&
               pstk_verdict_slot(PSTK_ACTION, 0x13f, 2) == PSTK_LOCAL);
        uirep_families = UIREP_FAMILY_TRAVEL;
        assert(pstk_verdict(PSTK_ACTION, 0x13f) == PSTK_REFUSE &&
               pstk_verdict(PSTK_ACTION, 0xaf) == PSTK_REFUSE &&
               pstk_verdict(PSTK_ACTION, 0x8c) == PSTK_REFUSE &&
               pstk_verdict(PSTK_ACTION, 0xb3) == PSTK_REFUSE);
        uirep_families = saved_families;
        memset(region + PNAT_UNIVERSE, 0, 8);
        test_uirep_universe = NULL;
        for (unsigned i = UIREP_H_CLEAR; i < UIREP_HOOKS; i++) {
            uirep_fn.forward[i] = test_uirep_forward;
        }
    }
    /* The queue editor (family queue): captured in the UI as Lua-run events in call order; a create answers with the
     * index it predicts (queue length + 1 + creates in flight); applied, X4's index becomes the alias the slot's events
     * captured before it applied are mapped through; gone and slot ships run nothing, the same everywhere. */
    {
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
        unsigned saved_families = uirep_families, saved_capture = pstk_capture_slot;
        uirep_families = UIREP_FAMILY_QUEUE;
        pstk_capture_slot = 2;
        uirep_queue_reset();
        uirep_num_orders_override = test_uirep_num_orders;
        test_uirep_orders = 3;
        test_uirep_queue_answer = 9;
        for (unsigned i = UIREP_H_CREATE3; i <= UIREP_H_DEPLOY; i++) {
            uirep_fn.forward[i] = test_uirep_queue_fwd;
        }
        uirep_fn.forward[UIREP_H_LOOP] = uirep_fn.forward[UIREP_H_LOOP_CURRENT] = test_uirep_queue_fwd;
        const uint64_t wait = (uint64_t)(uintptr_t)"Wait", move = (uint64_t)(uintptr_t)"MoveWait";
        /* Outside the local phases X4's own. */
        assert(uirep_guard_create3(0x7001, move, 0, 0, 0, 0, 0, 0) == 9 && test_uirep_count('Q') == 1 &&
               !uirep_queue_count);
        uirep_ui_depth = 1;
        test_uirep_call_count = 0;
        assert(uirep_guard_create3(0x7001, move, 0, 0, 0, 0, 0, 0) == 4 &&
               uirep_guard_create3(0x7001, wait, 0, 0, 0, 0, 0, 0) == 5); /* 3 + 1, then one in flight */
        assert(uirep_guard_create3(0x7001, wait, 1, 0, 0, 0, 0, 0) ==
               0); /* the planned default order: not in the queue */
        assert(uirep_guard_enable(0x7001, 4, 0, 0, 0, 0, 0, 0) == 1);
        assert(uirep_guard_adjust(0x7001, 5, 1, 1, 0, 1, 0, 0) == 9 && test_uirep_count('Q') == 1 &&
               test_uirep_call_args[5] == 1); /* check only: a query */
        assert(uirep_guard_adjust(0x7001, 5, 1, 1, 0, 0, 0, 0) == 9 && test_uirep_count('Q') == 2 &&
               test_uirep_call_args[5] == 1); /* predicted by the query */
        assert(uirep_guard_reset(0x7001, 4, 1, 0, 0, 0, 0, 0) == 0 &&
               uirep_guard_loop(0x7001, 4, 0, 0, 0, 0, 0, 0) == 9 && test_uirep_count('Q') == 3);
        assert(!test_uirep_queue_strings && uirep_queue_count == 7 && uirep_q_captured == 7 &&
               uirep_q_captured_creates == 2);
        /* Refused, nothing runs, nothing queued: unknown, a slot ship, a long definition. */
        {
            LONG64 refused = uirep_refused;
            unsigned char *saved_object = pilot_slots[1].object;
            static char longdef[UIREP_STRING_MAX + 2];
            memset(longdef, 'x', sizeof(longdef) - 1);
            assert(!uirep_guard_create3(0x9999, move, 0, 0, 0, 0, 0, 0) &&
                   !uirep_guard_create3(0x7001, (uint64_t)(uintptr_t)longdef, 0, 0, 0, 0, 0, 0));
            /* the capturing slot's own ship while its player holds a post on it (slot 2 seated in it) */
            uirep_post_ship_test = test_uirep_post_ship;
            memset(test_uirep_post, 0, sizeof(test_uirep_post));
            test_uirep_post[2] = test_uirep_target;
            pilot_slots[1].object = test_uirep_target;
            assert(!uirep_guard_enable(0x7001, 4, 0, 0, 0, 0, 0, 0));
            pilot_slots[1].object = saved_object;
            char text[512];
            assert(uirep_refused == refused + 3 && uirep_refusals_text(text, sizeof(text)) &&
                   strstr(text, "CreateOrder3:unmapped") && strstr(text, "CreateOrder3:string") &&
                   strstr(text, "EnableOrder:slot_ship"));
            assert(uirep_queue_count == 7 && test_uirep_count('Q') == 3);
            /* Another player's ship, seated or not: refused (slot 1's ship, captured by slot 2). */
            {
                unsigned char *saved0 = pilot_slots[0].object;
                test_uirep_post[2] = NULL;
                pilot_slots[0].object = test_uirep_target;
                assert(!uirep_guard_enable(0x7001, 4, 0, 0, 0, 0, 0, 0));
                pilot_slots[0].object = saved0;
            }
            /* No player's ship, but another player at one of its consoles (slot 1 at a post aboard): refused too. */
            test_uirep_post[1] = test_uirep_target;
            assert(!uirep_guard_enable(0x7001, 4, 0, 0, 0, 0, 0, 0));
            test_uirep_post[1] = NULL;
            assert(uirep_refused == refused + 5 && uirep_queue_count == 7 && test_uirep_count('Q') == 3);
        }
        uirep_ui_depth = 0;
        /* On the wire: Lua-run (no scope, nothing native), its length checked, the family required. */
        length = uirep_take(400, UIREP_SECTION_MAX, section);
        assert(length && section[3] == 7);
        {
            uint16_t c16 = 0;
            const char *w = "";
            assert(uirep_section_ok(2, section, length, &c16, &w));
            unsigned char bad[UIREP_SECTION_MAX];
            memcpy(bad, section, length);
            bad[5] -= 1;
            assert(!uirep_section_ok(2, bad, length, &c16, &w) && !strcmp(w, "ui_queue"));
            uirep_families = UIREP_FAMILY_ORDERS;
            assert(!uirep_section_ok(2, section, length, &c16, &w) && !strcmp(w, "ui_queue"));
            uirep_families = UIREP_FAMILY_QUEUE;
        }
        assert(uirep_stage(2, section, length, 401, &why));
        test_uirep_call_count = 0;
        assert(uirep_frame(403, &why) && uirep_frame_events == 7 && !test_uirep_call_count);
        /* Applied in call order (the Lua core hands each to gate.ui_replay_queue_run): X4 puts the creates at 6 and 7. */
        {
            char what[96];
            unsigned at = UIREP_HEAD;
            const unsigned char *events[7];
            unsigned lengths[7];
            for (unsigned i = 0; i < 7; i++) {
                assert(section[at] == UIREP_OP_QUEUE);
                events[i] = section + at + 2;
                lengths[i] = section[at + 1];
                at += 2u + section[at + 1];
            }
            test_uirep_queue_strings = 1;
            test_uirep_queue_answer = 6;
            assert(uirep_queue_run(2, events[0], lengths[0], what, sizeof(what)) == 1 &&
                   !strcmp(what, "CreateOrder3=6/4") && !strcmp(test_uirep_queue_string, "MoveWait"));
            test_uirep_queue_answer = 7;
            assert(uirep_queue_run(2, events[1], lengths[1], what, sizeof(what)) == 1 &&
                   !strcmp(what, "CreateOrder3=7/5"));
            test_uirep_queue_answer = 0;
            assert(uirep_queue_run(2, events[2], lengths[2], what, sizeof(what)) == 1 &&
                   uirep_q_applied[1] == 2);
            test_uirep_queue_strings = 0;
            test_uirep_queue_answer = 1;
            assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[1] == 6 && !strcmp(what, "EnableOrder=1"));
            assert(uirep_queue_run(2, events[4], lengths[4], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[1] == 7 && test_uirep_call_args[2] == 1 &&
                   test_uirep_call_args[3] == 1 &&
                   !test_uirep_call_args[5]); /* the call itself, not the query */
            assert(uirep_queue_run(2, events[5], lengths[5], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[1] == 6 && test_uirep_call_args[2] == 1 &&
                   !strcmp(what, "ResetOrder"));
            assert(uirep_queue_run(2, events[6], lengths[6], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[1] == 6);
            assert(uirep_q_calls == 7 && uirep_q_creates == 2 && uirep_q_moved == 2 && uirep_q_mapped == 4);
            /* Another slot's index is its own; an event captured after the creates applied means what it says. */
            assert(uirep_q_map(1, 0x7001, 4, 0) == 4 && uirep_q_map(2, 0x7001, 4, 1) == 4 &&
                   uirep_q_map(2, 0x7001, 5, 1) == 7 &&
                   uirep_q_map(2, 0x7002, 4, 0) == 4); /* one more mapped: 5 */
            /* Captured now: nothing in flight (both applied), seen 2: its 4 is today's 4. */
            uirep_ui_depth = 1;
            assert(uirep_q_own_applied() == 2 && uirep_guard_create3(0x7001, wait, 0, 0, 0, 0, 0, 0) == 4 &&
                   uirep_guard_enable(0x7001, 4, 0, 0, 0, 0, 0, 0) == 1);
            uirep_ui_depth = 0;
            length = uirep_take(410, UIREP_SECTION_MAX, section);
            assert(length && section[3] == 2);
            test_uirep_queue_answer = 4;
            assert(uirep_queue_run(2, section + UIREP_HEAD + 2, section[UIREP_HEAD + 1], what,
                                   sizeof(what)) == 1 &&
                   uirep_q_applied[1] == 3);
            at = UIREP_HEAD + 2u + section[UIREP_HEAD + 1];
            assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[1] == 4 && uirep_q_mapped == 5);
            /* Gone: nothing runs, the create is numbered all the same; a bad length stops. */
            unsigned char gone[64];
            unsigned n = 0;
            gone[n++] = UIREP_H_CREATE3;
            gone[n++] = 0;
            gone[n++] = 0;
            uirep_put_ref(gone + n, 0x9999);
            n += UIREP_REF;
            gone[n++] = 4;
            memcpy(gone + n, "Wait", 4);
            n += 4;
            gone[n++] = 0;
            gone[n++] = 0;
            gone[n++] = 0;
            gone[n++] = 9;
            gone[n++] = 0;
            gone[n++] = 0;
            gone[n++] = 0;
            LONG64 calls = uirep_q_calls;
            assert(uirep_queue_run(2, gone, n, what, sizeof(what)) == 0 &&
                   !strcmp(what, "CreateOrder3 gone") && uirep_q_calls == calls && uirep_q_applied[1] == 4 &&
                   uirep_q_skipped == 1 && uirep_q_map(2, 0x9999, 9, 0) == 0);
            assert(uirep_queue_run(2, gone, n - 1, what, sizeof(what)) == -1 && !strcmp(what, "decode"));
            /* Its ship's ID is another object's here: gone too, as at the sender, where that ship has ended. */
            const LONG64 strangers = uirep_strangers;
            test_uirep_portable_salt = 1;
            assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 0 &&
                   !strcmp(what, "EnableOrder gone") && uirep_q_calls == calls && uirep_q_skipped == 2 &&
                   uirep_strangers == strangers + 1);
            uirep_strangers = strangers;
            test_uirep_portable_salt = 0;
            /* Another player's ship runs nothing, the same everywhere; the slot's own while its player holds a post on it
             * neither, and on foot it runs (playtest of 7 Dec: player 1's own ship's orders refused while it walked). */
            unsigned char *saved_object = pilot_slots[0].object, *saved_object2 = pilot_slots[1].object;
            pilot_slots[0].object = test_uirep_target;
            assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 0 &&
                   !strcmp(what, "EnableOrder slot_ship"));
            pilot_slots[0].object = saved_object;
            char status[1024];
            assert(uirep_status(status, sizeof(status)) &&
                   strstr(status, "queue=9/9/3 creates=4 mapped=6 moved=3"));
            LONG64 calls2 = uirep_q_calls, skipped2 = uirep_q_skipped;
            pilot_slots[1].object = test_uirep_target;
            test_uirep_post[2] = test_uirep_target;
            assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 0 &&
                   !strcmp(what, "EnableOrder slot_ship"));
            test_uirep_post[2] = NULL;
            test_uirep_queue_answer = 1;
            assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 1 &&
                   !strcmp(what, "EnableOrder=1"));
            assert(uirep_queue_run(1, events[3], lengths[3], what, sizeof(what)) == 0 &&
                   !strcmp(what, "EnableOrder slot_ship")); /* slot 1's click on it */
            pilot_slots[1].object = saved_object2;
            uirep_post_ship_test = NULL;
            assert(uirep_q_calls == calls2 + 1 && uirep_q_skipped == skipped2 + 2);
            /* Ended by X4, but still in this PC's ID table: gone, its identity lost or not. */
            for (unsigned lost = 0; lost < 2; lost++) {
                test_uirep_portable_salt = lost;
                test_uirep_target[0xd3] = 2;
                assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 0 &&
                       !strcmp(what, "EnableOrder gone") && uirep_q_calls == calls2 + 1);
            }
            test_uirep_target[0xd3] = 0;
            test_uirep_portable_salt = 0;
            /* A ship of player 1's company, while player 2 has their own: nothing of player 2's runs on it, at the apply on
             * every client; X4 itself would clear its queue for them (30 Dec, Mimic Repeat Orders). Their own company's
             * runs, and in one shared company (nothing settled) every ship's. */
            {
                void *(*const owner_was)(void *) = uitrade_owner_fn;
                unsigned char *(*const anchor_was)(void) = fpres_anchor_test;
                unsigned char *const node = test_uirep_companies, *const theirs = node + FPRES_N_FACTION;
                memset(test_uirep_companies, 0, sizeof(test_uirep_companies));
                test_uirep_company(theirs, "x4lan_player2");
                memcpy(node + FPRES_N_KEY, theirs + FPRES_F_HASH, 8);
                memcpy(test_uirep_anchor() + FPRES_N_LEFT, &node, 8);
                test_uirep_company(test_uirep_companies + 0x200, "player");
                fpres_anchor_test = test_uirep_anchor;
                uitrade_owner_fn = test_uirep_owner;
                test_uirep_owned_by = test_uirep_companies + 0x200;
                assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 1);
                assert(uitrade_company_keep(2, "x4lan_player2") == 1);
                calls2 = uirep_q_calls;
                assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 0 &&
                       !strcmp(what, "EnableOrder friends_ship") && uirep_q_calls == calls2);
                test_uirep_owned_by = theirs;
                assert(uirep_queue_run(2, events[3], lengths[3], what, sizeof(what)) == 1 &&
                       !strcmp(what, "EnableOrder=1") && uirep_q_calls == calls2 + 1);
                assert(uitrade_company_keep(2, "") == 1);
                uitrade_owner_fn = owner_was;
                fpres_anchor_test = anchor_was;
            }
        }
        uirep_num_orders_override = NULL;
        uirep_queue_reset();
        uirep_families = saved_families;
        pstk_capture_slot = saved_capture;
        for (unsigned i = UIREP_H_CLEAR; i < UIREP_HOOKS; i++) {
            uirep_fn.forward[i] = test_uirep_forward;
        }
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
    }
    /* Sectors with owners: an index alone is another order on another client. The event carries the name of the order
     * it means; that order is found where it stands now, and when it is over nothing is done, with the same answer. */
    {
        const uint64_t ship = 28673;
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        unsigned saved_families = uirep_families, saved_capture = pstk_capture_slot;
        uirep_families = UIREP_FAMILY_QUEUE;
        pstk_capture_slot = 2;
        uirep_queue_reset();
        uirep_order_fn.name = test_uirep_order_name;
        uirep_order_fn.place = test_uirep_order_place;
        const uint64_t mine = UINT64_C(0x0200000000078005);
        test_uirep_order_names[0] = 71;
        test_uirep_order_names[1] = mine;
        test_uirep_order_names[2] = 73;
        uirep_fn.forward[UIREP_H_ENABLE] = uirep_fn.forward[UIREP_H_ADJUST] = test_uirep_queue_fwd;
        test_uirep_queue_answer = 1;
        uirep_ui_depth = 1;
        assert(uirep_guard_enable(ship, 2, 0, 0, 0, 0, 0, 0) == 1 &&
               uirep_guard_adjust(ship, 3, 2, 1, 0, 0, 0, 0) == 1 &&
               uirep_guard_enable(ship, 6, 0, 0, 0, 0, 0, 0) == 1); /* no order stands there */
        uirep_ui_depth = 0;
        assert(uirep_queue_count == 3);
        length = uirep_take(430, UIREP_SECTION_MAX, section);
        assert(length && section[3] == 3);
        uint16_t c16 = 0;
        const char *w = "";
        assert(uirep_section_ok(2, section, length, &c16, &w));
        const unsigned char *events[3];
        unsigned lengths[3], at = UIREP_HEAD;
        for (unsigned i = 0; i < 3; i++) {
            events[i] = section + at + 2;
            lengths[i] = section[at + 1];
            at += 2u + section[at + 1];
        }
        assert(events[0][0] == (UIREP_H_ENABLE | UIREP_Q_NAMED) &&
               events[1][0] == (UIREP_H_ADJUST | UIREP_Q_NAMED) && events[2][0] == UIREP_H_ENABLE);
        /* The names count in the length; an event whose arguments have no index has none. */
        assert(uirep_queue_length(events[0], lengths[0]) == lengths[0] &&
               lengths[0] == lengths[2] + 8 && !uirep_queue_length(events[0], lengths[0] - 1));
        {
            unsigned char bad[64] = {UIREP_H_FAILURE_DEFAULT | UIREP_Q_NAMED};
            assert(!uirep_queue_length(bad, sizeof(bad)));
        }
        char what[96];
        test_uirep_call_count = 0;
        assert(uirep_queue_run(2, events[0], lengths[0], what, sizeof(what)) == 1 &&
               test_uirep_call_args[1] == 2 && !uirep_q_mapped);
        /* The first one has ended: the others stand one place higher. */
        test_uirep_order_names[0] = mine;
        test_uirep_order_names[1] = 73;
        test_uirep_order_names[2] = 0;
        assert(uirep_queue_run(2, events[0], lengths[0], what, sizeof(what)) == 1 &&
               test_uirep_call_args[1] == 1 && !strcmp(what, "EnableOrder=1") && uirep_q_mapped == 1);
        assert(uirep_queue_run(2, events[1], lengths[1], what, sizeof(what)) == 1 &&
               test_uirep_call_args[1] == 2 && test_uirep_call_args[2] == 1 && uirep_q_mapped == 3);
        /* It is over: X4 is not called, and the answer is the one of a client whose copy has it still. */
        test_uirep_order_names[0] = 73;
        test_uirep_order_names[1] = 0;
        const LONG64 calls = uirep_q_calls;
        assert(uirep_queue_run(2, events[0], lengths[0], what, sizeof(what)) == 1 &&
               !strcmp(what, "EnableOrder order_over") && uirep_q_calls == calls && uirep_q_over == 1);
        assert(uirep_queue_run(2, events[1], lengths[1], what, sizeof(what)) == 1 &&
               !strcmp(what, "AdjustOrder order_over") && uirep_q_calls == calls && uirep_q_over == 2);
        /* No name: the index as it is. */
        assert(uirep_queue_run(2, events[2], lengths[2], what, sizeof(what)) == 1 &&
               test_uirep_call_args[1] == 6);
        /* An index a create was promised at the click means the order that create made, wherever it stands. */
        uirep_q_alias *al = &uirep_q_aliases[uirep_q_alias_count++ % UIREP_Q_ALIASES];
        *al = (uirep_q_alias){.slot = 2, .ctl = ship, .predicted = 6, .real = 4, .seq = 9, .name = 73};
        assert(uirep_queue_run(2, events[2], lengths[2], what, sizeof(what)) == 1 &&
               test_uirep_call_args[1] == 1);
        al->name = 74;
        assert(uirep_queue_run(2, events[2], lengths[2], what, sizeof(what)) == 1 &&
               !strcmp(what, "EnableOrder order_over") && uirep_q_over == 3);
        /* A create of this client is in flight with that index: the order that stands there now is not meant. */
        test_uirep_order_names[0] = 71;
        test_uirep_order_names[1] = 72;
        assert(uirep_q_name(ship, 2) == 72);
        uirep_q_pending_ctl[1] = ship;
        uirep_q_pending_seq[1] = uirep_q_own_applied() + 1;
        uirep_q_pending_index[1] = 2;
        assert(!uirep_q_name(ship, 2) && uirep_q_name(ship, 1) == 71 && !uirep_q_name(ship, 0));
        memset(test_uirep_order_names, 0, sizeof(test_uirep_order_names));
        uirep_order_fn.name = x4sown_order_name;
        uirep_order_fn.place = x4sown_order_place;
        uirep_queue_reset();
        uirep_families = saved_families;
        pstk_capture_slot = saved_capture;
        uirep_fn.forward[UIREP_H_ENABLE] = uirep_fn.forward[UIREP_H_ADJUST] = test_uirep_forward;
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
    }
    /* The queue editor's failure rows (19 Dec): the X of a failed order (RemoveOrderFailure: its failure's
     * ID, a uint32_t, taken as it is: the register's upper half dropped, no index mapping) and the X of the
     * failed behaviour (RemoveDefaultOrderFailure): captured in the UI, run on every client. The guard
     * refused both before. */
    {
        const uint64_t ship = 28673; /* the queue test's ship (test_uirep_find knows it) */
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        unsigned saved_families = uirep_families, saved_capture = pstk_capture_slot;
        uirep_families = UIREP_FAMILY_QUEUE;
        pstk_capture_slot = 2;
        uirep_queue_reset();
        uirep_fn.forward[UIREP_H_FAILURE_REMOVE] = uirep_fn.forward[UIREP_H_FAILURE_DEFAULT] =
                test_uirep_queue_fwd;
        test_uirep_call_count = 0;
        uirep_ui_depth = 1;
        assert(uirep_guard_failure_remove(ship, (UINT64_C(3) << 40 | 5), 0, 0, 0, 0, 0, 0) == 0 &&
               uirep_guard_failure_default(ship, 0, 0, 0, 0, 0, 0, 0) == 0 && !test_uirep_count('Q') &&
               uirep_queue_count == 2 && uirep_q_captured == 2);
        uirep_ui_depth = 0;
        length = uirep_take(420, UIREP_SECTION_MAX, section);
        assert(length && section[3] == 2);
        char what[96];
        unsigned at = UIREP_HEAD;
        assert(section[at] == UIREP_OP_QUEUE && section[at + 2] == UIREP_H_FAILURE_REMOVE &&
               section[at + 1] == 3u + UIREP_REF + 4u);
        uirep_q_alias *al = &uirep_q_aliases[uirep_q_alias_count++ % UIREP_Q_ALIASES];
        *al = (uirep_q_alias){
                .slot = 2, .ctl = ship, .predicted = 5, .real = 8, .seq = 99}; /* no index: not mapped */
        assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
               test_uirep_call_args[0] == ship && test_uirep_call_args[1] == 5 &&
               !strcmp(what, "RemoveOrderFailure"));
        at += 2u + section[at + 1];
        assert(section[at] == UIREP_OP_QUEUE && section[at + 2] == UIREP_H_FAILURE_DEFAULT &&
               section[at + 1] == 3u + UIREP_REF);
        assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
               test_uirep_call_args[0] == ship && !strcmp(what, "RemoveDefaultOrderFailure"));
        assert(uirep_q_calls == 2 && test_uirep_count('Q') == 2);
        /* With the orders family alone the guard refuses them, as before. */
        uirep_families = UIREP_FAMILY_ORDERS;
        uirep_ui_depth = 1;
        LONG64 refused = uirep_guard_refused;
        assert(!uirep_guard_failure_remove(ship, 5, 0, 0, 0, 0, 0, 0) && test_uirep_count('Q') == 2 &&
               uirep_guard_refused == refused + 1);
        uirep_ui_depth = 0;
        uirep_queue_reset();
        uirep_families = saved_families;
        pstk_capture_slot = saved_capture;
        uirep_fn.forward[UIREP_H_FAILURE_REMOVE] = uirep_fn.forward[UIREP_H_FAILURE_DEFAULT] =
                test_uirep_forward;
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
    }
    /* Coordination points (row 317): the six calls X4's menus make for them are captured and run on every client. An order is
     * named by its own number: when orders before it are over until the click runs, it is still the one that was meant. */
    {
        const uint64_t ship = 28673;
        unsigned saved_families = uirep_families, saved_capture = pstk_capture_slot;
        unsigned char *const at_orders = test_uirep_target + X4_OFF_CONTROLLABLE_ORDERS, orders[3][0x20];
        unsigned char *queue[3] = {orders[0], orders[1], orders[2]}, *span[2] = {(unsigned char *)queue,
                                                                                   (unsigned char *)(queue + 3)};
        const uint64_t numbers[3] = {0x111, 0x222, 0x333};
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        memset(orders, 0, sizeof(orders));
        for (unsigned i = 0; i < 3; i++) {
            memcpy(orders[i] + X4_OFF_AI_ORDER_ID, &numbers[i], 8);
        }
        memcpy(at_orders, span, sizeof(span));
        assert(uirep_order_number(ship, 2) == 0x222 && !uirep_order_number(ship, 0) && !uirep_order_number(ship, 4));
        assert(uirep_order_place(ship, 2, 0x222) == 2 && uirep_order_place(ship, 1, 0x333) == 3 &&
               !uirep_order_place(ship, 1, 0x444) && !uirep_order_place(ship, 1, 0));
        uirep_families = UIREP_FAMILY_QUEUE;
        pstk_capture_slot = 2;
        uirep_queue_reset();
        for (unsigned i = UIREP_H_POINT_SET; i <= UIREP_H_POINT_AUTO_ORDER; i++) {
            uirep_fn.forward[i] = test_uirep_queue_fwd;
        }
        test_uirep_call_count = 0;
        test_uirep_queue_answer = 1;
        uirep_ui_depth = 1;
        /* The menu's question (check only) goes to X4 at once and is nobody else's. */
        assert(uirep_guard_point_set(ship, 2, 7, 1, 0, 0, 0, 0) == 1 && test_uirep_count('Q') == 1 && !uirep_queue_count);
        /* The call itself is answered by X4's own check; the rest of a register is not part of the point's number. */
        assert(uirep_guard_point_set(ship, 2, (UINT64_C(3) << 40 | 7), 0, 0, 0, 0, 0) == 1 &&
               test_uirep_count('Q') == 2 && test_uirep_call_args[3] == 1 && uirep_queue_count == 1);
        assert(!uirep_guard_point_remove(ship, 3, 0, 0, 0, 0, 0, 0) && !uirep_guard_point_release(7, 0, 0, 0, 0, 0, 0, 0) &&
               !uirep_guard_point_release_order(ship, 1, 0, 0, 0, 0, 0, 0) &&
               !uirep_guard_point_auto(7, 1, 0, 0, 0, 0, 0, 0) &&
               !uirep_guard_point_auto_order(ship, 2, 0, 1, 0, 0, 0, 0) &&
               !uirep_guard_point_remove(ship, 4, 0, 0, 0, 0, 0, 0) && /* an order made in this same breath */
               test_uirep_count('Q') == 2 && uirep_queue_count == 7 && uirep_q_captured == 7);
        uirep_ui_depth = 0;
        length = uirep_take(421, UIREP_SECTION_MAX, section);
        assert(length && section[3] == 7);
        /* Meanwhile the first order is over, and the one of the last click got place 3 on every client. */
        span[0] = (unsigned char *)(queue + 1);
        memcpy(at_orders, span, sizeof(span));
        uirep_q_alias *al = &uirep_q_aliases[uirep_q_alias_count++ % UIREP_Q_ALIASES];
        *al = (uirep_q_alias){.slot = 2, .ctl = ship, .predicted = 4, .real = 3, .seq = 99};
        static const struct {
            uint32_t hook;
            int ran;
            uint64_t args[4];
            const char *what;
        } points[7] = {
                {UIREP_H_POINT_SET, 1, {28673, 1, 7, 0}, "SetOrderSyncPointID=1"},
                {UIREP_H_POINT_REMOVE, 1, {28673, 2, 0, 0}, "RemoveOrderSyncPointID"},
                {UIREP_H_POINT_RELEASE, 1, {7, 0, 0, 0}, "ReleaseOrderSyncPoint"},
                {UIREP_H_POINT_RELEASE_ORDER, 0, {0}, "ReleaseOrderSyncPointFromOrder order_gone"},
                {UIREP_H_POINT_AUTO, 1, {7, 1, 0, 0}, "SetSyncPointAutoRelease"},
                {UIREP_H_POINT_AUTO_ORDER, 1, {28673, 1, 0, 1}, "SetSyncPointAutoReleaseFromOrder"},
                {UIREP_H_POINT_REMOVE, 1, {28673, 3, 0, 0}, "RemoveOrderSyncPointID"},
        };
        char what[96];
        unsigned at = UIREP_HEAD;
        for (unsigned i = 0; i < 7; i++) {
            const int before = (int)test_uirep_count('Q');
            assert(section[at] == UIREP_OP_QUEUE && section[at + 2] == points[i].hook);
            assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == points[i].ran &&
                   !strcmp(what, points[i].what) && (int)test_uirep_count('Q') == before + points[i].ran);
            assert(!points[i].ran || !memcmp(test_uirep_call_args, points[i].args, sizeof(points[i].args)));
            at += 2u + section[at + 1];
        }
        assert(at == length && uirep_q_calls == 6 && uirep_q_skipped == 1);
#ifndef X4_RUST_BRIDGE
        /* Sectors with owners: the points are closed for everybody, at the click and where it would run. */
        test_sown_far = 1;
        uirep_ui_depth = 1;
        assert(!uirep_guard_point_release(7, 0, 0, 0, 0, 0, 0, 0) && uirep_q_captured == 7);
        uirep_ui_depth = 0;
        assert(!uirep_queue_run(2, section + UIREP_HEAD + 2, section[UIREP_HEAD + 1], what, sizeof(what)) &&
               !strcmp(what, "SetOrderSyncPointID own_points") && uirep_q_calls == 6 && uirep_q_skipped == 2);
        test_sown_far = 0;
#endif
        /* A company each: X4 has one set of points, player 1's company would release player 2's ships. So each has its band in it,
         * and its player's menus go on counting from 1. */
        {
            void *(*const owner_was)(void *) = uitrade_owner_fn;
            unsigned char *(*const anchor_was)(void) = fpres_anchor_test;
            unsigned char *const node = test_uirep_companies, *const theirs = node + FPRES_N_FACTION;
            memset(test_uirep_companies, 0, sizeof(test_uirep_companies));
            test_uirep_company(theirs, "x4lan_player2");
            memcpy(node + FPRES_N_KEY, theirs + FPRES_F_HASH, 8);
            memcpy(test_uirep_anchor() + FPRES_N_LEFT, &node, 8);
            unsigned char *const second = test_uirep_companies + 0x300;
            test_uirep_company(second + FPRES_N_FACTION, "x4lan_player3");
            memcpy(second + FPRES_N_KEY, second + FPRES_N_FACTION + FPRES_F_HASH, 8);
            uint64_t keys[2]; /* the tree's order: smaller to the left */
            memcpy(&keys[0], node + FPRES_N_KEY, 8);
            memcpy(&keys[1], second + FPRES_N_KEY, 8);
            memcpy(node + (keys[1] < keys[0] ? FPRES_N_LEFT : FPRES_N_RIGHT), &second, 8);
            fpres_anchor_test = test_uirep_anchor;
            uitrade_owner_fn = test_uirep_owner;
            test_uirep_owned_by = theirs;
            assert(!uitrade_companies_differ() && uitrade_company_keep(1, "x4lan_player2") == 1 &&
                   !uitrade_companies_differ() && uitrade_company_keep(2, "x4lan_player2") == 1 &&
                   !uitrade_companies_differ()); /* one shared company, whatever its name */
            assert(uitrade_company_keep(2, "x4lan_player3") == 1 && uitrade_companies_differ());
            assert(uitrade_company_number(1) == 2 && uitrade_company_number(2) == 3 && uitrade_company_number(3) == -1);
            const LONG64 captured = uirep_q_captured;
            uirep_ui_depth = 1;
            assert(!uirep_guard_point_release(7, 0, 0, 0, 0, 0, 0, 0) && uirep_q_captured == captured + 1);
            pstk_capture_slot = 3; /* a player without a company among those who have one: nothing happens */
            assert(!uirep_guard_point_release(7, 0, 0, 0, 0, 0, 0, 0) && uirep_q_captured == captured + 1);
            pstk_capture_slot = 2;
            /* X4 is asked about the company's own point: before the click, and by the menus that show it. */
            assert(uirep_guard_point_set(ship, 1, 7, 1, 0, 0, 0, 0) == 1 && test_uirep_call_args[2] == 3007);
            uirep_ui_depth = 0;
            for (unsigned i = UIREP_H_POINT_COUNT; i <= UIREP_H_POINT_PICKED; i++) {
                uirep_fn.forward[i] = test_uirep_queue_fwd;
            }
            assert(uirep_point_count(7, 1, 0, 0, 0, 0, 0, 0) == 1 && test_uirep_call_args[0] == 3007 &&
                   test_uirep_call_args[1] == 1 && uirep_point_auto_read(7, 0, 0, 0, 0, 0, 0, 0) == 1 &&
                   test_uirep_call_args[0] == 3007 && !test_uirep_call_args[1]);
            test_uirep_owned_by = second + FPRES_N_FACTION; /* the ship is the asking player's own */
            uint32_t info[8] = {3007, 0xaaaaaaaau, 5};
            assert(uirep_point_info(ship, 1, (uint64_t)(uintptr_t)info, 0, 0, 0, 0, 0) == 1 && info[0] == 7 &&
                   info[1] == 0xaaaaaaaau && info[2] == 5);
            info[0] = 2007; /* the own ship at a point of another band, from a save: it can be taken off */
            assert(uirep_point_info(ship, 1, (uint64_t)(uintptr_t)info, 0, 0, 0, 0, 0) == 1 && info[0] == 7);
            test_uirep_owned_by = theirs; /* a friend's ship is at no point, whatever its number */
            static const uint32_t friends[3] = {2007, 3007, 0};
            for (unsigned i = 0; i < 3; i++) {
                info[0] = friends[i];
                assert(!uirep_point_info(ship, 1, (uint64_t)(uintptr_t)info, 0, 0, 0, 0, 0) && !info[0]);
            }
            static const uint32_t picked[5][2] = {{3007, 7}, {2007, 0}, {7, 0}, {0, 0}, {3010, 10}}; /* a friend's: none */
            for (unsigned i = 0; i < 5; i++) {
                test_uirep_queue_answer = picked[i][0];
                assert(uirep_point_picked(1, 0, 0, 0, 0, 0, 0, 0) == picked[i][1]);
            }
            test_uirep_queue_answer = 0; /* X4 does not know the order: its answer is left as it is */
            info[0] = 3007;
            assert(!uirep_point_info(ship, 1, (uint64_t)(uintptr_t)info, 0, 0, 0, 0, 0) && info[0] == 3007);
            test_uirep_queue_answer = 1;
            /* The apply, on every client alike: the point of the company of the slot that clicked. */
            at = UIREP_HEAD;
            const LONG64 refused = uirep_q_skipped; /* the ship is player 1's still: player 2's click does nothing */
            assert(!uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) &&
                   !strcmp(what, "SetOrderSyncPointID friends_ship") && uirep_q_skipped == refused + 1);
            test_uirep_owned_by = second + FPRES_N_FACTION; /* player 2's own */
            assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[2] == 3007);
            at += 2u + section[at + 1];
            at += 2u + section[at + 1]; /* the release of point 7 */
            assert(uirep_queue_run(2, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[0] == 3007);
            assert(uirep_queue_run(1, section + at + 2, section[at + 1], what, sizeof(what)) == 1 &&
                   test_uirep_call_args[0] == 2007);
            const int before = (int)test_uirep_count('Q');
            assert(uirep_queue_run(3, section + at + 2, section[at + 1], what, sizeof(what)) == 0 &&
                   !strcmp(what, "ReleaseOrderSyncPoint own_points") && (int)test_uirep_count('Q') == before);
            /* The other player is gone, or everybody is in one company with a name: the band stays the company's. */
            assert(uitrade_company_keep(1, "") == 1 && !uitrade_companies_differ() && uitrade_company_number(2) == 3 &&
                   uirep_point_number(2, 7) == 3007 && uirep_point_number(1, 7) == 7 && !uirep_point_number(2, 0));
            assert(uitrade_company_keep(1, "") == 1 && uitrade_company_keep(2, "") == 1 && !uitrade_companies_differ());
            uitrade_owner_fn = owner_was;
            fpres_anchor_test = anchor_was;
        }
        /* A hook's own copy of X4's first bytes: as they are, but the load from beside the instruction loads the place itself. */
        for (unsigned i = 0; i < UIREP_HOOKS; i++) {
            unsigned char copy[UIREP_HOOK_COPY];
            const unsigned copied = uirep_hook_copy(i, copy);
            if (i != UIREP_H_POINT_RELEASE) {
                assert(copied == uirep_hooks[i].prefix && !memcmp(copy, UIREP_HOOK_BYTES(i), copied));
                continue;
            }
            int32_t distance; /* the load's own, from its end */
            memcpy(&distance, UIREP_HOOK_BYTES(i) + 3, 4);
            const uint64_t place = (uint64_t)(uintptr_t)X4B(pnat_base, uirep_hooks[i].rva) + 7u + (uint64_t)distance;
            assert(copied == 13 && copy[0] == 0x48 && copy[1] == 0xba && !memcmp(copy + 2, &place, 8) &&
                   !memcmp(copy + 10, "\x48\x8b\x12", 3));
        }
        memset(at_orders, 0, sizeof(span));
        test_uirep_queue_answer = 0;
        uirep_queue_reset();
        uirep_families = saved_families;
        pstk_capture_slot = saved_capture;
        for (unsigned i = UIREP_H_POINT_SET; i <= UIREP_H_POINT_PICKED; i++) {
            uirep_fn.forward[i] = test_uirep_forward;
        }
        uirep_queue_head = uirep_queue_count = 0;
        memset(uirep_ring, 0, sizeof(uirep_ring));
        test_uirep_call_count = 0;
    }
    uirep_families =
            UIREP_FAMILIES &
            ~UIREP_FAMILY_TRADE; /* every hook of this header (trade: presentation/ui/menus/tests/test_ui_trade.h) */
    /* Install on executable fake bytes: every patch one CAS, every stride run for real, everything back. */
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        memset(region + uirep_hooks[i].rva, 0xcc, 0x20);
        memcpy(region + uirep_hooks[i].rva, uirep_hooks[i].bytes, uirep_hooks[i].prefix);
        region[uirep_hooks[i].rva + uirep_hooks[i].prefix] = 0xc3; /* ret behind the prefix */
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        memcpy(region + uirep_sites[i].rva, uirep_sites[i].bytes, 5);
    }
    { /* The continuations go back into the runner. */
        const void *back = (const void *)test_uirep_site_back;
        pview_abs_jump(region + uirep_sites[0].resume, back);
        pview_abs_jump(region + uirep_sites[1].resume, back);
        pview_abs_jump(region + UIREP_CLEAR_ERROR, back);
    }
    /* A point's number is in esi at the label's site, X4 goes on in two ways: it names the point, or numbers it. */
    static const unsigned char label_named[] = {0x89, 0xf0, 0x5e, 0xc3}, /* mov eax,esi; pop rsi; ret */
            label_numbered[] = {0x89, 0xf0, 0x0d, 0x00, 0x00, 0x00, 0x80, 0x5e, 0xc3}, /* the same, and bit 31 */
            label_enter[] = {0x56, 0x89, 0xce};                                       /* push rsi; mov esi,ecx */
    memcpy(region + uirep_sites[UIREP_S_POINT_LABEL].resume, label_named, sizeof(label_named));
    memcpy(region + UIREP_LABEL_NUMBERED, label_numbered, sizeof(label_numbered));
    unsigned char *const label = region + UIREP_LABEL_NUMBERED + 0x20;
    memcpy(label, label_enter, sizeof(label_enter));
    pview_abs_jump(label + sizeof(label_enter), region + uirep_sites[UIREP_S_POINT_LABEL].rva);
    uirep_fns stubs = uirep_fn;
    uirep_fn.ui_move = NULL;
    uirep_fn.start = uirep_fn.stop = NULL;
    memset(uirep_fn.forward, 0, sizeof(uirep_fn.forward));
#ifdef X4MP_RUST_UI_REPLAY
    test_uirep_ui_half();
    char handoff_saved[64];
    DWORD handoff_len = GetEnvironmentVariableA("X4MP_UI_HANDOFF", handoff_saved, sizeof(handoff_saved));
    assert(handoff_len < sizeof(handoff_saved));
    assert(SetEnvironmentVariableA("X4MP_UI_HANDOFF", "shadow"));
    char scope_saved[64];
    DWORD scope_len = GetEnvironmentVariableA("X4MP_UI_SCOPE", scope_saved, sizeof(scope_saved));
    assert(scope_len < sizeof(scope_saved));
    test_uirep_scope_state()->shadow = 1;
    assert(SetEnvironmentVariableA("X4MP_UI_SCOPE", "shadow"));
#endif
    assert(uirep_install() && uirep_installed && !uirep_restored && uirep_intact());
#ifdef X4MP_RUST_UI_REPLAY
    test_uirep_scope_run();
#endif
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        assert(uirep_hook_used(i) ? region[uirep_hooks[i].rva] == 0xe9
                                  : /* the compslot hooks only when armed */
                       !memcmp(region + uirep_hooks[i].rva, uirep_hooks[i].bytes, uirep_hooks[i].prefix));
    }
    assert(region[uirep_sites[0].rva] == 0xe9 && region[uirep_sites[1].rva] == 0xe9);
    assert(((uirep_sites[0].rva + 4) & ~15u) == (uirep_sites[0].rva & ~15u) &&
           ((uirep_sites[1].rva + 4) & ~15u) == (uirep_sites[1].rva & ~15u) &&
           ((uirep_sites[2].rva + 4) & ~15u) == (uirep_sites[2].rva & ~15u) && region[uirep_sites[2].rva] == 0xe9);
    static const uint32_t names[][2] = {{1, 1}, {10, 10}, {24, 24}, {25, 0x80000019u}, {999, 0x800003e7u},
                                        {1001, 1}, {3010, 10}, {8024, 24}, {8025, 0x80000019u}, {12000, 0}};
    for (unsigned i = 0; i < sizeof(names) / sizeof(*names); i++) {
        assert(((uint32_t(*)(uint32_t))label)(names[i][0]) == names[i][1]);
    }
    /* A hook's whole chain: X4's entry -> the near page -> our wrapper -> the trampoline -> behind the prefix. */
    ((void (*)(void *))(region + uirep_hooks[UIREP_H_UI].rva))((void *)9);
    assert(!uirep_ui_depth);
    /* Prefix bytes then the jump behind them, on the page. */
    assert(!memcmp(uirep_stride(UIREP_H_START), uirep_hooks[UIREP_H_START].bytes, 7) &&
           uirep_stride(UIREP_H_START)[7] == 0xff && uirep_stride(UIREP_H_START)[8] == 0x25);
    assert(uirep_fn.start == (uirep_activity_fn)uirep_stride(UIREP_H_START) &&
           uirep_fn.forward[UIREP_H_DEPLOY] == (uirep_forward_fn)uirep_stride(UIREP_H_DEPLOY));
    {
        unsigned char t1[UIREP_STRIDE], t2[UIREP_STRIDE];
        assert(uirep_write_site(0, t1) <= UIREP_STRIDE && uirep_write_site(1, t2) <= UIREP_STRIDE);
    }
    /* The soft target's strides, entered as their patches enter them (on MD's route: the stock functions). */
    uirep_fn = stubs;
    test_uirep_call_count = 0;
    {
        static const uint32_t md[] = {UIREP_MD_SET_RETURN};
        test_uirep_route_set(1, md);
    }
    test_uirep_run_site(uirep_site_stride(UIREP_S_TARGET_SET), test_uirep_target, test_uirep_element, NULL);
    assert(test_uirep_count('T') == 1 && test_uirep_calls[0].a == test_uirep_target + UIREP_ASSOCIATION &&
           test_uirep_rbx_after == test_uirep_target && test_uirep_r13_after == test_uirep_element);
    test_uirep_run_site(uirep_site_stride(UIREP_S_TARGET_CLEAR), NULL, test_uirep_element, test_uirep_target);
    assert(test_uirep_count('C') == 1 && test_uirep_calls[1].a == test_uirep_target + UIREP_ASSOCIATION &&
           test_uirep_rbx_after == test_uirep_target);
    test_uirep_run_site(uirep_site_stride(UIREP_S_TARGET_CLEAR), (void *)1, test_uirep_element,
                        NULL); /* no component: X4's error path, nothing called */
    assert(test_uirep_count('C') == 1 && test_uirep_rbx_after == NULL);
    /* The real walk from both strides: this test's frames and the stub by their tables up to the stride on the page; the fake image
     * at the block's resume has no table, so no MD: the UI's route, captured, nothing called, the registers kept. */
    uirep_route_override = NULL;
    test_uirep_call_count = 0;
    {
        uint64_t issued = stats.issued, start = pstk_capture_start, stop = pilot_stop;
        LONG64 ui = uirep_target_ui, faults = uirep_route_faults;
        stats.issued = 200;
        pstk_capture_start = 50;
        pilot_stop = 1000;
        uirep_queue_head = uirep_queue_count = 0;
        uirep_route_reached = 0;
        test_uirep_run_site(uirep_site_stride(UIREP_S_TARGET_SET), test_uirep_target, test_uirep_element,
                            NULL);
        assert(uirep_route_reached && !test_uirep_call_count && uirep_queue_count == 1 &&
               uirep_target_ui == ui + 1 && !uirep_route_last_count);
        assert(test_uirep_rbx_after == test_uirep_target && test_uirep_r13_after == test_uirep_element);
        uirep_route_reached = 0;
        test_uirep_run_site(uirep_site_stride(UIREP_S_TARGET_CLEAR), NULL, test_uirep_element,
                            test_uirep_target);
        assert(uirep_route_reached && !test_uirep_call_count && uirep_queue_count == 2 &&
               uirep_target_ui == ui + 2 && test_uirep_rbx_after == test_uirep_target);
        assert(uirep_route_faults == faults && uirep_queue[0].op == UIREP_OP_TARGET_SET &&
               uirep_queue[1].op == UIREP_OP_TARGET_CLEAR);
        /* A call that is not from a stride (directly from C): the walk never reaches the page, nothing unwound, still not MD. */
        uirep_route_reached = 0;
        uirep_target_clear_stub(test_uirep_target);
        assert(!uirep_route_reached && !test_uirep_call_count && uirep_queue_count == 3);
        uirep_queue_head = uirep_queue_count = 0;
        stats.issued = issued;
        pstk_capture_start = start;
        pilot_stop = stop;
    }
    /* The pass: runtime IDs in set mode (armed after this module), installed once, intact checked, a lost patch stops with 164. */
    pilot_start = 60;
    pilot_stop = 1000;
    {
        int installed = uirep_installed;
        uirep_installed = 0;
        rid_mode = RID_OBSERVE;
        assert(!uirep_pass(100) && uirep_failed && !strcmp(uirep_why, "ui_runtime_ids"));
        uirep_failed = 0;
        uirep_why = "-";
        rid_mode = RID_SET;
        uirep_installed = installed;
    }
    assert(uirep_pass(100) && !uirep_failed);
    {
        unsigned char keep = region[uirep_hooks[UIREP_H_STOP].rva + 1];
        region[uirep_hooks[UIREP_H_STOP].rva + 1] ^= 1;
        assert(!uirep_pass(101) && uirep_failed && !strcmp(uirep_why, "ui_hook_lost"));
        pnat_mode = PNAT_MODE_STOCK;
        pnat_failed = 1;
        assert(pilot_stop_reason() == UIREP_STOP_REASON);
        pnat_failed = 0;
        region[uirep_hooks[UIREP_H_STOP].rva + 1] = keep;
        uirep_failed = 0;
        uirep_why = "-";
    }
    /* Behind the window everything is back, and whatever still runs is stock. */
    assert(uirep_pass(1001) && !uirep_installed && uirep_restored && uirep_stopped);
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        assert(!memcmp(region + uirep_hooks[i].rva, uirep_hooks[i].bytes, uirep_hooks[i].prefix));
    }
    for (unsigned i = 0; i < UIREP_SITES; i++) {
        assert(!memcmp(region + uirep_sites[i].rva, uirep_sites[i].bytes, 5));
    }
    uirep_ui_depth = 1;
    test_uirep_call_count = 0;
    uirep_activity_start(NULL, 1, 0);
    assert(test_uirep_count('S') == 1);
    uirep_ui_depth = 0;
    /* Only the armed families' code is touched; a restore off the pass works too. */
    uirep_families = UIREP_FAMILY_TRAVEL;
    uirep_stopped = 0;
#ifdef X4MP_RUST_UI_REPLAY
    test_uirep_scope_state()->shadow = 0;
    assert(SetEnvironmentVariableA("X4MP_UI_HANDOFF", NULL));
    assert(SetEnvironmentVariableA("X4MP_UI_SCOPE", "scope"));
#endif
    assert(uirep_install() && region[uirep_hooks[UIREP_H_UI].rva] == 0xe9 &&
           region[uirep_hooks[UIREP_H_START].rva] == 0xe9 && region[uirep_hooks[UIREP_H_CLEAR].rva] == 0x48 &&
           region[uirep_sites[0].rva] == 0x48);
#ifdef X4MP_RUST_UI_REPLAY
    test_uirep_scope_run();
    assert(SetEnvironmentVariableA("X4MP_UI_SCOPE", scope_len ? scope_saved : NULL));
    assert(SetEnvironmentVariableA("X4MP_UI_HANDOFF", handoff_len ? handoff_saved : NULL));
#endif
    uirep_restore();
    assert(!uirep_installed && uirep_restored && region[uirep_hooks[UIREP_H_START].rva] == 0x48);
    /* A status line a log can carry. */
    {
        char text[2048];
        const LONG64 dropped = uirep_cine_view_dropped, replayed = uirep_cine_view_replayed;
        uirep_cine_view_dropped = 7;
        uirep_cine_view_replayed = 3;
        assert(uirep_status(text, sizeof(text)) && strstr(text, "ui_replay=") && strstr(text, "families=1") &&
               strstr(text, " cine_view=7/3 "));
        uirep_cine_view_dropped = dropped;
        uirep_cine_view_replayed = replayed;
    }
    /* Everything off. */
    test_uirep_reset();
    if (uirep_page) {
        VirtualFree(uirep_page, 0, MEM_RELEASE);
        uirep_page = NULL;
    }
    VirtualFree(region, 0, MEM_RELEASE);
    pnat_base = saved_base;
    uirep_fn = saved_fn;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    pilot_stop = saved_stop;
    pstk_capture_start = saved_start;
    pilot_delay = saved_delay;
    pilot_slot_count = saved_count;
    pstk_slot_mask = saved_mask;
    pstk_capturing = saved_capturing;
    pnat_armed = saved_armed;
    pnat_mode = saved_mode;
    pslot_armed = saved_slots;
    pres_armed = saved_present;
    rid_mode = saved_rid;
    pslots[2] = saved_pslot;
    pilot_start = 0;
    printf("UI replay on stubs and an executable region verified\n");
}
/* X4's own unwind table (.pdata) inside the private mapping, for RtlAddFunctionTable. */
static PRUNTIME_FUNCTION test_uirep_tables(const char *path, unsigned char *mapped, DWORD *count) {
    FILE *file = fopen(path, "rb");
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(file && fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && !fseek(file, dos.e_lfanew, SEEK_SET) &&
           fread(&nt, 1, sizeof(nt), file) == sizeof(nt));
    fclose(file);
    IMAGE_DATA_DIRECTORY d = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
    *count = d.Size / (DWORD)sizeof(RUNTIME_FUNCTION);
    return (PRUNTIME_FUNCTION)(mapped + d.VirtualAddress);
}
/* A synthetic stack for a chain of image frames: 0xaecb60 at a block's resume, then each function's return address written where
 * X4's own unwind data reads it (zero above the last). The walk's second half then lists the image return addresses it finds. */
static uint64_t test_uirep_stack[0x4000];
static unsigned test_uirep_chain(unsigned char *mapped, unsigned resume, const uint32_t *returns,
                                 unsigned count, uint32_t *frames, unsigned capacity) {
    CONTEXT c, start;
    memset(test_uirep_stack, 0, sizeof(test_uirep_stack));
    memset(&c, 0, sizeof(c));
    c.Rsp = (DWORD64)(uintptr_t)(test_uirep_stack + 0x200);
    c.Rip = (DWORD64)(uintptr_t)(X4B(mapped, resume));
    start = c;
    for (unsigned i = 0; i < count; i++) {
        CONTEXT probe = c;
        DWORD64 module = 0;
        PVOID handler = NULL;
        DWORD64 frame = 0;
        PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(probe.Rip, &module, NULL);
        assert(fn && module == (DWORD64)(uintptr_t)mapped);
        RtlVirtualUnwind(UNW_FLAG_NHANDLER, module, probe.Rip, fn, &probe, &handler, &frame, NULL);
        uint64_t *slot = (uint64_t *)(uintptr_t)(probe.Rsp - 8);
        assert(slot >= test_uirep_stack && slot < test_uirep_stack + 0x4000 - 0x200);
        *slot = (uint64_t)(uintptr_t)(X4B(mapped, returns[i]));
        probe = c;
        RtlVirtualUnwind(UNW_FLAG_NHANDLER, module, probe.Rip, fn, &probe, &handler, &frame, NULL);
        assert(probe.Rip == (DWORD64)(uintptr_t)(X4B(mapped, returns[i])));
        c = probe;
    }
    return uirep_route_unwind(&start, mapped, frames, capacity);
}
/* The pinned image, read-only apart from a private mapping: pins, prefixes, the slots relied on, a whole install. */
static void test_ui_replay_native_image(const char *path) {
    unsigned char *prior = image, *prior_base = pnat_base;
    uirep_fns saved_fn = uirep_fn;
    int saved_mode = pnat_mode;
    image = test_pmath_map(path);
    pnat_base = image;
    uirep_pins_checked = 0;
    assert(uirep_pins());
    /* The cinematic camera's five helpers and their callers (#121): the key's (GameClient), the live stream export's tail
     * jump, the cutscene manager's (target, location), the four view switches' and U::Galaxy::vfunc318's deactivate. */
    {
        static const struct {
            uint32_t at, target;
            unsigned char op;
        } calls[] = {
                {0x122d2bdu, 0x9fb6e0u, 0xe8}, {0x1b9206u, 0x9fb870u, 0xe9},  {0x10f241bu, 0x9fba60u, 0xe8},
                {0x10f242au, 0x9fba60u, 0xe8}, {0x10f2439u, 0x9fbbd0u, 0xe8}, {0x10f2448u, 0x9fbbd0u, 0xe8},
                {0x9fa368u, 0x9fbd40u, 0xe8},  {0x9fa8dfu, 0x9fbd40u, 0xe8},  {0x9fafc8u, 0x9fbd40u, 0xe8},
                {0x9fb63du, 0x9fbd40u, 0xe8},  {0x5c36c3u, 0x9fbd40u, 0xe8}};
        for (unsigned i = 0; i < sizeof(calls) / sizeof(*calls); i++) {
            int32_t rel = 0;
            assert(X4P(calls[i].at)[0] == calls[i].op);
            memcpy(&rel, X4P(calls[i].at) + 1, 4);
            assert(X4REL(calls[i].at + 5u, rel) == calls[i].target);
        }
    }
    /* Ship vtable slot 1008 is what CanStartTravelMode calls; slots 4 and 5 of the component's +0x48 interface. */
    {
        void **ship_vt = (void **)(X4P(0x2b7feb8u));
        assert(ship_vt[UIREP_SHIP_CAN_TRAVEL] == (void *)(X4P(0x7e1c80u)));
    }
    {
        void **assoc = (void **)(X4P(0x2a93178u));
        assert(assoc[4] == (void *)(X4P(0x3e73f0u)) && assoc[5] == (void *)(X4P(0x3e7560u)));
    }
    /* MD's two soft target actions: their vtable slot 3, the calls whose return addresses name MD's route, and vfunc 72 of
     * UI::CUIController that set_player_target calls. */
    {
        void **set_vt = (void **)(X4P(UIREP_MD_SET_VTABLE)),
             **clear_vt = (void **)(X4P(UIREP_MD_CLEAR_VTABLE)), **ui_vt = (void **)(X4P(0x2bc07f0u));
        static const unsigned char vf72[] = {0xff, 0x90, 0x40, 0x02, 0x00, 0x00};
        int32_t rel = 0;
        assert(set_vt[3] == (void *)(X4P(UIREP_MD_SET_FN)) &&
               clear_vt[3] == (void *)(X4P(UIREP_MD_CLEAR_FN)) && ui_vt[72] == (void *)(X4P(0xb3f7c0u)));
        assert(!memcmp(X4P(UIREP_MD_SET_RETURN) - 6, vf72, 6) && X4P(UIREP_MD_CLEAR_RETURN - 5)[0] == 0xe8);
        memcpy(&rel, X4P(UIREP_MD_CLEAR_RETURN) - 4, 4);
        assert(X4REL(UIREP_MD_CLEAR_RETURN, rel) == 0xae8080u);
    }
    /* The walk's second half on X4's own unwind data (registered for this mapping), from either block's resume: MD's set route
     * (0xaecb60 <- 0xaeb150 <- vfunc 72 0xb3f7c0 <- MD), its clear route (<- 0xae8460 <- 0xaebef0 <- 0xae8080 <- MD) and the UI's
     * own from missile1 (<- 0xaeb970 <- the target element's destructor 0xaeb4e0, tail-called by 0xad7440 <- 0xad7050). */
    {
        DWORD count = 0;
        PRUNTIME_FUNCTION table = test_uirep_tables(path, image, &count);
        assert(count > 80000 && RtlAddFunctionTable(table, count, (DWORD64)(uintptr_t)image));
        static const uint32_t md_set[] = {0xaeb2b0u, 0xb3f84bu, UIREP_MD_SET_RETURN},
                              md_clear[] = {0xae849au, 0xaebf87u, 0xae809fu, UIREP_MD_CLEAR_RETURN},
                              element[] = {0xaeba54u, 0xaeb510u, 0xad7064u};
        const struct {
            const uint32_t *returns;
            unsigned count;
        } chains[3] = {{md_set, 3}, {md_clear, 4}, {element, 3}};
        for (unsigned site = 0; site <= UIREP_S_TARGET_SET; site++) {
            for (unsigned i = 0; i < 3; i++) {
                uint32_t frames[UIREP_ROUTE_DEPTH];
                unsigned n = test_uirep_chain(image, uirep_sites[site].resume, chains[i].returns,
                                              chains[i].count, frames, UIREP_ROUTE_DEPTH);
                assert(n == chains[i].count && !memcmp(frames, chains[i].returns, n * sizeof(*frames)));
            }
        }
        assert(RtlDeleteFunctionTable(table));
    }
    /* CanStartTravelMode's own call and the stops' uses of the same fields (no other meaning of the offsets). */
    {
        static const unsigned char call[] = {0x48, 0xff, 0xa0, 0x80, 0x1f, 0x00, 0x00};
        assert(!memcmp(X4P(0x177658u), call, sizeof(call)));
    }
    /* The exports that reach the two activity functions by a tail jump. */
    {
        int32_t rel = 0;
        assert(X4P(0x1bc5a6u)[0] == 0xe9);
        memcpy(&rel, X4P(0x1bc5a7u), 4);
        assert(X4REL(0x1bc5abu, rel) == 0x9fd120u);
        assert(X4P(0x1bcb66u)[0] == 0xe9);
        memcpy(&rel, X4P(0x1bcb67u), 4);
        assert(X4REL(0x1bcb6bu, rel) == 0x9fd330u);
    }
    /* CreateOrder and CreateOrder2 end in CreateOrder3, RemoveOrder in RemoveOrder2. */
    {
        int32_t rel = 0;
        assert(X4P(0x1f3d2cu)[0] == 0xe8);
        memcpy(&rel, X4P(0x1f3d2du), 4);
        assert(X4REL(0x1f3d31u, rel) == 0x1f3b30u);
        assert(X4P(0x1f3d09u)[0] == 0xe8);
        memcpy(&rel, X4P(0x1f3d0au), 4);
        assert(X4REL(0x1f3d0eu, rel) == 0x1f3b30u);
        assert(X4P(0x1feab9u)[0] == 0xe8);
        memcpy(&rel, X4P(0x1feabau), 4);
        assert(X4REL(0x1feabeu, rel) == 0x1fe9d0u);
    }
    /* Every patch on the real bytes, one CAS each, and back. */
    uirep_families = UIREP_FAMILIES;
    uirep_armed = 1;
    uirep_fn = (uirep_fns){0};
    uirep_page = NULL;
    uirep_installed = 0;
    uirep_stopped = 0;
    const int compslot_on = uics_on;
    uics_on = 1; /* the action containers' perform hooks as well (presentation/ui/menus/ui_compslot.h) */
    assert(uirep_install() && uirep_intact());
    for (unsigned i = 0; i < UIREP_HOOKS; i++) {
        assert(X4P(uirep_hooks[i].rva)[0] == 0xe9);
    }
    /* The site's resume points: the block ends the report names. */
    {
        static const unsigned char after_clear[] = {0x4d, 0x85, 0xed}, after_set[] = {0x80, 0x3d};
        assert(!memcmp(X4P(uirep_sites[UIREP_S_TARGET_CLEAR].resume), after_clear, 3) &&
               !memcmp(X4P(uirep_sites[UIREP_S_TARGET_SET].resume), after_set, 2));
        int32_t numbered; /* the label's own jump, whose first bytes ours are written over */
        memcpy(&numbered, X4P(uirep_sites[UIREP_S_POINT_LABEL].rva) + 5, 4);
        assert(X4REL(uirep_sites[UIREP_S_POINT_LABEL].resume, numbered) == UIREP_LABEL_NUMBERED);
    }
    uirep_uninstall();
    assert(!uirep_installed && uirep_restored);
    uics_on = compslot_on;
    uirep_pins_checked = 0;
    assert(uirep_pins());
    X4P(0x3e73f0u + 3)[0] ^= 1;
    uirep_pins_checked = 0;
    assert(!uirep_pins() && pin_failed_rva == 0x3e73f0u);
    X4P(0x3e73f0u + 3)[0] ^= 1;
    uirep_pins_checked = 0;
    X4P(UIREP_MD_SET_RETURN - 4)[0] ^= 1;
    assert(!uirep_pins() && pin_failed_rva == UIREP_MD_SET_FN);
    X4P(UIREP_MD_SET_RETURN - 4)[0] ^= 1;
    uirep_pins_checked = 0;
    {
        void **clear_vt = (void **)(X4P(UIREP_MD_CLEAR_VTABLE)), *keep = clear_vt[3];
        clear_vt[3] = (void *)(X4P(UIREP_MD_SET_FN));
        assert(!uirep_pins() && pin_failed_rva == UIREP_MD_CLEAR_VTABLE);
        clear_vt[3] = keep;
        uirep_pins_checked = 0;
        assert(uirep_pins());
    }
    uirep_armed = 0;
    uirep_families = 0;
    if (uirep_page) {
        VirtualFree(uirep_page, 0, MEM_RELEASE);
        uirep_page = NULL;
    }
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    uirep_fn = saved_fn;
    pnat_mode = saved_mode;
    printf("UI replay verified on the pinned image: pins, prefixes, vtable slots, patches\n");
}
