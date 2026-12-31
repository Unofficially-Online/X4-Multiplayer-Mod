/* native_gate_view_scenes: the sector table (slot order, sticky, grace, full), the anchors with the native rule,
 * slot 943's answers, the extra steps, creation with B's arguments, and what a stop leaves. */
enum {
    TEST_VSC_SECTORS = 5,
    TEST_VSC_SHIPS = 6
};
static __declspec(align(16)) unsigned char test_vsc_sectors[TEST_VSC_SECTORS][0x200],
        test_vsc_zones[TEST_VSC_SECTORS][0x200], test_vsc_ships[TEST_VSC_SHIPS][0x200],
        test_vsc_clusters[2][0x200];
static __declspec(align(16)) unsigned char test_vsc_scene_store[3][0x80];
static void *test_vsc_vtable[0x11e8 / 8 + 1];
static char test_vsc_class(void *o, int klass) {
    const unsigned char *p = o;
    if (klass == 0x58) {
        return p >= test_vsc_sectors[0] && p < test_vsc_sectors[0] + sizeof(test_vsc_sectors);
    }
    if (klass == 0x6d) {
        return p >= test_vsc_zones[0] && p < test_vsc_zones[0] + sizeof(test_vsc_zones);
    }
    if (klass == 0xf) {
        return p >= test_vsc_clusters[0] && p < test_vsc_clusters[0] + sizeof(test_vsc_clusters);
    }
    return 0;
}
static void test_vsc_link(unsigned char *child, void *parent) {
    void *vt = test_vsc_vtable;
    memset(child, 0, 0x200);
    memcpy(child, &vt, 8);
    memcpy(child + 0x70, &parent, 8);
}
/* Sectors 0..2 in cluster 0, 3..4 in cluster 1; zone k in sector k; ship k in zone k unless placed. */
static void test_vsc_world(void) {
    test_vsc_vtable[0x11e8 / 8] = (void *)test_vsc_class;
    test_vsc_link(test_vsc_clusters[0], NULL);
    test_vsc_link(test_vsc_clusters[1], NULL);
    for (unsigned k = 0; k < TEST_VSC_SECTORS; k++) {
        test_vsc_link(test_vsc_sectors[k], test_vsc_clusters[k < 3 ? 0 : 1]);
        test_vsc_link(test_vsc_zones[k], test_vsc_sectors[k]);
    }
    for (unsigned k = 0; k < TEST_VSC_SHIPS; k++) {
        test_vsc_link(test_vsc_ships[k], test_vsc_zones[k % TEST_VSC_SECTORS]);
        *(uint64_t *)(test_vsc_ships[k] + 8) = 0x5ca90u + k;
    }
}
static void test_vsc_place(unsigned ship, unsigned zone) {
    void *z = test_vsc_zones[zone];
    memcpy(test_vsc_ships[ship] + 0x70, &z, 8);
}
static void test_vsc_views(unsigned a, unsigned b, unsigned c, unsigned d) {
    const unsigned s[4] = {a, b, c, d};
    for (unsigned i = 0; i < 4; i++) {
        view_points[i] = x4_component_from_pointer(test_vsc_ships[s[i]]);
        view_ids[i] = 0x5ca90u + s[i];
    }
    view_count = 4;
    rc_view_sector58 = rc_ancestor(x4_component_pointer(view_points[0]), 0x58);
}
/* Stand-ins for the constructor, the anchor call, Scene::Step and slot 943's natives. */
static struct {
    unsigned ctors;
    char name[16];
    uint64_t name_size, name_cap, ctor_unused;
    uint32_t ctor_counts[3];
    int ctor_fail;
    __declspec(align(16)) unsigned char more_store[VSC_EXTRA][0x80];
    unsigned more_next;
    unsigned anchor_calls;
    unsigned char anchor_rebase;
    void *anchor_scene;
    LONG anchor_count;
    void *steps[8];
    double step_time;
    unsigned step_count;
    void *native_answer;
    unsigned native_calls;
} vsc_mock;

static void *test_vsc_ctor(void *self, void *name, uint64_t unused, uint32_t a, uint32_t b, uint32_t c) {
    const vsc_name_t *n = name;
    memcpy(vsc_mock.name, n->text, 16);
    vsc_mock.name_size = n->size;
    vsc_mock.name_cap = n->capacity;
    vsc_mock.ctor_unused = unused;
    vsc_mock.ctor_counts[0] = a;
    vsc_mock.ctor_counts[1] = b;
    vsc_mock.ctor_counts[2] = c;
    ++vsc_mock.ctors;
    if (vsc_mock.ctor_fail) {
        return NULL;
    }
    memset(self, 0, X4_OFF_PHYSICS_SCENE_SYNC_BODIES); /* and what stood behind it stays, as in X4 */
    return self;
}
static void *test_vsc_allocate(size_t size) {
    static unsigned next;
    assert(size == 0x50);
    return test_vsc_scene_store[(next++) % 2u + 1u];
}
static void *test_vsc_allocate_more(size_t size) {
    assert(size == 0x50 && vsc_mock.more_next < VSC_EXTRA);
    return vsc_mock.more_store[vsc_mock.more_next++];
}
/* Use byte copies for the pointers in the synthetic scene and character records. */
static unsigned char *test_vsc_pointer(const unsigned char *field) {
    unsigned char *value;
    memcpy(&value, field, sizeof(value));
    return value;
}

static void test_vsc_put(unsigned char *field, const void *value) {
    memcpy(field, &value, sizeof(value));
}

static unsigned char *test_vsc_anchor_zone(const unsigned char *scene) {
    return test_vsc_pointer(scene + X4_OFF_PHYSICS_SCENE_ANCHOR);
}
static void test_vsc_anchor(void *scene, void **zone, unsigned char rebase) {
    /* The engine's: the zone held across the call, its own reference on the anchor. */
    vsc_mock.anchor_count = *(LONG *)((unsigned char *)*zone + 0x40);
    memcpy((unsigned char *)scene + 0x40, zone, 8);
    InterlockedIncrement((volatile LONG *)((unsigned char *)*zone + 0x40));
    vsc_mock.anchor_scene = scene;
    vsc_mock.anchor_rebase = rebase;
    ++vsc_mock.anchor_calls;
}
static void test_vsc_anchor_noref(void *scene, void **zone, unsigned char rebase) {
    (void)rebase;
    memcpy((unsigned char *)scene + 0x40, zone, 8);
}
static void test_vsc_step(void *scene, double time) {
    vsc_mock.steps[vsc_mock.step_count++ % 8u] = scene;
    vsc_mock.step_time = time;
}
/* A fresh table: three scenes of our own (B, C, D), no sector, nothing pinned; A is `a`. */
static void test_vsc_fresh(void *a) {
    static __declspec(align(16)) unsigned char scenes[3][0x80];
    memset(scenes, 0, sizeof(scenes));
    memset(vsc_entries, 0, sizeof(vsc_entries));
    for (unsigned k = 0; k < 3; k++) {
        vsc_entries[k].scene = scenes[k];
    }
    memset(&vsc_a, 0, sizeof(vsc_a));
    vsc_a.scene = a;
    vsc_view_forget();
}
static void *test_vsc_native(void *zone) {
    (void)zone;
    ++vsc_mock.native_calls;
    return vsc_mock.native_answer;
}
/* Sample a distant walker's actual scene. A camera rebase changes the float round trip. */
static int test_vsc_walk_time(double *now) {
    *now = 100.0;
    return 1;
}
static void test_vsc_walk_pose(void *self, float *out, double time, unsigned char overwrite) {
    unsigned char *wrapper = *(unsigned char **)((unsigned char *)self + VSC_FPC_CHARACTER);
    unsigned char *scene = *(unsigned char **)(wrapper + 8);
    unsigned char *zone = test_vsc_anchor_zone(scene);
    assert(time == 100.0 && overwrite && (zone == test_vsc_zones[2] || zone == test_vsc_zones[4]));
    const float origin = zone == test_vsc_zones[2] ? 65536.0f : 0.0f;
    out[1] = (origin - 0.709f) - origin;
    out[4] = out[9] = out[14] = 1.0f;
}
static void test_vsc_compare_walk(unsigned char *a, unsigned char *c, unsigned char *fpc,
                                  unsigned char *wrapper, double clock_start, uint64_t moves,
                                  uint64_t rebases) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pfslot_slot *f = &pfslots[k];
        pslot_mask = 1u << (k - 1);
        f->fpc = fpc;
        f->walking = 1;
        /* The quiet walking bank after pfslot_bank_start(1). No mouse event on either switch. */
        memcpy(f->bank + (0x38f4e70u - PFOOT_BANK), &clock_start, 8);
        f->bank[PFOOT_ACTIVE - PFOOT_BANK] = 1;
        char row[2][40];
        uint64_t bank[2], pose[2];
        for (unsigned client = 0; client < 2; client++) {
            void *z = test_vsc_zones[4];
            test_vsc_put(wrapper + 8, a);
            if (client) {
                vsc_anchor_call(c, &z, 1);
            }
            vsc_fpc_rescene(fpc);
            assert(test_vsc_pointer(wrapper + 8) == c);
            pfslot_frame();
            assert(pfslot_frame_text(row[client], sizeof(row[client])) && f->frame_state == 1);
            bank[client] = f->frame_bank;
            pose[client] = f->frame_pose;
            vsc_anchors();
        }
        if (k == 2) {
            assert(bank[0] == 0x4b3bb1aa0c83c90aULL && !strncmp(row[0], "|W2:1:", 6));
        }
        assert(bank[0] == bank[1] && pose[0] == pose[1] && !strcmp(row[0], row[1]));
        assert(vsc_moves == moves && vsc_rebases == rebases);
        f->walking = 0;
    }
}
static void test_vsc_walk_clients(unsigned char *a, unsigned char *fpc, unsigned char *wrapper) {
    /* Only the walker switches view. Compare the two clients before a latch can hide a camera move. */
    test_vsc_fresh(a);
    test_vsc_world();
    test_vsc_views(0, 1, 2, 3);
    view_count = 3;
    vsc_latch_home(520, test_vsc_sectors[0]);
    unsigned char *const c = vsc_entries[1].scene;
    assert(vsc_entries[1].sector == test_vsc_sectors[2]);
    test_vsc_link(test_vsc_zones[4], test_vsc_sectors[2]);
    test_vsc_place(0, 2);
    test_vsc_place(1, 4);
    view_count = 2;
    vsc_latch_home(521, test_vsc_sectors[2]);
    vsc_anchors();
    assert(vsc_entries[1].view == 0 && vsc_zone_scene(test_vsc_zones[4]) == c &&
           test_vsc_anchor_zone(c) == test_vsc_zones[2]);
    test_vsc_put(c + VSC_SCENE_SYSTEM, c);
    test_vsc_put(fpc + VSC_FPC_OWNER, test_vsc_ships[1]);
    const unsigned mask = pslot_mask;
    const int armed = pfslot_armed;
    const pfslot_fns saved_fn = pfslot_fn;
    int (*const saved_time)(double *) = pnat_fn.time;
    pfslot_slot saved[PILOT_SLOTS + 1];
    memcpy(saved, pfslots, sizeof(saved));
    memset(pfslots, 0, sizeof(pfslots));
    pfslot_armed = 1;
    pnat_fn.time = test_vsc_walk_time;
    pfslot_fn.pose = test_vsc_walk_pose;
    const uint64_t moves = vsc_moves, rebases = vsc_rebases, held = vsc_table_camera;
    const double clock_start = -1.0;
    test_vsc_compare_walk(a, c, fpc, wrapper, clock_start, moves, rebases);
    assert(vsc_table_camera == held + PILOT_SLOTS - 1 && vsc_table_camera_tick == stats.issued);
    /* A real zone change by the shared view point still moves C. */
    test_vsc_place(0, 4);
    vsc_anchors();
    assert(test_vsc_anchor_zone(c) == test_vsc_zones[4] && vsc_rebases > rebases);
    /* Released B stays managed. Foreign scenes and stopped hooks pass through. */
    unsigned char other[0x80] = {0};
    void *z = test_vsc_zones[2];
    const unsigned calls = vsc_mock.anchor_calls;
    assert(!vsc_entries[0].sector && vsc_entries[0].released == 521);
    vsc_anchor_call(vsc_entries[0].scene, &z, 0);
    assert(vsc_mock.anchor_calls == calls);
    vsc_anchor_call(other, &z, 0);
    assert(vsc_mock.anchor_calls == calls + 1 && vsc_mock.anchor_scene == other);
    InterlockedExchange(&vsc_active, 0);
    vsc_anchor_call(c, &z, 1);
    InterlockedExchange(&vsc_active, 1);
    assert(vsc_mock.anchor_calls == calls + 2 && test_vsc_anchor_zone(c) == z);
    memcpy(pfslots, saved, sizeof(saved));
    pslot_mask = mask;
    pfslot_armed = armed;
    pfslot_fn = saved_fn;
    pnat_fn.time = saved_time;
    test_vsc_put(wrapper + 8, a);
    test_vsc_fresh(a);
    test_vsc_world();
}
/* A player whose view this PC leaves out still holds a scene (left_out.h): the ship they walk in keeps its bodies. All is put
 * back as it was. */
#ifndef X4_RUST_BRIDGE /* there the Rust half says who is left out (left_out_tests.rs) */
static void test_vsc_left_out(void *b, void *c, void *d) {
    static __declspec(align(16)) unsigned char scene_a[0x80];
    vsc_entry_t held[VSC_ENTRIES];
    int view_entry[VIEW_MAX];
    uint64_t view_id[VIEW_MAX];
    const uint64_t assigns = vsc_assigns, releases = vsc_releases, follows = vsc_follows, t = 5000;
    const uint64_t pins = vsc_pins, unpins = vsc_unpins, later = t + 2u * VSC_GRACE;
    memcpy(held, vsc_entries, sizeof(held));
    memcpy(view_entry, vsc_view_entry, sizeof(view_entry));
    memcpy(view_id, vsc_view_id, sizeof(view_id));
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        vsc_entries[k].sector = NULL;
        vsc_entries[k].released = 0;
    }
    test_vsc_place(1, 1);
    test_vsc_views(0, 1, 2, 3);
    vsc_latch(t);
    assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[1].sector == test_vsc_sectors[2] &&
           vsc_entries[2].sector == test_vsc_sectors[3]);
    /* The views of 1 and 3 go: their sectors keep their scenes, that of 2, who is gone, does not. */
    view_count = 1;
    test_vsc_out.points[0] = test_vsc_ships[3];
    test_vsc_out.points[1] = test_vsc_ships[1];
    test_vsc_out.told = 0;
    vsc_latch(t + 1u);
    assert(vsc_entries[0].sector == test_vsc_sectors[1] && !vsc_entries[1].sector &&
           vsc_entries[2].sector == test_vsc_sectors[3] && vsc_releases == releases + 1u);
    assert(test_vsc_out.told == 2 && test_vsc_out.scenes[0] == d && test_vsc_out.scenes[1] == b);
    /* Their ship takes the scene along, although they stand at another place of the list than their view point did. */
    test_vsc_place(3, 4);
    vsc_latch(t + 2u);
    assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_follows == follows + 1u &&
           test_vsc_out.scenes[0] == d && vsc_assigns == assigns + 3u);
    /* The views come back: the same scenes. */
    test_vsc_out.points[0] = test_vsc_out.points[1] = NULL;
    test_vsc_views(0, 1, 3, 0);
    vsc_latch(t + 3u);
    assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[2].sector == test_vsc_sectors[4] &&
           vsc_assigns == assigns + 3u && vsc_releases == releases + 1u && test_vsc_out.told == 4);
    /* In A's sector: A stays with who is left out when view point 1 goes, and is X4's own again when they go too. */
    void *const saved_a = vsc_a.scene, *const zone = test_vsc_zones[0];
    memset(scene_a, 0, sizeof(scene_a));
    memcpy(scene_a + 0x40, &zone, 8);
    vsc_a.scene = scene_a;
    test_vsc_place(4, 2);
    test_vsc_place(5, 0);
    test_vsc_views(4, 4, 4, 4);
    view_count = 1;
    test_vsc_out.points[0] = test_vsc_ships[5];
    assert(vsc_a_pin_from(scene_a, test_vsc_sectors[2]) && vsc_a.sector == test_vsc_sectors[0] &&
           vsc_a.point == test_vsc_ships[5] && vsc_pins == pins + 1u);
    vsc_latch_home(later, test_vsc_sectors[2]);
    assert(vsc_a.sector == test_vsc_sectors[0] && test_vsc_out.scenes[0] == scene_a &&
           vsc_entries[1].sector == test_vsc_sectors[2] && vsc_entries[1].scene == c);
    test_vsc_out.points[0] = NULL;
    /* What stands in it keeps it there first, held by nobody. */
    test_vsc_out.rests = 1;
    vsc_latch_home(later + 1u, test_vsc_sectors[2]);
    assert(vsc_a.sector == test_vsc_sectors[0] && !vsc_a.point && vsc_unpins == unpins);
    test_vsc_out.rests = 0;
    vsc_latch_home(later + 1u, test_vsc_sectors[2]);
    assert(!vsc_a.sector && vsc_unpins == unpins + 1u);
    /* With nobody left there it goes along with view point 1, but not while another PC works the sector out and something
     * stands in it: then it stays, held by nobody, until it is empty. */
    assert(!vsc_a_pin_from(scene_a, test_vsc_sectors[2]) && !vsc_a.sector && vsc_pins == pins + 1u);
    test_vsc_out.rests = test_vsc_out.homes = 1;
    assert(!vsc_a_pin_from(scene_a, test_vsc_sectors[0]) && !vsc_a.sector);
    assert(vsc_a_pin_from(scene_a, test_vsc_sectors[2]) && vsc_a.sector == test_vsc_sectors[0] && !vsc_a.point &&
           vsc_pins == pins + 2u);
    vsc_latch_home(later + 1u, test_vsc_sectors[2]);
    assert(vsc_a.sector == test_vsc_sectors[0] && !vsc_a.point && vsc_unpins == unpins + 1u &&
           vsc_entries[1].sector == test_vsc_sectors[2]);
    /* The scenes something stands in without a player in their sector are counted for the log: A is one of them. */
    const uint32_t resting = test_vsc_out.resting;
    assert(resting && resting == vsc_resting());
    test_vsc_out.rests = test_vsc_out.homes = 0;
    vsc_latch_home(later + 1u, test_vsc_sectors[2]);
    assert(!vsc_a.sector && vsc_unpins == unpins + 2u && test_vsc_out.resting == resting - 1u);
    /* A scene of the table does not go along with a player either while something stands in it: it is given back and the
     * new sector gets another one. An empty one goes along as ever. */
    const uint64_t returns = vsc_returns, last = later + 2u * VSC_GRACE;
    test_vsc_place(5, 3);
    test_vsc_out.points[0] = test_vsc_ships[5];
    vsc_latch_home(last, test_vsc_sectors[2]);
    assert(vsc_entries[0].sector == test_vsc_sectors[3] && test_vsc_out.scenes[0] == b);
    test_vsc_out.rests = 1;
    test_vsc_place(5, 4);
    vsc_latch_home(last + 1u, test_vsc_sectors[2]);
    assert(!vsc_entries[0].sector && vsc_entries[0].left == test_vsc_sectors[3] &&
           vsc_entries[2].sector == test_vsc_sectors[4] && test_vsc_out.scenes[0] == d &&
           vsc_follows == follows + 1u);
    test_vsc_out.rests = 0;
    test_vsc_place(5, 1);
    vsc_latch_home(last + 2u, test_vsc_sectors[2]);
    assert(vsc_entries[2].sector == test_vsc_sectors[1] && test_vsc_out.scenes[0] == d &&
           vsc_follows == follows + 2u);
    /* A scene given back long ago that is not empty is taken last: behind one never used, and only when none can be made. */
    const int spare = vsc_spare_on;
    const uint64_t again = last + 2u * VSC_GRACE;
    vsc_spare_on = 0;
    test_vsc_out.points[0] = NULL;
    vsc_latch_home(again, test_vsc_sectors[2]);
    assert(!vsc_entries[0].sector && !vsc_entries[2].sector);
    vsc_entries[2].released = 0;
    test_vsc_out.picks = 1;
    test_vsc_place(5, 4);
    test_vsc_out.points[0] = test_vsc_ships[5];
    vsc_latch_home(again + 1u, test_vsc_sectors[2]);
    assert(vsc_entries[2].sector == test_vsc_sectors[4] && !vsc_entries[0].sector && !test_vsc_out.full);
    test_vsc_out.points[0] = NULL;
    vsc_latch_home(again + 2u, test_vsc_sectors[2]);
    test_vsc_out.points[0] = test_vsc_ships[5];
    vsc_latch_home(again + 3u, test_vsc_sectors[2]);
    assert(vsc_entries[0].sector == test_vsc_sectors[4] && test_vsc_out.full == 1u && !vsc_blocked_now);
    vsc_spare_on = spare;
    test_vsc_place(5, 0);
    vsc_returns = returns;
    /* Nobody at all: who is left out is no view point 1. */
    view_count = 0;
    test_vsc_out.points[0] = test_vsc_ships[5];
    void *points[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    assert(!vsc_holders(points, ids));
    memset(&test_vsc_out, 0, sizeof(test_vsc_out));
    vsc_a.scene = saved_a;
    vsc_pins = pins;
    vsc_unpins = unpins;
    vsc_assigns = assigns;
    vsc_releases = releases;
    vsc_follows = follows;
    memcpy(vsc_entries, held, sizeof(held));
    memcpy(vsc_view_entry, view_entry, sizeof(view_entry));
    memcpy(vsc_view_id, view_id, sizeof(view_id));
    test_vsc_world();
    test_vsc_place(1, 4);
    test_vsc_views(0, 1, 2, 3);
}
#endif
/* Scenes whose sector is gone, but which no new sector may take yet, and scenes at all. */
static unsigned test_vsc_count(uint64_t tick, int resting) {
    unsigned n = 0;
    for (unsigned k = 0; k < VSC_ENTRIES; k++) {
        const vsc_entry_t *const e = &vsc_entries[k];
        n += e->scene && (!resting || (!e->sector && e->released && tick < e->released + VSC_GRACE));
    }
    return n;
}
/* The view points of a game of four without player 3: player 2 on the ship `second`. */
static void test_vsc_three(unsigned second) {
    const unsigned ships[3] = {0, second, 3};
    for (unsigned i = 0; i < 3; i++) {
        view_points[i] = x4_component_from_pointer(test_vsc_ships[ships[i]]);
        view_ids[i] = 0x5ca90u + ships[i];
    }
    view_count = 3;
}
/* A Resync of four players (0.29.5.4, 28 Dec, twice): each ship in a sector of its own, player 3 is not there any more
 * (step 3), and player 2 is put back on foot into another ship in a fifth sector (step 42). Both scenes that were left
 * still rest: without a spare one the fifth sector had none for 566 steps, and its rooms no floor for good. */
static void test_view_scenes_spare(void *b) {
    const unsigned saved_slots = pilot_slot_count, ships[3] = {1, 2, 4};
    const uint64_t issued = stats.issued;
    vsc_entry_t saved_entries[VSC_ENTRIES];
    void *saved_extra[VSC_EXTRA];
    memcpy(saved_entries, vsc_entries, sizeof(saved_entries));
    memcpy(saved_extra, (const void *)vsc_extra, sizeof(saved_extra));
    rid_allocate_native = test_vsc_allocate_more;
    for (int spare = 0; spare < 2; spare++) {
        assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", spare ? NULL : "0"));
        test_vsc_world();
        memset(vsc_entries, 0, sizeof(vsc_entries));
        memset((void *)vsc_extra, 0, sizeof(vsc_extra));
        memset(vsc_mock.more_store, 0, sizeof(vsc_mock.more_store));
        vsc_mock.more_next = 0;
        vsc_mock.ctors = 0;
        vsc_created = 0;
        vsc_grown = vsc_returns = vsc_assigns = vsc_blocked_ticks = 0;
        pilot_slot_count = 4;
        assert(vsc_create() && vsc_spare_on == spare && vsc_mock.ctors == (spare ? 5u : 2u));
        assert(vsc_entries[0].scene == b);
        test_vsc_views(0, 1, 2, 3);
        vsc_latch(1);
        assert(vsc_assigns == 3 && !vsc_blocked_now);
        test_vsc_three(1);
        vsc_latch(3);
        assert(!vsc_entries[1].sector && vsc_entries[1].released == 3 && !vsc_blocked_now);
        test_vsc_three(4);
        vsc_latch(42);
        assert(!vsc_entries[0].sector && vsc_entries[0].released == 42 && test_vsc_count(42, 1) == 2);
        assert(vsc_blocked_now == (spare ? 0u : 1u) && vsc_blocked_ticks == (spare ? 0u : 1u));
        if (!spare) {
            vsc_latch(602);
            assert(vsc_blocked_now == 1 && vsc_blocked_ticks == 2);
            vsc_latch(603); /* the scene comes, 561 steps after the rooms have asked for it */
            assert(!vsc_blocked_now && vsc_entries[1].sector == test_vsc_sectors[4] && !vsc_grown);
            continue;
        }
        assert(vsc_entries[3].sector == test_vsc_sectors[4] && vsc_entries[3].view == 1 && !vsc_grown);
        /* Back within the rest: the scene with what still stands there, at the latch as at X4's own question before
         * it (slot 943), and not the first that is free. */
        test_vsc_three(1);
        vsc_latch(340);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 1 && !vsc_entries[0].released);
        assert(vsc_returns == 1 && !vsc_entries[3].sector && vsc_entries[3].left == test_vsc_sectors[4]);
        test_vsc_three(4);
        vsc_mock.native_answer = NULL;
        InterlockedExchange(&vsc_active, 1);
        stats.issued = 341;
        assert(vsc_zone_scene(test_vsc_zones[4]) == vsc_entries[3].scene && vsc_returns == 2);
        stats.issued = issued;
        InterlockedExchange(&vsc_active, 0);
        vsc_latch(341);
        assert(vsc_entries[3].sector == test_vsc_sectors[4] && vsc_returns == 2 && !vsc_blocked_now && !vsc_grown);
        assert(vsc_entries[0].left == test_vsc_sectors[1] && vsc_entries[0].released == 341);
        /* From ship to ship, a sector each step, never the same one (left cleared): a scene more whenever none is free,
         * until the table is full. */
        uint64_t t = 342;
        for (unsigned i = 0; !vsc_blocked_now; i++, t++) {
            assert(i < 2u * VSC_ENTRIES);
            const unsigned was = test_vsc_count(t, 0);
            for (unsigned k = 0; k < VSC_ENTRIES; k++) {
                vsc_entries[k].left = NULL;
            }
            test_vsc_three(ships[i % 3u]);
            vsc_latch(t);
            const unsigned free = test_vsc_count(t, 0) - test_vsc_count(t, 1) - (vsc_blocked_now ? 1u : 2u);
            assert(test_vsc_count(t, 0) <= was + 1u && (free || test_vsc_count(t, 0) == VSC_ENTRIES));
        }
        assert(vsc_grown == VSC_ENTRIES - 6u && vsc_mock.ctors == VSC_TABLE && vsc_extra[VSC_TABLE - 1u]);
        vsc_latch(t + VSC_GRACE); /* rested: no more are made */
        assert(!vsc_blocked_now && vsc_mock.ctors == VSC_TABLE);
        InterlockedExchange(&vsc_active, 1);
        vsc_steps = 0;
        vsc_step(b, 15.0);
        InterlockedExchange(&vsc_active, 0);
        assert(vsc_steps == VSC_TABLE);
        /* X4 makes none: as without spare ones, and the next step tries again. */
        memset(vsc_entries, 0, sizeof(vsc_entries));
        vsc_entries[0].scene = b;
        vsc_entries[1].scene = vsc_mock.more_store[VSC_EXTRA - 1u];
        vsc_mock.ctor_fail = 1;
        vsc_mock.more_next = 0;
        test_vsc_views(0, 1, 2, 3);
        vsc_latch(t + 3u * VSC_GRACE);
        assert(vsc_blocked_now == 1 && test_vsc_count(0, 0) == 2);
        vsc_mock.ctor_fail = 0;
        vsc_latch(t + 3u * VSC_GRACE + 1u);
        assert(!vsc_blocked_now && test_vsc_count(0, 0) == 4); /* its own, and the free one */
    }
    pilot_slot_count = 2;
    assert(vsc_extra_count() == 2);
    pilot_slot_count = 3;
    assert(vsc_extra_count() == 3);
    pilot_slot_count = 8;
    assert(vsc_extra_count() == 13);
    /* X4LS_SCENE_START, tests only: B alone at the first frame, and the latch makes what is needed. */
    assert(SetEnvironmentVariableA("X4LS_SCENE_START", "12") && vsc_extra_count() == 13);
    assert(SetEnvironmentVariableA("X4LS_SCENE_START", "9") && vsc_extra_count() == 9);
    assert(SetEnvironmentVariableA("X4LS_SCENE_START", "0") && !vsc_extra_count());
    test_vsc_world();
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset((void *)vsc_extra, 0, sizeof(vsc_extra));
    memset(vsc_mock.more_store, 0, sizeof(vsc_mock.more_store));
    vsc_mock.more_next = vsc_mock.ctors = 0;
    vsc_created = 0;
    vsc_grown = 0;
    assert(vsc_create() && !vsc_mock.ctors && vsc_entries[0].scene == b && !vsc_entries[1].scene);
    test_vsc_views(0, 1, 2, 3);
    vsc_latch(1);
    assert(!vsc_blocked_now && vsc_grown == 3 && vsc_entries[2].sector && vsc_entries[3].scene);
    for (unsigned k = 0; k < 3; k++) { /* a scene made later in a game has X4's sync byte set as well */
        assert(((unsigned char *)vsc_extra[k])[X4_OFF_PHYSICS_SCENE_SYNC_BODIES] == 1);
    }
    assert(!vsc_entries[3].sector && !vsc_entries[4].scene); /* three held, and the free one */
    assert(SetEnvironmentVariableA("X4LS_SCENE_START", NULL) && vsc_extra_count() == 13);
    pilot_slot_count = saved_slots;
    assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", "0"));
    vsc_spare_on = 0; /* the blocks behind this one fill their own tables */
    vsc_grown = vsc_returns = 0;
    vsc_blocked_now = 0;
    memcpy(vsc_entries, saved_entries, sizeof(saved_entries));
    memcpy((void *)vsc_extra, saved_extra, sizeof(saved_extra));
}
static void test_view_scenes(void) {
    const int saved_latch = vsc_anchor_latch;
    vsc_anchor_latch = 0; /* X4's camera call for A first ('native'); 'latch' at the end */
    void *saved_points[VIEW_MAX];
    uint64_t saved_ids[VIEW_MAX];
    unsigned saved_count = view_count;
    void *saved_home = rc_view_sector58;
    void *saved_b;
    memcpy(saved_points, view_points, sizeof(saved_points));
    memcpy(saved_ids, view_ids, sizeof(saved_ids));
    memcpy(&saved_b, X4P(VSC_SCENE_B), 8);
    test_vsc_world();
    memset(test_vsc_scene_store, 0, sizeof(test_vsc_scene_store));
    void *b = test_vsc_scene_store[0];
    memcpy(X4P(VSC_SCENE_B), &b, 8);
    vsc_ctor_native = test_vsc_ctor;
    vsc_anchor_native = test_vsc_anchor;
    vsc_step_native = test_vsc_step;
    vsc_zone_native = test_vsc_native;
    vsc_highway_native = test_vsc_native;
    rid_allocate_native = test_vsc_allocate;
    vsc_created = 0;
    vsc_active = 0;
    vsc_steps = vsc_moves = vsc_rebases = vsc_assigns = vsc_releases = vsc_early = vsc_blocked_ticks =
            vsc_follows = vsc_pre = 0;
    vsc_blocked_now = 0;
    /* A table without spare scenes (X4LS_SCENE_SPARE=0) down to the block that switches them on. */
    assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", "0"));
    /* Creation: C and D with B's arguments, once; no scene B or a failed constructor refuses. */
    {
        void *none = NULL;
        memcpy(X4P(VSC_SCENE_B), &none, 8);
        assert(!vsc_create() && !vsc_mock.ctors);
        memcpy(X4P(VSC_SCENE_B), &b, 8);
        vsc_mock.ctor_fail = 1;
        assert(!vsc_create() && vsc_mock.ctors == 1);
        vsc_mock.ctor_fail = 0;
        vsc_mock.ctors = 0;
        /* X4 leaves +0x4b as the memory was: 0 here, anything there. Every new scene has it set; B is X4's. */
        unsigned char *const sync[2] = {test_vsc_scene_store[1] + X4_OFF_PHYSICS_SCENE_SYNC_BODIES,
                                        test_vsc_scene_store[2] + X4_OFF_PHYSICS_SCENE_SYNC_BODIES};
        for (int on = 0; on < 2; on++) {
            assert(SetEnvironmentVariableA("X4MP_SCENE_SYNC", on ? NULL : "0"));
            vsc_created = 0;
            vsc_synced = vsc_sync_found = 0;
            vsc_mock.ctors = 0;
            *sync[0] = 0;
            *sync[1] = 0xa5;
            assert(vsc_create() && vsc_sync_found == 1 && vsc_synced == (on ? 2u : 0u));
            assert(*sync[0] == on && *sync[1] == (on ? 1 : 0xa5));
            assert(!test_vsc_scene_store[0][X4_OFF_PHYSICS_SCENE_SYNC_BODIES]);
        }
        *sync[0] = *sync[1] = 0;
        vsc_created = 0;
        vsc_mock.ctors = 0;
        assert(vsc_create() && vsc_mock.ctors == 2 && vsc_created);
        assert(!memcmp(vsc_mock.name, "Cutscene\0", 9) && vsc_mock.name_size == 8 &&
               vsc_mock.name_cap == 15 && !vsc_mock.ctor_unused);
        assert(vsc_mock.ctor_counts[0] == 0x10000 && vsc_mock.ctor_counts[1] == 0x10000 &&
               vsc_mock.ctor_counts[2] == 0x10000);
        assert(vsc_entries[0].scene == b && vsc_entries[1].scene && vsc_entries[2].scene &&
               vsc_entries[1].scene != vsc_entries[2].scene && vsc_entries[1].scene != b);
        assert(vsc_extra[0] == vsc_entries[1].scene && vsc_extra[1] == vsc_entries[2].scene);
    }
    void *const sb = vsc_entries[0].scene, *const sc = vsc_entries[1].scene, *const sd = vsc_entries[2].scene;
    /* Slot order: slot 1's sector is A's and not in the table; each other sector takes the next scene. */
    test_vsc_views(0, 1, 2, 3);
    vsc_latch(1);
    assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[1].sector == test_vsc_sectors[2] &&
           vsc_entries[2].sector == test_vsc_sectors[3]);
    assert(vsc_entries[0].view == 1 && vsc_entries[1].view == 2 && vsc_entries[2].view == 3 &&
           vsc_entries[0].point == test_vsc_ships[1] && vsc_assigns == 3 && !vsc_blocked_now);
    /* Two slots in one sector: one scene, the first in slot order. In slot 1's sector: none. */
    {
        vsc_entry_t held[VSC_ENTRIES];
        memcpy(held, vsc_entries, sizeof(held));
        for (unsigned k = 0; k < VSC_ENTRIES; k++) {
            vsc_entries[k].sector = NULL;
            vsc_entries[k].released = 0;
        }
        test_vsc_place(5, 1);
        test_vsc_views(0, 1, 5, 0);
        vsc_latch(2);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 1 &&
               !vsc_entries[1].sector && !vsc_entries[2].sector);
        memcpy(vsc_entries, held, sizeof(held));
        test_vsc_place(5, 0);
        vsc_assigns = 3;
    }
    /* Sticky: order and positions change, a sector keeps its scene. */
    test_vsc_views(0, 3, 2, 1);
    vsc_latch(3);
    assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[1].sector == test_vsc_sectors[2] &&
           vsc_entries[2].sector == test_vsc_sectors[3]);
    assert(vsc_entries[0].view == 3 && vsc_entries[1].view == 2 && vsc_entries[2].view == 1 &&
           vsc_assigns == 3 && !vsc_releases);
    /* A view point that held its scene alone and goes to a sector without one takes it along: no release, no wait,
     * although no scene is free; and back again the same way. */
    {
        test_vsc_place(3, 4);
        vsc_latch(4);
        assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 1 &&
               vsc_entries[2].point == test_vsc_ships[3] && !vsc_entries[2].released);
        assert(vsc_follows == 1 && !vsc_releases && vsc_assigns == 3 && !vsc_blocked_now &&
               vsc_entries[2].scene == sd);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[1].sector == test_vsc_sectors[2]);
        vsc_latch(4);
        assert(vsc_follows == 1 &&
               vsc_entries[2].sector == test_vsc_sectors[4]); /* the same latch again: nothing */
        test_vsc_place(3, 3);
        vsc_latch(5);
        assert(vsc_entries[2].sector == test_vsc_sectors[3] && vsc_follows == 2 && !vsc_releases);
        /* Not alone: the other view point keeps the scene, the one that left asks for a new one (none free here). */
        test_vsc_place(2, 3);
        vsc_latch(6);
        assert(!vsc_entries[1].sector && vsc_entries[1].released == 6 && vsc_releases == 1 &&
               vsc_entries[2].view == 1);
        test_vsc_place(2, 4);
        vsc_latch(7);
        assert(vsc_entries[2].sector == test_vsc_sectors[3] && vsc_follows == 2 && vsc_blocked_now == 1 &&
               !vsc_entries[1].sector);
        /* Into a sector that has a scene: that one's; nothing is taken along. */
        test_vsc_place(2, 2);
        vsc_latch(8);
        test_vsc_place(2, 1);
        vsc_latch(9);
        assert(vsc_follows == 2 && vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 2 &&
               !vsc_entries[1].sector);
        /* Into view point 1's sector: no scene of the table, nothing to take along. */
        test_vsc_place(3, 0);
        vsc_latch(10);
        assert(vsc_follows == 2 && !vsc_entries[2].sector);
        /* As it was before this block. */
        test_vsc_place(2, 2);
        test_vsc_place(3, 3);
        vsc_entries[1].sector = test_vsc_sectors[2];
        vsc_entries[1].released = 0;
        vsc_entries[2].sector = test_vsc_sectors[3];
        vsc_entries[2].released = 0;
        vsc_releases = 0;
        vsc_blocked_ticks = 0;
        vsc_assigns = 3;
        vsc_latch(11);
        assert(vsc_entries[0].view == 3 && vsc_entries[1].view == 2 && vsc_entries[2].view == 1 &&
               vsc_assigns == 3 && !vsc_releases && !vsc_blocked_now);
    }
    /* A sector left gives its scene back, which waits: a new sector finds none free and is counted; then it moves in. Who
     * held the scene is gone here: going there themselves they would take it along, wherever they stand in the list. */
    test_vsc_views(0, 0, 2, 3);
    vsc_latch(100);
    assert(!vsc_entries[0].sector && vsc_entries[0].released == 100 && vsc_releases == 1 && !vsc_blocked_now);
    test_vsc_place(1, 4);
    test_vsc_views(0, 1, 2, 3);
    vsc_latch(101);
    assert(vsc_blocked_now == 1 && vsc_blocked_ticks == 1 && vsc_entries[1].sector == test_vsc_sectors[2] &&
           vsc_entries[2].sector == test_vsc_sectors[3]);
    vsc_latch(100 + VSC_GRACE - 1u);
    assert(!vsc_entries[0].sector && vsc_blocked_now == 1 && vsc_blocked_ticks == 2 && vsc_follows == 2);
    vsc_latch(100 + VSC_GRACE);
    assert(vsc_entries[0].sector == test_vsc_sectors[4] && vsc_entries[0].view == 1 &&
           !vsc_entries[0].released && !vsc_blocked_now && vsc_assigns == 4);
    /* A view point gone (ID no longer its own) holds nothing. */
    {
        const uint64_t id = view_ids[3];
        view_ids[3] = id + 1u;
        vsc_latch(100 + VSC_GRACE + 1u);
        assert(!vsc_entries[2].sector && vsc_releases == 2);
        view_ids[3] = id;
        vsc_latch(100 + 2u * VSC_GRACE + 1u);
        assert(vsc_entries[2].sector == test_vsc_sectors[3]);
    }
    /* Early reuse: a released scene whose system still counts a body, or still has one active, waits; empty, it is
     * free before the grace. The scenes above had no readable system (+0x20 zero) and waited the whole grace. */
    {
        static __declspec(align(16)) unsigned char system[0x700];
        memset(system, 0, sizeof(system));
        unsigned char *const scene = vsc_entries[2].scene;
        void *const sys = system, *saved = NULL;
        memcpy(&saved, scene + 0x20, 8);
        memcpy(scene + 0x20, &sys, 8);
        *(uint32_t *)(system + 0x28) = 1u;
        const uint64_t t = 100 + 2u * VSC_GRACE + 10u, early = vsc_early, assigns = vsc_assigns,
                       blocked = vsc_blocked_ticks;
        const uint64_t id = view_ids[3];
        view_ids[3] = id + 1u;
        vsc_latch(t);
        view_ids[3] = id;
        assert(!vsc_entries[2].sector && vsc_entries[2].released == t);
        vsc_latch(t + 1u);
        assert(!vsc_entries[2].sector && vsc_blocked_now == 1 && vsc_early == early);
        *(uint32_t *)(system + 0x28) = 0u;
        *(uint64_t *)(system + 0x680) = 1u;
        vsc_latch(t + 2u);
        assert(!vsc_entries[2].sector && vsc_blocked_now == 1 && vsc_blocked_ticks == blocked + 2u);
        *(uint64_t *)(system + 0x680) = 0u;
        vsc_latch(t + 3u);
        assert(vsc_entries[2].sector == test_vsc_sectors[3] && vsc_entries[2].view == 3 &&
               !vsc_entries[2].released);
        assert(!vsc_blocked_now && vsc_early == early + 1u && vsc_assigns == assigns + 1u &&
               vsc_entries[0].sector == test_vsc_sectors[4] && vsc_entries[1].sector == test_vsc_sectors[2]);
        /* Released empty: free at once, in the same frame a new sector asks. */
        test_vsc_place(3, 0);
        vsc_latch(t + 4u);
        assert(!vsc_entries[2].sector && vsc_entries[2].released == t + 4u);
        test_vsc_place(3, 3);
        vsc_latch(t + 5u);
        assert(vsc_entries[2].sector == test_vsc_sectors[3] && vsc_early == early + 2u);
        memcpy(scene + 0x20, &saved, 8);
    }
#ifndef X4_RUST_BRIDGE
    test_vsc_left_out(sb, sc, sd);
#endif
    /* Anchors: first set without a rebase; in the same cluster with one; across clusters without; the same zone not at all. */
    {
        LONG before = *(LONG *)(test_vsc_zones[4] + 0x40);
        vsc_entry_t *e = &vsc_entries[0];
        e->point = test_vsc_ships[1];
        test_vsc_place(1, 4); /* sector 4, cluster 1 */
        vsc_anchor(e);
        assert(vsc_mock.anchor_calls == 1 && vsc_mock.anchor_scene == sb && !vsc_mock.anchor_rebase &&
               test_vsc_anchor_zone(sb) == test_vsc_zones[4]);
        assert(vsc_mock.anchor_count == before + 1 && *(LONG *)(test_vsc_zones[4] + 0x40) == before + 1 &&
               vsc_moves == 1 && !vsc_rebases); /* the scene's reference stays, ours went */
        vsc_anchor(e);
        assert(vsc_mock.anchor_calls == 1);
        test_vsc_place(1, 3);
        vsc_anchor(e);
        assert(vsc_mock.anchor_calls == 2 && vsc_mock.anchor_rebase == 1 &&
               vsc_rebases == 1); /* sector 3: cluster 1 */
        test_vsc_place(1, 2);
        vsc_anchor(e);
        assert(vsc_mock.anchor_calls == 3 && !vsc_mock.anchor_rebase &&
               vsc_rebases == 1); /* sector 2: cluster 0 */
        /* A zone in state 1 goes to 2 while held, as the native call site does. */
        *(LONG *)(test_vsc_zones[1] + 0x44) = 1;
        test_vsc_place(1, 1);
        vsc_anchor(e);
        assert(*(LONG *)(test_vsc_zones[1] + 0x44) == 2);
        /* The call must leave its own reference: none is a failure, not a release. */
        vsc_anchor_native = test_vsc_anchor_noref;
        rc_failures = 0;
        test_vsc_place(1, 0);
        vsc_anchor(e); /* zone 0: nobody else holds it */
        assert(rc_failures == 1 && !strcmp(rc_stage, "scene_anchor_ref"));
        vsc_anchor_native = test_vsc_anchor;
        rc_failures = 0;
        rc_stage = "idle";
        test_vsc_place(1, 4);
    }
    /* A whole frame: creation once, the table, an anchor per held scene; a failed creation fails the frame. */
    {
        vsc_created = 0;
        vsc_mock.ctor_fail = 1;
        InterlockedExchange(&vsc_active, 0);
        assert(!vsc_frame(200) && !vsc_active);
        vsc_mock.ctor_fail = 0;
        vsc_mock.ctors = 0;
        memset(test_vsc_scene_store, 0, sizeof(test_vsc_scene_store));
        vsc_releases = 0;
        test_vsc_views(0, 1, 2, 3);
        test_vsc_place(1, 1);
        vsc_mock.anchor_calls = 0;
        assert(vsc_frame(201) && vsc_active == 1 && vsc_mock.ctors == 2 && vsc_mock.anchor_calls == 3);
        assert(test_vsc_anchor_zone(vsc_entries[0].scene) == test_vsc_zones[1] &&
               test_vsc_anchor_zone(vsc_entries[1].scene) == test_vsc_zones[2] &&
               test_vsc_anchor_zone(vsc_entries[2].scene) == test_vsc_zones[3]);
        assert(vsc_frame(202) && vsc_mock.ctors == 2 && vsc_mock.anchor_calls == 3); /* nothing moved */
    }
    /* The view points' latch asks before its refresh: the table and the anchors at once, for a sector the table did not
     * hold a moment ago; not before the scenes exist, not while stopped, not without view point 1. */
    {
        const uint64_t pre = vsc_pre, follows = vsc_follows;
        const unsigned anchors = vsc_mock.anchor_calls;
        vsc_armed = 1;
        test_vsc_place(2, 4);
        vsc_before_refresh(203);
        assert(vsc_pre == pre + 1 && vsc_follows == follows + 1 &&
               vsc_entries[1].sector == test_vsc_sectors[4] && vsc_mock.anchor_calls == anchors + 1);
        assert(test_vsc_anchor_zone(vsc_entries[1].scene) == test_vsc_zones[4] &&
               vsc_zone_scene(test_vsc_zones[4]) == vsc_entries[1].scene);
        assert(vsc_frame(203) && vsc_follows == follows + 1 &&
               vsc_mock.anchor_calls == anchors + 1); /* the frame's own call: nothing left to do */
        test_vsc_place(2, 2);
        vsc_created = 0;
        vsc_before_refresh(204);
        assert(vsc_pre == pre + 1 && vsc_entries[1].sector == test_vsc_sectors[4]);
        vsc_created = 1;
        InterlockedExchange(&vsc_active, 0);
        vsc_before_refresh(204);
        assert(vsc_pre == pre + 1);
        InterlockedExchange(&vsc_active, 1);
        {
            const uint64_t id = view_ids[0];
            view_ids[0] = id + 1u;
            vsc_before_refresh(204);
            view_ids[0] = id;
            assert(vsc_pre == pre + 1);
        }
        vsc_armed = 0;
        vsc_before_refresh(204);
        assert(vsc_pre == pre + 1);
        vsc_armed = 1;
        vsc_before_refresh(204);
        assert(vsc_pre == pre + 2 && vsc_entries[1].sector == test_vsc_sectors[2] &&
               vsc_follows == follows + 2);
        vsc_armed = 0;
    }
    /* View point 1 and the others. Here: view point 1 = ship 0 in sector 0 (A's), ship 1 in sector 1 (B), ship 2 in
     * sector 2 (C), ship 3 in sector 3 (D). */
    {
        static __declspec(align(16)) unsigned char scene_a[0x80];
        memset(scene_a, 0, sizeof(scene_a));
        const uint64_t keeps = vsc_keeps, releases = vsc_releases, follows = vsc_follows;
        void *z = NULL;
        void *const e2 = vsc_entries[2].scene; /* the frame above made the scenes anew */
        assert(!pres_open && !vsc_a.sector);
        vsc_a.scene = scene_a;
        vsc_latch_home(210, test_vsc_sectors[0]);
        assert(vsc_entries[0].view == 1 && vsc_entries[1].view == 2 && vsc_entries[2].view == 3 &&
               vsc_keeps == keeps);
        /* It arrives in a sector the table holds: the sector keeps its scene and view point 1 holds it first. */
        test_vsc_place(0, 1);
        vsc_latch_home(211, test_vsc_sectors[1]);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 0 &&
               vsc_entries[0].point == test_vsc_ships[0]);
        assert(vsc_keeps == keeps + 1 && vsc_releases == releases && vsc_follows == follows &&
               vsc_zone_scene(test_vsc_zones[1]) == sb);
        vsc_latch_home(212, test_vsc_sectors[1]);
        assert(vsc_keeps == keeps + 1);
        /* ...and the other one may leave: the scene stays view point 1's sector's. */
        test_vsc_place(1, 0);
        vsc_latch_home(213, test_vsc_sectors[1]);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 0 &&
               vsc_releases == releases);
        test_vsc_place(1, 1);
        test_vsc_place(0, 0);
        vsc_latch_home(214, test_vsc_sectors[0]);
        assert(vsc_entries[0].sector == test_vsc_sectors[1] && vsc_entries[0].view == 1 &&
               vsc_releases == releases);
        /* It leaves a sector another view point stays in, whose bodies are in A (anchored in sector 0): X4's anchor
         * call for A is not made and A is pinned to that sector. Ship 3 is the one that stays. */
        test_vsc_place(3, 0);
        vsc_latch_home(215, test_vsc_sectors[0]);
        assert(!vsc_entries[2].sector && vsc_releases == releases + 1);
        vsc_entries[2].released = 0;
        {
            void *anchor = test_vsc_zones[0];
            memcpy(scene_a + 0x40, &anchor, 8);
        }
        {
            const unsigned calls = vsc_mock.anchor_calls;
            const uint64_t pins = vsc_pins, skips = vsc_anchor_skips;
            const LONG64 stubbed = rc_stub_calls[RC_VIEW_ANCHOR_CALL];
            z = test_vsc_zones[4];
            vsc_anchor_call(scene_a, &z, 0);
            assert(vsc_a.sector == test_vsc_sectors[0] && vsc_a.point == test_vsc_ships[3] &&
                   vsc_a.view == 3 && vsc_pins == pins + 1 && vsc_anchor_skips == skips + 1);
            assert(vsc_mock.anchor_calls == calls && test_vsc_anchor_zone(scene_a) == test_vsc_zones[0] &&
                   rc_stub_calls[RC_VIEW_ANCHOR_CALL] == stubbed + 1);
            /* Pinned: X4's later calls for A are skipped too; another scene's call is X4's. */
            z = test_vsc_zones[3];
            vsc_anchor_call(scene_a, &z, 1);
            assert(vsc_mock.anchor_calls == calls && vsc_anchor_skips == skips + 2 && vsc_pins == pins + 1);
            z = test_vsc_zones[2];
            vsc_anchor_call(sc, &z, 0);
            assert(vsc_mock.anchor_calls == calls + 1 && test_vsc_anchor_zone(sc) == test_vsc_zones[2]);
        }
        /* Slot 943 while A is pinned: its sector answers A; where X4 would answer A (view point 1's new sector), a
         * table scene is made at once when a view point is there; not in a client's presentation scope; nobody there: none. */
        {
            const uint64_t lazy = vsc_lazy, assigns = vsc_assigns;
            const unsigned calls = vsc_mock.anchor_calls;
            vsc_mock.native_answer = scene_a;
            vsc_mock.native_calls = 0;
            assert(vsc_zone_scene(test_vsc_zones[0]) == scene_a && !vsc_mock.native_calls);
            assert(!vsc_zone_scene(test_vsc_zones[4]) && vsc_lazy == lazy); /* nobody in sector 4 yet */
            test_vsc_place(0, 4);
            InterlockedExchange(&pres_open, 1);
            assert(!vsc_zone_scene(test_vsc_zones[4]) && vsc_lazy == lazy);
            InterlockedExchange(&pres_open, 0);
            assert(vsc_zone_scene(test_vsc_zones[4]) == e2 && vsc_lazy == lazy + 1 &&
                   vsc_assigns == assigns + 1);
            assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 0 &&
                   vsc_entries[2].point == test_vsc_ships[0]);
            assert(vsc_mock.anchor_calls == calls + 1 && test_vsc_anchor_zone(e2) == test_vsc_zones[4]);
            assert(vsc_zone_scene(test_vsc_zones[4]) == e2 &&
                   vsc_lazy == lazy + 1); /* the table's from now on */
            vsc_mock.native_answer = sb;
            assert(!vsc_zone_scene(test_vsc_zones[3])); /* X4's B is still none */
            vsc_mock.native_answer = NULL;
            assert(!vsc_zone_scene(test_vsc_zones[3]));
        }
        /* The latch: A's holder is the view point in its sector, view point 1 holds its table scene; both anchored. */
        {
            const uint64_t unpins = vsc_unpins;
            const unsigned calls = vsc_mock.anchor_calls;
            vsc_latch_home(216, test_vsc_sectors[4]);
            vsc_anchors();
            assert(vsc_a.sector == test_vsc_sectors[0] && vsc_a.point == test_vsc_ships[3] &&
                   vsc_a.view == 3 && vsc_unpins == unpins);
            assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 0 &&
                   vsc_releases == releases + 1 && !vsc_blocked_now);
            assert(vsc_mock.anchor_calls == calls); /* nothing moved */
            /* Nobody is left in A's sector: A is X4's own again. */
            test_vsc_place(3, 3);
            vsc_latch_home(217, test_vsc_sectors[4]);
            assert(!vsc_a.sector && vsc_unpins == unpins + 1 && vsc_blocked_now == 1);
            vsc_mock.native_answer = scene_a;
            assert(vsc_zone_scene(test_vsc_zones[0]) == scene_a);
            /* View point 1 back in A's sector: X4's own again as well. */
            vsc_a.sector = test_vsc_sectors[0];
            test_vsc_place(0, 0);
            vsc_latch_home(218, test_vsc_sectors[0]);
            assert(!vsc_a.sector && vsc_unpins == unpins + 2 && !vsc_entries[2].sector &&
                   vsc_releases == releases + 2);
        }
        /* As it was before this block. */
        vsc_entries[2].sector = test_vsc_sectors[3];
        vsc_entries[2].released = 0;
        vsc_entries[2].view = 3;
        vsc_entries[2].point = test_vsc_ships[3];
        {
            void *anchor = test_vsc_zones[3];
            memcpy((unsigned char *)e2 + 0x40, &anchor, 8);
        }
        memset(&vsc_a, 0, sizeof(vsc_a));
        vsc_view_forget();
        vsc_latch_home(219, test_vsc_sectors[0]);
        assert(vsc_entries[0].view == 1 && vsc_entries[1].view == 2 && vsc_entries[2].view == 3 &&
               !vsc_blocked_now);
    }
    /* Slot 943: the table first; else native; a native B the table does not hold is no scene; a highway the same. */
    {
        void *const s_b = vsc_entries[0].scene, *const s_c = vsc_entries[1].scene,
                    *const main = (void *)0x1234;
        vsc_mock.native_calls = 0;
        vsc_mock.native_answer = main;
        assert(vsc_zone_scene(test_vsc_zones[1]) == s_b && vsc_zone_scene(test_vsc_zones[2]) == s_c &&
               vsc_highway_scene(test_vsc_zones[1]) == s_b && !vsc_mock.native_calls);
        assert(vsc_zone_scene(test_vsc_zones[0]) == main && vsc_mock.native_calls == 1);
        vsc_mock.native_answer = s_b;
        assert(!vsc_zone_scene(test_vsc_zones[4]) && !vsc_highway_scene(test_vsc_zones[4]));
        vsc_mock.native_answer = NULL;
        assert(!vsc_zone_scene(test_vsc_zones[4]));
        /* No scene from X4, or its B, for a sector a view point has just entered (before the latch): that sector's table scene
         * at once when one is free, not in a presentation scope; none free: no scene. View point 4 (ship 3) goes to sector 4;
         * its scene D is free (released, past the grace). Counted apart: lazyb=B/none. */
        for (unsigned round = 0; round < 2; round++) {
            void *const native = round ? s_b : NULL;
            const uint64_t lazy = vsc_lazy, lazy_b = vsc_lazy_b, lazy_none = vsc_lazy_none,
                           assigns = vsc_assigns;
            void *const s_d = vsc_entries[2].scene;
            test_vsc_place(3, 4);
            vsc_mock.native_answer = native;
            assert(!vsc_zone_scene(test_vsc_zones[4]) && vsc_lazy == lazy); /* every scene held */
            vsc_entries[2].sector = NULL;
            vsc_entries[2].point = NULL;
            vsc_entries[2].released = 0;
            InterlockedExchange(&pres_open, 1);
            assert(!vsc_zone_scene(test_vsc_zones[4]) && vsc_lazy == lazy);
            InterlockedExchange(&pres_open, 0);
            assert(vsc_zone_scene(test_vsc_zones[4]) == s_d && vsc_lazy == lazy + 1 &&
                   vsc_assigns == assigns + 1);
            assert(round ? (vsc_lazy_b == lazy_b + 1 && vsc_lazy_none == lazy_none)
                         : (vsc_lazy_none == lazy_none + 1 && vsc_lazy_b == lazy_b));
            assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 3 &&
                   vsc_entries[2].point == test_vsc_ships[3] &&
                   test_vsc_anchor_zone(s_d) == test_vsc_zones[4]);
            assert(vsc_highway_scene(test_vsc_zones[4]) == s_d &&
                   vsc_lazy == lazy + 1); /* the table's from now on */
            /* The latch keeps it for view point 4 */
            vsc_latch_home(220 + round, test_vsc_sectors[0]);
            assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 3);
            {
                char text[400];
                vsc_status(text, sizeof(text));
                assert(strstr(text, ",lazyb:"));
            }
            /* as it was */
            test_vsc_place(3, 3);
            vsc_entries[2].sector = test_vsc_sectors[3];
            vsc_entries[2].released = 0;
            vsc_entries[2].view = 3;
            vsc_entries[2].point = test_vsc_ships[3];
            {
                void *anchor = test_vsc_zones[3];
                memcpy((unsigned char *)s_d + 0x40, &anchor, 8);
            }
            vsc_mock.native_answer = NULL;
        }
        /* Nobody in the sector: none, as X4 answers. */
        assert(!vsc_zone_scene(test_vsc_zones[4]));
    }
    /* The step: B, then C and D, at B's time. */
    {
        vsc_mock.step_count = 0;
        vsc_steps = 0;
        LONG64 stubbed = rc_stub_calls[RC_VIEW_STEP_CALL];
        vsc_step(sb, 12.5);
        assert(vsc_mock.step_count == 3 && vsc_mock.steps[0] == sb && vsc_mock.steps[1] == vsc_extra[0] &&
               vsc_mock.steps[2] == vsc_extra[1] && vsc_mock.step_time == 12.5 && vsc_steps == 2);
        assert(rc_stub_calls[RC_VIEW_STEP_CALL] == stubbed + 1);
    }
    /* Status names the slots, the anchors' IDs and the counters. */
    {
        *(uint64_t *)(test_vsc_zones[1] + 8) = 0xabc1;
        char text[320];
        vsc_status(text, sizeof(text));
        assert(strstr(text, "1,slots:2/3/4,anchors:abc1/") && strstr(text, ",steps:2,") &&
               strstr(text, ",early:2,blocked:") && strstr(text, ",follows:") && strstr(text, ",pre:") &&
               strstr(text, ",a:0/"));
    }
    /* Other modules can tell C and D from an unknown scene. */
    assert(vsc_extra[0] && vsc_extra[1]);
    /* The vtable entries: installed by compare and swap, a foreign value refused and reported, back at the end. */
    {
        test_vsc_put(X4P(VSC_ZONE_SLOT), X4P(VSC_ZONE));
        test_vsc_put(X4P(VSC_HIGHWAY_SLOT), X4P(VSC_HIGHWAY));
        assert(vsc_slots_native() && vsc_install() && vsc_installed && vsc_owned() && !vsc_slots_native());
        assert(test_vsc_pointer(X4P(VSC_ZONE_SLOT)) == (void *)vsc_zone_scene &&
               test_vsc_pointer(X4P(VSC_HIGHWAY_SLOT)) == (void *)vsc_highway_scene);
        test_vsc_put(X4P(VSC_ZONE_SLOT), (void *)1);
        assert(!vsc_owned() && !vsc_remove() && vsc_installed);
        test_vsc_put(X4P(VSC_ZONE_SLOT), (void *)vsc_zone_scene);
        test_vsc_put(X4P(VSC_HIGHWAY_SLOT), (void *)vsc_highway_scene);
        assert(vsc_owned());
        assert(vsc_remove() && !vsc_installed && vsc_slots_native() && vsc_remove());
        test_vsc_put(X4P(VSC_HIGHWAY_SLOT), (void *)1);
        assert(!vsc_install() && !vsc_installed &&
               test_vsc_pointer(X4P(VSC_ZONE_SLOT)) == (void *)(X4P(VSC_ZONE)));
        test_vsc_put(X4P(VSC_HIGHWAY_SLOT), X4P(VSC_HIGHWAY));
    }
    /* A stop: nothing steps C or D any more, slot 943 answers natively even with the table still there. The scenes stay alive for teardown. */
    {
        void *const scene_c = vsc_extra[0];
        InterlockedExchange(&vsc_active, 0);
        vsc_mock.step_count = 0;
        vsc_step(sb, 13.0);
        assert(vsc_mock.step_count == 1 && vsc_mock.steps[0] == sb);
        vsc_mock.native_answer = sd;
        vsc_mock.native_calls = 0;
        assert(vsc_zone_scene(test_vsc_zones[1]) == sd && vsc_mock.native_calls == 1);
        assert(vsc_extra[0] == scene_c && vsc_entries[0].sector);
        (void)sc;
    }
    /* More than four pilot slots: one new scene per slot beyond the second (five slots: C, D, E), the entries past them have
     * none and are never handed out; with four slots' C and D a fourth further sector is blocked; the step takes every one. */
    {
        const unsigned saved_slots = pilot_slot_count;
        pilot_slot_count = 3;
        assert(vsc_extra_count() == 2);
        pilot_slot_count = 8;
        assert(vsc_extra_count() == 6 && VSC_TABLE == 15u && VSC_EXTRA == 23u);
        test_vsc_world();
        for (unsigned i = 0; i < 5; i++) {
            view_points[i] = x4_component_from_pointer(test_vsc_ships[i]);
            view_ids[i] = 0x5ca90u + i;
        }
        view_count = 5;
        rc_view_sector58 = rc_ancestor(x4_component_pointer(view_points[0]), 0x58);
        rid_allocate_native = test_vsc_allocate_more;
        pilot_slot_count = 5;
        memset(vsc_entries, 0, sizeof(vsc_entries));
        memset((void *)vsc_extra, 0, sizeof(vsc_extra));
        vsc_created = 0;
        vsc_mock.ctors = 0;
        vsc_mock.more_next = 0;
        memset(vsc_mock.more_store, 0, sizeof(vsc_mock.more_store));
        assert(vsc_extra_count() == 3 && vsc_create() && vsc_mock.ctors == 3 && vsc_entries[0].scene == b);
        for (unsigned k = 1; k <= 3; k++) {
            assert(vsc_entries[k].scene == vsc_mock.more_store[k - 1] &&
                   vsc_extra[k - 1] == vsc_entries[k].scene);
        }
        for (unsigned k = 4; k < VSC_ENTRIES; k++) {
            assert(!vsc_entries[k].scene && !vsc_extra[k - 1]);
        }
        vsc_assigns = 0;
        vsc_blocked_now = 0;
        vsc_latch(1);
        assert(!vsc_blocked_now && vsc_assigns == 4);
        for (unsigned k = 0; k < 4; k++) {
            assert(vsc_entries[k].sector == test_vsc_sectors[k + 1] && vsc_entries[k].view == k + 1);
        }
        for (unsigned k = 4; k < VSC_ENTRIES; k++) {
            assert(!vsc_entries[k].sector);
        }
        InterlockedExchange(&vsc_active, 1);
        vsc_mock.step_count = 0;
        vsc_steps = 0;
        vsc_step(sb, 14.0);
        InterlockedExchange(&vsc_active, 0);
        assert(vsc_mock.step_count == 4 && vsc_mock.steps[0] == sb && vsc_mock.steps[3] == vsc_extra[2] &&
               vsc_steps == 3);
        pilot_slot_count = 4;
        memset(vsc_entries, 0, sizeof(vsc_entries));
        memset((void *)vsc_extra, 0, sizeof(vsc_extra));
        vsc_created = 0;
        vsc_mock.ctors = 0;
        vsc_mock.more_next = 0;
        assert(vsc_create() && vsc_mock.ctors == 2 && !vsc_entries[3].scene);
        vsc_assigns = 0;
        vsc_blocked_now = 0;
        vsc_latch(2);
        assert(vsc_blocked_now == 1 && vsc_assigns == 3 && vsc_entries[2].sector == test_vsc_sectors[3] &&
               !vsc_entries[3].sector);
        pilot_slot_count = saved_slots;
    }
    test_view_scenes_spare(b);
    /* 'latch': X4's camera call for A is skipped whatever zone it names (a client's camera in the target view of a ship
     * elsewhere); the latch anchors A at view point 1's zone, the same on every client; and when view point 1 leaves a
     * sector another view point stays in, A is pinned to that sector by the camera call's rule instead. */
    {
        static __declspec(align(16)) unsigned char latch_a[0x80];
        memset(latch_a, 0, sizeof(latch_a));
        memset(&vsc_a, 0, sizeof(vsc_a));
        vsc_a.scene = latch_a;
        memset(vsc_entries, 0, sizeof(vsc_entries));
        test_vsc_world();
        test_vsc_views(0, 1, 2, 3);
        view_count = 4;
        vsc_anchor_latch = 1;
        InterlockedExchange(&vsc_active, 1);
        {
            void *anchor = test_vsc_zones[0];
            memcpy(latch_a + 0x40, &anchor, 8);
        }
        const unsigned calls = vsc_mock.anchor_calls;
        const uint64_t camera = vsc_anchor_camera, home = vsc_anchor_home, pins = vsc_pins;
        void *z = test_vsc_zones[3];
        vsc_anchor_call(latch_a, &z, 0); /* the camera looks into zone 3 */
        assert(vsc_mock.anchor_calls == calls && vsc_anchor_camera == camera + 1 &&
               test_vsc_anchor_zone(latch_a) == test_vsc_zones[0]);
        vsc_anchors();
        assert(vsc_mock.anchor_calls == calls && vsc_anchor_home == home); /* view point 1 still in zone 0 */
        test_vsc_place(0, 2);
        vsc_anchors(); /* it moves on: A goes along */
        assert(vsc_mock.anchor_calls == calls + 1 && test_vsc_anchor_zone(latch_a) == test_vsc_zones[2] &&
               vsc_anchor_home == home + 1 && !vsc_a.sector);
        test_vsc_place(0, 4);
        vsc_anchors(); /* ship 2 stays in sector 2: pinned */
        assert(vsc_a.sector == test_vsc_sectors[2] && vsc_a.point == test_vsc_ships[2] &&
               vsc_pins == pins + 1 && test_vsc_anchor_zone(latch_a) == test_vsc_zones[2]);
        char text[512];
        vsc_status(text, sizeof(text));
        assert(strstr(text, ",anchor:latch/"));
        InterlockedExchange(&vsc_active, 0);
    }
    /* X4LS_SCENE_A_KEEP (release 667be88be, 15 Dec): view point 1 (ship 5) and view point 2 (ship 2) in sector 0, A
     * anchored there. View point 1 leaves within the tick; before the latch X4 answers B for sector 0 (its player
     * gone). On: A, no table scene, and the latch pins A to sector 0. Off (the old way): a lazy table scene for sector
     * 0 and no pin (the live fall through a station's floor). */
    for (int on = 1; on >= 0; on--) {
        static __declspec(align(16)) unsigned char keep_a[0x80];
        memset(keep_a, 0, sizeof(keep_a));
        test_vsc_fresh(keep_a);
        test_vsc_world();
        test_vsc_views(5, 1, 2, 3);
        vsc_anchor_latch = 1;
        InterlockedExchange(&vsc_active, 1);
        test_vsc_place(2, 0);
        {
            void *anchor = test_vsc_zones[0];
            memcpy(keep_a + 0x40, &anchor, 8);
        }
        vsc_latch_home(320, test_vsc_sectors[0]);
        vsc_anchors();
        assert(!vsc_a.sector);
        for (unsigned k = 0; k < VSC_ENTRIES; k++) {
            assert(vsc_entries[k].sector != test_vsc_sectors[0]);
        }
        vsc_a_keep_on = on;
        const uint64_t keeps = vsc_a_keeps, lazy = vsc_lazy, pins = vsc_pins;
        vsc_mock.native_answer = vsc_entries[0].scene;
        void *const answer = vsc_zone_scene(test_vsc_zones[0]);
        InterlockedExchange(&pres_open, 1);
        vsc_a_keep_on = 1;
        assert(!vsc_a_keeps_sector(test_vsc_sectors[0])); /* never in a presentation scope */
        vsc_a_keep_on = on;
        InterlockedExchange(&pres_open, 0);
        assert(!vsc_a_keeps_sector(test_vsc_sectors[3])); /* not A's sector */
        test_vsc_place(5, 4);
        vsc_latch_home(321, test_vsc_sectors[4]);
        vsc_anchors();
        if (on) {
            assert(answer == keep_a && vsc_a_keeps == keeps + 1 && vsc_lazy == lazy);
            assert(vsc_a.sector == test_vsc_sectors[0] && vsc_a.point == test_vsc_ships[2] &&
                   vsc_pins == pins + 1 && test_vsc_anchor_zone(keep_a) == test_vsc_zones[0]);
            for (unsigned k = 0; k < VSC_ENTRIES; k++) {
                assert(vsc_entries[k].sector != test_vsc_sectors[0]);
            }
            char text[700];
            vsc_status(text, sizeof(text));
            assert(strstr(text, ",akeep:1/") && strstr(text, ",made:"));
        } else {
            assert(answer && answer != keep_a && vsc_a_keeps == keeps && vsc_lazy == lazy + 1 &&
                   !vsc_a.sector && vsc_pins == pins);
        }
        vsc_mock.native_answer = NULL;
        vsc_a_keep_on = 1;
        InterlockedExchange(&vsc_active, 0);
    }
    /* 'latch', the latch's order (3 Dec): view point 1 leaves a sector another view point stays in. The latch pins A to
     * that sector BEFORE the table is built, so the sector does not get a table scene while its bodies are in A, and
     * view point 1's new sector gets one instead. (Before: the table took the sector first, "tabled", never a pin.) */
    {
        static __declspec(align(16)) unsigned char latch_a[0x80];
        memset(latch_a, 0, sizeof(latch_a));
        test_vsc_fresh(latch_a);
        test_vsc_world();
        test_vsc_views(0, 1, 2, 3);
        vsc_anchor_latch = 1;
        InterlockedExchange(&vsc_active, 1);
        test_vsc_place(2, 0); /* ship 2 with view point 1 in sector 0 */
        {
            void *anchor = test_vsc_zones[0];
            memcpy(latch_a + 0x40, &anchor, 8);
        }
        vsc_latch_home(300, test_vsc_sectors[0]);
        vsc_anchors();
        assert(!vsc_a.sector && vsc_entries[0].sector == test_vsc_sectors[1] &&
               vsc_entries[1].sector == test_vsc_sectors[3]);
        const uint64_t pins = vsc_pins, latched = vsc_pins_latch, asked = vsc_pins_ask, assigns = vsc_assigns;
        test_vsc_place(0, 4);
        vsc_latch_home(301, test_vsc_sectors[4]); /* view point 1 to sector 4 (cluster 1) */
        assert(vsc_a.sector == test_vsc_sectors[0] && vsc_a.point == test_vsc_ships[2] && vsc_a.view == 2);
        assert(vsc_pins == pins + 1 && vsc_pins_latch == latched + 1 && vsc_pins_ask == asked);
        for (unsigned k = 0; k < VSC_ENTRIES; k++) {
            assert(vsc_entries[k].sector !=
                   test_vsc_sectors[0]); /* the stayer's sector: A's, no table scene */
        }
        assert(vsc_entries[2].sector == test_vsc_sectors[4] && vsc_entries[2].view == 0 &&
               vsc_assigns == assigns + 1); /* view point 1's: a table scene */
        {
            const unsigned calls = vsc_mock.anchor_calls;
            vsc_anchors();
            assert(test_vsc_anchor_zone(latch_a) == test_vsc_zones[0] &&
                   test_vsc_anchor_zone(vsc_entries[2].scene) == test_vsc_zones[4] &&
                   vsc_mock.anchor_calls == calls + 1);
        }
        vsc_mock.native_answer = latch_a;
        assert(vsc_zone_scene(test_vsc_zones[0]) == latch_a &&
               vsc_zone_scene(test_vsc_zones[4]) == vsc_entries[2].scene);
        vsc_latch_home(302, test_vsc_sectors[4]);
        assert(vsc_pins_latch == latched + 1 && vsc_a.sector == test_vsc_sectors[0]); /* nothing new */
        /* Slot 943's question first (view point 1's ship at its re-parent, before the latch): pinned there, its sector's table
         * scene at once (lazy); the latch after it finds nothing left to do. Not in a presentation scope; not for a sector
         * view point 1 is not in; not while A is pinned already. */
        test_vsc_fresh(latch_a);
        test_vsc_place(0, 0);
        test_vsc_place(2, 0);
        {
            void *anchor = test_vsc_zones[0];
            memcpy(latch_a + 0x40, &anchor, 8);
        }
        vsc_latch_home(310, test_vsc_sectors[0]);
        vsc_anchors();
        assert(!vsc_a.sector);
        const uint64_t lazy = vsc_lazy, pins2 = vsc_pins_ask;
        test_vsc_place(0, 4);
        InterlockedExchange(&pres_open, 1);
        assert(vsc_zone_scene(test_vsc_zones[4]) == latch_a && !vsc_a.sector);
        InterlockedExchange(&pres_open, 0);
        {
            void *const s = vsc_zone_scene(test_vsc_zones[4]);
            assert(s && s != latch_a && vsc_a.sector == test_vsc_sectors[0] &&
                   vsc_a.point == test_vsc_ships[2] && vsc_pins_ask == pins2 + 1 && vsc_lazy == lazy + 1);
            assert(test_vsc_anchor_zone(s) == test_vsc_zones[4]);
            vsc_latch_home(311, test_vsc_sectors[4]);
            vsc_anchors();
            assert(vsc_a.sector == test_vsc_sectors[0] && vsc_zone_scene(test_vsc_zones[4]) == s &&
                   vsc_pins_latch == latched + 1 && vsc_pins_ask == pins2 + 1);
            for (unsigned k = 0; k < VSC_ENTRIES; k++) {
                assert(vsc_entries[k].sector != test_vsc_sectors[0]);
            }
        }
        /* View point 1 not in the asked sector (a slot's question in its own scope, for its new sector): no pin. */
        test_vsc_fresh(latch_a);
        test_vsc_place(0, 0);
        test_vsc_place(2, 0);
        {
            void *anchor = test_vsc_zones[0];
            memcpy(latch_a + 0x40, &anchor, 8);
        }
        vsc_latch_home(320, test_vsc_sectors[0]);
        test_vsc_place(2, 4);
        assert(vsc_zone_scene(test_vsc_zones[4]) == latch_a && !vsc_a.sector && vsc_pins_ask == pins2 + 1);
        /* Nobody stays (both ships to sector 4 in one tick, view point 1's question first): no pin, A's anchor moves to view
         * point 1's new zone at the question, before that body is made; the latch after it moves nothing more. */
        test_vsc_fresh(latch_a);
        test_vsc_place(0, 0);
        test_vsc_place(2, 0);
        {
            void *anchor = test_vsc_zones[0];
            memcpy(latch_a + 0x40, &anchor, 8);
        }
        vsc_latch_home(330, test_vsc_sectors[0]);
        vsc_anchors();
        {
            const uint64_t moved = vsc_anchor_ask;
            const unsigned calls = vsc_mock.anchor_calls;
            test_vsc_place(0, 4);
            test_vsc_place(2, 4);
            assert(vsc_zone_scene(test_vsc_zones[4]) == latch_a && !vsc_a.sector &&
                   vsc_pins_ask == pins2 + 1);
            assert(test_vsc_anchor_zone(latch_a) == test_vsc_zones[4] && vsc_anchor_ask == moved + 1 &&
                   vsc_mock.anchor_calls == calls + 1 && !vsc_mock.anchor_rebase);
            assert(vsc_zone_scene(test_vsc_zones[4]) == latch_a &&
                   vsc_anchor_ask == moved + 1); /* there already: nothing */
            vsc_latch_home(331, test_vsc_sectors[4]);
            vsc_anchors();
            assert(vsc_mock.anchor_calls == calls + 1 && !vsc_a.sector);
            for (unsigned k = 0; k < VSC_ENTRIES; k++) {
                assert(vsc_entries[k].sector != test_vsc_sectors[4]);
            }
        }
        /* 'native' keeps X4's camera call as the place of the pin: the latch pins nothing. */
        test_vsc_place(2, 0);
        test_vsc_place(0, 4);
        vsc_anchor_latch = 0;
        vsc_latch_home(321, test_vsc_sectors[4]);
        assert(!vsc_a.sector && vsc_pins_latch == latched + 1);
        vsc_anchor_latch = 1;
        vsc_mock.native_answer = NULL;
        InterlockedExchange(&vsc_active, 0);
    }
    /* The pure lookup and the FPC's character (vsc_scene_of, vsc_fpc_rescene): the table, pinned A or X4's A; the character
     * moved into its zone's scene (the wrapper's scene and the character's system), not with an inner body, not without a
     * scene, nothing when it is there already or the group is not active. */
    {
        static __declspec(align(16)) unsigned char fa[0x80], fpc[0x300], wrapper[0x30], holder[0x28],
                character[0x190];
        memset(fa, 0, sizeof(fa));
        test_vsc_fresh(fa);
        test_vsc_world();
        test_vsc_views(0, 1, 2, 3);
        vsc_anchor_latch = 1;
        InterlockedExchange(&vsc_active, 1);
        vsc_armed = 1;
        vsc_latch_home(400, test_vsc_sectors[0]);
        unsigned char *const sb = vsc_entries[0].scene;
        assert(vsc_entries[0].sector == test_vsc_sectors[1]);
        void *const sys_a = (void *)0xa5a50000, *const sys_b = (void *)0xb5b50000;
        memcpy(fa + 0x20, &sys_a, 8);
        memcpy(sb + 0x20, &sys_b, 8);
        vsc_mock.native_answer = fa;
        assert(vsc_scene_of(test_vsc_zones[1]) == sb && vsc_scene_of(test_vsc_zones[0]) == fa &&
               !vsc_scene_of(NULL));
        vsc_mock.native_answer = sb;
        assert(!vsc_scene_of(test_vsc_zones[4]));
        vsc_mock.native_answer = fa; /* X4's B: none */
        vsc_a.sector = test_vsc_sectors[0];
        assert(vsc_scene_of(test_vsc_zones[0]) == fa && !vsc_scene_of(test_vsc_zones[4]));
        vsc_a.sector = NULL;
        /* An FPC of ship 1's player (sector 1: scene B), its character made in A. */
        memset(fpc, 0, sizeof(fpc));
        memset(wrapper, 0, sizeof(wrapper));
        memset(holder, 0, sizeof(holder));
        memset(character, 0, sizeof(character));
        {
            void *p = test_vsc_ships[1], *w = wrapper, *h = holder, *c = character, *s = fa;
            memcpy(fpc + 0x70, &p, 8);
            fpc[0x81] = 1;
            memcpy(fpc + 0x270, &w, 8);
            memcpy(wrapper, &h, 8);
            memcpy(wrapper + 8, &s, 8);
            memcpy(holder + 8, &c, 8);
            memcpy(character + 0x18, &sys_a, 8);
            *(uint32_t *)(character + 0x180) = UINT32_MAX;
        }
        const LONG64 moved = vsc_fpc_moved, inner = vsc_fpc_inner, none = vsc_fpc_none;
        vsc_fpc_rescene(fpc);
        assert(test_vsc_pointer(wrapper + 8) == sb && test_vsc_pointer(character + 0x18) == sys_b &&
               vsc_fpc_moved == moved + 1);
        vsc_fpc_rescene(fpc);
        assert(vsc_fpc_moved == moved + 1); /* there already */
        test_vsc_place(1, 0);
        *(uint32_t *)(character + 0x180) = 7u;
        vsc_fpc_rescene(fpc); /* an inner body: left where it is */
        assert(test_vsc_pointer(wrapper + 8) == sb && test_vsc_pointer(character + 0x18) == sys_b &&
               vsc_fpc_inner == inner + 1);
        *(uint32_t *)(character + 0x180) = UINT32_MAX;
        vsc_fpc_rescene(fpc);
        assert(test_vsc_pointer(wrapper + 8) == fa && test_vsc_pointer(character + 0x18) == sys_a &&
               vsc_fpc_moved == moved + 2);
        test_vsc_place(1, 4);
        vsc_mock.native_answer = NULL;
        vsc_fpc_rescene(fpc); /* no scene for sector 4: counted, kept */
        assert(test_vsc_pointer(wrapper + 8) == fa && vsc_fpc_none == none + 1);
        test_vsc_place(1, 1);
        fpc[0x81] = 0;
        vsc_fpc_rescene(fpc);
        assert(test_vsc_pointer(wrapper + 8) == fa);
        fpc[0x81] = 1; /* no character yet */
        InterlockedExchange(&vsc_active, 0);
        vsc_fpc_rescene(fpc);
        assert(test_vsc_pointer(wrapper + 8) == fa);
        InterlockedExchange(&vsc_active, 1);
        vsc_fpc_rescene(NULL);
        /* X4's answer in slot 2's scope (g_Universe+0x230 is P_2 there; 6 Dec): asked for a zone of view point 1's sector X4
         * answers none, or its B: A, as outside the scope, no table scene for it, and view point 1's walking character stays in
         * A. For P_2's own sector X4 answers A: not A, the table's scene. Outside a scope, and in slot 1's, X4's answer stays. */
        {
            const unsigned saved_scope = pstk_scope_slot;
            unsigned char *const saved_player = pslots[2].player;
            pslots[2].player = NULL;
            test_vsc_fresh(fa);
            test_vsc_world();
            test_vsc_views(0, 1, 0, 0);
            vsc_latch_home(500, test_vsc_sectors[0]);
            unsigned char *const s2 = vsc_entries[0].scene;
            assert(vsc_entries[0].sector == test_vsc_sectors[1] && !vsc_entries[1].sector);
            {
                void *anchor = test_vsc_zones[0];
                memcpy(fa + 0x40, &anchor, 8);
                memcpy(fa + 0x20, &sys_a, 8);
            }
            vsc_ask_count = vsc_ask_read = 0;
            vsc_scoped_home = vsc_scoped_other = 0;
            const uint64_t lazy = vsc_lazy, assigns = vsc_assigns, none_before = vsc_lazy_none;
            pstk_scope_slot = 2;
            vsc_mock.native_answer = NULL;
            assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_highway_scene(test_vsc_zones[0]) == fa &&
                   vsc_scoped_home == 2);
            vsc_mock.native_answer = s2;
            assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_scoped_home == 3); /* X4's B */
            vsc_mock.native_answer = fa;
            assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_scoped_home == 3); /* A already */
            assert(vsc_zone_scene(test_vsc_zones[1]) == s2); /* the table's first */
            assert(vsc_lazy == lazy && vsc_assigns == assigns && vsc_lazy_none == none_before &&
                   !vsc_entries[1].sector && !vsc_scoped_other);
            /* view point 1's walker, its update asked in that scope: it stays where its ship's bodies are */
            {
                void *p = test_vsc_ships[0], *s = fa;
                memcpy(fpc + 0x70, &p, 8);
                memcpy(wrapper + 8, &s, 8);
                memcpy(character + 0x18, &sys_a, 8);
                fpc[0x81] = 1;
            }
            const LONG64 walked = vsc_fpc_moved;
            vsc_mock.native_answer = NULL;
            vsc_fpc_rescene(fpc);
            assert(vsc_fpc_moved == walked && test_vsc_pointer(wrapper + 8) == fa &&
                   vsc_scene_of(test_vsc_zones[0]) == fa);
            /* P_2 has gone to sector 4, which the table does not hold yet: X4's A (P_2's sector) is not the answer, a table scene is */
            test_vsc_place(1, 4);
            vsc_mock.native_answer = fa;
            void *const made = vsc_zone_scene(test_vsc_zones[4]);
            assert(made && made != fa && made != s2 && vsc_scoped_other == 1 && vsc_lazy == lazy + 1 &&
                   vsc_lazy_none == none_before + 1);
            assert(!vsc_scene_of(test_vsc_zones[3]) && vsc_scoped_other == 2); /* nobody there: none */
            /* A teleport's arrival: P_2 is put into a room of sector 3 inside the tick, its view point (ship 1)
             * still latched in sector 1. Switch off: nobody latched there, none (the bug). On: sector 3's table
             * scene at once, anchored at the room's zone, for slot 2's view index; the latch (view point 2 now in
             * sector 3) keeps it and forgets the arrival. A slot without a view point: as before. */
            {
                static __declspec(align(16)) unsigned char room[0x200];
                test_vsc_link(room, test_vsc_zones[3]);
                const unsigned char saved_slots[4] = {view_slots[0], view_slots[1], view_slots[2],
                                                      view_slots[3]};
                view_slots[0] = 1;
                view_slots[1] = 2;
                view_slots[2] = 3;
                view_slots[3] = 4;
                test_vsc_fresh(fa);
                test_vsc_world();
                test_vsc_views(0, 1, 0, 0);
                vsc_latch_home(530, test_vsc_sectors[0]);
                assert(vsc_entries[0].sector == test_vsc_sectors[1] && !vsc_entries[1].sector &&
                       !vsc_arrival_room);
                const uint64_t other_before = vsc_scoped_other;
                const uint64_t lazy2 = vsc_lazy, notes = vsc_arrivals, made2 = vsc_arrival_made;
                vsc_mock.native_answer = fa;
                vsc_arrival_on = 0;
                vsc_arrival_note(2, room);
                assert(!vsc_arrival_room && vsc_arrivals == notes);
                assert(!vsc_zone_scene(test_vsc_zones[3]) && vsc_lazy == lazy2); /* the bug: none */
                vsc_arrival_on = 1;
                vsc_arrival_note(5, room);
                assert(!vsc_arrival_room && vsc_lazy == lazy2); /* no view point */
                InterlockedExchange(&pres_open, 1);
                vsc_arrival_note(2, room);
                InterlockedExchange(&pres_open, 0); /* never from a client's */
                assert(vsc_arrivals == notes + 1 && vsc_lazy == lazy2 &&
                       !vsc_entries[1].sector); /* own display */
                /* the scene at once, before anything asks slot 943 (the walking character's rescene does not) */
                vsc_arrival_note(2, room);
                assert(vsc_arrival_room == room && vsc_arrival_view == 1 && vsc_arrivals == notes + 2);
                void *const at = vsc_scene_of(test_vsc_zones[3]);
                assert(at && at == vsc_entries[1].scene && vsc_entries[1].sector == test_vsc_sectors[3] &&
                       vsc_entries[1].view == 1 && vsc_entries[1].point == room && vsc_lazy == lazy2 + 1 &&
                       vsc_arrival_made == made2 + 1 &&
                       test_vsc_pointer((unsigned char *)at + 0x40) == test_vsc_zones[3]);
                assert(!vsc_zone_scene(test_vsc_zones[4]) &&
                       vsc_lazy == lazy2 + 1); /* another sector: none */
                vsc_arrival_note(2, room);
                assert(vsc_lazy == lazy2 + 1 && vsc_arrivals == notes + 3); /* held: nothing new */
                assert(vsc_zone_scene(test_vsc_zones[3]) == at && vsc_scene_of(test_vsc_zones[3]) == at &&
                       vsc_lazy == lazy2 + 1); /* the table's now */
                test_vsc_views(0, 3, 0, 0);
                vsc_latch_home(531, test_vsc_sectors[0]); /* view point 2 followed */
                assert(vsc_entries[1].sector == test_vsc_sectors[3] &&
                       vsc_entries[1].point == test_vsc_ships[3] && vsc_entries[1].view == 1 &&
                       !vsc_arrival_room);
                {
                    char text[1024];
                    vsc_status(text, sizeof(text));
                    assert(strstr(text, ",arrival:"));
                }
                memcpy(view_slots, saved_slots, sizeof(saved_slots));
                vsc_arrivals = vsc_arrival_made = 0;
                vsc_scoped_other = other_before;
                test_vsc_fresh(fa);
                test_vsc_world();
                test_vsc_views(0, 1, 0, 0);
                vsc_latch_home(500, test_vsc_sectors[0]);
            }
            /* slot 1's scope number and no scope: X4's own answer, as before */
            for (unsigned k = 0; k < 2; k++) {
                pstk_scope_slot = k;
                vsc_mock.native_answer = fa;
                assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_scene_of(test_vsc_zones[0]) == fa);
            }
            assert(vsc_scoped_home >= 3 && vsc_scoped_other == 2);
            /* view point 1 unreadable: X4's answer stays */
            pstk_scope_slot = 2;
            {
                const uint64_t id = view_ids[0], home = vsc_scoped_home;
                view_ids[0] = id + 1;
                vsc_mock.native_answer = (void *)0x1234;
                assert(vsc_zone_scene(test_vsc_zones[0]) == (void *)0x1234 && vsc_scoped_home == home);
                view_ids[0] = id;
            }
            {
                char text[512];
                vsc_status(text, sizeof(text));
                assert(strstr(text, ",scoped:"));
            }
            /* the rows: one per kind and sector (the test's sectors all have ID 0) however often it was asked, read once */
            {
                static char rows[VSC_ASK_ROWS * 400];
                assert(vsc_ask_count == 2 && vsc_asks[0].home == 1 && !strcmp(vsc_asks[0].native, "none") &&
                       vsc_asks[1].home == 0 && !strcmp(vsc_asks[1].native, "A"));
                assert(vsc_ask_text(rows, sizeof(rows)) > 0 && strstr(rows, "VIEW_SCENE_ASK tick=") &&
                       strstr(rows, " slot=2 kind=home x4=none ") && strstr(rows, " kind=other x4=A ") &&
                       strstr(rows, " cue=- chain="));
                assert(!vsc_ask_text(rows, sizeof(rows)) && !rows[0]);
                assert(vsc_ask_text(rows, 64) == 0);
                vsc_ask_count = vsc_ask_read = 0;
            }
            /* Boarding: slot 1's suit is detached, slot 2 still in its zone, both floors in A.
             * Ask before the next latch, then latch once while detached and once back on the ship. */
            test_vsc_fresh(fa);
            test_vsc_world();
            test_vsc_place(1, 0);
            test_vsc_views(0, 1, 1, 1);
            vsc_latch_home(510, test_vsc_sectors[0]);
            vsc_anchors();
            memset(test_vsc_ships[0] + 0x70, 0, 8);
            assert(!rc_ancestor(x4_component_pointer(view_points[0]), 0x58));
            const uint64_t assigned = vsc_assigns;
            vsc_mock.native_answer = fa;
            assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_scene_of(test_vsc_zones[0]) == fa);
            vsc_mock.native_answer = NULL;
            assert(vsc_highway_scene(test_vsc_zones[0]) == fa);
            vsc_latch_home(511, NULL);
            vsc_anchors();
            assert(!vsc_entries[0].sector && vsc_assigns == assigned && !vsc_a.sector);
            test_vsc_place(0, 0);
            vsc_latch_home(512, test_vsc_sectors[0]);
            vsc_anchors();
            vsc_fpc_rescene(fpc);
            assert(vsc_assigns == assigned && vsc_fpc_moved == walked && test_vsc_pointer(wrapper + 8) == fa);
            /* A real move wins over the old anchor. A pinned to another player is never a fallback. */
            test_vsc_place(0, 4);
            vsc_latch_home(513, test_vsc_sectors[4]);
            vsc_anchors();
            assert(vsc_a.sector == test_vsc_sectors[0] && !vsc_home_sector(NULL));
            assert(vsc_zone_scene(test_vsc_zones[0]) == fa && vsc_zone_scene(test_vsc_zones[4]) != fa);
            vsc_ask_count = vsc_ask_read = 0;
            pstk_scope_slot = saved_scope;
            pslots[2].player = saved_player;
            vsc_scoped_home = vsc_scoped_other = 0;
            vsc_mock.native_answer = NULL;
            test_vsc_fresh(fa);
            test_vsc_world();
        }
        test_vsc_walk_clients(fa, fpc, wrapper);
        /* The frame stub, run: rsi = the FPC; rbx = its character's scene, A's global when it has none (or no scene). */
        {
            unsigned char *code =
                    VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
            assert(code);
            unsigned char *const stub = code + 0x100, *const back = code + 0x200;
            static const unsigned char entry[] = {0x53, 0x56, 0x48, 0x89,
                                                  0xce, 0xe9}; /* push rbx; push rsi; mov rsi,rcx; jmp stub */
            static const unsigned char tail[] = {0x48, 0x89, 0xd8,
                                                 0x5e, 0x5b, 0xc3}; /* mov rax,rbx; pop rsi; pop rbx; ret */
            memcpy(code, entry, sizeof(entry));
            int32_t rel = (int32_t)(stub - (code + sizeof(entry) + 4));
            memcpy(code + sizeof(entry), &rel, 4);
            memcpy(back, tail, sizeof(tail));
            const unsigned n = vsc_fpc_frame_stub_bytes(stub, back);
            assert(n == 48u && n <= 0x80u);
            FlushInstructionCache(GetCurrentProcess(), code, 0x1000);
            void *(*run)(void *) = (void *(*)(void *))(void *)code;
            void *saved_a = NULL;
            memcpy(&saved_a, X4P(VSC_SCENE_A), 8);
            {
                void *g = (void *)0x6a6a6a00;
                memcpy(X4P(VSC_SCENE_A), &g, 8);
            }
            assert(run(fpc) == fa);
            {
                void *s = sb;
                memcpy(wrapper + 8, &s, 8);
            }
            assert(run(fpc) == sb);
            {
                void *s = NULL;
                memcpy(wrapper + 8, &s, 8);
            }
            assert(run(fpc) == (void *)0x6a6a6a00);
            {
                void *w = NULL;
                memcpy(fpc + 0x270, &w, 8);
            }
            assert(run(fpc) == (void *)0x6a6a6a00);
            memcpy(X4P(VSC_SCENE_A), &saved_a, 8);
            assert(VirtualFree(code, 0, MEM_RELEASE));
        }
        char text[420];
        vsc_status(text, sizeof(text));
        assert(strstr(text, ",pin:") && strstr(text, ",fpc:") && strstr(text, ",table_camera:8/"));
        vsc_mock.native_answer = NULL;
        InterlockedExchange(&vsc_active, 0);
        vsc_armed = 0;
    }
#ifndef X4_RUST_BRIDGE
    /* A super highway lies in no sector. While a player flies on it, it has a scene of its own (rides.h): made with the others,
     * asked for at every latch, be there a view point 1 or not, answered to X4 by the highway's entry, stepped while it is in
     * use. And A stays with those who stay when player 1 flies off on one. */
    {
        static __declspec(align(16)) unsigned char scene_a[0x80];
        unsigned char *const highway = test_vsc_zones[4], *const given = scene_a;
        void *saved_a;
        memcpy(&saved_a, X4P(VSC_SCENE_A), 8);
        memcpy(X4P(VSC_SCENE_A), &given, 8);
        memset(scene_a, 0, sizeof(scene_a));
        test_vsc_world();
        test_vsc_link(highway, test_vsc_clusters[1]);
        test_vsc_place(1, 0);
        test_vsc_place(2, 4);
        test_vsc_views(0, 1, 2, 3);
        vsc_ctor_native = test_vsc_ctor;
        vsc_anchor_native = test_vsc_anchor;
        vsc_step_native = test_vsc_step;
        vsc_zone_native = vsc_highway_native = test_vsc_native;
        rid_allocate_native = test_vsc_allocate_more;
        memset((void *)vsc_extra, 0, sizeof(vsc_extra));
        memset(vsc_mock.more_store, 0, sizeof(vsc_mock.more_store));
        vsc_mock.ctors = vsc_mock.more_next = 0;
        vsc_mock.ctor_fail = 0;
        vsc_mock.native_answer = scene_a; /* what X4 says of a highway into its player's sector */
        vsc_created = 0;
        vsc_armed = vsc_anchor_latch = 1;
        InterlockedExchange(&vsc_active, 0);
        memset(&test_vsc_ride, 0, sizeof(test_vsc_ride));
        test_vsc_ride.highway = highway;
        test_vsc_ride.point = test_vsc_ships[2];
        assert(vsc_frame(300) && test_vsc_ride.makes == 1 && test_vsc_ride.latches == 1 &&
               test_vsc_ride.points == 4 && !test_vsc_ride.joins);
        void *const own = test_vsc_ride.scene;
        assert(own && vsc_extra[VSC_TABLE] == own && vsc_mock.ctors == vsc_extra_count() + 1u);
        assert(test_vsc_anchor_zone(own) == highway && test_vsc_anchor_zone(scene_a) == test_vsc_zones[0]);
        assert(vsc_highway_scene(highway) == own && vsc_scene_of(highway) == own &&
               vsc_zone_scene(test_vsc_zones[0]) == scene_a);
        vsc_mock.step_count = 0;
        vsc_step(scene_a, 15.0);
        assert(vsc_mock.step_count == vsc_extra_count() + 2u && vsc_mock.steps[vsc_mock.step_count - 1u] == own);
        /* No view point 1: the others are latched all the same. */
        const uint64_t id = view_ids[0], pre = vsc_pre;
        view_ids[0] = id + 1u;
        vsc_before_refresh(301);
        view_ids[0] = id;
        assert(vsc_pre == pre && test_vsc_ride.latches == 2 && test_vsc_ride.points == 3);
        /* The world goes, and the view points with it: nothing is asked of the highway they were on. */
        const LONG gone = InterlockedExchange(&rc_gone, 1);
        view_ids[0] = id + 1u;
        vsc_before_refresh(301);
        view_ids[0] = id;
        InterlockedExchange(&rc_gone, gone);
        assert(test_vsc_ride.latches == 2);
        /* Player 1 flies off on it, and ship 1 stays. */
        test_vsc_place(0, 4);
        vsc_before_refresh(302);
        assert(vsc_pre == pre + 1 && vsc_a.sector == test_vsc_sectors[0] &&
               test_vsc_anchor_zone(scene_a) == test_vsc_zones[0]);
        /* Nobody flies there any more: not stepped, and X4's own answer does not count. */
        test_vsc_ride.scene = NULL;
        vsc_mock.step_count = 0;
        vsc_step(scene_a, 16.0);
        assert(vsc_mock.step_count == vsc_extra_count() + 1u && !vsc_highway_scene(highway));
        /* Any other highway, and all of them without the rule: X4's own. */
        test_vsc_ride.highway = NULL;
        vsc_a.sector = NULL;
        assert(vsc_highway_scene(highway) == scene_a);
        memset(&test_vsc_ride, 0, sizeof(test_vsc_ride));
        memcpy(X4P(VSC_SCENE_A), &saved_a, 8);
        vsc_mock.native_answer = NULL;
        InterlockedExchange(&vsc_active, 0);
        vsc_armed = 0;
    }
#endif
    vsc_anchor_latch = saved_latch;
    vsc_anchor_camera = vsc_anchor_home = vsc_table_camera = vsc_table_camera_tick = 0;
    vsc_ctor_native = NULL;
    vsc_anchor_native = NULL;
    vsc_step_native = NULL;
    vsc_zone_native = NULL;
    vsc_highway_native = NULL;
    rid_allocate_native = NULL;
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset((void *)vsc_extra, 0, sizeof(vsc_extra));
    vsc_created = vsc_armed = vsc_installed = 0;
    vsc_active = 0;
    rc_failures = 0;
    vsc_steps = vsc_moves = vsc_rebases = vsc_assigns = vsc_releases = vsc_early = vsc_blocked_ticks =
            vsc_follows = vsc_pre = 0;
    vsc_blocked_now = 0;
    vsc_view_forget();
    memset(&vsc_a, 0, sizeof(vsc_a));
    vsc_pins = vsc_unpins = vsc_lazy = vsc_keeps = vsc_anchor_skips = 0;
    vsc_pins_latch = vsc_pins_ask = vsc_anchor_ask = 0;
    vsc_fpc_moved = vsc_fpc_inner = vsc_fpc_none = 0;
    memcpy(view_points, saved_points, sizeof(saved_points));
    memcpy(view_ids, saved_ids, sizeof(saved_ids));
    view_count = saved_count;
    rc_view_sector58 = saved_home;
    memcpy(X4P(VSC_SCENE_B), &saved_b, 8);
    assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", NULL));
    vsc_spare_on = 1;
    printf("view scenes table/anchors/slot 943/steps/create/stop tests PASS\n");
}
/* The code the group calls and answers for, as read from the build: B's constructor call, the step, the vtable entries. */
static void test_view_scenes_native_image(unsigned char *mapped) {
    assert(*(uint64_t *)(X4B(mapped, VSC_ZONE_SLOT)) == 0x140000000ULL + x4_rva(VSC_ZONE) &&
           *(uint64_t *)(X4B(mapped, VSC_HIGHWAY_SLOT)) == 0x140000000ULL + x4_rva(VSC_HIGHWAY));
    /* 0x83f91e: mov dword [rsp+0x28], 0x10000; mov dword [rsp+0x20], 0x10000; mov r9d, 0x10000; lea rdx, name; mov rcx, rax; call 0xba090. */
    assert(!memcmp(X4B(mapped, 0x83f901),
                   "\xc7\x44\x24\x28\x00\x00\x01\x00\xc7\x44\x24\x20\x00\x00\x01\x00\x41\xb9\x00\x00\x01\x00",
                   22));
    assert(X4B(mapped, 0x83f91e)[0] == 0xe8 &&
           X4REL(0x83f923u, *(int32_t *)(X4B(mapped, 0x83f91f))) == VSC_CTOR);
    /* "Cutscene", its size and capacity in the std::string the call gets. */
    assert(*(uint64_t *)(X4B(mapped, 0x83f8eb)) == 0x656e656373747543ULL &&
           *(uint32_t *)(X4B(mapped, 0x83f8dd)) == 15u && *(uint32_t *)(X4B(mapped, 0x83f8e5)) == 8u);
    /* A's and B's steps in UniverseFrameUpdate, both through 0xba600; B is the second. */
    assert(X4B(mapped, 0x9fe459)[0] == 0xe8 &&
           X4REL(0x9fe45eu, *(int32_t *)(X4B(mapped, 0x9fe45a))) == VSC_STEP &&
           X4B(mapped, 0x9fe48b)[0] == 0xe8 &&
           X4REL(0x9fe490u, *(int32_t *)(X4B(mapped, 0x9fe48c))) == VSC_STEP);
    assert(X4REL(0x9fe465u, *(int32_t *)(X4B(mapped, 0x9fe461))) == VSC_SCENE_B);
    /* The anchor call site: 0x97dff0 hands 0xbd410 the scene, a pointer to the zone and the rebase flag. */
    assert(X4B(mapped, 0x97e4f9)[0] == 0xe8 &&
           X4REL(0x97e4feu, *(int32_t *)(X4B(mapped, 0x97e4fa))) == VSC_ANCHOR);
    puts("view scenes constructor call, steps, vtable entries and anchor call verified");
}
