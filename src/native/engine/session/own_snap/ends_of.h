#ifndef OWN_SNAP_ENDS_OF_H
#define OWN_SNAP_ENDS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What the end of its people's scripts does to a ship that was just told ----
 * A ship that crosses, or stays in a sector that stands still, is put on every PC as its owner has it, and then the scripts of
 * its people end (perf/sector_owner/leave.rs). X4's scripts clean up when they end: what they tell the ship's autopilot is
 * struck there (perf/sector_owner/hushed.rs), but some of it X4 does at once. The end of a flight stops the ship's boost, and
 * the end of a wait sets its weapons back. The scripts are at work at the owner and stand still on the other PCs, so it
 * happens on one of them alone, behind the state all were told; and X4 works out from the engines what the ship can fly and
 * how far it takes to stop. MEASURED (kit 0511): of the ships that crossed with a boost on, a80a5 in docks11-lift, step 6,049,
 * and 83601 in near11-calloff, step 3,083, had none any more on one PC, and flew apart from there.
 * So what the engines, the weapons and the ship itself do is read before the scripts end, and what is otherwise behind
 * that goes back. In X4 alone a ship that changes its sector boosts on, too.
 * Included by own_snap.h, behind drives_of.h. */
#define OWN_SNAP_ENDS_MAX 65536u /* objects under one ship, as in `under` */

/* What they did, by runtime ID, until the scripts have ended. */
static struct {
    own_snap_drive_rec *is;
    uint32_t n;
} own_snap_ends;

/* The objects of the ship `runtime` are noted; 0, -1: they could not be. */
static int64_t own_snap_ends_note(uint64_t runtime) {
    free(own_snap_ends.is);
    memset(&own_snap_ends, 0, sizeof(own_snap_ends));
    uint64_t *const under = malloc(OWN_SNAP_ENDS_MAX * sizeof(*under));
    const int64_t all = under ? own_snap_ship_under(runtime, under, OWN_SNAP_ENDS_MAX) : -1;
    if (all >= 0 && all <= (int64_t)OWN_SNAP_ENDS_MAX) {
        own_snap_ends.is = malloc(((size_t)all + 1u) * sizeof(*own_snap_ends.is));
    }
    for (int64_t i = 0; own_snap_ends.is && i < all; i++) {
        const int kind = own_snap_drive_of(under[i], join_object(under[i]), &own_snap_ends.is[own_snap_ends.n]);
        own_snap_ends.n += (kind & (OWN_SNAP_DRIVES | OWN_SNAP_GUNS | OWN_SNAP_SHIPS)) != 0;
    }
    free(under);
    return own_snap_ends.is ? 0 : -1;
}
/* Those that do something else by now do again what was noted: how many engines, and from bit 32 on how many weapons and
 * ships; -1: something that is to wait for one of them could not be made. */
static int64_t own_snap_ends_undo(void) {
    int64_t engines = 0, others = 0;
    const uint32_t lost = own_snap_dr.lost;
    for (uint32_t i = 0; i < own_snap_ends.n; i++) {
        const own_snap_drive_rec *const was = &own_snap_ends.is[i];
        own_snap_drive_rec is;
        unsigned char *const object = join_object(was->key);
        const int kind = own_snap_drive_of(was->key, object, &is);
        if (!kind || !memcmp(&is, was, sizeof(is))) {
            continue;
        }
        if (kind == OWN_SNAP_DRIVES) {
            own_snap_engine_put(object, was);
            engines++;
        } else if (kind == OWN_SNAP_GUNS) {
            own_snap_gun_put(object, was);
            others++;
        } else if (kind == OWN_SNAP_SHIPS) {
            own_snap_ship_waits(object, was, 0);
            (void)own_snap_stores_put(object, was);
            others++;
        }
    }
    own_snap_ends.n = 0;
    return own_snap_dr.lost == lost ? engines | others << 32 : -1;
}
/* The door: the scripts of the people of the ship `runtime` are about to end, or (`over`) have ended. */
static int64_t own_snap_ship_ends(uint64_t runtime, int32_t over) {
    return over ? own_snap_ends_undo() : own_snap_ends_note(runtime);
}
#endif
#endif
