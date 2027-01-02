#ifndef OWN_SNAP_GLIDES_OF_H
#define OWN_SNAP_GLIDES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Ships of an owned sector that nobody steers ----
 * A ship that leaves its dock flies on by a formula, as a crate does (drifts_of.h), until its pilot gives it the first
 * order: from where it was let out, since when, and how fast. A drone that is thrown out of a tube may fly so for a long
 * time. X4 gives a ship that controller at the end of its way out, but only to one it has made hold still for that
 * (READING, 0x7d0ec0 and 0x5423c0); one that lies in its dock when it is let go keeps the dock's controller, and that holds
 * it where it is. In an owned sector the others let a ship go out of its dock like that when a turn says so (docks_of.h).
 * So there it hung in the zone, what its owner told of its place was refused ('pose_shape'), and its speed was not told at
 * all, for a ship that lives had no record of a drift. MEASURED in the saves both PCs of docks10-meet (kit 0510) made at
 * the end: 23 drones flew at 300 m/s on their owner's PC and hung at their tubes on the other. They were unlike in both
 * looks at their sector, and nothing put them right: 863 steps after its hand-over it had not opened.
 * So before the places go in, a ship that flies by such a formula at its owner, or is held still there, and hangs in a zone
 * here, gets that controller, by X4's own functions, and begins where it is told, however far that is. Since when and how
 * fast is in a record of its own: that of what drifts, with a mark. It goes with each ship a turn tells, with a ship that
 * crosses or is put once more, and with all of them when a turn closes the sector. Two PCs' looks have it in the part of
 * the engines.
 * AND ITS WRECK COMES TO REST THE SAME EVERYWHERE. When a ship dies X4 asks whether it moves just now, and only then makes it
 * slow down from there; the wreck of one that hangs stays as it is, for good (READING, 0x516ae0, 0x745d60). In an owned sector
 * a ship that has set off since the last turn moves at its owner alone, and hangs on the other PCs. What the owner told of the
 * wreck's place was refused then, its speed as well, and never told again, for neither changes any more. MEASURED
 * (test-scenes-0512): two ships died in 2,372 and 2,437 on both PCs, the turn of 2,566 was refused for the two, and when the
 * sector was everybody's in 2,918 they slowed down on one PC and hung on the other. A look counts a wreck only as there, so
 * nothing said so. In near12-shots one lay elsewhere 1,300 steps after such a turn, where other ships look for a way round it.
 * So a wreck gets what moves it at its owner as a ship does, and one that slows down gets that as X4 makes it.
 * ALSO ONE THAT LIES IN A DOCK (row 635). What lies in a dock of a ship that dies dies with it, and X4 asks of it, too, whether it
 * moves just now: it slows down in its dock at the owner, where the big ship flew, and keeps the dock's controller elsewhere.
 * It hangs in no zone, so until now it got nothing here. MEASURED (r60on-dayCr-0595wsp5-1, both logs and saves): the laser tower
 * 803ba758d997f6b7 died in the dock of a freighter. Its owner had it slow down 230 m from the place where the dock's controller
 * held it on the other PC, every turn was refused there ('pose_shape'), and sector 98fcb opened loud twice, each time behind
 * eight rounds that all named this one thing. So a wreck in the dock its owner has it in gets that controller there, by the
 * same functions X4 uses itself when something dies (READING, 0x516ae0). Not one that was told in another place: those numbers
 * are of that. `sown_gl_in_dock`: wrecks that got it so, each PC's own number, 0 at the owner's; above 0 it was needed.
 * `X4MP_DOCK_WRECKS=0`, the same on every PC: they get nothing, as before.
 * AND A SHIP THAT IS OUT OF ITS DOCK AND HAS HAD NO ORDER YET hangs in the zone by the controller of its way out: X4 leaves it
 * that at the end of the way, and its pilot's first order gives it another one (READING, 0x5423c0). Most get one at once. In an
 * owned sector the others let it out by a turn, and there something else held it, so nothing that was told of its way had a
 * place ('dock_kind'). MEASURED (loop401-0583-green, 9,802 to 10,048): the ship 975b9 hung so for 250 steps at its owner, two
 * turns and seven puts were refused on the other two PCs, and the sector opened with that ship unlike. So such a ship gets
 * that controller here, laid out as X4 does it, and the join's record says since when, from where and to where
 * (`own_snap_glides_out`). Not one that its owner has in a dock, or in another zone than it hangs in here: those numbers are of
 * that place. Counters: `sown_gl_outs`, and `sown_gl_outs_not`, whose goal is 0; `sown_gl_outs_last` names the last of these, what
 * moves it here and why. MEASURED (ten-0585-19-mods): three ships in 24,862 steps did not, the next turn had nothing against any of
 * them, and the log could not say why.
 * Not covered: a ship that lives and steers or lies in a dock here and flies so at its owner, a wreck that keeps the dock's
 * controller at its owner and slows down here, one that gains speed there and has another
 * controller here (each is counted, and told again when it changes), and what is no ship (rests_of.h has a part of that). A
 * player's ship is each PC's own work.
 * Included by drives_of.h. */

/* X4: (room, where it begins, its speed, when, whole) makes U::LinearVelocityController there. Pinned for the suit, too
 * (players/slots/pilot_death). */
typedef void *(*own_snap_glide_fn)(void *, const float *, const float *, double, int);
#define OWN_SNAP_GLIDE_SIZE 0xd1u
#define OWN_SNAP_GLIDE_SHA "cf11e81a5bf496f1284f98c9b34a8245df44a27e304640186309244cc0d2dcf0"
#define OWN_SNAP_GLIDE_BYTES 0xb0u
/* U::LinearDecelerationController is that one with two fields more, and X4 has no function that makes it: in every place it
 * does so itself (READING, 0x4cfe50, 0x516ae0, 0x524140). It tells the function above that this is a part of something
 * (`whole` 0), which then leaves to it where the last part of the object lies, and writes its own tables behind it. The two
 * tables that say where are two numbers each: from the 8th byte on and from the 16th, both the same place. */
#define OWN_SNAP_GLIDE_STOPS_BYTES 0xc0u
#define OWN_SNAP_GLIDE_STOPS_LAST 0xb8u
static const int32_t own_snap_glide_from_8[2] = {-8, OWN_SNAP_GLIDE_STOPS_LAST - 8},
                     own_snap_glide_from_16[2] = {0, OWN_SNAP_GLIDE_STOPS_LAST - 16};
/* U::UndockMovementController has the same first part (READING, 0x7d0ec0): behind it where the way ends, how busy the dock's owner
 * was, and whether it goes up. */
#define OWN_SNAP_GLIDE_OUT_BYTES 0xe0u
#define OWN_SNAP_GLIDE_OUT_LAST 0xd8u
#define OWN_SNAP_GLIDE_OUT_TO 0x80u
static const int32_t own_snap_glide_out_from_8[2] = {-8, OWN_SNAP_GLIDE_OUT_LAST - 8},
                     own_snap_glide_out_from_16[2] = {0, OWN_SNAP_GLIDE_OUT_LAST - 16};
typedef void *(*own_snap_glide_room_fn)(size_t, uint64_t, uint64_t, uint64_t, uint64_t);
/* X4's functions of an object: another controller moves it, the one before goes; and it lies there from now on, which gives
 * one that nothing moves U::StaticMovementController. */
typedef void (*own_snap_glide_set_fn)(void *, void *, unsigned char, unsigned char);
typedef void (*own_snap_glide_lay_fn)(void *, const float *, double);
#define OWN_SNAP_GLIDE_SET (0x19e8u / 8u)
#define OWN_SNAP_GLIDE_LAY (0x1468u / 8u)
/* What was done for one ship, for perf/sector_owner/glides.rs: it got the controller it has at its owner, its speed, or since
 * when, was another one here, it did not get the controller, or its wreck did. Then for a thing that is no ship (rests_of.h):
 * nobody picks it up any longer, it got a body, it holds still here as at its owner, and one of these could not be. As a test
 * replaces it. */
enum { OWN_SNAP_GLIDE_MADE, OWN_SNAP_GLIDE_TAKEN, OWN_SNAP_GLIDE_NONE, OWN_SNAP_GLIDE_WRECK };
enum { OWN_SNAP_REST_OFF = OWN_SNAP_GLIDE_WRECK + 1, OWN_SNAP_REST_BODY, OWN_SNAP_REST_STILL, OWN_SNAP_REST_NOT };
/* And for a pod (hulls_of.h): it sticks to its hull here, too, or it could not. */
enum { OWN_SNAP_HULL_ON = OWN_SNAP_REST_NOT + 1, OWN_SNAP_HULL_NOT };
/* And for a ship that is out of its dock and has had no order yet: it has the controller of its way out, or it could not. */
enum { OWN_SNAP_GLIDE_OUT = OWN_SNAP_HULL_NOT + 1, OWN_SNAP_GLIDE_OUT_NOT };
/* And for a thing that was told inside of a ship and hangs in a zone here (rests_of.h): it moves on. */
enum { OWN_SNAP_REST_INSIDE = OWN_SNAP_GLIDE_OUT_NOT + 1 };
/* And for a wreck in a dock, beside OWN_SNAP_GLIDE_WRECK: it got its owner's controller there. */
enum { OWN_SNAP_GLIDE_IN_DOCK = OWN_SNAP_REST_INSIDE + 1 };
static void (*own_snap_glide_did)(int32_t) = x4sown_glides_did;
/* Why a ship did not get the controller of its way out, added up: what moves it here does not give way; its owner has it in another
 * place; it is not whole; X4 gave it none. */
#define OWN_SNAP_OUT_STIFF 1u
#define OWN_SNAP_OUT_ASTRAY 2u
#define OWN_SNAP_OUT_UNFINISHED 4u
#define OWN_SNAP_OUT_UNMADE 8u
static void (*own_snap_glide_out_not)(uint64_t, uint32_t, uint32_t) = x4sown_glides_out_not;

/* The controller by which the ship `object` flies alone, its kind into `kind`; NULL: another one, or it is a wreck or a
 * player's. */
static unsigned char *own_snap_glide(const unsigned char *object, uint32_t *kind) {
    uint32_t ship = 0;
    unsigned char *const controller = own_snap_drift(object, kind, &ship);
    return controller && ship == OWN_SNAP_DRIFT_LIVES && !own_snap_is_players(object) ? controller : NULL;
}

/* How the ship `object` with the key `key` flies alone; 0: it does not. */
static int own_snap_glide_of(uint64_t key, const unsigned char *object, own_snap_drive_rec *r) {
    uint32_t kind = 0;
    memset(r, 0, sizeof(*r));
    r->key = key;
    return key && object && own_snap_glide(object, &kind) && own_snap_drift_read(object, OWN_SNAP_DRIFT_LIVES, r);
}
static int own_snap_is_glide(const own_snap_drive_rec *r) {
    /* the last bit: it turns on. No other record has that there: a gun that aims has OWN_SNAP_GUN_AIM_TOLD, too */
    return (r->on & ~1u) == OWN_SNAP_DRIFT_LIVES;
}

/* Those of the ships of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for `nw`;
 * how many. */
static uint32_t own_snap_glides_tell(const join_tables *t, const uint64_t *w, uint32_t nw, own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        n += (!w || own_snap_has(w, nw, key)) && own_snap_glide_of(key, join_object(t->ids[i].runtime), &out[n]);
    }
    return n;
}
/* One number for how the ships of `t` fly alone. */
static uint64_t own_snap_glides_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_drive_rec r;
        if (own_snap_glide_of(t->ids[i].portable, join_object(t->ids[i].runtime), &r)) {
            sum += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}

/* The ship `object` flies alone as its record `told` says, if it does here, too. */
static void own_snap_glide_put(unsigned char *object, const own_snap_drive_rec *told) {
    const uint64_t before = own_snap_drifts_taken;
    uint32_t kind = 0;
    if (own_snap_glide(object, &kind)) {
        own_snap_drift_put(object, told);
    }
    if (own_snap_drifts_taken != before) {
        own_snap_glide_did(OWN_SNAP_GLIDE_TAKEN);
    }
}

/* How much room X4 gives a controller of the kind `kind`. */
static size_t own_snap_glide_bytes(uint32_t kind) {
    return kind == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE ? OWN_SNAP_GLIDE_STOPS_BYTES
           : kind == UNDOCK_CONTROLLER_VTABLE                   ? OWN_SNAP_GLIDE_OUT_BYTES
                                                                : OWN_SNAP_GLIDE_BYTES;
}
/* A controller of the kind `kind` in `room`, which has the bytes for it, from `place` on since `now`, at no speed; `make`:
 * X4's function. */
static void *own_snap_glide_fill(own_snap_glide_fn make, unsigned char *room, uint32_t kind, const float *place,
                                 double now) {
    static const _Alignas(16) float rests[8];
    const int is_out = kind == UNDOCK_CONTROLLER_VTABLE;
    if (kind != X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE && !is_out) {
        return make(room, place, rests, now, 1);
    }
    const int32_t *const from_8 = is_out ? own_snap_glide_out_from_8 : own_snap_glide_from_8,
                         *const from_16 = is_out ? own_snap_glide_out_from_16 : own_snap_glide_from_16;
    const uintptr_t vtable = (uintptr_t)(is_out ? X4P(UNDOCK_CONTROLLER_VTABLE)
                                                : X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE)),
                    last = (uintptr_t)(is_out ? X4P(X4_RVA_UNDOCK_MOVEMENT_CONTROLLER_BASE_VTABLE)
                                              : X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_BASE_VTABLE));
    const size_t last_at = is_out ? OWN_SNAP_GLIDE_OUT_LAST : OWN_SNAP_GLIDE_STOPS_LAST;
    memset(room, 0, own_snap_glide_bytes(kind));
    memcpy(room + 8, &from_8, 8);
    memcpy(room + 16, &from_16, 8);
    (void)make(room, place, rests, now, 0);
    memcpy(room, &vtable, 8);
    memcpy(room + last_at, &last, 8);
    memset(room + last_at - 4u, 0, 4); /* so far from its place that part lies: not at all */
    if (is_out) { /* it is at the end of its way until the record says more (join_admit_dock); 1 is what X4 begins with */
        const uint32_t busy = 1;
        memcpy(room + OWN_SNAP_GLIDE_OUT_TO, place, 64);
        memcpy(room + X4_OFF_UNDOCK_MOVEMENT_CONTROLLER_TRAFFIC_LEVEL, &busy, 4);
    }
    return room; /* how long it slows down and whether it turns on come with its speed (drifts_of.h) */
}
/* What moves the ship `object`, with the key `key`, is of the kind `kind` from now on, and begins at `place`; 1: it is. */
static int own_snap_glide_by_x4(unsigned char *object, uint64_t key, uint32_t kind, const float *place) {
    const x4_function *const memory = &x4_fn_memory_allocate;
    unsigned char *const tls = own_snap_tls();
    void **vtable = NULL;
    double now = 0.0;
    if (!tls || !join_read(object, &vtable, 8) || !hash_ok(X4P(memory->rva), memory->size, memory->sha900) ||
        !hash_ok(X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_CONSTRUCT), OWN_SNAP_GLIDE_SIZE, OWN_SNAP_GLIDE_SHA)) {
        return 0;
    }
    const own_snap_glide_set_fn set = (own_snap_glide_set_fn)vtable[OWN_SNAP_GLIDE_SET];
    const uint64_t before = own_snap_dock_word(tls, key, 6);
    memcpy(&now, tls + OWN_SNAP_TLS_TIME, 8);
    if (kind == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE) {
        set(object, NULL, 1, 0);
        ((own_snap_glide_lay_fn)vtable[OWN_SNAP_GLIDE_LAY])(object, place, now);
    } else {
        void *const room =
                ((own_snap_glide_room_fn)(void *)X4P(memory->rva))(own_snap_glide_bytes(kind), 0, 0, 0, 0x10);
        if (room) {
            const own_snap_glide_fn make = (own_snap_glide_fn)(void *)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_CONSTRUCT);
            set(object, own_snap_glide_fill(make, room, kind, place, now), 1, 0);
        }
    }
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return own_snap_moved_by(object) == kind;
}
/* As a test replaces it. */
static int (*own_snap_glide_make)(unsigned char *, uint64_t, uint32_t, const float *) = own_snap_glide_by_x4;

/* A ship that `here` moves in a zone may get another controller: its dock's, a formula, or one that holds it still. */
static int own_snap_glide_gives_way(uint32_t here) {
    return here == DOCK_CONTROLLER_VTABLE || here == UNDOCK_CONTROLLER_VTABLE ||
           here == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE || own_snap_drift_kind(here);
}

/* The four times three numbers `xyz` of a place, into the 16 of `place`. */
static void own_snap_glide_lines(const uint32_t *xyz, float *place) {
    memset(place, 0, 16u * sizeof(*place));
    for (unsigned line = 0; line < 4; line++) {
        memcpy(&place[(size_t)4 * line], &xyz[(size_t)3 * line], 12);
    }
}
/* Where the pose `p` is, into the 16 numbers `place`. */
static void own_snap_glide_place(const join_pose_rec *p, float *place) {
    own_snap_glide_lines(p->xyz, place);
}
#include "session/own_snap/rests_of.h"

/* See hulls_of.h. The pod lies where it has come to; its place is written behind that, as told. */
static int own_snap_hull_holds(unsigned char *hull, unsigned char *pod, uint64_t key) {
    _Alignas(16) float place[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    own_snap_rest_where(pod, hull, place);
    return own_snap_glide_make(pod, key, X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE, place);
}
static void own_snap_hull_did(int is_on) {
    own_snap_glide_did(is_on ? OWN_SNAP_HULL_ON : OWN_SNAP_HULL_NOT);
}

/* What was told of `key` may be in the frame of another place than the one it hangs in here (own_snap_astray_note). */
static int own_snap_is_astray(uint64_t key) {
    uint32_t i = 0;
    while (i < own_snap_astrays && i < OWN_SNAP_ASTRAY && own_snap_astray[i] != key) {
        i++;
    }
    return i < own_snap_astrays;
}
static int own_snap_dock_wrecks_want = -1;
/* The ship or its wreck (`ship`: which) with the key `key` lies in the dock `up`, and its wreck may get another controller. */
static int own_snap_glide_in_dock(const unsigned char *up, uint32_t ship, uint64_t key) {
    return ship == OWN_SNAP_DRIFT_SHIP && own_snap_zone_class(up, OWN_SNAP_DOCK_CLASS) && !own_snap_is_astray(key) &&
           own_snap_env_flag("X4MP_DOCK_WRECKS", &own_snap_dock_wrecks_want, 1);
}

/* The ship `object`, no player's, or its wreck (`ship`: which) is moved as `p` says; 0: that can not be. */
static int own_snap_glide_as(unsigned char *object, uint32_t ship, const join_pose_rec *p) {
    _Alignas(16) float place[16];
    const unsigned char *up = NULL;
    const uint32_t here = own_snap_moved_by(object);
    if (here == p->kind) {
        return 1;
    }
    if (!join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up || !own_snap_glide_gives_way(here) ||
        p->kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE) {
        return 0;
    }
    const int in_dock = !own_snap_zone_class(up, X4_ZONE_CLASS_ZONE);
    if (in_dock && !own_snap_glide_in_dock(up, ship, p->portable)) {
        return 0;
    }
    own_snap_glide_place(p, place);
    if (!own_snap_glide_make(object, p->portable, p->kind, place)) {
        return 0;
    }
    own_snap_glide_did(ship == OWN_SNAP_DRIFT_SHIP ? OWN_SNAP_GLIDE_WRECK : OWN_SNAP_GLIDE_MADE);
    if (in_dock) {
        own_snap_glide_did(OWN_SNAP_GLIDE_IN_DOCK);
    }
    return 1;
}

/* Before the poses of `t` go in: every ship among them that flies alone at its owner, or is held still, and every wreck of
 * one, does so here, and began where its owner says. A thing that holds still there does so here. */
static void own_snap_glides_make(const join_tables *t) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->npose; i++) {
        const join_pose_rec *const p = &t->pose[i];
        if (p->kind != X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE && !own_snap_drift_kind(p->kind)) {
            continue;
        }
        const uint64_t runtime = own_snap_runtime(p->portable);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        uint32_t kind = 0, ship = 0;
        if (object) {
            (void)own_snap_drift(object, &kind, &ship); /* only what it is */
        }
        if (!ship) {
            _Alignas(16) float place[16];
            own_snap_glide_place(p, place);
            own_snap_rest_put(object, p, place);
        }
        if (!ship || own_snap_is_players(object)) {
            continue;
        }
        if (!own_snap_glide_as(object, ship, p)) {
            own_snap_glide_did(OWN_SNAP_GLIDE_NONE);
            continue;
        }
        unsigned char *const controller = own_snap_drift(object, &kind, &ship);
        if (controller && kind == p->kind) {
            (void)own_snap_drift_begins(object, controller, p);
        }
    }
}

/* Before the dock records of `t` go in: every ship among them that is told to be on its way out, and hangs in the zone
 * here that its owner told, has the controller of such a way. A player's ship is each PC's own work. */
static void own_snap_glides_out(const join_tables *t) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->ndock; i++) {
        const join_dock_rec *const d = &t->dock[i];
        const uint64_t runtime = d->kind == UNDOCK_CONTROLLER_VTABLE ? own_snap_runtime(d->portable) : 0;
        unsigned char *const ship = runtime ? join_object(runtime) : NULL;
        const unsigned char *up = NULL;
        const uint32_t here = ship ? own_snap_moved_by(ship) : 0;
        _Alignas(16) float place[16];
        if (!ship || here == d->kind || !join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up ||
            !own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) || own_snap_is_players(ship)) {
            continue;
        }
        own_snap_glide_lines(d->xyz, place);
        const uint32_t why = (own_snap_glide_gives_way(here) ? 0u : OWN_SNAP_OUT_STIFF) |
                             (own_snap_is_astray(d->portable) ? OWN_SNAP_OUT_ASTRAY : 0u) |
                             (own_snap_is_unfinished(ship) ? OWN_SNAP_OUT_UNFINISHED : 0u);
        const int is_out = !why && own_snap_glide_make(ship, d->portable, d->kind, place);
        own_snap_glide_did(is_out ? OWN_SNAP_GLIDE_OUT : OWN_SNAP_GLIDE_OUT_NOT);
        if (!is_out) {
            own_snap_glide_out_not(d->portable, here, why ? why : OWN_SNAP_OUT_UNMADE);
        }
    }
    own_snap_astrays = 0;
}
#endif
#endif
