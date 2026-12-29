/* CELLS (x4/join/rock_cells.h): a joiner gets the rocks around the players as they stand at the session. Two
 * stores of one level, X4's calls by stand-ins. Included by session/join/tests/test_join.h only. */
#define TCELL_IMAGE 0x6fa9000u
#define TCELL_ENTRIES 3u
#define TCELL_FIELDS 2u
#define TCELL_ID 0xb00u /* runtime IDs: zone 0 and 1, then these */
#define TCELL_REGION (TCELL_ID + 2u)
#define TCELL_SECTOR (TCELL_ID + 3u)
#define TCELL_CLUSTER (TCELL_ID + 4u)
#define TCELL_AREA (TCELL_ID + 5u) /* no component: only the areas' own look-up finds it */
#define TCELL_NAMES 5u
#define TCELL_NAMED 0x9000u /* a portable ID is the runtime ID and this */
static struct {
    unsigned char manager[0x200], thing[TCELL_NAMES][0x480], area[0x80], field[TCELL_FIELDS][0xa0];
    unsigned char zone_macro[0x20], zone_data[0x540];
    void *fields[TCELL_FIELDS], *areas[2], *listed[16];
    unsigned holds, clears, unloads;
} tcell;

static void tcell_put(void *at, const void *value) {
    memcpy(at, &value, sizeof(value));
}
static void *tcell_find(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    if (runtime == TCELL_AREA) {
        return mode ? NULL : tcell.area;
    }
    return runtime >= TCELL_ID && runtime < TCELL_ID + TCELL_NAMES ? tcell.thing[runtime - TCELL_ID] : NULL;
}
static uint64_t tcell_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    return runtime ? runtime + TCELL_NAMED : 0;
}
static void *tcell_alloc(size_t n) {
    return calloc(1, n);
}
static void tcell_hold(unsigned char *zone) {
    assert(zone == tcell.thing[1]); /* the temporary one alone */
    ++tcell.holds;
}
/* A tree of X4's: the header with its root, first and count behind it; here every node to the right. */
static unsigned char *tcell_node(unsigned char *header, const void *key) {
    unsigned char *const node = calloc(1, 0x40), *last = *(unsigned char **)(header + 8);
    assert(node);
    while (last && *(void **)(last + 0x10)) {
        last = *(unsigned char **)(last + 0x10);
    }
    tcell_put(node, last ? last : header);
    tcell_put(last ? last + 0x10 : header + 8, node);
    if (!last) {
        tcell_put(header + 0x20, node);
    }
    ++*(uint64_t *)(header + 0x28);
    tcell_put(node + X4_OFF_REGION_ENTRY_FIELD_KEY, key);
    return node;
}
static void tcell_clear(void *tree) {
    unsigned char *const header = tree;
    ++tcell.clears;
    tcell_put(header + 8, NULL);
    tcell_put(header + 0x20, header);
    *(uint64_t *)(header + 0x28) = 0;
}
/* X4's: the node with an empty list, the lists swapped, and every field waits for its areas. */
static void tcell_take(void *entry, void *field, void *list) {
    unsigned char *const e = entry, *const node = tcell_node(e + X4_OFF_REGION_CELL_FIELDS, field);
    uint64_t *const fresh = calloc(1, X4_REGION_RECORD_NODE_SIZE), *const swap = list;
    assert(fresh && *(void **)(e + X4_OFF_REGION_ENTRY_ZONE));
    fresh[0] = fresh[1] = (uintptr_t)fresh;
    memcpy(node + X4_OFF_REGION_ENTRY_FIELD_LIST, swap, 16);
    swap[0] = (uintptr_t)fresh;
    swap[1] = 0;
    (void)tcell_node(e + X4_OFF_REGION_CELL_FIELDS_SECOND, field);
}
static void tcell_store(unsigned char *store) {
    unsigned char *const level = calloc(1, 0x40), *const entries = calloc(TCELL_ENTRIES, RC_FS_ENTRY);
    const int32_t key = 4;
    assert(level && entries);
    tcell_put(store, store);
    tcell_put(store + 8, level);
    tcell_put(store + X4_OFF_REGION_STORE_LEVELS_LEFTMOST, level);
    tcell_put(level, store);
    memcpy(level + X4_OFF_REGION_LEVEL_KEY, &key, 4);
    tcell_put(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN, entries);
    tcell_put(level + X4_OFF_REGION_LEVEL_ENTRIES_END, entries + TCELL_ENTRIES * RC_FS_ENTRY);
    for (unsigned i = 0; i < TCELL_ENTRIES; i++) {
        tcell_clear(entries + i * RC_FS_ENTRY + X4_OFF_REGION_CELL_FIELDS);
        tcell_clear(entries + i * RC_FS_ENTRY + X4_OFF_REGION_CELL_FIELDS_SECOND);
    }
}
static void *tcell_new(void *store) {
    tcell_store(store);
    return store;
}
/* As X4's: the cells stay where they lie, each without a field and a zone; the list is empty. */
static void tcell_unload(void *store) {
    unsigned char *const level = RC_FS_FIRST(store);
    unsigned char *e = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN);
    ++tcell.unloads;
    for (unsigned i = 0; i < TCELL_ENTRIES; i++, e += RC_FS_ENTRY) {
        tcell_clear(e + X4_OFF_REGION_CELL_FIELDS);
        tcell_clear(e + X4_OFF_REGION_CELL_FIELDS_SECOND);
        tcell_put(e + X4_OFF_REGION_ENTRY_ZONE, NULL);
    }
    tcell_put(tcell.manager + 0xa8, tcell.listed);
}
static unsigned char *tcell_entry(unsigned slot, unsigned i) {
    unsigned char *const level = RC_FS_FIRST(rc_fs_store_of(slot));
    return *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN) + i * RC_FS_ENTRY;
}
/* The stores as a load leaves them: X4's own alone, nothing in it. */
static void tcell_load(void) {
    tcell_store(tcell.manager + 0x60);
    memset(tcell.manager + 0x60 + X4_OFF_REGION_STORE_HOLDER, 0, 16);
    tcell_put(tcell.manager + 0xa0, tcell.listed);
    tcell_put(tcell.manager + 0xa8, tcell.listed);
    tcell_put(tcell.manager + 0xb0, tcell.listed + 16);
    memset(rc_fs_store, 0, sizeof(rc_fs_store));
    memset(rc_fs_owner, 0, sizeof(rc_fs_owner));
    tcell.holds = tcell.clears = tcell.unloads = 0;
}
/* A cell of the session: rocks of a field in it, the first of them in a resource area. */
static void tcell_rocks(unsigned char *entry, unsigned field, unsigned rocks, int waits) {
    uint64_t *const list = calloc(1, X4_REGION_RECORD_NODE_SIZE);
    uint64_t *last = list, swap[2] = {(uintptr_t)list, rocks};
    assert(list);
    list[0] = (uintptr_t)list; /* a list of X4's without a rock points to itself */
    for (unsigned r = 0; r < rocks; r++) {
        uint64_t *const node = calloc(1, X4_REGION_RECORD_NODE_SIZE);
        const float place[4] = {100.5f + (float)r, -3.25f, 7.0f, NAN}; /* X4 leaves the fourth */
        const double when = 3000.125 + r;
        assert(node);
        memcpy(node + JOIN_CELLS_RECORD_AT, place, sizeof(place));
        memcpy(node + JOIN_CELLS_RECORD_AT + JOIN_CELLS_ROCK_TIME, &when, 8);
        node[JOIN_CELLS_RECORD_AT + JOIN_CELLS_ROCK_AREA] = r ? 0 : TCELL_AREA;
        node[JOIN_CELLS_RECORD_AT + JOIN_CELLS_ROCK - 1u] = r == 1u;
        node[0] = (uintptr_t)list;
        node[1] = (uintptr_t)last;
        last[0] = (uintptr_t)node;
        last = node;
    }
    list[1] = (uintptr_t)last;
    tcell_take(entry, tcell.field[field], swap);
    if (!waits) {
        tcell_clear(entry + X4_OFF_REGION_CELL_FIELDS_SECOND);
    }
}
static void tcell_cell(unsigned slot, unsigned entry, unsigned zone) {
    unsigned char *const e = tcell_entry(slot, entry);
    const int32_t key = 4;
    tcell_put(e + X4_OFF_REGION_ENTRY_ZONE, tcell.thing[zone]);
    memcpy(e + X4_OFF_REGION_ENTRY_LEVEL, &key, 4);
    rc_fs_list(tcell.manager + 0x60, e);
}
/* The session: X4's store and view point 2's (slot 2), cells of both on the list out of the grid's order. */
static void tcell_session(void) {
    const uint64_t cluster = TCELL_CLUSTER;
    tcell_load();
    rc_fs_store[2] = calloc(1, 0x100);
    assert(rc_fs_store[2]);
    tcell_store(rc_fs_store[2]);
    rc_fs_owner[2] = tcell.thing[0];
    for (unsigned s = 0; s <= 2u; s += 2u) {
        memcpy(rc_fs_store_of(s) + X4_OFF_REGION_STORE_HOLDER, &cluster, 8);
        rc_fs_store_of(s)[X4_OFF_REGION_STORE_GRID_LAID] = 1;
        for (unsigned i = 0; i < TCELL_ENTRIES; i++) {
            const int32_t at[3] = {(int32_t)i - 7, -(int32_t)s, 900000};
            memcpy(tcell_entry(s, i), at, sizeof(at));
        }
    }
    rc_fs_store[2][X4_OFF_REGION_STORE_FIRST_PASS] = 1;
    tcell_cell(2, 1, 1);
    tcell_rocks(tcell_entry(2, 1), 0, 3, 0);
    tcell_cell(0, 2, 0);
    tcell_rocks(tcell_entry(0, 2), 1, 2, 1);
    tcell_rocks(tcell_entry(0, 2), 0, 0, 1);
    tcell_cell(0, 0, 0);
}
/* What the joiner has: the lists, the zones' holds, the waiting fields, X4's list in the session's order. */
static void tcell_got(const join_tables *t, const join_tables *mine) {
    const int32_t at[3] = {-6, -2, 900000};
    tcell_load();
    join_admit_cells(t, mine);
    assert(join_cells.in && join_cells.same && !join_cells.missing && !join_cells.emptied && !tcell.unloads);
    assert(rc_fs_store[2] && rc_fs_owner[2] && !rc_fs_store[1] && tcell.holds == 1);
    assert(tcell.listed[0] == tcell_entry(2, 1) && tcell.listed[1] == tcell_entry(0, 2) &&
           tcell.listed[2] == tcell_entry(0, 0) && *(void **)(tcell.manager + 0xa8) == tcell.listed + 3);
    assert(!memcmp(tcell_entry(2, 1), at, sizeof(at)) && !*(uint64_t *)(tcell_entry(2, 1) + 0x8c8));
    assert(*(uint64_t *)(tcell_entry(0, 2) + X4_OFF_REGION_ENTRY_WAITING_COUNT) == 2);
    assert(*(volatile LONG *)(tcell.thing[0] + JOIN_CELLS_HOLDS) == 7 && tcell.thing[0][0x44] == 2);
    const uint64_t *const node = *(uint64_t **)(tcell_entry(2, 1) + X4_OFF_REGION_ENTRY_FIELDS_LEFTMOST);
    const uint64_t *const list = (const uint64_t *)node[X4_OFF_REGION_ENTRY_FIELD_LIST / 8u];
    const uint64_t *const rock = (const uint64_t *)list[0];
    assert(node[X4_OFF_REGION_ENTRY_FIELD_KEY / 8u] == (uintptr_t)tcell.field[0]);
    assert(rock[JOIN_CELLS_RECORD_AT + JOIN_CELLS_ROCK_AREA] == TCELL_AREA);
    assert(((const uint64_t *)rock[0])[1] == (uintptr_t)rock && list[1] != list[0]);
    join_cells_ran(t);
    assert(join_cells.same);
    *(uint64_t *)(tcell_entry(0, 0) + X4_OFF_REGION_ENTRY_ZONE) = 0; /* X4's pass gave a cell up */
    tcell_put(tcell.manager + 0xa8, tcell.listed + 2);
    join_cells_ran(t);
    assert(join_cells.in && !join_cells.same && join_cells.cells == 2);
    /* a store that holds something all the same is emptied by X4's own unload */
    tcell_load();
    tcell_cell(0, 1, 0);
    join_admit_cells(t, mine);
    assert(join_cells.in && join_cells.same && join_cells.emptied == 1 && tcell.unloads == 1);
}
/* What goes wrong: a zone this PC has not, another grid, no stores for the players, an empty package. */
static void tcell_fails(join_tables *t, const join_tables *mine) {
    uint64_t *const words = t->cells;
    uint32_t zone = 0;
    while (words[zone] != TCELL_NAMED + TCELL_ID + 1u) {
        ++zone;
    }
    words[zone] += 0x100000u;
    tcell_load();
    join_admit_cells(t, mine);
    assert(join_cells.in && !join_cells.same && join_cells.missing == 1);
    words[zone] -= 0x100000u;
    ++words[5]; /* the level's key */
    tcell_load();
    join_admit_cells(t, mine);
    assert(!join_cells.in && !strcmp(join_cells.why, "levels") && !*(uint64_t *)(tcell.manager + 0xb8));
    --words[5];
    rc_field_stores = 0;
    join_admit_cells(t, mine);
    assert(!join_cells.in && !strcmp(join_cells.why, "off"));
    rc_field_stores = 1;
    t->ncells = 0;
    join_admit_cells(t, mine);
    assert(!join_cells.in && !strcmp(join_cells.why, "nothing"));
}
/* The world: two zones, the second a temporary one, a region with two fields, a sector with two areas. */
static void tcell_world(void) {
    memset(&tcell, 0, sizeof(tcell));
    for (unsigned i = 0; i < TCELL_NAMES; i++) {
        *(uint64_t *)(tcell.thing[i] + 8) = TCELL_ID + i;
        *(uint32_t *)(tcell.thing[i] + JOIN_CELLS_HOLDS) = 5;
        tcell.thing[i][JOIN_CELLS_HOLDS + 4u] = 1;
    }
    tcell_put(tcell.thing[1] + JOIN_ZREF_MACRO, tcell.zone_macro);
    tcell_put(tcell.zone_macro + JOIN_ZREF_DATA, tcell.zone_data);
    tcell.zone_data[JOIN_ZREF_TEMPORARY] = 1;
    for (unsigned f = 0; f < TCELL_FIELDS; f++) {
        tcell.fields[f] = tcell.field[f];
        tcell_put(tcell.field[f] + X4_OFF_REGION_FIELD_REGION, tcell.thing[2]);
    }
    tcell_put(tcell.thing[2], &tcell); /* its class, below */
    tcell_put(tcell.thing[2] + JOIN_FOBJ_FIELDS, tcell.fields);
    tcell_put(tcell.thing[2] + JOIN_FOBJ_FIELDS + 8, tcell.fields + TCELL_FIELDS);
    tcell.areas[1] = tcell.area;
    tcell_put(tcell.area, tcell.area);
    *(uint64_t *)(tcell.area + 8) = TCELL_AREA;
    tcell_put(tcell.area + JOIN_SPWN_AREA_SECTOR, tcell.thing[3]);
    tcell_put(tcell.thing[3] + JOIN_SPWN_SECTOR_AREAS, tcell.areas);
    tcell_put(tcell.thing[3] + JOIN_SPWN_SECTOR_AREAS + 8, tcell.areas + 2);
    InitializeCriticalSection((CRITICAL_SECTION *)(tcell.manager + 0xc8));
}
/* on: the stand-ins for X4 and the names; off: all as it was. */
static void tcell_stand_ins(int on, join_id_rec *here) {
    static join_find_fn find;
    static uint64_t (*key)(uint64_t, unsigned *);
    static unsigned char *prior;
    static void *map;
    static int stores;
    static LONG64 made;
    if (on) {
        made = rc_fs_made;
        find = join_world_find, key = join_key, prior = image, map = join_world_map, stores = rc_field_stores;
        image = VirtualAlloc(NULL, TCELL_IMAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(image);
        tcell_put(X4P(RC_FILL_MANAGER), tcell.manager);
    } else {
        VirtualFree(image, 0, MEM_RELEASE);
        image = prior;
        memset(rc_fs_store, 0, sizeof(rc_fs_store));
        memset(rc_fs_owner, 0, sizeof(rc_fs_owner));
        rc_fs_made = made;
    }
    join_world_find = on ? tcell_find : find;
    join_world_map = on ? here : map;
    join_key = on ? tcell_key : key;
    rc_field_stores = on ? 1 : stores;
    join_fobj_region_vt = on ? (uintptr_t)&tcell : 0;
    join_spwn_area_vt = on ? (uintptr_t)tcell.area : 0;
    join_fobj_alloc = on ? tcell_alloc : join_fobj_alloc_native;
    join_zref_add = on ? tcell_hold : join_zref_add_native;
    join_cells_take = on ? tcell_take : join_cells_take_native;
    join_cells_clear = on ? tcell_clear : join_cells_clear_native;
    rc_fs_new_test = on ? tcell_new : NULL;
    rc_fs_unload_test = on ? tcell_unload : NULL;
}
static void test_join_rock_cells(void) {
    static join_id_rec here[TCELL_NAMES];
    join_tables t, mine;
    memset(&t, 0, sizeof(t));
    memset(&mine, 0, sizeof(mine));
    for (unsigned i = 0; i < TCELL_NAMES; i++) {
        here[i].runtime = TCELL_ID + i;
        here[i].portable = here[i].runtime + TCELL_NAMED;
    }
    mine.ids = here;
    mine.nids = TCELL_NAMES;
    t.gate.tick = 1000;
    tcell_stand_ins(1, here);
    tcell_world();
    tcell_session();
    join_cells_saved(&t);
    assert(!strcmp(join_cells.why, "-") && join_cells.stores == 2 && join_cells.cells == 3);
    assert(join_cells.fields == 3 && join_cells.rocks == 5 && join_cells.zones == 3 && !join_cells.unnamed);
    assert(!join_cells.lost && !join_cells.strays && !join_cells.waiting && t.cells[2] == 1);
    assert(join_cells_whole(t.cells, t.ncells) && !join_cells_whole(t.cells, t.ncells - 1u));
    tcell_got(&t, &mine);
    tcell_fails(&t, &mine);
    free(t.cells);
    tcell_stand_ins(0, NULL);
    printf("join cells: a joiner has the rocks around the players as they stand at the session PASS\n");
}
/* The package: whole; then a word more, a store twice, a cell outside its store, a rock that is nowhere, a
 * sector without a name. plain: t's bytes without it. */
static void test_join_golden_cells(const join_tables *t, size_t plain) {
    const float nowhere = NAN;
    uint64_t words[32] = {1, 1, 1, JOIN_CELLS_STORE(1, JOIN_CELLS_LAID, 1), 0x41, 4u | 2ull << 32u, 7, 8,
                          JOIN_CELLS_AT(0, 0, 1, 1), 0x42, 0x43, 5u | 1ull << 32u};
    const uint32_t n = 12u + JOIN_CELLS_ROCK + 1u;
    uint64_t kept[32];
    join_tables f = *t;
    words[12u + JOIN_CELLS_ROCK_AREA] = 1ull << 32u | 9u;
    words[n - 1u] = 0x44;
    memcpy(kept, words, sizeof(kept));
    f.cells = words;
    for (unsigned bad = 0; bad < 6u; bad++) {
        join_tables fr;
        const char *fw;
        join_buf fb = {0};
        memcpy(words, kept, sizeof(words));
        f.ncells = bad == 1u ? n + 1u : n;
        if (bad == 2u) {
            words[3] = JOIN_CELLS_STORE(VIEW_MAX, 0, 1);
        } else if (bad == 3u) {
            words[8] = JOIN_CELLS_AT(0, 0, 2, 1);
        } else if (bad == 4u) {
            memcpy(&words[12], &nowhere, 4);
        } else if (bad == 5u) {
            words[n - 1u] = 0;
        }
        assert(join_package_build(&f, &fb) &&
               fb.size == plain + strlen(JOIN_TEXT_CELLS) + 2u + 16u * f.ncells);
        const int read = join_package_parse(fb.data, fb.size, &fr, &fw);
        assert(read == !bad && !strcmp(fw, bad ? "cells_shape" : "ok"));
        assert(bad || (fr.ncells == n && !memcmp(fr.cells, kept, 8u * n)));
        join_tables_free(&fr);
        free(fb.data);
    }
}
