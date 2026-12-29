/* Mining nodes in a late join (x4/physics/mining_nodes.h) on X4's image: X4's own step of an asteroid runs,
 * with recorders for what it calls. Beside a pilot it makes the nodes it lacks and keeps those it has; in the
 * join's quiet steps it makes none and takes off those it has; behind the quiet it makes them again. In a
 * joiner's load it makes none either. What the nodes hold comes from the rock's own dice: the step and its
 * portable ID, whatever the thread's word is, and that word is as it was behind it. */

static struct {
    unsigned made, gone, moved;
    int pilots, has;
    uint64_t *word, dice; /* the thread's word; what it was while the nodes were made */
} test_mn;
static char test_mn_pilots(void *player) {
    assert(player == (void *)&test_mn);
    return (char)test_mn.pilots;
}
static void test_mn_make(void *asteroid) {
    (void)asteroid;
    test_mn.made++;
    test_mn.has = 1;
    test_mn.dice = *test_mn.word;
    *test_mn.word = 0x7777; /* X4 draws */
}
static void test_mn_gone(void *node, int how, void *none, double time) {
    assert(node && how == 0xd && !none && time == 500);
    test_mn.gone++;
    test_mn.has = 0;
}
static void test_mn_moved(void *asteroid) {
    (void)asteroid;
    test_mn.moved++;
}
static char test_mn_no(void *asteroid) {
    (void)asteroid;
    return 0;
}
static char test_mn_yes(void *asteroid) {
    (void)asteroid;
    return 1;
}
static void *test_mn_functions[0x1b80 / 8 + 1], *test_mn_node = test_mn_functions, *test_mn_nodes[1];
static void **test_mn_list[2];
/* X4's walk over the asteroid's nodes: the first of them, then the end. */
static void test_mn_first(void **walk, const void *children, void *unused, char *all) {
    (void)children;
    (void)unused;
    assert(*all == 1);
    memset(walk, 0, 40);
    walk[0] = test_mn.has ? (void *)test_mn_list : NULL;
}
static void test_mn_next(void **walk) {
    walk[0] = NULL;
}
static void test_mn_plant(void) {
    const struct {
        unsigned rva;
        uintptr_t to;
    } places[] = {{X4_RVA_PLAYER_PILOTS_ITS_SHIP, (uintptr_t)test_mn_pilots},
                  {X4_RVA_ASTEROID_MAKE_NODES, (uintptr_t)test_mn_make},
                  {0x6ccf90, (uintptr_t)test_mn_moved},
                  {0x4a7fd0, (uintptr_t)test_mn_first},
                  {0x47ecc0, (uintptr_t)test_mn_next}};
    for (unsigned i = 0; i < sizeof(places) / sizeof(places[0]); i++) {
        pview_abs_jump(X4P(places[i].rva), (const unsigned char *)places[i].to);
    }
    test_mn_functions[0x19f0 / 8] = (void *)(uintptr_t)test_mn_no;
    test_mn_functions[0x1b80 / 8] = (void *)(uintptr_t)test_mn_yes;
    test_mn_functions[0x1548 / 8] = (void *)(uintptr_t)test_mn_gone;
    test_mn_nodes[0] = &test_mn_node;
    test_mn_list[0] = test_mn_nodes;
    test_mn_list[1] = test_mn_nodes + 1;
}
/* One step of the asteroid: the nodes made and gone in it. */
static void test_mn_step(uint64_t tick, int32_t level, unsigned made, unsigned gone) {
    static _Alignas(16) unsigned char asteroid[0x500];
    const uint64_t runtime = 0x4178b89;
    const void *const functions = test_mn_functions, *const some = asteroid;
    const unsigned made_before = test_mn.made, gone_before = test_mn.gone, moved = test_mn.moved;
    memcpy(asteroid, &functions, 8);
    memcpy(asteroid + 0xa8, &some, 8);
    memcpy(asteroid + 0x438, &some, 8);
    memcpy(asteroid + X4_OFF_COMPONENT_ATTENTION, &level, 4);
    memcpy(asteroid + 8, &runtime, 8);
    stats.issued = tick;
    *test_mn.word = 0x1111;
    ((void (*)(void *))(void *)X4P(X4_RVA_ASTEROID_MOVE))(asteroid);
    assert(test_mn.made == made_before + made && test_mn.gone == gone_before + gone);
    assert(test_mn.moved == moved + 1);
    if (made && x4_patch_owned(&mnode_self()->make) && stats.active) { /* its own dice, then the thread's */
        uint64_t order = 0;
        assert(test_mn.dice == lockstep_seed(MNODE_DOMAIN, tick, runtime, 0, 0, 0));
        assert(*test_mn.word == 0x1111 && mnode_step(tick, &order) == 1);
        assert(order == lockstep_mix(runtime) && !mnode_step(tick + 1, &order) && !order);
    } else if (made) {
        assert(test_mn.dice == 0x1111 && *test_mn.word == 0x7777);
    }
}
static void test_mn_join(void) {
    test_mn_step(150, 9, 1, 0); /* beside a pilot: made once, then kept */
    test_mn_step(151, 9, 0, 0);
    assert(mt_quiet_at(200, 190) && mnode_hold(200) && mnode_hold(200));
    test_mn_step(193, 9, 0, 0);
    test_mn_step(194, 9, 0, 1); /* quiet: gone, and none made */
    test_mn_step(200, 9, 0, 0);
    test_mn_step(202, 9, 0, 0);
    assert(mnode_self()->held == 3);
    test_mn_step(203, 9, 1, 0); /* behind it: made again */
    test_mn_step(204, 8, 0, 1); /* X4's own: too far away, or nobody pilots */
    test_mn.pilots = 0;
    test_mn_step(205, 9, 0, 0);
    test_mn_step(202, 9, 0, 0);
    test_mn.pilots = 1;
    stats.active = 0;
    InterlockedExchange(&region_rest()->on, 1);
    test_mn_step(0, 9, 0, 0); /* a joiner's loading frames */
    assert(mnode_self()->held == 4);
    mnode_self()->held = 3;
    InterlockedExchange(&region_rest()->on, 0);
    test_mn_step(202, 9, 1, 0); /* no session: X4 alone decides */
    stats.active = 1;
    assert(mnode_self()->held == 3);
}
/* A load of all PCs together: none in its frames, whoever sits beside the rock; in the first step they are
 * made, from the step and the rock's name, and the row is told behind it, once. */
static void test_mn_load(void) {
    test_mn.has = 0;
    assert(mnode_load() && !mnode_self()->held && !mnode_self()->told);
    test_mn_step(0, 9, 0, 0);
    test_mn_step(0, 9, 0, 0);
    assert(mnode_self()->held == 2);
    test_mn_step(1, 9, 1, 0);
    assert(!mnode_self()->told && mnode_self()->made == 1 && mnode_self()->tick == 1);
    test_mn_step(2, 9, 0, 0);
    assert(mnode_self()->told == 1 && mnode_self()->held == 2);
    test_mn_step(3, 9, 0, 0);
    stats.active = 0; /* the load is broken off: X4's own answer */
    test_mn.has = 0;
    test_mn_step(0, 9, 1, 0);
    stats.active = 1;
    assert(mnode_self()->held == 2);
}
static void test_mining_nodes_native_image(const char *path) {
    static _Alignas(16) unsigned char block[0x400], universe[0x240];
    static void *slots[1];
    void **teb = (void **)((unsigned char *)NtCurrentTeb() + 0x58), *const own = *teb;
    unsigned char *const prior = image, *const base = pnat_base;
    const uint32_t active = stats.active;
    const uint64_t issued = stats.issued, from = mt_quiet_from, to = mt_quiet_to;
    const void *const player = &test_mn, *const world = universe;
    const double now = 500;
    DWORD old;
    image = test_pmath_map(path);
    assert(VirtualProtect(X4P(0x1000), 0x1000000, PAGE_EXECUTE_READWRITE, &old));
    unsigned char *const mapped = image;
    image = NULL;
    assert(!mnode_hold(200) && !strcmp(mnode_self()->why, "no_image"));
    pnat_base = image = mapped;
    X4P(X4_RVA_ASTEROID_MOVE_PILOTS_CALL)[1] ^= 1;
    assert(!mnode_hold(200) && !strcmp(mnode_self()->why, "pins"));
    X4P(X4_RVA_ASTEROID_MOVE_PILOTS_CALL)[1] ^= 1;
    assert(!mnode_self()->site.installed && !mnode_self()->make.installed);
    slots[0] = block;
    test_mn.word = (uint64_t *)(void *)(block + X4_OFF_THREAD_STATE_RNG_STATE);
    block[0x10] = 1; /* the thread's block is made */
    memcpy(block + X4_OFF_THREAD_BLOCK_GAME_TIME, &now, 8);
    memcpy(universe + 0x230, &player, 8);
    memcpy(X4P(0x3d198f8), &world, 8);
    test_mn_plant();
    test_mn.pilots = 1;
    stats.active = 1;
    mt_quiet_from = mt_quiet_to = 0;
    *teb = slots;
    test_mn_join();
    test_mn_load();
    *teb = own;
    assert(mnode_restore() && !mnode_self()->site.installed && !mnode_self()->make.installed);
    assert(mnode_restore());
    assert(VirtualFree(mnode_self()->page, 0, MEM_RELEASE) && VirtualFree(image, 0, MEM_RELEASE));
    mnode_self()->page = NULL;
    stats.active = active;
    stats.issued = issued;
    mt_quiet_from = from;
    mt_quiet_to = to;
    image = prior;
    pnat_base = base;
    puts("mining nodes on X4's image: gone in the quiet steps of a late join, made anew behind them,"
         " from the rock's own dice; none in the frames of a common load");
}

/* ---- a rock breaks up (determinism/random/breakup_rng.h) ---- */

/* A player who joined late has the same rock under another runtime ID: the word is the same. */
static void test_brk_portable(void *mine, uint64_t runtime, void *joiner, uint64_t runtime2) {
    world_identity_entry *const prior = world_identities;
    const unsigned count = world_identity_count;
    const LONG sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    brk_run(test_brk_original, mine, NULL, 1, 1, 1, 0, 0);
    const uint64_t unnamed = test_brk_seen;
    assert(world_identity_record(runtime, 0x1868e) && world_identity_record(runtime2, 0x1868e));
    brk_run(test_brk_original, mine, NULL, 1, 1, 1, 0, 0);
    const uint64_t seen = test_brk_seen;
    brk_run(test_brk_original, joiner, NULL, 1, 1, 1, 0, 0);
    assert(test_brk_seen == seen && seen != unnamed);
    assert(VirtualFree(world_identities, 0, MEM_RELEASE));
    world_identities = prior;
    world_identity_count = count;
    world_identity_sealed = sealed;
}
