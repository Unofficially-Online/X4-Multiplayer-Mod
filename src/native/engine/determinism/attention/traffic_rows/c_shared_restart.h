/* Traffic rows, part: restart counters and test callbacks. */

static volatile LONG64 tp_rebuild_tick, tp_rebuilt, tp_rebuild_networks;
/* The same tick puts every object's camera step back to its first (-1.0), so the steps fall on the same
 * ticks. */
#define TP_CAMERA_STEP 0x248u
/* The session's active traffic objects for a joiner's restart: every client notes, per network, its zone's
 * portable key, the object count and which are on; the saver's notes travel in the join package, and the
 * joiner switches on (X4's switch-on, retried while its waypoint caches fill) and marks what the session had
 * on. Status active=notes:rx:switched:extra:mismatch:built:unbuilt:tries:wait_ms. */
/* X4's switch-off of a whole network (Zone::Move 0x834cc7, MassTrafficUpdateTask) */
#define TP_NETWORK_OFF 0x82f110u
static tp_network_off_fn tp_network_off_native; /* tests only */
static volatile LONG64 tp_quiet_checks, tp_quiet_offs;
/* The zone's sector has had an owner until some steps ago, and its traffic is off now (perf/sector_owner/craft.rs). */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_craft_quiet(const void *zone);
/* The traffic pass goes on with the zone: it draws from a word of its own (perf/sector_owner/pictures.rs). */
extern void x4sown_pictures_begins(const void *zone);
#else
static int32_t x4sown_craft_quiet(const void *zone) {
    (void)zone;
    return 0;
}
static void x4sown_pictures_begins(const void *zone) {
    (void)zone;
}
#endif
/* Behind the pass's question X4 takes away the traffic that is over: who is in it hears it first
 * (rust determinism/attention/traffic_tells). goes_off: no player is near, X4 switches the zone's traffic off. */
#ifdef X4_RUST_BRIDGE
extern void x4tells_look(const void *zone, int32_t goes_off);
#else
static void x4tells_look(const void *zone, int32_t goes_off) {
    (void)zone;
    (void)goes_off;
}
#endif
#define TP_SWITCH_ON 0x8aacb0u
static tp_switch_on_fn tp_switch_on_native; /* tests only */
/* One try: the octrees are there at the restart (determinism/navigation/nav_octree.h noct_join_native). */
static unsigned tp_switch_wait_ms = 0u;
static volatile LONG64 tp_active_built, tp_active_unbuilt, tp_active_tries, tp_active_wait_ms;
