/* ROWS (x4/join/part_rows.h): the order of a ship's parts goes to the joiner. Included by
 * session/join/tests/test_join.h only. */

/* Two ships at the session (0, 1) and at the joiner (2, 3). Each has a row of weapons (0), one a step deeper
 * (1), one of another kind (2) and one of the first kind, a space's ships (3); a part is written as its digit,
 * the place of one that is gone as '.'. */
#define TROWS_SHIPS 4u
#define TROWS_PARTS 6u
static unsigned char trows_object[TROWS_SHIPS][JOIN_TURN_PARTS + 8], trows_part[TROWS_SHIPS][TROWS_PARTS][16];
static uint64_t trows_parts[TROWS_SHIPS][3], trows_kinds[TROWS_SHIPS][8][JOIN_TURN_KIND / 8u],
        trows_deeper[TROWS_SHIPS][JOIN_TURN_KIND / 8u];
static void *trows_row[TROWS_SHIPS][4][8];
static void *trows_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime >= 0x901u && runtime < 0x901u + TROWS_SHIPS ? trows_object[runtime - 0x901u] : NULL;
}
/* A part has the same name on both PCs; the ships 0 and 2 are one, and 1 and 3. */
static uint64_t trows_name(uint64_t runtime) {
    return 0x9000u | (runtime >> 16 & 1u) << 8u | (runtime & 0xffu);
}
static uint64_t trows_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return trows_name(runtime);
}
static uint64_t *trows_place(unsigned k, unsigned r) {
    static const unsigned kind[4] = {JOIN_TURN_TURRETS, 0, 3u, JOIN_ROWS_SHIPS};
    return r == 1u ? trows_deeper[k] : trows_kinds[k][kind[r]];
}
static void trows_set(unsigned k, unsigned r, const char *text) {
    const size_t n = strlen(text);
    uint64_t *const place = trows_place(k, r);
    for (size_t i = 0; i < n; i++) {
        trows_row[k][r][i] = text[i] == '.' ? NULL : trows_part[k][text[i] - '0'];
    }
    place[0] = (uintptr_t)trows_row[k][r];
    place[1] = (uintptr_t)&trows_row[k][r][n];
}
static int trows_is(unsigned k, unsigned r, const char *text) {
    const uint64_t *const place = trows_place(k, r);
    int same = (place[1] - place[0]) / 8u == strlen(text);
    for (size_t i = 0; same && text[i]; i++) {
        same = trows_row[k][r][i] == (text[i] == '.' ? NULL : (void *)trows_part[k][text[i] - '0']);
    }
    return same;
}
static void trows_make(void) {
    void *const vtable = X4P(0x2b764d8u);
    memset(trows_kinds, 0, sizeof(trows_kinds));
    memset(trows_deeper, 0, sizeof(trows_deeper));
    for (unsigned k = 0; k < TROWS_SHIPS; k++) {
        const uint64_t runtime = 0x901u + k, parts = (uintptr_t)trows_parts[k];
        memcpy(trows_object[k], &vtable, 8);
        memcpy(trows_object[k] + 8, &runtime, 8);
        memcpy(trows_object[k] + JOIN_TURN_PARTS, &parts, 8);
        trows_parts[k][1] = (uintptr_t)trows_kinds[k][0];
        trows_parts[k][2] = (uintptr_t)trows_kinds[k][8];
        trows_kinds[k][JOIN_TURN_TURRETS][JOIN_ROWS_NEXT / 8u] = (uintptr_t)trows_deeper[k];
        for (unsigned i = 0; i < TROWS_PARTS; i++) {
            const uint64_t part = (uint64_t)(k + 2u) << 16 | i;
            memcpy(trows_part[k][i] + 8, &part, 8);
        }
    }
}
/* The session's tables: both ships and their parts by runtime ID; the part 5 has no name when `less`. */
static void trows_session(join_tables *t, join_id_rec *ids, unsigned less) {
    uint32_t n = 0;
    ids[n++] = (join_id_rec){.runtime = 0x901u, .portable = 0x62u};
    ids[n++] = (join_id_rec){.runtime = 0x902u, .portable = 0x61u};
    for (uint64_t k = 0; k < 2u; k++) {
        for (uint64_t i = 0; i < TROWS_PARTS - less; i++) {
            const uint64_t runtime = (k + 2u) << 16 | i;
            ids[n++] = (join_id_rec){.runtime = runtime, .portable = trows_name(runtime)};
        }
    }
    free(t->rows);
    memset(t, 0, sizeof(*t));
    t->ids = ids;
    t->nids = n;
    join_rows_capture(t);
}
static void trows_whole(join_tables *t, const join_tables *mine, join_id_rec *ids) {
    trows_set(0, 0, "3.01"); /* made while the game ran */
    trows_set(0, 1, "45");
    trows_set(1, 0, "0");
    trows_set(1, 2, "210");
    trows_session(t, ids, 0);
    assert(join_rows.rows == 3 && join_rows.listed == 2 && !join_rows.unnamed && !join_rows.over);
    assert(t->nrows == 6 && t->rows[0] == 0x61u && t->rows[1] >> 32u == (JOIN_ROWS_PLACE(3, 0) >> 32u | 3u));
    assert(t->rows[2] == 0x10002u && t->rows[3] == 0x62u && t->rows[5] == 0x100000002u);
    assert(t->rows[4] >> 32u == (JOIN_ROWS_PLACE(JOIN_TURN_TURRETS, 0) >> 32u | 3u));
    assert(join_rows_whole(t->rows, t->nrows) && join_rows.words == 6);
    trows_set(2, 0, "0.13"); /* a load's order; the free place stays where it is */
    trows_set(2, 1, "54");   /* not in the package: by ascending ID */
    trows_set(3, 0, "0");
    trows_set(3, 2, "012");
    join_admit_rows(t, mine);
    assert(trows_is(2, 0, "3.01") && trows_is(2, 1, "45") && trows_is(3, 0, "0") && trows_is(3, 2, "210"));
    assert(join_rows.other == 3 && join_rows.weapons == 2 && !join_rows.apart && !join_rows.missing);
    assert(join_rows.nfirst == 1 && join_rows.first[0] == 0x62u && join_rows.listed == 2);
    join_admit_rows(t, mine);
    assert(trows_is(2, 0, "3.01") && !join_rows.other && join_rows.rows == 3);
}
/* What does not fit stays as it was, and is counted. */
static void trows_apart(join_tables *t, join_tables *mine, join_id_rec *ids) {
    trows_set(2, 0, "10"); /* a part less */
    trows_set(3, 2, "014"); /* another part */
    join_admit_rows(t, mine);
    assert(trows_is(2, 0, "10") && trows_is(3, 2, "014") && join_rows.apart == 2 && !join_rows.other);
    trows_set(3, 2, "012");
    t->rows[2] = 0; /* a part named three times */
    join_admit_rows(t, mine);
    assert(trows_is(3, 2, "012") && join_rows.apart == 2 && !join_rows.other);
    ++mine->ids; /* no such ship here */
    --mine->nids;
    join_admit_rows(t, mine);
    assert(join_rows.missing == 1);
    --mine->ids;
    ++mine->nids;
    trows_set(0, 0, "350"); /* a part without a name: left as it is on both */
    trows_session(t, ids, 1);
    assert(join_rows.unnamed == 2 && t->nrows == 7 && join_rows_whole(t->rows, t->nrows));
    trows_set(2, 0, "530");
    trows_set(2, 1, "54");
    join_admit_rows(t, mine);
    assert(trows_is(2, 0, "530") && trows_is(2, 1, "54") && join_rows.unnamed == 2);
}
/* No room: the host names nothing any more and says from which ship on; the joiner leaves those alone. */
static void trows_full(join_tables *t, const join_tables *mine, join_id_rec *ids) {
    uint32_t cap = JOIN_ROWS_WORDS;
    trows_set(0, 0, "310");
    trows_session(t, ids, 0);
    free(t->rows);
    t->rows = malloc((size_t)cap * 8u);
    assert(t->rows);
    for (unsigned room = 4; room < 6u; room++) { /* a word too few, then just enough */
        t->nrows = JOIN_ROWS_WORDS - room;
        const uint32_t at = t->nrows, n = join_rows_take((unsigned char *)trows_place(0, 0));
        const int in = join_rows_save(t, &cap, 0x62u, JOIN_ROWS_PLACE(JOIN_TURN_TURRETS, 0), n);
        assert(n == 3 && in == (room == 5u) && t->nrows == at + 2u + (unsigned)in && t->rows[at] == 0x62u);
        assert((t->rows[at + 1u] == JOIN_ROWS_FULL) == !in);
    }
    t->rows[0] = 0x62u;
    t->rows[1] = JOIN_ROWS_FULL;
    t->nrows = 2;
    trows_set(2, 0, "310");
    trows_set(2, 1, "54");
    trows_set(3, 2, "210"); /* the ship before: not named, so by ascending ID */
    join_admit_rows(t, mine);
    assert(trows_is(2, 0, "310") && trows_is(2, 1, "54") && trows_is(3, 2, "012"));
    assert(join_rows.over == 2 && join_rows.other == 1 && !join_rows.listed && !join_rows.missing);
}
/* The ships in a zone, highway, sector, cluster and the galaxy: in the order they came, not the load's. */
static void trows_spaces(join_tables *t, const join_tables *mine, join_id_rec *ids) {
    static const uint32_t vt[] = {0x2b66080u, 0x2b091e0u, 0x2b1ea48u, 0x2aa2498u, 0x2b15e38u};
    for (unsigned i = 0; i < sizeof(vt) / sizeof(vt[0]); i++) {
        void *const vtable = X4P(vt[i]);
        trows_make();
        memcpy(trows_object[0], &vtable, 8);
        memcpy(trows_object[2], &vtable, 8);
        trows_set(0, 3, "2.01"); /* 2 was there first */
        trows_set(0, 0, "10");   /* the seventh kind of a space is not its weapons */
        trows_set(2, 3, "012");
        trows_set(2, 0, "01");
        trows_session(t, ids, 0);
        assert(join_rows.listed == 2 && !join_rows.unnamed && join_rows_whole(t->rows, t->nrows));
        join_admit_rows(t, mine);
        assert(trows_is(2, 3, "201") && trows_is(2, 0, "10") && join_rows.other == 2);
        assert(join_rows.spaces == 2 && join_rows.ships == 1 && !join_rows.weapons && !join_rows.nfirst);
        assert(!join_rows.apart && !join_rows.missing && !join_rows.bare);
    }
    trows_set(2, 3, "01"); /* a ship less: left as it is, and named */
    join_admit_rows(t, mine);
    assert(trows_is(2, 3, "01") && join_rows.apart == 1 && join_rows.bare == 0x62u && !join_rows.ships);
}
static void test_join_rows(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    join_id_rec here[2] = {{.runtime = 0x904u, .portable = 0x61u}, {.runtime = 0x903u, .portable = 0x62u}};
    join_id_rec ids[2u + 2u * TROWS_PARTS];
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    mine.ids = here;
    mine.nids = 2;
    join_world_find = trows_find;
    join_world_map = trows_object;
    join_key = trows_key;
    trows_make();
    trows_whole(&t, &mine, ids);
    trows_apart(&t, &mine, ids);
    trows_full(&t, &mine, ids);
    trows_spaces(&t, &mine, ids);
    trows_make();
    free(t.rows);
    join_world_find = find;
    join_world_map = map;
    join_key = key;
    printf("join rows: a ship's parts and a sector's ships stand in the session's order PASS\n");
}
/* The package: whole; then longer than it is, a place twice, no ship, one part alone, a place that is none,
 * the mark before the end. */
static void test_join_golden_rows(const join_tables *t, size_t plain) {
    static const uint64_t kept[9] = {0x31, JOIN_ROWS_PLACE(6, 0) | 2ull << 32u, 0x1,
                                     0x31, JOIN_ROWS_PLACE(6, 1),               0x32,
                                     JOIN_ROWS_PLACE(2, 0),                     0x33, JOIN_ROWS_FULL};
    static const struct {
        unsigned at;
        uint64_t word;
    } wrong[7] = {{0, 0x31}, {6, JOIN_ROWS_PLACE(2, 0) | 9ull << 32u}, {4, JOIN_ROWS_PLACE(6, 0)},
                  {0, 0},    {1, JOIN_ROWS_PLACE(6, 0) | 1ull << 32u},    {2, 0x2},
                  {4, JOIN_ROWS_FULL}};
    uint64_t words[9];
    join_tables r = *t;
    r.rows = words;
    r.nrows = 9;
    for (unsigned bad = 0; bad < 7u; bad++) {
        join_tables rr;
        const char *rw;
        join_buf rb = {0};
        memcpy(words, kept, sizeof(words));
        words[wrong[bad].at] = wrong[bad].word;
        assert(join_package_build(&r, &rb) &&
               rb.size == plain + strlen(JOIN_TEXT_ROWS) + 2u + 2u * sizeof(words));
        const int read = join_package_parse(rb.data, rb.size, &rr, &rw);
        assert(read == !bad && !strcmp(rw, bad ? "rows_shape" : "ok"));
        assert(bad || (rr.nrows == 9 && !memcmp(rr.rows, kept, sizeof(kept))));
        join_tables_free(&rr);
        free(rb.data);
    }
}
