/* TURNS (x4/join/turret_turns.h): the place in the row of a ship's turrets goes to the joiner. Included by
 * session/join/tests/test_join.h only. */

/* A ship of 40 turrets and a small one of 4 at the session (0, 1) and at the joiner (2, 3); 4 is no ship. */
#define TTURN_OBJECTS 5u
#define TTURN_TURRETS 40u
static unsigned char tturn_object[TTURN_OBJECTS][JOIN_TURN_MANAGER + 8],
        tturn_turret[TTURN_OBJECTS][TTURN_TURRETS][16];
static uint64_t tturn_manager[TTURN_OBJECTS][JOIN_TURN_AT / 8u + 1u], tturn_parts[TTURN_OBJECTS][4];
static uint64_t tturn_kinds[TTURN_OBJECTS][JOIN_TURN_TURRETS + 2u][JOIN_TURN_KIND / 8u];
static void *tturn_row[TTURN_OBJECTS][TTURN_TURRETS + 1u];
static void *tturn_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x701u && runtime < 0x701u + TTURN_OBJECTS ? tturn_object[runtime - 0x701u] : NULL;
}
/* A turret has the same name on both PCs. */
static uint64_t tturn_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return 0x900000u | (runtime & 0xffffu);
}
static void tturn_make(void) {
    for (unsigned k = 0; k < TTURN_OBJECTS; k++) {
        void *const vtable = X4P(k == 4u ? JOIN_PICKUP_VTABLE : 0x2b764d8u);
        const uint64_t runtime = 0x701u + k, object = (uintptr_t)tturn_object[k],
                       manager = (uintptr_t)tturn_manager[k], parts = (uintptr_t)tturn_parts[k];
        const unsigned n = k & 1u ? 4u : TTURN_TURRETS, first = k & 1u ? 1u : 30u;
        memset(tturn_kinds[k], 0, sizeof(tturn_kinds[k]));
        memset(tturn_row[k], 0, sizeof(tturn_row[k]));
        memcpy(tturn_object[k], &vtable, 8);
        memcpy(tturn_object[k] + 8, &runtime, 8);
        memcpy(tturn_object[k] + JOIN_TURN_MANAGER, &manager, 8);
        memcpy(tturn_object[k] + JOIN_TURN_PARTS, &parts, 8);
        tturn_manager[k][0] = object;
        tturn_parts[k][1] = (uintptr_t)tturn_kinds[k][0];
        tturn_parts[k][2] = (uintptr_t)tturn_kinds[k][JOIN_TURN_TURRETS + 2u];
        for (unsigned i = 0; i < n; i++) {
            const uint64_t turret = ((uint64_t)(k + 1u) << 16) | i;
            memcpy(tturn_turret[k][i] + 8, &turret, 8);
            tturn_row[k][i + (i >= first)] = tturn_turret[k][i]; /* the empty place between two kinds */
        }
        uint64_t *const kind = tturn_kinds[k][JOIN_TURN_TURRETS], *const more = kind + JOIN_TURN_KIND / 8u;
        kind[0] = (uintptr_t)&tturn_row[k][0];
        kind[1] = (uintptr_t)&tturn_row[k][first];
        kind[3] = (uintptr_t)more;
        more[0] = (uintptr_t)&tturn_row[k][first];
        more[1] = (uintptr_t)&tturn_row[k][n + 1u];
        tturn_manager[k][JOIN_TURN_AT / 8u] = 0;
    }
}
static void test_join_turns(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key, *turn[TTURN_OBJECTS];
    static const join_id_rec at_host[3] = {{.runtime = 0x702u, .portable = 0x62u},
                                           {.runtime = 0x705u, .portable = 0x63u},
                                           {.runtime = 0x701u, .portable = 0x61u}};
    static join_id_rec here[3] = {{.runtime = 0x703u, .portable = 0x61u},
                                  {.runtime = 0x704u, .portable = 0x62u},
                                  {.runtime = 0x705u, .portable = 0x63u}};
    join_tables t, mine;
    uint32_t cap = 0;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    join_world_find = tturn_find;
    join_world_map = tturn_object;
    join_key = tturn_key;
    tturn_make();
    for (unsigned k = 0; k < TTURN_OBJECTS; k++) {
        turn[k] = &tturn_manager[k][JOIN_TURN_AT / 8u];
    }
    *turn[0] = 25;
    *turn[3] = 3; /* the session's stands at its first turret, which needs no record */
    *turn[4] = 7;
    for (unsigned i = 0; i < 3u; i++) {
        join_turn_capture(&t, &cap, at_host[i].portable, tturn_find(NULL, at_host[i].runtime, 0));
    }
    join_turns_saved(&t);
    assert(t.nturns == 1 && t.turns[0].portable == 0x61 && t.turns[0].turn == 25 &&
           t.turns[0].turrets == TTURN_TURRETS && t.turns[0].order);
    assert(join_turns.ships == 1 && join_turns.most == TTURN_TURRETS);
    mine.ids = here;
    mine.nids = 3;
    join_admit_turns(&t, &mine);
    assert(*turn[2] == 25 && !*turn[3] && *turn[4] == 7); /* what is no ship keeps its bytes */
    assert(join_turns.other == 2 && !join_turns.missing && !join_turns.unlike);
    join_admit_turns(&t, &mine);
    assert(*turn[2] == 25 && !join_turns.other);
    /* two turrets change places here: the place is written all the same, and said */
    void *const first = tturn_row[2][0];
    tturn_row[2][0] = tturn_row[2][1];
    tturn_row[2][1] = first;
    *turn[2] = 0;
    join_admit_turns(&t, &mine);
    assert(*turn[2] == 25 && join_turns.other == 1 && join_turns.unlike == 1);
    mine.ids = &here[1]; /* no such ship here */
    mine.nids = 2;
    *turn[2] = 5;
    join_admit_turns(&t, &mine);
    assert(*turn[2] == 5 && join_turns.missing == 1 && !join_turns.other);
    /* a small ship whose place is not the first goes along too */
    free(t.turns);
    memset(&t, 0, sizeof(t));
    cap = 0;
    *turn[1] = 2;
    join_turn_capture(&t, &cap, 0x62u, tturn_object[1]);
    assert(t.nturns == 1 && t.turns[0].turn == 2 && t.turns[0].turrets == 4);
    free(t.turns);
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    printf("join turns: the place in the row of a ship's turrets is the session's PASS\n");
}
/* The package: whole; then a ship twice, none, a place beyond our bound. plain: t's bytes without the
 * record. */
static void test_join_golden_turns(const join_tables *t, size_t plain) {
    const join_turn_rec kept[2] = {{0x31, 0x1234567890abcdefull, 125, 310}, {0x32, 0, 3, 4}};
    join_turn_rec turns[2];
    join_tables f = *t;
    f.turns = turns;
    f.nturns = 2;
    for (unsigned bad = 0; bad < 4u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(turns, kept, sizeof(turns));
        if (bad == 1u) {
            turns[1].portable = 0x31;
        } else if (bad == 2u) {
            turns[0].portable = 0;
        } else if (bad == 3u) {
            turns[1].turn = JOIN_TURN_MOST;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_TURNS) + 2u + 4u * sizeof(join_turn_rec));
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "turns_shape" : "ok"));
        assert(bad || (fr.nturns == 2 && !memcmp(fr.turns, kept, sizeof(kept))));
        join_tables_free(&fr);
        free(fb.data);
    }
}
