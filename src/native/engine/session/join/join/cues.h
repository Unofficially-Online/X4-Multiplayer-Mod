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
 * X4's save itself made objects all the same (from, to), so the check of T+1 will not agree.
 *
 * Every other save (gate.save_arm: the autosave, a player's save, a milestone's, a Resync's; and one at X4's quit) has the
 * same loop in it, and X4 saves on the main thread. A script of player 2 to 8 runs in its player's scope, which opens for
 * the step's own thread alone (pslot_scope_begin): one that was due in a save was refused there, and a refusal ends the
 * session for everybody (reason 161). So the loop is ours before every save of ours too, and wherever it runs it runs as
 * the step's: with the MoveWorker's clock, view and random word, with its thread identity (move_worker.h) and with its
 * name (ui_thread), the last two for the scripts alone and never for X4's writing.
 * A client that cannot save at T would run what is due one step later than the others. Therefore the boundary behind T
 * runs the loop ahead of the save's checks, on every client that was asked to save at T, whether it can or not
 * (join_scripts_due, _boundary); join_save_with_tls runs it once more right before X4's call, for a save that came by no
 * such step (the quit's) and to see that nothing is left (join_scripts_last).
 * Crash note SAVE_SCRIPTS, at=step and at=save: due= what waited before, owned= frames of player 2 to 8's scripts that
 * ran, the same on every client; left= what X4's own loop still finds (0); busy=1: a player's scope or picture was open,
 * nothing was run. At at=save due and owned are 0 behind an at=step. */
#define JOIN_CUES_UPDATE 0x1121f80u /* MDScheduler_Update(scheduler), pinned (pins.h) */
#define JOIN_CUES_APPLY 0x111e0a0u  /* Cue_ApplyPendingState(cue), as the pinned save calls it at 0x9f1490 */
#define JOIN_CUES_ENTRY 24u /* an entry of the heap: the time, a number, its kind +0xc, the cue +0x10 */
#define JOIN_CUES_WAITS 3u  /* the kind of a state that waits */
#define JOIN_CUES_HOLDS 0xf8u /* MD::Cue: how many entries hold it */
#define JOIN_CUES_MAX 100000u /* entries of one walk, and rounds: a bound of ours */
static uintptr_t join_cues_worker; /* the MoveWorker's block, noted with T (gate.join_avdc_at) */
static uint32_t join_cues_rounds, join_cues_applied;
static uint32_t join_cues_due, join_cues_owned, join_cues_left; /* of the last run as the step's thread */
static int join_cues_busy;
static uint64_t join_scripts_at; /* every client's: the step a save was asked for (gate.save_arm); 0 none */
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
    __try {
        work(with);
    } __finally {
        if (swap) {
            memcpy(mine + 0x300, kept, 8);
            memcpy(mine + 0x314, kept + 0x14, 4);
            memcpy(mine + 0x318, kept + 0x18, 8);
        }
    }
}
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
extern void x4sown_last_save_comes(void); /* rust perf/sector_owner/last_save: who has no script yet begins */
#else
static void x4sown_last_save_comes(void) {
}
#endif
/* Ahead of X4's loop, for a save behind which nobody plays on: who waits for a script begins, as the step's thread. */
static void join_cues_loop(unsigned char *scheduler) {
    x4sown_last_save_comes();
    while (join_cues_round(scheduler) && join_cues_rounds < JOIN_CUES_MAX) {
    }
}
/* What X4's loop would still run: entries that are due by the MoveWorker's clock, and states that wait. */
static uint32_t join_cues_waiting(const unsigned char *scheduler) {
    double clock = 0.0;
    uint32_t n = 0;
    (void)join_read((const unsigned char *)join_cues_worker + 0x300, &clock, 8);
    for (uint32_t i = 0; i < JOIN_CUES_MAX; i++) {
        unsigned char *begin = NULL, *end = NULL, *cue = NULL;
        double when = 0.0;
        uint32_t kind = 0;
        if (!join_read(scheduler + JOIN_MD_HEAP, &begin, 8) || !join_read(scheduler + JOIN_MD_HEAP + 8, &end, 8) ||
            !begin || end <= begin || i >= (uint64_t)(end - begin) / JOIN_CUES_ENTRY) {
            break;
        }
        const unsigned char *const entry = begin + (size_t)i * JOIN_CUES_ENTRY;
        if (join_read(entry, &when, 8) && join_read(entry + 0xcu, &kind, 4) && join_read(entry + 0x10u, &cue, 8) && cue) {
            n += kind == JOIN_CUES_WAITS || when <= clock;
        }
    }
    return n;
}
/* The loop with the MoveWorker's words and its name: every hook that asks for the step's thread answers as in a step. */
static void join_cues_named(void *scheduler) {
    const DWORD name = ui_thread;
    ui_thread = GetCurrentThreadId();
    __try {
        join_as_worker((const unsigned char *)join_cues_worker, join_cues_loop, scheduler);
    } __finally {
        ui_thread = name;
    }
}
/* X4's loop as the step's thread, the MoveWorker waiting; 0: nothing was run (no scheduler, no MoveWorker's block, or a
 * player's scope or picture open, or the UI move out on its helper: never at a boundary). */
static int join_cues_as_step(void) {
    unsigned char *scheduler = NULL;
    join_cues_rounds = join_cues_applied = join_cues_due = join_cues_owned = join_cues_left = 0;
    join_cues_busy = 0;
    if (!join_cues_worker || !join_read(X4P(JOIN_MD_SCHEDULER), &scheduler, 8) || !scheduler) {
        return 0;
    }
    join_cues_due = join_cues_waiting(scheduler);
    if (pstk_scope_slot || pres_open || hud_thread) {
        join_cues_busy = 1;
        join_cues_left = join_cues_due;
        return 0;
    }
    const LONG64 owned = mpp_frames;
    x4perf_as_move_worker(join_cues_named, scheduler);
    join_cues_owned = (uint32_t)(mpp_frames - owned);
    join_cues_left = join_cues_waiting(scheduler);
    return 1;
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
/* One run and its row. */
static void join_cues_told(uint64_t tick, const char *what, const char *at) {
    unsigned char *scheduler = NULL;
    uint64_t was = 0, now = 0;
    double clock = 0.0;
    char row[320];
    if (join_cues_as_step()) {
        (void)join_cues_number(&was, &now);
    } else if (!join_read(X4P(JOIN_MD_SCHEDULER), &scheduler, 8) || !scheduler) {
        return;
    }
    (void)(join_cues_worker && join_read((const unsigned char *)join_cues_worker + 0x300, &clock, 8));
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE %s tick=%llu%s rounds=%u cues=%u from=%llx to=%llx clock=%d worker=%d "
                           "due=%u owned=%u left=%u busy=%d",
                           what, (unsigned long long)tick, at, join_cues_rounds, join_cues_applied,
                           (unsigned long long)was, (unsigned long long)now, clock == stats.game,
                           join_cues_worker != 0, join_cues_due, join_cues_owned, join_cues_left, join_cues_busy);
    join_moved_write(row, n, (int)sizeof(row));
}
static void join_cues_run(uint64_t tick) {
    join_cues_rounds = join_cues_applied = 0;
    if (join_shape_hold_on) {
        join_cues_told(tick, "JOIN_CUES", "");
    }
}
/* gate.save_arm, on the UI thread of every client: a save is asked for behind step `tick`, whether this one can or not. */
static void join_scripts_due(uint64_t tick) {
    join_scripts_at = tick;
    join_cues_worker = (uintptr_t)join_tls_block();
}
/* The boundary behind step `completed`, ahead of the save's checks. */
static void join_scripts_boundary(uint64_t completed) {
    if (!join_scripts_at || completed < join_scripts_at) {
        return;
    }
    const int now = completed == join_scripts_at;
    join_scripts_at = 0;
    if (now) {
        join_cues_told(completed, "SAVE_SCRIPTS", " at=step");
    }
}
/* Right before X4's save call, in a running session: nothing may be left for the loop inside it. */
static void join_scripts_last(uintptr_t worker) {
    if (stats.active) {
        join_cues_worker = worker ? worker : join_cues_worker;
        join_cues_told(stats.completed, "SAVE_SCRIPTS", " at=save");
    }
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
