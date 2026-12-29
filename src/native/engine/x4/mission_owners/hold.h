/* Mission owners, part: behind a load a part waits until its player sits (the Rust twin: hold_apply.rs). */

/* X4 wakes every waiting cue while it loads, a millisecond after now at the earliest. Players 2..N sit about forty
 * steps later, and a frame of theirs before that runs as nobody's (mpp_refused), which is player 1's: a story's 'is the
 * player there' asked player 1, a reward due just then was player 1's. So in these steps the scheduler's due check or
 * delayed action of a cue whose player does not sit yet goes back for the next step, through X4's own Schedule and with
 * X4's own millisecond; the entries keep their order. In the first step every cue waits: the save's owners are claimed
 * at its end (the probe's M.give_back). Set by the probe for a continued world only, with its last step
 * (gate.mpp_sched); a slot without a player by then runs as before. The same on every PC. */
#define MPP_HOLD_TIME_BEFORE_RNG 0x18u /* the game time's place before the thread's RNG word */
typedef void (*mpp_schedule_fn)(void *scheduler, double time, unsigned kind, void *cue);
static struct {
    unsigned until; /* the hold's last step, 0 none; the frame thread */
    volatile LONG64 held, first; /* entries put back: their player did not sit; in the first step */
} mpp_hold;
#define mpp_hold_until mpp_hold.until
#define mpp_held mpp_hold.held
#define mpp_held_first mpp_hold.first

/* 1: this cue's due entry waits for the next step. */
static int mpp_hold_due(const unsigned char *cue) {
    if (!mpp_hold_until || !mpp_armed) {
        return 0;
    }
    if (stats.issued > mpp_hold_until) {
        mpp_hold_until = 0;
        return 0;
    }
    if (stats.issued <= MPP_HOLD_FIRST) {
        InterlockedIncrement64(&mpp_held_first);
        return 1;
    }
    const unsigned k = mpp_slot_of(cue);
    if (k < 2 || k > PILOT_SLOTS || (pslots[k].player && pslots[k].length)) {
        return 0;
    }
    InterlockedIncrement64(&mpp_held);
    return 1;
}
/* A due entry of the scheduler (kind 1 the timed check, 2 the delayed actions): 1 when it was put back. X4 has
 * taken it off the heap and out of the cue's count; Schedule puts both back. 0 without the step's time: an entry in the
 * past would be due again in the same step, for ever. */
static int mpp_hold_back(unsigned kind, const unsigned char *cue) {
    const unsigned char *rng = NULL;
    void *scheduler = NULL;
    double now = 0;
    if (!mpp_hold_due(cue)) {
        return 0;
    }
    rng = (const unsigned char *)interrupt_rng();
    if (rng) {
        memcpy(&now, rng - MPP_HOLD_TIME_BEFORE_RNG, 8);
    }
    if (now <= 0) {
        return 0;
    }
    memcpy(&scheduler, X4P(X4_RVA_MD_SCHEDULER_INSTANCE), 8);
    ((mpp_schedule_fn)(X4P(X4_RVA_MD_SCHEDULER_SCHEDULE)))(scheduler, now + MPP_HOLD_NEXT, kind, (void *)cue);
    return 1;
}
/* The hold up to and with this step; 0 on a build whose Schedule differs (X4's own times stay). */
static int mpp_hold_set(unsigned until) {
    if (!hash_ok(X4P(X4_RVA_MD_SCHEDULER_SCHEDULE), 317,
                 "76023adb28e78e57d244d98ad62d4b833e7eedcb0d7b0aae51b8dcf06f85550e")) {
        return 0;
    }
    mpp_hold_until = until;
    return 1;
}
/* ` hold=<the last step, 0 over or none>/<entries of players not sitting>/<entries of the first step>`: the same on
 * every PC. */
static void mpp_status_hold(status_row *row) {
    status_key(row, "hold");
    status_append_uint(row, mpp_hold_until);
    status_append_text(row, "/");
    status_append_i64(row, mpp_held);
    status_append_text(row, "/");
    status_append_i64(row, mpp_held_first);
}
