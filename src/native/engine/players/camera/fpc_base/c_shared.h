/* FPC base, part: the seat's own target (the tests put theirs in): C-owned while the rest is in Rust,
 * because its type is pilot_slots' record. Included by the umbrella at this spot. */
static void *(*fpcb_target_of)(const pslot_slot *s) =
        peye_seat_target; /* the seat's own target (players/camera/pilot_eye.h); tests: theirs */

/* Canonical player's occupied ship and seat target for canonical (parent, position), safe even inside a
 * presentation scope where p1's parent and position hold slot k's. Callers guard against faults. */
static void *fpcb_p1_lookup_x4(unsigned char *parent, int position, void **ship_out) {
    if (ship_out) {
        *ship_out = NULL;
    }
    if (!pfslot_armed || !parent) {
        return NULL;
    }
    pfslot_pair out = {NULL, NULL};
    void *ship = NULL;
    (void)pfslot_seat_lookup_at(parent, position, out, &ship);
    if (ship_out) {
        *ship_out = ship;
    }
    return out[0] && out[1] ? out[0] : NULL;
}
static void *(*fpcb_p1_lookup_of)(unsigned char *parent, int position, void **ship_out) =
        fpcb_p1_lookup_x4; /* tests: theirs */
