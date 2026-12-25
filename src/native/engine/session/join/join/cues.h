/* Join part: the mission scripts' work that X4's save would do, done at T by every client.
 * Included by session/join/join.h only. */

/* Before it writes, GameClass::Save (0x9f0dd0, the loop at 0x9f1441) runs the mission scripts' scheduler and applies
 * every cue state that waits for its time, again and again until none is left: a save has no place for them. A cue that
 * starts there takes object numbers. Only the client that saves did this: the check of step T+1 compared a number read
 * before the save with the joiner's (a join ended for it, the worlds being equal), and a third client started the same
 * cues one step later than the host and the joiner.
 *
 * With native_gate_join_shape_hold every playing client runs the same loop at the boundary after T, before the queued Path
 * orders (such a cue may queue one) and before every busy test, so that a save declined on one leaves all alike. As in the
 * save (engine_save.h) it runs on this thread with the MoveWorker's clock, view and random word, and the word is not kept.
 * Then the number of the next object, which the check of T+1 tells, is read again. X4's own loop finds nothing left.
 * Crash note JOIN_CUES: how often the scheduler ran, the states applied early, the next number before and after; clock=0:
 * the MoveWorker's clock was not the step's; worker=0: it was not known, nothing was done. JOIN_CUES_SAVE, the saver only:
 * X4's save itself made objects all the same (from, to), so the check of T+1 will not agree. */
#define JOIN_CUES_UPDATE 0x1121f80u /* MDScheduler_Update(scheduler), pinned (pins.h) */
#define JOIN_CUES_APPLY 0x111e0a0u  /* Cue_ApplyPendingState(cue), as the pinned save calls it at 0x9f1490 */
#define JOIN_CUES_ENTRY 24u /* an entry of the heap: the time, a number, its kind +0xc, the cue +0x10 */
#define JOIN_CUES_WAITS 3u  /* the kind of a state that waits */
#define JOIN_CUES_HOLDS 0xf8u /* MD::Cue: how many entries hold it */
#define JOIN_CUES_MAX 100000u /* entries of one walk, and rounds: a bound of ours */
static uintptr_t join_cues_worker; /* the MoveWorker's block, noted with T (gate.join_avdc_at) */
static uint32_t join_cues_rounds, join_cues_applied;
static void join_cues_update_native(unsigned char *scheduler) {
    ((void (*)(void *))(void *)(X4P(JOIN_CUES_UPDATE)))(scheduler);
}
static void join_cues_apply_native(unsigned char *cue) {
    ((void (*)(void *))(void *)(X4P(JOIN_CUES_APPLY)))(cue);
}
static void (*join_cues_update)(unsigned char *) = join_cues_update_native; /* tests replace the three */
static void (*join_cues_apply)(unsigned char *) = join_cues_apply_native;
static unsigned char *(*join_cues_tls)(void) = join_tls_block;

/* One round of X4's loop: what is due, then every waiting state. The heap may move while a cue runs, so its place is read
 * for every entry. 1: a state was applied, one more round. */
static int join_cues_round(unsigned char *scheduler) {
    int again = 0;
    join_cues_update(scheduler);
    ++join_cues_rounds;
    for (uint32_t i = 0; i < JOIN_CUES_MAX; i++) {
        unsigned char *begin = NULL, *end = NULL, *cue = NULL;
        uint32_t kind = 0;
        if (!join_read(scheduler + JOIN_MD_HEAP, &begin, 8) || !join_read(scheduler + JOIN_MD_HEAP + 8, &end, 8) ||
            !begin || end <= begin || i >= (uint64_t)(end - begin) / JOIN_CUES_ENTRY) {
            break;
        }
        unsigned char *const entry = begin + (size_t)i * JOIN_CUES_ENTRY;
        if (!join_read(entry + 0xcu, &kind, 4) || kind != JOIN_CUES_WAITS || !join_read(entry + 0x10u, &cue, 8) ||
            !cue) {
            continue;
        }
        memset(entry + 0x10u, 0, 8);
        --*(int32_t *)(cue + JOIN_CUES_HOLDS);
        join_cues_apply(cue);
        ++join_cues_applied;
        again = 1;
    }
    return again;
}
/* `work` with the MoveWorker's clock, view and random word on this thread. */
static void join_as_worker(const unsigned char *worker, void (*work)(unsigned char *), unsigned char *with) {
    unsigned char *const mine = join_cues_tls(), kept[0x20];
    const int swap = mine && mine != worker;
    if (swap) {
        memcpy(kept, mine + 0x300, sizeof(kept));
        memcpy(mine + 0x300, worker + 0x300, 8);
        memcpy(mine + 0x314, worker + 0x314, 4);
        memcpy(mine + 0x318, worker + 0x318, 8);
    }
    work(with);
    if (swap) {
        memcpy(mine + 0x300, kept, 8);
        memcpy(mine + 0x314, kept + 0x14, 4);
        memcpy(mine + 0x318, kept + 0x18, 8);
    }
}
static void join_cues_loop(unsigned char *scheduler) {
    while (join_cues_round(scheduler) && join_cues_rounds < JOIN_CUES_MAX) {
    }
}
/* The number the next object gets, read again for the check: what it was, and what it is. 0: numbers are X4's own. */
static int join_cues_number(uint64_t *was, uint64_t *now) {
    unsigned char *const map = rid_mode ? rid_map() : NULL;
    if (!map) {
        return 0;
    }
    CRITICAL_SECTION *const lock = rid_map_lock(map);
    EnterCriticalSection(lock);
    *was = rid_next_id;
    *now = rid_next_id = rid_next(map);
    LeaveCriticalSection(lock);
    return 1;
}
static void join_cues_run(uint64_t tick) {
    unsigned char *scheduler = NULL;
    const unsigned char *const worker = (const unsigned char *)join_cues_worker;
    uint64_t was = 0, now = 0;
    double clock = 0.0;
    char row[200];
    join_cues_rounds = join_cues_applied = 0;
    if (!join_shape_hold_on || !join_read(X4P(JOIN_MD_SCHEDULER), &scheduler, 8) || !scheduler) {
        return;
    }
    if (worker && join_read(worker + 0x300, &clock, 8)) {
        join_as_worker(worker, join_cues_loop, scheduler);
        (void)join_cues_number(&was, &now);
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_CUES tick=%llu rounds=%u cues=%u from=%llx to=%llx clock=%d worker=%d",
                           (unsigned long long)tick, join_cues_rounds, join_cues_applied, (unsigned long long)was,
                           (unsigned long long)now, clock == stats.game, worker != NULL);
    join_moved_write(row, n, (int)sizeof(row));
}
/* The saver, behind X4's save: did it still make objects? */
static void join_cues_saved(uint64_t tick) {
    uint64_t was = 0, now = 0;
    char row[120];
    if (join_shape_hold_on && join_cues_number(&was, &now) && was != now) {
        const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_CUES_SAVE tick=%llu from=%llx to=%llx",
                               (unsigned long long)tick, (unsigned long long)was, (unsigned long long)now);
        join_moved_write(row, n, (int)sizeof(row));
    }
}
