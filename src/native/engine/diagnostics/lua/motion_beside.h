/* The step's motion part made beside the frame thread (X4MP_PIPE_CHECKS part 32, core/gate/owned_turns.h; the
 * lane's thread: rust/x4/src/ahead.rs). gate.motion_digest(tick, 1), behind the view points' latch (which drops
 * docks' animations), hands mdg_frame to the lane: from there to the call at the part's own place nothing writes
 * what the part reads (the world rests, the pilot slots are resolved). gate.motion_digest(tick) then waits for the
 * lane and takes its text, or makes the part itself when the lane has none of this step. Under 1 (compared) the
 * part is made at its place too and that one is used.
 * X4MP_V3_PROBE part 16: the frame thread does not stand and wait for one thread. The step's spaces are
 * pieces; two lanes, and the frame thread once it is at the part's place, take the next piece until none is
 * left, each into a walk of its own (mdg.walks). Who finishes the last piece makes the step's hash of all of
 * them, the same whoever walked what. A lane that has not begun by then has nothing left to do. */
static struct {
    uint64_t tick; /* the step on the lane, 0 none */
    int n;         /* the text's length, 0 a failure */
    int pieces;    /* the step is walked in pieces */
    volatile LONG next, left; /* the next piece, and those not finished */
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
#define MDG_LANE_TWO 2u /* 1 is the census's */
static void mdg_lane_job(void) {
    mdg_lane.n = mdg_frame(mdg_lane.tick, mdg_lane.text, sizeof(mdg_lane.text));
}
/* Take pieces until none is left, into walk `walk`. */
static void mdg_pieces_run(unsigned walk) {
    for (;;) {
        const LONG at = InterlockedIncrement(&mdg_lane.next) - 1;
        if (at < 0 || at >= (LONG)mdg.ntasks) {
            return;
        }
        mdg_task_run(&mdg.walks[walk], &mdg.tasks[at]);
        if (!InterlockedDecrement(&mdg_lane.left)) {
            mdg_lane.n = mdg_finish(mdg_lane.tick, mdg_lane.text, sizeof(mdg_lane.text));
        }
    }
}
static void mdg_piece_job(void) {
    mdg_pieces_run(0);
}
static void mdg_piece_job_two(void) {
    mdg_pieces_run(1);
}
static int mdg_pieces_on(void) {
    return x4_v3_probe(V3_PROBE_PIECES) == 2;
}
static int (*mdg_pieces_way)(void) = mdg_pieces_on;
/* The step's pieces, ready to be taken; 0: made by one thread (index 2 compares in one scratch array). */
static int mdg_pieces_make(uint64_t tick) {
    if (mdg_beside != 2 || mdg.index == 2 || !mdg_pieces_way() || !mdg_alloc_walk(&mdg.walks[1]) ||
        !mdg_alloc_walk(&mdg.walks[2])) {
        return 0;
    }
    mdg_tasks_make(tick);
    (void)InterlockedExchange(&mdg_lane.next, 0);
    (void)InterlockedExchange(&mdg_lane.left, (LONG)mdg.ntasks);
    return mdg.ntasks != 0;
}
static void mdg_lanes_join(void) {
    (void)x4_ahead_join(MDG_LANE);
    (void)x4_ahead_join(MDG_LANE_TWO);
}
/* 1: the lane has this step's part (its buffers exist: the first part is made at its own place). */
static int mdg_lane_start(uint64_t tick) {
    if (!mdg_beside || !mdg.armed || !mdg.walks[0].rows || !mdg.ring || !tick) {
        return 0;
    }
    mdg_lanes_join(); /* one a broken off step left */
    mdg_lane.tick = tick;
    mdg_lane.n = 0;
    mdg_lane.pieces = mdg_pieces_make(tick);
    if (!x4_ahead_start(MDG_LANE, mdg_lane.pieces ? mdg_piece_job : mdg_lane_job)) {
        mdg_lane.tick = 0;
        return 0;
    }
    if (mdg_lane.pieces) {
        (void)x4_ahead_start(MDG_LANE_TWO, mdg_piece_job_two); /* refused: the other two do it */
    }
    return 1;
}
/* The step's part: the lane's, or made here. */
static int mdg_lane_frame(uint64_t tick, char *out, size_t capacity) {
    const uint64_t held = mdg_lane.tick;
    if (!held) {
        return mdg_frame(tick, out, capacity);
    }
    if (mdg_lane.pieces && held == tick) {
        mdg_pieces_run(2);
        x4_v3_probe_count(V3_PROBE_PIECES, -1);
    }
    mdg_lanes_join();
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
