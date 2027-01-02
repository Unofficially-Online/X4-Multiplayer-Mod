/* native_gate_motion_digest (diagnostics/motion_digest.h): a synthetic world of a galaxy, one
 * cluster, two sectors, three zones, ships with NavigationControllers and slot ships, read through
 * the module's own walk. Two "clients" are the same world with other values or another container
 * order: one ship one step ahead differs at that step; equal states are equal whatever the order X4's
 * containers hold them in; the zones of slots 1, 2, 3 and 8 are hashed every step, other zones in
 * their slice; a fresh module (a hot joiner's first step) gives the session's value; the ring's rows
 * name the ship. */
#define TMD_OBJECTS 24u
#define TMD_SHIP_M 0x2b82440u
enum {
    TMD_GALAXY,
    TMD_CLUSTER,
    TMD_S1,
    TMD_S2,
    TMD_Z1,
    TMD_Z2,
    TMD_Z3,
    TMD_A,
    TMD_B,
    TMD_D,
    TMD_E,
    TMD_P1,
    TMD_P2,
    TMD_BAY,
    TMD_STATION,
    TMD_P3,
    TMD_P8,
    TMD_COUNT
};
static __declspec(align(16)) unsigned char tmd_object[TMD_OBJECTS][0x300];
static __declspec(align(16)) unsigned char tmd_ctrl[TMD_OBJECTS][0x100], tmd_slots[TMD_OBJECTS][2 * 0x1a0];
static __declspec(align(16)) unsigned char tmd_container[TMD_OBJECTS][2][0x30];
static uint64_t tmd_block[TMD_OBJECTS][2][3][4]; /* per container up to three blocks {begin, end, -, -} */
static uint64_t tmd_vector[TMD_OBJECTS][2][3][TMD_OBJECTS];
static unsigned tmd_parent_of[TMD_OBJECTS];
static unsigned char *tmd_find(uint64_t runtime) {
    for (unsigned i = 0; i < TMD_COUNT; i++) {
        if (runtime == 0x7000u + i) {
            return tmd_object[i];
        }
    }
    return NULL;
}
static uint64_t tmd_key(uint64_t runtime) {
    return runtime ? runtime + 0x100000u : 0;
}
static void tmd_set_type(unsigned i, uint32_t type) {
    void *vt = X4P(type);
    memcpy(tmd_object[i], &vt, 8);
}
/* The children of every object as its parent links say, in id order (order 0) or reversed and split
 * over both containers and three blocks (order 1). */
static void tmd_link(int order) {
    memset(tmd_container, 0, sizeof(tmd_container));
    memset(tmd_block, 0, sizeof(tmd_block));
    memset(tmd_vector, 0, sizeof(tmd_vector));
    for (unsigned p = 0; p < TMD_COUNT; p++) {
        unsigned kids[TMD_OBJECTS], n = 0;
        for (unsigned c = 0; c < TMD_COUNT; c++) {
            if (c != p && tmd_parent_of[c] == p && c != TMD_GALAXY) {
                kids[n++] = c;
            }
        }
        if (!n) {
            memset(tmd_object[p] + 0xa0, 0, 16);
            continue;
        }
        if (order) {
            for (unsigned i = 0; i < n / 2; i++) {
                unsigned t = kids[i];
                kids[i] = kids[n - 1 - i];
                kids[n - 1 - i] = t;
            }
        }
        unsigned used[2][3] = {{0}};
        for (unsigned i = 0; i < n; i++) {
            const unsigned slot = order ? (i % 2) : 1u,
                           block = order ? (i % 3) : 0u; /* order 0: everything in +0xa8's first block */
            tmd_vector[p][slot][block][used[slot][block]++] = (uint64_t)(uintptr_t)tmd_object[kids[i]];
            if (order && i == 0) {
                tmd_vector[p][slot][block][used[slot][block]++] = 0; /* an empty entry, skipped */
            }
        }
        for (unsigned slot = 0; slot < 2; slot++) {
            unsigned nblocks = 0, total = 0;
            for (unsigned b = 0; b < 3; b++) {
                tmd_block[p][slot][b][0] = (uint64_t)(uintptr_t)tmd_vector[p][slot][b];
                tmd_block[p][slot][b][1] = (uint64_t)(uintptr_t)(tmd_vector[p][slot][b] + used[slot][b]);
                if (used[slot][b]) {
                    nblocks = b + 1;
                }
                total += used[slot][b];
            }
            void *container = total ? tmd_container[p][slot] : NULL;
            memcpy(tmd_object[p] + (slot ? 0xa8 : 0xa0), &container, 8);
            if (!total) {
                continue;
            }
            uint64_t first = (uint64_t)(uintptr_t)tmd_block[p][slot][0],
                     last = first + 0x20u * (nblocks ? nblocks : 1u);
            memcpy(tmd_container[p][slot] + 8, &first, 8);
            memcpy(tmd_container[p][slot] + 0x10, &last, 8);
            memcpy(tmd_container[p][slot] + 0x20, &total, 4);
        }
    }
}
static void tmd_pos(unsigned ship, float x, float y, float z, float vx) {
    float v[4] = {x, y, z, 123.0f}; /* the fourth lane is not state: never hashed */
    memcpy(tmd_slots[ship] + 0x1a0, v, 16);
    float vel[4] = {vx, 0, 0, 0};
    memcpy(tmd_slots[ship] + 0x1a0 + 0x40, vel, 16);
}
static void tmd_world(int order) {
    memset(tmd_object, 0, sizeof(tmd_object));
    memset(tmd_ctrl, 0, sizeof(tmd_ctrl));
    memset(tmd_slots, 0, sizeof(tmd_slots));
    const uint32_t types[TMD_COUNT] = {0x2b00010u, MDG_CLUSTER, MDG_SECTOR, MDG_SECTOR, MDG_ZONE,
                                       MDG_ZONE,   MDG_ZONE,    TMD_SHIP_M, 0x2b7feb8u, 0x2b9bff8u,
                                       0x2b7d738u, TMD_SHIP_M,  TMD_SHIP_M, MDG_BAY,    MDG_STATION,
                                       TMD_SHIP_M, TMD_SHIP_M};
    const unsigned parents[TMD_COUNT] = {TMD_GALAXY, TMD_GALAXY,  TMD_CLUSTER, TMD_CLUSTER, TMD_S1, TMD_S2,
                                         TMD_S1,     TMD_Z1,      TMD_Z1,      TMD_Z2,      TMD_Z3, TMD_Z1,
                                         TMD_BAY,    TMD_STATION, TMD_Z2,      TMD_Z3,      TMD_Z2};
    for (unsigned i = 0; i < TMD_COUNT; i++) {
        tmd_set_type(i, types[i]);
        uint64_t id = 0x7000u + i;
        memcpy(tmd_object[i] + 8, &id, 8);
        tmd_parent_of[i] = parents[i];
        void *parent = i == TMD_GALAXY ? NULL : tmd_object[parents[i]];
        memcpy(tmd_object[i] + 0x70, &parent, 8);
        if (mdg_is_ship(types[i])) {
            void *c = tmd_ctrl[i], *vt = X4P(MDG_NAV_VTABLE), *slots = tmd_slots[i];
            memcpy(tmd_object[i] + 0x200, &c, 8);
            memcpy(tmd_ctrl[i], &vt, 8);
            memcpy(tmd_ctrl[i] + 0x30, &slots, 8);
            tmd_pos(i, (float)i, 2.0f * i, -1.0f, 0.5f);
            memset(tmd_slots[i], 0x5a, 0x60); /* the other bank (the parity is per process): never hashed */
        }
    }
    tmd_link(order);
    uint32_t bank = 1;
    memcpy(X4P(MDG_BANK_INDEX), &bank, 4);
}
static void tmd_reset(void) {
    mdg.entries_tick = 0;
    mdg.nentries = 0;
    mdg.calls = 0;
    mdg.max_us = 0;
    mdg.sum_us = 0;
    mdg.ring_written = 0;
    memset(mdg.steps, 0, sizeof(mdg.steps));
}
static void tmd_slots_only(const unsigned *slots, const unsigned *ships, unsigned n) {
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_slots[i].runtime = 0;
    }
    for (unsigned i = 0; i < n; i++) {
        pilot_slots[slots[i] - 1].runtime = 0x7000u + ships[i];
    }
    pilot_slot_count = 8;
}
static void tmd_part(uint64_t tick, char out[96]) {
    assert(mdg_frame(tick, out, 96) > 0);
}
/* The ring's row hash of a ship at a step (0: none). */
static uint64_t tmd_row_hash(uint64_t tick, uint64_t key) {
    const mdg_step *s = &mdg.steps[tick % MDG_RING_STEPS];
    if (s->tick != tick) {
        return 0;
    }
    for (uint32_t j = 0; j < s->count; j++) {
        const mdg_row *r = &mdg.ring[(s->first + j) % MDG_RING_ROWS];
        if (r->key == key) {
            return r->hash;
        }
    }
    return 0;
}
/* A bay's platform for the docked rows: its animations -> IK -> one chain of two joints (0x680 bytes
 * each). */
static __declspec(align(16)) unsigned char tmd_anim[0x60], tmd_ik[0x30], tmd_chain[0x18],
        tmd_joints[2 * MDG_PLATFORM_JOINT];
static void tmd_platform(float value) {
    memset(tmd_anim, 0, sizeof(tmd_anim));
    memset(tmd_ik, 0, sizeof(tmd_ik));
    memset(tmd_chain, 0, sizeof(tmd_chain));
    memset(tmd_joints, 0x33, sizeof(tmd_joints)); /* the joints' other bytes are not the platform's state */
    void *anim = tmd_anim, *ik = tmd_ik;
    memcpy(tmd_object[TMD_BAY] + MDG_PLATFORM, &anim, 8);
    memcpy(tmd_anim + MDG_PLATFORM_IK, &ik, 8);
    uint64_t chains[2] = {(uint64_t)(uintptr_t)tmd_chain, (uint64_t)(uintptr_t)(tmd_chain + 0x18)};
    memcpy(tmd_ik + 0x10, chains, 16);
    uint64_t joints[2] = {(uint64_t)(uintptr_t)tmd_joints,
                          (uint64_t)(uintptr_t)(tmd_joints + sizeof(tmd_joints))};
    memcpy(tmd_chain, joints, 16);
    for (unsigned j = 0; j < 2; j++) {
        float angle = 0.5f * j, v = value * (j + 1);
        memcpy(tmd_joints + j * MDG_PLATFORM_JOINT + 0x08, &angle, 4);
        memcpy(tmd_joints + j * MDG_PLATFORM_JOINT + 0x18, &v, 4);
    }
}
static uint32_t tmd_row_flags(uint64_t tick, uint64_t key, uint64_t *space) {
    const mdg_step *s = &mdg.steps[tick % MDG_RING_STEPS];
    for (uint32_t j = 0; s->tick == tick && j < s->count; j++) {
        const mdg_row *r = &mdg.ring[(s->first + j) % MDG_RING_ROWS];
        if (r->key == key) {
            *space = r->space;
            return r->flags;
        }
    }
    return 0;
}

static void tmd_test_far_platform(void) {
    char a[96], b[96];
    /* a station in a zone without players: not walked (its slice reads the zone's own children only) */
    const unsigned one[1] = {1}, p1[1] = {TMD_P1};
    tmd_slots_only(one, p1, 1);
    tmd_reset();
    tmd_world(0);
    tmd_platform(1.0f);
    tmd_part(70, a);
    assert(mdg.last_docked == 0);
    tmd_reset();
    tmd_world(0);
    tmd_platform(0.5f);
    tmd_part(70, b);
    assert(!strcmp(a, b));
    memset(tmd_object[TMD_BAY] + MDG_PLATFORM, 0, 8);
}

/* Docked ships (a job ship's undock flight from a build module's bay, a child of the bay): a ship in
 * a bay of a station of a near space is a row (space = the bay), its motion and its bay's platform
 * are state, the containers' order is not. */
static void test_motion_digest_docked(const unsigned *slots, const unsigned *ships) {
    char a[96], b[96], text[16384];
    uint64_t space = 0;
    tmd_slots_only(slots, ships, 2);
    tmd_reset();
    tmd_world(0);
    tmd_platform(1.0f);
    tmd_part(70, a);
    assert(mdg.last_docked == 1 && (tmd_row_flags(70, 0x10700cu, &space) &
                                    (MDG_FLAG_DOCKED | MDG_FLAG_NEAR)) == (MDG_FLAG_DOCKED | MDG_FLAG_NEAR));
    assert(space == 0x10700du); /* P2's row names its bay */
    tmd_reset();
    tmd_world(1);
    tmd_platform(1.0f);
    tmd_part(70, b);
    assert(!strcmp(a, b)); /* order-free */
    /* the docked ship moves (its undock path): seen at once */
    tmd_reset();
    tmd_world(0);
    tmd_platform(1.0f);
    tmd_pos(TMD_P2, 4.0f, 0, 0, 0);
    tmd_part(70, b);
    assert(strcmp(a, b));
    /* its bay's platform moves: seen at once; the joints' other bytes are not state */
    tmd_reset();
    tmd_world(0);
    tmd_platform(0.75f);
    tmd_part(70, b);
    assert(strcmp(a, b));
    tmd_reset();
    tmd_world(0);
    tmd_platform(1.0f);
    tmd_joints[0x40] = 0x77;
    tmd_part(70, b);
    assert(!strcmp(a, b));
    /* no IK: a platform of its own kind, equal on both */
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    tmd_reset();
    tmd_world(1);
    tmd_part(70, b);
    assert(!strcmp(a, b));
    /* the raw line carries the platform hash */
    tmd_reset();
    tmd_world(0);
    tmd_platform(1.0f);
    tmd_part(70, a);
    assert(mdg_rows_text(70, 70, 70, 70, 70, 70, text, sizeof(text)) > 0 &&
           strstr(text, "MOTION_SHIP tick=70 key=000000000010700c space=000000000010700d ") &&
           strstr(text, " aux="));
    tmd_test_far_platform();
}
/* X4MP_V3_PROBE part 8: the old way (0), both (1) and the new one (2) give the same text and rows, with a ship in the
 * bay and without one; the new way reads no empty bay's platform. */
static int tmd_bays_way;
static int tmd_bay_way(void) {
    return tmd_bays_way;
}
static void tmd_test_late_bays(const unsigned *slots, const unsigned *ships) {
    int (*prior)(void) = mdg_bay_way;
    char want[2][96] = {{0}}, part[96], rows[2][8192] = {{0}}, text[8192];
    tmd_slots_only(slots, ships, 2);
    mdg_bay_way = tmd_bay_way;
    for (tmd_bays_way = 0; tmd_bays_way < 3; tmd_bays_way++) {
        for (unsigned empty = 0; empty < 2; empty++) {
            tmd_reset();
            tmd_world(1);
            tmd_platform(1.0f);
            if (empty) { /* P2 flies in zone 2 */
                void *zone = tmd_object[TMD_Z2];
                memcpy(tmd_object[TMD_P2] + 0x70, &zone, 8);
                tmd_parent_of[TMD_P2] = TMD_Z2;
                tmd_link(1);
            }
            const uint64_t bays = mdg.bays, read = mdg.bays_read;
            tmd_part(70, part);
            assert(mdg_rows_text(70, 70, 70, 70, 70, 70, text, sizeof(text)) > 0);
            assert(mdg.last_docked == !empty && mdg.bays == bays + 1);
            assert(mdg.bays_read - read == (empty ? tmd_bays_way != 2 : tmd_bays_way == 1 ? 2u : 1u));
            if (!tmd_bays_way) {
                strcpy(want[empty], part);
                strcpy(rows[empty], text);
            }
            assert(!strcmp(want[empty], part) && !strcmp(rows[empty], text));
        }
        assert(strcmp(want[0], want[1]));
    }
    mdg_bay_way = prior;
    memset(tmd_object[TMD_BAY] + MDG_PLATFORM, 0, 8);
}
/* X4MP_V3_PROBE part 16: whoever walks which of the step's spaces, and whoever is last, the part, the ring's
 * rows and the counts are those of one thread. Step 64 reads the slice's first entry, 70 none. */
static int tmd_pieces_way(void) {
    return 1;
}
typedef struct {
    char part[96], rows[16384];
    unsigned near_rows, slice, spaces, children, docked;
    uint64_t bays;
} tmd_piece_result;
static void tmd_piece_world(void) {
    tmd_reset();
    tmd_world(1);
    tmd_platform(1.0f);
}
static void tmd_piece_take(uint64_t tick, uint64_t bays, tmd_piece_result *r) {
    assert(mdg_rows_text(tick, tick, tick, tick, tick, tick, r->rows, sizeof(r->rows)) > 0);
    r->near_rows = mdg.last_near;
    r->slice = mdg.last_slice;
    r->spaces = mdg.last_spaces;
    r->children = mdg.last_children;
    r->docked = mdg.last_docked;
    r->bays = mdg.bays - bays;
}
static void tmd_piece_same(const tmd_piece_result *a, const tmd_piece_result *b) {
    assert(!strcmp(a->part, b->part) && !strcmp(a->rows, b->rows));
    assert(a->near_rows == b->near_rows && a->slice == b->slice && a->spaces == b->spaces);
    assert(a->children == b->children && a->docked == b->docked && a->bays == b->bays);
}
static DWORD WINAPI tmd_piece_thread(void *walk) {
    mdg_pieces_run((unsigned)(uintptr_t)walk);
    return 0;
}
static void tmd_test_pieces(const unsigned *slots, const unsigned *ships) {
    int (*prior)(void) = mdg_pieces_way;
    const int armed = mdg.armed;
    const unsigned beside = mdg_beside;
    static tmd_piece_result want, got;
    tmd_slots_only(slots, ships, 2);
    mdg_pieces_way = tmd_pieces_way;
    mdg.armed = 1;
    for (uint64_t tick = 64; tick <= 70; tick += 6) {
        tmd_piece_world();
        uint64_t bays = mdg.bays;
        tmd_part(tick, want.part);
        tmd_piece_take(tick, bays, &want);
        assert(want.near_rows == 6 && want.docked == 1 && want.bays == 1 &&
               (want.slice != 0) == (tick == 64));
        mdg_beside = 2;
        /* shared among three walks in nine ways, the last piece first */
        for (unsigned turn = 0; turn < 9; turn++) {
            tmd_piece_world();
            bays = mdg.bays;
            assert(mdg_pieces_make(tick) && mdg.ntasks == (tick == 64 ? 3u : 2u));
            for (unsigned i = mdg.ntasks; i-- > 0;) {
                mdg_task_run(&mdg.walks[(turn / (i ? 3 : 1) + i) % MDG_WALKS], &mdg.tasks[i]);
            }
            assert(mdg_finish(tick, got.part, sizeof(got.part)) > 0);
            tmd_piece_take(tick, bays, &got);
            tmd_piece_same(&want, &got);
        }
        /* three threads at once */
        for (unsigned turn = 0; turn < 100; turn++) {
            tmd_piece_world();
            bays = mdg.bays;
            mdg_lane.tick = tick;
            mdg_lane.n = 0;
            assert(mdg_pieces_make(tick));
            HANDLE two[2];
            for (unsigned i = 0; i < 2; i++) {
                two[i] = CreateThread(NULL, 0, tmd_piece_thread, (void *)(uintptr_t)i, 0, NULL);
                assert(two[i]);
            }
            mdg_pieces_run(2);
            for (unsigned i = 0; i < 2; i++) {
                assert(WaitForSingleObject(two[i], INFINITE) == WAIT_OBJECT_0 && CloseHandle(two[i]));
            }
            mdg_lane.tick = 0;
            assert(mdg_lane.n > 0 && !mdg_lane.left);
            strcpy(got.part, mdg_lane.text);
            tmd_piece_take(tick, bays, &got);
            tmd_piece_same(&want, &got);
        }
        /* and through the lane's own door; the Rust lanes have no leave in a test: made at its place */
        tmd_piece_world();
        bays = mdg.bays;
        (void)mdg_lane_start(tick);
        assert(mdg_lane_frame(tick, got.part, sizeof(got.part)) > 0 && !mdg_lane.tick);
        tmd_piece_take(tick, bays, &got);
        tmd_piece_same(&want, &got);
        mdg_beside = beside;
    }
    mdg_pieces_way = prior;
    mdg_lane.pieces = 0;
    mdg.armed = armed;
    memset(tmd_object[TMD_BAY] + MDG_PLATFORM, 0, 8);
    printf("motion digest walked in pieces by three threads: the same part, rows and counts PASS\n");
}
/* Ship A hangs on a tug (determinism/flight/solver_init/tow_state.h); it flew in the step `flew`. */
static void tmd_towed(double flew, float heading, float spin) {
    unsigned char *c = tmd_ctrl[TMD_A];
    void *vt = X4P(MDG_TOW_VTABLE);
    memset(c, 0, sizeof(tmd_ctrl[TMD_A]));
    memcpy(c, &vt, 8);
    memcpy(c + 0x40, &heading, 4);
    memcpy(c + 0x60, &flew, 8);
    memcpy(c + 0x94, &spin, 4);
}
/* A towed ship's heading and spin are state in the steps it flies; what a tug below attention 7 leaves in
 * the controller is not, also when no other ship in tow has flown since. */
static void test_motion_digest_towed(const unsigned *slots, const unsigned *ships) {
    /* the step's time, flew at, heading, spin; seen: another digest than the first line's */
    static const struct {
        double time, flew;
        float heading, spin;
        int seen;
    } line[] = {{20.0, 20.0, 0.5f, 0.1f, 0},   {20.0, 20.0, 0.5f, 0.1f, 0}, {20.0, 20.0, 0.5013f, 0.1f, 1},
                {20.0, 20.0, 0.5f, 0.1f, 0},   {20.0, 20.0, 0.5f, 0.101f, 1}, {20.0, 19.0, 0.5f, 0.1f, 1},
                {20.0, 19.0, 0.7f, 0.9f, 1},   {23.0, 20.0, 0.5f, 0.1f, 1}, {23.0, 20.0, 0.7f, 0.9f, 1}};
    char first[96] = "", now[sizeof(line) / sizeof(*line)][96];
    const double step = 20.0;
    const LONG64 before = tow_step_time;
    double game;
    LONG64 bits;
    memcpy(&bits, &step, 8);
    memcpy(&game, X4P(GAME_RVA), 8);
    tow_step_time = bits;
    tow_read = tow_idle = 0;
    for (unsigned i = 0; i < sizeof(line) / sizeof(*line); i++) {
        tmd_slots_only(slots, ships, 2);
        tmd_reset();
        tmd_world(0);
        memcpy(X4P(GAME_RVA), &line[i].time, 8);
        tmd_towed(line[i].flew, line[i].heading, line[i].spin);
        tmd_part(70, now[i]);
        if (!i) {
            memcpy(first, now[i], sizeof(first));
        }
        assert((strcmp(first, now[i]) != 0) == line[i].seen);
    }
    assert(!strcmp(now[5], now[6])); /* not flown: a marker, whatever the controller holds */
    assert(!strcmp(now[5], now[7]) && !strcmp(now[5], now[8])); /* nor in this step, but it was the last to fly */
    assert(tow_read > 0 && tow_idle * 5 == tow_read * 2); /* five lines read, two passed over */
    tow_step_time = before;
    tow_read = tow_idle = 0;
    memcpy(X4P(GAME_RVA), &game, 8);
}
#ifdef X4_RUST_BRIDGE
/* THE HOLE (row 614): a ship with a tunnel's controller in front has the same row wherever it is. What stands behind says
 * where, in a tunnel and out of one, by the bank the step produced alone. */
static void test_motion_digest_behind(void) {
    static unsigned char ship[0x300], front[0x100], own[0x100], space[0x100], banks[2 * 0x1a0];
    const uintptr_t is[3] = {(uintptr_t)X4P(X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090),
                             (uintptr_t)X4P(MDG_NAV_VTABLE), (uintptr_t)X4P(X4_RVA_HIGHWAY_SCENE_VTABLE)};
    const unsigned char *const to[4] = {front, own, space, banks};
    uint32_t before, bank = 1;
    uint64_t hash[4] = {0};
    int is_bare = 0;
    mdg_row r[2];
    memcpy(front, &is[0], 8);
    memcpy(front + MDG_FRONT_OWN, &to[1], 8);
    memcpy(own, &is[1], 8);
    memcpy(own + 0x30, &to[3], 8);
    memcpy(space, &is[2], 8);
    memcpy(ship + 0x200, &to[0], 8);
    memcpy(ship + 0x70, &to[2], 8);
    memcpy(&before, X4P(MDG_BANK_INDEX), 4);
    memcpy(X4P(MDG_BANK_INDEX), &bank, 4);
    memset(r, 0, sizeof(r));
    r[0].key = r[1].key = 0x31;
    mdg_motion(ship, &r[0]);
    assert(r[0].ctl == X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090);
    assert(mdg_behind(ship, &r[0], &hash[0], &is_bare) && !is_bare);
    banks[0]++; /* the other bank */
    assert(mdg_behind(ship, &r[0], &hash[1], &is_bare) && hash[1] == hash[0]);
    banks[0x1a0]++; /* it is elsewhere */
    mdg_motion(ship, &r[1]);
    assert(mdg_row_hash(&r[1]) == mdg_row_hash(&r[0]));
    assert(mdg_behind(ship, &r[1], &hash[2], &is_bare) && hash[2] != hash[0]);
    memcpy(space, &is[1], 8); /* it hangs in something else */
    assert(mdg_behind(ship, &r[1], &hash[3], &is_bare) && is_bare && hash[3] == hash[2]);
    memcpy(front, &is[1], 8); /* and has none in front */
    memset(&r[1], 0, sizeof(r[1]));
    r[1].ctl = MDG_NAV_VTABLE;
    assert(!mdg_behind(ship, &r[1], &hash[3], &is_bare));
    memcpy(X4P(MDG_BANK_INDEX), &before, 4);
}
#endif
/* A ship nobody steers flies by a formula: the smallest bit of its start time, its place, its velocity and (the
 * accelerating kind) its acceleration is state; what lies behind the steady kind's spin is not the controller's. */
static void test_motion_digest_formula(const unsigned *slots, const unsigned *ships) {
    static const struct {
        uint32_t vtable;
        unsigned at; /* the changed float, 0: none */
        int seen;
    } line[] = {{MDG_STEADY_VTABLE, 0, 0},    {MDG_STEADY_VTABLE, 0, 0},    {MDG_STEADY_VTABLE, 0x58, 1},
                {MDG_STEADY_VTABLE, 0x60, 1}, {MDG_STEADY_VTABLE, 0x88, 1}, {MDG_STEADY_VTABLE, 0x94, 1},
                {MDG_STEADY_VTABLE, 0xa0, 0}, {MDG_ACCEL_VTABLE, 0, 0},     {MDG_ACCEL_VTABLE, 0xa8, 1},
                {MDG_ACCEL_VTABLE, 0xb0, 1},  {MDG_ACCEL_VTABLE, 0xc0, 0}};
    char first[96] = "", now[96];
    for (unsigned i = 0; i < sizeof(line) / sizeof(*line); i++) {
        unsigned char *c = tmd_ctrl[TMD_A];
        void *vt = X4P(line[i].vtable);
        const float tiny = 0.0000325f;
        tmd_slots_only(slots, ships, 2);
        tmd_reset();
        tmd_world(0);
        memset(c, 0, sizeof(tmd_ctrl[TMD_A]));
        memcpy(c, &vt, 8);
        if (line[i].at) {
            memcpy(c + line[i].at, &tiny, 4);
        }
        tmd_part(70, now);
        if (!i || line[i].vtable != line[i - 1].vtable) {
            memcpy(first, now, sizeof(first));
        }
        assert((strcmp(first, now) != 0) == line[i].seen);
    }
}
/* Exact order in the ring, including distinct payloads tied by (key,hash), and wrap in mid-block. */
static void tmd_index_rows(void) {
    static mdg_row input[MDG_SPACE_SHIPS], expected[MDG_SPACE_SHIPS];
    static const unsigned sizes[] = {0, 1, 2, 3, 31, 128, 389, MDG_SPACE_SHIPS};
    uint64_t random = 193;
    for (unsigned test = 0; test < sizeof(sizes) / sizeof(*sizes); test++) {
        const unsigned n = sizes[test];
        for (unsigned shape = 0; shape < 4; shape++) {
            const mdg_block block = {17, 0, MDG_STEP_ROWS - n, n, MDG_FLAG_NEAR, 0};
            for (unsigned i = 0; i < n; i++) {
                random = random * 6364136223846793005ULL + 1;
                input[i] = (mdg_row){.key = shape == 0   ? n - i
                                            : shape == 1 ? 0
                                                         : random % 37,
                                     .hash = random,
                                     .aux = i};
                if (shape == 3 && i > 0 && i % 3 == 1) {
                    input[i].key = input[i - 1].key;
                    input[i].hash = input[i - 1].hash;
                }
            }
            memcpy(expected, input, n * sizeof(*input));
            qsort(expected, n, sizeof(*expected), mdg_row_order);
            uint64_t hash = mdg_mix(mdg_mix(0x5350414345ULL, block.key), n);
            for (unsigned i = 0; i < n; i++) {
                hash = mdg_mix(hash, expected[i].hash);
            }
            for (unsigned mode = 0; mode < 3; mode++) {
                mdg.index = mode;
                memcpy(mdg.walks[0].rows + block.first, input, n * sizeof(*input));
                assert(mdg_order_block(&block) == hash);
                const uint64_t start = MDG_RING_ROWS - n / 2;
                mdg.ring_written = start;
                mdg_ring_block(&block);
                assert(mdg.ring_written == start + n);
                for (unsigned i = 0; i < n; i++) {
                    assert(!memcmp(&expected[i], &mdg.ring[(start + i) % MDG_RING_ROWS], sizeof(*expected)));
                }
            }
        }
    }
    assert(mdg.walks[0].index_ties && mdg.walks[0].index_rows && !mdg.walks[0].index_mismatch);
}
static void tmd_index_frames(void) {
    const unsigned prior = mdg.index;
    const int armed = mdg.armed;
    const uint64_t rows = mdg.index_rows, ties = mdg.index_ties, errors = mdg.index_mismatch;
    char value[64], part[96], want[96], text[16384], old[16384], status[768];
    const DWORD len = GetEnvironmentVariableA("X4MP_MOTION_INDEX", value, sizeof(value));
    assert(len < sizeof(value));
    for (unsigned mode = 0; mode < 3; mode++) {
        assert(SetEnvironmentVariableA("X4MP_MOTION_INDEX", mode == 1 ? "1" : mode == 2 ? "2" : "10"));
        tmd_reset();
        tmd_world(1);
        mdg.armed = 0;
        assert(mdg_arm() && mdg.index == mode);
        mdg.ring_written = MDG_RING_ROWS - 2;
        tmd_part(128, part);
        assert(mdg.last_near && mdg.last_slice &&
               mdg_rows_text(128, 128, 128, 128, 128, 128, text, sizeof(text)));
        assert(mdg_status(status, sizeof(status)) > 0);
        if (mode) {
            assert(!strcmp(part, want) && !strcmp(text, old));
            assert(strstr(status, "index_mismatch=0") && strstr(status, "index_rows=") &&
                   !strstr(status, "index_rows=0"));
        } else {
            assert(!strstr(status, "index="));
            strcpy(want, part);
            strcpy(old, text);
        }
    }
    assert(SetEnvironmentVariableA("X4MP_MOTION_INDEX", len ? value : NULL));
    tmd_index_rows();
    mdg.index = prior;
    mdg.armed = armed;
    mdg.index_rows = rows;
    mdg.index_ties = ties;
    mdg.index_mismatch = errors;
    tmd_reset();
    printf("motion digest indexed blocks, tied rows, ring wrap and byte-identical output PASS\n");
}

static void tmd_test_order(void) {
    char a[96], b[96];
    /* Equal states: equal, whatever the containers' order (two blocks, both containers, an empty
     * entry, reversed). */
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    tmd_reset();
    tmd_world(1);
    tmd_part(70, b);
    assert(!strcmp(a, b) && !strncmp(a, "MOTION_1:", 9));
    /* near rows: zone 1 holds A, B, P1; zone 2 holds D and P8, and P2 docked in the bay of its
     * station (a docked row) */
    assert(mdg.last_near == 6 && mdg.last_docked == 1 && mdg.nentries == 2 && !mdg.overflow &&
           mdg.galaxy_missing == 0);
    assert(mdg.us < 1000000u && mdg.calls == 1);
}

static void tmd_test_lag(void) {
    char a[96], b[96];
    /* One ship one step ahead: client 2's ship A is where client 1's is a step later. */
    tmd_reset();
    tmd_world(0);
    tmd_pos(TMD_A, 10.0f, 0, 0, 1.0f);
    tmd_part(70, a); /* client 1 at 70 */
    const uint64_t behind = tmd_row_hash(70, 0x107007u);
    tmd_reset();
    tmd_world(0);
    tmd_pos(TMD_A, 10.5f, 0, 0, 1.0f);
    tmd_part(71, a); /* client 1 at 71 */
    const uint64_t later = tmd_row_hash(71, 0x107007u);
    tmd_reset();
    tmd_world(1);
    tmd_pos(TMD_A, 10.5f, 0, 0, 1.0f);
    tmd_part(70, b); /* client 2 at 70: a step ahead */
    const uint64_t ahead = tmd_row_hash(70, 0x107007u);
    assert(behind && ahead && behind != ahead &&
           later == ahead); /* the row reaches client 2's state one step later */
    tmd_reset();
    tmd_world(0);
    tmd_pos(TMD_A, 10.0f, 0, 0, 1.0f);
    tmd_part(70, a);
    assert(strcmp(a, b)); /* the part differs at the first step */
}

static void tmd_test_report(void) {
    char b[96];
    {
        /* the ring's lines name A (client 2's ring) */
        char text[16384];
        const LONG64 saved_tlate = tp_late[1];
        tp_late[1] = 611; /* the traffic pass's late queues so far, per step */
        tmd_reset();
        tmd_world(1);
        tmd_pos(TMD_A, 10.5f, 0, 0, 1.0f);
        tmd_part(70, b);
        tp_late[1] = saved_tlate;
        size_t n = mdg_rows_text(70, 70, 70, 70, 70, 70, text, sizeof(text));
        assert(n > 0 && strstr(text, "MOTION_STEP tick=70 ") && strstr(text, "MOTION_HASHES tick=70 i=0 ") &&
               strstr(text, "MOTION_SHIP tick=70 key=0000000000107007 "));
        assert(strstr(text, " scope=all tlate=611\n"));
        /* outside the raw window: no MOTION_SHIP; outside the all window: the near rows only */
        n = mdg_rows_text(70, 70, 1, 2, 1, 2, text, sizeof(text));
        assert(n > 0 && !strstr(text, "MOTION_SHIP") && strstr(text, " scope=near tlate=611\n") &&
               strstr(text, " 107007:107004:"));
        /* a step not held: nothing */
        assert(!mdg_rows_text(69, 69, 69, 69, 69, 69, text, sizeof(text)));
    }
}

static void tmd_test_bank(void) {
    char a[96], b[96];
    /* Only the bank the step produced: the other bank, the fourth lanes and the near/slice flags are
     * not state. */
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    tmd_reset();
    tmd_world(0);
    memset(tmd_slots[TMD_A], 0x11, 0x60);
    {
        float w = -7.0f;
        memcpy(tmd_slots[TMD_A] + 0x1a0 + 12, &w, 4);
    }
    tmd_part(70, b);
    assert(!strcmp(a, b));
    /* velocity is state */
    tmd_reset();
    tmd_world(0);
    {
        float v = 0.25f;
        memcpy(tmd_slots[TMD_B] + 0x1a0 + 0x40 + 4, &v, 4);
    }
    tmd_part(70, b);
    assert(strcmp(a, b));
}

static void tmd_test_slices(void) {
    char a[96], b[96];
    /* Slots 1, 2, 3 and 8: the zone of each slot's ship is in every step; a zone without players only
     * in its slice. With two sectors the slice list is {S1, S2} (key order): step 64k+0 reads S1
     * (zones 1 and 3), 64k+1 S2 (zone 2), others none. */
    const unsigned slots[4] = {1, 2, 3, 8}, ships[4] = {TMD_P1, TMD_P2, TMD_P3, TMD_P8},
                   moved[4] = {TMD_A, TMD_D, TMD_E, TMD_D};
    for (unsigned k = 0; k < 4; k++) {
        tmd_slots_only(&slots[k], &ships[k], 1);
        tmd_reset();
        tmd_world(0);
        tmd_part(70, a);
        tmd_reset();
        tmd_world(1);
        tmd_pos(moved[k], -3.0f, 0, 0, 0);
        tmd_part(70, b);
        assert(strcmp(a, b)); /* the slot's zone: seen at once (step 70 reads no sector) */
    }
    /* E (zone 3) with only slot 2 (zone 2) playing: not near; seen at its sector's step 128 (S1,
     * index 0), not at 70 */
    tmd_slots_only(&slots[1], &ships[1], 1);
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    tmd_reset();
    tmd_world(0);
    tmd_pos(TMD_E, -3.0f, 0, 0, 0);
    tmd_part(70, b);
    assert(!strcmp(a, b));
    tmd_reset();
    tmd_world(0);
    tmd_part(128, a);
    tmd_reset();
    tmd_world(1);
    tmd_pos(TMD_E, -3.0f, 0, 0, 0);
    tmd_part(128, b);
    assert(strcmp(a, b) && mdg.last_slice > 0);
    /* ...and nowhere at 129 (S2's step) */
    tmd_reset();
    tmd_world(0);
    tmd_part(129, a);
    tmd_reset();
    tmd_world(0);
    tmd_pos(TMD_E, -3.0f, 0, 0, 0);
    tmd_part(129, b);
    assert(!strcmp(a, b));
}

#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_read(void);
/* A sector one PC decides for (X4MP_SECTOR_OWNER) is in no PC's step hash: a ship of S1 moved on one PC only gives
 * the same hash at S1's step, where it gave another one before; S2's step is as before. */
static void tmd_test_sector_owner(void) {
    char plan[64], a[96], b[96];
    const unsigned slot = 2, ship = TMD_P2;
    tmd_slots_only(&slot, &ship, 1);
    snprintf(plan, sizeof(plan), "%llu:1", (unsigned long long)tmd_key(0x7000u + TMD_S1));
    assert(SetEnvironmentVariableA("X4MP_SECTOR_OWNER", plan) && x4sown_read());
    for (unsigned tick = 128; tick <= 129; tick++) {
        tmd_reset();
        tmd_world(0);
        tmd_part(tick, a);
        tmd_reset();
        tmd_world(0);
        tmd_pos(tick == 128 ? TMD_E : TMD_D, -3.0f, 0, 0, 0);
        tmd_part(tick, b);
        assert((strcmp(a, b) == 0) == (tick == 128));
    }
    assert(SetEnvironmentVariableA("X4MP_SECTOR_OWNER", NULL) && !x4sown_read());
}
#endif

static void tmd_test_join(const unsigned *s12, const unsigned *p12) {
    char a[96], b[96];
    /* A hot joiner's first step: a fresh module at 130 gives what the session, whose list was built
     * at 128, gives. */
    tmd_slots_only(s12, p12, 2);
    tmd_reset();
    tmd_world(0);
    tmd_part(128, a);
    tmd_part(129, a);
    tmd_part(130, a);
    tmd_reset();
    tmd_world(1);
    tmd_part(130, b);
    assert(!strcmp(a, b));

    /* A dead ship (+0xd3 = 2) is absent, as for the census: the same on a client whose container
     * still lists it. */
    tmd_reset();
    tmd_world(0);
    tmd_object[TMD_B][0xd3] = 2;
    tmd_part(70, a);
    tmd_parent_of[TMD_B] = TMD_GALAXY;
    tmd_link(1);
    tmd_reset();
    tmd_part(70, b); /* B no longer in zone 1's list */
    assert(!strcmp(a, b) && mdg.last_near == 5);

    /* No slot ship: no near rows, no galaxy for the slice list; counted, and equal on both. */
    tmd_slots_only(NULL, NULL, 0);
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    assert(mdg.last_near == 0 && mdg.nentries == 0 && mdg.galaxy_missing > 0);
}

/* The slice watch (diagnostic): slice index 0 (S1: A, B, P1 in zone 1, E, P3 in zone 3) every step, never hashed: a
 * WATCH row per ship and an OTHER row per NavigationController ship (the other bank, the selector, the cursor, the
 * Agent's words). */
static void tmd_test_watch(void) {
    static __declspec(align(16)) unsigned char agent[0x1000];
    const unsigned slot = 2, ship_p2 = TMD_P2;
    char a[96], b[96], text[16384];
    tmd_slots_only(&slot, &ship_p2,
                   1); /* slot 2 only: zone 2 is near, S1 is not, and step 70 reads no slice */
    tmd_reset();
    tmd_world(0);
    tmd_part(70, a);
    const uint32_t plain = mdg.steps[70 % MDG_RING_STEPS].count;
    const unsigned near_rows = mdg.last_near;
    tmd_reset();
    tmd_world(0);
    memset(agent, 0, sizeof(agent));
    {
        void *ag = agent, *ship = tmd_object[TMD_A];
        uint64_t ref = 0x7000u + TMD_Z1;
        uint32_t cursor = 1;
        memcpy(tmd_ctrl[TMD_A] + 0x40, &ag, 8);
        memcpy(agent + 0xef0, &ship, 8);
        agent[0xf79] = 1;
        memcpy(agent + 0xef8, &ref, 8);
        memcpy(tmd_ctrl[TMD_A] + 0xc8, &cursor, 4);
    }
    assert(mdg.watch_slice == 0);
    mdg.watch_slice = 1;
    tmd_part(70, b);
    mdg.watch_slice = 0;
    assert(!strcmp(a, b) && mdg.last_near == near_rows); /* never hashed, the counts as before */
    const mdg_step *s = &mdg.steps[70 % MDG_RING_STEPS];
    unsigned watch = 0, other = 0;
    int seen = 0;
    for (uint32_t j = 0; j < s->count; j++) {
        const mdg_row *r = &mdg.ring[(s->first + j) % MDG_RING_ROWS];
        if (!(r->flags & MDG_FLAG_WATCH)) {
            continue;
        }
        if (!(r->flags & MDG_FLAG_OTHER)) {
            ++watch;
            continue;
        }
        ++other;
        assert(r->words[0] == 0x5a5a5a5au &&
               (r->count & 0xffu) == 1u); /* bank 0: the other one, selector 1 */
        if (r->key == 0x107007u) {
            seen = 1;
            assert(r->count == (1u | 1u << 8 | 1u << 16 | 1u << 20) && r->aux == 0x107004u && r->ctl == 0);
        } else {
            assert(!(r->count & (1u << 16)) && !r->aux);
        }
    }
    assert(watch == 5 && other == 5 && seen && s->count == plain + 10u);
    assert(mdg_rows_text(70, 70, 70, 70, 70, 70, text, sizeof(text)) > 0 &&
           strstr(text, "MOTION_SHIP tick=70 key=0000000000107007 ") &&
           strstr(text, " flags=182 count=1114369 ") && strstr(text, " aux=0000000000107004"));
    /* off: nothing extra */
    tmd_reset();
    tmd_world(0);
    tmd_part(70, b);
    assert(!strcmp(a, b) && mdg.steps[70 % MDG_RING_STEPS].count == plain);
    memset(tmd_ctrl[TMD_A] + 0x40, 0, 8);
}
static void test_motion_digest(void) {
    mdg_find_fn prior_find = mdg_find;
    mdg_key_fn prior_key = mdg_key;
    unsigned prior_count = pilot_slot_count;
    uint64_t prior_runtime[PILOT_SLOTS];
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        prior_runtime[i] = pilot_slots[i].runtime;
    }
    mdg_find = tmd_find;
    mdg_key = tmd_key;
    /* slot 1 in zone 1 (ships A, B and itself), slot 2 docked at the station of zone 2 (ship D and
     * the slot 8 ship there) */
    const unsigned s12[2] = {1, 2}, p12[2] = {TMD_P1, TMD_P2};
    tmd_slots_only(s12, p12, 2);
    tmd_index_frames();

    tmd_test_order();
    tmd_test_lag();
    tmd_test_report();
    tmd_test_bank();
    tmd_test_slices();
#ifdef X4_RUST_BRIDGE
    tmd_test_sector_owner();
#endif
    tmd_test_join(s12, p12);

    test_motion_digest_docked(s12, p12);
    tmd_test_late_bays(s12, p12);
    tmd_test_pieces(s12, p12);
    test_motion_digest_towed(s12, p12);
#ifdef X4_RUST_BRIDGE
    test_motion_digest_behind();
#endif
    test_motion_digest_formula(s12, p12);
    tmd_test_watch();
    tmd_slots_only(s12, p12, 2);

    /* the status carries the cost */
    char status[768];
    assert(mdg_status(status, sizeof(status)) > 0 && strstr(status, " us=") && strstr(status, " max_us=") &&
           strstr(status, " avg_us="));

    mdg_find = prior_find;
    mdg_key = prior_key;
    pilot_slot_count = prior_count;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_slots[i].runtime = prior_runtime[i];
    }
    tmd_reset();
    memset(X4P(MDG_BANK_INDEX), 0, 4);
}
