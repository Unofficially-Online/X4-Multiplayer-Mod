/* View scenes, part: the super highways' own scenes, asked of perf/sector_owner/rides.rs, which has the rule and is in the
 * library whichever half of this module is. Only while the PCs share the sectors out (the rule 'near'); else every answer
 * is "X4's own". */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_rides_make(uint32_t many, void *(*scene_new)(void), void *volatile *out);
extern void x4sown_rides_latch(void *const *points, uint32_t count, int32_t joins, void (*anchor)(void *, void *));
extern int32_t x4sown_ride_answer(void *highway, void *(*own)(void *), void **out);
extern void *x4sown_ride_scene(void *highway);
extern int32_t x4sown_ride_idle(uint32_t at);
extern void *x4sown_ride_place(void *zone);
#else
/* tests: the one highway that is flown on, its scene, and what was asked */
static struct {
    void *highway, *scene, *point;
    unsigned makes, latches, joins, points;
} test_vsc_ride;
static int32_t x4sown_rides_make(uint32_t many, void *(*scene_new)(void), void *volatile *out) {
    (void)many;
    ++test_vsc_ride.makes;
    if (test_vsc_ride.highway) {
        test_vsc_ride.scene = out[0] = scene_new();
        return test_vsc_ride.scene != NULL;
    }
    return 1;
}
static void x4sown_rides_latch(void *const *points, uint32_t count, int32_t joins, void (*anchor)(void *, void *)) {
    ++test_vsc_ride.latches;
    test_vsc_ride.joins += joins != 0;
    test_vsc_ride.points = 0;
    for (uint32_t i = 0; i < count; i++) {
        test_vsc_ride.points += points[i] != NULL;
    }
    if (test_vsc_ride.scene && test_vsc_ride.point) {
        anchor(test_vsc_ride.scene, test_vsc_ride.point);
    }
}
static int32_t x4sown_ride_answer(void *highway, void *(*own)(void *), void **out) {
    (void)own;
    *out = test_vsc_ride.scene;
    return highway && highway == test_vsc_ride.highway;
}
static void *x4sown_ride_scene(void *highway) {
    return highway && highway == test_vsc_ride.highway ? test_vsc_ride.scene : NULL;
}
static int32_t x4sown_ride_idle(uint32_t at) {
    return at || !test_vsc_ride.scene;
}
static void *x4sown_ride_place(void *zone) {
    return zone && zone == test_vsc_ride.highway ? zone : NULL;
}
#endif
