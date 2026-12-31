#ifndef OWN_SNAP_FLIES_OF_H
#define OWN_SNAP_FLIES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- A ship that left its dock in an owned sector gets what it flies with ----
 * A ship in a station's dock has no navigation controller, and X4 gives it none when it leaves: its next order to fly does,
 * and in an owned sector the owner's scripts alone give one. So on the others such a ship stood without: the turn's records
 * of its flight, its agent and its way had nothing to go into, nor had its place, which must be of the same kind
 * ('nav_shape:4,...', 'pose_shape'; MEASURED in all four games of 0459, 20 to 70 ships each). It stayed where the dock had
 * let it go, this turn and every later one, and was elsewhere on each PC when its sector was everybody's again.
 * So before the records go in, a ship that is told one gets it by X4's own call for an order to fly, from where it is and
 * how it moves; the records then say the rest. X4 leaves the choice of the flight model to its next pass, but the records
 * go into the model, so it is made here; the pass finds the one it wants and leaves it. The call draws from the shared
 * random word, which is put back, and what it makes has its ID from this PC's own list, as the owner's has from the
 * owner's (sector_owner/turns.rs, `set`).
 * Not covered: a navigation controller that stands beneath another one here, as in tow; and X4's look at the engines' values
 * eight seconds later, which each PC has at another time: it gives a ship the values it has.
 * Included by own_snap.h, after zone_of.h. */

/* X4: (object, whether it complains of one that was killed): its navigation controller, which it makes where there is none;
 * nothing for one that is gone. */
typedef void *(*own_snap_flies_fn)(void *, unsigned char);
#define OWN_SNAP_FLIES_SIZE 420u
static const char own_snap_flies_sha[] = "9b441ecf2bc85e16441f507cb8fed2de86b36a7a7fe3e9132c81ad224f281471";
/* The controller's function that tells which flight model its ship flies with; and (agent, model): it has that one. */
#define OWN_SNAP_FLIES_MODEL (0x1a0u / 8u)
typedef int (*own_snap_flies_model_fn)(void *);
typedef void (*own_snap_flies_set_fn)(void *, int);
/* Since the start: ships that got one, and those that still have none to take the records. */
static uint64_t own_snap_flies_made, own_snap_flies_none;

/* X4 gives `ship` one, with its flight model; 1: it has it. */
static int own_snap_flies_by_x4(unsigned char *ship, uint64_t key) {
    const x4_function *const model = &x4_fn_navigation_agent_set_flight_control_model;
    unsigned char *const tls = own_snap_tls();
    if (!tls || !hash_ok(X4P(X4_RVA_SUIT_EXIT_PATH_OF), OWN_SNAP_FLIES_SIZE, own_snap_flies_sha) ||
        !hash_ok(X4P(model->rva), model->size, model->sha900)) {
        return 0;
    }
    const uint64_t before = own_snap_dock_word(tls, key, 2);
    (void)((own_snap_flies_fn)(void *)X4P(X4_RVA_SUIT_EXIT_PATH_OF))(ship, 0);
    unsigned char *const agent = join_nav_agent(ship), *controller = NULL;
    const own_snap_flies_model_fn *vtable = NULL;
    if (agent && join_read(ship + JOIN_CONTROLLER, &controller, 8) && join_read(controller, &vtable, 8)) {
        ((own_snap_flies_set_fn)(void *)X4P(model->rva))(agent, vtable[OWN_SNAP_FLIES_MODEL](controller));
    }
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return agent != NULL;
}
static int (*own_snap_flies_give)(unsigned char *, uint64_t) = own_snap_flies_by_x4; /* a test has its own */

/* Before the records of `t` go in: every ship among them that is told a navigation controller has one, if it is out in a
 * zone here: not one that lies in a dock or in another ship. And not a player's. */
static void own_snap_flies_put(const join_tables *t) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->nnav; i++) {
        const uint64_t key = t->nav[i].portable, runtime = own_snap_runtime(key);
        unsigned char *const ship = runtime ? join_object(runtime) : NULL, *up = NULL;
        if (!ship || join_nav_agent(ship) || !own_snap_zone_class(ship, OWN_SNAP_SHIP_CLASS) ||
            !join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) || !own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) ||
            own_snap_is_players(ship)) {
            continue;
        }
        if (own_snap_flies_give(ship, key)) {
            own_snap_flies_made++;
        } else {
            own_snap_flies_none++;
        }
    }
}
#endif
#endif
