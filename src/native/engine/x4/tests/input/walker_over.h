/* Every walking body ends at a join save (players/slots/pilot_join_modules/walk.h): player 1's whatever they
 * do but sit in a ship, and the one a seated player 2..8 keeps from an earlier walk: a joiner has none of
 * them. */

static unsigned test_wover_ended, test_wover_freed;
static void test_wover_end(void *object, int how) {
    assert(object && how == 1);
    test_wover_ended++;
}
static void test_wover_free(void *block) {
    assert(block);
    test_wover_freed++;
}
static unsigned char test_wover_is(void *controller, int cls) {
    return controller && cls == PFSLOT_FPC_CLASS;
}
static void *test_wover_next(void *controller) {
    assert(controller);
    return NULL;
}
/* A body in `walker`, crouched, as X4's update leaves it. */
static void test_wover_body(unsigned char *walker) {
    static void *ends[1] = {(void *)test_wover_end}, *object[1], *block[4];
    void **const at = block;
    object[0] = (void *)ends;
    block[0] = (void *)object;
    ((unsigned char *)block)[0x14] = 1;
    walker[PJOIN_WALK_MADE] = 1;
    walker[PJOIN_WALK_CROUCHED] = 0;
    memcpy(walker + PJOIN_WALK_BODY, &at, 8);
    test_wover_ended = test_wover_freed = 0;
}
static int test_wover_gone(const unsigned char *walker) {
    const uint64_t none = 0;
    return !walker[PJOIN_WALK_MADE] && !memcmp(walker + PJOIN_WALK_BODY, &none, 8) &&
           walker[PJOIN_WALK_CROUCHED] == 1 && test_wover_ended == 1 && test_wover_freed == 1;
}
/* Player 2 in a seat, with the controller of an earlier walk; while they walk there is no save, and nothing
 * goes. */
static void test_walker_over_slot(void) {
    static _Alignas(16) unsigned char player[0x400], walker[PJOIN_WALK_END + 8u];
    static void *calls[32];
    unsigned char *const was = pslots[2].player, *const c = walker;
    void **const vtable = calls;
    const int armed = pfslot_armed, walking = pfslots[2].walking;
    calls[3] = (void *)test_wover_is;
    calls[20] = (void *)test_wover_next;
    memcpy(walker, &vtable, 8);
    memcpy(player + TEST_PLAYER_MOVES, &c, 8);
    pfslot_armed = 1;
    pslots[2].player = player;
    pfslots[2].walking = 1;
    test_wover_body(walker);
    assert(!pjoin_walk_slots_over() && walker[PJOIN_WALK_MADE]);
    pfslots[2].walking = 0;
    pstk_scope_slot = 2;
    assert(!pjoin_walk_slots_over() && walker[PJOIN_WALK_MADE]);
    pstk_scope_slot = 0;
    assert(pjoin_walk_slots_over() == 1 && test_wover_gone(walker) && !pjoin_walk_slots_over());
    pslots[2].player = was;
    pfslots[2].walking = walking;
    pfslot_armed = armed;
}
static void test_walker_over(unsigned char *walker, size_t size) {
    static _Alignas(16) unsigned char kept[PJOIN_WALK_END + 8u];
    void (*const release)(void *) = pjoin_walk_free;
    const unsigned state = pfoot_state;
    const int suit = pveh_in_suit;
    assert(size == sizeof(kept));
    memcpy(kept, walker, size);
    memset(walker + PJOIN_WALK_POSTURE, 0, 4);
    pjoin_walk_free = test_wover_free;
    for (pfoot_state = PFOOT_SEATED; pfoot_state <= PFOOT_POST; pfoot_state++) {
        test_wover_body(walker);
        walker[PFSLOT_FPC_SEAT] = 1; /* a ship's seat: a joiner has the body from its load */
        pveh_in_suit = 0;
        if (pfoot_state != PFOOT_WALKING) {
            pjoin_walk_over_at(40);
            assert(walker[PJOIN_WALK_MADE] && !test_wover_ended && !test_wover_freed);
        }
        pveh_in_suit = pfoot_state == PFOOT_SEATED; /* the suit, where X4 has them sitting too; or on foot */
        walker[PFSLOT_FPC_SEAT] = pveh_in_suit != 0;
        pjoin_walk_over_at(40);
        assert(test_wover_gone(walker));
        pjoin_walk_over_at(40); /* none left: nothing is ended twice */
        assert(test_wover_ended == 1 && test_wover_freed == 1);
    }
    pfoot_state = state;
    pveh_in_suit = suit;
    test_walker_over_slot();
    pjoin_walk_free = release;
    memcpy(walker, kept, size);
}
