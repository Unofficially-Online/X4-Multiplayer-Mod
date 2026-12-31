#ifndef OWN_SNAP_DOES_OF_H
#define OWN_SNAP_DOES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What a ship on its autopilot does here and at its owner ----
 * The model that steers a ship holds what the ship does now, X4 calls it a behaviour: a move of a fight, the way into a dock or
 * out of it; none, when it only flies to its point. And what it does when it does nothing else. X4 makes them by number, when a
 * script, a dock or an end of the one before says so, and that is worked out on each PC by itself in a sector with an owner.
 * The join writes into a behaviour of the same kind only, and passes over any other: it comes to a world that was just loaded.
 * MEASURED in test-meets-0512: 12d32a was on X4's way out of a dock on PC 2 (UndockPathBehaviour) and did nothing in
 * particular on PC 1. It was put in three rounds, was otherwise in nav, steer and solver in the step of each put, and the
 * sector opened loud after 830 steps, for that ship alone.
 * So before the records go in, X4 makes here what the ship does at its owner, or ends what it does here, by the two functions
 * its own orders come to. The thread's random word is as before afterwards, for X4 draws for some; all that X4 chooses for a new
 * one is told and written behind it: by STEER, and for the two ways of a dock by UNDK, which goes with the ship from now on.
 * Included by own_snap.h, after steers_of.h. */

/* X4's functions of the model that steers, by their place in its table: what the ship does now, and what it does else. */
enum { OWN_SNAP_DOES_NOW = 9, OWN_SNAP_DOES_ELSE = 12 };
/* The place in a behaviour's own table of the function that says its number, */
#define OWN_SNAP_DOES_NUMBER 3u
/* and the number for: nothing in particular. */
#define OWN_SNAP_DOES_NOTHING 2
typedef void (*own_snap_does_fn)(void *model, int number);
/* In the state that goes in now: behaviours made or ended as told, and ships that do something else all the same: 0. */
static uint64_t own_snap_does_made, own_snap_does_left;

/* X4's number of the behaviours whose table is `kind`: that function says it and nothing else (mov eax, number; ret). 0: it
 * does more. */
static int own_snap_does_number(uint32_t kind) {
    const unsigned char *says = NULL;
    unsigned char code[6] = {0};
    int number = 0;
    if (join_read(X4P(kind) + 8u * OWN_SNAP_DOES_NUMBER, &says, 8) && join_read(says, code, sizeof(code)) && code[0] == 0xb8 &&
        code[5] == 0xc3) {
        memcpy(&number, code + 1, sizeof(number));
    }
    return number;
}
/* `model` does what has the table `kind` from now on, 0: nothing; `which` of X4's two functions. */
static void own_snap_does_x4(unsigned char *model, unsigned which, uint32_t kind) {
    uint64_t *const word = own_snap_thread_word();
    const int number = kind ? own_snap_does_number(kind) : OWN_SNAP_DOES_NOTHING;
    const unsigned char *table = NULL;
    own_snap_does_fn does = NULL;
    if (word && number && join_read(model, &table, 8) && join_read(table + 8u * which, &does, 8) && does) {
        const uint64_t before = *word;
        does(model, number);
        *word = before;
    }
}
/* As the test replaces it. */
static void (*own_snap_does_make)(unsigned char *, unsigned, uint32_t) = own_snap_does_x4;

/* What `model` does here, by the tables: now, and else. 0: nothing. */
static void own_snap_does_here(const unsigned char *model, uint32_t does[2]) {
    for (unsigned b = 0; b < 2; b++) {
        const unsigned char *own = NULL;
        uintptr_t table = 0;
        does[b] = join_read(model + JOIN_STEER_BEHAVIOURS + 8u * b, &own, 8) && own && join_read(own, &table, 8)
                          ? (uint32_t)X4R(table)
                          : 0;
    }
}
/* A told behaviour whose state goes with it. */
static int own_snap_does_known(uint32_t kind) {
    return kind == JOIN_UNDK_VTABLE || kind == JOIN_DOCKP_VTABLE || join_steer_class_of(kind) >= 0;
}
/* Behind own_snap_steers_make, before the records of `t` go in: every ship that steers does here what it does at its owner. */
static void own_snap_does_put(const join_tables *t) {
    own_snap_does_made = own_snap_does_left = 0;
    for (uint32_t i = 0; own_snap_zones_on && i < t->nsteer; i++) {
        const uint32_t *const told = t->steer[i].behaviour;
        const uint64_t runtime = own_snap_runtime(t->steer[i].portable);
        unsigned char *const object = runtime ? join_object(runtime) : NULL, *model = NULL;
        unsigned char *const agent = object ? join_nav_agent(object) : NULL;
        if (!agent || own_snap_model_here(agent) != JOIN_STEER_VTABLE || !join_read(agent + JOIN_AGENT_MODEL, &model, 8)) {
            continue;
        }
        uint32_t here[2];
        own_snap_does_here(model, here);
        if (here[1] != told[1] && own_snap_does_known(told[1])) { /* first: X4 looks at it when it is told the other one */
            own_snap_does_make(model, OWN_SNAP_DOES_ELSE, told[1]);
            own_snap_does_made++;
            own_snap_does_here(model, here);
        }
        if (here[0] != told[0] && (!told[0] || own_snap_does_known(told[0]))) {
            own_snap_does_make(model, OWN_SNAP_DOES_NOW, told[0]);
            own_snap_does_made++;
            own_snap_does_here(model, here);
        }
        own_snap_does_left += here[0] != told[0] || here[1] != told[1];
    }
}
#endif
#endif
