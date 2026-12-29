/* A ship that wakes in the admission stays where it is (x4/join/stay.h). X4's handler by a stand-in that
 * moves a ship whose switch is on. Included by session/join/tests/test_join.h only. */
#define TSTAY_ID 0xc00u
#define TSTAY_PLACE 0x40u /* our stand-in keeps the ship's place here */
enum { TSTAY_SMALL, TSTAY_LARGE, TSTAY_FIXED, TSTAY_STATION, TSTAY_DOCKED, TSTAY_SUIT, TSTAY_THINGS };
static struct {
    unsigned char thing[TSTAY_THINGS][X4_OFF_SHIP_FREE_PLACE_ALLOWED + 8u];
    unsigned gone; /* this many of the last are no longer there */
} tstay;

static void *tstay_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    const uint64_t i = runtime - TSTAY_ID;
    return runtime >= TSTAY_ID && i < TSTAY_THINGS - tstay.gone ? tstay.thing[i] : NULL;
}
static unsigned char *tstay_switch(unsigned i) {
    return tstay.thing[i] + X4_OFF_SHIP_FREE_PLACE_ALLOWED;
}
/* Everything wakes: how many X4 moves. */
static unsigned tstay_wake(void) {
    unsigned moved = 0;
    for (unsigned i = 0; i < TSTAY_THINGS; i++) {
        if (i != TSTAY_STATION && *tstay_switch(i)) {
            ++tstay.thing[i][TSTAY_PLACE];
            ++moved;
        }
    }
    return moved;
}
static void test_join_stay(void) {
    static const uint32_t kinds[TSTAY_THINGS] = {X4_RVA_SHIP_SMALL_VTABLE, X4_RVA_SHIP_LARGE_VTABLE,
                                                 X4_RVA_SHIP_MEDIUM_VTABLE, X4_RVA_STATION_VTABLE,
                                                 X4_RVA_SHIP_SMALL_VTABLE,
                                                 X4_RVA_SPACE_SUIT_SPACESUIT_VTABLE};
    const join_find_fn find = join_world_find;
    void *const map = join_world_map;
    join_id_rec ids[TSTAY_THINGS + 1u];
    join_tables mine;
    memset(&tstay, 0, sizeof(tstay));
    memset(&mine, 0, sizeof(mine));
    memset(ids, 0, sizeof(ids));
    for (unsigned i = 0; i < TSTAY_THINGS; i++) {
        void *const vtable = X4P(kinds[i]);
        memcpy(tstay.thing[i], &vtable, 8);
        ids[i].runtime = *(uint64_t *)(tstay.thing[i] + 8) = TSTAY_ID + i;
        *tstay_switch(i) = i != TSTAY_FIXED; /* a script has told this one to stay */
    }
    mine.ids = ids; /* the last one names nothing */
    mine.nids = TSTAY_THINGS + 1u;
    join_world_find = tstay_find;
    join_world_map = &tstay;
    assert(tstay_wake() == 4); /* as it was */
    join_stay_begin(&mine);
    assert(join_stay.ships == 4 && !tstay_wake() && *tstay_switch(TSTAY_STATION) == 1);
    join_stay_end(1000);
    assert(join_stay.back == 4 && !join_stay.ship && !*tstay_switch(TSTAY_FIXED) && tstay_wake() == 4);
    /* one goes while the levels rise: the others get theirs back */
    join_stay_begin(&mine);
    tstay.gone = 1;
    join_stay_end(1000);
    assert(join_stay.ships == 4 && join_stay.back == 3 && *tstay_switch(TSTAY_SMALL) == 1);
    mine.nids = 0;
    join_stay_begin(&mine);
    join_stay_end(1000);
    assert(!join_stay.ships && !join_stay.back);
    join_world_find = find;
    join_world_map = map;
    printf("join stay: a ship that wakes in the admission stays where the session has it PASS\n");
}
