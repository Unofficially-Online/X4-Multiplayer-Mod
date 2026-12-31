#ifndef OWN_SNAP_RESTS_OF_H
#define OWN_SNAP_RESTS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What is being picked up while its sector goes to another owner ----
 * A miner picks up a loose rock in two parts of its script. In the first X4 takes the rock's body away and gives it a
 * controller of its own, which stops it in two seconds, glides it beside the ship in two more and keeps it there
 * (x4/join/picked_up.h); in the second the ship takes it in (READING, 0x7d3730, 0x7d32a0). In an owned sector the scripts run at
 * the owner alone, and before it is handed over they end on every PC and begin anew when it is everybody's. So nobody came for
 * a rock whose first part was done: at the owner it glided along with the ship, without a body, and on the other PCs it lay
 * where it had been. What the owner told of its place was refused there, for another thing moves it ('pose_shape').
 * MEASURED: near26-stay at 929 and both test-meets (kits 0525 and 0530) at 908, begun on the owner's PC alone; in 1,293 and 1,343
 * the miner flew otherwise on one PC and the game was out of step. Where it was over before the hand-over all was well.
 * So the picking-up ends with the script that began it. The owner lets each such thing hold still where it is just now, by
 * X4's own functions, and gives it a body again when X4 would have it have one, before the last turn is read. That turn tells it
 * as a thing that holds still, and it does so on the other PCs, too, whatever moved it there. The miner's script comes for it
 * once more.
 * X4 asks for a body when the nearness changes, which at an opening it does on the other PCs alone: they make theirs then.
 * Not covered: a thing its ship has taken hold of already; one that drifts at its owner and holds still here; that X4 lets the
 * ship and the thing touch each other for as long as the ship is there.
 * Included by glides_of.h. */

/* X4's functions of a thing: whether it can have a body, whether it is to have one so near to a player, and it gets one. X4 asks
 * and calls them so when that nearness changes (0x51aa10). */
typedef unsigned char (*own_snap_rest_can_fn)(void *);
typedef unsigned char (*own_snap_rest_is_to_fn)(void *, uint32_t);
typedef void (*own_snap_rest_gets_fn)(void *);
#define OWN_SNAP_REST_CAN (0x1b50u / 8u)
#define OWN_SNAP_REST_IS_TO (0x1b60u / 8u)
#define OWN_SNAP_REST_GETS (0x1c40u / 8u)

/* Where `thing` is now in its `zone`, into the 16 numbers `place`. */
static void own_snap_rest_where_x4(unsigned char *thing, unsigned char *zone, float *place) {
    ((own_snap_transform_fn)(void *)X4P(OWN_SNAP_TRANSFORM))(thing, place, zone, 0);
}
/* `thing` with the key `key` gets a body, when it has none and X4 would have it have one; 1: it got one. */
static int own_snap_rest_body_x4(unsigned char *thing, uint64_t key) {
    unsigned char *const tls = own_snap_tls(), *body = NULL;
    void **vtable = NULL;
    uint32_t level = 0;
    if (!tls || !join_read(thing, &vtable, 8) || !join_read(thing + JOIN_ATTENTION, &level, 4) ||
        !join_read(thing + JOIN_BODY_RECORD, &body, 8) || body ||
        !((own_snap_rest_can_fn)vtable[OWN_SNAP_REST_CAN])(thing) ||
        !((own_snap_rest_is_to_fn)vtable[OWN_SNAP_REST_IS_TO])(thing, level)) {
        return 0;
    }
    const uint64_t before = own_snap_dock_word(tls, key, 7);
    ((own_snap_rest_gets_fn)vtable[OWN_SNAP_REST_GETS])(thing);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
    return 1;
}
/* As a test replaces them. */
static void (*own_snap_rest_where)(unsigned char *, unsigned char *, float *) = own_snap_rest_where_x4;
static int (*own_snap_rest_body)(unsigned char *, uint64_t) = own_snap_rest_body_x4;

/* The zone `thing` hangs in; NULL: it hangs in something else. */
static unsigned char *own_snap_rest_zone(const unsigned char *thing) {
    unsigned char *up = NULL;
    return join_read(thing + OWN_SNAP_PARENT_OFFSET, &up, 8) && up && own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) ? up : NULL;
}

/* The scripts of a sector of this PC's own have ended on every PC, and its last turn is not read yet: what is being picked up
 * among its objects `runtimes` (`count`) holds still from now on. How many there were. */
static uint32_t own_snap_rests(const uint64_t *runtimes, size_t count) {
    uint32_t rest = 0;
    for (size_t i = 0; own_snap_zones_on && i < count; i++) {
        _Alignas(16) float place[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        unsigned char *const thing = join_object(runtimes[i]);
        if (!thing || own_snap_moved_by(thing) != X4_RVA_STOP_AND_ALIGN_CONTROLLER_VTABLE) {
            continue;
        }
        const uint64_t key = world_identity_portable(runtimes[i]);
        unsigned char *const zone = own_snap_rest_zone(thing);
        int is_off = 0;
        if (key && zone) {
            own_snap_rest_where(thing, zone, place);
            is_off = own_snap_glide_make(thing, key, X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE, place);
        }
        own_snap_glide_did(is_off ? OWN_SNAP_REST_OFF : OWN_SNAP_REST_NOT);
        if (is_off && own_snap_rest_body(thing, key)) {
            own_snap_glide_did(OWN_SNAP_REST_BODY);
        }
        rest++;
    }
    return rest;
}

/* `thing`, no ship, holds still at its owner, at `place`, as `p` says: here, too, when it drifts or is being picked up. NULL: it
 * is not here. */
static void own_snap_rest_put(unsigned char *thing, const join_pose_rec *p, const float *place) {
    const uint32_t here = thing ? own_snap_moved_by(thing) : 0;
    if (p->kind != X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE ||
        (here != X4_RVA_STOP_AND_ALIGN_CONTROLLER_VTABLE && !own_snap_drift_kind(here)) ||
        own_snap_drive_class(thing, OWN_SNAP_SHIP_CLASS)) {
        return;
    }
    const int is_still = own_snap_rest_zone(thing) && own_snap_glide_make(thing, p->portable, p->kind, place);
    own_snap_glide_did(is_still ? OWN_SNAP_REST_STILL : OWN_SNAP_REST_NOT);
}
#endif
#endif
