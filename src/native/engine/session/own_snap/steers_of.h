#ifndef OWN_SNAP_STEERS_OF_H
#define OWN_SNAP_STEERS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What does not steer here and steers at its owner ----
 * A ship that leaves its dock is moved by a controller that knows no way: it slides out of a hangar by a formula
 * (drifts_of.h), or keeps the one the dock had for it. When its pilot's script gives the first order to fly, X4 gives it the
 * controller that steers, with an agent, and the agent the model that flies it. Where the sector stands still no script
 * runs. So nothing its owner told of the ship's way and flight was taken in: there was nothing to write it into. MEASURED
 * in two games of 0468: a ship crossed that had left its dock at its owner and lay in it still on the other PC. There it
 * let go of the dock (aboard_of.h) and hung in the zone with the dock's controller ('nav_owner_invalid'); its pilot began
 * anew without a flight, and one step later the PCs were apart. READING: when a ship is let out, X4 makes the controller
 * that steers only at a dock on a ship, and one that drifts only where the dock throws the ship out.
 * So before the records go in, X4 makes here what it made there, by the functions its own scripts come to. Who steers at
 * its owner has a record of its way; no other ship has one.
 * With a new controller X4 orders two more things of the autopilot, for the next step: the space it is in and a model of
 * X4's choice. When a ship crosses, they would be carried out behind the crossing, over all that was told, on this PC alone.
 * MEASURED: in m74r-both 98f58 crossed at step 1,679 and hung in its zone without a wheel on PC 2; 14 steps later it was at
 * another place there (three centimetres), and so it was in s73-fight, where PC 1 was the one. So the orders are carried out at
 * once then, before the model is made and anything is told (every PC's list was emptied just before, speed_of.h).
 * The new controller's number is this PC's own, as those of all that is made while an owner's state is taken in, and the
 * thread's random word is as before afterwards.
 * The model that flies a ship is made in the same way, also where it is of another kind here. The one of a highway has no state
 * in any record: a new one works out its own from the ship's way and place. X4 makes that of traffic without ships and the one a
 * script forces by itself; where such a one is told at a crossing and another one is here it is counted (sown_up_unmade), and
 * flies on.
 * THE SHIP A PLAYER FLIES has none while it is flown by hand, and the player may switch the autopilot on or off between the
 * telling and the crossing. X4 gives it a model then, by the flags of that player, which every PC has, and by a byte of the ship,
 * which is told now (stores_of.h). So at a crossing every PC asks X4 for its choice, behind the orders that waited. If that is what
 * was told, the ship gets such a model where it has another one, and the told state goes into it. If it is not, the player has
 * done something since: the ship gets a new one on every PC, also where it has one of that kind, for that one has flown on this
 * PC alone. MEASURED (docks19-start1, 2,072): told without a model, X4's steering on one PC, a spline on the other. Another
 * kind of model: it keeps its own as before (sown_up_players). A sector's turn leaves a player's ship alone.
 * NOBODY AT THE HELM: X4's pilot flies it with the player aboard, and it gets the model that is told, as any other ship. It used to
 * keep its own. MEASURED (r60on-server4-0595w28-1, all three logs): player 3 was aboard their scout 800005c4699d2a7b in bdb48, whose
 * owner's PC flew it with steering, and the other two had a spline for it. Behind six looks running the ship was put, each time flight,
 * steering and solver were not taken for that, and the sector opened as unlike in the row of 18,680.
 * The other way round, a ship that steers here and drifts, or is held still, at its owner, stays as it is, and its next turn
 * tells it again. Only the last turn has none behind it: MEASURED in m68q-host, in 5 of 139 sectors that were handed over it
 * found one such ship, just let out of a dock (kinds 2a34b38, 2c3f7c0, 2c3f5f0). One is enough to part a game. So before
 * that turn every ship there that has a pilot gets its wheel on every PC (own_snap_ship_steers), as its pilot would have got
 * it with the next order, and begins anew then anyway. With it goes the model X4 gives a ship that flies to a point: of a
 * ship that steers without a model the join tells no way, no waypoint and no parameter (capture/flight_models.h).
 * ONLY A SHIP GETS ONE (row 601, wheeled.rs). A story moves a whole station into another sector, and that is a crossing.
 * Not covered: a ship without a pilot that drifts; one that lies in a dock here still (ways_of.h). Both are counted as
 * apart, as before. And one that gets its wheel with a sector's last turn: X4's two orders for it run in the next step, over
 * the state of that turn, on this PC alone (wheels= in the turn's row says how many there were).
 * Included by own_snap.h. */

/* X4's controller that steers `object`; one is made of its place and speed now if it has none. Pinned for the suit, too
 * (players/slots/pilot_death). The second number: X4 writes into its log when the object has ended. */
typedef void *(*own_snap_steer_fn)(void *, char);
#define OWN_SNAP_STEER X4_RVA_SUIT_EXIT_PATH_OF
#define OWN_SNAP_STEER_SIZE 420u
#define OWN_SNAP_STEER_SHA "9b441ecf2bc85e16441f507cb8fed2de86b36a7a7fe3e9132c81ad224f281471"
/* An agent gets the flight model of that number, in the place of its own. */
typedef void (*own_snap_model_fn)(void *, int);
/* Since the start: controllers and flight models made for a ship as its owner has them. */
static uint64_t own_snap_steers_made, own_snap_models_made;

static int own_snap_steer_x4(unsigned char *object) {
    uint64_t *const word = own_snap_thread_word();
    if (!word || !hash_ok(X4P(OWN_SNAP_STEER), OWN_SNAP_STEER_SIZE, OWN_SNAP_STEER_SHA)) {
        return 0;
    }
    const uint64_t before = *word;
    const int made = ((own_snap_steer_fn)(void *)X4P(OWN_SNAP_STEER))(object, 0) != NULL;
    *word = before;
    return made;
}
static int own_snap_model_x4(unsigned char *agent, int model) {
    const x4_function *const f = &x4_fn_navigation_agent_set_flight_control_model;
    if (!hash_ok(X4P(f->rva), f->size, f->sha900)) {
        return 0;
    }
    ((own_snap_model_fn)(void *)X4P(f->rva))(agent, model);
    return 1;
}
/* As the test replaces them. */
static int (*own_snap_steer_make)(unsigned char *) = own_snap_steer_x4;
static int (*own_snap_model_make)(unsigned char *, int) = own_snap_model_x4;

/* X4's number of the flight model a record of kind `kind` is of; 0: one that is not made here. */
enum { OWN_SNAP_HIGHWAY = 2, OWN_SNAP_LINEAR = 3 }; /* along a highway; to a point */
#define OWN_SNAP_HIGHWAY_VTABLE 0x2c4f6f0u /* U::Path::HighwayFlightControlModel */
static int own_snap_model_of(uint32_t kind) {
    return kind == JOIN_FLIGHT_LINEAR        ? OWN_SNAP_LINEAR
           : kind == OWN_SNAP_HIGHWAY_VTABLE ? OWN_SNAP_HIGHWAY
           : kind == JOIN_SPLINE_VTABLE ? 5
           : kind == JOIN_STEER_VTABLE  ? 6
                                        : 0;
}
/* The kind of the model `agent` has; 0: it has none, or it could not be read. */
static uint32_t own_snap_model_here(const unsigned char *agent) {
    const unsigned char *model = NULL;
    uintptr_t vtable = 0;
    return join_read(agent + JOIN_AGENT_MODEL, &model, 8) && model && join_read(model, &vtable, 8) ? (uint32_t)X4R(vtable) : 0;
}

/* `object` is a thing that may steer; a test has its own. */
static uint32_t (*own_snap_wheel_for)(uintptr_t) = x4sown_wheel_for;

/* `object` hangs free, and what moves it does not steer: not in a player's ship, whose controller is another one. When it
 * `crosses` into a zone nothing may move it here at all, which a sector's turn sees to elsewhere (flies_of.h). MEASURED,
 * s80-long: a ship came into a highway without a controller on one PC, so nothing of its way and flight was taken in there;
 * it stood still, and 44 steps later the PCs were apart. */
static int own_snap_steers_not(const unsigned char *object, int crosses) {
    const unsigned char *controller = NULL, *up = NULL;
    return !join_nav_agent(object) && join_read(object + JOIN_CONTROLLER, &controller, 8) &&
           join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) && up && !own_snap_is_docked(object, up) &&
           (controller || (crosses && own_snap_zone_class(up, X4_ZONE_CLASS_ZONE))) && !own_snap_is_players(object) &&
           own_snap_wheel_for((uintptr_t)object);
}

/* X4's orders to the autopilots are carried out now; a test has its own. */
static void (*own_snap_steers_settle)(uint64_t) = join_pord_drain;

/* How far the place a ship flies to in its formation has jumped, squared, since the agent's last update: the next one asks
 * the model once whether that is too far, and forgets it. A model that flies a spline begins anew then, and may tell the
 * pilot that its target is gone. The join only compares it (join_world/flight_1.h). MEASURED: at 3 of the 469 crossings of
 * two games of 0474 one PC alone had such a jump: a pilot can hear of it on one PC. So it is as told, or none. */
#define OWN_SNAP_AGENT_JUMP 0xf34u
static uint64_t own_snap_jumps_set; /* since the start: those that were otherwise here */
static void own_snap_jump_put(unsigned char *agent, const join_agent_rec *r) {
    const uint32_t told = r->value[JOIN_AGENT_VALUES - 1u];
    uint32_t mine = 0;
    if (join_read(agent + OWN_SNAP_AGENT_JUMP, &mine, 4) && mine != told) {
        join_poke((uintptr_t)agent + OWN_SNAP_AGENT_JUMP, &told, 4);
        own_snap_jumps_set++;
    }
}

/* As a test replaces it. */
static int32_t (*own_snap_hands_model)(uintptr_t, uint64_t, int32_t) = x4sown_hands_model;
static int32_t (*own_snap_hands_none)(uintptr_t) = x4sown_hands_none;
/* The `object` of the flight record `r`, with a player in it, crosses in this step: it has the model X4 chooses for it, in the
 * state that is told or, if another one was told, in none. 1: that was made here; -1: X4's choice is not known, and it has
 * another one than was told. */
static int own_snap_hands_put(unsigned char *object, unsigned char *agent, const join_flight_rec *r) {
    const int none = r->kind == JOIN_FLIGHT_NOMODEL, told = own_snap_model_of(r->kind);
    const int32_t chosen = told || none ? own_snap_hands_model((uintptr_t)object, r->portable, told) : -1;
    const uint32_t here = own_snap_model_here(agent);
    if (chosen < 0 && told && here != r->kind && own_snap_hands_none((uintptr_t)object)) {
        return own_snap_model_make(agent, told) ? 1 : -1;
    }
    if (chosen < 0) {
        return !none && here != r->kind ? -1 : 0;
    }
    if (chosen == told && here == (none ? 0u : r->kind)) {
        return 0;
    }
    if (chosen != told && chosen) {
        (void)own_snap_model_make(agent, 0);
    }
    return own_snap_model_make(agent, chosen) != 0;
}

/* Before the records of `t` go in: every ship that steers at its owner has here what they are written into. `crossed`: they
 * are of a ship that crosses, in this step; 0: of a sector. */
static void own_snap_steers_make(const join_tables *t, uint64_t crossed) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->nnav; i++) {
        const uint64_t runtime = own_snap_runtime(t->nav[i].portable);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        if (object && own_snap_steers_not(object, crossed != 0)) {
            const int made = own_snap_steer_make(object);
            own_snap_steers_made += made != 0;
            own_snap_front_look(t->nav[i].portable, object, made);
        }
    }
    if (crossed) {
        own_snap_steers_settle(crossed);
    }
    uint64_t highways = 0, unmade = 0, players = 0, hands = 0;
    for (uint32_t i = 0; own_snap_zones_on && i < t->nflight; i++) {
        const uint32_t kind = t->flight[i].kind;
        const int wanted = own_snap_model_of(kind), none = kind == JOIN_FLIGHT_NOMODEL;
        const uint64_t runtime = !none || crossed ? own_snap_runtime(t->flight[i].portable) : 0;
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        unsigned char *const agent = object ? join_nav_agent(object) : NULL;
        if (crossed && agent && own_snap_is_players(object)) {
            const int did = own_snap_hands_put(object, agent, &t->flight[i]);
            hands += did > 0;
            players += did < 0;
            continue;
        }
        if (!agent || none || own_snap_model_here(agent) == kind) {
            continue;
        }
        if (own_snap_is_players(object)) {
            players++;
            continue;
        }
        const int made = wanted && own_snap_model_make(agent, wanted);
        own_snap_models_made += made != 0;
        highways += made && wanted == OWN_SNAP_HIGHWAY;
        unmade += !made;
    }
    own_snap_models_made += hands;
    if (crossed) {
        x4sown_models_put(highways, unmade, players);
        x4sown_hands_put(hands, 0);
    }
    for (uint32_t i = 0; own_snap_zones_on && i < t->nagent; i++) {
        const uint64_t runtime = own_snap_runtime(t->agent[i].portable);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        unsigned char *const agent = object ? join_nav_agent(object) : NULL;
        if (agent && !own_snap_is_players(object)) {
            own_snap_jump_put(agent, &t->agent[i]);
        }
    }
}

/* The wheels and models made so far, and the ships woken or let sleep. */
static uint64_t own_snap_wheels(void) {
    return own_snap_steers_made + own_snap_models_made + own_snap_awake_puts;
}
/* What the engines of a ship do is behind its state and is taken in before it. If the ship got a wheel or a model, or woke,
 * since then (`made` was their number before), it goes in once more: X4 works the engines out anew with it. MEASURED: in three games
 * of 0474 the factor of the travel drive was another one behind a told crossing at 6 of 2,196 ships, each time one that had
 * just got its wheel on one PC. */
static void own_snap_drives_again(const unsigned char *bytes, size_t size, uint64_t made) {
    if (own_snap_wheels() != made) {
        own_snap_speeds_n = 0; /* noted once more, too */
        (void)own_snap_drives_from(bytes, &size);
    }
}

/* Every PC in the same step: the ship with this key steers from now on, with a model, where it flies free. 1: it did not, or
 * had none. In a highway, which is a zone too, the highway carries it: there it stays as it is. */
static int32_t own_snap_ship_steers(uint64_t key) {
    const uint64_t runtime = own_snap_runtime(key);
    unsigned char *const object = runtime ? join_object(runtime) : NULL, *up = NULL;
    if (!object || !join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up ||
        !own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) || own_snap_zone_class(up, X4_CLASS_ID_HIGHWAY) ||
        own_snap_is_unfinished(object) || own_snap_is_players(object)) {
        return 0;
    }
    const int lacks = !join_nav_agent(object) && own_snap_wheel_for((uintptr_t)object),
              wheel = lacks && own_snap_steer_make(object);
    unsigned char *const agent = join_nav_agent(object), *model = NULL;
    const int flies = agent && join_read(agent + JOIN_AGENT_MODEL, &model, 8) && !model &&
                      own_snap_model_make(agent, OWN_SNAP_LINEAR);
    own_snap_steers_made += wheel != 0;
    own_snap_models_made += flies != 0;
    return wheel || flies;
}
#endif
#endif
