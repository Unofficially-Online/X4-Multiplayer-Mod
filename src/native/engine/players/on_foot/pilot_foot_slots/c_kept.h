/* Pilot foot slots, part kept in C while the module is Rust (rust.h includes it): the two entry points that
 * take a pslot_slot (their Rust bodies take the slot's player), and the two neighbours' functions the Rust
 * pins call by import (pins_verify.rs; the C module's pins: pins.h, chair_pins.h, pins_check.h,
 * chair_pins_check.h). */

static int rc_read_original(unsigned rva, unsigned char *copy,
                            unsigned size); /* determinism/attention/region_camera.h: its patches as X4's */
static int fpcb_pin_hash(const unsigned char *base, unsigned rva, unsigned size,
                         const char *sha); /* players/camera/fpc_base.h: its hooked function as X4 has it */

/* The seat's connection and record of slot s's control position (pilot_eye asks too). */
static unsigned char *pfslot_seat_lookup(pslot_slot *s, pfslot_pair out) {
    return pfslot_seat_lookup_player(s->player, out);
}
/* owner.h's is C only, as that whole part is: who sits at a post stays there (pilot_death/wreck.rs). */
__attribute__((unused)) static int pfslot_lost_rise(unsigned k) {
    (void)k;
    return 1;
}
/* The stand-up's base pose from slot s's own seat (tests call it). */
__attribute__((unused)) static void pfslot_seed(pslot_slot *s, unsigned char *fpc) {
    pfslot_seed_player(s->player, pslot_at(s), fpc);
}
