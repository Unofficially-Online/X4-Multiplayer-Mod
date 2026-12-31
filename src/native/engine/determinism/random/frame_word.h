/* Frame word: the simulation thread's random word at the boundaries of a step.
 * The MoveWorker's word (TLS slot 0 + rng_state) is seeded once per admitted step at the pathing kick
 * (core/gate/frame.h, native_gate_seed_rng). Inside the same step per-PC code draws from it as well: X4's UI move
 * (VBI slot 6), the camera's view-bank refill and an open map's update (slot 3), the input slot (4); simulation code
 * later in the step (the job engine of slot 11: ship spawns, their loadouts) draws after them. So one PC's open menus
 * could move the draws of a ship both PCs make.
 * 'guard': when the UI move leaves (slot 6 done), the word becomes a word keyed by (step, 7), so no per-PC draw of
 * slots 0..6 reaches slot 7 or later; the word is held around the camera refill. 'observe': only the diagnostic.
 * The diagnostic (both modes): at each boundary a running digest of the word as it ARRIVES (before the guard writes),
 * status row FRAME_WORD (compared between the PCs: tools/dev/census_first_status.py names the first boundary whose
 * digest differs = the per-PC writer lies in the segment before it); the draws per segment (the generator's steps
 * from the segment's first word, per PC by nature) in FRAME_WORD_DRAWS.
 * Boundaries: seed (the pathing kick), ui_in (slot 6 entry), ui_out (slot 6 exit), end (the next step's seed, before
 * it writes: slots 7..16 and the render-only frames between).
 * Turn on: native_gate_frame_word = true | 'observe' (off by default until proven; Windows only: a mixed Windows +
 * Linux session keeps it off). Limits: slot 8 (animation) and the render's own frames are not reseeded; a jump the
 * generator cannot reach within FW_WALK steps counts as 'far'.
 * Entry points: fw_arm(mode) (Lua, before the first step), fw_step_seeded(tick) (frame.h, after the seed),
 * fw_step_word() (frame.h, before the seed), fw_ui_enter / fw_ui_leave (pilot_present's pres_ui_move),
 * fw_hold / fw_back (pilot_present's camera refill), fw_status / fw_draws_status (Lua). */

#define FW_DOMAIN 0x46524d574f524431ULL /* ASCII "FRMWORD1" */
#define FW_UI_KEY 7u                    /* the word slot 7 and later see: (step, 7) */
#define FW_WALK 8192u                   /* the generator's steps searched per segment */

enum { FW_SEED, FW_UI_IN, FW_UI_OUT, FW_END, FW_BOUNDS };
enum { FW_PRE, FW_UI, FW_POST, FW_SEGS };
enum { FW_OBSERVE, FW_GUARD };

static struct {
    volatile LONG on;
    int mode;
    DWORD thread;           /* the MoveWorker: the thread of the last seed */
    int open, ui_seen;      /* a seed since the step's end; the step's UI move entered */
    int depth;              /* the UI move's nesting on the MoveWorker */
    uint64_t tick, from;    /* the step; the segment's first word */
    uint64_t steps, ui_moves, nested, outside, unseeded, reseeds, held, refill_moved;
    uint64_t digest[FW_BOUNDS], last[FW_BOUNDS];
    uint64_t draws[FW_SEGS], lost[FW_SEGS], top[FW_SEGS];
    ww_watch watch; /* x4/random/word_watch.h: who throws so that it stays (X4MP_WORD_WATCH=1) */
} fw;

static uint64_t *fw_tls_word(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + X4_THREAD_LOCAL_TLS_SLOTS);
    return slots && slots[0] ? (uint64_t *)((unsigned char *)slots[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}
static uint64_t *(*fw_word)(void) = fw_tls_word; /* tests: a word of their own */

static uint64_t fw_step(uint64_t v) {
    return ww_step(v);
}
/* The word the guard writes at a boundary: a pure function of (step, slot). */
static uint64_t fw_key(uint64_t tick, unsigned slot) {
    return lockstep_seed(FW_DOMAIN, tick, slot, 0, 0, 0);
}

static int fw_arm(int mode) {
    if (mode != FW_OBSERVE && mode != FW_GUARD) {
        return 0;
    }
    fw.mode = mode;
    InterlockedExchange(&fw.on, 1);
    return 1;
}
static int fw_active(void) {
    return InterlockedCompareExchange(&fw.on, 0, 0) != 0;
}

/* A segment ends at a boundary: its draws (steps from its first word) and the boundary's digest. */
static void fw_mark(unsigned bound, unsigned seg, uint64_t word) {
    uint64_t n = 0, v = fw.from;
    while (v != word && n < FW_WALK) {
        v = fw_step(v);
        ++n;
    }
    if (v != word) {
        ++fw.lost[seg];
    } else {
        fw.draws[seg] += n;
        if (n > fw.top[seg]) {
            fw.top[seg] = n;
        }
    }
    fw.last[bound] = word;
    fw.digest[bound] = lockstep_mix(fw.digest[bound] ^ lockstep_mix(word ^ fw.tick));
}

static LONG CALLBACK fw_watch_stop(EXCEPTION_POINTERS *e) {
    return ww_exception(&fw.watch, e);
}
/* The step's seed is in the word: the watch of its throws begins; the first time it arms this thread. */
static void fw_watch_begins(uint64_t *rng) {
    const int is_on = ww_on(&fw.watch, fw.tick);
    if (is_on && !fw.watch.word) {
        ww_arm(&fw.watch, rng, fw_watch_stop);
    }
    ww_set(&fw.watch, is_on);
    if (!is_on) {
        return;
    }
    if (fw.watch.word == rng) {
        ww_step_begins(&fw.watch, *rng);
    }
}

/* frame.h, before the step's seed is written: the word the last step ended with. */
__attribute__((unused)) static void fw_step_word(void) {
    if (!fw_active() || !fw.open || GetCurrentThreadId() != fw.thread) {
        return;
    }
    uint64_t *rng = fw_word();
    if (rng) {
        fw_mark(FW_END, FW_POST, *rng);
        ww_step_ends(&fw.watch, fw.tick, *rng);
    }
    fw.open = 0;
}
/* frame.h, after the step's seed is written (the MoveWorker). */
__attribute__((unused)) static void fw_step_seeded(uint64_t tick) {
    if (!fw_active()) {
        return;
    }
    uint64_t *rng = fw_word();
    if (!rng) {
        return;
    }
    fw.thread = GetCurrentThreadId();
    fw.tick = tick;
    fw.open = 1;
    fw.ui_seen = 0;
    ++fw.steps;
    fw.from = *rng;
    fw.last[FW_SEED] = *rng;
    fw.digest[FW_SEED] = lockstep_mix(fw.digest[FW_SEED] ^ lockstep_mix(*rng ^ tick));
    fw_watch_begins(rng);
}

/* pres_ui_move: around X4's UI move. 1 = this call is the step's UI boundary (pass it to fw_ui_leave). */
static int fw_ui_enter(void) {
    if (!fw_active()) {
        return 0;
    }
    if (GetCurrentThreadId() != fw.thread) {
        ++fw.outside;
        return 0;
    }
    if (fw.depth++) {
        ++fw.nested;
        return 0;
    }
    if (!fw.open || fw.ui_seen) {
        ++fw.unseeded;
        return 0;
    }
    uint64_t *rng = fw_word();
    if (!rng) {
        return 0;
    }
    fw.ui_seen = 1;
    ++fw.ui_moves;
    fw_mark(FW_UI_IN, FW_PRE, *rng);
    fw.from = *rng;
    return 1;
}
static void fw_ui_leave(int entered) {
    if (!fw_active() || GetCurrentThreadId() != fw.thread) {
        return;
    }
    if (fw.depth > 0) {
        --fw.depth;
    }
    uint64_t *rng = entered ? fw_word() : NULL;
    if (!rng) {
        return;
    }
    fw_mark(FW_UI_OUT, FW_UI, *rng);
    if (fw.mode == FW_GUARD) {
        *rng = fw_key(fw.tick, FW_UI_KEY);
        ++fw.reseeds;
    }
    fw.from = *rng;
}

/* The camera's view-bank refill (per PC: each camera's view) on the word's step: held under the guard. */
static uint64_t *fw_hold(uint64_t *word) {
    if (!fw_active() || fw.mode != FW_GUARD || !fw.open || GetCurrentThreadId() != fw.thread) {
        return NULL;
    }
    uint64_t *rng = fw_word();
    if (rng) {
        *word = *rng;
    }
    return rng;
}
static void fw_back(uint64_t *rng, uint64_t word) {
    if (rng) {
        ++fw.held;
        if (*rng != word) {
            ++fw.refill_moved;
            *rng = word;
        }
    }
}

/* FRAME_WORD: compared between the PCs (the digests and the last step's words). */
static int fw_status(char *out, size_t cap) {
    int n = snprintf(out, cap,
                     "on=%d mode=%s steps=%llu d_seed=%016llx d_ui_in=%016llx d_ui_out=%016llx d_end=%016llx "
                     "w_ui_in=%016llx w_ui_out=%016llx w_end=%016llx",
                     (int)fw_active(), fw.mode == FW_GUARD ? "guard" : "observe", (unsigned long long)fw.steps,
                     (unsigned long long)fw.digest[FW_SEED], (unsigned long long)fw.digest[FW_UI_IN],
                     (unsigned long long)fw.digest[FW_UI_OUT], (unsigned long long)fw.digest[FW_END],
                     (unsigned long long)fw.last[FW_UI_IN], (unsigned long long)fw.last[FW_UI_OUT],
                     (unsigned long long)fw.last[FW_END]);
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* FRAME_WORD_DRAWS: per PC by nature (what each segment drew here). */
static int fw_draws_status(char *out, size_t cap) {
    int n = snprintf(out, cap,
                     "ui_moves=%llu pre=%llu ui=%llu post=%llu top_pre=%llu top_ui=%llu top_post=%llu far_pre=%llu "
                     "far_ui=%llu far_post=%llu reseeds=%llu held=%llu refill_moved=%llu nested=%llu outside=%llu "
                     "unseeded=%llu",
                     (unsigned long long)fw.ui_moves, (unsigned long long)fw.draws[FW_PRE],
                     (unsigned long long)fw.draws[FW_UI], (unsigned long long)fw.draws[FW_POST],
                     (unsigned long long)fw.top[FW_PRE], (unsigned long long)fw.top[FW_UI],
                     (unsigned long long)fw.top[FW_POST], (unsigned long long)fw.lost[FW_PRE],
                     (unsigned long long)fw.lost[FW_UI], (unsigned long long)fw.lost[FW_POST],
                     (unsigned long long)fw.reseeds, (unsigned long long)fw.held, (unsigned long long)fw.refill_moved,
                     (unsigned long long)fw.nested, (unsigned long long)fw.outside, (unsigned long long)fw.unseeded);
    if (n <= 0 || (size_t)n >= cap) {
        return 0;
    }
    return fw.watch.mode == 2 ? n + ww_text(&fw.watch, out + n, cap - (size_t)n) : n;
}
