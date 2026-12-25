/* Join part: a ship's route question still open at T, the save asked for again. Included by
 * session/join/join.h only. */

/* A ship on a route asks X4's calculator for a route around obstacles and flies a preliminary one until it
 * takes the answer (SplineFlightControlModel, the question list at +0x428). No save and no package holds a
 * question: the session's ship took the answer at T+1 and the joiner's flew on along the preliminary
 * route. A question lives a step or a few, so the saver declines a save while any ship has one (busy,
 * path_questions:N) and the relay asks for a later T. Declining changes nothing in the world. A ship in
 * X4's cheap update can keep its question for long, so after JOIN_QUESTION_ASKS saves declined in a row
 * the next goes ahead (crash note JOIN_QUESTIONS), and the package's row 'splm why=requests' names the
 * ships, as before. People who walk (walkers.h) hold it back too, for fewer saves, where they are not taken out of
 * their crowds before it (crowd_hold.h; with native_gate_join_shape_hold nobody is left): on a station someone
 * nearly always walks. A question that a call or a notification asks a player (presentation/ui/menus/md_media.h) holds it
 * back longest: it is in no save either, and its answer would act on every client but the joiner; calls end in half a
 * minute. The relay allows 20 in all (BUSY_RETRIES in tools/dev/native_gate_join.py). */
#define JOIN_QUESTION_ASKS 12u
#define JOIN_WALKER_ASKS 8u
#define JOIN_CALL_ASKS 18u
#define JOIN_QUESTION_GAP 1000u         /* steps between two saves of the same join, at most */
#define JOIN_QUESTION_MODEL 0xf10u      /* the Agent's flight control model */
#define JOIN_QUESTION_SPLINE 0x2c4f480u /* U::Path::SplineFlightControlModel's vtable */
#define JOIN_QUESTION_COUNT 0x448u      /* its open questions */
#define JOIN_QUESTION_NEW 0x170u        /* the pathing manager's new agents: count, sentinel */
#define JOIN_QUESTION_BATCH 0x20u       /* a batch of agents: count +8, sentinel +0x10 */
static uint32_t join_question_asks;
static uint64_t join_question_tick;

/* The open questions of a list's agents. An unreadable entry ends its list. */
static uint32_t join_questions_list(uintptr_t sentinel, uint64_t count) {
    uintptr_t node = 0, agent = 0, model = 0, vt = 0;
    uint32_t found = 0;
    if (!sentinel || !join_read((void *)(sentinel + 8), &node, 8)) {
        return 0;
    }
    for (uint64_t i = 0; i < count && i < JOIN_PATH_LIST_MAX && node && node != sentinel; i++) {
        uint64_t open = 0;
        if (!join_read((void *)(node + 0x10), &agent, 8)) {
            break;
        }
        if (agent && join_read((void *)(agent + JOIN_QUESTION_MODEL), &model, 8) && model &&
            join_read((void *)model, &vt, 8) && vt == (uintptr_t)X4P(JOIN_QUESTION_SPLINE) &&
            join_read((void *)(model + JOIN_QUESTION_COUNT), &open, 8)) {
            found += (uint32_t)open;
        }
        if (!join_read((void *)(node + 8), &node, 8)) {
            break;
        }
    }
    return found;
}
static uint32_t join_questions_open(void) {
    unsigned char *manager = join_path_manager();
    uintptr_t sentinel = 0;
    uint64_t count = 0;
    uint32_t found = 0;
    if (!manager) {
        return 0;
    }
    for (unsigned v = 0; v < 2; v++) {
        uintptr_t begin = 0;
        uint32_t batches = 0;
        if (!join_path_vector(manager, v, &begin, &batches)) {
            continue;
        }
        for (uint32_t b = 0; b < batches; b++) {
            const uintptr_t at = begin + (uintptr_t)b * JOIN_QUESTION_BATCH;
            if (join_read((void *)(at + 8), &count, 8) && join_read((void *)(at + 0x10), &sentinel, 8)) {
                found += join_questions_list(sentinel, count);
            }
        }
    }
    if (join_read(manager + JOIN_QUESTION_NEW, &count, 8) &&
        join_read(manager + JOIN_QUESTION_NEW + 8, &sentinel, 8)) {
        found += join_questions_list(sentinel, count);
    }
    return found;
}
/* Every saver must answer alike: X4's save itself changes the world, so one saver declining while another
 * saves parts them, and asking again does not mend it. Route questions, walkers and the asks are the same on
 * every saver, but with sector loading on (X4MP_SPLIT_ATTENTION) a room has its crowd, and a ship its near flight, only
 * on the PC of a player near it: with two savers and sector loading, nothing of a PC's own world declines. */
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
uint32_t x4perf_satt_mode(void);
#endif
static int join_question_split_test = -1; /* tests: the sector loading's mode */
static int join_question_call_test; /* tests: a call waits for its answer */
static int join_questions_alike(void) {
    uint32_t split = 0;
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    split = x4perf_satt_mode();
#endif
    if (join_question_split_test >= 0) {
        split = (uint32_t)join_question_split_test;
    }
    return !split || !(join_cap.mask & (join_cap.mask - 1u));
}
/* A reason of this PC's own world to decline (saver.h: queued path orders, collisions, steering jobs). 1: it does; 0: two
 * savers with sector loading, the save goes ahead and the note says what a joiner may lack. */
static int join_busy_alike(uint64_t completed, const char *why) {
    if (join_questions_alike()) {
        return 1;
    }
    char row[160];
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_BUSY_KEPT tick=%llu why=%s\r\n",
                           (unsigned long long)completed, why);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
    return 0;
}
/* A SAVE_AT's step came: counted before every busy test, so that the savers count alike whatever declined. */
static void join_questions_ask(uint64_t completed) {
    if (completed < join_question_tick || completed > join_question_tick + JOIN_QUESTION_GAP) {
        join_question_asks = 0;
    }
    join_question_tick = completed;
    join_question_asks++;
}
/* 1: decline this save. */
static int join_questions_pending(char *why, size_t cap) {
    const uint32_t open = join_questions_open(), walking = join_walkers();
    const uint32_t before = join_question_asks ? join_question_asks - 1u : 0;
    const int alike = join_questions_alike(), call = join_question_call_test || mdv_question() != 0;
    if (alike && ((open && before < JOIN_QUESTION_ASKS) || (walking && before < JOIN_WALKER_ASKS) ||
                  (call && before < JOIN_CALL_ASKS))) {
        snprintf(why, cap, "path_questions:%u,walkers:%u,call:%d", open, walking, call);
        return 1;
    }
    join_question_asks = 0;
    if (open || walking || call || before) {
        char row[160];
        const int n = snprintf(row, sizeof(row),
                               "[X4LAN] NATIVE_GATE JOIN_QUESTIONS tick=%llu before=%u left=%u walkers=%u "
                               "call=%d alike=%d\r\n",
                               (unsigned long long)join_question_tick, before, open, walking, call, alike);
        if (n > 0) {
            crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
        }
    }
    return 0;
}
