/* Nav set: a question that ends a ship's bond is counted by who asked (solver_init/nav_set.h). */

static unsigned char tns_controller[0x40], tns_ship[0x10];
static uint8_t tns_holds;
static unsigned char tns_zone[0x80], tns_top[0x80]; /* a zone, and what has no parent above it */
static unsigned tns_calls;
static uint8_t tns_bond(void *controller, void **reference, void **space) {
    assert(controller == tns_controller && reference && space);
    tns_calls++;
    return tns_holds && *space != tns_top;
}
static void test_nav_set(void) {
    void *ship = tns_ship, *space = NULL, *other = tns_controller;
    const uint64_t id = 0x1234;
    memcpy(tns_controller + NSET_SHIP, &ship, 8);
    memcpy(tns_ship + 8, &id, 8);
    nset_x4 = tns_bond;
    nset_asked = nset_sim = nset_here = nset_other = nset_sum = nset_ship = 0;
    nset_last = -1;
    tns_holds = 1; /* the bond holds: X4 sets nothing */
    assert(nset_answer(tns_controller, &other, &space, PATH_THREAD_MAIN, 0) == 1);
    assert(nset_asked == 1 && !nset_here);
    tns_holds = 0;
    /* The ship is itself the reference: the same answer, and nothing was set. */
    assert(!nset_answer(tns_controller, &ship, &space, PATH_THREAD_MAIN, 0) && nset_asked == 1 && !nset_here);
    /* It ends: by the simulation, by its pathing pass; both are in the sum. By another thread. */
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_MOVEWORKER, 0) && nset_sim == 1);
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_PASS, 0) && nset_sim == 2);
    assert(nset_sum == (LONG64)(2u * id * (uint64_t)stats.issued));
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_OTHER, 0) && nset_other == 1);
    assert(!nset_here && nset_last == (LONG64)stats.issued && nset_ship == 0x1234);
    nset_last = -1;
    nset_ship = 0;
    /* By this client's HUD or map on the game's own thread, by its picture: only it has the order. */
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_MOVEWORKER, 1) && nset_here == 1);
    assert(nset_last == (LONG64)stats.issued && nset_ship == 0x1234);
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_MAIN, 0) && nset_here == 2);
    assert(nset_sim == 2 && nset_asked == 6 && tns_calls == 7);
    /* No reference at all: not a question of a bond. */
    void *none = NULL;
    tns_holds = 1;
    assert(nset_answer(tns_controller, &none, &space, PATH_THREAD_MAIN, 0) == 1 && nset_asked == 6);
    /* The test word: one of the client's own questions is put for the top of the parents, the next not before
     * its time; the simulation's questions are left alone. */
    void *const top = tns_top;
    const uint64_t step = stats.issued;
    memcpy(tns_zone + NSET_PARENT, &top, 8);
    space = tns_zone;
    nset_test = 1;
    nset_test_next = NSET_TEST_FROM;
    stats.issued = NSET_TEST_FROM - 1;
    assert(nset_answer(tns_controller, &other, &space, PATH_THREAD_MAIN, 0) == 1 && !nset_tested);
    stats.issued = NSET_TEST_FROM;
    assert(nset_answer(tns_controller, &other, &space, PATH_THREAD_PASS, 0) == 1 && !nset_tested);
    assert(!nset_answer(tns_controller, &other, &space, PATH_THREAD_MAIN, 0) && nset_tested == 1);
    assert(nset_here == 3 && nset_last == NSET_TEST_FROM && space == (void *)tns_zone);
    assert(nset_answer(tns_controller, &other, &space, PATH_THREAD_MAIN, 0) == 1 && nset_tested == 1);
    char row[256];
    assert(nset_status(row, sizeof(row)) > 0 && strstr(row, "here=3") && strstr(row, "tested=1"));
    stats.issued = step;
    nset_test = 0;
    nset_tested = 0;
    nset_x4 = NULL;
    nset_asked = nset_sim = nset_here = nset_other = nset_sum = nset_ship = 0;
    nset_last = -1;
    printf("nav set: a question that ends a ship's bond is counted by who asked; X4's answer stays\n");
}
static void test_nav_set_native(void) {
    unsigned char before[0x40], seen[0x40];
    memcpy(before, X4P(0xea5d80), sizeof(before));
    assert(nset_arm(0) && nset_owned() && nset_hooked == 3);
    for (unsigned i = 0; i < 2; i++) {
        int32_t d;
        assert(nset_state(i) == 1);
        memcpy(&d, X4P(nset_calls[i]) + 1, 4);
        const unsigned char *to = X4P(nset_calls[i]) + 5 + d;
        void *ours;
        memcpy(&ours, to + 6, 8);
        assert(to == nset_page && to[0] == 0xff && to[1] == 0x25 && ours == (void *)nset_call);
        assert(nset_overlaps(X4P(nset_calls[i]), 5) && !nset_overlaps(X4P(nset_calls[i]) - 8, 9));
    }
    memcpy(seen, X4P(0xea5d80), sizeof(seen));
    assert(memcmp(seen, before, sizeof(seen)));
    nset_unpatch_copy(X4P(0xea5d80), seen, sizeof(seen));
    assert(!memcmp(seen, before, sizeof(seen)));
    nset_restore();
    assert(nset_owned() && !nset_hooked && !memcmp(X4P(0xea5d80), before, sizeof(before)));
    nset_x4 = NULL;
    printf("nav set, X4's image: both calls go to ours and come back; other modules see X4's bytes\n");
}
