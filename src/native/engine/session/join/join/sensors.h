/* Join part: the hits of areas that hurt (an engine's exhaust, a blast) waiting at T, dropped by every client.
 * Included by session/join/join.h only. */

/* The physics step posts a U::SensorTriggeredEvent to an area's sensor for each object inside, due at once: the hits
 * of step T are dealt in step T+1. No save holds them and the sensor has no portable key, so a joiner lacked them and
 * the ships inside were apart at T+1 (health and shield). Every playing client drops those waiting after step T,
 * before the save, and the joiner any its load left, so each such ship misses the hits of one step on every client;
 * the physics step of T+1 posts the next. Dealing them early instead would post events the save does not hold either.
 * U::AreaDamageSensor deals the damage. A mine's trigger and a scrap processor's catch are the same event and are
 * dropped too: left on the session, the joiner would lack them. The processor's comes again each step; a sensor that
 * reports each object once (byte +0xc0) stays silent for that object, on every client alike.
 * Crash note JOIN_SENSORS: sources emptied, events in them; left must be 0. */
#define JOIN_SENSOR_EVENT 0x2b9e880u /* U::SensorTriggeredEvent's vtable */
#define JOIN_SENSOR_TYPE 0x1a2
#define JOIN_SENSOR_QUEUE 0x2f6a9c8u /* X4's schedule of sources with events: root, leftmost +0x18, count +0x20 */
#define JOIN_SENSOR_SOURCES 4096u
static uint32_t join_sensor_sources, join_sensor_events, join_sensor_left;
static void join_sensors_forget(uint64_t tick) {
    static unsigned char *found[JOIN_SENSOR_SOURCES];
    unsigned char *head = join_evq_head_test ? join_evq_head_test : X4P(JOIN_SENSOR_QUEUE), *node = NULL;
    const uintptr_t event = (uintptr_t)(X4P(JOIN_SENSOR_EVENT));
    uint64_t count = 0;
    if (!join_shape_hold_on) {
        return;
    }
    join_sensor_sources = join_sensor_events = join_sensor_left = 0;
    if (join_read(head + 0x20, &count, 8) && count) {
        (void)join_read(head + 0x18, &node, 8);
    }
    /* the sources first: X4's removal changes the schedule */
    for (uint64_t i = 0; i < count && node; i++, node = join_evq_next(node)) {
        unsigned char *source = NULL, *queue = NULL, *e = NULL;
        uint64_t n = 0;
        uint32_t hits = 0;
        if (!join_read(node + 0x28, &source, 8) || !source || !join_read(source + 0x20, &queue, 8) || !queue ||
            !join_read(queue + 0x28, &n, 8) || !join_read(queue + 0x20, &e, 8)) {
            continue;
        }
        for (uint64_t k = 0; k < n && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t vt = 0;
            hits += join_read(e + 0x28, &ev, 8) && ev && join_read(ev, &vt, 8) && vt == event;
        }
        if (!hits) {
            continue;
        }
        if (join_sensor_sources == JOIN_SENSOR_SOURCES) {
            join_sensor_left += hits;
            continue;
        }
        found[join_sensor_sources++] = source;
        join_sensor_events += hits;
    }
    for (uint32_t i = 0; i < join_sensor_sources; i++) {
        join_evqt_remove(found[i], JOIN_SENSOR_TYPE, -1.0);
    }
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SENSORS tick=%llu joiner=%d sources=%u events=%u left=%u\r\n",
                           (unsigned long long)tick, join_shape_joiner, join_sensor_sources, join_sensor_events,
                           join_sensor_left);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
