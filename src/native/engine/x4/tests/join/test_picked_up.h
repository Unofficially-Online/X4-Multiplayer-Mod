/* PICKUPS (x4/join/picked_up.h): a thing on its way to its ship goes whole to the joiner. Included by
 * session/join/tests/test_join.h only. */

/* Object 0 at the session, 1 at the joiner, whose load rounded; 2 is steered by another controller. */
static unsigned char tpick_object[3][JOIN_CONTROLLER + 8], tpick_controller[3][0x140];
static void *tpick_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x601u && runtime <= 0x603u ? tpick_object[runtime - 0x601u] : NULL;
}
static void tpick_make(unsigned glides) {
    for (unsigned k = 0; k < 3u; k++) {
        void *const vtable = X4P(k == 2u ? JOIN_NAV_VTABLE : JOIN_PICKUP_VTABLE);
        unsigned char *const c = tpick_controller[k];
        const uint64_t runtime = 0x601u + k; /* an object is found by the number it carries */
        for (unsigned i = 0; i + 4u <= sizeof(tpick_controller[k]); i += 4u) {
            const float value = 0.37f * (float)i + (k == 1u ? 0.00003f : 0.0f);
            memcpy(c + i, &value, 4);
        }
        memcpy(c, &vtable, 8);
        c[JOIN_PICKUP_GLIDES] = (unsigned char)glides;
        memcpy(tpick_object[k] + 8, &runtime, 8);
        memcpy(tpick_object[k] + JOIN_CONTROLLER, &c, 8);
    }
}
/* A number that is none: left out, and said; the package would be refused for it. */
static void tpick_odd(void) {
    static const float none = NAN;
    unsigned char *const at = tpick_controller[0] + join_pickup_at[12];
    float was;
    join_tables t;
    uint32_t cap = 0;
    memset(&t, 0, sizeof(t));
    memcpy(&was, at, 4);
    memcpy(at, &none, 4);
    join_pickup_capture(&t, &cap, 0x51, tpick_object[0]);
    join_pickups_saved(&t);
    assert(!t.npickups && join_pickups.odd == 1 && !join_pickups.things);
    free(t.pickups);
    memcpy(at, &was, 4);
}
static void test_join_pickups(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    static join_id_rec at_host[2] = {{.runtime = 0x603u, .portable = 0x52u},
                                     {.runtime = 0x601u, .portable = 0x51u}},
                       here[2] = {{.runtime = 0x602u, .portable = 0x51u},
                                  {.runtime = 0x603u, .portable = 0x52u}};
    join_world_find = tpick_find;
    join_world_map = tpick_object;
    for (unsigned glides = 0; glides < 2u; glides++) {
        join_tables t, mine;
        uint32_t cap = 0;
        memset(&t, 0, sizeof(t));
        memset(&mine, 0, sizeof(mine));
        tpick_make(glides);
        tpick_odd();
        for (unsigned i = 0; i < 2u; i++) {
            join_pickup_capture(&t, &cap, at_host[i].portable, tpick_find(NULL, at_host[i].runtime, 0));
        }
        join_pickups_saved(&t);
        assert(t.npickups == 1 && t.pickups[0].portable == 0x51 && t.pickups[0].glides == glides);
        assert(join_pickups.things == 1 && join_pickups.gliding == glides);
        mine.ids = here;
        mine.nids = 2;
        join_admit_pickups(&t, &mine);
        assert(join_pickups.other == 1 && !join_pickups.missing && join_pickups.gliding == glides);
        /* every number of the record is the session's now; the ship (+0x130) stays the joiner's */
        for (unsigned i = 0; i < JOIN_PICKUP_VECTORS; i++) {
            const uint16_t at = join_pickup_at[i];
            assert(!memcmp(tpick_controller[1] + at, tpick_controller[0] + at, 12));
        }
        assert(!memcmp(tpick_controller[1] + JOIN_PICKUP_BEGAN, tpick_controller[0] + JOIN_PICKUP_BEGAN, 8));
        assert(!memcmp(tpick_controller[1] + JOIN_PICKUP_SPAN, tpick_controller[0] + JOIN_PICKUP_SPAN, 8));
        assert(memcmp(tpick_controller[1] + 0x130, tpick_controller[0] + 0x130, 4));
        join_admit_pickups(&t, &mine);
        assert(!join_pickups.other);
        mine.ids = &here[1]; /* here it is another thing's: said, nothing written */
        mine.nids = 1;
        join_admit_pickups(&t, &mine);
        assert(!join_pickups.other && join_pickups.missing == 1);
        free(t.pickups);
    }
    join_world_find = find;
    join_world_map = map;
    printf("join pickups: a thing on its way to its ship is the session's to the bit PASS\n");
}
/* The package: whole; then a thing twice, none, a number that is none, a time that is none, a strange mark.
 * plain: the bytes of t's package without the record. */
static void test_join_golden_pickups(const join_tables *t, size_t plain) {
    const join_pickup_rec kept[2] = {
            {0x31, join_bits(912.05), {2.0f, 2.0f}, {{1.5f, -2.25f, 0.0001f}}, 1},
            {0x32, join_bits(913.0), {2.0f, 2.0f}, {{-0.0f}}, 0},
    };
    join_pickup_rec pickups[2];
    join_tables f = *t;
    f.pickups = pickups;
    f.npickups = 2;
    for (unsigned bad = 0; bad < 6u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(pickups, kept, sizeof(pickups));
        if (bad == 1u) {
            pickups[1].portable = 0x31;
        } else if (bad == 2u) {
            pickups[0].portable = 0;
        } else if (bad == 3u) {
            pickups[1].vector[12][2] = NAN;
        } else if (bad == 4u) {
            pickups[0].began = join_bits(INFINITY);
        } else if (bad == 5u) {
            pickups[1].glides = 2;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_PICKUPS) + 2u + 4u * sizeof(join_pickup_rec));
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "pickups_shape" : "ok"));
        assert(bad || (fr.npickups == 2 && !memcmp(fr.pickups, kept, sizeof(kept))));
        assert(fr.nlua == t->nlua && fr.lua_len == t->lua_len &&
               !memcmp(fr.lua, t->lua ? t->lua : "", t->lua_len));
        join_tables_free(&fr);
        free(fb.data);
    }
}
