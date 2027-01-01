#ifndef OWN_SNAP_HALTS_OF_H
#define OWN_SNAP_HALTS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What keeps a ship of an owned sector from travelling ----
 * Hits that use up what a travel drive stands (stores_of.h) switch it off for some seconds: X4 puts an influence into a list
 * of the ship (0x6d9600). It counts for as long as it is in the list, and X4 takes out those that are over at the first look
 * at the list 5 s after the last such look (0xa213a0). So a pilot may travel again on another step where the end or the next
 * look is another one, and at once where the list is empty: hits are worked out at the owner alone, and no section has the
 * list. MEASURED in the saves of two games, m68q-host and s69-fly: 97 and 77 ships were kept from it on one PC only.
 * Both go in a record of their own among those of the engines (drives_of.h), for each ship that has a list: with a turn that
 * closes the sector and with a ship that crosses. X4's own copy of a list makes a new influence, for nobody hears of it; the
 * way of a hit would tell the pilot's script once more.
 * Not covered: the other kinds of influence, less thrust above all; there were a few of them in those saves.
 * Included by drives_of.h. */

/* In the place of an engine's record (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    double next;          /* when X4 looks next for those that are over */
    double start, length; /* the one that ends last */
    uint64_t nothing;
    uint32_t value, is_kept; /* its value, a float; 0: there is none, the ship may travel */
    uint32_t nothing_either, mark; /* OWN_SNAP_HALT_MARK: no other record has that there */
    uint64_t nothing_more;
} own_snap_halt_rec;
#define OWN_SNAP_HALT_MARK 3u
_Static_assert(sizeof(own_snap_halt_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_halt_rec, mark) == offsetof(own_snap_drive_rec, on),
               "own_snap_halt_rec: the same place in a piece, and known by its mark");
#define OWN_SNAP_HALT_KIND 0x13    /* what a DisableTravelInfluence says it is */
#define OWN_SNAP_HALT_LIST 0x50u   /* the bytes of a list */
#define OWN_SNAP_HALT_NODES 32u    /* influences of one ship that are looked at */
#define OWN_SNAP_HALT_PROFILE 0x8u /* an influence: how long it lasts */
/* Since the start: ships that were kept from travelling here and not at their owner, or the other way round, or for another
 * time. */
static uint64_t own_snap_halts_taken;

static void own_snap_halt_copy_native(void *list, const void *from) {
    ((void (*)(void *, const void *))(void *)X4P(X4_RVA_INFLUENCE_LIST_COPY))(list, from);
}
static void own_snap_halt_sweep_native(void *list) {
    ((void (*)(void *))(void *)X4P(X4_RVA_INFLUENCE_LIST_SWEEP))(list);
}
/* tests replace them */
static void (*own_snap_halt_copy)(void *, const void *) = own_snap_halt_copy_native;
static void (*own_snap_halt_sweep)(void *) = own_snap_halt_sweep_native;

/* The list of `ship`; NULL: it has none, or is none of X4's ships. */
static unsigned char *own_snap_halt_list(unsigned char *ship) {
    join_attk_rec evades;
    unsigned char *list = NULL;
    return join_evade_read(ship, &evades) && join_read(ship + X4_OFF_OBJECT_INFLUENCES, &list, 8) ? list : NULL;
}

/* How long each influence in `list` lasts that keeps a ship from travelling, into `lasts`; how many. */
static uint32_t own_snap_halts_in(const unsigned char *list, unsigned char *lasts[OWN_SNAP_HALT_NODES]) {
    const unsigned char *open[OWN_SNAP_HALT_NODES + 1u];
    uint32_t n = 0, waits = 0;
    if (!join_read(list + X4_OFF_INFLUENCE_LIST_ROOT, &open[0], 8)) {
        return 0;
    }
    waits = open[0] != NULL;
    for (uint32_t looked = 0; waits && looked < OWN_SNAP_HALT_NODES; looked++) {
        uint64_t node[6]; /* parent, left, right, colour, kind, influence */
        unsigned char *last = NULL;
        if (!join_read(open[--waits], node, sizeof(node))) {
            continue;
        }
        if ((uint32_t)node[4] == OWN_SNAP_HALT_KIND && node[5] &&
            join_read((const unsigned char *)(uintptr_t)node[5] + OWN_SNAP_HALT_PROFILE, &last, 8) && last) {
            lasts[n++] = last;
        }
        for (unsigned side = 1; side <= 2; side++) {
            if (node[side] && waits < OWN_SNAP_HALT_NODES) {
                open[waits++] = (const unsigned char *)(uintptr_t)node[side];
            }
        }
    }
    return n;
}

/* What keeps `ship`, with the key `key`, from travelling; 0: it has no list. */
static int own_snap_halt_of(uint64_t key, unsigned char *ship, own_snap_halt_rec *r) {
    unsigned char *lasts[OWN_SNAP_HALT_NODES];
    unsigned char *list = key ? own_snap_halt_list(ship) : NULL;
    memset(r, 0, sizeof(*r));
    if (!list || !join_read(list + X4_OFF_INFLUENCE_LIST_NEXT_SWEEP, &r->next, 8)) {
        return 0;
    }
    r->key = key;
    r->mark = OWN_SNAP_HALT_MARK;
    const uint32_t n = own_snap_halts_in(list, lasts);
    for (uint32_t i = 0; i < n; i++) {
        double start = 0.0, length = 0.0;
        uint32_t value = 0;
        if (join_read(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_START, &start, 8) &&
            join_read(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_LENGTH, &length, 8) &&
            join_read(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_VALUE, &value, 4) &&
            (!r->is_kept || start + length > r->start + r->length)) {
            r->start = start;
            r->length = length;
            r->value = value;
            r->is_kept = 1;
        }
    }
    return 1;
}

/* Those of the ships of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for `nw`; how
 * many. */
static uint32_t own_snap_halts_tell(const join_tables *t, const uint64_t *w, uint32_t nw,
                                    own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        own_snap_halt_rec r;
        if ((!w || own_snap_has(w, nw, key)) && own_snap_halt_of(key, join_object(t->ids[i].runtime), &r)) {
            memcpy(&out[n++], &r, sizeof(r));
        }
    }
    return n;
}

/* A new list for `ship`, empty, as X4 makes one; NULL: no memory. */
static unsigned char *own_snap_halt_list_new(unsigned char *ship) {
    unsigned char *list = join_flight_alloc(OWN_SNAP_HALT_LIST);
    if (list) {
        memset(list, 0, OWN_SNAP_HALT_LIST);
        memcpy(list, &list, 8);
        memcpy(list + X4_OFF_INFLUENCE_LIST_FIRST, &list, 8);
        (void)join_poke((uintptr_t)(ship + X4_OFF_OBJECT_INFLUENCES), &list, 8);
    }
    return list;
}

/* `list` gets an influence that keeps its ship from travelling: a copy of one that stands here only. */
static void own_snap_halt_add(unsigned char *list, const own_snap_halt_rec *r) {
    uint64_t profile[8] = {(uintptr_t)X4P(X4_RVA_CONTINUOUS_PROFILE_VTABLE)};
    uint64_t influence[3] = {(uintptr_t)X4P(X4_RVA_DISABLE_TRAVEL_INFLUENCE_VTABLE), (uintptr_t)profile};
    uint64_t from[OWN_SNAP_HALT_LIST / 8u] = {(uintptr_t)from};
    uint64_t node[6] = {(uintptr_t)from, 0, 0, 1, OWN_SNAP_HALT_KIND, (uintptr_t)influence};
    memcpy((unsigned char *)profile + X4_OFF_CONTINUOUS_PROFILE_VALUE, &r->value, 4);
    memcpy((unsigned char *)profile + X4_OFF_CONTINUOUS_PROFILE_START, &r->start, 8);
    memcpy((unsigned char *)profile + X4_OFF_CONTINUOUS_PROFILE_LENGTH, &r->length, 8);
    from[X4_OFF_INFLUENCE_LIST_ROOT / 8u] = from[X4_OFF_INFLUENCE_LIST_FIRST / 8u] = (uintptr_t)node;
    from[X4_OFF_INFLUENCE_LIST_COUNT / 8u] = 1;
    own_snap_halt_copy(list, from);
}

/* `ship` is kept from travelling as `told` says, and no longer; 0: it is none of X4's ships, or there is no memory. */
static int own_snap_halt_put(unsigned char *ship, const own_snap_drive_rec *told) {
    unsigned char *lasts[OWN_SNAP_HALT_NODES];
    join_attk_rec evades;
    own_snap_halt_rec r;
    int is_new = 0;
    memcpy(&r, told, sizeof(r));
    if (!join_evade_read(ship, &evades)) {
        return 0;
    }
    unsigned char *list = own_snap_halt_list(ship);
    list = list ? list : own_snap_halt_list_new(ship);
    if (!list) {
        return 0;
    }
    uint32_t n = own_snap_halts_in(list, lasts);
    if (!r.is_kept && n) {
        const double at_once = 0.0;
        for (uint32_t i = 0; i < n; i++) { /* each is over, and X4 takes out what is */
            (void)join_poke((uintptr_t)(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_START), &at_once, 8);
            (void)join_poke((uintptr_t)(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_LENGTH), &at_once, 8);
        }
        (void)join_poke((uintptr_t)(list + X4_OFF_INFLUENCE_LIST_NEXT_SWEEP), &at_once, 8);
        own_snap_halt_sweep(list);
        is_new = 1;
    } else if (r.is_kept && !n) {
        own_snap_halt_add(list, &r);
        n = own_snap_halts_in(list, lasts);
        is_new = 1;
    }
    for (uint32_t i = 0; r.is_kept && i < n; i++) {
        is_new |= join_poke((uintptr_t)(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_START), &r.start, 8);
        is_new |= join_poke((uintptr_t)(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_LENGTH), &r.length, 8);
        is_new |= join_poke((uintptr_t)(lasts[i] + X4_OFF_CONTINUOUS_PROFILE_VALUE), &r.value, 4);
    }
    (void)join_poke((uintptr_t)(list + X4_OFF_INFLUENCE_LIST_NEXT_SWEEP), &r.next, 8);
    own_snap_halts_taken += is_new != 0;
    return 1;
}

/* In the step a sector opens that flew while it was handed over, on every PC (perf/sector_owner/fought.rs): X4 looks at the list
 * of `ship` the next time it is asked, and unless `stays` nothing keeps it from travelling any longer; a ship without a list gets
 * an empty one, for others may have one for it. 2: something kept it; 1: nothing did; 0: it is none of X4's ships, or there is no
 * memory. */
static int32_t own_snap_halt_opens(unsigned char *ship, int32_t stays) {
    unsigned char *lasts[OWN_SNAP_HALT_NODES];
    const uint64_t taken = own_snap_halts_taken;
    unsigned char *const list = own_snap_halt_list(ship);
    const int was = list && own_snap_halts_in(list, lasts);
    const double at_once = 0.0;
    if (was && stays) {
        (void)join_poke((uintptr_t)(list + X4_OFF_INFLUENCE_LIST_NEXT_SWEEP), &at_once, 8);
        return 2;
    }
    own_snap_halt_rec none;
    own_snap_drive_rec told;
    memset(&none, 0, sizeof(none));
    none.next = at_once;
    none.mark = OWN_SNAP_HALT_MARK;
    memcpy(&told, &none, sizeof(told));
    const int is_put = own_snap_halt_put(ship, &told);
    own_snap_halts_taken = taken; /* nobody told it */
    return is_put ? 1 + was : 0;
}
/* When that began which keeps `ship` from travelling longest; -1: nothing does (perf/sector_owner/hit_here.rs). */
static double own_snap_halt_began(unsigned char *ship) {
    own_snap_halt_rec r;
    return own_snap_halt_of(1, ship, &r) && r.is_kept ? r.start : -1.0;
}
/* A test's (X4MP_TEST_HIT_GAP): `ship` is kept from travelling from `start` on for `length` seconds, as behind a hit. */
static void own_snap_halt_keeps(unsigned char *ship, double start, double length) {
    const uint64_t taken = own_snap_halts_taken;
    own_snap_halt_rec r;
    own_snap_drive_rec told;
    memset(&r, 0, sizeof(r));
    r.next = r.start = start;
    r.length = length;
    r.is_kept = 1;
    r.mark = OWN_SNAP_HALT_MARK;
    memcpy(&told, &r, sizeof(told));
    (void)own_snap_halt_put(ship, &told);
    own_snap_halts_taken = taken; /* nobody told it */
}
/* A number for what keeps `ship` from travelling behind `now`: when it began and how long it lasts; 0: nothing does. X4 may not
 * have taken out yet what is over. */
static uint64_t own_snap_halt_number(unsigned char *ship, double now) {
    own_snap_halt_rec r;
    if (!own_snap_halt_of(1, ship, &r) || !r.is_kept || r.start + r.length <= now) {
        return 0;
    }
    r.next = 0.0;
    return own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
}

/* One number for what keeps the ships of `t` from travelling. */
static uint64_t own_snap_halts_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_halt_rec r;
        if (own_snap_halt_of(t->ids[i].portable, join_object(t->ids[i].runtime), &r)) {
            sum += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}
#endif
#endif
