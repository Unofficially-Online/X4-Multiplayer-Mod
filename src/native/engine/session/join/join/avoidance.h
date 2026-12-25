/* Join part: the collision avoidance of the players' ships, forgotten at T. Included by session/join/join.h only. */

/* A player's ship near another one is steered away by X4's collision avoidance: at the end of its update (0xd95180)
 * a PlayerController works out four numbers from the ships around it (0xd96dc0: strafe, roll, yaw and pitch), and the
 * next step's update adds them to what the player steers (0xd8e5b0). No save holds them, nor the package's words of
 * the controller, so a ship close to another flew step T+1 with them in the session and without on the joiner.
 *
 * With native_gate_join_shape_hold every playing client sets them to 0 after step T, as X4 does when it sets a
 * ship's speed (0xd8a5d0), and the joiner in its admission: one step flown without the help, alike everywhere. The
 * time of the ship's last touch goes to -1, X4's own 'never': SETA asks for it (0x72ced0), and the joiner has none.
 * After join/pairs.h's rows, which show what was there. */
#define JOIN_AVOIDANCE 0x194d0u /* four floats */
#define JOIN_AVOIDANCE_BYTES 0x10u
#define JOIN_LAST_TOUCH 0x19320u /* double, game time */
static uint32_t join_avoidance_ships, join_avoidance_steered; /* the last call's */

static void join_avoidance_one(uint64_t tick, unsigned long long key, unsigned char *controller) {
    static const unsigned char none[JOIN_AVOIDANCE_BYTES] = {0};
    static const double never = -1.0;
    unsigned char was[JOIN_AVOIDANCE_BYTES];
    double touch;
    (void)tick;
    (void)key;
    if (!join_read(controller + JOIN_AVOIDANCE, was, sizeof(was)) ||
        !join_read(controller + JOIN_LAST_TOUCH, &touch, 8)) {
        return;
    }
    ++join_avoidance_ships;
    join_avoidance_steered += memcmp(was, none, sizeof(none)) != 0;
    memcpy(controller + JOIN_AVOIDANCE, none, sizeof(none));
    memcpy(controller + JOIN_LAST_TOUCH, &never, 8);
}
/* Crash note JOIN_AVOIDANCE: steered= the ships it was steering at T; the joiner's are the load's, 0. */
static void join_avoidance_forget(uint64_t tick) {
    char row[160];
    join_avoidance_ships = join_avoidance_steered = 0;
    if (!join_shape_hold_on) {
        return;
    }
    join_pilots_each(tick, join_avoidance_one);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_AVOIDANCE tick=%llu joiner=%d ships=%u steered=%u",
                           (unsigned long long)tick, join_shape_joiner, join_avoidance_ships,
                           join_avoidance_steered);
    join_moved_write(row, n, (int)sizeof(row));
}
