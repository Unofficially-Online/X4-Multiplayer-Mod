/* CLIPS (x4/join/next_clip.h): what a person does next goes to the joiner. Included by
 * session/join/tests/test_join.h only. */

/* People at the session (0 getting up, 1 with nothing waiting, 2 in no clip), at the joiner (3 as the load
 * left her, 4 in no clip yet, 5 without an animation, 6 in another row of clips); 7 is no person. */
#define TCLIP_OBJECTS 8u
static unsigned char tclip_object[TCLIP_OBJECTS][JOIN_NPC_SLOT + 8];
static unsigned char tclip_state[TCLIP_OBJECTS][JOIN_CLIP_MARKS + 8];
static void *tclip_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x901u && runtime < 0x901u + TCLIP_OBJECTS ? tclip_object[runtime - 0x901u] : NULL;
}
static void tclip_set(unsigned k, uint64_t now, uint64_t next, uint64_t entry, const unsigned char *marks) {
    memcpy(tclip_state[k] + JOIN_CLIP_NOW, &now, 8);
    memcpy(tclip_state[k] + JOIN_CLIP_NEXT, &next, 8);
    memcpy(tclip_state[k] + JOIN_CLIP_ENTRY, &entry, 8);
    memcpy(tclip_state[k] + JOIN_CLIP_MARKS, marks, JOIN_CLIP_BYTES);
}
/* 1: k waits for the row next, to begin with entry, by these marks. */
static int tclip_is(unsigned k, uint64_t next, uint64_t entry, const unsigned char *marks) {
    return !memcmp(tclip_state[k] + JOIN_CLIP_NEXT, &next, 8) &&
           !memcmp(tclip_state[k] + JOIN_CLIP_ENTRY, &entry, 8) &&
           !memcmp(tclip_state[k] + JOIN_CLIP_MARKS, marks, JOIN_CLIP_BYTES);
}
static void tclip_people(void) {
    static const unsigned char up[JOIN_CLIP_BYTES] = {1, 1, 1, 0, 1, 0}, alone[JOIN_CLIP_BYTES] = {1},
                               asked[JOIN_CLIP_BYTES] = {0, 1, 1};
    for (unsigned k = 0; k < TCLIP_OBJECTS; k++) {
        void *const vtable = X4P(k == 7u ? X4_RVA_BOMB_VTABLE : JOIN_NPC_VT);
        unsigned char *const state = k == 5u ? NULL : tclip_state[k];
        const uint64_t runtime = 0x901u + k;
        memcpy(tclip_object[k], &vtable, 8);
        memcpy(tclip_object[k] + 8, &runtime, 8);
        memcpy(tclip_object[k] + JOIN_NPC_SLOT, &state, 8);
    }
    tclip_set(0, 19, 4, 2, up);
    tclip_set(1, 4, 0, 0, alone);
    tclip_set(2, 0, 19, 1, asked);
    tclip_set(3, 19, 19, 1, alone);
    tclip_set(4, 0, 19, 1, asked);
    tclip_set(6, 7, 0, 0, alone);
    tclip_set(7, 19, 4, 2, up);
}
static void test_join_clips(void) {
    static const unsigned char up[JOIN_CLIP_BYTES] = {1, 1, 1, 0, 1, 0}, asked[JOIN_CLIP_BYTES] = {0, 1, 1},
                               alone[JOIN_CLIP_BYTES] = {1};
    static join_id_rec here[5] = {{.runtime = 0x904u, .portable = 0x81u},
                                  {.runtime = 0x905u, .portable = 0x82u},
                                  {.runtime = 0x906u, .portable = 0x83u},
                                  {.runtime = 0x907u, .portable = 0x84u},
                                  {.runtime = 0x908u, .portable = 0x85u}};
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    join_tables t, mine;
    uint32_t cap = 0;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    join_world_find = tclip_find;
    join_world_map = tclip_object;
    tclip_people();
    for (unsigned k = 0; k < 3u; k++) {
        join_clip_capture(&t, &cap, 0x83u - k, tclip_object[k]);
    }
    join_clip_capture(&t, &cap, 0x85u, tclip_object[7]);
    join_clip_capture(&t, &cap, 0, tclip_object[0]);
    join_clip_capture(&t, &cap, 0x86u, NULL);
    assert(t.nclips == 1); /* only she who has something waiting */
    for (unsigned k = 0; k < 5u; k++) {
        join_clip_capture(&t, &cap, 0x85u - k, tclip_object[0]); /* 0x83 a second time */
    }
    join_clips_saved(&t);
    assert(t.nclips == 5 && join_clips.people == 5);
    for (unsigned k = 0; k < 5u; k++) {
        assert(t.clips[k].portable == 0x81u + k && t.clips[k].now == 19 && t.clips[k].next == 4);
    }
    mine.ids = here;
    mine.nids = 5;
    join_admit_clips(&t, &mine);
    assert(tclip_is(3, 4, 2, up));
    assert(tclip_is(6, 0, 0, alone)); /* another row of clips, perhaps another table */
    assert(tclip_is(4, 19, 1, asked)); /* what the load asked for goes first */
    assert(join_clips.other == 1 && join_clips.apart == 1);
    assert(join_clips.still == 1 && join_clips.missing == 2);
    join_admit_clips(&t, &mine);
    assert(!join_clips.other && join_clips.people == 5);
    free(t.clips);
    join_world_find = find;
    join_world_map = map;
    printf("join clips: a person goes on with what waits for her in the session PASS\n");
}
/* The package: whole; then a person twice, none, a row past the bound, a mark that is none. */
static void test_join_golden_clips(const join_tables *t, size_t plain) {
    static const join_clip_rec kept[2] = {{0x31, 19, 4, 2, {1, 0, 1, 0}}, {0x32, 0, 0, 0, {0, 0, 0, 0}}};
    join_clip_rec clips[2];
    join_tables f = *t;
    f.clips = clips;
    f.nclips = 2;
    for (unsigned bad = 0; bad < 7u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(clips, kept, sizeof(clips));
        if (bad == 1u) {
            clips[1].portable = 0x31;
        } else if (bad == 2u) {
            clips[0].portable = 0;
        } else if (bad == 3u) {
            clips[1].now = JOIN_CLIP_MOST;
        } else if (bad == 4u) {
            clips[1].next = JOIN_CLIP_MOST;
        } else if (bad == 5u) {
            clips[0].entry = JOIN_CLIP_MOST;
        } else if (bad == 6u) {
            clips[1].how[3] = 2;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_CLIPS) + 2u + 4u * sizeof(join_clip_rec));
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "clips_shape" : "ok"));
        assert(bad || (fr.nclips == 2 && !memcmp(fr.clips, kept, sizeof(kept))));
        join_tables_free(&fr);
        free(fb.data);
    }
}
