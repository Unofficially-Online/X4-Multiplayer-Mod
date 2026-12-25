/* Gate, part: a consistency stop in a game known out of sync is held, not fired (both builds).
 * The owner's rule (19 Dec): a session that is merely out of sync never ends by itself; the host's Resync
 * brings it back. Once the probe's split rule says 'apart' (gate.ui_replay_split, every frame) the worlds
 * differ and a check of this PC's world against the replayed one can fail with no fault here (0.27.2.1:
 * stop 155 stock_controller_changed 28,305 steps after a miner desync). Such a stop (split_hold_class) is
 * held: no finish, the module refuses (the tick's action dropped here, the local state kept), counted, one
 * STOP_HELD row per reason per SPLIT_HOLD_ROW_STEPS (gate.stop_held, the probe); no new screen line. In
 * sync every stop fires as before; a local fault (hook, bytes, thread, build, transport, a missing record)
 * is never in the class. A stop and a session's arming reset the verdict: a session starts in sync. */

#define SPLIT_HOLD_ROW_STEPS 600u
#define SPLIT_HOLD_REASONS 24u
#define SPLIT_HOLD_ROWS 16u
#define SPLIT_HOLD_ROW_BYTES 160u

static struct {
    volatile LONG apart; /* the probe's split verdict: 1 apart */
    volatile LONG dropped; /* 1: a pilot pass was dropped here since the reset (pilot_split_held) */
    volatile LONG64 held; /* every stop held */
    struct {
        unsigned reason;
        uint64_t count;
        uint64_t row_tick; /* the step of this reason's last row */
    } per[SPLIT_HOLD_REASONS];
    unsigned reasons;
    unsigned last_reason;
    const char *last_why;
    uint64_t last_tick;
    char rows[SPLIT_HOLD_ROWS][SPLIT_HOLD_ROW_BYTES]; /* pending STOP_HELD rows, oldest first */
    unsigned row_head, row_count;
    SRWLOCK lock;
} gate_split;

/* ---- The class: a world-state mismatch ---- */

/* The pilot family's whys (pilot_stop_reason: 113 native, 155 stock, 161 slots, 162 present, 163 death,
 * 164 UI replay, 185 foot, 222 teleport, 225 helm, 226 chair) that name a difference of X4's world on this
 * PC from the replayed one: an object, a controller, a ship, a player, a seat, a suit or a body that is not
 * (or no longer) what the replay holds. The same modules' local faults (install, hook or bytes lost,
 * restore, vtable, scope, time, fault, overflow, config, a missing record) are not here: they stop. */
static const char *const split_hold_pilot_whys[] = {
    "stock_controller_changed", "stock_flight_drift", "native_controller_changed", "stock_slot_not_occupied",
    "controller_lost", "foot_controller", "foot_flight_drift", "absent_ship_lost", "ship_lost",
    "ship_unresolved", "ship_controlled", "vehicle_unresolved", "stay_unresolved", "player_killed",
    "player_lost", "player_parented", "p2_lost", "p2_parent", "p2_parented", "p2_identity",
    "identity_occupied",
    "slot_moved", "slot_not_seated", "slot_unseated", "slot_player_lost", "body_moved", "body_unseated",
    "body_parent", "slot_pilot_position", "pilot_position", "respawn_no_ship", "respawn_not_in_control",
    "respawn_unresolved", "suit_gone", "suit_no_ship", "ui_ref_mismatch",
};
static __attribute__((unused)) int split_hold_pilot_why(const char *why) {
    const size_t n = sizeof(split_hold_pilot_whys) / sizeof(split_hold_pilot_whys[0]);
    for (size_t i = 0; why && i < n; i++) {
        if (!strcmp(why, split_hold_pilot_whys[i])) {
            return 1;
        }
    }
    return 0;
}
/* 1: the stop (reason, why) can fire from a split alone (no fault on this PC). */
static __attribute__((unused)) int split_hold_class(unsigned reason, const char *why) {
    switch (reason) {
    case 113u:
    case 155u:
    case 161u:
    case 162u:
    case 163u:
    case 164u:
    case 185u:
    case 222u:
    case 225u:
    case 226u:
        return split_hold_pilot_why(why);
    default:
        return 0;
    }
}

/* ---- The hold ---- */

/* A STOP_HELD row: reason=, why=, tick=, count= (this reason's), held= (all); the oldest goes when full. */
static __attribute__((unused)) void split_hold_row(unsigned reason, const char *why, uint64_t tick,
                                                   uint64_t count) {
    unsigned at = (gate_split.row_head + gate_split.row_count) % SPLIT_HOLD_ROWS;
    if (gate_split.row_count == SPLIT_HOLD_ROWS) {
        gate_split.row_head = (gate_split.row_head + 1) % SPLIT_HOLD_ROWS;
    } else {
        ++gate_split.row_count;
    }
    snprintf(gate_split.rows[at], SPLIT_HOLD_ROW_BYTES, "reason=%u why=%s tick=%llu count=%llu held=%lld",
             reason, why ? why : "-", (unsigned long long)tick, (unsigned long long)count,
             (long long)InterlockedCompareExchange64(&gate_split.held, 0, 0));
}
/* The stop (reason, why) at step tick: 1 held (the game is known apart and the stop is of the split class;
 * counted, a row when due; the caller refuses and runs on), 0 it fires (in sync, or a local fault). */
static __attribute__((unused)) int gate_split_hold_at(unsigned reason, const char *why, uint64_t tick) {
    if (!InterlockedCompareExchange(&gate_split.apart, 0, 0) || !split_hold_class(reason, why)) {
        return 0;
    }
    AcquireSRWLockExclusive(&gate_split.lock);
    unsigned k = 0;
    while (k < gate_split.reasons && gate_split.per[k].reason != reason) {
        k++;
    }
    if (k == gate_split.reasons) {
        if (k == SPLIT_HOLD_REASONS) {
            ReleaseSRWLockExclusive(&gate_split.lock);
            return 0; /* no room to count it: it fires */
        }
        gate_split.reasons++;
        gate_split.per[k].reason = reason;
        gate_split.per[k].count = 0;
    }
    const int row = !gate_split.per[k].count || tick < gate_split.per[k].row_tick ||
                    tick - gate_split.per[k].row_tick >= SPLIT_HOLD_ROW_STEPS;
    gate_split.per[k].count++;
    InterlockedIncrement64(&gate_split.held);
    gate_split.last_reason = reason;
    gate_split.last_why = why;
    gate_split.last_tick = tick;
    if (row) {
        gate_split.per[k].row_tick = tick;
        split_hold_row(reason, why, tick, gate_split.per[k].count);
    }
    ReleaseSRWLockExclusive(&gate_split.lock);
    return 1;
}
static __attribute__((unused)) int gate_split_hold(unsigned reason, const char *why) {
    return gate_split_hold_at(reason, why, stats.issued);
}
/* A stop, or a new session's arming: the session starts in sync; the per-reason rows start again. */
static __attribute__((unused)) void gate_split_reset(void) {
    InterlockedExchange(&gate_split.apart, 0);
    InterlockedExchange(&gate_split.dropped, 0);
    AcquireSRWLockExclusive(&gate_split.lock);
    gate_split.reasons = 0;
    ReleaseSRWLockExclusive(&gate_split.lock);
}
/* The probe's verdict (gate.ui_replay_split): 1 apart, 0 in sync. */
static __attribute__((unused)) void gate_split_set(int apart) {
    InterlockedExchange(&gate_split.apart, apart ? 1 : 0);
}
/* The next pending row into out (0 when none). */
static __attribute__((unused)) int gate_split_next_row(char *out, size_t capacity) {
    int n = 0;
    AcquireSRWLockExclusive(&gate_split.lock);
    if (gate_split.row_count && capacity) {
        n = snprintf(out, capacity, "%s", gate_split.rows[gate_split.row_head]);
        gate_split.row_head = (gate_split.row_head + 1) % SPLIT_HOLD_ROWS;
        --gate_split.row_count;
    }
    ReleaseSRWLockExclusive(&gate_split.lock);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* The status: apart= held= reasons= last=<reason>:<why>:<tick>. */
static __attribute__((unused)) int gate_split_status(char *out, size_t capacity) {
    AcquireSRWLockExclusive(&gate_split.lock);
    int n = snprintf(out, capacity, "apart=%ld held=%lld reasons=%u last=%u:%s:%llu",
                     (long)InterlockedCompareExchange(&gate_split.apart, 0, 0),
                     (long long)InterlockedCompareExchange64(&gate_split.held, 0, 0), gate_split.reasons,
                     gate_split.last_reason, gate_split.last_why ? gate_split.last_why : "-",
                     (unsigned long long)gate_split.last_tick);
    ReleaseSRWLockExclusive(&gate_split.lock);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
