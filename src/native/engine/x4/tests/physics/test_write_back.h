/* The write-back's order (x4/physics/write_back.h) on X4's image: X4's own list of a scene's bodies, asked
 * for through the walk's own call. The same three rocks have other slots on two PCs, as behind a late join:
 * two rocks touched, the third flies on. X4's list puts one rock's second body before the pushed one on the
 * first PC and behind it on the other; with ours the pushed ones lead on both, in the same order. */

#define TEST_WB_BODIES 8u
typedef struct {
    _Alignas(16) unsigned char body[0xa0], record[0x80], owner[0x10];
    _Alignas(16) float motion[8];
} test_wb_body;
typedef struct {
    test_wb_body bodies[TEST_WB_BODIES];
    void *slots[TEST_WB_BODIES];
    unsigned char system[0x6a0];
    uint32_t ids[TEST_WB_BODIES];
} test_wb_scene;

/* speed: along y, beside the one the record has noted; second: the body that only follows. */
static void test_wb_make(test_wb_scene *s, unsigned slot, uint64_t runtime, int dynamic, int second,
                         float speed) {
    test_wb_body *b = &s->bodies[slot];
    const void *const record = b->record, *const owner = b->owner, *const motion = b->motion;
    const uint32_t id = slot | 0x03000000u;
    memcpy(b->body + X4_OFF_JOLT_BODY_ID, &id, 4);
    memcpy(b->body + X4_OFF_JOLT_BODY_USER_DATA, &record, 8);
    if (dynamic) {
        memcpy(b->body + X4_OFF_JOLT_BODY_MOTION_PROPERTIES, &motion, 8);
    }
    b->motion[1] = speed;
    memcpy(b->record + X4_OFF_PHYSICS_BODY_RECORD_OWNER, &owner, 8);
    b->record[X4_OFF_PHYSICS_BODY_RECORD_DYNAMIC] = (unsigned char)dynamic;
    b->record[X4_OFF_PHYSICS_BODY_RECORD_NO_FEEDBACK] = (unsigned char)second;
    memcpy(b->owner + X4_OFF_COMPONENT_RUNTIME_ID, &runtime, 8);
    s->slots[slot] = b->body;
}
static void test_wb_scene_make(test_wb_scene *s) {
    const uint64_t slots = TEST_WB_BODIES;
    const uint32_t bodies = TEST_WB_BODIES;
    const void *const list = s->slots, *const ids = s->ids;
    memset(s, 0, sizeof(*s));
    for (unsigned i = 0; i < TEST_WB_BODIES; i++) {
        s->slots[i] = (void *)(uintptr_t)1; /* a free slot */
    }
    memcpy(s->system + X4_OFF_PHYSICS_SYSTEM_SLOT_COUNT, &slots, 8);
    memcpy(s->system + X4_OFF_PHYSICS_SYSTEM_BODIES, &list, 8);
    memcpy(s->system + X4_OFF_PHYSICS_SYSTEM_BODY_COUNT, &bodies, 4);
    memcpy(s->system + X4_OFF_PHYSICS_SYSTEM_ACTIVE_BODIES + 8u, &slots, 8);
    memcpy(s->system + X4_OFF_PHYSICS_SYSTEM_STEP_LIST, &ids, 8);
}
/* The walk's call as X4 makes it: the slots in the list's order, as digits. */
static const char *test_wb_walk(test_wb_scene *s) {
    static char out[TEST_WB_BODIES + 1u];
    const unsigned char *call = X4P(X4_RVA_PHYSICS_SCENE_STEP_WRITE_BACK_BODIES_CALL);
    unsigned char *list = s->system + X4_OFF_PHYSICS_SYSTEM_ACTIVE_BODIES;
    uint64_t count = 0;
    int32_t rel;
    memcpy(&rel, call + 1, 4);
    assert(call[0] == 0xe8);
    ((void (*)(void *, void *))(uintptr_t)(call + 5 + rel))(s->system, list);
    memcpy(&count, list, 8);
    assert(count <= TEST_WB_BODIES);
    for (uint64_t i = 0; i < count; i++) {
        assert(s->ids[i] >> 24 == 3);
        out[i] = (char)('0' + (s->ids[i] & 0xffffffu));
    }
    out[count] = 0;
    return out;
}
/* Two pushed bodies nobody has a name for go by their places; at one place they are counted. */
static void test_wb_nameless(test_wb_scene *host, test_wb_scene *guest) {
    const float here[3] = {1, 2, 3}, there[3] = {1, 2, 4};
    const LONG64 same = wback_self()->same;
    test_wb_scene_make(host);
    test_wb_make(host, 1, 0x7a05, 1, 0, 9);
    test_wb_make(host, 4, 0x7a06, 1, 0, 9);
    memcpy(host->bodies[1].body, there, 12);
    memcpy(host->bodies[4].body, here, 12);
    test_wb_scene_make(guest);
    test_wb_make(guest, 2, 0x7a06, 1, 0, 9);
    test_wb_make(guest, 3, 0x7a05, 1, 0, 9);
    memcpy(guest->bodies[2].body, here, 12);
    memcpy(guest->bodies[3].body, there, 12);
    assert(!strcmp(test_wb_walk(host), "41") && !strcmp(test_wb_walk(guest), "23"));
    assert(wback_self()->same == same);
    memcpy(guest->bodies[3].body, here, 12);
    assert(!strcmp(test_wb_walk(guest), "23") && wback_self()->same == same + 1);
}
static void test_wb_order(void) {
    static test_wb_scene host, guest;
    const uint32_t active = stats.active;
    char row[200];
    test_wb_scene_make(&host);
    test_wb_make(&host, 0, 0x7a01, 1, 1, 5); /* rock 1's second body stands first */
    test_wb_make(&host, 1, 0x7a01, 1, 0, 5); /* pushed */
    test_wb_make(&host, 2, 0x7a03, 1, 0, 0.00005f); /* rock 3 flies on */
    test_wb_make(&host, 4, 0x7a02, 1, 0, -0.5f); /* rock 2, pushed */
    test_wb_make(&host, 5, 0x7a02, 1, 1, 0);
    test_wb_make(&host, 6, 0x7a04, 0, 0, 0); /* a wall */
    test_wb_make(&host, 7, 0x7a05, 1, 0, 9); /* pushed, and nobody knows its name */
    test_wb_scene_make(&guest);
    test_wb_make(&guest, 0, 0x7a05, 1, 0, 9);
    test_wb_make(&guest, 1, 0x7a01, 1, 0, 5);
    test_wb_make(&guest, 2, 0x7a01, 1, 1, 5);
    test_wb_make(&guest, 3, 0x7a02, 1, 0, -0.5f);
    test_wb_make(&guest, 4, 0x7a02, 1, 1, 0);
    test_wb_make(&guest, 5, 0x7a03, 1, 0, 0.00005f);
    assert(!strcmp(test_wb_walk(&host), "0124567") && !strcmp(test_wb_walk(&guest), "012345"));
    assert(wback_arm() && wback_arm());
    stats.active = 0; /* a load's frames: X4's own order */
    assert(!strcmp(test_wb_walk(&host), "0124567"));
    stats.active = 1;
    /* rocks 2 and 1 by name, the nameless one, rock 3; then the rest */
    assert(!strcmp(test_wb_walk(&host), "4172056"));
    assert(!strcmp(test_wb_walk(&guest), "310524"));
    assert(!strcmp(test_wb_walk(&host), "4172056"));
    wback_self()->busy = 1;
    assert(!strcmp(test_wb_walk(&host), "0124567"));
    wback_self()->busy = 0;
    test_wb_scene_make(&host);
    assert(!strcmp(test_wb_walk(&host), ""));
    assert(wback_status(row, sizeof(row)) &&
           !strcmp(row, "in=1 walks=3 pushed=9 same=0 passed=1 over=0 why=-") && !wback_status(row, 8));
    test_wb_nameless(&host, &guest);
    assert(wback_restore() && !wback_self()->site.installed && wback_restore());
    assert(!strcmp(test_wb_walk(&host), "14")); /* X4's own order again */
    stats.active = active;
}
/* One changed byte in X4's list, in the walk or in the write-back of a body: refused. */
static void test_wb_refused(void) {
    const unsigned places[] = {X4_RVA_PHYSICS_SYSTEM_GET_BODIES, X4_RVA_PHYSICS_SCENE_STEP_WRITE_BACK_WALK,
                               X4_RVA_PHYSICS_BODY_RECORD_WRITE_BACK};
    for (unsigned i = 0; i < sizeof(places) / sizeof(places[0]); i++) {
        X4P(places[i])[9] ^= 1;
        assert(!wback_arm() && !strcmp(wback_self()->why, "pins"));
        X4P(places[i])[9] ^= 1;
    }
}
static void test_write_back_native_image(const char *path) {
    static const unsigned char free[3] = {0x31, 0xc0, 0xc3}; /* return 0: X4's lock, taken and given back */
    unsigned char *const prior = image, *const prior_base = pnat_base;
    world_identity_entry *const names = world_identities;
    const LONG64 names_count = world_identity_count;
    const LONG names_sealed = world_identity_sealed;
    image = NULL;
    assert(!wback_arm() && !strcmp(wback_self()->why, "no_image"));
    image = test_pmath_map(path);
    pnat_base = image; /* pslot_alloc_page uses the pilot's image for the write-back call. */
    test_wb_refused();
    memcpy(X4P(0x1746d44), free, sizeof(free));
    memcpy(X4P(0x1746d4c), free, sizeof(free));
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x7a01, 0x900) && world_identity_record(0x7a02, 0x800) &&
           world_identity_record(0x7a03, 0x700));
    test_wb_order();
    assert(VirtualFree(world_identities, 0, MEM_RELEASE));
    world_identities = names;
    world_identity_count = names_count;
    world_identity_sealed = names_sealed;
    assert(VirtualFree(wback_self()->page, 0, MEM_RELEASE));
    assert(VirtualFree(wback_self()->last, 0, MEM_RELEASE));
    wback_self()->page = NULL;
    wback_self()->last = NULL;
    pnat_base = prior_base;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("write-back on X4's image: the pushed bodies lead, alike on two PCs with other slots");
}
