#ifndef OWN_SNAP_FRONTS_OF_H
#define OWN_SNAP_FRONTS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- A highway scene's controller that stayed before a ship's own ----
 * In a highway's scene (scene_of.h) X4 has a controller of that scene before the one that steers a ship, and
 * takes one off when the ship leaves. One that stays there on this PC alone shuts the ship off: nothing its
 * owner tells of its way and flight is taken in, at any turn and any crossing. So before a state goes in, each
 * goes that belongs to no scene the ship hangs in, by X4's own function: all of them outside of a scene, all
 * but the first one in it. Of anything else in front nothing is changed; it is counted, and told by its kind.
 * What X4 draws at random with that is this PC's own, as in steers_of.h.
 * A ship that has one at its owner is told without its way, and gets nothing here. So every PC takes them off in one
 * step as well, where a sector gets an owner, where a ship crosses, and where a sector opens (perf/sector_owner/fronts.rs).
 * Included by own_snap.h, before steers_of.h. */

/* MEASURED (names415-0586): ship 95ad3 was told from one highway into another at the turn of 6,419. It was not
 * taken in there, nor in the seven states behind it, on both PCs that do not own the sector. X4's call for what
 * steers a ship (steers_of.h) finds the one behind such a controller and makes none: it was asked in 6,478, and
 * what was in front did not steer behind that. The PCs parted by this ship. That a scene's controller was in
 * front is INFERENCE, for no row said what it was. The counters here do. */

/* X4: (controller, free it): it goes from before the one it holds, which takes its place, be it the first or
 * not. */
typedef void *(*own_snap_front_fn)(void *, char);
static int own_snap_front_off_x4(unsigned char *front) {
    const x4_function *const f = &x4_pin_camera_movement_controller_detach;
    uint64_t *const word = own_snap_thread_word();
    if (!word || !hash_ok(X4P(f->rva), f->size, f->sha900)) {
        return 0;
    }
    const uint64_t before = *word;
    (void)((own_snap_front_fn)(void *)X4P(f->rva))(front, 1);
    *word = before;
    return 1;
}
/* As a test replaces it. */
static int (*own_snap_front_off)(unsigned char *) = own_snap_front_off_x4;

/* What is behind `front`, if that is a scene's controller; NULL: it is another one. */
static unsigned char *own_snap_front_behind(const unsigned char *front) {
    unsigned char *own = NULL;
    uintptr_t is = 0;
    return front && join_read(front, &is, 8) &&
                           is == (uintptr_t)X4P(X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090) &&
                           join_read(front + OWN_SNAP_SCENE_OWN, &own, 8)
                   ? own
                   : NULL;
}

#define OWN_SNAP_FRONTS 8u /* no ship has as many */
/* Those before what steers `object` that belong to no scene it hangs in go; how many did. */
static uint32_t own_snap_fronts_go(const unsigned char *object) {
    unsigned char *up = NULL, *front = NULL, *behind = NULL;
    uint32_t gone = 0;
    if (!join_read(object + JOIN_CONTROLLER, &front, 8) || !(behind = own_snap_front_behind(front)) ||
        !join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || own_snap_is_players(object)) {
        return 0;
    }
    if (own_snap_is_scene(up)) { /* the first one is that scene's */
        front = behind;
        behind = own_snap_front_behind(front);
    }
    for (uint32_t i = 0; behind && i < OWN_SNAP_FRONTS; i++) {
        gone += own_snap_front_off(front) != 0;
        front = behind;
        behind = own_snap_front_behind(front);
    }
    return gone;
}

/* perf/sector_owner/fronts.rs Doors: what it does stands there */
typedef struct {
    uint32_t (*go)(const unsigned char *object);
} own_snap_fronts_doors;
extern void x4sown_fronts_by(const own_snap_fronts_doors *doors);

/* Before the state `t` goes in, and before anything looks behind a scene's controller. `crosses`: of a ship that
 * crosses, or is told once more where it is; 0: of a sector. */
static void own_snap_fronts_off(const join_tables *t, int crosses) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->nnav; i++) {
        const uint64_t runtime = own_snap_runtime(t->nav[i].portable);
        const unsigned char *const object = runtime ? join_object(runtime) : NULL;
        const uint32_t gone = object ? own_snap_fronts_go(object) : 0;
        if (gone) {
            x4sown_fronts_off(t->nav[i].portable, gone, crosses != 0);
        }
    }
}

/* X4 has the word that an object is alive here. */
#define OWN_SNAP_ALIVE 0x3f0u
/* Why, added up: X4 gave nothing that steers; the object has ended. */
#define OWN_SNAP_FRONT_UNMADE 1u
#define OWN_SNAP_FRONT_ENDED 2u
static uint32_t own_snap_front_kind(const unsigned char *controller) {
    uintptr_t is = 0;
    return controller && join_read(controller, &is, 8) ? (uint32_t)X4R(is) : 0;
}
/* X4 was asked for what steers `object`, and `made` it or not: if what is in front does not steer still, it is
 * told by its kind, with the kind of what a scene's controller would have behind it. */
static void own_snap_front_look(uint64_t key, const unsigned char *object, int made) {
    const unsigned char *front = NULL, *behind = NULL;
    unsigned char alive = 1;
    if (join_nav_agent(object)) {
        return;
    }
    (void)join_read(object + JOIN_CONTROLLER, &front, 8);
    if (front) {
        (void)join_read(front + OWN_SNAP_SCENE_OWN, &behind, 8);
    }
    (void)join_read(object + OWN_SNAP_ALIVE, &alive, 1);
    x4sown_fronts_not(key, own_snap_front_kind(front), own_snap_front_kind(behind),
                      (made ? 0 : OWN_SNAP_FRONT_UNMADE) | (alive ? 0 : OWN_SNAP_FRONT_ENDED));
}
#endif
#endif
