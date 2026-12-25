/* The admission as X4's step runs. X4's destructors take a listener or a source out of the lists for the MoveWorker's
 * thread alone; the joiner's admission runs on the main thread while that one waits, so what it takes down stayed in
 * the lists, and the object's next event called it. It runs with the MoveWorker's thread identity here; the calls are
 * Rust's (perf/dead_listeners.rs), also while the join ships as C. PERF_ENGINE on a joiner: join_attn_looked,
 * join_listeners, join_dead (0). */
#pragma once
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
void x4perf_as_move_worker(void (*run)(void *), void *what);
void x4perf_dead_listeners(const void *object);
#else
static inline void x4perf_as_move_worker(void (*run)(void *), void *what) {
    run(what);
}
static inline void x4perf_dead_listeners(const void *object) {
    (void)object;
}
#endif
static int join_admit(void); /* session/join/join/admit.h */
static void join_admit_run(void *admitted) {
    *(int *)admitted = join_admit();
}
/* join_admit() with that identity; 0: the join's stop. */
static int join_admit_as_move_worker(void) {
    int admitted = 0;
    x4perf_as_move_worker(join_admit_run, &admitted);
    return admitted;
}
