/* Move RNG, part: observation, the clock's answers, the three wrappers, arming and restore. */

/* ---- Observation ---- */

/* Animations without a noted play (native_gate_body_clock_observe): the first ask in a body's Move about a
 * motion without a note takes one from X4's answers (start = now - elapsed, whole = elapsed + remaining).
 * A later ask whose elapsed X4 has moved forward sets start = now - elapsed again, so a client that first
 * saw a stale value is exact from its next step on. An observed note spent by this clock answers 'over'
 * until a play notes the motion. A joiner gets observed notes with the session's start and refines none. */
static volatile LONG bclk_observe_on;
static volatile LONG64 bclk_observed, bclk_refined;
static double (*bclk_x4_override)(unsigned which, void *self, uint64_t character,
                                  uint64_t motion); /* tests only: 1 remaining, 2 elapsed, 5 whole length */
static double bclk_x4(unsigned which, void *self, uint64_t character, uint64_t motion) {
    if (bclk_x4_override) {
        return bclk_x4_override(which, self, character, motion);
    }
    return ((double (*)(void *, uint64_t, uint64_t))(X4P(bclk_targets[which])))(self, character, motion);
}

/* The first simulation ask after boot fixes the session clock. An animation that began
 * within a second of that time (or earlier) was already playing at load. Quantize its
 * duration to 1/4096 second and keep the camera's subsequent elapsed samples out of it. */
#define BCLK_LOAD_SLACK 1.0
#define BCLK_WHOLE_GRAIN 4096.0
static volatile LONG bclk_load_mode;
static double bclk_load_t0;
static int bclk_load_t0_set;
static volatile LONG64 bclk_load_notes, bclk_load_applied, bclk_load_boot;
static uint64_t bclk_load_digest, bclk_load_x4_digest;

/* X4 starts a clip of the load at a random place of each PC's own, and 'remaining' says the whole length until a
 * picture has moved the body once; from then on it is shorter by that place. So elapsed + remaining is not the
 * same on two PCs: the length itself is asked for, slot 31 of the character class (this, motion). */
#define BCLK_LENGTH_SLOT 31u
#define BCLK_LENGTH_SIZE 0x6cu
typedef double (*bclk_length_fn)(void *, uint64_t);
static bclk_length_fn bclk_length_x4; /* NULL: not the function we know */
/* Load notes that took it, and of them those a picture of this PC had moved before. */
static volatile LONG64 bclk_length_taken, bclk_length_moved;
/* The function, when its bytes without the asset manager's place and the call's are the ones we know. */
static bclk_length_fn bclk_length_find(void) {
    unsigned char *at = NULL, code[BCLK_LENGTH_SIZE];
    if (!read_local(X4P(BCLK_VTABLE) + BCLK_LENGTH_SLOT * 8u, &at, 8) || !at ||
        !read_local(at, code, sizeof(code))) {
        return NULL;
    }
    memset(code + 9, 0, 4);
    memset(code + 25, 0, 4);
    return hash_ok(code, sizeof(code), "fa39748441772b189b4dc7d082a80ad494fb763b6b5aec954746b45b8847ac1e")
                   ? (bclk_length_fn)(void *)at
                   : NULL;
}
/* The motion's whole length, or X4's sum when it is not known. */
static double bclk_load_whole(void *self, uint64_t motion, double sum) {
    const double length = bclk_x4_override ? bclk_x4_override(5, self, 0, motion)
                          : bclk_length_x4 ? bclk_length_x4(self, motion)
                                           : 0.0;
    if (!(length > 0.0) || !isfinite(length)) {
        return sum;
    }
    InterlockedIncrement64(&bclk_length_taken);
    if (fabs(sum - length) > 2.0 / BCLK_WHOLE_GRAIN) {
        InterlockedIncrement64(&bclk_length_moved);
    }
    return length;
}

static void bclk_load_reset(void) {
    bclk_load_t0 = 0;
    bclk_load_t0_set = 0;
    bclk_load_notes = bclk_load_applied = bclk_load_boot = 0;
    bclk_load_digest = bclk_load_x4_digest = 0;
    bclk_length_taken = bclk_length_moved = 0;
}

static void bclk_load_first(double now) {
    if (stats.issued && !bclk_load_t0_set && InterlockedCompareExchange(&bclk_load_mode, 0, 0)) {
        bclk_load_t0 = now;
        bclk_load_t0_set = 1;
    }
}

static uint64_t bclk_load_fold(uint64_t digest, uint64_t npc, uint32_t motion, uint64_t value) {
    uint64_t detail = lockstep_mix(((uint64_t)motion << 32) ^ lockstep_mix(value));
    return lockstep_mix(digest ^ lockstep_mix(npc ^ detail));
}

static int bclk_load_rule(void *self, uint64_t npc, uint64_t clip, double now, double *start, double *whole) {
    const LONG mode = InterlockedCompareExchange(&bclk_load_mode, 0, 0);
    if (!mode || !stats.issued) {
        return 0;
    }
    bclk_load_first(now);
    if (!(*start <= bclk_load_t0 + BCLK_LOAD_SLACK)) {
        return 0;
    }
    const uint32_t motion = bclk_motion_key(clip);
    const double w = floor(bclk_load_whole(self, clip, *whole) * BCLK_WHOLE_GRAIN + 0.5) / BCLK_WHOLE_GRAIN;
    if (!(w > 0.0)) {
        return 0;
    }
    uint64_t wb, ms = (uint64_t)(int64_t)llround(*start * 1000.0);
    memcpy(&wb, &w, sizeof(wb));
    InterlockedIncrement64(&bclk_load_notes);
    bclk_load_digest = bclk_load_fold(bclk_load_digest, npc, motion, wb);
    bclk_load_x4_digest = bclk_load_fold(bclk_load_x4_digest, npc, motion, ms);
    if (mode != 2) {
        return 0;
    }
    *start = bclk_load_t0;
    *whole = w;
    InterlockedIncrement64(&bclk_load_applied);
    return 1;
}

/* ---- Notes a join brought ---- */

/* X4 hands out a clip's number anew at every load, so the notes a join brought stand under the session's
 * numbers and the joiner asks by its own. The first ask about a number without a running note takes the
 * person's brought note that still runs and is as long as X4 says this clip is. Without one of that length it
 * takes the person's last clip of the session if that still runs (an interrupted clip's note stays beside it):
 * the save can hold the clip before the session's, even one already over, and the person's script waits for the
 * end, not for the clip. The animation then ends at the session's step.
 * A brought note that ran at the step before still counts: it ends in this one, here as in the session.
 * Otherwise the ask goes on as before. Only a joiner has brought notes. */
#define BCLK_CARRY_SLACK (1.0 / 2048.0)

static int bclk_carry(void *self, uint64_t character, uint64_t motion, double now) {
    if (!bclk_carried_left) {
        return 0;
    }
    const uint32_t key = bclk_motion_key(motion);
    bclk_entry_t *e = bclk_find(bclk_npc, key), *found = NULL, *last = NULL;
    const int spent = e && e->over_tick && stats.issued > e->over_tick;
    if (e && !e->carried && !spent) {
        return 0; /* this PC's own note runs */
    }
    const double elapsed = bclk_x4(2, self, character, motion), left = bclk_x4(1, self, character, motion);
    const double length = elapsed >= 0.0 && left > 0.0 ? elapsed + left : -1.0; /* -1: over, or not known */
    int own = 0, last_runs = 0;
    const double before = now - gate_step_dt();
    bclk_carried_left = 0;
    for (unsigned i = 0; i < BCLK_ENTRIES; i++) {
        bclk_entry_t *c = &bclk_entries[i];
        if (!c->used) {
            continue;
        }
        const int person = c->id == bclk_npc || (bclk_alt && c->id == bclk_alt);
        const int runs =
            !c->over_tick && c->whole > 0.0 && (c->carried ? before : now) < c->start + c->whole;
        if (!c->carried) {
            own |= person && runs;
            continue;
        }
        if (person && (!last || c->start > last->start)) {
            last = c;
            last_runs = runs;
        }
        if (!runs) {
            continue;
        }
        bclk_carried_left = 1;
        if (person && fabs(c->whole - length) <= BCLK_CARRY_SLACK && (!found || c == e)) {
            found = c;
        }
    }
    if (!found && last_runs && !own && (!e || e->carried)) {
        found = last;
    }
    if (!found) {
        return 0;
    }
    bclk_entry_t copy = *found;
    found->used = 0;
    copy.id = bclk_npc;
    copy.motion = key;
    copy.carried = 0;
    *bclk_entry(bclk_npc, key, 1) = copy;
    InterlockedIncrement64(&bclk_carried_taken);
    return 1;
}

static void bclk_observe(void *self, uint64_t character, uint64_t motion) {
    double now = 0;
    if (!InterlockedCompareExchange(&bclk_observe_on, 0, 0) ||
        !InterlockedCompareExchange(&bclk_clock_on, 0, 0) || !bclk_inside || !bclk_npc ||
        GetCurrentThreadId() != ui_thread || !bclk_now(&now)) {
        return;
    }
    bclk_load_first(now);
    if (bclk_carry(self, character, motion, now)) {
        return;
    }
    bclk_entry_t *e = bclk_find(bclk_npc, bclk_motion_key(motion));
    if (e && !e->observed) {
        return; /* a noted play (running, spent or without a control yet): as before */
    }
    const double elapsed = bclk_x4(2, self, character, motion);
    if (!(elapsed >= 0.0) || !isfinite(elapsed)) {
        return;
    }
    if (e && e->whole > 0.0) {
        if (!(e->over_tick && stats.issued > e->over_tick) &&
            elapsed > e->seen) { /* running, X4 stepped it forward: exact */
            e->start = now - elapsed;
            e->seen = elapsed;
            InterlockedIncrement64(&bclk_refined);
        }
        return; /* spent: over until a play notes it */
    }
    const double remaining = bclk_x4(1, self, character, motion);
    if (!(remaining > 0.0) || !isfinite(remaining)) {
        return;
    }
    if (!stats.issued && InterlockedCompareExchange(&bclk_load_mode, 0, 0) == 2) {
        InterlockedIncrement64(&bclk_load_boot);
        return;
    }
    double start = now - elapsed, whole = elapsed + remaining, seen = elapsed;
    if (bclk_load_rule(self, bclk_npc, motion, now, &start, &whole)) {
        seen = INFINITY;
    }
    if (!e) {
        e = bclk_entry(bclk_npc, bclk_motion_key(motion), 1);
    }
    e->start = start;
    e->whole = whole;
    e->seen = seen;
    e->observed = 1;
    e->over_tick = 0;
    InterlockedIncrement64(&bclk_observed);
}

/* ---- The clock's answers ---- */

/* The simulation's answer for the NPC whose Move runs: 1 with *elapsed and *whole, 0 = X4's own answers. */
static int bclk_clock(uint64_t motion, double *elapsed, double *whole) {
    double now = 0;
    if (!InterlockedCompareExchange(&bclk_clock_on, 0, 0) || !bclk_inside || !bclk_npc ||
        GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    bclk_entry_t *e = bclk_find(bclk_npc, bclk_motion_key(motion));
    if (e && e->observed && e->whole > 0.0 && e->over_tick &&
        stats.issued > e->over_tick) { /* an observed note spent: over */
        *elapsed = *whole = e->whole;
        InterlockedIncrement64(&bclk_answers);
        return 1;
    }
    if (!e || !(e->whole > 0.0) || (e->over_tick && stats.issued > e->over_tick) || !bclk_now(&now)) {
        return 0;
    }
    *elapsed = now > e->start ? now - e->start : 0.0;
    *whole = e->whole;
    if (*elapsed >= *whole && !e->over_tick) {
        e->over_tick = stats.issued ? stats.issued : 1;
    }
    InterlockedIncrement64(&bclk_answers);
    return 1;
}

static void bclk_note_for(uint64_t npc, unsigned which, uint64_t motion, uint64_t value) {
    if (!bclk_ring || !npc || !InterlockedCompareExchange(&bclk_on, 0, 0)) {
        return;
    }
    const LONG64 index = InterlockedIncrement64(&bclk_cursor) - 1;
    bclk_ring[(uint64_t)index % BCLK_ROWS] = (bclk_row_t){stats.issued, npc, value, (uint32_t)motion, which};
}

static void bclk_note(unsigned which, uint64_t motion, uint64_t value) {
    if (bclk_inside) {
        bclk_note_for(bclk_npc, which, motion, value);
    }
}

/* An ask inside a body's Move: the character is that body's (bclk_char_note). */
static void bclk_asked(uint64_t character) {
    if (bclk_inside && bclk_npc && GetCurrentThreadId() == ui_thread &&
        InterlockedCompareExchange(&bclk_clock_on, 0, 0)) {
        bclk_char_note(character, bclk_npc);
    }
}

/* ---- The three wrappers ---- */

static unsigned char bclk_active(void *self, uint64_t character, uint64_t motion, unsigned char queued) {
    unsigned char r = ((unsigned char (*)(void *, uint64_t, uint64_t, unsigned char))(X4P(bclk_targets[0])))(
            self, character, motion, queued);
    double elapsed = 0, whole = 0;
    bclk_asked(character);
    bclk_adopt(character, motion);
    bclk_observe(self, character, motion);
    if (bclk_clock(motion, &elapsed, &whole)) {
        r = elapsed < whole;
    }
    bclk_note(0, motion, r);
    return r;
}

static double bclk_remaining(void *self, uint64_t character, uint64_t motion) {
    double r = ((double (*)(void *, uint64_t, uint64_t))(X4P(bclk_targets[1])))(self, character, motion);
    double elapsed = 0, whole = 0;
    bclk_asked(character);
    bclk_adopt(character, motion);
    bclk_observe(self, character, motion);
    if (bclk_clock(motion, &elapsed, &whole)) {
        r = whole > elapsed ? whole - elapsed : 0.0;
    }
    uint64_t bits;
    memcpy(&bits, &r, 8);
    bclk_note(1, motion, bits);
    return r;
}

static double bclk_elapsed(void *self, uint64_t character, uint64_t motion) {
    double r = ((double (*)(void *, uint64_t, uint64_t))(X4P(bclk_targets[2])))(self, character, motion);
    double elapsed = 0, whole = 0;
    bclk_asked(character);
    bclk_adopt(character, motion);
    bclk_observe(self, character, motion);
    if (bclk_clock(motion, &elapsed, &whole)) {
        r = elapsed;
    }
    uint64_t bits;
    memcpy(&bits, &r, 8);
    bclk_note(2, motion, bits);
    return r;
}

static void *bclk_wrapper(unsigned i) {
    return i == 0 ? (void *)bclk_active : i == 1 ? (void *)bclk_remaining : (void *)bclk_elapsed;
}

/* ---- Arm and restore ---- */

/* The three entries (before the first tick; the move RNG module armed). rows: the diagnostic ring; clock: the
 * simulation's answers. Either may be asked first; the entries are swapped once. */
static int bclk_arm(int rows, int clock) {
    if (!mrng_installed) {
        return 0;
    }
    if (!bclk_installed) {
        if (stats.issued) {
            return 0;
        }
        for (unsigned i = 0; i < 3; i++) {
            if (*(void *volatile *)(X4P(BCLK_VTABLE) + (26u + i) * 8u) != (void *)(X4P(bclk_targets[i]))) {
                return 0;
            }
        }
        for (unsigned i = 0; i < 3; i++) {
            if (!hash_ok(X4P(bclk_targets[i]), 0x20, bclk_shas[i])) {
                return 0;
            }
        }
        for (unsigned i = 0; i < 3; i++) {
            if (!script_rng_slot_swap(BCLK_VTABLE + (26u + i) * 8u, X4P(bclk_targets[i]), bclk_wrapper(i))) {
                return 0;
            }
        }
        bclk_installed = 1;
        memset(bclk_entries, 0, sizeof(bclk_entries));
        memset(bclk_chars, 0, sizeof(bclk_chars));
        bclk_plays = bclk_noted = bclk_answers = bclk_outside = bclk_ambiguous = bclk_observed =
                bclk_refined = bclk_runtime_plays = bclk_rekeyed = bclk_carried_taken = 0;
        bclk_carried_left = 0;
        memset(bclk_pending, 0, sizeof(bclk_pending));
        bclk_pending_taken = bclk_pending_expired = 0;
        bclk_load_reset();
    }
    if (rows) {
        if (!bclk_ring) {
            bclk_ring = VirtualAlloc(NULL, sizeof(bclk_row_t) * BCLK_ROWS, MEM_COMMIT | MEM_RESERVE,
                                     PAGE_READWRITE);
            SESSION_BUFFER(bclk_ring);
        }
        if (!bclk_ring) {
            return 0;
        }
        InterlockedExchange(&bclk_on, 1);
    }
    if (clock) {
        InterlockedExchange(&bclk_clock_on, 1);
    }
    return 1;
}

static int bclk_load_arm(int mode) {
    if ((mode != 1 && mode != 2) || !bclk_installed || !InterlockedCompareExchange(&bclk_clock_on, 0, 0) ||
        !InterlockedCompareExchange(&bclk_observe_on, 0, 0)) {
        return 0;
    }
    if (InterlockedCompareExchange(&bclk_load_mode, 0, 0) == mode) {
        return 1;
    }
    if (stats.issued) {
        return 0;
    }
    bclk_load_reset();
    bclk_length_x4 = bclk_length_find();
    InterlockedExchange(&bclk_load_mode, mode);
    return 1;
}

static void bclk_restore(void) {
    InterlockedExchange(&bclk_on, 0);
    InterlockedExchange(&bclk_clock_on, 0);
    InterlockedExchange(&bclk_observe_on, 0);
    InterlockedExchange(&bclk_load_mode, 0);
    if (!bclk_installed) {
        return;
    }
    for (unsigned i = 0; i < 3; i++) {
        (void)script_rng_slot_swap(BCLK_VTABLE + (26u + i) * 8u, bclk_wrapper(i), X4P(bclk_targets[i]));
    }
    bclk_installed = 0;
}
