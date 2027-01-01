#ifndef OWN_SNAP_DRIFTS_OF_H
#define OWN_SNAP_DRIFTS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What drifts in an owned sector ----
 * A crate that was dropped, a part that broke off: X4 moves them by a formula, from where they began, when, how fast, and for
 * how long they slow down. The pose of such a thing is only where it began, and is refused where it is far from the one here
 * ('pose_shape', why=far; MEASURED in all four games of 0459, up to 200). So one that let go in another step here, or from a
 * ship that was elsewhere, kept its own way, and lay at another place on each PC when its sector was everybody's again: ships
 * came for it at different times.
 * So its record among those of the engines (drives_of.h) has the rest of the formula, and the place where it began is taken as
 * it is told. The moment it began is the game's time, the same on every PC. The late join carries the same fields for the
 * wrecks (session/join/join_world, LDC).
 * The wreck of a ship drifts like that, too, from where the ship was shot: that is another place on each PC, as only the owner
 * had the ship at its right one. MEASURED in s76-fly: two wrecks lay 8.4 and 3.0 km apart, their place was refused with every
 * turn, and 70 steps behind the hand-over the radar of another ship had something new on each PC. So it has this record, and
 * not a ship's; its mark keeps it from a ship that still lives here (a death comes with a record of its own).
 * A missile that nobody guides gains speed, by a third formula. It was shot in the same step on every PC, but from where the
 * ship was there, and flew on beside its owner's: what it hit when the sector was everybody's was hit on one PC. MEASURED:
 * its place was refused in 4 of some 1,850 turns of 0478, 0479 and 0479b. So it has this record as well. X4 looks along the
 * way of the next quarter of a second before it moves a missile in a step, from where that stood: the first look behind the
 * record would go from the wrong place to the right one, and is left out (own_snap_missile_moved). That makes it look in
 * other steps than its owner's, which counts for nothing while the sector has an owner; when it is handed over, every PC
 * lets it look in the same ones (perf/sector_owner/missiles.rs).
 * A wreck that something else moves here than at its owner gets what it has there (glides_of.h).
 * A cube of scrap drifts by the second formula inside of another mover, which is not one of these: the one inside is read and
 * written (join_mover, MEASURED there).
 * Not covered: any other thing of that kind, and a missile that flies up to a speed of its own (U::TargetSpeedController).
 * They are counted as apart, as before.
 * Included by drives_of.h. */

/* The record of a thing that drifts, in the place of an engine's (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    double begun, lasts;  /* the moment it began; the seconds it slows down, 0: it does not; or what it gains by x and y */
    float speed[6];       /* then: by x, y, z, and how it turned */
    uint32_t kind, turns; /* its controller; it turns on while it slows down, and OWN_SNAP_DRIFT_SHIP */
    float gains_z;        /* and by z */
    uint32_t nothing;
} own_snap_drift_rec;
/* U::LinearVelocityController, and behind it U::LinearDecelerationController or U::LinearAccelerationController; the place it
 * began is at OWN_SNAP_DRIFT_FROM in four lines of 16 bytes, of which the last four are nothing. */
#define OWN_SNAP_DRIFT_FROM 0x20u
#define OWN_SNAP_DRIFT_BEGUN 0x60u
#define OWN_SNAP_DRIFT_SPEED 0x80u
#define OWN_SNAP_DRIFT_TURN 0x90u
#define OWN_SNAP_DRIFT_LASTS 0xa0u
#define OWN_SNAP_DRIFT_TURNS 0xa8u
#define OWN_SNAP_DRIFT_GAINS 0xa0u      /* where the other one has how long: the speed it gains, by x, y, z, */
#define OWN_SNAP_DRIFT_GAINS_TURN 0xb0u /* and how its turning does: 0 for every missile */
#define OWN_SNAP_MISSILE_LOOKED 0x420u  /* in a missile: when it looked along its way, and it looks again 0.05 s later */
#define OWN_SNAP_CLASS_MOVES 0x2u /* world_class_flags: it has a controller */
#define OWN_SNAP_DRIFT_SHIP 0x100u /* in `turns`: the wreck of a ship. No ship's own record has that there */
#define OWN_SNAP_DRIFT_LIVES 0x200u /* in `turns`: a ship that lives (glides_of.h) */
#define OWN_SNAP_DRIFT_STATE 0x68u /* in an object: 0 it lives, */
#define OWN_SNAP_DRIFT_WRECK 1u    /* it is a wreck */
/* Since the start: things whose formula was taken from their owner, and missiles that were put elsewhere by it. */
static uint64_t own_snap_drifts_taken, own_snap_missiles_moved;

/* One of the three formulas. */
static int own_snap_drift_kind(uint32_t kind) {
    return kind == X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE || kind == X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE ||
           kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE;
}

/* What moves `object`, the mover inside when one of these three is inside of another one, and its table into `table`; NULL: nothing
 * does, or it could not be read. */
static unsigned char *own_snap_mover(const unsigned char *object, uintptr_t *table) {
    unsigned char *controller = NULL;
    uintptr_t is = 0;
    if (!join_read(object, &is, 8) ||
        (world_class_flags(is) & (0x80000000u | OWN_SNAP_CLASS_MOVES)) != OWN_SNAP_CLASS_MOVES ||
        !join_read(object + JOIN_CONTROLLER, &controller, 8) || !controller) {
        return NULL;
    }
    controller = join_mover(controller);
    return join_read(controller, table, 8) ? controller : NULL;
}

/* The controller that lets `object` drift, its kind into `kind`; NULL: it does not drift. `ship`: OWN_SNAP_DRIFT_SHIP for the
 * wreck of one, OWN_SNAP_DRIFT_LIVES for one that lives, whatever moves it, else 0. */
static unsigned char *own_snap_drift(const unsigned char *object, uint32_t *kind, uint32_t *ship) {
    static const unsigned char even[12] = {0};
    unsigned char turning[12];
    uintptr_t vtable = 0;
    uint32_t state = 0;
    unsigned char *const controller = own_snap_mover(object, &vtable);
    *kind = *ship = 0;
    if (!controller) {
        return NULL;
    }
    if (own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS)) {
        if (!join_read(object + OWN_SNAP_DRIFT_STATE, &state, 4) || state > OWN_SNAP_DRIFT_WRECK) {
            return NULL;
        }
        *ship = state ? OWN_SNAP_DRIFT_SHIP : OWN_SNAP_DRIFT_LIVES;
    }
    *kind = vtable == (uintptr_t)X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE)
                    ? X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE
            : vtable == (uintptr_t)X4P(X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE)
                    ? X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE
            : vtable == (uintptr_t)X4P(X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE)
                    ? X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE
                    : 0;
    if (*kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE &&
        (!join_read(controller + OWN_SNAP_DRIFT_GAINS_TURN, turning, 12) || memcmp(turning, even, 12))) {
        *kind = 0; /* the record has no room for that */
    }
    return *kind ? controller : NULL;
}

static double (*own_snap_drive_now)(void); /* drives_of.h */
/* `object` flies elsewhere from now on: a missile does not look along the way from where it was to there. */
static void own_snap_missile_moved(unsigned char *object) {
    uintptr_t vtable = 0;
    if (join_read(object, &vtable, 8) && vtable == (uintptr_t)X4P(X4_RVA_MISSILE_VTABLE)) {
        const double looked = own_snap_drive_now() + 0.01; /* the next step is left out, the one behind it is not */
        own_snap_missiles_moved += join_poke((uintptr_t)(object + OWN_SNAP_MISSILE_LOOKED), &looked, 8) != 0;
    }
}

/* The kind `kind` slows down: a load on a rope, too (adrift_of.h), whose controller has the same fields in the same places. */
static int own_snap_drift_slows(uint32_t kind) {
    return kind != X4_RVA_LINEAR_VELOCITY_CONTROLLER_VTABLE && kind != X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE;
}

/* The formula of the controller `from`, of the kind `kind`, into the record `out`, behind its key; `marks`: what it is. */
static int own_snap_drift_fields(const unsigned char *from, uint32_t kind, uint32_t marks, void *out) {
    own_snap_drift_rec record, *const r = &record;
    unsigned char turns = 0;
    memset(r, 0, sizeof(*r));
    if (!join_read(from + OWN_SNAP_DRIFT_BEGUN, &r->begun, 8) ||
        !join_read(from + OWN_SNAP_DRIFT_SPEED, &r->speed[0], 12) || !join_read(from + OWN_SNAP_DRIFT_TURN, &r->speed[3], 12) ||
        (own_snap_drift_slows(kind) &&
         (!join_read(from + OWN_SNAP_DRIFT_LASTS, &r->lasts, 8) || !join_read(from + OWN_SNAP_DRIFT_TURNS, &turns, 1))) ||
        (kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE &&
         (!join_read(from + OWN_SNAP_DRIFT_GAINS, &r->lasts, 8) ||
          !join_read(from + OWN_SNAP_DRIFT_GAINS + 8u, &r->gains_z, 4)))) {
        return 0;
    }
    r->turns = turns | marks;
    r->kind = kind;
    memcpy((unsigned char *)out + sizeof(r->key), (const unsigned char *)r + sizeof(r->key), sizeof(*r) - sizeof(r->key));
    return 1;
}

/* How `object` drifts, into the record `out`, behind its key; 0: it does not, or it is a ship that lives and is not asked for
 * (`lives`: OWN_SNAP_DRIFT_LIVES, and no other then), and nothing is written. */
static int own_snap_drift_read(const unsigned char *object, uint32_t lives, void *out) {
    uint32_t kind = 0, ship = 0;
    const unsigned char *const from = own_snap_drift(object, &kind, &ship);
    return from && (ship & OWN_SNAP_DRIFT_LIVES) == lives && own_snap_drift_fields(from, kind, ship, out);
}

static int own_snap_drift_of(const unsigned char *object, void *out) {
    return own_snap_drift_read(object, 0, out);
}

/* The controller at `to` has the formula of `r`, which is of its kind; 1: it had another one. */
static int own_snap_drift_write(unsigned char *to, const own_snap_drift_rec *r) {
    const uintptr_t at = (uintptr_t)to;
    int is_new = join_poke(at + OWN_SNAP_DRIFT_BEGUN, &r->begun, 8);
    is_new |= join_poke(at + OWN_SNAP_DRIFT_SPEED, &r->speed[0], 12);
    is_new |= join_poke(at + OWN_SNAP_DRIFT_TURN, &r->speed[3], 12);
    if (own_snap_drift_slows(r->kind)) {
        const unsigned char turns = (unsigned char)r->turns;
        is_new |= join_poke(at + OWN_SNAP_DRIFT_LASTS, &r->lasts, 8);
        is_new |= join_poke(at + OWN_SNAP_DRIFT_TURNS, &turns, 1);
    }
    if (r->kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE) {
        is_new |= join_poke(at + OWN_SNAP_DRIFT_GAINS, &r->lasts, 8);
        is_new |= join_poke(at + OWN_SNAP_DRIFT_GAINS + 8u, &r->gains_z, 4);
    }
    return is_new;
}

/* `object` drifts as the record at `told` says, when the same kind moves it here. */
static void own_snap_drift_put(unsigned char *object, const void *told) {
    own_snap_drift_rec record, *const r = &record;
    uint32_t kind = 0, ship = 0;
    unsigned char *const to = own_snap_drift(object, &kind, &ship);
    memcpy(r, told, sizeof(*r));
    if (!to || kind != r->kind || ship != (r->turns & (OWN_SNAP_DRIFT_SHIP | OWN_SNAP_DRIFT_LIVES))) {
        return;
    }
    const int is_new = own_snap_drift_write(to, r);
    if (is_new) {
        own_snap_missile_moved(object);
    }
    own_snap_drifts_taken += is_new != 0;
}

/* `object`, which `controller` lets drift, began where `p` says; 1: that was elsewhere. */
static int own_snap_drift_begins(unsigned char *object, unsigned char *controller, const join_pose_rec *p) {
    int is_new = 0;
    for (unsigned line = 0; line < 4; line++) {
        const uintptr_t at = (uintptr_t)(controller + OWN_SNAP_DRIFT_FROM + (size_t)16 * line);
        is_new |= join_poke(at, &p->xyz[(size_t)3 * line], 12);
    }
    if (is_new) {
        own_snap_missile_moved(object);
    }
    return is_new;
}

/* Before the poses of `t` go in: what drifts began where its owner says, however far that is. A ship that lives:
 * glides_of.h. */
static void own_snap_drifts_place(const join_tables *t) {
    for (uint32_t i = 0; own_snap_zones_on && i < t->npose; i++) {
        const join_pose_rec *const p = &t->pose[i];
        if (!own_snap_drift_kind(p->kind)) {
            continue;
        }
        const uint64_t runtime = own_snap_runtime(p->portable);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        uint32_t kind = 0, ship = 0;
        unsigned char *const controller = object ? own_snap_drift(object, &kind, &ship) : NULL;
        if (controller && kind == p->kind && ship != OWN_SNAP_DRIFT_LIVES) {
            (void)own_snap_drift_begins(object, controller, p);
        }
    }
}
#endif
#endif
