/* Join part: the times until which an effect does not come again, over for every client at T.
 * Included by session/join/join.h only. */

/* X4 lets some effects come once in a while only. An effect's definition can say for how long none more comes on the
 * same object ('timeout'; in the game's data the flashes of shields, 2.9 s): the effect manager keeps the game time
 * until then, by definition and by the object's runtime ID (SpawnEffect 0xd73e00). And the ship X4's own player is in
 * shows its effect of high speed again from a time on that stands in the ship (U::Object::Move 0x6ccf90). No save holds
 * either: a ship hit in step T+1 flashed at a joiner and not in the session, which made one object more there, and
 * every object after it had another number.
 *
 * With native_gate_join_shape_hold every playing client ends these times after step T, and the joiner in its admission:
 * 0.0 is X4's own 'none waits' in the manager (0xd73fb8), -1.0 in the ship. The price of a join: such an effect may
 * come once more within its time, on all alike. Not here: a region that does damage has a time of its own for the
 * flashes in the cockpit (+0x1120, 0xee1a50).
 * Crash note JOIN_EFFECTS: definitions with times, the times, those that still ran; ship=1 the ship had one; left= times
 * that could not be read, must be 0. */
#define JOIN_EFFECTS_MANAGER 0x6cf1990u /* X4's effect manager (a pointer), made anew with every universe */
#define JOIN_EFFECTS_KINDS 0x10u /* in it, a map: the definition, then at +0x30 of its node the map of its times */
#define JOIN_EFFECTS_OF_KIND 0x30u
#define JOIN_EFFECTS_FIRST 0x20u /* a map's first node */
#define JOIN_EFFECTS_COUNT 0x28u /* and how many it has */
#define JOIN_EFFECTS_UNTIL 0x28u /* a node of the times: after the runtime ID the time, a double */
#define JOIN_EFFECTS_MAX 65536u  /* the most nodes one walk takes */
#define JOIN_EFFECTS_SPEED 0x3c0u /* U::Object: when its effect of high speed comes again, a double */
#define JOIN_EFFECTS_OBJECT 0x49  /* X4's component class 'object': a ship, a station */
static uint32_t join_effects_kinds, join_effects_times, join_effects_running, join_effects_ship, join_effects_left;

/* The first node of a map and how many follow; what is beyond our bound counts as left. */
static unsigned char *join_effects_first(const unsigned char *map, uint64_t *count) {
    unsigned char *node = NULL;
    *count = 0;
    if (!join_read(map + JOIN_EFFECTS_COUNT, count, 8) || !*count || !join_read(map + JOIN_EFFECTS_FIRST, &node, 8)) {
        *count = 0;
        return NULL;
    }
    if (*count > JOIN_EFFECTS_MAX) {
        ++join_effects_left;
        *count = JOIN_EFFECTS_MAX;
    }
    return node;
}
/* Every time the manager keeps is over. `now`: which of them still ran, for the row. */
static void join_effects_manager(unsigned char *manager, double now) {
    static const double over = 0.0;
    uint64_t kinds, times;
    unsigned char *kind = join_effects_first(manager + JOIN_EFFECTS_KINDS, &kinds);
    for (uint64_t k = 0; k < kinds && kind; k++, kind = join_evq_next(kind)) {
        unsigned char *node = join_effects_first(kind + JOIN_EFFECTS_OF_KIND, &times);
        ++join_effects_kinds;
        for (uint64_t i = 0; i < times; i++, node = join_evq_next(node)) {
            double until;
            if (!node || !join_read(node + JOIN_EFFECTS_UNTIL, &until, 8)) {
                ++join_effects_left;
                break;
            }
            ++join_effects_times;
            join_effects_running += until > now;
            memcpy(node + JOIN_EFFECTS_UNTIL, &over, 8);
        }
    }
}
/* The ship (or station) X4's own player is in. */
static void join_effects_object(unsigned char *object) {
    static const double over = -1.0;
    double next;
    if (object && join_read(object + JOIN_EFFECTS_SPEED, &next, 8)) {
        join_effects_ship = next > 0.0;
        memcpy(object + JOIN_EFFECTS_SPEED, &over, 8);
    }
}
static void join_effects_forget(uint64_t tick) {
    unsigned char *manager = NULL, *universe = NULL, *player = NULL;
    char row[200];
    join_effects_kinds = join_effects_times = join_effects_running = join_effects_ship = join_effects_left = 0;
    if (!join_shape_hold_on) {
        return;
    }
    if (join_read(X4P(JOIN_EFFECTS_MANAGER), &manager, 8) && manager) {
        join_effects_manager(manager, stats.game);
    }
    if (join_read(X4P(VPL_UNIVERSE), &universe, 8) && universe && join_read(universe + VPS_SINGLETON, &player, 8) &&
        player && x4_component_read_parent_at(player, &player, 8) && player) {
        const uint64_t object = pfbody_up_id(player, JOIN_EFFECTS_OBJECT);
        join_effects_object(object ? join_object(object) : NULL);
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_EFFECTS tick=%llu joiner=%d kinds=%u times=%u running=%u ship=%u"
                           " left=%u",
                           (unsigned long long)tick, join_shape_joiner, join_effects_kinds, join_effects_times,
                           join_effects_running, join_effects_ship, join_effects_left);
    join_moved_write(row, n, (int)sizeof(row));
}
