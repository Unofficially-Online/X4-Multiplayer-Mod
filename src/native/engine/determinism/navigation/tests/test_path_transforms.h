/* native_gate_path_transforms (determinism/navigation/path_transforms.h). Unit: the call decision with
 * stand-ins for 0x3dde10 and 0x3db8a0 over fake components (thread class, TLS view, flag, ancestor chain,
 * spaces only, NavigationController links, the pass time, a faulting composition, 'observe', rows and their
 * cap, the tick check, status). Native image: the real arm on the relocated X4.exe (pins, the five swaps, the
 * view for other modules' pins, step chain refused), a call entered through each stub running the real
 * GetTransformRelativeTo over fake components at the pass time, then tamper, restore and refusals. Included
 * by core/tests/test_gate.c. */
#include "x4/tests/test_keeps.h"
typedef struct {
    void *vtable;
    uint64_t id;
    unsigned char pad[0x60];
    unsigned char *parent;
    unsigned char pad2[0x200 - 0x78];
    unsigned char *controller;
    unsigned char tail[0x40];
} test_ptf_component;
_Static_assert(offsetof(test_ptf_component, id) == 8 && offsetof(test_ptf_component, parent) == PTF_PARENT &&
                       offsetof(test_ptf_component, controller) == PTF_CONTROLLER,
               "test component layout");
typedef struct {
    void *vtable;
    unsigned char pad[0x20];
    void *owner;
} test_ptf_controller;
static void *test_ptf_vt_object[0x2a0], *test_ptf_vt_space[0x2a0];
static float test_ptf_offset(const void *self);
static double test_ptf_seen_time;
static unsigned test_ptf_locals;
/* Slot 0x1440 of the fake components: translate by the component's offset (rotation untouched). */
static void test_ptf_local(void *self, float *m, double time, uint64_t r9, unsigned char flag) {
    (void)r9;
    (void)flag;
    test_ptf_seen_time = time;
    ++test_ptf_locals;
    const float d = test_ptf_offset(self);
    m[0] += d;
    m[1] += 2.0f * d;
    m[2] += 3.0f * d;
}
static char test_ptf_is_object(void *self, int klass) {
    (void)self;
    return klass == PTF_CLASS_OBJECT;
}
static char test_ptf_is_space(void *self, int klass) {
    (void)self;
    (void)klass;
    return 0;
}
static char test_ptf_is_sector(void *self, int klass) {
    (void)self;
    return klass == PTF_CLASS_SECTOR;
}
static float test_ptf_box_local[4];
static char test_ptf_box_contains(void *box, const float *local) {
    (void)box;
    memcpy(test_ptf_box_local, local, sizeof(test_ptf_box_local));
    return local[0] >= -5.0f && local[0] <= 5.0f && local[1] >= -5.0f && local[1] <= 5.0f &&
           local[2] >= -5.0f && local[2] <= 5.0f;
}
static void *test_ptf_vt_sector[0x2a0];
static void *test_ptf_vt_box[2];
static test_ptf_component test_ptf_parts[6];
static float test_ptf_offset(const void *self) {
    for (unsigned i = 0; i < 6; i++) {
        if (self == &test_ptf_parts[i]) {
            return (float)(i + 1) * 10.0f;
        }
    }
    return 0.0f;
}
/* Slot 0x1450 of the fake components: add the component's own motion (only the wreck, parts[2], moves and spins). */
static void test_ptf_motion(void *self, float *vel, double time, uint64_t r9, unsigned char flag, float *m) {
    (void)r9;
    (void)flag;
    (void)m;
    assert(time == test_ptf_seen_time);
    if (self == &test_ptf_parts[2]) {
        vel[0] += 3.0f;
        vel[1] += 4.0f;
        vel[2] += 5.0f;
        vel[6] += 0.5f;
    }
}
static void test_ptf_vtables(void) {
    test_ptf_vt_object[PTF_CLASS_SLOT / 8] = (void *)test_ptf_is_object;
    test_ptf_vt_space[PTF_CLASS_SLOT / 8] = (void *)test_ptf_is_space;
    test_ptf_vt_sector[PTF_CLASS_SLOT / 8] = (void *)test_ptf_is_sector;
    test_ptf_vt_object[0x1440 / 8] = (void *)test_ptf_local;
    test_ptf_vt_space[0x1440 / 8] = (void *)test_ptf_local;
    test_ptf_vt_sector[0x1440 / 8] = (void *)test_ptf_local;
    test_ptf_vt_object[0x1450 / 8] = (void *)test_ptf_motion;
    test_ptf_vt_space[0x1450 / 8] = (void *)test_ptf_motion;
    test_ptf_vt_sector[0x1450 / 8] = (void *)test_ptf_motion;
    test_ptf_vt_box[1] = (void *)test_ptf_box_contains;
}
/* parts: 0 sector (space), 1 zone (space, child of 0), 2 wreck (object with a plain controller, child of 1),
 * 3 agent ship (object with a NavigationController, child of 1), 4 part of the wreck (space class, child of
 * 2), 5 another zone of the sector. */
static test_ptf_controller test_ptf_wreck_ctrl, test_ptf_nav_ctrl;
static void test_ptf_world(void) {
    memset(test_ptf_parts, 0, sizeof(test_ptf_parts));
    test_ptf_vtables();
    for (unsigned i = 0; i < 6; i++) {
        test_ptf_parts[i].vtable = test_ptf_vt_space;
        test_ptf_parts[i].id = 0x5000 + i;
    }
    test_ptf_parts[1].parent = (unsigned char *)&test_ptf_parts[0];
    test_ptf_parts[5].parent = (unsigned char *)&test_ptf_parts[0];
    test_ptf_parts[2].parent = (unsigned char *)&test_ptf_parts[1];
    test_ptf_parts[3].parent = (unsigned char *)&test_ptf_parts[1];
    test_ptf_parts[4].parent = (unsigned char *)&test_ptf_parts[2];
    test_ptf_parts[2].vtable = test_ptf_vt_object;
    test_ptf_parts[3].vtable = test_ptf_vt_object;
    test_ptf_wreck_ctrl.vtable = X4P(0x2c3f5f0u);
    test_ptf_wreck_ctrl.owner = &test_ptf_parts[2];
    test_ptf_nav_ctrl.vtable = X4P(PTF_NAV_VTABLE);
    test_ptf_nav_ctrl.owner = &test_ptf_parts[3];
    test_ptf_parts[2].controller = (unsigned char *)&test_ptf_wreck_ctrl;
    test_ptf_parts[3].controller = (unsigned char *)&test_ptf_nav_ctrl;
}
static unsigned test_ptf_native_calls;
static float test_ptf_native_value;
static void *test_ptf_native(void *a, float *m, void *b, uint64_t flag) {
    (void)a;
    (void)b;
    (void)flag;
    ++test_ptf_native_calls;
    m[0] = test_ptf_native_value;
    return (void *)0x77;
}
static unsigned test_ptf_gtr_calls, test_ptf_gtr_fault;
static void *test_ptf_gtr_a, *test_ptf_gtr_b;
static double test_ptf_gtr_time;
static void test_ptf_gtr(void *a, float *m, double time, void *b, unsigned char flag) {
    assert(!flag);
    ++test_ptf_gtr_calls;
    test_ptf_gtr_a = a;
    test_ptf_gtr_b = b;
    test_ptf_gtr_time = time;
    if (test_ptf_gtr_fault) {
        m[0] = -1.0f;
        *(volatile int *)(uintptr_t)8 = 1;
    }
    m[0] += 100.0f;
}
/* X4's walk for a chain without an Agent: one call of its end site (site 1); the second
 * row stands for an Agent's pose. */
static unsigned test_ptf_walks, test_ptf_walk_fault, test_ptf_walk_cls = PATH_THREAD_PASS;
static void *test_ptf_walk_from, *test_ptf_walk_to;
static const unsigned char *test_ptf_walk_tls, *test_ptf_walk_manager;
static unsigned char *test_ptf_walk_page;
static void test_ptf_walk(float *m, void *velocity, void **from, void **to) {
    assert(!velocity && ptf_dock_depth == 1);
    ++test_ptf_walks;
    test_ptf_walk_from = *from;
    test_ptf_walk_to = *to;
    if (test_ptf_walk_fault) {
        *(volatile int *)(uintptr_t)8 = 1;
    }
    if (test_ptf_walk_page) {
        ((ptf_hier_fn)(void *)(test_ptf_walk_page + 0x10u))(*from, m, *to, 0);
    } else {
        ptf_call_using(1, *from, m, *to, 0, test_ptf_walk_cls, test_ptf_walk_tls, test_ptf_native,
                       test_ptf_gtr, test_ptf_walk_manager);
    }
    m[5] += 1000.0f;
}
static void test_ptf_counts_reset(void) {
    ptf_dock_agents = ptf_siblings = ptf_parent_calls = ptf_parent_differs = 0;
    memset((void *)ptf_site_calls, 0, sizeof(ptf_site_calls));
    ptf_outside = ptf_trivial = ptf_spaces = ptf_diverted = ptf_objects = ptf_nav = ptf_not_ancestor =
            ptf_differs = ptf_failures = ptf_rows = ptf_dropped = ptf_tick_rows = 0;
}
static void test_path_transforms(void) {
    int saved_active = stats.active, saved_phase = boot_phase, owned_identities = !world_identities;
    uint64_t saved_issued = stats.issued;
    if (owned_identities) {
        world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                        MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    assert(world_identities && world_identity_record(0x5002, 0x176ad5) &&
           world_identity_record(0x5001, 0x13e75f));
    test_ptf_world();
    test_ptf_counts_reset();
    test_ptf_native_calls = test_ptf_gtr_calls = test_ptf_gtr_fault = 0;
    static ptf_row_t ring[PTF_RING];
    ptf_row_t *saved_ring = ptf_ring;
    ptf_ring = ring;
    memset(ring, 0, sizeof(ring));
    static unsigned char tls[0x400], manager[0x400];
    memset(tls, 0, sizeof(tls));
    memset(manager, 0, sizeof(manager));
    const double pass = 82.25;
    memcpy(manager + PTF_PASS_TIME, &pass, 8);
    unsigned char *wreck = (unsigned char *)&test_ptf_parts[2], *zone = (unsigned char *)&test_ptf_parts[1],
                  *sector = (unsigned char *)&test_ptf_parts[0];
    unsigned char *ship = (unsigned char *)&test_ptf_parts[3], *part = (unsigned char *)&test_ptf_parts[4],
                  *other = (unsigned char *)&test_ptf_parts[5];
    float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
#define PTF_CALL(site, a, b, flag, cls) \
    ptf_call_using(site, a, m, b, flag, cls, tls, test_ptf_native, test_ptf_gtr, manager)
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 2468;
    ptf_mode = PTF_SIM;
    /* Not armed: native. */
    InterlockedExchange(&ptf_active, 0);
    test_ptf_native_value = 5.0f;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == (void *)0x77 && m[0] == 5.0f &&
           ptf_outside == 1 && !test_ptf_gtr_calls);
    InterlockedExchange(&ptf_active, 1);
    /* A batch job in a joined pass: the composition at the pass time, a row for the wreck. */
    m[0] = 1.0f;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m && m[0] == 101.0f && test_ptf_gtr_calls == 1 &&
           test_ptf_native_calls == 1);
    assert(test_ptf_gtr_a == wreck && test_ptf_gtr_b == zone && test_ptf_gtr_time == pass &&
           ptf_diverted == 1 && ptf_objects == 1 && ptf_rows == 1);
    char out[2048];
    assert(ptf_row_text(0, out, sizeof(out)) > 0 &&
           strstr(out,
                  "index=0 tick=2468 site=walk_end mode=sim a=0000000000176ad5/0/0 b=000000000013e75f/0/0 object=0000000000176ad5/0/0 ctrl=02c3f5f0 time=40549000") &&
           strstr(out, "differs=0 sim=0000ca42") && !strstr(out, "native="));
    assert(!ptf_row_text(1, out, sizeof(out)));
    /* Two links up (a part of the wreck to the sector): the object found on the way. */
    assert(PTF_CALL(0, part, sector, 0, PATH_THREAD_PASS) == m && test_ptf_gtr_calls == 2 &&
           ptf_objects == 2 && ptf_rows == 2);
    /* Spaces only: native (static, the same everywhere), no row. */
    assert(PTF_CALL(2, zone, sector, 0, PATH_THREAD_PASS) == (void *)0x77 && test_ptf_gtr_calls == 2 &&
           ptf_spaces == 1 && ptf_diverted == 2 && ptf_objects == 2 && ptf_rows == 2);
    /* Other threads, a thread with a view, no TLS: native. */
    const unsigned classes[3] = {PATH_THREAD_MOVEWORKER, PATH_THREAD_MAIN, PATH_THREAD_OTHER};
    for (unsigned i = 0; i < 3; i++) {
        assert(PTF_CALL(1, wreck, zone, 0, classes[i]) == (void *)0x77);
    }
    *(uint32_t *)(tls + PTF_TLS_VIEW) = 1;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == (void *)0x77);
    *(uint32_t *)(tls + PTF_TLS_VIEW) = 0;
    assert(ptf_call_using(1, wreck, m, zone, 0, PATH_THREAD_PASS, NULL, test_ptf_native, test_ptf_gtr,
                          manager) == (void *)0x77);
    boot_phase = 2;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == (void *)0x77);
    boot_phase = 3;
    assert(ptf_outside == 7 && test_ptf_gtr_calls == 2);
    /* A flag, a == b: native. */
    assert(PTF_CALL(1, wreck, zone, 1, PATH_THREAD_PASS) == (void *)0x77 &&
           PTF_CALL(1, zone, zone, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_trivial == 2);
    /* b not an ancestor (a sibling zone, the wreck's own part): native. */
    assert(PTF_CALL(2, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
           PTF_CALL(1, wreck, part, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_not_ancestor == 2);
    /* An agent's ship on the way: native (its slot 0x1440 refreshes the
     * controller). Its back pointer must match. */
    assert(PTF_CALL(1, ship, zone, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_nav == 1);
    test_ptf_nav_ctrl.owner = wreck;
    assert(PTF_CALL(1, ship, zone, 0, PATH_THREAD_PASS) == m && ptf_nav == 1 && ptf_objects == 3);
    test_ptf_nav_ctrl.owner = ship;
    assert(test_ptf_gtr_calls == 3 && ptf_diverted == 3 && !ptf_failures);
    /* No pass time, a non-finite one, a faulting composition: native, counted as
     * failures, the matrix intact for it. */
    assert(ptf_call_using(1, wreck, m, zone, 0, PATH_THREAD_PASS, tls, test_ptf_native, test_ptf_gtr, NULL) ==
                   (void *)0x77 &&
           ptf_failures == 1 && !strcmp(ptf_stage, "pass_time"));
    const double nan = NAN;
    memcpy(manager + PTF_PASS_TIME, &nan, 8);
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_failures == 2);
    memcpy(manager + PTF_PASS_TIME, &pass, 8);
    test_ptf_gtr_fault = 1;
    m[0] = 9.0f;
    test_ptf_native_value = 6.0f;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == (void *)0x77 && m[0] == 6.0f &&
           ptf_failures == 3 && !strcmp(ptf_stage, "compose"));
    test_ptf_gtr_fault = 0;
    /* 'observe': both computed, the native result kept, differences counted and rowed (spaces too). */
    ptf_mode = PTF_OBSERVE;
    LONG64 rows = ptf_rows;
    test_ptf_native_value = 1.0f;
    m[0] = 1.0f;
    assert(PTF_CALL(2, zone, sector, 0, PATH_THREAD_PASS) == (void *)0x77 && m[0] == 1.0f &&
           ptf_differs == 1 && ptf_rows == rows + 1);
    assert(ptf_row_text((uint64_t)rows, out, sizeof(out)) > 0 &&
           strstr(out, "site=point_space mode=observe") && strstr(out, "object=- ctrl=00000000") &&
           strstr(out, "differs=1 sim=0000ca42") && strstr(out, " native=0000803f"));
    test_ptf_native_value = 101.0f;
    m[0] = 1.0f;
    assert(PTF_CALL(2, zone, sector, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_differs == 1 &&
           ptf_rows == rows + 1); /* equal: no row */
    ptf_mode = PTF_SIM;
    /* 'all': a span of spaces is composed too, and b beside a goes through their common live parent (the
     * sector): a's chain into the matrix, b's into an identity, the first in the second's frame. The stand-in
     * adds 100 to x per chain, so the position is the caller's again and both chains were composed. An
     * Agent's object on a chain: native. 'observe' rows the sibling calls that differ from the cache's
     * result. 'sim' leaves both cases native (asserted above). */
    {
        const LONG64 spaces0 = ptf_spaces, diverted0 = ptf_diverted, na0 = ptf_not_ancestor, nav0 = ptf_nav,
                     differs0 = ptf_differs, rows0 = ptf_rows;
        unsigned gtr0 = test_ptf_gtr_calls;
        ptf_mode = PTF_ALL;
        m[0] = 1.0f;
        assert(PTF_CALL(2, zone, sector, 0, PATH_THREAD_PASS) == m && m[0] == 101.0f &&
               ptf_spaces == spaces0 && ptf_diverted == diverted0 + 1 && test_ptf_gtr_calls == gtr0 + 1);
        m[0] = 1.0f;
        m[1] = 2.0f;
        m[2] = 3.0f;
        gtr0 = test_ptf_gtr_calls;
        assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == m &&
               test_ptf_gtr_calls == gtr0 + 2 && ptf_siblings == 1 && ptf_not_ancestor == na0);
        assert(m[0] == 1.0f && m[1] == 2.0f && m[2] == 3.0f && m[4] == 1.0f && m[9] == 1.0f &&
               m[14] == 1.0f && test_ptf_gtr_b == sector);
        assert(PTF_CALL(PTF_SITE_FORMATION, part, other, 0, PATH_THREAD_PASS) == m &&
               ptf_siblings == 2); /* a's chain holds the wreck: composed */
        test_ptf_native_value = 7.0f;
        assert(PTF_CALL(PTF_SITE_FORMATION, ship, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
               ptf_nav == nav0 + 1 && ptf_siblings == 2);
        assert(PTF_CALL(PTF_SITE_FORMATION, other, ship, 0, PATH_THREAD_PASS) == (void *)0x77 &&
               ptf_nav == nav0 + 2);
        static test_ptf_component alone;
        memset(&alone, 0, sizeof(alone));
        alone.vtable = test_ptf_vt_space; /* no common parent */
        assert(PTF_CALL(PTF_SITE_FORMATION, zone, (unsigned char *)&alone, 0, PATH_THREAD_PASS) ==
                       (void *)0x77 &&
               ptf_not_ancestor == na0 + 1);
        ptf_mode = PTF_OBSERVE;
        m[0] = 1.0f;
        test_ptf_native_value = 3.0f;
        LONG64 r0 = ptf_rows;
        assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
               m[0] == 3.0f && ptf_differs == differs0 + 1 && ptf_rows == r0 + 1 && ptf_siblings == 2);
        assert(ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 &&
               strstr(out, "site=formation mode=observe") && strstr(out, "differs=1 sim=0000803f") &&
               strstr(out, " native=00004040"));
        test_ptf_native_value = 1.0f;
        m[0] = 1.0f;
        assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
               ptf_differs == differs0 + 1 && ptf_rows == r0 + 1);
        /* 'observe' counts the calls whose chains have a published parent other than the live one (bank 1
         * here: +0x160). The stand-in components have none published, so every chain with a parent
         * differs until it is published. */
        {
            static const uint32_t bank = 1;
            ptf_test_bank = &bank;
            const LONG64 calls0 = ptf_parent_calls, parents0 = ptf_parent_differs;
            _Static_assert(offsetof(test_ptf_component, pad2) <= 0xe0 && sizeof(test_ptf_component) >= 0x168,
                           "room for the published parents");
            assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
                   ptf_parent_calls == calls0 + 1 && ptf_parent_differs == parents0 + 1);
            memcpy((unsigned char *)zone + 0x160, &sector, 8);
            memcpy((unsigned char *)other + 0x160, &sector, 8); /* published as live */
            assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
                   ptf_parent_calls == calls0 + 2 && ptf_parent_differs == parents0 + 1);
            memcpy((unsigned char *)zone + 0xe0, &other, 8); /* the other bank is not read */
            assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
                   ptf_parent_differs == parents0 + 1);
            memset((unsigned char *)zone + 0xe0, 0, 8);
            memset((unsigned char *)zone + 0x160, 0, 8);
            memset((unsigned char *)other + 0x160, 0, 8);
            ptf_test_bank = NULL;
            InterlockedExchange64(&ptf_site_calls[PTF_SITE_FORMATION],
                                  InterlockedCompareExchange64(&ptf_site_calls[PTF_SITE_FORMATION], 0, 0) -
                                          3);
        }
        ptf_mode = PTF_SIM;
        (void)rows0;
        InterlockedExchange64(&ptf_site_calls[PTF_SITE_FORMATION],
                              InterlockedCompareExchange64(&ptf_site_calls[PTF_SITE_FORMATION], 0, 0) - 7);
        InterlockedExchange64(&ptf_site_calls[2], InterlockedCompareExchange64(&ptf_site_calls[2], 0, 0) - 1);
    }
    /* The per-tick cap, reset by the tick check; failures fail it. */
    ptf_tick_rows = PTF_ROWS_PER_TICK;
    rows = ptf_rows;
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m && ptf_rows == rows && ptf_dropped == 1);
    ptf_installed = 0;
    assert(!ptf_check() && !ptf_tick_rows);
    ptf_failures = 0;
    assert(ptf_check());
    assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m && ptf_rows == rows + 1);
    /* Formation window: every formation call of its ticks is a row with its outcome and
     * result; other sites and ticks not. */
    assert(!ptf_window(0, 5) && !ptf_window(9, 5) && !ptf_window(1, 700) && ptf_window(2460, 2470));
    rows = ptf_rows;
    test_ptf_native_value = 7.0f;
    assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
           ptf_rows == rows + 1);
    assert(ptf_row_text((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, "site=formation ") &&
           strstr(out, " a=000000000013e75f/0/0 ") && strstr(out, " sim=0000e040") &&
           strstr(out, " outcome=not_ancestor chain="));
    assert(PTF_CALL(PTF_SITE_FORMATION, wreck, zone, 0, PATH_THREAD_MOVEWORKER) == (void *)0x77 &&
           ptf_rows == rows + 2);
    assert(ptf_row_text((uint64_t)rows + 1, out, sizeof(out)) > 0 && strstr(out, " outcome=outside"));
    assert(PTF_CALL(PTF_SITE_FORMATION, wreck, zone, 0, PATH_THREAD_PASS) == m &&
           ptf_rows == rows + 4); /* the object row and the window row */
    assert(ptf_row_text((uint64_t)rows + 3, out, sizeof(out)) > 0 && strstr(out, " outcome=diverted") &&
           ptf_row_text((uint64_t)rows + 2, out, sizeof(out)) > 0 && !strstr(out, "outcome="));
    assert(PTF_CALL(2, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_rows == rows + 4);
    /* rows_all: in the window a native fallback of any site is a row too (here site 2, not_ancestor). */
    ptf_window_all = 1;
    assert(PTF_CALL(2, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_rows == rows + 5);
    assert(ptf_row_text((uint64_t)rows + 4, out, sizeof(out)) > 0 &&
           strstr(out, " outcome=not_ancestor chain="));
    ptf_window_all = 0;
    /* the walk's own hop: a row for every call in the window */
    assert(PTF_CALL(0, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 && ptf_rows == rows + 6);
    rows = ptf_rows - 4;
    stats.issued = 2471;
    assert(PTF_CALL(PTF_SITE_FORMATION, zone, other, 0, PATH_THREAD_PASS) == (void *)0x77 &&
           ptf_rows == rows + 4);
    stats.issued = 2468;
    /* The steering step's dock sites run X4's walk; inside it the walk's sites divert spans of spaces and
     * parts too (outside they keep stock's bits there). A chain with an Agent's object is walked as well
     * (dock_agents). Every call in the window is a row. Not an ancestor, another thread: native, no walk. A
     * faulting walk: native, a failure. */
    {
        const LONG64 spaces0 = ptf_spaces, diverted0 = ptf_diverted, rows0 = ptf_rows,
                     walk_end0 = ptf_site_calls[1], failures0 = ptf_failures, na0 = ptf_not_ancestor;
        const unsigned gtr0 = test_ptf_gtr_calls;
        ptf_walk_native = test_ptf_walk;
        test_ptf_walk_tls = tls;
        test_ptf_walk_manager = manager;
        test_ptf_walks = 0;
        m[0] = 1.0f;
        m[5] = 0.0f;
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == m && m[0] == 101.0f &&
               m[5] == 1000.0f);
        assert(test_ptf_walks == 1 && test_ptf_walk_from == zone && test_ptf_walk_to == sector &&
               test_ptf_gtr_a == zone && test_ptf_gtr_b == sector && !ptf_dock_depth);
        assert(ptf_spaces == spaces0 && ptf_diverted == diverted0 + 2 && test_ptf_gtr_calls == gtr0 + 1 &&
               ptf_rows == rows0 + 1 && !ptf_dock_agents);
        assert(ptf_row_text((uint64_t)rows0, out, sizeof(out)) > 0 && strstr(out, "site=dock_point ") &&
               strstr(out, " outcome=diverted chain="));
        assert(PTF_CALL(PTF_SITE_DOCK + 1, part, sector, 0, PATH_THREAD_PASS) == m &&
               ptf_diverted == diverted0 + 4 &&
               ptf_rows == rows0 + 4); /* its object: the end site's row, the dock's, the window's */
        assert(ptf_row_text((uint64_t)rows0 + 3, out, sizeof(out)) > 0 && strstr(out, "site=dock_frame ") &&
               strstr(out, " outcome=diverted"));
        test_ptf_native_value = 7.0f;
        m[5] = 0.0f;
        assert(PTF_CALL(PTF_SITE_DOCK, ship, zone, 0, PATH_THREAD_PASS) == m && m[5] == 1000.0f &&
               test_ptf_walks == 3 && ptf_dock_agents == 1);
        assert(ptf_row_text((uint64_t)ptf_rows - 1, out, sizeof(out)) > 0 &&
               strstr(out, "site=dock_point ") && strstr(out, " outcome=diverted"));
        /* Sibling dock calls (common live ancestor sector): walked on both legs and composed in b's frame.
         * Only a call with no common ancestor falls back to native (not_ancestor). */
        {
            const LONG64 sib0 = ptf_siblings, da0 = ptf_dock_agents;
            m[0] = 1.0f;
            m[1] = 2.0f;
            m[2] = 3.0f;
            m[4] = 1.0f;
            m[5] = 0.0f;
            m[9] = 1.0f;
            m[14] = 1.0f;
            assert(PTF_CALL(PTF_SITE_DOCK, ship, other, 0, PATH_THREAD_PASS) == m && test_ptf_walks == 5 &&
                   ptf_dock_agents == da0 + 1 && ptf_siblings == sib0 + 1);
            m[0] = 1.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(PTF_SITE_DOCK, zone, other, 0, PATH_THREAD_PASS) == m && test_ptf_walks == 7 &&
                   ptf_dock_agents == da0 + 1 && ptf_siblings == sib0 + 2);
            static test_ptf_component dock_alone;
            memset(&dock_alone, 0, sizeof(dock_alone));
            dock_alone.vtable = test_ptf_vt_space;
            assert(PTF_CALL(PTF_SITE_DOCK, ship, (unsigned char *)&dock_alone, 0, PATH_THREAD_PASS) ==
                           (void *)0x77 &&
                   PTF_CALL(PTF_SITE_DOCK, zone, (unsigned char *)&dock_alone, 0, PATH_THREAD_PASS) ==
                           (void *)0x77 &&
                   ptf_not_ancestor == na0 + 2 && test_ptf_walks == 7);
        }
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_MOVEWORKER) == (void *)0x77 &&
               test_ptf_walks == 7);
        test_ptf_walk_fault = 1;
        m[0] = 9.0f;
        test_ptf_native_value = 6.0f;
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == (void *)0x77 && m[0] == 6.0f &&
               ptf_failures == failures0 + 1 && !strcmp(ptf_stage, "dock_walk") && !ptf_dock_depth);
        test_ptf_walk_fault = 0;
        ptf_failures = failures0;
        /* 'observe': the walk's result against the cache's, the native result kept; the walk's
         * own sites compose all the same. */
        {
            const LONG64 differs0 = ptf_differs;
            const unsigned gtr1 = test_ptf_gtr_calls;
            ptf_mode = PTF_OBSERVE;
            test_ptf_native_value = 3.0f;
            m[0] = 1.0f;
            assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == (void *)0x77 &&
                   m[0] == 3.0f && ptf_differs == differs0 + 1 && test_ptf_gtr_calls == gtr1 + 1);
            assert(ptf_row_text((uint64_t)ptf_rows - 2, out, sizeof(out)) > 0 &&
                   strstr(out, "site=dock_point mode=observe") && strstr(out, "differs=1 sim=0000ca42") &&
                   strstr(out, " native=00004040"));
            ptf_mode = PTF_SIM;
        }
        assert(InterlockedCompareExchange64(&ptf_site_calls[PTF_SITE_DOCK], 0, 0) == 9 &&
               InterlockedCompareExchange64(&ptf_site_calls[PTF_SITE_DOCK + 1], 0, 0) == 1 &&
               ptf_site_calls[1] == walk_end0 + 8);
        /* b == NULL on a SteeringBehaviour site (big_fight / chase): resolves a's live parent and walks
         * a -> live_parent(a); a root component with no parent stays trivial (native). */
        {
            const LONG64 da0 = ptf_dock_agents, triv0 = ptf_trivial, bf0 = ptf_site_calls[14];
            const unsigned walks0 = test_ptf_walks;
            m[0] = 1.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(14, ship, NULL, 0, PATH_THREAD_PASS) == m && m[5] == 1000.0f &&
                   test_ptf_walks == walks0 + 1 && test_ptf_walk_from == ship && test_ptf_walk_to == zone &&
                   ptf_dock_agents == da0 + 1);
            assert(PTF_CALL(14, sector, NULL, 0, PATH_THREAD_PASS) == (void *)0x77 &&
                   test_ptf_walks == walks0 + 1 && ptf_trivial == triv0 + 1);
            InterlockedExchange64(&ptf_site_calls[14], bf0);
            ptf_dock_agents = da0;
            ptf_trivial = triv0;
        }
        InterlockedExchange64(&ptf_site_calls[1], walk_end0);
        ptf_walk_native = NULL;
    }
    /* Dock rows: a dock site's call inside a Steering update (flight_current_model/slot) is a row with the
     * stepping ship, the outcome and the range test's inputs; outside one, or with the rows off, none. The
     * test redone: a ship at the approach point is within range, one 1 km off is not. */
    {
        const LONG64 dock0 = ptf_site_calls[PTF_SITE_DOCK], frame0 = ptf_site_calls[PTF_SITE_DOCK + 1],
                     walk_end0 = ptf_site_calls[1];
        static unsigned char model[0x400], agent[0x1000];
        memset(model, 0, sizeof(model));
        memset(agent, 0, sizeof(agent));
        static const uint32_t bank0 = 0;
        ptf_test_read_bank = &bank0;
        unsigned char *agent_p = agent, *ship_p = wreck;
        memcpy(model + 0x10, &agent_p, 8);
        memcpy(agent + 0xef0, &ship_p, 8);
        const float range[3] = {0.0f, 6.0f, 8.0f}, v[4] = {1.0f, 0.0f, 0.0f, 0.0f};
        const double timer = 5.5; /* range 10 m */
        memcpy(model + 0x2c0, range, 12);
        memcpy(model + 0x378, &timer, 8);
        memcpy(agent + 0xaa0, v, 16);
        agent[0xf5c] = 1;
        agent[0xac8] = 1;
        float slot[4] = {0.0f, 0.0f, 0.0f, 0.0f};
        ptf_walk_native = test_ptf_walk;
        test_ptf_walk_tls = tls;
        test_ptf_walk_manager = manager;
#define PTF_DOCK_M()                                                           \
    do {                                                                       \
        const float m0[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0}; \
        memcpy(m, m0, sizeof(m0));                                             \
    } while (0)
        LONG64 r0 = ptf_rows;
        PTF_DOCK_M();
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == m &&
               ptf_rows == r0 + 1); /* rows off: the window's only */
        assert(ptf_dock_rows_arm() && ptf_dock_rows);
        r0 = ptf_rows;
        PTF_DOCK_M();
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == m &&
               ptf_rows == r0 + 1); /* no Steering update on the thread */
        flight_current_model = model;
        flight_current_slot = slot;
        r0 = ptf_rows;
        PTF_DOCK_M();
        slot[0] = 1000.0f;
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == m && ptf_rows == r0 + 2);
        const float q[3] = {m[4] + m[0], m[5] + m[1],
                            m[6] + m[2]}; /* the approach point: v = the first axis */
        assert(ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, "site=dock_point ") &&
               strstr(out, " outcome=diverted dock=1 ship=0000000000176ad5/0/0 ") &&
               strstr(out,
                      " slot=00007a44000000000000000000000000 local=0000803f000000000000000000000000 range=000000000000c04000000041 ") &&
               strstr(out, " timer=0000000000001640 flags=010101000000") && !strstr(out, "chain=") &&
               !strstr(out, "native="));
        assert(ptf_row_text((uint64_t)r0 + 1, out, sizeof(out)) > 0 &&
               strstr(out, " outcome=diverted chain=")); /* the window row after it */
        memcpy(slot, q, 12);
        r0 = ptf_rows;
        PTF_DOCK_M();
        assert(PTF_CALL(PTF_SITE_DOCK, zone, sector, 0, PATH_THREAD_PASS) == m &&
               ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, " flags=010101000100"));
        const uint64_t pending = 1;
        memcpy(model + 0x388, &pending, 8);
        memset(model + 0x360, 0x11, 8);
        r0 = ptf_rows;
        PTF_DOCK_M(); /* dock_frame: no test redone */
        assert(PTF_CALL(PTF_SITE_DOCK + 1, zone, sector, 0, PATH_THREAD_MOVEWORKER) == (void *)0x77 &&
               ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, "site=dock_frame ") &&
               strstr(out, " outcome=outside dock=1 ") && strstr(out, " flags=010100000001"));
        /* With the option every row names the stepping ship: the Agent update's, else the
         * Steering model's agent's, else none. */
        r0 = ptf_rows;
        assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m && ptf_rows == r0 + 1 &&
               ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, "site=walk_end ") &&
               strstr(out, " ship=0000000000176ad5/0/0") && !strstr(out, "dock=1")); /* the model's */
        flight_current_model = flight_current_slot = NULL;
        r0 = ptf_rows;
        assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m &&
               ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, " ship=0000000000000000/"));
        agent_current = agent;
        r0 = ptf_rows;
        assert(PTF_CALL(1, wreck, zone, 0, PATH_THREAD_PASS) == m &&
               ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 && strstr(out, " ship=0000000000176ad5/0/0"));
        agent_current = NULL;
        /* Dock gate rows: a row when a docking ship's branch entry changes (new=1 first), none while it
         * stays; the cheap flag only counted; f5c cleared: a last row and the ship is forgotten; forgotten
         * too after 600 ticks without an update, or when its address holds another ship (runtime ID). */
        {
            uint64_t wreck_id;
            memcpy(&wreck_id, wreck + 8, 8);
            const int32_t m68 = 2;
            memcpy(model + 0x68, &m68, 4);
            memset(model + 0x360, 0, 16);
            memset(model + 0x388, 0, 8);
            memcpy(agent + 0xa90, &wreck_id, 8);
            const unsigned gates0 = ptf_gate_count;
            r0 = ptf_rows;
            ptf_gate_note(model, 5.0, 0);
            assert(ptf_rows == r0 + 1 && ptf_gate_count == gates0 + 1 &&
                   ptf_row_text((uint64_t)r0, out, sizeof(out)) > 0 &&
                   strstr(out,
                          " site=dock_gate dock=3 ship=0000000000176ad5/0/0 new=1 pending=0 f5c=1 ac8=1 m68=00000002 list=1 open=0 "
                          "dock_id=1 target=0000000000176ad5/0 timer=0000000000001640 cheap_now=0 full=1 cheap=0 bank=0 time=4014000000000000"));
            ptf_gate_note(model, 5.25, 1);
            ptf_gate_note(model, 5.5, 0);
            assert(ptf_rows == r0 + 1); /* unchanged: still time <= timer */
            ptf_gate_note(model, 6.0, 1);
            assert(ptf_rows == r0 + 2 && ptf_row_text((uint64_t)r0 + 1, out, sizeof(out)) > 0 &&
                   strstr(out, " new=0 ") && strstr(out, " open=1 ") &&
                   strstr(out, " cheap_now=1 full=2 cheap=2 "));
            const double later = 7.5;
            memcpy(model + 0x378, &later, 8);
            ptf_gate_note(model, 6.0, 0); /* a new next-check time */
            assert(ptf_rows == r0 + 3 && ptf_row_text((uint64_t)r0 + 2, out, sizeof(out)) > 0 &&
                   strstr(out, " open=0 ") && strstr(out, " timer=0000000000001e40 "));
            agent[0xf5c] = 0;
            ptf_gate_note(model, 6.1, 0);
            assert(ptf_rows == r0 + 4 && ptf_gate_count == gates0 &&
                   ptf_row_text((uint64_t)r0 + 3, out, sizeof(out)) > 0 &&
                   strstr(out, " new=0 pending=0 f5c=0 "));
            ptf_gate_note(model, 6.2, 0);
            assert(ptf_rows == r0 + 4); /* forgotten and not docking: nothing */
            agent[0xf5c] = 1;
            ptf_gate_note(model, 6.3, 0);
            assert(ptf_rows == r0 + 5 && ptf_row_text((uint64_t)r0 + 4, out, sizeof(out)) > 0 &&
                   strstr(out, " new=1 ") && strstr(out, " full=1 cheap=0 "));
            ptf_gate_sweep(stats.issued + PTF_GATE_FORGET - 1u);
            assert(ptf_gate_count == gates0 + 1); /* updated 599 ticks ago: kept */
            ptf_gate_sweep(stats.issued + PTF_GATE_FORGET);
            assert(ptf_gate_count == gates0);
            ptf_gate_note(model, 6.4, 0);
            assert(ptf_rows == r0 + 6 && ptf_row_text((uint64_t)r0 + 5, out, sizeof(out)) > 0 &&
                   strstr(out, " new=1 "));
            ptf_gate_find(ship_p)->id = wreck_id + 1;
            ptf_gate_note(model, 6.5, 0); /* another ship at that address */
            assert(ptf_rows == r0 + 7 && ptf_gate_count == gates0 + 1 &&
                   ptf_row_text((uint64_t)r0 + 6, out, sizeof(out)) > 0 && strstr(out, " new=1 "));
            ptf_dock_rows = 0;
            ptf_gate_note(model, 9.0, 0);
            assert(ptf_rows == r0 + 7);
            ptf_dock_rows = 1; /* the option off: none */
            ptf_gate_sweep(~0ull - PTF_GATE_FORGET);
            assert(ptf_gate_count == gates0);
            memset(model + 0x68, 0, 4);
            memset(agent + 0xa90, 0, 8);
            memcpy(model + 0x378, &timer, 8);
        }
        ptf_installed = 1;
        assert(ptf_dock_rows_arm());
        ptf_dock_rows = 0;
        assert(!ptf_dock_rows_arm());
        ptf_installed = 0; /* armed: no change */
        flight_current_model = flight_current_slot = NULL;
        ptf_test_read_bank = NULL;
        ptf_walk_native = NULL;
#undef PTF_DOCK_M
        InterlockedExchange64(&ptf_site_calls[PTF_SITE_DOCK], dock0);
        InterlockedExchange64(&ptf_site_calls[PTF_SITE_DOCK + 1], frame0);
        InterlockedExchange64(&ptf_site_calls[1], walk_end0);
    }
    ptf_installed = 1;
    assert(!ptf_window(1, 2) && ptf_window(2460, 2470));
    ptf_installed = 0;
    ptf_window_from = ptf_window_to = 0;
    rows = ptf_rows - 1;
    /* Rows evicted from the ring say so. */
    ptf_rows = PTF_RING + 5;
    assert(ptf_row_text(2, out, sizeof(out)) > 0 && !strcmp(out, "index=2 evicted=1"));
    ptf_rows = rows + 1;
    assert(ptf_status(out, sizeof(out)) > 0 && strstr(out, "mode=sim installed=0 ") &&
           strstr(out, " spaces=1 diverted=") &&
           strstr(out, " time=4054900000000000 sites=walk:2,walk_end:") &&
           strstr(out, "point_space:6,agent_space:0,formation:4,route:0,route_obstacle:0,") &&
           strstr(out, "route_obstacle:0,dock_point:9,dock_frame:1,dock_path_base:0,dock_path:0,undock_path:0,dock_setup:0,dock_step:0,big_fight:0,chase:0,avoid_fast:0,avoid_agent:0,avoid_neighbor:0,target_point:0,walk_vel:0,walk_end_vel:0,space_box:0,part_pose:0,walk_next_obj:0,walk_next_obj_2:0,fca_between:0,fca_transform:0,fca_space:0,wave_part:0") &&
           strstr(out, " dock_agents=2 siblings=4 parents="));
    assert(!ptf_status(out, 40));
    /* The route calculator's two calls (its own thread: no pass class, a view word set): route and
     * route_obstacle walk through PTF_WALK (read bank for Agent ships, live transforms at the pass time for
     * drifting objects, spaces, and sibling zones); nested walk_end calls on PATH_THREAD_OTHER compose at the
     * pass time too. Only a missing common live ancestor, missing pass time or non-admitted frame stays native. */
    {
        const LONG64 diverted0 = ptf_diverted, spaces0 = ptf_spaces, nav0 = ptf_nav, na0 = ptf_not_ancestor,
                     outside0 = ptf_outside, failures0 = ptf_failures, dock_agents0 = ptf_dock_agents,
                     siblings0 = ptf_siblings;
        const unsigned gtr0 = test_ptf_gtr_calls, walks0 = test_ptf_walks;
        const uint32_t viewing = 1, unviewed = 0;
        test_ptf_component route_alone;
        memset(&route_alone, 0, sizeof(route_alone));
        route_alone.vtable = test_ptf_vt_space;
        route_alone.id = 0x5098;
        memcpy(tls + PTF_TLS_VIEW, &viewing, 4);
        ptf_walk_native = test_ptf_walk;
        test_ptf_walk_cls = PATH_THREAD_OTHER;
        test_ptf_walk_tls = tls;
        test_ptf_walk_manager = manager;
        test_ptf_native_value = 5.0f;
        for (unsigned site = PTF_SITE_ROUTE; site <= PTF_SITE_ROUTE + 1u; site++) {
            m[0] = 1.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, wreck, zone, 0, PATH_THREAD_OTHER) == m && m[0] == 101.0f &&
                   m[5] == 1000.0f && test_ptf_gtr_time == pass && test_ptf_gtr_a == wreck &&
                   test_ptf_gtr_b == zone);
            m[0] = 0.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, part, sector, 0, PATH_THREAD_OTHER) == m && m[5] == 1000.0f &&
                   test_ptf_gtr_a == part);
            m[0] = 2.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, zone, sector, 0, PATH_THREAD_OTHER) == m && m[0] == 102.0f &&
                   m[5] == 1000.0f && test_ptf_gtr_a == zone && test_ptf_gtr_b == sector);
            /* Agent ship obstacle (chain < 0): walked via PTF_WALK, counted in dock_agents (not native nav). */
            m[0] = 0.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, ship, zone, 0, PATH_THREAD_OTHER) == m && m[5] == 1000.0f &&
                   test_ptf_walk_from == ship && test_ptf_walk_to == zone);
            /* Sibling zones in same sector (ship & wreck -> other): both legs walked to sector, counted in siblings. */
            m[0] = 0.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, ship, other, 0, PATH_THREAD_OTHER) == m);
            m[0] = 0.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(site, wreck, other, 0, PATH_THREAD_OTHER) == m);
            /* No common live ancestor: falls back cleanly to native NOT_ANCESTOR. */
            assert(PTF_CALL(site, wreck, (unsigned char *)&route_alone, 0, PATH_THREAD_OTHER) != m &&
                   m[0] == 5.0f);
        }
        /* Per site: 4 ancestor walks + 2 sibling walks (2 legs each) = 8 walks; 6 outer diverts + 6 nested
         * non-ship walk_end diverts (wreck, part, zone, other, wreck, other) = 12 diverts; 2 nested ship legs
         * hit test_ptf_walk's nav fallback inside walk_end. */
        assert(test_ptf_walks == walks0 + 16 && ptf_diverted == diverted0 + 24 &&
               test_ptf_gtr_calls == gtr0 + 12 && ptf_dock_agents == dock_agents0 + 4 &&
               ptf_siblings == siblings0 + 4 && ptf_spaces == spaces0 && ptf_nav == nav0 + 4 &&
               ptf_not_ancestor == na0 + 2 && ptf_outside == outside0);
        assert(ptf_call_using(PTF_SITE_ROUTE, wreck, m, zone, 0, PATH_THREAD_OTHER, tls, test_ptf_native,
                              test_ptf_gtr, NULL) != m);
        boot_phase = 2;
        assert(PTF_CALL(PTF_SITE_ROUTE + 1u, wreck, zone, 0, PATH_THREAD_OTHER) != m);
        boot_phase = 3;
        assert(ptf_outside == outside0 + 2 && test_ptf_gtr_calls == gtr0 + 12 && ptf_failures == failures0);
        assert(ptf_status(out, sizeof(out)) > 0 && strstr(out, "formation:4,route:8,route_obstacle:8,") &&
               strstr(out, "route_obstacle:8,dock_point:9"));
        test_ptf_walk_cls = PATH_THREAD_PASS;
        ptf_walk_native = NULL;
        memcpy(tls + PTF_TLS_VIEW, &unviewed, 4);
    }
    /* TargetPoint::GetTransformInSpace (site 19: 0xa30e32): diverts both direct NavCtrl target chains
     * (ship -> zone, e.g. SteeringFlightControlModel aiming at a moving ship) and sibling chains where the
     * target frame b is a moving NavCtrl ship (wreck -> ship, e.g. waypoint arrival test in PathPass). */
    {
        const unsigned tp_site = PTF_SITE_TARGET_POINT;
        const LONG64 div0 = ptf_diverted, da0 = ptf_dock_agents, sib0 = ptf_siblings, fail0 = ptf_failures;
        ptf_walk_native = test_ptf_walk;
        m[0] = 1.0f;
        m[5] = 0.0f;
        assert(PTF_CALL(tp_site, ship, zone, 0, PATH_THREAD_PASS) == m && m[5] == 1000.0f);
        assert(ptf_diverted == div0 + 1 && ptf_dock_agents == da0 + 1 && ptf_siblings == sib0 &&
               ptf_failures == fail0);
        m[0] = 0.0f;
        m[4] = 1.0f;
        m[5] = 0.0f;
        m[9] = 1.0f;
        m[14] = 1.0f;
        /* Sibling walk calls walk(wreck->zone) [nested walk_end diverts: +1] and walk(ship->zone) [nav],
         * then sibling itself diverts (+1): total ptf_diverted == div0 + 3. */
        assert(PTF_CALL(tp_site, wreck, ship, 0, PATH_THREAD_PASS) == m);
        assert(ptf_diverted == div0 + 3 && ptf_dock_agents == da0 + 2 && ptf_siblings == sib0 + 1 &&
               ptf_failures == fail0);
        assert(ptf_site_calls[tp_site] == 2);
        /* walk_vel (20) and walk_end_vel (21) live inside PTF_WALK: must compose via gtr without recursing. */
        {
            const unsigned walks0 = test_ptf_walks, gtr0 = test_ptf_gtr_calls;
            m[0] = 1.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(PTF_SITE_WALK_VEL, wreck, zone, 0, PATH_THREAD_PASS) == m && m[0] == 101.0f &&
                   m[5] == 0.0f && test_ptf_walks == walks0 && test_ptf_gtr_calls == gtr0 + 1);
            m[0] = 2.0f;
            m[5] = 0.0f;
            assert(PTF_CALL(PTF_SITE_WALK_END_VEL, wreck, zone, 0, PATH_THREAD_PASS) == m && m[0] == 102.0f &&
                   m[5] == 0.0f && test_ptf_walks == walks0 && test_ptf_gtr_calls == gtr0 + 2);
        }
        ptf_walk_native = NULL;
    }
#undef PTF_CALL
    InterlockedExchange(&ptf_active, 0);
    ptf_mode = PTF_OFF;
    ptf_ring = saved_ring;
    ptf_stage = "idle";
    test_ptf_counts_reset();
    ptf_last_time = 0;
    stats.active = saved_active;
    boot_phase = saved_phase;
    stats.issued = saved_issued;
    if (owned_identities) {
        VirtualFree(world_identities, 0, MEM_RELEASE);
        world_identities = NULL;
        world_identity_count = 0;
    }
    puts("path transforms: pass jobs compose at the pass time; other threads, views, flags, non-ancestors, agents native; failures, observe, rows, cap, check, status; route calls compose drifting objects at the pass time PASS");
}
static void test_path_transforms_native_image(const char *path) {
    unsigned char *prior = image;
    DWORD saved_ui = ui_thread, saved_main = main_thread;
    uint32_t saved_active = stats.active;
    uint64_t saved_issued = stats.issued;
    int saved_boot = boot_mode, saved_phase = boot_phase, saved_path = path_installed;
    unsigned saved_options = path_options;
    LONG saved_open = path_pass_open;
    image = test_pmath_map(path);
    assert(ptf_pinned());
    for (unsigned i = 0; i < PTF_SITES; i++) {
        assert(ptf_site_state(i) == 0);
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        assert(ptf_avoid_walk_state(i) == 0);
    }
    unsigned char walk[PTF_WALK_SIZE], point[0x18], avoid_orig[0xe57], convert_orig[0x520];
    memcpy(walk, X4P(PTF_WALK), sizeof(walk));
    memcpy(point, X4P(0xe8d5dc), sizeof(point));
    memcpy(avoid_orig, X4P(X4_RVA_AVOIDANCE_CACHE_REFRESH_WHOLE), sizeof(avoid_orig));
    memcpy(convert_orig, X4P(0xe8be60u), sizeof(convert_orig));
    /* Refused: not the serial join, not before the first admitted frame, a mode. */
    stats.active = 1;
    stats.issued = 0;
    boot_mode = 1;
    boot_phase = 0;
    ui_thread = GetCurrentThreadId();
    path_installed = 1;
    path_options = 0;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "state"));
    path_options = 1;
    stats.issued = 1;
    assert(!ptf_arm(PTF_SIM));
    stats.issued = 0;
    assert(!ptf_arm(PTF_OFF) && !ptf_arm(7));
    /* A changed pin and a foreign site refuse before anything is written. */
    X4P(0xeac06f + 4)[0] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "pins"));
    X4P(0xeac06f + 4)[0] ^= 1;
    X4P(0xa30e24u)[0] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "pins"));
    X4P(0xa30e24u)[0] ^= 1;
    X4P(0xe90fceu)[0] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "pins"));
    X4P(0xe90fceu)[0] ^= 1;
    X4P(ptf_sites[2].site + 1)[0] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "sites"));
    X4P(ptf_sites[2].site + 1)[0] ^= 1;
    X4P(ptf_avoid_walks[0].rva)[2] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "sites"));
    X4P(ptf_avoid_walks[0].rva)[2] ^= 1;
    X4P(ptf_avoid_walks[8].rva)[2] ^= 1;
    assert(!ptf_arm(PTF_SIM) && !strcmp(ptf_stage, "sites"));
    X4P(ptf_avoid_walks[8].rva)[2] ^= 1;
    assert(!ptf_installed && !ptf_done && !ptf_avoid_walks_done);
    /* Armed: the calls go to the stubs and AvoidanceCacheRefresh walks read live +0x70; other readers see X4's bytes. */
    assert(ptf_arm(PTF_SIM) && ptf_installed && ptf_done == (1u << PTF_SITES) - 1 &&
           ptf_avoid_walks_done == (1u << PTF_AVOID_WALKS) - 1 && ptf_owned() && ptf_check() &&
           !strcmp(ptf_stage, "armed"));
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        assert(ptf_avoid_walk_state(i) == 1);
    }
    /* AvoidanceCacheRefresh whole pin (gravidar_shadow) still sees X4's original bytes through fp_patch_view. */
    assert(memcmp(X4P(X4_RVA_AVOIDANCE_CACHE_REFRESH_WHOLE), avoid_orig, sizeof(avoid_orig)));
    assert(hash_ok(X4P(X4_RVA_AVOIDANCE_CACHE_REFRESH_WHOLE), sizeof(avoid_orig),
                   "36298ef739653940d9d234e26cd1250fac0fc0a700b5c85ca955ba685a3ba54b"));
    {
        unsigned char view[0xe57];
        assert(read_local(X4P(X4_RVA_AVOIDANCE_CACHE_REFRESH_WHOLE), view, sizeof(view)) &&
               !memcmp(view, avoid_orig, sizeof(view)));
    }
    /* SplineCalculator::Run whole pin also sees X4's original bytes through fp_patch_view despite the 3 live-parent hops. */
    {
        unsigned char run_view[12288];
        const x4_function *const run_pin[] = {&x4_fn_spline_calculator_run};
        assert(x4_require(run_pin, 1, run_view, sizeof(run_view)));
    }
    /* convert_path_point (0xe8be60) pin also sees X4's original bytes through fp_patch_view despite the 2 live-parent hops. */
    assert(memcmp(X4P(0xe8be60u), convert_orig, sizeof(convert_orig)));
    assert(hash_ok(X4P(0xe8be60u), sizeof(convert_orig),
                   "4c0e585c1be84586d171aa40f14ccdc0724bcf3167dc0be62eac7150fc95300e"));
    {
        unsigned char cview[0x520];
        assert(read_local(X4P(0xe8be60u), cview, sizeof(cview)) && !memcmp(cview, convert_orig, sizeof(cview)));
    }
    assert(ptf_arm(PTF_SIM) && !ptf_arm(PTF_OBSERVE)); /* a reloaded UI state: only the same mode */
    for (unsigned i = 0; i < PTF_SITES; i++) {
        assert(ptf_site_state(i) == 1);
        int32_t d;
        memcpy(&d, X4P(ptf_sites[i].site) + 1, 4);
        assert(X4P(ptf_sites[i].site) + 5 + d == ptf_page + 0x10u * i);
    }
    assert(memcmp(X4P(PTF_WALK), walk, sizeof(walk)) && hash_ok(X4P(PTF_WALK), PTF_WALK_SIZE, PTF_WALK_SHA) &&
           ptf_pinned());
    /* The dock sites lie in the steering step, which the join, the request and the solver pin whole: still the file's bytes. */
    assert(ptf_sites[PTF_SITE_DOCK].site > 0xec7200u &&
           ptf_sites[PTF_SITE_DOCK + 1].site < 0xec7200u + 10109u &&
           hash_ok(X4P(0xec7200u), 10109,
                   "bff420d07fb655ff195560b395af5decc0ab5b2ecf9691481e578eb3282eb796"));
    {
        int32_t d;
        memcpy(&d, X4P(0xec7cffu), 4);
        assert(X4P(0xec7d03u) + d == ptf_page + 0x10u * PTF_SITE_DOCK);
    }
    {
        unsigned char view[PTF_WALK_SIZE];
        assert(read_local(X4P(PTF_WALK), view, sizeof(view)) && !memcmp(view, walk, sizeof(view)));
    }
    {
        unsigned char view[0x18];
        assert(read_local(X4P(0xe8d5dc), view, sizeof(view)) && !memcmp(view, point, sizeof(view)));
    }
    /* Each stub, entered as a job thread in a joined pass, runs the real GetTransformRelativeTo over the fake
     * components at the pass time: the zone's child (fast path) and the two links of the wreck's part. */
    test_ptf_world();
    test_ptf_counts_reset();
    static unsigned char tls[0x400], manager[0x400];
    memset(tls, 0, sizeof(tls));
    memset(manager, 0, sizeof(manager));
    const double pass = 82.25;
    memcpy(manager + PTF_PASS_TIME, &pass, 8);
    unsigned char *saved_manager;
    memcpy(&saved_manager, X4P(PTF_MANAGER), 8);
    {
        unsigned char *mp = manager;
        memcpy(X4P(PTF_MANAGER), &mp, 8);
    }
    ptf_test_tls = tls;
    ptf_hier_native = test_ptf_native;
    ptf_gtr_native = NULL;
    ptf_walk_native = test_ptf_walk;
    test_ptf_walk_page = ptf_page; /* the dock stubs: the walk stand-in calls the end site's stub */
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 2468;
    ui_thread = GetCurrentThreadId() + 1;
    main_thread = GetCurrentThreadId() + 2;
    path_pass_open = 1;
    unsigned char *wreck = (unsigned char *)&test_ptf_parts[2], *zone = (unsigned char *)&test_ptf_parts[1],
                  *part = (unsigned char *)&test_ptf_parts[4];
    for (unsigned i = 0; i <= PTF_SITE_WALK_END_VEL; i++) {
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        __declspec(align(16)) float vel[8] = {0};
        test_ptf_locals = 0;
        test_ptf_seen_time = 0;
        if (ptf_sites[i].kind == PTF_KIND_FRAME) {
            ptf_frame_fn fstub = (ptf_frame_fn)(void *)(ptf_page + 0x10u * i);
            fstub(wreck, m, vel, zone, 0, 1);
        } else {
            ptf_hier_fn stub = (ptf_hier_fn)(void *)(ptf_page + 0x10u * i);
            assert(stub(wreck, m, zone, 0) == m);
        }
        const int is_walked = i >= PTF_SITE_ROUTE && i <= PTF_SITE_TARGET_POINT;
        assert(test_ptf_locals == 1 && test_ptf_seen_time == pass);
        assert(m[0] == 31.0f && m[1] == 62.0f && m[2] == 93.0f && m[4] == 1.0f && m[9] == 1.0f &&
               m[14] == 1.0f && m[5] == (is_walked ? 1000.0f : 0.0f));
        float n[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        test_ptf_locals = 0;
        if (ptf_sites[i].kind == PTF_KIND_FRAME) {
            ptf_frame_fn fstub = (ptf_frame_fn)(void *)(ptf_page + 0x10u * i);
            fstub(part, n, vel, zone, 0, 1);
        } else {
            ptf_hier_fn stub = (ptf_hier_fn)(void *)(ptf_page + 0x10u * i);
            assert(stub(part, n, zone, 0) == n);
        }
        assert(test_ptf_locals == 2 && n[0] == 80.0f && n[1] == 160.0f && n[2] == 240.0f);
        assert(InterlockedCompareExchange64(&ptf_site_calls[i], 0, 0) == 2);
    }
    /* Sites 0..21 (22 sites) ran 2 calls each; sites 5..19 (15 walked sites) also made 2 nested walk_end calls. */
    {
        const LONG64 xform_sites = PTF_SITE_WALK_END_VEL + 1u;
        const LONG64 walked_sites = PTF_SITE_TARGET_POINT - PTF_SITE_ROUTE + 1u;
        assert(ptf_diverted == 2 * xform_sites + 2 * walked_sites &&
               ptf_objects == 2 * xform_sites + 2 * walked_sites && !ptf_failures &&
               ptf_site_calls[1] == 2 + 2 * walked_sites && !ptf_dock_agents);
    }
    /* The pathing walk's two velocity calls, X4's own code on them: the wreck's speed and spin are added to what
     * the walk hands in (also to nothing), and a part of it 50, 100, 150 away sweeps with the spin of 0.5 about z:
     * (-50, 25, 0) more. X4 passes 0, 0 there. */
    for (unsigned i = PTF_SITE_WALK_VEL; i <= PTF_SITE_WALK_END_VEL; i++) {
        ptf_frame_fn fstub = (ptf_frame_fn)(void *)(ptf_page + 0x10u * i);
        __declspec(align(16)) float m[16] = {1, 2, 3, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        __declspec(align(16)) float vel[8] = {0};
        const LONG64 div0 = ptf_diverted;
        fstub(wreck, m, vel, zone, 0, 0);
        assert(m[0] == 31.0f && m[1] == 62.0f && m[2] == 93.0f);
        assert(vel[0] == 3.0f && vel[1] == 4.0f && vel[2] == 5.0f && !vel[4] && !vel[5] && vel[6] == 0.5f);
        __declspec(align(16)) float n[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        __declspec(align(16)) float part_vel[8] = {1.0f, 0, 0, 0, 0, 0, 0.25f, 0};
        fstub(part, n, part_vel, zone, 0, 0);
        assert(n[0] == 80.0f && n[1] == 160.0f && n[2] == 240.0f);
        assert(part_vel[0] == -46.0f && part_vel[1] == 29.0f && part_vel[2] == 5.0f && part_vel[6] == 0.75f);
        assert(ptf_diverted == div0 + 2 && !ptf_failures);
    }
    /* AvoidanceCacheRefresh non-zero velocity: single-link (wreck->zone) keeps vel unchanged; multi-link
     * (part->zone) rotates linear velocity by parent(part)->zone's basis (where test_ptf_walk sets m[5]=1000). */
    {
        ptf_frame_fn avoid_stub = (ptf_frame_fn)(void *)(ptf_page + 0x10u * PTF_SITE_AVOID);
        __declspec(align(16)) float m1[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        __declspec(align(16)) float v1[8] = {1, 2, 3, 0, 4, 5, 6, 0};
        avoid_stub(wreck, m1, v1, zone, 0, 1);
        assert(v1[0] == 1.0f && v1[1] == 2.0f && v1[2] == 3.0f && v1[4] == 4.0f);
        __declspec(align(16)) float m2[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        __declspec(align(16)) float v2[8] = {1, 2, 3, 0, 4, 5, 6, 0};
        avoid_stub(part, m2, v2, zone, 0, 1);
        assert(v2[0] == 1.0f && v2[1] == 1002.0f && v2[2] == 3.0f && v2[4] == 4.0f && !ptf_failures);
    }
    /* Site 22 (space_box: 0xe90fd8 -> 0x83b850): live parent Sector walk + real GetTransformRelativeTo(flag=1)
     * + Box::Contains, completely ignoring NULL published parent (+0xe0). */
    {
        struct {
            test_ptf_component base;
            unsigned char pad3[PTF_SPACE_BOX_OFF - sizeof(test_ptf_component)];
            void *box_vt;
        } fake_space;
        memset(&fake_space, 0, sizeof(fake_space));
        test_ptf_parts[0].vtable = test_ptf_vt_sector;
        fake_space.base.vtable = test_ptf_vt_space;
        fake_space.base.parent = (unsigned char *)&test_ptf_parts[0]; /* live parent = sector; +0xe0 = NULL */
        fake_space.box_vt = test_ptf_vt_box;
        ptf_contains_fn sb_stub = (ptf_contains_fn)(void *)(ptf_page + 0x10u * PTF_SITE_SPACE_BOX);
        const float inside_pos[4] = {1.0f, -2.0f, 3.0f, 0.0f};
        const float outside_pos[4] = {50.0f, 0.0f, 0.0f, 0.0f};
        test_ptf_seen_time = 0;
        assert(sb_stub(&fake_space, inside_pos) == 1 && test_ptf_seen_time == pass &&
               test_ptf_box_local[0] == 1.0f && test_ptf_box_local[1] == -2.0f &&
               test_ptf_box_local[2] == 3.0f);
        assert(sb_stub(&fake_space, outside_pos) == 0 && ptf_site_calls[PTF_SITE_SPACE_BOX] == 2 &&
               !ptf_failures);
        test_ptf_parts[0].vtable = test_ptf_vt_space;
    }
    /* Site 23 (part_pose: 0x74c545 -> 0x74ccb0): returns deterministic static part+0xf0 on pathing pass
     * (view == 0) even when part has animated flags 0x30; falls back to native 0x74ccb0 when view == 1. */
    {
        unsigned char fake_comp[0x200], fake_part[0x140];
        memset(fake_comp, 0, sizeof(fake_comp));
        memset(fake_part, 0, sizeof(fake_part));
        fake_part[0xe8] = 0x30; /* animated flag set, but pathing pass must still return static +0xf0 */
        ptf_part_pose_fn pp_stub = (ptf_part_pose_fn)(void *)(ptf_page + 0x10u * PTF_SITE_PART_POSE);
        const LONG64 div0 = ptf_diverted, out0 = ptf_outside;
        assert(pp_stub(fake_comp, fake_part) == fake_part + PTF_PART_STATIC_POSE &&
               ptf_diverted == div0 + 1 && ptf_outside == out0);
        /* UI/render view == 1: keeps native 0x74ccb0 (clear animated flag so real 0x74ccb0 returns +0xf0). */
        fake_part[0xe8] = 0;
        *(uint32_t *)(tls + PTF_TLS_VIEW) = 1;
        assert(pp_stub(fake_comp, fake_part) == fake_part + PTF_PART_STATIC_POSE &&
               ptf_outside == out0 + 1 && ptf_diverted == div0 + 1);
        *(uint32_t *)(tls + PTF_TLS_VIEW) = 0;
        assert(ptf_site_calls[PTF_SITE_PART_POSE] == 2 && !ptf_failures);
        /* Site 29 (wave_part: 0xede103 -> 0x74ccb0): the same rule, its own count. */
        fake_part[0xe8] = 0x30;
        pp_stub = (ptf_part_pose_fn)(void *)(ptf_page + 0x10u * PTF_SITE_WAVE_PART);
        assert(pp_stub(fake_comp, fake_part) == fake_part + PTF_PART_STATIC_POSE &&
               ptf_diverted == div0 + 2 && ptf_site_calls[PTF_SITE_WAVE_PART] == 1 && !ptf_failures);
        /* as X4 calls it: the wave's speed, in xmm2, and all the rest is there afterwards */
        test_keeps_all((const void *)pp_stub, fake_comp, fake_part, (uintptr_t)fake_part + PTF_PART_STATIC_POSE);
        assert(ptf_diverted == div0 + 3 && ptf_site_calls[PTF_SITE_WAVE_PART] == 2);
    }
    /* Sites 24..25 (walk_next_obj, walk_next_obj_2 -> 0xf231e0): walk live +0x70 ignoring NULL +0xe0,
     * acquire intrusive refcount (+0x44 1->2, +0x40 += 1), honor inc_self and stop_at. */
    {
        int32_t rc = 1, st = 1;
        memcpy(wreck + PTF_REFCOUNT_OFF, &rc, 4);
        memcpy(wreck + PTF_REFSTATE_OFF, &st, 4);
        ptf_walk_obj_fn w1 = (ptf_walk_obj_fn)(void *)(ptf_page + 0x10u * PTF_SITE_WALK_OBJ);
        ptf_walk_obj_fn w2 = (ptf_walk_obj_fn)(void *)(ptf_page + 0x10u * (PTF_SITE_WALK_OBJ + 1u));
        void *res = NULL;
        assert(w1(part, &res, 1, NULL) == &res && res == wreck);
        memcpy(&rc, wreck + PTF_REFCOUNT_OFF, 4);
        memcpy(&st, wreck + PTF_REFSTATE_OFF, 4);
        assert(rc == 2 && st == 2);
        res = (void *)0x1;
        assert(w2(wreck, &res, 0, NULL) == &res && res == NULL);
        res = (void *)0x1;
        assert(w1(part, &res, 1, wreck) == &res && res == NULL && !ptf_failures);
    }
    /* Sites 26..28 (fca_between, fca_transform, fca_space -> 0x3d8f90): live +0x70 common ancestor + refcount. */
    {
        unsigned char *sector = (unsigned char *)&test_ptf_parts[0];
        unsigned char *other = (unsigned char *)&test_ptf_parts[5];
        int32_t rc = 1, st = 1;
        memcpy(sector + PTF_REFCOUNT_OFF, &rc, 4);
        memcpy(sector + PTF_REFSTATE_OFF, &st, 4);
        for (unsigned k = 0; k < 3u; k++) {
            ptf_common_ancestor_fn fca =
                    (ptf_common_ancestor_fn)(void *)(ptf_page + 0x10u * (PTF_SITE_COMMON_ANCESTOR + k));
            void *res = NULL;
            assert(fca(part, &res, other, 1, 1, NULL) == &res && res == sector);
        }
        memcpy(&rc, sector + PTF_REFCOUNT_OFF, 4);
        memcpy(&st, sector + PTF_REFSTATE_OFF, 4);
        assert(rc == 4 && st == 2);
        ptf_common_ancestor_fn fca0 =
                (ptf_common_ancestor_fn)(void *)(ptf_page + 0x10u * PTF_SITE_COMMON_ANCESTOR);
        void *res = (void *)0x1;
        assert(fca0(part, &res, other, 1, 1, sector) == &res && res == NULL && !ptf_failures);
    }
    ptf_walk_native = NULL;
    test_ptf_walk_page = NULL;
    /* The MoveWorker gets the native call. */
    ui_thread = GetCurrentThreadId();
    {
        float m[16] = {0};
        const LONG64 out0 = ptf_outside;
        test_ptf_native_value = 4.0f;
        assert(((ptf_hier_fn)(void *)(ptf_page + 0x10u))(wreck, m, zone, 0) == (void *)0x77 && m[0] == 4.0f &&
               ptf_outside == out0 + 1);
    }
    memcpy(X4P(PTF_MANAGER), &saved_manager, 8);
    ptf_test_tls = NULL;
    ptf_hier_native = NULL;
    /* Tamper: the tick check stops the gate; a foreign site or walk hop is not restored over. */
    stats.issued = 0;
    boot_phase = 0;
    X4P(ptf_avoid_walks[0].rva)[1] ^= 1;
    assert(!ptf_owned() && !ptf_check() && !strcmp(ptf_stage, "site_changed"));
    X4P(ptf_avoid_walks[0].rva)[1] ^= 1;
    ptf_failures = 0;
    assert(ptf_owned());
    unsigned char keep[4];
    memcpy(keep, X4P(ptf_sites[3].site) + 1, 4);
    X4P(ptf_sites[3].site + 1)[0] ^= 1;
    assert(!ptf_owned() && !ptf_check() && !strcmp(ptf_stage, "site_changed"));
    ptf_restore();
    assert(ptf_installed && ptf_done == (1u << 3) && !ptf_avoid_walks_done &&
           !strcmp(ptf_stage, "restore_foreign"));
    memcpy(X4P(ptf_sites[3].site) + 1, keep, 4);
    ptf_restore();
    ptf_failures = 0;
    assert(!ptf_installed && ptf_restored && !ptf_done && !ptf_avoid_walks_done &&
           !memcmp(X4P(PTF_WALK), walk, sizeof(walk)) && !memcmp(X4P(0xe8d5dc), point, sizeof(point)) &&
           !memcmp(X4P(X4_RVA_AVOIDANCE_CACHE_REFRESH_WHOLE), avoid_orig, sizeof(avoid_orig)) &&
           !memcmp(X4P(0xe8be60u), convert_orig, sizeof(convert_orig)) && !ptf_on());
    for (unsigned i = 0; i < PTF_SITES; i++) {
        assert(ptf_site_state(i) == 0);
    }
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        assert(ptf_avoid_walk_state(i) == 0);
    }
    char out[2048];
    assert(ptf_status(out, sizeof(out)) > 0 && strstr(out, "mode=sim installed=0 restored=1 stage=restored"));
    /* 'observe' leaves the AvoidanceCacheRefresh walk hops untouched while still owning the call stubs. */
    ptf_restored = 0;
    assert(ptf_arm(PTF_OBSERVE) && !ptf_avoid_walks_done && ptf_owned());
    for (unsigned i = 0; i < PTF_AVOID_WALKS; i++) {
        assert(ptf_avoid_walk_state(i) == 0);
    }
    ptf_restore();
    assert(!ptf_installed && ptf_restored);
    test_ptf_counts_reset();
    ptf_mode = PTF_OFF;
    ptf_restored = 0;
    ptf_stage = "idle";
    ptf_last_time = 0;
    if (ptf_page) {
        VirtualFree(ptf_page, 0, MEM_RELEASE);
        ptf_page = NULL;
    }
    stats.active = saved_active;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    main_thread = saved_main;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    path_installed = saved_path;
    path_options = saved_options;
    path_pass_open = saved_open;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("path transforms on X4.exe: pins, nine swaps (five pathing, two route, two dock), view, step chain excluded, each stub runs GetTransformRelativeTo at the pass time; tamper, restore PASS");
}
