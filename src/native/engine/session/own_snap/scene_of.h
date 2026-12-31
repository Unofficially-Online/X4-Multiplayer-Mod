#ifndef OWN_SNAP_SCENE_OF_H
#define OWN_SNAP_SCENE_OF_H
/* ---- A ship in a highway through which a player flies ----
 * While a player flies through a highway X4 makes a scene in it and hands every other ship there to that scene as its traffic
 * (0x5f0320): the ship hangs in the scene then, and in front of the controller that steers it X4 puts one that says where it is
 * to be seen from that player. The ship's own goes on behind it, along its way. Only a PC with such a player near has the
 * scene. So the record of a ship in it said nothing of its place, its way and its flight, for the records know only the
 * controllers that steer; nor which zone it is in, for a scene is none. And what was told of a ship that is in a scene here was
 * not taken in. MEASURED (kits 0510 and 0511, players on highways in owned sectors): at 17 crossings the ship was in such a
 * scene on one PC or on both, and 12 of these 17 were not the same everywhere, against 22 of the 2,627 others.
 * So here a ship in a scene hangs in the highway, and what steers it is the controller behind the scene's: for as long as a
 * record is written or taken in, the join's reader answers with that one (`own_snap_behind`). Nothing of X4's is changed for
 * it, and the picture stays as it is.
 * A ship that crosses leaves the scene before its state goes in, by X4's own function (0x5f04a0), which X4 calls when it has
 * left the highway: every PC in the same step, whether it has the scene or not. For X4 turns the place and the speed of a ship
 * into its new space once for each of its two controllers, so one out of a scene came out otherwise. A ship that is told in
 * another zone leaves it, too, and else it stays.
 * What X4 draws at random with that and the numbers of what it makes are this PC's own, as in steers_of.h.
 * X4 HANDS A SHIP THAT COMES INTO SUCH A HIGHWAY TO THE SCENE AT ONCE. One that crosses is hung into the zone its owner told
 * first (aboard_of.h). If that is the highway a player flies through, and the ship was in another zone here still, X4 put it
 * into the scene in that moment, behind the look that had let every ship out. MEASURED in all three ring games that parted so
 * (loopb-rehearse4-0547h, one2one-loop3b-d and loop2-0550h-asks): the ship lay in the scene when it crossed (hung=-1,
 * sits=2b0b398), on every PC but its owner's. There X4 told no script that it had left the highway, and it stood still in the
 * next one, where the scene's controller stayed in front of its own. The scripts parted in that step, or 17 and 85 steps later.
 * So it leaves the scene once more right behind that, before its state goes in (`own_snap_scene_again`). A ship that is told
 * once more where it stays (sector_owner/again.rs) does not cross, and stays in the scene.
 * Not covered: the late join, which has the same hole for such ships; what the ship's place in the picture is on the PC with
 * the scene, for which X4 asks the front controller.
 * Included by own_snap.h, before zone_of.h. */
/* In a highway's scene: the highway. */
#define OWN_SNAP_SCENE_ROAD 0x268u
/* In the scene's controller: the ship's own. */
#define OWN_SNAP_SCENE_OWN 0x80u

/* `space` is a highway's scene. Its answer to the question for its classes is not in the form that world_class_words reads. */
static int own_snap_is_scene(const unsigned char *space) {
    uintptr_t vtable = 0;
    return space && join_read(space, &vtable, 8) && vtable == (uintptr_t)X4P(X4_RVA_HIGHWAY_SCENE_VTABLE);
}
#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/tunnels.rs: a ship in a scene, and `what` was done with it. */
extern void x4sown_tunnel(int32_t what);
static uint64_t *own_snap_thread_word(void); /* awake_of.h */
#endif
enum {
    OWN_SNAP_SCENE_TOLD = 0, /* looked behind, for a record that is written */
    OWN_SNAP_SCENE_TAKEN = 1, /* or taken in */
    OWN_SNAP_SCENE_MOVED = 2, /* it left the scene, for it was told in another zone, */
    OWN_SNAP_SCENE_CROSSED = 3, /* or crosses */
    OWN_SNAP_SCENE_LOST = 4, /* it could not leave, or there was no room for it */
    OWN_SNAP_SCENE_GONE = 5, /* the scene has no highway any more */
    OWN_SNAP_SCENE_AGAIN = 7 /* X4 had put a ship that crosses back into one; 6 is tunnels.rs's own */
};
static void own_snap_scene_note(int32_t what) {
#ifdef X4_RUST_BRIDGE
    x4sown_tunnel(what);
#else
    (void)what;
#endif
}

/* `*up` is a highway's scene: it is the highway from now on, and that scene is returned; NULL: it is something else, or a scene
 * whose highway has taken it down. No ship may hang in one of those (tunnels.rs), so it is counted. */
static unsigned char *own_snap_scene_out_of(unsigned char **up) {
    unsigned char *const scene = *up, *road = NULL;
    if (!own_snap_is_scene(scene)) {
        return NULL;
    }
    if (!join_read(scene + OWN_SNAP_SCENE_ROAD, &road, 8) || !road) {
        own_snap_scene_note(OWN_SNAP_SCENE_GONE);
        return NULL;
    }
    *up = road;
    return scene;
}

/* `kid` hangs in `zone`, by its scene or by itself. */
static int own_snap_hangs_by(const unsigned char *kid, const unsigned char *zone) {
    unsigned char *up = NULL;
    const int is_read = join_read(kid + OWN_SNAP_PARENT_OFFSET, &up, 8);
    (void)own_snap_scene_out_of(&up);
    return is_read && up == zone;
}

static int own_snap_scene_leave_x4(unsigned char *scene, unsigned char *ship) {
#ifdef X4_RUST_BRIDGE
    uint64_t *const word = own_snap_thread_word();
    if (!word || !hwp_fn.leave_scene) { /* the module of the highways has X4's functions only where it knows them */
        return 0;
    }
    const uint64_t before = *word;
    const int ok = hwp_free_ship(scene, ship);
    *word = before;
    return ok;
#else
    (void)scene;
    (void)ship;
    return 0;
#endif
}
/* As a test replaces it. */
static int (*own_snap_scene_leave)(unsigned char *, unsigned char *) = own_snap_scene_leave_x4;

/* If `ship` is in a scene it hangs in the highway itself from now on, and what steers it is its own again. `why` is noted. 0: it
 * is in the scene still. */
static int32_t own_snap_scene_leaves(unsigned char *ship, int32_t why) {
    unsigned char *up = NULL, *now = NULL;
    unsigned char *const scene = ship && join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) ? own_snap_scene_out_of(&up) : NULL;
    if (!scene) {
        return 1;
    }
    const int is_out =
            own_snap_scene_leave(scene, ship) && join_read(ship + OWN_SNAP_PARENT_OFFSET, &now, 8) && now == up;
    own_snap_scene_note(is_out ? why : OWN_SNAP_SCENE_LOST);
    return is_out;
}

#ifdef X4_RUST_BRIDGE
/* The ships that are looked behind now: where each has its controller, and the one that is given there. */
#define OWN_SNAP_BEHIND_SLOTS 1024u /* a power of two; no more than half of them are used */
static struct {
    struct {
        uintptr_t at; /* 0: free */
        unsigned char *own;
    } ship[OWN_SNAP_BEHIND_SLOTS];
    uint32_t n;
    int32_t deep; /* doors in doors: the first one begins, and ends */
    const unsigned char *no_scene; /* what was looked at last and is none */
    join_reader reads; /* the join's, which stays: another thread may still be on its way through */
} own_snap_behind = {.reads = sample_read};

static uint32_t own_snap_behind_slot(uintptr_t at) {
    return (uint32_t)(((uint64_t)at >> 4) * 0x9e3779b97f4a7c15ull >> 54); /* ten bits */
}
/* The join's reader for that time. */
static int own_snap_behind_read(const void *source, void *to, size_t bytes) {
    const uintptr_t at = (uintptr_t)source;
    if (!own_snap_behind.reads(source, to, bytes)) {
        return 0;
    }
    if (bytes != 8u || (at & 7u)) {
        return 1;
    }
    for (uint32_t i = own_snap_behind_slot(at);; i = (i + 1u) % OWN_SNAP_BEHIND_SLOTS) {
        if (!own_snap_behind.ship[i].at) {
            return 1;
        }
        if (own_snap_behind.ship[i].at == at) {
            memcpy(to, &own_snap_behind.ship[i].own, 8);
            return 1;
        }
    }
}
/* 0: a door outside of this one has begun, and has the same ships. */
static int own_snap_behind_begin(void) {
    own_snap_behind.no_scene = NULL;
    return !own_snap_behind.deep++;
}
/* `object` belongs to what is written or taken in (`what`, see above): if it is a ship in a scene it is looked behind. */
static void own_snap_behind_add(const unsigned char *object, int32_t what) {
    unsigned char *up = NULL, *front = NULL, *own = NULL;
    uintptr_t is = 0;
    if (!object || !join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up || up == own_snap_behind.no_scene) {
        return;
    }
    const unsigned char *const hung = up;
    if (!own_snap_scene_out_of(&up)) {
        own_snap_behind.no_scene = hung;
        return;
    }
    if (!join_read(object + JOIN_CONTROLLER, &front, 8) || !front || !join_read(front, &is, 8) ||
        is != (uintptr_t)X4P(X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090) ||
        !join_read(front + OWN_SNAP_SCENE_OWN, &own, 8) || !own) {
        return; /* it is no traffic, or was looked behind already */
    }
    if (own_snap_behind.n >= OWN_SNAP_BEHIND_SLOTS / 2u) {
        own_snap_scene_note(OWN_SNAP_SCENE_LOST);
        return;
    }
    uint32_t i = own_snap_behind_slot((uintptr_t)object + JOIN_CONTROLLER);
    while (own_snap_behind.ship[i].at) {
        i = (i + 1u) % OWN_SNAP_BEHIND_SLOTS;
    }
    own_snap_behind.ship[i].own = own;
    own_snap_behind.ship[i].at = (uintptr_t)object + JOIN_CONTROLLER;
    if (!own_snap_behind.n++) {
        own_snap_behind.reads = join_read;
        join_read = own_snap_behind_read;
    }
    own_snap_scene_note(what);
}
static void own_snap_behind_end(void) {
    if (--own_snap_behind.deep || !own_snap_behind.n) {
        return;
    }
    join_read = own_snap_behind.reads;
    memset(own_snap_behind.ship, 0, sizeof(own_snap_behind.ship));
    own_snap_behind.n = 0;
}
/* What is written, or looked at, are the objects of `t`; */
static void own_snap_behind_ids(const join_tables *t) {
    for (uint32_t i = 0, begins = (uint32_t)own_snap_behind_begin(); begins && i < t->nids; i++) {
        own_snap_behind_add(join_object(t->ids[i].runtime), OWN_SNAP_SCENE_TOLD);
    }
}
/* the records of `t` are taken in: what steers has one of its place and way. */
static void own_snap_behind_told(const join_tables *t) {
    for (uint32_t i = 0, begins = (uint32_t)own_snap_behind_begin(); begins && i < t->nnav; i++) {
        own_snap_behind_add(join_object(own_snap_runtime(t->nav[i].portable)), OWN_SNAP_SCENE_TAKEN);
    }
}
#endif
#endif
