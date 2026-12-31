#ifndef OWN_SNAP_PARKS_OF_H
#define OWN_SNAP_PARKS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Where a large ship is parked ----
 * A ship of the two largest classes can trade without lying in a dock: one action of a script ties it to
 * a trading place, and the same action cuts that (0xb92bc0). X4 looks for this tie when a script asks
 * whether the ship is parked. A pilot who begins anew leaves first when it is, and goes on with its order
 * when not. In an owned sector that script runs on the owner's PC alone, and nothing told the others.
 * So a turn that closes the sector or takes it together for a save tells of each such ship, with nothing
 * in it too, and so does a crossing: at whose place it is parked, by which place of its own and at which one.
 * Every PC then ties and cuts with the two calls X4's action has, before the pilots of the sector begin.
 * First all that is cut: another ship may have the place now. A random word drawn there is this PC's own.
 * A TIE HAS TWO ENDS, and between two large ships both tell it, each from its side: with both places told it
 * comes out the same from either, and the second one finds it made. A ship with several, one that is traded
 * with by others as well, tells each, and only those nobody tells are cut.
 * Not covered: a script outside that asks while the sector has an owner; what is parked at something this PC
 * lacks (sown_prk_not); in which order a ship has several. Included by drives_of.h. */

/* MEASURED (ms-late-0591, 5,869, and towmeet114-0591, 1,215): in the third step behind a sector's opening the
 * pilot of the ship c0ae5 (bdf52) gave it an order on the PC that had owned the sector, and went on with the
 * old one on the other. Both lay in a zone, in no dock, and all else his script was told was alike. READING:
 * that script (orders.base) gives such an order only to a ship that is docked or parked. MEASURED in the
 * first game with this (parks206-0592, 1,195 to 1,287): bdf52 was tied at its owner alone, to bdcfc, and so
 * bdcfc to it, and NO tie was made on the other PC, in 16 tries. X4's finder of a place takes no name but
 * its hash of it, and got the name (READING, 0xa2c4d0). Its own loader finds both ends by that (0x8e5753). */

/* In the place of an engine's record (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    uint64_t at;         /* whose place it is parked at; 0: it is not */
    uint64_t own, place; /* X4's hashes of the names of its own place and of that one */
    uint32_t none[5];
    uint32_t mark; /* OWN_SNAP_PARK_MARK: no other record has that there */
    uint64_t nothing;
} own_snap_park_rec;
#define OWN_SNAP_PARK_MARK 8u
_Static_assert(sizeof(own_snap_park_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_park_rec, mark) == offsetof(own_snap_drive_rec, on),
               "own_snap_park_rec: the same place in a piece, and known by its mark");
/* X4's kind of these ties, */
#define OWN_SNAP_PARK_KIND 0x10u
/* its two classes of large ships, */
#define OWN_SNAP_PARK_L 0x5du
#define OWN_SNAP_PARK_XL 0x5eu
/* where a node has the end of a tie that is the object's own, and an end what X4 knows of the place, */
#define OWN_SNAP_PARK_END 0x10u
#define OWN_SNAP_PARK_PLACE 0x20u
#define OWN_SNAP_PARK_HASH 0x8u /* and in that the hash of its name, before the name */
#define OWN_SNAP_PARK_DOES 10u /* own_snap_dock_word: which call (9: tows_of.h) */

enum { OWN_SNAP_PARK_NAMED, OWN_SNAP_PARK_TIE, OWN_SNAP_PARK_CUT, OWN_SNAP_PARK_CALLS };
/* X4's: (object, the hash of a name) the place of that name, NULL: none; (ship, its place, the other's, the
 * other) the tie, NULL: none; (ship, the tie). Each with its first 16 bytes. */
static const struct {
    uint32_t rva;
    const char *sha;
} own_snap_park_code[OWN_SNAP_PARK_CALLS] = {
        {0x3d5c60u, "738186cc591b624e7dc5e82b19070bdb6f760a1bb84144a455ef4979ad20cd44"},
        {0x3d87e0u, "629e9c3f0e9fb642c395d0383b2dc974a06c2315bc6d19262f5987f09cb2924b"},
        {0x3d8a50u, "f9134d4d64b960d9816cb9f816ab12fc63f2a85e57a52eed260216c3d1d5e8e1"},
};
typedef void *(*own_snap_park_named_fn)(void *, const uint64_t *);
typedef void *(*own_snap_park_tie_fn)(void *, void *, void *, void *);
typedef void (*own_snap_park_cut_fn)(void *, void *);
static int own_snap_parks_known(void) {
    static int known;
    for (unsigned i = 0; !known && i < OWN_SNAP_PARK_CALLS; i++) {
        unsigned char first[16];
        if (!join_read((const void *)X4P(own_snap_park_code[i].rva), first, sizeof(first)) ||
            !hash_ok(first, sizeof(first), own_snap_park_code[i].sha)) {
            return 0;
        }
    }
    known = 1;
    return 1;
}

/* The `nth` tie of `ship` to a trading place: the end of it that is its own, and into `other` the one there;
 * NULL: it has no more. */
static unsigned char *own_snap_park_tie(const unsigned char *ship, unsigned nth,
                                        const unsigned char **other) {
    const unsigned char *const end = own_snap_ties(ship, OWN_SNAP_PARK_KIND);
    const unsigned char *node = end, *whose = NULL;
    for (unsigned i = 0; end && i < OWN_SNAP_TOW_NODES; i++) {
        if (!join_read(node, &node, 8) || !node || node == end) {
            return NULL;
        }
        if (join_read(node + OWN_SNAP_TOW_OTHER, other, 8) && *other &&
            join_read(*other + OWN_SNAP_TOW_WHOSE, &whose, 8) && whose && !nth--) {
            return (unsigned char *)(uintptr_t)(node + OWN_SNAP_PARK_END);
        }
    }
    return NULL;
}
/* The hash of the name of the place at the end `end` of a tie; 0: it has none. */
static uint64_t own_snap_park_place(const unsigned char *end) {
    const unsigned char *place = NULL;
    uint64_t hash = 0;
    return join_read(end + OWN_SNAP_PARK_PLACE, &place, 8) && place &&
                           join_read(place + OWN_SNAP_PARK_HASH, &hash, 8)
                   ? hash
                   : 0;
}

/* The `nth` place where the large ship at `object`, with the key `key`, is parked, 0 of a ship that is not
 * parked: nowhere. 0: it is no such ship, or a wreck, or has no more. */
static int own_snap_park_of(uint64_t key, const unsigned char *object, unsigned nth, own_snap_park_rec *r) {
    const unsigned char *there = NULL, *whose = NULL;
    uint32_t state = 0;
    memset(r, 0, sizeof(*r));
    if (!key || !object || !join_read(object + OWN_SNAP_TOW_STATE, &state, 4) || state ||
        !(own_snap_drive_class(object, OWN_SNAP_PARK_L) || own_snap_drive_class(object, OWN_SNAP_PARK_XL))) {
        return 0;
    }
    r->key = key;
    r->mark = OWN_SNAP_PARK_MARK;
    const unsigned char *const tie = own_snap_park_tie(object, nth, &there);
    if (tie && join_read(there + OWN_SNAP_TOW_WHOSE, &whose, 8) && whose) {
        r->at = own_snap_hit_by(whose + 8);
        r->own = r->at ? own_snap_park_place(tie) : 0; /* something no other PC knows: as nowhere */
        r->place = r->at ? own_snap_park_place(there) : 0;
    }
    return tie || !nth;
}

/* The records of the large ships of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`,
 * which has room for `nw`; how many. A ship with more places than room is told with as many. */
static uint32_t own_snap_parks_tell(const join_tables *t, const uint64_t *w, uint32_t nw,
                                    own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        const int is_told = !w || own_snap_has(w, nw, key);
        const unsigned char *const object = is_told ? join_object(t->ids[i].runtime) : NULL;
        own_snap_park_rec r;
        for (unsigned nth = 0; n < nw && own_snap_park_of(key, object, nth, &r); nth++) {
            if (!nth || r.at) {
                memcpy(&out[n++], &r, sizeof(r));
            }
        }
    }
    return n;
}

/* `ship` is tied as `r` says to the object `other`; `other` NULL: `tie`, its own end of one, is cut. */
static void own_snap_park_does_x4(unsigned char *ship, unsigned char *tie, unsigned char *other,
                                  const own_snap_park_rec *r) {
    unsigned char *const tls = own_snap_tls();
    if (!tls || !own_snap_parks_known()) {
        return;
    }
    const uint64_t before = own_snap_dock_word(tls, r->key, OWN_SNAP_PARK_DOES);
    if (other) {
        const own_snap_park_named_fn finds =
                (own_snap_park_named_fn)(void *)X4P(own_snap_park_code[OWN_SNAP_PARK_NAMED].rva);
        void *const own = finds(ship, &r->own), *const place = finds(other, &r->place);
        if (own && place) {
            const own_snap_park_tie_fn ties =
                    (own_snap_park_tie_fn)(void *)X4P(own_snap_park_code[OWN_SNAP_PARK_TIE].rva);
            (void)ties(ship, own, place, other);
        }
    } else {
        ((own_snap_park_cut_fn)(void *)X4P(own_snap_park_code[OWN_SNAP_PARK_CUT].rva))(ship, tie);
    }
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
}
/* As a test replaces it. */
static void (*own_snap_park_does)(unsigned char *, unsigned char *, unsigned char *,
                                  const own_snap_park_rec *) = own_snap_park_does_x4;

/* The ship of `r` is parked so here. */
static int own_snap_park_is(const unsigned char *ship, const own_snap_park_rec *r) {
    own_snap_park_rec mine;
    int is_so = 0;
    for (unsigned nth = 0; !is_so && own_snap_park_of(r->key, ship, nth, &mine); nth++) {
        is_so = !memcmp(&mine, r, sizeof(mine));
    }
    return is_so;
}
/* `mine` is among the `n` records at `bytes`. */
static int own_snap_park_told(const void *bytes, uint32_t n, const own_snap_park_rec *mine) {
    uint32_t i = 0;
    const unsigned char *const all = bytes;
    while (i < n && memcmp(all + (size_t)i * sizeof(*mine), mine, sizeof(*mine))) {
        i++;
    }
    return i < n;
}
/* Each tie of `ship` that is not among the `n` records at `bytes` is cut; `r`: one of them, the ship's. */
static void own_snap_park_cuts(unsigned char *ship, const void *bytes, uint32_t n,
                               const own_snap_park_rec *r) {
    const unsigned char *there = NULL;
    own_snap_park_rec mine;
    unsigned char *tie = NULL;
    for (unsigned nth = 0; (tie = own_snap_park_tie(ship, nth, &there)) != NULL;) {
        const int is_known = own_snap_park_of(r->key, ship, nth, &mine) && mine.at;
        if (is_known && !own_snap_park_told(bytes, n, &mine)) {
            own_snap_park_does(ship, tie, NULL, &mine);
            x4sown_parks_cut(r->key, mine.at, r->at);
        }
        nth += own_snap_park_tie(ship, nth, &there) == tie;
    }
}

/* The large ships among the `n` records at `bytes` (at any address) are parked as told; `sector` as
 * own_snap_drives_put has it. */
static void own_snap_parks_put(const void *bytes, uint32_t n, const unsigned char *sector) {
    enum { CUTS, TIES, STEPS };
    for (unsigned step = 0; step < STEPS; step++) {
        for (uint32_t i = 0; i < n; i++) {
            own_snap_park_rec r, mine;
            memcpy(&r, (const unsigned char *)bytes + (size_t)i * sizeof(r), sizeof(r));
            const uint64_t runtime = r.mark == OWN_SNAP_PARK_MARK ? own_snap_runtime(r.key) : 0;
            unsigned char *const ship = runtime ? join_object(runtime) : NULL;
            if (!ship || (sector && !own_snap_within(ship, (uintptr_t)sector))) {
                continue; /* own_snap_drives_put counts what is not here */
            }
            if (!own_snap_park_of(r.key, ship, 0, &mine)) {
                continue;
            }
            if (step == CUTS) {
                own_snap_park_cuts(ship, bytes, n, &r);
            } else if (r.at) {
                const uint64_t at = own_snap_runtime(r.at);
                unsigned char *const other = at ? join_object(at) : NULL;
                const int was_so = own_snap_park_is(ship, &r);
                if (other && !was_so) {
                    own_snap_park_does(ship, NULL, other, &r);
                }
                x4sown_parks_told(r.key, r.at, !was_so, own_snap_park_is(ship, &r));
            }
        }
    }
}

/* One number for where the large ships of `t` are parked, by itself in a sector's row and in what a ship holds
 * in every look: a sector opens when it is the same on every PC, and a ship that is parked otherwise is put
 * once more. */
static uint64_t own_snap_parks_sum(const join_tables *t) {
    uint64_t sum = 0, parked = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        const unsigned char *const object = join_object(t->ids[i].runtime);
        own_snap_park_rec r;
        for (unsigned nth = 0; own_snap_park_of(t->ids[i].portable, object, nth, &r); nth++) {
            sum += r.at ? own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED) : 0;
            parked += r.at != 0;
        }
    }
    x4sown_parks_read(parked);
    return sum;
}
#endif
#endif
