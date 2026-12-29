/* FUSES (x4/join/fuses.h): when a missile asked last whether it is to explode goes to the joiner. Included by
 * session/join/tests/test_join.h only. */

/* Missiles at the session (0, 1), at the joiner (2, 3), a bomb there (4); 5 is no missile. */
#define TFUSE_OBJECTS 6u
static unsigned char tfuse_object[TFUSE_OBJECTS][JOIN_FUSE_ASKED + 8];
static void *tfuse_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x801u && runtime < 0x801u + TFUSE_OBJECTS ? tfuse_object[runtime - 0x801u] : NULL;
}
static double tfuse_asked(unsigned k) {
    double asked;
    memcpy(&asked, tfuse_object[k] + JOIN_FUSE_ASKED, 8);
    return asked;
}
static void test_join_fuses(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    static const double asked[TFUSE_OBJECTS] = {100.0, 99.0, -1.0, -1.0, 50.0, 77.0};
    static join_id_rec here[4] = {{.runtime = 0x803u, .portable = 0x71u},
                                  {.runtime = 0x804u, .portable = 0x72u},
                                  {.runtime = 0x805u, .portable = 0x73u},
                                  {.runtime = 0x806u, .portable = 0x74u}};
    join_tables t, mine;
    uint32_t cap = 0;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    join_world_find = tfuse_find;
    join_world_map = tfuse_object;
    for (unsigned k = 0; k < TFUSE_OBJECTS; k++) {
        void *const vtable = X4P(k == 5u ? JOIN_PICKUP_VTABLE
                                         : k == 4u ? X4_RVA_BOMB_VTABLE : X4_RVA_MISSILE_VTABLE);
        const uint64_t runtime = 0x801u + k;
        memcpy(tfuse_object[k], &vtable, 8);
        memcpy(tfuse_object[k] + 8, &runtime, 8);
        memcpy(tfuse_object[k] + JOIN_FUSE_ASKED, &asked[k], 8);
    }
    join_fuse_capture(&t, &cap, 0x72u, tfuse_object[1]);
    join_fuse_capture(&t, &cap, 0x71u, tfuse_object[0]);
    join_fuse_capture(&t, &cap, 0x75u, tfuse_object[2]); /* has never asked */
    join_fuse_capture(&t, &cap, 0x74u, tfuse_object[5]);
    assert(t.nfuses == 2);
    join_fuses_saved(&t, 100.03); /* the second one asked a second ago: it asks in the next step anyway */
    assert(t.nfuses == 1 && t.fuses[0].portable == 0x71u && t.fuses[0].asked == 100.0);
    assert(join_fuses.fuses == 1);
    mine.ids = here;
    mine.nids = 4;
    join_admit_fuses(&t, &mine);
    assert(tfuse_asked(2) == 100.0 && tfuse_asked(3) == -1.0 && tfuse_asked(4) == -1.0);
    assert(tfuse_asked(5) == 77.0); /* what is no missile keeps its bytes */
    assert(join_fuses.other == 2 && !join_fuses.missing);
    join_admit_fuses(&t, &mine);
    assert(tfuse_asked(2) == 100.0 && !join_fuses.other);
    mine.ids = &here[1]; /* no such missile here */
    mine.nids = 3;
    join_admit_fuses(&t, &mine);
    assert(join_fuses.missing == 1 && !join_fuses.other);
    free(t.fuses);
    join_world_find = find;
    join_world_map = map;
    printf("join fuses: a missile asks in the session's beat whether it is to explode PASS\n");
}
/* The package: whole; then a missile twice, none, a time that is none. plain: t's bytes without it. */
static void test_join_golden_fuses(const join_tables *t, size_t plain) {
    static const join_fuse_rec kept[2] = {{0x31, 4786.7}, {0x32, 0.0}};
    join_fuse_rec fuses[2];
    join_tables f = *t;
    f.fuses = fuses;
    f.nfuses = 2;
    for (unsigned bad = 0; bad < 4u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(fuses, kept, sizeof(fuses));
        if (bad == 1u) {
            fuses[1].portable = 0x31;
        } else if (bad == 2u) {
            fuses[0].portable = 0;
        } else if (bad == 3u) {
            fuses[1].asked = -1.0;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_FUSES) + 2u + 4u * sizeof(join_fuse_rec));
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "fuses_shape" : "ok"));
        assert(bad || (fr.nfuses == 2 && !memcmp(fr.fuses, kept, sizeof(kept))));
        join_tables_free(&fr);
        free(fb.data);
    }
}
