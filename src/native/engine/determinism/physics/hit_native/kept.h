/* Hit native, part: a shot that touched a player's ship is that hit's alone (X4MP_HIT_KEPT: 1 on, the default | 0 off).
 * A player's ship's hit counts when the owner's claim comes round, 5 to 9 steps later, and only if the shot still flies
 * (resolve.h). A shot near the end of its range ended meanwhile, or met what stands behind the ship: result
 * 'projectile', and the ship took nothing (docs/native/history/hit_native.md, 25 Dec).
 * Now the first blanked hit on a player's ship gives the shot an end of its own by X4's two calls, as its setup does
 * (0xd50f30): the timed ends waiting for it are taken back, a new one comes HITN_KEPT_TICKS later. Until then it meets
 * nothing: another hit is blanked too. When no claim comes (its owner saw it miss), it ends there and hits nothing.
 * The touch is the simulation's own ray, so every client gives the same shot the same end in the same step, and nothing
 * more is told. The claim of a shot that only its owner sees touch is as before.
 * Not for a ship's own shots on itself, nor before the first step, nor with X4MP_HIT_THROUGH=2: there a shot still meets
 * what is behind the ship, and with a later end it would meet more than X4's.
 * Part of the simulation: every client of a session needs the same value (launcher/hostswitches.py). */

#define HITN_KEPT_LAG 24u /* the longest way of a message a session takes, in steps (ADAPT_KMAX_MAX) */
/* A claim's whole wait, its way, and the steps around them (resolve.h). One number for every line: the way as it is now
 * may be another in a later step. */
#define HITN_KEPT_TICKS (HIT_WINDOW + 3u + HITN_KEPT_LAG)
#define HITN_KEPT_REASON 0xeu             /* X4's own for a shot whose range is flown */

static int hitn_kept_on; /* read when the hits are armed */
static uint64_t hitn_kept, hitn_kept_left_out;

static void hitn_kept_read(void) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_HIT_KEPT", value, sizeof(value));
    hitn_kept_on = !(got == 1 && value[0] == '0');
}
_Static_assert(HITN_NAMES_STEPS > HITN_KEPT_TICKS, "a touch is in its list as long as its hit can count");
/* A hit on slot's ship was blanked (UI thread, inside UpdateFlight); result still says where. */
static void hitn_kept_touch(hitn_projectile *e, unsigned char *bullet, const unsigned char *result, unsigned slot,
                            uint64_t tick) {
    if (!hitn_kept_on || !tick || hitn_through_mode == 2 || (e->flags & HITN_TOUCHED) || slot == e->shooter_slot) {
        return;
    }
    e->flags |= HITN_TOUCHED;
    ++hitn_kept;
    hitn_names_touch(e->key, slot, result, tick);
    ((hitn_cancel_fn)(X4P(HITN_CANCEL)))(bullet, 0xeb);
    ((hitn_kill_fn)(X4P(HITN_KILL)))(bullet, HITN_KEPT_REASON, NULL, hitn_now() + HITN_KEPT_TICKS * gate_step_dt());
}
static int hitn_kept_alone(const hitn_projectile *e) {
    return (e->flags & HITN_TOUCHED) != 0;
}
