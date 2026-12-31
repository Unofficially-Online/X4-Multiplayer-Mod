#ifndef OWN_SNAP_ADRIFT_OF_H
#define OWN_SNAP_ADRIFT_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- One thing that drifts, by itself ----
 * What drifts_of.h tells of such a thing among a turn's records, and the place it began, which is a pose there: all of it in
 * one record of its own, which says how the thing moves from now on. perf/sector_owner/adrift.rs says when and why.
 * Only what a push can stop or turn: a missile flies by another formula, and a ship that lives is told as a ship. The wreck of
 * one is no ship to a look, and is among these (its mark in `turns` says so).
 * A LOAD ON A ROPE THAT FLIES BY ITSELF IS AMONG THEM, a ship or its wreck. While its tug is far from every player X4 has it a
 * rope's length behind by a formula; near one it flies, and the rope pulls it (determinism/flight/solver_init/tow_state.h).
 * So where one player was with the tug its load had long flown on that PC when the other one came, and on the other PC it
 * began then, right behind the tug. No turn tells its place, and no look saw it. MEASURED (s4-0557b-13-walk, kit 0557b): in
 * 13,505 the load a7c07 lay 686 m behind its tug a8157 on the owner's PC and 141 m behind it on the other, their sector opened
 * in 13,508 without a word, and the worlds parted.
 * Its record has its place, its speed and since when, and in the step it is put in every PC first lets X4's formula fly it on
 * to that step. A load whose tug is far from every player here is not among them: it has no way of its own.
 * Included by own_snap.h. */

/* In `turns`: a load on a rope. */
#define OWN_SNAP_DRIFT_ROPE 0x400u
_Static_assert(OWN_SNAP_TOW_CONTROLLER == TOW_VTABLE && OWN_SNAP_DRIFT_FROM == TOW_POSE && OWN_SNAP_DRIFT_BEGUN == TOW_CLOCK &&
                       OWN_SNAP_DRIFT_SPEED == TOW_SPEED,
               "adrift_of.h: a load on a rope has the fields of what slows down");

/* perf/sector_owner/adrift.rs Adrift: so many words, the thing's key first */
typedef struct {
    own_snap_drift_rec drift;
    uint64_t in;        /* the key of what it hangs in: its place is told from there */
    uint32_t place[12]; /* where it began, three numbers of each of the four lines */
} own_snap_adrift_rec;
_Static_assert(sizeof(own_snap_adrift_rec) == 120, "perf/sector_owner/adrift.rs reads it");
_Static_assert(offsetof(own_snap_adrift_rec, drift.turns) == 52 && OWN_SNAP_DRIFT_SHIP == 0x100u,
               "perf/sector_owner/adrift.rs is_wreck");
/* and Doors */
typedef struct {
    int32_t (*read)(uint64_t runtime, own_snap_adrift_rec *out);
    int32_t (*set)(const own_snap_adrift_rec *told);
} own_snap_adrift_doors;
extern void x4sown_adrift_by(const own_snap_adrift_doors *doors);

/* The rope `object` hangs on, near a player; NULL: it hangs on none, or its tug is far from every player. */
static unsigned char *own_snap_adrift_rope(const unsigned char *object) {
    uintptr_t is = 0;
    unsigned char *const controller = tow_on ? own_snap_mover(object, &is) : NULL;
    void *const tug = controller && is == (uintptr_t)X4P(OWN_SNAP_TOW_CONTROLLER) && tow_at(controller, TOW_LOAD)
                              ? tow_x4.tug(controller + TOW_TUG)
                              : NULL;
    return tug && tow_active(tug) ? controller : NULL;
}

/* What lets the thing `runtime` drift, or the rope it flies on, and how it does into `out`; NULL: it does not, or is none of
 * those above. `any`: a load, too, that has not flown yet. */
static unsigned char *own_snap_adrift(uint64_t runtime, own_snap_adrift_rec *out, int any) {
    const unsigned char *const object = join_object(runtime), *up = NULL;
    uint32_t kind = 0, ship = 0;
    uint64_t in = 0;
    memset(out, 0, sizeof(*out));
    unsigned char *controller = object ? own_snap_drift(object, &kind, &ship) : NULL;
    if (controller && (ship == OWN_SNAP_DRIFT_LIVES || kind == X4_RVA_LINEAR_ACCELERATION_CONTROLLER_VTABLE)) {
        return NULL;
    }
    if (object && !controller) {
        controller = own_snap_adrift_rope(object);
        kind = OWN_SNAP_TOW_CONTROLLER;
        ship |= OWN_SNAP_DRIFT_ROPE;
        if (controller && !any && tow_old(controller)) {
            return NULL;
        }
    }
    if (!controller || !own_snap_drift_fields(controller, kind, ship, &out->drift) ||
        !join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) || !up || !join_read(up + OWN_SNAP_RUNTIME_OFFSET, &in, 8)) {
        return NULL;
    }
    for (unsigned line = 0; line < 4; line++) {
        if (!join_read(controller + OWN_SNAP_DRIFT_FROM + (size_t)16 * line, &out->place[(size_t)3 * line], 12)) {
            return NULL;
        }
    }
    out->drift.key = world_identity_portable(runtime);
    out->in = world_identity_portable(in);
    return out->drift.key && out->in ? controller : NULL;
}

/* 1: the thing with this runtime ID drifts, and `out` says how. 0: it does not. */
static int32_t own_snap_adrift_read(uint64_t runtime, own_snap_adrift_rec *out) {
    return own_snap_adrift(runtime, out, 0) != NULL;
}

/* The place `at` of a controller is that of `r`. */
static void own_snap_adrift_place(unsigned char *controller, const own_snap_adrift_rec *r) {
    for (unsigned line = 0; line < 4; line++) {
        const uintptr_t at = (uintptr_t)(controller + OWN_SNAP_DRIFT_FROM + (size_t)16 * line);
        (void)join_poke(at, &r->place[(size_t)3 * line], 12);
    }
}

/* The load on the rope `controller` was as `r` says some steps ago: as X4 has it now when nothing pulls it since. The next
 * step begins from there, with the rope. */
static void own_snap_adrift_flies_on(const unsigned char *controller, own_snap_adrift_rec *r) {
    _Alignas(16) unsigned char copy[TOW_BYTES];
    _Alignas(16) float pose[16], speed[8];
    const double now = own_snap_drive_now();
    memcpy(copy, controller, sizeof(copy));
    own_snap_adrift_place(copy, r);
    (void)own_snap_drift_write(copy, &r->drift);
    (void)tow_x4.pose(copy, pose, now, 1);
    (void)tow_x4.speed(copy, speed, now, 1, 0);
    for (unsigned line = 0; line < 4; line++) {
        memcpy(&r->place[(size_t)3 * line], &pose[(size_t)4 * line], 12);
    }
    memcpy(&r->drift.speed[0], &speed[0], 12);
    memcpy(&r->drift.speed[3], &speed[4], 12);
    r->drift.begun = now;
}

/* The thing `told` names drifts as it says from now on. 1: it did otherwise, 0: it did so already, -1: it is not here, hangs
 * in something else or is moved by something else, and nothing is written. */
static int32_t own_snap_adrift_set(const own_snap_adrift_rec *told) {
    const uint64_t runtime = told->drift.key ? own_snap_runtime(told->drift.key) : 0;
    own_snap_adrift_rec here, there = *told;
    unsigned char *const controller = runtime ? own_snap_adrift(runtime, &here, 1) : NULL;
    if (!controller || here.drift.kind != told->drift.kind || here.in != told->in) {
        return -1;
    }
    const int is_load = told->drift.kind == OWN_SNAP_TOW_CONTROLLER;
    if (is_load) {
        own_snap_adrift_flies_on(controller, &there);
    }
    if (!memcmp(&here, &there, sizeof(here))) {
        return 0;
    }
    own_snap_adrift_place(controller, &there);
    if (is_load) {
        (void)own_snap_drift_write(controller, &there.drift);
    } else {
        own_snap_drift_put(join_object(runtime), &there.drift);
    }
    return 1;
}
#endif
#endif
