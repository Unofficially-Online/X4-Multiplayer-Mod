/* Pilot fire, shared C part (C in both builds: at its place in pilot_fire.h, at the top of the Rust build's
 * rust.h): the frame's game time reader, pilot_native's pnat_time_tls (kept C there); tests replace it, and
 * pilot_aim and pilot_aim_present call it. The Rust module calls it through an import. */

static int (*pfire_now)(double *) = pnat_time_tls; /* the frame's game time, as the FFI readers pass it */

/* The player of slot `slot` has left the controls of the ship it flew last: on foot, wherever that is, or at
 * another post. The main guns are its captain's then, as in X4: a lease takes them back between two shots, and
 * a miner's captain asks once for its rock. Player 1 getting up from another post is at no controls in that
 * step either: LEAVING without a PlayerController (from the pilot's seat X4 takes it a step later). Docked in
 * the pilot's seat counts as at the controls. The same on every client at a step. */
static int pfire_left_controls(unsigned slot) {
    return slot != 1 ? pslot_off_helm(slot)
                     : pfoot_stands() || pfoot_state == PFOOT_POST ||
                               (pfoot_state == PFOOT_LEAVING && !pnat_controller);
}
/* The launcher's missile flies straight (a dumbfire): X4's own answer, U::MissileLauncher slot 995, which reads the
 * missile's macro and nothing else. X4 launches such a missile with nothing of this PC in it. The launch of a guided one
 * (slot 998) from a player's ship reads the lock and the crosshair of the PC it runs on, so a guided missile leaves only
 * with a target. A launcher without a missile: 0. */
static int (*pfire_unguided_override)(const unsigned char *); /* tests */
static int pfire_unguided(unsigned char *launcher) {
    unsigned char *vtable = NULL;
    void *entry = NULL;
    uint64_t missile = 0;
    if (pfire_unguided_override) {
        return pfire_unguided_override(launcher);
    }
    return read_local(launcher, &vtable, 8) && vtable && read_local(launcher + PFIRE_AMMO, &missile, 8) &&
           missile && read_local(vtable + PFIRE_UNGUIDED_SLOT, &entry, 8) && entry &&
           ((unsigned char (*)(void *))entry)(launcher) != 0;
}
