#ifdef X4_RUST_BRIDGE
/* ---- A sector's turn in the spread carry (perf/sector_owner/turns.rs) ----
 * While the sector stands still its owner reads it in portions over some steps, compares each object's sum with the one it
 * told last, and writes down what changed, what is gone and what is new. The others take that in some steps later. A
 * sector that has just got its owner is the same on every PC: the owner reads its own sums before the sector goes on. To
 * check, and for a sector that had an owner before, one of the others reads its own sums in the same way and sends them.
 * ATTN stays out: each PC has its own. Included by own_snap.h, which has what a carry in one stop and a turn share.
 * In parts (perf/sector_owner/parts.rs) nothing of it is one go: the sector is listed and what was read is put together in
 * portions, and the piece goes in parts, each of which looks like a whole piece with some lists empty. Each has what changed
 * of some objects, all of each object, and what its engines do. And
 *   the first has the zones to make, and where everything that is told sits: a ship's place is told in the frame of its
 *             zone, and all ships let go before any docks (zone_of.h), so this list is one;
 *   the last  has what is gone. The sums the others have now are the owner's with this one.
 * What fits into one part goes as it always did.
 * An object that changed is told whole, but for a ship's motion solver: 100 KB each, more than all else of the ship together
 * and mostly as it was (MEASURED in m70q-host: 30 of the 81 MB one PC told, 23 of them the same). One that is as it was told
 * last stays out, and the others keep theirs: what is not in a piece is not written. A turn that closes the sector and a
 * brief one leave none out.
 * But the first of the two that close a sector (turns.rs EARLY) tells only the solvers of ships the others have none of. In flight
 * every ship's is another one in each step, and the last turn tells them all in any case, also of a sector that stands: on the
 * others nobody flies by them in between. MEASURED (near17-shots-b, a battle): 44.5 of the 46.7 MB of that first turn were solvers,
 * some 440 of them; it took 45 steps on its way and held its own reading up for 20 more, while a player waited before the sector. */

/* So many parts of a turn have the size the switch says, so many more eight times that, and the others
 * OWN_SNAP_TURN_PART_MOST. THE FAULT (MEASURED, near15-shots): a turn had 22 parts at most, and what was left when all was
 * read went as one. Two battles were in that game. The last part of the first had 12 MB, which took 117 ms on the owner's PC
 * and 83 ms on the other. The next sector had 45 MB of motion solvers alone, some 445 ships: what was left did not fit into
 * the 16 MB a piece may have (pieces.rs ROOM), the owner could not tell the sector, and the game was out of step. */
#define OWN_SNAP_TURN_FEW 22u
#define OWN_SNAP_TURN_PART_MOST (4u << 20)
static uint64_t own_snap_turn_part_most = OWN_SNAP_TURN_PART_MOST; /* (a test has its own) */
/* Parts of a turn at most, but for what is left when all is read. */
#define OWN_SNAP_TURN_PARTS 240u
/* Where the ships of one portion have more than a part's bytes of solvers, so many of its objects are written down at once:
 * all ships of a sector that flies while it is handed over are one portion. */
#define OWN_SNAP_TURN_SLICE 32u
static uint32_t own_snap_turn_slice = OWN_SNAP_TURN_SLICE; /* (a test has its own) */

/* What the others have of a sector: its objects' sums, sorted by key. */
typedef struct {
    uint64_t sector;
    own_snap_ix *sums;
    uint32_t count;
    own_snap_ix *now; /* the owner's own in the step of the turn that is checked, until the answer is here */
    uint32_t nnow;
    own_snap_ix *solvers; /* its ships' motion solvers as this PC told them, sorted by key; which they have otherwise is not */
    uint32_t nsolvers;    /* among them */
    uint64_t made[OWN_SNAP_MAKE_MAX]; /* the zones the owner's last turn told to be made */
    uint32_t nmade;
} own_snap_told;
static own_snap_told own_snap_told_of[OWN_SNAP_SCOPE_MAX];

/* The sector read now. */
static struct {
    uint64_t sector; /* 0: none */
    join_tables ids; /* its identities alone, sorted by runtime ID */
    uint32_t at; /* how many of them are read */
    uint32_t ships; /* so many of them, the first ones, are read in one step; 0: none goes before another */
    own_snap_ix *sums;
    uint32_t count, room;
    join_tables changed; /* the records of what changed, */
    uint32_t nchanged; /* of so many objects */
    own_snap_diff made; /* hk: the keys of what may be a zone the others must make */
    uint64_t gone[OWN_SNAP_GONE_MAX];
    uint32_t ngone;
    own_snap_zone_rec *zones; /* which zone each of what changed sits in */
    uint32_t nzones;
    own_snap_drive_rec *drives; /* and what its engines do */
    uint32_t ndrives;
    own_snap_ix *solvers; /* the solvers of all its ships */
    uint32_t nsolvers;
    own_snap_walk walk; /* the list of its identities while it is made: what is still to be looked at; */
    int is_walked; /* nothing: only the order is missing */
    void *spare; /* see own_snap_runs_merge */
    int stage; /* see own_snap_turn_ready */
    own_snap_make_rec *make; /* the zones the others must make, */
    uint32_t nmake, make_at; /* and how many of `made` have been looked at */
    own_snap_make_rec *brings; /* those of the owner's other sectors that the records name (brings_of.h) */
    uint32_t nbrings;
    join_buf part[OWN_SNAP_TURN_PARTS + 1u]; /* its parts: none when it is one piece from the beginning */
    uint32_t nparts, sent; /* so many, and how many of them have gone */
    int is_brief; /* only what the others do not have at all is told, and who lies in a dock: see own_snap_turn_new */
    uint64_t *fresh; /* what was made in this session and is told for the first time: a whole battle in the first turn, */
    uint32_t nfresh, fresh_room, fresh_over; /* so many, room for so many, and those without memory */
} own_snap_turn;

/* What the last piece taken in had, for the log: all its parts together. */
typedef struct {
    uint32_t left_out, missing, gone, removed, refused, make, made, moved, astray, highway;
    uint32_t out, dock, room; /* ships that let go of a dock, that docked, that made room for one that docked */
    uint64_t room_dock, room_ship;
    uint32_t with, absent, ending; /* of what is gone: see own_snap_rm */
    uint32_t wheels; /* ships that got one with their state, or a model (steers_of.h) */
    uint32_t brings, brought; /* zones of other sectors its records name, and those of them that were made here */
    uint32_t make_there, unmade; /* of `make`: here already, and not made; */
    uint64_t unmade_key; /* the first of these, */
    const char *unmade_why; /* and why */
    char stays[192]; /* the first of it that is here still; "": none */
    uint32_t took[4]; /* microseconds for its zones, for the state, for what is gone; and its longest part */
    uint64_t lack; /* the first of its objects that is not here */
    uint32_t misfits; /* things of it that have another shape here, see perf/sector_owner/misfits.rs */
    uint32_t elsewhere; /* of its objects those that are in another sector here: they stay there. A ship that crossed since is one */
    uint64_t elsewhere_key; /* the first of them */
    uint32_t beyond; /* those told in another sector than this one: left where they are (zone_of.h) */
    uint64_t beyond_key;
    uint32_t kids_elsewhere; /* and of the children of the zones made here: see own_snap_kid_is_elsewhere */
    uint64_t kids_elsewhere_key;
    char where[sizeof(own_snap_zn_where)]; /* the first ones that came into another zone */
} own_snap_turn_had;
static own_snap_turn_had own_snap_turn_in;
/* That, and own_snap_not_taken, of a piece whose last part is not here yet, by the slot it comes from. */
static struct {
    own_snap_turn_had in;
    char not_taken[sizeof(own_snap_not_taken)];
} own_snap_turn_kept[9];

/* `n` more bytes at the end of `b`; without memory `b` has failed. */
static void own_snap_add(join_buf *b, const void *bytes, size_t n) {
    if (b->failed || !n) {
        return;
    }
    if (b->size + n > b->cap) {
        const size_t cap = (b->size + n) * 2u;
        unsigned char *grown = realloc(b->data, cap);
        if (!grown) {
            b->failed = 1;
            return;
        }
        b->data = grown;
        b->cap = cap;
    }
    memcpy(b->data + b->size, bytes, n);
    b->size += n;
}

/* The place of `sector`'s sums; NULL: no room. */
static own_snap_told *own_snap_told_at(uint64_t sector) {
    own_snap_told *free_one = NULL;
    for (unsigned i = 0; i < OWN_SNAP_SCOPE_MAX; i++) {
        if (own_snap_told_of[i].sector == sector) {
            return &own_snap_told_of[i];
        }
        if (!free_one && !own_snap_told_of[i].sector) {
            free_one = &own_snap_told_of[i];
        }
    }
    if (free_one) {
        free_one->sector = sector;
    }
    return free_one;
}

/* Records of so many bytes that begin with the number they are sorted by. */
#define OWN_SNAP_RUN 24u
_Static_assert(sizeof(own_snap_ix) == OWN_SNAP_RUN && !offsetof(own_snap_ix, key), "a sum is no such record");
_Static_assert(sizeof(join_id_rec) == OWN_SNAP_RUN && !offsetof(join_id_rec, runtime),
               "an identity is no such record");
static uint64_t own_snap_run_key(const unsigned char *records, uint32_t i) {
    uint64_t key;
    memcpy(&key, records + (size_t)i * OWN_SNAP_RUN, sizeof(key));
    return key;
}
/* Where the run that begins at `at` ends. */
static uint32_t own_snap_run_end(const unsigned char *records, uint32_t at, uint32_t n) {
    uint64_t last = own_snap_run_key(records, at);
    while (++at < n) {
        const uint64_t key = own_snap_run_key(records, at);
        if (key < last) {
            break;
        }
        last = key;
    }
    return at;
}
/* `*records` (`n`) are sorted in runs, one for each portion they were read in. Each two that stand side by side become one,
 * in `*spare` (made when it is NULL), which is `*records` then. 1: they are one run; 0: not yet, once more; -1: no memory.
 * A sort of all of them at once took some milliseconds. */
static int own_snap_runs_merge(void **records, void **spare, uint32_t n) {
    const unsigned char *from = *records;
    uint32_t runs = 0;
    if (n < 2 || own_snap_run_end(from, 0, n) == n) {
        return 1;
    }
    unsigned char *to = *spare ? *spare : malloc((size_t)n * OWN_SNAP_RUN);
    if (!to) {
        return -1;
    }
    for (uint32_t at = 0; at < n; runs++) {
        const uint32_t half = own_snap_run_end(from, at, n);
        const uint32_t end = half < n ? own_snap_run_end(from, half, n) : n;
        uint32_t left = at, right = half;
        for (; at < end; at++) {
            const int is_left = right == end || (left < half && own_snap_run_key(from, left) <=
                                                                        own_snap_run_key(from, right));
            memcpy(to + (size_t)at * OWN_SNAP_RUN, from + (size_t)(is_left ? left++ : right++) * OWN_SNAP_RUN,
                   OWN_SNAP_RUN);
        }
    }
    *spare = *records;
    *records = to;
    return runs == 1;
}

static const own_snap_ix *own_snap_sum_of(const own_snap_ix *sums, uint32_t n, uint64_t key) {
    const own_snap_ix wanted = {key, 0, 0};
    return n ? bsearch(&wanted, sums, n, sizeof(*sums), own_snap_ix_cmp) : NULL;
}

/* This PC's object with the portable key `key`; NULL: it has none, in no sector. */
static unsigned char *own_snap_anywhere(uint64_t key) {
    uint64_t runtime = 0;
    own_snap_runtimes(&key, 1, &runtime);
    return runtime ? join_object(runtime) : NULL;
}

/* The sector could not be read, `stage` says where, with which number, and what that may be at most (0: nothing to say): -1.
 * The log's row SECTOR_LOST names it (own_snap_lost_why). */
static int own_snap_turn_fails(const char *stage, uint64_t number, uint64_t most) {
    own_snap_unread.sector = own_snap_turn.sector;
    own_snap_unread.stage = stage;
    own_snap_unread.number = number;
    own_snap_unread.most = most;
    return -1;
}

static void own_snap_turn_end(void) {
    free(own_snap_turn.ids.ids);
    free(own_snap_turn.sums);
    free(own_snap_turn.zones);
    free(own_snap_turn.drives);
    free(own_snap_turn.solvers);
    free(own_snap_turn.spare);
    free(own_snap_turn.make);
    free(own_snap_turn.brings);
    free(own_snap_turn.fresh);
    for (size_t i = 0; i < sizeof(own_snap_turn.part) / sizeof(own_snap_turn.part[0]); i++) {
        free(own_snap_turn.part[i].data);
    }
    own_snap_walk_end(&own_snap_turn.walk);
    join_tables_free(&own_snap_turn.changed);
    memset(&own_snap_turn, 0, sizeof(own_snap_turn));
}
/* The ships of `t` go before all else, those among them in their order, and all else too. How many they are; 0 also
 * without memory: then all stays as it was. */
static uint32_t own_snap_ships_first(join_tables *t) {
    join_id_rec *rest = malloc(((size_t)t->nids + 1u) * sizeof(*rest));
    uint32_t ships = 0, others = 0;
    for (uint32_t i = 0; rest && i < t->nids; i++) {
        if (own_snap_drive_class(join_object(t->ids[i].runtime), OWN_SNAP_SHIP_CLASS)) {
            t->ids[ships++] = t->ids[i];
        } else {
            rest[others++] = t->ids[i];
        }
    }
    if (others) {
        memcpy(t->ids + ships, rest, (size_t)others * sizeof(*rest));
    }
    free(rest);
    return ships;
}
/* Go on with the list of the sector's objects: look at `most` more, or put what was found in order. 1: the list is whole, 0:
 * once more, -1: X4 keeps them otherwise. */
static int64_t own_snap_turn_list(uint32_t most) {
    join_tables *t = &own_snap_turn.ids;
    int ok = own_snap_turn.sector != 0, whole = 0;
    if (ok && !own_snap_turn.is_walked) {
        const uint32_t before = t->nids;
        ok = own_snap_walk_more(t, &own_snap_turn.walk, most);
        if (ok && t->nids - before > 1) {
            qsort(t->ids + before, t->nids - before, sizeof(*t->ids), own_snap_id_cmp);
        }
        own_snap_turn.is_walked = !own_snap_turn.walk.nlater;
    } else if (ok) {
        void *ids = t->ids;
        whole = own_snap_runs_merge(&ids, &own_snap_turn.spare, t->nids);
        t->ids = ids;
        ok = whole >= 0;
    }
    if (!ok) {
        own_snap_turn_fails("list", t->nids, 0);
        own_snap_turn_end();
        return -1;
    }
    if (whole) {
        own_snap_ids_once(t);
        own_snap_walk_end(&own_snap_turn.walk);
        free(own_snap_turn.spare);
        own_snap_turn.spare = NULL;
        /* It flies on while it is read: the others fly its ships on from ONE step (missed.rs), so all are read in it. */
        own_snap_turn.ships = x4sown_turn_flies(own_snap_turn.sector) ? own_snap_ships_first(t) : 0;
    }
    return whole;
}
/* Begin with `sector`, and look at `most` of its objects, UINT32_MAX: at all, and the list is whole. As own_snap_turn_list;
 * -1 also when it is not here. */
static int64_t own_snap_turn_begin(uint64_t sector, uint32_t most) {
    own_snap_turn_end();
    const unsigned char *root = own_snap_anywhere(sector);
    own_snap_turn.sector = sector;
    int64_t whole =
            root && own_snap_nodes_push(&own_snap_turn.walk.now, root) ? 0 : own_snap_turn_fails("begin", root != NULL, 0);
    own_snap_turn.sector = whole ? 0 : sector;
    do {
        whole = whole < 0 ? whole : own_snap_turn_list(most);
    } while (!whole && most == UINT32_MAX);
    return whole;
}

/* The zones of the objects `w` (`nw`, sorted) of `t`, as they are now, go to those told before. */
static int own_snap_turn_zones(const join_tables *t, const uint64_t *w, uint32_t nw) {
    own_snap_zone_rec *grown =
            realloc(own_snap_turn.zones, ((size_t)own_snap_turn.nzones + nw) * sizeof(*grown));
    if (grown) {
        own_snap_turn.zones = grown;
        own_snap_turn.nzones += own_snap_zones_tell(t, w, nw, grown + own_snap_turn.nzones);
    }
    return grown != NULL;
}
/* And what those of `kinds` among them do (`w` NULL: among all `nw` objects of `t`). */
static int own_snap_turn_drives(const join_tables *t, const uint64_t *w, uint32_t nw, int kinds) {
    own_snap_drive_rec *grown =
            realloc(own_snap_turn.drives, ((size_t)own_snap_turn.ndrives + nw) * sizeof(*grown));
    if (grown) {
        own_snap_turn.drives = grown;
        own_snap_turn.ndrives += own_snap_drives_tell(t, w, nw, kinds, grown + own_snap_turn.ndrives);
    }
    return grown != NULL;
}
/* And how much room each station, nav context and module of `t` takes up (boxes_of.h): more than one record each. */
static int own_snap_turn_boxes(const join_tables *t) {
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_box_rec boxes[OWN_SNAP_BOXES];
        const uint32_t n = own_snap_boxes_of(t->ids[i].portable, join_object(t->ids[i].runtime), boxes);
        if (!n) {
            continue;
        }
        if ((uint64_t)own_snap_turn.ndrives + n > OWN_SNAP_DRIVES_MAX) { /* a piece has no more */
            x4sown_sizes_left(n);
            continue;
        }
        own_snap_drive_rec *grown =
                realloc(own_snap_turn.drives, ((size_t)own_snap_turn.ndrives + n) * sizeof(*grown));
        if (!grown) {
            return 0;
        }
        own_snap_turn.drives = grown;
        memcpy(grown + own_snap_turn.ndrives, boxes, n * sizeof(boxes[0]));
        own_snap_turn.ndrives += n;
    }
    return 1;
}
/* And what the guns of all of `t` aim with, and what they may shoot at (aims_of.h): more than one record each. */
static int own_snap_turn_aims(const join_tables *t) {
    const uint32_t n = own_snap_aims_tell(t, NULL, 0, NULL, 0);
    if (!n || (uint64_t)own_snap_turn.ndrives + n > OWN_SNAP_DRIVES_MAX) { /* a piece has no more */
        own_snap_aims_left += n;
        return 1;
    }
    own_snap_drive_rec *grown =
            realloc(own_snap_turn.drives, ((size_t)own_snap_turn.ndrives + n) * sizeof(*grown));
    if (grown) {
        own_snap_turn.drives = grown;
        own_snap_turn.ndrives += own_snap_aims_tell(t, NULL, 0, grown + own_snap_turn.ndrives, n);
    }
    return grown != NULL;
}

/* For the log, by section, since the session's arm: the bytes of what this PC told, and how many of them were in a section
 * that had not changed: an object goes whole when any of it did (a solver that stayed out counts here all the same). By four bits a section, so one in 16 that changed counts
 * as the same. */
static uint64_t own_snap_turn_told[OWN_SNAP_SECTIONS], own_snap_turn_same[OWN_SNAP_SECTIONS];
/* Solvers that stayed out of it since then. */
static uint64_t own_snap_turn_left;
/* With X4MP_SECTOR_WEIGH=1, a test: the bytes of each section, and of what the engines do, when they are packed alone. */
static uint64_t own_snap_turn_packed[OWN_SNAP_SECTIONS + 1u];
static int own_snap_weigh_want = -1;
static void own_snap_turn_pack_weigh(void) {
    const join_tables *t = &own_snap_turn.changed;
    if (!own_snap_env_flag("X4MP_SECTOR_WEIGH", &own_snap_weigh_want, 0)) {
        return;
    }
#define OWN_SNAP_PACKS(s, f)                                                                                    \
    if (t->n##f) {                                                                                              \
        own_snap_turn_packed[s] += x4sown_packs_to((const unsigned char *)t->f, (size_t)t->n##f * sizeof(*t->f)); \
    }
    OWN_SNAP_EACH_RECORD(OWN_SNAP_PACKS)
#undef OWN_SNAP_PACKS
    if (own_snap_turn.ndrives) {
        own_snap_turn_packed[OWN_SNAP_SECTIONS] += x4sown_packs_to(
                (const unsigned char *)own_snap_turn.drives, (size_t)own_snap_turn.ndrives * sizeof(*own_snap_turn.drives));
    }
}
static void own_snap_turn_weigh(const join_tables *t, const own_snap_ix *now, uint32_t n, const own_snap_ix *before,
                                uint32_t known, const own_snap_diff *d) {
#define OWN_SNAP_WEIGH(s, f)                                                            \
    for (uint32_t i = 0; d->nw && i < t->n##f; i++) {                                   \
        if (own_snap_has(d->w, d->nw, t->f[i].portable)) {                              \
            const own_snap_ix *is = own_snap_sum_of(now, n, t->f[i].portable);          \
            const own_snap_ix *was = own_snap_sum_of(before, known, t->f[i].portable);  \
            const int same = is && was && !((is->nib ^ was->nib) >> (4u * (s)) & 15u);  \
            own_snap_turn_told[s] += sizeof(t->f[i]);                                   \
            own_snap_turn_same[s] += same ? sizeof(t->f[i]) : 0;                        \
        }                                                                               \
    }
    OWN_SNAP_EACH_RECORD(OWN_SNAP_WEIGH)
#undef OWN_SNAP_WEIGH
}
/* Those to the end of `row`: KB told/KB of them the same, in the sections' order; how many solvers stayed out; and what is
 * packed. Nothing while nothing was told. */
static void own_snap_turn_weights(char *row, size_t size) {
    uint64_t told = 0, packed = 0;
    for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
        told += own_snap_turn_told[s];
    }
    for (unsigned s = 0; told && s < OWN_SNAP_SECTIONS; s++) {
        const size_t used = strlen(row);
        snprintf(row + used, size - used, "%s%llu/%llu", s ? "," : " | told_kb=",
                 (unsigned long long)(own_snap_turn_told[s] >> 10), (unsigned long long)(own_snap_turn_same[s] >> 10));
    }
    if (told) {
        const size_t used = strlen(row);
        snprintf(row + used, size - used, " solvers_out=%llu", (unsigned long long)own_snap_turn_left);
    }
    for (unsigned s = 0; s <= OWN_SNAP_SECTIONS; s++) {
        packed += own_snap_turn_packed[s];
    }
    for (unsigned s = 0; packed && s <= OWN_SNAP_SECTIONS; s++) {
        const size_t used = strlen(row);
        snprintf(row + used, size - used, "%s%llu", s ? "," : " packed_kb=", (unsigned long long)(own_snap_turn_packed[s] >> 10));
    }
}

static unsigned own_snap_check_part(uint64_t key);
/* The solvers of the ships of `t` are noted behind those of the portions before. 0: no memory. */
static int own_snap_turn_solvers(const join_tables *t) {
    if (!t->nsolver) {
        return 1;
    }
    own_snap_ix *grown =
            realloc(own_snap_turn.solvers, ((size_t)own_snap_turn.nsolvers + t->nsolver) * sizeof(*grown));
    if (!grown || !own_snap_told_at(own_snap_turn.sector)) {
        own_snap_turn.solvers = grown ? grown : own_snap_turn.solvers;
        return 0;
    }
    own_snap_turn.solvers = grown;
    for (uint32_t i = 0; i < t->nsolver; i++) {
        grown[own_snap_turn.nsolvers++] =
                (own_snap_ix){t->solver[i].portable, own_snap_bytes(&t->solver[i], sizeof(t->solver[i]), 1), 0};
    }
    return 1;
}
/* Which solvers of what changed are told. */
enum {
    OWN_SNAP_SOLVERS_OTHERWISE, /* those this PC did not tell so last, */
    OWN_SNAP_SOLVERS_ALL,
    OWN_SNAP_SOLVERS_NEW /* or those the others have none of */
};
/* Those of what changed, from `at` on, that are not to be told by `which` go out of it. They were noted from `noted` on, in the
 * same order. Of one that is another now, and is not told, that the others have stays noted, with a mark (own_snap_solvers_owed). */
static void own_snap_turn_solvers_leave(uint32_t noted, uint32_t at, int which) {
    const own_snap_told *told = own_snap_told_at(own_snap_turn.sector);
    join_tables *changed = &own_snap_turn.changed;
    uint32_t kept = at, later = 0;
    for (; at < changed->nsolver; at++) {
        const uint64_t key = changed->solver[at].portable;
        while (noted < own_snap_turn.nsolvers && own_snap_turn.solvers[noted].key != key) {
            noted++; /* that ship did not change */
        }
        const own_snap_ix *was = which == OWN_SNAP_SOLVERS_ALL || !told || x4sown_absent(key, 0)
                                         ? NULL
                                         : own_snap_sum_of(told->solvers, told->nsolvers, key);
        const int is_noted = was && noted < own_snap_turn.nsolvers;
        if (is_noted && was->hash == own_snap_turn.solvers[noted].hash) {
            own_snap_turn_left++;
        } else if (is_noted && which == OWN_SNAP_SOLVERS_NEW) {
            own_snap_turn.solvers[noted].hash = was->hash;
            own_snap_turn.solvers[noted].nib = 1;
            later++;
        } else {
            if (kept != at) {
                memcpy(&changed->solver[kept], &changed->solver[at], sizeof(*changed->solver));
            }
            kept++;
        }
    }
    changed->nsolver = kept;
    if (later) {
        x4sown_solvers_later(later);
    }
}
/* The others have the solvers of the ships otherwise that belong to one of the numbers `others` (own_snap_check_part). */
static void own_snap_solvers_forget(own_snap_told *told, uint64_t others) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < told->nsolvers; i++) {
        if (!(others >> own_snap_check_part(told->solvers[i].key) & 1u)) {
            told->solvers[n++] = told->solvers[i];
        }
    }
    told->nsolvers = n;
}
/* The last part has gone: they have those that were read. */
static void own_snap_solvers_told(own_snap_told *told) {
    free(told->solvers);
    told->solvers = own_snap_turn.solvers;
    told->nsolvers = own_snap_turn.nsolvers;
    own_snap_turn.solvers = NULL;
    if (told->nsolvers > 1) {
        qsort(told->solvers, told->nsolvers, sizeof(*told->solvers), own_snap_ix_cmp);
    }
}

/* Behind own_snap_solvers_told and the sums: a ship whose solver was not told, though it is another one, is otherwise for the
 * others. So the next turn tells it, whether or not it has changed since. */
static void own_snap_solvers_owed(own_snap_told *told) {
    for (uint32_t i = 0; i < told->nsolvers; i++) {
        if (told->solvers[i].nib) {
            own_snap_ix *sum = (own_snap_ix *)own_snap_sum_of(told->sums, told->count, told->solvers[i].key);
            if (sum) {
                sum->hash ^= 1u;
            }
            told->solvers[i].nib = 0;
        }
    }
}

/* The object `key` is a ship that lies in a dock. */
static int own_snap_lies_in_dock(uint64_t key) {
    const uint64_t runtime = own_snap_runtime(key);
    const unsigned char *up = NULL, *object = runtime ? join_object(runtime) : NULL;
    return object && join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) && own_snap_is_docked(object, up);
}
/* Of what changed only the objects that the others do not have stay in `d`: these are not among the `known` sums `before`; and
 * the ships that lie in a dock, for a trade that has begun is a docked ship's. For a resync everybody loads one PC's world, and
 * there every order begins anew: it needs what the orders name, and not how the ships fly, which is nearly all of a turn
 * (MEASURED in m70q-host: 27 of 30 MB of records). */
static void own_snap_turn_new(own_snap_diff *d, const own_snap_ix *before, uint32_t known) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < d->nw; i++) {
        if (!own_snap_sum_of(before, known, d->w[i]) || own_snap_lies_in_dock(d->w[i])) {
            d->w[n++] = d->w[i];
        }
    }
    d->nw = n;
}

/* The number of a zone without a record. What a turn tells is made of records, and a zone without a movement of its own has
 * none: one in the very middle of its sector (READING). It was in no list then: its owner could not say that it is gone,
 * another PC that was asked did not name it, and the proof did not see it. MEASURED (hl07-loop): a sector was handed over
 * with two of them on one PC alone, 500 steps later a ship flew into one there, the other PC made it a new one, and they
 * parted. With a number, the same on every PC, it is told like any other zone. */
static uint64_t own_snap_bare_hash(uint64_t key) {
    return own_snap_bytes(&key, sizeof(key), OWN_SNAP_DRIVES_SEED + 1u);
}
static int own_snap_is_bare(const own_snap_ix *sum) {
    return !sum->nib && sum->hash == own_snap_bare_hash(sum->key);
}
/* The zones of `t` that have no sum in `sums` (`*n`, sorted by key) get one: the sums, for the caller to free. NULL: no
 * memory, and `sums` are let go. */
static own_snap_ix *own_snap_bare_add(const join_tables *t, own_snap_ix *sums, uint32_t *n) {
    own_snap_ix *all = realloc(sums, ((size_t)*n + t->nids + 1u) * sizeof(*all));
    const uint32_t before = *n;
    if (!all) {
        free(sums);
        return NULL;
    }
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t key = t->ids[i].portable;
        if (!own_snap_sum_of(all, before, key) && own_snap_make_zone(t->ids[i].runtime)) {
            all[(*n)++] = (own_snap_ix){key, own_snap_bare_hash(key), 0};
        }
    }
    if (*n > before) {
        qsort(all, *n, sizeof(*all), own_snap_ix_cmp);
    }
    return all;
}
/* Of what changed those zones go again: there is nothing to write down of them. The list of the zones to make has them. */
static void own_snap_bare_leave(own_snap_diff *d, const own_snap_ix *now, uint32_t n) {
    uint32_t kept = 0;
    for (uint32_t i = 0; i < d->nw; i++) {
        const own_snap_ix *const sum = own_snap_sum_of(now, n, d->w[i]);
        if (!sum || !own_snap_is_bare(sum)) {
            d->w[kept++] = d->w[i];
        }
    }
    d->nw = kept;
}

/* What was made in this session and is not among the `known` sums `before` is told for the first time. */
static void own_snap_turn_fresh(const own_snap_diff *d, const own_snap_ix *before, uint32_t known) {
    for (uint32_t i = 0; i < d->nw; i++) {
        if (!(d->w[i] >> 63) || own_snap_sum_of(before, known, d->w[i])) {
            continue;
        }
        if (own_snap_turn.nfresh == own_snap_turn.fresh_room) {
            const uint32_t room = own_snap_turn.fresh_room ? own_snap_turn.fresh_room * 2u : 256u;
            uint64_t *const more = realloc(own_snap_turn.fresh, room * sizeof(*more));
            own_snap_turn.fresh = more ? more : own_snap_turn.fresh;
            own_snap_turn.fresh_room = more ? room : own_snap_turn.fresh_room;
        }
        if (own_snap_turn.nfresh < own_snap_turn.fresh_room) {
            own_snap_turn.fresh[own_snap_turn.nfresh++] = d->w[i];
        } else {
            own_snap_turn.fresh_over++;
        }
    }
}

/* The last turn before a sector is handed over tells every engine of `t`, too: here those that are not among the changed ones
 * `w` (`nw`, sorted), which it has. 0: no memory.
 * THE FAULT: an engine was told when its owner's had changed. But in front of this turn every PC ends the scripts of its own
 * copy of each pilot, and the end of a flight stops the ship's boost, at once: on the PC whose copy stood in one. Nobody told
 * those engines again. MEASURED (test-words-rocks33, kit 0533): the boost 9a86e began in 3,803 was stopped on PC 1 in 4,005,
 * between the two last turns, and went on at its owner until 4,059, behind the opening. */
static int own_snap_turn_engines(const join_tables *t, const uint64_t *w, uint32_t nw) {
    uint32_t n = own_snap_turn.ndrives, i = n;
    if (!own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_DRIVES)) {
        return 0;
    }
    for (; i < own_snap_turn.ndrives; i++) {
        own_snap_drive_rec r = own_snap_turn.drives[i];
        if (!own_snap_has(w, nw, r.key)) {
            r.on |= OWN_SNAP_DRIVE_STILL;
            own_snap_turn.drives[n++] = r;
        }
    }
    own_snap_turn.ndrives = n;
    return 1;
}
static int own_snap_turn_cut_full(uint64_t full);
/* The objects `d` of `t` go to what changed before. What the guns and the ships do of a sector that `closes` comes behind all of
 * them (own_snap_turn_pack); `which` solvers are told. More ships than one part may have go in slices, and what is `full` becomes
 * a part (own_snap_turn_cut_full). 0: no memory. */
static int own_snap_turn_add(const join_tables *t, own_snap_diff *d, int closes, int which, uint64_t full) {
    const uint32_t noted = own_snap_turn.nsolvers, nw = d->nw;
    const int is_much = full && (uint64_t)t->nsolver * sizeof(*t->solver) >= own_snap_turn_part_most;
    const uint32_t each = is_much ? own_snap_turn_slice : nw;
    uint64_t *const w = d->w;
    int ok = own_snap_turn_solvers(t);
    for (uint32_t from = 0; ok && from < nw; from += d->nw) {
        const uint32_t solvers = own_snap_turn.changed.nsolver;
        d->w = w + from;
        d->nw = nw - from < each ? nw - from : each;
        ok = own_snap_cut_add(&own_snap_turn.changed, t, d) && own_snap_turn_zones(t, d->w, d->nw) &&
             own_snap_turn_drives(t, d->w, d->nw, OWN_SNAP_DRIVES | OWN_SNAP_DRIFTS | (closes ? 0 : OWN_SNAP_SHIPS)) &&
             (closes || own_snap_turn_drives(t, d->w, d->nw, OWN_SNAP_GLIDES));
        own_snap_turn.nchanged += d->nw;
        own_snap_turn_solvers_leave(noted, solvers, which);
        ok = ok && (from + d->nw == nw || own_snap_turn_cut_full(full));
    }
    d->w = w;
    d->nw = nw;
    return ok;
}
/* What changed among the objects of `t` with the sums `now` goes to what changed before; `full`: see own_snap_turn_take. */
static int own_snap_turn_pack(const join_tables *t, const own_snap_ix *now, uint32_t n, uint64_t full) {
    const own_snap_told *told = own_snap_told_at(own_snap_turn.sector);
    own_snap_ix *before = malloc((size_t)(n ? n : 1u) * sizeof(*before));
    uint32_t known = 0;
    if (!before || !told) {
        free(before);
        return 0;
    }
    for (uint32_t i = 0; i < n; i++) {
        const own_snap_ix *own = own_snap_sum_of(told->sums, told->count, now[i].key);
        if (own && !x4sown_absent(now[i].key, 1)) {
            before[known++] = *own;
        }
    }
    own_snap_diff d;
    int ok = own_snap_compare(t, now, n, before, known, 0, &d);
    if (ok && told->count) { /* before the first turn nobody has said what the others have */
        own_snap_turn_fresh(&d, before, known);
    }
    if (ok && t->nids && x4sown_turn_brief(own_snap_turn.sector)) {
        own_snap_turn.is_brief = 1;
        own_snap_turn_new(&d, before, known);
    }
    if (ok) {
        own_snap_bare_leave(&d, now, n);
        own_snap_turn_weigh(t, now, n, before, known, &d);
    }
    free(before);
    if (!ok) {
        return 0;
    }
    /* After a turn that closes the sector every PC updates these ships: their weapons go, whom they aim at, what waits for each, who
     * attacked what is there last, and what keeps a ship from travelling. What tows what a save needs, too. */
    const int closes = t->nids && !own_snap_turn.is_brief && x4sown_turn_closes(own_snap_turn.sector);
    const int which = closes && x4sown_turn_early(own_snap_turn.sector) ? OWN_SNAP_SOLVERS_NEW
                      : closes || own_snap_turn.is_brief                ? OWN_SNAP_SOLVERS_ALL
                                                                        : OWN_SNAP_SOLVERS_OTHERWISE;
    ok = own_snap_turn_add(t, &d, closes, which, full);
    if (ok && closes) {
        ok = own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_GUNS | OWN_SNAP_SHIPS) &&
             own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_HEATS) &&
             own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_HITS) &&
             own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_HALTS) &&
             own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_GLIDES) &&
             (x4sown_turn_early(own_snap_turn.sector) || own_snap_turn_engines(t, d.w, d.nw)) && own_snap_turn_aims(t) &&
             own_snap_turn_boxes(t);
    }
    if (ok && (closes || own_snap_turn.is_brief)) {
        ok = own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_TOWS) &&
             own_snap_turn_drives(t, NULL, t->nids, OWN_SNAP_PARKS);
    }
    own_snap_diff *made = &own_snap_turn.made;
    made->over += d.over; /* the next turn's: own_snap_owes_zones */
    for (uint32_t i = 0; i < d.nhk; i++) {
        if (made->nhk < OWN_SNAP_MAKE_MAX) {
            made->hk[made->nhk++] = d.hk[i];
        } else {
            made->over++;
        }
    }
    free(d.w);
    return ok;
}

/* What the carry has of the objects whose identities are in `t`, as they are after step `tick`: only that, and not ATTN.
 * 0: it failed. `t` is to be freed in either case. */
static int own_snap_turn_capture(join_tables *t, uint64_t tick) {
    join_gate_fields(t, tick);
    t->gate.identities = t->nids;
    t->version = JOIN_PACKAGE_VERSION;
    join_keys_reset();
    snprintf(join_fault, sizeof(join_fault), "-");
    join_world_walk_only = 1;
    join_world_skip_path = 1;
    own_snap_behind_ids(t);
    const int ok = join_capture_world(t, stats.game);
    own_snap_behind_end();
    join_world_walk_only = 0;
    join_world_skip_path = 0;
    t->nattn = 0;
    return ok;
}
/* The same for a turn, a piece in front of it and a look at the sector: without what every PC works out for itself. */
static int own_snap_turn_state(join_tables *t, uint64_t tick) {
    const int ok = own_snap_turn_capture(t, tick);
    own_snap_flown_out(t);
    return ok;
}

/* What stands in a piece, in the order it goes. */
typedef struct {
    const join_buf *package; /* NULL: none */
    const uint64_t *gone;
    const own_snap_make_rec *make;
    const own_snap_zone_rec *zones;
    const own_snap_drive_rec *drives;
    uint32_t ngone, nmake, nzones, ndrives;
} own_snap_turn_lists;
/* Those that a part has only when it is the first or the last. */
static void own_snap_turn_write_lists(const own_snap_turn_lists *l, join_buf *piece) {
    own_snap_add(piece, &l->ngone, 4);
    own_snap_add(piece, l->gone, (size_t)l->ngone * sizeof(*l->gone));
    own_snap_add(piece, &l->nmake, 4);
    own_snap_add(piece, l->make, (size_t)l->nmake * sizeof(*l->make));
    own_snap_add(piece, &l->nzones, 4);
    own_snap_add(piece, l->zones, (size_t)l->nzones * sizeof(*l->zones));
}
/* They go to the end of `piece`. 0: no memory. */
static int own_snap_turn_write(const own_snap_turn_lists *l, join_buf *piece) {
    const uint32_t length = l->package ? (uint32_t)l->package->size : 0;
    own_snap_add(piece, &length, 4);
    own_snap_add(piece, length ? l->package->data : NULL, length);
    own_snap_turn_write_lists(l, piece);
    own_snap_add(piece, &l->ndrives, 4);
    own_snap_add(piece, l->drives, (size_t)l->ndrives * sizeof(*l->drives));
    return !piece->failed;
}
/* The bytes of the records written down since the last part. */
static uint64_t own_snap_turn_weight(void) {
    const join_tables *t = &own_snap_turn.changed;
    uint64_t bytes = (uint64_t)own_snap_turn.ndrives * sizeof(*own_snap_turn.drives);
#define OWN_SNAP_BYTES(s, f) bytes += (uint64_t)t->n##f * sizeof(*t->f);
    OWN_SNAP_EACH_RECORD(OWN_SNAP_BYTES)
#undef OWN_SNAP_BYTES
    return bytes;
}
/* What was written down since the last part becomes one: the records, and what the engines of these objects do. */
static int own_snap_turn_cut(void) {
    join_buf package = {0};
    const own_snap_turn_lists l = {
            .package = &package, .drives = own_snap_turn.drives, .ndrives = own_snap_turn.ndrives};
    own_snap_turn_pack_weigh();
    const int ok = (!own_snap_turn.nchanged || own_snap_cut_build(&own_snap_turn.changed, &package)) &&
                   own_snap_turn_write(&l, &own_snap_turn.part[own_snap_turn.nparts]);
    free(package.data);
    join_tables_free(&own_snap_turn.changed);
    own_snap_turn.nchanged = own_snap_turn.ndrives = 0;
    own_snap_turn.nparts += (uint32_t)ok;
    return ok;
}

/* The zones of other sectors that some records name and another PC may not have (a test has its own). */
static uint32_t (*own_snap_turn_names)(const join_tables *, uint64_t, own_snap_make_rec *, uint32_t) = own_snap_brings_tell;
/* Those that what was written down since the last part names go with the turn. 0: no memory. */
static int own_snap_turn_brings(void) {
    if (!own_snap_turn.nchanged) {
        return 1;
    }
    if (!own_snap_turn.brings) {
        own_snap_turn.brings = calloc(OWN_SNAP_MAKE_MAX, sizeof(*own_snap_turn.brings));
    }
    if (own_snap_turn.brings) {
        own_snap_turn.nbrings = own_snap_turn_names(&own_snap_turn.changed, own_snap_turn.sector, own_snap_turn.brings,
                                                    own_snap_turn.nbrings);
    }
    return own_snap_turn.brings != NULL;
}
/* They stand behind the zones of the sector itself, as many as there is room for. */
static void own_snap_turn_brings_end(void) {
    if (!own_snap_turn.make) {
        own_snap_turn.make = own_snap_turn.brings;
        own_snap_turn.nmake = own_snap_turn.nbrings;
        own_snap_turn.brings = NULL;
    }
    uint32_t over = 0;
    for (uint32_t i = 0; own_snap_turn.brings && i < own_snap_turn.nbrings; i++) {
        if (own_snap_turn.nmake < OWN_SNAP_MAKE_MAX) {
            own_snap_turn.make[own_snap_turn.nmake++] = own_snap_turn.brings[i];
        } else {
            over++;
        }
    }
    own_snap_turn.nbrings = 0;
    if (over) {
        x4sown_zone_brings(0, 0, 0, over);
    }
}

/* The bytes of records after which a part ends that so many went before, when the first ones have `full`. */
static uint64_t own_snap_turn_size(uint32_t before, uint64_t full) {
    const uint32_t sizes = before / OWN_SNAP_TURN_FEW;
    const uint64_t grown = full << (sizes < 2u ? 3u * sizes : 5u);
    return !sizes || grown < OWN_SNAP_TURN_PART_MOST ? grown : OWN_SNAP_TURN_PART_MOST;
}
/* What was written down since the last part becomes one when it is large enough; `full`: see own_snap_turn_take. 0: no
 * memory. */
static int own_snap_turn_cut_full(uint64_t full) {
    const uint32_t before = own_snap_turn.nparts;
    return !full || before >= OWN_SNAP_TURN_PARTS || own_snap_turn_weight() < own_snap_turn_size(before, full) ||
           (own_snap_turn_brings() && own_snap_turn_cut());
}

/* The sums of the objects of `t`, which are read, sorted by key, and how many; NULL: no memory. */
static own_snap_ix *own_snap_turn_sums_of(const join_tables *t, uint32_t *count) {
    uint64_t records = 0;
    own_snap_ix *now = own_snap_index_of(t, count, &records);
    if (now) {
        own_snap_drives_sum(t, now, *count);
        now = own_snap_bare_add(t, now, count);
    }
    return now;
}
/* The objects of `t` are read: their sums go to the sector's; `pack`: write down what changed, and when that is `full` bytes
 * or more (0: never) it is a part; behind the first parts it has to be more (own_snap_turn_size). */
static int own_snap_turn_take(const join_tables *t, int32_t pack, uint64_t full) {
    uint32_t count = 0;
    own_snap_ix *now = own_snap_turn_sums_of(t, &count);
    if (now && own_snap_turn.count + count > own_snap_turn.room) {
        const uint32_t room = own_snap_turn.count + count + own_snap_turn.ids.nids - own_snap_turn.at;
        own_snap_ix *grown = realloc(own_snap_turn.sums, (size_t)room * sizeof(*grown));
        if (grown) {
            own_snap_turn.sums = grown;
            own_snap_turn.room = room;
        }
    }
    int ok = now && own_snap_turn.count + count <= own_snap_turn.room &&
             (!pack || own_snap_turn_pack(t, now, count, full));
    if (ok && count) {
        memcpy(own_snap_turn.sums + own_snap_turn.count, now, (size_t)count * sizeof(*now));
        own_snap_turn.count += count;
    }
    free(now);
    return ok && own_snap_turn_cut_full(full);
}

/* How many of the objects are read next when `most` are asked for: all ships that are to be read in one step, however
 * many. */
static uint32_t own_snap_turn_portion(uint32_t most) {
    const uint32_t left = own_snap_turn.ids.nids - own_snap_turn.at;
    if (own_snap_turn.at < own_snap_turn.ships) {
        return own_snap_turn.ships - own_snap_turn.at;
    }
    return left < most ? left : most;
}
/* Read the next `most` objects of the sector, as they are after step `tick`; `pack`: write down what changed, in parts
 * of `full` bytes. How many are left, -1: it failed. */
static int64_t own_snap_turn_read(uint64_t tick, uint32_t most, int32_t pack, uint64_t full) {
    const uint32_t n = own_snap_turn_portion(most);
    join_tables t;
    memset(&t, 0, sizeof(t));
    if (!own_snap_turn.sector || !n) {
        return own_snap_turn.sector ? 0 : own_snap_turn_fails("none", 0, 0);
    }
    t.ids = malloc((size_t)n * sizeof(*t.ids));
    if (!t.ids) {
        return own_snap_turn_fails("ids", n, 0);
    }
    memcpy(t.ids, own_snap_turn.ids.ids + own_snap_turn.at, (size_t)n * sizeof(*t.ids));
    t.nids = n;
    own_snap_orders_first(&t, 0, own_snap_turn.sector);
    int ok = own_snap_turn_state(&t, tick);
    for (uint32_t i = 0; ok && i < t.nids; i++) {
        x4sown_told_read(own_snap_turn.sector, (size_t)join_object(t.ids[i].runtime));
    }
    const int is_read = ok;
    ok = ok && own_snap_turn_take(&t, pack, full);
    join_tables_free(&t);
    own_snap_turn.at += n;
    if (!ok) {
        return own_snap_turn_fails(is_read ? "take" : "state", own_snap_turn.at, own_snap_turn.ids.nids);
    }
    return (int64_t)(own_snap_turn.ids.nids - own_snap_turn.at);
}

/* What the next objects of the sector that is read had at the end of a step's turns, before the frame waited and they were read
 * (perf/sector_owner/in_wait.rs): only a proof that they had the same then. */
static struct {
    uint64_t sector; /* 0: none */
    uint32_t at, to; /* these of its objects; */
    uint32_t count; /* the turn had so many sums by then */
    own_snap_ix *sums; /* sorted by key, */
    uint32_t nsums; /* so many */
} own_snap_twice;
static void own_snap_twice_end(void) {
    free(own_snap_twice.sums);
    memset(&own_snap_twice, 0, sizeof(own_snap_twice));
}
/* The rest of the sector is read while the frame waits: what X4's autopilots were told of all its ships and did not carry out yet
 * is carried out now, so that the wait only reads. And the sums of the next `most` objects are kept as they are after step
 * `tick`; the turn stays where it was. How many objects these are; -1: it failed. */
static int64_t own_snap_twice_keep(uint64_t tick, uint32_t most) {
    const uint32_t left = own_snap_turn.ids.nids - own_snap_turn.at, n = left < most ? left : most;
    join_tables t;
    memset(&t, 0, sizeof(t));
    own_snap_twice_end();
    if (!own_snap_turn.sector || !left || own_snap_turn.ships) {
        return -1;
    }
    t.ids = own_snap_turn.ids.ids + own_snap_turn.at; /* lent: nothing here frees it */
    t.nids = left;
    own_snap_orders_first(&t, 0, own_snap_turn.sector);
    if (!n) {
        return 0;
    }
    t.ids = malloc((size_t)n * sizeof(*t.ids));
    if (!t.ids) {
        return -1;
    }
    memcpy(t.ids, own_snap_turn.ids.ids + own_snap_turn.at, (size_t)n * sizeof(*t.ids));
    t.nids = n;
    uint32_t count = 0;
    own_snap_ix *sums = own_snap_turn_state(&t, tick) ? own_snap_turn_sums_of(&t, &count) : NULL;
    join_tables_free(&t);
    if (!sums) {
        return -1;
    }
    own_snap_twice.sector = own_snap_turn.sector;
    own_snap_twice.at = own_snap_turn.at;
    own_snap_twice.to = own_snap_turn.at + n;
    own_snap_twice.count = own_snap_turn.count;
    own_snap_twice.sums = sums;
    own_snap_twice.nsums = count;
    return n;
}
/* What was read since then is compared with these sums, which go. How many objects are otherwise, one of the two has or has not
 * among them; -1: none were kept, or another sector is read. `told`: how many were compared, the first that is otherwise by its
 * key, and its sections, as in own_snap_ix; all of them: one of the two has it not. */
static int64_t own_snap_twice_compare(uint64_t *told) {
    const own_snap_ix *const was = own_snap_twice.sums;
    const uint32_t to = own_snap_turn.at < own_snap_twice.to ? own_snap_turn.at : own_snap_twice.to;
    int64_t otherwise = 0;
    uint32_t found = 0, kept = 0;
    memset(told, 0, 3u * sizeof(*told));
    if (!own_snap_twice.sector || own_snap_twice.sector != own_snap_turn.sector || to < own_snap_twice.at ||
        own_snap_turn.count < own_snap_twice.count) {
        own_snap_twice_end();
        return -1;
    }
    for (uint32_t i = own_snap_twice.count; i < own_snap_turn.count; i++) {
        const own_snap_ix *const now = &own_snap_turn.sums[i];
        const own_snap_ix *const before = own_snap_sum_of(was, own_snap_twice.nsums, now->key);
        found += before != NULL;
        if (!before || before->hash != now->hash) {
            if (!otherwise++) {
                told[1] = now->key;
                told[2] = before ? before->nib ^ now->nib : UINT64_MAX;
            }
        }
    }
    for (uint32_t i = own_snap_twice.at; i < to; i++) {
        kept += own_snap_sum_of(was, own_snap_twice.nsums, own_snap_turn.ids.ids[i].portable) != NULL;
    }
    otherwise += kept > found ? kept - found : 0;
    told[0] = to - own_snap_twice.at;
    own_snap_twice_end();
    return otherwise;
}

/* This PC has the object with the portable key `key` in some sector: no zone X4 is taking away. */
static int own_snap_turn_lives(uint64_t key) {
    uint64_t runtime = 0;
    own_snap_runtimes(&key, 1, &runtime);
    return runtime && join_object(runtime) && !x4sown_zone_off(runtime);
}
/* The keys of `told` that are not in `now` (both sorted) and that this PC has nowhere: what left the sector for another one
 * lives on. At most `room`; the next turn tells the others (own_snap_owes_gone). */
static uint32_t own_snap_turn_gone(const own_snap_ix *told, uint32_t ntold, const own_snap_ix *now,
                                   uint32_t nnow, uint64_t *gone, uint32_t room) {
    uint32_t n = 0, at = 0;
    for (uint32_t i = 0; i < ntold && n < room; i++) {
        while (at < nnow && now[at].key < told[i].key) {
            at++;
        }
        if ((at == nnow || now[at].key != told[i].key) && !own_snap_turn_lives(told[i].key)) {
            gone[n++] = told[i].key;
            if (own_snap_is_bare(&told[i])) {
                x4sown_zone_bare(told[i].key, 1);
            }
        }
    }
    return n;
}

/* What own_snap_turn_ready does next: the sums in order, what is gone, the zones to make, the parts; nothing more. */
enum {
    OWN_SNAP_SUMS,
    OWN_SNAP_GONE,
    OWN_SNAP_MAKES,
    OWN_SNAP_CUTS,
    OWN_SNAP_READY
};
/* The next zone the others must make, if there is one: 1. 0: that was the last; -1: no memory. */
static int own_snap_turn_make(void) {
    static own_snap_diff one;
    const own_snap_diff *made = &own_snap_turn.made;
    if (own_snap_turn.make_at == made->nhk) {
        return 0;
    }
    if (!own_snap_turn.make) {
        own_snap_turn.make = calloc(OWN_SNAP_MAKE_MAX, sizeof(*own_snap_turn.make));
    }
    if (!own_snap_turn.make) {
        return -1;
    }
    one.hk[0] = made->hk[own_snap_turn.make_at++];
    one.nhk = 1;
    const uint32_t many = own_snap_make_build(&own_snap_turn.ids, &one, own_snap_turn.make + own_snap_turn.nmake);
    own_snap_turn.nmake += many;
    const own_snap_ix *const sum = many ? own_snap_sum_of(own_snap_turn.sums, own_snap_turn.count, one.hk[0]) : NULL;
    if (sum && own_snap_is_bare(sum)) {
        x4sown_zone_bare(one.hk[0], 0);
    }
    return 1;
}
/* `part` gets the lists `l`, which it has empty: what is gone, the zones to make, and where everything sits. 0: no memory. */
static int own_snap_turn_fill(join_buf *part, const own_snap_turn_lists *l) {
    join_buf whole = {0};
    uint32_t length;
    memcpy(&length, part->data, 4);
    const size_t before = 4u + (size_t)length, after = before + 3u * 4u; /* three counts, all 0 */
    own_snap_add(&whole, part->data, before);
    own_snap_turn_write_lists(l, &whole);
    own_snap_add(&whole, part->data + after, part->size - after);
    free(part->data);
    *part = whole;
    return !whole.failed;
}
/* When it goes in parts: what is left becomes one, and the first and the last get what they have besides. */
static int own_snap_turn_cuts(void) {
    own_snap_turn_lists first = {.make = own_snap_turn.make,
                                 .nmake = own_snap_turn.nmake,
                                 .zones = own_snap_turn.zones,
                                 .nzones = own_snap_turn.nzones};
    const own_snap_turn_lists last = {.gone = own_snap_turn.gone, .ngone = own_snap_turn.ngone};
    if (!own_snap_turn.nparts) {
        return 1;
    }
    if (own_snap_turn_weight() && !own_snap_turn_cut()) {
        return 0;
    }
    if (own_snap_turn.nparts == 1) {
        first.gone = last.gone;
        first.ngone = last.ngone;
        return own_snap_turn_fill(&own_snap_turn.part[0], &first);
    }
    return own_snap_turn_fill(&own_snap_turn.part[0], &first) &&
           own_snap_turn_fill(&own_snap_turn.part[own_snap_turn.nparts - 1u], &last);
}
/* The sector is read: put what came of it together, a portion of that work each time. 0: once more; else it is ready, and
 * goes in so many parts (`pack` 0: only the sums are wanted, 1); -1: it failed. */
static int64_t own_snap_turn_ready(int32_t pack) {
    if (!own_snap_turn.sector || own_snap_turn.at != own_snap_turn.ids.nids) {
        return own_snap_turn_fails("unread", own_snap_turn.at, own_snap_turn.ids.nids);
    }
    if (own_snap_turn.stage == OWN_SNAP_SUMS) {
        void *sums = own_snap_turn.sums;
        const int sorted = own_snap_runs_merge(&sums, &own_snap_turn.spare, own_snap_turn.count);
        own_snap_turn.sums = sums;
        own_snap_turn.room = own_snap_turn.count;
        own_snap_turn.stage += sorted > 0;
        return sorted < 0 ? own_snap_turn_fails("sums", own_snap_turn.count, 0) : sorted && !pack;
    }
    if (!pack) {
        return 1;
    }
    if (own_snap_turn.stage == OWN_SNAP_GONE) {
        const own_snap_told *told = own_snap_told_at(own_snap_turn.sector);
        if (!told) {
            return own_snap_turn_fails("told", 0, OWN_SNAP_SCOPE_MAX);
        }
        own_snap_turn.ngone = own_snap_turn_gone(told->sums, told->count, own_snap_turn.sums,
                                                 own_snap_turn.count, own_snap_turn.gone, OWN_SNAP_GONE_MAX);
        own_snap_turn.stage++;
        return 0;
    }
    if (own_snap_turn.stage == OWN_SNAP_MAKES) {
        const int made = own_snap_turn_make();
        own_snap_turn.stage += !made;
        return made < 0 ? own_snap_turn_fails("make", own_snap_turn.make_at, 0) : 0;
    }
    if (own_snap_turn.stage == OWN_SNAP_CUTS) {
        own_snap_turn.stage++;
        if (!own_snap_turn_brings()) {
            return own_snap_turn_fails("brings", own_snap_turn.nbrings, 0);
        }
        own_snap_turn_brings_end();
        if (!own_snap_turn_cuts()) {
            return own_snap_turn_fails("cuts", own_snap_turn.nparts, OWN_SNAP_TURN_PARTS);
        }
    }
    return own_snap_turn.nparts ? own_snap_turn.nparts : 1;
}

/* The owner's last turn had every PC make the zone `key`. */
static int own_snap_is_made(const own_snap_told *told, uint64_t key) {
    uint32_t i = 0;
    while (i < told->nmade && told->made[i] != key) {
        i++;
    }
    return i < told->nmade;
}
/* Of what is told for the first time only that stays which no PC makes with the turn. How many. */
static uint32_t own_snap_fresh_left(const own_snap_told *told) {
    uint32_t left = 0;
    for (uint32_t i = 0; i < own_snap_turn.nfresh; i++) {
        if (!own_snap_is_made(told, own_snap_turn.fresh[i])) {
            own_snap_turn.fresh[left++] = own_snap_turn.fresh[i];
        }
    }
    return left;
}
/* ---- What finds no room in a turn is told by the next one ----
 * A turn has room for so many keys of what is gone and so many zones to make. Behind it the owner took its own sums for what the
 * others have, all of them, and the next turn tells what is otherwise than those: so what had found no room was never told.
 * MEASURED: 27 of 91 zones of a rock field (s4-0557b-22-far, 13,686), which stood on the owner's PC alone until the opening;
 * and in six of 18 games a turn had its list of what is gone full (gone=256), zones last. So these stay out of what the others
 * have, or in it. `n` sums in `before`: what they had until this turn. Each says how many. */
static uint32_t own_snap_owes_gone(own_snap_told *told, const own_snap_ix *before, uint32_t n) {
    if (own_snap_turn.ngone < OWN_SNAP_GONE_MAX) {
        return 0;
    }
    const uint64_t last = own_snap_turn.gone[own_snap_turn.ngone - 1u]; /* `before` is sorted, and so is this list */
    own_snap_ix *const all = realloc(told->sums, ((size_t)told->count + n + 1u) * sizeof(*all));
    uint32_t more = 0;
    if (!all) {
        return 0;
    }
    told->sums = all;
    for (uint32_t i = 0; i < n; i++) {
        if (before[i].key > last && !own_snap_sum_of(all, told->count, before[i].key) &&
            !own_snap_turn_lives(before[i].key)) {
            all[told->count + more++] = before[i];
        }
    }
    told->count += more;
    if (more) {
        qsort(all, told->count, sizeof(*all), own_snap_ix_cmp);
    }
    return more;
}
static int own_snap_zone_by_key(uint64_t key) {
    const uint64_t runtime = own_snap_runtime(key);
    return runtime && own_snap_make_zone(runtime);
}
static int (*own_snap_owes_is)(uint64_t key) = own_snap_zone_by_key; /* a test has its own */
static uint32_t own_snap_owes_zones(own_snap_told *told, const own_snap_ix *before, uint32_t n) {
    uint32_t kept = 0;
    for (uint32_t i = 0; own_snap_turn.made.over && i < told->count; i++) {
        const uint64_t key = told->sums[i].key;
        const int is_told = !(key >> 63) || own_snap_sum_of(before, n, key) || own_snap_is_made(told, key);
        if (is_told || !own_snap_owes_is(key)) {
            told->sums[kept++] = told->sums[i];
        }
    }
    const uint32_t less = own_snap_turn.made.over ? told->count - kept : 0;
    told->count -= less;
    return less;
}
/* The sector is read: the next part of the owner's piece into `out`; with the last one its sums are what the others have from
 * now on. Its bytes, -1. */
static int64_t own_snap_turn_piece(unsigned char *out, size_t room) {
    int64_t ready = 0;
    while (!ready) {
        ready = own_snap_turn_ready(1);
    }
    own_snap_told *told = ready > 0 ? own_snap_told_at(own_snap_turn.sector) : NULL;
    if (!told) {
        return -1;
    }
    join_buf piece = {0}, package = {0};
    int ok = 1;
    if (own_snap_turn.nparts) {
        join_buf *part = &own_snap_turn.part[own_snap_turn.sent++];
        piece = *part;
        memset(part, 0, sizeof(*part));
    } else {
        const own_snap_turn_lists all = {.package = &package,
                                         .gone = own_snap_turn.gone,
                                         .ngone = own_snap_turn.ngone,
                                         .make = own_snap_turn.make,
                                         .nmake = own_snap_turn.nmake,
                                         .zones = own_snap_turn.zones,
                                         .nzones = own_snap_turn.nzones,
                                         .drives = own_snap_turn.drives,
                                         .ndrives = own_snap_turn.ndrives};
        own_snap_turn_pack_weigh();
        ok = (!own_snap_turn.nchanged || own_snap_cut_build(&own_snap_turn.changed, &package)) &&
             own_snap_turn_write(&all, &piece);
        free(package.data);
    }
    if (!ok || piece.size > room) {
        own_snap_turn_fails(ok ? "room" : "piece", piece.size, room);
        ok = 0;
    }
    const int is_last = own_snap_turn.sent == own_snap_turn.nparts;
    const int64_t size = ok ? (int64_t)piece.size : -1;
    if (ok) {
        memcpy(out, piece.data, piece.size);
    }
    free(piece.data);
    if (ok && is_last) {
        told->nmade = own_snap_turn.nmake;
        for (uint32_t i = 0; i < told->nmade; i++) {
            told->made[i] = own_snap_turn.make[i].key;
        }
    }
    if (ok && is_last && !own_snap_turn.is_brief) { /* (behind a brief one they have what they had) */
        own_snap_ix *const before = told->sums;
        const uint32_t had = told->count;
        told->sums = own_snap_turn.sums;
        told->count = own_snap_turn.count;
        own_snap_turn.sums = NULL;
        const uint32_t gone = own_snap_owes_gone(told, before, had), zones = own_snap_owes_zones(told, before, had);
        free(before);
        if (gone || zones) {
            x4sown_unsaid(told->sector, gone, zones);
        }
        own_snap_solvers_told(told);
        own_snap_solvers_owed(told);
        x4sown_absent_told(told->sector, own_snap_turn.fresh, own_snap_fresh_left(told),
                            own_snap_turn.fresh_over);
    }
    if (!ok || is_last) {
        own_snap_turn_end();
    }
    return size;
}

/* The sector is read: this PC's sums into `out`; the bytes, -1. */
static int64_t own_snap_turn_sums(unsigned char *out, size_t room) {
    const size_t size = (size_t)own_snap_turn.count * sizeof(own_snap_ix);
    int64_t ready = 0;
    while (!ready) {
        ready = own_snap_turn_ready(0);
    }
    const int ok = ready > 0 && size <= room;
    if (ok && size) {
        memcpy(out, own_snap_turn.sums, size);
    }
    own_snap_turn_end();
    return ok ? (int64_t)size : -1;
}

/* `length` bytes of sums, `*n` of them; NULL: they are none, for they come sorted by key, each key once. */
static own_snap_ix *own_snap_sums_read(const unsigned char *bytes, size_t length, uint32_t *n) {
    *n = (uint32_t)(length / sizeof(own_snap_ix));
    own_snap_ix *sums = malloc(length ? length : 1u);
    int ok = sums && length == (size_t)*n * sizeof(*sums);
    if (ok) {
        memcpy(sums, bytes, length);
    }
    for (uint32_t i = 1; ok && i < *n; i++) {
        ok = sums[i - 1u].key < sums[i].key;
    }
    if (!ok) {
        free(sums);
        return NULL;
    }
    return sums;
}
/* The owner: the others have these sums of `sector`, whatever this PC told. 0; -1: they are none. */
static int64_t own_snap_turn_know(uint64_t sector, const unsigned char *bytes, size_t length) {
    own_snap_told *told = own_snap_told_at(sector);
    uint32_t n = 0;
    own_snap_ix *sums = told ? own_snap_sums_read(bytes, length, &n) : NULL;
    if (!sums) {
        return -1;
    }
    free(told->sums);
    told->sums = sums;
    told->count = n;
    own_snap_solvers_forget(told, UINT64_MAX);
    told->nmade = 0;
    return 0;
}
/* The object `key` was made in this session, and its owner told nobody of it. */
static int own_snap_is_new(const own_snap_told *told, uint64_t key) {
    return key >> 63 && !own_snap_sum_of(told->sums, told->count, key) && !own_snap_is_made(told, key);
}
/* That, or one of the others said that it does not have it, or not yet that it does. */
static int own_snap_is_untold(const own_snap_told *told, uint64_t key) {
    return x4sown_absent(key, 0) || own_snap_is_new(told, key);
}
/* The owner of `sector`: the others have the object `key` of it, for a turn told it and none of them said
 * otherwise. What this PC tells from now on comes behind that turn. */
static int own_snap_turn_has(uint64_t sector, uint64_t key) {
    const own_snap_told *told = own_snap_told_at(sector);
    return told && told->count && !own_snap_is_untold(told, key);
}
/* The owner of `sector` has taken its own last turn in. X4's pathing pass goes on over a sector that stands still, so it may
 * have made a zone there since it was read: nobody else has it, and its ships are back in the zone they were told in. After 5
 * of the 45 hand-overs of s71-busy one PC had one zone more (MEASURED). The runtime IDs of those that were not told into
 * `runtimes` (`room` of them fit); how many, -1: not read. */
static int64_t own_snap_turn_alone(uint64_t sector, uint64_t *runtimes, size_t room) {
    const own_snap_told *told = own_snap_told_at(sector);
    const unsigned char *root = own_snap_anywhere(sector);
    own_snap_nodes in = {0};
    int64_t n = 0;
    if (!told || !told->count || !root || !own_snap_kids(root, &in)) {
        free(in.p);
        return -1;
    }
    for (uint32_t i = 0; i < in.n && (size_t)n < room; i++) {
        uint64_t runtime = 0;
        const uint64_t key =
                join_read(in.p[i] + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8) ? world_identity_portable(runtime) : 0;
        if (own_snap_is_new(told, key) && own_snap_make_zone(runtime)) {
            runtimes[n++] = runtime;
        }
    }
    free(in.p);
    return n;
}

/* ---- The check of a turn (perf/sector_owner/checks.rs) ----
 * An object belongs to one of so many numbers by its key, and each number is made of the sums of its objects.
 * At once: the turn brings those of what its owner told. In the turn's step another PC makes the same numbers of what it
 * has, and answers with the sums of the objects of those that are others. The owner reads its own sector anew in that step,
 * too, and compares the answer with that.
 * In portions, for a sector that is handed over: X4's pathing pass goes over its ships still, on every PC, so both PCs read
 * the same objects in the same step. Then the owner tells the numbers of what it has read, and the other one answers as
 * above. */
#define OWN_SNAP_CHECK_PARTS 32u
static unsigned own_snap_check_part(uint64_t key) {
    return (unsigned)(lockstep_mix(key) >> 59);
}
/* An object's portion of so many. */
static unsigned own_snap_look_part(uint64_t key, uint32_t of) {
    return (unsigned)(lockstep_mix(key ^ 0x4c4f4f4bull) % of);
}
static void own_snap_check_parts(const own_snap_ix *sums, uint32_t n, uint64_t *parts) {
    memset(parts, 0, OWN_SNAP_CHECK_PARTS * sizeof(*parts));
    for (uint32_t i = 0; i < n; i++) {
        parts[own_snap_check_part(sums[i].key)] += lockstep_mix(sums[i].key ^ lockstep_mix(sums[i].hash));
    }
}
/* The owner: those of what it told last of `sector`, and behind them how many objects that has. */
static void own_snap_turn_parts(uint64_t sector, uint64_t *parts) {
    const own_snap_told *told = own_snap_told_at(sector);
    own_snap_check_parts(told ? told->sums : NULL, told ? told->count : 0, parts);
    parts[OWN_SNAP_CHECK_PARTS] = told ? told->count : 0;
}

/* The answer: the sums of the objects here whose part (a bit of `others`) is another than the owner told. */
static struct {
    own_snap_ix *sums; /* NULL: the sector could not be read */
    uint32_t count;
    uint64_t others;
} own_snap_answer;
static void own_snap_answer_end(void) {
    free(own_snap_answer.sums);
    memset(&own_snap_answer, 0, sizeof(own_snap_answer));
}
/* It is made of `sums` (`n`), which are its own from now on, and the owner's numbers `parts`. */
static void own_snap_answer_make(own_snap_ix *sums, uint32_t n, const uint64_t *parts) {
    uint64_t own[OWN_SNAP_CHECK_PARTS], others = 0;
    own_snap_check_parts(sums, n, own);
    for (unsigned i = 0; i < OWN_SNAP_CHECK_PARTS; i++) {
        others |= (uint64_t)(own[i] != parts[i]) << i;
    }
    uint32_t kept = 0;
    for (uint32_t i = 0; i < n; i++) {
        if (others >> own_snap_check_part(sums[i].key) & 1u) {
            sums[kept++] = sums[i];
        }
    }
    own_snap_answer_end();
    own_snap_answer.sums = sums;
    own_snap_answer.count = kept;
    own_snap_answer.others = others;
}
/* The sector that is looked at, beside the one that is read for a turn, whose place it takes meanwhile. */
static __typeof__(own_snap_turn) own_snap_beside;
static void own_snap_beside_swap(void) {
    static __typeof__(own_snap_turn) other;
    memcpy(&other, &own_snap_turn, sizeof(other));
    memcpy(&own_snap_turn, &own_snap_beside, sizeof(other));
    memcpy(&own_snap_beside, &other, sizeof(other));
}
/* As own_snap_turn_list with the one that is looked at; UINT32_MAX: until the list is whole. */
static int64_t own_snap_look_list(uint32_t most) {
    own_snap_beside_swap();
    int64_t whole = own_snap_turn.sector ? 0 : -1;
    do {
        whole = whole < 0 ? whole : own_snap_turn_list(most);
    } while (!whole && most == UINT32_MAX);
    own_snap_beside_swap();
    return whole;
}
/* Begin to look at `sector`, and list `most` of its objects. What was looked at before is let go. */
static int64_t own_snap_look_begin(uint64_t sector, uint32_t most) {
    own_snap_told *told = own_snap_told_at(sector);
    if (told) {
        free(told->now);
        told->now = NULL;
        told->nnow = 0;
    }
    own_snap_beside_swap();
    const int64_t whole = own_snap_turn_begin(sector, most);
    own_snap_beside_swap();
    return whole;
}
/* Read what is in portion `part` of `of`, by the objects' keys, as it is after step `tick`. 0; -1: it failed. */
static int64_t own_snap_look_read(uint64_t tick, uint32_t part, uint32_t of) {
    join_tables t;
    memset(&t, 0, sizeof(t));
    own_snap_beside_swap();
    const join_tables *ids = &own_snap_turn.ids;
    int ok = own_snap_turn.sector != 0;
    t.ids = ok ? malloc(((size_t)ids->nids + 1u) * sizeof(*t.ids)) : NULL;
    for (uint32_t i = 0; t.ids && i < ids->nids; i++) {
        if (own_snap_look_part(ids->ids[i].portable, of) == part) {
            t.ids[t.nids++] = ids->ids[i];
        }
    }
    own_snap_orders_first(&t, 0, own_snap_turn.sector);
    ok = t.ids && (!t.nids || (own_snap_turn_state(&t, tick) && own_snap_turn_take(&t, 0, 0)));
    join_tables_free(&t);
    if (!ok) {
        own_snap_turn_end();
    }
    own_snap_beside_swap();
    return ok ? 0 : -1;
}
/* All is read: the sums are this PC's own of that sector, until the answer is here or made. How many; -1: it failed. */
static int64_t own_snap_look_end(void) {
    own_snap_beside_swap();
    own_snap_told *told = own_snap_turn.sector ? own_snap_told_at(own_snap_turn.sector) : NULL;
    void *sums = own_snap_turn.sums;
    const uint32_t n = own_snap_turn.count;
    int sorted = told ? 0 : -1;
    while (!sorted) {
        sorted = own_snap_runs_merge(&sums, &own_snap_turn.spare, n);
    }
    own_snap_turn.sums = sums;
    if (sorted > 0) {
        told->now = n ? sums : malloc(1);
        told->nnow = n;
        own_snap_turn.sums = n ? NULL : sums;
    }
    own_snap_turn_end();
    own_snap_beside_swap();
    return sorted > 0 && told->now ? (int64_t)n : -1;
}
/* The owner, which has looked at `sector`: from now on the others have what it read, until one of them says otherwise. The
 * numbers of that into `out`; -1: it was not read. */
static int64_t own_snap_look_tell(uint64_t sector, uint64_t *out) {
    own_snap_told *told = own_snap_told_at(sector);
    own_snap_ix *own = told && told->now ? malloc(((size_t)told->nnow + 1u) * sizeof(*own)) : NULL;
    if (!own) {
        return -1;
    }
    memcpy(own, told->now, (size_t)told->nnow * sizeof(*own));
    free(told->sums);
    told->sums = own;
    told->count = told->nnow;
    own_snap_solvers_forget(told, UINT64_MAX);
    own_snap_check_parts(own, told->count, out);
    return 0;
}
/* The other PC, which has looked at it: its answer to the owner's numbers. -1: it was not read, and the answer says so. */
static int64_t own_snap_look_answer(uint64_t sector, const uint64_t *parts) {
    own_snap_told *told = own_snap_told_at(sector);
    own_snap_answer_end();
    if (!told || !told->now) {
        return -1;
    }
    own_snap_answer_make(told->now, told->nnow, parts);
    told->now = NULL;
    told->nnow = 0;
    return 0;
}
/* The whole of `sector` as it is after step `tick`, all at once: the owner (`parts` NULL) for itself, another PC for its
 * answer to these numbers. How many objects it has; -1: it can not be read. Another sector may be looked at in portions at
 * the same time (a turn that goes on is checked in any step): that look waits, and goes on as if nothing had been. */
static int64_t own_snap_turn_now(uint64_t sector, uint64_t tick, const uint64_t *parts) {
    static __typeof__(own_snap_beside) half;
    memcpy(&half, &own_snap_beside, sizeof(half));
    memset(&own_snap_beside, 0, sizeof(own_snap_beside));
    const int ok = own_snap_look_begin(sector, UINT32_MAX) > 0 && own_snap_look_read(tick, 0, 1) == 0;
    const int64_t n = ok ? own_snap_look_end() : -1;
    own_snap_beside_swap();
    own_snap_turn_end(); /* what one that failed has left */
    own_snap_beside_swap();
    memcpy(&own_snap_beside, &half, sizeof(half));
    return parts && own_snap_look_answer(sector, parts) < 0 ? -1 : n;
}
/* The answer into `out`: which parts are others, and the sums of their objects; one byte alone when there is none, for the
 * owner waits for it. The bytes, -1: no room. */
static int64_t own_snap_turn_answer(unsigned char *out, size_t room) {
    const size_t sums = (size_t)own_snap_answer.count * sizeof(own_snap_ix);
    const size_t size = own_snap_answer.sums ? sizeof(own_snap_answer.others) + sums : 1u;
    if (size <= room && size > 1u) {
        memcpy(out, &own_snap_answer.others, sizeof(own_snap_answer.others));
        memcpy(out + sizeof(own_snap_answer.others), own_snap_answer.sums, sums);
    } else if (room) {
        *out = 0;
    }
    own_snap_answer_end();
    return size <= room ? (int64_t)size : -1;
}

/* What the last check found, for the log. By section (by four bits of each): how many objects are otherwise in it, and the
 * first of them. */
#define OWN_SNAP_CHECK_NAMES 100u
static struct {
    /* the owner's; with other sums; only the other PC has; only the owner has */
    uint32_t objects, other, there, here;
    uint32_t moved; /* of all these: the owner has it otherwise than it told */
    uint32_t mends; /* of all these: a turn more mends it, see OWN_SNAP_CHECK_PASSING */
    uint32_t rest; /* otherwise in no section: another zone, or what its engines do */
    uint32_t section[OWN_SNAP_SECTIONS];
    /* by section; then only there; then only here; then the rest */
    char first[OWN_SNAP_SECTIONS + 3u][OWN_SNAP_CHECK_NAMES];
    char only[240]; /* the first ones only the owner has once more, each with what it is */
} own_snap_checked;
/* The sections nav, navt, attn and steer: X4's pathing pass goes over a sector that stands still, on every PC for itself, and
 * writes them behind any turn. MEASURED, s73-busy: the same ships had them otherwise behind each of four turns. */
#define OWN_SNAP_CHECK_PASSING (0xfULL << 4u * 3u | 0xfULL << 4u * 4u | 0xfULL << 4u * 5u | 0xfULL << 4u * 12u)
static void own_snap_checked_name(unsigned at, uint64_t key) {
    char *const names = own_snap_checked.first[at];
    const size_t used = strlen(names);
    if (used + 18u <= OWN_SNAP_CHECK_NAMES) { /* what stands before them, sixteen digits, the end */
        snprintf(names + used, OWN_SNAP_CHECK_NAMES - used, "%s%llx", used ? "/" : ":",
                 (unsigned long long)key);
    }
}
/* What the thing `key` is that the other PC lacks: its macro, or its type's address in X4 when that does not read. Only here
 * can anybody look that up. */
static void own_snap_checked_only(uint64_t key) {
    const unsigned char *const object = join_object(own_snap_runtime(key));
    char *const only = own_snap_checked.only;
    const size_t used = strlen(only), size = sizeof(own_snap_checked.only);
    uintptr_t vtable = 0;
    char macro[72];
    own_snap_macro_name(object, macro, sizeof(macro));
    if (macro[0] == '-' && object && join_read(object, &vtable, 8)) {
        snprintf(macro, sizeof(macro), "%llx", (unsigned long long)X4R(vtable));
    }
    if (used + strlen(macro) + 19u <= size) { /* what stands before it, sixteen digits, a colon, the end */
        snprintf(only + used, size - used, "%s%llx:%s", used ? "/" : " only=", (unsigned long long)key, macro);
    }
}
static void own_snap_checked_add(const own_snap_ix *its, const own_snap_ix *own, const own_snap_ix *told) {
    own_snap_checked.moved += own && told ? own->hash != told->hash : own != told;
    if (!its || !own) {
        own_snap_checked.mends++; /* the next turn makes it there, or takes it away */
        own_snap_checked.there += !own;
        own_snap_checked.here += !its;
        own_snap_checked_name(OWN_SNAP_SECTIONS + !its, (own ? own : its)->key);
        if (own) {
            own_snap_checked_only(own->key);
        }
        return;
    }
    own_snap_checked.other++;
    own_snap_checked.mends +=
            its->nib == own->nib || ((its->nib ^ own->nib) & ~(uint64_t)OWN_SNAP_CHECK_PASSING) != 0;
    for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
        if ((its->nib ^ own->nib) >> (4u * s) & 15u) {
            own_snap_checked.section[s]++;
            own_snap_checked_name(s, own->key);
        }
    }
    if (its->nib == own->nib) {
        own_snap_checked.rest++;
        own_snap_checked_name(OWN_SNAP_SECTIONS + 2u, own->key);
    }
}
/* What another PC has of the sector `told`, `*n` sums: its answer, and what the owner told of all else. NULL: it is none. */
static own_snap_ix *own_snap_check_theirs(const own_snap_told *told, const unsigned char *bytes,
                                          size_t length, uint32_t *n) {
    uint64_t others = 0;
    uint32_t nsums = 0;
    *n = 0;
    if (length < sizeof(others)) {
        return NULL;
    }
    memcpy(&others, bytes, sizeof(others));
    own_snap_ix *sums = own_snap_sums_read(bytes + sizeof(others), length - sizeof(others), &nsums);
    own_snap_ix *all = sums ? malloc(((size_t)nsums + told->count + 1u) * sizeof(*all)) : NULL;
    for (uint32_t i = 0, k = 0; all && (i < nsums || k < told->count);) {
        if (k < told->count && others >> own_snap_check_part(told->sums[k].key) & 1u) {
            k++;
        } else {
            const int is_its = k == told->count || (i < nsums && sums[i].key < told->sums[k].key);
            all[(*n)++] = is_its ? sums[i++] : told->sums[k++];
        }
    }
    free(sums);
    return all;
}
/* The owner: another PC's answer about `sector`. How many objects the two had otherwise in the step of the turn, and in the
 * upper half how many of these a turn more mends; -1: it is none, or this PC did not read its own then. From now on the
 * others have what the answer says. */
static int64_t own_snap_turn_check(uint64_t sector, const unsigned char *bytes, size_t length) {
    own_snap_told *told = own_snap_told_at(sector);
    uint32_t n = 0;
    own_snap_ix *theirs = told && told->now ? own_snap_check_theirs(told, bytes, length, &n) : NULL;
    if (!theirs) {
        return -1;
    }
    memset(&own_snap_checked, 0, sizeof(own_snap_checked));
    own_snap_checked.objects = told->nnow;
    for (uint32_t i = 0, k = 0; i < n || k < told->nnow;) {
        const own_snap_ix *its = i < n ? &theirs[i] : NULL, *own = k < told->nnow ? &told->now[k] : NULL;
        if (its && own && its->key != own->key) {
            its = its->key < own->key ? its : NULL;
            own = its ? NULL : own;
        }
        i += its != NULL;
        k += own != NULL;
        if (!its || !own || its->hash != own->hash) {
            own_snap_checked_add(its, own, own_snap_sum_of(told->sums, told->count, (own ? own : its)->key));
        }
    }
    free(told->now);
    free(told->sums);
    told->now = NULL;
    told->nnow = 0;
    told->sums = theirs;
    told->count = n;
    told->nmade = 0; /* theirs have them, or they were not made there */
    uint64_t others = 0;
    memcpy(&others, bytes, sizeof(others)); /* it is there: `theirs` were read behind it */
    own_snap_solvers_forget(told, others);
    return (int64_t)own_snap_checked.mends << 32 |
           ((int64_t)own_snap_checked.other + own_snap_checked.there + own_snap_checked.here);
}

/* The section of the ships' motion solvers. */
#define OWN_SNAP_SOLVERS 14
/* The object with this key is not here, or in `sector`, and nothing newer was told of it: quick.h does so of all `section`s but
 * the solvers. The records of one object stand together. */
static int own_snap_key_in(uint64_t key, const unsigned char *sector, int section) {
    static uint64_t last;
    static const unsigned char *of;
    static int in, is_newer;
    if (key != last || sector != of) {
        const unsigned char *object = own_snap_anywhere(key);
        last = key;
        of = sector;
        is_newer = own_snap_is_newer(key);
        in = !object || own_snap_within(object, (uintptr_t)sector);
        own_snap_turn_in.left_out += !in || is_newer;
    }
    return in && (!is_newer || section == OWN_SNAP_SOLVERS);
}
/* What is no longer in `sector` goes out of `t`: a ship that left it since is worked out elsewhere. */
static void own_snap_only_in(join_tables *t, const unsigned char *sector) {
    (void)own_snap_key_in(0, NULL, 0); /* another moment than the last one */
#define OWN_SNAP_STAY(s, f)                                     \
    {                                                           \
        uint32_t kept = 0;                                      \
        for (uint32_t i = 0; i < t->n##f; i++) {                \
            if (own_snap_key_in(t->f[i].portable, sector, s)) { \
                t->f[kept++] = t->f[i];                         \
            }                                                   \
        }                                                       \
        t->n##f = kept;                                         \
    }
    OWN_SNAP_EACH_TOLD(OWN_SNAP_STAY)
#undef OWN_SNAP_STAY
}

/* The zones of a piece are made (a test has its own). */
static void (*own_snap_turn_makes)(const own_snap_make_rec *, uint32_t) = own_snap_make;
/* The next `size` bytes of a piece; NULL: it has fewer. */
static const unsigned char *own_snap_next(const unsigned char **at, size_t *left, size_t size) {
    const unsigned char *own = *at;
    if (size > *left) {
        return NULL;
    }
    *at += size;
    *left -= size;
    return own;
}
static int own_snap_next_count(const unsigned char **at, size_t *left, uint32_t most, uint32_t *n) {
    const unsigned char *own = own_snap_next(at, left, 4);
    if (own) {
        memcpy(n, own, 4);
    }
    return own && *n <= most;
}
/* What the owner no longer has and own_snap_remove left here, for the log: its key, why, its kind and its macro, and the macro
 * of what it is in; of a zone also how many things are in it, and the key, the kind and the macro of the first. */
static void own_snap_turn_stays(char *text, size_t size) {
    const unsigned char *const object = join_object(own_snap_runtime(own_snap_rm.refused_key));
    const unsigned char *in = NULL;
    uintptr_t vtable = 0;
    char name[64], in_name[64];
    if (object) {
        (void)join_read(object, &vtable, 8);
        (void)join_read(object + OWN_SNAP_PARENT_OFFSET, &in, 8);
    }
    own_snap_macro_name(object, name, sizeof(name));
    own_snap_macro_name(in, in_name, sizeof(in_name));
    snprintf(text, size, "%llx:%s:%llx:%s:%s", (unsigned long long)own_snap_rm.refused_key, own_snap_rm.refused_why,
             (unsigned long long)(vtable ? X4R(vtable) : 0), name, in_name);
    own_snap_nodes kids = {0};
    if (object && own_snap_is_class(object, X4_ZONE_CLASS_ZONE) && own_snap_kids(object, &kids) && kids.n) {
        const size_t used = strlen(text);
        vtable = 0;
        (void)join_read(kids.p[0], &vtable, 8);
        own_snap_macro_name(kids.p[0], name, sizeof(name));
        snprintf(text + used, size - used, ":%llu:%llx:%llx:%s", (unsigned long long)kids.n,
                 (unsigned long long)own_snap_hit_by(kids.p[0] + 8),
                 (unsigned long long)(vtable ? X4R(vtable) : 0), name);
    }
    free(kids.p);
}
/* The owner's piece of `sector`, or a part of it, into this world: the package with its length, the keys of what is gone, the
 * zones to make, the zone each object sits in and what the engines do, each with its count. `begins`: it is the piece, or
 * its first part. How many of its objects are not here or otherwise, -1: it is none. One that is cut short changes
 * nothing. */
static int64_t own_snap_turn_put(uint64_t sector, const unsigned char *bytes, size_t length, int begins) {
    static own_snap_make_rec make[OWN_SNAP_MAKE_MAX];
    static uint64_t gone[OWN_SNAP_GONE_MAX];
    const unsigned char *at = bytes, *root = own_snap_anywhere(sector), *package = NULL, *own = NULL, *zones = NULL;
    const unsigned char *drives = NULL;
    size_t left = length;
    uint32_t size = 0, ngone = 0, nmake = 0, nzones = 0, ndrives = 0;
    own_snap_named_nlacks = own_snap_named_over = 0;
    if (!own_snap_refused[0]) {
        own_snap_refused_of = sector;
    }
    int ok = root && own_snap_next_count(&at, &left, UINT32_MAX, &size) &&
             (package = own_snap_next(&at, &left, size)) != NULL;
    ok = ok && own_snap_next_count(&at, &left, OWN_SNAP_GONE_MAX, &ngone) &&
         (own = own_snap_next(&at, &left, (size_t)ngone * 8u)) != NULL;
    if (ok) {
        memcpy(gone, own, (size_t)ngone * 8u);
        ok = own_snap_next_count(&at, &left, OWN_SNAP_MAKE_MAX, &nmake) &&
             (own = own_snap_next(&at, &left, (size_t)nmake * sizeof(*make))) != NULL &&
             own_snap_next_count(&at, &left, OWN_SNAP_ZONES_MAX, &nzones) &&
             (zones = own_snap_next(&at, &left, (size_t)nzones * sizeof(own_snap_zone_rec))) != NULL &&
             own_snap_next_count(&at, &left, OWN_SNAP_DRIVES_MAX, &ndrives) &&
             (drives = own_snap_next(&at, &left, (size_t)ndrives * sizeof(own_snap_drive_rec))) != NULL && !left;
    }
    if (!ok) {
        own_snap_refuse("piece", root ? "length" : "no_sector");
        return -1;
    }
    LARGE_INTEGER f, from, state, last, now;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&from);
    memcpy(make, own, (size_t)nmake * sizeof(*make));
    const uint32_t left_zones = nmake - own_snap_brings_sift(sector, make, nmake);
    uint32_t named = left_zones, brought = 0;
    nmake -= left_zones;
    own_snap_turn_had *const had = &own_snap_turn_in;
    had->gone += ngone;
    had->make += nmake;
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    own_snap_cr.row.refused_why = "-";
    if (begins) {
        own_snap_make_release(); /* the last piece's zones: their ships moved in or not */
    }
    if (nmake) {
        /* Before the records that name them, and at once in their sector, an empty one, too: X4's event that
         * puts it there waits in a sector that stands still here, and the zone was in none (q68-first: 10 of
         * the 15 objects that were otherwise after 58 turns). */
        const uint32_t lack = own_snap_brings_lack(sector, make, nmake);
        own_snap_make_at_once = 1;
        own_snap_turn_makes(make, nmake);
        own_snap_make_at_once = 0;
        for (uint32_t i = 0; i < nmake; i++) {
            if (make[i].sector == sector) {
                x4sown_zone_told(own_snap_runtime(make[i].key));
            } else {
                named++; /* its own sector's turn tells it, and that it is gone (brings_of.h) */
            }
        }
        brought = lack - own_snap_brings_lack(sector, make, nmake);
        had->made += own_snap_cr.row.made;
        had->make_there += own_snap_cr.row.exists;
        had->kids_elsewhere += own_snap_cr.row.kids_elsewhere;
        had->kids_elsewhere_key = had->kids_elsewhere_key ? had->kids_elsewhere_key : own_snap_cr.row.kids_elsewhere_key;
        if (own_snap_cr.row.refused && !had->unmade) {
            had->unmade_key = own_snap_cr.row.refused_key;
            had->unmade_why = own_snap_cr.row.refused_why;
        }
        had->unmade += own_snap_cr.row.refused;
    }
    if (named) {
        had->brings += named;
        had->brought += brought;
        x4sown_zone_brings(named, brought, left_zones, 0);
    }
    own_snap_zones_put_of(zones, nzones, root); /* before the places: they are in the frames of these zones */
    const uint32_t astray = own_snap_zones_apart();
    had->moved += own_snap_zn.moved;
    if (!had->where[0]) {
        memcpy(had->where, own_snap_zn_where, sizeof(had->where));
    }
    had->astray += astray;
    had->highway += own_snap_zn.highway;
    had->elsewhere += own_snap_zn.elsewhere;
    had->elsewhere_key = had->elsewhere_key ? had->elsewhere_key : own_snap_zn.elsewhere_key;
    had->beyond += own_snap_zn.beyond;
    had->beyond_key = had->beyond_key ? had->beyond_key : own_snap_zn.beyond_key;
    had->out += own_snap_zn.out;
    had->dock += own_snap_zn.dock;
    had->room += own_snap_zn.room;
    if (own_snap_zn.room) {
        had->room_dock = own_snap_zn.room_dock;
        had->room_ship = own_snap_zn.room_ship;
    }
    own_snap_tows_put(drives, ndrives, root); /* a thing that is towed flies otherwise than one that drifts */
    own_snap_parks_put(drives, ndrives, root);
    QueryPerformanceCounter(&state);
    const uint64_t wheels = own_snap_wheels();
    own_snap_misfits = 0;
    own_snap_rest_turn(sector, zones, nzones, begins);
    int64_t apart = size ? own_snap_state_set(package, size, root) : 0;
    own_snap_rest_turn_end();
    had->misfits += own_snap_misfits;
    had->wheels += (uint32_t)(own_snap_wheels() - wheels);
    if (apart < 0) {
        return -1;
    }
    had->lack = size && !had->lack ? own_snap_named_lack : had->lack;
    for (uint32_t i = 0; i < nmake; i++) {
        if (make[i].sector == sector && !own_snap_anywhere(make[i].key)) { /* X4 did not make it */
            own_snap_named_lacks_add(make[i].key);
        }
    }
    own_snap_aims_put(drives, ndrives, root);
    own_snap_drives_put(drives, ndrives, root);
    own_snap_boxes_keep(drives, ndrives);
    apart += astray + own_snap_dr.lost;
    had->missing += (uint32_t)apart;
    QueryPerformanceCounter(&last);
    if (ngone) {
        own_snap_remove(gone, ngone);
        had->removed += own_snap_rm.removed;
        had->refused += own_snap_rm.refused;
        had->with += own_snap_rm.with;
        had->absent += own_snap_rm.absent;
        had->ending += own_snap_rm.ending;
        if (own_snap_rm.refused && !had->stays[0]) {
            own_snap_turn_stays(had->stays, sizeof(had->stays));
        }
    }
    QueryPerformanceCounter(&now);
    const uint32_t whole = (uint32_t)own_snap_us(from, now, f);
    had->took[0] += (uint32_t)own_snap_us(from, state, f);
    had->took[1] += (uint32_t)own_snap_us(state, last, f);
    had->took[2] += (uint32_t)own_snap_us(last, now, f);
    had->took[3] = whole > had->took[3] ? whole : had->took[3];
    return apart;
}
/* Every PC but the owner: take the piece of `sector` in that `slot` told, or its part `part` (from 1 on; `more`: others
 * follow). As own_snap_turn_put. */
static int64_t own_snap_turn_set(uint64_t sector, const unsigned char *bytes, size_t length, uint32_t slot,
                                 uint32_t part, int32_t more) {
    __typeof__(own_snap_turn_kept[0]) *kept = &own_snap_turn_kept[slot < 9u ? slot : 0];
    own_snap_newer_list *const newer = &own_snap_newer[slot < 9u ? slot : 0];
    const int begins = part <= 1u;
    newer->n = begins ? 0 : newer->n;
    newer->is_open = more != 0;
    own_snap_not_taken[0] = 0;
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
    if (!begins) {
        own_snap_turn_in = kept->in;
    }
    own_snap_boxes_list *const boxes = &own_snap_boxes_kept[slot < 9u ? slot : 0];
    boxes->n = begins ? 0 : boxes->n;
    own_snap_newer_now = newer;
    own_snap_boxes_now = boxes;
    own_snap_rest_part(slot, begins, more != 0);
    const int64_t apart = own_snap_turn_put(sector, bytes, length, begins);
    own_snap_rest_part_end(more != 0);
    own_snap_newer_now = NULL;
    own_snap_boxes_now = NULL;
    if (!more && boxes->n) {
        own_snap_boxes_put(boxes, own_snap_anywhere(sector));
    }
    x4sown_absent_here(slot, begins, own_snap_named_lacks, own_snap_named_nlacks, own_snap_named_over);
    newer->n = more ? newer->n : 0;
    if (!begins && !own_snap_not_taken[0]) {
        memcpy(own_snap_not_taken, kept->not_taken, sizeof(own_snap_not_taken));
    }
    if (more) {
        kept->in = own_snap_turn_in;
        memcpy(kept->not_taken, own_snap_not_taken, sizeof(own_snap_not_taken));
        own_snap_not_taken[0] = 0;
    } else {
        x4sown_misfits(sector, own_snap_turn_in.misfits);
    }
    return apart;
}

/* The runtime IDs of all objects in `sector` into `runtimes` (`room` of them fit); how many there are, -1: not read. */
static int64_t own_snap_turn_under(uint64_t sector, uint64_t *runtimes, size_t room) {
    return own_snap_sector_runtimes(own_snap_fold_key(sector), runtimes, room);
}

/* The sectors whose turn ended since the last op 21, for its row. */
static char own_snap_turn_row[2048];
static void own_snap_turn_note(uint64_t sector, uint32_t owner, uint64_t bytes, uint64_t events, uint64_t looks) {
    const size_t used = strlen(own_snap_turn_row);
    snprintf(own_snap_turn_row + used, sizeof(own_snap_turn_row) - used,
             "%ssector=%llx owner=%u bytes=%llu left_out=%u missing=%u gone=%u removed=%u refused=%u"
             " make=%u made=%u moved=%u astray=%u highway=%u nameless=%llu events=%llu looks=%llu"
             " out=%u dock=%u room=%u room_dock=%llx room_ship=%llx flies=%llu/%llu ways=%llu/%llu/%llu:%llx:%u"
             " drifts=%llu inside=%llu missiles=%llu steers=%llu/%llu jumps=%llu guns=%llu deployed=%llu modes=%llu loads=%llu hits=%llu stores=%llu halts=%llu tows=%llu/%llu holds=%llu/%llu/%llu ends=%llu with=%u absent=%u ending=%u brings=%u/%u"
             " aims=%llu/%llu/%llu aims_lost=%llu aims_stiff=%llu aims_left=%llu lists=%llu engines=%llu busy=%llu"
             " wheels=%u took=%u/%u/%u/%u%s%s%s%s",
             used ? " | " : "", (unsigned long long)sector, owner, (unsigned long long)bytes,
             own_snap_turn_in.left_out, own_snap_turn_in.missing, own_snap_turn_in.gone, own_snap_turn_in.removed,
             own_snap_turn_in.refused, own_snap_turn_in.make, own_snap_turn_in.made, own_snap_turn_in.moved,
             own_snap_turn_in.astray, own_snap_turn_in.highway, (unsigned long long)own_snap_zn_nameless,
             (unsigned long long)events,
             (unsigned long long)looks, own_snap_turn_in.out, own_snap_turn_in.dock, own_snap_turn_in.room,
             (unsigned long long)own_snap_turn_in.room_dock, (unsigned long long)own_snap_turn_in.room_ship,
             (unsigned long long)own_snap_flies_made, (unsigned long long)own_snap_flies_none,
             (unsigned long long)own_snap_ways_made, (unsigned long long)own_snap_ways_none,
             (unsigned long long)own_snap_ways_past, (unsigned long long)own_snap_ways_past_key, own_snap_ways_past_why,
             (unsigned long long)own_snap_drifts_taken, (unsigned long long)join_movers_inside,
             (unsigned long long)own_snap_missiles_moved, (unsigned long long)own_snap_steers_made,
             (unsigned long long)own_snap_models_made, (unsigned long long)own_snap_jumps_set,
             (unsigned long long)own_snap_guns_taken, (unsigned long long)own_snap_deployed_taken,
             (unsigned long long)own_snap_modes_taken, (unsigned long long)own_snap_loads_taken,
             (unsigned long long)own_snap_hits_taken, (unsigned long long)own_snap_stores_taken,
             (unsigned long long)own_snap_halts_taken, (unsigned long long)own_snap_tows_taken,
             (unsigned long long)own_snap_tows_none, (unsigned long long)own_snap_holds_taken,
             (unsigned long long)own_snap_holds_none, (unsigned long long)own_snap_holds_left,
             (unsigned long long)own_snap_ends_taken, own_snap_turn_in.with,
             own_snap_turn_in.absent, own_snap_turn_in.ending, own_snap_turn_in.brings, own_snap_turn_in.brought,
             (unsigned long long)own_snap_aims_told,
             (unsigned long long)own_snap_aims_given, (unsigned long long)own_snap_aims_cleared,
             (unsigned long long)own_snap_aims_lost, (unsigned long long)own_snap_aims_stiff,
             (unsigned long long)own_snap_aims_left, (unsigned long long)own_snap_aims_lists,
             (unsigned long long)own_snap_engines_taken, (unsigned long long)own_snap_busy_summed,
             own_snap_turn_in.wheels, own_snap_turn_in.took[0],
             own_snap_turn_in.took[1], own_snap_turn_in.took[2], own_snap_turn_in.took[3], own_snap_turn_in.stays[0] ? " stays=" : "",
             own_snap_turn_in.stays, own_snap_not_taken[0] ? " not_taken=" : "", own_snap_not_taken);
    const size_t behind = strlen(own_snap_turn_row);
    snprintf(own_snap_turn_row + behind, sizeof(own_snap_turn_row) - behind, " heats=%llu/%llu/%llu/%llu tows_undone=%llu",
             (unsigned long long)own_snap_heats_told, (unsigned long long)own_snap_heats_taken,
             (unsigned long long)own_snap_heats_cooled, (unsigned long long)own_snap_heats_none,
             (unsigned long long)own_snap_tows_undone);
    if (own_snap_turn_in.lack) {
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " lack=%llx",
                 (unsigned long long)own_snap_turn_in.lack);
    }
    if (own_snap_turn_in.elsewhere) {
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " elsewhere=%u:%llx",
                 own_snap_turn_in.elsewhere, (unsigned long long)own_snap_turn_in.elsewhere_key);
    }
    if (own_snap_turn_in.beyond) {
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " beyond=%u:%llx",
                 own_snap_turn_in.beyond, (unsigned long long)own_snap_turn_in.beyond_key);
    }
    if (own_snap_turn_in.kids_elsewhere) {
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " kids_elsewhere=%u:%llx",
                 own_snap_turn_in.kids_elsewhere, (unsigned long long)own_snap_turn_in.kids_elsewhere_key);
    }
    if (own_snap_turn_in.make != own_snap_turn_in.made) { /* so many were here, so many could not be made: the first, why */
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " make_there=%u unmade=%u:%llx:%s",
                 own_snap_turn_in.make_there, own_snap_turn_in.unmade, (unsigned long long)own_snap_turn_in.unmade_key,
                 own_snap_turn_in.unmade_why ? own_snap_turn_in.unmade_why : "-");
    }
    if (own_snap_turn_in.where[0]) {
        const size_t end = strlen(own_snap_turn_row);
        snprintf(own_snap_turn_row + end, sizeof(own_snap_turn_row) - end, " where=%s", own_snap_turn_in.where);
    }
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
    own_snap_not_taken[0] = 0;
}
/* The sectors whose turn was checked since the last op 21, for a row of their own. */
static char own_snap_checks_row[1400];
/* The owner: slot `slot` answered about `sector`, and own_snap_turn_check compared that. Of what is otherwise: SECTION=how
 * many:the first of them. */
static void own_snap_turn_checked(uint64_t sector, uint32_t slot) {
    char *const row = own_snap_checks_row;
    const size_t size = sizeof(own_snap_checks_row);
    size_t used = strlen(row);
    snprintf(row + used, size - used, "%ssector=%llx from=%u objects=%u other=%u there=%u%s here=%u%s moved=%u%s",
             used ? " | " : "", (unsigned long long)sector, slot, own_snap_checked.objects, own_snap_checked.other,
             own_snap_checked.there, own_snap_checked.first[OWN_SNAP_SECTIONS], own_snap_checked.here,
             own_snap_checked.first[OWN_SNAP_SECTIONS + 1u], own_snap_checked.moved, own_snap_checked.only);
    for (unsigned s = 0; s < OWN_SNAP_SECTIONS; s++) {
        if (own_snap_checked.section[s]) {
            used = strlen(row);
            snprintf(row + used, size - used, " %s=%u%s", own_snap_section_names[s], own_snap_checked.section[s],
                     own_snap_checked.first[s]);
        }
    }
    if (own_snap_checked.rest) {
        used = strlen(row);
        snprintf(row + used, size - used, " rest=%u%s", own_snap_checked.rest,
                 own_snap_checked.first[OWN_SNAP_SECTIONS + 2u]);
    }
}
/* Op 21, every PC after every step while the carry is spread: `text` is "<steps of a round> <PCs>". The row names the
 * sectors whose turn ended in this step; none: "". A second line, if there is one, names those that were checked. */
static int own_snap_turns(const char *text, uint64_t tick, char *why, size_t n) {
    x4sown_turns_go(tick, (const unsigned char *)text, strlen(text));
    snprintf(own_snap_status_text, sizeof(own_snap_status_text), "%s", own_snap_turn_row);
    if (own_snap_turn_row[0]) {
        own_snap_turn_weights(own_snap_status_text, sizeof(own_snap_status_text) - sizeof(own_snap_checks_row) - 1u);
    }
    if (own_snap_checks_row[0]) {
        const size_t used = strlen(own_snap_status_text);
        snprintf(own_snap_status_text + used, sizeof(own_snap_status_text) - used, "\n%s", own_snap_checks_row);
    }
    own_snap_turn_row[0] = own_snap_checks_row[0] = 0;
    own_snap_lost_why("turns_lost", why, n);
    return !x4sown_leave_count(3);
}
#include "session/own_snap/words_of.h"
/* At the session's arm (op 20): nothing is told yet. */
static void own_snap_turns_by(void) {
    static const own_snap_turn_doors doors = {own_snap_turn_begin, own_snap_turn_list,  own_snap_turn_read,
                                              own_snap_turn_ready, own_snap_turn_piece, own_snap_turn_sums,
                                              own_snap_turn_know,  own_snap_turn_set,   own_snap_turn_note,
                                              own_snap_turn_under, own_snap_turn_parts,   own_snap_turn_now,
                                              own_snap_turn_answer, own_snap_turn_check,  own_snap_turn_checked,
                                              own_snap_look_begin,  own_snap_look_list,  own_snap_look_read,
                                              own_snap_look_end,    own_snap_look_tell,  own_snap_look_answer,
                                              own_snap_turn_alone,  own_snap_turn_has,   own_snap_zone_now,
                                              own_snap_words_of,    own_snap_words_unlike,
                                              own_snap_twice_keep,  own_snap_twice_compare};
    own_snap_twice_end();
    own_snap_turn_end();
    own_snap_beside_swap();
    own_snap_turn_end();
    own_snap_beside_swap();
    for (unsigned i = 0; i < OWN_SNAP_SCOPE_MAX; i++) {
        free(own_snap_told_of[i].sums);
        free(own_snap_told_of[i].now);
        free(own_snap_told_of[i].solvers);
    }
    memset(own_snap_told_of, 0, sizeof(own_snap_told_of));
    memset(own_snap_turn_kept, 0, sizeof(own_snap_turn_kept));
    own_snap_rest_forget();
    own_snap_turn_row[0] = own_snap_checks_row[0] = 0;
    own_snap_refused[0] = 0;
    memset(&own_snap_unread, 0, sizeof(own_snap_unread));
    memset(own_snap_turn_told, 0, sizeof(own_snap_turn_told));
    memset(own_snap_turn_same, 0, sizeof(own_snap_turn_same));
    memset(own_snap_turn_packed, 0, sizeof(own_snap_turn_packed));
    own_snap_turn_left = 0;
    x4sown_turns_by(&doors);
}
#endif
