/* The rocks around the players at a late join. X4 keeps a region's rocks as records in the cells of a store
 * around each player; a rock leaves its cell as an object when somebody is near and goes back when nobody is.
 * No save has the cells, and a load leaves the stores empty: a joiner made the records anew, with its own
 * times and turns, so a rock that came out minutes later stood otherwise than the session's
 * (late-walk-look-0296m17t: turned by 72 s of its spin). Now the package has the stores as they stand at T
 * (records.h, CELLS), and the joiner gets them in the admission, before anything asks a cell. The session is
 * only read. Notes JOIN_CELLS_SAVED; JOIN_CELLS: in=1, same=1, missing=0 wanted; lost= areas that are gone,
 * waiting= fields with rocks on their way out at T (0). Included by session/join/join_world_parts.h only.
 * History: docs/native/history/join_world.md */
#define JOIN_CELLS_LAID 1u  /* a store's flags: its entries have their places */
#define JOIN_CELLS_FIRST 2u /* the next pass is its first */
#define JOIN_CELLS_AXIS 21u /* bits of one of an entry's three places in the grid */
/* a rock in a list, in words: next, before, the record */
#define JOIN_CELLS_NODE_WORDS (X4_REGION_RECORD_NODE_SIZE / 8u)
#define JOIN_CELLS_RECORD_AT (X4_OFF_REGION_RECORD_NODE_RECORD / 8u)
#define JOIN_CELLS_OUT 0x78u   /* a field: how many of its rocks are on their way out */
#define JOIN_CELLS_HOLDS 0x40u /* a thing: X4's count of who points to it; behind it 1 none, 2 some */
#define JOIN_CELLS_AREAS 4096u /* our bound, as SPWN's: the resource areas of a sector */
#if !defined(X4MP_RUST_JOIN_WORLD) && !defined(X4MP_RUST_REGION_CAMERA)
static struct {
    uint32_t stores, cells, fields, rocks, unnamed, lost, strays, zones, waiting, missing, emptied;
    int in, same, over;
    const char *why;
} join_cells; /* the rows' numbers */
/* session/join/join/package_read.h, behind this part */
static const uint64_t *join_cells_next(join_cells_cursor *c, uint64_t words);
static int join_cells_whole(const uint64_t *words, uint32_t n);

/* ---- The saver, and the joiner's look at what it has got ---- */

static struct {
    struct {
        const unsigned char *begin, *end;
        uint32_t store, level;
    } range[VIEW_MAX * JOIN_CELLS_LEVELS];
    uint32_t ranges, sectors, areas, cap;
    uint64_t sector[JOIN_CELLS_SECTORS];
    const unsigned char *last; /* the sector whose areas are here */
    uintptr_t area[JOIN_CELLS_AREAS];
} join_cells_note;

static void join_cells_put(join_tables *t, uint64_t word) {
    if (t->ncells >= JOIN_CELLS_WORDS || !JOIN_PUSH(t->cells, t->ncells, join_cells_note.cap, word)) {
        join_cells.over = 1;
    }
}
static uint64_t join_cells_grid(const unsigned char *entry) {
    const uint64_t mask = (1ull << JOIN_CELLS_AXIS) - 1u;
    int32_t at[3];
    memcpy(at, entry, sizeof(at));
    return ((uint64_t)at[0] & mask) | ((uint64_t)at[1] & mask) << JOIN_CELLS_AXIS |
           ((uint64_t)at[2] & mask) << 2u * JOIN_CELLS_AXIS;
}
static void join_cells_store(join_tables *t, unsigned slot, unsigned char *store) {
    const uint64_t holder = rc_fs_holder(store);
    unsigned klass = 0;
    const unsigned flags = (store[X4_OFF_REGION_STORE_GRID_LAID] ? JOIN_CELLS_LAID : 0u) |
                           (store[X4_OFF_REGION_STORE_FIRST_PASS] ? JOIN_CELLS_FIRST : 0u);
    uint32_t levels = 0;
    RC_FS_LEVELS(store, counted) {
        ++levels;
    }
    join_cells_put(t, JOIN_CELLS_STORE(slot, flags, levels));
    join_cells_put(t, holder ? join_key(holder, &klass) : 0);
    levels = 0;
    RC_FS_LEVELS(store, level) {
        const unsigned char *const begin = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN);
        const unsigned char *const end = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_END);
        uint32_t key;
        memcpy(&key, level + X4_OFF_REGION_LEVEL_KEY, 4);
        join_cells_put(t, key | (uint64_t)((size_t)(end - begin) / RC_FS_ENTRY) << 32u);
        for (const unsigned char *e = begin; e < end; e += RC_FS_ENTRY) {
            join_cells_put(t, join_cells_grid(e));
        }
        if (join_cells_note.ranges < VIEW_MAX * JOIN_CELLS_LEVELS) {
            const uint32_t r = join_cells_note.ranges++;
            join_cells_note.range[r].begin = begin;
            join_cells_note.range[r].end = end;
            join_cells_note.range[r].store = join_cells.stores;
            join_cells_note.range[r].level = levels;
        }
        ++levels;
    }
    ++join_cells.stores;
}
/* The number of a sector among the names, from 1; its areas are at hand behind it. 0: it has no name. */
static uint64_t join_cells_sector(unsigned char *sector) {
    uintptr_t v[2];
    const uint64_t name = join_scenes_name(sector);
    uint32_t i = 0;
    while (i < join_cells_note.sectors && join_cells_note.sector[i] != name) {
        ++i;
    }
    if (!name || i == JOIN_CELLS_SECTORS || !join_spwn_areas(sector, v)) {
        return 0;
    }
    if (join_cells_note.last != sector) {
        join_cells_note.areas = (uint32_t)((v[1] - v[0]) / 8u);
        if (!join_read((void *)v[0], join_cells_note.area, v[1] - v[0])) {
            return 0;
        }
        join_cells_note.last = sector;
    }
    if (i == join_cells_note.sectors) {
        join_cells_note.sector[join_cells_note.sectors++] = name;
    }
    return i + 1u;
}
/* A rock's resource area, which X4 knows by its runtime ID: its sector and its place there. An area that is
 * gone is none: X4 finds none either. */
static uint64_t join_cells_area(uint64_t runtime) {
    unsigned char *const area = runtime ? join_spwn_lookup(runtime) : NULL, *sector = NULL;
    if (area && join_spwn_class(area, join_spwn_area_vt, JOIN_SPWN_AREA_VTABLE) &&
        join_read(area + JOIN_SPWN_AREA_SECTOR, &sector, 8)) {
        const uint64_t number = join_cells_sector(sector);
        for (uint32_t i = 0; number && i < join_cells_note.areas; i++) {
            if (join_cells_note.area[i] == (uintptr_t)area) {
                return number << 32u | i;
            }
        }
    }
    join_cells.lost += runtime != 0;
    return 0;
}
static int join_cells_waits(unsigned char *entry, const unsigned char *field) {
    unsigned char *const header = entry + X4_OFF_REGION_CELL_FIELDS_SECOND;
    unsigned char *walk = *(unsigned char **)(entry + X4_OFF_REGION_ENTRY_WAITING_LEFTMOST);
    while (walk != header && *(unsigned char **)(walk + X4_OFF_REGION_ENTRY_FIELD_KEY) != field) {
        walk = rc_fill_next(walk);
    }
    return walk != header;
}
/* One field of a cell with its rocks; 0: no name for it. */
static int join_cells_field(join_tables *t, unsigned char *entry, const unsigned char *node) {
    const unsigned char *const field = *(unsigned char **)(node + X4_OFF_REGION_ENTRY_FIELD_KEY);
    unsigned char *const list = *(unsigned char **)(node + X4_OFF_REGION_ENTRY_FIELD_LIST), *region = NULL;
    const uint32_t at = t->ncells;
    uint64_t rock[JOIN_CELLS_ROCK], out = 0, rocks = 0;
    uintptr_t f[2];
    if (!join_read(field + X4_OFF_REGION_FIELD_REGION, &region, 8) || !join_fobj_fields(region, f)) {
        return 0;
    }
    const uint64_t name = join_scenes_name(region);
    const uint32_t place = join_spwn_index(f, field);
    if (!name || place == UINT32_MAX) {
        return 0;
    }
    join_cells.waiting += join_read(field + JOIN_CELLS_OUT, &out, 8) && out;
    join_cells_put(t, name);
    join_cells_put(t, 0);
    for (unsigned char *r = *(unsigned char **)list; r != list; r = *(unsigned char **)r) {
        memcpy(rock, r + X4_OFF_REGION_RECORD_NODE_RECORD, sizeof(rock));
        rock[JOIN_CELLS_ROCK_AREA] = join_cells_area(rock[JOIN_CELLS_ROCK_AREA]);
        rock[JOIN_CELLS_ROCK - 1u] &= 255u; /* X4's mark; behind it nothing is written */
        for (uint32_t i = 0; i < JOIN_CELLS_ROCK; i++) {
            join_cells_put(t, rock[i]);
        }
        ++rocks;
    }
    if (!join_cells.over) {
        t->cells[at + 1u] = place | rocks << 32u | (join_cells_waits(entry, field) ? JOIN_CELLS_WAITS : 0);
    }
    join_cells.rocks += (uint32_t)rocks;
    ++join_cells.fields;
    return 1;
}
static void join_cells_cell(join_tables *t, unsigned char *entry) {
    unsigned char *const zone = *(unsigned char **)(entry + X4_OFF_REGION_ENTRY_ZONE);
    const uint32_t at = t->ncells;
    uint32_t r = 0, fields = 0;
    while (r < join_cells_note.ranges &&
           (entry < join_cells_note.range[r].begin || entry >= join_cells_note.range[r].end)) {
        ++r;
    }
    const uint64_t name = join_scenes_name(zone);
    if (r == join_cells_note.ranges || !name) {
        *(name ? &join_cells.strays : &join_cells.unnamed) += 1u;
        return;
    }
    join_cells_put(t, 0);
    join_cells_put(t, name);
    for (unsigned char *walk = *(unsigned char **)(entry + X4_OFF_REGION_ENTRY_FIELDS_LEFTMOST);
         walk != entry + X4_OFF_REGION_ENTRY_FIELDS_HEADER; walk = rc_fill_next(walk)) {
        if (join_cells_field(t, entry, walk)) {
            ++fields;
        } else {
            ++join_cells.unnamed;
        }
    }
    if (!join_cells.over) {
        const size_t place = (size_t)(entry - join_cells_note.range[r].begin) / RC_FS_ENTRY;
        t->cells[at] =
                JOIN_CELLS_AT(join_cells_note.range[r].store, join_cells_note.range[r].level, place, fields);
    }
    ++join_cells.cells;
}
static void join_cells_zone(unsigned char *zone, void *count) {
    (void)zone;
    ++*(uint32_t *)count;
}
/* The stores in words, between two steps on the main thread: no pass runs. */
static void join_cells_write(join_tables *t) {
    unsigned char *const g = rc_fs_global_store();
    memset(&join_cells, 0, sizeof(join_cells));
    memset(&join_cells_note, 0, sizeof(join_cells_note));
    join_cells.why = !rc_field_stores ? "off" : !g ? "none" : "-";
    if (*join_cells.why != '-') {
        return;
    }
    for (unsigned i = 0; i < 3u; i++) {
        join_cells_put(t, 0);
    }
    for (unsigned s = 0; s < VIEW_MAX; s++) {
        unsigned char *const store = rc_fs_store_of(s);
        if (store && (!s || rc_fs_owner[s])) {
            join_cells_store(t, s, store);
        }
    }
    rc_fs_kept_zones(join_cells_zone, &join_cells.zones);
    EnterCriticalSection((LPCRITICAL_SECTION)(g + X4_OFF_REGION_STORE_LOCK));
    unsigned char **const end = *(unsigned char ***)(g + X4_OFF_REGION_STORE_ACTIVE_END);
    for (unsigned char **e = *(unsigned char ***)(g + X4_OFF_REGION_STORE_ACTIVE_BEGIN); e < end; e++) {
        join_cells_cell(t, *e);
    }
    LeaveCriticalSection((LPCRITICAL_SECTION)(g + X4_OFF_REGION_STORE_LOCK));
    for (uint32_t i = 0; i < join_cells_note.sectors; i++) {
        join_cells_put(t, join_cells_note.sector[i]);
    }
    if (!join_cells.over) {
        t->cells[0] = join_cells.stores;
        t->cells[1] = join_cells.cells;
        t->cells[2] = join_cells_note.sectors;
    }
    join_cells.why = join_cells.over ? "over" : !join_cells_whole(t->cells, t->ncells) ? "shape" : "-";
    if (*join_cells.why != '-') {
        t->ncells = 0; /* the joiner makes its own, as before */
    }
}
static void join_cells_row(const char *name, uint64_t tick, uint32_t words) {
    const int unlisted = (int)(join_cells.zones - join_cells.cells);
    char row[320];
    const int n = snprintf(
            row, sizeof(row),
            "[X4LAN] NATIVE_GATE %s tick=%llu in=%d same=%d why=%s words=%u stores=%u cells=%u fields=%u "
            "rocks=%u missing=%u unnamed=%u lost=%u strays=%u unlisted=%d waiting=%u emptied=%u\r\n",
            name, (unsigned long long)tick, join_cells.in, join_cells.same, join_cells.why, words,
            join_cells.stores, join_cells.cells, join_cells.fields, join_cells.rocks, join_cells.missing,
            join_cells.unnamed, join_cells.lost, join_cells.strays, unlisted, join_cells.waiting,
            join_cells.emptied);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
static void join_cells_saved(join_tables *t) {
    join_cells_write(t);
    join_cells_row("JOIN_CELLS_SAVED", t->gate.tick, t->ncells);
}

/* ---- The joiner ---- */

static void join_cells_take_native(void *entry, void *field, void *list) {
    ((void (*)(void *, void *, void *))(void *)(X4P(X4_RVA_REGION_ENTRY_TAKE_RECORDS)))(entry, field, list);
}
static void join_cells_clear_native(void *tree) {
    ((void (*)(void *))(void *)(X4P(X4_RVA_REGION_ENTRY_WAITING_CLEAR)))(tree);
}
/* tests replace them: X4 gives a field its rocks in a cell; it empties a tree of waiting fields */
static void (*join_cells_take)(void *, void *, void *) = join_cells_take_native;
static void (*join_cells_clear)(void *) = join_cells_clear_native;

/* A store here, its levels and the session's words for them. */
typedef struct {
    unsigned char *store, *begin[JOIN_CELLS_LEVELS];
    const uint64_t *head, *level[JOIN_CELLS_LEVELS];
    uint32_t levels;
} join_cells_here;
typedef struct {
    const join_tables *s, *mine;
    join_cells_cursor words;
    join_cells_here store[VIEW_MAX];
    uintptr_t areas[JOIN_CELLS_SECTORS][2];
    uint64_t *list; /* X4's own empty list: each call gives one back, the next field's rocks go into it */
} join_cells_admission;

/* A store as this X4 has it, made where it lacks; 0: other levels than the session's. Nothing is written. */
static int join_cells_open(join_cells_cursor *c, join_cells_here *h) {
    h->head = join_cells_next(c, 2);
    const unsigned slot = (unsigned)(h->head[0] & 255u);
    if (slot && !rc_fs_store[slot]) {
        rc_fs_store[slot] = rc_fs_new();
    }
    h->store = rc_fs_store_of(slot);
    if (!h->store) {
        return 0;
    }
    RC_FS_LEVELS(h->store, level) {
        unsigned char *const begin = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN);
        unsigned char *const end = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_END);
        uint32_t key;
        memcpy(&key, level + X4_OFF_REGION_LEVEL_KEY, 4);
        const uint64_t *const w = h->levels < h->head[0] >> 32u ? join_cells_next(c, 1) : NULL;
        if (!w || (uint32_t)*w != key || *w >> 32u != (size_t)(end - begin) / RC_FS_ENTRY) {
            return 0;
        }
        (void)join_cells_next(c, *w >> 32u);
        h->begin[h->levels] = begin;
        h->level[h->levels++] = w;
    }
    return h->levels == h->head[0] >> 32u;
}
/* No store holds anything: a load leaves them so. What is there all the same goes by X4's own unload. */
static void join_cells_empty(void) {
    const rc_fs_store_fn unload =
            rc_fs_unload_test ? rc_fs_unload_test : (rc_fs_store_fn)(void *)(X4P(RC_FS_STORE_UNLOAD));
    for (unsigned s = 0; s < VIEW_MAX; s++) {
        unsigned char *const store = rc_fs_store_of(s);
        uint32_t full = 0;
        if (!store) {
            continue;
        }
        RC_FS_LEVELS(store, level) {
            const unsigned char *const end = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_END);
            for (const unsigned char *e = *(unsigned char **)(level + X4_OFF_REGION_LEVEL_ENTRIES_BEGIN);
                 e < end; e += RC_FS_ENTRY) {
                full += *(void *const *)(e + X4_OFF_REGION_ENTRY_ZONE) != NULL;
            }
        }
        if (full) {
            unload(store);
            ++join_cells.emptied;
        }
        if (s) {
            rc_fs_owner[s] = NULL;
        }
    }
}
static void join_cells_place(unsigned char *entry, uint64_t word) {
    int32_t at[3];
    for (unsigned i = 0; i < 3u; i++) { /* the sign comes back by the shift */
        const uint32_t top = (uint32_t)(word >> i * JOIN_CELLS_AXIS) << (32u - JOIN_CELLS_AXIS);
        at[i] = (int32_t)top >> (32u - JOIN_CELLS_AXIS);
    }
    memcpy(entry, at, sizeof(at));
}
/* The grid and whom the store is for. */
static void join_cells_lay(const join_cells_admission *a, const join_cells_here *h) {
    const unsigned slot = (unsigned)(h->head[0] & 255u), flags = (unsigned)(h->head[0] >> 8u & 255u);
    unsigned char *const cluster = h->head[1] ? join_fobj_region(a->s, a->mine, h->head[1]) : NULL;
    uint64_t runtime = 0;
    for (uint32_t l = 0; l < h->levels; l++) {
        for (uint64_t e = 0; e < h->level[l][0] >> 32u; e++) {
            join_cells_place(h->begin[l] + e * RC_FS_ENTRY, h->level[l][1u + e]);
        }
    }
    join_cells.missing += (h->head[1] && !cluster) || (cluster && !join_read(cluster + 8, &runtime, 8));
    memcpy(h->store + X4_OFF_REGION_STORE_HOLDER, &runtime, 8);
    h->store[X4_OFF_REGION_STORE_GRID_LAID] = (flags & JOIN_CELLS_LAID) != 0;
    h->store[X4_OFF_REGION_STORE_FIRST_PASS] = (flags & JOIN_CELLS_FIRST) != 0;
    if (slot) {
        rc_fs_owner[slot] = h->store; /* in use; the next pass writes its view point there */
    }
}
/* A cell takes its zone, as X4's generation does (0xee7ce0): one more keeps a pointer to it, a temporary zone
 * is held, and the cell goes on X4's list. */
static void join_cells_enter(unsigned char *entry, unsigned char *zone, uint32_t level) {
    volatile LONG *const holds = (volatile LONG *)(zone + JOIN_CELLS_HOLDS);
    unsigned char *const g = rc_fs_global_store();
    InterlockedCompareExchange(holds + 1, 2, 1);
    InterlockedIncrement(holds);
    if (join_zref_temporary(zone)) {
        join_zref_add(zone);
    }
    memcpy(entry + X4_OFF_REGION_ENTRY_LEVEL, &level, 4);
    *(unsigned char *volatile *)(entry + X4_OFF_REGION_ENTRY_ZONE) = zone;
    EnterCriticalSection((LPCRITICAL_SECTION)(g + X4_OFF_REGION_STORE_LOCK));
    rc_fs_list(g, entry);
    LeaveCriticalSection((LPCRITICAL_SECTION)(g + X4_OFF_REGION_STORE_LOCK));
}
static uint64_t join_cells_area_here(const join_cells_admission *a, uint64_t named) {
    const uint32_t sector = (uint32_t)(named >> 32u);
    unsigned char *area = NULL;
    uint64_t runtime = 0;
    if (sector && (uint32_t)named < (a->areas[sector - 1u][1] - a->areas[sector - 1u][0]) / 8u &&
        join_read((void *)(a->areas[sector - 1u][0] + 8u * (uint32_t)named), &area, 8) &&
        join_spwn_class(area, join_spwn_area_vt, JOIN_SPWN_AREA_VTABLE)) {
        (void)join_read(area + 8, &runtime, 8);
    }
    join_cells.missing += sector && !runtime;
    return runtime;
}
/* The rocks of one field in a list of X4's own, which the field takes in this cell. */
static void join_cells_rocks(join_cells_admission *a, unsigned char *entry, const uint64_t *field,
                             const uint64_t *rock, uint32_t rocks) {
    unsigned char *const region = join_fobj_region(a->s, a->mine, field[0]), *here = NULL;
    uintptr_t f[2];
    uint64_t *last = a->list, swap[2] = {(uintptr_t)a->list, 0};
    if (!join_fobj_fields(region, f) || (uint32_t)field[1] >= (f[1] - f[0]) / 8u ||
        !join_read((void *)(f[0] + 8u * (uint32_t)field[1]), &here, 8) || !here || !a->list) {
        ++join_cells.missing;
        return;
    }
    for (; swap[1] < rocks; swap[1]++, rock += JOIN_CELLS_ROCK) {
        uint64_t *const node = join_fobj_alloc(X4_REGION_RECORD_NODE_SIZE);
        if (!node) {
            ++join_cells.missing;
            break;
        }
        memset(node, 0, JOIN_CELLS_NODE_WORDS * sizeof(*node));
        memcpy(node + JOIN_CELLS_RECORD_AT, rock, JOIN_CELLS_ROCK * sizeof(*node));
        node[JOIN_CELLS_RECORD_AT + JOIN_CELLS_ROCK_AREA] =
                join_cells_area_here(a, rock[JOIN_CELLS_ROCK_AREA]);
        node[0] = (uintptr_t)a->list;
        node[1] = (uintptr_t)last;
        last[0] = (uintptr_t)node;
        last = node;
    }
    a->list[1] = (uintptr_t)last;
    join_cells_take(entry, here, swap);
    a->list = swap[1] ? NULL : (uint64_t *)(uintptr_t)swap[0];
}
/* One cell: its zone, then the fields that wait for nothing; X4 lets every field wait whose rocks can have a
 * resource area, so that is taken back before the ones that do. */
static void join_cells_fill(join_cells_admission *a) {
    const uint64_t *const cell = join_cells_next(&a->words, 2);
    const join_cells_here *const h = &a->store[JOIN_CELLS_AT_STORE(cell[0])];
    const uint32_t level = JOIN_CELLS_AT_LEVEL(cell[0]);
    unsigned char *const entry = h->begin[level] + (size_t)JOIN_CELLS_AT_ENTRY(cell[0]) * RC_FS_ENTRY;
    unsigned char *zone = join_object(join_runtime_of(a->mine, cell[1]));
    const join_cells_cursor fields = a->words;
    if (zone && *(void **)(entry + X4_OFF_REGION_ENTRY_ZONE)) {
        zone = NULL; /* named twice */
    }
    join_cells.missing += !zone;
    if (zone) {
        join_cells_enter(entry, zone, (uint32_t)h->level[level][0]);
    }
    for (uint64_t waits = 0; waits < 2u; waits++) {
        a->words = fields;
        for (uint32_t i = 0; i < JOIN_CELLS_AT_FIELDS(cell[0]); i++) {
            const uint64_t *const field = join_cells_next(&a->words, 2);
            const uint32_t rocks = (uint32_t)((field[1] & ~JOIN_CELLS_WAITS) >> 32u);
            const uint64_t *const rock = join_cells_next(&a->words, (uint64_t)rocks * JOIN_CELLS_ROCK);
            if (zone && field[1] >> 63u == waits) {
                join_cells_rocks(a, entry, field, rock, rocks);
            }
        }
        if (!waits && *(uint64_t *)(entry + X4_OFF_REGION_ENTRY_WAITING_COUNT)) {
            join_cells_clear(entry + X4_OFF_REGION_CELL_FIELDS_SECOND);
        }
    }
}
static int join_cells_into(join_cells_admission *a) {
    static uint64_t *list; /* kept for the next admission */
    const uint64_t *const head = join_cells_next(&a->words, 3);
    join_cells.why = !rc_field_stores ? "off" : !rc_fs_global_store() ? "none" : "-";
    for (uint64_t s = 0; *join_cells.why == '-' && s < head[0]; s++) {
        join_cells.why = join_cells_open(&a->words, &a->store[s]) ? "-" : "levels";
    }
    if (*join_cells.why != '-') {
        return 0;
    }
    if (!list && (list = join_fobj_alloc(X4_REGION_RECORD_NODE_SIZE)) != NULL) {
        list[0] = list[1] = (uintptr_t)list;
    }
    a->list = list;
    join_cells_empty();
    for (uint64_t s = 0; s < head[0]; s++) {
        join_cells_lay(a, &a->store[s]);
    }
    for (uint64_t i = 0; i < head[2]; i++) {
        (void)join_spwn_areas(join_fobj_region(a->s, a->mine, a->s->cells[a->s->ncells - head[2] + i]),
                              a->areas[i]);
    }
    for (uint64_t i = 0; i < head[1]; i++) {
        join_cells_fill(a);
    }
    list = a->list;
    return 1;
}
/* The stores as they stand here, word by word beside the session's. */
static void join_cells_again(const join_tables *s) {
    const uint32_t missing = join_cells.missing, emptied = join_cells.emptied;
    join_tables now;
    memset(&now, 0, sizeof(now));
    join_cells_write(&now);
    join_cells.same = now.ncells == s->ncells && !memcmp(now.cells, s->cells, 8u * (size_t)now.ncells);
    join_cells.in = 1;
    join_cells.missing = missing;
    join_cells.emptied = emptied;
    free(now.cells);
}
/* Before the zones' holds, which count the cells' (admit/world.h). The MoveWorker and the region thread
 * stand, and no region step runs until the admission ends. Then the stores are read once more as the saver
 * reads them: same=1, word for word the session's. */
static void join_admit_cells(const join_tables *s, const join_tables *mine) {
    static join_cells_admission a;
    memset(&join_cells, 0, sizeof(join_cells));
    memset(&a, 0, sizeof(a));
    a.s = s;
    a.mine = mine;
    a.words.w = s->cells;
    a.words.n = s->ncells;
    join_cells.why = "nothing";
    if (s->ncells && join_cells_into(&a)) {
        join_cells_again(s);
    }
    join_cells_row("JOIN_CELLS", s->gate.tick, s->ncells);
}
/* Behind the joiner's own passes of T (session/join/join/admit.h): X4 has gone over the cells once more, as
 * at the session in T, and that must leave them as they are. Row JOIN_CELLS_RAN, same=1 wanted. */
static void join_cells_ran(const join_tables *s) {
    if (join_cells.in) {
        join_cells_again(s);
        join_cells_row("JOIN_CELLS_RAN", s->gate.tick, s->ncells);
    }
}
#else /* the region camera in Rust has no such look into its stores */
static void join_cells_saved(join_tables *t) {
    (void)t;
}
#ifndef X4MP_RUST_JOIN_WORLD
static void join_admit_cells(const join_tables *s, const join_tables *mine) {
    (void)s;
    (void)mine;
}
#endif
static void join_cells_ran(const join_tables *s) {
    (void)s;
}
#endif
