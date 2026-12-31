#ifndef OWN_SNAP_WAYS_OF_H
#define OWN_SNAP_WAYS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- A ship on its way into its dock, or out of it ----
 * A ship that lies in a dock is moved by a controller X4 makes for it: one kind when it comes in, another when it begins to
 * leave. It lies in the dock until it is out, some seconds later. In an owned sector the ship leaves by its owner's scripts
 * alone, so on the others it lay there still with the first kind, and what the turn told of its way had nothing to go into
 * ('dock_kind'; MEASURED: nine turns of the two best games of 0462, one to five ships each).
 * When the sector is everybody's again each PC ends what its docks have begun (sector_owner/books.rs) and leaves the ship
 * where its controller has it: at the end of the way out on the owner's PC, in the middle of the dock on the others
 * (READING). So before the records go in, a ship that is told to leave begins to, by X4's own call for it; the records then
 * say since when, from where and to where. One that is told to come in, but was let out here, goes out and in again at once.
 * X4 then has it leave the dock some seconds later: that is due in a sector with an owner and dropped, for the owner tells
 * where the ship is (zone_of.h), and `books` ends it with the sector. The call draws from the shared random word, which is
 * put back.
 * A SHIP THAT IS PUT ONCE MORE at a hand-over gets it, too: until then only a turn did that, so one that began to leave behind
 * the last turn was otherwise after every put. MEASURED (try50f-walk, 7,304): 10de1 lay in its dock with the first kind on one
 * PC and with the second at its owner, all eight puts were refused ('dock_kind'), and the sector opened as it was. There the
 * turns had not done it either, and no counter said so: now whoever is passed over is counted, with the reason. What a put can
 * not do the owner does (sector_owner/equal.rs, `lays`).
 * One that hangs in a zone here and is told to be on its way out has left its dock at its owner, too: see glides_of.h.
 * Not covered: a ship in building whose dock gave it none of the two kinds, and one that hangs in the zone here and is told to come
 * in; both are counted. Included by own_snap.h, after flies_of.h. */

/* X4: (ship, at once, at once and as it stands): the ship begins to leave the dock it lies in. */
typedef unsigned char (*own_snap_way_out_fn)(void *, unsigned char, unsigned char);
#define OWN_SNAP_WAY_OUT 0x7d0ec0u
static const char own_snap_way_out_sha[] = "2cfb170ee3d3ea35aff0c01fa9c467e41c0f619c3a6f24d40064191e8c46289a";
/* Since the start: ships that got the kind they were told, and those that did not. */
static uint64_t own_snap_ways_made, own_snap_ways_none;
/* Those that were passed over, the last one's key, and why: it lies in no dock here, or a player is in it. */
static uint64_t own_snap_ways_past, own_snap_ways_past_key;
static uint32_t own_snap_ways_past_why;
enum { OWN_SNAP_WAYS_NO_DOCK = 1, OWN_SNAP_WAYS_PLAYERS };

/* What moves `object`, as its class in X4; 0: nothing. */
static uint32_t own_snap_moved_by(const unsigned char *object) {
    const unsigned char *controller = NULL;
    uintptr_t vtable = 0;
    if (!join_read(object + JOIN_CONTROLLER, &controller, 8) || !controller || !join_read(controller, &vtable, 8) ||
        vtable < (uintptr_t)image || vtable >= (uintptr_t)X4P(JOIN_FLIGHT_IMAGE)) {
        return 0;
    }
    return (uint32_t)X4R(vtable);
}

/* `ship` begins to leave `dock`, where it lies; 1: it lies there still. */
static int own_snap_way_out_by_x4(unsigned char *dock, unsigned char *ship, uint64_t key) {
    unsigned char *const tls = own_snap_tls();
    if (!tls || !hash_ok(X4P(OWN_SNAP_WAY_OUT), 16, own_snap_way_out_sha)) {
        return 0;
    }
    const uint64_t before = own_snap_dock_word(tls, key, 3);
    (void)((own_snap_way_out_fn)(void *)X4P(OWN_SNAP_WAY_OUT))(ship, 0, 0);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return own_snap_sits_in(ship, dock);
}
/* As a test replaces it. */
static int (*own_snap_way_out)(unsigned char *, unsigned char *, uint64_t) = own_snap_way_out_by_x4;

/* A player is in `ship`. One that lies in a dock of a player's ship is its sector's owner's work like any other. */
static int own_snap_ways_is_players(const unsigned char *ship) {
    for (unsigned v = 0; v < VIEW_MAX; v++) {
        const unsigned char *const view = (const unsigned char *)x4_component_pointer(view_points[v]);
        if (view && own_snap_within(view, (uintptr_t)ship)) {
            return 1;
        }
    }
    return 0;
}

/* Before the records of `t` go in: every ship among them that is told to be on its way into its dock or out of it is so
 * here, if it lies in one: not a player's. */
static void own_snap_ways_put(const join_tables *t) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->ndock; i++) {
        const uint64_t key = t->dock[i].portable, runtime = own_snap_runtime(key);
        const uint32_t kind = t->dock[i].kind;
        unsigned char *const ship = runtime ? join_object(runtime) : NULL, *dock = NULL;
        if (!ship || own_snap_moved_by(ship) == kind) {
            continue;
        }
        const int lies = join_read(ship + OWN_SNAP_PARENT_OFFSET, &dock, 8) && dock && own_snap_is_docked(ship, dock);
        if (!lies && dock && kind == UNDOCK_CONTROLLER_VTABLE && own_snap_zone_class(dock, X4_ZONE_CLASS_ZONE)) {
            continue; /* own_snap_glides_out */
        }
        if (!lies || own_snap_ways_is_players(ship)) {
            own_snap_ways_past++;
            own_snap_ways_past_key = key;
            own_snap_ways_past_why = lies ? OWN_SNAP_WAYS_PLAYERS : OWN_SNAP_WAYS_NO_DOCK;
            continue;
        }
        if (kind == UNDOCK_CONTROLLER_VTABLE) {
            if (!own_snap_way_out(dock, ship, key) && !own_snap_sits_in(ship, dock)) {
                (void)own_snap_dock_enter(dock, ship, key); /* X4 let it out at once: the owner has it in there */
            }
        } else if (!own_snap_is_unfinished(ship) && own_snap_dock_lets(dock, ship, key)) {
            (void)own_snap_dock_enter(dock, ship, key);
        }
        if (own_snap_moved_by(ship) == kind) {
            own_snap_ways_made++;
        } else {
            own_snap_ways_none++;
        }
    }
}
#endif
#endif
