/* Gate, part: cut 4: the frame's checks in turns (X4MP_CHECK_STRIDE=<N>, alt<N> or verify<N>, N 2..64;
 * unset: off). On a step whose checks are strided out only the working rows of the two check blocks run, in
 * their order (the step clock, the frame calls, the FP environment, the area jobs' release: tick_body.h),
 * so nothing simulated moves. The turn is the step number, equal on every client. A failing check is
 * noticed up to N-1 steps later. 'alt<N>' takes blocks of CHECK_SPLIT_BLOCK steps off and on in turn, off
 * first (the control). 'verify<N>' checks every step in full and counts the steps N would have strided out
 * and the stops that fell on them (they would come later). */
/* Steps in one block of 'alt'. */
#define CHECK_SPLIT_BLOCK 300u
/* The largest stride. */
#define CHECK_SPLIT_MAX 64u
/* The modes: every N-th step in full, blocks off and on, every step in full and counted. */
enum { CHECK_SPLIT_PLAIN, CHECK_SPLIT_ALT, CHECK_SPLIT_VERIFY };
/* The state (main thread); the counters: FRAME_TIMING's tail (C's gate_timing.h; unused all-Rust). */
typedef struct {
    unsigned setting; /* N; 0 off */
    int mode;         /* CHECK_SPLIT_PLAIN, _ALT or _VERIFY */
    int read;         /* the setting was read */
    int would;        /* verify: this step's checks would have been strided out */
    int open;         /* inside this step's full checks */
    unsigned run;     /* calls in a row without full checks: N-1 at most, even if the step stands still */
    LONG64 full;      /* steps checked in full under the setting */
    LONG64 work;      /* steps that ran only the working rows */
    LONG64 skippable; /* verify: steps checked in full that N would have strided out */
    LONG64 late;      /* verify: stops inside such a step's checks */
} check_split_t;
static __attribute__((unused)) check_split_t check_split;
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (core/gate checks_split) */
/* N from "8", "alt8" or "verify8" (2..CHECK_SPLIT_MAX, at most 3 digits), else 0; *mode as given. */
static unsigned check_split_parse(const char *text, int *mode) {
    const int alt = !strncmp(text, "alt", 3), verify = !strncmp(text, "verify", 6);
    *mode = alt ? CHECK_SPLIT_ALT : verify ? CHECK_SPLIT_VERIFY : CHECK_SPLIT_PLAIN;
    const char *digits = text + (alt ? 3 : verify ? 6 : 0);
    unsigned n = 0, k = 0;
    for (; *digits >= '0' && *digits <= '9' && k < 3; digits++, k++) {
        n = n * 10u + (unsigned)(*digits - '0');
    }
    if (*digits || !k || n < 2 || n > CHECK_SPLIT_MAX) {
        *mode = CHECK_SPLIT_PLAIN;
        return 0;
    }
    return n;
}
/* 1: step's checks run in full; 0: only the working rows. With the setting off always 1 (nothing counted). */
static int check_split_at(uint64_t step) {
    const unsigned n = check_split.setting;
    check_split.would = 0;
    if (!n) {
        return 1;
    }
    const int control = check_split.mode == CHECK_SPLIT_ALT && !((step / CHECK_SPLIT_BLOCK) & 1u);
    if (control || step % n == 0 || check_split.run + 1u >= n) {
        check_split.run = 0;
        ++check_split.full;
        return 1;
    }
    ++check_split.run;
    if (check_split.mode == CHECK_SPLIT_VERIFY) {
        ++check_split.full;
        ++check_split.skippable;
        check_split.would = 1;
        return 1;
    }
    ++check_split.work;
    return 0;
}
/* The step's checks begin: the setting read at the first step; 1 when they run in full.
 * Unset defaults to 16 (matching Rust checks_split.rs); "0" turns striding off. */
static int check_split_open(uint64_t step) {
    if (!check_split.read) {
        char value[16];
        const DWORD got = GetEnvironmentVariableA("X4MP_CHECK_STRIDE", value, sizeof(value));
        if (!got) {
            check_split.mode = CHECK_SPLIT_PLAIN;
            check_split.setting = 16u;
        } else {
            check_split.setting = got < sizeof(value) ? check_split_parse(value, &check_split.mode) : 0;
        }
        check_split.read = 1;
    }
    const int full = check_split_at(step);
    check_split.open = full;
    return full;
}
/* The step's checks are over (passed, or strided out). */
static void check_split_close(void) {
    check_split.open = 0;
    check_split.would = 0;
}
/* finish(): a stop inside a verify step's checks that N would have strided out is counted (it would come
 * later). */
static void check_split_stop(void) {
    if (check_split.open && check_split.would) {
        ++check_split.late;
    }
    check_split_close();
}
#endif
