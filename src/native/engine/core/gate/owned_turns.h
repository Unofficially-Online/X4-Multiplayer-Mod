/* Gate, part: gate_sites_owned in turns (X4MP_PIPE_CHECKS=<0|1|2>, part bit 1 of X4MP_PIPE_CHECKS_PARTS; unset or
 * 0: off, every step in full, as before). gate_sites_owned compares about a hundred patched places of X4's code
 * with our bytes, 0.4 ms a step. Under 2 the whole list runs on one step in OWNED_TURNS, at every step that does
 * not follow the one before it (the start, a resync, a joiner's first step), at the step whose end saves the world
 * (a join's or resync's T, a periodic save) and at the first step after that; every other step checks only
 * what is no code: the step's dt, the clock's two guards, the speed, and the simulation cameras. The turn is
 * the step number, equal on every client. Found later than before: a patched place of the code that somebody else
 * overwrote, up to OWNED_TURNS - 1 steps. Under 1 the whole list runs every step and a stop that 2 would have made
 * later is counted. */
/* One step in this many runs the whole list, off the check blocks' own turn (check_split.h: step % 16 == 0). */
#define OWNED_TURNS 16u
#define OWNED_TURN_AT 8u
/* X4MP_PIPE_CHECKS_PARTS: this part's bit. */
#define PIPE_CHECKS_SITES 1u
/* The small reads' bit (x4::guard_small; the hashing's, 2, is read in Rust: perf/pipe_checks). */
#define PIPE_CHECKS_READS 4u
/* The motion digest's cache hints (x4/diagnostics/motion_controller.h; nothing to compare under 1). */
#define PIPE_CHECKS_AHEAD 8u
/* The motion part beside the frame thread (diagnostics/lua/motion_beside.h; 16 is the probe's, 64 the census's). */
#define PIPE_CHECKS_MOTION 32u
/* The state (main thread); the counters: FRAME_TIMING's tail (gate_timing.h), once the switch is set. */
typedef struct {
    int read;           /* the switch was read */
    unsigned mode;      /* 0 off, 1 count only, 2 in turns */
    int ahead;          /* the motion digest asks the next children into the cache (motion_controller.h) */
    unsigned motion;    /* the motion part on its lane: 0 off, 1 compared, 2 on */
    int started;        /* a step was seen */
    int after_save;     /* the step before this one saved the world */
    unsigned run;       /* calls in a row without the whole list (a frame without a step asks for its step again) */
    uint64_t last;      /* the step before this one */
    LONG64 full, state; /* steps with the whole list, steps with the state's terms only */
    LONG64 forced;      /* whole lists out of turn: a start, a jump of the step number, a save */
    LONG64 late;        /* mode 1: stops 2 would have made later */
    LONG64 full_count;  /* the whole lists' time in counter ticks */
} owned_turns_t;
static owned_turns_t owned_turns;
/* This step's motion part: 0 made at its place, 1 on the lane too and compared, 2 on the lane. */
static unsigned mdg_beside;
#ifndef X4MP_RUST_GATE /* the C frame hook alone asks (tick_body.h) */

/* X4MP_PIPE_CHECKS for one part: 0, 1 or 2; another text is 0. */
static unsigned pipe_checks_mode(unsigned part) {
    char value[16];
    DWORD got = GetEnvironmentVariableA("X4MP_PIPE_CHECKS", value, sizeof(value));
    const unsigned mode = got == 1 && (value[0] == '1' || value[0] == '2') ? (unsigned)(value[0] - '0') : 0;
    got = GetEnvironmentVariableA("X4MP_PIPE_CHECKS_PARTS", value, sizeof(value));
    return !got ? mode : got < sizeof(value) && (strtoul(value, NULL, 0) & part) ? mode : 0;
}
#ifdef X4_RUST_BRIDGE
uint32_t x4_guard_direct_set(uint32_t mode, size_t low, size_t high);
uint32_t x4_pipe_checks_live(void);
/* The small reads' way, with the span the original-byte view covers (view.h): there read_local stays. Only while
 * read_local's own small reads are guarded copies (native_gate_fast_reads). */
static void pipe_checks_reads(void) {
    const unsigned char *low, *high;
    fp_view_span(&low, &high);
    (void)x4_guard_direct_set(read_local_fast ? pipe_checks_mode(PIPE_CHECKS_READS) : 0u, (size_t)(uintptr_t)low,
                              (size_t)(uintptr_t)high);
}
#else
#define x4_pipe_checks_live() 1u
static void pipe_checks_reads(void) {
}
#endif
/* The terms of gate_sites_owned that are state, not code: X4 or a module may change them in any step. */
static int gate_state_owned(void) {
    return rc_state_owned() && seta_speed_ok() && *(unsigned short *)(X4P(0xfa3302)) == 0x9066 &&
           *(double *)(X4P(0x6adfc60)) == gate_tick_dt() && !*(unsigned char *)(X4P(0x6adfc58));
}
/* 1: this step runs the whole list. `save`: the world is saved at this step's end. */
static int owned_turn(uint64_t step, int save) {
    const int next = owned_turns.started && step - owned_turns.last <= 1u;
    const int forced = !next || save || owned_turns.after_save;
    const int full = forced || step % OWNED_TURNS == OWNED_TURN_AT || owned_turns.run + 1u >= OWNED_TURNS;
    owned_turns.started = 1;
    owned_turns.last = step;
    owned_turns.after_save = save;
    owned_turns.run = full ? 0u : owned_turns.run + 1u;
    owned_turns.forced += forced;
    return full;
}
/* The step's check of the sites (stop 3), in turns or whole. */
static int gate_sites_step_owned(uint64_t step, int save) {
    if (!owned_turns.read) {
        owned_turns.read = 1;
        owned_turns.mode = pipe_checks_mode(PIPE_CHECKS_SITES);
        owned_turns.ahead = pipe_checks_mode(PIPE_CHECKS_AHEAD) == 2u;
        owned_turns.motion = pipe_checks_mode(PIPE_CHECKS_MOTION);
        pipe_checks_reads();
    }
    const int live = x4_pipe_checks_live() != 0;
    mdg_ahead = live && owned_turns.ahead;
    mdg_beside = live ? owned_turns.motion : 0u;
    if (!owned_turns.mode || !live) {
        owned_turns.started = 0; /* on again: the whole list first */
        return gate_sites_owned();
    }
    const int turn = owned_turn(step, save);
    if (!turn && owned_turns.mode == 2u) {
        ++owned_turns.state;
        return gate_state_owned();
    }
    LARGE_INTEGER from, to;
    QueryPerformanceCounter(&from);
    const int ok = gate_sites_owned();
    QueryPerformanceCounter(&to);
    ++owned_turns.full;
    owned_turns.full_count += to.QuadPart - from.QuadPart;
    if (!ok && !turn && gate_state_owned()) {
        ++owned_turns.late;
    }
    return ok;
}
#endif
