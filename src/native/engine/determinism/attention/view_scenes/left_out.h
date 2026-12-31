/* View scenes, part: who holds a scene. The latched view points, and behind them the players whose view this PC leaves out,
 * asked of perf/sector_owner/left_out.rs. There are such only while the PCs share the sectors out (the rule 'near'). */
#ifdef X4_RUST_BRIDGE
extern void *x4sown_left_out_view(uint32_t at);
extern void x4sown_scene_held(uint32_t at, void *point, void *scene, int32_t is_out);
extern int32_t x4sown_scene_rests(int32_t is_empty);
extern int32_t x4sown_scene_home_rests(void *sector, int32_t is_empty);
extern int32_t x4sown_scene_may_take(int32_t is_empty);
extern void x4sown_scene_taken_full(void);
extern void x4sown_scenes_resting(uint32_t many);
#else
/* tests: who is left out, and what the last latch told of them */
static struct {
    void *points[2], *scenes[2];
    unsigned told;
    int rests; /* the PCs share the sectors out and something stands in every scene */
    int homes; /* and another PC works out every sector */
    int picks; /* they do: only an empty scene is taken while another can be had */
    unsigned full;
    uint32_t resting; /* scenes with something in them and nobody, as the last latch told */
} test_vsc_out;
static int32_t x4sown_scene_rests(int32_t is_empty) {
    (void)is_empty;
    return test_vsc_out.rests;
}
static int32_t x4sown_scene_home_rests(void *sector, int32_t is_empty) {
    (void)sector;
    (void)is_empty;
    return test_vsc_out.homes;
}
static int32_t x4sown_scene_may_take(int32_t is_empty) {
    return !test_vsc_out.picks || is_empty;
}
static void x4sown_scene_taken_full(void) {
    ++test_vsc_out.full;
}
static void x4sown_scenes_resting(uint32_t many) {
    test_vsc_out.resting = many;
}
static void *x4sown_left_out_view(uint32_t at) {
    return at < 2 ? test_vsc_out.points[at] : NULL;
}
static void x4sown_scene_held(uint32_t at, void *point, void *scene, int32_t is_out) {
    (void)at;
    for (unsigned i = 0; is_out && i < 2; i++) {
        if (point == test_vsc_out.points[i]) {
            test_vsc_out.scenes[i] = scene;
            ++test_vsc_out.told;
        }
    }
}
#endif

/* Whoever holds a scene, view point 1 first: the object and its runtime ID, and how many there are. A player whose view is
 * left out is in their sector all the same: what they walk in keeps its level (11, X4's "in a room") and its bodies, so the
 * sector must keep the scene these are in. None without a view point: the first one here is always view point 1. */
static unsigned vsc_holders(void **points, uint64_t *ids) {
    unsigned n = 0;
    for (; n < view_count && n < VIEW_MAX; n++) {
        points[n] = x4_component_pointer(view_points[n]);
        ids[n] = view_ids[n];
    }
    for (unsigned at = 0; n && n < VIEW_MAX; n++, at++) {
        points[n] = x4sown_left_out_view(at);
        if (!points[n] || !read_local((unsigned char *)points[n] + 8, &ids[n], 8)) {
            break;
        }
    }
    return n;
}
