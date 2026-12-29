/* SCENES (x4/join/scenes.h): the other players' sectors have their physics before they wake at a joiner. The
 * world and the stand-ins for X4's calls are test_view_scenes.h's. Included by
 * session/join/tests/test_join.h only. */

#define TSCENE_IMAGE 0x6fa9000u
#define TSCENE_SECTOR 0xa00u /* runtime IDs: sector k, zone k, thing k */
#define TSCENE_ZONE 0xa10u
#define TSCENE_THING 0xa20u
#define TSCENE_THINGS 3u
#define TSCENE_NAMED 0x7000u /* a portable ID is the runtime ID and this */
static unsigned char tscene_thing[TSCENE_THINGS][0x280];
static __declspec(align(16)) unsigned char tscene_a[0x80], tscene_b[0x80];
static unsigned tscene_makes;
static void *tscene_home_sector;
static void *tscene_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    if (runtime >= TSCENE_SECTOR && runtime < TSCENE_SECTOR + TEST_VSC_SECTORS) {
        return test_vsc_sectors[runtime - TSCENE_SECTOR];
    }
    if (runtime >= TSCENE_ZONE && runtime < TSCENE_ZONE + TEST_VSC_SECTORS) {
        return test_vsc_zones[runtime - TSCENE_ZONE];
    }
    if (runtime >= TSCENE_THING && runtime < TSCENE_THING + TSCENE_THINGS) {
        return tscene_thing[runtime - TSCENE_THING];
    }
    return NULL;
}
static uint64_t tscene_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime + TSCENE_NAMED;
}
static void *tscene_home(void) {
    return tscene_home_sector;
}
static int tscene_ask(void) {
    InterlockedExchange(&vsc_active, 1);
    return 1;
}
/* X4's maker: both bodies, none for the last thing. */
static void tscene_make(void *object) {
    ++tscene_makes;
    assert(join_ids_admit_load);
    if (object != tscene_thing[TSCENE_THINGS - 1u]) {
        test_vsc_put((unsigned char *)object + JOIN_SCENES_BODY, tscene_a);
        test_vsc_put((unsigned char *)object + JOIN_SCENES_BODY + 8, tscene_b);
    }
}
static void tscene_world(void) {
    test_vsc_world();
    for (unsigned k = 0; k < TEST_VSC_SECTORS; k++) {
        *(uint64_t *)(test_vsc_sectors[k] + 8) = TSCENE_SECTOR + k;
        *(uint64_t *)(test_vsc_zones[k] + 8) = TSCENE_ZONE + k;
    }
    memset(tscene_thing, 0, sizeof(tscene_thing));
    for (unsigned k = 0; k < TSCENE_THINGS; k++) {
        *(uint64_t *)(tscene_thing[k] + 8) = TSCENE_THING + k;
    }
}
static void tscene_put(vsc_entry_t *e, unsigned char *scene, unsigned sector) {
    e->scene = scene;
    e->sector = test_vsc_sectors[sector];
    test_vsc_put(scene + 0x40, test_vsc_zones[sector]);
}
/* A joiner as X4's load leaves it: scene A at player 1's zone, B empty, no table. */
static void tscene_load(unsigned home) {
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset((void *)vsc_extra, 0, sizeof(vsc_extra));
    memset(&vsc_a, 0, sizeof(vsc_a));
    memset(tscene_a, 0, sizeof(tscene_a));
    memset(tscene_b, 0, sizeof(tscene_b));
    vsc_view_forget();
    vsc_created = vsc_active = 0;
    vsc_mock.more_next = 0;
    test_vsc_put(tscene_a + 0x40, test_vsc_zones[home]);
    test_vsc_put(X4P(VSC_SCENE_A), tscene_a);
    test_vsc_put(X4P(VSC_SCENE_B), tscene_b);
    tscene_home_sector = test_vsc_sectors[home];
}
/* The host: player 1 in sector 0 with scene A, player 2 in sector 1 with B, C waits to be empty. */
static void tscene_apart(join_tables *t) {
    static unsigned char system[0x740]; /* C's: it has no body */
    unsigned char scenes[3][0x80] = {{0}};
    char why[48] = "";
    memset(system, 0, sizeof(system));
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset(&vsc_a, 0, sizeof(vsc_a));
    vsc_view_forget();
    vsc_a.scene = scenes[0];
    test_vsc_put(scenes[0] + 0x40, test_vsc_zones[0]);
    tscene_put(&vsc_entries[0], scenes[1], 1);
    vsc_entries[1].scene = scenes[2];
    test_vsc_put(scenes[2] + X4_OFF_PHYSICS_SCENE_SYSTEM, system);
    vsc_entries[1].released = 990;
    vsc_entries[1].left = test_vsc_sectors[3];
    vsc_view_entry[1] = 0;
    vsc_view_id[1] = TSCENE_THING;
    vsc_created = vsc_active = 1;
    test_vsc_put(scenes[1] + 0x40, tscene_a); /* no zone: this step is not saved */
    assert(!join_scenes_saved(t) && join_scenes.unnamed == 1);
    free(t->scenes);
    assert(join_scenes_pending(1000, why, sizeof(why)) && !strcmp(why, "scenes_anchor:1"));
    vsc_active = 0; /* no table in this session: nothing to wait for */
    assert(!join_scenes_pending(1000, why, sizeof(why)));
    vsc_active = 1;
    test_vsc_put(scenes[1] + 0x40, test_vsc_zones[1]);
    const double never = -1.0, stepped = 0.0;
    memcpy(scenes[2] + JOIN_SCENES_CLOCK, &never, 8); /* made in this very step: one step later */
    assert(join_scenes_pending(1000, why, sizeof(why)) && !strcmp(why, "scenes_new:1"));
    memcpy(scenes[2] + JOIN_SCENES_CLOCK, &stepped, 8);
    system[0x680] = 1; /* what was left in C is still there: until it is empty, or the rest over */
    assert(join_scenes_pending(1000, why, sizeof(why)) && !strcmp(why, "scenes_rest:1"));
    assert(!join_scenes_pending(990 + VSC_GRACE, why, sizeof(why)));
    assert(join_scenes_saved(t) && join_scenes.full == 1);
    free(t->scenes);
    system[0x680] = 0;
    assert(!join_scenes_pending(1000, why, sizeof(why)) && join_scenes_saved(t));
    assert(t->nscenes == JOIN_SCENES_WORDS && join_scenes.others == 2 && !join_scenes.unnamed);
    assert(!join_scenes.full);
    assert(!t->scenes[0] && t->scenes[1] == TSCENE_NAMED + TSCENE_ZONE);
    const uint64_t *const w = t->scenes + JOIN_SCENES_EACH;
    assert(w[0] == TSCENE_NAMED + TSCENE_SECTOR + 1u && w[3] == 1 && !w[4]);
    assert(w[JOIN_SCENES_EACH + 2u] == 990 && !w[2u * JOIN_SCENES_EACH + 3u]);
    assert(w[JOIN_SCENES_EACH + 4u] == TSCENE_NAMED + TSCENE_SECTOR + 3u);
}
/* The joiner behind it; then one who has not the sector, and one without the table. */
static void tscene_admitted(join_tables *t, const join_tables *mine) {
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(join_scenes.in && !join_scenes.swap && !join_scenes.missing && join_scenes.moved == 1);
    assert(vsc_active && vsc_a.scene == tscene_a && !vsc_a.sector);
    assert(vsc_entries[0].scene == tscene_b && vsc_entries[0].sector == test_vsc_sectors[1]);
    assert(test_vsc_anchor_zone(tscene_b) == test_vsc_zones[1] && !vsc_entries[1].sector);
    assert(vsc_entries[1].released == 990 && vsc_view_entry[1] == 0 && vsc_view_id[1] == TSCENE_THING);
    assert(vsc_entries[1].left == test_vsc_sectors[3] && !join_scenes.grown);
    assert(vsc_view_entry[0] == -1 && vsc_answer(test_vsc_zones[1], test_vsc_native) == tscene_b);
    assert(join_scenes_wakes(2, 7) && join_scenes_wakes(1, 9) && !join_scenes_wakes(7, 8));
    assert(!join_scenes_wakes(1, 6));
    assert(!join_scenes_refused() && !strcmp(join_scenes.anchor, "same"));
    t->scenes[JOIN_SCENES_EACH] += 0x100000u; /* a sector this PC has not: no such join */
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(join_scenes.missing == 1 && !strcmp(join_scenes_refused(), "world:scenes_missing"));
    t->scenes[JOIN_SCENES_EACH] -= 0x100000u;
    vsc_armed = 0;
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(!join_scenes.in && !strcmp(join_scenes_refused(), "world:scenes_off"));
    vsc_armed = 1;
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(join_scenes.in);
}
/* The bodies: thing 0 has none, thing 1 has its own, thing 2 gets none; a sensor is not made here. */
static void tscene_bodies(join_tables *t, const join_tables *mine) {
    static join_body_rec body[6];
    memset(body, 0, sizeof(body));
    for (unsigned i = 0; i < 6; i++) {
        body[i].portable = TSCENE_NAMED + TSCENE_THING + i / 2u;
        body[i].which = i % 2u;
    }
    body[5].which = 2;
    test_vsc_put(tscene_thing[1] + JOIN_SCENES_BODY, tscene_a);
    test_vsc_put(tscene_thing[1] + JOIN_SCENES_BODY + 8, tscene_b);
    t->body = body;
    t->nbody = 6;
    tscene_makes = 0;
    join_admit_scene_bodies(t, mine);
    assert(tscene_makes == 2 && join_scenes.made == 1 && join_scenes.left == 1 && !join_ids_admit_load);
    t->body = NULL;
    t->nbody = 0;
}
/* Player 1 went to sector 2, player 2 stayed in 1 where scene A is: A is pinned, sector 2 has a scene of the
 * table (k). The joiner's X4 has player 1's bodies in A: the scenes change places. */
static void tscene_pinned(join_tables *t, const join_tables *mine, unsigned k) {
    unsigned char scenes[2][0x80] = {{0}};
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset(&vsc_a, 0, sizeof(vsc_a));
    tscene_put(&vsc_a, scenes[0], 1);
    tscene_put(&vsc_entries[k], scenes[1], 2);
    vsc_created = vsc_active = 1;
    free(t->scenes);
    assert(join_scenes_saved(t));
    tscene_load(2);
    join_admit_scenes(t, mine);
    assert(join_scenes.in && join_scenes.swap == k + 1u && vsc_entries[k].scene == tscene_a);
    assert(vsc_entries[k].sector == test_vsc_sectors[2] && vsc_a.sector == test_vsc_sectors[1]);
    assert(vsc_a.scene != tscene_a && test_vsc_anchor_zone(vsc_a.scene) == test_vsc_zones[1]);
    assert(*(void **)X4P(VSC_SCENE_A) == vsc_a.scene);
    assert(k ? vsc_extra[k - 1u] == tscene_a && *(void **)X4P(VSC_SCENE_B) == tscene_b
             : *(void **)X4P(VSC_SCENE_B) == tscene_a);
    assert(vsc_answer(test_vsc_zones[2], test_vsc_native) == tscene_a);
    assert(vsc_answer(test_vsc_zones[1], test_vsc_native) == vsc_a.scene);
}
/* The session's table has grown: player 2's sector stands at the first place a joiner's own table has not,
 * and gets a scene there. Can X4 make none, the join ends before a level is written. */
static void tscene_grown(join_tables *t, const join_tables *mine) {
    static unsigned char scenes[VSC_ENTRIES + 1u][0x80];
    const unsigned k = vsc_extra_count() + 1u;
    memset(scenes, 0, sizeof(scenes));
    memset(vsc_entries, 0, sizeof(vsc_entries));
    memset(&vsc_a, 0, sizeof(vsc_a));
    vsc_a.scene = scenes[VSC_ENTRIES];
    test_vsc_put(scenes[VSC_ENTRIES] + 0x40, test_vsc_zones[0]);
    for (unsigned i = 0; i < k; i++) {
        vsc_entries[i].scene = scenes[i];
    }
    tscene_put(&vsc_entries[k], scenes[k], 1);
    vsc_created = vsc_active = 1;
    free(t->scenes);
    assert(k < VSC_ENTRIES && join_scenes_saved(t));
    assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", "0"));
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(!join_scenes.in && !strcmp(join_scenes.why, "create"));
    assert(!strcmp(join_scenes_refused(), "world:scenes_off"));
    assert(SetEnvironmentVariableA("X4LS_SCENE_SPARE", NULL));
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(join_scenes.in && join_scenes.grown == 1 && !join_scenes_refused() && !join_scenes.swap);
    assert(vsc_entries[k].scene && vsc_extra[k - 1u] == vsc_entries[k].scene);
    assert(vsc_entries[k].sector == test_vsc_sectors[1]);
    assert(test_vsc_anchor_zone(vsc_entries[k].scene) == test_vsc_zones[1]);
    assert(vsc_answer(test_vsc_zones[1], test_vsc_native) == vsc_entries[k].scene);
}
/* X4 has stepped A and B, the new ones never: these take the clock, and B's parts without a file are counted.
 * Where X4 has stepped none, nothing is written. */
static void tscene_clocks(join_tables *t, const join_tables *mine) {
    static unsigned char system[JOIN_SCENES_PLACES][0x740];
    const double stepped = 4744.25, never = -1.0;
    tscene_load(0);
    join_admit_scenes(t, mine);
    assert(join_scenes.in);
    memset(system, 0, sizeof(system));
    for (unsigned hold = 0; hold < 2u; hold++) { /* first nobody is stepped */
        uint32_t made = 0;
        for (unsigned p = 0; p < JOIN_SCENES_PLACES; p++) {
            unsigned char *const scene = p ? vsc_entries[p - 1u].scene : vsc_a.scene;
            if (scene) {
                memcpy(scene + JOIN_SCENES_CLOCK, hold && p < 2u ? &stepped : &never, 8);
                test_vsc_put(scene + X4_OFF_PHYSICS_SCENE_SYSTEM, system[p]);
                made += p >= 2u;
            }
        }
        system[1][X4_OFF_PHYSICS_SYSTEM_MESH_REQUESTS_COUNT] = 3;
        join_scenes_clocks(t);
        assert(made && join_scenes.clocks == (hold ? made : 0u) && join_scenes.waits == 3);
        for (unsigned p = 2; p < JOIN_SCENES_PLACES; p++) {
            const unsigned char *const scene = vsc_entries[p - 1u].scene;
            assert(!scene || !memcmp(scene + JOIN_SCENES_CLOCK, hold ? &stepped : &never, 8));
            assert(!scene || !hold || !memcmp(system[p] + JOIN_SCENES_STEP_FROM, &stepped, 8));
        }
        assert(!*(const uint64_t *)(system[0] + JOIN_SCENES_STEP_FROM)); /* A's own stays */
    }
}
/* Everybody in player 1's sector: nothing is done, no body is made. But has the session parted before, who
 * left which scene goes along, and how many there are. */
static void tscene_together(join_tables *t, const join_tables *mine) {
    const unsigned k = vsc_extra_count() + 1u;
    uint64_t *const c = t->scenes + 2u * JOIN_SCENES_EACH;
    memset(t->scenes, 0, JOIN_SCENES_PLACES * JOIN_SCENES_EACH * sizeof(*t->scenes));
    c[2] = 100;
    c[4] = TSCENE_NAMED + TSCENE_SECTOR + 3u;
    c[3] = t->scenes[(k + 1u) * JOIN_SCENES_EACH + 3u] = 1;
    t->scenes[1] = TSCENE_NAMED + TSCENE_ZONE + 2u;
    tscene_load(2);
    join_admit_scenes(t, mine);
    assert(!join_scenes.in && !join_scenes.others && !vsc_created && !vsc_active);
    assert(!join_scenes_wakes(1, 9) && !join_scenes_refused() && !strcmp(join_scenes.anchor, "same"));
    t->scenes[1] = TSCENE_NAMED + TSCENE_ZONE + 1u;
    join_admit_scenes(t, mine);
    assert(!strcmp(join_scenes.anchor, "other"));
    c[2] = 0;
    join_scenes_clocks(t); /* never parted: the first own step makes the table */
    assert(!vsc_created && !vsc_active && !join_scenes.grown);
    c[2] = 100;
    join_scenes_clocks(t);
    assert(vsc_created && vsc_active && join_scenes.grown == 1 && vsc_entries[k].scene);
    assert(vsc_entries[1].released == 100);
    assert(vsc_entries[1].left == test_vsc_sectors[3] && !vsc_entries[k].released && !vsc_entries[k].left);
}
/* on: the stand-ins for X4 and the names; off: all as it was. */
static void tscene_stand_ins(int on, join_id_rec *here) {
    static join_find_fn find;
    static uint64_t (*key)(uint64_t, unsigned *);
    static unsigned char *prior;
    static void *map;
    static int latch;
    static unsigned groups;
    if (on) {
        find = join_world_find, key = join_key, prior = image, map = join_world_map;
        latch = vsc_anchor_latch, groups = rc_armed_groups;
        image = VirtualAlloc(NULL, TSCENE_IMAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(image);
    } else {
        VirtualFree(image, 0, MEM_RELEASE);
        image = prior;
        memset(vsc_entries, 0, sizeof(vsc_entries));
        memset((void *)vsc_extra, 0, sizeof(vsc_extra));
        memset(&vsc_a, 0, sizeof(vsc_a));
        memset(&join_scenes, 0, sizeof(join_scenes));
        vsc_view_forget();
        vsc_created = vsc_active = 0;
        vsc_moves = vsc_rebases = 0;
        memset(&vsc_mock, 0, sizeof(vsc_mock)); /* test_view_scenes.h begins with its own world */
        memset(test_vsc_sectors, 0, sizeof(test_vsc_sectors));
        memset(test_vsc_zones, 0, sizeof(test_vsc_zones));
    }
    join_world_find = on ? tscene_find : find;
    join_world_map = on ? here : map;
    join_key = on ? tscene_key : key;
    join_scenes_home = on ? tscene_home : join_scenes_home_native;
    join_scenes_ask = on ? tscene_ask : join_scenes_ask_native;
    join_scenes_make = on ? tscene_make : join_scenes_make_native;
    vsc_ctor_native = on ? test_vsc_ctor : NULL;
    vsc_anchor_native = on ? test_vsc_anchor : NULL;
    rid_allocate_native = on ? test_vsc_allocate_more : NULL;
    vsc_anchor_latch = on ? 1 : latch;
    vsc_armed = on;
    rc_armed_groups = on ? groups | JOIN_SCENES_GROUP : groups;
}
static void test_join_scenes(void) {
    static join_id_rec here[2u * TEST_VSC_SECTORS + TSCENE_THINGS];
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    for (unsigned i = 0; i < sizeof(here) / sizeof(here[0]); i++) {
        here[i].runtime = i < TEST_VSC_SECTORS        ? TSCENE_SECTOR + i
                          : i < 2u * TEST_VSC_SECTORS ? TSCENE_ZONE + i - TEST_VSC_SECTORS
                                                      : TSCENE_THING + i - 2u * TEST_VSC_SECTORS;
        here[i].portable = here[i].runtime + TSCENE_NAMED;
    }
    mine.ids = here;
    mine.nids = sizeof(here) / sizeof(here[0]);
    t.gate.tick = 1000;
    tscene_stand_ins(1, here);
    tscene_world();
    tscene_apart(&t);
    tscene_admitted(&t, &mine);
    tscene_bodies(&t, &mine);
    tscene_clocks(&t, &mine);
    tscene_grown(&t, &mine);
    tscene_pinned(&t, &mine, 0);
    tscene_pinned(&t, &mine, vsc_extra_count() + 1u); /* player 1's own sector, where the table has grown */
    assert(join_scenes.grown == 1);
    tscene_pinned(&t, &mine, 1);
    tscene_together(&t, &mine);
    free(t.scenes);
    tscene_stand_ins(0, NULL);
    printf("join scenes: the other players' sectors have their physics before they wake PASS\n");
}
/* The package: whole; then a word short, a sector twice, one without an anchor, one without a scene, a place
 * outside the table.
 * plain: t's bytes without it. */
static void test_join_golden_scenes(const join_tables *t, size_t plain) {
    uint64_t kept[JOIN_SCENES_WORDS] = {0, 0x41, 0, 1, 0, 0x42, 0x43, 0, 1, 0, 0, 0, 990, 1, 0x44};
    uint64_t words[JOIN_SCENES_WORDS];
    join_tables f = *t;
    kept[JOIN_SCENES_PLACES * JOIN_SCENES_EACH + 2u] = 1;
    f.scenes = words;
    for (unsigned bad = 0; bad < 6u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(words, kept, sizeof(words));
        f.nscenes = bad == 1u ? JOIN_SCENES_WORDS - 1u : JOIN_SCENES_WORDS;
        if (bad == 2u) {
            words[0] = 0x42;
        } else if (bad == 3u) {
            words[JOIN_SCENES_EACH + 1u] = 0;
        } else if (bad == 5u) {
            words[JOIN_SCENES_EACH + 3u] = 0;
        } else if (bad == 4u) {
            words[JOIN_SCENES_PLACES * JOIN_SCENES_EACH + 2u] = VSC_ENTRIES + 1u;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_SCENES) + 2u + 16u * f.nscenes);
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "scenes_shape" : "ok"));
        assert(bad || (fr.nscenes == JOIN_SCENES_WORDS && !memcmp(fr.scenes, kept, sizeof(kept))));
        join_tables_free(&fr);
        free(fb.data);
    }
}
