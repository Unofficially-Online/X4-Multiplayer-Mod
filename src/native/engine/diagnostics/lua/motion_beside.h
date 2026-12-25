/* The step's motion part made beside the frame thread (X4MP_PIPE_CHECKS part 32, core/gate/owned_turns.h; the
 * lane's thread: rust/x4/src/ahead.rs). gate.motion_digest(tick, 1), behind the view points' latch (which drops
 * docks' animations), hands mdg_frame to the lane: from there to the call at the part's own place nothing writes
 * what the part reads (the world rests, the pilot slots are resolved). gate.motion_digest(tick) then waits for the
 * lane and takes its text, or makes the part itself when the lane has none of this step. Under 1 (compared) the
 * part is made at its place too and that one is used. */
static struct {
    uint64_t tick; /* the step on the lane, 0 none */
    int n;         /* the text's length, 0 a failure */
    char text[96];
} mdg_lane;
#ifdef X4_RUST_BRIDGE
int x4_ahead_start(uint32_t lane, void (*job)(void));
int x4_ahead_join(uint32_t lane);
void x4_ahead_differs(uint32_t lane);
#else
#define x4_ahead_start(lane, job) ((job)(), 1)
#define x4_ahead_join(lane) 1
#define x4_ahead_differs(lane) ((void)0)
#endif
#define MDG_LANE 0u
static void mdg_lane_job(void) {
    mdg_lane.n = mdg_frame(mdg_lane.tick, mdg_lane.text, sizeof(mdg_lane.text));
}
/* 1: the lane has this step's part (its buffers exist: the first part is made at its own place). */
static int mdg_lane_start(uint64_t tick) {
    if (!mdg_beside || !mdg.armed || !mdg.rows || !mdg.ring || !tick) {
        return 0;
    }
    (void)x4_ahead_join(MDG_LANE); /* one a broken off step left */
    mdg_lane.tick = tick;
    mdg_lane.n = 0;
    if (!x4_ahead_start(MDG_LANE, mdg_lane_job)) {
        mdg_lane.tick = 0;
        return 0;
    }
    return 1;
}
/* The step's part: the lane's, or made here. */
static int mdg_lane_frame(uint64_t tick, char *out, size_t capacity) {
    const uint64_t held = mdg_lane.tick;
    if (!held) {
        return mdg_frame(tick, out, capacity);
    }
    (void)x4_ahead_join(MDG_LANE);
    mdg_lane.tick = 0;
    const int n = mdg_lane.n;
    if (held == tick && mdg_beside == 2 && n > 0 && (size_t)n < capacity) {
        memcpy(out, mdg_lane.text, (size_t)n + 1u);
        return n;
    }
    const int here = mdg_frame(tick, out, capacity);
    if (held == tick && (here != n || memcmp(out, mdg_lane.text, (size_t)(n > 0 ? n : 0)))) {
        x4_ahead_differs(MDG_LANE);
    }
    return here;
}
