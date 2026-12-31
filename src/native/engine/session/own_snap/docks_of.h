#ifndef OWN_SNAP_DOCKS_OF_H
#define OWN_SNAP_DOCKS_OF_H
/* ---- Ships that dock in an owned sector, and that leave their dock ----
 * A ship comes to a dock, and leaves it, by its owner's work alone. The dock it sits in is told as a zone is (zone_of.h);
 * the others put the ship there at once, or let it go, with the calls X4 has for a ship that makes room for another. So the
 * dock's books, whoever is next in its queue and what moves the ship are X4's own. Without it the ships an owner had let go
 * stayed in their docks here and those it had docked stayed outside, until a yard had a free dock on one PC alone.
 * The calls draw from the shared random word, which is put back, and raise events. Those X4 delivers at once no script hears,
 * for the owner's state is written (sector_owner/local.rs, `written`). The others are due in the same step; the sector still has its
 * owner then, for it is everybody's only some steps after its last turn, and so they are dropped (sector_owner/events.rs).
 * What moves a ship on its way in or out: ways_of.h. A ship with a player in it: own_snap_ship_moors (zone_of.h). Not covered:
 * a dock that is only promised to a ship. Included by own_snap.h, before zone_of.h. */

/* X4's class of a dock */
#define OWN_SNAP_DOCK_CLASS 0x28u
/* A dock: until when it is kept for somebody, and its function that tells whether it is a store of many ships */
#define OWN_SNAP_DOCK_KEPT 0x370u
#define OWN_SNAP_DOCK_NOBODY (-1.0) /* there: nobody keeps it */
#define OWN_SNAP_DOCK_IS_STORE (0x13a0u / 8u)
#define OWN_SNAP_DOCK_DOMAIN 0x58344c4f444f434bull /* "X4LODOCK" */

/* X4's functions, with the SHA-256 of their first 16 bytes, the same in 9.00 and 634655. */
typedef enum {
    OWN_SNAP_DOCK_IS_FREE, /* (dock): it takes one more */
    OWN_SNAP_DOCK_LIES,    /* (dock, &ship): who is in it, */
    OWN_SNAP_DOCK_BELONGS, /* and whom it was promised */
    OWN_SNAP_DOCK_OUT,     /* (dock, ship, at once): the ship goes into the dock's zone */
    OWN_SNAP_DOCK_NOBODYS, /* (dock, nothing, for good): nobody has a promise any longer */
    OWN_SNAP_DOCK_PROMISE, /* (dock, ship) */
    OWN_SNAP_DOCK_IN,      /* (dock, ship, at once, whoever may dock there) */
    OWN_SNAP_DOCK_CALLS
} own_snap_dock_call;
static const struct {
    uint32_t rva;
    const char *sha;
} own_snap_dock_code[OWN_SNAP_DOCK_CALLS] = {
        {0x53e4d0u, "7e30feb1d1e31de88e59f4e6db53e29e897c52358b68046cd6cd1c6ddc4bd4e1"},
        {0x534cd0u, "45e39264951c0fe19347e0490bbeed7584adf0f504c30fc012060de773c0d915"},
        {0x5402d0u, "910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871"},
        {X4_RVA_SHIP_UNDOCK_END, "05bbd1b387d84679a0a414ebc19f305f6e54ce187afa3d123859dcc35551c9c6"},
        {0x53e000u, "0b1cee42771e553c5465d63c4374551c3a523b63c944d7eb33472d45cc5d9f8b"},
        {X4_RVA_SUIT_EXIT_HATCH_ADMIT, "df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000"},
        {X4_RVA_SHIP_START_DOCKING, "4114a4012c10f4fee419e7433d2750d83b0ecb34dcaaec8fe265ff192cbeddd0"},
};
typedef unsigned char (*own_snap_dock_asks_fn)(void *);
typedef void *(*own_snap_dock_who_fn)(void *, unsigned char **);
typedef void (*own_snap_dock_out_fn)(void *, void *, unsigned char);
typedef unsigned char (*own_snap_dock_promise_fn)(void *, void *);
typedef unsigned char (*own_snap_dock_in_fn)(void *, void *, unsigned char, unsigned char);
#define OWN_SNAP_DOCK_FN(type, which) ((type)(void *)X4P(own_snap_dock_code[which].rva))

/* This thread's words of X4: the game's time and the state its random draws step. */
#define OWN_SNAP_TLS_TIME 0x300u
#define OWN_SNAP_TLS_WORD 0x318u
static unsigned char *own_snap_tls(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots ? (unsigned char *)slots[0] : NULL;
}
/* X4 draws from the word of `key` (`does`: which call) from now on; the word before, to be put back. */
static uint64_t own_snap_dock_word(unsigned char *tls, uint64_t key, uint64_t does) {
    const uint64_t word = lockstep_seed(OWN_SNAP_DOCK_DOMAIN, key, does, 0, 0, 0);
    uint64_t before;
    memcpy(&before, tls + OWN_SNAP_TLS_WORD, 8);
    memcpy(tls + OWN_SNAP_TLS_WORD, &word, 8);
    return before;
}

/* The running X4 has these functions as they are known. */
static int own_snap_docks_known(void) {
    static int known;
    for (unsigned i = 0; !known && i < OWN_SNAP_DOCK_CALLS; i++) {
        if (!hash_ok(X4P(own_snap_dock_code[i].rva), 16, own_snap_dock_code[i].sha)) {
            return 0;
        }
    }
    known = 1;
    return 1;
}

static int own_snap_sits_in(const unsigned char *object, const unsigned char *place) {
    const unsigned char *up = NULL;
    return join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) && up == place;
}

/* The ship X4's `which` names for `dock`; NULL: none. */
static unsigned char *own_snap_dock_who(own_snap_dock_call which, unsigned char *dock) {
    unsigned char *ship = NULL;
    OWN_SNAP_DOCK_FN(own_snap_dock_who_fn, which)(dock, &ship);
    return ship;
}

/* Who keeps `ship` out of `dock`: in it, or it was promised to them. NULL: nobody. */
static unsigned char *own_snap_dock_taken(unsigned char *dock, const unsigned char *ship) {
    unsigned char *who = NULL;
    if (own_snap_docks_known() && !OWN_SNAP_DOCK_FN(own_snap_dock_asks_fn, OWN_SNAP_DOCK_IS_FREE)(dock)) {
        who = own_snap_dock_who(OWN_SNAP_DOCK_LIES, dock);
        who = who ? who : own_snap_dock_who(OWN_SNAP_DOCK_BELONGS, dock);
    }
    return who == ship ? NULL : who;
}

/* `ship` lets go of `dock` at once, or of the promise it had; 1: it is not in there any longer. */
static int own_snap_dock_let_go(unsigned char *dock, unsigned char *ship, uint64_t key) {
    unsigned char *const tls = own_snap_tls();
    if (!own_snap_docks_known() || !tls) {
        return 0;
    }
    const uint64_t before = own_snap_dock_word(tls, key, 0);
    OWN_SNAP_DOCK_FN(own_snap_dock_out_fn, OWN_SNAP_DOCK_OUT)(dock, ship, 1);
    OWN_SNAP_DOCK_FN(own_snap_dock_out_fn, OWN_SNAP_DOCK_NOBODYS)(dock, NULL, 1);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return !own_snap_sits_in(ship, dock);
}

/* Nobody keeps `dock` while a ship is put in, for X4's call refuses one where somebody does (READING: 0x540530 asks for
 * that time twice and writes it nowhere). Until when it was kept, to be put back behind the call; OWN_SNAP_DOCK_NOBODY: it
 * was not. */
static double own_snap_dock_opens(unsigned char *dock, double kept, double now) {
    const double nobody = OWN_SNAP_DOCK_NOBODY;
    return kept > now && join_poke((uintptr_t)(dock + OWN_SNAP_DOCK_KEPT), &nobody, 8) ? kept : nobody;
}

/* `dock` is kept until `until` again, as at its owner. A player's word keeps a pad for a ship of the store, on every PC in one
 * step, for up to 40 s. At the owner that stays when another ship comes to the pad; here it was gone for good, and a sector that
 * opened within these seconds had a pad that was free on one PC and kept on the other (READING, row 442). What X4 has
 * written there meanwhile stays. */
static void own_snap_dock_keeps(unsigned char *dock, double until) {
    const double nobody = OWN_SNAP_DOCK_NOBODY;
    double is = 0.0;
    if (until > nobody && join_read(dock + OWN_SNAP_DOCK_KEPT, &is, 8) && !memcmp(&is, &nobody, 8) &&
        join_poke((uintptr_t)(dock + OWN_SNAP_DOCK_KEPT), &until, 8)) {
#ifdef X4_RUST_BRIDGE
        x4sown_dock_kept_on();
#endif
    }
}

/* `ship` into `dock` at once, where nobody is in its way; 1: it is there. */
static int own_snap_dock_put_in(unsigned char *dock, unsigned char *ship, uint64_t key) {
    const own_snap_dock_asks_fn *vtable = NULL;
    unsigned char *const tls = own_snap_tls();
    double kept = 0.0, now = 0.0;
    if (!own_snap_docks_known() || !tls || !join_read(dock, &vtable, 8) ||
        !join_read(dock + OWN_SNAP_DOCK_KEPT, &kept, 8)) {
        return 0;
    }
    memcpy(&now, tls + OWN_SNAP_TLS_TIME, 8);
    const double until = own_snap_dock_opens(dock, kept, now);
    const uint64_t before = own_snap_dock_word(tls, key, 1);
    if (!vtable[OWN_SNAP_DOCK_IS_STORE](dock)) {
        (void)OWN_SNAP_DOCK_FN(own_snap_dock_promise_fn, OWN_SNAP_DOCK_PROMISE)(dock, ship);
    }
    /* whether it may dock there the owner's X4 has asked */
    (void)OWN_SNAP_DOCK_FN(own_snap_dock_in_fn, OWN_SNAP_DOCK_IN)(dock, ship, 1, 1);
    const int in = own_snap_sits_in(ship, dock);
    if (!in) {
        OWN_SNAP_DOCK_FN(own_snap_dock_out_fn, OWN_SNAP_DOCK_NOBODYS)(dock, NULL, 1);
    }
    own_snap_dock_keeps(dock, until);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return in;
}

/* As a test replaces them. */
static unsigned char *(*own_snap_dock_other)(unsigned char *, const unsigned char *) = own_snap_dock_taken;
static int (*own_snap_dock_leave)(unsigned char *, unsigned char *, uint64_t) = own_snap_dock_let_go;
static int (*own_snap_dock_enter)(unsigned char *, unsigned char *, uint64_t) = own_snap_dock_put_in;

/* A player is in `object`: in it, or in a ship that lies in it. Such a ship leaves its dock and docks on every PC as its player
 * does (own_snap_ship_moors, zone_of.h), and no turn, no crossing and no look's put lets it out or in.
 * WHAT ELSE LIES IN THE SHIP A PLAYER IS IN goes by its sector's owner like any ship: a fighter in its dock, a laser tower that
 * comes up through its bay. THE FAULT: both were a player's, too, so on a PC that does not own the sector nobody let them out.
 * MEASURED (lays67-near, 0567): player 2 laid four towers in 1,777 to 1,920. On player 1's PC they still lay in the bay when the
 * sector opened in 2,870, through three turns and six puts of a look (stays= with why 1). At their owner they were outside by
 * 2,219. In 2,871 the PCs parted. */
static int own_snap_has_player(const unsigned char *object) {
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *view = (const unsigned char *)x4_component_pointer(view_points[v]);
        if (view && own_snap_within(view, (uintptr_t)object)) {
            return 1;
        }
    }
    return 0;
}

/* A player is in `object`, or `object` is in the ship a player is in.
 * THE FAULT: who walked in a station was in a ship by what own_snap_ship_of asked X4 for, and that station was the ship. So
 * every ship in its docks was a player's, and no turn and no crossing let one out. MEASURED (s3-0553h-13-walk, try53f-walk and
 * s3-0553h-26-walk, player 1 on foot in the station 1e52a): a scout that had started there flew at its owner and lay in its dock
 * on the other PC, for 800 steps and more, until the sector opened: the look put it eight times and it stayed there (lay=2). */
static int own_snap_is_players(const unsigned char *object) {
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *view = (const unsigned char *)x4_component_pointer(view_points[v]);
        const uintptr_t ship = view ? own_snap_ship_of(view) : 0;
        if (view && (own_snap_within(view, (uintptr_t)object) || (ship && own_snap_within(object, ship)))) {
            return 1;
        }
    }
    return 0;
}

/* `dock` is in a station a player walks in. */
static int own_snap_is_beside(const unsigned char *dock) {
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *const view = (const unsigned char *)x4_component_pointer(view_points[v]);
        const uintptr_t in = view ? own_snap_first_of(view, OWN_SNAP_SHIP_CLASS) : 0;
        if (in && !own_snap_ship_class((const unsigned char *)in, X4_CLASS_ID_SHIP) && own_snap_within(dock, in)) {
            return 1;
        }
    }
    return 0;
}
/* `ship` lets go of `dock` (own_snap_dock_let_go), and it is counted (sector_owner/lets_go.rs); 1: it is out. */
static int own_snap_dock_lets(unsigned char *dock, unsigned char *ship, uint64_t key) {
    const int is_beside = own_snap_is_beside(dock);
    const int is_aboard = own_snap_is_players(ship) && !own_snap_has_player(ship);
    const int did = own_snap_dock_leave(dock, ship, key);
#ifdef X4_RUST_BRIDGE
    x4sown_lets_go(did, is_beside, is_aboard);
#endif
    (void)is_beside;
    (void)is_aboard;
    return did;
}
#endif
