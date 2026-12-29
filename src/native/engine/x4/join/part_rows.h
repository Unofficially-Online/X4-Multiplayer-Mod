/* The order of a ship's parts, and of the ships in a sector. X4 keeps rows of all the parts below a ship or
 * station, one for each kind (weapons, docked ships, ..) and depth, in the order they were added; a fight
 * nobody sees throws one die for each weapon in that order. A load adds them in the save's: behind a late join
 * the dice met other weapons. Zones, sectors, clusters and the galaxy keep such rows of the ships in them; a
 * field that harms the ships in it throws its dice ship after ship in the sector's.
 * The host names every row that does not stand by ascending portable ID (records.h, ROWS; many in a new
 * world); the joiner puts those so and all others by ascending ID. Crash notes JOIN_ROWS_SAVED listed=,
 * words= (of 1,048,576), unnamed= and over= (left as they are); JOIN_ROWS other= rows in another order
 * here, above 0 = the case this is for, weapons= those of weapons, first= their ships, spaces= those of a
 * space, ships= of these the rows of ships, apart= other parts, missing= no such row, bare= the first space
 * whose ships were left as they are.
 * Included by session/join/join_world_parts.h only. History: docs/native/history/join_world.md */
#define JOIN_ROWS_KINDS 32u  /* our bound; a station has 12, the galaxy 24 */
#define JOIN_ROWS_DEPTHS 64u /* our bound */
#define JOIN_ROWS_NEXT 0x18u /* a row: first, last, room, the same kind one deeper */
#define JOIN_ROWS_FIRST 6u
#define JOIN_ROWS_SHIPS 0u /* a space's row of ships */
#ifndef X4MP_RUST_JOIN_WORLD
static int join_id_portable_cmp(const void *a, const void *b); /* in the second half */
static struct {
    uint32_t rows, listed, words, unnamed, over, other, weapons, spaces, ships, apart, missing, nfirst;
    uint64_t first[JOIN_ROWS_FIRST], bare;
} join_rows; /* the rows' numbers */
typedef struct {
    uint64_t portable;
    unsigned char *part;
} join_rows_part;
/* Whose rows: a ship or station, or a space (U::Zone, U::Highway, U::Sector, U::Cluster, U::Galaxy). */
typedef struct {
    uint64_t portable;
    int space;
} join_rows_owner;
static const uint32_t join_rows_space_vt[] = {0x2b66080u, 0x2b091e0u, 0x2b1ea48u, 0x2aa2498u, 0x2b15e38u};
/* One row: its places that hold a part, and the parts. A PC gathers or puts in order, never both at once. */
static unsigned char **join_rows_at[JOIN_ROWS_MOST];
static join_rows_part join_rows_has[JOIN_ROWS_MOST], join_rows_up[JOIN_ROWS_MOST];

static void join_rows_note(const char *name, int joiner) {
    char row[440];
    int n = snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE %s rows=%u listed=%u words=%u unnamed=%u over=%u", name,
                     join_rows.rows, join_rows.listed, join_rows.words, join_rows.unnamed, join_rows.over);
    if (joiner) {
        n += snprintf(row + n, sizeof(row) - (size_t)n,
                      " other=%u weapons=%u spaces=%u ships=%u apart=%u missing=%u bare=%llx first=",
                      join_rows.other, join_rows.weapons, join_rows.spaces, join_rows.ships, join_rows.apart,
                      join_rows.missing, (unsigned long long)join_rows.bare);
        for (uint32_t i = 0; i < join_rows.nfirst; i++) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%s%llx", i ? "," : "",
                          (unsigned long long)join_rows.first[i]);
        }
    }
    n += snprintf(row + n, sizeof(row) - (size_t)n, "\r\n");
    crash_note_write(row, n);
}
/* The kinds of a ship, a station or a space: how many and where, 0 none. */
static uint32_t join_rows_kinds(unsigned char *object, unsigned char **kinds, int *space) {
    unsigned char *parts = NULL, *ends[2] = {NULL, NULL};
    *space = object && join_shoot_rva(object, join_rows_space_vt,
                                      sizeof(join_rows_space_vt) / sizeof(join_rows_space_vt[0])) != 0;
    if (!object ||
        (!*space && !join_shoot_rva(object, join_missiles_vt,
                                    sizeof(join_missiles_vt) / sizeof(join_missiles_vt[0]))) ||
        !join_read(object + JOIN_TURN_PARTS, &parts, 8) || !parts || !join_read(parts + 8, ends, 16) ||
        !ends[0] || ends[1] < ends[0] || (size_t)(ends[1] - ends[0]) / JOIN_TURN_KIND > JOIN_ROWS_KINDS) {
        return 0;
    }
    *kinds = ends[0];
    return (uint32_t)((size_t)(ends[1] - ends[0]) / JOIN_TURN_KIND);
}
/* The parts of one row into join_rows_at and join_rows_has: how many, JOIN_ROWS_MOST + 1 = too many. */
static uint32_t join_rows_take(unsigned char *row) {
    unsigned char **ends[2] = {NULL, NULL};
    uint32_t n = 0;
    if (!join_read(row, ends, 16) || !ends[0] || ends[1] < ends[0]) {
        return 0;
    }
    for (unsigned char **at = ends[0]; at < ends[1]; at++) {
        unsigned char *part = NULL;
        if (!join_read(at, &part, 8) || !part) {
            continue; /* the place of a part that is gone */
        }
        if (n == JOIN_ROWS_MOST) {
            return n + 1u;
        }
        join_rows_at[n] = at;
        join_rows_has[n++].part = part;
    }
    return n;
}
static int join_rows_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_rows_part *)a)->portable, y = ((const join_rows_part *)b)->portable;
    return x < y ? -1 : x > y;
}
/* The parts by ascending ID into join_rows_up; *up: they stood so. 0 = one has no name, or two have one. */
static int join_rows_sort(uint32_t n, int *up) {
    *up = 1;
    for (uint32_t i = 0; i < n; i++) {
        *up &= !i || join_rows_has[i - 1].portable < join_rows_has[i].portable;
        join_rows_up[i] = join_rows_has[i];
    }
    if (!*up) {
        qsort(join_rows_up, n, sizeof(*join_rows_up), join_rows_cmp);
    }
    for (uint32_t i = 0; i < n; i++) {
        if (!join_rows_up[i].portable || (i && join_rows_up[i - 1].portable == join_rows_up[i].portable)) {
            return 0;
        }
    }
    return 1;
}
/* A sum over the names of a row's parts, whatever their order. */
static uint32_t join_rows_sum(uint32_t n) {
    uint64_t sum = 0xcbf29ce484222325ull;
    for (uint32_t i = 0; i < n; i++) {
        sum = (sum ^ join_rows_up[i].portable) * 0x100000001b3ull;
    }
    return (uint32_t)(sum ^ sum >> 32u);
}
static int join_rows_push(join_tables *t, uint32_t *cap, uint64_t ship, uint64_t place) {
    return JOIN_PUSH(t->rows, t->nrows, *cap, ship) && JOIN_PUSH(t->rows, t->nrows, *cap, place);
}
/* One row of the session: nothing when it stands by ascending ID, its head alone when it is left as it is. */
static int join_rows_save(join_tables *t, uint32_t *cap, uint64_t ship, uint64_t place, uint32_t n) {
    int up = 1, named = n <= JOIN_ROWS_MOST;
    for (uint32_t i = 0; i < n && named; i++) {
        uint64_t runtime = 0;
        join_id_rec want = {0};
        const join_id_rec *id = NULL;
        if (join_read(join_rows_has[i].part + 8, &runtime, 8) && runtime) {
            want.runtime = runtime;
            id = bsearch(&want, t->ids, t->nids, sizeof(want), join_id_cmp);
        }
        join_rows_has[i].portable = id ? id->portable : 0;
    }
    named = named && join_rows_sort(n, &up);
    ++join_rows.rows;
    if (named && up) {
        return 1;
    }
    join_rows.unnamed += !named;
    const uint32_t many = named ? n : 0;
    if (t->nrows + 2u + (many + 3u) / 4u + 2u > JOIN_ROWS_WORDS) { /* room for the mark is always left */
        ++join_rows.over;
        (void)join_rows_push(t, cap, ship, JOIN_ROWS_FULL);
        return 0;
    }
    ++join_rows.listed;
    int ok = join_rows_push(t, cap, ship, place | (uint64_t)many << 32u | (many ? join_rows_sum(many) : 0));
    for (uint32_t i = 0; i < many && ok; i++) {
        const join_rows_part *p =
                bsearch(&join_rows_has[i], join_rows_up, n, sizeof(*p), join_rows_cmp);
        ok = i % 4u || JOIN_PUSH(t->rows, t->nrows, *cap, 0);
        if (ok) {
            t->rows[t->nrows - 1u] |= (uint64_t)(p - join_rows_up) << i % 4u * 16u;
        }
    }
    return ok;
}
/* The saver, behind LDC's walk on the same helper: every ship, station and space by portable ID. */
static void join_rows_capture(join_tables *t) {
    uint32_t cap = 0;
    join_id_rec *ids = t->nids ? malloc((size_t)t->nids * sizeof(*ids)) : NULL;
    memset(&join_rows, 0, sizeof(join_rows));
    if (!ids) {
        return;
    }
    memcpy(ids, t->ids, (size_t)t->nids * sizeof(*ids));
    qsort(ids, t->nids, sizeof(*ids), join_id_portable_cmp);
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *kinds = NULL, *object = ids[i].portable ? join_object(ids[i].runtime) : NULL;
        int space;
        const uint32_t many = join_rows_kinds(object, &kinds, &space);
        for (uint32_t k = 0; k < many; k++) {
            unsigned char *row = kinds + (size_t)k * JOIN_TURN_KIND;
            for (uint32_t d = 0; row && d < JOIN_ROWS_DEPTHS; d++) {
                const uint32_t n = join_rows_take(row);
                if (n > 1u && !join_rows_save(t, &cap, ids[i].portable, JOIN_ROWS_PLACE(k, d), n)) {
                    join_rows.words = t->nrows;
                    free(ids);
                    return;
                }
                if (!join_read(row + JOIN_ROWS_NEXT, &row, 8)) {
                    break;
                }
            }
        }
    }
    join_rows.words = t->nrows;
    free(ids);
}
/* The parts of a row in the order of `listed`, the session's record (NULL: by ascending ID). 0 = a part named
 * twice; nothing is written then. */
static int join_rows_put(uint32_t n, const uint64_t *listed, uint32_t *moved) {
    static unsigned char *order[JOIN_ROWS_MOST];
    for (uint32_t i = 0; i < n; i++) {
        join_rows_part *p = &join_rows_up[listed ? listed[2u + i / 4u] >> i % 4u * 16u & 0xffffu : i];
        order[i] = p->part;
        p->part = NULL;
        if (!order[i]) {
            return 0;
        }
    }
    *moved = 0;
    for (uint32_t i = 0; i < n; i++) {
        *moved += (unsigned)join_poke((uintptr_t)join_rows_at[i], &order[i], 8);
    }
    return 1;
}
/* A row that is left as it is. */
static void join_rows_left(const join_rows_owner *whose, uint32_t kind, uint32_t *count) {
    ++*count;
    if (whose->space && kind == JOIN_ROWS_SHIPS && !join_rows.bare) {
        join_rows.bare = whose->portable;
    }
}
/* A row that stood in another order here. */
static void join_rows_moved(const join_rows_owner *whose, uint32_t kind) {
    const uint32_t k = join_rows.nfirst;
    ++join_rows.other;
    if (whose->space) {
        ++join_rows.spaces;
        join_rows.ships += kind == JOIN_ROWS_SHIPS;
        return;
    }
    if (kind == JOIN_TURN_TURRETS) {
        ++join_rows.weapons;
        if (k < JOIN_ROWS_FIRST && (!k || join_rows.first[k - 1u] != whose->portable)) {
            join_rows.first[join_rows.nfirst++] = whose->portable;
        }
    }
}
/* One row here; `listed`: the session's record of it, NULL when it stands by ascending ID there. */
static void join_rows_admit(const join_rows_owner *whose, uint32_t kind, uint32_t n, const uint64_t *listed) {
    const uint32_t there = listed ? JOIN_ROWS_PARTS(listed[1]) : n;
    int up;
    uint32_t moved = 0;
    ++join_rows.rows;
    if (n > JOIN_ROWS_MOST || (listed && !there)) {
        join_rows_left(whose, kind, &join_rows.unnamed);
        return;
    }
    for (uint32_t i = 0; i < n; i++) {
        uint64_t runtime = 0;
        unsigned klass;
        join_rows_has[i].portable =
                join_read(join_rows_has[i].part + 8, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
    }
    if (!join_rows_sort(n, &up)) {
        join_rows_left(whose, kind, &join_rows.unnamed);
        return;
    }
    if (there != n || (listed && (uint32_t)listed[1] != join_rows_sum(n)) ||
        !join_rows_put(n, listed, &moved)) {
        join_rows_left(whose, kind, &join_rows.apart);
        return;
    }
    if (moved) {
        join_rows_moved(whose, kind);
    }
}
static uint32_t join_rows_after(const join_tables *s, uint32_t at) {
    return at + 2u + (JOIN_ROWS_PARTS(s->rows[at + 1u]) + 3u) / 4u;
}
/* The joiner, before TURNS (a place in such a row): every ship, station and space it has, by portable ID as
 * the session's records are. */
static void join_admit_rows(const join_tables *s, const join_tables *mine) {
    uint32_t next = 0, met = 0;
    uint64_t full = UINT64_MAX; /* the first ship there was no room for */
    memset(&join_rows, 0, sizeof(join_rows));
    for (uint32_t at = 0; at < s->nrows; at = join_rows_after(s, at)) {
        const int mark = s->rows[at + 1u] == JOIN_ROWS_FULL;
        full = mark ? s->rows[at] : full;
        join_rows.listed += !mark;
    }
    join_rows.words = s->nrows;
    for (uint32_t i = 0; i < mine->nids; i++) {
        const uint64_t ship = mine->ids[i].portable;
        unsigned char *kinds = NULL, *object = ship ? join_object(mine->ids[i].runtime) : NULL;
        join_rows_owner whose = {ship, 0};
        const uint32_t many = join_rows_kinds(object, &kinds, &whose.space);
        for (uint32_t k = 0; k < many; k++) {
            unsigned char *row = kinds + (size_t)k * JOIN_TURN_KIND;
            for (uint32_t d = 0; row && d < JOIN_ROWS_DEPTHS; d++) {
                const uint64_t place = JOIN_ROWS_PLACE(k, d);
                const uint32_t n = join_rows_take(row);
                while (next < s->nrows &&
                       (s->rows[next] < ship ||
                        (s->rows[next] == ship && s->rows[next + 1u] >> 48u < place >> 48u))) {
                    next = join_rows_after(s, next);
                }
                const int known = next < s->nrows && s->rows[next] == ship &&
                                  s->rows[next + 1u] >> 48u == place >> 48u;
                if (n > 1u && !known && ship >= full) {
                    join_rows_left(&whose, k, &join_rows.over); /* as a load made it */
                } else if (n > 1u) {
                    met += (unsigned)known;
                    join_rows_admit(&whose, k, n, known ? &s->rows[next] : NULL);
                }
                if (!join_read(row + JOIN_ROWS_NEXT, &row, 8)) {
                    break;
                }
            }
        }
    }
    join_rows.missing = join_rows.listed - met;
    join_rows_note("JOIN_ROWS", 1);
}
#endif
